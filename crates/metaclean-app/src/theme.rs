use metaclean_core::settings::ThemeMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedAppearance
{
    Light,
    Dark,
}

pub fn resolve_appearance(mode: ThemeMode, system_is_dark: bool) -> ResolvedAppearance
{
    match mode
    {
        ThemeMode::Light => ResolvedAppearance::Light,
        ThemeMode::Dark => ResolvedAppearance::Dark,
        ThemeMode::System => {
            if system_is_dark
            {
                ResolvedAppearance::Dark
            }
            else
            {
                ResolvedAppearance::Light
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb
{
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb
{
    pub const fn new(r: u8, g: u8, b: u8) -> Self
    {
        Self { r, g, b }
    }

    pub const fn from_hex(hex: u32) -> Self
    {
        Self { r: ((hex >> 16) & 0xFF) as u8, g: ((hex >> 8) & 0xFF) as u8, b: (hex & 0xFF) as u8 }
    }

    pub fn from_hex_string(text: &str) -> Option<Self>
    {
        let trimmed = text.trim().trim_start_matches('#');
        if trimmed.len() != 6
        {
            return None;
        }
        let value = u32::from_str_radix(trimmed, 16).ok()?;
        Some(Self::from_hex(value))
    }

    pub fn mix(self, other: Self, amount: f32) -> Self
    {
        let clamped = amount.clamp(0.0, 1.0);
        let mix_channel = |a: u8, b: u8| -> u8 { (a as f32 + (b as f32 - a as f32) * clamped).round() as u8 };
        Self { r: mix_channel(self.r, other.r), g: mix_channel(self.g, other.g), b: mix_channel(self.b, other.b) }
    }

    pub fn luminance(self) -> f32
    {
        (0.2126 * self.r as f32 + 0.7152 * self.g as f32 + 0.0722 * self.b as f32) / 255.0
    }

    pub fn as_u32(self) -> u32
    {
        ((self.r as u32) << 16) | ((self.g as u32) << 8) | self.b as u32
    }

    pub fn to_hex(self) -> String
    {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn to_hsla(self) -> gpui::Hsla
    {
        gpui::Rgba { r: self.r as f32 / 255.0, g: self.g as f32 / 255.0, b: self.b as f32 / 255.0, a: 1.0 }.into()
    }

    pub fn with_alpha(self, alpha: f32) -> gpui::Hsla
    {
        let mut color: gpui::Hsla = gpui::Rgba { r: self.r as f32 / 255.0, g: self.g as f32 / 255.0, b: self.b as f32 / 255.0, a: 1.0 }.into();
        color.a = alpha;
        color
    }
}

pub const ACCENT_LIGHT_FALLBACK: u32 = 0x007AFF;
pub const ACCENT_DARK_FALLBACK: u32 = 0x007AFF;
pub const LIGHT_LABEL_LUMINANCE_THRESHOLD: f32 = 0.62;

pub fn contrast_label(accent: Rgb, dark_fallback: Rgb) -> Rgb
{
    if accent.luminance() > LIGHT_LABEL_LUMINANCE_THRESHOLD
    {
        dark_fallback
    }
    else
    {
        Rgb::new(0xFF, 0xFF, 0xFF)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Theme
{
    pub appearance: ResolvedAppearance,
    pub accent: Rgb,
    pub background: Rgb,
    pub background_raised: Rgb,
    pub surface: Rgb,
    pub surface_hover: Rgb,
    pub surface_pressed: Rgb,
    pub border: Rgb,
    pub text: Rgb,
    pub text_secondary: Rgb,
    pub text_faint: Rgb,
    pub action: Rgb,
    pub action_hover: Rgb,
    pub action_pressed: Rgb,
    pub action_label: Rgb,
    pub cleaned: Rgb,
    pub error: Rgb,
    pub warning: Rgb,
    pub pill_background: Rgb,
    pub pill_text: Rgb,
    pub backdrop: Rgb,
    pub shadow: Rgb,
}

impl Theme
{
    pub fn light(accent_hex: Option<&str>) -> Self
    {
        let accent = accent_hex.and_then(Rgb::from_hex_string).unwrap_or_else(|| Rgb::from_hex(ACCENT_LIGHT_FALLBACK));
        let text = Rgb::from_hex(0x0A2E2B);
        Self {
            appearance: ResolvedAppearance::Light,
            accent,
            background: Rgb::from_hex(0xFFFFFF),
            background_raised: Rgb::from_hex(0xFFFFFF),
            surface: Rgb::from_hex(0xEEF6F5),
            surface_hover: Rgb::from_hex(0xDCE6E5),
            surface_pressed: Rgb::from_hex(0xCBD7D6),
            border: Rgb::from_hex(0xDADEE4),
            text,
            text_secondary: Rgb::from_hex(0x4A625F),
            text_faint: Rgb::from_hex(0x7A908D),
            action: accent,
            action_hover: accent.mix(text, 0.12),
            action_pressed: accent.mix(text, 0.22),
            action_label: contrast_label(accent, text),
            cleaned: accent,
            error: Rgb::from_hex(0xD93A30),
            warning: Rgb::from_hex(0xB47800),
            pill_background: Rgb::from_hex(0xEEF6F5),
            pill_text: Rgb::from_hex(0x0A2E2B),
            backdrop: Rgb::from_hex(0x000000),
            shadow: Rgb::from_hex(0x000000),
        }
    }

    pub fn dark(accent_hex: Option<&str>) -> Self
    {
        let accent = accent_hex.and_then(Rgb::from_hex_string).unwrap_or_else(|| Rgb::from_hex(ACCENT_DARK_FALLBACK));
        let text = Rgb::from_hex(0xFFFFFF);
        let background = Rgb::from_hex(0x0A2E2B);
        Self {
            appearance: ResolvedAppearance::Dark,
            accent,
            background,
            background_raised: Rgb::from_hex(0x102F2C),
            surface: Rgb::from_hex(0x12403C),
            surface_hover: Rgb::from_hex(0x2E5753),
            surface_pressed: Rgb::from_hex(0x476B68),
            border: Rgb::from_hex(0x2F4F4C),
            text,
            text_secondary: Rgb::from_hex(0xA9C9C4),
            text_faint: Rgb::from_hex(0x7E9E99),
            action: accent,
            action_hover: accent.mix(text, 0.18),
            action_pressed: accent.mix(text, 0.30),
            action_label: contrast_label(accent, background),
            cleaned: accent,
            error: Rgb::from_hex(0xFF5B50),
            warning: Rgb::from_hex(0xF0B246),
            pill_background: Rgb::from_hex(0x12403C),
            pill_text: Rgb::from_hex(0xA9C9C4),
            backdrop: Rgb::from_hex(0x000000),
            shadow: Rgb::from_hex(0x000000),
        }
    }

    pub fn for_mode(mode: ThemeMode, system_is_dark: bool, accent_hex: Option<&str>) -> Self
    {
        match resolve_appearance(mode, system_is_dark)
        {
            ResolvedAppearance::Light => Self::light(accent_hex),
            ResolvedAppearance::Dark => Self::dark(accent_hex),
        }
    }

    pub fn is_dark(&self) -> bool
    {
        self.appearance == ResolvedAppearance::Dark
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn system_mode_follows_system_preference()
    {
        assert_eq!(resolve_appearance(ThemeMode::System, true), ResolvedAppearance::Dark);
        assert_eq!(resolve_appearance(ThemeMode::System, false), ResolvedAppearance::Light);
    }

    #[test]
    fn explicit_modes_override_system_preference()
    {
        assert_eq!(resolve_appearance(ThemeMode::Light, true), ResolvedAppearance::Light);
        assert_eq!(resolve_appearance(ThemeMode::Dark, false), ResolvedAppearance::Dark);
    }

    #[test]
    fn accent_color_parses_from_hex()
    {
        assert_eq!(Rgb::from_hex_string("#0F766E"), Some(Rgb::new(0x0F, 0x76, 0x6E)));
        assert_eq!(Rgb::from_hex_string("ff00aa"), Some(Rgb::new(0xFF, 0x00, 0xAA)));
        assert_eq!(Rgb::from_hex_string("nope"), None);
    }

    #[test]
    fn custom_accent_changes_action_color()
    {
        let light = Theme::light(Some("#FF0000"));
        assert_eq!(light.action, Rgb::new(0xFF, 0x00, 0x00));
    }

    #[test]
    fn invalid_accent_falls_back_to_default()
    {
        let light = Theme::light(Some("garbage"));
        assert_eq!(light.action, Rgb::from_hex(ACCENT_LIGHT_FALLBACK));
    }

    #[test]
    fn dark_theme_uses_dark_palette()
    {
        let dark = Theme::dark(None);
        assert!(dark.is_dark());
        assert!(dark.background.luminance() < 0.3);
    }
}
