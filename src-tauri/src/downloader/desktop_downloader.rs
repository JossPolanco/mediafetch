//! Módulo de descarga local para escritorio (Windows, macOS, Linux).
//!
//! Compilado únicamente bajo `#[cfg(desktop)]`. Ejecuta los sidecars `yt-dlp` y `ffmpeg`
//! mediante `tauri_plugin_shell::ShellExt` con extracción de metadatos, progreso en tiempo real,
//! conversión MP3/MP4, recorte opcional por rango de tiempo y cancelación limpia.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_shell::process::CommandEvent;
use tauri_plugin_shell::ShellExt;

use crate::downloader::control::{DownloadControl, DOWNLOAD_CANCELLED_ERR};
use crate::downloader::filesystem::{resolve_unique_path, sanitize_filename};
use crate::downloader::models::{DownloadProgressEvent, DOWNLOAD_PROGRESS_EVENT};
use crate::downloader::web_api::detect_platform_name;

/// Nombres base de los sidecars declarados en `tauri.conf.json` (`bundle.externalBin`).
pub const YT_DLP_SIDECAR: &str = "yt-dlp";
#[allow(dead_code)]
pub const FFMPEG_SIDECAR: &str = "ffmpeg";

const FINAL_PATH_MARKER: &str = "__FINAL_PATH__:";

/// Metadatos extraídos de cualquier sitio soportado por `yt-dlp --dump-single-json`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopMediaMetadata {
    pub platform: String,
    pub title: String,
    pub channel: Option<String>,
    pub duration_seconds: Option<u64>,
    pub thumbnail_url: Option<String>,
    pub available_resolutions: Vec<u32>,
    pub direct_url: Option<String>,
    pub default_extension: String,
}

/// Opciones de descarga local con `yt-dlp` + `ffmpeg`.
#[derive(Debug, Clone)]
pub struct DesktopDownloadRequest<'a> {
    pub url: &'a str,
    /// Formato solicitado: `"mp3"`, `"720"`, `"1080"`, `"mp4"` o altura numérica (ej. `"480"`, `"1440"`).
    pub format: &'a str,
    pub custom_filename: Option<&'a str>,
    pub suggested_title: Option<&'a str>,
    /// Tiempo de inicio opcional para recorte (ej. `"0:45"` o `"00:01:30"`).
    pub start_time: Option<&'a str>,
    /// Tiempo de fin opcional para recorte (ej. `"1:45"` o `"00:03:00"`).
    pub end_time: Option<&'a str>,
}

/// Resultado de una descarga exitosa con `yt-dlp`.
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct DesktopDownloadResult {
    pub file_path: String,
    pub file_name: String,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, PartialEq)]
struct YtDlpProgressUpdate {
    percent: f64,
    speed: Option<String>,
    eta: Option<String>,
}

/// Localiza el binario `ffmpeg` empaquetado junto al ejecutable de Tauri (si existe)
/// para pasarlo a `yt-dlp` mediante `--ffmpeg-location`.
fn resolve_ffmpeg_location() -> Option<PathBuf> {
    let exe_path = std::env::current_exe().ok()?;
    let exe_dir = exe_path.parent()?;
    let ffmpeg_name = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
    let candidate = exe_dir.join(ffmpeg_name);
    if candidate.exists() {
        return Some(candidate);
    }
    None
}

/// Valida un timestamp de recorte (ej. `45`, `0:45`, `01:23:45`, `0:45.5`).
fn sanitize_trim_timestamp(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("El tiempo de recorte no puede estar vacío.".to_string());
    }

    let valid_chars = trimmed
        .chars()
        .all(|c| c.is_ascii_digit() || c == ':' || c == '.');
    if !valid_chars || !trimmed.chars().any(|c| c.is_ascii_digit()) {
        return Err(format!(
            "Formato de tiempo de recorte inválido: '{trimmed}'. Usa formato MM:SS o HH:MM:SS (ej. 0:45)."
        ));
    }

    let parts: Vec<&str> = trimmed.split(':').collect();
    if parts.len() > 3 || parts.iter().any(|p| p.is_empty()) {
        return Err(format!(
            "Formato de tiempo de recorte inválido: '{trimmed}'. Usa formato MM:SS o HH:MM:SS (ej. 0:45)."
        ));
    }

    Ok(trimmed.to_string())
}

/// Construye el argumento `--download-sections` si el usuario indicó inicio y/o fin.
fn build_download_section_arg(
    start_time: Option<&str>,
    end_time: Option<&str>,
) -> Result<Option<String>, String> {
    let start = start_time
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(sanitize_trim_timestamp)
        .transpose()?;
    let end = end_time
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(sanitize_trim_timestamp)
        .transpose()?;

    match (start, end) {
        (Some(s), Some(e)) => Ok(Some(format!("*{s}-{e}"))),
        (Some(s), None) => Ok(Some(format!("*{s}-inf"))),
        (None, Some(e)) => Ok(Some(format!("*0:00-{e}"))),
        (None, None) => Ok(None),
    }
}

/// Normaliza el formato solicitado y devuelve `(es_mp3, altura_maxima_video, extension_final)`.
fn resolve_format_spec(raw_format: &str) -> (bool, Option<u32>, &'static str) {
    let trimmed = raw_format.trim().to_ascii_lowercase();
    if trimmed == "mp3" {
        return (true, None, "mp3");
    }

    let numeric_str = trimmed.trim_end_matches('p');
    if let Ok(height) = numeric_str.parse::<u32>() {
        if (144..=4320).contains(&height) {
            return (false, Some(height), "mp4");
        }
    }

    // Por defecto video MP4 hasta 1080p
    (false, Some(1080), "mp4")
}

/// Construye la lista dinámica de argumentos para `yt-dlp` según formato, recorte y ruta de salida.
fn build_ytdlp_download_args(
    url: &str,
    format: &str,
    output_template: &Path,
    ffmpeg_location: Option<&Path>,
    start_time: Option<&str>,
    end_time: Option<&str>,
) -> Result<Vec<String>, String> {
    let (is_mp3, max_height, _) = resolve_format_spec(format);
    let mut args: Vec<String> = vec![
        "--no-warnings".to_string(),
        "--no-playlist".to_string(),
        "--newline".to_string(),
        "--progress".to_string(),
        "--no-simulate".to_string(),
        "--print".to_string(),
        format!("after_move:{FINAL_PATH_MARKER}%(filepath)s"),
    ];

    if let Some(ffmpeg_path) = ffmpeg_location {
        args.push("--ffmpeg-location".to_string());
        args.push(ffmpeg_path.to_string_lossy().to_string());
    }

    if is_mp3 {
        args.extend([
            "-x".to_string(),
            "--audio-format".to_string(),
            "mp3".to_string(),
            "--audio-quality".to_string(),
            "0".to_string(),
        ]);
    } else {
        let height = max_height.unwrap_or(1080);
        let selector = format!(
            "bestvideo[height<={height}][ext=mp4]+bestaudio[ext=m4a]/bestvideo[height<={height}]+bestaudio/best[height<={height}][ext=mp4]/best[ext=mp4]/best"
        );
        args.extend([
            "-f".to_string(),
            selector,
            "--merge-output-format".to_string(),
            "mp4".to_string(),
        ]);
    }

    if let Some(section) = build_download_section_arg(start_time, end_time)? {
        args.push("--download-sections".to_string());
        args.push(section);
        args.push("--force-keyframes-at-cuts".to_string());
    }

    args.push("-o".to_string());
    args.push(output_template.to_string_lossy().to_string());
    args.push(url.to_string());

    Ok(args)
}

/// Parsea una línea de progreso estándar de `yt-dlp`:
/// ej. `[download]  45.2% of   15.23MiB at    2.54MiB/s ETA 00:03`
fn parse_ytdlp_progress_line(line: &str) -> Option<YtDlpProgressUpdate> {
    let trimmed = line.trim();
    let rest = trimmed.strip_prefix("[download]")?.trim();

    let percent_token = rest.split_whitespace().next()?;
    let pct_str = percent_token.strip_suffix('%')?;
    let percent = pct_str.parse::<f64>().ok()?.clamp(0.0, 100.0);

    let speed = rest
        .split_once(" at ")
        .and_then(|(_, after_at)| after_at.split_whitespace().next())
        .filter(|s| !s.eq_ignore_ascii_case("unknown") && !s.eq_ignore_ascii_case("n/a"))
        .map(ToString::to_string);

    let eta = rest
        .split_once(" ETA ")
        .and_then(|(_, after_eta)| after_eta.split_whitespace().next())
        .filter(|s| !s.eq_ignore_ascii_case("unknown") && !s.eq_ignore_ascii_case("n/a"))
        .map(ToString::to_string);

    Some(YtDlpProgressUpdate {
        percent,
        speed,
        eta,
    })
}

/// Detecta si `yt-dlp` entró en fase de post-procesamiento / mezcla / conversión con `ffmpeg`.
fn is_postprocessing_line(line: &str) -> bool {
    let trimmed = line.trim_start();
    trimmed.starts_with("[Merger]")
        || trimmed.starts_with("[ExtractAudio]")
        || trimmed.starts_with("[VideoRemuxer]")
        || trimmed.starts_with("[VideoConvertor]")
        || trimmed.starts_with("[ffmpeg]")
        || trimmed.starts_with("[Fixup")
}

/// Traduce y clarifica los mensajes de error más frecuentes de `stderr` de `yt-dlp`.
pub fn format_ytdlp_error(stderr_lines: &[String], exit_code: Option<i32>) -> String {
    let joined = stderr_lines
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" | ");
    let lower = joined.to_lowercase();

    if lower.contains("unsupported url") {
        return "El enlace no es compatible o no contiene un video/audio descargable directamente."
            .to_string();
    }
    if lower.contains("private video") || lower.contains("this video is private") {
        return "El video es privado y no puede descargarse sin autorización.".to_string();
    }
    if lower.contains("sign in to confirm")
        || lower.contains("login required")
        || lower.contains("cookies")
        || lower.contains("age-restricted")
        || lower.contains("confirm your age")
    {
        return "El sitio solicita inicio de sesión, verificación de edad o cookies para acceder a este contenido."
            .to_string();
    }
    if lower.contains("video unavailable") || lower.contains("has been removed") || lower.contains("404") {
        return "El video no está disponible, fue eliminado o el enlace ya expiró.".to_string();
    }
    if lower.contains("geo") && (lower.contains("blocked") || lower.contains("restricted") || lower.contains("country")) {
        return "El contenido tiene restricción geográfica en tu país.".to_string();
    }
    if lower.contains("ffmpeg") && (lower.contains("not found") || lower.contains("not installed")) {
        return "No se encontró el binario de FFmpeg necesario para convertir o combinar audio y video. Verifica que exista en src-tauri/binaries/."
            .to_string();
    }
    if lower.contains("unable to download webpage")
        || lower.contains("timed out")
        || lower.contains("connection reset")
        || lower.contains("name or service not known")
        || lower.contains("getaddrinfo failed")
    {
        return "Error de red al conectar con el sitio de origen. Verifica tu conexión a internet o intenta nuevamente."
            .to_string();
    }
    if lower.contains("http error 403") || lower.contains("forbidden") {
        return "El servidor rechazó la descarga (HTTP 403 Forbidden). El sitio puede estar bloqueando descargas directas."
            .to_string();
    }
    if lower.contains("http error 429") || lower.contains("too many requests") {
        return "Demasiadas solicitudes al sitio de origen (HTTP 429). Espera unos minutos e inténtalo de nuevo."
            .to_string();
    }

    // Buscar la línea más informativa que comience con "ERROR:"
    if let Some(err_line) = stderr_lines
        .iter()
        .rev()
        .find(|l| l.trim_start().starts_with("ERROR:"))
    {
        let clean = err_line
            .trim()
            .trim_start_matches("ERROR:")
            .trim()
            .chars()
            .take(260)
            .collect::<String>();
        if !clean.is_empty() {
            return clean;
        }
    }

    if !joined.is_empty() {
        return joined.chars().take(260).collect();
    }

    match exit_code {
        Some(code) => format!("yt-dlp finalizó con código de error {code} sin detalles adicionales."),
        None => "yt-dlp terminó inesperadamente sin completar la operación.".to_string(),
    }
}

fn non_empty_str(val: Option<&Value>) -> Option<String> {
    val.and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}

fn extract_available_resolutions(json: &Value) -> Vec<u32> {
    let mut heights = BTreeSet::new();

    if let Some(formats) = json.get("formats").and_then(Value::as_array) {
        for fmt in formats {
            let vcodec = fmt
                .get("vcodec")
                .and_then(Value::as_str)
                .unwrap_or("");
            if vcodec.eq_ignore_ascii_case("none") {
                continue;
            }
            if let Some(h) = fmt.get("height").and_then(Value::as_u64) {
                if (144..=4320).contains(&h) {
                    heights.insert(h as u32);
                }
            }
        }
    }

    if heights.is_empty() {
        if let Some(h) = json.get("height").and_then(Value::as_u64) {
            if (144..=4320).contains(&h) {
                heights.insert(h as u32);
            }
        }
    }

    heights.into_iter().rev().collect()
}

fn extract_thumbnail_url(json: &Value) -> Option<String> {
    if let Some(url) = non_empty_str(json.get("thumbnail")) {
        return Some(url);
    }
    json.get("thumbnails")
        .and_then(Value::as_array)
        .and_then(|arr| {
            arr.iter()
                .rev()
                .find_map(|item| non_empty_str(item.get("url")))
        })
}

/// 1.- Extractor de metadatos con `yt-dlp --dump-single-json --no-warnings <URL>`.
/// Obtiene título real, duración, miniatura, canal/autor, plataforma y resoluciones disponibles.
pub async fn extract_metadata(
    app: &AppHandle,
    url: &str,
) -> Result<DesktopMediaMetadata, String> {
    let cmd = app.shell().sidecar(YT_DLP_SIDECAR).map_err(|e| {
        format!(
            "No se pudo inicializar el sidecar '{YT_DLP_SIDECAR}': {e}. Verifica que el binario exista en src-tauri/binaries/."
        )
    })?;

    let output = cmd
        .args(["--dump-single-json", "--no-warnings", "--no-playlist", url])
        .output()
        .await
        .map_err(|e| format!("Error al ejecutar yt-dlp para extraer metadatos: {e}"))?;

    if !output.status.success() {
        let stderr_text = String::from_utf8_lossy(&output.stderr);
        let stderr_lines: Vec<String> = stderr_text.lines().map(ToString::to_string).collect();
        return Err(format_ytdlp_error(&stderr_lines, output.status.code()));
    }

    let stdout_text = String::from_utf8_lossy(&output.stdout);
    let json_line = stdout_text
        .lines()
        .rev()
        .find(|line| line.trim_start().starts_with('{'))
        .unwrap_or(stdout_text.trim());

    let root: Value = serde_json::from_str(json_line)
        .map_err(|e| format!("No se pudo interpretar el JSON de metadatos de yt-dlp: {e}"))?;

    // Si yt-dlp devolvió una playlist/entrada contenedora, tomamos la primera entrada
    let primary = root
        .get("entries")
        .and_then(Value::as_array)
        .and_then(|entries| entries.first())
        .filter(|entry| entry.is_object())
        .unwrap_or(&root);

    let platform = non_empty_str(primary.get("extractor_key"))
        .or_else(|| non_empty_str(primary.get("extractor")))
        .or_else(|| non_empty_str(root.get("extractor_key")))
        .unwrap_or_else(|| detect_platform_name(url));

    let title = non_empty_str(primary.get("title"))
        .or_else(|| non_empty_str(primary.get("fulltitle")))
        .or_else(|| non_empty_str(root.get("title")))
        .unwrap_or_else(|| format!("Video de {platform}"));

    let channel = non_empty_str(primary.get("uploader"))
        .or_else(|| non_empty_str(primary.get("channel")))
        .or_else(|| non_empty_str(primary.get("creator")));

    let duration_seconds = primary
        .get("duration")
        .or_else(|| root.get("duration"))
        .and_then(Value::as_f64)
        .filter(|&d| d > 0.0)
        .map(|d| d.round() as u64);

    let thumbnail_url = extract_thumbnail_url(primary).or_else(|| extract_thumbnail_url(&root));
    let available_resolutions = extract_available_resolutions(primary);
    let direct_url = non_empty_str(primary.get("url"))
        .filter(|u| u.starts_with("http://") || u.starts_with("https://"));
    let default_extension = non_empty_str(primary.get("ext"))
        .map(|e| e.to_lowercase())
        .filter(|e| matches!(e.as_str(), "mp4" | "mp3" | "webm" | "m4a" | "mov" | "mkv"))
        .unwrap_or_else(|| "mp4".to_string());

    Ok(DesktopMediaMetadata {
        platform,
        title,
        channel,
        duration_seconds,
        thumbnail_url,
        available_resolutions,
        direct_url,
        default_extension,
    })
}

/// Limpia archivos temporales o incompletos (`.part`, `.ytdl`, etc.) tras cancelación o error.
async fn cleanup_partial_files(download_dir: &Path, stem_prefix: &str) {
    let Ok(mut entries) = tokio::fs::read_dir(download_dir).await else {
        return;
    };

    while let Ok(Some(entry)) = entries.next_entry().await {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.starts_with(stem_prefix)
            && (name_str.ends_with(".part")
                || name_str.ends_with(".ytdl")
                || name_str.contains(".part-Frag")
                || name_str.contains(".temp."))
        {
            let _ = tokio::fs::remove_file(entry.path()).await;
        }
    }
}

/// 2 y 3.- Descarga local con `yt-dlp` + `ffmpeg` usando `.spawn()` con progreso en tiempo real,
/// conversión dinámica (MP3 / MP4) y recorte opcional por rango de tiempo.
pub async fn download_with_ytdlp(
    app: &AppHandle,
    control: &DownloadControl,
    req: DesktopDownloadRequest<'_>,
) -> Result<DesktopDownloadResult, String> {
    if control.is_cancelled() {
        return Err(DOWNLOAD_CANCELLED_ERR.to_string());
    }

    let download_dir = app
        .path()
        .download_dir()
        .map_err(|e| format!("No se pudo obtener la carpeta de Descargas del sistema: {e}"))?;

    tokio::fs::create_dir_all(&download_dir)
        .await
        .map_err(|e| format!("No se pudo preparar la carpeta de Descargas: {e}"))?;

    // Paso 1: Extraer metadatos reales antes de descargar (título, duración, resoluciones)
    let _ = app.emit(
        DOWNLOAD_PROGRESS_EVENT,
        DownloadProgressEvent::starting("Analizando enlace y metadatos con yt-dlp..."),
    );

    let metadata = tokio::select! {
        _ = control.wait_for_cancel() => return Err(DOWNLOAD_CANCELLED_ERR.to_string()),
        res = extract_metadata(app, req.url) => res?,
    };

    if control.is_cancelled() {
        return Err(DOWNLOAD_CANCELLED_ERR.to_string());
    }

    let (_, _, target_ext) = resolve_format_spec(req.format);
    let raw_name = req
        .custom_filename
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| req.suggested_title.map(str::trim).filter(|s| !s.is_empty()))
        .unwrap_or(&metadata.title);

    let safe_base_name = sanitize_filename(raw_name);
    let expected_dest = resolve_unique_path(&download_dir, &safe_base_name, target_ext);
    let unique_stem = expected_dest
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| safe_base_name.clone());
    let output_template = download_dir.join(format!("{unique_stem}.%(ext)s"));

    let ffmpeg_location = resolve_ffmpeg_location();
    let args = build_ytdlp_download_args(
        req.url,
        req.format,
        &output_template,
        ffmpeg_location.as_deref(),
        req.start_time,
        req.end_time,
    )?;

    let cmd = app.shell().sidecar(YT_DLP_SIDECAR).map_err(|e| {
        format!(
            "No se pudo inicializar el sidecar '{YT_DLP_SIDECAR}': {e}. Verifica que el binario exista en src-tauri/binaries/."
        )
    })?;

    let (mut rx, child) = cmd
        .args(&args)
        .spawn()
        .map_err(|e| format!("No se pudo iniciar el proceso yt-dlp: {e}"))?;
    let mut child_handle = Some(child);

    let _ = app.emit(
        DOWNLOAD_PROGRESS_EVENT,
        DownloadProgressEvent::downloading(
            format!("Descargando '{}'...", metadata.title),
            Some(0.0),
            0,
            None,
        ),
    );

    let mut stderr_lines: Vec<String> = Vec::new();
    let mut reported_final_path: Option<String> = None;
    let mut exit_code: Option<i32> = None;
    let mut last_emit = Instant::now() - Duration::from_secs(1);
    let mut last_percent: f64 = -1.0;

    loop {
        let next_event = tokio::select! {
            _ = control.wait_for_cancel() => {
                if let Some(c) = child_handle.take() {
                    let _ = c.kill();
                }
                cleanup_partial_files(&download_dir, &unique_stem).await;
                return Err(DOWNLOAD_CANCELLED_ERR.to_string());
            }
            ev = rx.recv() => ev,
        };

        let Some(event) = next_event else {
            break;
        };

        match event {
            CommandEvent::Stdout(bytes) => {
                let text = String::from_utf8_lossy(&bytes);
                for line in text.lines() {
                    let trimmed = line.trim();
                    if let Some(path_str) = trimmed.strip_prefix(FINAL_PATH_MARKER) {
                        let cleaned = path_str.trim();
                        if !cleaned.is_empty() {
                            reported_final_path = Some(cleaned.to_string());
                        }
                        continue;
                    }

                    if let Some(update) = parse_ytdlp_progress_line(trimmed) {
                        let should_emit = update.percent >= 100.0
                            || (update.percent - last_percent).abs() >= 0.5
                            || last_emit.elapsed() >= Duration::from_millis(180);

                        if should_emit {
                            let message = match (&update.speed, &update.eta) {
                                (Some(speed), Some(eta)) => {
                                    format!("Descargando a {speed} · ETA {eta}")
                                }
                                (Some(speed), None) => format!("Descargando a {speed}"),
                                (None, Some(eta)) => format!("Tiempo restante estimado: {eta}"),
                                (None, None) => {
                                    "Descargando archivo en tu dispositivo...".to_string()
                                }
                            };

                            let _ = app.emit(
                                DOWNLOAD_PROGRESS_EVENT,
                                DownloadProgressEvent::downloading(
                                    message,
                                    Some(update.percent),
                                    0,
                                    None,
                                ),
                            );
                            last_emit = Instant::now();
                            last_percent = update.percent;
                        }
                    } else if is_postprocessing_line(trimmed) {
                        let _ = app.emit(
                            DOWNLOAD_PROGRESS_EVENT,
                            DownloadProgressEvent::converting(
                                "Procesando y convirtiendo archivo con FFmpeg...",
                                Some(99.0),
                            ),
                        );
                    }
                }
            }
            CommandEvent::Stderr(bytes) => {
                let text = String::from_utf8_lossy(&bytes);
                for line in text.lines() {
                    let trimmed = line.trim();
                    if !trimmed.is_empty() {
                        stderr_lines.push(trimmed.to_string());
                    }
                }
            }
            CommandEvent::Error(err) => {
                stderr_lines.push(err);
            }
            CommandEvent::Terminated(payload) => {
                exit_code = payload.code;
                let _ = child_handle.take();
                break;
            }
            _ => {}
        }
    }

    if control.is_cancelled() {
        cleanup_partial_files(&download_dir, &unique_stem).await;
        return Err(DOWNLOAD_CANCELLED_ERR.to_string());
    }

    if exit_code != Some(0) {
        cleanup_partial_files(&download_dir, &unique_stem).await;
        return Err(format_ytdlp_error(&stderr_lines, exit_code));
    }

    // Resolver la ruta final real escrita en disco
    let final_path_buf = reported_final_path
        .map(PathBuf::from)
        .filter(|p| p.exists())
        .or_else(|| expected_dest.exists().then(|| expected_dest.clone()))
        .ok_or_else(|| {
            "yt-dlp finalizó sin errores, pero no se encontró el archivo generado en la carpeta de Descargas."
                .to_string()
        })?;

    let total_bytes = tokio::fs::metadata(&final_path_buf)
        .await
        .map(|m| m.len())
        .unwrap_or(0);

    let final_path = final_path_buf.to_string_lossy().to_string();
    let final_name = final_path_buf
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| format!("{unique_stem}.{target_ext}"));

    let _ = app.emit(
        DOWNLOAD_PROGRESS_EVENT,
        DownloadProgressEvent::completed(
            format!("Archivo guardado correctamente: {final_name}"),
            final_path.clone(),
            final_name.clone(),
            total_bytes,
        ),
    );

    Ok(DesktopDownloadResult {
        file_path: final_path,
        file_name: final_name,
        total_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_standard_ytdlp_progress_lines() {
        let parsed =
            parse_ytdlp_progress_line("[download]  45.2% of   15.23MiB at    2.54MiB/s ETA 00:03")
                .expect("should parse progress line");
        assert!((parsed.percent - 45.2).abs() < f64::EPSILON);
        assert_eq!(parsed.speed.as_deref(), Some("2.54MiB/s"));
        assert_eq!(parsed.eta.as_deref(), Some("00:03"));

        let complete =
            parse_ytdlp_progress_line("[download] 100% of   15.23MiB in 00:00:05 at 2.89MiB/s")
                .expect("should parse 100% line");
        assert!((complete.percent - 100.0).abs() < f64::EPSILON);
    }

    #[test]
    fn builds_mp3_and_trim_args_correctly() {
        let args = build_ytdlp_download_args(
            "https://example.com/video",
            "mp3",
            Path::new("C:/Downloads/song.%(ext)s"),
            None,
            Some("0:45"),
            Some("1:45"),
        )
        .expect("should build args");

        assert!(args.contains(&"-x".to_string()));
        assert!(args.contains(&"--audio-format".to_string()));
        assert!(args.contains(&"mp3".to_string()));
        assert!(args.contains(&"--audio-quality".to_string()));
        assert!(args.contains(&"0".to_string()));
        assert!(args.contains(&"--download-sections".to_string()));
        assert!(args.contains(&"*0:45-1:45".to_string()));
    }

    #[test]
    fn builds_mp4_1080_args_correctly() {
        let args = build_ytdlp_download_args(
            "https://example.com/video",
            "1080",
            Path::new("C:/Downloads/video.%(ext)s"),
            None,
            None,
            None,
        )
        .expect("should build args");

        assert!(args.contains(&"-f".to_string()));
        assert!(args
            .iter()
            .any(|a| a.contains("bestvideo[height<=1080][ext=mp4]+bestaudio[ext=m4a]")));
        assert!(args.contains(&"--merge-output-format".to_string()));
        assert!(!args.contains(&"--download-sections".to_string()));
    }

    #[test]
    fn rejects_invalid_trim_timestamp() {
        let err = build_download_section_arg(Some("invalid!"), Some("1:45")).unwrap_err();
        assert!(err.contains("Formato de tiempo de recorte inválido"));
    }
}
