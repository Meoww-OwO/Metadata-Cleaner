use gpui::{div, px, App, Context, InteractiveElement, IntoElement, ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Window, WindowAppearance};
use metaclean_core::settings::{save_settings, Settings};
use std::rc::Rc;

use crate::components::empty_state::{render_empty_state, EmptyStateProps};
use crate::components::settings_drawer::{render_settings_drawer, SettingsAction, SettingsDrawerProps, SettingsLabels};
use crate::components::status_bar::{render_status_bar, StatusBarProps};
use crate::i18n::{language_choices, I18n};
use crate::theme::Theme;

pub struct MetaCleanApp
{
    pub settings: Settings,
    pub i18n: I18n,
    pub system_is_dark: bool,
    pub show_settings: bool,
    pub show_language_menu: bool,
    pub drop_active: bool,
    pub toast: Option<SharedString>,
}

impl MetaCleanApp
{
    pub fn new(settings: Settings, system_is_dark: bool) -> Self
    {
        let i18n = I18n::new(&settings.language);
        Self { settings, i18n, system_is_dark, show_settings: false, show_language_menu: false, drop_active: false, toast: None }
    }

    pub fn theme(&self) -> Theme
    {
        Theme::for_mode(self.settings.theme_mode, self.system_is_dark, Some(&self.settings.accent_color))
    }

    pub fn apply_action(&mut self, action: SettingsAction, cx: &mut Context<Self>)
    {
        match action
        {
            SettingsAction::Close => {
                self.show_settings = false;
                self.show_language_menu = false;
            }
            SettingsAction::SetThemeMode(mode) => {
                self.settings.theme_mode = mode;
            }
            SettingsAction::SetAccent(value) => {
                self.settings.accent_color = value;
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
            SettingsAction::SetConcurrency(value) => self.settings.concurrency = value,
        }
        let _ = save_settings(&self.settings);
        cx.notify();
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
            accent: "Accent color".to_string(),
            custom_color: "Custom hex".to_string(),
            language: tr("language"),
            language_system: tr("languageSystem"),
            performance: "Performance".to_string(),
            concurrency_auto: "Auto".to_string(),
            concurrency_value: "{n} threads".to_string(),
            preserve_orientation: (tr("settings.preserveOrientation.label"), tr("settings.preserveOrientation.description")),
            preserve_color_profile: (tr("settings.preserveColorProfile.label"), tr("settings.preserveColorProfile.description")),
            preserve_resolution: (tr("settings.preserveResolution.label"), tr("settings.preserveResolution.description")),
            save_as_copy: (tr("settings.saveAsCopy.label"), tr("settings.saveAsCopy.description")),
            preserve_timestamps: (tr("settings.preserveTimestamps.label"), tr("settings.preserveTimestamps.description")),
            remove_xattrs: (tr("settings.removeXattrs.label"), tr("settings.removeXattrs.description")),
        }
    }
}

impl Render for MetaCleanApp
{
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement
    {
        let theme = self.theme();
        let is_mac = cfg!(target_os = "macos");
        let title: SharedString = self.i18n.tr("empty.title").into();
        let subtitle_key = if self.drop_active { "empty.dropActive" } else { "empty.subtitle" };
        let subtitle: SharedString = self.i18n.tr(subtitle_key).into();
        let choose_files: SharedString = self.i18n.tr("intake.chooseFiles").into();
        let choose_folder: SharedString = self.i18n.tr("intake.chooseFolder").into();
        let output_mode: Option<SharedString> = Some(self.i18n.tr(if self.settings.save_as_copy { "intake.outputCopy" } else { "intake.outputOverwrite" }).into());
        let empty_state = render_empty_state(EmptyStateProps {
            theme: theme.clone(),
            title,
            subtitle,
            drop_active: self.drop_active,
            choose_files_label: choose_files,
            choose_folder_label: choose_folder,
            output_mode,
            on_choose_files: Box::new(cx.listener(|_this, _event, _window, _cx| {})),
            on_choose_folder: Box::new(cx.listener(|_this, _event, _window, _cx| {})),
        });
        let status_bar = render_status_bar(StatusBarProps {
            theme: theme.clone(),
            summary: None,
            clear_label: self.i18n.tr("statusBar.clear").into(),
            settings_open: self.show_settings,
            on_toggle_settings: Box::new(cx.listener(|this, _event, _window, cx| {
                this.show_settings = !this.show_settings;
                if !this.show_settings
                {
                    this.show_language_menu = false;
                }
                cx.notify();
            })),
            on_clear: Box::new(cx.listener(|_this, _event, _window, _cx| {})),
        });
        let mut root = div().size_full().flex().flex_col().relative().bg(theme.background.to_hsla()).text_color(theme.text.to_hsla()).child(div().flex_1().flex().flex_col().child(empty_state)).child(status_bar);
        if self.show_settings
        {
            let action_cb: Rc<dyn Fn(SettingsAction, &mut Window, &mut App)> = {
                let entity = cx.entity().downgrade();
                Rc::new(move |action, _window, cx| {
                    let _ = entity.update(cx, |this, cx| this.apply_action(action.clone(), cx));
                })
            };
            let labels = self.settings_labels();
            let mut languages: Vec<(String, String)> = language_choices().into_iter().map(|choice| (choice.code, choice.native)).collect();
            languages.sort_by(|a, b| a.0.cmp(&b.0));
            let drawer = render_settings_drawer(SettingsDrawerProps {
                theme: theme.clone(),
                settings: self.settings.clone(),
                labels,
                is_mac,
                language_menu_open: self.show_language_menu,
                accent_menu_open: false,
                languages,
                on_action: action_cb,
            });
            let backdrop = div().id("settings-backdrop").absolute().top(px(0.0)).left(px(0.0)).right(px(0.0)).bottom(px(0.0)).bg(theme.backdrop.with_alpha(0.4)).on_click(cx.listener(|this, _event, _window, cx| {
                this.show_settings = false;
                cx.notify();
            }));
            root = root.child(backdrop).child(drawer);
        }
        root
    }
}

pub fn system_is_dark(window: &Window) -> bool
{
    matches!(window.appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark)
}
