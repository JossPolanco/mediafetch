//! PURE-RUST MP3 METADATA TAGGER (ID3V2.3).
//!
//! WRITES CUSTOM TAGS (TITLE, ARTIST, ALBUM, TRACK NUMBER, YEAR, GENRE) DIRECTLY TO MP3 FILES
//! ON BOTH DESKTOP AND ANDROID WITHOUT NEEDING EXTERNAL TOOLS.

use std::path::Path;

use crate::downloader::models::MediaMetadataTags;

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

/// BUILDS A COMPLETE ID3V2.3 HEADER AND FRAMES FROM THE USER'S METADATA TAGS.
pub fn build_id3v23_tag(tags: &MediaMetadataTags) -> Option<Vec<u8>> {
    let mut frames = Vec::new();

    let entries: [(&[u8; 4], Option<&str>); 6] = [
        (b"TIT2", tags.title.as_deref()),
        (b"TPE1", tags.artist.as_deref()),
        (b"TALB", tags.album.as_deref()),
        (b"TRCK", tags.track_number.as_deref()),
        (b"TYER", tags.year.as_deref()),
        (b"TCON", tags.genre.as_deref()),
    ];

    for (frame_id, raw_value) in entries {
        if let Some(clean) = raw_value.map(str::trim).filter(|s| !s.is_empty()) {
            frames.extend_from_slice(&build_id3v23_text_frame(frame_id, clean));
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

/// REPLACES OR ADDS ID3V2.3 METADATA TAGS ON AN MP3 FILE SAVED ON DISK.
pub async fn write_mp3_id3_tags(file_path: &Path, tags: &MediaMetadataTags) -> Result<bool, String> {
    let Some(new_tag) = build_id3v23_tag(tags) else {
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
    fn builds_valid_id3v23_header_with_unicode_tags() {
        let tags = MediaMetadataTags {
            title: Some("Canción de Prueba".to_string()),
            artist: Some("Artista Ñ".to_string()),
            album: Some("Álbum 2026".to_string()),
            track_number: Some("3/12".to_string()),
            year: Some("2026".to_string()),
            genre: Some("Rock".to_string()),
        };

        let tag = build_id3v23_tag(&tags).expect("should build id3 tag");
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
    }

    #[test]
    fn skips_existing_id3v2_tag_when_rewriting() {
        let tags = MediaMetadataTags {
            artist: Some("First Artist".to_string()),
            ..Default::default()
        };
        let mut mp3 = build_id3v23_tag(&tags).expect("tag");
        let fake_audio = [0xFFu8, 0xFB, 0x90, 0x64];
        mp3.extend_from_slice(&fake_audio);

        let audio_start = find_mp3_audio_start(&mp3);
        assert_eq!(&mp3[audio_start..], &fake_audio);
    }
}
