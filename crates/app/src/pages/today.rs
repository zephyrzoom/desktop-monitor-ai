//! 今日概览：监控状态、当日统计、应用时长、AI 总结与工作内容。

use std::sync::Arc;

use gpui::prelude::*;
use gpui::{div, px, AnyElement, Context, IntoElement};
use dm_core::db::{AppUsage, DailyAnalysisResult};

use crate::app::DesktopMonitorApp;
use crate::components::{self, ButtonKind};
use crate::icons;
use crate::theme::{medium, semibold, Theme};
use crate::util;

#[derive(Default)]
pub struct TodayState {
    pub date: String,
    pub loading: bool,
    pub screenshots: i64,
    pub active_windows: usize,
    pub app_usage: Vec<AppUsage>,
    pub analysis: Option<DailyAnalysisResult>,
    pub usage_expanded: bool,
}

struct TodaySnapshot {
    date: String,
    screenshots: i64,
    active_windows: usize,
    app_usage: Vec<AppUsage>,
    analysis: Option<DailyAnalysisResult>,
}

impl DesktopMonitorApp {
    pub fn load_today(&mut self, cx: &mut Context<Self>) {
        if self.today.date.is_empty() {
            self.today.date = util::local_today();
        }
        let date = self.today.date.clone();
        let runtime = self.core.runtime.clone();

        cx.spawn(async move |this, cx| {
            let snapshot = run_snapshot(runtime, date).await;
            let _ = this.update(cx, |this, cx| {
                this.today.loading = false;
                this.today.date = snapshot.date;
                this.today.screenshots = snapshot.screenshots;
                this.today.active_windows = snapshot.active_windows;
                this.today.app_usage = snapshot.app_usage;
                this.today.analysis = snapshot.analysis;
                cx.notify();
            });
        })
        .detach();

        cx.notify();
    }

    pub fn render_today(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;

        let header = self.header(
            "今日概览",
            Some(util::format_date_label(&self.today.date)),
            Some(self.analyze_button(&self.today.date, "立即分析", cx)),
            cx,
        );

        let mut root = div().flex().flex_col().gap(px(16.)).child(header);

        root = root.child(self.monitor_card(cx));

        // 三张统计卡
        root = root.child(
            div()
                .flex()
                .flex_row()
                .gap(px(12.))
                .child(
                    div().flex_1().child(components::stat_card(
                        icons::IMAGE,
                        theme.accent,
                        theme.accent_soft,
                        "截图数量",
                        format!("{}", self.today.screenshots),
                        "张",
                        &theme,
                    )),
                )
                .child(
                    div().flex_1().child(components::stat_card(
                        icons::APP_WINDOW,
                        gpui::rgb(0x7b61ff),
                        gpui::rgba(0x7b61ff14),
                        "窗口记录",
                        format!("{}", self.today.active_windows),
                        "条",
                        &theme,
                    )),
                )
                .child(
                    div().flex_1().child(components::stat_card(
                        icons::MONITOR,
                        theme.success,
                        theme.success_soft,
                        "使用应用",
                        format!("{}", self.today.app_usage.len()),
                        "个",
                        &theme,
                    )),
                ),
        );

        // 应用使用时长
        if !self.today.app_usage.is_empty() {
            root = root.child(self.app_usage_card(cx));
        }

        // 分析进度
        if let Some(progress) = self.progress.clone() {
            if self
                .analyzing
                .as_ref()
                .map(|status| status.target == self.today.date)
                .unwrap_or(false)
            {
                root = root.child(self.progress_card(&progress, cx));
            }
        }

        // 分析结果
        match &self.today.analysis {
            Some(result) => {
                root = root.child(self.summary_card(result, "今日总结", cx));
                root = root.child(self.work_items_section(result, &theme));
            }
            None => {
                if self.today.loading {
                    root = root.child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .py(px(40.))
                            .text_size(px(13.))
                            .text_color(theme.text_2)
                            .child("加载中…"),
                    );
                } else if !self.is_busy() {
                    root = root.child(components::empty_state(
                        icons::SPARKLES,
                        "今天还没有分析结果",
                        "点击右上角「立即分析」，AI 会把今天的截图和窗口记录整理成工作小结",
                        &theme,
                    ));
                }
            }
        }

        root.into_any_element()
    }

    fn monitor_card(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let status = &self.monitor_status;
        let paused = status.is_paused;
        let running = status
            .monitors
            .iter()
            .any(|monitor| monitor.status == "running");

        let mut rows = Vec::new();
        for monitor in &status.monitors {
            let (label, dot) = match monitor.name.as_str() {
                "active-window" => ("窗口活动记录".to_string(), monitor.status.as_str()),
                "screenshot" => ("定时截图".to_string(), monitor.status.as_str()),
                other => (other.to_string(), monitor.status.as_str()),
            };
            let color = match dot {
                "running" => theme.success,
                "error" => theme.danger,
                _ => theme.text_3,
            };
            rows.push(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(div().size(px(7.)).rounded(px(999.)).bg(color))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(theme.text_2)
                            .child(label),
                    )
                    .into_any_element(),
            );
        }

        let action = if running && !paused {
            components::button(
                "monitor-stop",
                "暂停监控",
                Some(icons::PAUSE),
                ButtonKind::Secondary,
                &theme,
                false,
                cx.listener(|this, _, _, cx| {
                    this.core.monitors.stop_all();
                    this.monitor_status = this.core.monitors.get_status();
                    cx.notify();
                }),
            )
            .into_any_element()
        } else {
            components::button(
                "monitor-start",
                "开始监控",
                Some(icons::PLAY),
                ButtonKind::Primary,
                &theme,
                false,
                cx.listener(|this, _, _, cx| {
                    this.core.monitors.start_all();
                    this.monitor_status = this.core.monitors.get_status();
                    cx.notify();
                }),
            )
            .into_any_element()
        };

        components::card(&theme)
            .flex_row()
            .items_center()
            .gap_4()
            .px(px(16.))
            .py(px(12.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(semibold())
                                    .text_color(theme.text)
                                    .child(if paused { "监控已暂停" } else { "监控运行中" }),
                            )
                            .when(paused, |el| {
                                el.child(components::pill("暂停", true, &theme))
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_4()
                            .children(rows),
                    ),
            )
            .child(div().flex_1())
            .child(action)
            .into_any_element()
    }

    fn app_usage_card(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let usage = &self.today.app_usage;
        let max = usage.iter().map(|app| app.total_duration_ms).max().unwrap_or(0);
        let visible = if self.today.usage_expanded {
            usage.len()
        } else {
            usage.len().min(5)
        };

        let rows: Vec<AnyElement> = usage
            .iter()
            .take(visible)
            .map(|app| {
                let ratio = if max > 0 {
                    app.total_duration_ms as f32 / max as f32
                } else {
                    0.
                };
                components::usage_row(
                    app.app_name.clone(),
                    ratio,
                    util::format_duration(app.total_duration_ms),
                    &theme,
                )
                .into_any_element()
            })
            .collect();

        let mut card = components::card(&theme).p(px(16.)).gap(px(10.)).child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(icons::icon(icons::MONITOR, 15., theme.text_2))
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(semibold())
                                .text_color(theme.text)
                                .child("应用使用时长"),
                        ),
                )
                .child(components::hint("按累计时长排序", &theme)),
        );

        card = card.children(rows);

        if usage.len() > 5 {
            let remain = usage.len() - 5;
            card = card.child(
                div().child(components::button(
                    "usage-toggle",
                    if self.today.usage_expanded {
                        "收起".to_string()
                    } else {
                        format!("展开其余 {remain} 个应用")
                    },
                    Some(if self.today.usage_expanded {
                        icons::CHEVRON_DOWN
                    } else {
                        icons::CHEVRON_DOWN
                    }),
                    ButtonKind::Ghost,
                    &theme,
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.today.usage_expanded = !this.today.usage_expanded;
                        cx.notify();
                    }),
                )),
            );
        }

        card.into_any_element()
    }

    fn progress_card(
        &self,
        progress: &dm_core::db::AnalysisProgress,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let ratio = if progress.total > 0 {
            progress.current as f32 / progress.total as f32
        } else {
            0.
        };
        let cancelling = self
            .analyzing
            .as_ref()
            .map(|status| status.cancelling)
            .unwrap_or(false);

        components::card(&theme)
            .p(px(16.))
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(medium())
                            .text_color(theme.text)
                            .child(format!("正在分析今日工作 · {}", progress.step)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_3()
                            .child(components::hint(
                                format!("{}/{}", progress.current, progress.total),
                                &theme,
                            ))
                            .child(components::button(
                                "cancel-analysis",
                                if cancelling { "取消中…" } else { "终止" },
                                None,
                                ButtonKind::Ghost,
                                &theme,
                                cancelling,
                                cx.listener(|this, _, _, cx| this.cancel_analysis(cx)),
                            )),
                    ),
            )
            .child(components::progress_bar(ratio, &theme))
            .into_any_element()
    }

    fn summary_card(
        &self,
        result: &DailyAnalysisResult,
        title: &str,
        _cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let items = util::summary_items(result);

        let list: Vec<AnyElement> = items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                div()
                    .flex()
                    .flex_row()
                    .items_start()
                    .gap_2()
                    .child(
                        div()
                            .mt(px(1.))
                            .text_size(px(12.))
                            .font_weight(medium())
                            .text_color(theme.accent)
                            .child(format!("{}.", index + 1)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(13.))
                            .line_height(px(21.))
                            .text_color(theme.text)
                            .child(item.clone()),
                    )
                    .into_any_element()
            })
            .collect();

        components::card(&theme)
            .p(px(16.))
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(icons::icon(icons::SPARKLES, 15., theme.accent))
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(semibold())
                            .text_color(theme.text)
                            .child(title.to_string()),
                    ),
            )
            .child(div().flex().flex_col().gap(px(6.)).children(list))
            .into_any_element()
    }

    fn work_items_section(&self, result: &DailyAnalysisResult, _theme: &Theme) -> AnyElement {
        let theme = self.theme;
        let items: Vec<AnyElement> = result
            .work_items
            .iter()
            .map(|item| {
                div()
                    .flex()
                    .flex_row()
                    .items_start()
                    .gap_3()
                    .px(px(16.))
                    .py(px(11.))
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .w(px(96.))
                            .flex_shrink_0()
                            .text_size(px(12.))
                            .text_color(theme.text_3)
                            .child(item.time_range.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(13.))
                            .line_height(px(20.))
                            .text_color(theme.text)
                            .child(item.activity.clone()),
                    )
                    .child(
                        div()
                            .w(px(120.))
                            .flex_shrink_0()
                            .text_size(px(12.))
                            .text_color(theme.text_2)
                            .child(item.app.clone()),
                    )
                    .child(div().child(components::pill(
                        item.category.clone(),
                        false,
                        &theme,
                    )))
                    .into_any_element()
            })
            .collect();

        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(semibold())
                            .text_color(theme.text)
                            .child("工作内容"),
                    )
                    .child(components::hint(
                        format!("共 {} 段", result.work_items.len()),
                        &theme,
                    )),
            )
            .child(components::card(&theme).overflow_hidden().children(items))
            .into_any_element()
    }
}

async fn run_snapshot(runtime: Arc<dm_core::Runtime>, date: String) -> TodaySnapshot {
    let task_date = date.clone();
    let result = crate::spawn_blocking(move || {
        let screenshots = runtime
            .db
            .screenshot_count_by_date(&task_date)
            .unwrap_or(0);
        let windows = runtime
            .db
            .active_windows_by_date(&task_date)
            .unwrap_or_default();
        let app_usage = runtime.db.app_usage_by_date(&task_date).unwrap_or_default();
        let analysis = runtime
            .db
            .daily_analysis_by_date(&task_date)
            .ok()
            .flatten()
            .and_then(|row| util::parse_daily_result(&row.result_json));
        TodaySnapshot {
            date: task_date,
            screenshots,
            active_windows: windows.len(),
            app_usage,
            analysis,
        }
    })
    .await;

    result.unwrap_or(TodaySnapshot {
        date,
        screenshots: 0,
        active_windows: 0,
        app_usage: Vec::new(),
        analysis: None,
    })
}
