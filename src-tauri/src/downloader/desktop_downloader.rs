//! Módulo de descarga local para escritorio (Windows, macOS, Linux).
//!
//! Compilado únicamente bajo `#[cfg(desktop)]`. En el próximo sprint implementará
//! la ejecución real de los sidecars `yt-dlp` y `ffmpeg` mediante `tauri-plugin-shell`.

use tauri::AppHandle;
use tauri_plugin_shell::ShellExt;

/// Nombres base de los sidecars declarados en `tauri.conf.json` (`bundle.externalBin`).
#[allow(dead_code)]
pub const YT_DLP_SIDECAR: &str = "yt-dlp";
#[allow(dead_code)]
pub const FFMPEG_SIDECAR: &str = "ffmpeg";

/// Placeholder para la futura descarga local con `yt-dlp` + `ffmpeg` en escritorio.
///
/// Valida que el sidecar `yt-dlp` pueda resolverse mediante `tauri-plugin-shell`
/// y devuelve un error informativo hasta completar la implementación en el siguiente sprint.
#[allow(dead_code)]
pub async fn download_with_ytdlp(
    app: &AppHandle,
    url: &str,
    format: &str,
) -> Result<String, String> {
    let _sidecar_cmd = app
        .shell()
        .sidecar(YT_DLP_SIDECAR)
        .map_err(|e| format!("No se pudo preparar el sidecar '{YT_DLP_SIDECAR}': {e}"))?;

    Err(format!(
        "Descarga local con yt-dlp aún no implementada (url: {url}, formato: {format})."
    ))
}
