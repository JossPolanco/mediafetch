use tauri::{AppHandle, Emitter, Manager, State};

use crate::downloader::api::{
    build_http_client, fetch_video_metadata, initiate_conversion, load_api_key,
    poll_conversion_progress,
};
use crate::downloader::control::{DownloadControl, DOWNLOAD_CANCELLED_ERR};
use crate::downloader::filesystem::{
    extension_for_format, resolve_unique_path, sanitize_filename, stream_download_to_disk,
};
use crate::downloader::models::{
    DownloadProgressEvent, VideoMetadata, YouTubeSearchItem, DOWNLOAD_PROGRESS_EVENT,
};
use crate::downloader::web_api::{fetch_web_media, WebMediaInfo};
use crate::downloader::youtube_search::search_youtube;

#[tauri::command]
pub fn cancel_download(control: State<'_, DownloadControl>) {
    control.cancel();
}

#[tauri::command]
pub fn pause_download(control: State<'_, DownloadControl>) {
    control.pause();
}

#[tauri::command]
pub fn resume_download(control: State<'_, DownloadControl>) {
    control.resume();
}

fn handle_download_err(app: &AppHandle, err: String) -> String {
    if err == DOWNLOAD_CANCELLED_ERR {
        let _ = app.emit(
            DOWNLOAD_PROGRESS_EVENT,
            DownloadProgressEvent::cancelled("Descarga cancelada."),
        );
        return DOWNLOAD_CANCELLED_ERR.to_string();
    }
    emit_and_fail(app, err)
}

#[tauri::command]
pub async fn search_youtube_videos(
    query: String,
    limit: Option<usize>,
) -> Result<Vec<YouTubeSearchItem>, String> {
    search_youtube(&query, limit).await
}

#[tauri::command]
pub async fn get_web_media_info(url: String) -> Result<WebMediaInfo, String> {
    let clean_url = url.trim();
    if clean_url.is_empty()
        || (!clean_url.starts_with("http://") && !clean_url.starts_with("https://"))
    {
        return Err("Ingresa una URL válida (http:// o https://).".to_string());
    }

    let api_key = load_api_key()?;
    let client = build_http_client()?;
    fetch_web_media(&client, &api_key, clean_url).await
}

#[tauri::command]
pub async fn start_web_download(
    app: AppHandle,
    control: State<'_, DownloadControl>,
    url: String,
    direct_url: Option<String>,
    suggested_title: Option<String>,
    extension: Option<String>,
    custom_filename: Option<String>,
) -> Result<String, String> {
    control.reset();
    let clean_url = url.trim().to_string();
    if clean_url.is_empty()
        || (!clean_url.starts_with("http://") && !clean_url.starts_with("https://"))
    {
        return Err(emit_and_fail(
            &app,
            "Ingresa una URL válida (debe iniciar con http:// o https://).".to_string(),
        ));
    }

    let _ = app.emit(
        DOWNLOAD_PROGRESS_EVENT,
        DownloadProgressEvent::starting("Obteniendo enlace de descarga..."),
    );

    let client = match build_http_client() {
        Ok(c) => c,
        Err(e) => return Err(emit_and_fail(&app, e)),
    };

    let (resolved_download_url, resolved_title, resolved_ext) = match direct_url
        .as_deref()
        .map(str::trim)
        .filter(|u| u.starts_with("http://") || u.starts_with("https://"))
    {
        Some(cached_url) => (
            cached_url.to_string(),
            suggested_title.clone(),
            extension
                .as_deref()
                .map(|e| e.trim().trim_start_matches('.').to_lowercase())
                .filter(|e| !e.is_empty())
                .unwrap_or_else(|| "mp4".to_string()),
        ),
        None => {
            let api_key = match load_api_key() {
                Ok(k) => k,
                Err(e) => return Err(emit_and_fail(&app, e)),
            };

            let info = match fetch_web_media(&client, &api_key, &clean_url).await {
                Ok(i) => i,
                Err(e) => return Err(emit_and_fail(&app, e)),
            };

            (info.download_url, Some(info.title), info.extension)
        }
    };

    let download_dir = match app.path().download_dir() {
        Ok(dir) => dir,
        Err(e) => {
            return Err(emit_and_fail(
                &app,
                format!("No se pudo obtener la carpeta de Descargas del sistema: {e}"),
            ));
        }
    };

    if let Err(e) = tokio::fs::create_dir_all(&download_dir).await {
        return Err(emit_and_fail(
            &app,
            format!("No se pudo preparar la carpeta de Descargas: {e}"),
        ));
    }

    let raw_name = custom_filename
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or(resolved_title.as_deref())
        .unwrap_or("web_download");

    let safe_base_name = sanitize_filename(raw_name);
    let dest_path = resolve_unique_path(&download_dir, &safe_base_name, &resolved_ext);

    let _ = app.emit(
        DOWNLOAD_PROGRESS_EVENT,
        DownloadProgressEvent::downloading(
            "Descargando archivo en tu dispositivo...",
            Some(0.0),
            0,
            None,
        ),
    );

    let total_bytes = match stream_download_to_disk(
        &app,
        &client,
        &resolved_download_url,
        &dest_path,
        None,
        &control,
    )
    .await
    {
        Ok(bytes) => bytes,
        Err(e) => return Err(handle_download_err(&app, e)),
    };

    let final_path = dest_path.to_string_lossy().to_string();
    let final_name = dest_path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| format!("{safe_base_name}.{resolved_ext}"));

    let _ = app.emit(
        DOWNLOAD_PROGRESS_EVENT,
        DownloadProgressEvent::completed(
            format!("Archivo guardado correctamente: {final_name}"),
            final_path.clone(),
            final_name,
            total_bytes,
        ),
    );

    Ok(final_path)
}

#[tauri::command]
pub async fn get_video_info(
    url: String,
    video_id: Option<String>,
) -> Result<VideoMetadata, String> {
    let clean_url = url.trim();
    if clean_url.is_empty()
        || (!clean_url.starts_with("http://") && !clean_url.starts_with("https://"))
    {
        return Err("URL inválida".to_string());
    }

    fetch_video_metadata(clean_url, video_id.as_deref()).await
}

const ALLOWED_FORMATS: &[&str] = &["mp3", "720", "1080"];

fn normalize_format(raw: &str) -> Option<&'static str> {
    let trimmed = raw.trim();
    ALLOWED_FORMATS
        .iter()
        .copied()
        .find(|allowed| allowed.eq_ignore_ascii_case(trimmed))
}

fn emit_and_fail(app: &AppHandle, err: String) -> String {
    eprintln!("[downloader] Error: {err}");
    let _ = app.emit(DOWNLOAD_PROGRESS_EVENT, DownloadProgressEvent::error(&err));
    err
}

#[tauri::command]
pub async fn start_download(
    app: AppHandle,
    control: State<'_, DownloadControl>,
    url: String,
    format: String,
    custom_filename: Option<String>,
) -> Result<String, String> {
    control.reset();
    let clean_url = url.trim().to_string();

    if clean_url.is_empty()
        || (!clean_url.starts_with("http://") && !clean_url.starts_with("https://"))
    {
        return Err(emit_and_fail(
            &app,
            "Ingresa una URL de YouTube válida (debe iniciar con http:// o https://).".to_string(),
        ));
    }

    let clean_format = match normalize_format(&format) {
        Some(valid) => valid,
        None => {
            return Err(emit_and_fail(
                &app,
                format!(
                    "Formato no soportado: '{}'. Usa mp3, 720 o 1080.",
                    format.trim()
                ),
            ));
        }
    };

    let _ = app.emit(
        DOWNLOAD_PROGRESS_EVENT,
        DownloadProgressEvent::starting("Iniciando solicitud con RapidAPI..."),
    );

    let api_key = match load_api_key() {
        Ok(k) => k,
        Err(e) => return Err(emit_and_fail(&app, e)),
    };

    let client = match build_http_client() {
        Ok(c) => c,
        Err(e) => return Err(emit_and_fail(&app, e)),
    };

    // Paso 1: Iniciar conversión en RapidAPI
    let start_res = tokio::select! {
        _ = control.wait_for_cancel() => {
            return Err(handle_download_err(&app, DOWNLOAD_CANCELLED_ERR.to_string()));
        }
        res = initiate_conversion(&client, &api_key, &clean_url, clean_format) => {
            match res {
                Ok(r) => r,
                Err(e) => return Err(emit_and_fail(&app, e)),
            }
        }
    };

    let _ = app.emit(
        DOWNLOAD_PROGRESS_EVENT,
        DownloadProgressEvent::converting(
            "Conversión iniciada. Esperando que el servidor procese el archivo...",
            Some(5.0),
        ),
    );

    // Paso 2: Polling cada 2.5s hasta obtener download_url
    let ready_res = match poll_conversion_progress(&app, &client, &api_key, &start_res.id, &control).await {
        Ok(res) => res,
        Err(e) => return Err(handle_download_err(&app, e)),
    };

    // Paso 3: Resolver carpeta de Descargas y nombre de archivo sanitizado
    let download_dir = match app.path().download_dir() {
        Ok(dir) => dir,
        Err(e) => {
            return Err(emit_and_fail(
                &app,
                format!("No se pudo obtener la carpeta de Descargas del sistema: {e}"),
            ));
        }
    };

    if let Err(e) = tokio::fs::create_dir_all(&download_dir).await {
        return Err(emit_and_fail(
            &app,
            format!("No se pudo preparar la carpeta de Descargas: {e}"),
        ));
    }

    let raw_name = custom_filename
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or(ready_res.title.as_deref())
        .or(start_res.title.as_deref())
        .unwrap_or("youtube_download");

    let safe_base_name = sanitize_filename(raw_name);
    let extension = extension_for_format(clean_format);
    let dest_path = resolve_unique_path(&download_dir, &safe_base_name, extension);

    let _ = app.emit(
        DOWNLOAD_PROGRESS_EVENT,
        DownloadProgressEvent::downloading("Descargando archivo en tu dispositivo...", Some(0.0), 0, None),
    );

    let total_bytes = match stream_download_to_disk(
        &app,
        &client,
        &ready_res.download_url,
        &dest_path,
        None,
        &control,
    )
    .await
    {
        Ok(bytes) => bytes,
        Err(e) => return Err(handle_download_err(&app, e)),
    };

    let final_path = dest_path.to_string_lossy().to_string();
    let final_name = dest_path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| format!("{safe_base_name}.{extension}"));

    let _ = app.emit(
        DOWNLOAD_PROGRESS_EVENT,
        DownloadProgressEvent::completed(
            format!("Archivo guardado correctamente: {final_name}"),
            final_path.clone(),
            final_name,
            total_bytes,
        ),
    );

    Ok(final_path)
}
