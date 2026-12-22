use crate::theme::Theme;
use gpui::{div, fill, px, AnyElement, Bounds, InteractiveElement, IntoElement, ListState, MouseButton, ParentElement, Pixels, Styled};
use std::cell::RefCell;
use std::rc::Rc;

pub type ScrollBarCallback = Box<dyn Fn(f32, &mut gpui::Window, &mut gpui::App) + 'static>;

pub const WIDTH: f32 = 10.0;
pub const TRACK_WIDTH: f32 = 4.0;
pub const MIN_THUMB_HEIGHT: f32 = 28.0;

pub struct ScrollBarProps
{
    pub theme: Theme,
    pub list_state: ListState,
    pub on_scroll: ScrollBarCallback,
}

pub fn thumb_height(viewport_height: f32, thumb_fraction: f32) -> f32
{
    (viewport_height * thumb_fraction.clamp(0.0, 1.0)).max(MIN_THUMB_HEIGHT).min(viewport_height.max(MIN_THUMB_HEIGHT))
}

pub fn scroll_metrics(list_state: &ListState) -> (f32, f32, f32)
{
    let max = f32::from(list_state.max_offset_for_scrollbar().y);
    let offset = f32::from(-list_state.scroll_px_offset_for_scrollbar().y);
    let viewport = f32::from(list_state.viewport_bounds().size.height);
    let ratio = if max > 0.0 { (offset / max).clamp(0.0, 1.0) } else { 0.0 };
    let fraction = if viewport > 0.0 { (viewport / (viewport + max)).clamp(0.0, 1.0) } else { 1.0 };
    (ratio, fraction, viewport)
}

pub fn scroll_ratio_at(position_y: f32, bounds: Bounds<Pixels>, thumb_fraction: f32) -> f32
{
    let viewport_height = f32::from(bounds.size.height);
    let height = thumb_height(viewport_height, thumb_fraction);
    let travel = (viewport_height - height).max(1.0);
    let local = position_y - f32::from(bounds.origin.y) - height / 2.0;
    (local / travel).clamp(0.0, 1.0)
}

pub fn render_scroll_bar(props: ScrollBarProps) -> AnyElement
{
    let theme = props.theme.clone();
    let area = Rc::new(RefCell::new(Bounds::default()));
    let list_for_paint = props.list_state.clone();
    let area_for_paint = area.clone();
    let theme_for_paint = theme.clone();
    let paint_bar = gpui::canvas(
        move |bounds, _window, _cx| {
            *area_for_paint.borrow_mut() = bounds;
            bounds
        },
        move |bounds, _state, window, _cx| {
            let (ratio, fraction, _viewport) = scroll_metrics(&list_for_paint);
            if f32::from(list_for_paint.max_offset_for_scrollbar().y) <= 0.5
            {
                return;
            }
            let width = f32::from(bounds.size.width);
            let height = f32::from(bounds.size.height);
            let track_x = bounds.origin.x + px((width - TRACK_WIDTH) / 2.0);
            let track_bounds = Bounds::new(gpui::point(track_x, bounds.origin.y), gpui::size(px(TRACK_WIDTH), px(height)));
            window.paint_quad(fill(track_bounds, theme_for_paint.surface.to_hsla()).corner_radii(px(TRACK_WIDTH / 2.0)));
            let height_px = thumb_height(height, fraction);
            let travel = (height - height_px).max(0.0);
            let thumb_y = bounds.origin.y + px(travel * ratio);
            let thumb_bounds = Bounds::new(gpui::point(track_x, thumb_y), gpui::size(px(TRACK_WIDTH), px(height_px)));
            window.paint_quad(fill(thumb_bounds, theme_for_paint.text_faint.to_hsla()).corner_radii(px(TRACK_WIDTH / 2.0)));
        },
    ).size_full();
    let on_scroll = Rc::new(props.on_scroll);
    let down_handler = on_scroll.clone();
    let down_area = area.clone();
    let down_list = props.list_state.clone();
    let move_handler = on_scroll.clone();
    let move_area = area.clone();
    let move_list = props.list_state.clone();
    div()
        .id("scroll-bar")
        .absolute()
        .top(px(0.0))
        .right(px(0.0))
        .bottom(px(0.0))
        .w(px(WIDTH))
        .h_full()
        .cursor_pointer()
        .occlude()
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            let bounds = *down_area.borrow();
            let (_, fraction, _) = scroll_metrics(&down_list);
            let value = scroll_ratio_at(f32::from(event.position.y), bounds, fraction);
            apply_scroll(&down_list, value);
            down_handler(value, window, cx);
        })
        .on_mouse_move(move |event, window, cx| {
            if event.pressed_button == Some(MouseButton::Left)
            {
                let bounds = *move_area.borrow();
                let (_, fraction, _) = scroll_metrics(&move_list);
                let value = scroll_ratio_at(f32::from(event.position.y), bounds, fraction);
                apply_scroll(&move_list, value);
                move_handler(value, window, cx);
            }
        })
        .child(paint_bar)
        .into_any_element()
}

pub fn apply_scroll(list_state: &ListState, ratio: f32)
{
    let max = f32::from(list_state.max_offset_for_scrollbar().y);
    let target = -max * ratio.clamp(0.0, 1.0);
    list_state.scrollbar_drag_started();
    list_state.set_offset_from_scrollbar(gpui::point(px(0.0), px(target)));
    list_state.scrollbar_drag_ended();
}

#[cfg(test)]
mod tests
{
    use super::*;
    use gpui::{point, size};

    fn bounds(height: f32) -> Bounds<Pixels>
    {
        Bounds::new(point(px(0.0), px(0.0)), size(px(WIDTH), px(height)))
    }

    #[test]
    fn thumb_height_respects_fraction_and_minimum()
    {
        assert_eq!(thumb_height(400.0, 0.5), 200.0);
        assert_eq!(thumb_height(400.0, 0.01), MIN_THUMB_HEIGHT);
        assert_eq!(thumb_height(400.0, 1.0), 400.0);
    }

    #[test]
    fn new_scroll_ratio_maps_position_within_thumb_travel()
    {
        let full = bounds(400.0);
        let fraction = 0.5;
        assert!((scroll_ratio_at(100.0, full, fraction) - 0.0).abs() < 1e-4);
        assert!((scroll_ratio_at(200.0, full, fraction) - 0.5).abs() < 1e-4);
        assert!((scroll_ratio_at(300.0, full, fraction) - 1.0).abs() < 1e-4);
    }

    #[test]
    fn new_scroll_ratio_clamps_outside_track()
    {
        let full = bounds(400.0);
        assert_eq!(scroll_ratio_at(-50.0, full, 0.5), 0.0);
        assert_eq!(scroll_ratio_at(900.0, full, 0.5), 1.0);
    }

    #[test]
    fn full_thumb_does_not_divide_by_zero()
    {
        let full = bounds(400.0);
        let value = scroll_ratio_at(200.0, full, 1.0);
        assert!((0.0..=1.0).contains(&value));
    }
}
