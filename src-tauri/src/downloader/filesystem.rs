use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use reqwest::Client;
use tauri::{AppHandle, Emitter};
use tokio::fs::File;
use tokio::io::AsyncWriteExt;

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

/// Paso 3: Descarga el archivo por streaming (chunks) directamente al disco.
pub async fn stream_download_to_disk(
    app: &AppHandle,
    client: &Client,
    download_url: &str,
    dest_path: &Path,
) -> Result<u64, String> {
    println!(
        "[downloader] Descargando por streaming -> url: {download_url}, destino: {}",
        dest_path.display()
    );

    let mut response = client
        .get(download_url)
        .send()
        .await
        .map_err(|e| format!("Error de red al descargar el archivo final: {e}"))?;

    let status = response.status();
    if !status.is_success() {
        return Err(format!(
            "El servidor de descarga respondió con error HTTP {status}."
        ));
    }

    let total_bytes = response.content_length();
    let mut file = File::create(dest_path)
        .await
        .map_err(|e| format!("No se pudo crear el archivo en disco ({}): {e}", dest_path.display()))?;

    let mut downloaded_bytes: u64 = 0;
    let mut last_emit = Instant::now() - Duration::from_secs(1);

    let stream_result: Result<(), String> = async {
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|e| format!("Error leyendo stream de descarga: {e}"))?
        {
            file.write_all(&chunk)
                .await
                .map_err(|e| format!("Error escribiendo en disco: {e}"))?;

            downloaded_bytes += chunk.len() as u64;

            if last_emit.elapsed() >= Duration::from_millis(200) {
                let pct = total_bytes.map(|total| {
                    if total == 0 {
                        0.0
                    } else {
                        ((downloaded_bytes as f64 / total as f64) * 100.0).clamp(0.0, 100.0)
                    }
                });

                let message = match (pct, total_bytes) {
                    (Some(p), Some(total)) => format!(
                        "Descargando archivo ({p:.0}% - {:.2} / {:.2} MB)...",
                        downloaded_bytes as f64 / 1_048_576.0,
                        total as f64 / 1_048_576.0
                    ),
                    _ => format!(
                        "Descargando archivo ({:.2} MB)...",
                        downloaded_bytes as f64 / 1_048_576.0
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

    if let Err(err) = stream_result {
        // Limpia el archivo incompleto si la descarga falló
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
