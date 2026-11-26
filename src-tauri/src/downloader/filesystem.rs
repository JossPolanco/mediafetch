use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use reqwest::Client;
use tauri::{AppHandle, Emitter};
use tokio::fs::File;
use tokio::io::AsyncWriteExt;

use crate::downloader::control::{DownloadControl, DOWNLOAD_CANCELLED_ERR};
use crate::downloader::models::{DownloadProgressEvent, DOWNLOAD_PROGRESS_EVENT};
use crate::downloader::mp4_fix::repair_mp4_audio_header_in_place;

const WINDOWS_RESERVED_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

const MAX_FILENAME_LEN: usize = 120;

/// Determina la extensión final según el formato solicitado.
pub fn extension_for_format(format: &str) -> &'static str {
    let trimmed = format.trim();
    if trimmed.eq_ignore_ascii_case("mp3") {
        "mp3"
    } else if trimmed.to_ascii_uppercase().starts_with("MOV") {
        "mov"
    } else {
        "mp4"
    }
}

/// Sanitiza un nombre de archivo para que sea seguro en Windows, Linux y Android.
pub fn sanitize_filename(raw: &str) -> String {
    let trimmed = raw.trim();
    // Elimina extensión .mp3, .mp4 o .mov si el usuario ya la escribió manualmente
    let without_ext = trimmed
        .strip_suffix(".mp3")
        .or_else(|| trimmed.strip_suffix(".MP3"))
        .or_else(|| trimmed.strip_suffix(".mp4"))
        .or_else(|| trimmed.strip_suffix(".MP4"))
        .or_else(|| trimmed.strip_suffix(".mov"))
        .or_else(|| trimmed.strip_suffix(".MOV"))
        .unwrap_or(trimmed);

    let mut sanitized: String = without_ext
        .chars()
        .map(|c| {
            if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
                || c.is_control()
            {
                '_'
            } else {
                c
            }
        })
        .collect();

    // Colapsa espacios múltiples y quita puntos/espacios al inicio y final (inválidos en Windows)
    sanitized = sanitized
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_matches(|c: char| c == '.' || c == ' ' || c == '_')
        .to_string();

    if sanitized.chars().count() > MAX_FILENAME_LEN {
        sanitized = sanitized.chars().take(MAX_FILENAME_LEN).collect();
        sanitized = sanitized
            .trim_matches(|c: char| c == '.' || c == ' ')
            .to_string();
    }

    if sanitized.is_empty() {
        return "youtube_download".to_string();
    }

    let upper = sanitized.to_uppercase();
    if WINDOWS_RESERVED_NAMES.contains(&upper.as_str()) {
        sanitized.push_str("_file");
    }

    sanitized
}

/// Evita sobrescribir archivos existentes agregando ` (1)`, ` (2)`, etc.
pub fn resolve_unique_path(dir: &Path, base_name: &str, ext: &str) -> PathBuf {
    let mut candidate = dir.join(format!("{base_name}.{ext}"));
    if !candidate.exists() {
        return candidate;
    }

    for counter in 1..=999 {
        candidate = dir.join(format!("{base_name} ({counter}).{ext}"));
        if !candidate.exists() {
            return candidate;
        }
    }

    dir.join(format!(
        "{base_name}_{}.{ext}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    ))
}

fn parse_content_length_header(headers: &reqwest::header::HeaderMap) -> Option<u64> {
    if let Some(val) = headers
        .get(reqwest::header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<u64>().ok())
    {
        if val > 0 {
            return Some(val);
        }
    }

    // Soporta `Content-Range: bytes 0-0/12345678`
    if let Some(range) = headers
        .get(reqwest::header::CONTENT_RANGE)
        .and_then(|v| v.to_str().ok())
    {
        if let Some((_, total_part)) = range.rsplit_once('/') {
            if let Ok(total) = total_part.trim().parse::<u64>() {
                if total > 0 {
                    return Some(total);
                }
            }
        }
    }

    None
}

/// Intenta descubrir el peso total del archivo mediante `HEAD` o `Range: bytes=0-0` (1 byte)
/// cuando el servidor omite `Content-Length` en la petición `GET` principal.
async fn probe_total_bytes(client: &Client, download_url: &str) -> Option<u64> {
    if let Ok(head_resp) = client
        .head(download_url)
        .timeout(Duration::from_secs(3))
        .header(reqwest::header::ACCEPT_ENCODING, "identity")
        .send()
        .await
    {
        if head_resp.status().is_success() {
            if let Some(len) = head_resp
                .content_length()
                .filter(|&n| n > 0)
                .or_else(|| parse_content_length_header(head_resp.headers()))
            {
                return Some(len);
            }
        }
    }

    if let Ok(range_resp) = client
        .get(download_url)
        .timeout(Duration::from_secs(3))
        .header(reqwest::header::ACCEPT_ENCODING, "identity")
        .header(reqwest::header::RANGE, "bytes=0-0")
        .send()
        .await
    {
        if range_resp.status().is_success() || range_resp.status() == reqwest::StatusCode::PARTIAL_CONTENT {
            if let Some(total) = parse_content_length_header(range_resp.headers()) {
                // Evitar tomar "1" como tamaño total si el servidor solo respondió Content-Length: 1 sin Content-Range
                if total > 1 {
                    return Some(total);
                }
            }
        }
    }

    None
}

/// Paso 3: Descarga el archivo por streaming (chunks) directamente al disco con soporte de pausa y cancelación.
pub async fn stream_download_to_disk(
    app: &AppHandle,
    client: &Client,
    download_url: &str,
    dest_path: &Path,
    expected_total_bytes: Option<u64>,
    control: &DownloadControl,
) -> Result<u64, String> {
    if control.is_cancelled() {
        return Err(DOWNLOAD_CANCELLED_ERR.to_string());
    }

    println!(
        "[downloader] Descargando por streaming -> url: {download_url}, destino: {}",
        dest_path.display()
    );

    let mut response = tokio::select! {
        _ = control.wait_for_cancel() => return Err(DOWNLOAD_CANCELLED_ERR.to_string()),
        res = client
            .get(download_url)
            .header(reqwest::header::ACCEPT_ENCODING, "identity")
            .send() => {
                res.map_err(|e| format!("Error de red al descargar el archivo final: {e}"))?
            }
    };

    let status = response.status();
    if !status.is_success() {
        return Err(format!(
            "El servidor de descarga respondió con error HTTP {status}."
        ));
    }

    let mut total_bytes = response
        .content_length()
        .filter(|&n| n > 0)
        .or_else(|| parse_content_length_header(response.headers()))
        .or_else(|| expected_total_bytes.filter(|&n| n > 0));

    if total_bytes.is_none() {
        total_bytes = tokio::select! {
            _ = control.wait_for_cancel() => return Err(DOWNLOAD_CANCELLED_ERR.to_string()),
            res = probe_total_bytes(client, download_url) => res,
        };
    }

    if control.is_cancelled() {
        return Err(DOWNLOAD_CANCELLED_ERR.to_string());
    }

    let mut file = File::create(dest_path)
        .await
        .map_err(|e| format!("No se pudo crear el archivo en disco ({}): {e}", dest_path.display()))?;

    let mut downloaded_bytes: u64 = 0;
    let started_at = Instant::now();
    let mut total_paused = Duration::ZERO;
    let mut last_emit = Instant::now() - Duration::from_secs(1);

    if let Some(total) = total_bytes {
        let _ = app.emit(
            DOWNLOAD_PROGRESS_EVENT,
            DownloadProgressEvent::downloading(
                format!("Iniciando descarga ({:.1} MB)...", total as f64 / 1_048_576.0),
                Some(0.0),
                0,
                Some(total),
            ),
        );
    }

    let stream_result: Result<(), String> = async {
        loop {
            if control.is_cancelled() {
                return Err(DOWNLOAD_CANCELLED_ERR.to_string());
            }

            if control.is_paused() {
                let pause_started = Instant::now();
                let pct = total_bytes.map(|total| {
                    if total == 0 {
                        0.0
                    } else {
                        ((downloaded_bytes as f64 / total as f64) * 100.0).clamp(0.0, 100.0)
                    }
                });
                let _ = app.emit(
                    DOWNLOAD_PROGRESS_EVENT,
                    DownloadProgressEvent::paused(
                        "Descarga pausada",
                        pct,
                        downloaded_bytes,
                        total_bytes,
                    ),
                );

                control
                    .wait_if_paused_or_cancelled()
                    .await
                    .map_err(ToString::to_string)?;

                total_paused += pause_started.elapsed();
                let _ = app.emit(
                    DOWNLOAD_PROGRESS_EVENT,
                    DownloadProgressEvent::downloading(
                        "Reanudando descarga...",
                        pct,
                        downloaded_bytes,
                        total_bytes,
                    ),
                );
                last_emit = Instant::now() - Duration::from_secs(1);
            }

            let next_chunk = tokio::select! {
                _ = control.wait_for_cancel() => return Err(DOWNLOAD_CANCELLED_ERR.to_string()),
                chunk_res = response.chunk() => {
                    chunk_res.map_err(|e| format!("Error leyendo stream de descarga: {e}"))?
                }
            };

            let Some(chunk) = next_chunk else {
                break;
            };

            file.write_all(&chunk)
                .await
                .map_err(|e| format!("Error escribiendo en disco: {e}"))?;

            downloaded_bytes += chunk.len() as u64;

            if last_emit.elapsed() >= Duration::from_millis(180) {
                let active_elapsed = started_at
                    .elapsed()
                    .saturating_sub(total_paused)
                    .as_secs_f64()
                    .max(0.2);
                let speed_mb_s = (downloaded_bytes as f64 / 1_048_576.0) / active_elapsed;

                let pct = total_bytes.map(|total| {
                    if total == 0 {
                        0.0
                    } else {
                        ((downloaded_bytes as f64 / total as f64) * 100.0).clamp(0.0, 100.0)
                    }
                });

                let message = match total_bytes {
                    Some(_) => format!("Descargando a {speed_mb_s:.1} MB/s"),
                    None => format!(
                        "Descargando a {speed_mb_s:.1} MB/s · tamaño no reportado por el servidor"
                    ),
                };

                let _ = app.emit(
                    DOWNLOAD_PROGRESS_EVENT,
                    DownloadProgressEvent::downloading(message, pct, downloaded_bytes, total_bytes),
                );
                last_emit = Instant::now();
            }
        }

        file.flush()
            .await
            .map_err(|e| format!("Error al finalizar escritura en disco: {e}"))?;

        Ok(())
    }
    .await;

    drop(file);

    if let Err(err) = stream_result {
        // Limpia el archivo incompleto si la descarga fue cancelada o falló
        let _ = tokio::fs::remove_file(dest_path).await;
        return Err(err);
    }

    // Si es un contenedor MP4, verifica y repara in-place el descriptor de audio AAC (`esds`)
    // para garantizar compatibilidad en Windows Media Player, Android e iOS sin recodificar.
    if dest_path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("mp4"))
    {
        if let Err(e) = repair_mp4_audio_header_in_place(dest_path).await {
            eprintln!("[downloader] Advertencia al inspeccionar cabecera MP4: {e}");
        }
    }

    println!(
        "[downloader] Descarga completada: {} ({downloaded_bytes} bytes)",
        dest_path.display()
    );

    Ok(downloaded_bytes)
}
