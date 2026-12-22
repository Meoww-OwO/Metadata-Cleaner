use gpui::{
    actions, div, px, App, AppContext, AsyncApp, ClipboardItem, Context, ExternalPaths, FocusHandle, Focusable,
    InteractiveElement, IntoElement, KeyBinding, ListState, ParentElement, PathPromptOptions, Render,
    SharedString, StatefulInteractiveElement, Styled, Window, WindowAppearance,
};
use metaclean_core::file_types::FileCategory;
use metaclean_core::intake::{intake_paths, IntakeResult};
use metaclean_core::outcome::{CleanOutcome, CleanRequest, ProcessingStatus};
use metaclean_core::pipeline::{CancellationToken, Pipeline, PipelineConfig, PipelineEvent};
use metaclean_core::settings::{normalize_accent_color, save_settings, Settings};
use parking_lot::Mutex;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::assets::{BRAND_MARK_SVG, FONT_FAMILY, ICON_FOLDER, ICON_FILES, ICON_GEAR, ICON_PALETTE};
use crate::components::empty_state::{render_empty_state, EmptyStateProps};
use crate::components::file_table::{render_file_table, GroupNames, TableAction, TableCallback, TableLabels, TableProgress, TableProps};
use crate::components::hex_input::HexField;
use crate::components::settings_drawer::{render_settings_drawer, SettingsAction, SettingsDrawerProps, SettingsLabels};
use crate::components::status_bar::{render_status_bar, StatusBarProps};
use crate::components::toast::{render_toast, ToastKind};
use crate::i18n::{language_choices, I18n};
use crate::rows::{format_elapsed, sort_rows, FileRow, SortState};
use crate::theme::Theme;

actions!(metaclean, [OpenFiles, OpenFolder, CloseOverlay, ClearFiles, SubmitHex]);

pub const TICK_INTERVAL_MS: u64 = 33;
pub const TOAST_DURATION_MS: u64 = 2400;
pub const TOAST_ANIMATION_MS: u64 = 180;
pub const DEFAULT_ROW_HEIGHT: f32 = 46.0;
pub const BACKDROP_ALPHA: f32 = 0.42;
pub const MAX_CUSTOM_THREADS: usize = 64;
pub const MIN_CUSTOM_THREADS: usize = 1;
pub const SHORTCUT_OPEN_FILES: &str = "PLATFORM-o";
pub const SHORTCUT_OPEN_FOLDER: &str = "PLATFORM-shift-o";
pub const SHORTCUT_CLOSE_OVERLAY: &str = "escape";
pub const SHORTCUT_CLEAR_FILES: &str = "PLATFORM-l";
pub const PLATFORM_MODIFIER_KEY: &str = if cfg!(target_os = "macos") { "cmd" } else { "ctrl" };

fn shortcut(template: &str) -> String
{
    template.replace("PLATFORM", PLATFORM_MODIFIER_KEY)
}

pub fn default_key_bindings() -> Vec<KeyBinding>
{
    use crate::components::hex_input::{
        Backspace as HexBackspace, Copy as HexCopy, Cut as HexCut, Delete as HexDelete, End as HexEnd, Home as HexHome, Left as HexLeft, Paste as HexPaste, Right as HexRight, SelectAll as HexSelectAll, SelectLeft as HexSelectLeft, SelectRight as HexSelectRight,
    };
    let open_files: &'static str = Box::leak(shortcut(SHORTCUT_OPEN_FILES).into_boxed_str());
    let open_folder: &'static str = Box::leak(shortcut(SHORTCUT_OPEN_FOLDER).into_boxed_str());
    let clear_files: &'static str = Box::leak(shortcut(SHORTCUT_CLEAR_FILES).into_boxed_str());
    let select_all: &'static str = Box::leak(shortcut("PLATFORM-a").into_boxed_str());
    let paste: &'static str = Box::leak(shortcut("PLATFORM-v").into_boxed_str());
    let copy: &'static str = Box::leak(shortcut("PLATFORM-c").into_boxed_str());
    let cut: &'static str = Box::leak(shortcut("PLATFORM-x").into_boxed_str());
    vec![
        KeyBinding::new(open_files, OpenFiles, None),
        KeyBinding::new(open_folder, OpenFolder, None),
        KeyBinding::new(SHORTCUT_CLOSE_OVERLAY, CloseOverlay, Some("metaclean")),
        KeyBinding::new(clear_files, ClearFiles, Some("metaclean")),
        KeyBinding::new("backspace", HexBackspace, Some("HexField")),
        KeyBinding::new("delete", HexDelete, Some("HexField")),
        KeyBinding::new("left", HexLeft, Some("HexField")),
        KeyBinding::new("right", HexRight, Some("HexField")),
        KeyBinding::new("shift-left", HexSelectLeft, Some("HexField")),
        KeyBinding::new("shift-right", HexSelectRight, Some("HexField")),
        KeyBinding::new(select_all, HexSelectAll, Some("HexField")),
        KeyBinding::new("home", HexHome, Some("HexField")),
        KeyBinding::new("end", HexEnd, Some("HexField")),
        KeyBinding::new(paste, HexPaste, Some("HexField")),
        KeyBinding::new(copy, HexCopy, Some("HexField")),
        KeyBinding::new(cut, HexCut, Some("HexField")),
        KeyBinding::new("enter", SubmitHex, Some("HexField")),
    ]
}

#[derive(Default)]
struct PipelineEvents
{
    events: VecDeque<PipelineEvent>,
    finished: bool,
}

struct ActiveBatch
{
    shared: Arc<Mutex<PipelineEvents>>,
    ids: Vec<usize>,
    token: CancellationToken,
    remaining: usize,
}

pub struct MetaCleanApp
{
    pub settings: Settings,
    pub i18n: I18n,
    pub system_is_dark: bool,
    pub rows: Vec<FileRow>,
    next_id: usize,
    row_index: HashMap<usize, usize>,
    list_state: ListState,
    pub sort: Option<SortState>,
    pub expanded_row: Option<usize>,
    pub show_settings: bool,
    pub show_language_menu: bool,
    pub hex_input: gpui::Entity<HexField>,
    pub hex_invalid: bool,
    pub drop_active: bool,
    toast_message: Option<SharedString>,
    toast_kind: ToastKind,
    toast_at: Option<Instant>,
    toast_serial: u64,
    running: bool,
    batches: Vec<ActiveBatch>,
    started_at: Option<Instant>,
    elapsed_secs: u64,
    finished_elapsed: Option<u64>,
    completed_count: usize,
    total_count: usize,
    ticker_active: bool,
    focus_handle: FocusHandle,
    last_directory: Option<PathBuf>,
}

impl Focusable for MetaCleanApp
{
    fn focus_handle(&self, _cx: &App) -> FocusHandle
    {
        self.focus_handle.clone()
    }
}

impl MetaCleanApp
{
    pub fn new(settings: Settings, system_is_dark: bool, cx: &mut Context<Self>) -> Self
    {
        let i18n = I18n::new(&settings.language);
        let theme = Theme::for_mode(settings.theme_mode, system_is_dark, Some(&settings.accent_color));
        let hex_placeholder = i18n.tr("settings.accent.custom").into();
        let hex_input = cx.new(|cx| HexField::new(theme, hex_placeholder, false, cx));
        let accent = settings.accent_color.clone();
        hex_input.update(cx, |field, cx| field.set_content(accent, cx));
        let app_entity = cx.entity().downgrade();
        hex_input.update(cx, |field, _cx| {
            field.set_on_change(move |value, _window, cx| {
                let text = value.to_string();
                let entity = app_entity.clone();
                let _ = entity.update(cx, |this, cx| this.apply_hex_live(&text, cx));
            });
        });
        Self {
            settings,
            i18n,
            system_is_dark,
            rows: Vec::new(),
            next_id: 1,
            row_index: HashMap::new(),
            list_state: ListState::new(0, gpui::ListAlignment::Top, px(300.0)).measure_all().with_uniform_item_height(px(DEFAULT_ROW_HEIGHT)),
            sort: None,
            expanded_row: None,
            show_settings: false,
            show_language_menu: false,
            hex_input,
            hex_invalid: false,
            drop_active: false,
            toast_message: None,
            toast_kind: ToastKind::Info,
            toast_at: None,
            toast_serial: 0,
            running: false,
            batches: Vec::new(),
            started_at: None,
            elapsed_secs: 0,
            finished_elapsed: None,
            completed_count: 0,
            total_count: 0,
            ticker_active: false,
            focus_handle: cx.focus_handle(),
            last_directory: None,
        }
    }

    pub fn theme(&self) -> Theme
    {
        Theme::for_mode(self.settings.theme_mode, self.system_is_dark, Some(&self.settings.accent_color))
    }

    pub fn clear_toast(&mut self)
    {
        self.toast_message = None;
        self.toast_at = None;
        self.toast_serial += 1;
    }

    pub fn show_toast(&mut self, message: String)
    {
        self.show_toast_kind(message, ToastKind::Info);
    }

    pub fn show_toast_kind(&mut self, message: String, kind: ToastKind)
    {
        if message.trim().is_empty()
        {
            return;
        }
        self.toast_message = Some(message.into());
        self.toast_kind = kind;
        self.toast_at = Some(Instant::now());
        self.toast_serial += 1;
    }

    fn reindex_rows(&mut self)
    {
        self.row_index.clear();
        for (position, row) in self.rows.iter().enumerate()
        {
            self.row_index.insert(row.id, position);
        }
    }

    pub fn choose_files(&mut self, cx: &mut Context<Self>)
    {
        let receiver = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt: Some(self.i18n.tr("intake.chooseFiles").into()) });
        cx.spawn(async move |this: gpui::WeakEntity<Self>, cx: &mut AsyncApp| {
            match receiver.await
            {
                Ok(Ok(Some(paths))) => {
                    let _ = this.update(cx, |this, cx| this.add_paths(paths, cx));
                }
                Ok(Ok(None)) => {}
                Ok(Err(_)) => {}
                Err(_) => {}
            }
        })
        .detach();
    }

    pub fn choose_folder(&mut self, cx: &mut Context<Self>)
    {
        let receiver = cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: true, prompt: Some(self.i18n.tr("intake.chooseFolder").into()) });
        cx.spawn(async move |this: gpui::WeakEntity<Self>, cx: &mut AsyncApp| {
            match receiver.await
            {
                Ok(Ok(Some(paths))) => {
                    let _ = this.update(cx, |this, cx| this.add_paths(paths, cx));
                }
                Ok(Ok(None)) => {}
                Ok(Err(_)) => {}
                Err(_) => {}
            }
        })
        .detach();
    }

    pub fn add_paths(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>)
    {
        if paths.is_empty()
        {
            return;
        }
        if let Some(first) = paths.first().and_then(|path| path.parent().map(|parent| parent.to_path_buf()))
        {
            self.last_directory = Some(first);
        }
        cx.spawn(async move |this: gpui::WeakEntity<Self>, cx: &mut AsyncApp| {
            let result = cx.background_spawn(async move { intake_paths(&paths) }).await;
            let _ = this.update(cx, |this, cx| this.on_intake(result, cx));
        })
        .detach();
    }

    fn on_intake(&mut self, result: IntakeResult, cx: &mut Context<Self>)
    {
        if result.unsupported_skipped > 0
        {
            let count = result.unsupported_skipped.to_string();
            let message = self.i18n.tr_with("intake.unsupportedSkipped", &[("count", count.as_str())]);
            self.show_toast(message);
        }
        if result.unreadable_folders > 0
        {
            let count = result.unreadable_folders.to_string();
            let message = self.i18n.tr_with("intake.foldersUnreadable", &[("count", count.as_str())]);
            self.show_toast(message);
        }
        let existing: std::collections::HashSet<PathBuf> = self.rows.iter().map(|row| row.path.clone()).collect();
        let old_len = self.rows.len();
        let mut new_ids: Vec<usize> = Vec::new();
        for file in result.files
        {
            if existing.contains(&file.path)
            {
                continue;
            }
            let id = self.next_id;
            self.next_id += 1;
            self.rows.push(FileRow::new(id, file.path, file.size_bytes));
            new_ids.push(id);
        }
        let added = self.rows.len() - old_len;
        if added > 0
        {
            self.reindex_rows();
            if self.sort.is_some()
            {
                sort_rows(&mut self.rows, self.sort);
                self.reindex_rows();
                self.list_state.reset(self.rows.len());
            }
            else
            {
                self.list_state.splice(old_len..old_len, added);
            }
            self.start_batch(new_ids, cx);
        }
        cx.notify();
    }

    fn start_batch(&mut self, ids: Vec<usize>, cx: &mut Context<Self>)
    {
        let mut requests: Vec<CleanRequest> = Vec::with_capacity(ids.len());
        let mut batch_ids: Vec<usize> = Vec::with_capacity(ids.len());
        for id in ids
        {
            let Some(&position) = self.row_index.get(&id) else
            {
                continue;
            };
            let row = &self.rows[position];
            requests.push(CleanRequest {
                path: row.path.clone(),
                preserve_orientation: self.settings.preserve_orientation,
                preserve_color_profile: self.settings.preserve_color_profile,
                preserve_resolution: self.settings.preserve_resolution,
                preserve_timestamps: self.settings.preserve_timestamps,
                save_as_copy: self.settings.save_as_copy,
                remove_xattrs: self.settings.remove_xattrs,
            });
            batch_ids.push(id);
            if let Some(row) = self.rows.get_mut(position)
            {
                row.status = ProcessingStatus::Reading;
            }
        }
        if requests.is_empty()
        {
            return;
        }
        let shared: Arc<Mutex<PipelineEvents>> = Arc::new(Mutex::new(PipelineEvents::default()));
        let worker_events = Arc::clone(&shared);
        let done_events = Arc::clone(&shared);
        let token = CancellationToken::new();
        let worker_token = token.clone();
        let worker_count = sanitize_concurrency(self.settings.concurrency).unwrap_or_else(|| self.auto_thread_count()).max(1);
        self.total_count += requests.len();
        std::thread::spawn(move || {
            let pipeline = Pipeline::new(PipelineConfig { worker_count });
            pipeline.run(requests, metaclean_core::engine::clean_file, move |event| {
                worker_events.lock().events.push_back(event);
            }, worker_token);
            done_events.lock().finished = true;
        });
        self.batches.push(ActiveBatch { shared, ids: batch_ids, token, remaining: 0 });
        self.running = true;
        if self.started_at.is_none()
        {
            self.started_at = Some(Instant::now());
        }
        self.finished_elapsed = None;
        self.ensure_ticker(cx);
        cx.notify();
    }

    fn ensure_ticker(&mut self, cx: &mut Context<Self>)
    {
        if self.ticker_active
        {
            return;
        }
        self.ticker_active = true;
        cx.spawn(async move |this: gpui::WeakEntity<Self>, cx: &mut AsyncApp| {
            loop
            {
                cx.background_executor().timer(Duration::from_millis(TICK_INTERVAL_MS)).await;
                let keep = this.update(cx, |this, cx| this.on_tick(cx)).unwrap_or(false);
                if !keep
                {
                    break;
                }
            }
            let _ = this.update(cx, |this, _cx| {
                this.ticker_active = false;
            });
        })
        .detach();
    }

    fn on_tick(&mut self, cx: &mut Context<Self>) -> bool
    {
        let mut changed: Vec<usize> = Vec::new();
        let mut finished_batches: Vec<usize> = Vec::new();
        for batch_index in 0..self.batches.len()
        {
            let mut drained: Vec<PipelineEvent> = Vec::new();
            let finished;
            {
                let mut guard = self.batches[batch_index].shared.lock();
                drained.extend(guard.events.drain(..));
                finished = guard.finished;
            }
            for event in drained
            {
                let Some(row_id) = self.batches[batch_index].ids.get(event.index).copied() else
                {
                    continue;
                };
                let Some(&position) = self.row_index.get(&row_id) else
                {
                    continue;
                };
                self.apply_outcome(position, event.outcome);
                self.batches[batch_index].remaining += 1;
                self.completed_count += 1;
                changed.push(position);
            }
            let total = self.batches[batch_index].ids.len();
            if finished && self.batches[batch_index].remaining >= total
            {
                finished_batches.push(batch_index);
            }
        }
        for batch_index in finished_batches.into_iter().rev()
        {
            self.batches.remove(batch_index);
        }
        if !changed.is_empty()
        {
            changed.sort_unstable();
            changed.dedup();
            let first = changed[0];
            let last = *changed.last().unwrap_or(&first);
            self.list_state.remeasure_items(first..last + 1);
            cx.notify();
        }
        if self.running && self.batches.is_empty()
        {
            self.running = false;
            self.finished_elapsed = self.started_at.map(|started| started.elapsed().as_secs());
            self.elapsed_secs = self.finished_elapsed.unwrap_or(0);
            cx.notify();
        }
        if self.running
            && let Some(started) = self.started_at
        {
            let seconds = started.elapsed().as_secs();
            if seconds != self.elapsed_secs
            {
                self.elapsed_secs = seconds;
                cx.notify();
            }
        }
        if let Some(at) = self.toast_at
            && at.elapsed() > Duration::from_millis(TOAST_DURATION_MS)
        {
            self.toast_message = None;
            self.toast_at = None;
            cx.notify();
        }
        self.running || self.toast_message.is_some()
    }

    fn apply_outcome(&mut self, position: usize, outcome: CleanOutcome)
    {
        if let Some(row) = self.rows.get_mut(position)
        {
            row.status = outcome.status;
            row.outcome_kind = outcome.outcome_kind;
            row.failure_kind = outcome.failure_kind;
            row.error = outcome.error;
            row.detail = outcome.detail;
            row.before = outcome.before_tags;
            row.after = outcome.after_tags;
            row.removed_fields = outcome.removed_fields;
            row.output_path = outcome.output_path;
            row.was_forced_copy = outcome.was_forced_copy;
        }
    }

    fn handle_table_action(&mut self, action: TableAction, cx: &mut Context<Self>)
    {
        match action
        {
            TableAction::Sort(key) => {
                self.sort = Some(SortState::toggled(self.sort, key));
                sort_rows(&mut self.rows, self.sort);
                self.reindex_rows();
                self.list_state.reset(self.rows.len());
            }
            TableAction::ToggleExpand(id) => {
                self.expanded_row = if self.expanded_row == Some(id) { None } else { Some(id) };
                if let Some(&position) = self.row_index.get(&id)
                {
                    self.list_state.remeasure_items(position..position + 1);
                }
            }
            TableAction::Reveal(id) => {
                if let Some(&position) = self.row_index.get(&id)
                    && let Some(row) = self.rows.get(position)
                {
                    let target = row.output_path.clone().unwrap_or_else(|| row.path.clone());
                    cx.reveal_path(&target);
                }
            }
            TableAction::CopyText(text) => {
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                let message = self.i18n.tr("toast.copied");
                self.show_toast(message);
                self.ensure_ticker(cx);
            }
        }
        cx.notify();
    }

    pub fn clear_files(&mut self, cx: &mut Context<Self>)
    {
        for batch in self.batches.drain(..)
        {
            batch.token.cancel();
        }
        self.rows.clear();
        self.row_index.clear();
        self.list_state.reset(0);
        self.expanded_row = None;
        self.running = false;
        self.started_at = None;
        self.elapsed_secs = 0;
        self.finished_elapsed = None;
        self.completed_count = 0;
        self.total_count = 0;
        cx.notify();
    }

    pub fn scroll_to_ratio(&mut self, ratio: f32, cx: &mut Context<Self>)
    {
        let ratio = ratio.clamp(0.0, 1.0);
        let max = f32::from(self.list_state.max_offset_for_scrollbar().y);
        self.list_state.scrollbar_drag_started();
        self.list_state.set_offset_from_scrollbar(gpui::point(px(0.0), px(-max * ratio)));
        self.list_state.scrollbar_drag_ended();
        cx.notify();
    }

    pub fn apply_hex_live(&mut self, text: &str, cx: &mut Context<Self>)
    {
        let trimmed = text.trim();
        if trimmed.is_empty()
        {
            self.hex_invalid = false;
            cx.notify();
            return;
        }
        match normalize_accent_color(trimmed)
        {
            Some(normalized) => {
                self.hex_invalid = false;
                if self.settings.accent_color != normalized
                {
                    self.settings.accent_color = normalized;
                    let _ = save_settings(&self.settings);
                }
            }
            None => {
                self.hex_invalid = true;
            }
        }
        cx.notify();
    }

    pub fn apply_action(&mut self, action: SettingsAction, cx: &mut Context<Self>)
    {
        match action
        {
            SettingsAction::Close => {
                self.show_settings = false;
                self.show_language_menu = false;
                if self.hex_invalid
                {
                    self.hex_invalid = false;
                    let accent = self.settings.accent_color.clone();
                    self.hex_input.update(cx, |field, cx| field.set_content(accent, cx));
                }
            }
            SettingsAction::ToggleLanguageMenu => {
                self.show_language_menu = !self.show_language_menu;
            }
            SettingsAction::SetThemeMode(mode) => {
                self.settings.theme_mode = mode;
            }
            SettingsAction::SetAccent(value) => {
                self.settings.accent_color = value.clone();
                self.hex_invalid = false;
                let normalized = normalize_accent_color(&value).unwrap_or(value);
                self.hex_input.update(cx, |field, cx| field.set_content(normalized, cx));
            }
            SettingsAction::ApplyHex => {
                let raw = self.hex_input.read(cx).content().to_string();
                match normalize_accent_color(&raw)
                {
                    Some(normalized) => {
                        self.settings.accent_color = normalized.clone();
                        self.hex_invalid = false;
                        self.hex_input.update(cx, |field, cx| field.set_content(normalized, cx));
                    }
                    None => {
                        self.hex_invalid = true;
                    }
                }
            }
            SettingsAction::SetLanguage(code) => {
                self.i18n.set_language(&code);
                self.settings.language = self.i18n.code().to_string();
                self.show_language_menu = false;
            }
            SettingsAction::ToggleOrientation => self.settings.preserve_orientation = !self.settings.preserve_orientation,
            SettingsAction::ToggleColorProfile => self.settings.preserve_color_profile = !self.settings.preserve_color_profile,
            SettingsAction::ToggleResolution => self.settings.preserve_resolution = !self.settings.preserve_resolution,
            SettingsAction::ToggleSaveAsCopy => self.settings.save_as_copy = !self.settings.save_as_copy,
            SettingsAction::ToggleTimestamps => self.settings.preserve_timestamps = !self.settings.preserve_timestamps,
            SettingsAction::ToggleRemoveXattrs => self.settings.remove_xattrs = !self.settings.remove_xattrs,
            SettingsAction::SetConcurrency(value) => self.settings.concurrency = sanitize_concurrency(value),
            SettingsAction::StepConcurrency(direction) => {
                let current = self.settings.concurrency.unwrap_or_else(|| self.auto_thread_count()).max(MIN_CUSTOM_THREADS) as i32;
                let next = (current + direction).clamp(MIN_CUSTOM_THREADS as i32, MAX_CUSTOM_THREADS as i32) as usize;
                self.settings.concurrency = Some(next);
            }
        }
        self.settings.validate();
        let _ = save_settings(&self.settings);
        cx.notify();
    }

    pub fn auto_thread_count(&self) -> usize
    {
        PipelineConfig::auto().worker_count
    }

    fn settings_labels(&self) -> SettingsLabels
    {
        let tr = |key: &str| self.i18n.tr(key);
        SettingsLabels {
            title: tr("menu.app.settings"),
            close: tr("settings.close"),
            appearance: tr("appearance"),
            theme_light: tr("themeLight"),
            theme_auto: tr("themeAuto"),
            theme_dark: tr("themeDark"),
            accent: tr("settings.accent"),
            custom_color: tr("settings.accent.custom"),
            apply: tr("settings.accent.apply"),
            language: tr("language"),
            language_system: tr("languageSystem"),
            performance: tr("settings.performance"),
            concurrency_auto: tr("settings.performance.auto"),
            concurrency_value: tr("settings.performance.threads"),
            concurrency_custom: tr("settings.performance.custom"),
            preserve_orientation: (tr("settings.preserveOrientation.label"), tr("settings.preserveOrientation.description")),
            preserve_color_profile: (tr("settings.preserveColorProfile.label"), tr("settings.preserveColorProfile.description")),
            preserve_resolution: (tr("settings.preserveResolution.label"), tr("settings.preserveResolution.description")),
            save_as_copy: (tr("settings.saveAsCopy.label"), tr("settings.saveAsCopy.description")),
            preserve_timestamps: (tr("settings.preserveTimestamps.label"), tr("settings.preserveTimestamps.description")),
            remove_xattrs: (tr("settings.removeXattrs.label"), tr("settings.removeXattrs.description")),
        }
    }

    fn table_labels(&self) -> Rc<TableLabels>
    {
        let tr = |key: &str| self.i18n.tr(key);
        Rc::new(TableLabels {
            columns: [tr("table.header.name"), tr("table.header.type"), tr("table.header.size"), tr("table.header.before"), tr("table.header.after")],
            sort_ascending: tr("table.sort.ascending"),
            sort_descending: tr("table.sort.descending"),
            no_metadata_found: tr("noMetadataFound"),
            outcome_already_clean: tr("outcome.alreadyClean"),
            outcome_unchanged: tr("outcome.unchanged"),
            outcome_cleaned: tr("outcome.cleaned"),
            outcome_refused_raf: tr("outcome.refusedRaf"),
            verification_failed: tr("verificationFailedSummary"),
            cleanup_failed: tr("cleanupFailedSummary"),
            xattr_failed: tr("xattrFailedSummary"),
            write_failed: tr("writeFailedSummary"),
            commit_failed: tr("commitFailedSummary"),
            written_to_copy: tr("writtenToCopy"),
            copy_all: tr("copyAll"),
            group_header: tr("metadataGroupHeader"),
            group_names: GroupNames {
                camera: tr("metaGroupCamera"),
                location: tr("metaGroupLocation"),
                time: tr("metaGroupTime"),
                author: tr("metaGroupAuthor"),
                image: tr("metaGroupImage"),
                video: tr("metaGroupVideo"),
                document: tr("metaGroupDocument"),
                publishing: tr("metaGroupPublishing"),
                color_profile: tr("metaGroupColorProfile"),
                camera_internals: tr("metaGroupCameraInternals"),
                other: tr("metaGroupOther"),
            },
            field_removed: tr("metadata.field.removed"),
            field_preserved: tr("metadata.field.preserved"),
            reveal_original: tr("reveal.original"),
            reveal_cleaned_copy: tr("reveal.cleanedCopy"),
        })
    }

    fn status_summary(&self) -> Option<SharedString>
    {
        let total = self.rows.len();
        if total == 0
        {
            return None;
        }
        let cleaned = self.rows.iter().filter(|row| row.is_cleaned()).count();
        let tags_removed: usize = self.rows.iter().map(|row| row.removed_fields).sum();
        let cleaned_text = self.i18n.tr_with("statusBar.xOfYCleaned", &[("completed", &cleaned.to_string()), ("total", &total.to_string())]);
        let tags_text = self.i18n.tr_with("statusBar.tagsRemoved", &[("count", &tags_removed.to_string())]);
        let elapsed_text = self.i18n.tr_with("statusBar.elapsed", &[("seconds", &self.elapsed_secs.to_string())]);
        let combined = format!("{} - {} - {}", cleaned_text, tags_text, elapsed_text);
        let _ = format_elapsed;
        Some(combined.into())
    }

    fn table_callback(&self, cx: &mut Context<Self>) -> TableCallback
    {
        let entity = cx.entity().downgrade();
        Rc::new(move |action: TableAction, _window: &mut Window, cx: &mut App| {
            let _ = entity.update(cx, |this, cx| this.handle_table_action(action.clone(), cx));
        })
    }

    fn scroll_callback(&self, cx: &mut Context<Self>) -> crate::components::file_table::ScrollTableCallback
    {
        let entity = cx.entity().downgrade();
        Rc::new(move |cx| {
            let _ = entity.update(cx, |_this, cx| {
                cx.notify();
            });
        })
    }

    fn render_main_content(&mut self, theme: &Theme, cx: &mut Context<Self>) -> gpui::AnyElement
    {
        if self.rows.is_empty()
        {
            let subtitle_key = if self.drop_active { "empty.dropActive" } else { "empty.subtitle" };
            let output_mode: Option<SharedString> = Some(self.i18n.tr(if self.settings.save_as_copy { "intake.outputCopy" } else { "intake.outputOverwrite" }).into());
            render_empty_state(EmptyStateProps {
                theme: theme.clone(),
                title: self.i18n.tr("empty.title").into(),
                subtitle: self.i18n.tr(subtitle_key).into(),
                drop_active: self.drop_active,
                choose_files_label: self.i18n.tr("intake.chooseFiles").into(),
                choose_folder_label: self.i18n.tr("intake.chooseFolder").into(),
                output_mode,
                on_choose_files: Box::new(cx.listener(|this, _event, _window, cx| this.choose_files(cx))),
                on_choose_folder: Box::new(cx.listener(|this, _event, _window, cx| this.choose_folder(cx))),
            })
        }
        else
        {
            let total = self.rows.len();
            let finished = self.rows.iter().filter(|row| row_is_finished(row)).count();
            let processing = self.rows.iter().filter(|row| matches!(row.status, ProcessingStatus::Reading | ProcessingStatus::Processing)).count();
            let cleaned = self.rows.iter().filter(|row| row.is_cleaned()).count();
            let failed = self.rows.iter().filter(|row| row.status == ProcessingStatus::Error).count();
            let progress = TableProgress {
                total,
                finished,
                processing,
                cleaned,
                failed,
                running: self.running,
                drop_active: self.drop_active,
                drop_label: self.i18n.tr("empty.dropActive").into(),
                all_done_label: self.i18n.tr("statusBar.allDone").into(),
                processing_label: self.i18n.tr("statusBar.processing").into(),
                on_scroll: Some(self.scroll_callback(cx)),
            };
            render_file_table(TableProps {
                theme: theme.clone(),
                labels: self.table_labels(),
                rows: self.rows.clone(),
                sort: self.sort,
                expanded_row: self.expanded_row,
                list_state: self.list_state.clone(),
                progress,
                on_action: self.table_callback(cx),
            })
        }
    }
}

impl Render for MetaCleanApp
{
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement
    {
        let theme = self.theme();
        let main_content = self.render_main_content(&theme, cx);
        let summary = self.status_summary();
        let status_bar = render_status_bar(StatusBarProps {
            theme: theme.clone(),
            summary,
            hint: SharedString::from("Metaclean"),
            clear_label: self.i18n.tr("statusBar.clear").into(),
            settings_open: self.show_settings,
            running: self.running,
            on_toggle_settings: Box::new(cx.listener(|this, _event, _window, cx| {
                this.show_settings = !this.show_settings;
                if !this.show_settings
                {
                    this.show_language_menu = false;
                }
                cx.notify();
            })),
            on_clear: Box::new(cx.listener(|this, _event, _window, cx| this.clear_files(cx))),
        });
        let drop_entity = cx.entity().downgrade();
        let mut content_area = div().flex_1().min_h(px(0.0)).flex().flex_col().child(main_content);
        if self.drop_active
        {
            content_area = content_area.bg(theme.surface.to_hsla()).border_2().border_dashed().border_color(theme.action.to_hsla());
        }
        let mut root = div()
            .key_context("metaclean")
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .flex_col()
            .relative()
            .font_family(FONT_FAMILY)
            .bg(theme.background.to_hsla())
            .text_color(theme.text.to_hsla())
            .child(content_area)
            .child(status_bar)
            .on_action(cx.listener(|this, _: &OpenFiles, _window, cx| this.choose_files(cx)))
            .on_action(cx.listener(|this, _: &OpenFolder, _window, cx| this.choose_folder(cx)))
            .on_action(cx.listener(|this, _: &CloseOverlay, _window, cx| {
                if this.show_language_menu
                {
                    this.show_language_menu = false;
                }
                else if this.show_settings
                {
                    this.show_settings = false;
                }
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ClearFiles, _window, cx| this.clear_files(cx)))
            .on_action(cx.listener(|this, _: &SubmitHex, _window, cx| {
                if this.show_settings
                {
                    this.apply_action(SettingsAction::ApplyHex, cx);
                }
            }))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _window, cx| {
                this.drop_active = false;
                this.add_paths(paths.paths().to_vec(), cx);
                cx.notify();
            }))
            .on_file_drop_exit(cx.listener(|this, _event, _window, cx| {
                if this.drop_active
                {
                    this.drop_active = false;
                    cx.notify();
                }
            }))
            .drag_over::<ExternalPaths>(move |style, _paths, _window, _cx| {
                let _ = drop_entity.update(_cx, |this, cx| {
                    if !this.drop_active
                    {
                        this.drop_active = true;
                        cx.notify();
                    }
                });
                style
            });

        if let Some(toast) = render_toast(&theme, self.toast_message.clone(), self.toast_kind, self.toast_serial)
        {
            root = root.child(toast);
        }

        if self.show_settings
        {
            let action_cb: DrawerActionCallback = {
                let entity = cx.entity().downgrade();
                Rc::new(move |action, _window, cx| {
                    let _ = entity.update(cx, |this, cx| this.apply_action(action.clone(), cx));
                })
            };
            let labels = self.settings_labels();
            let mut languages: Vec<(String, String)> = language_choices().into_iter().map(|choice| (choice.code, choice.native)).collect();
            languages.sort_by(|left, right| left.0.cmp(&right.0));
            let hex_placeholder = self.i18n.tr("settings.accent.custom").into();
            self.hex_input.update(cx, |field, _cx| field.set_theme(theme.clone(), self.hex_invalid));
            self.hex_input.update(cx, |field, _cx| field.set_placeholder(hex_placeholder));
            let drawer = render_settings_drawer(SettingsDrawerProps {
                theme: theme.clone(),
                settings: self.settings.clone(),
                labels,
                is_mac: cfg!(target_os = "macos"),
                language_menu_open: self.show_language_menu,
                languages,
                hex_input: Some(self.hex_input.clone()),
                on_action: action_cb,
            });
            let backdrop = div().id("settings-backdrop").absolute().top(px(0.0)).left(px(0.0)).right(px(0.0)).bottom(px(0.0)).bg(theme.backdrop.with_alpha(BACKDROP_ALPHA)).on_click(cx.listener(|this, _event, _window, cx| {
                this.show_settings = false;
                this.show_language_menu = false;
                cx.notify();
            }));
            root = root.child(backdrop).child(drawer);
        }
        root
    }
}

pub type DrawerActionCallback = Rc<dyn Fn(SettingsAction, &mut Window, &mut App)>;

pub fn system_is_dark(window: &Window) -> bool
{
    matches!(window.appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark)
}

pub fn sanitize_concurrency(value: Option<usize>) -> Option<usize>
{
    match value
    {
        Some(0) | None => None,
        Some(threads) => Some(threads.min(MAX_CUSTOM_THREADS)),
    }
}

pub fn file_category_label(category: Option<FileCategory>) -> &'static str
{
    match category
    {
        Some(value) => metaclean_core::file_types::category_label(value),
        None => "",
    }
}

pub fn row_is_finished(row: &FileRow) -> bool
{
    matches!(row.status, ProcessingStatus::Complete | ProcessingStatus::NoMetadataFound | ProcessingStatus::Error)
}

pub fn brand_mark_bytes() -> &'static [u8]
{
    BRAND_MARK_SVG.as_bytes()
}

pub fn unused_icon_reference() -> &'static str
{
    let _ = [ICON_FILES, ICON_FOLDER, ICON_GEAR, ICON_PALETTE];
    ICON_GEAR
}
