//! Viewer for u-blox ZED-F9P and ZED-F9K receivers.
//!
//! `docs/ARCHITECTURE.md` says how the parts fit and which file belongs to
//! which feature.

// A release build on Windows opens no console window next to the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod cli;
mod harness;
mod panels;
mod settings;
mod theme;
mod widgets;

use std::time::Instant;

use gpui_kit::component::TitleBar;
use gpui_kit::*;

fn main() {
    // The first statement, so that the startup time includes all of the app.
    let process_start = Instant::now();
    let options = match cli::parse(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(message) => {
            eprintln!("{message}\n\n{}", cli::USAGE);
            std::process::exit(2);
        }
    };

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            theme::init(settings::Settings::load(), cx);
            app::bind_keys(cx);
            cx.on_window_closed(|cx, _| cx.quit()).detach();
            let bounds = Bounds::centered(None, size(px(1280.), px(800.)), cx);
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    // The app draws its own title bar, as Zed does.
                    titlebar: Some(TitlebarOptions {
                        title: Some("ubloxide".into()),
                        ..TitleBar::title_bar_options()
                    }),
                    // Linux desktops match the window to ubloxide.desktop
                    // and its icon by this ID.
                    app_id: Some("ubloxide".into()),
                    ..TitleBar::window_options()
                },
                cx,
                move |window, cx| {
                    cx.new(|cx| app::Workspace::new(options, process_start, window, cx))
                },
            )
            .detach_and_log_err(cx);
        });
}
