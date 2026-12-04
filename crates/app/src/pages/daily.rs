//! 日报：按日期查看 AI 工作总结，支持历史批量补算。

use std::sync::Arc;

use gpui::prelude::*;
use gpui::{div, px, AnyElement, Context, IntoElement};
use dm_core::db::DailyAnalysisResult;

use crate::app::DesktopMonitorApp;
use crate::components::{self, ButtonKind};
use crate::icons;
use crate::theme::{medium, semibold};
use crate::util;

#[derive(Default)]
pub struct DailyState {
    pub date: String,
    pub loading: bool,
    pub analysis: Option<DailyAnalysisResult>,
    pub analyzed_dates: Vec<String>,
    /// 日历弹层是否展开
    pub calendar_open: bool,
    pub calendar_year: i32,
    pub calendar_month: u32,
    /// 正在补算的范围标签
    pub batch_running: Option<String>,
    pub batch_message: Option<String>,
}

impl DesktopMonitorApp {
    pub fn load_daily(&mut self, cx: &mut Context<Self>) {
        if self.daily.date.is_empty() {
            self.daily.date = util::local_today();
        }
        let date = self.daily.date.clone();
        let runtime = self.core.runtime.clone();
        self.daily.loading = true;

        cx.spawn(async move |this, cx| {
            let (analysis, dates) = crate::spawn_blocking({
                let runtime = runtime.clone();
                let date = date.clone();
                move || {
                    let analysis = runtime
                        .db
                        .daily_analysis_by_date(&date)
                        .ok()
                        .flatten()
                        .and_then(|row| util::parse_daily_result(&row.result_json));
                    let mut dates: Vec<String> = runtime
                        .db
                        .all_daily_analysis()
                        .unwrap_or_default()
                        .into_iter()
                        .map(|row| row.date)
                        .collect();
                    dates.sort();
                    dates.reverse();
                    (analysis, dates)
                }
            })
            .await
            .unwrap_or((None, Vec::new()));

            let _ = this.update(cx, |this, cx| {
                this.daily.loading = false;
                this.daily.analysis = analysis;
                this.daily.analyzed_dates = dates;
                cx.notify();
            });
        })
        .detach();

        cx.notify();
    }

    fn goto_date(&mut self, date: String, cx: &mut Context<Self>) {
        if self.daily.date == date {
            return;
        }
        self.daily.date = date;
        self.daily.analysis = None;
        self.load_daily(cx);
    }

    pub fn render_daily(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let date = self.daily.date.clone();

        let header = self.header(
            "日报",
            Some("查看任意日期的工作总结，缺失的日期可以批量补算".into()),
            Some(self.analyze_button(&date, "分析这一天", cx)),
            cx,
        );

        let mut root = div().flex().flex_col().gap(px(16.)).child(header);

        // 分析/补算进行中：进度面板放在最上面，滚动时也能看到
        if let Some(card) = self.analysis_progress(cx) {
            root = root.child(card);
        }

        root = root.child(self.daily_toolbar(cx));

        if self.daily.calendar_open {
            root = root.child(self.calendar_card(cx));
        }

        // 批量补算
        root = root.child(self.batch_card(cx));

        if let Some(message) = self.daily.batch_message.clone() {
            root = root.child(components::alert(
                message,
                components::Tone::Info,
                &theme,
            ));
        }

        if self.daily.loading {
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
        } else if let Some(result) = &self.daily.analysis {
            root = root.child(self.daily_summary_card(result, &date, cx));
            root = root.child(self.work_items_card(result));
        } else {
            root = root.child(components::empty_state(
                icons::CALENDAR,
                format!("{} 暂无分析", util::format_date_label(&date)),
                "这一天还没有生成日报，可以直接分析现有记录，或用下方「批量补算」补齐",
                &theme,
            ));
        }

        root.into_any_element()
    }

    fn daily_toolbar(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let date = self.daily.date.clone();
        let prev = util::shift_date(&date, -1);
        let next = util::shift_date(&date, 1);
        let today = util::local_today();
        let can_next = next <= today;

        let pills: Vec<AnyElement> = self
            .daily
            .analyzed_dates
            .iter()
            .take(8)
            .map(|item| {
                let selected = item == &self.daily.date;
                let target = item.clone();
                div()
                    .id(format!("date-pill-{}", item))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.goto_date(target.clone(), cx);
                    }))
                    .child(components::pill(
                        item.chars().skip(5).collect::<String>(),
                        selected,
                        &theme,
                    ))
                    .into_any_element()
            })
            .collect();

        components::card(&theme)
            .flex_row()
            .items_center()
            .gap_3()
            .px(px(14.))
            .py(px(10.))
            .child(components::icon_button(
                "prev-day",
                icons::CHEVRON_LEFT,
                &theme,
                false,
                cx.listener(move |this, _, _, cx| {
                    this.goto_date(prev.clone(), cx);
                }),
            ))
            .child(
                div()
                    .id("open-calendar")
                    .min_w(px(150.))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .h(px(28.))
                    .rounded(px(7.))
                    .cursor_pointer()
                    .hover(move |style| style.bg(theme.surface_2))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_calendar(cx)))
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(medium())
                            .text_color(theme.text)
                            .child(util::format_date_label(&date)),
                    )
                    .child(icons::icon(
                        icons::CALENDAR,
                        13.,
                        theme.text_3,
                    )),
            )
            .child(components::icon_button(
                "next-day",
                icons::CHEVRON_RIGHT,
                &theme,
                !can_next,
                cx.listener(move |this, _, _, cx| {
                    this.goto_date(next.clone(), cx);
                }),
            ))
            .child(components::button(
                "today-button",
                "今天",
                None,
                ButtonKind::Ghost,
                &theme,
                date == today,
                cx.listener(move |this, _, _, cx| {
                    this.goto_date(util::local_today(), cx);
                }),
            ))
            .when(!pills.is_empty(), |el| {
                el.child(components::vertical_divider(&theme))
                    .child(components::hint("已分析", &theme))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .children(pills),
                    )
            })
            .into_any_element()
    }

    fn toggle_calendar(&mut self, cx: &mut Context<Self>) {
        self.daily.calendar_open = !self.daily.calendar_open;
        if self.daily.calendar_open {
            if let Some(date) = util::parse_date(&self.daily.date) {
                self.daily.calendar_year = chrono::Datelike::year(&date);
                self.daily.calendar_month = chrono::Datelike::month(&date);
            }
        }
        cx.notify();
    }

    fn shift_calendar_month(&mut self, delta: i32, cx: &mut Context<Self>) {
        let mut year = self.daily.calendar_year;
        let mut month = self.daily.calendar_month as i32 + delta;
        while month < 1 {
            month += 12;
            year -= 1;
        }
        while month > 12 {
            month -= 12;
            year += 1;
        }
        self.daily.calendar_year = year;
        self.daily.calendar_month = month as u32;
        cx.notify();
    }

    /// 月历：已分析的日期打点，点击切换选中日期
    fn calendar_card(&self, cx: &mut Context<Self>) -> AnyElement {
        use chrono::{Datelike, NaiveDate};

        let theme = self.theme;
        let year = self.daily.calendar_year;
        let month = self.daily.calendar_month;
        let today = util::local_today();
        let selected = self.daily.date.clone();

        let first = NaiveDate::from_ymd_opt(year, month, 1);
        let Some(first) = first else {
            return div().into_any_element();
        };
        let days_in_month = {
            let next = if month == 12 {
                NaiveDate::from_ymd_opt(year + 1, 1, 1)
            } else {
                NaiveDate::from_ymd_opt(year, month + 1, 1)
            };
            match next {
                Some(next) => (next - first).num_days(),
                None => 30,
            }
        };
        // 周一为一周起点（中文习惯），chrono 的 weekday 从周一开始编号
        let offset = first.weekday().num_days_from_monday() as i64;

        let mut grid = div().flex().flex_col().gap_1();
        let mut week = div().flex().flex_row().gap_1();
        for _ in 0..offset {
            week = week.child(div().size(px(34.)));
        }
        let mut column = offset;

        for day in 1..=days_in_month {
            let date = format!("{year:04}-{month:02}-{day:02}");
            let is_selected = date == selected;
            let is_today = date == today;
            let analyzed = self.daily.analyzed_dates.contains(&date);
            let target = date.clone();

            let cell = div()
                .id(format!("cal-{date}"))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .size(px(34.))
                .rounded(px(7.))
                .cursor_pointer()
                .when(is_selected, |el| el.bg(theme.accent))
                .when(!is_selected, |el| {
                    el.hover(move |style| style.bg(theme.surface_2))
                })
                .when(is_today && !is_selected, |el| {
                    el.border_1().border_color(theme.accent)
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.daily.calendar_open = false;
                    this.goto_date(target.clone(), cx);
                }))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(if is_selected { theme.surface } else { theme.text })
                        .child(format!("{day}")),
                )
                .when(analyzed, |el| {
                    el.child(
                        div()
                            .size(px(4.))
                            .rounded(px(999.))
                            .bg(if is_selected {
                                theme.surface
                            } else {
                                theme.success
                            }),
                    )
                });

            week = week.child(cell);
            column += 1;
            if column % 7 == 0 {
                grid = grid.child(week);
                week = div().flex().flex_row().gap_1();
            }
        }
        if column % 7 != 0 {
            while column % 7 != 0 {
                week = week.child(div().size(px(34.)));
                column += 1;
            }
            grid = grid.child(week);
        }

        let mut header = div().flex().flex_row().gap_1();
        for label in ["一", "二", "三", "四", "五", "六", "日"] {
            header = header.child(
                div()
                    .size(px(34.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(11.))
                    .text_color(theme.text_3)
                    .child(label),
            );
        }

        components::card(&theme)
            .p(px(12.))
            .gap(px(8.))
            .child(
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
                            .child(components::icon_button(
                                "cal-prev",
                                icons::CHEVRON_LEFT,
                                &theme,
                                false,
                                cx.listener(|this, _, _, cx| this.shift_calendar_month(-1, cx)),
                            ))
                            .child(
                                div()
                                    .min_w(px(96.))
                                    .text_center()
                                    .text_size(px(13.))
                                    .font_weight(medium())
                                    .text_color(theme.text)
                                    .child(format!("{year} 年 {month} 月")),
                            )
                            .child(components::icon_button(
                                "cal-next",
                                icons::CHEVRON_RIGHT,
                                &theme,
                                false,
                                cx.listener(|this, _, _, cx| this.shift_calendar_month(1, cx)),
                            )),
                    )
                    .child(components::button(
                        "cal-today",
                        "今天",
                        None,
                        ButtonKind::Ghost,
                        &theme,
                        false,
                        cx.listener(|this, _, _, cx| {
                            this.daily.calendar_open = false;
                            this.goto_date(util::local_today(), cx);
                        }),
                    )),
            )
            .child(header)
            .child(grid)
            .child(components::hint("绿点表示该日期已有日报", &theme))
            .into_any_element()
    }

    fn batch_card(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let busy = self.is_busy();
        let running = self.daily.batch_running.clone();

        let label = match &running {
            Some(range) => format!("正在批量补算（{range}）…"),
            None => "批量补算历史日报：缺失的补上，已有的覆盖重写（不含今天）".to_string(),
        };

        let mut card = components::card(&theme).p(px(14.)).gap_2().child(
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
                        .child(icons::icon(icons::HISTORY, 15., theme.text_2))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(theme.text_2)
                                .child(label),
                        ),
                ),
        );

        let mut actions = div().flex().flex_row().items_center().gap_2();
        for (idx, (label, days)) in [("最近 7 天", Some(7i64)), ("最近 30 天", Some(30)), ("全部历史", None)]
            .into_iter()
            .enumerate()
        {
            let range_label = label.to_string();
            let days_value = days;
            actions = actions.child(components::button(
                idx,
                label,
                None,
                ButtonKind::Secondary,
                &theme,
                busy,
                cx.listener(move |this, _, _, cx| {
                    this.run_rerun(days_value, range_label.clone(), cx);
                }),
            ));
        }

        card = card.child(actions);
        card.into_any_element()
    }

    fn run_rerun(&mut self, days: Option<i64>, label: String, cx: &mut Context<Self>) {
        if !self.core.runtime.begin_analysis("rerun", &label) {
            self.toast(
                components::Tone::Warning,
                "已有分析任务在执行".into(),
                cx,
            );
            return;
        }
        self.analyzing = Some(dm_core::AnalysisStatus {
            kind: "rerun".into(),
            target: label.clone(),
            cancelling: false,
        });
        self.daily.batch_running = Some(label.clone());
        self.daily.batch_message = None;

        let runtime = self.core.runtime.clone();
        let task = dm_core::spawn(async move {
            let outcome = dm_core::analyzer::rerun_daily(&runtime, days).await;
            runtime.end_analysis();
            outcome
        });
        cx.spawn(async move |this, cx| {
            let outcome = match task.await {
                Ok(outcome) => Some(outcome),
                Err(err) => {
                    let _ = this.update(cx, |this, cx| {
                        this.daily.batch_running = None;
                        this.analyzing = None;
                        this.toast_error(err.to_string(), cx);
                        this.load_daily(cx);
                        cx.notify();
                    });
                    None
                }
            };

            let Some(outcome) = outcome else {
                return;
            };

            let message = if outcome.cancelled {
                format!(
                    "已取消：完成 {}/{} 天，已完成的部分已保存",
                    outcome.succeeded, outcome.total
                )
            } else if outcome.total == 0 {
                "今天之前没有需要处理的日期".to_string()
            } else {
                format!(
                    "补算完成：共 {} 天（补算 {} 天，重写 {} 天），成功 {} 天",
                    outcome.total,
                    outcome.filled,
                    outcome.total - outcome.filled,
                    outcome.succeeded
                )
            };

            let _ = this.update(cx, |this, cx| {
                this.daily.batch_running = None;
                this.daily.batch_message = Some(message);
                this.analyzing = None;
                this.load_daily(cx);
                this.toast(components::Tone::Success, msg_completed(&outcome), cx);
                cx.notify();
            });
        })
        .detach();

        cx.notify();
    }

    fn daily_summary_card(
        &self,
        result: &DailyAnalysisResult,
        date: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let items: Vec<AnyElement> = result
            .summary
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

        let date = date.to_string();
        components::card(&theme)
            .p(px(16.))
            .gap(px(10.))
            .child(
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
                            .child(icons::icon(icons::FILE_TEXT, 15., theme.accent))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(semibold())
                                    .text_color(theme.text)
                                    .child(format!(
                                        "{} 的工作总结",
                                        util::format_date_label(&date)
                                    )),
                            ),
                    )
                    .child(components::button(
                        "reanalyze",
                        "重新分析",
                        Some(icons::REFRESH),
                        ButtonKind::Ghost,
                        &theme,
                        self.is_busy(),
                        cx.listener(move |this, _, _, cx| {
                            this.trigger_analysis(date.clone(), cx);
                        }),
                    )),
            )
            .child(div().flex().flex_col().gap(px(6.)).children(items))
            .into_any_element()
    }

    fn work_items_card(&self, result: &DailyAnalysisResult) -> AnyElement {
        let theme = self.theme;
        let rows: Vec<AnyElement> = result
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
                    .child(components::pill(item.category.clone(), false, &theme))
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
            .child(components::card(&theme).overflow_hidden().children(rows))
            .into_any_element()
    }
}

fn msg_completed(outcome: &dm_core::analyzer::RerunOutcome) -> String {
    if outcome.cancelled {
        "批量补算已取消".to_string()
    } else {
        "批量补算完成".to_string()
    }
}

#[allow(dead_code)]
fn runtime_of(core: &Arc<dm_core::AppCore>) -> Arc<dm_core::Runtime> {
    core.runtime.clone()
}
