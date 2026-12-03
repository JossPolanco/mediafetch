use std::collections::HashSet;
use std::time::Duration;

use reqwest::header::{HeaderMap, HeaderValue};
use reqwest::Client;
use serde_json::Value;

use crate::downloader::models::{PlaylistEntry, PlaylistInfo, YouTubeSearchItem};
use crate::downloader::web_api::WEB_RAPID_API_HOST;

const YOUTUBE_RESULTS_URL: &str = "https://www.youtube.com/results";
const YOUTUBE_PLAYLIST_URL: &str = "https://www.youtube.com/playlist";
const RAPID_YOUTUBE_SEARCH_URL: &str =
    "https://instagram-tiktok-youtube-downloader.p.rapidapi.com/youtube/search";
const MAX_SEARCH_RESULTS: usize = 5;

fn is_valid_video_id(id: &str) -> bool {
    id.len() == 11
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn extract_json_object_starting_at(s: &str, open_brace_idx: usize) -> Option<&str> {
    let bytes = s.as_bytes();
    if bytes.get(open_brace_idx) != Some(&b'{') {
        return None;
    }

    let mut depth: usize = 0;
    let mut in_string = false;
    let mut escaped = false;

    for (offset, &b) in bytes[open_brace_idx..].iter().enumerate() {
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
            continue;
        }

        match b {
            b'"' => in_string = true,
            b'{' => depth += 1,
            b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(&s[open_brace_idx..=open_brace_idx + offset]);
                }
            }
            _ => {}
        }
    }

    None
}

fn extract_yt_initial_data(html: &str) -> Option<Value> {
    let markers = [
        "var ytInitialData = ",
        "window[\"ytInitialData\"] = ",
        "ytInitialData = ",
    ];

    for marker in markers {
        if let Some(pos) = html.find(marker) {
            let after_marker = pos + marker.len();
            if let Some(rel_brace) = html[after_marker..].find('{') {
                let start = after_marker + rel_brace;
                if let Some(json_slice) = extract_json_object_starting_at(html, start) {
                    if let Ok(parsed) = serde_json::from_str::<Value>(json_slice) {
                        return Some(parsed);
                    }
                }
            }
        }
    }

    None
}

fn extract_yt_text(field: Option<&Value>) -> Option<String> {
    let field = field?;
    if let Some(simple) = field.get("simpleText").and_then(Value::as_str) {
        let trimmed = simple.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    if let Some(runs) = field.get("runs").and_then(Value::as_array) {
        let joined: String = runs
            .iter()
            .filter_map(|r| r.get("text").and_then(Value::as_str))
            .collect();
        let trimmed = joined.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    if let Some(s) = field.as_str() {
        let trimmed = s.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    None
}

fn collect_video_renderers(
    value: &Value,
    limit: usize,
    seen: &mut HashSet<String>,
    out: &mut Vec<YouTubeSearchItem>,
) {
    if out.len() >= limit {
        return;
    }

    match value {
        Value::Object(map) => {
            if let Some(vr) = map.get("videoRenderer") {
                if let Some(video_id) = vr.get("videoId").and_then(Value::as_str) {
                    if is_valid_video_id(video_id) && seen.insert(video_id.to_string()) {
                        if let Some(title) = extract_yt_text(vr.get("title")) {
                            let channel = extract_yt_text(vr.get("ownerText"))
                                .or_else(|| extract_yt_text(vr.get("longBylineText")))
                                .or_else(|| extract_yt_text(vr.get("shortBylineText")));
                            let duration_text = extract_yt_text(vr.get("lengthText"));

                            out.push(YouTubeSearchItem {
                                video_id: video_id.to_string(),
                                url: format!("https://www.youtube.com/watch?v={video_id}"),
                                title,
                                channel,
                                duration_text,
                                thumbnail_url: format!(
                                    "https://i.ytimg.com/vi/{video_id}/mqdefault.jpg"
                                ),
                            });
                            if out.len() >= limit {
                                return;
                            }
                        }
                    }
                }
            }

            for child in map.values() {
                collect_video_renderers(child, limit, seen, out);
                if out.len() >= limit {
                    return;
                }
            }
        }
        Value::Array(items) => {
            for child in items {
                collect_video_renderers(child, limit, seen, out);
                if out.len() >= limit {
                    return;
                }
            }
        }
        _ => {}
    }
}

async fn search_youtube_direct(
    client: &Client,
    query: &str,
    limit: usize,
) -> Result<Vec<YouTubeSearchItem>, String> {
    let response = client
        .get(YOUTUBE_RESULTS_URL)
        .timeout(Duration::from_secs(8))
        .query(&[("search_query", query), ("sp", "EgIQAQ==")])
        .header(
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36",
        )
        .header("Accept-Language", "es-ES,es;q=0.9,en;q=0.8")
        .header("Cookie", "CONSENT=YES+cb; SOCS=CAI")
        .send()
        .await
        .map_err(|e| format!("Error buscando en YouTube: {e}"))?;

    if !response.status().is_success() {
        return Err(format!("YouTube respondió con HTTP {}", response.status()));
    }

    let html = response
        .text()
        .await
        .map_err(|e| format!("No se pudo leer la respuesta de YouTube: {e}"))?;

    let initial_data = extract_yt_initial_data(&html)
        .ok_or_else(|| "No se pudo extraer ytInitialData de la búsqueda.".to_string())?;

    let mut seen = HashSet::new();
    let mut results = Vec::with_capacity(limit);
    collect_video_renderers(&initial_data, limit, &mut seen, &mut results);

    Ok(results)
}

fn format_seconds_as_duration(secs: u64) -> String {
    let hours = secs / 3600;
    let minutes = (secs % 3600) / 60;
    let seconds = secs % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

fn parse_rapidapi_search_items(root: &Value, limit: usize) -> Vec<YouTubeSearchItem> {
    let candidates = root
        .get("results")
        .and_then(Value::as_array)
        .or_else(|| root.get("items").and_then(Value::as_array))
        .or_else(|| root.get("videos").and_then(Value::as_array))
        .or_else(|| root.get("data").and_then(Value::as_array))
        .or_else(|| {
            root.get("data")
                .and_then(|d| d.get("results").or_else(|| d.get("items")).or_else(|| d.get("videos")))
                .and_then(Value::as_array)
        })
        .or_else(|| root.as_array());

    let Some(arr) = candidates else {
        return Vec::new();
    };

    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(limit);

    for item in arr {
        if out.len() >= limit {
            break;
        }

        let video_id = item
            .get("videoId")
            .or_else(|| item.get("video_id"))
            .or_else(|| item.get("id"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|id| is_valid_video_id(id));

        let Some(video_id) = video_id else {
            continue;
        };

        if !seen.insert(video_id.to_string()) {
            continue;
        }

        let Some(title) = item
            .get("title")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|t| !t.is_empty())
        else {
            continue;
        };

        let channel = item
            .get("author")
            .and_then(|a| {
                a.as_str()
                    .or_else(|| a.get("name").and_then(Value::as_str))
                    .or_else(|| a.get("title").and_then(Value::as_str))
            })
            .or_else(|| item.get("channel").and_then(Value::as_str))
            .or_else(|| item.get("channelTitle").and_then(Value::as_str))
            .or_else(|| item.get("channelName").and_then(Value::as_str))
            .map(str::trim)
            .filter(|c| !c.is_empty())
            .map(ToString::to_string);

        let duration_text = item
            .get("durationText")
            .or_else(|| item.get("duration_text"))
            .or_else(|| item.get("lengthText"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|d| !d.is_empty())
            .map(ToString::to_string)
            .or_else(|| match item.get("duration") {
                Some(Value::String(s)) if !s.trim().is_empty() => Some(s.trim().to_string()),
                Some(Value::Number(n)) => n.as_u64().filter(|&s| s > 0).map(format_seconds_as_duration),
                _ => None,
            });

        let thumbnail_url = item
            .get("thumbnail")
            .and_then(Value::as_str)
            .filter(|t| t.starts_with("http://") || t.starts_with("https://"))
            .map(ToString::to_string)
            .unwrap_or_else(|| format!("https://i.ytimg.com/vi/{video_id}/mqdefault.jpg"));

        out.push(YouTubeSearchItem {
            video_id: video_id.to_string(),
            url: format!("https://www.youtube.com/watch?v={video_id}"),
            title: title.to_string(),
            channel,
            duration_text,
            thumbnail_url,
        });
    }

    out
}

async fn search_youtube_rapidapi_fallback(
    client: &Client,
    api_key: &str,
    query: &str,
    limit: usize,
) -> Result<Vec<YouTubeSearchItem>, String> {
    let mut headers = HeaderMap::new();
    headers.insert(
        "x-rapidapi-key",
        HeaderValue::from_str(api_key)
            .map_err(|e| format!("API Key inválida para búsqueda: {e}"))?,
    );
    headers.insert(
        "x-rapidapi-host",
        HeaderValue::from_static(WEB_RAPID_API_HOST),
    );

    for param_name in ["query", "q"] {
        let resp = client
            .get(RAPID_YOUTUBE_SEARCH_URL)
            .timeout(Duration::from_secs(10))
            .headers(headers.clone())
            .query(&[(param_name, query)])
            .send()
            .await
            .map_err(|e| format!("Error consultando búsqueda en RapidAPI: {e}"))?;

        if !resp.status().is_success() {
            continue;
        }

        let body = resp
            .text()
            .await
            .map_err(|e| format!("Error leyendo respuesta de búsqueda: {e}"))?;

        if let Ok(json) = serde_json::from_str::<Value>(&body) {
            let items = parse_rapidapi_search_items(&json, limit);
            if !items.is_empty() {
                return Ok(items);
            }
        }
    }

    Ok(Vec::new())
}

/// SEARCHES YOUTUBE AND RETURNS AT MOST 5 RESULTS.
/// TRIES FREE DIRECT YOUTUBE SEARCH FIRST AND USES RAPIDAPI /YOUTUBE/SEARCH AS A BACKUP.
pub async fn search_youtube(
    query: &str,
    limit: Option<usize>,
    rapidapi_web_key: Option<&str>,
) -> Result<Vec<YouTubeSearchItem>, String> {
    let trimmed = query.trim();
    if trimmed.chars().count() < 2 {
        return Ok(Vec::new());
    }

    let capped_limit = limit.unwrap_or(MAX_SEARCH_RESULTS).clamp(1, MAX_SEARCH_RESULTS);

    let client = Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| format!("No se pudo inicializar el cliente HTTP: {e}"))?;

    match search_youtube_direct(&client, trimmed, capped_limit).await {
        Ok(items) if !items.is_empty() => Ok(items),
        direct_res => {
            if let Some(api_key) = rapidapi_web_key {
                if let Ok(fallback_items) =
                    search_youtube_rapidapi_fallback(&client, api_key, trimmed, capped_limit).await
                {
                    if !fallback_items.is_empty() {
                        return Ok(fallback_items);
                    }
                }
            }
            direct_res
        }
    }
}

/// EXTRACTS THE LIST QUERY PARAMETER FROM A YOUTUBE PLAYLIST OR WATCH URL.
fn extract_playlist_id_from_url(url: &str) -> Option<String> {
    let query = url.split_once('?')?.1;
    for pair in query.split('&') {
        let Some((k, v)) = pair.split_once('=') else {
            continue;
        };
        if k.eq_ignore_ascii_case("list") {
            let cleaned = v.split('#').next().unwrap_or(v).trim();
            if !cleaned.is_empty() {
                return Some(cleaned.to_string());
            }
        }
    }
    None
}

/// RECURSIVELY COLLECTS ALL PLAYLISTVIDEORENDERER ITEMS FROM YOUTUBE INITIAL DATA JSON.
fn collect_playlist_video_renderers(
    value: &Value,
    seen: &mut HashSet<String>,
    out: &mut Vec<PlaylistEntry>,
) {
    match value {
        Value::Object(map) => {
            if let Some(pvr) = map.get("playlistVideoRenderer") {
                if let Some(video_id) = pvr.get("videoId").and_then(Value::as_str) {
                    if is_valid_video_id(video_id) && seen.insert(video_id.to_string()) {
                        let title = extract_yt_text(pvr.get("title"))
                            .unwrap_or_else(|| format!("Video {}", out.len() + 1));
                        let lower_title = title.to_ascii_lowercase();
                        if lower_title != "[deleted video]" && lower_title != "[private video]" {
                            let channel = extract_yt_text(pvr.get("shortBylineText"))
                                .or_else(|| extract_yt_text(pvr.get("longBylineText")));
                            let duration_seconds = pvr
                                .get("lengthSeconds")
                                .and_then(Value::as_str)
                                .and_then(|s| s.trim().parse::<u64>().ok())
                                .filter(|&s| s > 0);

                            out.push(PlaylistEntry {
                                id: video_id.to_string(),
                                url: format!("https://www.youtube.com/watch?v={video_id}"),
                                title,
                                channel,
                                duration_seconds,
                                thumbnail_url: Some(format!(
                                    "https://i.ytimg.com/vi/{video_id}/mqdefault.jpg"
                                )),
                            });
                        }
                    }
                }
            }

            for child in map.values() {
                collect_playlist_video_renderers(child, seen, out);
            }
        }
        Value::Array(items) => {
            for child in items {
                collect_playlist_video_renderers(child, seen, out);
            }
        }
        _ => {}
    }
}

/// FETCHES A YOUTUBE PLAYLIST DIRECTLY FROM YOUTUBE HTML (WORKS ON BOTH ANDROID AND DESKTOP WITHOUT RAPIDAPI QUOTA).
pub async fn fetch_youtube_playlist_direct(url: &str) -> Result<PlaylistInfo, String> {
    let list_id = extract_playlist_id_from_url(url).ok_or_else(|| {
        "El enlace no contiene un parámetro 'list=' válido de playlist.".to_string()
    })?;

    let client = Client::builder()
        .connect_timeout(Duration::from_secs(6))
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|e| format!("No se pudo inicializar el cliente HTTP: {e}"))?;

    let response = client
        .get(YOUTUBE_PLAYLIST_URL)
        .query(&[("list", list_id.as_str())])
        .header(
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36",
        )
        .header("Accept-Language", "es-ES,es;q=0.9,en;q=0.8")
        .header("Cookie", "CONSENT=YES+cb; SOCS=CAI")
        .send()
        .await
        .map_err(|e| format!("Error de red al obtener la playlist de YouTube: {e}"))?;

    if !response.status().is_success() {
        return Err(format!(
            "YouTube respondió con HTTP {} al leer la playlist.",
            response.status()
        ));
    }

    let html = response
        .text()
        .await
        .map_err(|e| format!("No se pudo leer la respuesta de la playlist: {e}"))?;

    let initial_data = extract_yt_initial_data(&html)
        .ok_or_else(|| "No se pudo extraer la información de la playlist de YouTube.".to_string())?;

    let title = initial_data
        .pointer("/metadata/playlistMetadataRenderer/title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .or_else(|| {
            extract_yt_text(initial_data.pointer("/header/playlistHeaderRenderer/title"))
        })
        .unwrap_or_else(|| "Playlist de YouTube".to_string());

    let channel = extract_yt_text(initial_data.pointer("/header/playlistHeaderRenderer/ownerText"))
        .or_else(|| {
            initial_data
                .pointer("/microformat/microformatDataRenderer/siteName")
                .and_then(Value::as_str)
                .map(ToString::to_string)
        });

    let mut seen = HashSet::new();
    let mut entries = Vec::new();
    collect_playlist_video_renderers(&initial_data, &mut seen, &mut entries);

    if entries.is_empty() {
        return Err(
            "No se encontraron videos públicos en esta playlist. Verifica que no sea privada."
                .to_string(),
        );
    }

    Ok(PlaylistInfo {
        title,
        channel,
        entries,
    })
}
