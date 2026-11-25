use std::io::SeekFrom;
use std::path::Path;

use tokio::fs::OpenOptions;
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};

/// Tabla oficial de frecuencias ISO/IEC 14496-3 para `samplingFrequencyIndex` (0..=12).
const AAC_SAMPLE_RATES: [u32; 13] = [
    96000, 88200, 64000, 48000, 44100, 32000, 24000, 22050, 16000, 12000, 11025, 8000, 7350,
];

const MAX_MOOV_BYTES: u64 = 64 * 1024 * 1024; // Límite defensivo de 64 MB para `moov`

/// Construye los 2 bytes de `AudioSpecificConfig` para AAC-LC (`audioObjectType = 2`).
fn build_aac_lc_asc(sample_rate: u32, channels: u16) -> [u8; 2] {
    let freq_idx = AAC_SAMPLE_RATES
        .iter()
        .position(|&sr| sr == sample_rate)
        .unwrap_or(4) as u8; // Por defecto 4 = 44100 Hz

    let ch_cfg = if (1..=7).contains(&channels) {
        channels as u8
    } else {
        2
    };

    let audio_object_type: u8 = 2; // AAC-LC
    let byte0 = (audio_object_type << 3) | (freq_idx >> 1);
    let byte1 = ((freq_idx & 1) << 7) | (ch_cfg << 3);
    [byte0, byte1]
}

/// Lee una longitud codificada en formato expandible ISO/IEC 14496-1 (1 a 4 bytes con MSB 0x80).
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

/// Codifica una longitud ISO/IEC 14496-1 ocupando exactamente `width` bytes (1..=4).
fn encode_descr_len(len: usize, width: usize) -> Vec<u8> {
    let mut out = vec![0u8; width];
    for (i, slot) in out.iter_mut().enumerate() {
        let shift = 7 * (width - 1 - i);
        let is_last = i + 1 == width;
        *slot = (((len >> shift) & 0x7f) as u8) | if is_last { 0x00 } else { 0x80 };
    }
    out
}

/// Repara en memoria un átomo `mp4a` manteniendo exactamente su tamaño original (`delta == 0`)
/// para no desplazar ningún offset (`stco`, `co64`, `tfhd.base_data_offset` ni `mfra`).
///
/// Cubre los dos fallos del muxer de streaming de la API (`savenow.to`):
/// 1. `esds` sin `DecSpecificInfoTag` (`0x05` / `AudioSpecificConfig`), lo que provoca el error
///    `0xC00D5212` ("codificado en formato mp4a, que no se admite") en Windows y silencio en Android.
/// 2. `esds` con `DecSpecificInfoTag` rellenado con 14 bytes `0x00` al final (`uint8_t asc[16]`),
///    lo que hace fallar decodificadores estrictos como Fraunhofer FDK-AAC en Android.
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
    let payload_start = esds_off + 12; // 4 (size) + 4 ('esds') + 4 (version+flags)
    let esds_end = esds_off + esds_size;
    if payload_start >= esds_end {
        return false;
    }
    let payload_len = esds_end - payload_start;

    let mut q = payload_start;
    if *mp4a.get(q).unwrap_or(&0) != 0x03 {
        return false; // ES_DescrTag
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
        return false; // DecoderConfigDescrTag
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
        return false; // Solo aplicamos a pistas AAC (0x40)
    }

    let dc_fixed_13 = mp4a[dc_start..dc_start + 13].to_vec();
    let dc_sub = &mp4a[dc_start + 13..dc_end];

    // Caso 1: Falta por completo `DecSpecificInfoTag` (0x05)
    if dc_sub.is_empty() || dc_sub[0] != 0x05 {
        let asc = build_aac_lc_asc(sample_rate, channels);

        // Tamaño mínimo usando longitudes de 1 byte en los 4 descriptores (0x03, 0x04, 0x05, 0x06):
        // 03 <w0> [es_header] 04 <w1> [dc_fixed_13] 05 <w2> [asc(2)] 06 <w3> 02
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

    // Caso 2: `DecSpecificInfoTag` (0x05) existe pero tiene ceros sobrantes al final (>= 8 bytes)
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

    // Reconstruimos `esds` con longitudes de 4 bytes (mismo ancho que traía) y agregamos caja `free` de `saved` bytes al final de `mp4a`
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

    // Caja ISO `free` de `saved` bytes para conservar el tamaño exacto de `mp4a`
    let mp4a_total = mp4a.len();
    mp4a[siblings_end..mp4a_total].fill(0);
    mp4a[siblings_end..siblings_end + 4].copy_from_slice(&(saved as u32).to_be_bytes());
    mp4a[siblings_end + 4..siblings_end + 8].copy_from_slice(b"free");

    println!(
        "[downloader] Pista de audio MP4 limpiada in-place: recortados {saved} bytes nulos de AudioSpecificConfig."
    );
    true
}

/// Recorre recursivamente los contenedores dentro de `moov` buscando `stsd` -> `mp4a`.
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

/// Abre un archivo MP4 en disco, localiza únicamente el átomo `moov` sin cargar el video en RAM,
/// repara el descriptor `esds` en su mismo lugar (`delta == 0`) y guarda los bytes corregidos.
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
        // Átomo `mp4a` real capturado de RapidAPI ("North Star.mp4", 80 bytes) sin tag 0x05 en `esds`
        let hex = "000000506d703461000000000000000100000000000000000002001000000000ac4400000000002c6573647300000000038080801b000200048080800d40150000000000000000000000068080800102";
        let mut mp4a: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("valid hex"))
            .collect();

        let orig_len = mp4a.len();
        assert!(patch_mp4a_in_place(&mut mp4a));
        assert_eq!(mp4a.len(), orig_len);
        // Debe contener el AudioSpecificConfig 0x12 0x10 (44100 Hz, 2 canales)
        assert!(mp4a.windows(2).any(|w| w == [0x12, 0x10]));
        // Debe ser idempotente al ejecutarse por segunda vez
        assert!(!patch_mp4a_in_place(&mut mp4a));
    }

    #[test]
    fn trims_zero_padded_dec_specific_info_with_zero_delta() {
        // Átomo `mp4a` real capturado de RapidAPI ("Me at the zoo.mp4", 121 bytes) con ASC de 16 bytes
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
