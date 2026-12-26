mod app;
mod ptpn_metrics_panel;
mod ptpn_sim_view;
mod theme;
mod triage_view;

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;

use crate::app::RtPnApp;

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            Theme::change(ThemeMode::Dark, None, cx);

            let bounds = Bounds::centered(None, size(px(1500.0), px(920.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(1080.0), px(680.0))),
                titlebar: Some(TitlebarOptions {
                    title: Some("RT-PN · Real-Time Systems GPUI Workbench".into()),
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
