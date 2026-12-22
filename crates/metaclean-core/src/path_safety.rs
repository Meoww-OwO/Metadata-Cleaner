use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathSafetyError
{
    Empty,
    ContainsLineBreak,
    ContainsNull,
}

pub fn validate_path_for_protocol(path: &str) -> Result<(), PathSafetyError>
{
    if path.is_empty()
    {
        return Err(PathSafetyError::Empty);
    }
    if path.contains('\n') || path.contains('\r')
    {
        return Err(PathSafetyError::ContainsLineBreak);
    }
    if path.contains('\0')
    {
        return Err(PathSafetyError::ContainsNull);
    }
    Ok(())
}

pub fn validate_path(path: &Path) -> Result<(), PathSafetyError>
{
    let text = path.to_string_lossy();
    validate_path_for_protocol(&text)
}

pub fn display_name(path: &Path) -> String
{
    path.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_else(|| path.to_string_lossy().to_string())
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn normal_path_passes()
    {
        assert_eq!(validate_path_for_protocol("C:/Photos/a.jpg"), Ok(()));
    }

    #[test]
    fn empty_path_fails()
    {
        assert_eq!(validate_path_for_protocol(""), Err(PathSafetyError::Empty));
    }

    #[test]
    fn line_break_fails()
    {
        assert_eq!(validate_path_for_protocol("a\nb.jpg"), Err(PathSafetyError::ContainsLineBreak));
        assert_eq!(validate_path_for_protocol("a\rb"), Err(PathSafetyError::ContainsLineBreak));
    }

    #[test]
    fn null_byte_fails()
    {
        assert_eq!(validate_path_for_protocol("a\0b"), Err(PathSafetyError::ContainsNull));
    }

    #[test]
    fn display_name_uses_last_segment()
    {
        let name = display_name(Path::new("/tmp/photos/beach.jpg"));
        assert_eq!(name, "beach.jpg");
    }
}
