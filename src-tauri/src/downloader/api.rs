use std::path::{Path, PathBuf};
use std::time::Duration;

use reqwest::header::{HeaderMap, HeaderValue};
use reqwest::Client;
use tauri::{AppHandle, Emitter};
use tokio::time::sleep;

use crate::downloader::models::{
    DownloadProgressEvent, ProgressResponse, StartConversionResponse, DOWNLOAD_PROGRESS_EVENT,
};

pub const RAPID_API_HOST: &str = "youtube-info-download-api.p.rapidapi.com";
const DOWNLOAD_ENDPOINT: &str = "https://youtube-info-download-api.p.rapidapi.com/ajax/download.php";
const PROGRESS_ENDPOINT: &str = "https://youtube-info-download-api.p.rapidapi.com/api/progress";

const POLL_INTERVAL_MS: u64 = 2500;
const MAX_POLL_ATTEMPTS: usize = 60; // ~150 segundos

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

/// Carga `.env` sobrescribiendo variables previas para que cambios en `.env` se reflejen al instante.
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

/// Lee la API Key desde variables de entorno (cargando `.env` si existe).
/// Soporta `RAPID_API_KEY` y el alias `RAPPID_API_KEY`.
pub fn load_api_key() -> Result<String, String> {
    load_dotenv_file();

    let key = std::env::var("RAPID_API_KEY")
        .or_else(|_| std::env::var("RAPPID_API_KEY"))
        .map_err(|_| {
            "No se encontró la variable de entorno RAPID_API_KEY. Configúrala en tu archivo .env."
                .to_string()
        })?;

    let trimmed = key.trim().trim_matches('"').to_string();
    if trimmed.is_empty() {
        return Err("La variable de entorno RAPID_API_KEY está vacía.".to_string());
    }

    Ok(trimmed)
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

/// Paso 1: Solicita a RapidAPI iniciar la conversión del video/audio y devuelve el `id`.
pub async fn initiate_conversion(
    client: &Client,
    api_key: &str,
    url: &str,
    format: &str,
) -> Result<ConversionStartResult, String> {
    let headers = build_rapidapi_headers(api_key)?;

    let request = client
        .get(DOWNLOAD_ENDPOINT)
        .headers(headers)
        .query(&[("url", url), ("format", format)])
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

/// Paso 2: Realiza polling cada 2.5s a `/api/progress?id={id}` hasta obtener `download_url`.
pub async fn poll_conversion_progress(
    app: &AppHandle,
    client: &Client,
    api_key: &str,
    job_id: &str,
) -> Result<ConversionReadyResult, String> {
    let headers = build_rapidapi_headers(api_key)?;

    for attempt in 1..=MAX_POLL_ATTEMPTS {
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

        let response = client
            .execute(request)
            .await
            .map_err(|e| format!("Error de red consultando progreso (intento {attempt}): {e}"))?;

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

        sleep(Duration::from_millis(POLL_INTERVAL_MS)).await;
    }

    Err(format!(
        "Tiempo de espera agotado tras {MAX_POLL_ATTEMPTS} intentos esperando la conversión."
    ))
}
