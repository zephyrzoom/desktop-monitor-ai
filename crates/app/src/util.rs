use chrono::{Datelike, Local, NaiveDate, Weekday};

use dm_core::db::DailyAnalysisResult;

/// 本地日期字符串 `YYYY-MM-DD`（不要用 UTC，凌晨会归到前一天）
pub fn local_today() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

pub fn parse_date(date: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(date, "%Y-%m-%d").ok()
}

/// `2026-12-04` → `2026年12月4日 周五`
pub fn format_date_label(date: &str) -> String {
    let Some(parsed) = parse_date(date) else {
        return date.to_string();
    };
    let weekday = match parsed.weekday() {
        Weekday::Mon => "周一",
        Weekday::Tue => "周二",
        Weekday::Wed => "周三",
        Weekday::Thu => "周四",
        Weekday::Fri => "周五",
        Weekday::Sat => "周六",
        Weekday::Sun => "周日",
    };
    format!(
        "{}年{}月{}日 {}",
        parsed.year(),
        parsed.month(),
        parsed.day(),
        weekday
    )
}

/// 毫秒 → `1 小时 20 分` / `25 分钟`
pub fn format_duration(ms: i64) -> String {
    let minutes = (ms.max(0) as f64 / 60_000.0).round() as i64;
    if minutes < 60 {
        return format!("{minutes} 分钟");
    }
    let hours = minutes / 60;
    let rest = minutes % 60;
    if rest == 0 {
        format!("{hours} 小时")
    } else {
        format!("{hours} 小时 {rest} 分")
    }
}

pub fn parse_daily_result(json: &str) -> Option<DailyAnalysisResult> {
    serde_json::from_str::<DailyAnalysisResult>(json).ok()
}

pub fn summary_items(result: &DailyAnalysisResult) -> Vec<String> {
    result.summary.clone()
}

pub fn shift_date(date: &str, days: i64) -> String {
    match parse_date(date) {
        Some(parsed) => (parsed + chrono::Duration::days(days))
            .format("%Y-%m-%d")
            .to_string(),
        None => local_today(),
    }
}

/// 用系统文件管理器打开目录（不存在则先创建）。
pub fn open_path(path: &str) {
    if path.is_empty() {
        return;
    }
    #[cfg(target_os = "macos")]
    let command = "open";
    #[cfg(target_os = "windows")]
    let command = "explorer";
    #[cfg(all(unix, not(target_os = "macos")))]
    let command = "xdg-open";

    let _ = std::fs::create_dir_all(path);
    let _ = std::process::Command::new(command).arg(path).spawn();
}
