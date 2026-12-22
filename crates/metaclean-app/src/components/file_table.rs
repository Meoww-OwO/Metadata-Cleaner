use crate::assets::{FONT_FAMILY, ICON_ARROW_DOWN, ICON_ARROW_UP, ICON_CHECK, ICON_CHEVRON_DOWN, ICON_CHEVRON_RIGHT, ICON_COPY, ICON_DOT, ICON_ERROR, ICON_REVEAL};
use crate::rows::{format_file_size, sanitize_display_name, FileRow, SortKey, SortState};
use crate::theme::Theme;
use gpui::{div, px, AnyElement, FontWeight, Hsla, InteractiveElement, IntoElement, ListAlignment, ListState, ParentElement, SharedString, StatefulInteractiveElement, Styled};
use metaclean_core::outcome::{FailureKind, MetadataSnapshot, OutcomeKind, ProcessingStatus};
use std::rc::Rc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableAction
{
    Sort(SortKey),
    ToggleExpand(usize),
    Reveal(usize),
    CopyText(String),
}

pub type TableCallback = Rc<dyn Fn(TableAction)>;

pub struct TableLabels
{
    pub columns: [String; 5],
    pub sort_ascending: String,
    pub sort_descending: String,
    pub no_metadata_found: String,
    pub outcome_already_clean: String,
    pub outcome_unchanged: String,
    pub outcome_cleaned: String,
    pub outcome_refused_raf: String,
    pub verification_failed: String,
    pub cleanup_failed: String,
    pub xattr_failed: String,
    pub write_failed: String,
    pub commit_failed: String,
    pub written_to_copy: String,
    pub copy_all: String,
    pub group_header: String,
    pub group_names: GroupNames,
    pub field_removed: String,
    pub field_preserved: String,
    pub reveal_original: String,
    pub reveal_cleaned_copy: String,
}

pub struct GroupNames
{
    pub camera: String,
    pub location: String,
    pub time: String,
    pub author: String,
    pub image: String,
    pub video: String,
    pub document: String,
    pub publishing: String,
    pub color_profile: String,
    pub camera_internals: String,
    pub other: String,
}

impl GroupNames
{
    pub fn by_key(&self, key: &str) -> &str
    {
        match key
        {
            "metaGroupCamera" => &self.camera,
            "metaGroupLocation" => &self.location,
            "metaGroupTime" => &self.time,
            "metaGroupAuthor" => &self.author,
            "metaGroupImage" => &self.image,
            "metaGroupVideo" => &self.video,
            "metaGroupDocument" => &self.document,
            "metaGroupPublishing" => &self.publishing,
            "metaGroupColorProfile" => &self.color_profile,
            "metaGroupCameraInternals" => &self.camera_internals,
            _ => &self.other,
        }
    }
}

pub struct TableProps
{
    pub theme: Theme,
    pub labels: Rc<TableLabels>,
    pub rows: Vec<FileRow>,
    pub sort: Option<SortState>,
    pub expanded_row: Option<usize>,
    pub list_state: ListState,
    pub on_action: TableCallback,
}

const COLUMN_STATUS: f32 = 30.0;
const COLUMN_TYPE: f32 = 74.0;
const COLUMN_SIZE: f32 = 92.0;
const COLUMN_BEFORE: f32 = 60.0;
const COLUMN_AFTER: f32 = 60.0;
const COLUMN_CHEVRON: f32 = 26.0;
const ROW_PADDING_X: f32 = 14.0;
const HEADER_HEIGHT: f32 = 32.0;
const ROW_BASE_HEIGHT: f32 = 46.0;
const HEADER_FONT_SIZE: f32 = 11.0;
const NAME_FONT_SIZE: f32 = 14.0;
const SMALL_FONT_SIZE: f32 = 12.0;
const PILL_FONT_SIZE: f32 = 10.0;
const PILL_WIDTH: f32 = 46.0;
const EXPAND_INDENT: f32 = 30.0;

pub fn render_file_table(props: TableProps) -> AnyElement
{
    let theme = props.theme.clone();
    let labels = props.labels.clone();
    let on_action = props.on_action.clone();
    let header = render_header(&theme, &labels, props.sort, &on_action);
    let rows_snapshot: Rc<Vec<FileRow>> = Rc::new(props.rows);
    let expanded_row = props.expanded_row;
    let list_state = props.list_state.clone();
    let theme_for_rows = theme.clone();
    let labels_for_rows = labels.clone();
    let action_for_rows = on_action.clone();
    let row_list = gpui::list(list_state, move |index, _window, _cx| {
        let Some(row) = rows_snapshot.get(index) else
        {
            return div().into_any_element();
        };
        render_row(index, row, expanded_row == Some(row.id), &theme_for_rows, &labels_for_rows, &action_for_rows)
    }).size_full();
    div().size_full().flex().flex_col().font_family(FONT_FAMILY).child(header).child(div().flex_1().min_h(px(0.0)).child(row_list)).into_any_element()
}

fn render_header(theme: &Theme, labels: &TableLabels, sort: Option<SortState>, on_action: &TableCallback) -> AnyElement
{
    let mut header = div().h(px(HEADER_HEIGHT)).flex_none().flex().flex_row().items_center().px(px(ROW_PADDING_X)).bg(theme.background.to_hsla()).border_b_1().border_color(theme.border.to_hsla());
    header = header.child(div().w(px(COLUMN_STATUS)).flex_none());
    let keys = [SortKey::Name, SortKey::Type, SortKey::Size, SortKey::Before, SortKey::After];
    for (column_index, key) in keys.iter().enumerate()
    {
        let label = labels.columns[column_index].clone();
        let active = sort.map(|state| state.key == *key).unwrap_or(false);
        let ascending = sort.map(|state| state.ascending).unwrap_or(true);
        let width_style = match key
        {
            SortKey::Name => div().flex_1().min_w(px(0.0)),
            SortKey::Type => div().w(px(COLUMN_TYPE)).flex_none(),
            SortKey::Size => div().w(px(COLUMN_SIZE)).flex_none(),
            SortKey::Before => div().w(px(COLUMN_BEFORE)).flex_none(),
            SortKey::After => div().w(px(COLUMN_AFTER)).flex_none(),
        };
        let arrow = if active { Some(if ascending { ICON_ARROW_UP } else { ICON_ARROW_DOWN }) } else { None };
        let hover_color = theme.text.to_hsla();
        let cb = {
            let cb = on_action.clone();
            let key = *key;
            move |_event: &gpui::ClickEvent, _window: &mut gpui::Window, _cx: &mut gpui::App| cb(TableAction::Sort(key))
        };
        let mut cell = width_style.flex().flex_row().items_center().gap(px(4.0)).cursor_pointer().text_size(px(HEADER_FONT_SIZE)).font_weight(FontWeight::SEMIBOLD).text_color(theme.text_secondary.to_hsla()).child(label).hover(move |style| style.text_color(hover_color));
        if let Some(arrow_icon) = arrow
        {
            cell = cell.child(gpui::svg().data(arrow_icon.as_bytes()).size(px(11.0)).text_color(theme.text_secondary.to_hsla()));
        }
        let _ = &labels.sort_ascending;
        let _ = &labels.sort_descending;
        header = header.child(div().id(SharedString::from(format!("sort-header-{:?}", key))).child(cell).on_click(cb));
    }
    header = header.child(div().w(px(COLUMN_CHEVRON)).flex_none());
    header.into_any_element()
}

fn render_row(index: usize, row: &FileRow, expanded: bool, theme: &Theme, labels: &TableLabels, on_action: &TableCallback) -> AnyElement
{
    let is_error = row.status == ProcessingStatus::Error;
    let is_processing = matches!(row.status, ProcessingStatus::Reading | ProcessingStatus::Processing);
    let name = sanitize_display_name(&row.name);
    let status_icon = status_icon_element(row, theme);
    let name_color = if is_error { theme.error.to_hsla() } else if row.status == ProcessingStatus::Pending { theme.text_secondary.to_hsla() } else { theme.text.to_hsla() };
    let hover_bg = theme.surface.to_hsla();

    let mut name_stack = div().flex().flex_col().flex_1().min_w(px(0.0)).child(div().text_size(px(NAME_FONT_SIZE)).font_weight(FontWeight::MEDIUM).text_color(name_color).truncate().child(name.clone()));
    if let Some(summary) = outcome_summary(row, labels, theme)
    {
        name_stack = name_stack.child(div().text_size(px(SMALL_FONT_SIZE)).text_color(if is_error { theme.error.to_hsla() } else { theme.text_secondary.to_hsla() }).truncate().child(summary));
    }
    if let Some(detail) = error_detail_text(row, labels)
    {
        if is_error && expanded
        {
            name_stack = name_stack.child(div().text_size(px(SMALL_FONT_SIZE)).text_color(theme.text_secondary.to_hsla()).child(detail));
        }
    }

    let type_pill = {
        let pill_label = row.type_label();
        div().w(px(COLUMN_TYPE - 8.0)).flex_none().flex().flex_row().items_center().justify_start().child(div().h(px(18.0)).px(px(6.0)).flex().items_center().justify_center().rounded(px(4.0)).bg(theme.pill_background.to_hsla()).text_size(px(PILL_FONT_SIZE)).font_weight(FontWeight::SEMIBOLD).text_color(theme.pill_text.to_hsla()).child(pill_label))
    };
    let _ = PILL_WIDTH;
    let size_cell = div().w(px(COLUMN_SIZE)).flex_none().text_size(px(SMALL_FONT_SIZE)).text_color(theme.text_secondary.to_hsla()).child(format_file_size(row.size_bytes));
    let before_cell = div().w(px(COLUMN_BEFORE)).flex_none().text_size(px(SMALL_FONT_SIZE)).text_color(theme.text_secondary.to_hsla()).child(count_text(row.before_count()));
    let after_cell = div().w(px(COLUMN_AFTER)).flex_none().text_size(px(SMALL_FONT_SIZE)).text_color(theme.text_secondary.to_hsla()).child(count_text(row.after_count()));

    let mut row_body = div().flex().flex_row().items_center().gap(px(0.0)).child(div().w(px(COLUMN_STATUS)).flex_none().flex().items_center().child(status_icon)).child(name_stack).child(type_pill).child(size_cell).child(before_cell).child(after_cell);

    if row.is_expandable()
    {
        let chevron_icon = if expanded { ICON_CHEVRON_DOWN } else { ICON_CHEVRON_RIGHT };
        let expand_cb = {
            let cb = on_action.clone();
            let id = row.id;
            move |_event: &gpui::ClickEvent, _window: &mut gpui::Window, _cx: &mut gpui::App| cb(TableAction::ToggleExpand(id))
        };
        row_body = row_body.child(div().id(SharedString::from(format!("row-toggle-{}", index))).w(px(COLUMN_CHEVRON)).flex_none().flex().items_center().justify_center().cursor_pointer().child(gpui::svg().data(chevron_icon.as_bytes()).size(px(14.0)).text_color(theme.text_secondary.to_hsla())).on_click(expand_cb));
    }
    else if is_processing
    {
        row_body = row_body.child(div().w(px(COLUMN_CHEVRON)).flex_none().flex().items_center().justify_center().child(gpui::svg().data(crate::assets::ICON_SPINNER.as_bytes()).size(px(13.0)).text_color(theme.action.to_hsla())));
    }
    else
    {
        row_body = row_body.child(div().w(px(COLUMN_CHEVRON)).flex_none());
    }

    let row_bg = if is_error { theme.surface.with_alpha(0.6) } else { theme.background.with_alpha(0.0) };
    let mut container = div().id(SharedString::from(format!("file-row-{}", index))).flex().flex_col().bg(row_bg).border_b_1().border_color(theme.border.to_hsla()).hover(move |style| style.bg(hover_bg));
    container = container.child(div().min_h(px(ROW_BASE_HEIGHT)).flex().items_center().px(px(ROW_PADDING_X)).py(px(4.0)).child(row_body));
    if expanded
    {
        container = container.child(render_expansion(row, theme, labels, on_action));
    }
    container.into_any_element()
}

fn status_icon_element(row: &FileRow, theme: &Theme) -> AnyElement
{
    match row.status
    {
        ProcessingStatus::Pending => gpui::svg().data(ICON_DOT.as_bytes()).size(px(12.0)).text_color(theme.text_faint.to_hsla()).into_any_element(),
        ProcessingStatus::Reading | ProcessingStatus::Processing => gpui::svg().data(crate::assets::ICON_SPINNER.as_bytes()).size(px(15.0)).text_color(theme.action.to_hsla()).into_any_element(),
        ProcessingStatus::Complete | ProcessingStatus::NoMetadataFound => {
            let color = if row.is_cleaned() { theme.cleaned.to_hsla() } else { theme.text_secondary.to_hsla() };
            gpui::svg().data(ICON_CHECK.as_bytes()).size(px(15.0)).text_color(color).into_any_element()
        }
        ProcessingStatus::Error => gpui::svg().data(ICON_ERROR.as_bytes()).size(px(15.0)).text_color(theme.error.to_hsla()).into_any_element(),
    }
}

fn count_text(count: Option<usize>) -> String
{
    match count
    {
        Some(value) => value.to_string(),
        None => "-".to_string(),
    }
}

fn outcome_summary(row: &FileRow, labels: &TableLabels, theme: &Theme) -> Option<String>
{
    match row.status
    {
        ProcessingStatus::Pending => Some(labels.no_metadata_found.clone()).filter(|_| false),
        ProcessingStatus::Reading | ProcessingStatus::Processing => None,
        ProcessingStatus::Complete | ProcessingStatus::NoMetadataFound => match row.outcome_kind
        {
            Some(OutcomeKind::Cleaned) => {
                let is_copy = row.output_path.is_some() && row.output_path.as_ref() != Some(&row.path);
                if is_copy
                {
                    Some(format!("{} - {}", labels.outcome_cleaned, labels.written_to_copy))
                }
                else
                {
                    Some(labels.outcome_cleaned.clone())
                }
            }
            Some(OutcomeKind::AlreadyClean) => Some(labels.outcome_already_clean.clone()),
            Some(OutcomeKind::Unchanged) => Some(labels.outcome_unchanged.clone()),
            None => None,
        },
        ProcessingStatus::Error => Some(failure_summary(row, labels)),
    }
}

fn failure_summary(row: &FileRow, labels: &TableLabels) -> String
{
    match row.failure_kind
    {
        Some(FailureKind::Refused) => labels.outcome_refused_raf.clone(),
        Some(FailureKind::Verification) => labels.verification_failed.clone(),
        Some(FailureKind::Cleanup) => labels.cleanup_failed.clone(),
        Some(FailureKind::Xattr) => labels.xattr_failed.clone(),
        Some(FailureKind::Write) => labels.write_failed.clone(),
        Some(FailureKind::Commit) => labels.commit_failed.clone(),
        _ => row.error.clone().unwrap_or_else(|| labels.write_failed.clone()),
    }
}

fn error_detail_text(row: &FileRow, labels: &TableLabels) -> Option<String>
{
    let _ = labels;
    if let Some(detail) = &row.detail
    {
        if let Some(error) = &row.error
        {
            return Some(format!("{}: {}", detail, error));
        }
        return Some(detail.clone());
    }
    row.error.clone()
}

fn render_expansion(row: &FileRow, theme: &Theme, labels: &TableLabels, on_action: &TableCallback) -> AnyElement
{
    let mut body = div().flex().flex_col().gap(px(8.0)).pl(px(EXPAND_INDENT)).pr(px(ROW_PADDING_X)).pb(px(12.0)).pt(px(4.0));
    if row.status == ProcessingStatus::Error
    {
        if let Some(detail) = error_detail_text(row, labels)
        {
            body = body.child(div().text_size(px(SMALL_FONT_SIZE)).text_color(theme.text_secondary.to_hsla()).child(detail));
        }
        let reveal_cb = {
            let cb = on_action.clone();
            let id = row.id;
            move |_event: &gpui::ClickEvent, _window: &mut gpui::Window, _cx: &mut gpui::App| cb(TableAction::Reveal(id))
        };
        body = body.child(action_link(theme, ICON_REVEAL, &labels.reveal_original, reveal_cb));
        return body.into_any_element();
    }
    let before = row.before.clone().unwrap_or_else(MetadataSnapshot::empty);
    let after = row.after.clone().unwrap_or_else(MetadataSnapshot::empty);
    if before.is_empty() && after.is_empty()
    {
        body = body.child(div().text_size(px(SMALL_FONT_SIZE)).text_color(theme.text_secondary.to_hsla()).child(labels.no_metadata_found.clone()));
    }
    else
    {
        let groups = metaclean_core::metadata_diff::compute_metadata_diff(&before.tags, &after.tags);
        if groups.is_empty()
        {
            body = body.child(div().text_size(px(SMALL_FONT_SIZE)).text_color(theme.text_secondary.to_hsla()).child(labels.no_metadata_found.clone()));
        }
        for group in groups
        {
            let friendly = labels.group_names.by_key(&group.friendly_name_key).to_string();
            let header_text = labels.group_header.replace("{groupName}", &friendly).replace("{removed}", &group.removed_count.to_string()).replace("{total}", &group.total_count.to_string());
            let mut group_block = div().flex().flex_col().gap(px(4.0)).child(div().text_size(px(HEADER_FONT_SIZE)).font_weight(FontWeight::SEMIBOLD).text_color(theme.text_secondary.to_hsla()).child(header_text.to_uppercase())).child(render_fields(&group, theme, labels));
            let copy_text = build_copy_text(&group);
            let copy_cb = {
                let cb = on_action.clone();
                let text = copy_text.clone();
                move |_event: &gpui::ClickEvent, _window: &mut gpui::Window, _cx: &mut gpui::App| cb(TableAction::CopyText(text.clone()))
            };
            group_block = group_block.child(action_link(theme, ICON_COPY, &labels.copy_all, copy_cb));
            body = body.child(group_block);
        }
    }
    let is_copy = row.output_path.is_some() && row.output_path.as_ref() != Some(&row.path);
    let reveal_cb = {
        let cb = on_action.clone();
        let id = row.id;
        move |_event: &gpui::ClickEvent, _window: &mut gpui::Window, _cx: &mut gpui::App| cb(TableAction::Reveal(id))
    };
    let reveal_label = if is_copy { &labels.reveal_cleaned_copy } else { &labels.reveal_original };
    body = body.child(action_link(theme, ICON_REVEAL, reveal_label, reveal_cb));
    body.into_any_element()
}

fn render_fields(group: &metaclean_core::metadata_diff::MetadataDiffGroup, theme: &Theme, labels: &TableLabels) -> AnyElement
{
    let mut fields = div().flex().flex_col().gap(px(2.0)).rounded(px(6.0)).bg(theme.background.to_hsla()).border_1().border_color(theme.border.to_hsla()).px(px(8.0)).py(px(6.0));
    for field in &group.fields
    {
        let badge_color = if field.removed { theme.cleaned.to_hsla() } else { theme.text_faint.to_hsla() };
        let badge_text = if field.removed { labels.field_removed.clone() } else { labels.field_preserved.clone() };
        let name_cell = div().w(px(180.0)).flex_none().text_size(px(SMALL_FONT_SIZE)).font_family(crate::assets::FONT_FAMILY).font_weight(FontWeight::SEMIBOLD).text_color(theme.text.to_hsla()).truncate().child(field.name.clone());
        let value_cell = div().flex_1().min_w(px(0.0)).text_size(px(SMALL_FONT_SIZE)).text_color(theme.text_secondary.to_hsla()).truncate().child(sanitize_display_name(&field.value));
        let badge = div().flex_none().text_size(px(10.0)).font_weight(FontWeight::SEMIBOLD).text_color(badge_color).child(badge_text);
        fields = fields.child(div().flex().flex_row().items_center().gap(px(8.0)).child(name_cell).child(value_cell).child(badge));
    }
    fields.into_any_element()
}

fn build_copy_text(group: &metaclean_core::metadata_diff::MetadataDiffGroup) -> String
{
    group.fields.iter().map(|field| format!("{}: {} [{}]", field.name, field.value, if field.removed { "removed" } else { "preserved" })).collect::<Vec<_>>().join("\n")
}

fn action_link(theme: &Theme, icon: &'static str, label: &str, on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static) -> AnyElement
{
    let hover_bg = theme.surface_hover.to_hsla();
    div().id(SharedString::from(format!("link-{}-{}", label, icon.len()))).flex().flex_row().items_center().gap(px(5.0)).px(px(6.0)).py(px(3.0)).margin_left_neg_hack().rounded(px(5.0)).cursor_pointer().text_size(px(SMALL_FONT_SIZE)).font_weight(FontWeight::SEMIBOLD).text_color(theme.action.to_hsla()).hover(move |style| style.bg(hover_bg)).child(gpui::svg().data(icon.as_bytes()).size(px(12.0))).child(label.to_string()).on_click(on_click).into_any_element()
}

trait MarginLeftNegHack
{
    fn margin_left_neg_hack(self) -> Self;
}

impl<T: Styled> MarginLeftNegHack for T
{
    fn margin_left_neg_hack(self) -> Self
    {
        self
    }
}

#[allow(dead_code)]
fn unused_hsla_helper(color: Hsla) -> Hsla
{
    color
}

#[allow(dead_code)]
fn unused_list_alignment() -> ListAlignment
{
    ListAlignment::Top
}
