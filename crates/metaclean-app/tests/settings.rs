#![cfg(feature = "test-support")]
use gpui::{AppContext, Entity};
use metaclean_app::app::MetaCleanApp;
use metaclean_app::components::settings_drawer::{SettingsAction, ACCENT_SWATCHES};
use metaclean_core::settings::{Settings, ThemeMode};
use std::path::PathBuf;
use std::sync::Mutex;

static CONFIG_LOCK: Mutex<()> = Mutex::new(());

fn test_config_dir(name: &str) -> PathBuf
{
    let dir = std::env::temp_dir().join(format!("metaclean-test-{}", name));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn build_app(cx: &mut gpui::TestAppContext, config: &PathBuf, theme: ThemeMode) -> Entity<MetaCleanApp>
{
    unsafe { std::env::set_var("METACLEAN_CONFIG_DIR", config); }
    let settings = Settings { language: "en".to_string(), theme_mode: theme, ..Settings::default() };
    cx.update(|cx| cx.new(|cx| MetaCleanApp::new(settings, true, cx)))
}

#[test]
fn live_hex_updates_accent_and_persists()
{
    let _guard = CONFIG_LOCK.lock().unwrap();
    let mut cx = gpui::TestAppContext::single();
    let config = test_config_dir("live-hex");
    let app = build_app(&mut cx, &config, ThemeMode::Dark);
    cx.update(|cx| {
        app.update(cx, |this, cx| {
            this.apply_hex_live("#DB2777", cx);
            assert_eq!(this.settings.accent_color, "#DB2777");
            assert_eq!(this.theme().accent, metaclean_app::theme::Rgb::new(0xDB, 0x27, 0x77));
            assert!(!this.hex_invalid);
        });
    });
    let saved: Settings = serde_json::from_str(&std::fs::read_to_string(config.join("settings.json")).unwrap()).unwrap();
    assert_eq!(saved.accent_color, "#DB2777");
}

#[test]
fn live_hex_marks_invalid_and_reverts_on_close()
{
    let _guard = CONFIG_LOCK.lock().unwrap();
    let mut cx = gpui::TestAppContext::single();
    let config = test_config_dir("invalid-hex");
    let app = build_app(&mut cx, &config, ThemeMode::Dark);
    cx.update(|cx| {
        app.update(cx, |this, cx| {
            this.show_settings = true;
            this.apply_hex_live("#12", cx);
            assert!(this.hex_invalid);
            assert_eq!(this.settings.accent_color, "#007AFF");
            this.apply_action(SettingsAction::Close, cx);
            assert!(!this.hex_invalid);
            assert_eq!(this.hex_input.read(cx).content(), "#007AFF");
        });
    });
}

#[test]
fn apply_hex_action_normalizes_short_form()
{
    let _guard = CONFIG_LOCK.lock().unwrap();
    let mut cx = gpui::TestAppContext::single();
    let config = test_config_dir("apply-hex");
    let app = build_app(&mut cx, &config, ThemeMode::Light);
    cx.update(|cx| {
        app.update(cx, |this, cx| {
            this.hex_input.update(cx, |field, cx| field.set_content("#abc".to_string(), cx));
            this.apply_action(SettingsAction::ApplyHex, cx);
            assert_eq!(this.settings.accent_color, "#AABBCC");
            assert!(!this.hex_invalid);
            assert_eq!(this.hex_input.read(cx).content(), "#AABBCC");
        });
    });
}

#[test]
fn every_swatch_set_accent_updates_theme_and_input()
{
    let _guard = CONFIG_LOCK.lock().unwrap();
    let mut cx = gpui::TestAppContext::single();
    let config = test_config_dir("swatches");
    let app = build_app(&mut cx, &config, ThemeMode::Dark);
    cx.update(|cx| {
        app.update(cx, |this, cx| {
            for swatch in ACCENT_SWATCHES
            {
                this.apply_action(SettingsAction::SetAccent((*swatch).to_string()), cx);
                assert_eq!(this.settings.accent_color, *swatch);
                assert_eq!(this.theme().action, metaclean_app::theme::Rgb::from_hex_string(swatch).unwrap());
                assert_eq!(this.hex_input.read(cx).content(), *swatch);
            }
        });
    });
}
