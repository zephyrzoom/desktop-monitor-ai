//! 开机自启：通过系统登录项（macOS LaunchAgent / Windows 注册表 / Linux autostart）实现。

use auto_launch::AutoLaunchBuilder;

const APP_NAME: &str = "Desktop Monitor";

fn launcher() -> Result<auto_launch::AutoLaunch, String> {
    let exe = std::env::current_exe().map_err(|err| format!("获取可执行文件路径失败: {err}"))?;
    AutoLaunchBuilder::new()
        .set_app_name(APP_NAME)
        .set_app_path(&exe.to_string_lossy())
        .build()
        .map_err(|err| format!("初始化开机自启失败: {err}"))
}

pub fn is_enabled() -> bool {
    launcher()
        .and_then(|launcher| launcher.is_enabled().map_err(|err| err.to_string()))
        .unwrap_or(false)
}

pub fn set(enabled: bool) -> Result<(), String> {
    let launcher = launcher()?;
    let result = if enabled {
        launcher.enable()
    } else {
        launcher.disable()
    };
    result.map_err(|err| format!("设置开机自启失败: {err}"))
}
