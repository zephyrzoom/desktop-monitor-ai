use std::path::{Path, PathBuf};

/// 解析应用数据目录。
///
/// 沿用历史 Electron / Tauri 版本的目录（`~/Library/Application Support/desktop-monitor`），
/// 保证配置、数据库、截图可以从旧版本无缝沿用，无需迁移。
pub fn resolve_data_dir() -> PathBuf {
    let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));

    let target = base.join("desktop-monitor");
    if has_state(&target) {
        return target;
    }

    // 兼容更早期的目录命名
    for legacy in ["Desktop Monitor", "desktop-monitor"] {
        let candidate = base.join(legacy);
        if candidate != target && has_state(&candidate) {
            return candidate;
        }
    }

    target
}

fn has_state(dir: &Path) -> bool {
    dir.join("config.json").exists() || dir.join("monitor.db").exists()
}
