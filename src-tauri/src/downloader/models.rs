use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const DOWNLOAD_PROGRESS_EVENT: &str = "download-progress";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoMetadata {
    pub title: String,
    pub channel: Option<String>,
    pub duration_seconds: Option<u64>,
    pub thumbnail_url: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YouTubeSearchItem {
    pub video_id: String,
    pub url: String,
    pub title: String,
    pub channel: Option<String>,
    pub duration_text: Option<String>,
    pub thumbnail_url: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DownloadStage {
    Starting,
    Converting,
    Downloading,
    Paused,
    Completed,
    Cancelled,
    Error,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgressEvent {
    pub stage: DownloadStage,
    pub message: String,
    pub progress: Option<f64>,
    pub downloaded_bytes: Option<u64>,
    pub total_bytes: Option<u64>,
    pub file_path: Option<String>,
    pub file_name: Option<String>,
}

impl DownloadProgressEvent {
    pub fn starting(message: impl Into<String>) -> Self {
        Self {
            stage: DownloadStage::Starting,
            message: message.into(),
            progress: Some(0.0),
            downloaded_bytes: None,
            total_bytes: None,
            file_path: None,
            file_name: None,
        }
    }

    pub fn converting(message: impl Into<String>, progress: Option<f64>) -> Self {
        Self {
            stage: DownloadStage::Converting,
            message: message.into(),
            progress,
            downloaded_bytes: None,
            total_bytes: None,
            file_path: None,
            file_name: None,
        }
    }

    pub fn downloading(
        message: impl Into<String>,
        progress: Option<f64>,
        downloaded_bytes: u64,
        total_bytes: Option<u64>,
    ) -> Self {
        Self {
            stage: DownloadStage::Downloading,
            message: message.into(),
            progress,
            downloaded_bytes: Some(downloaded_bytes),
            total_bytes,
            file_path: None,
            file_name: None,
        }
    }

    pub fn paused(
        message: impl Into<String>,
        progress: Option<f64>,
        downloaded_bytes: u64,
        total_bytes: Option<u64>,
    ) -> Self {
        Self {
            stage: DownloadStage::Paused,
            message: message.into(),
            progress,
            downloaded_bytes: Some(downloaded_bytes),
            total_bytes,
            file_path: None,
            file_name: None,
        }
    }

    pub fn cancelled(message: impl Into<String>) -> Self {
        Self {
            stage: DownloadStage::Cancelled,
            message: message.into(),
            progress: None,
            downloaded_bytes: None,
            total_bytes: None,
            file_path: None,
            file_name: None,
        }
    }

    pub fn completed(
        message: impl Into<String>,
        file_path: String,
        file_name: String,
        total_bytes: u64,
    ) -> Self {
        Self {
            stage: DownloadStage::Completed,
            message: message.into(),
            progress: Some(100.0),
            downloaded_bytes: Some(total_bytes),
            total_bytes: Some(total_bytes),
            file_path: Some(file_path),
            file_name: Some(file_name),
        }
    }

    pub fn error(message: impl Into<String>) -> Self {
        Self {
            stage: DownloadStage::Error,
            message: message.into(),
            progress: None,
            downloaded_bytes: None,
            total_bytes: None,
            file_path: None,
            file_name: None,
        }
    }
}

/// Respuesta flexible de `/ajax/download.php` para soportar variaciones de la API.
#[derive(Debug, Deserialize)]
pub struct StartConversionResponse {
    pub id: Option<Value>,
    pub success: Option<Value>,
    pub title: Option<String>,
    pub info: Option<Value>,
    pub message: Option<String>,
    pub error: Option<Value>,
}

impl StartConversionResponse {
    pub fn extract_id(&self) -> Option<String> {
        match &self.id {
            Some(Value::String(s)) if !s.trim().is_empty() => Some(s.trim().to_string()),
            Some(Value::Number(n)) => Some(n.to_string()),
            _ => None,
        }
    }

    pub fn extract_title(&self) -> Option<String> {
        if let Some(title) = &self.title {
            let trimmed = title.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }

        self.info
            .as_ref()
            .and_then(|info| info.get("title"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
    }

    pub fn extract_error_message(&self) -> Option<String> {
        if let Some(msg) = &self.message {
            if !msg.trim().is_empty() {
                return Some(msg.trim().to_string());
            }
        }

        match &self.error {
            Some(Value::String(s)) if !s.trim().is_empty() => return Some(s.trim().to_string()),
            Some(Value::Bool(true)) => {
                return Some("La API reportó un error al iniciar la conversión.".to_string());
            }
            _ => {}
        }

        if matches!(&self.success, Some(Value::Bool(false))) {
            return Some("La API indicó que la solicitud no fue exitosa.".to_string());
        }

        None
    }
}

/// Respuesta flexible de `/api/progress?id={id}`.
#[derive(Debug, Deserialize)]
pub struct ProgressResponse {
    pub success: Option<Value>,
    pub progress: Option<Value>,
    pub download_url: Option<String>,
    #[serde(rename = "downloadUrl")]
    pub download_url_camel: Option<String>,
    pub text: Option<String>,
    pub message: Option<String>,
    pub title: Option<String>,
    pub error: Option<Value>,
}

impl ProgressResponse {
    pub fn extract_download_url(&self) -> Option<String> {
        self.download_url
            .as_deref()
            .or(self.download_url_camel.as_deref())
            .map(str::trim)
            .filter(|url| !url.is_empty() && (url.starts_with("http://") || url.starts_with("https://")))
            .map(ToString::to_string)
    }

    /// Normaliza el progreso reportado por la API a un porcentaje 0.0..=100.0.
    /// Muchas APIs de RapidAPI reportan `progress` en escala 0..=1000.
    pub fn normalized_progress(&self) -> Option<f64> {
        let raw = match &self.progress {
            Some(Value::Number(n)) => n.as_f64()?,
            Some(Value::String(s)) => s.trim().trim_end_matches('%').parse::<f64>().ok()?,
            _ => return None,
        };

        if raw < 0.0 {
            return Some(0.0);
        }

        let pct = if raw > 100.0 { raw / 10.0 } else { raw };
        Some(pct.clamp(0.0, 100.0))
    }

    pub fn is_completed(&self) -> bool {
        let has_url = self.extract_download_url().is_some();
        let success_flag = match &self.success {
            Some(Value::Number(n)) => n.as_i64() == Some(1),
            Some(Value::Bool(b)) => *b,
            Some(Value::String(s)) => s == "1" || s.eq_ignore_ascii_case("true"),
            _ => false,
        };

        has_url && (success_flag || self.normalized_progress().unwrap_or(0.0) >= 100.0 || self.success.is_none())
    }

    pub fn is_failed(&self) -> bool {
        if let Some(Value::Bool(true)) = self.error {
            return true;
        }
        if let Some(Value::String(s)) = &self.error {
            if !s.trim().is_empty() {
                return true;
            }
        }
        if let Some(text) = &self.text {
            let lower = text.to_lowercase();
            if lower.contains("error") || lower.contains("failed") {
                return true;
            }
        }
        false
    }

    pub fn status_text(&self) -> Option<String> {
        self.text
            .as_deref()
            .or(self.message.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
    }
}
