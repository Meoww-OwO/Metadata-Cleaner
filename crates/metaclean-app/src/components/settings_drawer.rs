use crate::assets::{FONT_FAMILY, ICON_CLOSE, ICON_GLOBE, ICON_MONITOR, ICON_MOON, ICON_PALETTE, ICON_SUN};
use crate::theme::{Rgb, Theme};
use gpui::{div, px, AnyElement, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled};
use metaclean_core::settings::{Settings, ThemeMode};
use std::rc::Rc;

#[derive(Debug, Clone, PartialEq)]
pub enum SettingsAction
{
    Close,
    ToggleLanguageMenu,
    SetThemeMode(ThemeMode),
    SetAccent(String),
    SetLanguage(String),
    ToggleOrientation,
    ToggleColorProfile,
    ToggleResolution,
    ToggleSaveAsCopy,
    ToggleTimestamps,
    ToggleRemoveXattrs,
    SetConcurrency(Option<usize>),
}

pub type ActionCallback = Rc<dyn Fn(SettingsAction, &mut gpui::Window, &mut gpui::App)>;

pub const ACCENT_SWATCHES: &[&str] = &["#0F766E", "#2563EB", "#7C3AED", "#DB2777", "#DC2626", "#D97706", "#16A34A", "#0891B2"];

pub struct SettingsDrawerProps
{
    pub theme: Theme,
    pub settings: Settings,
    pub labels: SettingsLabels,
    pub is_mac: bool,
    pub language_menu_open: bool,
    pub accent_menu_open: bool,
    pub languages: Vec<(String, String)>,
    pub on_action: ActionCallback,
}

pub struct SettingsLabels
{
    pub title: String,
    pub close: String,
    pub appearance: String,
    pub theme_light: String,
    pub theme_auto: String,
    pub theme_dark: String,
    pub accent: String,
    pub custom_color: String,
    pub language: String,
    pub language_system: String,
    pub performance: String,
    pub concurrency_auto: String,
    pub concurrency_value: String,
    pub preserve_orientation: (String, String),
    pub preserve_color_profile: (String, String),
    pub preserve_resolution: (String, String),
    pub save_as_copy: (String, String),
    pub preserve_timestamps: (String, String),
    pub remove_xattrs: (String, String),
}

pub fn render_settings_drawer(props: SettingsDrawerProps) -> AnyElement
{
    let theme = props.theme.clone();
    let on_action = props.on_action.clone();
    let close_cb = {
        let cb = on_action.clone();
        move |_event: &gpui::ClickEvent, window: &mut gpui::Window, cx: &mut gpui::App| cb(SettingsAction::Close, window, cx)
    };
    let header_icon = gpui::svg().data(ICON_CLOSE.as_bytes()).size(px(16.0));
    let close_button = div().id("settings-close").flex().items_center().justify_center().size(px(28.0)).rounded(px(6.0)).cursor_pointer().text_color(theme.text_secondary.to_hsla()).hover({
        let hover = theme.text.to_hsla();
        move |style| style.text_color(hover).bg(theme.surface.to_hsla())
    }).child(header_icon).on_click(close_cb);
    let header = div().flex().flex_row().items_center().justify_between().px(px(20.0)).pt(px(20.0)).pb(px(8.0)).child(div().text_size(px(19.0)).font_weight(FontWeight::SEMIBOLD).text_color(theme.text.to_hsla()).child(props.labels.title.clone())).child(close_button);

    let appearance = render_segmented(&theme, &props, &on_action);
    let accent = render_accent(&theme, &props, &on_action);
    let language = render_language(&theme, &props, &on_action);
    let performance = render_concurrency(&theme, &props, &on_action);

    let mut toggles = div().flex().flex_col().gap(px(4.0)).px(px(20.0)).pt(px(4.0)).pb(px(20.0));
    toggles = toggles.child(render_toggle(&theme, 0, props.settings.preserve_orientation, &props.labels.preserve_orientation, clone_action(&on_action, SettingsAction::ToggleOrientation)));
    toggles = toggles.child(render_toggle(&theme, 1, props.settings.preserve_color_profile, &props.labels.preserve_color_profile, clone_action(&on_action, SettingsAction::ToggleColorProfile)));
    toggles = toggles.child(render_toggle(&theme, 2, props.settings.preserve_resolution, &props.labels.preserve_resolution, clone_action(&on_action, SettingsAction::ToggleResolution)));
    toggles = toggles.child(render_toggle(&theme, 3, props.settings.save_as_copy, &props.labels.save_as_copy, clone_action(&on_action, SettingsAction::ToggleSaveAsCopy)));
    toggles = toggles.child(render_toggle(&theme, 4, props.settings.preserve_timestamps, &props.labels.preserve_timestamps, clone_action(&on_action, SettingsAction::ToggleTimestamps)));
    if props.is_mac
    {
        toggles = toggles.child(render_toggle(&theme, 5, props.settings.remove_xattrs, &props.labels.remove_xattrs, clone_action(&on_action, SettingsAction::ToggleRemoveXattrs)));
    }

    let body = div().flex_1().flex().flex_col().gap(px(14.0)).pt(px(6.0)).child(appearance).child(accent).child(language).child(performance).child(toggles);
    let panel = div().id("settings-panel").absolute().top(px(0.0)).right(px(0.0)).bottom(px(0.0)).w(px(340.0)).flex().flex_col().bg(theme.background.to_hsla()).border_l_1().border_color(theme.border.to_hsla()).font_family(FONT_FAMILY).child(header).child(div().id("settings-scroll").flex_1().overflow_y_scroll().child(body)).occlude();
    panel.into_any_element()
}

fn clone_action(on_action: &ActionCallback, action: SettingsAction) -> impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static
{
    let cb = on_action.clone();
    move |_event: &gpui::ClickEvent, window: &mut gpui::Window, cx: &mut gpui::App| cb(action.clone(), window, cx)
}

fn section_label(theme: &Theme, text: &str) -> AnyElement
{
    div().text_size(px(11.0)).font_weight(FontWeight::SEMIBOLD).text_color(theme.text_secondary.to_hsla()).child(text.to_uppercase()).into_any_element()
}

fn render_segmented(theme: &Theme, props: &SettingsDrawerProps, on_action: &ActionCallback) -> AnyElement
{
    let mut segment = div().flex().flex_row().gap(px(4.0)).p(px(4.0)).rounded(px(9.0)).bg(theme.surface.to_hsla()).border_1().border_color(theme.border.to_hsla());
    let options = [(ThemeMode::Light, props.labels.theme_light.clone(), ICON_SUN), (ThemeMode::System, props.labels.theme_auto.clone(), ICON_MONITOR), (ThemeMode::Dark, props.labels.theme_dark.clone(), ICON_MOON)];
    for (mode, label, icon) in options
    {
        let active = props.settings.theme_mode == mode;
        let bg = if active { theme.action.to_hsla() } else { theme.background.with_alpha(0.0) };
        let fg = if active { theme.action_label.to_hsla() } else { theme.text_secondary.to_hsla() };
        let hover_bg = if active { theme.action.to_hsla() } else { theme.surface_hover.to_hsla() };
        let cb = clone_action(on_action, SettingsAction::SetThemeMode(mode));
        let button = div().id(SharedString::from(format!("theme-{:?}", mode))).flex_1().flex().flex_row().items_center().justify_center().gap(px(6.0)).h(px(30.0)).rounded(px(6.0)).cursor_pointer().bg(bg).text_color(fg).text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).child(gpui::svg().data(icon.as_bytes()).size(px(14.0))).child(label).hover(move |style| style.bg(hover_bg)).on_click(cb);
        segment = segment.child(button);
    }
    div().flex().flex_col().gap(px(8.0)).px(px(20.0)).child(section_label(theme, &props.labels.appearance)).child(segment).into_any_element()
}

fn render_accent(theme: &Theme, props: &SettingsDrawerProps, on_action: &ActionCallback) -> AnyElement
{
    let mut row = div().flex().flex_row().flex_wrap().gap(px(8.0));
    let current = props.settings.accent_color.to_uppercase();
    for swatch in ACCENT_SWATCHES
    {
        let swatch_owned = swatch.to_string();
        let selected = current == swatch_owned.to_uppercase();
        let color = Rgb::from_hex_string(&swatch_owned).map(|rgb| rgb.to_hsla()).unwrap_or_else(|| theme.action.to_hsla());
        let cb = {
            let cb = on_action.clone();
            let value = swatch_owned.clone();
            move |_event: &gpui::ClickEvent, window: &mut gpui::Window, cx: &mut gpui::App| cb(SettingsAction::SetAccent(value.clone()), window, cx)
        };
        let mut chip = div().id(SharedString::from(format!("accent-{}", swatch_owned))).size(px(26.0)).rounded(px(13.0)).bg(color).cursor_pointer().border_2();
        chip = if selected { chip.border_color(theme.text.to_hsla()) } else { chip.border_color(theme.border.to_hsla()) };
        row = row.child(chip.on_click(cb));
    }
    let hex_label = div().flex().flex_row().items_center().gap(px(6.0)).mt(px(2.0)).child(gpui::svg().data(ICON_PALETTE.as_bytes()).size(px(14.0)).text_color(theme.text_secondary.to_hsla())).child(div().text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).text_color(theme.text_secondary.to_hsla()).child(props.labels.custom_color.clone())).child(div().text_size(px(12.0)).text_color(theme.text_secondary.to_hsla()).child(props.settings.accent_color.clone()));
    let _ = &props.accent_menu_open;
    div().flex().flex_col().gap(px(8.0)).px(px(20.0)).child(section_label(theme, &props.labels.accent)).child(row).child(hex_label).into_any_element()
}

fn render_language(theme: &Theme, props: &SettingsDrawerProps, on_action: &ActionCallback) -> AnyElement
{
    let current = props.settings.language.clone();
    let current_name = props.languages.iter().find(|(code, _)| *code == current).map(|(_, name)| name.clone()).unwrap_or_else(|| props.labels.language_system.clone());
    let toggle_cb = clone_action(on_action, SettingsAction::ToggleLanguageMenu);
    let select_box = div().id("language-select").flex().flex_row().items_center().justify_between().h(px(34.0)).px(px(10.0)).rounded(px(8.0)).bg(theme.surface.to_hsla()).border_1().border_color(theme.border.to_hsla()).cursor_pointer().child(div().flex().flex_row().items_center().gap(px(6.0)).child(gpui::svg().data(ICON_GLOBE.as_bytes()).size(px(14.0)).text_color(theme.text_secondary.to_hsla())).child(div().text_size(px(13.0)).text_color(theme.text.to_hsla()).child(current_name))).child(gpui::svg().data(crate::assets::ICON_CHEVRON_DOWN.as_bytes()).size(px(14.0)).text_color(theme.text_secondary.to_hsla())).on_click(toggle_cb);
    let _ = &props.language_menu_open;
    let mut column = div().flex().flex_col().gap(px(8.0)).px(px(20.0)).child(section_label(theme, &props.labels.language)).child(select_box);
    if props.language_menu_open
    {
        let mut list = div().id("language-list").flex().flex_col().max_h(px(220.0)).overflow_y_scroll().rounded(px(8.0)).bg(theme.surface.to_hsla()).border_1().border_color(theme.border.to_hsla()).p(px(4.0));
        for (code, name) in &props.languages
        {
            let selected = *code == current;
            let bg = if selected { theme.action.with_alpha(0.16) } else { theme.background.with_alpha(0.0) };
            let hover_bg = theme.surface_hover.to_hsla();
            let cb = {
                let cb = on_action.clone();
                let value = code.clone();
                move |_event: &gpui::ClickEvent, window: &mut gpui::Window, cx: &mut gpui::App| cb(SettingsAction::SetLanguage(value.clone()), window, cx)
            };
            let item = div().id(SharedString::from(format!("lang-{}", code))).flex().flex_row().items_center().justify_between().h(px(30.0)).px(px(8.0)).rounded(px(6.0)).cursor_pointer().bg(bg).text_size(px(13.0)).text_color(theme.text.to_hsla()).hover(move |style| style.bg(hover_bg)).child(name.clone()).on_click(cb);
            list = list.child(item);
        }
        column = column.child(list);
    }
    column.into_any_element()
}

fn render_concurrency(theme: &Theme, props: &SettingsDrawerProps, on_action: &ActionCallback) -> AnyElement
{
    let options: [(Option<usize>, String); 4] = [
        (None, props.labels.concurrency_auto.clone()),
        (Some(1), props.labels.concurrency_value.replace("{n}", "1")),
        (Some(2), props.labels.concurrency_value.replace("{n}", "2")),
        (Some(4), props.labels.concurrency_value.replace("{n}", "4")),
    ];
    let mut row = div().flex().flex_row().gap(px(4.0)).p(px(4.0)).rounded(px(9.0)).bg(theme.surface.to_hsla()).border_1().border_color(theme.border.to_hsla());
    for (value, label) in options
    {
        let active = props.settings.concurrency == value;
        let bg = if active { theme.action.to_hsla() } else { theme.background.with_alpha(0.0) };
        let fg = if active { theme.action_label.to_hsla() } else { theme.text_secondary.to_hsla() };
        let hover_bg = if active { theme.action.to_hsla() } else { theme.surface_hover.to_hsla() };
        let cb = clone_action(on_action, SettingsAction::SetConcurrency(value));
        let button = div().id(SharedString::from(format!("concurrency-{:?}", value))).flex_1().flex().items_center().justify_center().h(px(28.0)).rounded(px(6.0)).cursor_pointer().bg(bg).text_color(fg).text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).child(label).hover(move |style| style.bg(hover_bg)).on_click(cb);
        row = row.child(button);
    }
    div().flex().flex_col().gap(px(8.0)).px(px(20.0)).child(section_label(theme, &props.labels.performance)).child(row).into_any_element()
}

fn render_toggle(theme: &Theme, index: usize, checked: bool, labels: &(String, String), on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static) -> AnyElement
{
    let track_color = if checked { theme.action.to_hsla() } else { theme.surface_pressed.to_hsla() };
    let knob_color = if checked { theme.action_label.to_hsla() } else { theme.text_secondary.to_hsla() };
    let knob = div().absolute().top(px(3.0)).left(px(if checked { 19.0 } else { 3.0 })).size(px(14.0)).rounded(px(7.0)).bg(knob_color);
    let track = div().relative().w(px(36.0)).h(px(20.0)).flex_none().rounded(px(10.0)).bg(track_color).child(knob);
    let text = div().flex().flex_col().flex_1().min_w(px(0.0)).child(div().text_size(px(13.0)).font_weight(FontWeight::MEDIUM).text_color(theme.text.to_hsla()).child(labels.0.clone())).child(div().text_size(px(11.0)).text_color(theme.text_secondary.to_hsla()).child(labels.1.clone()));
    div().id(SharedString::from(format!("toggle-{}", index))).flex().flex_row().items_center().gap(px(12.0)).py(px(8.0)).cursor_pointer().child(text).child(track).on_click(on_click).into_any_element()
}
