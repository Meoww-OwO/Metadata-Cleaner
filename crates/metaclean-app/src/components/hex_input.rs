use crate::assets::{FONT_FAMILY};
use crate::theme::Theme;
use gpui::{
    div, point, px, relative, App, AppContext, Bounds, Context, Element, ElementId, ElementInputHandler, EntityInputHandler,
    FocusHandle, Focusable, GlobalElementId, Hsla, InspectorElementId, InteractiveElement, IntoElement, LayoutId, ParentElement,
    Pixels, Render, SharedString, Style, Styled, TextAlign, TextRun, UnderlineStyle, UTF16Selection,
    Window, actions, fill, size,
};
use std::ops::Range;

actions!(hex_field, [Backspace, Delete, Left, Right, SelectLeft, SelectRight, SelectAll, Home, End, Paste, Cut, Copy]);

pub const HEX_FIELD_MAX_LEN: usize = 7;
pub const HEX_FIELD_HEIGHT: f32 = 30.0;
pub const HEX_FIELD_PADDING_X: f32 = 8.0;
pub const HEX_FIELD_FONT_SIZE: f32 = 12.0;
const CURSOR_WIDTH: f32 = 1.5;
const SELECTION_ALPHA: f32 = 0.28;
pub type HexChangeCallback = Box<dyn Fn(SharedString, &mut Window, &mut App) + 'static>;

pub struct HexFieldProps
{
    pub theme: Theme,
    pub placeholder: SharedString,
    pub invalid: bool,
}

pub struct HexField
{
    focus_handle: FocusHandle,
    content: SharedString,
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    invalid: bool,
    placeholder: SharedString,
    theme: Theme,
    on_change: Option<HexChangeCallback>,
}

impl HexField
{
    pub fn new(theme: Theme, placeholder: SharedString, invalid: bool, cx: &mut Context<Self>) -> Self
    {
        Self {
            focus_handle: cx.focus_handle(),
            content: SharedString::default(),
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            invalid,
            placeholder,
            theme,
            on_change: None,
        }
    }

    pub fn content(&self) -> &str
    {
        &self.content
    }

    pub fn set_on_change(&mut self, callback: impl Fn(SharedString, &mut Window, &mut App) + 'static)
    {
        self.on_change = Some(Box::new(callback));
    }

    fn notify_change(&self, window: &mut Window, cx: &mut Context<Self>)
    {
        if let Some(callback) = self.on_change.as_ref()
        {
            callback(self.content.clone(), window, cx);
        }
    }

    pub fn set_content(&mut self, value: impl Into<SharedString>, cx: &mut Context<Self>)
    {
        let value = value.into();
        if !is_valid_content(&value)
        {
            return;
        }
        self.content = value;
        self.selected_range = self.content.len()..self.content.len();
        self.selection_reversed = false;
        self.marked_range = None;
        cx.notify();
    }

    pub fn set_theme(&mut self, theme: Theme, invalid: bool)
    {
        self.theme = theme;
        self.invalid = invalid;
    }

    pub fn set_placeholder(&mut self, placeholder: SharedString)
    {
        self.placeholder = placeholder;
    }

    pub fn select_all(&mut self, window: &mut Window, cx: &mut Context<Self>)
    {
        self.selected_range = 0..self.content.len();
        self.selection_reversed = false;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn cursor_offset(&self) -> usize
    {
        if self.selection_reversed { self.selected_range.start } else { self.selected_range.end }
    }

    fn offset_from_utf16(&self, offset: usize) -> usize
    {
        let mut utf8_offset = 0;
        let mut utf16_count = 0;
        for ch in self.content.chars()
        {
            if utf16_count >= offset
            {
                break;
            }
            utf16_count += ch.len_utf16();
            utf8_offset += ch.len_utf8();
        }
        utf8_offset
    }

    fn offset_to_utf16(&self, offset: usize) -> usize
    {
        let mut utf16_offset = 0;
        let mut utf8_count = 0;
        for ch in self.content.chars()
        {
            if utf8_count >= offset
            {
                break;
            }
            utf8_count += ch.len_utf8();
            utf16_offset += ch.len_utf16();
        }
        utf16_offset
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize>
    {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    fn range_from_utf16(&self, range_utf16: &Range<usize>) -> Range<usize>
    {
        self.offset_from_utf16(range_utf16.start)..self.offset_from_utf16(range_utf16.end)
    }

    fn previous_boundary(&self, offset: usize) -> usize
    {
        self.content.char_indices().rev().find_map(|(index, _)| (index < offset).then_some(index)).unwrap_or(0)
    }

    fn next_boundary(&self, offset: usize) -> usize
    {
        self.content.char_indices().find_map(|(index, _)| (index > offset).then_some(index)).unwrap_or(self.content.len())
    }

    fn move_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>)
    {
        self.selected_range = offset..offset;
        self.selection_reversed = false;
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn select_to(&mut self, offset: usize, window: &Window, cx: &mut Context<Self>)
    {
        if self.selection_reversed
        {
            self.selected_range.start = offset;
        }
        else
        {
            self.selected_range.end = offset;
        }
        if self.selected_range.end < self.selected_range.start
        {
            self.selection_reversed = !self.selection_reversed;
            self.selected_range = self.selected_range.end..self.selected_range.start;
        }
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    pub fn focus_in(&mut self, window: &mut Window, cx: &mut Context<Self>)
    {
        window.focus(&self.focus_handle, cx);
        self.selected_range = 0..self.content.len();
        window.notify_text_selection_changed(&self.focus_handle);
        cx.notify();
    }

    fn backspace_action(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>)
    {
        if self.selected_range.is_empty()
        {
            let previous = self.previous_boundary(self.cursor_offset());
            if self.cursor_offset() == previous
            {
                window.play_system_bell();
                return;
            }
            self.select_to(previous, window, cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn delete_action(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>)
    {
        if self.selected_range.is_empty()
        {
            let next = self.next_boundary(self.cursor_offset());
            if self.cursor_offset() == next
            {
                window.play_system_bell();
                return;
            }
            self.select_to(next, window, cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn left_action(&mut self, _: &Left, window: &mut Window, cx: &mut Context<Self>)
    {
        if self.selected_range.is_empty()
        {
            let previous = self.previous_boundary(self.cursor_offset());
            self.move_to(previous, window, cx);
        }
        else
        {
            let start = self.selected_range.start;
            self.move_to(start, window, cx);
        }
    }

    fn right_action(&mut self, _: &Right, window: &mut Window, cx: &mut Context<Self>)
    {
        if self.selected_range.is_empty()
        {
            let next = self.next_boundary(self.selected_range.end);
            self.move_to(next, window, cx);
        }
        else
        {
            let end = self.selected_range.end;
            self.move_to(end, window, cx);
        }
    }

    fn select_left_action(&mut self, _: &SelectLeft, window: &mut Window, cx: &mut Context<Self>)
    {
        let previous = self.previous_boundary(self.cursor_offset());
        self.select_to(previous, window, cx);
    }

    fn select_right_action(&mut self, _: &SelectRight, window: &mut Window, cx: &mut Context<Self>)
    {
        let next = self.next_boundary(self.cursor_offset());
        self.select_to(next, window, cx);
    }

    fn select_all_action(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>)
    {
        self.select_all(window, cx);
    }

    fn home_action(&mut self, _: &Home, window: &mut Window, cx: &mut Context<Self>)
    {
        self.move_to(0, window, cx);
    }

    fn end_action(&mut self, _: &End, window: &mut Window, cx: &mut Context<Self>)
    {
        let end = self.content.len();
        self.move_to(end, window, cx);
    }

    fn paste_action(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>)
    {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text())
        {
            let cleaned = text.replace(['\n', '\r'], "");
            self.replace_text_in_range(None, &cleaned, window, cx);
        }
    }

    fn copy_action(&mut self, _: &Copy, _window: &mut Window, cx: &mut Context<Self>)
    {
        if !self.selected_range.is_empty()
        {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(self.content[self.selected_range.clone()].to_string()));
        }
    }

    fn cut_action(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>)
    {
        if !self.selected_range.is_empty()
        {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(self.content[self.selected_range.clone()].to_string()));
            self.replace_text_in_range(None, "", window, cx);
        }
    }
}

fn is_allowed_char(ch: char) -> bool
{
    ch == '#' || ch.is_ascii_hexdigit()
}

pub fn apply_hex_edit(current: &str, range: Range<usize>, inserted: &str) -> (String, usize)
{
    let start = range.start.min(current.len());
    let end = range.end.clamp(start, current.len());
    let filtered: String = inserted.chars().filter(|ch| is_allowed_char(*ch)).collect();
    let mut candidate = String::with_capacity(current.len() + filtered.len());
    candidate.push_str(&current[..start]);
    candidate.push_str(&filtered);
    candidate.push_str(&current[end..]);
    if candidate.len() > HEX_FIELD_MAX_LEN
    {
        candidate.truncate(HEX_FIELD_MAX_LEN);
    }
    let cursor = (start + filtered.len()).min(candidate.len());
    (candidate, cursor)
}

pub fn is_valid_content(value: &str) -> bool
{
    value.chars().all(is_allowed_char)
}

pub fn content_changed(previous: &str, next: &str) -> bool
{
    previous != next
}

impl Focusable for HexField
{
    fn focus_handle(&self, _cx: &App) -> FocusHandle
    {
        self.focus_handle.clone()
    }
}

impl EntityInputHandler for HexField
{
    fn text_for_range(&mut self, range_utf16: Range<usize>, actual_range: &mut Option<Range<usize>>, _window: &mut Window, _cx: &mut Context<Self>) -> Option<String>
    {
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        Some(self.content[range].to_string())
    }

    fn selected_text_range(&mut self, _ignore_disabled_input: bool, _window: &mut Window, _cx: &mut Context<Self>) -> Option<UTF16Selection>
    {
        Some(UTF16Selection { range: self.range_to_utf16(&self.selected_range), reversed: self.selection_reversed })
    }

    fn marked_text_range(&self, _window: &mut Window, _cx: &mut Context<Self>) -> Option<Range<usize>>
    {
        self.marked_range.as_ref().map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>)
    {
        self.marked_range = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_text_in_range(&mut self, range_utf16: Option<Range<usize>>, new_text: &str, window: &mut Window, cx: &mut Context<Self>)
    {
        let range = range_utf16.as_ref().map(|value| self.range_from_utf16(value)).or(self.marked_range.clone()).unwrap_or(self.selected_range.clone());
        let previous = self.content.clone();
        let (content, cursor) = apply_hex_edit(&self.content, range, new_text);
        let changed = content_changed(&previous, &content);
        self.content = content.into();
        self.selected_range = cursor..cursor;
        self.selection_reversed = false;
        self.marked_range.take();
        window.notify_text_input_changed(&self.focus_handle);
        if changed
        {
            self.notify_change(window, cx);
        }
        cx.notify();
    }

    fn replace_and_mark_text_in_range(&mut self, range_utf16: Option<Range<usize>>, new_text: &str, new_selected_range_utf16: Option<Range<usize>>, window: &mut Window, cx: &mut Context<Self>)
    {
        self.replace_text_in_range(range_utf16, new_text, window, cx);
        if !new_text.is_empty()
        {
            let start = self.selected_range.end.saturating_sub(new_text.len());
            self.marked_range = Some(start..self.selected_range.end);
        }
        if let Some(selected) = new_selected_range_utf16
        {
            self.selected_range = self.range_from_utf16(&selected);
        }
    }

    fn bounds_for_range(&mut self, _range_utf16: Range<usize>, bounds: Bounds<Pixels>, _window: &mut Window, _cx: &mut Context<Self>) -> Option<Bounds<Pixels>>
    {
        Some(bounds)
    }

    fn character_index_for_point(&mut self, _point: gpui::Point<Pixels>, _window: &mut Window, _cx: &mut Context<Self>) -> Option<usize>
    {
        Some(self.offset_to_utf16(self.content.len()))
    }
}

pub struct HexFieldElement
{
    field: gpui::Entity<HexField>,
}

pub struct HexFieldPrepaint
{
    line: Option<gpui::ShapedLine>,
    cursor: Option<gpui::PaintQuad>,
    selection: Option<gpui::PaintQuad>,
}

impl Render for HexField
{
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement
    {
        let theme = self.theme.clone();
        let border = if self.invalid { theme.error.to_hsla() } else { theme.border.to_hsla() };
        let focused = self.focus_handle.is_focused(_window);
        let border = if focused && !self.invalid { theme.action.to_hsla() } else { border };
        div()
            .id("hex-field")
            .key_context("HexField")
            .track_focus(&self.focus_handle)
            .flex()
            .items_center()
            .h(px(HEX_FIELD_HEIGHT))
            .w_full()
            .px(px(HEX_FIELD_PADDING_X))
            .rounded(px(8.0))
            .bg(theme.surface.to_hsla())
            .border_1()
            .border_color(border)
            .text_color(if self.invalid { theme.error.to_hsla() } else { theme.text.to_hsla() })
            .text_size(px(HEX_FIELD_FONT_SIZE))
            .font_family(FONT_FAMILY)
            .cursor_text()
            .on_mouse_down(gpui::MouseButton::Left, cx.listener(|this, _event: &gpui::MouseDownEvent, window, cx| this.focus_in(window, cx)))
            .on_action(cx.listener(Self::backspace_action))
            .on_action(cx.listener(Self::delete_action))
            .on_action(cx.listener(Self::left_action))
            .on_action(cx.listener(Self::right_action))
            .on_action(cx.listener(Self::select_left_action))
            .on_action(cx.listener(Self::select_right_action))
            .on_action(cx.listener(Self::select_all_action))
            .on_action(cx.listener(Self::home_action))
            .on_action(cx.listener(Self::end_action))
            .on_action(cx.listener(Self::paste_action))
            .on_action(cx.listener(Self::cut_action))
            .on_action(cx.listener(Self::copy_action))
            .child(HexFieldElement { field: cx.entity() })
    }
}

impl Element for HexFieldElement
{
    type RequestLayoutState = ();
    type PrepaintState = HexFieldPrepaint;

    fn id(&self) -> Option<ElementId>
    {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>>
    {
        None
    }

    fn request_layout(&mut self, _id: Option<&GlobalElementId>, _inspector_id: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, Self::RequestLayoutState)
    {
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(&mut self, _id: Option<&GlobalElementId>, _inspector_id: Option<&InspectorElementId>, bounds: Bounds<Pixels>, _request_layout: &mut Self::RequestLayoutState, window: &mut Window, cx: &mut App) -> Self::PrepaintState
    {
        let field = self.field.read(cx);
        let content = field.content.clone();
        let selected_range = field.selected_range.clone();
        let cursor = field.cursor_offset();
        let style = window.text_style();
        let (display_text, text_color) = if content.is_empty()
        {
            (field.placeholder.clone(), field.theme.text_faint.to_hsla())
        }
        else
        {
            (content, style.color)
        };
        let run = TextRun {
            len: display_text.len(),
            font: style.font(),
            color: text_color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let runs = if let Some(marked_range) = field.marked_range.as_ref()
        {
            vec![
                TextRun { len: marked_range.start, ..run.clone() },
                TextRun { len: marked_range.end - marked_range.start, underline: Some(UnderlineStyle { color: Some(run.color), thickness: px(1.0), wavy: false }), ..run.clone() },
                TextRun { len: display_text.len() - marked_range.end, ..run },
            ]
            .into_iter()
            .filter(|run| run.len > 0)
            .collect()
        }
        else
        {
            vec![run]
        };
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line = window.text_system().shape_line(display_text, font_size, &runs, None);
        let cursor_pos = line.x_for_index(cursor.min(field.content.len()));
        let selection_color: Hsla = field.theme.action.with_alpha(SELECTION_ALPHA);
        let (selection, cursor_quad) = if selected_range.is_empty() || field.content.is_empty()
        {
            (
                None,
                Some(fill(Bounds::new(point(bounds.left() + cursor_pos, bounds.top() + px(3.0)), size(px(CURSOR_WIDTH), bounds.bottom() - bounds.top() - px(6.0))), field.theme.action.to_hsla())),
            )
        }
        else
        {
            let start = line.x_for_index(selected_range.start.min(field.content.len()));
            let end = line.x_for_index(selected_range.end.min(field.content.len()));
            (
                Some(fill(Bounds::from_corners(point(bounds.left() + start, bounds.top()), point(bounds.left() + end, bounds.bottom())), selection_color)),
                None,
            )
        };
        HexFieldPrepaint { line: Some(line), cursor: cursor_quad, selection }
    }

    fn paint(&mut self, _id: Option<&GlobalElementId>, _inspector_id: Option<&InspectorElementId>, bounds: Bounds<Pixels>, _request_layout: &mut Self::RequestLayoutState, prepaint: &mut Self::PrepaintState, window: &mut Window, cx: &mut App)
    {
        let focus_handle = self.field.read(cx).focus_handle.clone();
        window.handle_input(&focus_handle, ElementInputHandler::new(bounds, self.field.clone()), cx);
        if let Some(selection) = prepaint.selection.take()
        {
            window.paint_quad(selection);
        }
        let line = prepaint.line.take().unwrap();
        let _ = line.paint(bounds.origin, window.line_height(), TextAlign::Left, None, window, cx);
        if focus_handle.is_focused(window)
            && let Some(cursor) = prepaint.cursor.take()
        {
            window.paint_quad(cursor);
        }
    }
}

pub fn hex_field_entity(theme: Theme, placeholder: SharedString, invalid: bool, cx: &mut App) -> gpui::Entity<HexField>
{
    cx.new(|cx| HexField::new(theme, placeholder, invalid, cx))
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn filters_disallowed_characters()
    {
        let (content, cursor) = apply_hex_edit("", 0..0, "#ab z!");
        assert_eq!(content, "#ab");
        assert_eq!(cursor, 3);
    }

    #[test]
    fn rejects_oversized_content()
    {
        let (content, cursor) = apply_hex_edit("", 0..0, "#007AFFFF");
        assert_eq!(content, "#007AFF");
        assert_eq!(cursor, HEX_FIELD_MAX_LEN);
    }

    #[test]
    fn replaces_selected_range_and_keeps_suffix()
    {
        let (content, cursor) = apply_hex_edit("#12AFF", 1..3, "34");
        assert_eq!(content, "#34AFF");
        assert_eq!(cursor, 3);
    }

    #[test]
    fn clamps_out_of_range_selection()
    {
        let (content, cursor) = apply_hex_edit("#abc", 2..99, "0");
        assert_eq!(content, "#a0");
        assert_eq!(cursor, 3);
    }

    #[test]
    fn validates_allowed_content()
    {
        assert!(is_valid_content("#007AFF"));
        assert!(is_valid_content(""));
        assert!(!is_valid_content("#007AGF"));
        assert!(!is_valid_content("blue"));
    }

    #[test]
    fn detects_content_changes()
    {
        assert!(!content_changed("#007AFF", "#007AFF"));
        assert!(content_changed("#007AFF", "#007AFFF"));
    }
}
