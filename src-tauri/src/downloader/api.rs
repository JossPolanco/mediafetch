use std::path::{Path, PathBuf};
use std::time::Duration;

use reqwest::header::{HeaderMap, HeaderValue};
use reqwest::Client;
use tauri::{AppHandle, Emitter};

use crate::downloader::control::{DownloadControl, DOWNLOAD_CANCELLED_ERR};
use crate::downloader::models::{
    validate_trim_range, DownloadOptions, DownloadProgressEvent, ProgressResponse,
    StartConversionResponse, VideoMetadata, DOWNLOAD_PROGRESS_EVENT,
};

const OEMBED_ENDPOINT: &str = "https://www.youtube.com/oembed";

#[derive(Debug, serde::Deserialize)]
struct OEmbedResponse {
    title: Option<String>,
    author_name: Option<String>,
    thumbnail_url: Option<String>,
}

fn extract_duration_seconds_from_html(html: &str) -> Option<u64> {
    let needle = "\"lengthSeconds\":\"";
    let start = html.find(needle)? + needle.len();
    let rest = &html[start..];
    let end = rest.find('"')?;
    let raw = &rest[..end];
    let secs = raw.parse::<u64>().ok()?;
    if secs > 0 { Some(secs) } else { None }
}

async fn fetch_duration_seconds(client: &Client, video_id: &str) -> Option<u64> {
    let watch_url = format!("https://www.youtube.com/watch?v={video_id}");
    let response = client
        .get(&watch_url)
        .timeout(Duration::from_secs(4))
        .header(
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36",
        )
        .header("Accept-Language", "es-ES,es;q=0.9,en;q=0.8")
        .send()
        .await
        .ok()?;

    if !response.status().is_success() {
        return None;
    }

    let html = response.text().await.ok()?;
    extract_duration_seconds_from_html(&html)
}

/// GETS THE VIDEO TITLE, CHANNEL, THUMBNAIL, AND DURATION WITHOUT USING RAPIDAPI QUOTA.
pub async fn fetch_video_metadata(
    url: &str,
    video_id: Option<&str>,
) -> Result<VideoMetadata, String> {
    let client = Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(7))
        .build()
        .map_err(|e| format!("No se pudo inicializar cliente HTTP: {e}"))?;

    let oembed_fut = async {
        let resp = client
            .get(OEMBED_ENDPOINT)
            .query(&[("url", url), ("format", "json")])
            .send()
            .await
            .map_err(|e| format!("Error consultando metadatos: {e}"))?;

        if !resp.status().is_success() {
            return Err(format!("No se encontraron metadatos (HTTP {})", resp.status()));
        }

        resp.json::<OEmbedResponse>()
            .await
            .map_err(|e| format!("Error leyendo metadatos: {e}"))
    };

    let duration_fut = async {
        match video_id {
            Some(id) if !id.trim().is_empty() => fetch_duration_seconds(&client, id.trim()).await,
            _ => None,
        }
    };

    let (oembed_res, duration_seconds) = tokio::join!(oembed_fut, duration_fut);
    let oembed = oembed_res?;

    let title = oembed
        .title
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .ok_or_else(|| "El video no devolvió título.".to_string())?;

    let channel = oembed
        .author_name
        .map(|a| a.trim().to_string())
        .filter(|a| !a.is_empty());

    let thumbnail_url = oembed
        .thumbnail_url
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty());

    Ok(VideoMetadata {
        title,
        channel,
        duration_seconds,
        thumbnail_url,
    })
}

pub const RAPID_API_HOST: &str = "youtube-info-download-api.p.rapidapi.com";
const DOWNLOAD_ENDPOINT: &str = "https://youtube-info-download-api.p.rapidapi.com/ajax/download.php";
const PROGRESS_ENDPOINT: &str = "https://youtube-info-download-api.p.rapidapi.com/api/progress";

const POLL_INTERVAL_MS: u64 = 2500;
const MAX_POLL_ATTEMPTS: usize = 60; // ABOUT 150 SECONDS TOTAL WAIT TIME

#[derive(Debug)]
pub struct ConversionStartResult {
    pub id: String,
    pub title: Option<String>,
}

#[derive(Debug)]
pub struct ConversionReadyResult {
    pub download_url: String,
    pub title: Option<String>,
}

fn extract_http_error_detail(body_text: &str) -> String {
    if let Ok(json) = serde_json::from_str::<serde_json::Value>(body_text) {
        if let Some(msg) = json.get("message").and_then(serde_json::Value::as_str) {
            let trimmed = msg.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
        if let Some(err) = json.get("error").and_then(serde_json::Value::as_str) {
            let trimmed = err.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
    }

    let trimmed = body_text.trim();
    if trimmed.is_empty() {
        String::new()
    } else {
        trimmed.chars().take(200).collect()
    }
}

/// LOADS THE .ENV FILE AND REPLACES OLD VALUES SO CHANGES IN .ENV WORK IMMEDIATELY.
fn load_dotenv_file() {
    if let Ok(path) = dotenvy::dotenv_override() {
        println!("[downloader] .env cargado desde: {}", path.display());
        return;
    }

    let manifest_parent_env: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.env");
    if manifest_parent_env.exists() {
        if let Ok(()) = dotenvy::from_path_override(&manifest_parent_env) {
            println!(
                "[downloader] .env cargado desde CARGO_MANIFEST_DIR: {}",
                manifest_parent_env.display()
            );
            return;
        }
    }

    println!("[downloader] No se encontró archivo .env; usando variables de entorno del sistema.");
}

/// READS THE RAPIDAPI KEY FROM ENVIRONMENT VARIABLES OR THE .ENV FILE.
/// IF IT IS NOT AVAILABLE AT RUNTIME (FOR EXAMPLE ON ANDROID), IT USES THE KEY SAVED DURING BUILD.
#[allow(dead_code)]
pub fn load_api_key() -> Result<String, String> {
    load_dotenv_file();

    let runtime_key = std::env::var("RAPID_YOUTUBE_DOWNLOADER_KEY")
        .ok()
        .map(|k| k.trim().trim_matches('"').trim_matches('\'').to_string())
        .filter(|k| !k.is_empty());

    if let Some(key) = runtime_key {
        return Ok(key);
    }

    if let Some(bundled) = option_env!("BUNDLED_RAPID_YOUTUBE_DOWNLOADER_KEY") {
        let trimmed = bundled.trim().trim_matches('"').trim_matches('\'');
        if !trimmed.is_empty() {
            return Ok(trimmed.to_string());
        }
    }

    Err(
        "No se encontró la variable de entorno RAPID_YOUTUBE_DOWNLOADER_KEY. Configúrala en tu archivo .env antes de compilar."
            .to_string(),
    )
}

fn mask_api_key_preview(api_key: &str) -> String {
    let prefix: String = api_key.chars().take(5).collect();
    format!("{prefix}... (len={})", api_key.len())
}

pub fn build_http_client() -> Result<Client, String> {
    Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(300))
        .build()
        .map_err(|e| format!("No se pudo inicializar el cliente HTTP: {e}"))
}

fn build_rapidapi_headers(api_key: &str) -> Result<HeaderMap, String> {
    let mut headers = HeaderMap::new();

    let key_header = HeaderValue::from_str(api_key)
        .map_err(|e| format!("La API Key contiene caracteres inválidos para un header HTTP: {e}"))?;
    let host_header = HeaderValue::from_static(RAPID_API_HOST);

    headers.insert("x-rapidapi-key", key_header);
    headers.insert("x-rapidapi-host", host_header);

    Ok(headers)
}

/// BUILDS THE QUERY PARAMETERS SENT TO RAPIDAPI /AJAX/DOWNLOAD.PHP, INCLUDING OPTIONAL QUALITY,
/// TRIMMING (IN SECONDS), AUDIO LANGUAGE, EXTRA INFO, AND EXTENDED DURATION FLAGS.
fn build_rapidapi_download_query(
    url: &str,
    format: &str,
    options: Option<&DownloadOptions>,
) -> Result<Vec<(String, String)>, String> {
    let mut query: Vec<(String, String)> = vec![
        ("url".to_string(), url.to_string()),
        ("format".to_string(), format.to_string()),
    ];

    let Some(opts) = options else {
        return Ok(query);
    };

    if format.eq_ignore_ascii_case("mp3") {
        if let Some(kbps) = opts.audio_quality {
            let clamped = kbps.clamp(64, 320);
            query.push(("audio_quality".to_string(), clamped.to_string()));
        }
    }

    let (start_secs, end_secs) =
        validate_trim_range(opts.start_time.as_deref(), opts.end_time.as_deref())?;
    if let Some(start) = start_secs {
        query.push(("start_time".to_string(), (start.floor() as u64).to_string()));
    }
    if let Some(end) = end_secs {
        query.push(("end_time".to_string(), (end.ceil() as u64).to_string()));
    }

    if let Some(lang) = opts
        .audio_language
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        query.push(("audio_language".to_string(), lang.to_ascii_lowercase()));
    }

    if opts.add_info == Some(true) {
        query.push(("add_info".to_string(), "1".to_string()));
    }

    if opts.allow_extended_duration == Some(true) {
        query.push(("allow_extended_duration".to_string(), "1".to_string()));
    }

    Ok(query)
}

/// STEP 1: ASKS RAPIDAPI TO START CONVERTING THE VIDEO OR AUDIO AND RETURNS THE JOB ID.
pub async fn initiate_conversion(
    client: &Client,
    api_key: &str,
    url: &str,
    format: &str,
    options: Option<&DownloadOptions>,
) -> Result<ConversionStartResult, String> {
    let headers = build_rapidapi_headers(api_key)?;
    let query_params = build_rapidapi_download_query(url, format, options)?;

    let request = client
        .get(DOWNLOAD_ENDPOINT)
        .headers(headers)
        .query(&query_params)
        .build()
        .map_err(|e| format!("Error construyendo la petición de descarga: {e}"))?;

    println!(
        "[downloader][DEBUG] GET {} | x-rapidapi-host: {} | x-rapidapi-key: {}",
        request.url(),
        RAPID_API_HOST,
        mask_api_key_preview(api_key)
    );

    let response = client
        .execute(request)
        .await
        .map_err(|e| format!("Error de red al iniciar conversión en RapidAPI: {e}"))?;

    let status = response.status();
    let body_text = response
        .text()
        .await
        .map_err(|e| format!("No se pudo leer la respuesta de /ajax/download.php: {e}"))?;

    println!("[downloader] Respuesta /ajax/download.php (HTTP {status}): {body_text}");

    if !status.is_success() {
        let detail = extract_http_error_detail(&body_text);
        return if detail.is_empty() {
            Err(format!(
                "RapidAPI respondió con error HTTP {status} al iniciar la conversión."
            ))
        } else {
            Err(format!(
                "RapidAPI respondió con error HTTP {status}: {detail}"
            ))
        };
    }

    let parsed: StartConversionResponse = serde_json::from_str(&body_text).map_err(|e| {
        format!("No se pudo interpretar el JSON de /ajax/download.php: {e}. Respuesta: {body_text}")
    })?;

    let id = parsed.extract_id().ok_or_else(|| {
        let api_msg = parsed
            .extract_error_message()
            .unwrap_or_else(|| "La API no devolvió un campo 'id' válido.".to_string());
        format!("No se pudo iniciar la conversión: {api_msg}")
    })?;

    Ok(ConversionStartResult {
        id,
        title: parsed.extract_title(),
    })
}

/// STEP 2: CHECKS /API/PROGRESS?ID={ID} EVERY 2.5 SECONDS UNTIL THE DOWNLOAD LINK IS READY.
pub async fn poll_conversion_progress(
    app: &AppHandle,
    client: &Client,
    api_key: &str,
    job_id: &str,
    control: &DownloadControl,
) -> Result<ConversionReadyResult, String> {
    let headers = build_rapidapi_headers(api_key)?;

    for attempt in 1..=MAX_POLL_ATTEMPTS {
        if control.is_cancelled() {
            return Err(DOWNLOAD_CANCELLED_ERR.to_string());
        }

        let request = client
            .get(PROGRESS_ENDPOINT)
            .headers(headers.clone())
            .query(&[("id", job_id)])
            .build()
            .map_err(|e| format!("Error construyendo petición de progreso: {e}"))?;

        if attempt == 1 {
            println!(
                "[downloader][DEBUG] GET {} | x-rapidapi-host: {} | x-rapidapi-key: {}",
                request.url(),
                RAPID_API_HOST,
                mask_api_key_preview(api_key)
            );
        }

        let response = tokio::select! {
            _ = control.wait_for_cancel() => return Err(DOWNLOAD_CANCELLED_ERR.to_string()),
            res = client.execute(request) => {
                res.map_err(|e| format!("Error de red consultando progreso (intento {attempt}): {e}"))?
            }
        };

        let status = response.status();
        let body_text = response
            .text()
            .await
            .map_err(|e| format!("Error leyendo respuesta de progreso: {e}"))?;

        println!(
            "[downloader] Polling #{attempt}/{MAX_POLL_ATTEMPTS} (HTTP {status}): {body_text}"
        );

        if !status.is_success() {
            let detail = extract_http_error_detail(&body_text);
            return if detail.is_empty() {
                Err(format!(
                    "RapidAPI respondió con HTTP {status} al consultar el progreso."
                ))
            } else {
                Err(format!(
                    "RapidAPI respondió con HTTP {status} al consultar el progreso: {detail}"
                ))
            };
        }

        let parsed: ProgressResponse = serde_json::from_str(&body_text).map_err(|e| {
            format!("No se pudo interpretar el JSON de progreso: {e}. Respuesta: {body_text}")
        })?;

        if parsed.is_failed() {
            let reason = parsed
                .status_text()
                .unwrap_or_else(|| "La API reportó un fallo durante la conversión.".to_string());
            return Err(reason);
        }

        if parsed.is_completed() {
            if let Some(download_url) = parsed.extract_download_url() {
                let _ = app.emit(
                    DOWNLOAD_PROGRESS_EVENT,
                    DownloadProgressEvent::converting(
                        "Conversión finalizada. Preparando descarga...",
                        Some(100.0),
                    ),
                );

                return Ok(ConversionReadyResult {
                    download_url,
                    title: parsed.title,
                });
            }
        }

        let pct = parsed.normalized_progress();
        let status_detail = parsed
            .status_text()
            .unwrap_or_else(|| "Procesando archivo en el servidor...".to_string());
        let message = match pct {
            Some(p) => format!("Convirtiendo ({p:.0}%): {status_detail}"),
            None => format!("Convirtiendo (intento {attempt}/{MAX_POLL_ATTEMPTS}): {status_detail}"),
        };

        let _ = app.emit(
            DOWNLOAD_PROGRESS_EVENT,
            DownloadProgressEvent::converting(message, pct),
        );

        control
            .sleep_or_cancel(Duration::from_millis(POLL_INTERVAL_MS))
            .await
            .map_err(ToString::to_string)?;
    }

    Err(format!(
        "Tiempo de espera agotado tras {MAX_POLL_ATTEMPTS} intentos esperando la conversión."
    ))
}
