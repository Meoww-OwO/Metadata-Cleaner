use std::collections::BTreeMap;

pub const EXCLUDED_DIFF_FIELDS: &[&str] = &["SourceFile", "ImageSize", "Megapixels"];

pub const GROUP_CAMERA: &str = "Camera";
pub const GROUP_GPS: &str = "GPS";
pub const GROUP_TIME: &str = "Time";
pub const GROUP_AUTHOR: &str = "Author";
pub const GROUP_IMAGE: &str = "Image";
pub const GROUP_VIDEO: &str = "Video";
pub const GROUP_XMP: &str = "XMP";
pub const GROUP_IPTC: &str = "IPTC";
pub const GROUP_ICC_PROFILE: &str = "ICC_Profile";
pub const GROUP_MAKER_NOTES: &str = "MakerNotes";
pub const GROUP_OTHER: &str = "Other";

pub const FRIENDLY_GROUP_KEYS: &[(&str, &str)] = &[
    (GROUP_CAMERA, "metaGroupCamera"),
    (GROUP_GPS, "metaGroupLocation"),
    (GROUP_TIME, "metaGroupTime"),
    (GROUP_AUTHOR, "metaGroupAuthor"),
    (GROUP_IMAGE, "metaGroupImage"),
    (GROUP_VIDEO, "metaGroupVideo"),
    (GROUP_XMP, "metaGroupDocument"),
    (GROUP_IPTC, "metaGroupPublishing"),
    (GROUP_ICC_PROFILE, "metaGroupColorProfile"),
    (GROUP_MAKER_NOTES, "metaGroupCameraInternals"),
];

#[derive(Debug, Clone, PartialEq)]
pub struct MetadataDiffField
{
    pub name: String,
    pub value: String,
    pub removed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MetadataDiffGroup
{
    pub raw_group_name: String,
    pub friendly_name_key: String,
    pub fields: Vec<MetadataDiffField>,
    pub removed_count: usize,
    pub total_count: usize,
}

pub fn get_friendly_group_key(raw_group_name: &str) -> String
{
    FRIENDLY_GROUP_KEYS.iter().find(|(raw, _)| *raw == raw_group_name).map(|(_, key)| key.to_string()).unwrap_or_else(|| "metaGroupOther".to_string())
}

pub fn parse_grouped_key(key: &str) -> (String, String)
{
    match key.split_once(':')
    {
        Some((group, field)) => (group.to_string(), field.to_string()),
        None => (GROUP_OTHER.to_string(), key.to_string()),
    }
}

pub fn is_excluded_diff_field(field: &str) -> bool
{
    EXCLUDED_DIFF_FIELDS.iter().any(|excluded| *excluded == field)
}

pub fn compute_metadata_diff(before: &BTreeMap<String, String>, after: &BTreeMap<String, String>) -> Vec<MetadataDiffGroup>
{
    let mut groups: BTreeMap<String, Vec<MetadataDiffField>> = BTreeMap::new();
    for (key, value) in before
    {
        let (group, field) = parse_grouped_key(key);
        if is_excluded_diff_field(&field)
        {
            continue;
        }
        let removed = !after.contains_key(key);
        groups.entry(group).or_default().push(MetadataDiffField { name: field, value: value.clone(), removed });
    }
    for (key, value) in after
    {
        if before.contains_key(key)
        {
            continue;
        }
        let (group, field) = parse_grouped_key(key);
        if is_excluded_diff_field(&field)
        {
            continue;
        }
        groups.entry(group).or_default().push(MetadataDiffField { name: field, value: value.clone(), removed: false });
    }
    let mut result: Vec<MetadataDiffGroup> = groups.into_iter().map(|(raw_group_name, fields)| {
        let removed_count = fields.iter().filter(|f| f.removed).count();
        let total_count = fields.len();
        let friendly_name_key = get_friendly_group_key(&raw_group_name);
        MetadataDiffGroup { raw_group_name, friendly_name_key, fields, removed_count, total_count }
    }).collect();
    result.sort_by(|left, right| left.friendly_name_key.cmp(&right.friendly_name_key));
    result
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn map(pairs: &[(&str, &str)]) -> BTreeMap<String, String>
    {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn removed_fields_are_flagged()
    {
        let before = map(&[("EXIF:Make", "Canon"), ("EXIF:Model", "EOS")]);
        let after = map(&[("EXIF:Make", "Canon")]);
        let groups = compute_metadata_diff(&before, &after);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].removed_count, 1);
        assert_eq!(groups[0].total_count, 2);
    }

    #[test]
    fn excluded_fields_are_dropped()
    {
        let before = map(&[("SourceFile", "a.jpg"), ("Composite:Megapixels", "12.0"), ("EXIF:Make", "Canon")]);
        let after = map(&[]);
        let groups = compute_metadata_diff(&before, &after);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].raw_group_name, "EXIF");
    }

    #[test]
    fn key_without_group_falls_into_other()
    {
        let (group, field) = parse_grouped_key("Make");
        assert_eq!(group, GROUP_OTHER);
        assert_eq!(field, "Make");
    }

    #[test]
    fn friendly_keys_map_known_groups_and_default_other()
    {
        assert_eq!(get_friendly_group_key("GPS"), "metaGroupLocation");
        assert_eq!(get_friendly_group_key("Nope"), "metaGroupOther");
    }

    #[test]
    fn after_only_fields_are_not_removed()
    {
        let before = map(&[]);
        let after = map(&[("EXIF:Orientation", "1")]);
        let groups = compute_metadata_diff(&before, &after);
        assert_eq!(groups[0].removed_count, 0);
        assert!(!groups[0].fields[0].removed);
    }
}
