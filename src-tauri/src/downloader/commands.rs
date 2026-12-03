use tauri::{AppHandle, Emitter, Manager, State};

use crate::downloader::api::{
    build_http_client, fetch_video_metadata, initiate_conversion, poll_conversion_progress,
};
use crate::downloader::control::{DownloadControl, DOWNLOAD_CANCELLED_ERR};
#[cfg(desktop)]
use crate::downloader::desktop_downloader::{
    download_with_ytdlp, extract_metadata, extract_playlist_info, send_desktop_notification,
    DesktopDownloadRequest,
};
use crate::downloader::filesystem::{
    extension_for_format, resolve_unique_path, sanitize_filename, stream_download_to_disk,
};
use crate::downloader::metadata_tags::{fetch_cover_art, write_mp3_id3_tags};
use crate::downloader::models::{
    DownloadOptions, DownloadProgressEvent, PlaylistInfo, VideoMetadata, YouTubeSearchItem,
    DOWNLOAD_PROGRESS_EVENT,
};
use crate::downloader::settings::{
    resolve_web_api_key, resolve_youtube_api_key, AppSettingsState, AppSettingsView,
    SaveSettingsPayload,
};
use crate::downloader::web_api::{fetch_web_media, WebMediaInfo};
use crate::downloader::youtube_search::{fetch_youtube_playlist_direct, search_youtube};

/// RETURNS CURRENT APP SETTINGS AND WHETHER BUNDLED RAPIDAPI KEYS ARE ACTIVE.
#[tauri::command]
pub fn get_app_settings(settings: State<'_, AppSettingsState>) -> AppSettingsView {
    settings.build_view()
}

/// SAVES USER PREFERENCES AND MANUAL RAPIDAPI KEYS TO SETTINGS.JSON.
#[tauri::command]
pub fn save_app_settings(
    app: AppHandle,
    settings: State<'_, AppSettingsState>,
    payload: SaveSettingsPayload,
) -> Result<AppSettingsView, String> {
    settings.save_to_app(&app, payload)?;
    Ok(settings.build_view())
}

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

#[cfg(desktop)]
fn is_youtube_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.contains("youtube.com") || lower.contains("youtu.be")
}

/// BUILDS A CLEAR ERROR MESSAGE WHEN BOTH THE LOCAL ENGINE (YT-DLP) AND THE BACKUP SERVICE (RAPIDAPI) FAIL.
/// IT ALSO EXPLAINS IF THE WEBSITE IS NOT ALLOWED OR IF THE RAPIDAPI KEY IS MISSING.
#[cfg(desktop)]
fn compose_desktop_fallback_error(url: &str, ytdlp_err: &str, rapidapi_err: &str) -> String {
    let rapid_lower = rapidapi_err.to_ascii_lowercase();

    let rapid_reason = if rapid_lower.contains("rapid_youtube_downloader_key")
        || rapid_lower.contains("api key")
        || rapid_lower.contains("no está configurada")
    {
        "No disponible porque la API Key de RapidAPI no está configurada.".to_string()
    } else if rapid_lower.contains("no se encontró un archivo descargable")
        || rapid_lower.contains("unsupported")
        || rapid_lower.contains("not supported")
        || rapid_lower.contains("forbidden")
        || rapid_lower.contains("403")
        || rapid_lower.contains("400")
        || rapid_lower.contains("422")
        || rapid_lower.contains("not allowed")
        || rapid_lower.contains("adult")
        || rapid_lower.contains("nsfw")
    {
        format!(
            "Este sitio o enlace no está permitido o no es compatible con RapidAPI ({rapidapi_err})."
        )
    } else {
        rapidapi_err.to_string()
    };

    format!(
        "No se pudo completar la operación para este enlace ({url}).\n• Motor local (yt-dlp): {ytdlp_err}\n• Respaldo (RapidAPI): {rapid_reason}"
    )
}

#[tauri::command]
pub async fn search_youtube_videos(
    settings: State<'_, AppSettingsState>,
    query: String,
    limit: Option<usize>,
) -> Result<Vec<YouTubeSearchItem>, String> {
    let web_key = resolve_web_api_key(&settings).ok();
    search_youtube(&query, limit, web_key.as_deref()).await
}

#[tauri::command]
pub async fn get_web_media_info(
    app: AppHandle,
    settings: State<'_, AppSettingsState>,
    url: String,
) -> Result<WebMediaInfo, String> {
    let clean_url = url.trim();
    if clean_url.is_empty()
        || (!clean_url.starts_with("http://") && !clean_url.starts_with("https://"))
    {
        return Err("Ingresa una URL válida (http:// o https://).".to_string());
    }

    #[cfg(desktop)]
    {
        match extract_metadata(&app, clean_url).await {
            Ok(meta) => {
                let quality = meta
                    .available_resolutions
                    .first()
                    .map(|height| format!("{height}p"));
                return Ok(WebMediaInfo {
                    platform: meta.platform,
                    title: meta.title,
                    author: meta.channel,
                    duration_seconds: meta.duration_seconds,
                    thumbnail_url: meta.thumbnail_url,
                    download_url: meta.direct_url.unwrap_or_else(|| clean_url.to_string()),
                    extension: meta.default_extension,
                    quality,
                    available_resolutions: if meta.available_resolutions.is_empty() {
                        None
                    } else {
                        Some(meta.available_resolutions)
                    },
                });
            }
            Err(ytdlp_err) => {
                eprintln!(
                    "[desktop-downloader] yt-dlp falló al obtener metadatos ({clean_url}): {ytdlp_err}. Intentando respaldo RapidAPI..."
                );
                let rapid_res = async {
                    let api_key = resolve_web_api_key(&settings)?;
                    let client = build_http_client()?;
                    fetch_web_media(&client, &api_key, clean_url).await
                }
                .await;

                return match rapid_res {
                    Ok(info) => Ok(info),
                    Err(rapid_err) => Err(compose_desktop_fallback_error(
                        clean_url,
                        &ytdlp_err,
                        &rapid_err,
                    )),
                };
            }
        }
    }

    #[cfg(mobile)]
    {
        let _ = app;
        let api_key = resolve_web_api_key(&settings)?;
        let client = build_http_client()?;
        fetch_web_media(&client, &api_key, clean_url).await
    }
}

/// MERGES OPTIONAL STANDALONE START/END TRIM FIELDS WITH THE STRUCTURED OPTIONS OBJECT.
fn merge_download_options(
    options: Option<DownloadOptions>,
    start_time: Option<String>,
    end_time: Option<String>,
) -> DownloadOptions {
    let mut merged = options.unwrap_or_default();
    if merged.start_time.is_none() {
        merged.start_time = start_time;
    }
    if merged.end_time.is_none() {
        merged.end_time = end_time;
    }
    merged
}

/// APPLIES LOCAL ID3V2.3 METADATA TAGS AND OPTIONAL COVER ART TO AN MP3 FILE AFTER RAPIDAPI DOWNLOAD.
async fn apply_local_mp3_metadata_if_needed(
    client: &reqwest::Client,
    dest_path: &std::path::Path,
    options: Option<&DownloadOptions>,
) {
    let Some(opts) = options else {
        return;
    };

    let is_mp3 = dest_path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("mp3"));
    if !is_mp3 {
        return;
    }

    let tags = opts.metadata.as_ref().filter(|t| !t.is_empty());
    let cover = if opts.embed_thumbnail == Some(true) {
        if let Some(thumb_url) = opts
            .thumbnail_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            match fetch_cover_art(client, thumb_url).await {
                Ok(art) => Some(art),
                Err(e) => {
                    eprintln!("[downloader] Advertencia al descargar carátula MP3: {e}");
                    None
                }
            }
        } else {
            None
        }
    } else {
        None
    };

    if tags.is_none() && cover.is_none() {
        return;
    }

    if let Err(e) = write_mp3_id3_tags(dest_path, tags, cover.as_ref()).await {
        eprintln!("[downloader] Advertencia al escribir etiquetas ID3 en MP3: {e}");
    }
}

/// DOWNLOADS MEDIA FROM GENERAL WEBSITES USING RAPIDAPI (USED DIRECTLY ON ANDROID AND AS A BACKUP ON PC).
async fn download_web_via_rapidapi(
    app: &AppHandle,
    control: &DownloadControl,
    settings: &AppSettingsState,
    clean_url: &str,
    direct_url: Option<&str>,
    suggested_title: Option<&str>,
    extension: Option<&str>,
    custom_filename: Option<&str>,
    options: Option<&DownloadOptions>,
) -> Result<String, String> {
    let _ = app.emit(
        DOWNLOAD_PROGRESS_EVENT,
        DownloadProgressEvent::starting("Obteniendo enlace de descarga con RapidAPI..."),
    );

    let client = build_http_client()?;

    let (resolved_download_url, resolved_title, resolved_ext) = match direct_url
        .map(str::trim)
        .filter(|u| (u.starts_with("http://") || u.starts_with("https://")) && *u != clean_url)
    {
        Some(cached_url) => (
            cached_url.to_string(),
            suggested_title.map(ToString::to_string),
            extension
                .map(|e| e.trim().trim_start_matches('.').to_lowercase())
                .filter(|e| !e.is_empty())
                .unwrap_or_else(|| "mp4".to_string()),
        ),
        None => {
            let api_key = resolve_web_api_key(settings)?;
            let info = fetch_web_media(&client, &api_key, clean_url).await?;
            (info.download_url, Some(info.title), info.extension)
        }
    };

    let download_dir = app
        .path()
        .download_dir()
        .map_err(|e| format!("No se pudo obtener la carpeta de Descargas del sistema: {e}"))?;

    tokio::fs::create_dir_all(&download_dir)
        .await
        .map_err(|e| format!("No se pudo preparar la carpeta de Descargas: {e}"))?;

    let raw_name = custom_filename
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

    let total_bytes = stream_download_to_disk(
        app,
        &client,
        &resolved_download_url,
        &dest_path,
        None,
        control,
    )
    .await?;

    apply_local_mp3_metadata_if_needed(&client, &dest_path, options).await;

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
pub async fn start_web_download(
    app: AppHandle,
    control: State<'_, DownloadControl>,
    settings: State<'_, AppSettingsState>,
    url: String,
    direct_url: Option<String>,
    suggested_title: Option<String>,
    extension: Option<String>,
    custom_filename: Option<String>,
    format: Option<String>,
    start_time: Option<String>,
    end_time: Option<String>,
    options: Option<DownloadOptions>,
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

    let merged_options = merge_download_options(options, start_time, end_time);

    #[cfg(desktop)]
    {
        let requested_format = format
            .as_deref()
            .map(str::trim)
            .filter(|f| !f.is_empty())
            .unwrap_or("1080");

        let ytdlp_res = download_with_ytdlp(
            &app,
            &control,
            DesktopDownloadRequest {
                url: &clean_url,
                format: requested_format,
                custom_filename: custom_filename.as_deref(),
                suggested_title: suggested_title.as_deref(),
                audio_quality: merged_options.audio_quality,
                audio_language: merged_options.audio_language.as_deref(),
                start_time: merged_options.start_time.as_deref(),
                end_time: merged_options.end_time.as_deref(),
                metadata: merged_options.metadata.as_ref(),
                embed_thumbnail: merged_options.embed_thumbnail.unwrap_or(false),
                thumbnail_url: merged_options.thumbnail_url.as_deref(),
                subfolder: merged_options.subfolder.as_deref(),
            },
        )
        .await;

        match ytdlp_res {
            Ok(done) => return Ok(done.file_path),
            Err(err) if err == DOWNLOAD_CANCELLED_ERR => {
                return Err(handle_download_err(&app, err));
            }
            Err(ytdlp_err) => {
                eprintln!(
                    "[desktop-downloader] yt-dlp falló para '{clean_url}': {ytdlp_err}. Intentando respaldo RapidAPI..."
                );
                let _ = app.emit(
                    DOWNLOAD_PROGRESS_EVENT,
                    DownloadProgressEvent::starting(
                        "yt-dlp no pudo descargar este enlace. Intentando respaldo con RapidAPI...",
                    ),
                );

                match download_web_via_rapidapi(
                    &app,
                    &control,
                    &settings,
                    &clean_url,
                    direct_url.as_deref(),
                    suggested_title.as_deref(),
                    extension.as_deref(),
                    custom_filename.as_deref(),
                    Some(&merged_options),
                )
                .await
                {
                    Ok(path) => return Ok(path),
                    Err(err) if err == DOWNLOAD_CANCELLED_ERR => {
                        return Err(handle_download_err(&app, err));
                    }
                    Err(rapid_err) => {
                        let combined =
                            compose_desktop_fallback_error(&clean_url, &ytdlp_err, &rapid_err);
                        return Err(emit_and_fail(&app, combined));
                    }
                }
            }
        }
    }

    #[cfg(mobile)]
    {
        let _ = format;
        match download_web_via_rapidapi(
            &app,
            &control,
            &settings,
            &clean_url,
            direct_url.as_deref(),
            suggested_title.as_deref(),
            extension.as_deref(),
            custom_filename.as_deref(),
            Some(&merged_options),
        )
        .await
        {
            Ok(path) => Ok(path),
            Err(err) => Err(handle_download_err(&app, err)),
        }
    }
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

/// RETURNS THE REAL VIDEO RESOLUTIONS AVAILABLE FOR A URL ON DESKTOP (OR DEFAULT 1080/720 ON MOBILE).
#[tauri::command]
pub async fn get_available_resolutions(app: AppHandle, url: String) -> Result<Vec<u32>, String> {
    let clean_url = url.trim();
    if clean_url.is_empty()
        || (!clean_url.starts_with("http://") && !clean_url.starts_with("https://"))
    {
        return Err("URL inválida".to_string());
    }

    #[cfg(desktop)]
    {
        let meta = extract_metadata(&app, clean_url).await?;
        Ok(meta.available_resolutions)
    }

    #[cfg(mobile)]
    {
        let _ = app;
        Ok(vec![1080, 720])
    }
}

/// EXTRACTS THE TITLE AND VIDEO LIST OF A PLAYLIST (YT-DLP WITH DIRECT YOUTUBE FALLBACK ON PC, DIRECT YOUTUBE ON ANDROID).
#[tauri::command]
pub async fn get_playlist_info(app: AppHandle, url: String) -> Result<PlaylistInfo, String> {
    let clean_url = url.trim();
    if clean_url.is_empty()
        || (!clean_url.starts_with("http://") && !clean_url.starts_with("https://"))
    {
        return Err("Ingresa una URL de playlist válida (http:// o https://).".to_string());
    }

    #[cfg(desktop)]
    {
        match extract_playlist_info(&app, clean_url).await {
            Ok(info) => Ok(info),
            Err(ytdlp_err) => {
                if is_youtube_url(clean_url) {
                    if let Ok(direct_info) = fetch_youtube_playlist_direct(clean_url).await {
                        return Ok(direct_info);
                    }
                }
                Err(ytdlp_err)
            }
        }
    }

    #[cfg(mobile)]
    {
        let _ = app;
        fetch_youtube_playlist_direct(clean_url).await
    }
}

const ALLOWED_FORMATS: &[&str] = &["mp3", "720", "1080"];

fn normalize_rapidapi_format(raw: &str) -> Option<&'static str> {
    let trimmed = raw.trim();
    ALLOWED_FORMATS
        .iter()
        .copied()
        .find(|allowed| allowed.eq_ignore_ascii_case(trimmed))
}

fn emit_and_fail(app: &AppHandle, err: String) -> String {
    eprintln!("[downloader] Error: {err}");
    let _ = app.emit(DOWNLOAD_PROGRESS_EVENT, DownloadProgressEvent::error(&err));
    #[cfg(desktop)]
    {
        let summary: String = err.lines().next().unwrap_or(&err).chars().take(140).collect();
        send_desktop_notification(app, "Error en la descarga", &summary);
    }
    err
}

/// DOWNLOADS YOUTUBE VIDEOS USING RAPIDAPI (USED DIRECTLY ON ANDROID AND AS A BACKUP ON PC).
async fn download_youtube_via_rapidapi(
    app: &AppHandle,
    control: &DownloadControl,
    settings: &AppSettingsState,
    clean_url: &str,
    clean_format: &str,
    custom_filename: Option<&str>,
    options: Option<&DownloadOptions>,
) -> Result<String, String> {
    let _ = app.emit(
        DOWNLOAD_PROGRESS_EVENT,
        DownloadProgressEvent::starting("Iniciando solicitud con RapidAPI..."),
    );

    let api_key = resolve_youtube_api_key(settings)?;
    let client = build_http_client()?;

    // STEP 1: ASK RAPIDAPI TO START CONVERTING THE VIDEO
    let start_res = tokio::select! {
        _ = control.wait_for_cancel() => {
            return Err(DOWNLOAD_CANCELLED_ERR.to_string());
        }
        res = initiate_conversion(&client, &api_key, clean_url, clean_format, options) => {
            res?
        }
    };

    let _ = app.emit(
        DOWNLOAD_PROGRESS_EVENT,
        DownloadProgressEvent::converting(
            "Conversión iniciada. Esperando que el servidor procese el archivo...",
            Some(5.0),
        ),
    );

    // STEP 2: CHECK THE CONVERSION STATUS EVERY 2.5 SECONDS UNTIL THE DOWNLOAD LINK IS READY
    let ready_res = poll_conversion_progress(app, &client, &api_key, &start_res.id, control).await?;

    // STEP 3: FIND THE SYSTEM DOWNLOADS FOLDER AND CREATE A SAFE FILE NAME
    let download_dir = app
        .path()
        .download_dir()
        .map_err(|e| format!("No se pudo obtener la carpeta de Descargas del sistema: {e}"))?;

    tokio::fs::create_dir_all(&download_dir)
        .await
        .map_err(|e| format!("No se pudo preparar la carpeta de Descargas: {e}"))?;

    let raw_name = custom_filename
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
        DownloadProgressEvent::downloading(
            "Descargando archivo en tu dispositivo...",
            Some(0.0),
            0,
            None,
        ),
    );

    let total_bytes = stream_download_to_disk(
        app,
        &client,
        &ready_res.download_url,
        &dest_path,
        None,
        control,
    )
    .await?;

    apply_local_mp3_metadata_if_needed(&client, &dest_path, options).await;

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

#[tauri::command]
pub async fn start_download(
    app: AppHandle,
    control: State<'_, DownloadControl>,
    settings: State<'_, AppSettingsState>,
    url: String,
    format: String,
    custom_filename: Option<String>,
    start_time: Option<String>,
    end_time: Option<String>,
    options: Option<DownloadOptions>,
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

    let merged_options = merge_download_options(options, start_time, end_time);

    #[cfg(desktop)]
    {
        let ytdlp_res = download_with_ytdlp(
            &app,
            &control,
            DesktopDownloadRequest {
                url: &clean_url,
                format: format.trim(),
                custom_filename: custom_filename.as_deref(),
                suggested_title: None,
                audio_quality: merged_options.audio_quality,
                audio_language: merged_options.audio_language.as_deref(),
                start_time: merged_options.start_time.as_deref(),
                end_time: merged_options.end_time.as_deref(),
                metadata: merged_options.metadata.as_ref(),
                embed_thumbnail: merged_options.embed_thumbnail.unwrap_or(false),
                thumbnail_url: merged_options.thumbnail_url.as_deref(),
                subfolder: merged_options.subfolder.as_deref(),
            },
        )
        .await;

        match ytdlp_res {
            Ok(done) => return Ok(done.file_path),
            Err(err) if err == DOWNLOAD_CANCELLED_ERR => {
                return Err(handle_download_err(&app, err));
            }
            Err(ytdlp_err) => {
                eprintln!(
                    "[desktop-downloader] yt-dlp falló para '{clean_url}': {ytdlp_err}. Intentando respaldo RapidAPI..."
                );
                let _ = app.emit(
                    DOWNLOAD_PROGRESS_EVENT,
                    DownloadProgressEvent::starting(
                        "yt-dlp no pudo descargar este enlace. Intentando respaldo con RapidAPI...",
                    ),
                );

                let fallback_res = if is_youtube_url(&clean_url) {
                    let rapid_format = normalize_rapidapi_format(&format).unwrap_or("1080");
                    download_youtube_via_rapidapi(
                        &app,
                        &control,
                        &settings,
                        &clean_url,
                        rapid_format,
                        custom_filename.as_deref(),
                        Some(&merged_options),
                    )
                    .await
                } else {
                    download_web_via_rapidapi(
                        &app,
                        &control,
                        &settings,
                        &clean_url,
                        None,
                        None,
                        None,
                        custom_filename.as_deref(),
                        Some(&merged_options),
                    )
                    .await
                };

                match fallback_res {
                    Ok(path) => return Ok(path),
                    Err(err) if err == DOWNLOAD_CANCELLED_ERR => {
                        return Err(handle_download_err(&app, err));
                    }
                    Err(rapid_err) => {
                        let combined =
                            compose_desktop_fallback_error(&clean_url, &ytdlp_err, &rapid_err);
                        return Err(emit_and_fail(&app, combined));
                    }
                }
            }
        }
    }

    #[cfg(mobile)]
    {
        let clean_format = match normalize_rapidapi_format(&format) {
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

        match download_youtube_via_rapidapi(
            &app,
            &control,
            &settings,
            &clean_url,
            clean_format,
            custom_filename.as_deref(),
            Some(&merged_options),
        )
        .await
        {
            Ok(path) => Ok(path),
            Err(err) => Err(handle_download_err(&app, err)),
        }
    }
}
