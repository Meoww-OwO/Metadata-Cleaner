use metaclean_core::file_types::{classify_extension, FileCategory};
use metaclean_core::outcome::{FailureKind, MetadataSnapshot, OutcomeKind, ProcessingStatus};
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct FileRow
{
    pub id: usize,
    pub path: PathBuf,
    pub name: String,
    pub extension: String,
    pub category: Option<FileCategory>,
    pub size_bytes: u64,
    pub status: ProcessingStatus,
    pub outcome_kind: Option<OutcomeKind>,
    pub failure_kind: Option<FailureKind>,
    pub error: Option<String>,
    pub detail: Option<String>,
    pub before: Option<MetadataSnapshot>,
    pub after: Option<MetadataSnapshot>,
    pub removed_fields: usize,
    pub output_path: Option<PathBuf>,
    pub was_forced_copy: bool,
}

impl FileRow
{
    pub fn new(id: usize, path: PathBuf, size_bytes: u64) -> Self
    {
        let name = path.file_name().map(|value| value.to_string_lossy().to_string()).unwrap_or_else(|| path.to_string_lossy().to_string());
        let extension = metaclean_core::file_types::extension_of(&name).unwrap_or_default();
        let category = classify_extension(&name);
        Self {
            id,
            path,
            name,
            extension,
            category,
            size_bytes,
            status: ProcessingStatus::Pending,
            outcome_kind: None,
            failure_kind: None,
            error: None,
            detail: None,
            before: None,
            after: None,
            removed_fields: 0,
            output_path: None,
            was_forced_copy: false,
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

    pub fn is_expandable(&self) -> bool
    {
        self.is_terminal()
    }

    pub fn type_label(&self) -> String
    {
        self.extension.trim_start_matches('.').to_uppercase()
    }

    pub fn before_count(&self) -> Option<usize>
    {
        self.before.as_ref().map(|snapshot| snapshot.len())
    }

    pub fn after_count(&self) -> Option<usize>
    {
        self.after.as_ref().map(|snapshot| snapshot.len())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKey
{
    Name,
    Type,
    Size,
    Before,
    After,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SortState
{
    pub key: SortKey,
    pub ascending: bool,
}

impl SortState
{
    pub fn toggled(current: Option<SortState>, key: SortKey) -> SortState
    {
        match current
        {
            Some(state) if state.key == key => SortState { key, ascending: !state.ascending },
            _ => SortState { key, ascending: true },
        }
    }
}

pub fn sort_rows(rows: &mut [FileRow], sort: Option<SortState>)
{
    let Some(sort) = sort else
    {
        return;
    };
    rows.sort_by(|left, right| {
        let terminal = terminal_rank(left).cmp(&terminal_rank(right));
        if terminal != std::cmp::Ordering::Equal
        {
            return terminal;
        }
        let ordering = compare_value(left, right, sort.key);
        if sort.ascending { ordering } else { ordering.reverse() }
    });
}

fn terminal_rank(row: &FileRow) -> u8
{
    match row.status
    {
        ProcessingStatus::Complete | ProcessingStatus::NoMetadataFound => 0,
        ProcessingStatus::Pending | ProcessingStatus::Reading | ProcessingStatus::Processing => 1,
        ProcessingStatus::Error => 2,
    }
}

fn compare_value(left: &FileRow, right: &FileRow, key: SortKey) -> std::cmp::Ordering
{
    match key
    {
        SortKey::Name => natural_compare(&left.name, &right.name),
        SortKey::Type => natural_compare(&left.extension.to_lowercase(), &right.extension.to_lowercase()),
        SortKey::Size => left.size_bytes.cmp(&right.size_bytes),
        SortKey::Before => left.before_count().unwrap_or(usize::MAX).cmp(&right.before_count().unwrap_or(usize::MAX)),
        SortKey::After => left.after_count().unwrap_or(usize::MAX).cmp(&right.after_count().unwrap_or(usize::MAX)),
    }
}

fn natural_compare(left: &str, right: &str) -> std::cmp::Ordering
{
    let a: Vec<char> = left.to_lowercase().chars().collect();
    let b: Vec<char> = right.to_lowercase().chars().collect();
    let mut i = 0usize;
    let mut j = 0usize;
    while i < a.len() && j < b.len()
    {
        if a[i].is_ascii_digit() && b[j].is_ascii_digit()
        {
            let start_i = i;
            while i < a.len() && a[i].is_ascii_digit()
            {
                i += 1;
            }
            let start_j = j;
            while j < b.len() && b[j].is_ascii_digit()
            {
                j += 1;
            }
            let digits_a: String = a[start_i..i].iter().skip_while(|c| **c == '0').collect();
            let digits_b: String = b[start_j..j].iter().skip_while(|c| **c == '0').collect();
            if digits_a.len() != digits_b.len()
            {
                return digits_a.len().cmp(&digits_b.len());
            }
            if digits_a != digits_b
            {
                return digits_a.cmp(&digits_b);
            }
        }
        else
        {
            if a[i] != b[j]
            {
                return a[i].cmp(&b[j]);
            }
            i += 1;
            j += 1;
        }
    }
    (a.len() - i).cmp(&(b.len() - j))
}

pub fn format_file_size(bytes: u64) -> String
{
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if bytes < 1024
    {
        return format!("{} B", bytes);
    }
    let mut value = bytes as f64;
    let mut unit_index = 0usize;
    while value >= 1024.0 && unit_index < UNITS.len() - 1
    {
        value /= 1024.0;
        unit_index += 1;
    }
    if value >= 100.0
    {
        format!("{:.0} {}", value, UNITS[unit_index])
    }
    else if value >= 10.0
    {
        format!("{:.1} {}", value, UNITS[unit_index])
    }
    else
    {
        format!("{:.2} {}", value, UNITS[unit_index])
    }
}

pub fn format_elapsed(seconds: u64) -> String
{
    if seconds < 60
    {
        return format!("{}s", seconds);
    }
    let minutes = seconds / 60;
    let remainder = seconds % 60;
    format!("{}m {:02}s", minutes, remainder)
}

pub fn sanitize_display_name(name: &str) -> String
{
    let mut result = String::with_capacity(name.len());
    for c in name.chars()
    {
        let code = c as u32;
        if c.is_control() || (0x202A..=0x202E).contains(&code) || (0x2066..=0x2069).contains(&code) || code == 0x200E || code == 0x200F
        {
            continue;
        }
        result.push(c);
    }
    result
}

#[cfg(test)]
mod tests
{
    use super::*;
    use std::collections::BTreeMap;

    fn row(id: usize, name: &str, size: u64) -> FileRow
    {
        FileRow::new(id, PathBuf::from(format!("/tmp/{}", name)), size)
    }

    #[test]
    fn extension_and_category_filled_from_name()
    {
        let entry = row(1, "photo.JPG", 100);
        assert_eq!(entry.extension, ".jpg");
        assert_eq!(entry.category, Some(FileCategory::Image));
        assert_eq!(entry.type_label(), "JPG");
    }

    #[test]
    fn file_size_formats_across_units()
    {
        assert_eq!(format_file_size(0), "0 B");
        assert_eq!(format_file_size(1023), "1023 B");
        assert_eq!(format_file_size(1024), "1.00 KB");
        assert_eq!(format_file_size(1536), "1.50 KB");
        assert_eq!(format_file_size(10 * 1024 * 1024), "10.0 MB");
        assert_eq!(format_file_size(300 * 1024 * 1024), "300 MB");
        assert_eq!(format_file_size(1024u64.pow(4)), "1.00 TB");
    }

    #[test]
    fn elapsed_formats_minutes()
    {
        assert_eq!(format_elapsed(0), "0s");
        assert_eq!(format_elapsed(59), "59s");
        assert_eq!(format_elapsed(60), "1m 00s");
        assert_eq!(format_elapsed(125), "2m 05s");
    }

    #[test]
    fn display_name_strips_bidi_and_control_chars()
    {
        let cleaned = sanitize_display_name("safe\u{202E}name\u{0000}.jpg");
        assert_eq!(cleaned, "safename.jpg");
    }

    #[test]
    fn sort_toggle_switches_direction_per_key()
    {
        let first = SortState::toggled(None, SortKey::Name);
        assert!(first.ascending);
        let second = SortState::toggled(Some(first), SortKey::Name);
        assert!(!second.ascending);
        let third = SortState::toggled(Some(second), SortKey::Size);
        assert!(third.ascending);
    }

    #[test]
    fn sort_keeps_terminal_rows_before_errors()
    {
        let mut rows = vec![row(1, "a.jpg", 1), row(2, "b.jpg", 2), row(3, "c.jpg", 3)];
        rows[0].status = ProcessingStatus::Error;
        rows[1].status = ProcessingStatus::Complete;
        rows[2].status = ProcessingStatus::Processing;
        sort_rows(&mut rows, Some(SortState { key: SortKey::Name, ascending: true }));
        assert_eq!(rows[0].id, 2);
        assert_eq!(rows[1].id, 3);
        assert_eq!(rows[2].id, 1);
    }

    #[test]
    fn sort_by_size_descending()
    {
        let mut rows = vec![row(1, "a.jpg", 1), row(2, "b.jpg", 300), row(3, "c.jpg", 20)];
        rows[0].status = ProcessingStatus::Complete;
        rows[1].status = ProcessingStatus::Complete;
        rows[2].status = ProcessingStatus::Complete;
        sort_rows(&mut rows, Some(SortState { key: SortKey::Size, ascending: false }));
        assert_eq!(rows.iter().map(|r| r.id).collect::<Vec<_>>(), vec![2, 3, 1]);
    }

    #[test]
    fn before_after_counts_reflect_snapshots()
    {
        let mut entry = row(1, "a.jpg", 1);
        let mut before = BTreeMap::new();
        before.insert("EXIF:Make".to_string(), "Canon".to_string());
        let before_snapshot = MetadataSnapshot { tags: before };
        let after_snapshot = MetadataSnapshot::empty();
        entry.before = Some(before_snapshot);
        entry.after = Some(after_snapshot);
        assert_eq!(entry.before_count(), Some(1));
        assert_eq!(entry.after_count(), Some(0));
    }

    #[test]
    fn natural_compare_orders_numbered_names()
    {
        let mut rows = vec![row(1, "img10.jpg", 1), row(2, "img2.jpg", 1), row(3, "img1.jpg", 1)];
        for entry in &mut rows
        {
            entry.status = ProcessingStatus::Complete;
        }
        sort_rows(&mut rows, Some(SortState { key: SortKey::Name, ascending: true }));
        assert_eq!(rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), vec!["img1.jpg", "img2.jpg", "img10.jpg"]);
    }
}
