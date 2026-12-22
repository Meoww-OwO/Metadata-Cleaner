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
pub const LIGHT_SURFACE_ACCENT_MIX: f32 = 0.05;
pub const LIGHT_SURFACE_HOVER_ACCENT_MIX: f32 = 0.09;
pub const LIGHT_SURFACE_PRESSED_ACCENT_MIX: f32 = 0.14;
pub const LIGHT_BORDER_ACCENT_MIX: f32 = 0.16;
pub const LIGHT_PILL_ACCENT_MIX: f32 = 0.06;
pub const LIGHT_TEXT_ACCENT_MIX: f32 = 0.42;
pub const LIGHT_TEXT_SECONDARY_ACCENT_MIX: f32 = 0.30;
pub const LIGHT_TEXT_FAINT_ACCENT_MIX: f32 = 0.20;
pub const DARK_SURFACE_ACCENT_MIX: f32 = 0.13;
pub const DARK_SURFACE_HOVER_ACCENT_MIX: f32 = 0.21;
pub const DARK_SURFACE_PRESSED_ACCENT_MIX: f32 = 0.30;
pub const DARK_BORDER_ACCENT_MIX: f32 = 0.27;
pub const DARK_PILL_ACCENT_MIX: f32 = 0.16;
pub const DARK_TEXT_ACCENT_MIX: f32 = 0.06;
pub const DARK_TEXT_SECONDARY_ACCENT_MIX: f32 = 0.26;
pub const DARK_TEXT_FAINT_ACCENT_MIX: f32 = 0.38;
pub const LIGHT_BACKGROUND_BASE: u32 = 0xFFFFFF;
pub const LIGHT_SURFACE_BASE: u32 = 0xFFFFFF;
pub const LIGHT_BORDER_BASE: u32 = 0xDADEE4;
pub const LIGHT_TEXT_BASE: u32 = 0x111417;
pub const DARK_BACKGROUND_BASE: u32 = 0x05090B;
pub const DARK_SURFACE_BASE: u32 = 0x0D1114;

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

pub fn tinted_surface(base: Rgb, accent: Rgb, mix: f32) -> Rgb
{
    base.mix(accent, mix)
}

pub fn dark_background(accent: Rgb) -> Rgb
{
    Rgb::from_hex(DARK_BACKGROUND_BASE).mix(accent, DARK_SURFACE_ACCENT_MIX)
}

pub fn dark_surface(accent: Rgb) -> Rgb
{
    Rgb::from_hex(DARK_SURFACE_BASE).mix(accent, DARK_SURFACE_HOVER_ACCENT_MIX)
}

pub fn dark_surface_hover(accent: Rgb) -> Rgb
{
    Rgb::from_hex(DARK_SURFACE_BASE).mix(accent, DARK_SURFACE_PRESSED_ACCENT_MIX)
}

pub fn dark_border(accent: Rgb) -> Rgb
{
    Rgb::from_hex(DARK_SURFACE_BASE).mix(accent, DARK_BORDER_ACCENT_MIX).mix(Rgb::new(0xFF, 0xFF, 0xFF), 0.16)
}

pub fn dark_pill_background(accent: Rgb) -> Rgb
{
    Rgb::from_hex(DARK_SURFACE_BASE).mix(accent, DARK_SURFACE_HOVER_ACCENT_MIX)
}

pub fn dark_text_secondary(accent: Rgb) -> Rgb
{
    Rgb::new(0xFF, 0xFF, 0xFF).mix(accent, DARK_TEXT_SECONDARY_ACCENT_MIX)
}

pub fn dark_text_faint(accent: Rgb) -> Rgb
{
    Rgb::new(0xFF, 0xFF, 0xFF).mix(accent, DARK_TEXT_FAINT_ACCENT_MIX)
}

pub fn light_background(_accent: Rgb) -> Rgb
{
    Rgb::from_hex(LIGHT_BACKGROUND_BASE)
}

pub fn light_surface(accent: Rgb) -> Rgb
{
    Rgb::from_hex(LIGHT_SURFACE_BASE).mix(accent, LIGHT_SURFACE_ACCENT_MIX)
}

pub fn light_surface_hover(accent: Rgb) -> Rgb
{
    Rgb::from_hex(LIGHT_SURFACE_BASE).mix(accent, LIGHT_SURFACE_HOVER_ACCENT_MIX)
}

pub fn light_surface_pressed(accent: Rgb) -> Rgb
{
    Rgb::from_hex(LIGHT_SURFACE_BASE).mix(accent, LIGHT_SURFACE_PRESSED_ACCENT_MIX)
}

pub fn light_border(accent: Rgb) -> Rgb
{
    Rgb::from_hex(LIGHT_BORDER_BASE).mix(accent, LIGHT_BORDER_ACCENT_MIX)
}

pub fn light_pill_background(accent: Rgb) -> Rgb
{
    Rgb::from_hex(LIGHT_SURFACE_BASE).mix(accent, LIGHT_PILL_ACCENT_MIX)
}

pub fn light_text(accent: Rgb) -> Rgb
{
    Rgb::from_hex(LIGHT_TEXT_BASE).mix(accent, LIGHT_TEXT_ACCENT_MIX)
}

pub fn light_text_secondary(accent: Rgb) -> Rgb
{
    Rgb::from_hex(LIGHT_TEXT_BASE).mix(accent, LIGHT_TEXT_SECONDARY_ACCENT_MIX)
}

pub fn light_text_faint(accent: Rgb) -> Rgb
{
    Rgb::from_hex(LIGHT_TEXT_BASE).mix(accent, LIGHT_TEXT_FAINT_ACCENT_MIX)
}

pub fn light_pill_text(accent: Rgb) -> Rgb
{
    Rgb::from_hex(LIGHT_TEXT_BASE).mix(accent, LIGHT_TEXT_ACCENT_MIX)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Theme
{
    pub appearance: ResolvedAppearance,
    pub accent: Rgb,
    pub brand_strong: Rgb,
    pub brand_soft: Rgb,
    pub brand_warm: Rgb,
    pub brand_warm_dark: Rgb,
    pub brand_gold: Rgb,
    pub brand_gold_dark: Rgb,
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
        let text = light_text(accent);
        Self {
            appearance: ResolvedAppearance::Light,
            accent,
            brand_strong: Rgb::from_hex(0x0D9488),
            brand_soft: Rgb::from_hex(0x0D9488),
            brand_warm: Rgb::from_hex(0xF8D057),
            brand_warm_dark: Rgb::from_hex(0xF2B55A),
            brand_gold: Rgb::from_hex(0xF8D057),
            brand_gold_dark: Rgb::from_hex(0xF2B55A),
            background: light_background(accent),
            background_raised: light_background(accent),
            surface: light_surface(accent),
            surface_hover: light_surface_hover(accent),
            surface_pressed: light_surface_pressed(accent),
            border: light_border(accent),
            text,
            text_secondary: light_text_secondary(accent),
            text_faint: light_text_faint(accent),
            action: accent,
            action_hover: accent.mix(text, 0.12),
            action_pressed: accent.mix(text, 0.22),
            action_label: contrast_label(accent, text),
            cleaned: accent,
            error: Rgb::from_hex(0xD93A30),
            warning: Rgb::from_hex(0xB47800),
            pill_background: light_pill_background(accent),
            pill_text: light_pill_text(accent),
            backdrop: Rgb::from_hex(0x000000),
            shadow: Rgb::from_hex(0x000000),
        }
    }

    pub fn dark(accent_hex: Option<&str>) -> Self
    {
        let accent = accent_hex.and_then(Rgb::from_hex_string).unwrap_or_else(|| Rgb::from_hex(ACCENT_DARK_FALLBACK));
        let text = Rgb::from_hex(0xFFFFFF);
        let background = dark_background(accent);
        Self {
            appearance: ResolvedAppearance::Dark,
            accent,
            brand_strong: Rgb::from_hex(0x5EEAD4),
            brand_soft: Rgb::from_hex(0x5EEAD4),
            brand_warm: Rgb::from_hex(0xF8D057),
            brand_warm_dark: Rgb::from_hex(0xF2B55A),
            brand_gold: Rgb::from_hex(0xF8D057),
            brand_gold_dark: Rgb::from_hex(0xF2B55A),
            background,
            background_raised: background,
            surface: dark_surface(accent),
            surface_hover: dark_surface_hover(accent),
            surface_pressed: dark_surface_hover(accent).mix(accent, DARK_SURFACE_ACCENT_MIX),
            border: dark_border(accent),
            text,
            text_secondary: dark_text_secondary(accent),
            text_faint: dark_text_faint(accent),
            action: accent,
            action_hover: accent.mix(text, 0.18),
            action_pressed: accent.mix(text, 0.30),
            action_label: contrast_label(accent, background),
            cleaned: accent,
            error: Rgb::from_hex(0xFF5B50),
            warning: Rgb::from_hex(0xF0B246),
            pill_background: dark_pill_background(accent),
            pill_text: dark_text_secondary(accent),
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

    #[test]
    fn dark_background_follows_accent()
    {
        let blue = Theme::dark(Some("#007AFF"));
        let pink = Theme::dark(Some("#DB2777"));
        assert_ne!(blue.background, pink.background);
        assert_ne!(blue.surface, pink.surface);
        assert_ne!(blue.border, pink.border);
        assert_ne!(blue.pill_background, pink.pill_background);
        assert!(blue.background.b > blue.background.r);
        assert!(pink.background.r > pink.background.b);
    }

    #[test]
    fn light_theme_remains_readable_with_accent()
    {
        let light = Theme::light(Some("#DB2777"));
        assert_eq!(light.background, Rgb::new(0xFF, 0xFF, 0xFF));
        assert!(light.text.luminance() < 0.2);
        assert!(light.surface.luminance() > 0.85);
    }

    #[test]
    fn light_text_base_is_neutral()
    {
        let white = Rgb::new(0xFF, 0xFF, 0xFF);
        let base = light_text(white);
        let spread = |a: u8, b: u8| (a as i16 - b as i16).abs();
        assert!(spread(base.r, base.g) <= 2 && spread(base.g, base.b) <= 2);
    }
}
