use crate::assets::{icon as icon_el_fn, BRAND_MARK_SVG, FONT_FAMILY, ICON_FILES, ICON_FOLDER};
use crate::theme::Theme;
use gpui::{div, px, Animation, AnimationExt, AnyElement, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled};
use std::time::Duration;

pub type ClickHandler = Box<dyn Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static>;

pub const MARK_SIZE: f32 = 72.0;
pub const MARK_BREATH_MS: u64 = 2600;
pub const MARK_BREATH_DELTA: f32 = 4.0;

pub struct EmptyStateProps
{
    pub theme: Theme,
    pub title: SharedString,
    pub subtitle: SharedString,
    pub drop_active: bool,
    pub choose_files_label: SharedString,
    pub choose_folder_label: SharedString,
    pub output_mode: Option<SharedString>,
    pub on_choose_files: ClickHandler,
    pub on_choose_folder: ClickHandler,
}

pub fn render_empty_state(props: EmptyStateProps) -> AnyElement
{
    let theme = &props.theme;
    let mark_color = if props.drop_active { theme.action.to_hsla() } else { theme.accent.to_hsla() };
    let mark = gpui::svg().data(BRAND_MARK_SVG.as_bytes()).size(px(MARK_SIZE)).text_color(mark_color);
    let breathe = Animation::new(Duration::from_millis(MARK_BREATH_MS)).repeat().with_easing(gpui::bounce(gpui::ease_in_out));
    let mark_wrapped = div().with_animation("empty-brand-breath", breathe, |element, delta| element.mt(px(-MARK_BREATH_DELTA * delta)));
    let title = div().text_size(px(22.0)).font_weight(FontWeight::SEMIBOLD).text_color(theme.text.to_hsla()).child(props.title.clone());
    let subtitle = div().text_size(px(14.0)).text_color(if props.drop_active { theme.action.to_hsla() } else { theme.text_secondary.to_hsla() }).child(props.subtitle.clone());
    let choose_files = button_primary(theme, props.choose_files_label.clone(), ICON_FILES, props.on_choose_files);
    let choose_folder = button_secondary(theme, props.choose_folder_label.clone(), ICON_FOLDER, props.on_choose_folder);
    let buttons = div().flex().flex_row().items_center().justify_center().gap(px(10.0)).mt(px(8.0)).child(choose_files).child(choose_folder);
    let mut column = div().flex().flex_col().items_center().justify_center().gap(px(10.0)).max_w(px(480.0)).child(mark_wrapped.child(mark)).child(title).child(subtitle).child(buttons);
    if let Some(mode_text) = props.output_mode
    {
        column = column.child(div().text_size(px(13.0)).text_color(theme.text_secondary.to_hsla()).mt(px(2.0)).child(mode_text));
    }
    let mut container = div().size_full().flex().flex_col().items_center().justify_center().px(px(24.0)).py(px(32.0));
    if props.drop_active
    {
        container = container.bg(theme.surface.to_hsla());
    }
    container.child(column).into_any_element()
}

fn base_button(label: SharedString, icon: &'static str, color: Hsla, on_click: ClickHandler) -> gpui::Stateful<gpui::Div>
{
    let icon_el = icon_el_fn(icon, 16.0, color);
    div().id(SharedString::from(format!("button-{}-{}", label, icon.len()))).flex().flex_row().items_center().justify_center().gap(px(8.0)).h(px(40.0)).px(px(18.0)).rounded(px(10.0)).cursor_pointer().font_family(FONT_FAMILY).text_size(px(14.0)).font_weight(FontWeight::SEMIBOLD).child(icon_el).child(label.clone()).on_click(on_click)
}

fn button_primary(theme: &Theme, label: SharedString, icon: &'static str, on_click: ClickHandler) -> gpui::Stateful<gpui::Div>
{
    let hover_bg: Hsla = theme.action_hover.to_hsla();
    base_button(label, icon, theme.action_label.to_hsla(), on_click).bg(theme.action.to_hsla()).text_color(theme.action_label.to_hsla()).border_1().border_color(theme.action.to_hsla()).hover(move |style| style.bg(hover_bg))
}

fn button_secondary(theme: &Theme, label: SharedString, icon: &'static str, on_click: ClickHandler) -> gpui::Stateful<gpui::Div>
{
    let hover_bg: Hsla = theme.surface_hover.to_hsla();
    base_button(label, icon, theme.text.to_hsla(), on_click).bg(theme.surface.to_hsla()).text_color(theme.text.to_hsla()).border_1().border_color(theme.border.to_hsla()).hover(move |style| style.bg(hover_bg))
}
