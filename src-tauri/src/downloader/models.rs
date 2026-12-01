use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const DOWNLOAD_PROGRESS_EVENT: &str = "download-progress";

/// OPTIONAL METADATA TAGS THAT THE USER CAN CUSTOMIZE FOR THE DOWNLOADED FILE.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaMetadataTags {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub track_number: Option<String>,
    pub year: Option<String>,
    pub genre: Option<String>,
}

impl MediaMetadataTags {
    /// RETURNS TRUE WHEN NO METADATA FIELDS WERE PROVIDED BY THE USER.
    pub fn is_empty(&self) -> bool {
        [
            self.title.as_deref(),
            self.artist.as_deref(),
            self.album.as_deref(),
            self.track_number.as_deref(),
            self.year.as_deref(),
            self.genre.as_deref(),
        ]
        .iter()
        .all(|val| val.map(str::trim).unwrap_or("").is_empty())
    }
}

/// OPTIONAL DOWNLOAD SETTINGS FOR BITRATE, TRIMMING, RAPIDAPI FLAGS, AND CUSTOM METADATA.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadOptions {
    /// MP3 BITRATE IN KBPS (64 TO 320, DEFAULT 320).
    pub audio_quality: Option<u16>,
    /// OPTIONAL START TIME TO TRIM THE OUTPUT (FOR EXAMPLE: "45", "0:45", OR "00:01:30").
    pub start_time: Option<String>,
    /// OPTIONAL END TIME TO TRIM THE OUTPUT (FOR EXAMPLE: "105", "1:45", OR "00:03:00").
    pub end_time: Option<String>,
    /// OPTIONAL AUDIO TRACK LANGUAGE FOR MULTI-LANGUAGE VIDEOS (FOR EXAMPLE: "EN", "ES", "DE").
    pub audio_language: Option<String>,
    /// IF TRUE, SENDS ADD_INFO=1 TO RAPIDAPI TO INCLUDE EXTRA VIDEO METADATA.
    pub add_info: Option<bool>,
    /// IF TRUE, SENDS ALLOW_EXTENDED_DURATION=1 TO RAPIDAPI TO ALLOW LONGER VIDEOS.
    pub allow_extended_duration: Option<bool>,
    /// OPTIONAL CUSTOM METADATA TAGS (TITLE, ARTIST, ALBUM, TRACK NUMBER, YEAR, GENRE).
    pub metadata: Option<MediaMetadataTags>,
    /// IF TRUE, EMBEDS THE VIDEO THUMBNAIL AS COVER ART INSIDE MP3 FILES.
    pub embed_thumbnail: Option<bool>,
    /// OPTIONAL THUMBNAIL IMAGE URL USED WHEN EMBEDDING MP3 COVER ART.
    pub thumbnail_url: Option<String>,
    /// OPTIONAL SUBFOLDER INSIDE DOWNLOADS (USED WHEN SAVING FULL PLAYLISTS).
    #[allow(dead_code)]
    pub subfolder: Option<String>,
}

/// ONE VIDEO ITEM INSIDE A YOUTUBE OR WEB PLAYLIST.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistEntry {
    pub id: String,
    pub url: String,
    pub title: String,
    pub channel: Option<String>,
    pub duration_seconds: Option<u64>,
    pub thumbnail_url: Option<String>,
}

/// METADATA AND VIDEO LIST EXTRACTED FROM A PLAYLIST URL ON DESKTOP.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistInfo {
    pub title: String,
    pub channel: Option<String>,
    pub entries: Vec<PlaylistEntry>,
}

/// CONVERTS A TIME STRING ("45", "0:45", "01:02:03") INTO TOTAL SECONDS AND VALIDATES ITS FORMAT.
pub fn parse_timestamp_to_seconds(raw: &str) -> Result<f64, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("El tiempo de recorte no puede estar vacío.".to_string());
    }

    let valid_chars = trimmed
        .chars()
        .all(|c| c.is_ascii_digit() || c == ':' || c == '.');
    if !valid_chars || !trimmed.chars().any(|c| c.is_ascii_digit()) {
        return Err(format!(
            "Formato de tiempo de recorte inválido: '{trimmed}'. Usa segundos (ej. 45) o MM:SS / HH:MM:SS (ej. 0:45)."
        ));
    }

    let parts: Vec<&str> = trimmed.split(':').collect();
    if parts.len() > 3 || parts.iter().any(|p| p.is_empty()) {
        return Err(format!(
            "Formato de tiempo de recorte inválido: '{trimmed}'. Usa segundos (ej. 45) o MM:SS / HH:MM:SS (ej. 0:45)."
        ));
    }

    let total_secs = match parts.as_slice() {
        [s] => s.parse::<f64>().map_err(|_| {
            format!("Tiempo de recorte inválido: '{trimmed}'.")
        })?,
        [m, s] => {
            let mins = m.parse::<u64>().map_err(|_| {
                format!("Minutos inválidos en el tiempo de recorte: '{trimmed}'.")
            })?;
            let secs = s.parse::<f64>().map_err(|_| {
                format!("Segundos inválidos en el tiempo de recorte: '{trimmed}'.")
            })?;
            (mins as f64) * 60.0 + secs
        }
        [h, m, s] => {
            let hours = h.parse::<u64>().map_err(|_| {
                format!("Horas inválidas en el tiempo de recorte: '{trimmed}'.")
            })?;
            let mins = m.parse::<u64>().map_err(|_| {
                format!("Minutos inválidos en el tiempo de recorte: '{trimmed}'.")
            })?;
            let secs = s.parse::<f64>().map_err(|_| {
                format!("Segundos inválidos en el tiempo de recorte: '{trimmed}'.")
            })?;
            (hours as f64) * 3600.0 + (mins as f64) * 60.0 + secs
        }
        _ => unreachable!(),
    };

    if !total_secs.is_finite() || total_secs < 0.0 {
        return Err(format!("Tiempo de recorte inválido: '{trimmed}'."));
    }

    Ok(total_secs)
}

/// VALIDATES AN OPTIONAL START/END TRIM PAIR AND RETURNS BOTH TIMES IN SECONDS.
pub fn validate_trim_range(
    start_time: Option<&str>,
    end_time: Option<&str>,
) -> Result<(Option<f64>, Option<f64>), String> {
    let start = start_time
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(parse_timestamp_to_seconds)
        .transpose()?;
    let end = end_time
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(parse_timestamp_to_seconds)
        .transpose()?;

    if let (Some(s), Some(e)) = (start, end) {
        if e <= s {
            return Err(
                "El tiempo de fin del recorte debe ser mayor que el tiempo de inicio.".to_string(),
            );
        }
    }

    Ok((start, end))
}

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

/// FLEXIBLE RESPONSE FROM /AJAX/DOWNLOAD.PHP TO HANDLE DIFFERENT RAPIDAPI FORMATS.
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

/// FLEXIBLE RESPONSE FROM /API/PROGRESS?ID={ID}.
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

    /// CONVERTS THE API PROGRESS VALUE INTO A PERCENTAGE FROM 0 TO 100.
    /// MANY RAPIDAPI SERVICES REPORT PROGRESS ON A 0 TO 1000 SCALE.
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
