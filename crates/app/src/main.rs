//! Desktop Monitor —— 基于 Rust + GPUI 的桌面端。
//!
//! 后台采集/分析逻辑在 `dm-core`，这里只负责界面与托盘。

mod app;
mod autostart;
mod components;
mod icons;
mod pages;
mod single_instance;
mod text_input;
mod theme;
mod tray;
mod util;

use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    px, size, App, Bounds, QuitMode, TitlebarOptions, WindowBackgroundAppearance, WindowBounds,
    WindowOptions,
};

use app::DesktopMonitorApp;
use tray::TrayCommand;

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
    // 单实例判断放在最前面：第二个进程连数据库和日志都不该碰
    let data_dir = dm_core::paths::resolve_data_dir();
    let instance = match single_instance::claim(&data_dir) {
        single_instance::Claim::AlreadyRunning => {
            // 已经通知旧实例显示窗口，当前进程直接退出
            return;
        }
        single_instance::Claim::Primary(receiver) => Some(receiver),
        single_instance::Claim::Unavailable => None,
    };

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
    // 点 Dock 图标时把已有窗口拉回前台
    application.on_reopen(|cx| {
        for handle in cx.windows() {
            let _ = handle.update(cx, |_, window, _| window.activate_window());
        }
        cx.activate(true);
    });

    application.run(move |cx: &mut App| {
        // 关闭窗口不退出应用：采集要继续，靠托盘菜单重新打开
        cx.set_quit_mode(QuitMode::Explicit);

        // 托盘必须在主线程（NSStatusItem）创建；
        // 命令处理放在 App 级，窗口关掉后托盘依然可用
        let (tray_tx, mut tray_rx) = tokio::sync::mpsc::unbounded_channel();
        let tray = tray::create(tray_tx);
        let core = app_core.clone();

        cx.spawn(async move |cx| {
            // 持有托盘对象，drop 会导致菜单栏图标消失
            let _tray = tray;
            while let Some(command) = tray_rx.recv().await {
                match command {
                    TrayCommand::Show => {
                        let core = core.clone();
                        let _ = cx.update(|cx| open_main_window(cx, core));
                    }
                    TrayCommand::HideWindow => {
                        let _ = cx.update(|cx| close_main_window(cx));
                    }
                    TrayCommand::ToggleMonitor => {
                        let status = core.monitors.get_status();
                        let running = !status.is_paused
                            && status
                                .monitors
                                .iter()
                                .any(|monitor| monitor.status == "running");
                        if running {
                            core.monitors.stop_all();
                        } else {
                            core.monitors.start_all();
                        }
                    }
                    TrayCommand::AnalyzeToday => {
                        // 界面开着时会通过事件总线自动刷新；没开也不影响结果落库
                        let core = core.clone();
                        dm_core::spawn(async move {
                            let date = util::local_today();
                            if core.runtime.begin_analysis("daily", &date) {
                                let _ =
                                    dm_core::analyzer::analyze_daily(&core.runtime, &date).await;
                                core.runtime.end_analysis();
                            }
                        });
                    }
                    TrayCommand::OpenDataDir => {
                        util::open_path(&core.runtime.data_dir.to_string_lossy());
                    }
                    TrayCommand::Quit => {
                        let _ = cx.update(|cx| {
                            core.shutdown();
                            cx.quit();
                        });
                        break;
                    }
                }
            }
        })
        .detach();

        open_main_window(cx, app_core.clone());

        // 第二个实例启动时发来的「显示窗口」请求
        if let Some(mut receiver) = instance {
            let core = app_core.clone();
            cx.spawn(async move |cx| {
                while receiver.recv().await.is_some() {
                    let core = core.clone();
                    let _ = cx.update(|cx| open_main_window(cx, core));
                }
            })
            .detach();
        }

        #[cfg(debug_assertions)]
        spawn_self_test(cx, app_core.clone());
    });
}

/// 关闭当前所有窗口（托盘「隐藏主窗口」与自测共用）。
fn close_main_window(cx: &mut App) {
    if let Some(handle) = cx.windows().into_iter().next() {
        let _ = handle.update(cx, |_, window, _| window.remove_window());
    }
}

/// 调试构建下的自测：DM_SELFTEST_CLOSE=1 时自动关窗再重开，
/// 用来验证「关闭窗口不退出应用、托盘能重新打开」这条链路。
#[cfg(debug_assertions)]
fn spawn_self_test(cx: &mut App, core: Arc<dm_core::AppCore>) {
    if std::env::var_os("DM_SELFTEST_CLOSE").is_none() {
        return;
    }

    let reopen = std::env::var_os("DM_SELFTEST_REOPEN").is_some();

    cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(std::time::Duration::from_secs(2))
            .await;
        let _ = cx.update(|cx| close_main_window(cx));
        eprintln!(
            "[selftest] {} 已关闭主窗口",
            chrono::Local::now().format("%H:%M:%S%.3f")
        );

        if !reopen {
            return;
        }

        cx.background_executor()
            .timer(std::time::Duration::from_secs(3))
            .await;
        let _ = cx.update(|cx| open_main_window(cx, core.clone()));
        eprintln!(
            "[selftest] {} 已重新打开主窗口",
            chrono::Local::now().format("%H:%M:%S%.3f")
        );
    })
    .detach();
}

/// 打开或唤回主窗口。没有窗口时新建，已有窗口时置前。
fn open_main_window(cx: &mut App, core: Arc<dm_core::AppCore>) {
    if let Some(handle) = cx.windows().into_iter().next() {
        let _ = handle.update(cx, |_, window, _| window.activate_window());
        cx.activate(true);
        return;
    }

    let bounds = Bounds::centered(None, size(px(1040.), px(720.)), cx);
    let result = cx.open_window(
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
        move |window, cx| cx.new(|cx| DesktopMonitorApp::new(core, window, cx)),
    );

    if result.is_err() {
        eprintln!("打开主窗口失败");
        return;
    }
    cx.activate(true);
}
