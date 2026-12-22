use super::EngineError;
use crate::outcome::MetadataSnapshot;
use std::collections::BTreeMap;

const HEADER87: &[u8] = b"GIF87a";
const HEADER89: &[u8] = b"GIF89a";
const INTRODUCER_EXTENSION: u8 = 0x21;
const INTRODUCER_IMAGE: u8 = 0x2C;
const INTRODUCER_TRAILER: u8 = 0x3B;
const LABEL_PLAIN_TEXT: u8 = 0x01;
const LABEL_GRAPHIC_CONTROL: u8 = 0xF9;
const LABEL_COMMENT: u8 = 0xFE;
const LABEL_APPLICATION: u8 = 0xFF;
const APP_NETSCAPE: &[u8] = b"NETSCAPE2.0";
const APP_ANIMEXTS: &[u8] = b"ANIMEXTS1.0";
const APP_XMP_PREFIX: &[u8] = b"XMP DataXMP";
const APP_ICCRGBG1: &[u8] = b"ICCRGBG1012";
const PALETTE_FLAG: u8 = 0x80;
const PALETTE_SIZE_MASK: u8 = 0x07;
const PALETTE_ENTRY_BYTES: usize = 3;

#[derive(Debug, Clone)]
struct GifBlock
{
    start: usize,
    end: usize,
    kind: BlockKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum BlockKind
{
    Comment,
    Application(Vec<u8>),
    GraphicControl,
    PlainText,
    Other,
}

pub fn inspect_bytes(data: &[u8]) -> Result<MetadataSnapshot, EngineError>
{
    let blocks = parse_blocks(data)?;
    let mut tags = BTreeMap::new();
    tags.insert("GIF:Version".to_string(), version_label(data));
    for block in &blocks
    {
        match &block.kind
        {
            BlockKind::Comment => {
                let text = read_comment(&data[block.start..block.end]);
                if !text.is_empty()
                {
                    tags.insert("GIF:Comment".to_string(), truncate(&text));
                }
            }
            BlockKind::Application(identifier) => {
                let label = app_label(identifier);
                if identifier.starts_with(APP_XMP_PREFIX)
                {
                    let payload = read_application_payload(&data[block.start..block.end]);
                    collect_xmp(&String::from_utf8_lossy(&payload), &mut tags);
                }
                else if identifier.starts_with(APP_ICCRGBG1)
                {
                    tags.insert("ICC_Profile:Profile".to_string(), format!("{} bytes", read_application_payload(&data[block.start..block.end]).len()));
                }
                else if label == "NETSCAPE2.0" || label == "ANIMEXTS1.0"
                {
                    let payload = read_application_payload(&data[block.start..block.end]);
                    if payload.len() >= 3 && payload[0] == 0x01
                    {
                        let loops = u16::from_le_bytes([payload[1], payload[2]]);
                        tags.insert("GIF:LoopCount".to_string(), loops.to_string());
                    }
                }
                else
                {
                    tags.insert("GIF:Application".to_string(), label);
                }
            }
            BlockKind::GraphicControl | BlockKind::PlainText | BlockKind::Other => {}
        }
    }
    Ok(MetadataSnapshot { tags })
}

pub fn sanitize(data: &[u8], preserve_color_profile: bool) -> Result<Option<Vec<u8>>, EngineError>
{
    let blocks = parse_blocks(data)?;
    let mut removed_any = false;
    let mut output = Vec::with_capacity(data.len());
    let mut cursor = 0usize;
    for block in &blocks
    {
        if block.start > cursor
        {
            output.extend_from_slice(&data[cursor..block.start]);
        }
        let should_remove = match &block.kind
        {
            BlockKind::Comment => true,
            BlockKind::PlainText => true,
            BlockKind::Application(identifier) => {
                if identifier.starts_with(APP_XMP_PREFIX)
                {
                    true
                }
                else if identifier.starts_with(APP_ICCRGBG1)
                {
                    !preserve_color_profile
                }
                else
                {
                    !(identifier.starts_with(APP_NETSCAPE) || identifier.starts_with(APP_ANIMEXTS))
                }
            }
            BlockKind::GraphicControl | BlockKind::Other => false,
        };
        if should_remove
        {
            removed_any = true;
        }
        else
        {
            output.extend_from_slice(&data[block.start..block.end]);
        }
        cursor = block.end;
    }
    if cursor < data.len()
    {
        output.extend_from_slice(&data[cursor..]);
    }
    if !removed_any
    {
        return Ok(None);
    }
    Ok(Some(output))
}

fn version_label(data: &[u8]) -> String
{
    if data.starts_with(HEADER89)
    {
        "89a".to_string()
    }
    else if data.starts_with(HEADER87)
    {
        "87a".to_string()
    }
    else
    {
        "unknown".to_string()
    }
}

fn parse_blocks(data: &[u8]) -> Result<Vec<GifBlock>, EngineError>
{
    if data.len() < 13 || !(data.starts_with(HEADER87) || data.starts_with(HEADER89))
    {
        return Err(EngineError::InvalidFormat("gif signature missing".to_string()));
    }
    let packed = data[10];
    let mut cursor = 13usize;
    if packed & PALETTE_FLAG != 0
    {
        let entries = 2usize << (packed & PALETTE_SIZE_MASK);
        cursor = cursor.checked_add(entries * PALETTE_ENTRY_BYTES).ok_or_else(|| EngineError::InvalidFormat("gif palette overflow".to_string()))?;
    }
    if cursor > data.len()
    {
        return Err(EngineError::InvalidFormat("gif global palette truncated".to_string()));
    }
    let mut blocks = Vec::new();
    while cursor < data.len()
    {
        let introducer = data[cursor];
        if introducer == INTRODUCER_TRAILER
        {
            break;
        }
        if introducer == INTRODUCER_IMAGE
        {
            break;
        }
        if introducer != INTRODUCER_EXTENSION
        {
            break;
        }
        if cursor + 2 > data.len()
        {
            return Err(EngineError::InvalidFormat("gif extension truncated".to_string()));
        }
        let label = data[cursor + 1];
        let kind = match label
        {
            LABEL_COMMENT => BlockKind::Comment,
            LABEL_GRAPHIC_CONTROL => BlockKind::GraphicControl,
            LABEL_PLAIN_TEXT => BlockKind::PlainText,
            LABEL_APPLICATION => {
                let identifier_start = cursor + 3;
                let identifier_end = (identifier_start + 11).min(data.len());
                let identifier = data[identifier_start.min(data.len())..identifier_end].to_vec();
                BlockKind::Application(identifier)
            }
            _ => BlockKind::Other,
        };
        let mut probe = cursor + 2;
        if label == LABEL_APPLICATION
        {
            probe += 1 + 11;
        }
        if label == LABEL_GRAPHIC_CONTROL
        {
            probe += 1;
        }
        if label == LABEL_PLAIN_TEXT
        {
            probe += 1;
        }
        if probe > data.len()
        {
            return Err(EngineError::InvalidFormat("gif extension header truncated".to_string()));
        }
        let block_end = skip_sub_blocks(data, probe)?;
        blocks.push(GifBlock { start: cursor, end: block_end, kind });
        cursor = block_end;
    }
    Ok(blocks)
}

fn skip_sub_blocks(data: &[u8], start: usize) -> Result<usize, EngineError>
{
    let mut cursor = start;
    loop
    {
        if cursor >= data.len()
        {
            return Err(EngineError::InvalidFormat("gif sub-block truncated".to_string()));
        }
        let size = data[cursor] as usize;
        cursor += 1;
        if size == 0
        {
            return Ok(cursor);
        }
        cursor = cursor.checked_add(size).ok_or_else(|| EngineError::InvalidFormat("gif sub-block overflow".to_string()))?;
        if cursor > data.len()
        {
            return Err(EngineError::InvalidFormat("gif sub-block past end".to_string()));
        }
    }
}

fn read_comment(block: &[u8]) -> String
{
    let mut text = Vec::new();
    let mut cursor = 2usize;
    while cursor < block.len()
    {
        let size = block[cursor] as usize;
        cursor += 1;
        if size == 0
        {
            break;
        }
        let end = (cursor + size).min(block.len());
        text.extend_from_slice(&block[cursor..end]);
        cursor = end;
    }
    String::from_utf8_lossy(&text).trim().to_string()
}

fn read_application_payload(block: &[u8]) -> Vec<u8>
{
    let mut payload = Vec::new();
    let mut cursor = 2 + 1 + 11;
    while cursor < block.len()
    {
        let size = block[cursor] as usize;
        cursor += 1;
        if size == 0
        {
            break;
        }
        let end = (cursor + size).min(block.len());
        payload.extend_from_slice(&block[cursor..end]);
        cursor = end;
    }
    payload
}

fn app_label(identifier: &[u8]) -> String
{
    let text = String::from_utf8_lossy(identifier).to_string();
    let trimmed = text.trim_matches(|character: char| character == '\0' || character.is_whitespace());
    match trimmed.len()
    {
        0 => "unknown".to_string(),
        _ => truncate(trimmed),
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

fn truncate(value: &str) -> String
{
    const LIMIT: usize = 160;
    if value.chars().count() > LIMIT
    {
        let cut: String = value.chars().take(LIMIT).collect();
        format!("{}...", cut)
    }
    else
    {
        value.to_string()
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn sub_blocks(data: &[u8]) -> Vec<u8>
    {
        let mut out = Vec::new();
        for chunk in data.chunks(255)
        {
            out.push(chunk.len() as u8);
            out.extend_from_slice(chunk);
        }
        out.push(0);
        out
    }

    fn header() -> Vec<u8>
    {
        let mut out = Vec::new();
        out.extend_from_slice(HEADER89);
        out.extend_from_slice(&[2, 0, 2, 0, 0x00, 0x00, 0x00]);
        out
    }

    fn image_descriptor() -> Vec<u8>
    {
        let mut out = Vec::new();
        out.push(INTRODUCER_IMAGE);
        out.extend_from_slice(&[0, 0, 0, 0, 2, 0, 2, 0, 0x00]);
        out.extend_from_slice(&[2, 2, 0x44, 0x01, 0x00]);
        out
    }

    fn comment_extension(text: &[u8]) -> Vec<u8>
    {
        let mut out = vec![INTRODUCER_EXTENSION, LABEL_COMMENT];
        out.extend_from_slice(&sub_blocks(text));
        out
    }

    fn application_extension(identifier: &[u8], payload: &[u8]) -> Vec<u8>
    {
        let mut out = vec![INTRODUCER_EXTENSION, LABEL_APPLICATION, 11];
        let mut padded = [0u8; 11];
        let take = identifier.len().min(11);
        padded[..take].copy_from_slice(&identifier[..take]);
        out.extend_from_slice(&padded);
        out.extend_from_slice(&sub_blocks(payload));
        out
    }

    fn build_gif(extensions: Vec<Vec<u8>>) -> Vec<u8>
    {
        let mut out = header();
        for extension in extensions
        {
            out.extend_from_slice(&extension);
        }
        out.extend_from_slice(&image_descriptor());
        out.push(INTRODUCER_TRAILER);
        out
    }

    #[test]
    fn gif_without_metadata_is_unchanged()
    {
        let gif = build_gif(vec![]);
        let snapshot = inspect_bytes(&gif).expect("inspect");
        assert_eq!(snapshot.tags.get("GIF:Version").map(String::as_str), Some("89a"));
        assert!(sanitize(&gif, true).expect("sanitize").is_none());
    }

    #[test]
    fn gif_comment_is_inspected_and_removed()
    {
        let gif = build_gif(vec![comment_extension(b"SCANNERMAKER: Canon")]);
        let snapshot = inspect_bytes(&gif).expect("inspect");
        assert_eq!(snapshot.tags.get("GIF:Comment").map(String::as_str), Some("SCANNERMAKER: Canon"));
        let cleaned = sanitize(&gif, true).expect("sanitize").expect("changed");
        let after = inspect_bytes(&cleaned).expect("inspect after");
        assert!(!after.tags.contains_key("GIF:Comment"));
        assert!(cleaned.ends_with(&[INTRODUCER_TRAILER]));
    }

    #[test]
    fn gif_xmp_application_extension_is_removed_and_netscape_kept()
    {
        let gif = build_gif(vec![application_extension(APP_NETSCAPE, &[0x01, 0x00, 0x00]), application_extension(APP_XMP_PREFIX, b"<x:xmpmeta><dc:creator>Bob</dc:creator></x:xmpmeta>")]);
        let snapshot = inspect_bytes(&gif).expect("inspect");
        assert_eq!(snapshot.tags.get("XMP:creator").map(String::as_str), Some("Bob"));
        assert!(snapshot.tags.contains_key("GIF:LoopCount"));
        let cleaned = sanitize(&gif, true).expect("sanitize").expect("changed");
        let after = inspect_bytes(&cleaned).expect("inspect after");
        assert!(!after.tags.keys().any(|key| key.starts_with("XMP:")));
        assert!(after.tags.contains_key("GIF:LoopCount"));
    }

    #[test]
    fn gif_icc_profile_is_kept_only_when_requested()
    {
        let gif = build_gif(vec![application_extension(APP_ICCRGBG1, &[1, 2, 3, 4])]);
        let snapshot = inspect_bytes(&gif).expect("inspect");
        assert_eq!(snapshot.tags.get("ICC_Profile:Profile").map(String::as_str), Some("4 bytes"));
        assert!(sanitize(&gif, true).expect("sanitize keep").is_none());
        let stripped = sanitize(&gif, false).expect("sanitize strip").expect("changed");
        let after = inspect_bytes(&stripped).expect("inspect after");
        assert!(!after.tags.contains_key("ICC_Profile:Profile"));
    }

    #[test]
    fn invalid_gif_reports_error()
    {
        assert!(inspect_bytes(b"not gif").is_err());
        assert!(parse_blocks(b"GIF89a").is_err());
    }
}
