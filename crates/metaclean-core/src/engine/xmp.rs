use std::collections::BTreeMap;

const MAX_VALUE_LENGTH: usize = 160;
const MAX_FIELDS: usize = 64;

pub fn extract_leaf_elements(xml: &str) -> Vec<(String, String)>
{
    let mut result: BTreeMap<String, String> = BTreeMap::new();
    let bytes = xml.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() && result.len() < MAX_FIELDS
    {
        let Some(open_relative) = xml[index..].find('<') else
        {
            break;
        };
        let open = index + open_relative;
        let Some(close_relative) = xml[open..].find('>') else
        {
            break;
        };
        let close = open + close_relative;
        let tag_body = &xml[open + 1..close];
        if tag_body.is_empty() || tag_body.starts_with('/') || tag_body.starts_with('?') || tag_body.starts_with('!')
        {
            index = close + 1;
            continue;
        }
        let tag_name = tag_body.split_whitespace().next().unwrap_or("").trim_end_matches('/');
        if tag_body.ends_with('/') || tag_name.is_empty()
        {
            index = close + 1;
            continue;
        }
        let closing = format!("</{}>", tag_name);
        let Some(end_relative) = xml[close + 1..].find(&closing) else
        {
            index = close + 1;
            continue;
        };
        let value_start = close + 1;
        let value_end = value_start + end_relative;
        let raw_value = &xml[value_start..value_end];
        if raw_value.contains('<')
        {
            index = close + 1;
            continue;
        }
        let cleaned = clean_value(raw_value);
        if !cleaned.is_empty()
        {
            result.entry(strip_namespace(tag_name)).or_insert(cleaned);
        }
        index = value_end + closing.len();
    }
    result.into_iter().collect()
}

fn clean_value(raw: &str) -> String
{
    let collapsed: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = collapsed.trim();
    if trimmed.chars().count() > MAX_VALUE_LENGTH
    {
        let cut: String = trimmed.chars().take(MAX_VALUE_LENGTH).collect();
        format!("{}...", cut)
    }
    else
    {
        trimmed.to_string()
    }
}

fn strip_namespace(name: &str) -> String
{
    match name.rsplit_once(':')
    {
        Some((_, local)) => local.to_string(),
        None => name.to_string(),
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn extracts_simple_leaf_values()
    {
        let xml = "<x:xmpmeta><dc:creator>Alice</dc:creator><xmp:CreatorTool>Camera App</xmp:CreatorTool></x:xmpmeta>";
        let fields = extract_leaf_elements(xml);
        assert!(fields.contains(&("creator".to_string(), "Alice".to_string())));
        assert!(fields.contains(&("CreatorTool".to_string(), "Camera App".to_string())));
    }

    #[test]
    fn ignores_nested_containers()
    {
        let xml = "<dc:subject><rdf:Bag><rdf:li>one</rdf:li></rdf:Bag></dc:subject>";
        let fields = extract_leaf_elements(xml);
        assert!(fields.iter().any(|(key, value)| key == "li" && value == "one"));
        assert!(!fields.iter().any(|(key, _)| key == "subject"));
    }

    #[test]
    fn collapses_whitespace_and_truncates_long_values()
    {
        let long = "a".repeat(300);
        let xml = format!("<dc:title>  hello \n  world  </dc:title><dc:desc>{}</dc:desc>", long);
        let fields = extract_leaf_elements(&xml);
        assert!(fields.contains(&("title".to_string(), "hello world".to_string())));
        let desc = fields.iter().find(|(key, _)| key == "desc").expect("desc");
        assert!(desc.1.ends_with("..."));
    }

    #[test]
    fn empty_and_malformed_inputs_do_not_panic()
    {
        assert!(extract_leaf_elements("").is_empty());
        assert!(extract_leaf_elements("<unclosed").is_empty());
        assert!(extract_leaf_elements("<a>value").is_empty());
    }
}
