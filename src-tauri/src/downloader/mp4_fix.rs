use std::io::SeekFrom;
use std::path::Path;

use tokio::fs::OpenOptions;
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};

/// OFFICIAL AAC AUDIO SAMPLE RATES FROM THE ISO/IEC 14496-3 STANDARD.
const AAC_SAMPLE_RATES: [u32; 13] = [
    96000, 88200, 64000, 48000, 44100, 32000, 24000, 22050, 16000, 12000, 11025, 8000, 7350,
];

const MAX_MOOV_BYTES: u64 = 64 * 1024 * 1024; // SAFETY LIMIT OF 64 MB FOR THE MOOV HEADER SECTION

/// BUILDS THE 2-BYTE AUDIO CONFIGURATION HEADER FOR AAC-LC AUDIO.
fn build_aac_lc_asc(sample_rate: u32, channels: u16) -> [u8; 2] {
    let freq_idx = AAC_SAMPLE_RATES
        .iter()
        .position(|&sr| sr == sample_rate)
        .unwrap_or(4) as u8; // DEFAULT TO INDEX 4 (44100 HZ)

    let ch_cfg = if (1..=7).contains(&channels) {
        channels as u8
    } else {
        2
    };

    let audio_object_type: u8 = 2; // AAC-LC AUDIO TYPE
    let byte0 = (audio_object_type << 3) | (freq_idx >> 1);
    let byte1 = ((freq_idx & 1) << 7) | (ch_cfg << 3);
    [byte0, byte1]
}

/// READS A VARIABLE-SIZE LENGTH VALUE (1 TO 4 BYTES) USED INSIDE MP4 AUDIO DESCRIPTORS.
fn read_descr_len(buf: &[u8], pos: usize) -> Option<(usize, usize)> {
    let mut len: usize = 0;
    let mut read_bytes: usize = 0;

    while read_bytes < 4 {
        let b = *buf.get(pos + read_bytes)?;
        read_bytes += 1;
        len = (len << 7) | usize::from(b & 0x7f);
        if (b & 0x80) == 0 {
            return Some((len, read_bytes));
        }
    }

    Some((len, read_bytes))
}

/// WRITES A DESCRIPTOR LENGTH VALUE USING THE EXACT NUMBER OF BYTES (1 TO 4).
fn encode_descr_len(len: usize, width: usize) -> Vec<u8> {
    let mut out = vec![0u8; width];
    for (i, slot) in out.iter_mut().enumerate() {
        let shift = 7 * (width - 1 - i);
        let is_last = i + 1 == width;
        *slot = (((len >> shift) & 0x7f) as u8) | if is_last { 0x00 } else { 0x80 };
    }
    out
}

/// FIXES THE MP4A AUDIO HEADER IN MEMORY WITHOUT CHANGING ITS FILE SIZE
/// SO VIDEO AND AUDIO TIMING OFFSETS STAY VALID.
///
/// THIS FIXES TWO COMMON ISSUES FROM THE API VIDEO STREAM:
/// 1. MISSING AUDIO CONFIG TAG (0X05), WHICH CAUSES PLAYBACK ERRORS ON WINDOWS AND SILENCE ON ANDROID.
/// 2. EXTRA ZERO BYTES AT THE END OF THE AUDIO CONFIG, WHICH BREAKS STRICT ANDROID DECODERS.
fn patch_mp4a_in_place(mp4a: &mut [u8]) -> bool {
    if mp4a.len() < 36 || &mp4a[4..8] != b"mp4a" {
        return false;
    }

    let version = u16::from_be_bytes([mp4a[16], mp4a[17]]);
    let header_len = match version {
        0 => 36,
        1 => 52,
        2 => 72,
        _ => return false,
    };

    if mp4a.len() < header_len {
        return false;
    }

    let channels = u16::from_be_bytes([mp4a[24], mp4a[25]]);
    let sample_rate_int = u32::from(u16::from_be_bytes([mp4a[32], mp4a[33]]));
    let sample_rate = if sample_rate_int == 0 {
        44100
    } else {
        sample_rate_int
    };

    let mp4a_len = mp4a.len();
    let mut off = header_len;

    while off + 8 <= mp4a_len {
        let box_size =
            u32::from_be_bytes([mp4a[off], mp4a[off + 1], mp4a[off + 2], mp4a[off + 3]]) as usize;
        if box_size < 8 || off + box_size > mp4a_len {
            break;
        }

        if &mp4a[off + 4..off + 8] == b"esds" && box_size >= 20 {
            return patch_esds_inside_mp4a(mp4a, off, box_size, sample_rate, channels);
        }

        off += box_size;
    }

    false
}

fn patch_esds_inside_mp4a(
    mp4a: &mut [u8],
    esds_off: usize,
    esds_size: usize,
    sample_rate: u32,
    channels: u16,
) -> bool {
    let payload_start = esds_off + 12; // 4 BYTES SIZE + 4 BYTES 'ESDS' + 4 BYTES VERSION/FLAGS
    let esds_end = esds_off + esds_size;
    if payload_start >= esds_end {
        return false;
    }
    let payload_len = esds_end - payload_start;

    let mut q = payload_start;
    if *mp4a.get(q).unwrap_or(&0) != 0x03 {
        return false; // EXPECTED ES_DESCRTAG (0X03)
    }

    let Some((_es_len, es_len_bytes)) = read_descr_len(mp4a, q + 1) else {
        return false;
    };
    q += 1 + es_len_bytes;

    if q + 3 > esds_end {
        return false;
    }
    let es_flags = mp4a[q + 2];
    let mut es_hdr_len = 3usize;
    if (es_flags & 0x80) != 0 {
        es_hdr_len += 2;
    }
    if (es_flags & 0x40) != 0 {
        let url_len = usize::from(*mp4a.get(q + es_hdr_len).unwrap_or(&0));
        es_hdr_len += 1 + url_len;
    }
    if (es_flags & 0x20) != 0 {
        es_hdr_len += 2;
    }
    if q + es_hdr_len > esds_end {
        return false;
    }
    let es_header = mp4a[q..q + es_hdr_len].to_vec();
    q += es_hdr_len;

    if *mp4a.get(q).unwrap_or(&0) != 0x04 {
        return false; // EXPECTED DECODERCONFIGDESCRTAG (0X04)
    }
    let Some((dc_len, dc_len_bytes)) = read_descr_len(mp4a, q + 1) else {
        return false;
    };
    let dc_start = q + 1 + dc_len_bytes;
    let dc_end = dc_start + dc_len;
    if dc_start + 13 > dc_end || dc_end > esds_end {
        return false;
    }

    let object_type_indication = mp4a[dc_start];
    if object_type_indication != 0x40 {
        return false; // ONLY FIX AAC AUDIO TRACKS (0X40)
    }

    let dc_fixed_13 = mp4a[dc_start..dc_start + 13].to_vec();
    let dc_sub = &mp4a[dc_start + 13..dc_end];

    // CASE 1: THE AUDIO CONFIG TAG (0X05) IS COMPLETELY MISSING
    if dc_sub.is_empty() || dc_sub[0] != 0x05 {
        let asc = build_aac_lc_asc(sample_rate, channels);

        // MINIMUM SIZE NEEDED USING 1-BYTE LENGTHS FOR ALL 4 DESCRIPTORS (0X03, 0X04, 0X05, 0X06)
        let min_total = (1 + 1 + es_header.len())
            + (1 + 1 + dc_fixed_13.len())
            + (1 + 1 + asc.len())
            + (1 + 1 + 1);

        if payload_len < min_total || payload_len - min_total > 12 {
            return false;
        }

        let mut slack = payload_len - min_total;
        let mut widths = [1usize, 1, 1, 1];
        for w in widths.iter_mut().rev() {
            if slack == 0 {
                break;
            }
            let add = slack.min(3);
            *w += add;
            slack -= add;
        }

        let mut sl_tag = vec![0x06];
        sl_tag.extend_from_slice(&encode_descr_len(1, widths[3]));
        sl_tag.push(0x02);

        let mut dsi_tag = vec![0x05];
        dsi_tag.extend_from_slice(&encode_descr_len(asc.len(), widths[2]));
        dsi_tag.extend_from_slice(&asc);

        let mut dc_body = dc_fixed_13;
        dc_body.extend_from_slice(&dsi_tag);
        let mut dc_tag = vec![0x04];
        dc_tag.extend_from_slice(&encode_descr_len(dc_body.len(), widths[1]));
        dc_tag.extend_from_slice(&dc_body);

        let mut es_body = es_header;
        es_body.extend_from_slice(&dc_tag);
        es_body.extend_from_slice(&sl_tag);
        let mut es_tag = vec![0x03];
        es_tag.extend_from_slice(&encode_descr_len(es_body.len(), widths[0]));
        es_tag.extend_from_slice(&es_body);

        if es_tag.len() != payload_len {
            return false;
        }

        mp4a[payload_start..esds_end].copy_from_slice(&es_tag);
        println!(
            "[downloader] Pista de audio MP4 reparada in-place: inyectado AudioSpecificConfig ({:02x}{:02x}) para {} Hz / {} ch.",
            asc[0], asc[1], sample_rate, channels
        );
        return true;
    }

    // CASE 2: THE AUDIO CONFIG TAG (0X05) EXISTS, BUT HAS EXTRA ZERO BYTES AT THE END
    let Some((dsi_len, dsi_len_bytes)) = read_descr_len(dc_sub, 1) else {
        return false;
    };
    if 1 + dsi_len_bytes + dsi_len > dc_sub.len() || dsi_len <= 2 {
        return false;
    }

    let asc_slice = &dc_sub[1 + dsi_len_bytes..1 + dsi_len_bytes + dsi_len];
    let mut real_len = asc_slice.len();
    while real_len > 2 && asc_slice[real_len - 1] == 0x00 {
        real_len -= 1;
    }

    let saved = dsi_len - real_len;
    if saved < 8 {
        return false;
    }

    let real_asc = asc_slice[..real_len].to_vec();
    let tail_after_dc = mp4a[dc_end..esds_end].to_vec();
    let siblings_after_esds = mp4a[esds_end..].to_vec();

    // REBUILD ESDS WITH 4-BYTE LENGTHS AND ADD A "FREE" PADDING BOX AT THE END TO KEEP THE SAME SIZE
    if es_len_bytes != 4 || dc_len_bytes != 4 || dsi_len_bytes != 4 {
        return false;
    }

    let mut dsi_tag = vec![0x05];
    dsi_tag.extend_from_slice(&encode_descr_len(real_asc.len(), 4));
    dsi_tag.extend_from_slice(&real_asc);

    let mut dc_body = dc_fixed_13;
    dc_body.extend_from_slice(&dsi_tag);
    let mut dc_tag = vec![0x04];
    dc_tag.extend_from_slice(&encode_descr_len(dc_body.len(), 4));
    dc_tag.extend_from_slice(&dc_body);

    let mut es_body = es_header;
    es_body.extend_from_slice(&dc_tag);
    es_body.extend_from_slice(&tail_after_dc);
    let mut es_tag = vec![0x03];
    es_tag.extend_from_slice(&encode_descr_len(es_body.len(), 4));
    es_tag.extend_from_slice(&es_body);

    let new_esds_size = 12 + es_tag.len();
    if new_esds_size + saved != esds_size {
        return false;
    }

    mp4a[esds_off..esds_off + 4].copy_from_slice(&(new_esds_size as u32).to_be_bytes());
    mp4a[payload_start..esds_off + new_esds_size].copy_from_slice(&es_tag);

    let new_esds_end = esds_off + new_esds_size;
    let siblings_end = new_esds_end + siblings_after_esds.len();
    mp4a[new_esds_end..siblings_end].copy_from_slice(&siblings_after_esds);

    // ADD AN EMPTY "FREE" BOX OF THE SAVED SIZE SO THE TOTAL MP4A SIZE DOES NOT CHANGE
    let mp4a_total = mp4a.len();
    mp4a[siblings_end..mp4a_total].fill(0);
    mp4a[siblings_end..siblings_end + 4].copy_from_slice(&(saved as u32).to_be_bytes());
    mp4a[siblings_end + 4..siblings_end + 8].copy_from_slice(b"free");

    println!(
        "[downloader] Pista de audio MP4 limpiada in-place: recortados {saved} bytes nulos de AudioSpecificConfig."
    );
    true
}

/// SEARCHES THROUGH THE MP4 MOOV HEADER CONTAINERS TO FIND AND FIX AUDIO TRACKS (STSD -> MP4A).
pub fn patch_moov_bytes(buf: &mut [u8]) -> bool {
    let mut patched_any = false;
    let len = buf.len();
    let mut off = 0usize;

    while off + 8 <= len {
        let size = u32::from_be_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]]) as usize;
        if size < 8 || off + size > len {
            break;
        }

        let box_type = &buf[off + 4..off + 8];
        if matches!(box_type, b"moov" | b"trak" | b"mdia" | b"minf" | b"stbl") {
            if patch_moov_bytes(&mut buf[off + 8..off + size]) {
                patched_any = true;
            }
        } else if box_type == b"stsd" && size >= 16 {
            let entry_count =
                u32::from_be_bytes([buf[off + 12], buf[off + 13], buf[off + 14], buf[off + 15]])
                    as usize;
            let mut e_off = off + 16;
            for _ in 0..entry_count {
                if e_off + 8 > off + size {
                    break;
                }
                let e_size = u32::from_be_bytes([
                    buf[e_off],
                    buf[e_off + 1],
                    buf[e_off + 2],
                    buf[e_off + 3],
                ]) as usize;
                if e_size < 8 || e_off + e_size > off + size {
                    break;
                }
                if &buf[e_off + 4..e_off + 8] == b"mp4a"
                    && patch_mp4a_in_place(&mut buf[e_off..e_off + e_size])
                {
                    patched_any = true;
                }
                e_off += e_size;
            }
        }

        off += size;
    }

    patched_any
}

/// OPENS AN MP4 FILE ON DISK, READS ONLY THE MOOV HEADER WITHOUT LOADING THE WHOLE VIDEO INTO RAM,
/// FIXES THE AUDIO DESCRIPTOR IN PLACE, AND SAVES THE UPDATED BYTES.
pub async fn repair_mp4_audio_header_in_place(file_path: &Path) -> Result<bool, String> {
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .open(file_path)
        .await
        .map_err(|e| format!("No se pudo abrir el MP4 para verificar cabeceras de audio: {e}"))?;

    let file_len = file
        .metadata()
        .await
        .map_err(|e| format!("No se pudo leer el tamaño del archivo MP4: {e}"))?
        .len();

    let mut pos: u64 = 0;
    let mut header = [0u8; 16];

    while pos + 8 <= file_len {
        file.seek(SeekFrom::Start(pos))
            .await
            .map_err(|e| format!("Error posicionando lectura en MP4: {e}"))?;

        file.read_exact(&mut header[..8])
            .await
            .map_err(|e| format!("Error leyendo cabecera de átomo MP4: {e}"))?;

        let raw_size = u32::from_be_bytes([header[0], header[1], header[2], header[3]]);
        let box_type = [header[4], header[5], header[6], header[7]];

        let box_size: u64 = if raw_size == 1 {
            if pos + 16 > file_len {
                break;
            }
            file.read_exact(&mut header[8..16])
                .await
                .map_err(|e| format!("Error leyendo largesize de átomo MP4: {e}"))?;
            u64::from_be_bytes([
                header[8], header[9], header[10], header[11], header[12], header[13], header[14],
                header[15],
            ])
        } else if raw_size == 0 {
            file_len - pos
        } else {
            u64::from(raw_size)
        };

        if box_size < 8 || pos + box_size > file_len {
            break;
        }

        if &box_type == b"moov" {
            if box_size > MAX_MOOV_BYTES {
                return Ok(false);
            }

            let mut moov_buf = vec![0u8; box_size as usize];
            file.seek(SeekFrom::Start(pos))
                .await
                .map_err(|e| format!("Error posicionando en átomo moov: {e}"))?;
            file.read_exact(&mut moov_buf)
                .await
                .map_err(|e| format!("Error leyendo átomo moov: {e}"))?;

            if patch_moov_bytes(&mut moov_buf) {
                file.seek(SeekFrom::Start(pos))
                    .await
                    .map_err(|e| format!("Error posicionando escritura de moov: {e}"))?;
                file.write_all(&moov_buf)
                    .await
                    .map_err(|e| format!("Error escribiendo átomo moov reparado: {e}"))?;
                file.flush()
                    .await
                    .map_err(|e| format!("Error confirmando escritura de MP4 reparado: {e}"))?;
                return Ok(true);
            }

            return Ok(false);
        }

        pos += box_size;
    }

    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repairs_missing_dec_specific_info_with_zero_delta() {
        // REAL MP4A HEADER CAPTURED FROM RAPIDAPI ("NORTH STAR.MP4", 80 BYTES) MISSING THE 0X05 AUDIO CONFIG TAG
        let hex = "000000506d703461000000000000000100000000000000000002001000000000ac4400000000002c6573647300000000038080801b000200048080800d40150000000000000000000000068080800102";
        let mut mp4a: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("valid hex"))
            .collect();

        let orig_len = mp4a.len();
        assert!(patch_mp4a_in_place(&mut mp4a));
        assert_eq!(mp4a.len(), orig_len);
        // MUST CONTAIN THE AUDIOSPECIFICCONFIG BYTES 0X12 0X10 (44100 HZ, 2 CHANNELS)
        assert!(mp4a.windows(2).any(|w| w == [0x12, 0x10]));
        // RUNNING THE FIX A SECOND TIME SHOULD DO NOTHING
        assert!(!patch_mp4a_in_place(&mut mp4a));
    }

    #[test]
    fn trims_zero_padded_dec_specific_info_with_zero_delta() {
        // REAL MP4A HEADER CAPTURED FROM RAPIDAPI ("ME AT THE ZOO.MP4", 121 BYTES) WITH 16-BYTE PADDED AUDIO CONFIG
        let hex = "000000796d703461000000000000000100000000000000000002001000000000ac4400000000004165736473000000000380808030000200048080802240150000000001f45e0001f45e0580808010121000000000000000000000000000000680808001020000001462747274000000000001f45e0001f45e";
        let mut mp4a: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("valid hex"))
            .collect();

        let orig_len = mp4a.len();
        assert!(patch_mp4a_in_place(&mut mp4a));
        assert_eq!(mp4a.len(), orig_len);
        assert_eq!(&mp4a[orig_len - 10..orig_len - 6], b"free");
        assert!(!patch_mp4a_in_place(&mut mp4a));
    }
}
