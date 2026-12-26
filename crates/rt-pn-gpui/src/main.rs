#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod binary_workspace;
mod home_view;
mod model_store;
mod ptpn_canvas;
mod ptpn_metrics_panel;
mod ptpn_modeling;
mod ptpn_workspace;
mod report_inspector;
mod theme;

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;

use crate::app::RtPnApp;

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            Theme::change(ThemeMode::Dark, None, cx);

            let bounds = Bounds::centered(None, size(px(1520.0), px(940.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(1100.0), px(700.0))),
                titlebar: Some(TitlebarOptions {
                    title: Some("RT-PN | Real-Time Systems Workbench".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };

            gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| RtPnApp::new(window, cx))
            })
            .detach_and_log_err(cx);
        });
}
