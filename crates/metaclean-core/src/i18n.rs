use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

macro_rules! locale_table {
    ($($code:literal => $file:literal),+ $(,)?) => {
        &[$(($code, include_str!(concat!("../assets/locales/", $file)))),+]
    };
}

static LOCALE_DATA: &[(&str, &str)] = locale_table![
    "ar" => "ar.json",
    "ca" => "ca.json",
    "cs" => "cs.json",
    "da" => "da.json",
    "de" => "de.json",
    "en" => "en.json",
    "es" => "es.json",
    "fa" => "fa.json",
    "fr" => "fr.json",
    "hr" => "hr.json",
    "hu" => "hu.json",
    "it" => "it.json",
    "ja" => "ja.json",
    "ml" => "ml.json",
    "nl" => "nl.json",
    "pl" => "pl.json",
    "pt-BR" => "pt-BR.json",
    "pt" => "pt.json",
    "ro" => "ro.json",
    "ru" => "ru.json",
    "sk" => "sk.json",
    "sv" => "sv.json",
    "tr" => "tr.json",
    "uk" => "uk.json",
    "vi" => "vi.json",
    "zh" => "zh.json",
];

static FALLBACK_CODE: &str = "en";

#[derive(Debug, Clone, Deserialize)]
pub struct LanguageInfo
{
    pub code: String,
    pub native: String,
    pub english: String,
}

static LANGUAGE_TABLE: OnceLock<Vec<LanguageInfo>> = OnceLock::new();

pub fn languages() -> &'static [LanguageInfo]
{
    LANGUAGE_TABLE.get_or_init(|| serde_json::from_str(include_str!("../assets/languages.json")).unwrap_or_default())
}

pub fn language_order() -> Vec<&'static str>
{
    languages().iter().map(|info| info.code.as_str()).collect()
}

#[derive(Debug, Clone)]
pub struct Locale
{
    pub code: String,
    entries: HashMap<String, String>,
    fallback: HashMap<String, String>,
}

impl Locale
{
    pub fn load(code: &str) -> Self
    {
        let normalized = resolve_code(code);
        let fallback = parse_entries(FALLBACK_CODE);
        let entries = if normalized == FALLBACK_CODE { fallback.clone() } else { parse_entries(&normalized) };
        Self { code: normalized, entries, fallback }
    }

    pub fn translate(&self, key: &str) -> String
    {
        self.entries
            .get(key)
            .or_else(|| self.fallback.get(key))
            .cloned()
            .unwrap_or_else(|| key.to_string())
    }

    pub fn translate_with(&self, key: &str, params: &[(&str, &str)]) -> String
    {
        let template = self.translate(key);
        interpolate(&template, params)
    }
}

pub fn interpolate(template: &str, params: &[(&str, &str)]) -> String
{
    let mut result = template.to_string();
    for (name, value) in params
    {
        let placeholder = format!("{{{}}}", name);
        result = result.replace(&placeholder, value);
    }
    result
}

pub fn resolve_code(code: &str) -> String
{
    let trimmed = code.trim();
    if trimmed.is_empty()
    {
        return FALLBACK_CODE.to_string();
    }
    for (candidate, _) in LOCALE_DATA
    {
        if candidate.eq_ignore_ascii_case(trimmed)
        {
            return candidate.to_string();
        }
    }
    let primary = trimmed.split(['-', '_']).next().unwrap_or(trimmed);
    for (candidate, _) in LOCALE_DATA
    {
        if candidate.eq_ignore_ascii_case(primary)
        {
            return candidate.to_string();
        }
    }
    FALLBACK_CODE.to_string()
}

pub fn is_supported_language(code: &str) -> bool
{
    resolve_code(code) != FALLBACK_CODE || code.trim().eq_ignore_ascii_case(FALLBACK_CODE)
}

pub fn locale_codes() -> Vec<&'static str>
{
    LOCALE_DATA.iter().map(|(code, _)| *code).collect()
}

fn parse_entries(code: &str) -> HashMap<String, String>
{
    let raw = LOCALE_DATA.iter().find(|(candidate, _)| *candidate == code).map(|(_, json)| *json).unwrap_or("{}");
    serde_json::from_str(raw).unwrap_or_default()
}

pub fn cached_locale(code: &str) -> &'static Locale
{
    static CACHE: OnceLock<parking_lot::Mutex<HashMap<String, &'static Locale>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| parking_lot::Mutex::new(HashMap::new()));
    let normalized = resolve_code(code);
    let mut guard = cache.lock();
    if let Some(existing) = guard.get(&normalized)
    {
        return existing;
    }
    let leaked: &'static Locale = Box::leak(Box::new(Locale::load(&normalized)));
    guard.insert(normalized, leaked);
    leaked
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn english_template_lookup_works()
    {
        let locale = Locale::load("en");
        assert_eq!(locale.translate("intake.chooseFiles"), "Choose files");
        assert_eq!(locale.translate("empty.title"), "Add files to clean");
    }

    #[test]
    fn interpolation_replaces_placeholders()
    {
        let locale = Locale::load("en");
        let text = locale.translate_with("statusBar.xOfYCleaned", &[("completed", "2"), ("total", "5")]);
        assert_eq!(text, "2 of 5 cleaned");
    }

    #[test]
    fn unknown_code_falls_back_to_english()
    {
        assert_eq!(resolve_code("xx-YY"), "en");
        assert_eq!(resolve_code(""), "en");
    }

    #[test]
    fn regional_code_maps_to_primary()
    {
        assert_eq!(resolve_code("pt-BR"), "pt-BR");
        assert_eq!(resolve_code("fr-CA"), "fr");
    }

    #[test]
    fn missing_key_returns_key_itself()
    {
        let locale = Locale::load("en");
        assert_eq!(locale.translate("does.not.exist"), "does.not.exist");
    }

    #[test]
    fn every_locale_loads_and_translates_core_keys()
    {
        for code in locale_codes()
        {
            let locale = Locale::load(code);
            assert!(!locale.translate("intake.chooseFiles").is_empty());
            assert!(!locale.translate("empty.title").is_empty());
        }
    }

    #[test]
    fn vietnamese_locale_is_available()
    {
        let locale = Locale::load("vi");
        assert_eq!(locale.translate("intake.chooseFiles"), "Chọn tệp");
    }
}
