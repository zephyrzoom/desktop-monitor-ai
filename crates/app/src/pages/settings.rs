//! 配置页：AI 接口、定时分析、监控与数据保留。

use std::sync::Arc;

use gpui::prelude::*;
use gpui::{div, px, AnyElement, Context, Entity, IntoElement, SharedString};
use dm_core::AppCore;

use crate::app::DesktopMonitorApp;
use crate::components::{self, ButtonKind};
use crate::icons;
use crate::text_input::TextInput;
use crate::theme::{medium, semibold};

#[derive(Default)]
pub struct SettingsState {
    pub loaded: bool,
    pub data_dir: String,

    pub api_key: Option<Entity<TextInput>>,
    pub base_url: Option<Entity<TextInput>>,
    pub model: Option<Entity<TextInput>>,
    pub custom_headers: Option<Entity<TextInput>>,
    pub schedule_time: Option<Entity<TextInput>>,
    pub max_screenshots: Option<Entity<TextInput>>,
    pub gap_threshold: Option<Entity<TextInput>>,
    pub max_retries: Option<Entity<TextInput>>,
    pub task_memory_days: Option<Entity<TextInput>>,
    pub window_debounce: Option<Entity<TextInput>>,
    pub screenshots_dir: Option<Entity<TextInput>>,
    pub retention_days: Option<Entity<TextInput>>,
    pub monitoring_start: Option<Entity<TextInput>>,
    pub monitoring_end: Option<Entity<TextInput>>,
    pub screenshot_interval: Option<Entity<TextInput>>,
    pub window_poll: Option<Entity<TextInput>>,
    pub idle_timeout: Option<Entity<TextInput>>,

    pub launch_at_startup: bool,
    pub monitoring_all_day: bool,
    pub schedule_date_mode: String,
    pub auto_quarterly: bool,
    pub auto_yearly: bool,
    pub saving: bool,
    /// 拉取到的模型列表，以及服务端不支持 /models 时的提示
    pub models: Vec<String>,
    pub models_message: Option<String>,
    pub loading_models: bool,
    pub validating: bool,
}

fn text_of(input: &Option<Entity<TextInput>>, cx: &Context<DesktopMonitorApp>) -> String {
    input
        .as_ref()
        .map(|entity| entity.read(cx).value().to_string())
        .unwrap_or_default()
}

impl DesktopMonitorApp {
    pub fn settings_load(&mut self, core: Arc<AppCore>, cx: &mut Context<Self>) {
        let config = core.runtime.config.get();
        let data_dir = core.runtime.data_dir.to_string_lossy().to_string();

        self.settings.data_dir = data_dir;
        // 以系统实际状态为准：用户可能在系统设置里直接改过登录项
        self.settings.launch_at_startup = crate::autostart::is_enabled();
        self.settings.monitoring_all_day = config.monitoring.monitoring_all_day;
        self.settings.schedule_date_mode = config.analysis.schedule_date_mode.clone();
        self.settings.auto_quarterly = config.analysis.auto_quarterly;
        self.settings.auto_yearly = config.analysis.auto_yearly;

        self.settings.api_key = Some(cx.new(|cx| {
            TextInput::new("api-key", cx, config.analysis.api_key.clone(), "sk-...")
        }));
        self.settings.base_url = Some(cx.new(|cx| {
            TextInput::new(
                "base-url",
                cx,
                config.analysis.base_url.clone(),
                "https://api.openai.com/v1",
            )
        }));
        self.settings.model = Some(cx.new(|cx| {
            TextInput::new("model", cx, config.analysis.model.clone(), "gpt-4o")
        }));
        self.settings.custom_headers = Some(cx.new(|cx| {
            TextInput::new(
                "custom-headers",
                cx,
                config.analysis.custom_headers.clone(),
                r#"{"X-Trace-Id":"..."}（可选）"#,
            )
        }));
        self.settings.schedule_time = Some(cx.new(|cx| {
            TextInput::new("schedule-time", cx, config.analysis.schedule_time.clone(), "23:00")
        }));
        self.settings.max_screenshots = Some(cx.new(|cx| {
            TextInput::new(
                "max-screenshots",
                cx,
                config.analysis.max_screenshots_per_batch.to_string(),
                "15",
            )
        }));
        self.settings.gap_threshold = Some(cx.new(|cx| {
            TextInput::new(
                "gap-threshold",
                cx,
                config.analysis.gap_threshold_minutes.to_string(),
                "15",
            )
        }));
        self.settings.max_retries = Some(cx.new(|cx| {
            TextInput::new(
                "max-retries",
                cx,
                config.analysis.max_retries.to_string(),
                "3",
            )
        }));
        self.settings.task_memory_days = Some(cx.new(|cx| {
            TextInput::new(
                "task-memory-days",
                cx,
                config.analysis.task_memory_days.to_string(),
                "3",
            )
        }));
        self.settings.window_debounce = Some(cx.new(|cx| {
            TextInput::new(
                "window-debounce",
                cx,
                config.monitoring.window_change_debounce_sec.to_string(),
                "3",
            )
        }));
        self.settings.screenshots_dir = Some(cx.new(|cx| {
            TextInput::new(
                "screenshots-dir",
                cx,
                config.monitoring.screenshots_dir.clone(),
                "留空使用默认目录",
            )
        }));
        self.settings.retention_days = Some(cx.new(|cx| {
            TextInput::new(
                "retention-days",
                cx,
                config.cleanup.retention_days.to_string(),
                "30",
            )
        }));
        self.settings.monitoring_start = Some(cx.new(|cx| {
            TextInput::new(
                "monitoring-start",
                cx,
                config.monitoring.monitoring_start_time.clone(),
                "00:00",
            )
        }));
        self.settings.screenshot_interval = Some(cx.new(|cx| {
            TextInput::new(
                "screenshot-interval",
                cx,
                (config.monitoring.screenshot_interval_ms / 60_000).to_string(),
                "10",
            )
        }));
        self.settings.window_poll = Some(cx.new(|cx| {
            TextInput::new(
                "window-poll",
                cx,
                config.monitoring.window_poll_interval_ms.to_string(),
                "1000",
            )
        }));
        self.settings.idle_timeout = Some(cx.new(|cx| {
            TextInput::new(
                "idle-timeout",
                cx,
                config.monitoring.idle_timeout_minutes.to_string(),
                "5",
            )
        }));
        self.settings.monitoring_end = Some(cx.new(|cx| {
            TextInput::new(
                "monitoring-end",
                cx,
                config.monitoring.monitoring_end_time.clone(),
                "23:59",
            )
        }));

        self.settings.loaded = true;
        cx.notify();
    }

    pub fn render_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;

        let header = self.header(
            "配置",
            Some("AI 接口、定时分析与数据保留".into()),
            Some(components::button(
                "save-settings",
                if self.settings.saving { "保存中…" } else { "保存" },
                Some(icons::CHECK),
                ButtonKind::Primary,
                &theme,
                self.settings.saving,
                cx.listener(|this, _, _, cx| this.settings_save(cx)),
            )
            .into_any_element()),
            cx,
        );

        let mut root = div().flex().flex_col().gap(px(16.)).child(header);

        // AI 接口
        let mut ai = self.settings_card("AI 分析接口", "兼容 OpenAI Chat Completions 协议");
        ai = ai
            .child(self.field(
                "API Key",
                Some("仅保存在本机 config.json"),
                &self.settings.api_key,
                cx,
            ))
            .child(self.field(
                "Base URL",
                Some("中转服务填到 /v1 为止"),
                &self.settings.base_url,
                cx,
            ))
            .child(self.field("模型", Some("如 gpt-4o / claude-sonnet-4-5"), &self.settings.model, cx))
            .child(self.field(
                "自定义请求头",
                Some("JSON 对象，可选"),
                &self.settings.custom_headers,
                cx,
            ))
            .child(self.model_actions(cx));
        root = root.child(ai);

        // 定时分析
        let mut schedule = self.settings_card("定时分析", "每天固定时间自动生成前一日的日报");
        schedule = schedule
            .child(self.field("触发时间", Some("24 小时制 HH:MM"), &self.settings.schedule_time, cx))
            .child(self.date_mode_field(cx))
            .child(self.toggle_row(
                "自动生成季度汇总",
                "季度结束后随每日分析补齐上一季度",
                self.settings.auto_quarterly,
                |this, cx| {
                    this.settings.auto_quarterly = !this.settings.auto_quarterly;
                    cx.notify();
                },
                cx,
            ))
            .child(self.toggle_row(
                "自动生成年度汇总",
                "年度结束后随每日分析补齐上一年度",
                self.settings.auto_yearly,
                |this, cx| {
                    this.settings.auto_yearly = !this.settings.auto_yearly;
                    cx.notify();
                },
                cx,
            ));
        root = root.child(schedule);

        // 分析参数
        let mut analysis = self.settings_card("分析参数", "影响日报生成的速度与粒度");
        analysis = analysis
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex_1()
                            .child(self.field(
                                "每批截图数",
                                Some("越多越慢、越省请求"),
                                &self.settings.max_screenshots,
                                cx,
                            )),
                    )
                    .child(
                        div()
                            .flex_1()
                            .child(self.field(
                                "时间段间隔",
                                Some("分钟，超过则拆段"),
                                &self.settings.gap_threshold,
                                cx,
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex_1()
                            .child(self.field(
                                "失败重试次数",
                                Some("单次请求最多重试"),
                                &self.settings.max_retries,
                                cx,
                            )),
                    )
                    .child(
                        div()
                            .flex_1()
                            .child(self.field(
                                "任务记忆天数",
                                Some("跨天延续任务的回溯窗口"),
                                &self.settings.task_memory_days,
                                cx,
                            )),
                    ),
            );
        root = root.child(analysis);

        // 监控
        let mut monitoring = self.settings_card("监控", "截图与窗口记录的采集范围");
        monitoring = monitoring
            .child(self.field(
                "截图保存目录",
                Some("留空则使用数据目录下的 screenshots"),
                &self.settings.screenshots_dir,
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex_1()
                            .child(self.field("定时截图间隔", Some("分钟"), &self.settings.screenshot_interval, cx)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .child(self.field("窗口轮询间隔", Some("毫秒"), &self.settings.window_poll, cx)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .child(self.field("空闲超时", Some("分钟"), &self.settings.idle_timeout, cx)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .child(self.field(
                                "窗口切换截图",
                                Some("防抖秒数"),
                                &self.settings.window_debounce,
                                cx,
                            )),
                    ),
            );

        if !self.settings.monitoring_all_day {
            monitoring = monitoring
                .child(self.field("监控开始时间", None, &self.settings.monitoring_start, cx))
                .child(self.field("监控结束时间", None, &self.settings.monitoring_end, cx));
        }
        monitoring = monitoring.child(self.toggle_row(
            "全天监控",
            "关闭后只在上面设定的时间段内采集",
            self.settings.monitoring_all_day,
            |this, cx| {
                this.settings.monitoring_all_day = !this.settings.monitoring_all_day;
                cx.notify();
            },
            cx,
        ));
        root = root.child(monitoring);

        // 数据
        let mut data = self.settings_card("数据保留", "过期截图与记录会被自动清理");
        data = data
            .child(self.field("保留天数", Some("每天凌晨自动清理一次"), &self.settings.retention_days, cx))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(components::hint(
                        format!("数据目录：{}", self.settings.data_dir),
                        &theme,
                    ))
                    .child(components::button(
                        "run-cleanup",
                        "立即清理",
                        Some(icons::TRASH),
                        ButtonKind::Secondary,
                        &theme,
                        false,
                        cx.listener(|this, _, _, cx| this.run_cleanup(cx)),
                    ))
                    .child(components::button(
                        "open-data-dir",
                        "打开目录",
                        Some(icons::FOLDER),
                        ButtonKind::Secondary,
                        &theme,
                        false,
                        cx.listener(|this, _, _, cx| {
                            let path = this.settings.data_dir.clone();
                            crate::util::open_path(&path);
                            this.toast(components::Tone::Info, "已打开数据目录".into(), cx);
                        }),
                    )),
            );
        root = root.child(data);

        // 通用
        let mut general = self.settings_card("通用", "随系统启动与后台运行");
        general = general.child(self.toggle_row(
            "开机自启",
            "登录后在后台自动开始采集",
            self.settings.launch_at_startup,
            |this, cx| {
                this.settings.launch_at_startup = !this.settings.launch_at_startup;
                cx.notify();
            },
            cx,
        ));
        root = root.child(general);

        // 关于
        root = root.child(
            components::card(&theme)
                .p(px(16.))
                .gap_2()
                .child(components::section_title("关于", &theme))
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(theme.text_2)
                        .child(format!(
                            "Desktop Monitor {} · Rust GPUI 版",
                            self.version
                        )),
                )
                .child(components::hint(
                    "存储：SQLite（rusqlite，WAL 模式，本地存储）",
                    &theme,
                ))
                .when_some(self.build_time.clone(), |el, time| {
                    el.child(components::hint(format!("构建于 {time}"), &theme))
                }),
        );

        root.into_any_element()
    }

    fn settings_card(&self, title: &str, desc: &str) -> gpui::Div {
        let theme = self.theme;
        components::card(&theme)
            .p(px(16.))
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(components::section_title(title, &theme))
                    .child(components::hint(desc, &theme)),
            )
    }

    fn field(
        &self,
        label: &str,
        hint: Option<&str>,
        input: &Option<Entity<TextInput>>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let _ = cx;
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(components::label_text(label, &theme))
                    .when_some(hint.map(|h| h.to_string()), |el, text| {
                        el.child(components::hint(text, &theme))
                    }),
            )
            .when_some(input.clone(), |el, input| el.child(input))
            .into_any_element()
    }

    fn date_mode_field(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let current = self.settings.schedule_date_mode.clone();
        let options = [
            ("auto", "自动（6 点前算前一天）"),
            ("today", "当天"),
            ("previous", "前一天"),
        ];

        let pills: Vec<AnyElement> = options
            .into_iter()
            .map(|(value, label)| {
                let selected = current == value;
                let value = value.to_string();
                div()
                    .id(format!("date-mode-{}", value))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.settings.schedule_date_mode = value.clone();
                        cx.notify();
                    }))
                    .child(components::pill(label, selected, &theme))
                    .into_any_element()
            })
            .collect();

        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(components::label_text("分析日期", &theme))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .children(pills),
            )
            .into_any_element()
    }

    fn toggle_row(
        &self,
        label: &str,
        hint: &str,
        enabled: bool,
        toggle: impl Fn(&mut DesktopMonitorApp, &mut Context<DesktopMonitorApp>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(components::label_text(label, &theme))
                    .child(components::hint(hint, &theme)),
            )
            .child(
                div()
                    .id(format!("toggle-{}", label))
                    .cursor_pointer()
                    .w(px(38.))
                    .h(px(22.))
                    .rounded(px(999.))
                    .bg(if enabled { theme.accent } else { theme.surface_3 })
                    .flex()
                    .items_center()
                    .px(px(3.))
                    .child(
                        div()
                            .size(px(16.))
                            .rounded(px(999.))
                            .bg(gpui::rgb(0xffffff))
                            .when(enabled, |el| el.ml_auto()),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| toggle(this, cx))),
            )
            .into_any_element()
    }

    fn settings_save(&mut self, cx: &mut Context<Self>) {
        let theme = self.theme;
        let mut config = self.core.runtime.config.get();

        config.analysis.api_key = text_of(&self.settings.api_key, cx).trim().to_string();
        config.analysis.base_url = text_of(&self.settings.base_url, cx).trim().to_string();
        config.analysis.model = text_of(&self.settings.model, cx).trim().to_string();
        config.analysis.custom_headers = text_of(&self.settings.custom_headers, cx).trim().to_string();
        config.analysis.schedule_time = text_of(&self.settings.schedule_time, cx).trim().to_string();
        config.analysis.schedule_date_mode = self.settings.schedule_date_mode.clone();
        config.analysis.auto_quarterly = self.settings.auto_quarterly;
        config.analysis.auto_yearly = self.settings.auto_yearly;
        config.analysis.max_screenshots_per_batch = text_of(&self.settings.max_screenshots, cx)
            .trim()
            .parse::<usize>()
            .unwrap_or(15)
            .clamp(1, 50);
        config.analysis.gap_threshold_minutes = text_of(&self.settings.gap_threshold, cx)
            .trim()
            .parse::<i64>()
            .unwrap_or(15)
            .clamp(1, 240);
        config.analysis.max_retries = text_of(&self.settings.max_retries, cx)
            .trim()
            .parse::<u32>()
            .unwrap_or(3)
            .min(10);
        config.analysis.task_memory_days = text_of(&self.settings.task_memory_days, cx)
            .trim()
            .parse::<i64>()
            .unwrap_or(3)
            .clamp(0, 60);

        config.monitoring.screenshots_dir = text_of(&self.settings.screenshots_dir, cx).trim().to_string();
        config.monitoring.monitoring_all_day = self.settings.monitoring_all_day;
        config.monitoring.screenshot_interval_ms =
            text_of(&self.settings.screenshot_interval, cx)
                .trim()
                .parse::<u64>()
                .unwrap_or(10)
                .max(1)
                * 60_000;
        config.monitoring.window_poll_interval_ms =
            text_of(&self.settings.window_poll, cx)
                .trim()
                .parse::<u64>()
                .unwrap_or(1000)
                .clamp(200, 60_000);
        config.monitoring.window_change_debounce_sec = text_of(&self.settings.window_debounce, cx)
            .trim()
            .parse::<u64>()
            .unwrap_or(3)
            .clamp(0, 60);
        config.monitoring.idle_timeout_minutes =
            text_of(&self.settings.idle_timeout, cx)
                .trim()
                .parse::<u64>()
                .unwrap_or(5);
        config.monitoring.monitoring_start_time = text_of(&self.settings.monitoring_start, cx).trim().to_string();
        config.monitoring.monitoring_end_time = text_of(&self.settings.monitoring_end, cx).trim().to_string();

        let retention = text_of(&self.settings.retention_days, cx)
            .trim()
            .parse::<i64>()
            .unwrap_or(30)
            .max(1);
        config.cleanup.retention_days = retention;
        config.general.launch_at_startup = self.settings.launch_at_startup;

        let mut errors = Vec::new();
        for (section, value) in [
            ("general", serde_json::to_value(&config.general)),
            ("monitoring", serde_json::to_value(&config.monitoring)),
            ("analysis", serde_json::to_value(&config.analysis)),
            ("cleanup", serde_json::to_value(&config.cleanup)),
        ] {
            match value {
                Ok(value) => {
                    if let Err(err) = self.core.runtime.config.set_section(section, value) {
                        errors.push(err);
                    }
                }
                Err(err) => errors.push(err.to_string()),
            }
        }

        // 保留天数改小后立即清理一次
        let core = self.core.clone();
        cx.spawn(async move |this, cx| {
            let _ = crate::spawn_blocking(move || {
                dm_core::monitors::screenshot::cleanup(&core.runtime);
            })
            .await;
            let _ = this.update(cx, |_this, cx| cx.notify());
        })
        .detach();

        if let Err(err) = crate::autostart::set(self.settings.launch_at_startup) {
            errors.push(err);
        }

        if errors.is_empty() {
            self.toast(components::Tone::Success, "配置已保存".into(), cx);
        } else {
            self.toast(
                components::Tone::Danger,
                format!("保存失败：{}", errors.join("；")),
                cx,
            );
        }

        let _ = theme;
        cx.notify();
    }

    /// 模型辅助操作：按当前表单拉取模型列表 / 真实校验所选模型
    fn model_actions(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let loading = self.settings.loading_models;
        let validating = self.settings.validating;

        let mut container = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(components::button(
                        "fetch-models",
                        if loading { "拉取中…" } else { "拉取模型列表" },
                        Some(icons::REFRESH),
                        ButtonKind::Secondary,
                        &theme,
                        loading,
                        cx.listener(|this, _, _, cx| this.fetch_models(cx)),
                    ))
                    .child(components::button(
                        "validate-model",
                        if validating { "验证中…" } else { "验证模型" },
                        Some(icons::CHECK),
                        ButtonKind::Secondary,
                        &theme,
                        validating,
                        cx.listener(|this, _, _, cx| this.validate_current_model(cx)),
                    ))
                    .when_some(self.settings.models_message.clone(), |el, message| {
                        el.child(components::hint(message, &theme))
                    }),
            );

        if !self.settings.models.is_empty() {
            let mut list = div().flex().flex_row().flex_wrap().gap_1();
            for name in self.settings.models.iter().take(40) {
                let target = name.clone();
                let selected = self
                    .settings
                    .model
                    .as_ref()
                    .map(|input| input.read(cx).value() == name.as_str())
                    .unwrap_or(false);
                list = list.child(
                    div()
                        .id(format!("model-{name}"))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.pick_model(target.clone(), cx);
                        }))
                        .child(components::pill(name.clone(), selected, &theme)),
                );
            }
            container = container.child(list);
        }

        container.into_any_element()
    }

    fn pick_model(&mut self, name: String, cx: &mut Context<Self>) {
        if let Some(input) = &self.settings.model {
            input.update(cx, |input, cx| {
                input.set_value(name.clone());
                cx.notify();
            });
        }
        cx.notify();
    }

    fn fetch_models(&mut self, cx: &mut Context<Self>) {
        let key = text_of(&self.settings.api_key, cx).trim().to_string();
        let base = text_of(&self.settings.base_url, cx).trim().to_string();
        let headers = text_of(&self.settings.custom_headers, cx).trim().to_string();

        self.settings.loading_models = true;
        self.settings.models_message = None;
        cx.notify();

        let task = dm_core::spawn(async move {
            dm_core::analyzer::llm::list_models(&key, &base, &headers).await
        });

        cx.spawn(async move |this, cx| {
            let result = task.await.unwrap_or_else(|err| Err(err.to_string()));
            let _ = this.update(cx, |this, cx| {
                this.settings.loading_models = false;
                match result {
                    Ok(catalog) => {
                        this.settings.models_message = Some(if catalog.supported {
                            format!("共 {} 个模型，点击填入", catalog.models.len())
                        } else {
                            catalog.message.clone()
                        });
                        this.settings.models = catalog.models;
                    }
                    Err(err) => {
                        this.settings.models.clear();
                        this.toast_error(err, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn validate_current_model(&mut self, cx: &mut Context<Self>) {
        let key = text_of(&self.settings.api_key, cx).trim().to_string();
        let base = text_of(&self.settings.base_url, cx).trim().to_string();
        let headers = text_of(&self.settings.custom_headers, cx).trim().to_string();
        let model = text_of(&self.settings.model, cx).trim().to_string();

        if model.is_empty() {
            self.toast(
                components::Tone::Warning,
                "请先填写或选择一个模型".into(),
                cx,
            );
            return;
        }

        self.settings.validating = true;
        cx.notify();

        let task = dm_core::spawn(async move {
            dm_core::analyzer::llm::validate_model(&key, &base, &model, &headers).await
        });

        cx.spawn(async move |this, cx| {
            let validation = task.await.unwrap_or_else(|err| {
                dm_core::analyzer::llm::ModelValidation {
                    ok: false,
                    message: err.to_string(),
                    latency_ms: 0,
                    model: None,
                    http_status: None,
                }
            });

            let _ = this.update(cx, |this, cx| {
                this.settings.validating = false;
                let message = if validation.ok {
                    format!("{}（{} ms）", validation.message, validation.latency_ms)
                } else {
                    validation.message.clone()
                };
                this.toast(
                    if validation.ok {
                        components::Tone::Success
                    } else {
                        components::Tone::Danger
                    },
                    message,
                    cx,
                );
                cx.notify();
            });
        })
        .detach();
    }

    fn run_cleanup(&mut self, cx: &mut Context<Self>) {
        let core = self.core.clone();
        cx.spawn(async move |this, cx| {
            let report = crate::spawn_blocking(move || {
                dm_core::monitors::screenshot::cleanup(&core.runtime)
            })
            .await;

            let _ = this.update(cx, |this, cx| match report {
                Ok(report) => {
                    let message = format!(
                        "清理完成：记录 {} 条、窗口 {} 条、文件 {} 个{}",
                        report.deleted_records,
                        report.deleted_windows,
                        report.deleted_files,
                        if report.failed_files > 0 {
                            format!("，{} 个文件删除失败", report.failed_files)
                        } else {
                            String::new()
                        }
                    );
                    this.toast(components::Tone::Success, message, cx);
                }
                Err(err) => this.toast_error(err.to_string(), cx),
            });
        })
        .detach();

        cx.notify();
    }
}

fn _unused(_: SharedString, _: crate::theme::Theme) {
    let _ = medium();
    let _ = semibold();
}
