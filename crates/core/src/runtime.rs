use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;
use tokio::sync::{broadcast, watch};

use crate::config::ConfigStore;
use crate::db::{AnalysisProgress, Database, MonitorStatus};

/// 当前正在执行的分析任务，界面与后台共享同一份状态。
///
/// kind: daily（单日手动分析）/ rerun（批量补算）/ summary（周期汇总）/
/// scheduled（定时分析）；target 为日期或周期标签。
#[derive(Clone, Debug, Serialize)]
pub struct AnalysisStatus {
    pub kind: String,
    pub target: String,
    /// 用户已请求取消，任务正在收尾（可能还有一次 HTTP 请求返回）
    pub cancelling: bool,
}

/// 后台推给界面的所有事件。GPUI 侧订阅后按需刷新视图。
#[derive(Clone, Debug)]
pub enum CoreEvent {
    MonitorStatus(MonitorStatus),
    AnalysisStarted(AnalysisStatus),
    AnalysisProgress(AnalysisProgress),
    AnalysisCancelling(AnalysisStatus),
    /// 分析结束；None 表示结束时已没有进行中的任务
    AnalysisFinished(Option<AnalysisStatus>),
    /// 某天的日报生成完成，payload 为日期
    AnalysisResult(String),
    /// 定时任务自动生成季度/年度汇总完成，payload 为周期标签
    SummaryResult(String),
}

/// 主进程运行时共享状态：监控任务、界面命令都通过它访问配置与数据库。
pub struct Runtime {
    pub data_dir: PathBuf,
    pub config: ConfigStore,
    pub db: Database,
    /// 同一时刻只允许一个分析任务；Some 表示正在执行。
    analysis_status: Mutex<Option<AnalysisStatus>>,
    /// 取消信号。用 watch 而非 AtomicBool：await 中的请求能被立刻唤醒，
    /// 也不会因为「先检查后等待」丢失通知。
    cancel_tx: watch::Sender<bool>,
    events: broadcast::Sender<CoreEvent>,
}

impl Runtime {
    pub fn new(data_dir: PathBuf, config: ConfigStore, db: Database) -> Self {
        let (cancel_tx, _) = watch::channel(false);
        let (events, _) = broadcast::channel(256);
        Self {
            data_dir,
            config,
            db,
            analysis_status: Mutex::new(None),
            cancel_tx,
            events,
        }
    }

    pub fn screenshots_dir(&self) -> PathBuf {
        let configured = self.config.monitoring().screenshots_dir;
        if configured.trim().is_empty() {
            self.data_dir.join("screenshots")
        } else {
            PathBuf::from(configured)
        }
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.data_dir.join("logs")
    }

    /// 订阅后台事件；界面持有 receiver，逐个消费并刷新视图。
    pub fn subscribe(&self) -> broadcast::Receiver<CoreEvent> {
        self.events.subscribe()
    }

    pub fn publish(&self, event: CoreEvent) {
        // 没有订阅者（例如纯后台运行）时 send 会失败，忽略即可
        let _ = self.events.send(event);
    }

    /// 尝试占用分析锁；成功时广播任务开始，失败说明已有任务在运行。
    pub fn begin_analysis(&self, kind: &str, target: &str) -> bool {
        let mut current = self.analysis_status.lock().unwrap();
        if current.is_some() {
            return false;
        }

        self.cancel_tx.send_replace(false);

        let status = AnalysisStatus {
            kind: kind.to_string(),
            target: target.to_string(),
            cancelling: false,
        };
        *current = Some(status.clone());
        self.publish(CoreEvent::AnalysisStarted(status));
        true
    }

    /// 请求取消当前任务：置位取消信号并通知界面进入「正在取消」。
    pub fn request_cancel(&self) -> Option<AnalysisStatus> {
        let mut current = self.analysis_status.lock().unwrap();
        let status = current.as_mut()?;
        if status.cancelling {
            return Some(status.clone());
        }

        status.cancelling = true;
        let snapshot = status.clone();
        self.cancel_tx.send_replace(true);
        self.publish(CoreEvent::AnalysisCancelling(snapshot.clone()));
        Some(snapshot)
    }

    /// 是否已请求取消，供分析各步骤之间的快速判断。
    pub fn is_cancelled(&self) -> bool {
        *self.cancel_tx.borrow()
    }

    /// 等待取消信号；任务正常完成后由 end_analysis 复位，不会误触。
    pub async fn wait_cancelled(&self) {
        let mut rx = self.cancel_tx.subscribe();
        if *rx.borrow_and_update() {
            return;
        }
        while rx.changed().await.is_ok() {
            if *rx.borrow_and_update() {
                return;
            }
        }
    }

    /// 释放分析锁并广播结束；无论成功、失败、取消还是无数据，都必须调用。
    pub fn end_analysis(&self) {
        let mut current = self.analysis_status.lock().unwrap();
        let status = current.take();
        self.cancel_tx.send_replace(false);
        self.publish(CoreEvent::AnalysisFinished(status));
    }

    pub fn analysis_status(&self) -> Option<AnalysisStatus> {
        self.analysis_status.lock().unwrap().clone()
    }
}

/// 便捷构造函数：按数据目录打开配置与数据库。
pub fn open_runtime(data_dir: &Path) -> Result<Runtime, String> {
    std::fs::create_dir_all(data_dir).map_err(|e| e.to_string())?;
    let config = ConfigStore::load(data_dir);
    let db = Database::open(&data_dir.join("monitor.db"))?;
    Ok(Runtime::new(data_dir.to_path_buf(), config, db))
}
