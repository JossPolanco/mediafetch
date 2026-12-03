//! LOCAL PERSISTENT SETTINGS STORE (SETTINGS.JSON) AND RAPIDAPI KEY RESOLVER.
//!
//! STORES USER PREFERENCES (THEME AND MANUAL RAPIDAPI KEYS) INSIDE THE APP CONFIG FOLDER
//! ON BOTH DESKTOP AND ANDROID, WHILE ALWAYS PRIORITIZING KEYS BUNDLED AT BUILD TIME.

use std::path::PathBuf;
use std::sync::RwLock;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

const SETTINGS_FILE_NAME: &str = "settings.json";

/// DATA STORED ON DISK IN SETTINGS.JSON.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersistedSettings {
    pub theme: Option<String>,
    pub youtube_api_key: Option<String>,
    pub web_api_key: Option<String>,
}

/// SAFE SETTINGS VIEW SENT TO REACT (NEVER EXPOSES BUILD-TIME OR .ENV SECRET KEYS).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettingsView {
    pub theme: String,
    pub youtube_api_key: String,
    pub web_api_key: String,
    pub has_bundled_youtube_key: bool,
    pub has_bundled_web_key: bool,
}

/// PAYLOAD RECEIVED FROM REACT WHEN THE USER SAVES PREFERENCES OR API KEYS.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveSettingsPayload {
    pub theme: Option<String>,
    pub youtube_api_key: Option<String>,
    pub web_api_key: Option<String>,
}

/// THREAD-SAFE IN-MEMORY CACHE OF THE USER'S SAVED SETTINGS SO DOWNLOAD COMMANDS CAN READ THEM FAST.
#[derive(Default)]
pub struct AppSettingsState {
    inner: RwLock<PersistedSettings>,
}

impl AppSettingsState {
    /// LOADS SETTINGS.JSON FROM THE APP CONFIG DIRECTORY WHEN THE APPLICATION STARTS.
    pub fn load_from_app(&self, app: &AppHandle) {
        let Some(path) = settings_file_path(app) else {
            return;
        };
        if let Ok(raw) = std::fs::read_to_string(&path) {
            if let Ok(parsed) = serde_json::from_str::<PersistedSettings>(&raw) {
                if let Ok(mut guard) = self.inner.write() {
                    *guard = parsed;
                }
            }
        }
    }

    /// RETURNS A SNAPSHOT OF THE CURRENTLY STORED USER SETTINGS.
    pub fn snapshot(&self) -> PersistedSettings {
        self.inner
            .read()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }

    /// UPDATES THE IN-MEMORY SETTINGS AND WRITES THEM TO SETTINGS.JSON ON DISK.
    pub fn save_to_app(
        &self,
        app: &AppHandle,
        payload: SaveSettingsPayload,
    ) -> Result<PersistedSettings, String> {
        let path = settings_file_path(app)
            .ok_or_else(|| "No se pudo resolver la carpeta de configuración de la app.".to_string())?;

        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| {
                format!("No se pudo crear la carpeta de configuración: {e}")
            })?;
        }

        let mut next = self.snapshot();
        if let Some(theme) = payload.theme {
            let clean = theme.trim().to_ascii_lowercase();
            if clean == "aurora" || clean == "dark" {
                next.theme = Some(clean);
            }
        }
        if let Some(yt_key) = payload.youtube_api_key {
            next.youtube_api_key = clean_key(&yt_key);
        }
        if let Some(web_key) = payload.web_api_key {
            next.web_api_key = clean_key(&web_key);
        }

        let serialized = serde_json::to_string_pretty(&next)
            .map_err(|e| format!("No se pudo serializar la configuración: {e}"))?;
        std::fs::write(&path, serialized)
            .map_err(|e| format!("No se pudo guardar settings.json: {e}"))?;

        if let Ok(mut guard) = self.inner.write() {
            *guard = next.clone();
        }

        Ok(next)
    }

    /// BUILDS THE SAFE SETTINGS VIEW FOR THE FRONTEND WITHOUT REVEALING BUNDLED KEYS.
    pub fn build_view(&self) -> AppSettingsView {
        let saved = self.snapshot();
        AppSettingsView {
            theme: saved.theme.unwrap_or_else(|| "aurora".to_string()),
            youtube_api_key: saved.youtube_api_key.unwrap_or_default(),
            web_api_key: saved.web_api_key.unwrap_or_default(),
            has_bundled_youtube_key: has_bundled_youtube_key(),
            has_bundled_web_key: has_bundled_web_key(),
        }
    }
}

/// RETURNS THE FULL PATH TO SETTINGS.JSON INSIDE THE APP CONFIG DIRECTORY.
fn settings_file_path(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|dir| dir.join(SETTINGS_FILE_NAME))
}

/// TRIMS WHITESPACE AND SURROUNDING QUOTES FROM AN API KEY STRING.
pub fn clean_key(raw: &str) -> Option<String> {
    let cleaned = raw.trim().trim_matches('"').trim_matches('\'').trim();
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned.to_string())
    }
}

/// READS AN ENVIRONMENT VARIABLE AFTER LOADING .ENV IF PRESENT.
fn read_env_key(var_name: &str) -> Option<String> {
    std::env::var(var_name).ok().and_then(|v| clean_key(&v))
}

/// CHECKS IF A YOUTUBE RAPIDAPI KEY IS PRESENT IN THE BUILD OR .ENV.
pub fn has_bundled_youtube_key() -> bool {
    option_env!("BUNDLED_RAPID_YOUTUBE_DOWNLOADER_KEY")
        .and_then(clean_key)
        .is_some()
        || read_env_key("RAPID_YOUTUBE_DOWNLOADER_KEY").is_some()
}

/// CHECKS IF A WEB RAPIDAPI KEY IS PRESENT IN THE BUILD OR .ENV.
pub fn has_bundled_web_key() -> bool {
    option_env!("BUNDLED_RAPID_WEB_DOWNLOADER_KEY")
        .and_then(clean_key)
        .is_some()
        || option_env!("BUNDLED_RAPID_YOUTUBE_DOWNLOADER_KEY")
            .and_then(clean_key)
            .is_some()
        || read_env_key("RAPID_WEB_DOWNLOADER_KEY").is_some()
        || read_env_key("RAPID_YOUTUBE_DOWNLOADER_KEY").is_some()
}

/// RESOLVES THE YOUTUBE RAPIDAPI KEY WITH PRIORITY:
/// 1) RUNTIME .ENV / ENV VAR -> 2) BUILD-TIME BUNDLED KEY -> 3) MANUAL KEY IN SETTINGS.JSON.
pub fn resolve_youtube_api_key(settings: &AppSettingsState) -> Result<String, String> {
    if let Some(env_key) = read_env_key("RAPID_YOUTUBE_DOWNLOADER_KEY") {
        return Ok(env_key);
    }

    if let Some(bundled) = option_env!("BUNDLED_RAPID_YOUTUBE_DOWNLOADER_KEY").and_then(clean_key) {
        return Ok(bundled);
    }

    if let Some(saved) = settings.snapshot().youtube_api_key.and_then(|k| clean_key(&k)) {
        return Ok(saved);
    }

    Err(
        "No hay una API Key de RapidAPI para YouTube configurada. Agrégala en la pestaña Ajustes."
            .to_string(),
    )
}

/// RESOLVES THE WEB RAPIDAPI KEY WITH PRIORITY:
/// 1) RUNTIME .ENV / ENV VAR -> 2) BUILD-TIME BUNDLED KEY -> 3) MANUAL KEY IN SETTINGS.JSON.
pub fn resolve_web_api_key(settings: &AppSettingsState) -> Result<String, String> {
    if let Some(env_key) = read_env_key("RAPID_WEB_DOWNLOADER_KEY")
        .or_else(|| read_env_key("RAPID_YOUTUBE_DOWNLOADER_KEY"))
    {
        return Ok(env_key);
    }

    if let Some(bundled) = option_env!("BUNDLED_RAPID_WEB_DOWNLOADER_KEY")
        .and_then(clean_key)
        .or_else(|| option_env!("BUNDLED_RAPID_YOUTUBE_DOWNLOADER_KEY").and_then(clean_key))
    {
        return Ok(bundled);
    }

    if let Some(saved) = settings.snapshot().web_api_key.and_then(|k| clean_key(&k)) {
        return Ok(saved);
    }

    Err(
        "No hay una API Key de RapidAPI para Web Downloader configurada. Agrégala en la pestaña Ajustes."
            .to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_quotes_and_spaces_from_api_keys() {
        assert_eq!(clean_key("  \"abc123\"  ").as_deref(), Some("abc123"));
        assert_eq!(clean_key("   "), None);
    }
}
