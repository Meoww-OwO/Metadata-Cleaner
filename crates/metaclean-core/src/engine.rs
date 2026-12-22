use crate::outcome::{CleanRequest, MetadataSnapshot};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineError
{
    Unsupported,
    Io(String),
    InvalidFormat(String),
    Refused(String),
    Write(String),
    Verification(String),
}

impl std::fmt::Display for EngineError
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result
    {
        match self
        {
            EngineError::Unsupported => write!(f, "unsupported format"),
            EngineError::Io(message) => write!(f, "io error: {}", message),
            EngineError::InvalidFormat(message) => write!(f, "invalid format: {}", message),
            EngineError::Refused(message) => write!(f, "refused: {}", message),
            EngineError::Write(message) => write!(f, "write error: {}", message),
            EngineError::Verification(message) => write!(f, "verification error: {}", message),
        }
    }
}

impl std::error::Error for EngineError {}

pub trait MetadataCleaner: Send + Sync
{
    fn inspect(&self, path: &std::path::Path) -> Result<MetadataSnapshot, EngineError>;
    fn clean(&self, request: &CleanRequest, destination: Option<&std::path::Path>) -> Result<CleanReport, EngineError>;
}

#[derive(Debug, Clone)]
pub struct CleanReport
{
    pub output_path: PathBuf,
    pub before: MetadataSnapshot,
    pub after: MetadataSnapshot,
}

pub fn removed_field_count(before: &MetadataSnapshot, after: &MetadataSnapshot) -> usize
{
    before.tags.keys().filter(|key| !after.tags.contains_key(*key)).count()
}

#[cfg(test)]
mod tests
{
    use super::*;
    use std::collections::BTreeMap;

    fn snapshot(entries: &[(&str, &str)]) -> MetadataSnapshot
    {
        MetadataSnapshot { tags: entries.iter().map(|(key, value)| (key.to_string(), value.to_string())).collect::<BTreeMap<_, _>>() }
    }

    #[test]
    fn removed_field_count_counts_only_missing_keys()
    {
        let before = snapshot(&[("EXIF:Make", "Canon"), ("EXIF:Model", "EOS"), ("EXIF:Orientation", "1")]);
        let after = snapshot(&[("EXIF:Orientation", "1")]);
        assert_eq!(removed_field_count(&before, &after), 2);
    }

    #[test]
    fn removed_field_count_is_zero_for_identical_snapshots()
    {
        let before = snapshot(&[("PNG:Author", "me")]);
        assert_eq!(removed_field_count(&before, &before), 0);
    }

    #[test]
    fn engine_error_messages_are_readable()
    {
        assert!(EngineError::Unsupported.to_string().contains("unsupported"));
        assert!(EngineError::Io("disk full".to_string()).to_string().contains("disk full"));
    }
}
