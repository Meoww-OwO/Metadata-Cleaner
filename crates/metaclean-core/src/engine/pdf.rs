use super::EngineError;
use crate::outcome::MetadataSnapshot;
use lopdf::{Document, Object, ObjectId};
use std::collections::BTreeMap;

const INFO_KEYS: &[&[u8]] = &[b"Title", b"Author", b"Subject", b"Keywords", b"Creator", b"Producer", b"CreationDate", b"ModDate", b"Trapped", b"Metadata"];
const MAX_STREAM_INFLATE_BYTES: usize = 4 * 1024 * 1024;
const CATALOG_METADATA: &[u8] = b"Metadata";
const CATALOG_PIECE_INFO: &[u8] = b"PieceInfo";
const TRAILER_INFO: &[u8] = b"Info";
const TYPE_KEY: &[u8] = b"Type";
const SUBTYPE_KEY: &[u8] = b"Subtype";
const METADATA_TYPE: &[u8] = b"Metadata";
const XML_SUBTYPE: &[u8] = b"XML";

fn object_to_text(object: &Object) -> Option<String>
{
    match object
    {
        Object::String(bytes, _) => Some(String::from_utf8_lossy(bytes).to_string()),
        Object::Name(bytes) => Some(String::from_utf8_lossy(bytes).to_string()),
        Object::Integer(value) => Some(value.to_string()),
        Object::Real(value) => Some(value.to_string()),
        Object::Boolean(value) => Some(value.to_string()),
        _ => None,
    }
}

pub fn inspect_bytes(data: &[u8]) -> Result<MetadataSnapshot, EngineError>
{
    let document = Document::load_mem(data).map_err(|error| EngineError::InvalidFormat(format!("pdf parse failed: {}", error)))?;
    Ok(inspect_document(&document))
}

fn inspect_document(document: &Document) -> MetadataSnapshot
{
    let mut tags = BTreeMap::new();
    if let Ok(info_reference) = document.trailer.get(TRAILER_INFO).and_then(Object::as_reference)
        && let Ok(info) = document.get_dictionary(info_reference)
    {
        for (key, value) in info.iter()
        {
            let key_name = String::from_utf8_lossy(key).to_string();
            if let Some(text) = object_to_text(value)
            {
                tags.insert(format!("PDF:{}", key_name), text);
            }
        }
    }
    if let Ok(catalog) = document.catalog()
        && let Ok(metadata_reference) = catalog.get(CATALOG_METADATA).and_then(Object::as_reference)
        && let Ok(object) = document.get_object(metadata_reference)
        && let Ok(stream) = object.as_stream()
    {
        let content = stream.decompressed_content().or_else(|_| stream.get_plain_content()).unwrap_or_default();
        if content.len() <= MAX_STREAM_INFLATE_BYTES
        {
            let xml = String::from_utf8_lossy(&content);
            let extracted = super::xmp::extract_leaf_elements(&xml);
            if extracted.is_empty()
            {
                tags.insert("XMP:Packet".to_string(), format!("{} bytes", content.len()));
            }
            for (name, value) in extracted
            {
                tags.insert(format!("XMP:{}", name), value);
            }
        }
    }
    MetadataSnapshot { tags }
}

pub fn sanitize(data: &[u8]) -> Result<Option<Vec<u8>>, EngineError>
{
    let mut document = Document::load_mem(data).map_err(|error| EngineError::InvalidFormat(format!("pdf parse failed: {}", error)))?;
    if document.is_encrypted()
    {
        return Err(EngineError::Refused("encrypted PDF documents are not supported".to_string()));
    }
    let before = inspect_document(&document);
    if before.is_empty()
    {
        return Ok(None);
    }
    if let Ok(catalog) = document.catalog_mut()
    {
        catalog.remove(CATALOG_METADATA);
        catalog.remove(CATALOG_PIECE_INFO);
    }
    if let Ok(info_reference) = document.trailer.get(TRAILER_INFO).and_then(Object::as_reference)
        && let Ok(info) = document.get_dictionary_mut(info_reference)
    {
        for key in INFO_KEYS
        {
            info.remove(key);
        }
    }
    let metadata_objects: Vec<ObjectId> = document.objects.iter().filter_map(|(id, object)| {
        let is_metadata_stream = object.as_stream().ok().map(|stream| {
            let dict = &stream.dict;
            let type_is_metadata = dict.get(TYPE_KEY).ok().and_then(|value| value.as_name().ok()) == Some(METADATA_TYPE);
            let subtype_is_xml = dict.get(SUBTYPE_KEY).ok().and_then(|value| value.as_name().ok()) == Some(XML_SUBTYPE);
            type_is_metadata || subtype_is_xml
        }).unwrap_or(false);
        if is_metadata_stream
        {
            Some(*id)
        }
        else
        {
            None
        }
    }).collect();
    for id in metadata_objects
    {
        document.delete_object(id);
    }
    document.prune_objects();
    let mut output = Vec::with_capacity(data.len());
    document.save_to(&mut output).map_err(|error| EngineError::Write(format!("pdf write failed: {}", error)))?;
    Ok(Some(output))
}

#[cfg(test)]
mod tests
{
    use super::*;
    use lopdf::{dictionary, Stream, StringFormat};

    fn build_pdf(with_info: bool, with_metadata: bool) -> Vec<u8>
    {
        let mut document = Document::with_version("1.5");
        let pages_id = document.new_object_id();
        let page_id = document.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 200.into(), 200.into()],
        });
        let pages = dictionary! {
            "Type" => "Pages",
            "Kids" => vec![page_id.into()],
            "Count" => 1,
        };
        document.objects.insert(pages_id, Object::Dictionary(pages));
        let catalog_id = document.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        document.trailer.set("Root", catalog_id);
        if with_info
        {
            let info_id = document.add_object(dictionary! {
                "Author" => Object::string_literal("Alice"),
                "Producer" => Object::string_literal("Test Producer"),
            });
            document.trailer.set("Info", info_id);
        }
        if with_metadata
        {
            let xmp = "<?xpacket begin=\"\"?><x:xmpmeta><dc:creator>Bob</dc:creator></x:xmpmeta><?xpacket end=\"w\"?>";
            let metadata_id = document.add_object(Stream::new(dictionary! {
                "Type" => "Metadata",
                "Subtype" => "XML",
            }, xmp.as_bytes().to_vec()));
            let catalog = document.catalog_mut().expect("catalog");
            catalog.set("Metadata", metadata_id);
            let _ = StringFormat::Literal;
        }
        let mut bytes = Vec::new();
        document.save_to(&mut bytes).expect("save pdf");
        bytes
    }

    #[test]
    fn inspect_reads_info_dictionary_and_xmp()
    {
        let pdf = build_pdf(true, true);
        let snapshot = inspect_bytes(&pdf).expect("inspect");
        assert_eq!(snapshot.tags.get("PDF:Author").map(String::as_str), Some("Alice"));
        assert_eq!(snapshot.tags.get("PDF:Producer").map(String::as_str), Some("Test Producer"));
        assert_eq!(snapshot.tags.get("XMP:creator").map(String::as_str), Some("Bob"));
    }

    #[test]
    fn sanitize_removes_info_and_xmp_with_full_rewrite()
    {
        let pdf = build_pdf(true, true);
        let cleaned = sanitize(&pdf).expect("sanitize").expect("changed");
        let snapshot = inspect_bytes(&cleaned).expect("inspect after");
        assert!(!snapshot.tags.contains_key("PDF:Author"));
        assert!(!snapshot.tags.contains_key("PDF:Producer"));
        assert!(!snapshot.tags.contains_key("XMP:creator"));
    }

    #[test]
    fn sanitize_clean_pdf_returns_none()
    {
        let pdf = build_pdf(false, false);
        assert!(sanitize(&pdf).expect("sanitize").is_none());
    }

    #[test]
    fn invalid_pdf_reports_error()
    {
        assert!(inspect_bytes(b"not a pdf").is_err());
        assert!(sanitize(b"not a pdf").is_err());
    }
}
