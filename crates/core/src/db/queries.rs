use rusqlite::{params, Connection, OptionalExtension, Row};

use super::types::*;
use super::Database;

/// 单次注入 prompt 的活跃任务记忆上限（按最后活跃时间倒序取最近的 N 条）。
///
/// 回溯天数最多可配到 30 天，不设上限会让上下文随使用时长无限膨胀。
const TASK_MEMORY_PROMPT_LIMIT: i64 = 20;

fn map_screenshot(row: &Row) -> rusqlite::Result<Screenshot> {
    Ok(Screenshot {
        id: row.get(0)?,
        timestamp: row.get(1)?,
        file_path: row.get(2)?,
        file_size: row.get(3)?,
        width: row.get(4)?,
        height: row.get(5)?,
        trigger_type: row.get(6)?,
        created_at: row.get(7)?,
    })
}

fn map_active_window(row: &Row) -> rusqlite::Result<ActiveWindow> {
    Ok(ActiveWindow {
        id: row.get(0)?,
        timestamp: row.get(1)?,
        app_name: row.get(2)?,
        window_title: row.get(3)?,
        process_id: row.get(4)?,
        bundle_id: row.get(5)?,
        duration_ms: row.get(6)?,
        screenshot_id: row.get(7)?,
        created_at: row.get(8)?,
    })
}

fn map_daily_analysis(row: &Row) -> rusqlite::Result<DailyAnalysis> {
    Ok(DailyAnalysis {
        id: row.get(0)?,
        date: row.get(1)?,
        result_json: row.get(2)?,
        created_at: row.get(3)?,
    })
}

fn map_periodic_summary(row: &Row) -> rusqlite::Result<PeriodicSummary> {
    Ok(PeriodicSummary {
        id: row.get(0)?,
        period_type: row.get(1)?,
        period_label: row.get(2)?,
        result_json: row.get(3)?,
        created_at: row.get(4)?,
    })
}

fn map_task_memory(row: &Row) -> rusqlite::Result<TaskMemory> {
    Ok(TaskMemory {
        id: row.get(0)?,
        task_summary: row.get(1)?,
        category: row.get(2)?,
        app_cluster: row.get(3)?,
        last_active_date: row.get(4)?,
        last_active_time: row.get(5)?,
        cumulative_duration_ms: row.get(6)?,
        status: row.get(7)?,
        created_at: row.get(8)?,
        updated_at: row.get(9)?,
    })
}

fn collect<T, F>(
    conn: &Connection,
    sql: &str,
    params: &[&dyn rusqlite::ToSql],
    map: F,
) -> Result<Vec<T>, String>
where
    F: Fn(&Row) -> rusqlite::Result<T>,
{
    let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params, |row| map(row))
        .map_err(|e| e.to_string())?;
    rows.collect::<rusqlite::Result<Vec<T>>>()
        .map_err(|e| e.to_string())
}

impl Database {
    // ---------------- screenshots ----------------

    pub fn insert_screenshot(
        &self,
        file_path: &str,
        file_size: i64,
        width: i64,
        height: i64,
        trigger_type: &str,
    ) -> Result<i64, String> {
        let conn = self.conn();
        conn.execute(
            "INSERT INTO screenshots (file_path, file_size, width, height, trigger_type)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![file_path, file_size, width, height, trigger_type],
        )
        .map_err(|e| e.to_string())?;
        Ok(conn.last_insert_rowid())
    }

    pub fn screenshots_by_date(&self, date: &str) -> Result<Vec<Screenshot>, String> {
        let conn = self.conn();
        collect(
            &conn,
            "SELECT * FROM screenshots WHERE date(timestamp, 'localtime') = ?1 ORDER BY timestamp ASC",
            &[&date],
            map_screenshot,
        )
    }

    pub fn screenshot_count_by_date(&self, date: &str) -> Result<i64, String> {
        let conn = self.conn();
        conn.query_row(
            "SELECT COUNT(*) FROM screenshots WHERE date(timestamp, 'localtime') = ?1",
            params![date],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())
    }

    pub fn screenshots_before_date(&self, date: &str) -> Result<Vec<Screenshot>, String> {
        let conn = self.conn();
        collect(
            &conn,
            "SELECT * FROM screenshots WHERE date(timestamp, 'localtime') < ?1 ORDER BY timestamp ASC",
            &[&date],
            map_screenshot,
        )
    }

    pub fn delete_screenshots_before_date(&self, date: &str) -> Result<usize, String> {
        let conn = self.conn();
        // 先解除 active_windows 对即将删除截图的引用，避免外键约束导致删除失败
        conn.execute(
            "UPDATE active_windows SET screenshot_id = NULL
             WHERE screenshot_id IN (SELECT id FROM screenshots WHERE date(timestamp, 'localtime') < ?1)",
            params![date],
        )
        .map_err(|e| e.to_string())?;

        conn.execute(
            "DELETE FROM screenshots WHERE date(timestamp, 'localtime') < ?1",
            params![date],
        )
        .map_err(|e| e.to_string())
    }

    pub fn dates_with_screenshots_in_range(
        &self,
        start: &str,
        end: &str,
    ) -> Result<Vec<String>, String> {
        let conn = self.conn();
        collect(
            &conn,
            "SELECT DISTINCT date(timestamp, 'localtime') AS d FROM screenshots
             WHERE date(timestamp, 'localtime') >= ?1 AND date(timestamp, 'localtime') <= ?2",
            &[&start, &end],
            |row| row.get(0),
        )
    }

    pub fn all_dates_with_screenshots(&self) -> Result<Vec<String>, String> {
        let conn = self.conn();
        collect(
            &conn,
            "SELECT DISTINCT date(timestamp, 'localtime') AS d FROM screenshots ORDER BY d ASC",
            &[],
            |row| row.get(0),
        )
    }

    // ---------------- active windows ----------------

    pub fn insert_active_window(
        &self,
        app_name: &str,
        window_title: &str,
        process_id: Option<i64>,
        bundle_id: Option<&str>,
        duration_ms: i64,
        screenshot_id: Option<i64>,
    ) -> Result<i64, String> {
        let conn = self.conn();
        conn.execute(
            "INSERT INTO active_windows (app_name, window_title, process_id, bundle_id, duration_ms, screenshot_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![app_name, window_title, process_id, bundle_id, duration_ms, screenshot_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(conn.last_insert_rowid())
    }

    pub fn active_windows_by_date(&self, date: &str) -> Result<Vec<ActiveWindow>, String> {
        let conn = self.conn();
        collect(
            &conn,
            "SELECT * FROM active_windows WHERE date(timestamp, 'localtime') = ?1 ORDER BY timestamp ASC",
            &[&date],
            map_active_window,
        )
    }

    pub fn app_usage_by_date(&self, date: &str) -> Result<Vec<AppUsage>, String> {
        let conn = self.conn();
        collect(
            &conn,
            "SELECT app_name, SUM(duration_ms) AS total_duration_ms, COUNT(*) AS count
             FROM active_windows WHERE date(timestamp, 'localtime') = ?1
             GROUP BY app_name ORDER BY total_duration_ms DESC",
            &[&date],
            |row| {
                Ok(AppUsage {
                    app_name: row.get(0)?,
                    total_duration_ms: row.get(1)?,
                    count: row.get(2)?,
                })
            },
        )
    }

    pub fn app_usage_by_range(&self, start: &str, end: &str) -> Result<Vec<AppUsage>, String> {
        let conn = self.conn();
        collect(
            &conn,
            "SELECT app_name, SUM(duration_ms) AS total_duration_ms, COUNT(*) AS count
             FROM active_windows WHERE timestamp >= ?1 AND timestamp <= ?2
             GROUP BY app_name ORDER BY total_duration_ms DESC",
            &[&start, &end],
            |row| {
                Ok(AppUsage {
                    app_name: row.get(0)?,
                    total_duration_ms: row.get(1)?,
                    count: row.get(2)?,
                })
            },
        )
    }

    pub fn window_switch_sequence(
        &self,
        start: &str,
        end: &str,
    ) -> Result<Vec<WindowSwitch>, String> {
        let conn = self.conn();
        collect(
            &conn,
            "SELECT strftime('%H:%M', timestamp, 'localtime') AS time, app_name, window_title
             FROM active_windows WHERE timestamp >= ?1 AND timestamp <= ?2
             ORDER BY timestamp ASC",
            &[&start, &end],
            |row| {
                Ok(WindowSwitch {
                    time: row.get(0)?,
                    app_name: row.get(1)?,
                    window_title: row.get(2)?,
                })
            },
        )
    }

    pub fn delete_active_windows_before_date(&self, date: &str) -> Result<usize, String> {
        let conn = self.conn();
        conn.execute(
            "DELETE FROM active_windows WHERE date(timestamp, 'localtime') < ?1",
            params![date],
        )
        .map_err(|e| e.to_string())
    }

    // ---------------- daily analysis ----------------

    pub fn upsert_daily_analysis(&self, date: &str, result_json: &str) -> Result<(), String> {
        let conn = self.conn();
        conn.execute(
            "INSERT OR REPLACE INTO daily_analysis (date, result_json) VALUES (?1, ?2)",
            params![date, result_json],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn daily_analysis_by_date(&self, date: &str) -> Result<Option<DailyAnalysis>, String> {
        let conn = self.conn();
        let mut stmt = conn
            .prepare("SELECT * FROM daily_analysis WHERE date = ?1")
            .map_err(|e| e.to_string())?;
        let mut rows = stmt
            .query_map(params![date], map_daily_analysis)
            .map_err(|e| e.to_string())?;
        match rows.next() {
            Some(row) => Ok(Some(row.map_err(|e| e.to_string())?)),
            None => Ok(None),
        }
    }

    pub fn daily_analysis_in_range(
        &self,
        start: &str,
        end: &str,
    ) -> Result<Vec<DailyAnalysis>, String> {
        let conn = self.conn();
        collect(
            &conn,
            "SELECT * FROM daily_analysis WHERE date >= ?1 AND date <= ?2 ORDER BY date ASC",
            &[&start, &end],
            map_daily_analysis,
        )
    }

    pub fn all_daily_analysis(&self) -> Result<Vec<DailyAnalysis>, String> {
        let conn = self.conn();
        collect(
            &conn,
            "SELECT * FROM daily_analysis ORDER BY date DESC",
            &[],
            map_daily_analysis,
        )
    }

    // ---------------- periodic summary ----------------

    pub fn upsert_periodic_summary(
        &self,
        period_type: &str,
        period_label: &str,
        result_json: &str,
    ) -> Result<(), String> {
        let conn = self.conn();
        conn.execute(
            "INSERT OR REPLACE INTO periodic_summary (period_type, period_label, result_json)
             VALUES (?1, ?2, ?3)",
            params![period_type, period_label, result_json],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn periodic_summary(
        &self,
        period_type: &str,
        period_label: &str,
    ) -> Result<Option<PeriodicSummary>, String> {
        let conn = self.conn();
        let mut stmt = conn
            .prepare("SELECT * FROM periodic_summary WHERE period_type = ?1 AND period_label = ?2")
            .map_err(|e| e.to_string())?;
        let mut rows = stmt
            .query_map(params![period_type, period_label], map_periodic_summary)
            .map_err(|e| e.to_string())?;
        match rows.next() {
            Some(row) => Ok(Some(row.map_err(|e| e.to_string())?)),
            None => Ok(None),
        }
    }

    pub fn periodic_summaries_by_type(
        &self,
        period_type: &str,
    ) -> Result<Vec<PeriodicSummary>, String> {
        let conn = self.conn();
        collect(
            &conn,
            "SELECT * FROM periodic_summary WHERE period_type = ?1 ORDER BY period_label DESC",
            &[&period_type],
            map_periodic_summary,
        )
    }

    // ---------------- task memory ----------------

    /// 写入任务记忆；同一 (task_summary, last_active_date) 已存在时覆盖，保证重算幂等。
    pub fn insert_task_memory(
        &self,
        task_summary: &str,
        category: &str,
        app_cluster: &[String],
        last_active_date: &str,
        last_active_time: &str,
        cumulative_duration_ms: i64,
    ) -> Result<i64, String> {
        let conn = self.conn();
        conn.execute(
            "INSERT INTO task_memory
                (task_summary, category, app_cluster, last_active_date, last_active_time, cumulative_duration_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(task_summary, last_active_date) DO UPDATE SET
                 category = excluded.category,
                 app_cluster = excluded.app_cluster,
                 last_active_time = excluded.last_active_time,
                 status = 'active',
                 updated_at = strftime('%Y-%m-%dT%H:%M:%f', 'now')",
            params![
                task_summary,
                category,
                serde_json::to_string(app_cluster).unwrap_or_else(|_| "[]".to_string()),
                last_active_date,
                last_active_time,
                cumulative_duration_ms
            ],
        )
        .map_err(|e| e.to_string())?;

        conn.query_row(
            "SELECT id FROM task_memory WHERE task_summary = ?1 AND last_active_date = ?2",
            params![task_summary, last_active_date],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())
    }

    /// 取相对被分析日期 `date` 的活跃任务记忆：`date` 前 `days` 天到 `date` 当天。
    ///
    /// 基准取被分析日期而非 `now`，否则补算历史日报时拿到的是与当天无关的记忆；
    /// 上界 `<= date` 保证不会把「未来」才活跃的记忆当成历史上下文注入。
    pub fn active_task_memories(&self, date: &str, days: i64) -> Result<Vec<TaskMemory>, String> {
        collect(
            &self.conn(),
            "SELECT * FROM task_memory
             WHERE status = 'active'
               AND last_active_date >= date(?2, '-' || ?1 || ' days')
               AND last_active_date <= ?2
             ORDER BY last_active_date DESC, last_active_time DESC
             LIMIT ?3",
            &[
                &days as &dyn rusqlite::ToSql,
                &date as &dyn rusqlite::ToSql,
                &TASK_MEMORY_PROMPT_LIMIT as &dyn rusqlite::ToSql,
            ],
            map_task_memory,
        )
    }

    /// 记录某任务在某一天的投入时长，并按明细重算累计时长与最后活跃时间。
    ///
    /// 按 (id, date) 覆盖写入，同一天重复分析不会把时长累加多次。
    pub fn record_task_memory_day(
        &self,
        id: i64,
        date: &str,
        last_active_time: &str,
        duration_ms: i64,
    ) -> Result<(), String> {
        let conn = self.conn();
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM task_memory WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .map_err(|e| e.to_string())?;
        if exists == 0 {
            return Err(format!("任务记忆 #{id} 不存在"));
        }

        conn.execute(
            "INSERT INTO task_memory_day (task_memory_id, date, last_active_time, duration_ms)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(task_memory_id, date) DO UPDATE SET
                 last_active_time = excluded.last_active_time,
                 duration_ms = excluded.duration_ms,
                 updated_at = strftime('%Y-%m-%dT%H:%M:%f', 'now')",
            params![id, date, last_active_time, duration_ms],
        )
        .map_err(|e| e.to_string())?;

        // 传连接而不是重新取锁：conn() 是不可重入的 Mutex，嵌套加锁会死锁。
        Self::refresh_task_memory_totals(&conn, id)
    }

    /// 更新任务画像：名称、分类，关联应用取并集去重。
    ///
    /// continue 时调用，让任务描述随实际工作演进（如「做登录页」→「联调支付」），
    /// 而不是永远停留在首次识别的那句话。分类为「其他」时保留原值，避免把
    /// 已经识别出来的具体分类冲掉。
    pub fn update_task_memory_profile(
        &self,
        id: i64,
        task_summary: &str,
        category: &str,
        app_cluster: &[String],
    ) -> Result<(), String> {
        let conn = self.conn();
        let existing: Option<(String, String)> = conn
            .query_row(
                "SELECT app_cluster, category FROM task_memory WHERE id = ?1",
                params![id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;

        let Some((existing_apps, existing_category)) = existing else {
            return Err(format!("任务记忆 #{id} 不存在"));
        };

        let mut merged: Vec<String> = serde_json::from_str(&existing_apps).unwrap_or_default();
        for app in app_cluster {
            let app = app.trim();
            if !app.is_empty() && !merged.iter().any(|item| item == app) {
                merged.push(app.to_string());
            }
        }

        let category = category.trim();
        let next_category = if category.is_empty() || category == "其他" {
            existing_category
        } else {
            category.to_string()
        };

        conn.execute(
            "UPDATE task_memory
                SET task_summary = ?2,
                    category = ?3,
                    app_cluster = ?4,
                    updated_at = strftime('%Y-%m-%dT%H:%M:%f', 'now')
              WHERE id = ?1",
            params![
                id,
                task_summary,
                next_category,
                serde_json::to_string(&merged).unwrap_or_else(|_| "[]".to_string())
            ],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// 用按天明细重算累计时长与最后活跃日期/时间。
    ///
    /// 最后活跃日取 `MAX(date)`，补算历史日期不会把一条仍在延续的记忆「改老」。
    fn refresh_task_memory_totals(conn: &Connection, id: i64) -> Result<(), String> {
        conn.execute(
            "UPDATE task_memory
                SET cumulative_duration_ms = (
                        SELECT COALESCE(SUM(duration_ms), 0)
                          FROM task_memory_day WHERE task_memory_id = ?1
                    ),
                    last_active_date = (
                        SELECT MAX(date) FROM task_memory_day WHERE task_memory_id = ?1
                    ),
                    last_active_time = (
                        SELECT last_active_time FROM task_memory_day
                         WHERE task_memory_id = ?1
                         ORDER BY date DESC, last_active_time DESC LIMIT 1
                    ),
                    updated_at = strftime('%Y-%m-%dT%H:%M:%f', 'now')
              WHERE id = ?1",
            params![id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// 清掉某一天的投入明细（重算该日日报前调用），并重算仍有明细的记忆累计值。
    ///
    /// 只重算「还剩明细」的记忆，避免把没有明细的历史数据清零。
    pub fn clear_task_memory_days(&self, date: &str) -> Result<usize, String> {
        let conn = self.conn();
        let removed = conn
            .execute("DELETE FROM task_memory_day WHERE date = ?1", params![date])
            .map_err(|e| e.to_string())?;

        conn.execute(
            "UPDATE task_memory
                SET cumulative_duration_ms = (
                        SELECT SUM(d.duration_ms) FROM task_memory_day d
                         WHERE d.task_memory_id = task_memory.id
                    ),
                    updated_at = strftime('%Y-%m-%dT%H:%M:%f', 'now')
              WHERE id IN (SELECT task_memory_id FROM task_memory_day)",
            [],
        )
        .map_err(|e| e.to_string())?;

        Ok(removed)
    }

    /// 把早于「`date` 前 `days` 天」的活跃记忆标记为已完成。
    ///
    /// 基准同样取被分析日期；补算历史日报时调用方应跳过本方法，
    /// 否则会以历史视角改写全局状态，误杀当前仍活跃的记忆。
    pub fn expire_stale_task_memories(&self, date: &str, days: i64) -> Result<usize, String> {
        let conn = self.conn();
        conn.execute(
            "UPDATE task_memory
             SET status = 'completed',
                 updated_at = strftime('%Y-%m-%dT%H:%M:%f', 'now')
             WHERE status = 'active'
               AND last_active_date < date(?2, '-' || ?1 || ' days')",
            params![days, date],
        )
        .map_err(|e| e.to_string())
    }

    pub fn delete_task_memories_before_date(&self, date: &str) -> Result<usize, String> {
        let conn = self.conn();
        conn.execute(
            "DELETE FROM task_memory_day
              WHERE task_memory_id IN (SELECT id FROM task_memory WHERE last_active_date < ?1)",
            params![date],
        )
        .map_err(|e| e.to_string())?;
        conn.execute(
            "DELETE FROM task_memory WHERE last_active_date < ?1",
            params![date],
        )
        .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod task_memory_tests {
    use super::*;
    use std::path::PathBuf;

    fn open_temp_db(tag: &str) -> (Database, PathBuf) {
        let mut path = std::env::temp_dir();
        path.push(format!(
            "desktop-monitor-test-{tag}-{}-{}.db",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let db = Database::open(&path).expect("打开临时库失败");
        (db, path)
    }

    fn cleanup(path: &PathBuf) {
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(format!("{}-wal", path.display()));
        let _ = std::fs::remove_file(format!("{}-shm", path.display()));
    }

    fn insert(db: &Database, summary: &str, date: &str, apps: &[&str]) -> i64 {
        let apps: Vec<String> = apps.iter().map(|app| app.to_string()).collect();
        db.insert_task_memory(summary, "开发", &apps, date, "10:00", 0)
            .expect("插入任务记忆失败")
    }

    #[test]
    fn active_task_memories_anchors_on_analyzed_date() {
        let (db, path) = open_temp_db("window");
        insert(&db, "改登录页", "2026-11-25", &["VS Code"]);

        // 分析 11/20：窗口 11/17–11/20，看不到 11/25 才活跃的记忆
        assert!(db.active_task_memories("2026-11-20", 3).unwrap().is_empty());
        // 分析 11/25：能看到
        assert_eq!(db.active_task_memories("2026-11-25", 3).unwrap().len(), 1);
        // 窗口起点正好是 11/25，仍包含
        assert_eq!(db.active_task_memories("2026-11-28", 3).unwrap().len(), 1);
        // 再往后一天就出窗
        assert!(db.active_task_memories("2026-11-29", 3).unwrap().is_empty());

        cleanup(&path);
    }

    #[test]
    fn recompute_same_day_keeps_duration() {
        let (db, path) = open_temp_db("recompute");
        let id = insert(&db, "改登录页", "2026-11-20", &["VS Code"]);

        db.record_task_memory_day(id, "2026-11-20", "09:00", 3_600_000)
            .unwrap();
        db.record_task_memory_day(id, "2026-11-20", "09:00", 3_600_000)
            .unwrap();

        let memories = db.active_task_memories("2026-11-20", 3).unwrap();
        assert_eq!(memories.len(), 1);
        assert_eq!(memories[0].cumulative_duration_ms, 3_600_000);

        cleanup(&path);
    }

    #[test]
    fn insert_same_summary_and_date_is_idempotent() {
        let (db, path) = open_temp_db("upsert");
        insert(&db, "改登录页", "2026-11-20", &["VS Code"]);
        insert(&db, "改登录页", "2026-11-20", &["Terminal"]);

        let memories = db.active_task_memories("2026-11-20", 3).unwrap();
        assert_eq!(memories.len(), 1);
        assert!(memories[0].app_cluster.contains("Terminal"));

        cleanup(&path);
    }

    #[test]
    fn backfill_does_not_regress_last_active_date() {
        let (db, path) = open_temp_db("backfill");
        let id = insert(&db, "改登录页", "2026-11-25", &["VS Code"]);
        db.record_task_memory_day(id, "2026-11-25", "18:00", 1_800_000)
            .unwrap();
        // 补算 11/20 的日报，不应把记忆的最后活跃日改回 11/20
        db.record_task_memory_day(id, "2026-11-20", "09:00", 3_600_000)
            .unwrap();

        let memories = db.active_task_memories("2026-11-25", 3).unwrap();
        assert_eq!(memories[0].last_active_date, "2026-11-25");
        assert_eq!(memories[0].last_active_time, "18:00");
        assert_eq!(memories[0].cumulative_duration_ms, 5_400_000);

        cleanup(&path);
    }

    #[test]
    fn profile_update_merges_apps_and_keeps_category() {
        let (db, path) = open_temp_db("profile");
        let id = insert(&db, "做登录页", "2026-12-01", &["VS Code"]);

        db.update_task_memory_profile(
            id,
            "联调支付",
            "其他",
            &["VS Code".to_string(), "Postman".to_string()],
        )
        .unwrap();

        let memories = db.active_task_memories("2026-12-01", 3).unwrap();
        let memory = &memories[0];
        assert_eq!(memory.task_summary, "联调支付");
        // 「其他」不覆盖已有具体分类
        assert_eq!(memory.category, "开发");
        assert_eq!(memory.app_cluster, r#"["VS Code","Postman"]"#);

        cleanup(&path);
    }

    #[test]
    fn active_memories_are_capped() {
        let (db, path) = open_temp_db("limit");
        for index in 0..30 {
            insert(&db, &format!("任务{index}"), "2026-12-01", &["VS Code"]);
        }

        let memories = db.active_task_memories("2026-12-01", 3).unwrap();
        assert_eq!(memories.len(), TASK_MEMORY_PROMPT_LIMIT as usize);

        cleanup(&path);
    }

    #[test]
    fn opening_balance_keeps_history_when_task_continues() {
        let (db, path) = open_temp_db("opening");
        // 模拟升级前的老记忆：有累计时长，但没有按天明细
        let id = insert(&db, "改登录页", "2026-11-25", &["VS Code"]);
        {
            let conn = db.conn();
            conn.execute(
                "UPDATE task_memory SET cumulative_duration_ms = 36000000 WHERE id = ?1",
                params![id],
            )
            .unwrap();
            conn.execute(crate::db::migrations::TASK_MEMORY_OPENING_BALANCE, [])
                .unwrap();
        }

        // 迁移后第一次 continue：应叠加在期初值上，而不是被重算成只剩当天时长
        db.record_task_memory_day(id, "2026-12-01", "10:00", 3_600_000)
            .unwrap();

        let memories = db.active_task_memories("2026-12-01", 3).unwrap();
        assert_eq!(memories[0].cumulative_duration_ms, 39_600_000);
        assert_eq!(memories[0].last_active_date, "2026-12-01");

        cleanup(&path);
    }
}
