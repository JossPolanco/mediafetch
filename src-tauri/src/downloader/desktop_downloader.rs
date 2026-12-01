//! LOCAL DOWNLOAD MODULE FOR DESKTOP COMPUTERS (WINDOWS, MACOS, LINUX).
//!
//! THIS CODE ONLY RUNS ON DESKTOP. IT USES THE YT-DLP AND FFMPEG TOOLS TO GET VIDEO DETAILS,
//! DOWNLOAD FILES WITH LIVE PROGRESS, CONVERT TO MP3 OR MP4, TRIM BY TIME, AND CANCEL SAFELY.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_shell::process::CommandEvent;
use tauri_plugin_shell::ShellExt;

use crate::downloader::api::build_http_client;
use crate::downloader::control::{DownloadControl, PauseOrCancel, DOWNLOAD_CANCELLED_ERR};
use crate::downloader::filesystem::{resolve_unique_path, sanitize_filename};
use crate::downloader::metadata_tags::{fetch_cover_art, write_mp3_id3_tags, CoverArt};
use crate::downloader::models::{
    validate_trim_range, DownloadProgressEvent, MediaMetadataTags, PlaylistEntry, PlaylistInfo,
    DOWNLOAD_PROGRESS_EVENT,
};
use crate::downloader::web_api::detect_platform_name;

/// BASE NAMES OF THE EXTERNAL TOOLS CONFIGURED IN TAURI.CONF.JSON.
pub const YT_DLP_SIDECAR: &str = "yt-dlp";
pub const FFMPEG_SIDECAR: &str = "ffmpeg";

const FINAL_PATH_MARKER: &str = "__FINAL_PATH__:";

/// VIDEO OR AUDIO DETAILS EXTRACTED BY RUNNING YT-DLP BEFORE DOWNLOADING.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopMediaMetadata {
    pub platform: String,
    pub title: String,
    pub channel: Option<String>,
    pub duration_seconds: Option<u64>,
    pub thumbnail_url: Option<String>,
    pub available_resolutions: Vec<u32>,
    pub direct_url: Option<String>,
    pub default_extension: String,
}

/// SETTINGS NEEDED TO START A LOCAL DESKTOP DOWNLOAD WITH YT-DLP AND FFMPEG.
#[derive(Debug, Clone)]
pub struct DesktopDownloadRequest<'a> {
    pub url: &'a str,
    /// REQUESTED FORMAT: "MP3", "720", "1080", "MP4", OR A VIDEO HEIGHT NUMBER LIKE "480".
    pub format: &'a str,
    pub custom_filename: Option<&'a str>,
    pub suggested_title: Option<&'a str>,
    /// OPTIONAL MP3 BITRATE IN KBPS (64 TO 320).
    pub audio_quality: Option<u16>,
    /// OPTIONAL PREFERRED AUDIO LANGUAGE FOR MULTI-LANGUAGE VIDEOS (FOR EXAMPLE: "ES", "EN").
    pub audio_language: Option<&'a str>,
    /// OPTIONAL START TIME TO TRIM THE VIDEO OR AUDIO (FOR EXAMPLE: "0:45" OR "00:01:30").
    pub start_time: Option<&'a str>,
    /// OPTIONAL END TIME TO TRIM THE VIDEO OR AUDIO (FOR EXAMPLE: "1:45" OR "00:03:00").
    pub end_time: Option<&'a str>,
    /// OPTIONAL CUSTOM METADATA TAGS (TITLE, ARTIST, ALBUM, TRACK NUMBER, YEAR, GENRE).
    pub metadata: Option<&'a MediaMetadataTags>,
    /// IF TRUE, EMBEDS THE VIDEO THUMBNAIL AS FRONT COVER ART INSIDE MP3 FILES.
    pub embed_thumbnail: bool,
    /// OPTIONAL THUMBNAIL URL OVERRIDE FOR MP3 COVER ART.
    pub thumbnail_url: Option<&'a str>,
    /// OPTIONAL SUBFOLDER INSIDE THE SYSTEM DOWNLOADS DIRECTORY (FOR PLAYLISTS).
    pub subfolder: Option<&'a str>,
}

/// INFORMATION ABOUT THE FINAL FILE AFTER A SUCCESSFUL YT-DLP DOWNLOAD.
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct DesktopDownloadResult {
    pub file_path: String,
    pub file_name: String,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, PartialEq)]
struct YtDlpProgressUpdate {
    percent: f64,
    speed: Option<String>,
    eta: Option<String>,
}

/// HOLDS LIVE PROGRESS VALUES REPORTED BY FFMPEG WHEN TRIMMING OR DOWNLOADING STREAMS.
#[derive(Debug, Default)]
struct FfmpegProgressState {
    out_time_secs: Option<f64>,
    total_size_bytes: Option<u64>,
    speed: Option<String>,
}

/// CALCULATES THE EXPECTED CLIP LENGTH IN SECONDS FROM VIDEO METADATA AND OPTIONAL TRIM TIMES.
fn compute_target_duration_secs(
    metadata_duration: Option<u64>,
    start_secs: Option<f64>,
    end_secs: Option<f64>,
) -> Option<f64> {
    let total = metadata_duration.map(|d| d as f64);
    let duration = match (start_secs, end_secs, total) {
        (Some(s), Some(e), _) => Some(e - s),
        (Some(s), None, Some(t)) => Some(t - s),
        (None, Some(e), _) => Some(e),
        (None, None, Some(t)) => Some(t),
        _ => None,
    };
    duration.filter(|&d| d.is_finite() && d > 0.0)
}

/// FORMATS A NUMBER OF SECONDS INTO MM:SS OR HH:MM:SS FOR PROGRESS LABELS.
fn format_progress_time(secs: f64) -> String {
    let total = secs.max(0.0).round() as u64;
    let hours = total / 3600;
    let minutes = (total % 3600) / 60;
    let seconds = total % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// RETURNS TRUE WHEN AN STDERR LINE IS A MACHINE-READABLE FFMPEG PROGRESS LINE.
fn is_ffmpeg_progress_line(line: &str) -> bool {
    const PREFIXES: &[&str] = &[
        "frame=",
        "fps=",
        "stream_",
        "bitrate=",
        "total_size=",
        "out_time_us=",
        "out_time_ms=",
        "out_time=",
        "dup_frames=",
        "drop_frames=",
        "speed=",
        "progress=",
    ];
    PREFIXES.iter().any(|prefix| line.starts_with(prefix))
}

impl FfmpegProgressState {
    /// UPDATES THE STATE FROM ONE FFMPEG -PROGRESS LINE AND RETURNS TRUE WHEN A BLOCK COMPLETES.
    fn feed_line(&mut self, line: &str) -> bool {
        let Some((key, raw_val)) = line.split_once('=') else {
            return false;
        };
        let val = raw_val.trim();

        match key.trim() {
            "out_time_us" => {
                if let Ok(us) = val.parse::<i64>() {
                    if us >= 0 {
                        self.out_time_secs = Some(us as f64 / 1_000_000.0);
                    }
                }
                false
            }
            "out_time" => {
                if self.out_time_secs.is_none() {
                    if let Ok(secs) = crate::downloader::models::parse_timestamp_to_seconds(val) {
                        self.out_time_secs = Some(secs);
                    }
                }
                false
            }
            "total_size" => {
                if let Ok(bytes) = val.parse::<u64>() {
                    self.total_size_bytes = Some(bytes);
                }
                false
            }
            "speed" => {
                if !val.is_empty() && !val.eq_ignore_ascii_case("n/a") {
                    self.speed = Some(val.to_string());
                }
                false
            }
            "progress" => val == "continue" || val == "end",
            _ => false,
        }
    }
}

/// FINDS THE FFMPEG PROGRAM NEXT TO THIS APP SO YT-DLP CAN MERGE VIDEO AND AUDIO.
fn resolve_ffmpeg_location() -> Option<PathBuf> {
    let exe_path = std::env::current_exe().ok()?;
    let exe_dir = exe_path.parent()?;
    let ffmpeg_name = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
    let candidate = exe_dir.join(ffmpeg_name);
    if candidate.exists() {
        return Some(candidate);
    }
    None
}

/// CREATES THE TRIM ARGUMENT FOR YT-DLP WHEN THE USER PROVIDES A START OR END TIME.
fn build_download_section_arg(
    start_time: Option<&str>,
    end_time: Option<&str>,
) -> Result<Option<String>, String> {
    let (start_secs, end_secs) = validate_trim_range(start_time, end_time)?;
    let start_clean = start_time.map(str::trim).filter(|s| !s.is_empty());
    let end_clean = end_time.map(str::trim).filter(|s| !s.is_empty());

    match (start_secs, end_secs) {
        (Some(_), Some(_)) => Ok(Some(format!(
            "*{}-{}",
            start_clean.unwrap_or("0:00"),
            end_clean.unwrap_or("inf")
        ))),
        (Some(_), None) => Ok(Some(format!("*{}-inf", start_clean.unwrap_or("0:00")))),
        (None, Some(_)) => Ok(Some(format!("*0:00-{}", end_clean.unwrap_or("inf")))),
        (None, None) => Ok(None),
    }
}

/// READS THE REQUESTED FORMAT AND RETURNS WHETHER IT IS MP3, THE MAX VIDEO HEIGHT, AND THE FILE EXTENSION.
fn resolve_format_spec(raw_format: &str) -> (bool, Option<u32>, &'static str) {
    let trimmed = raw_format.trim().to_ascii_lowercase();
    if trimmed == "mp3" {
        return (true, None, "mp3");
    }

    let numeric_str = trimmed.trim_end_matches('p');
    if let Ok(height) = numeric_str.parse::<u32>() {
        if (144..=4320).contains(&height) {
            return (false, Some(height), "mp4");
        }
    }

    // USE MP4 VIDEO UP TO 1080P BY DEFAULT
    (false, Some(1080), "mp4")
}

/// PREPARES ALL COMMAND-LINE OPTIONS FOR YT-DLP BASED ON FORMAT, BITRATE, LANGUAGE, TRIM TIMES, AND OUTPUT PATH.
fn build_ytdlp_download_args(
    url: &str,
    format: &str,
    output_template: &Path,
    ffmpeg_location: Option<&Path>,
    audio_quality: Option<u16>,
    audio_language: Option<&str>,
    start_time: Option<&str>,
    end_time: Option<&str>,
) -> Result<Vec<String>, String> {
    let (is_mp3, max_height, _) = resolve_format_spec(format);
    let clean_lang = audio_language
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .map(str::to_ascii_lowercase);

    let mut args: Vec<String> = vec![
        "--no-warnings".to_string(),
        "--no-playlist".to_string(),
        "--continue".to_string(),
        "--newline".to_string(),
        "--progress".to_string(),
        "--no-simulate".to_string(),
        "--downloader-args".to_string(),
        "ffmpeg_i:-progress pipe:2 -stats_period 0.4".to_string(),
        "--print".to_string(),
        format!("after_move:{FINAL_PATH_MARKER}%(filepath)s"),
    ];

    if let Some(ffmpeg_path) = ffmpeg_location {
        args.push("--ffmpeg-location".to_string());
        args.push(ffmpeg_path.to_string_lossy().to_string());
    }

    if is_mp3 {
        let quality_arg = match audio_quality {
            Some(kbps) => format!("{}K", kbps.clamp(64, 320)),
            None => "0".to_string(),
        };
        if let Some(lang) = &clean_lang {
            args.extend([
                "-f".to_string(),
                format!("bestaudio[language^={lang}]/bestaudio/best"),
            ]);
        }
        args.extend([
            "-x".to_string(),
            "--audio-format".to_string(),
            "mp3".to_string(),
            "--audio-quality".to_string(),
            quality_arg,
        ]);
    } else {
        let height = max_height.unwrap_or(1080);
        let selector = if let Some(lang) = &clean_lang {
            format!(
                "bestvideo[height<={height}][ext=mp4]+bestaudio[language^={lang}][ext=m4a]/bestvideo[height<={height}]+bestaudio[language^={lang}]/bestvideo[height<={height}][ext=mp4]+bestaudio[ext=m4a]/bestvideo[height<={height}]+bestaudio/best[height<={height}][ext=mp4]/best[ext=mp4]/best"
            )
        } else {
            format!(
                "bestvideo[height<={height}][ext=mp4]+bestaudio[ext=m4a]/bestvideo[height<={height}]+bestaudio/best[height<={height}][ext=mp4]/best[ext=mp4]/best"
            )
        };
        args.extend([
            "-f".to_string(),
            selector,
            "--merge-output-format".to_string(),
            "mp4".to_string(),
        ]);
    }

    if let Some(section) = build_download_section_arg(start_time, end_time)? {
        args.push("--download-sections".to_string());
        args.push(section);
        args.push("--force-keyframes-at-cuts".to_string());
    }

    args.push("-o".to_string());
    args.push(output_template.to_string_lossy().to_string());
    args.push(url.to_string());

    Ok(args)
}

/// READS A YT-DLP PROGRESS LINE AND EXTRACTS THE PERCENTAGE, SPEED, AND ESTIMATED TIME LEFT.
fn parse_ytdlp_progress_line(line: &str) -> Option<YtDlpProgressUpdate> {
    let trimmed = line.trim();
    let rest = trimmed.strip_prefix("[download]")?.trim();

    let percent_token = rest.split_whitespace().next()?;
    let pct_str = percent_token.strip_suffix('%')?;
    let percent = pct_str.parse::<f64>().ok()?.clamp(0.0, 100.0);

    let speed = rest
        .split_once(" at ")
        .and_then(|(_, after_at)| after_at.split_whitespace().next())
        .filter(|s| !s.eq_ignore_ascii_case("unknown") && !s.eq_ignore_ascii_case("n/a"))
        .map(ToString::to_string);

    let eta = rest
        .split_once(" ETA ")
        .and_then(|(_, after_eta)| after_eta.split_whitespace().next())
        .filter(|s| !s.eq_ignore_ascii_case("unknown") && !s.eq_ignore_ascii_case("n/a"))
        .map(ToString::to_string);

    Some(YtDlpProgressUpdate {
        percent,
        speed,
        eta,
    })
}

/// CHECKS IF YT-DLP HAS FINISHED DOWNLOADING AND IS NOW CONVERTING OR MERGING WITH FFMPEG.
fn is_postprocessing_line(line: &str) -> bool {
    let trimmed = line.trim_start();
    trimmed.starts_with("[Merger]")
        || trimmed.starts_with("[ExtractAudio]")
        || trimmed.starts_with("[VideoRemuxer]")
        || trimmed.starts_with("[VideoConvertor]")
        || trimmed.starts_with("[ffmpeg]")
        || trimmed.starts_with("[Fixup")
}

/// TURNS TECHNICAL YT-DLP ERROR MESSAGES INTO CLEAR MESSAGES FOR THE USER.
pub fn format_ytdlp_error(stderr_lines: &[String], exit_code: Option<i32>) -> String {
    let joined = stderr_lines
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" | ");
    let lower = joined.to_lowercase();

    if lower.contains("unsupported url") {
        return "El enlace no es compatible o no contiene un video/audio descargable directamente."
            .to_string();
    }
    if lower.contains("private video") || lower.contains("this video is private") {
        return "El video es privado y no puede descargarse sin autorización.".to_string();
    }
    if lower.contains("sign in to confirm")
        || lower.contains("login required")
        || lower.contains("cookies")
        || lower.contains("age-restricted")
        || lower.contains("confirm your age")
    {
        return "El sitio solicita inicio de sesión, verificación de edad o cookies para acceder a este contenido."
            .to_string();
    }
    if lower.contains("video unavailable") || lower.contains("has been removed") || lower.contains("404") {
        return "El video no está disponible, fue eliminado o el enlace ya expiró.".to_string();
    }
    if lower.contains("geo") && (lower.contains("blocked") || lower.contains("restricted") || lower.contains("country")) {
        return "El contenido tiene restricción geográfica en tu país.".to_string();
    }
    if lower.contains("ffmpeg") && (lower.contains("not found") || lower.contains("not installed")) {
        return "No se encontró el binario de FFmpeg necesario para convertir o combinar audio y video. Verifica que exista en src-tauri/binaries/."
            .to_string();
    }
    if lower.contains("unable to download webpage")
        || lower.contains("timed out")
        || lower.contains("connection reset")
        || lower.contains("name or service not known")
        || lower.contains("getaddrinfo failed")
    {
        return "Error de red al conectar con el sitio de origen. Verifica tu conexión a internet o intenta nuevamente."
            .to_string();
    }
    if lower.contains("http error 403") || lower.contains("forbidden") {
        return "El servidor rechazó la descarga (HTTP 403 Forbidden). El sitio puede estar bloqueando descargas directas."
            .to_string();
    }
    if lower.contains("http error 429") || lower.contains("too many requests") {
        return "Demasiadas solicitudes al sitio de origen (HTTP 429). Espera unos minutos e inténtalo de nuevo."
            .to_string();
    }

    // FIND THE LAST LINE THAT STARTS WITH "ERROR:" TO SHOW THE MOST USEFUL REASON
    if let Some(err_line) = stderr_lines
        .iter()
        .rev()
        .find(|l| l.trim_start().starts_with("ERROR:"))
    {
        let clean = err_line
            .trim()
            .trim_start_matches("ERROR:")
            .trim()
            .chars()
            .take(260)
            .collect::<String>();
        if !clean.is_empty() {
            return clean;
        }
    }

    if !joined.is_empty() {
        return joined.chars().take(260).collect();
    }

    match exit_code {
        Some(code) => format!("yt-dlp finalizó con código de error {code} sin detalles adicionales."),
        None => "yt-dlp terminó inesperadamente sin completar la operación.".to_string(),
    }
}

fn non_empty_str(val: Option<&Value>) -> Option<String> {
    val.and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}

fn extract_available_resolutions(json: &Value) -> Vec<u32> {
    let mut heights = BTreeSet::new();

    if let Some(formats) = json.get("formats").and_then(Value::as_array) {
        for fmt in formats {
            let vcodec = fmt
                .get("vcodec")
                .and_then(Value::as_str)
                .unwrap_or("");
            if vcodec.eq_ignore_ascii_case("none") {
                continue;
            }
            if let Some(h) = fmt.get("height").and_then(Value::as_u64) {
                if (144..=4320).contains(&h) {
                    heights.insert(h as u32);
                }
            }
        }
    }

    if heights.is_empty() {
        if let Some(h) = json.get("height").and_then(Value::as_u64) {
            if (144..=4320).contains(&h) {
                heights.insert(h as u32);
            }
        }
    }

    heights.into_iter().rev().collect()
}

/// PICKS THE BEST THUMBNAIL URL, PREFERRING JPEG OR PNG OVER WEBP FOR MAXIMUM PLAYER COMPATIBILITY.
fn extract_thumbnail_url(json: &Value) -> Option<String> {
    if let Some(arr) = json.get("thumbnails").and_then(Value::as_array) {
        if let Some(jpg_or_png) = arr.iter().rev().find_map(|item| {
            let url = non_empty_str(item.get("url"))?;
            let path = url.split('?').next().unwrap_or(&url).to_ascii_lowercase();
            if path.ends_with(".jpg") || path.ends_with(".jpeg") || path.ends_with(".png") {
                Some(url)
            } else {
                None
            }
        }) {
            return Some(jpg_or_png);
        }
    }

    if let Some(url) = non_empty_str(json.get("thumbnail")) {
        return Some(url);
    }

    json.get("thumbnails")
        .and_then(Value::as_array)
        .and_then(|arr| {
            arr.iter()
                .rev()
                .find_map(|item| non_empty_str(item.get("url")))
        })
}

/// GETS VIDEO DETAILS (TITLE, DURATION, THUMBNAIL, AND AVAILABLE QUALITIES) USING YT-DLP.
pub async fn extract_metadata(
    app: &AppHandle,
    url: &str,
) -> Result<DesktopMediaMetadata, String> {
    let cmd = app.shell().sidecar(YT_DLP_SIDECAR).map_err(|e| {
        format!(
            "No se pudo inicializar el sidecar '{YT_DLP_SIDECAR}': {e}. Verifica que el binario exista en src-tauri/binaries/."
        )
    })?;

    let output = cmd
        .args(["--dump-single-json", "--no-warnings", "--no-playlist", url])
        .output()
        .await
        .map_err(|e| format!("Error al ejecutar yt-dlp para extraer metadatos: {e}"))?;

    if !output.status.success() {
        let stderr_text = String::from_utf8_lossy(&output.stderr);
        let stderr_lines: Vec<String> = stderr_text.lines().map(ToString::to_string).collect();
        return Err(format_ytdlp_error(&stderr_lines, output.status.code()));
    }

    let stdout_text = String::from_utf8_lossy(&output.stdout);
    let json_line = stdout_text
        .lines()
        .rev()
        .find(|line| line.trim_start().starts_with('{'))
        .unwrap_or(stdout_text.trim());

    let root: Value = serde_json::from_str(json_line)
        .map_err(|e| format!("No se pudo interpretar el JSON de metadatos de yt-dlp: {e}"))?;

    // IF YT-DLP RETURNED A PLAYLIST OBJECT, USE THE FIRST VIDEO ENTRY
    let primary = root
        .get("entries")
        .and_then(Value::as_array)
        .and_then(|entries| entries.first())
        .filter(|entry| entry.is_object())
        .unwrap_or(&root);

    let platform = non_empty_str(primary.get("extractor_key"))
        .or_else(|| non_empty_str(primary.get("extractor")))
        .or_else(|| non_empty_str(root.get("extractor_key")))
        .unwrap_or_else(|| detect_platform_name(url));

    let title = non_empty_str(primary.get("title"))
        .or_else(|| non_empty_str(primary.get("fulltitle")))
        .or_else(|| non_empty_str(root.get("title")))
        .unwrap_or_else(|| format!("Video de {platform}"));

    let channel = non_empty_str(primary.get("uploader"))
        .or_else(|| non_empty_str(primary.get("channel")))
        .or_else(|| non_empty_str(primary.get("creator")));

    let duration_seconds = primary
        .get("duration")
        .or_else(|| root.get("duration"))
        .and_then(Value::as_f64)
        .filter(|&d| d > 0.0)
        .map(|d| d.round() as u64);

    let thumbnail_url = extract_thumbnail_url(primary).or_else(|| extract_thumbnail_url(&root));
    let available_resolutions = extract_available_resolutions(primary);
    let direct_url = non_empty_str(primary.get("url"))
        .filter(|u| u.starts_with("http://") || u.starts_with("https://"));
    let default_extension = non_empty_str(primary.get("ext"))
        .map(|e| e.to_lowercase())
        .filter(|e| matches!(e.as_str(), "mp4" | "mp3" | "webm" | "m4a" | "mov" | "mkv"))
        .unwrap_or_else(|| "mp4".to_string());

    Ok(DesktopMediaMetadata {
        platform,
        title,
        channel,
        duration_seconds,
        thumbnail_url,
        available_resolutions,
        direct_url,
        default_extension,
    })
}

/// CONVERTS NON-JPEG/PNG COVER IMAGES (SUCH AS WEBP OR AVIF FROM TIKTOK/INSTAGRAM/YOUTUBE)
/// INTO STANDARD JPEG USING THE FFMPEG SIDECAR SO WINDOWS EXPLORER AND ALL PLAYERS DISPLAY THEM.
async fn ensure_compatible_cover_art(app: &AppHandle, cover: CoverArt) -> CoverArt {
    if cover.mime_type == "image/jpeg" || cover.mime_type == "image/png" {
        return cover;
    }

    let tmp_dir = std::env::temp_dir();
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let in_path = tmp_dir.join(format!("ytdl_cover_in_{stamp}.img"));
    let out_path = tmp_dir.join(format!("ytdl_cover_out_{stamp}.jpg"));

    if tokio::fs::write(&in_path, &cover.data).await.is_err() {
        return cover;
    }

    let converted = async {
        let cmd = app.shell().sidecar(FFMPEG_SIDECAR).ok()?;
        let output = cmd
            .args([
                "-y",
                "-i",
                &in_path.to_string_lossy(),
                "-frames:v",
                "1",
                "-pix_fmt",
                "yuvj420p",
                "-q:v",
                "2",
                &out_path.to_string_lossy(),
            ])
            .output()
            .await
            .ok()?;

        if !output.status.success() {
            return None;
        }

        let jpg_bytes = tokio::fs::read(&out_path).await.ok()?;
        if jpg_bytes.is_empty() {
            return None;
        }
        Some(CoverArt {
            mime_type: "image/jpeg".to_string(),
            data: jpg_bytes,
        })
    }
    .await;

    let _ = tokio::fs::remove_file(&in_path).await;
    let _ = tokio::fs::remove_file(&out_path).await;

    converted.unwrap_or(cover)
}

/// SENDS A NATIVE OPERATING SYSTEM NOTIFICATION ON DESKTOP (IGNORES ERRORS IF NOTIFICATIONS ARE DISABLED).
pub fn send_desktop_notification(app: &AppHandle, title: &str, body: &str) {
    let _ = app.notification().builder().title(title).body(body).show();
}

/// EXTRACTS THE TITLE AND VIDEO LIST OF A PLAYLIST USING YT-DLP --FLAT-PLAYLIST WITHOUT DOWNLOADING.
pub async fn extract_playlist_info(app: &AppHandle, url: &str) -> Result<PlaylistInfo, String> {
    let cmd = app.shell().sidecar(YT_DLP_SIDECAR).map_err(|e| {
        format!(
            "No se pudo inicializar el sidecar '{YT_DLP_SIDECAR}': {e}. Verifica que el binario exista en src-tauri/binaries/."
        )
    })?;

    let output = cmd
        .args([
            "--flat-playlist",
            "--yes-playlist",
            "--dump-single-json",
            "--no-warnings",
            url,
        ])
        .output()
        .await
        .map_err(|e| format!("Error al ejecutar yt-dlp para leer la playlist: {e}"))?;

    if !output.status.success() {
        let stderr_text = String::from_utf8_lossy(&output.stderr);
        let stderr_lines: Vec<String> = stderr_text.lines().map(ToString::to_string).collect();
        return Err(format_ytdlp_error(&stderr_lines, output.status.code()));
    }

    let stdout_text = String::from_utf8_lossy(&output.stdout);
    let json_line = stdout_text
        .lines()
        .rev()
        .find(|line| line.trim_start().starts_with('{'))
        .unwrap_or(stdout_text.trim());

    let root: Value = serde_json::from_str(json_line)
        .map_err(|e| format!("No se pudo interpretar el JSON de la playlist: {e}"))?;

    let raw_entries = root
        .get("entries")
        .and_then(Value::as_array)
        .ok_or_else(|| "El enlace no contiene una lista de reproducción válida.".to_string())?;

    let mut entries = Vec::with_capacity(raw_entries.len());
    for (idx, item) in raw_entries.iter().enumerate() {
        let id = non_empty_str(item.get("id")).unwrap_or_else(|| format!("item_{}", idx + 1));
        let title = non_empty_str(item.get("title")).unwrap_or_else(|| format!("Video {}", idx + 1));

        // SKIP DELETED OR PRIVATE PLACEHOLDER ENTRIES REPORTED BY YOUTUBE
        let lower_title = title.to_ascii_lowercase();
        if lower_title == "[deleted video]" || lower_title == "[private video]" {
            continue;
        }

        let raw_url = non_empty_str(item.get("webpage_url"))
            .or_else(|| non_empty_str(item.get("url")));
        let entry_url = match raw_url {
            Some(u) if u.starts_with("http://") || u.starts_with("https://") => u,
            Some(u) if u.len() == 11 => format!("https://www.youtube.com/watch?v={u}"),
            _ if id.len() == 11 => format!("https://www.youtube.com/watch?v={id}"),
            _ => continue,
        };

        let channel = non_empty_str(item.get("uploader"))
            .or_else(|| non_empty_str(item.get("channel")));
        let duration_seconds = item
            .get("duration")
            .and_then(Value::as_f64)
            .filter(|&d| d > 0.0)
            .map(|d| d.round() as u64);
        let thumbnail_url = extract_thumbnail_url(item).or_else(|| {
            if id.len() == 11 {
                Some(format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg"))
            } else {
                None
            }
        });

        entries.push(PlaylistEntry {
            id,
            url: entry_url,
            title,
            channel,
            duration_seconds,
            thumbnail_url,
        });
    }

    if entries.is_empty() {
        return Err("No se encontraron videos disponibles en esta playlist.".to_string());
    }

    let title = non_empty_str(root.get("title")).unwrap_or_else(|| "Playlist".to_string());
    let channel = non_empty_str(root.get("uploader"))
        .or_else(|| non_empty_str(root.get("channel")));

    Ok(PlaylistInfo {
        title,
        channel,
        entries,
    })
}

/// APPLIES CUSTOM METADATA TAGS AND OPTIONAL MP3 COVER ART TO A DESKTOP DOWNLOADED FILE.
/// USES PURE-RUST ID3V2.3 FOR MP3 AND FAST LOSSLESS FFMPEG REMUXING (-C COPY) FOR VIDEO CONTAINERS.
async fn apply_desktop_metadata_tags(
    app: &AppHandle,
    file_path: &Path,
    tags: Option<&MediaMetadataTags>,
    embed_thumbnail: bool,
    thumbnail_url: Option<&str>,
) -> Result<(), String> {
    let has_text_tags = tags.is_some_and(|t| !t.is_empty());
    let ext = file_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    if ext == "mp3" {
        let cover = if embed_thumbnail {
            if let Some(thumb_url) = thumbnail_url {
                match build_http_client() {
                    Ok(client) => match fetch_cover_art(&client, thumb_url).await {
                        Ok(art) => Some(ensure_compatible_cover_art(app, art).await),
                        Err(e) => {
                            eprintln!("[desktop-downloader] No se pudo descargar la carátula MP3: {e}");
                            None
                        }
                    },
                    Err(_) => None,
                }
            } else {
                None
            }
        } else {
            None
        };

        if !has_text_tags && cover.is_none() {
            return Ok(());
        }

        write_mp3_id3_tags(file_path, tags, cover.as_ref()).await?;
        return Ok(());
    }

    let Some(tags) = tags.filter(|t| !t.is_empty()) else {
        return Ok(());
    };

    let parent = file_path
        .parent()
        .ok_or_else(|| "No se pudo determinar la carpeta del archivo para escribir metadatos.".to_string())?;
    let stem = file_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("media");
    let temp_ext = if ext.is_empty() { "mp4" } else { ext.as_str() };
    let temp_path = parent.join(format!("{stem}.meta_tmp.{temp_ext}"));

    let mut args: Vec<String> = vec![
        "-y".to_string(),
        "-i".to_string(),
        file_path.to_string_lossy().to_string(),
        "-c".to_string(),
        "copy".to_string(),
        "-map_metadata".to_string(),
        "0".to_string(),
    ];

    let pairs: [(&str, Option<&str>); 6] = [
        ("title", tags.title.as_deref()),
        ("artist", tags.artist.as_deref()),
        ("album", tags.album.as_deref()),
        ("track", tags.track_number.as_deref()),
        ("date", tags.year.as_deref()),
        ("genre", tags.genre.as_deref()),
    ];

    for (key, raw_val) in pairs {
        if let Some(clean) = raw_val.map(str::trim).filter(|s| !s.is_empty()) {
            args.push("-metadata".to_string());
            args.push(format!("{key}={clean}"));
        }
    }

    if temp_ext == "mp4" || temp_ext == "m4a" || temp_ext == "mov" {
        args.extend(["-movflags".to_string(), "+faststart".to_string()]);
    }

    args.push(temp_path.to_string_lossy().to_string());

    let cmd = app.shell().sidecar(FFMPEG_SIDECAR).map_err(|e| {
        format!("No se pudo inicializar FFmpeg para escribir metadatos: {e}")
    })?;

    let output = cmd
        .args(&args)
        .output()
        .await
        .map_err(|e| format!("Error ejecutando FFmpeg para escribir metadatos: {e}"))?;

    if !output.status.success() {
        let _ = tokio::fs::remove_file(&temp_path).await;
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail: String = stderr.trim().chars().take(200).collect();
        return Err(format!("FFmpeg no pudo aplicar los metadatos al archivo: {detail}"));
    }

    if let Err(e) = tokio::fs::rename(&temp_path, file_path).await {
        // ON WINDOWS, RENAME OVER AN EXISTING FILE CAN FAIL, SO REMOVE AND RENAME SAFELY
        let _ = tokio::fs::remove_file(file_path).await;
        tokio::fs::rename(&temp_path, file_path)
            .await
            .map_err(|e2| {
                let _ = std::fs::remove_file(&temp_path);
                format!("No se pudo reemplazar el archivo con los nuevos metadatos ({e} / {e2}).")
            })?;
    }

    Ok(())
}

/// DELETES INCOMPLETE TEMPORARY FILES (.PART, .YTDL) IF THE DOWNLOAD IS CANCELLED OR FAILS.
async fn cleanup_partial_files(download_dir: &Path, stem_prefix: &str) {
    let Ok(mut entries) = tokio::fs::read_dir(download_dir).await else {
        return;
    };

    while let Ok(Some(entry)) = entries.next_entry().await {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.starts_with(stem_prefix)
            && (name_str.ends_with(".part")
                || name_str.ends_with(".ytdl")
                || name_str.contains(".part-Frag")
                || name_str.contains(".temp."))
        {
            let _ = tokio::fs::remove_file(entry.path()).await;
        }
    }
}

/// RUNS YT-DLP AND FFMPEG IN THE BACKGROUND, SENDS LIVE PROGRESS TO THE UI, AND SUPPORTS FORMAT CONVERSION AND TRIMMING.
pub async fn download_with_ytdlp(
    app: &AppHandle,
    control: &DownloadControl,
    req: DesktopDownloadRequest<'_>,
) -> Result<DesktopDownloadResult, String> {
    if control.is_cancelled() {
        return Err(DOWNLOAD_CANCELLED_ERR.to_string());
    }

    let base_download_dir = app
        .path()
        .download_dir()
        .map_err(|e| format!("No se pudo obtener la carpeta de Descargas del sistema: {e}"))?;

    let download_dir = match req.subfolder.map(str::trim).filter(|s| !s.is_empty()) {
        Some(folder) => base_download_dir.join(sanitize_filename(folder)),
        None => base_download_dir,
    };

    tokio::fs::create_dir_all(&download_dir)
        .await
        .map_err(|e| format!("No se pudo preparar la carpeta de Descargas: {e}"))?;

    // STEP 1: GET THE REAL TITLE AND MEDIA DETAILS BEFORE STARTING THE DOWNLOAD
    let _ = app.emit(
        DOWNLOAD_PROGRESS_EVENT,
        DownloadProgressEvent::starting("Analizando enlace y metadatos con yt-dlp..."),
    );

    let metadata = tokio::select! {
        _ = control.wait_for_cancel() => return Err(DOWNLOAD_CANCELLED_ERR.to_string()),
        res = extract_metadata(app, req.url) => res?,
    };

    if control.is_cancelled() {
        return Err(DOWNLOAD_CANCELLED_ERR.to_string());
    }

    let (_, _, target_ext) = resolve_format_spec(req.format);
    let raw_name = req
        .custom_filename
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| req.suggested_title.map(str::trim).filter(|s| !s.is_empty()))
        .unwrap_or(&metadata.title);

    let safe_base_name = sanitize_filename(raw_name);
    let expected_dest = resolve_unique_path(&download_dir, &safe_base_name, target_ext);
    let unique_stem = expected_dest
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| safe_base_name.clone());
    let output_template = download_dir.join(format!("{unique_stem}.%(ext)s"));

    let (trim_start_secs, trim_end_secs) = validate_trim_range(req.start_time, req.end_time)?;
    let is_trimming = trim_start_secs.is_some() || trim_end_secs.is_some();
    let target_duration_secs =
        compute_target_duration_secs(metadata.duration_seconds, trim_start_secs, trim_end_secs);

    let ffmpeg_location = resolve_ffmpeg_location();
    let args = build_ytdlp_download_args(
        req.url,
        req.format,
        &output_template,
        ffmpeg_location.as_deref(),
        req.audio_quality,
        req.audio_language,
        req.start_time,
        req.end_time,
    )?;

    let initial_message = if is_trimming {
        format!("Preparando recorte de '{}'...", metadata.title)
    } else {
        format!("Descargando '{}'...", metadata.title)
    };
    let _ = app.emit(
        DOWNLOAD_PROGRESS_EVENT,
        DownloadProgressEvent::downloading(
            initial_message,
            if is_trimming { None } else { Some(0.0) },
            0,
            None,
        ),
    );

    let mut stderr_lines: Vec<String> = Vec::new();
    let mut reported_final_path: Option<String> = None;
    let mut exit_code: Option<i32> = None;
    let mut last_emit = Instant::now() - Duration::from_secs(1);
    let mut last_percent: f64 = -1.0;
    let mut last_downloaded_bytes: u64 = 0;

    // OUTER LOOP ALLOWS REAL PAUSE AND RESUME BY STOPPING YT-DLP AND RE-LAUNCHING WITH --CONTINUE
    'download_loop: loop {
        if control.is_cancelled() {
            cleanup_partial_files(&download_dir, &unique_stem).await;
            return Err(DOWNLOAD_CANCELLED_ERR.to_string());
        }

        if control.is_paused() {
            let pct_opt = (last_percent >= 0.0).then_some(last_percent);
            let _ = app.emit(
                DOWNLOAD_PROGRESS_EVENT,
                DownloadProgressEvent::paused(
                    "Descarga pausada",
                    pct_opt,
                    last_downloaded_bytes,
                    None,
                ),
            );
            if let Err(err) = control.wait_if_paused_or_cancelled().await {
                cleanup_partial_files(&download_dir, &unique_stem).await;
                return Err(err.to_string());
            }
            let _ = app.emit(
                DOWNLOAD_PROGRESS_EVENT,
                DownloadProgressEvent::downloading(
                    "Reanudando descarga...",
                    pct_opt,
                    last_downloaded_bytes,
                    None,
                ),
            );
        }

        stderr_lines.clear();
        let mut ffmpeg_progress = FfmpegProgressState::default();

        let cmd = app.shell().sidecar(YT_DLP_SIDECAR).map_err(|e| {
            format!(
                "No se pudo inicializar el sidecar '{YT_DLP_SIDECAR}': {e}. Verifica que el binario exista en src-tauri/binaries/."
            )
        })?;

        let (mut rx, child) = cmd
            .args(&args)
            .spawn()
            .map_err(|e| format!("No se pudo iniciar el proceso yt-dlp: {e}"))?;
        let mut child_handle = Some(child);

        loop {
            let next_event = tokio::select! {
                signal = control.wait_for_pause_or_cancel() => {
                    if let Some(c) = child_handle.take() {
                        let _ = c.kill();
                    }
                    match signal {
                        PauseOrCancel::Cancelled => {
                            cleanup_partial_files(&download_dir, &unique_stem).await;
                            return Err(DOWNLOAD_CANCELLED_ERR.to_string());
                        }
                        PauseOrCancel::Paused => {
                            // KEEP .PART FILES ON DISK SO YT-DLP --CONTINUE RESUMES FROM THE SAME POINT
                            let pct_opt = (last_percent >= 0.0).then_some(last_percent);
                            let _ = app.emit(
                                DOWNLOAD_PROGRESS_EVENT,
                                DownloadProgressEvent::paused(
                                    "Descarga pausada",
                                    pct_opt,
                                    last_downloaded_bytes,
                                    None,
                                ),
                            );
                            if let Err(err) = control.wait_if_paused_or_cancelled().await {
                                cleanup_partial_files(&download_dir, &unique_stem).await;
                                return Err(err.to_string());
                            }
                            let _ = app.emit(
                                DOWNLOAD_PROGRESS_EVENT,
                                DownloadProgressEvent::downloading(
                                    "Reanudando descarga con yt-dlp...",
                                    pct_opt,
                                    last_downloaded_bytes,
                                    None,
                                ),
                            );
                            last_emit = Instant::now() - Duration::from_secs(1);
                            continue 'download_loop;
                        }
                    }
                }
                ev = rx.recv() => ev,
            };

            let Some(event) = next_event else {
                break 'download_loop;
            };

            match event {
                CommandEvent::Stdout(bytes) => {
                    let text = String::from_utf8_lossy(&bytes);
                    for line in text.lines() {
                        let trimmed = line.trim();
                        if let Some(path_str) = trimmed.strip_prefix(FINAL_PATH_MARKER) {
                            let cleaned = path_str.trim();
                            if !cleaned.is_empty() {
                                reported_final_path = Some(cleaned.to_string());
                            }
                            continue;
                        }

                        if let Some(update) = parse_ytdlp_progress_line(trimmed) {
                            let should_emit = update.percent >= 100.0
                                || (update.percent - last_percent).abs() >= 0.5
                                || last_emit.elapsed() >= Duration::from_millis(180);

                            if should_emit {
                                let message = match (&update.speed, &update.eta) {
                                    (Some(speed), Some(eta)) => {
                                        format!("Descargando a {speed} · ETA {eta}")
                                    }
                                    (Some(speed), None) => format!("Descargando a {speed}"),
                                    (None, Some(eta)) => {
                                        format!("Tiempo restante estimado: {eta}")
                                    }
                                    (None, None) => {
                                        "Descargando archivo en tu dispositivo...".to_string()
                                    }
                                };

                                let _ = app.emit(
                                    DOWNLOAD_PROGRESS_EVENT,
                                    DownloadProgressEvent::downloading(
                                        message,
                                        Some(update.percent),
                                        last_downloaded_bytes,
                                        None,
                                    ),
                                );
                                last_emit = Instant::now();
                                last_percent = update.percent;
                            }
                        } else if is_postprocessing_line(trimmed) {
                            let _ = app.emit(
                                DOWNLOAD_PROGRESS_EVENT,
                                DownloadProgressEvent::converting(
                                    "Procesando y convirtiendo archivo con FFmpeg...",
                                    Some(99.0),
                                ),
                            );
                        }
                    }
                }
                CommandEvent::Stderr(bytes) => {
                    let text = String::from_utf8_lossy(&bytes);
                    for line in text.lines() {
                        let trimmed = line.trim();
                        if trimmed.is_empty() {
                            continue;
                        }

                        if is_ffmpeg_progress_line(trimmed) {
                            if ffmpeg_progress.feed_line(trimmed) {
                                if let Some(size_bytes) = ffmpeg_progress.total_size_bytes {
                                    last_downloaded_bytes = size_bytes;
                                }
                                if let Some(elapsed_secs) = ffmpeg_progress.out_time_secs {
                                    let pct = target_duration_secs.map(|total| {
                                        ((elapsed_secs / total) * 100.0).clamp(0.0, 99.5)
                                    });
                                    let should_emit = last_emit.elapsed()
                                        >= Duration::from_millis(250)
                                        || pct.is_some_and(|p| (p - last_percent).abs() >= 0.5);

                                    if should_emit {
                                        let action_label = if is_trimming {
                                            "Recortando y descargando"
                                        } else {
                                            "Descargando"
                                        };
                                        let time_label = match target_duration_secs {
                                            Some(total) => format!(
                                                "{} / {}",
                                                format_progress_time(elapsed_secs),
                                                format_progress_time(total)
                                            ),
                                            None => format_progress_time(elapsed_secs),
                                        };
                                        let message = match &ffmpeg_progress.speed {
                                            Some(speed) => {
                                                format!("{action_label} ({time_label} · {speed})")
                                            }
                                            None => format!("{action_label} ({time_label})"),
                                        };

                                        let _ = app.emit(
                                            DOWNLOAD_PROGRESS_EVENT,
                                            DownloadProgressEvent::downloading(
                                                message,
                                                pct,
                                                last_downloaded_bytes,
                                                None,
                                            ),
                                        );
                                        last_emit = Instant::now();
                                        if let Some(p) = pct {
                                            last_percent = p;
                                        }
                                    }
                                }
                                ffmpeg_progress = FfmpegProgressState::default();
                            }
                            continue;
                        }

                        stderr_lines.push(trimmed.to_string());
                    }
                }
                CommandEvent::Error(err) => {
                    stderr_lines.push(err);
                }
                CommandEvent::Terminated(payload) => {
                    exit_code = payload.code;
                    let _ = child_handle.take();
                    break 'download_loop;
                }
                _ => {}
            }
        }
    }

    if control.is_cancelled() {
        cleanup_partial_files(&download_dir, &unique_stem).await;
        return Err(DOWNLOAD_CANCELLED_ERR.to_string());
    }

    if exit_code != Some(0) {
        cleanup_partial_files(&download_dir, &unique_stem).await;
        return Err(format_ytdlp_error(&stderr_lines, exit_code));
    }

    // FIND THE REAL PATH OF THE SAVED FILE ON DISK
    let final_path_buf = reported_final_path
        .map(PathBuf::from)
        .filter(|p| p.exists())
        .or_else(|| expected_dest.exists().then(|| expected_dest.clone()))
        .ok_or_else(|| {
            "yt-dlp finalizó sin errores, pero no se encontró el archivo generado en la carpeta de Descargas."
                .to_string()
        })?;

    // APPLY CUSTOM METADATA TAGS AND OPTIONAL MP3 COVER ART
    let has_text_meta = req.metadata.is_some_and(|t| !t.is_empty());
    let resolved_thumb_url = req
        .thumbnail_url
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or(metadata.thumbnail_url.as_deref());
    let should_apply_meta = has_text_meta || (req.embed_thumbnail && resolved_thumb_url.is_some());

    if should_apply_meta {
        let _ = app.emit(
            DOWNLOAD_PROGRESS_EVENT,
            DownloadProgressEvent::converting(
                "Aplicando metadatos y carátula...",
                Some(99.0),
            ),
        );

        // ENSURE MP3 FILES KEEP AT LEAST TITLE AND ARTIST TAGS WHEN EMBEDDING COVER ART
        let mut effective_tags = req.metadata.cloned().unwrap_or_default();
        if effective_tags
            .title
            .as_deref()
            .map(str::trim)
            .unwrap_or("")
            .is_empty()
        {
            effective_tags.title = Some(metadata.title.clone());
        }
        if effective_tags
            .artist
            .as_deref()
            .map(str::trim)
            .unwrap_or("")
            .is_empty()
        {
            effective_tags.artist = metadata.channel.clone();
        }

        if let Err(e) = apply_desktop_metadata_tags(
            app,
            &final_path_buf,
            Some(&effective_tags),
            req.embed_thumbnail,
            resolved_thumb_url,
        )
        .await
        {
            eprintln!("[desktop-downloader] Advertencia al aplicar metadatos: {e}");
        }
    }

    let total_bytes = tokio::fs::metadata(&final_path_buf)
        .await
        .map(|m| m.len())
        .unwrap_or(0);

    let final_path = final_path_buf.to_string_lossy().to_string();
    let final_name = final_path_buf
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| format!("{unique_stem}.{target_ext}"));

    let _ = app.emit(
        DOWNLOAD_PROGRESS_EVENT,
        DownloadProgressEvent::completed(
            format!("Archivo guardado correctamente: {final_name}"),
            final_path.clone(),
            final_name.clone(),
            total_bytes,
        ),
    );

    send_desktop_notification(
        app,
        "Descarga completada",
        &format!("Guardado en Descargas: {final_name}"),
    );

    Ok(DesktopDownloadResult {
        file_path: final_path,
        file_name: final_name,
        total_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_standard_ytdlp_progress_lines() {
        let parsed =
            parse_ytdlp_progress_line("[download]  45.2% of   15.23MiB at    2.54MiB/s ETA 00:03")
                .expect("should parse progress line");
        assert!((parsed.percent - 45.2).abs() < f64::EPSILON);
        assert_eq!(parsed.speed.as_deref(), Some("2.54MiB/s"));
        assert_eq!(parsed.eta.as_deref(), Some("00:03"));

        let complete =
            parse_ytdlp_progress_line("[download] 100% of   15.23MiB in 00:00:05 at 2.89MiB/s")
                .expect("should parse 100% line");
        assert!((complete.percent - 100.0).abs() < f64::EPSILON);
    }

    #[test]
    fn builds_mp3_and_trim_args_correctly() {
        let args = build_ytdlp_download_args(
            "https://example.com/video",
            "mp3",
            Path::new("C:/Downloads/song.%(ext)s"),
            None,
            Some(192),
            Some("es"),
            Some("0:45"),
            Some("1:45"),
        )
        .expect("should build args");

        assert!(args.contains(&"-x".to_string()));
        assert!(args.contains(&"--audio-format".to_string()));
        assert!(args.contains(&"mp3".to_string()));
        assert!(args.contains(&"--audio-quality".to_string()));
        assert!(args.contains(&"192K".to_string()));
        assert!(args.iter().any(|a| a.contains("language^=es")));
        assert!(args.contains(&"--download-sections".to_string()));
        assert!(args.contains(&"*0:45-1:45".to_string()));
    }

    #[test]
    fn builds_mp4_1080_args_correctly() {
        let args = build_ytdlp_download_args(
            "https://example.com/video",
            "1080",
            Path::new("C:/Downloads/video.%(ext)s"),
            None,
            None,
            None,
            None,
            None,
        )
        .expect("should build args");

        assert!(args.contains(&"-f".to_string()));
        assert!(args
            .iter()
            .any(|a| a.contains("bestvideo[height<=1080][ext=mp4]+bestaudio[ext=m4a]")));
        assert!(args.contains(&"--merge-output-format".to_string()));
        assert!(!args.contains(&"--download-sections".to_string()));
    }

    #[test]
    fn rejects_invalid_trim_timestamp() {
        let err = build_download_section_arg(Some("invalid!"), Some("1:45")).unwrap_err();
        assert!(err.contains("Formato de tiempo de recorte inválido"));

        let inverted = build_download_section_arg(Some("2:00"), Some("1:00")).unwrap_err();
        assert!(inverted.contains("debe ser mayor"));
    }

    #[test]
    fn parses_ffmpeg_progress_block_for_trimmed_downloads() {
        let mut state = FfmpegProgressState::default();
        assert!(!state.feed_line("total_size=2048000"));
        assert!(!state.feed_line("out_time_us=15000000"));
        assert!(!state.feed_line("speed=2.50x"));
        assert!(state.feed_line("progress=continue"));

        assert_eq!(state.total_size_bytes, Some(2_048_000));
        assert_eq!(state.out_time_secs, Some(15.0));
        assert_eq!(state.speed.as_deref(), Some("2.50x"));

        let target = compute_target_duration_secs(Some(300), Some(60.0), Some(120.0));
        assert_eq!(target, Some(60.0));
        let pct = (state.out_time_secs.unwrap() / target.unwrap()) * 100.0;
        assert!((pct - 25.0).abs() < f64::EPSILON);
    }
}
