use super::EngineError;
use crate::outcome::MetadataSnapshot;
use std::collections::BTreeMap;

const SVG_ROOT_TAG: &str = "<svg";
const METADATA_TAG: &str = "metadata";
const TITLE_TAG: &str = "title";
const DESC_TAG: &str = "desc";
const COMMENT_OPEN: &str = "<!--";
const COMMENT_CLOSE: &str = "-->";
const MAX_METADATA_SUMMARY: usize = 120;
const MAX_TEXT_VALUE: usize = 160;
const MAX_XMP_LEAVES: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StripKind
{
    Comment,
    Metadata,
    Title,
    Desc,
}

#[derive(Debug, Clone)]
struct StripSpan
{
    start: usize,
    end: usize,
    kind: StripKind,
    inner: (usize, usize),
}

pub fn inspect_bytes(data: &[u8]) -> Result<MetadataSnapshot, EngineError>
{
    let text = decode_input(data)?;
    let spans = find_spans(text);
    let mut tags = BTreeMap::new();
    let mut comment_count = 0usize;
    for span in &spans
    {
        match span.kind
        {
            StripKind::Comment => {
                comment_count += 1;
            }
            StripKind::Metadata => {
                let inner = &text[span.inner.0..span.inner.1];
                if let Some(summary) = summarize(inner, MAX_METADATA_SUMMARY)
                    && !summary.is_empty()
                {
                    tags.insert("SVG:Metadata".to_string(), summary);
                }
                collect_xmp(inner, &mut tags);
            }
            StripKind::Title => {
                let inner = &text[span.inner.0..span.inner.1];
                if let Some(value) = summarize(inner, MAX_TEXT_VALUE)
                    && !value.is_empty()
                {
                    tags.insert("SVG:Title".to_string(), value);
                }
            }
            StripKind::Desc => {
                let inner = &text[span.inner.0..span.inner.1];
                if let Some(value) = summarize(inner, MAX_TEXT_VALUE)
                    && !value.is_empty()
                {
                    tags.insert("SVG:Description".to_string(), value);
                }
            }
        }
    }
    if comment_count > 0
    {
        tags.insert("SVG:Comments".to_string(), comment_count.to_string());
    }
    Ok(MetadataSnapshot { tags })
}

pub fn sanitize(data: &[u8]) -> Result<Option<Vec<u8>>, EngineError>
{
    let text = decode_input(data)?;
    let spans = find_spans(text);
    if spans.is_empty()
    {
        return Ok(None);
    }
    let mut output = String::with_capacity(text.len());
    let mut cursor = 0usize;
    for span in &spans
    {
        if span.start > cursor
        {
            output.push_str(&text[cursor..span.start]);
        }
        cursor = span.end;
    }
    if cursor < text.len()
    {
        output.push_str(&text[cursor..]);
    }
    Ok(Some(output.into_bytes()))
}

fn decode_input(data: &[u8]) -> Result<&str, EngineError>
{
    let text = std::str::from_utf8(data).map_err(|_| EngineError::InvalidFormat("svg is not valid utf-8".to_string()))?;
    if !contains_svg_root(text)
    {
        return Err(EngineError::InvalidFormat("svg root element missing".to_string()));
    }
    Ok(text)
}

fn contains_svg_root(text: &str) -> bool
{
    let lowered = text.to_ascii_lowercase();
    lowered.contains(SVG_ROOT_TAG)
}

fn find_spans(text: &str) -> Vec<StripSpan>
{
    let mut spans = Vec::new();
    let bytes = text.as_bytes();
    let mut index = 0usize;
    while index < bytes.len()
    {
        if text[index..].starts_with(COMMENT_OPEN)
        {
            let open_end = index + COMMENT_OPEN.len();
            if let Some(close) = text[open_end..].find(COMMENT_CLOSE)
            {
                let end = open_end + close + COMMENT_CLOSE.len();
                spans.push(StripSpan { start: index, end, kind: StripKind::Comment, inner: (open_end, open_end + close) });
                index = end;
                continue;
            }
            break;
        }
        if bytes[index] == b'<'
        {
            let rest = &text[index..];
            let lowered = rest.to_ascii_lowercase();
            let matched = if lowered.starts_with("<metadata")
            {
                Some((METADATA_TAG, StripKind::Metadata))
            }
            else if lowered.starts_with("<title")
            {
                Some((TITLE_TAG, StripKind::Title))
            }
            else if lowered.starts_with("<desc")
            {
                Some((DESC_TAG, StripKind::Desc))
            }
            else
            {
                None
            };
            if let Some((tag, kind)) = matched
            {
                let name_end = index + 1 + tag.len();
                if is_tag_boundary(text.as_bytes().get(name_end).copied())
                    && let Some(span) = find_element_span(text, index, name_end, tag, kind)
                {
                    index = span.end;
                    spans.push(span);
                    continue;
                }
            }
            index += 1;
            continue;
        }
        index += 1;
    }
    spans
}

fn is_tag_boundary(byte: Option<u8>) -> bool
{
    matches!(byte, Some(b' ') | Some(b'\t') | Some(b'\r') | Some(b'\n') | Some(b'>') | Some(b'/'))
}

fn find_element_span(text: &str, start: usize, name_end: usize, tag: &str, kind: StripKind) -> Option<StripSpan>
{
    let open_close = text[name_end..].find('>')? + name_end;
    let self_closing = text[name_end..open_close].trim_end().ends_with('/');
    if self_closing
    {
        return Some(StripSpan { start, end: open_close + 1, kind, inner: (open_close + 1, open_close + 1) });
    }
    let inner_start = open_close + 1;
    let closing_open = format!("</{}", tag);
    let lowered_rest = text[inner_start..].to_ascii_lowercase();
    let relative = lowered_rest.find(&closing_open)?;
    let close_start = inner_start + relative;
    let close_end = lowered_rest[relative..].find('>').map(|offset| close_start + offset + 1)?;
    Some(StripSpan { start, end: close_end, kind, inner: (inner_start, close_start) })
}

fn summarize(inner: &str, limit: usize) -> Option<String>
{
    let collapsed: String = inner.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = collapsed.trim();
    if trimmed.is_empty()
    {
        return None;
    }
    let count = trimmed.chars().count();
    if count > limit
    {
        let cut: String = trimmed.chars().take(limit).collect();
        Some(format!("{}...", cut))
    }
    else
    {
        Some(trimmed.to_string())
    }
}

fn collect_xmp(xml: &str, tags: &mut BTreeMap<String, String>)
{
    let extracted = super::xmp::extract_leaf_elements(xml);
    for (name, value) in extracted.into_iter().take(MAX_XMP_LEAVES)
    {
        tags.insert(format!("XMP:{}", name), value);
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    const SAMPLE: &str = "<?xml version=\"1.0\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"10\" height=\"10\">\n  <!-- a comment -->\n  <title>My Title</title>\n  <desc>  Some   description text </desc>\n  <metadata><x:xmpmeta><dc:creator>Alice</dc:creator></x:xmpmeta></metadata>\n  <rect width=\"10\" height=\"10\"/>\n</svg>\n";

    #[test]
    fn svg_inspect_reports_title_desc_metadata_comments()
    {
        let snapshot = inspect_bytes(SAMPLE.as_bytes()).expect("inspect");
        assert_eq!(snapshot.tags.get("SVG:Title").map(String::as_str), Some("My Title"));
        assert_eq!(snapshot.tags.get("SVG:Description").map(String::as_str), Some("Some description text"));
        assert_eq!(snapshot.tags.get("SVG:Comments").map(String::as_str), Some("1"));
        assert!(snapshot.tags.get("SVG:Metadata").is_some_and(|value| value.contains("Alice")));
        assert_eq!(snapshot.tags.get("XMP:creator").map(String::as_str), Some("Alice"));
    }

    #[test]
    fn svg_sanitize_removes_metadata_and_keeps_rest()
    {
        let cleaned = sanitize(SAMPLE.as_bytes()).expect("sanitize").expect("changed");
        let text = String::from_utf8(cleaned.clone()).expect("utf8");
        assert!(!text.contains("My Title"));
        assert!(!text.contains("description"));
        assert!(!text.contains("xmpmeta"));
        assert!(!text.contains("a comment"));
        assert!(text.contains("<?xml version=\"1.0\"?>"));
        assert!(text.contains("<svg xmlns="));
        assert!(text.contains("<rect width=\"10\" height=\"10\"/>"));
        let after = inspect_bytes(&cleaned).expect("inspect after");
        assert!(after.is_empty(), "leftover: {:?}", after.tags);
        assert!(sanitize(&cleaned).expect("sanitize again").is_none());
    }

    #[test]
    fn svg_self_closing_metadata_is_removed()
    {
        let input = "<svg><metadata data-x=\"1\" /><rect/></svg>";
        let cleaned = sanitize(input.as_bytes()).expect("sanitize").expect("changed");
        assert_eq!(String::from_utf8(cleaned).expect("utf8"), "<svg><rect/></svg>");
    }

    #[test]
    fn svg_without_metadata_is_unchanged()
    {
        let input = "<svg xmlns=\"http://www.w3.org/2000/svg\"><rect/></svg>";
        assert!(sanitize(input.as_bytes()).expect("sanitize").is_none());
        let snapshot = inspect_bytes(input.as_bytes()).expect("inspect");
        assert!(snapshot.is_empty());
    }

    #[test]
    fn invalid_svg_reports_error()
    {
        assert!(inspect_bytes(b"not xml").is_err());
        assert!(sanitize(b"not xml").is_err());
        assert!(inspect_bytes(&[0xFF, 0xFE, 0x00]).is_err());
    }
}
