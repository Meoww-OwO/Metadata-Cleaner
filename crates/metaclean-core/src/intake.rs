use crate::file_types::is_supported_file;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub struct IntakeResult
{
    pub files: Vec<IntakeFile>,
    pub supported_paths: Vec<PathBuf>,
    pub unsupported_skipped: usize,
    pub unreadable_folders: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntakeFile
{
    pub path: PathBuf,
    pub size_bytes: u64,
    pub folder_root: Option<PathBuf>,
}

pub fn classify_paths(paths: &[PathBuf]) -> (Vec<PathBuf>, Vec<PathBuf>)
{
    let mut files = Vec::new();
    let mut folders = Vec::new();
    for path in paths
    {
        match std::fs::metadata(path)
        {
            Ok(metadata) if metadata.is_dir() => folders.push(path.clone()),
            Ok(_) => files.push(path.clone()),
            Err(_) => {}
        }
    }
    (files, folders)
}

pub fn collect_file(path: &Path, folder_root: Option<PathBuf>) -> Option<IntakeFile>
{
    let name = path.file_name()?.to_string_lossy().to_string();
    if !is_supported_file(&name)
    {
        return None;
    }
    let metadata = std::fs::metadata(path).ok()?;
    if !metadata.is_file()
    {
        return None;
    }
    Some(IntakeFile { path: path.to_path_buf(), size_bytes: metadata.len(), folder_root })
}

pub fn scan_folder(root: &Path) -> (Vec<IntakeFile>, usize, bool)
{
    let mut found = Vec::new();
    let mut skipped = 0usize;
    let mut unreadable = false;
    let mut stack: Vec<PathBuf> = vec![root.to_path_buf()];
    while let Some(directory) = stack.pop()
    {
        let entries = match std::fs::read_dir(&directory)
        {
            Ok(entries) => entries,
            Err(_) => {
                if directory == root
                {
                    unreadable = true;
                }
                continue;
            }
        };
        for entry in entries.flatten()
        {
            let path = entry.path();
            let metadata = match entry.metadata()
            {
                Ok(metadata) => metadata,
                Err(_) => {
                    continue;
                }
            };
            if metadata.is_dir()
            {
                stack.push(path);
            }
            else if metadata.is_file()
            {
                let name = entry.file_name().to_string_lossy().to_string();
                if is_supported_file(&name)
                {
                    found.push(IntakeFile { path, size_bytes: metadata.len(), folder_root: Some(root.to_path_buf()) });
                }
                else
                {
                    skipped += 1;
                }
            }
        }
    }
    found.sort_by(|left, right| left.path.cmp(&right.path));
    (found, skipped, unreadable)
}

pub fn intake_paths(paths: &[PathBuf]) -> IntakeResult
{
    let mut result = IntakeResult::default();
    let (classified_files, folders) = classify_paths(paths);
    for path in classified_files
    {
        let name = path.file_name().map(|value| value.to_string_lossy().to_string()).unwrap_or_default();
        match collect_file(&path, None)
        {
            Some(file) => {
                result.supported_paths.push(file.path.clone());
                result.files.push(file);
            }
            None => {
                if !is_supported_file(&name)
                {
                    result.unsupported_skipped += 1;
                }
            }
        }
    }
    for folder in folders
    {
        let (found, skipped, unreadable) = scan_folder(&folder);
        result.unsupported_skipped += skipped;
        if unreadable
        {
            result.unreadable_folders += 1;
        }
        for file in found
        {
            result.supported_paths.push(file.path.clone());
            result.files.push(file);
        }
    }
    result
}

pub fn folder_label(root: &Path, file_path: &Path) -> String
{
    let base = root.file_name().map(|value| value.to_string_lossy().to_string()).unwrap_or_else(|| root.to_string_lossy().to_string());
    let relative_parent = file_path.parent().and_then(|parent| parent.strip_prefix(root).ok()).unwrap_or(Path::new(""));
    let relative_text = relative_parent.to_string_lossy().replace('\\', "/");
    if relative_text.is_empty()
    {
        format!("{}/", base)
    }
    else
    {
        format!("{}/{}/", base, relative_text)
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn temp_dir(name: &str) -> PathBuf
    {
        let dir = std::env::temp_dir().join(format!("metaclean-test-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn classify_splits_existing_files_and_folders()
    {
        let dir = temp_dir("classify");
        let file = dir.join("a.jpg");
        std::fs::write(&file, b"x").expect("write");
        let (files, folders) = classify_paths(&[file.clone(), dir.clone(), dir.join("missing.jpg")]);
        assert_eq!(files, vec![file]);
        assert_eq!(folders, vec![dir.clone()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scan_folder_collects_nested_supported_files_and_counts_skips()
    {
        let dir = temp_dir("scan");
        std::fs::create_dir_all(dir.join("nested")).expect("nested");
        std::fs::write(dir.join("a.jpg"), b"x").expect("a");
        std::fs::write(dir.join("nested/b.png"), b"y").expect("b");
        std::fs::write(dir.join("nested/notes.txt"), b"z").expect("c");
        let (found, skipped, unreadable) = scan_folder(&dir);
        assert!(!unreadable);
        assert_eq!(found.len(), 2);
        assert_eq!(skipped, 1);
        assert!(found.iter().all(|file| file.folder_root.as_deref() == Some(dir.as_path())));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_folder_is_marked_unreadable()
    {
        let missing = std::env::temp_dir().join("metaclean-definitely-missing-folder-xyz");
        let (found, _, unreadable) = scan_folder(&missing);
        assert!(found.is_empty());
        assert!(unreadable);
    }

    #[test]
    fn intake_skips_unsupported_loose_files()
    {
        let dir = temp_dir("intake");
        let good = dir.join("beach.jpg");
        let bad = dir.join("readme.txt");
        std::fs::write(&good, b"x").expect("write good");
        std::fs::write(&bad, b"x").expect("write bad");
        let result = intake_paths(&[good.clone(), bad]);
        assert_eq!(result.files.len(), 1);
        assert_eq!(result.files[0].path, good);
        assert_eq!(result.unsupported_skipped, 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn folder_label_builds_relative_prefix()
    {
        let root = Path::new("/tmp/photos");
        assert_eq!(folder_label(root, Path::new("/tmp/photos/a.jpg")), "photos/");
        assert_eq!(folder_label(root, Path::new("/tmp/photos/2024/a.jpg")), "photos/2024/");
    }

    #[test]
    fn empty_intake_returns_empty_result()
    {
        let result = intake_paths(&[]);
        assert!(result.files.is_empty());
        assert_eq!(result.unsupported_skipped, 0);
        assert_eq!(result.unreadable_folders, 0);
    }
}
