//! PURE-RUST MP3 METADATA AND COVER ART TAGGER (ID3V2.3).
//!
//! WRITES CUSTOM TAGS (TITLE, ARTIST, ALBUM, TRACK NUMBER, YEAR, GENRE) AND OPTIONAL
//! FRONT COVER ART (APIC) DIRECTLY TO MP3 FILES ON BOTH DESKTOP AND ANDROID.

use std::path::Path;
use std::time::Duration;

use reqwest::Client;

use crate::downloader::models::MediaMetadataTags;

const MAX_COVER_ART_BYTES: usize = 5 * 1024 * 1024; // 5 MB SAFETY LIMIT FOR COVER IMAGES

/// IMAGE BYTES AND MIME TYPE READY TO BE EMBEDDED AS MP3 COVER ART.
#[derive(Debug, Clone)]
pub struct CoverArt {
    pub mime_type: String,
    pub data: Vec<u8>,
}

/// ENCODES AN INTEGER AS A 4-BYTE ID3V2 SYNCHSAFE VALUE (7 BITS PER BYTE).
fn encode_synchsafe_u32(value: u32) -> [u8; 4] {
    [
        ((value >> 21) & 0x7f) as u8,
        ((value >> 14) & 0x7f) as u8,
        ((value >> 7) & 0x7f) as u8,
        (value & 0x7f) as u8,
    ]
}

/// DECODES A 4-BYTE ID3V2 SYNCHSAFE INTEGER.
fn decode_synchsafe_u32(bytes: &[u8]) -> u32 {
    ((u32::from(bytes[0] & 0x7f)) << 21)
        | ((u32::from(bytes[1] & 0x7f)) << 14)
        | ((u32::from(bytes[2] & 0x7f)) << 7)
        | u32::from(bytes[3] & 0x7f)
}

/// BUILDS ONE ID3V2.3 TEXT FRAME USING UTF-16LE WITH BOM FOR FULL UNICODE SUPPORT.
fn build_id3v23_text_frame(frame_id: &[u8; 4], value: &str) -> Vec<u8> {
    let mut payload = Vec::with_capacity(3 + value.len() * 2);
    // TEXT ENCODING 0X01 = UTF-16 WITH BOM (FF FE FOR LITTLE-ENDIAN)
    payload.push(0x01);
    payload.push(0xFF);
    payload.push(0xFE);
    for unit in value.encode_utf16() {
        payload.extend_from_slice(&unit.to_le_bytes());
    }

    let size = payload.len() as u32;
    let mut frame = Vec::with_capacity(10 + payload.len());
    frame.extend_from_slice(frame_id);
    frame.extend_from_slice(&size.to_be_bytes());
    frame.extend_from_slice(&[0x00, 0x00]); // FRAME FLAGS
    frame.extend_from_slice(&payload);
    frame
}

/// BUILDS AN ID3V2.3 APIC FRAME CONTAINING THE FRONT COVER ART IMAGE.
fn build_id3v23_apic_frame(cover: &CoverArt) -> Vec<u8> {
    let mime_bytes = cover.mime_type.as_bytes();
    let payload_len = 1 + mime_bytes.len() + 1 + 1 + 1 + cover.data.len();
    let mut payload = Vec::with_capacity(payload_len);
    payload.push(0x00); // TEXT ENCODING: ISO-8859-1
    payload.extend_from_slice(mime_bytes);
    payload.push(0x00); // NULL TERMINATOR FOR MIME TYPE
    payload.push(0x03); // PICTURE TYPE 0X03 = FRONT COVER
    payload.push(0x00); // EMPTY DESCRIPTION (NULL TERMINATED)
    payload.extend_from_slice(&cover.data);

    let size = payload.len() as u32;
    let mut frame = Vec::with_capacity(10 + payload.len());
    frame.extend_from_slice(b"APIC");
    frame.extend_from_slice(&size.to_be_bytes());
    frame.extend_from_slice(&[0x00, 0x00]); // FRAME FLAGS
    frame.extend_from_slice(&payload);
    frame
}

/// DETECTS THE IMAGE MIME TYPE FROM MAGIC BYTES OR THE HTTP CONTENT-TYPE HEADER.
fn detect_image_mime(bytes: &[u8], header_mime: Option<&str>) -> String {
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return "image/jpeg".to_string();
    }
    if bytes.len() >= 8 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" {
        return "image/png".to_string();
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return "image/webp".to_string();
    }
    if let Some(mime) = header_mime {
        let base = mime.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
        if base.starts_with("image/") {
            return base;
        }
    }
    "image/jpeg".to_string()
}

/// DECODES A STANDARD BASE64 STRING INTO RAW BYTES WITHOUT EXTERNAL DEPENDENCIES.
fn decode_base64(input: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity((input.len() * 3) / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;

    for b in input.bytes() {
        if b.is_ascii_whitespace() {
            continue;
        }
        if b == b'=' {
            break;
        }
        let val: u8 = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return Err("La imagen en Base64 contiene caracteres inválidos.".to_string()),
        };

        buf = (buf << 6) | u32::from(val);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }

    Ok(out)
}

/// PARSES A DATA URI IMAGE (FOR EXAMPLE: "DATA:IMAGE/PNG;BASE64,...") INTO COVER ART BYTES.
fn decode_data_uri_cover_art(data_uri: &str) -> Result<CoverArt, String> {
    let rest = data_uri
        .strip_prefix("data:")
        .ok_or_else(|| "Formato data URI inválido para la carátula.".to_string())?;
    let (meta, b64_payload) = rest
        .split_once(',')
        .ok_or_else(|| "La imagen seleccionada no tiene contenido válido.".to_string())?;

    if !meta.to_ascii_lowercase().contains(";base64") {
        return Err("Solo se admiten imágenes codificadas en Base64.".to_string());
    }

    let header_mime = meta.split(';').next().map(str::trim);
    let bytes = decode_base64(b64_payload)?;

    if bytes.is_empty() {
        return Err("La imagen seleccionada está vacía.".to_string());
    }
    if bytes.len() > MAX_COVER_ART_BYTES {
        return Err("La imagen de carátula supera el límite máximo de 5 MB.".to_string());
    }

    let mime_type = detect_image_mime(&bytes, header_mime);
    Ok(CoverArt {
        mime_type,
        data: bytes,
    })
}

/// DOWNLOADS A THUMBNAIL IMAGE FROM AN HTTP URL OR DECODES A LOCAL DATA URI TO EMBED AS MP3 COVER ART.
pub async fn fetch_cover_art(client: &Client, url: &str) -> Result<CoverArt, String> {
    let trimmed = url.trim();
    if trimmed.starts_with("data:") {
        return decode_data_uri_cover_art(trimmed);
    }
    if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
        return Err("URL de miniatura inválida para carátula.".to_string());
    }

    let response = client
        .get(trimmed)
        .timeout(Duration::from_secs(10))
        .header(
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36",
        )
        .send()
        .await
        .map_err(|e| format!("No se pudo descargar la carátula: {e}"))?;

    if !response.status().is_success() {
        return Err(format!(
            "El servidor de la carátula respondió con HTTP {}.",
            response.status()
        ));
    }

    let header_mime = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(ToString::to_string);

    let bytes = response
        .bytes()
        .await
        .map_err(|e| format!("No se pudieron leer los bytes de la carátula: {e}"))?;

    if bytes.is_empty() {
        return Err("La imagen de carátula recibida está vacía.".to_string());
    }
    if bytes.len() > MAX_COVER_ART_BYTES {
        return Err("La imagen de carátula supera el límite máximo de 5 MB.".to_string());
    }

    let mime_type = detect_image_mime(&bytes, header_mime.as_deref());
    Ok(CoverArt {
        mime_type,
        data: bytes.to_vec(),
    })
}

/// BUILDS A COMPLETE ID3V2.3 HEADER AND FRAMES FROM TEXT METADATA AND OPTIONAL COVER ART.
pub fn build_id3v23_tag(
    tags: Option<&MediaMetadataTags>,
    cover: Option<&CoverArt>,
) -> Option<Vec<u8>> {
    let mut frames = Vec::new();

    if let Some(meta) = tags {
        let entries: [(&[u8; 4], Option<&str>); 6] = [
            (b"TIT2", meta.title.as_deref()),
            (b"TPE1", meta.artist.as_deref()),
            (b"TALB", meta.album.as_deref()),
            (b"TRCK", meta.track_number.as_deref()),
            (b"TYER", meta.year.as_deref()),
            (b"TCON", meta.genre.as_deref()),
        ];

        for (frame_id, raw_value) in entries {
            if let Some(clean) = raw_value.map(str::trim).filter(|s| !s.is_empty()) {
                frames.extend_from_slice(&build_id3v23_text_frame(frame_id, clean));
            }
        }
    }

    if let Some(art) = cover {
        if !art.data.is_empty() {
            frames.extend_from_slice(&build_id3v23_apic_frame(art));
        }
    }

    if frames.is_empty() {
        return None;
    }

    let mut tag = Vec::with_capacity(10 + frames.len());
    tag.extend_from_slice(b"ID3");
    tag.extend_from_slice(&[0x03, 0x00]); // VERSION 2.3.0
    tag.push(0x00); // HEADER FLAGS
    tag.extend_from_slice(&encode_synchsafe_u32(frames.len() as u32));
    tag.extend_from_slice(&frames);
    Some(tag)
}

/// RETURNS THE BYTE OFFSET WHERE ACTUAL MP3 AUDIO DATA STARTS (SKIPPING ANY EXISTING ID3V2 TAG).
fn find_mp3_audio_start(data: &[u8]) -> usize {
    if data.len() >= 10 && &data[0..3] == b"ID3" {
        let flags = data[5];
        let body_size = decode_synchsafe_u32(&data[6..10]) as usize;
        let footer_size = if (flags & 0x10) != 0 { 10 } else { 0 };
        let total = 10usize.saturating_add(body_size).saturating_add(footer_size);
        if total <= data.len() {
            return total;
        }
    }
    0
}

/// REPLACES OR ADDS ID3V2.3 METADATA TAGS AND OPTIONAL COVER ART ON AN MP3 FILE SAVED ON DISK.
pub async fn write_mp3_id3_tags(
    file_path: &Path,
    tags: Option<&MediaMetadataTags>,
    cover: Option<&CoverArt>,
) -> Result<bool, String> {
    let Some(new_tag) = build_id3v23_tag(tags, cover) else {
        return Ok(false);
    };

    let existing_bytes = tokio::fs::read(file_path)
        .await
        .map_err(|e| format!("No se pudo leer el archivo MP3 para escribir metadatos: {e}"))?;

    let audio_start = find_mp3_audio_start(&existing_bytes);
    let audio_slice = &existing_bytes[audio_start..];

    let mut output = Vec::with_capacity(new_tag.len() + audio_slice.len());
    output.extend_from_slice(&new_tag);
    output.extend_from_slice(audio_slice);

    tokio::fs::write(file_path, &output)
        .await
        .map_err(|e| format!("No se pudo guardar el archivo MP3 con los metadatos: {e}"))?;

    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_valid_id3v23_header_with_unicode_tags_and_cover_art() {
        let tags = MediaMetadataTags {
            title: Some("Canción de Prueba".to_string()),
            artist: Some("Artista Ñ".to_string()),
            album: Some("Álbum 2026".to_string()),
            track_number: Some("3/12".to_string()),
            year: Some("2026".to_string()),
            genre: Some("Rock".to_string()),
        };
        let cover = CoverArt {
            mime_type: "image/jpeg".to_string(),
            data: vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10],
        };

        let tag = build_id3v23_tag(Some(&tags), Some(&cover)).expect("should build id3 tag");
        assert_eq!(&tag[0..3], b"ID3");
        assert_eq!(&tag[3..5], &[0x03, 0x00]);
        let declared_size = decode_synchsafe_u32(&tag[6..10]) as usize;
        assert_eq!(declared_size, tag.len() - 10);
        assert!(tag.windows(4).any(|w| w == b"TIT2"));
        assert!(tag.windows(4).any(|w| w == b"TPE1"));
        assert!(tag.windows(4).any(|w| w == b"TALB"));
        assert!(tag.windows(4).any(|w| w == b"TRCK"));
        assert!(tag.windows(4).any(|w| w == b"TYER"));
        assert!(tag.windows(4).any(|w| w == b"TCON"));
        assert!(tag.windows(4).any(|w| w == b"APIC"));
        assert!(tag.windows(10).any(|w| w == b"image/jpeg"));
    }

    #[test]
    fn builds_cover_art_only_tag_when_text_metadata_is_empty() {
        let cover = CoverArt {
            mime_type: "image/png".to_string(),
            data: vec![0x89, 0x50, 0x4E, 0x47],
        };

        let tag = build_id3v23_tag(None, Some(&cover)).expect("should build cover-only tag");
        assert!(tag.windows(4).any(|w| w == b"APIC"));
        assert!(!tag.windows(4).any(|w| w == b"TIT2"));
    }

    #[test]
    fn decodes_base64_data_uri_cover_art() {
        // 8-BYTE PNG HEADER IN BASE64: 89 50 4E 47 0D 0A 1A 0A
        let data_uri = "data:image/png;base64,iVBORw0KGgo=";
        let cover = decode_data_uri_cover_art(data_uri).expect("should decode data uri");
        assert_eq!(cover.mime_type, "image/png");
        assert_eq!(&cover.data, b"\x89PNG\r\n\x1a\n");
    }

    #[test]
    fn skips_existing_id3v2_tag_when_rewriting() {
        let tags = MediaMetadataTags {
            artist: Some("First Artist".to_string()),
            ..Default::default()
        };
        let mut mp3 = build_id3v23_tag(Some(&tags), None).expect("tag");
        let fake_audio = [0xFFu8, 0xFB, 0x90, 0x64];
        mp3.extend_from_slice(&fake_audio);

        let audio_start = find_mp3_audio_start(&mp3);
        assert_eq!(&mp3[audio_start..], &fake_audio);
    }
}
