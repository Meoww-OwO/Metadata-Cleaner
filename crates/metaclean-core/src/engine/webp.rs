use super::EngineError;
use crate::outcome::MetadataSnapshot;
use img_parts::riff::{RiffChunk, RiffContent};
use img_parts::webp::{WebP, CHUNK_ALPH, CHUNK_ANIM, CHUNK_ANMF, CHUNK_EXIF, CHUNK_ICCP, CHUNK_VP8, CHUNK_VP8L, CHUNK_VP8X, CHUNK_XMP};
use img_parts::{Bytes, ImageEXIF, ImageICC};
use std::collections::BTreeMap;

const CHUNK_XMP_NUL: [u8; 4] = *b"XMP\0";
const CHUNK_C2PA: [u8; 4] = *b"C2PA";
const FLAG_ANIMATION: u8 = 0x02;
const FLAG_XMP: u8 = 0x04;
const FLAG_EXIF: u8 = 0x08;
const FLAG_ALPHA: u8 = 0x10;
const FLAG_ICC: u8 = 0x20;
const VP8X_FLAG_BYTE_INDEX: usize = 0;
const VP8X_FLAGS_END: usize = 1;
const VP8X_CANVAS_WIDTH_START: usize = 4;
const VP8X_CANVAS_HEIGHT_START: usize = 7;
const VP8X_CANVAS_HEIGHT_END: usize = 10;
const ANMF_DURATION_START: usize = 12;
const ANMF_DURATION_END: usize = 15;
const ANMF_DURATION_MASK: u32 = 0x0FFF;
const ANIM_LOOP_START: usize = 4;
const ANIM_LOOP_END: usize = 6;

pub fn inspect_bytes(data: &[u8]) -> Result<MetadataSnapshot, EngineError>
{
    let webp = WebP::from_bytes(Bytes::copy_from_slice(data)).map_err(|error| EngineError::InvalidFormat(format!("webp parse failed: {}", error)))?;
    let mut tags = BTreeMap::new();
    for chunk in webp.chunks()
    {
        let id = chunk.id();
        let data_bytes = chunk.content().data();
        match id
        {
            CHUNK_VP8X => {
                if let Some(bytes) = data_bytes
                {
                    if bytes.len() >= VP8X_FLAGS_END
                    {
                        tags.insert("WEBP:Flags".to_string(), describe_flags(bytes[VP8X_FLAG_BYTE_INDEX]));
                    }
                    if bytes.len() >= VP8X_CANVAS_HEIGHT_END
                    {
                        let width = 1 + ((bytes[VP8X_CANVAS_WIDTH_START] as u32) | ((bytes[VP8X_CANVAS_WIDTH_START + 1] as u32) << 8) | ((bytes[VP8X_CANVAS_WIDTH_START + 2] as u32) << 16));
                        let height = 1 + ((bytes[VP8X_CANVAS_HEIGHT_START] as u32) | ((bytes[VP8X_CANVAS_HEIGHT_START + 1] as u32) << 8) | ((bytes[VP8X_CANVAS_HEIGHT_START + 2] as u32) << 16));
                        tags.insert("WEBP:Canvas".to_string(), format!("{}x{}", width, height));
                    }
                }
            }
            CHUNK_EXIF => {
                if let Some(blob) = webp.exif()
                {
                    collect_exif(&blob, &mut tags);
                }
            }
            CHUNK_XMP => {
                if let Some(bytes) = data_bytes
                {
                    collect_xmp(&String::from_utf8_lossy(bytes), &mut tags);
                }
            }
            CHUNK_XMP_NUL => {
                tags.insert("XMP:Packet".to_string(), format!("{} bytes", data_bytes.map(|bytes| bytes.len()).unwrap_or(0)));
            }
            CHUNK_ICCP => {
                tags.insert("ICC_Profile:Profile".to_string(), format!("{} bytes", data_bytes.map(|bytes| bytes.len()).unwrap_or(0)));
            }
            CHUNK_ANIM => {
                if let Some(bytes) = data_bytes
                    && bytes.len() >= ANIM_LOOP_END
                {
                    let loops = u16::from_le_bytes([bytes[ANIM_LOOP_START], bytes[ANIM_LOOP_START + 1]]);
                    tags.insert("WEBP:AnimationLoops".to_string(), loops.to_string());
                }
            }
            CHUNK_ANMF => {
                if let Some(bytes) = data_bytes
                    && bytes.len() >= ANMF_DURATION_END
                {
                    let duration = ((bytes[ANMF_DURATION_START] as u32) | ((bytes[ANMF_DURATION_START + 1] as u32) << 8) | ((bytes[ANMF_DURATION_START + 2] as u32) << 16)) & ANMF_DURATION_MASK;
                    tags.insert("WEBP:FrameDuration".to_string(), format!("{} ms", duration));
                }
            }
            _ => {}
        }
    }
    tags.entry("WEBP:Format".to_string()).or_insert_with(|| format!("{:?}", webp.kind()));
    Ok(MetadataSnapshot { tags })
}

pub fn sanitize(data: &[u8], preserve_orientation: bool, preserve_color_profile: bool) -> Result<Option<Vec<u8>>, EngineError>
{
    let mut webp = WebP::from_bytes(Bytes::copy_from_slice(data)).map_err(|error| EngineError::InvalidFormat(format!("webp parse failed: {}", error)))?;
    let icc_profile = if preserve_color_profile { webp.icc_profile() } else { None };
    let orientation = webp.exif().and_then(|blob| read_orientation(&blob));
    let before_ids: Vec<[u8; 4]> = webp.chunks().iter().map(|chunk| chunk.id()).collect();
    webp.remove_chunks_by_id(CHUNK_EXIF);
    webp.remove_chunks_by_id(CHUNK_XMP);
    webp.remove_chunks_by_id(CHUNK_XMP_NUL);
    webp.remove_chunks_by_id(CHUNK_C2PA);
    if !preserve_color_profile
    {
        webp.remove_chunks_by_id(CHUNK_ICCP);
    }
    let removed_any = before_ids.iter().any(|id| *id == CHUNK_EXIF || *id == CHUNK_XMP || *id == CHUNK_XMP_NUL || *id == CHUNK_C2PA || (!preserve_color_profile && *id == CHUNK_ICCP));
    let mut changed = removed_any;
    let has_icc = webp.has_chunk(CHUNK_ICCP);
    if preserve_color_profile
        && let Some(profile) = icc_profile
        && !has_icc
    {
        webp.set_icc_profile(Some(profile));
        changed = true;
    }
    let restore_orientation = preserve_orientation && orientation.map(|value| value != 1).unwrap_or(false);
    if restore_orientation
        && let Some(value) = orientation
    {
        webp.set_exif(Some(super::jpeg::build_orientation_exif(value)));
        changed = true;
    }
    if !changed
    {
        return Ok(None);
    }
    let needs_extended = webp.chunks().iter().any(|chunk| !matches!(&chunk.id(), b"VP8 " | b"VP8L" | b"VP8X"));
    if !needs_extended
    {
        webp.remove_chunks_by_id(CHUNK_VP8X);
    }
    else
    {
        let has_alpha = webp.has_chunk(CHUNK_ALPH);
        let has_animation = webp.has_chunk(CHUNK_ANIM) || webp.has_chunk(CHUNK_ANMF);
        let has_exif = webp.has_chunk(CHUNK_EXIF);
        let has_xmp = webp.has_chunk(CHUNK_XMP) || webp.has_chunk(CHUNK_XMP_NUL);
        let has_icc_now = webp.has_chunk(CHUNK_ICCP);
        if let Some(position) = webp.chunks().iter().position(|chunk| chunk.id() == CHUNK_VP8X)
            && let Some(RiffContent::Data(bytes)) = webp.chunks().get(position).and_then(|chunk| chunk.content().data().cloned()).map(RiffContent::Data)
        {
            let mut patched = bytes.to_vec();
            if patched.len() >= VP8X_FLAGS_END
            {
                let mut flags = patched[VP8X_FLAG_BYTE_INDEX] & !(FLAG_XMP | FLAG_EXIF | FLAG_ICC | FLAG_ALPHA | FLAG_ANIMATION);
                if has_alpha
                {
                    flags |= FLAG_ALPHA;
                }
                if has_animation
                {
                    flags |= FLAG_ANIMATION;
                }
                if has_exif
                {
                    flags |= FLAG_EXIF;
                }
                if has_xmp
                {
                    flags |= FLAG_XMP;
                }
                if has_icc_now
                {
                    flags |= FLAG_ICC;
                }
                patched[VP8X_FLAG_BYTE_INDEX] = flags;
                webp.chunks_mut()[position] = RiffChunk::new(CHUNK_VP8X, RiffContent::Data(Bytes::from(patched)));
            }
        }
    }
    let mut output = Vec::with_capacity(webp.len() as usize);
    webp.encoder().write_to(&mut output).map_err(|error| EngineError::Write(format!("webp encode failed: {}", error)))?;
    Ok(Some(output))
}

fn describe_flags(flags: u8) -> String
{
    let mut names = Vec::new();
    if flags & FLAG_ANIMATION != 0
    {
        names.push("animation");
    }
    if flags & FLAG_XMP != 0
    {
        names.push("xmp");
    }
    if flags & FLAG_EXIF != 0
    {
        names.push("exif");
    }
    if flags & FLAG_ALPHA != 0
    {
        names.push("alpha");
    }
    if flags & FLAG_ICC != 0
    {
        names.push("icc");
    }
    if names.is_empty()
    {
        "none".to_string()
    }
    else
    {
        names.join(", ")
    }
}

fn read_orientation(blob: &[u8]) -> Option<u16>
{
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

fn collect_exif(blob: &[u8], tags: &mut BTreeMap<String, String>)
{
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

#[allow(dead_code)]
fn unused_chunk_reference() -> [u8; 4]
{
    let _ = CHUNK_VP8;
    let _ = CHUNK_VP8L;
    CHUNK_VP8
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn riff_data(id: [u8; 4], data: &[u8]) -> Vec<u8>
    {
        let mut out = Vec::new();
        out.extend_from_slice(&id);
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(data);
        if data.len() % 2 == 1
        {
            out.push(0);
        }
        out
    }

    fn vp8_bitstream() -> Vec<u8>
    {
        let mut vp8 = Vec::new();
        vp8.extend_from_slice(&[0x10, 0x00, 0x00, 0x9D, 0x01, 0x2A]);
        vp8.extend_from_slice(&[0x01, 0x00]);
        vp8.extend_from_slice(&[0x01, 0x00]);
        vp8.extend_from_slice(&[0u8; 16]);
        vp8
    }

    fn build_webp(chunks: Vec<([u8; 4], Vec<u8>)>) -> Vec<u8>
    {
        let mut body = Vec::new();
        body.extend_from_slice(b"WEBP");
        for (id, data) in chunks
        {
            body.extend_from_slice(&riff_data(id, &data));
        }
        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(&body);
        out
    }

    fn vp8x(flags: u8) -> Vec<u8>
    {
        let mut data = vec![flags, 0, 0, 0];
        data.extend_from_slice(&[0, 0, 0]);
        data.extend_from_slice(&[0, 0, 0]);
        data
    }

    #[test]
    fn simple_webp_has_no_metadata_and_is_unchanged()
    {
        let webp = build_webp(vec![(CHUNK_VP8, vp8_bitstream())]);
        let snapshot = inspect_bytes(&webp).expect("inspect");
        assert!(snapshot.tags.contains_key("WEBP:Format"));
        assert!(sanitize(&webp, false, false).expect("sanitize").is_none());
    }

    #[test]
    fn inspect_reads_exif_and_xmp_chunks()
    {
        let exif_blob = super::super::jpeg::build_orientation_exif(3).to_vec();
        let xmp = b"<x:xmpmeta><dc:creator>Bob</dc:creator></x:xmpmeta>".to_vec();
        let webp = build_webp(vec![(CHUNK_VP8X, vp8x(FLAG_EXIF | FLAG_XMP)), (CHUNK_VP8, vp8_bitstream()), (CHUNK_EXIF, exif_blob), (CHUNK_XMP, xmp)]);
        let snapshot = inspect_bytes(&webp).expect("inspect");
        assert_eq!(snapshot.tags.get("EXIF:Orientation").map(String::as_str), Some("3"));
        assert_eq!(snapshot.tags.get("XMP:creator").map(String::as_str), Some("Bob"));
        assert_eq!(snapshot.tags.get("WEBP:Flags").map(String::as_str), Some("xmp, exif"));
    }

    #[test]
    fn sanitize_removes_metadata_and_collapses_to_simple_webp()
    {
        let exif_blob = super::super::jpeg::build_orientation_exif(1).to_vec();
        let webp = build_webp(vec![(CHUNK_VP8X, vp8x(FLAG_EXIF)), (CHUNK_VP8, vp8_bitstream()), (CHUNK_EXIF, exif_blob)]);
        let cleaned = sanitize(&webp, false, false).expect("sanitize").expect("changed");
        let snapshot = inspect_bytes(&cleaned).expect("inspect after");
        assert!(!snapshot.tags.contains_key("EXIF:Orientation"));
        assert_eq!(snapshot.tags.get("WEBP:Flags"), None);
    }

    #[test]
    fn sanitize_preserves_orientation_inside_extended_webp()
    {
        let exif_blob = super::super::jpeg::build_orientation_exif(6).to_vec();
        let webp = build_webp(vec![(CHUNK_VP8X, vp8x(FLAG_EXIF)), (CHUNK_VP8, vp8_bitstream()), (CHUNK_EXIF, exif_blob)]);
        let cleaned = sanitize(&webp, true, false).expect("sanitize").expect("changed");
        let snapshot = inspect_bytes(&cleaned).expect("inspect after");
        assert_eq!(snapshot.tags.get("EXIF:Orientation").map(String::as_str), Some("6"));
        assert_eq!(snapshot.tags.get("WEBP:Flags").map(String::as_str), Some("exif"));
    }

    #[test]
    fn sanitize_clean_webp_returns_none()
    {
        let exif_blob = super::super::jpeg::build_orientation_exif(1).to_vec();
        let webp = build_webp(vec![(CHUNK_VP8X, vp8x(FLAG_EXIF)), (CHUNK_VP8, vp8_bitstream()), (CHUNK_EXIF, exif_blob)]);
        let cleaned = sanitize(&webp, false, false).expect("sanitize").expect("changed");
        assert!(sanitize(&cleaned, false, false).expect("second sanitize").is_none());
    }

    #[test]
    fn invalid_webp_reports_error()
    {
        assert!(inspect_bytes(b"not webp").is_err());
    }
}
