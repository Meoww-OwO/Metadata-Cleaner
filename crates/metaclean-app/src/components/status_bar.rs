use crate::assets::{FONT_FAMILY, ICON_GEAR};
use crate::theme::Theme;
use gpui::{div, px, AnyElement, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled};

pub struct StatusBarProps
{
    pub theme: Theme,
    pub summary: Option<SharedString>,
    pub clear_label: SharedString,
    pub settings_open: bool,
    pub on_toggle_settings: Box<dyn Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static>,
    pub on_clear: Box<dyn Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static>,
}

pub fn render_status_bar(props: StatusBarProps) -> AnyElement
{
    let theme = &props.theme;
    let gear_color = if props.settings_open { theme.action } else { theme.text_secondary };
    let gear = div().id("settings-gear").flex().items_center().justify_center().size(px(28.0)).rounded(px(6.0)).cursor_pointer().text_color(gear_color.to_hsla()).hover({
        let hover = theme.text.to_hsla();
        move |style| style.text_color(hover)
    }).child(gpui::svg().data(ICON_GEAR.as_bytes()).size(px(17.0))).on_click(props.on_toggle_settings);
    let mut bar = div().h(px(38.0)).flex_none().flex().flex_row().items_center().gap(px(12.0)).px(px(12.0)).bg(theme.background.to_hsla()).border_t_1().border_color(theme.border.to_hsla()).font_family(FONT_FAMILY).child(gear);
    if let Some(summary) = props.summary
    {
        bar = bar.child(div().flex_1().text_size(px(12.0)).text_color(theme.text_secondary.to_hsla()).child(summary));
        let clear_hover: Hsla = theme.text.to_hsla();
        bar = bar.child(div().id("clear-button").px(px(8.0)).py(px(4.0)).rounded(px(6.0)).cursor_pointer().text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).text_color(theme.action.to_hsla()).hover(move |style| style.bg(theme.surface.to_hsla()).text_color(clear_hover)).child(props.clear_label).on_click(props.on_clear));
    }
    else
    {
        bar = bar.child(div().flex_1());
    }
    bar.into_any_element()
}
