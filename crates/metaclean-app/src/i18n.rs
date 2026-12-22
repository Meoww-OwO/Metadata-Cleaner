use metaclean_core::i18n::{cached_locale, languages, resolve_code, Locale};

#[derive(Debug, Clone)]
pub struct I18n
{
    locale: &'static Locale,
}

impl Default for I18n
{
    fn default() -> Self
    {
        Self::new("en")
    }
}

impl I18n
{
    pub fn new(code: &str) -> Self
    {
        Self { locale: cached_locale(code) }
    }

    pub fn set_language(&mut self, code: &str) -> bool
    {
        let resolved = resolve_code(code);
        let changed = self.locale.code != resolved;
        if changed
        {
            self.locale = cached_locale(&resolved);
        }
        changed
    }

    pub fn code(&self) -> &str
    {
        &self.locale.code
    }

    pub fn tr(&self, key: &str) -> String
    {
        self.locale.translate(key)
    }

    pub fn tr_with(&self, key: &str, params: &[(&str, &str)]) -> String
    {
        self.locale.translate_with(key, params)
    }

    pub fn is_rtl(&self) -> bool
    {
        is_rtl_code(self.code())
    }
}

pub fn is_rtl_code(code: &str) -> bool
{
    code == "ar" || code == "fa"
}

pub struct LanguageChoice
{
    pub code: String,
    pub native: String,
    pub english: String,
}

pub fn language_choices() -> Vec<LanguageChoice>
{
    languages().iter().map(|info| LanguageChoice { code: info.code.clone(), native: info.native.clone(), english: info.english.clone() }).collect()
}

pub fn system_language() -> String
{
    for variable in ["LC_ALL", "LC_MESSAGES", "LANG", "LANGUAGE"]
    {
        if let Ok(value) = std::env::var(variable)
        {
            let candidate = value.split(['.', '@']).next().unwrap_or(&value);
            if !candidate.trim().is_empty()
            {
                return resolve_code(candidate);
            }
        }
    }
    if cfg!(target_os = "windows")
    {
        if let Ok(lang) = std::env::var("LANG")
        {
            return resolve_code(&lang);
        }
    }
    "en".to_string()
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn default_is_english()
    {
        let i18n = I18n::default();
        assert_eq!(i18n.code(), "en");
        assert_eq!(i18n.tr("intake.chooseFiles"), "Choose files");
    }

    #[test]
    fn switching_language_changes_translation()
    {
        let mut i18n = I18n::new("en");
        let english = i18n.tr("intake.chooseFiles");
        assert!(i18n.set_language("vi"));
        assert_eq!(i18n.code(), "vi");
        assert_ne!(i18n.tr("intake.chooseFiles"), english);
        assert!(!i18n.set_language("vi"));
    }

    #[test]
    fn rtl_codes_are_identified()
    {
        assert!(is_rtl_code("ar"));
        assert!(is_rtl_code("fa"));
        assert!(!is_rtl_code("en"));
    }

    #[test]
    fn language_choices_cover_all_locales()
    {
        let choices = language_choices();
        assert!(choices.len() >= 26);
        assert!(choices.iter().any(|choice| choice.english == "Vietnamese"));
    }
}
