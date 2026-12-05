//! 菜单栏托盘图标与菜单。
//!
//! GPUI 本身没有托盘能力，这里用 `tray-icon`（Tauri 团队维护，底层是 muda）：
//! - 必须在主线程创建（macOS 的 NSStatusItem 要求），所以在 `Application::run` 里调用；
//! - 菜单点击事件走 muda 的全局 channel，用独立线程阻塞接收，再转发给界面任务；
//! - `TrayHandle` 必须一直存活，否则图标会消失。

use tokio::sync::mpsc::UnboundedSender;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

/// 托盘菜单触发的动作，由界面在 GPUI 主线程上执行。
#[derive(Debug, Clone, Copy)]
pub enum TrayCommand {
    /// 把主窗口拉回前台（没有窗口时新建）
    Show,
    /// 收起主窗口，应用继续在后台运行
    HideWindow,
    /// 开始 / 暂停监控（按当前状态切换）
    ToggleMonitor,
    /// 分析今天
    AnalyzeToday,
    /// 打开数据目录
    OpenDataDir,
    /// 退出应用
    Quit,
}

pub struct TrayHandle {
    /// 持有图标对象，drop 后菜单栏图标会一并消失
    _tray: TrayIcon,
    /// 菜单项也要保活，避免个别平台回收后点击无响应
    _items: Vec<MenuItem>,
}

pub fn create(tx: UnboundedSender<TrayCommand>) -> Option<TrayHandle> {
    let show = MenuItem::with_id("show", "显示主窗口", true, None);
    let hide = MenuItem::with_id("hide", "隐藏主窗口", true, None);
    let toggle = MenuItem::with_id("toggle", "开始 / 暂停监控", true, None);
    let analyze = MenuItem::with_id("analyze", "分析今天", true, None);
    let data_dir = MenuItem::with_id("data-dir", "打开数据目录", true, None);
    let quit = MenuItem::with_id("quit", "退出", true, None);
    let sep1 = PredefinedMenuItem::separator();
    let sep2 = PredefinedMenuItem::separator();

    let menu = Menu::new();
    menu.append(&show).ok()?;
    menu.append(&hide).ok()?;
    menu.append(&sep1).ok()?;
    menu.append(&toggle).ok()?;
    menu.append(&analyze).ok()?;
    menu.append(&data_dir).ok()?;
    menu.append(&sep2).ok()?;
    menu.append(&quit).ok()?;

    let icon = Icon::from_rgba(pulse_icon_rgba(), ICON_SIZE, ICON_SIZE).ok()?;
    let builder = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("Desktop Monitor");

    // `with_icon_templated` 只在 macOS 上存在（template image 是 AppKit 的概念），
    // 其他平台用普通图标，否则 Windows / Linux 编译不过。
    #[cfg(target_os = "macos")]
    // template 模式：菜单栏按系统主题自动反色
    let builder = builder.with_icon_templated(icon);
    #[cfg(not(target_os = "macos"))]
    let builder = builder.with_icon(icon);

    let tray = builder.build().ok()?;

    std::thread::Builder::new()
        .name("dm-tray".into())
        .spawn(move || {
            let receiver = MenuEvent::receiver();
            while let Ok(event) = receiver.recv() {
                let command = match event.id.0.as_str() {
                    "show" => TrayCommand::Show,
                    "hide" => TrayCommand::HideWindow,
                    "toggle" => TrayCommand::ToggleMonitor,
                    "analyze" => TrayCommand::AnalyzeToday,
                    "data-dir" => TrayCommand::OpenDataDir,
                    "quit" => TrayCommand::Quit,
                    _ => continue,
                };
                if tx.send(command).is_err() {
                    break;
                }
            }
        })
        .ok()?;

    Some(TrayHandle {
        _tray: tray,
        _items: vec![show, hide, toggle, analyze, data_dir, quit],
    })
}

const ICON_SIZE: u32 = 44;

/// 生成菜单栏图标：一条心电折线，黑色实心，配合 template 模式自动适配深浅色。
fn pulse_icon_rgba() -> Vec<u8> {
    let size = ICON_SIZE as usize;
    let mut buffer = vec![0u8; size * size * 4];

    // 22pt 坐标系下的折线点，换算到 44px
    let points = [
        (3.0, 22.0),
        (12.0, 22.0),
        (17.0, 10.0),
        (23.0, 34.0),
        (29.0, 16.0),
        (33.0, 22.0),
        (41.0, 22.0),
    ];

    for pair in points.windows(2) {
        draw_segment(&mut buffer, size, pair[0], pair[1], 1.9);
    }

    buffer
}

fn draw_segment(buffer: &mut [u8], size: usize, from: (f32, f32), to: (f32, f32), radius: f32) {
    let dx = to.0 - from.0;
    let dy = to.1 - from.1;
    let length = (dx * dx + dy * dy).sqrt();
    let steps = (length * 2.0).ceil().max(1.0) as usize;

    for step in 0..=steps {
        let t = step as f32 / steps as f32;
        let x = from.0 + dx * t;
        let y = from.1 + dy * t;
        draw_dot(buffer, size, x, y, radius);
    }
}

fn draw_dot(buffer: &mut [u8], size: usize, cx: f32, cy: f32, radius: f32) {
    let min_x = (cx - radius).floor().max(0.0) as usize;
    let max_x = ((cx + radius).ceil() as usize).min(size.saturating_sub(1));
    let min_y = (cy - radius).floor().max(0.0) as usize;
    let max_y = ((cy + radius).ceil() as usize).min(size.saturating_sub(1));

    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let dx = x as f32 + 0.5 - cx;
            let dy = y as f32 + 0.5 - cy;
            if dx * dx + dy * dy <= radius * radius {
                let index = (y * size + x) * 4;
                buffer[index] = 0;
                buffer[index + 1] = 0;
                buffer[index + 2] = 0;
                buffer[index + 3] = 255;
            }
        }
    }
}
