//! Desktop Monitor 核心层：采集、存储、AI 分析与调度。
//!
//! 与界面框架完全解耦：GPUI / Tauri / CLI 都可以直接复用。
//! 后台任务统一跑在进程内常驻的 tokio 运行时上，界面通过
//! [`Runtime::subscribe`] 订阅 [`CoreEvent`] 获得状态变化。

pub mod analyzer;
pub mod config;
pub mod db;
pub mod logger;
pub mod monitors;
pub mod paths;
pub mod runtime;

use std::future::Future;
use std::sync::{Arc, OnceLock};

use tokio::runtime::{Handle, Runtime as TokioRuntime};
use tokio::task::JoinHandle;

pub use runtime::{AnalysisStatus, CoreEvent, Runtime};

static ASYNC_RUNTIME: OnceLock<TokioRuntime> = OnceLock::new();

/// 进程内常驻的 tokio 运行时。首次调用创建，之后复用。
pub fn async_runtime() -> &'static TokioRuntime {
    ASYNC_RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .thread_name("dm-async")
            .build()
            .expect("创建 tokio 运行时失败")
    })
}

pub fn async_handle() -> Handle {
    async_runtime().handle().clone()
}

/// 在后台运行时上启动任务，替代 Tauri 的 `async_runtime::spawn`。
pub fn spawn<F>(future: F) -> JoinHandle<F::Output>
where
    F: Future + Send + 'static,
    F::Output: Send + 'static,
{
    async_runtime().spawn(future)
}

/// 应用核心服务集合，界面层持有它调用所有能力。
pub struct AppCore {
    pub runtime: Arc<Runtime>,
    pub monitors: Arc<monitors::MonitorManager>,
    pub scheduler: analyzer::Scheduler,
}

impl AppCore {
    /// 初始化数据目录、日志、配置、数据库，并连好事件转发。
    /// 此时监控与调度尚未启动，由界面决定何时启动。
    pub fn init() -> Result<Self, String> {
        // 先建好运行时时，后续 spawn 才不会 panic
        let _ = async_runtime();

        let data_dir = paths::resolve_data_dir();
        std::fs::create_dir_all(&data_dir).map_err(|e| format!("创建数据目录失败: {e}"))?;

        logger::init(data_dir.join("logs"));
        logger::info(format!(
            "应用启动 v{}，数据目录: {}",
            env!("CARGO_PKG_VERSION"),
            data_dir.display()
        ));

        let runtime = Arc::new(runtime::open_runtime(&data_dir)?);

        let monitors = Arc::new(monitors::MonitorManager::new(runtime.clone()));
        let events = runtime.clone();
        monitors.set_status_listener(Arc::new(move |status| {
            events.publish(CoreEvent::MonitorStatus(status));
        }));

        let scheduler = analyzer::Scheduler::new(runtime.clone());

        Ok(Self {
            runtime,
            monitors,
            scheduler,
        })
    }

    /// 启动监控与定时分析，等价于旧版 Tauri setup 里的动作。
    pub fn start_background(&self) {
        self.scheduler.start();
        self.monitors.start_all();
    }

    /// 退出前优雅停机。
    pub fn shutdown(&self) {
        self.scheduler.stop();
        self.monitors.shutdown();
    }
}
