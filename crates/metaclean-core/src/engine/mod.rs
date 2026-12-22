pub mod bmp;
pub mod gif;
pub mod isobmff;
pub mod jpeg;
pub mod pdf;
pub mod png;
pub mod svg;
pub mod tiff;
pub mod webp;
pub mod xmp;

use crate::file_types::{extension_of_path, is_media_file, is_native_raster_file, is_pdf_file, is_raw_file};
use crate::outcome::{CleanOutcome, CleanRequest, FailureKind, MetadataSnapshot, OutcomeKind, ProcessingStatus};
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineError
{
    Unsupported(String),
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
            EngineError::Unsupported(message) => write!(f, "unsupported: {}", message),
            EngineError::Io(message) => write!(f, "io error: {}", message),
            EngineError::InvalidFormat(message) => write!(f, "invalid format: {}", message),
            EngineError::Refused(message) => write!(f, "refused: {}", message),
            EngineError::Write(message) => write!(f, "write error: {}", message),
            EngineError::Verification(message) => write!(f, "verification error: {}", message),
        }
    }
}

impl std::error::Error for EngineError {}

#[derive(Debug, Clone, Copy, Default)]
pub struct SanitizeOptions
{
    pub preserve_orientation: bool,
    pub preserve_color_profile: bool,
    pub preserve_resolution: bool,
}

pub fn removed_field_count(before: &MetadataSnapshot, after: &MetadataSnapshot) -> usize
{
    before.tags.keys().filter(|key| !after.tags.contains_key(*key)).count()
}

pub fn exif_field_value(parsed: &exif::Exif, field: &exif::Field) -> String
{
    if field.tag == exif::Tag::Orientation
        && let Some(value) = field.value.get_uint(0)
    {
        return value.to_string();
    }
    field.display_value().with_unit(parsed).to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SupportedEngine
{
    Jpeg,
    Png,
    Webp,
    Gif,
    Bmp,
    Svg,
    Tiff,
    Isobmff,
    Pdf,
    Unsupported,
}

pub fn engine_for_path(path: &Path) -> SupportedEngine
{
    let Some(name) = path.file_name().map(|value| value.to_string_lossy().to_string()) else
    {
        return SupportedEngine::Unsupported;
    };
    let extension = extension_of_path(Path::new(&name)).unwrap_or_default();
    match extension.as_str()
    {
        ".jpg" | ".jpeg" => SupportedEngine::Jpeg,
        ".png" => SupportedEngine::Png,
        ".webp" => SupportedEngine::Webp,
        ".gif" => SupportedEngine::Gif,
        ".bmp" => SupportedEngine::Bmp,
        ".svg" => SupportedEngine::Svg,
        ".tif" | ".tiff" => SupportedEngine::Tiff,
        ".heic" | ".heif" | ".avif" | ".mp4" | ".mov" | ".m4a" | ".m4v" | ".3gp" => SupportedEngine::Isobmff,
        ".pdf" => SupportedEngine::Pdf,
        _ => SupportedEngine::Unsupported,
    }
}

pub fn inspect_bytes(engine: SupportedEngine, data: &[u8]) -> Result<MetadataSnapshot, EngineError>
{
    match engine
    {
        SupportedEngine::Jpeg => jpeg::inspect_bytes(data),
        SupportedEngine::Png => png::inspect_bytes(data),
        SupportedEngine::Webp => webp::inspect_bytes(data),
        SupportedEngine::Gif => gif::inspect_bytes(data),
        SupportedEngine::Bmp => bmp::inspect_bytes(data),
        SupportedEngine::Svg => svg::inspect_bytes(data),
        SupportedEngine::Tiff => tiff::inspect_bytes(data),
        SupportedEngine::Isobmff => isobmff::inspect_bytes(data),
        SupportedEngine::Pdf => pdf::inspect_bytes(data),
        SupportedEngine::Unsupported => Ok(MetadataSnapshot::empty()),
    }
}

pub fn sanitize_bytes(engine: SupportedEngine, data: &[u8], options: SanitizeOptions) -> Result<Option<Vec<u8>>, EngineError>
{
    match engine
    {
        SupportedEngine::Jpeg => jpeg::sanitize(data, options.preserve_orientation, options.preserve_color_profile),
        SupportedEngine::Png => png::sanitize(data, options.preserve_orientation, options.preserve_color_profile, options.preserve_resolution),
        SupportedEngine::Webp => webp::sanitize(data, options.preserve_orientation, options.preserve_color_profile),
        SupportedEngine::Gif => gif::sanitize(data, options.preserve_color_profile),
        SupportedEngine::Bmp => bmp::sanitize(data),
        SupportedEngine::Svg => svg::sanitize(data),
        SupportedEngine::Tiff => tiff::sanitize(data, options.preserve_orientation, options.preserve_color_profile, options.preserve_resolution),
        SupportedEngine::Isobmff => isobmff::sanitize(data),
        SupportedEngine::Pdf => pdf::sanitize(data),
        SupportedEngine::Unsupported => Ok(None),
    }
}

pub fn inspect_file(path: &Path) -> Result<MetadataSnapshot, EngineError>
{
    let engine = engine_for_path(path);
    let data = std::fs::read(path).map_err(|error| EngineError::Io(error.to_string()))?;
    inspect_bytes(engine, &data)
}

pub fn generate_cleaned_path(file_path: &Path, exists: impl Fn(&Path) -> bool) -> PathBuf
{
    const SUFFIX: &str = "_cleaned";
    let parent = file_path.parent();
    let file_name = file_path.file_name().map(|value| value.to_string_lossy().to_string()).unwrap_or_default();
    let (base, extension) = match file_name.rfind('.')
    {
        Some(index) if index > 0 => (&file_name[..index], &file_name[index..]),
        _ => (file_name.as_str(), ""),
    };
    let mut candidate_name = format!("{}{}{}", base, SUFFIX, extension);
    let mut candidate = match parent
    {
        Some(directory) => directory.join(&candidate_name),
        None => PathBuf::from(&candidate_name),
    };
    let mut counter = 2usize;
    while exists(&candidate)
    {
        candidate_name = format!("{}{}_{}{}", base, SUFFIX, counter, extension);
        candidate = match parent
        {
            Some(directory) => directory.join(&candidate_name),
            None => PathBuf::from(&candidate_name),
        };
        counter += 1;
    }
    candidate
}

fn unsupported_reason(path: &Path) -> String
{
    let name = path.file_name().map(|value| value.to_string_lossy().to_string()).unwrap_or_default();
    if is_raw_file(&name) && extension_of_path(path).as_deref() == Some(".raf")
    {
        return "RAF cleaning is not currently safe; the original was left unchanged".to_string();
    }
    if is_raw_file(&name)
    {
        return "RAW files have no native cleaner yet; the original was left unchanged".to_string();
    }
    if is_media_file(&name)
    {
        return "This media container has no native cleaner yet; the original was left unchanged".to_string();
    }
    if is_pdf_file(&name)
    {
        return "PDF cleaning is unavailable; the original was left unchanged".to_string();
    }
    if is_native_raster_file(&name)
    {
        return "No native cleaner matched this file; the original was left unchanged".to_string();
    }
    "This format has no native cleaner yet; the original was left unchanged".to_string()
}

pub fn clean_file(request: &CleanRequest) -> CleanOutcome
{
    let started = Instant::now();
    let path = &request.path;
    let size_bytes = std::fs::metadata(path).map(|metadata| metadata.len()).unwrap_or(0);
    let mut outcome = CleanOutcome::pending(path.clone(), size_bytes);
    let engine = engine_for_path(path);
    if engine == SupportedEngine::Unsupported
    {
        let mut failed = CleanOutcome::error(path.clone(), size_bytes, FailureKind::Refused, unsupported_reason(path));
        failed.duration_ms = started.elapsed().as_millis();
        return failed;
    }
    outcome.status = ProcessingStatus::Processing;
    let data = match std::fs::read(path)
    {
        Ok(data) => data,
        Err(error) => {
            let mut failed = CleanOutcome::error(path.clone(), size_bytes, FailureKind::Read, format!("read failed: {}", error));
            failed.duration_ms = started.elapsed().as_millis();
            return failed;
        }
    };
    let before = match inspect_bytes(engine, &data)
    {
        Ok(snapshot) => snapshot,
        Err(error) => {
            let kind = match &error
            {
                EngineError::Refused(_) => FailureKind::Refused,
                _ => FailureKind::Read,
            };
            let mut failed = CleanOutcome::error(path.clone(), size_bytes, kind, error.to_string());
            failed.duration_ms = started.elapsed().as_millis();
            return failed;
        }
    };
    outcome.before_tags = Some(before.clone());
    let options = SanitizeOptions { preserve_orientation: request.preserve_orientation, preserve_color_profile: request.preserve_color_profile, preserve_resolution: request.preserve_resolution };
    let sanitized = match sanitize_bytes(engine, &data, options)
    {
        Ok(result) => result,
        Err(error) => {
            let kind = match &error
            {
                EngineError::Refused(_) => FailureKind::Refused,
                EngineError::Write(_) => FailureKind::Write,
                EngineError::Verification(_) => FailureKind::Verification,
                _ => FailureKind::Write,
            };
            let mut failed = CleanOutcome::error(path.clone(), size_bytes, kind, error.to_string());
            failed.before_tags = Some(before);
            failed.duration_ms = started.elapsed().as_millis();
            return failed;
        }
    };
    let Some(cleaned_bytes) = sanitized else
    {
        outcome.status = if before.is_empty() { ProcessingStatus::NoMetadataFound } else { ProcessingStatus::Complete };
        outcome.outcome_kind = Some(if before.is_empty() { OutcomeKind::AlreadyClean } else { OutcomeKind::Unchanged });
        outcome.after_tags = Some(before.clone());
        outcome.removed_fields = 0;
        outcome.duration_ms = started.elapsed().as_millis();
        return outcome;
    };
    let destination = if request.save_as_copy { generate_cleaned_path(path, |candidate| candidate.exists()) } else { path.clone() };
    let write_result = if request.save_as_copy { write_file_atomic(&destination, &cleaned_bytes) } else { overwrite_file_atomic(path, &cleaned_bytes) };
    if let Err(error) = write_result
    {
        let mut failed = CleanOutcome::error(path.clone(), size_bytes, FailureKind::Write, error.to_string());
        failed.before_tags = Some(before);
        failed.duration_ms = started.elapsed().as_millis();
        return failed;
    }
    let after_bytes = std::fs::read(&destination).unwrap_or_default();
    let after = match inspect_bytes(engine, &after_bytes)
    {
        Ok(snapshot) => snapshot,
        Err(error) => {
            if request.save_as_copy
            {
                let _ = std::fs::remove_file(&destination);
            }
            let mut failed = CleanOutcome::error(path.clone(), size_bytes, FailureKind::Verification, error.to_string());
            failed.before_tags = Some(before);
            failed.duration_ms = started.elapsed().as_millis();
            return failed;
        }
    };
    let removed_fields = removed_field_count(&before, &after);
    if request.preserve_timestamps
        && let Ok(metadata) = std::fs::metadata(path)
        && let Ok(modified) = metadata.modified()
    {
        let _ = set_modified_time(&destination, modified);
    }
    outcome.status = ProcessingStatus::Complete;
    outcome.outcome_kind = Some(if removed_fields > 0 { OutcomeKind::Cleaned } else { OutcomeKind::Unchanged });
    outcome.removed_fields = removed_fields;
    outcome.before_tags = Some(before);
    outcome.after_tags = Some(after);
    outcome.output_path = Some(destination);
    outcome.was_forced_copy = !request.save_as_copy;
    outcome.duration_ms = started.elapsed().as_millis();
    outcome
}

fn write_file_atomic(destination: &Path, bytes: &[u8]) -> Result<(), EngineError>
{
    let temp_path = temporary_path(destination);
    std::fs::write(&temp_path, bytes).map_err(|error| EngineError::Write(format!("write failed: {}", error)))?;
    std::fs::rename(&temp_path, destination).map_err(|error| {
        let _ = std::fs::remove_file(&temp_path);
        EngineError::Write(format!("rename failed: {}", error))
    })
}

fn overwrite_file_atomic(destination: &Path, bytes: &[u8]) -> Result<(), EngineError>
{
    write_file_atomic(destination, bytes)
}

fn temporary_path(destination: &Path) -> PathBuf
{
    let file_name = destination.file_name().map(|value| value.to_string_lossy().to_string()).unwrap_or_else(|| "output".to_string());
    let temp_name = format!(".{}.metaclean.tmp", file_name);
    match destination.parent()
    {
        Some(directory) => directory.join(temp_name),
        None => PathBuf::from(temp_name),
    }
}

fn set_modified_time(path: &Path, modified: SystemTime) -> std::io::Result<()>
{
    let file = std::fs::OpenOptions::new().write(true).open(path)?;
    file.set_modified(modified)
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn cleaned_path_adds_suffix_and_counter()
    {
        let base = Path::new("/tmp/photo.jpg");
        let generated = generate_cleaned_path(base, |candidate| candidate == Path::new("/tmp/photo_cleaned.jpg"));
        assert_eq!(generated, PathBuf::from("/tmp/photo_cleaned_2.jpg"));
    }

    #[test]
    fn cleaned_path_handles_missing_extension()
    {
        let base = Path::new("/tmp/readme");
        let generated = generate_cleaned_path(base, |_| false);
        assert_eq!(generated, PathBuf::from("/tmp/readme_cleaned"));
    }

    #[test]
    fn cleaned_path_handles_relative_path()
    {
        let base = Path::new("photo.png");
        let generated = generate_cleaned_path(base, |_| false);
        assert_eq!(generated, PathBuf::from("photo_cleaned.png"));
    }

    #[test]
    fn engine_dispatch_matches_extensions()
    {
        assert_eq!(engine_for_path(Path::new("a.JPG")), SupportedEngine::Jpeg);
        assert_eq!(engine_for_path(Path::new("a.png")), SupportedEngine::Png);
        assert_eq!(engine_for_path(Path::new("a.webp")), SupportedEngine::Webp);
        assert_eq!(engine_for_path(Path::new("a.gif")), SupportedEngine::Gif);
        assert_eq!(engine_for_path(Path::new("a.bmp")), SupportedEngine::Bmp);
        assert_eq!(engine_for_path(Path::new("a.BMP")), SupportedEngine::Bmp);
        assert_eq!(engine_for_path(Path::new("a.svg")), SupportedEngine::Svg);
        assert_eq!(engine_for_path(Path::new("a.tif")), SupportedEngine::Tiff);
        assert_eq!(engine_for_path(Path::new("a.tiff")), SupportedEngine::Tiff);
        assert_eq!(engine_for_path(Path::new("a.cr2")), SupportedEngine::Unsupported);
        assert_eq!(engine_for_path(Path::new("a.heic")), SupportedEngine::Isobmff);
        assert_eq!(engine_for_path(Path::new("a.avif")), SupportedEngine::Isobmff);
        assert_eq!(engine_for_path(Path::new("a.mp4")), SupportedEngine::Isobmff);
        assert_eq!(engine_for_path(Path::new("a.mov")), SupportedEngine::Isobmff);
        assert_eq!(engine_for_path(Path::new("a.pdf")), SupportedEngine::Pdf);
        assert_eq!(engine_for_path(Path::new("a.txt")), SupportedEngine::Unsupported);
    }

    #[test]
    fn removed_field_count_counts_only_missing_keys()
    {
        use std::collections::BTreeMap;
        let mut before = BTreeMap::new();
        before.insert("EXIF:Make".to_string(), "Canon".to_string());
        before.insert("EXIF:Orientation".to_string(), "1".to_string());
        let mut after = BTreeMap::new();
        after.insert("EXIF:Orientation".to_string(), "1".to_string());
        assert_eq!(removed_field_count(&MetadataSnapshot { tags: before }, &MetadataSnapshot { tags: after }), 1);
    }
}
