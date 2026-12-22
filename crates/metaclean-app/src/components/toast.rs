use crate::assets::FONT_FAMILY;
use crate::theme::Theme;
use gpui::{div, px, AnyElement, FontWeight, IntoElement, ParentElement, SharedString, Styled};

pub fn render_toast(theme: &Theme, message: Option<SharedString>) -> Option<AnyElement>
{
    let message = message?;
    let background = if theme.is_dark() { theme.surface_hover.to_hsla() } else { theme.text.to_hsla() };
    let foreground = if theme.is_dark() { theme.text.to_hsla() } else { theme.background.to_hsla() };
    Some(
        div()
            .absolute()
            .bottom(px(54.0))
            .left(px(0.0))
            .right(px(0.0))
            .flex()
            .justify_center()
            .child(div().px(px(14.0)).py(px(8.0)).rounded(px(8.0)).bg(background).text_color(foreground).font_family(FONT_FAMILY).text_size(px(12.0)).font_weight(FontWeight::MEDIUM).child(message))
            .into_any_element(),
    )
}
