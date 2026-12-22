#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FileCategory
{
    Image,
    Raw,
    Media,
    Document,
}

pub const SUPPORTED_EXTENSIONS: &[&str] = &[
    ".jpg",
    ".jpeg",
    ".png",
    ".gif",
    ".tiff",
    ".tif",
    ".webp",
    ".heic",
    ".heif",
    ".bmp",
    ".avif",
    ".svg",
    ".cr2",
    ".cr3",
    ".nef",
    ".arw",
    ".orf",
    ".rw2",
    ".raf",
    ".dng",
    ".pef",
    ".srw",
    ".mp4",
    ".mov",
    ".avi",
    ".m4a",
    ".m4v",
    ".3gp",
    ".wmv",
    ".pdf",
];

pub const RAW_EXTENSIONS: &[&str] = &[
    ".cr2", ".cr3", ".nef", ".arw", ".orf", ".rw2", ".raf", ".dng", ".pef", ".srw",
];

pub const MEDIA_EXTENSIONS: &[&str] = &[".mp4", ".mov", ".avi", ".m4a", ".m4v", ".3gp", ".wmv"];

pub const TIFF_EXTENSIONS: &[&str] = &[".tif", ".tiff"];

pub const IMAGE_EXTENSIONS: &[&str] = &[
    ".jpg", ".jpeg", ".png", ".gif", ".tiff", ".tif", ".webp", ".heic", ".heif", ".bmp", ".avif",
    ".svg",
];

pub const PDF_EXTENSIONS: &[&str] = &[".pdf"];

pub const RASTER_NATIVE_EXTENSIONS: &[&str] = &[".jpg", ".jpeg", ".png", ".webp"];

#[derive(Debug, Clone, PartialEq)]
pub struct FileEntryKind
{
    pub extension: String,
    pub category: Option<FileCategory>,
}

pub fn extension_of(filename: &str) -> Option<String>
{
    let last_dot = filename.rfind('.')?;
    Some(filename[last_dot..].to_ascii_lowercase())
}

pub fn extension_of_path(path: &std::path::Path) -> Option<String>
{
    let name = path.file_name()?.to_string_lossy();
    extension_of(&name)
}

pub fn has_extension(filename: &str, extensions: &[&str]) -> bool
{
    match extension_of(filename)
    {
        Some(ext) => extensions.iter().any(|candidate| *candidate == ext),
        None => false,
    }
}

pub fn is_supported_file(filename: &str) -> bool
{
    has_extension(filename, SUPPORTED_EXTENSIONS)
}

pub fn is_raw_file(filename: &str) -> bool
{
    has_extension(filename, RAW_EXTENSIONS)
}

pub fn is_media_file(filename: &str) -> bool
{
    has_extension(filename, MEDIA_EXTENSIONS)
}

pub fn is_tiff_file(filename: &str) -> bool
{
    has_extension(filename, TIFF_EXTENSIONS)
}

pub fn is_image_file(filename: &str) -> bool
{
    has_extension(filename, IMAGE_EXTENSIONS)
}

pub fn is_pdf_file(filename: &str) -> bool
{
    has_extension(filename, PDF_EXTENSIONS)
}

pub fn is_native_raster_file(filename: &str) -> bool
{
    has_extension(filename, RASTER_NATIVE_EXTENSIONS)
}

pub fn classify_extension(filename: &str) -> Option<FileCategory>
{
    if is_raw_file(filename)
    {
        return Some(FileCategory::Raw);
    }
    if is_media_file(filename)
    {
        return Some(FileCategory::Media);
    }
    if is_pdf_file(filename)
    {
        return Some(FileCategory::Document);
    }
    if is_image_file(filename)
    {
        return Some(FileCategory::Image);
    }
    None
}

pub fn category_label(category: FileCategory) -> &'static str
{
    match category
    {
        FileCategory::Image => "IMAGE",
        FileCategory::Raw => "RAW",
        FileCategory::Media => "MEDIA",
        FileCategory::Document => "PDF",
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn extension_is_lowercased()
    {
        assert_eq!(extension_of("Photo.JPG"), Some(".jpg".to_string()));
    }

    #[test]
    fn missing_extension_returns_none()
    {
        assert_eq!(extension_of("README"), None);
    }

    #[test]
    fn supported_formats_are_recognized()
    {
        assert!(is_supported_file("a.jpg"));
        assert!(is_supported_file("a.pdf"));
        assert!(is_supported_file("a.mp4"));
        assert!(is_supported_file("a.cr2"));
        assert!(!is_supported_file("a.txt"));
    }

    #[test]
    fn category_precedence_is_raw_then_media_then_document_then_image()
    {
        assert_eq!(classify_extension("x.cr2"), Some(FileCategory::Raw));
        assert_eq!(classify_extension("x.mov"), Some(FileCategory::Media));
        assert_eq!(classify_extension("x.pdf"), Some(FileCategory::Document));
        assert_eq!(classify_extension("x.png"), Some(FileCategory::Image));
        assert_eq!(classify_extension("x.txt"), None);
    }

    #[test]
    fn empty_name_has_no_extension()
    {
        assert_eq!(extension_of(""), None);
    }
}
