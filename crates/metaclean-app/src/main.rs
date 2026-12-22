#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]

use gpui::{px, size, App, AppContext, Bounds, Focusable, QuitMode, TaskExt, TitlebarOptions, WindowBounds, WindowDecorations, WindowOptions};
use gpui_platform::application;
use metaclean_app::app::{default_key_bindings, system_is_dark, MetaCleanApp};
use metaclean_app::assets::embedded_fonts;
use metaclean_core::settings::load_settings;
use std::path::PathBuf;

const APP_IDENTITY: &str = "com.metaclean.app";
const WINDOW_TITLE: &str = "Metaclean";
const INITIAL_WIDTH: f32 = 960.0;
const INITIAL_HEIGHT: f32 = 680.0;
const MIN_WIDTH: f32 = 640.0;
const MIN_HEIGHT: f32 = 480.0;

#[cfg(target_os = "windows")]
fn hide_console_window()
{
    const SW_HIDE: i32 = 0;
    unsafe extern "system" {
        fn GetConsoleWindow() -> *mut core::ffi::c_void;
        fn ShowWindow(window: *mut core::ffi::c_void, command: i32) -> i32;
    }
    let handle = unsafe { GetConsoleWindow() };
    if !handle.is_null()
    {
        unsafe {
            ShowWindow(handle, SW_HIDE);
        }
    }
}

#[cfg(target_os = "linux")]
fn with_window_icon(mut options: WindowOptions) -> WindowOptions
{
    use metaclean_app::assets::APP_ICON_PNG;
    use std::sync::Arc;
    if let Ok(decoded) = image::load_from_memory(APP_ICON_PNG)
    {
        let rgba = decoded.to_rgba8();
        let (width, height) = rgba.dimensions();
        if let Some(buffer) = image::RgbaImage::from_raw(width, height, rgba.into_raw())
        {
            options.icon = Some(Arc::new(buffer));
        }
    }
    options
}

#[cfg(not(target_os = "linux"))]
fn with_window_icon(options: WindowOptions) -> WindowOptions
{
    options
}

#[cfg(not(target_os = "windows"))]
fn hide_console_window()
{
}

fn main()
{
    hide_console_window();
    let initial_paths: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).filter(|path| path.exists()).collect();
    application().with_quit_mode(QuitMode::LastWindowClosed).run(move |cx: &mut App| {
        cx.set_app_identity(APP_IDENTITY, WINDOW_TITLE);
        cx.bind_keys(default_key_bindings());
        let _ = cx.text_system().add_fonts(embedded_fonts());
        let bounds = Bounds::centered(None, size(px(INITIAL_WIDTH), px(INITIAL_HEIGHT)), cx);
        let settings = load_settings();
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(MIN_WIDTH), px(MIN_HEIGHT))),
            titlebar: Some(TitlebarOptions { title: Some(WINDOW_TITLE.into()), ..Default::default() }),
            window_decorations: Some(WindowDecorations::Client),
            ..Default::default()
        };
        let options = with_window_icon(options);
        let paths_for_window = initial_paths.clone();
        cx.open_window(options, move |window, cx| {
            let dark = system_is_dark(window);
            let view = cx.new(|cx| MetaCleanApp::new(settings.clone(), dark, cx));
            let focus_handle = view.read(cx).focus_handle(cx);
            window.focus(&focus_handle, cx);
            if !paths_for_window.is_empty()
            {
                view.update(cx, |app, cx| app.add_paths(paths_for_window.clone(), cx));
            }
            view
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
