//! Desktop Monitor —— 基于 Rust + GPUI 的桌面端。
//!
//! 后台采集/分析逻辑在 `dm-core`，这里只负责界面。

mod app;
mod autostart;
mod components;
mod icons;
mod pages;
mod text_input;
mod theme;
mod util;

use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    px, size, App, Bounds, TitlebarOptions, WindowBackgroundAppearance, WindowBounds,
    WindowOptions,
};

use app::DesktopMonitorApp;

/// 在 core 的 tokio 运行时上跑阻塞任务。
/// GPUI 的 executor 没有 tokio 上下文，直接调 `tokio::task::spawn_blocking` 会 panic。
pub fn spawn_blocking<T, F>(f: F) -> tokio::task::JoinHandle<T>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    dm_core::async_handle().spawn_blocking(f)
}

fn main() {
    let core = match dm_core::AppCore::init() {
        Ok(core) => Arc::new(core),
        Err(err) => {
            eprintln!("初始化失败：{err}");
            std::process::exit(1);
        }
    };

    // 监控与定时分析在后台常驻，关闭窗口不影响采集。
    // 本地只调界面时设置 DM_NO_MONITOR=1，避免往真实库里写开发数据。
    if std::env::var_os("DM_NO_MONITOR").is_none() {
        core.start_background();
    }

    let app_core = core.clone();

    let application = gpui_platform::application();
    // 关闭窗口只是隐藏应用；点 Dock 图标重新打开时把窗口拉回前台
    application.on_reopen(|cx| {
        for handle in cx.windows() {
            let _ = handle.update(cx, |_, window, _| window.activate_window());
        }
        cx.activate(true);
    });

    application.run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1040.), px(720.)), cx);
        let core = app_core.clone();

        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(860.), px(600.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Desktop Monitor".into()),
                    ..Default::default()
                }),
                window_background: WindowBackgroundAppearance::Opaque,
                ..Default::default()
            },
            move |window, cx| {
                // 关闭窗口只是隐藏应用，后台采集继续运行；从 Dock 图标可重新唤起
                window.on_window_should_close(cx, |_window, cx| {
                    cx.hide();
                    false
                });

                cx.new(|cx| DesktopMonitorApp::new(core.clone(), window, cx))
            },
        )
        .expect("打开主窗口失败");

        cx.activate(true);
    });
}
