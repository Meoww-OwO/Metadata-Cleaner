use crate::assets::{icon, FONT_FAMILY, ICON_CHECK, ICON_ERROR};
use crate::theme::Theme;
use gpui::{div, px, Animation, AnimationExt, AnyElement, FontWeight, IntoElement, ParentElement, SharedString, Styled};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ToastKind
{
    #[default]
    Info,
    Success,
    Error,
}

pub const TOAST_ANIMATION_MS: u64 = 180;
pub const TOAST_BOTTOM_OFFSET: f32 = 54.0;
pub const TOAST_RISE: f32 = 10.0;

pub fn render_toast(theme: &Theme, message: Option<SharedString>, kind: ToastKind, serial: u64) -> Option<AnyElement>
{
    let message = message?;
    if message.is_empty()
    {
        return None;
    }
    let (background, foreground, icon_data) = match kind
    {
        ToastKind::Success => (theme.action.to_hsla(), theme.action_label.to_hsla(), Some(ICON_CHECK)),
        ToastKind::Error => (theme.error.to_hsla(), theme.action_label.to_hsla(), Some(ICON_ERROR)),
        ToastKind::Info => {
            if theme.is_dark()
            {
                (theme.surface_hover.to_hsla(), theme.text.to_hsla(), None)
            }
            else
            {
                (theme.text.to_hsla(), theme.background.to_hsla(), None)
            }
        }
    };
    let mut content = div().flex().flex_row().items_center().gap(px(7.0)).px(px(14.0)).py(px(8.0)).rounded(px(10.0)).bg(background).text_color(foreground).font_family(FONT_FAMILY).text_size(px(12.0)).font_weight(FontWeight::MEDIUM);
    if let Some(icon_data) = icon_data
    {
        content = content.child(icon(icon_data, 13.0, foreground));
    }
    content = content.child(message);
    let animation = Animation::new(Duration::from_millis(TOAST_ANIMATION_MS)).with_easing(gpui::ease_out_quint());
    let toast = div().px(px(16.0)).py(px(6.0)).rounded(px(10.0)).child(content).with_animation(SharedString::from(format!("toast-entry-{}", serial)), animation, |element, delta| element.opacity(delta).mt(px(TOAST_RISE * (1.0 - delta))));
    Some(div().absolute().bottom(px(TOAST_BOTTOM_OFFSET)).left(px(0.0)).right(px(0.0)).flex().justify_center().child(toast).into_any_element())
}
