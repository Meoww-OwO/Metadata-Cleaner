use crate::file_types::FileCategory;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessingStatus
{
    Pending,
    Reading,
    Processing,
    Complete,
    NoMetadataFound,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutcomeKind
{
    Cleaned,
    AlreadyClean,
    Unchanged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureKind
{
    Refused,
    Verification,
    Cleanup,
    Xattr,
    Write,
    Commit,
    Read,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MetadataSnapshot
{
    pub tags: BTreeMap<String, String>,
}

impl MetadataSnapshot
{
    pub fn empty() -> Self
    {
        Self { tags: BTreeMap::new() }
    }

    pub fn len(&self) -> usize
    {
        self.tags.len()
    }

    pub fn is_empty(&self) -> bool
    {
        self.tags.is_empty()
    }
}

#[derive(Debug, Clone)]
pub struct CleanRequest
{
    pub path: std::path::PathBuf,
    pub preserve_orientation: bool,
    pub preserve_color_profile: bool,
    pub preserve_resolution: bool,
    pub preserve_timestamps: bool,
    pub save_as_copy: bool,
    pub remove_xattrs: bool,
}

#[derive(Debug, Clone)]
pub struct CleanOutcome
{
    pub path: std::path::PathBuf,
    pub output_path: Option<std::path::PathBuf>,
    pub status: ProcessingStatus,
    pub outcome_kind: Option<OutcomeKind>,
    pub failure_kind: Option<FailureKind>,
    pub error: Option<String>,
    pub detail: Option<String>,
    pub before_tags: Option<MetadataSnapshot>,
    pub after_tags: Option<MetadataSnapshot>,
    pub removed_fields: usize,
    pub was_forced_copy: bool,
    pub category: Option<FileCategory>,
    pub size_bytes: u64,
    pub duration_ms: u128,
}

impl CleanOutcome
{
    pub fn pending(path: std::path::PathBuf, size_bytes: u64) -> Self
    {
        Self {
            path,
            output_path: None,
            status: ProcessingStatus::Pending,
            outcome_kind: None,
            failure_kind: None,
            error: None,
            detail: None,
            before_tags: None,
            after_tags: None,
            removed_fields: 0,
            was_forced_copy: false,
            category: None,
            size_bytes,
            duration_ms: 0,
        }
    }

    pub fn error(path: std::path::PathBuf, size_bytes: u64, failure_kind: FailureKind, message: String) -> Self
    {
        Self {
            path,
            output_path: None,
            status: ProcessingStatus::Error,
            outcome_kind: None,
            failure_kind: Some(failure_kind),
            error: Some(message),
            detail: None,
            before_tags: None,
            after_tags: None,
            removed_fields: 0,
            was_forced_copy: false,
            category: None,
            size_bytes,
            duration_ms: 0,
        }
    }

    pub fn is_terminal(&self) -> bool
    {
        matches!(self.status, ProcessingStatus::Complete | ProcessingStatus::NoMetadataFound | ProcessingStatus::Error)
    }

    pub fn is_cleaned(&self) -> bool
    {
        self.outcome_kind == Some(OutcomeKind::Cleaned)
    }
}
