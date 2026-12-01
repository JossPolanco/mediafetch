use reqwest::header::{HeaderMap, HeaderValue};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const WEB_RAPID_API_HOST: &str = "instagram-tiktok-youtube-downloader.p.rapidapi.com";
const WEB_FETCH_ENDPOINT: &str = "https://instagram-tiktok-youtube-downloader.p.rapidapi.com/fetch";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebMediaInfo {
    pub platform: String,
    pub title: String,
    pub author: Option<String>,
    pub duration_seconds: Option<u64>,
    pub thumbnail_url: Option<String>,
    pub download_url: String,
    pub extension: String,
    pub quality: Option<String>,
    pub available_resolutions: Option<Vec<u32>>,
}

fn build_web_rapidapi_headers(api_key: &str) -> Result<HeaderMap, String> {
    let mut headers = HeaderMap::new();
    let key_header = HeaderValue::from_str(api_key)
        .map_err(|e| format!("La API Key contiene caracteres inválidos: {e}"))?;
    let host_header = HeaderValue::from_static(WEB_RAPID_API_HOST);

    headers.insert("x-rapidapi-key", key_header);
    headers.insert("x-rapidapi-host", host_header);
    Ok(headers)
}

pub fn detect_platform_name(url: &str) -> String {
    let lower = url.to_lowercase();
    if lower.contains("instagram.com") || lower.contains("instagr.am") {
        "Instagram".to_string()
    } else if lower.contains("tiktok.com") {
        "TikTok".to_string()
    } else if lower.contains("pinterest.") || lower.contains("pin.it") {
        "Pinterest".to_string()
    } else if lower.contains("facebook.com") || lower.contains("fb.watch") || lower.contains("fb.com") {
        "Facebook".to_string()
    } else if lower.contains("x.com") || lower.contains("twitter.com") {
        "X".to_string()
    } else if lower.contains("rutube.ru") {
        "RuTube".to_string()
    } else if lower.contains("likee.") {
        "Likee".to_string()
    } else if lower.contains("youtube.com") || lower.contains("youtu.be") {
        "YouTube".to_string()
    } else {
        "Web".to_string()
    }
}

fn non_empty_str(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}

fn first_str(obj: &Value, keys: &[&str]) -> Option<String> {
    for key in keys {
        if let Some(s) = non_empty_str(obj.get(*key)) {
            return Some(s);
        }
    }
    None
}

fn is_http_url(s: &str) -> bool {
    s.starts_with("http://") || s.starts_with("https://")
}

fn parse_duration_value(val: &Value) -> Option<u64> {
    match val {
        Value::Number(n) => {
            let secs = n.as_f64()?;
            if secs <= 0.0 {
                return None;
            }
            // SOME APIS RETURN MILLISECONDS WHEN THE NUMBER IS GREATER THAN 86400
            let normalized = if secs > 86_400.0 { secs / 1000.0 } else { secs };
            Some(normalized.round() as u64)
        }
        Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                return None;
            }
            if let Ok(num) = trimmed.parse::<f64>() {
                if num > 0.0 {
                    let normalized = if num > 86_400.0 { num / 1000.0 } else { num };
                    return Some(normalized.round() as u64);
                }
            }
            // SUPPORTS "MM:SS" OR "HH:MM:SS" TIME FORMATS
            let parts: Vec<u64> = trimmed
                .split(':')
                .filter_map(|p| p.trim().parse::<u64>().ok())
                .collect();
            match parts.as_slice() {
                [m, s] => Some(m * 60 + s),
                [h, m, s] => Some(h * 3600 + m * 60 + s),
                _ => None,
            }
        }
        _ => None,
    }
}

fn extract_duration(primary: &Value, root: &Value) -> Option<u64> {
    for src in [primary, root] {
        for key in ["duration", "duration_seconds", "durationSeconds", "length", "video_duration"] {
            if let Some(v) = src.get(key) {
                if let Some(secs) = parse_duration_value(v) {
                    return Some(secs);
                }
            }
        }
    }
    None
}

fn extract_author(primary: &Value, root: &Value) -> Option<String> {
    for src in [primary, root] {
        if let Some(name) = first_str(
            src,
            &[
                "author_name",
                "authorName",
                "uploader",
                "channel",
                "username",
                "owner_username",
                "creator",
            ],
        ) {
            return Some(name);
        }

        for nested_key in ["author", "user", "owner", "channel_info"] {
            if let Some(val) = src.get(nested_key) {
                if let Some(s) = non_empty_str(Some(val)) {
                    return Some(s);
                }
                if let Some(name) = first_str(
                    val,
                    &["nickname", "name", "username", "unique_id", "uniqueId", "full_name"],
                ) {
                    return Some(name);
                }
            }
        }
    }
    None
}

fn guess_extension(ext_hint: Option<&str>, mime_hint: Option<&str>, url: &str) -> String {
    if let Some(ext) = ext_hint {
        let cleaned = ext.trim().trim_start_matches('.').to_lowercase();
        if matches!(
            cleaned.as_str(),
            "mp4" | "mp3" | "webm" | "mov" | "m4a" | "jpg" | "jpeg" | "png" | "webp"
        ) {
            return cleaned;
        }
    }

    if let Some(mime) = mime_hint {
        let lower = mime.to_lowercase();
        if lower.contains("mp4") {
            return "mp4".to_string();
        }
        if lower.contains("webm") {
            return "webm".to_string();
        }
        if lower.contains("mpeg") || lower.contains("mp3") {
            return "mp3".to_string();
        }
        if lower.contains("jpeg") || lower.contains("jpg") {
            return "jpg".to_string();
        }
        if lower.contains("png") {
            return "png".to_string();
        }
        if lower.contains("webp") {
            return "webp".to_string();
        }
    }

    let path_part = url.split('?').next().unwrap_or(url).to_lowercase();
    for ext in ["mp4", "webm", "mov", "mp3", "m4a", "jpg", "jpeg", "png", "webp"] {
        if path_part.ends_with(&format!(".{ext}")) {
            return ext.to_string();
        }
    }

    "mp4".to_string()
}

struct MediaCandidate {
    url: String,
    extension: String,
    quality: Option<String>,
    thumbnail: Option<String>,
    score: i32,
}

fn score_candidate(
    media_type: Option<&str>,
    ext: &str,
    quality: Option<&str>,
    has_audio: bool,
) -> i32 {
    let mut score = 0;
    let t = media_type.unwrap_or("").to_lowercase();
    let q = quality.unwrap_or("").to_lowercase();

    if t.contains("video") || ext == "mp4" || ext == "webm" || ext == "mov" {
        score += 100;
    } else if t.contains("audio") || ext == "mp3" || ext == "m4a" {
        score += 30;
    } else if t.contains("image") || matches!(ext, "jpg" | "jpeg" | "png" | "webp") {
        score += 20;
    }

    if has_audio {
        score += 20;
    }
    if ext == "mp4" {
        score += 15;
    }
    if q.contains("no_watermark") || q.contains("no watermark") || q.contains("nowm") {
        score += 30;
    }
    if q.contains("watermark") && !q.contains("no") {
        score -= 15;
    }
    if q.contains("1080") || q.contains("fhd") {
        score += 25;
    } else if q.contains("720") || q.contains("hd") {
        score += 20;
    } else if q.contains("480") || q.contains("sd") {
        score += 10;
    }

    score
}

fn collect_candidates_from_array(arr: &[Value], input_url: &str, out: &mut Vec<MediaCandidate>) {
    for item in arr {
        if let Some(url_str) = non_empty_str(Some(item)) {
            if is_http_url(&url_str) && url_str != input_url {
                let ext = guess_extension(None, None, &url_str);
                let score = score_candidate(None, &ext, None, true);
                out.push(MediaCandidate {
                    url: url_str,
                    extension: ext,
                    quality: None,
                    thumbnail: None,
                    score,
                });
            }
            continue;
        }

        let Some(url_str) = first_str(
            item,
            &[
                "url",
                "download_url",
                "downloadUrl",
                "video_url",
                "videoUrl",
                "hdplay",
                "play",
                "src",
                "link",
            ],
        ) else {
            continue;
        };

        if !is_http_url(&url_str) || url_str == input_url {
            continue;
        }

        let media_type = first_str(item, &["type", "media_type", "mediaType", "kind"]);
        let mime = first_str(item, &["mime", "mimeType", "mime_type"]);
        let ext_hint = first_str(item, &["extension", "ext", "format"]);
        let quality = first_str(item, &["quality", "resolution", "label", "qualityLabel"]);
        let thumbnail = first_str(item, &["thumbnail", "thumb", "cover", "poster", "image"]);
        let has_audio = item
            .get("audioAvailable")
            .or_else(|| item.get("hasAudio"))
            .and_then(Value::as_bool)
            .unwrap_or(true);

        let ext = guess_extension(ext_hint.as_deref(), mime.as_deref(), &url_str);
        let score = score_candidate(media_type.as_deref(), &ext, quality.as_deref(), has_audio);

        out.push(MediaCandidate {
            url: url_str,
            extension: ext,
            quality,
            thumbnail,
            score,
        });
    }
}

fn extract_best_media(primary: &Value, root: &Value, input_url: &str) -> Option<MediaCandidate> {
    let mut candidates: Vec<MediaCandidate> = Vec::new();

    for src in [primary, root] {
        for array_key in ["medias", "media", "formats", "videos", "downloads", "links", "items", "urls"] {
            if let Some(arr) = src.get(array_key).and_then(Value::as_array) {
                collect_candidates_from_array(arr, input_url, &mut candidates);
            }
        }

        if let Some(arr) = src.as_array() {
            collect_candidates_from_array(arr, input_url, &mut candidates);
        }

        // CHECK COMMON DIRECT LINK FIELDS (HDPLAY, PLAY, VIDEO_URL, DOWNLOAD_URL, HD, SD, VIDEO, URL)
        for (key, quality_hint, bonus) in [
            ("hdplay", Some("HD"), 35),
            ("video_url", Some("HD"), 30),
            ("videoUrl", Some("HD"), 30),
            ("download_url", None, 25),
            ("downloadUrl", None, 25),
            ("hd", Some("HD"), 25),
            ("play", Some("SD"), 20),
            ("sd", Some("SD"), 15),
            ("video", None, 20),
            ("media_url", None, 15),
            ("url", None, 5),
        ] {
            if let Some(url_str) = non_empty_str(src.get(key)) {
                if is_http_url(&url_str) && url_str != input_url {
                    let ext = guess_extension(None, None, &url_str);
                    let score = score_candidate(Some("video"), &ext, quality_hint, true) + bonus;
                    candidates.push(MediaCandidate {
                        url: url_str,
                        extension: ext,
                        quality: quality_hint.map(ToString::to_string),
                        thumbnail: None,
                        score,
                    });
                }
            }
        }
    }

    candidates.sort_by(|a, b| b.score.cmp(&a.score));
    candidates.into_iter().next()
}

fn extract_error_from_json(json: &Value) -> Option<String> {
    if let Some(msg) = first_str(json, &["error", "message", "detail"]) {
        let is_explicit_error = json.get("error").is_some()
            || matches!(json.get("success"), Some(Value::Bool(false)))
            || matches!(json.get("ok"), Some(Value::Bool(false)))
            || json
                .get("status")
                .and_then(Value::as_str)
                .is_some_and(|s| s.eq_ignore_ascii_case("error") || s.eq_ignore_ascii_case("fail"));
        if is_explicit_error {
            return Some(msg);
        }
    }
    None
}

/// CALLS GET /FETCH?URL=... ON RAPIDAPI AND EXTRACTS THE CLEAN VIDEO DETAILS AND DOWNLOAD LINK.
pub async fn fetch_web_media(
    client: &Client,
    api_key: &str,
    url: &str,
) -> Result<WebMediaInfo, String> {
    let headers = build_web_rapidapi_headers(api_key)?;

    let request = client
        .get(WEB_FETCH_ENDPOINT)
        .headers(headers)
        .query(&[("url", url)])
        .build()
        .map_err(|e| format!("Error construyendo petición /fetch: {e}"))?;

    let response = client
        .execute(request)
        .await
        .map_err(|e| format!("Error de red al consultar la API web: {e}"))?;

    let status = response.status();
    let body_text = response
        .text()
        .await
        .map_err(|e| format!("No se pudo leer la respuesta de /fetch: {e}"))?;

    println!("[web-downloader] Respuesta /fetch (HTTP {status}): {}", body_text.chars().take(600).collect::<String>());

    if !status.is_success() {
        let detail = serde_json::from_str::<Value>(&body_text)
            .ok()
            .and_then(|v| first_str(&v, &["message", "error", "detail"]))
            .unwrap_or_else(|| body_text.trim().chars().take(180).collect());
        return if detail.is_empty() {
            Err(format!("La API respondió con error HTTP {status}."))
        } else {
            Err(format!("La API respondió con error HTTP {status}: {detail}"))
        };
    }

    let root: Value = serde_json::from_str(&body_text)
        .map_err(|e| format!("No se pudo interpretar la respuesta JSON de /fetch: {e}"))?;

    if let Some(err_msg) = extract_error_from_json(&root) {
        return Err(err_msg);
    }

    let primary = root
        .get("data")
        .filter(|v| v.is_object())
        .or_else(|| root.get("result").filter(|v| v.is_object()))
        .unwrap_or(&root);

    let best = extract_best_media(primary, &root, url).ok_or_else(|| {
        "No se encontró un archivo descargable para este enlace. Verifica que sea público y soportado."
            .to_string()
    })?;

    let platform = first_str(primary, &["platform", "source", "service", "site"])
        .or_else(|| first_str(&root, &["platform", "source", "service", "site"]))
        .unwrap_or_else(|| detect_platform_name(url));

    let raw_title = first_str(primary, &["title", "caption", "desc", "description", "text"])
        .or_else(|| first_str(&root, &["title", "caption", "desc", "description", "text"]))
        .unwrap_or_else(|| format!("Video de {platform}"));

    let title: String = raw_title
        .lines()
        .next()
        .unwrap_or(&raw_title)
        .trim()
        .chars()
        .take(140)
        .collect();

    let author = extract_author(primary, &root);
    let duration_seconds = extract_duration(primary, &root);
    let thumbnail_url = first_str(
        primary,
        &["thumbnail", "thumbnail_url", "thumbnailUrl", "cover", "cover_url", "thumb", "poster", "image", "picture"],
    )
    .or_else(|| {
        first_str(
            &root,
            &["thumbnail", "thumbnail_url", "thumbnailUrl", "cover", "cover_url", "thumb", "poster", "image", "picture"],
        )
    })
    .or(best.thumbnail);

    let final_title = if title.is_empty() {
        format!("Video de {platform}")
    } else {
        title
    };

    Ok(WebMediaInfo {
        platform,
        title: final_title,
        author,
        duration_seconds,
        thumbnail_url,
        download_url: best.url,
        extension: best.extension,
        quality: best.quality,
        available_resolutions: None,
    })
}
