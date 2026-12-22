use crate::assets::{FONT_FAMILY, ICON_CLOCK, ICON_FILE_CHECK, ICON_GEAR, ICON_SHIELD};
use crate::theme::Theme;
use gpui::{div, px, Animation, AnimationExt, AnyElement, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled};
use std::time::Duration;

pub type StatusBarCallback = Box<dyn Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static>;

pub const BAR_HEIGHT: f32 = 40.0;
pub const PROGRESS_HEIGHT: f32 = 3.0;
pub const SPINNER_PERIOD_MS: u64 = 900;

pub struct StatusBarProps
{
    pub theme: Theme,
    pub summary: Option<SharedString>,
    pub clear_label: SharedString,
    pub settings_open: bool,
    pub running: bool,
    pub on_toggle_settings: StatusBarCallback,
    pub on_clear: StatusBarCallback,
}

pub fn render_status_bar(props: StatusBarProps) -> AnyElement
{
    let theme = &props.theme;
    let gear_color = if props.settings_open { theme.action } else { theme.text_secondary };
    let gear = div().id("settings-gear").flex().items_center().justify_center().size(px(28.0)).rounded(px(6.0)).cursor_pointer().text_color(gear_color.to_hsla()).hover({
        let hover = theme.text.to_hsla();
        let surface = theme.surface.to_hsla();
        move |style| style.text_color(hover).bg(surface)
    }).child(gpui::svg().data(ICON_GEAR.as_bytes()).size(px(17.0))).on_click(props.on_toggle_settings);
    let mut bar = div().h(px(BAR_HEIGHT)).flex_none().flex().flex_row().items_center().gap(px(10.0)).px(px(12.0)).bg(theme.background.to_hsla()).font_family(FONT_FAMILY).child(gear);
    if props.running
    {
        let spinner = gpui::svg().data(crate::assets::ICON_SPINNER.as_bytes()).size(px(14.0)).text_color(theme.action.to_hsla()).with_animation("status-spinner", Animation::new(Duration::from_millis(SPINNER_PERIOD_MS)).repeat(), |svg, delta| svg.with_transformation(gpui::Transformation::rotate(gpui::Radians(std::f32::consts::TAU * delta))));
        bar = bar.child(div().flex().items_center().justify_center().size(px(18.0)).child(spinner));
    }
    if let Some(summary) = props.summary
    {
        bar = bar.child(div().flex().items_center().gap(px(6.0)).child(gpui::svg().data(ICON_FILE_CHECK.as_bytes()).size(px(13.0)).text_color(theme.text_faint.to_hsla())).child(div().flex_1().text_size(px(12.0)).text_color(theme.text_secondary.to_hsla()).child(summary)));
        let clear_hover: Hsla = theme.text.to_hsla();
        let surface_hover = theme.surface.to_hsla();
        bar = bar.child(div().id("clear-button").px(px(8.0)).py(px(4.0)).rounded(px(6.0)).cursor_pointer().text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).text_color(theme.action.to_hsla()).hover(move |style| style.bg(surface_hover).text_color(clear_hover)).child(props.clear_label).on_click(props.on_clear));
    }
    else
    {
        let hint_color = theme.text_faint.to_hsla();
        bar = bar.child(div().flex_1().flex().flex_row().items_center().gap(px(6.0)).child(gpui::svg().data(ICON_SHIELD.as_bytes()).size(px(13.0)).text_color(hint_color)).child(div().text_size(px(12.0)).text_color(hint_color).child(version_hint())));
    }
    let _ = theme.border;
    let _ = ICON_CLOCK;
    let mut container = div().flex_none().flex().flex_col().child(div().h(px(1.0)).w_full().bg(theme.border.to_hsla())).child(bar);
    if props.running
    {
        let track = theme.surface.to_hsla();
        let fill = theme.action.to_hsla();
        let sweep = Animation::new(Duration::from_millis(1100)).repeat().with_easing(gpui::ease_in_out);
        let line = div().h(px(PROGRESS_HEIGHT)).w_full().bg(track).child(div().h_full().w(px(120.0)).rounded(px(PROGRESS_HEIGHT)).bg(fill).with_animation("status-progress-sweep", sweep, move |element, delta| element.left(px(-120.0 + 1400.0 * delta))).map_element(|element| div().relative().h_full().w_full().child(element)));
        container = container.child(line);
    }
    container.into_any_element()
}

fn version_hint() -> SharedString
{
    SharedString::from("Metaclean")
}
