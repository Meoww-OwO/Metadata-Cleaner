use gpui::{px, size, App, AppContext, Bounds, QuitMode, TaskExt, TitlebarOptions, WindowBounds, WindowDecorations, WindowOptions};
use gpui_platform::application;
use metaclean_app::app::{system_is_dark, MetaCleanApp};
use metaclean_app::assets::embedded_fonts;
use metaclean_core::settings::load_settings;

const WINDOW_TITLE: &str = "Metaclean";
const INITIAL_WIDTH: f32 = 960.0;
const INITIAL_HEIGHT: f32 = 680.0;
const MIN_WIDTH: f32 = 620.0;
const MIN_HEIGHT: f32 = 480.0;

fn main()
{
    application().with_quit_mode(QuitMode::LastWindowClosed).run(|cx: &mut App| {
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
        cx.open_window(options, move |window, cx| {
            let dark = system_is_dark(window);
            cx.new(|_cx| MetaCleanApp::new(settings.clone(), dark))
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
