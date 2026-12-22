#![cfg(feature = "test-support")]
use gpui::{px, size, App, AppContext, Bounds, Focusable, TitlebarOptions, WindowBounds, WindowDecorations, WindowOptions};
use gpui_platform::application;
use metaclean_app::app::{system_is_dark, MetaCleanApp};
use metaclean_app::assets::embedded_fonts;
use metaclean_core::settings::{Settings, ThemeMode};
use std::path::{Path, PathBuf};
use std::time::Duration;

const WINDOW_WIDTH: f32 = 1280.0;
const WINDOW_HEIGHT: f32 = 800.0;
const OUTPUT_DIR: &str = "C:\\Users\\YuriNeOwO\\AppData\\Local\\Temp\\opencode";

fn out_path(name: &str) -> PathBuf
{
    Path::new(OUTPUT_DIR).join(name)
}

fn wait(ms: u64)
{
    std::thread::sleep(Duration::from_millis(ms));
}

fn fixture_paths(dir: &Path) -> Vec<PathBuf>
{
    let source = Path::new("C:\\Users\\YuriNeOwO\\Desktop\\metaclean\\crates\\metaclean-core\\tests\\fixtures");
    let names = ["sample.jpg", "sample.gif", "sample.tif", "sample.svg", "sample.mp4", "sample.heic", "sample.pdf", "sips.avif"];
    let _ = std::fs::create_dir_all(dir);
    let mut paths = Vec::new();
    for name in names
    {
        let target = dir.join(name);
        let _ = std::fs::copy(source.join(name), &target);
        paths.push(target);
    }
    paths
}

fn save_frame(cx: &mut gpui::AsyncApp, handle: gpui::AnyWindowHandle, name: &str)
{
    cx.update(|cx| cx.refresh_windows());
    for _ in 0..2
    {
        let _ = cx.update_window(handle, |_, window, cx| {
            window.draw(cx).clear(cx);
        });
    }
    wait(400);
    for _ in 0..2
    {
        let _ = cx.update_window(handle, |_, window, cx| {
            window.draw(cx).clear(cx);
        });
    }
    if let Ok(result) = cx.update_window(handle, |_, window, _| window.render_to_image())
        && let Ok(rgba) = result
    {
        let _ = rgba.save(out_path(name));
    }
}

#[test]
fn render_app_screenshots()
{
    let work = std::env::temp_dir().join("metaclean-shot-work");
    let _ = std::fs::remove_dir_all(&work);
    let _ = std::fs::remove_file(out_path("settings_shot.json"));
    let files = fixture_paths(&work);
    unsafe { std::env::set_var("METACLEAN_CONFIG_DIR", out_path("shot-config")); }
    application().run(move |cx: &mut App| {
        cx.set_app_identity("com.metaclean.shot", "Metaclean");
        let _ = cx.text_system().add_fonts(embedded_fonts());
        let settings = Settings { language: "en".to_string(), theme_mode: ThemeMode::Dark, ..Settings::default() };
        let bounds = Bounds::new(gpui::point(px(20.0), px(20.0)), size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)));
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions { title: Some("Metaclean".into()), ..Default::default() }),
            window_decorations: Some(WindowDecorations::Client),
            ..Default::default()
        };
        let view_slot: std::rc::Rc<std::cell::RefCell<Option<gpui::Entity<MetaCleanApp>>>> = std::rc::Rc::new(std::cell::RefCell::new(None));
        let slot_clone = view_slot.clone();
        cx.open_window(options, move |window, cx| {
            let dark = system_is_dark(window);
            let view = cx.new(|cx| MetaCleanApp::new(settings.clone(), dark, cx));
            let focus_handle = view.read(cx).focus_handle(cx);
            window.focus(&focus_handle, cx);
            *slot_clone.borrow_mut() = Some(view.clone());
            view
        })
        .detach();
        cx.activate(true);
        let files_for_task = files.clone();
        let view_for_task = view_slot.clone();
        cx.spawn(async move |cx: &mut gpui::AsyncApp| {
            cx.background_executor().timer(Duration::from_millis(1000)).await;
            let Some(handle) = cx.update(|cx| cx.windows().into_iter().next()) else
            {
                cx.update(|cx| cx.quit());
                return;
            };
            save_frame(cx, handle, "shot_01_empty_dark.png");

            let _ = cx.update(|cx| {
                if let Some(view) = view_for_task.borrow().clone()
                {
                    view.update(cx, |this, cx| {
                        this.add_paths(files_for_task.clone(), cx);
                    });
                }
            });
            cx.background_executor().timer(Duration::from_millis(1800)).await;
            save_frame(cx, handle, "shot_02_processed_dark.png");

            let _ = cx.update(|cx| {
                if let Some(view) = view_for_task.borrow().clone()
                {
                    view.update(cx, |this, cx| {
                        if let Some(row) = this.rows.iter().find(|row| row.is_expandable())
                        {
                            this.expanded_row = Some(row.id);
                        }
                        cx.notify();
                    });
                }
            });
            save_frame(cx, handle, "shot_03_expanded_dark.png");

            let _ = cx.update(|cx| {
                if let Some(view) = view_for_task.borrow().clone()
                {
                    view.update(cx, |this, cx| {
                        this.clear_files(cx);
                        let mut many = Vec::new();
                        for round in 0..4
                        {
                            for file in &files_for_task
                            {
                                let name = format!("{}-{}", round, file.file_name().unwrap_or_default().to_string_lossy());
                                let target = work.join(name);
                                if !target.exists()
                                {
                                    let _ = std::fs::copy(file, &target);
                                }
                                many.push(target);
                            }
                        }
                        this.add_paths(many, cx);
                    });
                }
            });
            cx.background_executor().timer(Duration::from_millis(2600)).await;
            save_frame(cx, handle, "shot_13_scrollbar_top.png");
            let _ = cx.update(|cx| {
                if let Some(view) = view_for_task.borrow().clone()
                {
                    view.update(cx, |this, cx| {
                        this.scroll_to_ratio(0.5, cx);
                    });
                }
            });
            save_frame(cx, handle, "shot_14_scrollbar_mid.png");

            let _ = cx.update(|cx| {
                if let Some(view) = view_for_task.borrow().clone()
                {
                    view.update(cx, |this, cx| {
                        this.clear_files(cx);
                        this.add_paths(files_for_task.clone(), cx);
                    });
                }
            });
            cx.background_executor().timer(Duration::from_millis(1800)).await;

            let _ = cx.update(|cx| {
                if let Some(view) = view_for_task.borrow().clone()
                {
                    view.update(cx, |this, cx| {
                        this.show_settings = true;
                        cx.notify();
                    });
                }
            });
            save_frame(cx, handle, "shot_04_drawer_dark.png");

            let _ = cx.update(|cx| {
                if let Some(view) = view_for_task.borrow().clone()
                {
                    view.update(cx, |this, cx| {
                        this.show_settings = false;
                        this.settings.theme_mode = ThemeMode::Light;
                        cx.notify();
                    });
                }
            });
            save_frame(cx, handle, "shot_05_processed_light.png");

            let _ = cx.update(|cx| {
                if let Some(view) = view_for_task.borrow().clone()
                {
                    view.update(cx, |this, cx| {
                        this.show_settings = true;
                        cx.notify();
                    });
                }
            });
            save_frame(cx, handle, "shot_06_drawer_light.png");

            let _ = cx.update(|cx| {
                if let Some(view) = view_for_task.borrow().clone()
                {
                    view.update(cx, |this, cx| {
                        this.show_language_menu = true;
                        cx.notify();
                    });
                }
            });
            save_frame(cx, handle, "shot_07_drawer_language.png");

            let _ = cx.update(|cx| {
                if let Some(view) = view_for_task.borrow().clone()
                {
                    view.update(cx, |this, cx| {
                        this.show_language_menu = false;
                        this.settings.theme_mode = ThemeMode::Dark;
                        this.apply_action(metaclean_app::components::settings_drawer::SettingsAction::SetAccent("#DB2777".to_string()), cx);
                    });
                }
            });
            save_frame(cx, handle, "shot_08_drawer_accent_pink.png");

            let _ = cx.update(|cx| {
                if let Some(view) = view_for_task.borrow().clone()
                {
                    view.update(cx, |this, cx| {
                        this.show_settings = false;
                        this.apply_action(metaclean_app::components::settings_drawer::SettingsAction::SetAccent("#007AFF".to_string()), cx);
                        this.show_settings = true;
                        cx.notify();
                    });
                }
            });
            let _ = cx.update(|cx| {
                if let Some(view) = view_for_task.borrow().clone()
                {
                    view.update(cx, |this, cx| {
                        this.hex_input.update(cx, |field, cx| field.set_content("#12".to_string(), cx));
                        this.apply_action(metaclean_app::components::settings_drawer::SettingsAction::ApplyHex, cx);
                        cx.notify();
                    });
                }
            });
            save_frame(cx, handle, "shot_09_invalid_hex.png");

            let _ = cx.update(|cx| {
                if let Some(view) = view_for_task.borrow().clone()
                {
                    view.update(cx, |this, cx| {
                        this.show_settings = false;
                        this.show_toast_kind("Copied to clipboard".to_string(), metaclean_app::components::toast::ToastKind::Success);
                        cx.notify();
                    });
                }
            });
            save_frame(cx, handle, "shot_10_toast_success.png");

            let _ = cx.update(|cx| {
                if let Some(view) = view_for_task.borrow().clone()
                {
                    view.update(cx, |this, cx| {
                        this.show_toast_kind("3 unsupported files skipped".to_string(), metaclean_app::components::toast::ToastKind::Error);
                        cx.notify();
                    });
                }
            });
            save_frame(cx, handle, "shot_11_toast_error.png");

            let _ = cx.update(|cx| {
                if let Some(view) = view_for_task.borrow().clone()
                {
                    view.update(cx, |this, cx| {
                        this.clear_toast();
                        this.clear_files(cx);
                        this.drop_active = true;
                        cx.notify();
                    });
                }
            });
            save_frame(cx, handle, "shot_12_drop_overlay.png");

            cx.update(|cx| cx.quit());
        })
        .detach();
    });
}
