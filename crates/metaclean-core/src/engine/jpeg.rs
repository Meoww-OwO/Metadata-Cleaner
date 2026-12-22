use super::EngineError;
use crate::outcome::MetadataSnapshot;
use img_parts::jpeg::{markers, Jpeg, JpegSegment};
use img_parts::{Bytes, ImageEXIF, ImageICC};
use std::collections::BTreeMap;

const EXIF_PREFIX: &[u8] = b"Exif\0\0";
const APP0: u8 = markers::APP0;
const APP15: u8 = markers::APP15;
const JPG0: u8 = 0xF0;
const JPG13: u8 = 0xFD;const XMP_PREFIX: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
const EXTENDED_XMP_PREFIX: &[u8] = b"http://ns.adobe.com/xmp/extension/\0";
const ICC_PREFIX: &[u8] = b"ICC_PROFILE\0";
const MPF_PREFIX: &[u8] = b"MPF\0";
const JFIF_PREFIX: &[u8] = b"JFIF\0";
const JFXX_PREFIX: &[u8] = b"JFXX\0";
const ADOBE_PREFIX: &[u8] = b"Adobe";
const PHOTOSHOP_PREFIX: &[u8] = b"Photoshop 3.0\0";

const ORIENTATION_TAG: u16 = 0x0112;
const TIFF_LE_HEADER: [u8; 8] = [0x49, 0x49, 0x2A, 0x00, 0x08, 0x00, 0x00, 0x00];
const TIFF_IFD_OFFSET_ENTRIES: usize = 8;
const TIFF_ENTRY_TAG: [u8; 2] = [0x12, 0x01];
const TIFF_ENTRY_TYPE_SHORT: [u8; 2] = [0x03, 0x00];
const TIFF_ENTRY_COUNT_ONE: [u8; 4] = [0x01, 0x00, 0x00, 0x00];
const TIFF_NEXT_IFD_OFFSET_ZERO: [u8; 4] = [0x00, 0x00, 0x00, 0x00];

pub fn inspect_bytes(data: &[u8]) -> Result<MetadataSnapshot, EngineError>
{
    let jpeg = Jpeg::from_bytes(Bytes::copy_from_slice(data)).map_err(|error| EngineError::InvalidFormat(format!("jpeg parse failed: {}", error)))?;
    let mut tags = BTreeMap::new();
    for segment in jpeg.segments()
    {
        let marker = segment.marker();
        let contents = segment.contents();
        match marker
        {
            markers::APP0 => {
                if contents.starts_with(JFIF_PREFIX)
                {
                    tags.insert("JFIF:Identifier".to_string(), "JFIF".to_string());
                    if contents.len() >= 14
                    {
                        let major = contents[7];
                        let minor = contents[8];
                        tags.insert("JFIF:Version".to_string(), format!("{}.{:02}", major, minor));
                    }
                }
                else if contents.starts_with(JFXX_PREFIX)
                {
                    tags.insert("JFIF:Extension".to_string(), format!("{} bytes", contents.len()));
                }
            }
            markers::APP1 => {
                if contents.starts_with(EXIF_PREFIX)
                {
                    collect_exif_tags(&contents[EXIF_PREFIX.len()..], &mut tags);
                }
                else if contents.starts_with(XMP_PREFIX)
                {
                    let xml = &contents[XMP_PREFIX.len()..];
                    collect_xmp_tags(xml, &mut tags);
                }
                else if contents.starts_with(EXTENDED_XMP_PREFIX)
                {
                    tags.insert("XMP:ExtendedPacket".to_string(), format!("{} bytes", contents.len()));
                }
                else
                {
                    tags.insert("APP1:Unknown".to_string(), format!("{} bytes", contents.len()));
                }
            }
            markers::APP2 => {
                if contents.starts_with(ICC_PREFIX)
                {
                    tags.insert("ICC_Profile:Profile".to_string(), format!("{} bytes", contents.len().saturating_sub(ICC_PREFIX.len())));
                }
                else if contents.starts_with(MPF_PREFIX)
                {
                    tags.insert("MPF:SecondaryImage".to_string(), format!("{} bytes", contents.len()));
                }
                else
                {
                    tags.insert("APP2:Unknown".to_string(), format!("{} bytes", contents.len()));
                }
            }
            markers::APP13 => {
                if contents.starts_with(PHOTOSHOP_PREFIX)
                {
                    tags.insert("Photoshop:Resources".to_string(), format!("{} bytes", contents.len()));
                }
                else
                {
                    tags.insert("APP13:Unknown".to_string(), format!("{} bytes", contents.len()));
                }
            }
            markers::APP14 => {
                if contents.starts_with(ADOBE_PREFIX)
                {
                    let transform = contents.get(11).copied().unwrap_or(0);
                    tags.insert("Adobe:ColorTransform".to_string(), transform.to_string());
                }
                else
                {
                    tags.insert("APP14:Unknown".to_string(), format!("{} bytes", contents.len()));
                }
            }
            markers::COM => {
                tags.insert("Comment:Text".to_string(), String::from_utf8_lossy(contents).to_string());
            }
            marker if (APP0..=APP15).contains(&marker) => {
                tags.insert(format!("APP{}:Data", marker - APP0), format!("{} bytes", contents.len()));
            }
            _ => {}
        }
    }
    Ok(MetadataSnapshot { tags })
}

pub fn sanitize(data: &[u8], preserve_orientation: bool, preserve_color_profile: bool) -> Result<Option<Vec<u8>>, EngineError>
{
    let mut jpeg = Jpeg::from_bytes(Bytes::copy_from_slice(data)).map_err(|error| EngineError::InvalidFormat(format!("jpeg parse failed: {}", error)))?;
    let original_len = jpeg.segments().len();
    let orientation = read_orientation(&jpeg);
    let icc_profile = if preserve_color_profile { jpeg.icc_profile() } else { None };
    let before_markers: Vec<u8> = jpeg.segments().iter().map(|segment| segment.marker()).collect();
    jpeg.segments_mut().retain(|segment| {
        let marker = segment.marker();
        if marker == markers::APP14
        {
            return true;
        }
        if marker == markers::APP2 && preserve_color_profile
        {
            return segment.contents().starts_with(ICC_PREFIX);
        }
        if (APP0..=APP15).contains(&marker) || marker == markers::COM || (JPG0..=JPG13).contains(&marker)
        {
            return false;
        }
        true
    });
    let removed_any = jpeg.segments().len() != original_len || before_markers.iter().any(|marker| (APP0..=APP15).contains(marker) || *marker == markers::COM || (JPG0..=JPG13).contains(marker));
    let mut changed = removed_any;
    if preserve_color_profile
        && let Some(profile) = icc_profile
    {
        let has_icc = jpeg.segments().iter().any(|segment| segment.marker() == markers::APP2 && segment.contents().starts_with(ICC_PREFIX));
        if !has_icc
        {
            jpeg.set_icc_profile(Some(profile));
            changed = true;
        }
    }
    if preserve_orientation
        && let Some(value) = orientation
        && value != 1
    {
        jpeg.set_exif(Some(build_orientation_exif(value)));
        changed = true;
    }
    if !changed
    {
        return Ok(None);
    }
    let mut output = Vec::with_capacity(jpeg.len());
    jpeg.encoder().write_to(&mut output).map_err(|error| EngineError::Write(format!("jpeg encode failed: {}", error)))?;
    Ok(Some(output))
}

fn read_orientation(jpeg: &Jpeg) -> Option<u16>
{
    let exif = jpeg.exif()?;
    let parsed = exif::Reader::new().read_raw(exif.to_vec()).ok()?;
    let field = parsed.get_field(exif::Tag::Orientation, exif::In::PRIMARY)?;
    let value = field.value.get_uint(0)?;
    if (1..=8).contains(&value)
    {
        Some(value as u16)
    }
    else
    {
        Some(1)
    }
}

pub fn build_orientation_exif(orientation: u16) -> Bytes
{
    let mut blob = Vec::with_capacity(26);
    blob.extend_from_slice(&TIFF_LE_HEADER);
    blob.extend_from_slice(&1u16.to_le_bytes());
    blob.extend_from_slice(&TIFF_ENTRY_TAG);
    blob.extend_from_slice(&TIFF_ENTRY_TYPE_SHORT);
    blob.extend_from_slice(&TIFF_ENTRY_COUNT_ONE);
    blob.extend_from_slice(&orientation.to_le_bytes());
    blob.extend_from_slice(&[0u8, 0u8]);
    blob.extend_from_slice(&TIFF_NEXT_IFD_OFFSET_ZERO);
    debug_assert_eq!(blob.len(), TIFF_IFD_OFFSET_ENTRIES + 2 + 12 + 4);
    Bytes::from(blob)
}

fn collect_exif_tags(blob: &[u8], tags: &mut BTreeMap<String, String>)
{
    if blob.len() < 8
    {
        return;
    }
    let Ok(parsed) = exif::Reader::new().read_raw(blob.to_vec()) else
    {
        return;
    };
    for field in parsed.fields()
    {
        let value = super::exif_field_value(&parsed, field);
        tags.insert(format!("EXIF:{}", field.tag), value);
    }
}

fn collect_xmp_tags(xml: &[u8], tags: &mut BTreeMap<String, String>)
{
    let text = String::from_utf8_lossy(xml);
    let extracted = super::xmp::extract_leaf_elements(&text);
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
fn unused_prefix_reference() -> &'static [u8]
{
    let _ = ORIENTATION_TAG;
    let _ = JpegSegment::new;
    EXIF_PREFIX
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn tiny_jpeg_with_segments() -> Vec<u8>
    {
        let mut bytes: Vec<u8> = Vec::new();
        bytes.extend_from_slice(&[0xFF, 0xD8]);
        let app0_payload = b"JFIF\0\x01\x01\x00\x00\x01\x00\x01\x00\x00";
        bytes.extend_from_slice(&[0xFF, 0xE0]);
        bytes.extend_from_slice(&((app0_payload.len() + 2) as u16).to_be_bytes());
        bytes.extend_from_slice(app0_payload);
        let comment = b"secret note";
        bytes.extend_from_slice(&[0xFF, 0xFE]);
        bytes.extend_from_slice(&((comment.len() + 2) as u16).to_be_bytes());
        bytes.extend_from_slice(comment);
        let exif_blob = build_orientation_exif(6);
        let mut app1 = Vec::new();
        app1.extend_from_slice(EXIF_PREFIX);
        app1.extend_from_slice(&exif_blob);
        bytes.extend_from_slice(&[0xFF, 0xE1]);
        bytes.extend_from_slice(&((app1.len() + 2) as u16).to_be_bytes());
        bytes.extend_from_slice(&app1);
        bytes.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x02]);
        bytes.extend_from_slice(&[0x11, 0x22, 0x33, 0xFF, 0xD9]);
        bytes
    }

    #[test]
    fn inspect_lists_comment_and_exif()
    {
        let jpeg = tiny_jpeg_with_segments();
        let snapshot = inspect_bytes(&jpeg).expect("inspect");
        assert_eq!(snapshot.tags.get("Comment:Text").map(String::as_str), Some("secret note"));
        assert_eq!(snapshot.tags.get("EXIF:Orientation").map(String::as_str), Some("6"));
    }

    #[test]
    fn sanitize_without_preserve_removes_comment_and_exif()
    {
        let jpeg = tiny_jpeg_with_segments();
        let cleaned = sanitize(&jpeg, false, false).expect("sanitize").expect("changed");
        let after = inspect_bytes(&cleaned).expect("inspect after");
        assert!(!after.tags.contains_key("Comment:Text"));
        assert!(!after.tags.contains_key("EXIF:Orientation"));
        assert!(cleaned.ends_with(&[0x11, 0x22, 0x33, 0xFF, 0xD9]));
    }

    #[test]
    fn sanitize_with_preserve_keeps_orientation_only()
    {
        let jpeg = tiny_jpeg_with_segments();
        let cleaned = sanitize(&jpeg, true, false).expect("sanitize").expect("changed");
        let after = inspect_bytes(&cleaned).expect("inspect after");
        assert_eq!(after.tags.get("EXIF:Orientation").map(String::as_str), Some("6"));
        assert!(!after.tags.contains_key("Comment:Text"));
        assert_eq!(after.tags.len(), 1);
    }

    #[test]
    fn sanitize_clean_jpeg_returns_none()
    {
        let jpeg = tiny_jpeg_with_segments();
        let cleaned = sanitize(&jpeg, false, false).expect("sanitize").expect("changed");
        assert!(sanitize(&cleaned, false, false).expect("second sanitize").is_none());
    }

    #[test]
    fn invalid_jpeg_reports_error()
    {
        assert!(inspect_bytes(b"not a jpeg").is_err());
        assert!(sanitize(b"not a jpeg", false, false).is_err());
    }

    #[test]
    fn orientation_exif_blob_is_26_bytes_and_parseable()
    {
        let blob = build_orientation_exif(8);
        assert_eq!(blob.len(), 26);
        let parsed = exif::Reader::new().read_raw(blob.to_vec()).expect("parse");
        let field = parsed.get_field(exif::Tag::Orientation, exif::In::PRIMARY).expect("orientation");
        assert_eq!(field.value.get_uint(0), Some(8));
    }
}
