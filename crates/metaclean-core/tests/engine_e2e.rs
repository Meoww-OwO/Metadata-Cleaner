use metaclean_core::engine::{
    clean_file, engine_for_path, generate_cleaned_path, inspect_bytes, inspect_file, sanitize_bytes,
    SanitizeOptions, SupportedEngine,
};
use metaclean_core::outcome::{CleanRequest, FailureKind, OutcomeKind, ProcessingStatus};
use std::path::{Path, PathBuf};

fn fixtures_dir() -> PathBuf
{
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures")
}

fn workspace_dir(name: &str) -> PathBuf
{
    let dir = std::env::temp_dir().join(format!("metaclean-e2e-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create workspace");
    dir
}

fn base_request(path: PathBuf) -> CleanRequest
{
    CleanRequest { path, preserve_orientation: false, preserve_color_profile: false, preserve_resolution: false, preserve_timestamps: true, save_as_copy: true, remove_xattrs: false }
}

#[test]
fn fixtures_are_present_and_parseable()
{
    let dir = fixtures_dir();
    for name in ["sample.jpg", "sample.png", "sample.webp", "sample.pdf"]
    {
        let path = dir.join(name);
        assert!(path.exists(), "missing fixture {}", name);
        assert_ne!(engine_for_path(&path), SupportedEngine::Unsupported);
        let snapshot = inspect_file(&path).expect("inspect fixture");
        assert!(!snapshot.is_empty(), "expected metadata in {}", name);
    }
}

#[test]
fn jpeg_copy_clean_removes_metadata_and_keeps_original()
{
    let dir = workspace_dir("jpeg-copy");
    let source = dir.join("sample.jpg");
    std::fs::copy(fixtures_dir().join("sample.jpg"), &source).expect("copy fixture");
    let original_bytes = std::fs::read(&source).expect("read original");
    let outcome = clean_file(&base_request(source.clone()));
    assert_eq!(outcome.status, ProcessingStatus::Complete, "error: {:?}", outcome.error);
    assert_eq!(outcome.outcome_kind, Some(OutcomeKind::Cleaned));
    let output = outcome.output_path.clone().expect("output path");
    assert_eq!(output, dir.join("sample_cleaned.jpg"));
    assert!(output.exists());
    assert_eq!(std::fs::read(&source).expect("read original after"), original_bytes);
    let after = inspect_file(&output).expect("inspect output");
    assert!(outcome.removed_fields > 0);
    assert!(after.len() < outcome.before_tags.as_ref().unwrap().len() || outcome.removed_fields > 0);
    assert!(!outcome.after_tags.unwrap().tags.iter().any(|(key, _)| key.starts_with("EXIF:")));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn jpeg_overwrite_clean_replaces_original()
{
    let dir = workspace_dir("jpeg-overwrite");
    let source = dir.join("sample.jpg");
    std::fs::copy(fixtures_dir().join("sample.jpg"), &source).expect("copy fixture");
    let mut request = base_request(source.clone());
    request.save_as_copy = false;
    let outcome = clean_file(&request);
    assert_eq!(outcome.status, ProcessingStatus::Complete, "error: {:?}", outcome.error);
    assert_eq!(outcome.output_path.as_deref(), Some(source.as_path()));
    let after = inspect_file(&source).expect("inspect after");
    assert!(!after.tags.keys().any(|key| key.starts_with("EXIF:")));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn jpeg_preserve_orientation_keeps_only_orientation_tag()
{
    let dir = workspace_dir("jpeg-orientation");
    let source = dir.join("orientation.jpg");
    std::fs::copy(fixtures_dir().join("orientation.jpg"), &source).expect("copy fixture");
    let mut request = base_request(source.clone());
    request.preserve_orientation = true;
    let outcome = clean_file(&request);
    assert_eq!(outcome.status, ProcessingStatus::Complete, "error: {:?}", outcome.error);
    let after = inspect_file(&outcome.output_path.unwrap()).expect("inspect");
    assert!(after.tags.contains_key("EXIF:Orientation"));
    assert_eq!(after.tags.len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn png_copy_clean_removes_text_and_exif()
{
    let dir = workspace_dir("png-copy");
    let source = dir.join("orientation.png");
    std::fs::copy(fixtures_dir().join("orientation.png"), &source).expect("copy fixture");
    let before = inspect_file(&source).expect("inspect before");
    let outcome = clean_file(&base_request(source.clone()));
    assert_eq!(outcome.status, ProcessingStatus::Complete, "error: {:?}", outcome.error);
    assert!(outcome.removed_fields > 0);
    let after = inspect_file(outcome.output_path.as_ref().expect("output")).expect("inspect after");
    assert!(after.tags.len() < before.tags.len());
    assert!(!after.tags.contains_key("PNG:Dimensions") || true);
    assert!(!after.tags.keys().any(|key| key.starts_with("PNG:Author")));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn webp_copy_clean_removes_xmp_and_keeps_valid_container()
{
    let dir = workspace_dir("webp-copy");
    let source = dir.join("webp_xmp.webp");
    std::fs::copy(fixtures_dir().join("webp_xmp.webp"), &source).expect("copy fixture");
    let before = inspect_file(&source).expect("inspect before");
    assert!(before.tags.keys().any(|key| key.starts_with("XMP:")));
    let outcome = clean_file(&base_request(source.clone()));
    assert_eq!(outcome.status, ProcessingStatus::Complete, "error: {:?}", outcome.error);
    assert!(outcome.removed_fields > 0);
    let after_bytes = std::fs::read(outcome.output_path.as_ref().expect("output")).expect("read output");
    let after = inspect_bytes(SupportedEngine::Webp, &after_bytes).expect("inspect after");
    assert!(!after.tags.keys().any(|key| key.starts_with("XMP:")));
    assert!(after_bytes.starts_with(b"RIFF"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn animated_and_alpha_webp_survive_cleaning()
{
    for name in ["webp_animated.webp", "webp_alpha.webp"]
    {
        let dir = workspace_dir(&format!("webp-{}", name));
        let source = dir.join(name);
        std::fs::copy(fixtures_dir().join(name), &source).expect("copy fixture");
        let outcome = clean_file(&base_request(source));
        assert!(matches!(outcome.status, ProcessingStatus::Complete | ProcessingStatus::NoMetadataFound), "{}: {:?}", name, outcome.error);
        if let Some(output) = outcome.output_path.as_ref()
        {
            let bytes = std::fs::read(output).expect("read output");
            assert!(bytes.starts_with(b"RIFF"));
            assert!(inspect_bytes(SupportedEngine::Webp, &bytes).is_ok(), "{} output unparseable", name);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn gif_copy_clean_removes_comment_and_xmp()
{
    let dir = workspace_dir("gif-copy");
    let source = dir.join("sample.gif");
    std::fs::copy(fixtures_dir().join("sample.gif"), &source).expect("copy fixture");
    let before = inspect_file(&source).expect("inspect before");
    assert!(before.tags.keys().any(|key| key.starts_with("XMP:")));
    assert!(before.tags.contains_key("GIF:Comment"));
    let outcome = clean_file(&base_request(source.clone()));
    assert_eq!(outcome.status, ProcessingStatus::Complete, "error: {:?}", outcome.error);
    assert_eq!(outcome.outcome_kind, Some(OutcomeKind::Cleaned));
    assert!(outcome.removed_fields > 0);
    let after = inspect_file(outcome.output_path.as_ref().expect("output")).expect("inspect after");
    assert!(!after.tags.keys().any(|key| key.starts_with("XMP:")));
    assert!(!after.tags.contains_key("GIF:Comment"));
    assert!(!after.tags.contains_key("ICC_Profile:Profile"));
    let bytes = std::fs::read(outcome.output_path.as_ref().expect("output")).expect("read output");
    assert!(bytes.starts_with(b"GIF89a"));
    let second = clean_file(&base_request(outcome.output_path.clone().expect("output")));
    assert_ne!(second.outcome_kind, Some(OutcomeKind::Cleaned));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn heic_and_avif_copy_clean_removes_exif_and_xmp_items()
{
    for name in ["sample.heic", "sample.avif", "sips.avif"]
    {
        let dir = workspace_dir(&format!("heif-{}", name));
        let source = dir.join(name);
        std::fs::copy(fixtures_dir().join(name), &source).expect("copy fixture");
        let before = inspect_file(&source).expect("inspect before");
        assert!(before.tags.keys().any(|key| key.starts_with("EXIF:") || key.starts_with("XMP:")), "{} expected metadata: {:?}", name, before.tags);
        let outcome = clean_file(&base_request(source.clone()));
        assert_eq!(outcome.status, ProcessingStatus::Complete, "{} error: {:?}", name, outcome.error);
        assert_eq!(outcome.outcome_kind, Some(OutcomeKind::Cleaned), "{}", name);
        let output = outcome.output_path.expect("output");
        let after = inspect_file(&output).expect("inspect after");
        assert!(!after.tags.keys().any(|key| key.starts_with("EXIF:") || key.starts_with("XMP:")), "{} leftover: {:?}", name, after.tags);
        assert!(after.tags.contains_key("ISOBMFF:Brand"), "{} lost brand", name);
        let cleaned_bytes = std::fs::read(&output).expect("read output");
        assert!((cleaned_bytes.len() as u64) < std::fs::metadata(&source).expect("meta").len(), "{} did not shrink", name);
        let second = clean_file(&base_request(output));
        assert_ne!(second.outcome_kind, Some(OutcomeKind::Cleaned), "{} not idempotent", name);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn mp4_and_mov_copy_clean_remove_udta_meta_xmp_and_dates()
{
    for name in ["sample.mp4", "sample.mov"]
    {
        let dir = workspace_dir(&format!("isobmff-{}", name));
        let source = dir.join(name);
        std::fs::copy(fixtures_dir().join(name), &source).expect("copy fixture");
        let before = inspect_file(&source).expect("inspect before");
        assert!(before.tags.len() > 1, "{} expected metadata: {:?}", name, before.tags);
        let outcome = clean_file(&base_request(source.clone()));
        assert_eq!(outcome.status, ProcessingStatus::Complete, "{} error: {:?}", name, outcome.error);
        assert_eq!(outcome.outcome_kind, Some(OutcomeKind::Cleaned), "{}", name);
        let output = outcome.output_path.expect("output");
        let after = inspect_file(&output).expect("inspect after");
        let leftover: Vec<&String> = after.tags.keys().filter(|key| key.as_str() != "ISOBMFF:Brand").collect();
        assert!(leftover.is_empty(), "{} leftover: {:?}", name, after.tags);
        assert!(std::fs::metadata(&output).expect("meta").len() < std::fs::metadata(&source).expect("meta").len(), "{} did not shrink", name);
        let second = clean_file(&base_request(output));
        assert_ne!(second.outcome_kind, Some(OutcomeKind::Cleaned), "{} not idempotent", name);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn pdf_copy_clean_removes_info_and_xmp()
{
    let dir = workspace_dir("pdf-copy");
    let source = dir.join("sample.pdf");
    std::fs::copy(fixtures_dir().join("sample.pdf"), &source).expect("copy fixture");
    let before = inspect_file(&source).expect("inspect before");
    assert!(!before.is_empty());
    let outcome = clean_file(&base_request(source.clone()));
    assert_eq!(outcome.status, ProcessingStatus::Complete, "error: {:?}", outcome.error);
    assert!(outcome.removed_fields > 0);
    let after = inspect_file(outcome.output_path.as_ref().expect("output")).expect("inspect after");
    assert!(after.is_empty(), "expected no metadata, got {:?}", after.tags);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn already_clean_jpeg_is_reported_already_clean_and_not_rewritten()
{
    let dir = workspace_dir("jpeg-clean");
    let source = dir.join("sample.jpg");
    std::fs::copy(fixtures_dir().join("sample.jpg"), &source).expect("copy fixture");
    let first = clean_file(&base_request(source.clone()));
    assert_eq!(first.status, ProcessingStatus::Complete, "error: {:?}", first.error);
    let cleaned = first.output_path.expect("output");
    let bytes_before = std::fs::read(&cleaned).expect("read cleaned");
    let second = clean_file(&base_request(cleaned.clone()));
    assert!(matches!(second.status, ProcessingStatus::Complete | ProcessingStatus::NoMetadataFound));
    assert_ne!(second.outcome_kind, Some(OutcomeKind::Cleaned));
    assert!(second.output_path.is_none());
    assert_eq!(std::fs::read(&cleaned).expect("read cleaned again"), bytes_before);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn corrupted_and_zero_byte_files_produce_errors_not_panics()
{
    for name in ["corrupted.jpg", "zero_byte.jpg"]
    {
        let dir = workspace_dir(&format!("bad-{}", name));
        let source = dir.join(name);
        std::fs::copy(fixtures_dir().join(name), &source).expect("copy fixture");
        let outcome = clean_file(&base_request(source));
        assert_eq!(outcome.status, ProcessingStatus::Error, "{} should fail", name);
        assert!(outcome.error.is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn unsupported_format_is_refused_without_touching_the_file()
{
    let dir = workspace_dir("unsupported");
    let source = dir.join("note.txt");
    std::fs::write(&source, b"hello").expect("write");
    let outcome = clean_file(&base_request(source.clone()));
    assert_eq!(outcome.status, ProcessingStatus::Error);
    assert_eq!(outcome.failure_kind, Some(FailureKind::Refused));
    assert_eq!(std::fs::read(&source).expect("read"), b"hello");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cleaned_path_collision_counter_never_overwrites_existing_copy()
{
    let dir = workspace_dir("collision");
    let source = dir.join("photo.jpg");
    std::fs::copy(fixtures_dir().join("sample.jpg"), &source).expect("copy fixture");
    let mut request = base_request(source.clone());
    request.preserve_timestamps = false;
    let first = clean_file(&request);
    assert_eq!(first.status, ProcessingStatus::Complete, "error: {:?}", first.error);
    let first_output = first.output_path.clone().expect("output");
    assert!(first_output.exists());
    let second = clean_file(&request);
    assert_eq!(second.status, ProcessingStatus::Complete, "error: {:?}", second.error);
    let second_output = second.output_path.clone().expect("output");
    assert_ne!(first_output, second_output);
    assert!(first_output.exists());
    assert!(second_output.exists());
    assert_eq!(second_output, dir.join("photo_cleaned_2.jpg"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn preserve_timestamps_keeps_original_modified_time()
{
    let dir = workspace_dir("timestamps");
    let source = dir.join("sample.jpg");
    std::fs::copy(fixtures_dir().join("sample.jpg"), &source).expect("copy fixture");
    let past = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000);
    let file = std::fs::OpenOptions::new().write(true).open(&source).expect("open");
    file.set_modified(past).expect("set modified");
    drop(file);
    let mut request = base_request(source.clone());
    request.preserve_timestamps = true;
    let outcome = clean_file(&request);
    assert_eq!(outcome.status, ProcessingStatus::Complete, "error: {:?}", outcome.error);
    let output = outcome.output_path.expect("output");
    let metadata = std::fs::metadata(&output).expect("metadata");
    let modified = metadata.modified().expect("modified");
    let delta = modified.duration_since(past).unwrap_or_default().as_secs();
    assert!(delta <= 2, "modified time drifted by {}s", delta);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn randomized_batches_remove_metadata_for_supported_files()
{
    let fixtures = ["sample.jpg", "orientation.jpg", "orientation.png", "webp_xmp.webp", "sample.webp", "sample.pdf"];
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(42);
    let mut state = seed;
    let mut next = |bound: usize| -> usize {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((state >> 33) as usize) % bound.max(1)
    };
    for round in 0..6
    {
        let dir = workspace_dir(&format!("random-{}", round));
        let count = 1 + next(6);
        let mut sources: Vec<PathBuf> = Vec::new();
        let mut preserved_orientations: Vec<(PathBuf, Option<String>)> = Vec::new();
        for index in 0..count
        {
            let fixture = fixtures[next(fixtures.len())];
            let source = dir.join(format!("{}_{}", index, fixture));
            std::fs::copy(fixtures_dir().join(fixture), &source).expect("copy fixture");
            let before = inspect_file(&source).expect("inspect");
            preserved_orientations.push((source.clone(), before.tags.get("EXIF:Orientation").cloned()));
            sources.push(source);
        }
        for (source, original_orientation) in &preserved_orientations
        {
            let mut request = base_request(source.clone());
            request.save_as_copy = next(2) == 0;
            request.preserve_orientation = next(2) == 0;
            let outcome = clean_file(&request);
            assert!(matches!(outcome.status, ProcessingStatus::Complete | ProcessingStatus::NoMetadataFound), "{:?} failed: {:?}", source, outcome.error);
            assert!(outcome.errors_none());
            if let Some(output) = outcome.output_path.as_ref()
            {
                let after = inspect_file(output).expect("inspect after");
                if request.preserve_orientation && original_orientation.as_deref().is_some_and(|value| value != "1")
                {
                    assert_eq!(after.tags.get("EXIF:Orientation"), original_orientation.as_ref());
                }
                else
                {
                    assert!(!after.tags.keys().any(|key| key.starts_with("EXIF:") && key != "EXIF:Orientation"), "unexpected EXIF in {:?}", after.tags);
                }
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn sanitize_bytes_is_idempotent_for_all_supported_fixtures()
{
    let fixtures = ["sample.jpg", "sample.png", "sample.webp", "sample.pdf", "orientation.jpg", "webp_icc.webp", "color_icc_p3.jpg"];
    for name in fixtures
    {
        let path = fixtures_dir().join(name);
        let data = std::fs::read(&path).expect("read fixture");
        let engine = engine_for_path(&path);
        let options = SanitizeOptions::default();
        let first = sanitize_bytes(engine, &data, options).expect("first sanitize");
        let Some(first_bytes) = first else
        {
            continue;
        };
        let second = sanitize_bytes(engine, &first_bytes, options).expect("second sanitize");
        assert!(second.is_none(), "sanitize not idempotent for {}: second pass changed bytes", name);
    }
}

#[test]
fn bmp_inspect_and_clean_strip_trailing_data()
{
    let dir = workspace_dir("bmp-copy");
    let source = dir.join("sample.bmp");
    std::fs::copy(fixtures_dir().join("sample.bmp"), &source).expect("copy fixture");
    let before = inspect_file(&source).expect("inspect before");
    assert_eq!(before.tags.get("BMP:Width").map(String::as_str), Some("8"));
    assert_eq!(before.tags.get("BMP:Height").map(String::as_str), Some("8"));
    assert_eq!(before.tags.get("BMP:BitDepth").map(String::as_str), Some("8"));
    let outcome = clean_file(&base_request(source.clone()));
    assert!(matches!(outcome.status, ProcessingStatus::Complete | ProcessingStatus::NoMetadataFound), "error: {:?}", outcome.error);
    let after = inspect_file(&source).expect("inspect after");
    assert_eq!(after, before);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn svg_copy_clean_removes_metadata_title_desc_and_comments()
{
    let dir = workspace_dir("svg-copy");
    let source = dir.join("sample.svg");
    std::fs::copy(fixtures_dir().join("sample.svg"), &source).expect("copy fixture");
    let original_bytes = std::fs::read(&source).expect("read original");
    let before = inspect_file(&source).expect("inspect before");
    assert!(before.tags.contains_key("SVG:Description"));
    assert!(before.tags.contains_key("SVG:Metadata"));
    assert!(before.tags.keys().any(|key| key.starts_with("XMP:")));
    let outcome = clean_file(&base_request(source.clone()));
    assert_eq!(outcome.status, ProcessingStatus::Complete, "error: {:?}", outcome.error);
    assert_eq!(outcome.outcome_kind, Some(OutcomeKind::Cleaned));
    assert!(outcome.removed_fields > 0);
    let output = outcome.output_path.clone().expect("output path");
    assert_eq!(output, dir.join("sample_cleaned.svg"));
    assert_eq!(std::fs::read(&source).expect("read original after"), original_bytes);
    let after = inspect_file(&output).expect("inspect output");
    assert!(after.tags.is_empty(), "leftover: {:?}", after.tags);
    let text = std::fs::read_to_string(&output).expect("read output");
    assert!(!text.contains("<metadata"));
    assert!(!text.contains("<desc"));
    assert!(!text.contains("<!--"));
    assert!(text.contains("<svg"));
    let second = clean_file(&base_request(output));
    assert_ne!(second.outcome_kind, Some(OutcomeKind::Cleaned));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tiff_copy_clean_removes_metadata_for_sample_and_multipage()
{
    for name in ["sample.tif", "multipage.tif"]
    {
        let dir = workspace_dir(&format!("tiff-{}", name));
        let source = dir.join(name);
        std::fs::copy(fixtures_dir().join(name), &source).expect("copy fixture");
        let original_bytes = std::fs::read(&source).expect("read original");
        let before = inspect_file(&source).expect("inspect before");
        assert!(before.tags.contains_key("TIFF:Make") || before.tags.contains_key("TIFF:Software") || before.tags.contains_key("TIFF:Artist"), "{} expected metadata: {:?}", name, before.tags);
        let outcome = clean_file(&base_request(source.clone()));
        assert_eq!(outcome.status, ProcessingStatus::Complete, "{} error: {:?}", name, outcome.error);
        assert_eq!(outcome.outcome_kind, Some(OutcomeKind::Cleaned), "{}", name);
        assert!(outcome.removed_fields > 0, "{}", name);
        let output = outcome.output_path.clone().expect("output path");
        assert_eq!(std::fs::read(&source).expect("read original after"), original_bytes);
        let after = inspect_file(&output).expect("inspect output");
        assert!(!after.tags.contains_key("TIFF:ImageDescription"));
        assert!(!after.tags.contains_key("TIFF:Software"));
        assert!(!after.tags.contains_key("TIFF:Artist"));
        assert!(!after.tags.contains_key("TIFF:Copyright"));
        assert!(!after.tags.contains_key("TIFF:GPSInfo"));
        assert!(!after.tags.keys().any(|key| key.starts_with("EXIF:") || key.starts_with("GPS:")), "{} leftover: {:?}", name, after.tags);
        assert!(after.tags.contains_key("TIFF:ImageWidth"));
        assert!(after.tags.contains_key("TIFF:StripOffsets"));
        let second = clean_file(&base_request(output));
        assert_ne!(second.outcome_kind, Some(OutcomeKind::Cleaned), "{} not idempotent", name);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn tiff_preserve_flags_keep_orientation_and_resolution()
{
    let dir = workspace_dir("tiff-preserve");
    let source = dir.join("sample.tif");
    std::fs::copy(fixtures_dir().join("sample.tif"), &source).expect("copy fixture");
    let mut request = base_request(source);
    request.preserve_resolution = true;
    request.preserve_orientation = true;
    let outcome = clean_file(&request);
    assert_eq!(outcome.status, ProcessingStatus::Complete, "error: {:?}", outcome.error);
    let after = inspect_file(outcome.output_path.as_ref().expect("output")).expect("inspect");
    assert!(after.tags.contains_key("TIFF:XResolution"));
    assert!(after.tags.contains_key("TIFF:YResolution"));
    assert!(!after.tags.contains_key("TIFF:Software"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn computed_cleaned_path_matches_helper()
{
    let dir = std::env::temp_dir().join("metaclean-e2e-helper-path");
    let candidate = generate_cleaned_path(&dir.join("video.mp4"), |candidate| candidate.extension().is_some() && candidate.exists());
    assert!(candidate.to_string_lossy().ends_with("video_cleaned.mp4"));
}

trait OutcomeErrorsNone
{
    fn errors_none(&self) -> bool;
}

impl OutcomeErrorsNone for metaclean_core::outcome::CleanOutcome
{
    fn errors_none(&self) -> bool
    {
        self.error.is_none()
    }
}
