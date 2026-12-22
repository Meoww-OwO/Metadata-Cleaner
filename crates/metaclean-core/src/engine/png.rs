use super::EngineError;
use crate::outcome::MetadataSnapshot;
use img_parts::png::{Png, PngChunk};
use img_parts::{Bytes, ImageEXIF, ImageICC};
use std::collections::BTreeMap;

const CHUNK_IHDR: [u8; 4] = *b"IHDR";
const CHUNK_ICCP: [u8; 4] = *b"iCCP";
const CHUNK_EXIF: [u8; 4] = *b"eXIf";
const CHUNK_IEND: [u8; 4] = *b"IEND";

const CHUNK_TEXT: [u8; 4] = *b"tEXt";
const CHUNK_ZTXT: [u8; 4] = *b"zTXt";
const CHUNK_ITXT: [u8; 4] = *b"iTXt";
const CHUNK_PHYS: [u8; 4] = *b"pHYs";
const CHUNK_TIME: [u8; 4] = *b"tIME";
const CHUNK_GAMA: [u8; 4] = *b"gAMA";
const CHUNK_SRGB: [u8; 4] = *b"sRGB";
const CHUNK_TXMP: [u8; 4] = *b"tXMP";
const CHUNK_ZXIF: [u8; 4] = *b"zxIf";
const CHUNK_CABX: [u8; 4] = *b"caBX";
const CHUNK_OFFSET_X: usize = 8;
const MAX_INFLATE_BYTES: usize = 1024 * 1024;
const MAX_TEXT_VALUE_CHARS: usize = 160;
const XMP_KEYWORD: &str = "XML:com.adobe.xmp";

pub fn inspect_bytes(data: &[u8]) -> Result<MetadataSnapshot, EngineError>
{
    let png = Png::from_bytes(Bytes::copy_from_slice(data)).map_err(|error| EngineError::InvalidFormat(format!("png parse failed: {}", error)))?;
    let mut tags = BTreeMap::new();
    for chunk in png.chunks()
    {
        let kind = chunk.kind();
        let contents = chunk.contents();
        match kind
        {
            CHUNK_IHDR => {
                if contents.len() >= 13
                {
                    let width = u32::from_be_bytes([contents[0], contents[1], contents[2], contents[3]]);
                    let height = u32::from_be_bytes([contents[4], contents[5], contents[6], contents[7]]);
                    let bit_depth = contents[8];
                    let color_type = contents[9];
                    tags.insert("PNG:Dimensions".to_string(), format!("{}x{}", width, height));
                    tags.insert("PNG:BitDepth".to_string(), bit_depth.to_string());
                    tags.insert("PNG:ColorType".to_string(), color_type.to_string());
                }
            }
            CHUNK_TEXT => {
                if let Some((keyword, text)) = split_nul(contents)
                {
                    tags.insert(format!("PNG:{}", keyword), truncate_value(&String::from_utf8_lossy(text)));
                }
            }
            CHUNK_ZTXT => {
                if let Some((keyword, rest)) = split_nul(contents)
                    && rest.len() > 1
                    && let Ok(inflated) = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(&rest[1..], MAX_INFLATE_BYTES)
                {
                    tags.insert(format!("PNG:{}", keyword), truncate_value(&String::from_utf8_lossy(&inflated)));
                }
            }
            CHUNK_ITXT => {
                if let Some((keyword, rest)) = split_nul(contents)
                    && rest.len() > 2
                {
                    let compressed = rest[0] == 1;
                    let after_flags = &rest[2..];
                    let Some((_language, after_language)) = split_nul(after_flags) else
                    {
                        continue;
                    };
                    let Some((_translated, raw_text)) = split_nul(after_language) else
                    {
                        continue;
                    };
                    let decoded = if compressed
                    {
                        miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(raw_text, MAX_INFLATE_BYTES).map(|bytes| String::from_utf8_lossy(&bytes).to_string()).unwrap_or_default()
                    }
                    else
                    {
                        String::from_utf8_lossy(raw_text).to_string()
                    };
                    if keyword == XMP_KEYWORD
                    {
                        collect_xmp(&decoded, &mut tags);
                    }
                    else
                    {
                        tags.insert(format!("PNG:{}", keyword), truncate_value(&decoded));
                    }
                }
            }
            CHUNK_EXIF => {
                collect_exif(contents, &mut tags);
            }
            CHUNK_ICCP => {
                if let Some((name, _)) = split_nul(contents)
                {
                    tags.insert("ICC_Profile:Name".to_string(), name);
                }
            }
            CHUNK_PHYS => {
                if contents.len() >= 9
                {
                    let x = u32::from_be_bytes([contents[0], contents[1], contents[2], contents[3]]);
                    let y = u32::from_be_bytes([contents[4], contents[5], contents[6], contents[7]]);
                    let unit = contents[8];
                    tags.insert("PNG:pHYs".to_string(), format!("{}x{} unit={}", x, y, unit));
                }
            }
            CHUNK_TIME => {
                if contents.len() >= 7
                {
                    let year = u16::from_be_bytes([contents[0], contents[1]]);
                    tags.insert("PNG:ModifyDate".to_string(), format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC", year, contents[2], contents[3], contents[4], contents[5], contents[6]));
                }
            }
            CHUNK_GAMA => {
                if contents.len() >= 4
                {
                    let value = u32::from_be_bytes([contents[0], contents[1], contents[2], contents[3]]);
                    tags.insert("PNG:Gamma".to_string(), format!("{:.5}", value as f64 / 100000.0));
                }
            }
            CHUNK_SRGB => {
                if let Some(intent) = contents.first()
                {
                    tags.insert("PNG:SRGBIntent".to_string(), intent.to_string());
                }
            }
            _ => {}
        }
    }
    Ok(MetadataSnapshot { tags })
}

pub fn sanitize(data: &[u8], preserve_orientation: bool, preserve_color_profile: bool, preserve_resolution: bool) -> Result<Option<Vec<u8>>, EngineError>
{
    let mut png = Png::from_bytes(Bytes::copy_from_slice(data)).map_err(|error| EngineError::InvalidFormat(format!("png parse failed: {}", error)))?;
    let icc_profile = if preserve_color_profile { png.icc_profile() } else { None };
    let exif_blob = png.exif();
    let orientation = read_orientation(exif_blob.as_deref());
    let original_count = png.chunks().len();
    png.chunks_mut().retain(|chunk| {
        let kind = chunk.kind();
        match kind
        {
            CHUNK_EXIF | CHUNK_TEXT | CHUNK_ZTXT | CHUNK_ITXT | CHUNK_TIME => false,
            CHUNK_ICCP => preserve_color_profile,
            CHUNK_PHYS => preserve_resolution,
            CHUNK_TXMP | CHUNK_ZXIF | CHUNK_CABX => false,
            _ => true,
        }
    });
    let mut changed = png.chunks().len() != original_count;
    if preserve_color_profile
        && let Some(profile) = icc_profile
        && !png.chunks().iter().any(|chunk| chunk.kind() == CHUNK_ICCP)
    {
        png.set_icc_profile(Some(profile));
        changed = true;
    }
    if preserve_orientation
        && let Some(value) = orientation
        && value != 1
    {
        png.set_exif(Some(super::jpeg::build_orientation_exif(value)));
        changed = true;
    }
    if !changed
    {
        return Ok(None);
    }
    let mut output = Vec::with_capacity(png.len());
    png.encoder().write_to(&mut output).map_err(|error| EngineError::Write(format!("png encode failed: {}", error)))?;
    Ok(Some(output))
}

fn read_orientation(blob: Option<&[u8]>) -> Option<u16>
{
    let blob = blob?;
    let parsed = exif::Reader::new().read_raw(blob.to_vec()).ok()?;
    let field = parsed.get_field(exif::Tag::Orientation, exif::In::PRIMARY)?;
    let value = field.value.get_uint(0)?;
    if value > 0 && value <= 8
    {
        Some(value as u16)
    }
    else
    {
        Some(1)
    }
}

fn split_nul(bytes: &[u8]) -> Option<(String, &[u8])>
{
    let position = bytes.iter().position(|byte| *byte == 0)?;
    let head = String::from_utf8_lossy(&bytes[..position]).to_string();
    Some((head, &bytes[position + 1..]))
}

fn truncate_value(value: &str) -> String
{
    if value.chars().count() > MAX_TEXT_VALUE_CHARS
    {
        let cut: String = value.chars().take(MAX_TEXT_VALUE_CHARS).collect();
        format!("{}...", cut)
    }
    else
    {
        value.to_string()
    }
}

fn collect_xmp(xml: &str, tags: &mut BTreeMap<String, String>)
{
    let extracted = super::xmp::extract_leaf_elements(xml);
    if extracted.is_empty()
    {
        tags.insert("XMP:Packet".to_string(), format!("{} bytes", xml.len()));
    }
    for (name, value) in extracted
    {
        tags.insert(format!("XMP:{}", name), value);
    }
}

fn collect_exif(blob: &[u8], tags: &mut BTreeMap<String, String>)
{
    if blob.len() < 8
    {
        return;
    }
    let parsed = match exif::Reader::new().read_raw(blob.to_vec())
    {
        Ok(parsed) => parsed,
        Err(_) => return,
    };
    for field in parsed.fields()
    {
        let value = super::exif_field_value(&parsed, field);
        tags.insert(format!("EXIF:{}", field.tag), value);
    }
}

#[allow(dead_code)]
fn unused_chunk_reference() -> [u8; 4]
{
    let _ = CHUNK_OFFSET_X;
    let _ = PngChunk::new;
    CHUNK_IEND
}

#[cfg(test)]
mod tests
{
    use super::*;

    const PNG_SIGNATURE: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];

    fn crc32(data: &[u8]) -> u32
    {
        let mut crc = 0xFFFF_FFFFu32;
        for byte in data
        {
            crc ^= *byte as u32;
            for _ in 0..8
            {
                if crc & 1 != 0
                {
                    crc = (crc >> 1) ^ 0xEDB8_8320;
                }
                else
                {
                    crc >>= 1;
                }
            }
        }
        !crc
    }

    fn raw_chunk(kind: [u8; 4], contents: &[u8]) -> Vec<u8>
    {
        let mut out = Vec::new();
        out.extend_from_slice(&(contents.len() as u32).to_be_bytes());
        out.extend_from_slice(&kind);
        out.extend_from_slice(contents);
        let mut crc_input = Vec::new();
        crc_input.extend_from_slice(&kind);
        crc_input.extend_from_slice(contents);
        out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
        out
    }

    fn build_png(chunks_extra: Vec<PngChunk>) -> Vec<u8>
    {
        let mut out = Vec::new();
        out.extend_from_slice(&PNG_SIGNATURE);
        out.extend_from_slice(&raw_chunk(CHUNK_IHDR, &[0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0]));
        for extra in &chunks_extra
        {
            out.extend_from_slice(&raw_chunk(extra.kind(), extra.contents()));
        }
        out.extend_from_slice(&raw_chunk(*b"IDAT", &[0x78, 0x9C, 0x63, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01]));
        out.extend_from_slice(&raw_chunk(CHUNK_IEND, &[]));
        out
    }

    fn text_chunk(keyword: &str, value: &str) -> PngChunk
    {
        let mut data = Vec::new();
        data.extend_from_slice(keyword.as_bytes());
        data.push(0);
        data.extend_from_slice(value.as_bytes());
        PngChunk::new(CHUNK_TEXT, Bytes::from(data))
    }

    #[test]
    fn inspect_reads_text_chunks()
    {
        let png = build_png(vec![text_chunk("Author", "Alice"), text_chunk("Comment", "hello")]);
        let snapshot = inspect_bytes(&png).expect("inspect");
        assert_eq!(snapshot.tags.get("PNG:Author").map(String::as_str), Some("Alice"));
        assert_eq!(snapshot.tags.get("PNG:Comment").map(String::as_str), Some("hello"));
        assert_eq!(snapshot.tags.get("PNG:Dimensions").map(String::as_str), Some("1x1"));
    }

    #[test]
    fn sanitize_removes_text_chunks()
    {
        let png = build_png(vec![text_chunk("Author", "Alice"), text_chunk("Comment", "hello")]);
        let cleaned = sanitize(&png, false, false, false).expect("sanitize").expect("changed");
        let snapshot = inspect_bytes(&cleaned).expect("inspect after");
        assert!(!snapshot.tags.contains_key("PNG:Author"));
        assert!(!snapshot.tags.contains_key("PNG:Comment"));
        assert_eq!(snapshot.tags.get("PNG:Dimensions").map(String::as_str), Some("1x1"));
    }

    #[test]
    fn sanitize_clean_png_returns_none()
    {
        let png = build_png(vec![]);
        assert!(sanitize(&png, false, false, false).expect("sanitize").is_none());
    }

    #[test]
    fn preserve_resolution_keeps_phys_chunk()
    {
        let mut phys = Vec::new();
        phys.extend_from_slice(&2835u32.to_be_bytes());
        phys.extend_from_slice(&2835u32.to_be_bytes());
        phys.push(1);
        let png = build_png(vec![text_chunk("Author", "Alice"), PngChunk::new(CHUNK_PHYS, Bytes::from(phys))]);
        let cleaned = sanitize(&png, false, false, true).expect("sanitize").expect("changed");
        let snapshot = inspect_bytes(&cleaned).expect("inspect after");
        assert!(snapshot.tags.contains_key("PNG:pHYs"));
        assert!(!snapshot.tags.contains_key("PNG:Author"));
    }

    #[test]
    fn time_chunk_is_removed()
    {
        let mut time = Vec::new();
        time.extend_from_slice(&2024u16.to_be_bytes());
        time.extend_from_slice(&[6, 15, 10, 30, 0]);
        let png = build_png(vec![PngChunk::new(CHUNK_TIME, Bytes::from(time))]);
        let snapshot = inspect_bytes(&png).expect("inspect");
        assert_eq!(snapshot.tags.get("PNG:ModifyDate").map(String::as_str), Some("2024-06-15 10:30:00 UTC"));
        let cleaned = sanitize(&png, false, false, false).expect("sanitize").expect("changed");
        let after = inspect_bytes(&cleaned).expect("inspect after");
        assert!(!after.tags.contains_key("PNG:ModifyDate"));
    }

    #[test]
    fn invalid_png_reports_error()
    {
        assert!(inspect_bytes(b"definitely not png").is_err());
    }
}
