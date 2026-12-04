//! 季度 / 年度汇总：查看已生成汇总，也可以手动触发重新生成。

use serde::Deserialize;

use gpui::prelude::*;
use gpui::{div, px, AnyElement, Context, IntoElement};
use dm_core::db::PeriodicSummary;

use crate::app::{DesktopMonitorApp, Page};
use crate::components::{self, ButtonKind};
use crate::icons;
use crate::theme::{medium, semibold};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SummaryKind {
    Quarter,
    Year,
}

impl SummaryKind {
    fn period_type(self) -> &'static str {
        match self {
            SummaryKind::Quarter => "quarter",
            SummaryKind::Year => "year",
        }
    }

    fn title(self) -> &'static str {
        match self {
            SummaryKind::Quarter => "季度汇总",
            SummaryKind::Year => "年度汇总",
        }
    }

    fn description(self) -> &'static str {
        match self {
            SummaryKind::Quarter => "按季度汇总日报内容，生成工作亮点、问题与改进计划",
            SummaryKind::Year => "按年度归纳主要工作事迹，形成年度总结",
        }
    }
}

#[derive(Default, Deserialize, Clone)]
pub struct QuarterSummary {
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub highlights: Vec<String>,
    #[serde(default)]
    pub problems: Vec<String>,
    #[serde(default)]
    pub improvements: Vec<String>,
}

#[derive(Default, Deserialize, Clone)]
pub struct YearCategoryItem {
    #[serde(default)]
    pub subtitle: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Default, Deserialize, Clone)]
pub struct YearCategory {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub items: Vec<YearCategoryItem>,
}

#[derive(Default, Deserialize, Clone)]
pub struct YearSummary {
    #[serde(default)]
    pub opening: String,
    #[serde(default)]
    pub categories: Vec<YearCategory>,
    #[serde(default)]
    pub summary: String,
}

#[derive(Clone)]
pub enum SummaryContent {
    Quarter(QuarterSummary),
    Year(YearSummary),
}

#[derive(Default)]
pub struct SummaryState {
    pub kind_quarter: bool,
    pub label: String,
    pub loading: bool,
    pub content: Option<SummaryContent>,
    pub available: Vec<String>,
    pub raw_error: Option<String>,
}

impl Default for SummaryKind {
    fn default() -> Self {
        SummaryKind::Quarter
    }
}

impl DesktopMonitorApp {
    fn current_kind(&self) -> SummaryKind {
        match self.page {
            Page::Yearly => SummaryKind::Year,
            _ => SummaryKind::Quarter,
        }
    }

    pub fn load_summary(&mut self, cx: &mut Context<Self>) {
        let kind = self.current_kind();
        if self.summary.label.is_empty() || self.summary.kind_quarter != (kind == SummaryKind::Quarter)
        {
            self.summary.kind_quarter = kind == SummaryKind::Quarter;
            self.summary.label = default_label(kind);
            self.summary.content = None;
        }

        let label = self.summary.label.clone();
        let period_type = kind.period_type().to_string();
        let runtime = self.core.runtime.clone();
        self.summary.loading = true;

        cx.spawn(async move |this, cx| {
            let result = crate::spawn_blocking(move || {
                let rows: Vec<PeriodicSummary> = runtime
                    .db
                    .periodic_summaries_by_type(&period_type)
                    .unwrap_or_default();
                let available: Vec<String> = rows.iter().map(|row| row.period_label.clone()).collect();
                let current = rows
                    .into_iter()
                    .find(|row| row.period_label == label)
                    .and_then(|row| {
                        if period_type == "quarter" {
                            serde_json::from_str::<QuarterSummary>(&row.result_json)
                                .ok()
                                .map(SummaryContent::Quarter)
                        } else {
                            serde_json::from_str::<YearSummary>(&row.result_json)
                                .ok()
                                .map(SummaryContent::Year)
                        }
                    });
                (available, current)
            })
            .await
            .unwrap_or((Vec::new(), None));

            let _ = this.update(cx, |this, cx| {
                this.summary.loading = false;
                this.summary.available = result.0;
                this.summary.content = result.1;
                cx.notify();
            });
        })
        .detach();

        cx.notify();
    }

    pub fn render_quarterly(&self, cx: &mut Context<Self>) -> AnyElement {
        self.render_summary_page(SummaryKind::Quarter, cx)
    }

    pub fn render_yearly(&self, cx: &mut Context<Self>) -> AnyElement {
        self.render_summary_page(SummaryKind::Year, cx)
    }

    fn render_summary_page(&self, kind: SummaryKind, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let label = self.summary.label.clone();
        let busy = self.is_busy();

        let header = self.header(
            kind.title(),
            Some(kind.description().to_string()),
            Some(components::button(
                "generate-summary",
                "生成汇总",
                Some(icons::SPARKLES),
                ButtonKind::Primary,
                &theme,
                busy,
                cx.listener(move |this, _, _, cx| {
                    this.generate_summary(kind, cx);
                }),
            )
            .into_any_element()),
            cx,
        );

        let mut root = div().flex().flex_col().gap(px(16.)).child(header);

        root = root.child(self.summary_toolbar(kind, cx));

        if let Some(error) = self.summary.raw_error.clone() {
            root = root.child(components::alert(
                error,
                components::Tone::Danger,
                &theme,
            ));
        }

        if self.summary.loading {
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
        } else {
            match (&self.summary.content, kind) {
                (Some(SummaryContent::Quarter(data)), SummaryKind::Quarter) => {
                    root = root.child(self.quarter_content(&label, data, cx));
                }
                (Some(SummaryContent::Year(data)), SummaryKind::Year) => {
                    root = root.child(self.year_content(&label, data, cx));
                }
                _ => {
                    root = root.child(components::empty_state(
                        if kind == SummaryKind::Quarter {
                            icons::CHART
                        } else {
                            icons::LAYERS
                        },
                        format!("{} 还没有汇总", label),
                        "点击右上角「生成汇总」，AI 会读取该周期的日报内容整理成汇总",
                        &theme,
                    ));
                }
            }
        }

        root.into_any_element()
    }

    fn summary_toolbar(&self, kind: SummaryKind, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let mut pills: Vec<AnyElement> = Vec::new();

        for item in self.summary.available.iter().take(10) {
            let selected = item == &self.summary.label;
            let target = item.clone();
            let label = if kind == SummaryKind::Quarter {
                format_quarter_label(item)
            } else {
                format!("{item} 年")
            };
            pills.push(
                div()
                    .id(format!("summary-pill-{}", item))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.select_summary(target.clone(), cx);
                    }))
                    .child(components::pill(label, selected, &theme))
                    .into_any_element(),
            );
        }

        let current_label = if kind == SummaryKind::Quarter {
            format_quarter_label(&self.summary.label)
        } else {
            format!("{} 年", self.summary.label)
        };

        components::card(&theme)
            .flex_row()
            .items_center()
            .gap_3()
            .px(px(14.))
            .py(px(10.))
            .child(
                div()
                    .text_size(px(13.))
                    .font_weight(medium())
                    .text_color(theme.text)
                    .child(current_label),
            )
            .when(!pills.is_empty(), |el| {
                el.child(components::vertical_divider(&theme))
                    .child(components::hint("已生成", &theme))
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

    fn select_summary(&mut self, label: String, cx: &mut Context<Self>) {
        if self.summary.label == label {
            return;
        }
        self.summary.label = label;
        self.load_summary(cx);
    }

    fn generate_summary(&mut self, kind: SummaryKind, cx: &mut Context<Self>) {
        let label = self.summary.label.clone();
        if !self.core.runtime.begin_analysis("summary", &label) {
            self.toast(
                components::Tone::Warning,
                "已有分析任务在执行".into(),
                cx,
            );
            return;
        }

        self.analyzing = Some(dm_core::AnalysisStatus {
            kind: "summary".into(),
            target: label.clone(),
            cancelling: false,
        });

        let runtime = self.core.runtime.clone();
        let task = dm_core::spawn(async move {
            let result = match kind {
                SummaryKind::Quarter => match parse_quarter(&label) {
                    Some((year, quarter)) => {
                        dm_core::analyzer::generate_quarterly(&runtime, year, quarter).await
                    }
                    None => Err(format!("无法解析季度标签: {label}")),
                },
                SummaryKind::Year => match label.parse::<i32>() {
                    Ok(year) => dm_core::analyzer::generate_yearly(&runtime, year).await,
                    Err(_) => Err(format!("无法解析年度标签: {label}")),
                },
            };
            runtime.end_analysis();
            result
        });

        cx.spawn(async move |this, cx| {
            let result = task.await.unwrap_or_else(|err| Err(err.to_string()));

            let _ = this.update(cx, |this, cx| {
                this.analyzing = None;
                match result {
                    Ok(true) => {
                        this.toast(
                            components::Tone::Success,
                            "汇总已生成".into(),
                            cx,
                        );
                    }
                    Ok(false) => {
                        this.toast(
                            components::Tone::Warning,
                            "该周期没有可用的日报内容".into(),
                            cx,
                        );
                    }
                    Err(err) if dm_core::analyzer::is_cancelled_error(&err) => {}
                    Err(err) => {
                        this.toast_error(err, cx);
                    }
                }
                this.load_summary(cx);
            });
        })
        .detach();

        cx.notify();
    }

    fn quarter_content(
        &self,
        label: &str,
        data: &QuarterSummary,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let mut root = div().flex().flex_col().gap(px(12.)).child(
            div()
                .text_size(px(18.))
                .font_weight(semibold())
                .text_color(theme.text)
                .child(format!("{} 工作汇总", format_quarter_label(label))),
        );

        if !data.summary.trim().is_empty() {
            root = root.child(self.text_section("概述", vec![data.summary.clone()], None));
        }
        if !data.highlights.is_empty() {
            root = root.child(self.text_section(
                "工作亮点",
                data.highlights.clone(),
                None,
            ));
        }
        if !data.problems.is_empty() {
            root = root.child(self.text_section(
                "工作中存在的主要问题和不足",
                data.problems.clone(),
                Some(icons::ALERT),
            ));
        }
        if !data.improvements.is_empty() {
            root = root.child(self.text_section(
                "下一步的改进计划",
                data.improvements.clone(),
                Some(icons::CHECK),
            ));
        }

        if data.summary.trim().is_empty()
            && data.highlights.is_empty()
            && data.problems.is_empty()
            && data.improvements.is_empty()
        {
            root = root.child(components::empty_state(
                icons::CHART,
                "汇总内容为空",
                "可以点击右上角「生成汇总」重新生成",
                &theme,
            ));
        }

        let _ = cx;
        root.into_any_element()
    }

    fn year_content(&self, label: &str, data: &YearSummary, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let mut root = div().flex().flex_col().gap(px(12.)).child(
            div()
                .text_size(px(18.))
                .font_weight(semibold())
                .text_color(theme.text)
                .child(format!("{label} 年度工作总结")),
        );

        if !data.opening.trim().is_empty() {
            root = root.child(
                div()
                    .text_size(px(13.))
                    .line_height(px(22.))
                    .text_color(theme.text_2)
                    .child(data.opening.clone()),
            );
        }

        for (index, category) in data.categories.iter().enumerate() {
            let mut block = components::card(&theme).p(px(16.)).gap_2().child(
                div()
                    .text_size(px(14.))
                    .font_weight(semibold())
                    .text_color(theme.text)
                    .child(format!("{}、{}", chinese_number(index), category.title)),
            );

            for (item_index, item) in category.items.iter().enumerate() {
                block = block.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .pt(px(6.))
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(medium())
                                .text_color(theme.text)
                                .child(format!("{}）{}", item_index + 1, item.subtitle)),
                        )
                        .child(
                            div()
                                .text_size(px(12.5))
                                .line_height(px(20.))
                                .text_color(theme.text_2)
                                .child(item.description.clone()),
                        ),
                );
            }

            root = root.child(block);
        }

        if !data.summary.trim().is_empty() {
            root = root.child(self.text_section("总结", vec![data.summary.clone()], None));
        }

        let _ = cx;
        root.into_any_element()
    }

    fn text_section(
        &self,
        title: &str,
        items: Vec<String>,
        icon_data: Option<&'static [u8]>,
    ) -> AnyElement {
        let theme = self.theme;
        let rows: Vec<AnyElement> = items
            .into_iter()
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
                            .child(item),
                    )
                    .into_any_element()
            })
            .collect();

        components::card(&theme)
            .p(px(16.))
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .when_some(icon_data, |el, data| {
                        el.child(icons::icon(data, 14., theme.text_2))
                    })
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(semibold())
                            .text_color(theme.text)
                            .child(title.to_string()),
                    ),
            )
            .child(div().flex().flex_col().gap(px(6.)).children(rows))
            .into_any_element()
    }
}

fn default_label(kind: SummaryKind) -> String {
    let now = chrono::Local::now();
    match kind {
        SummaryKind::Quarter => {
            let quarter = (chrono::Datelike::month(&now) - 1) / 3 + 1;
            format!("{}-Q{}", chrono::Datelike::year(&now), quarter)
        }
        SummaryKind::Year => chrono::Datelike::year(&now).to_string(),
    }
}

fn parse_quarter(label: &str) -> Option<(i32, u32)> {
    let (year, quarter) = label.split_once("-Q")?;
    Some((year.parse().ok()?, quarter.parse().ok()?))
}

fn format_quarter_label(label: &str) -> String {
    match parse_quarter(label) {
        Some((year, quarter)) => {
            let names = ["第一季度", "第二季度", "第三季度", "第四季度"];
            let name = names
                .get(quarter.saturating_sub(1) as usize)
                .copied()
                .unwrap_or("季度");
            format!("{year} 年{name}")
        }
        None => label.to_string(),
    }
}

fn chinese_number(index: usize) -> String {
    const NUMBERS: [&str; 10] = ["一", "二", "三", "四", "五", "六", "七", "八", "九", "十"];
    NUMBERS
        .get(index)
        .map(|value| value.to_string())
        .unwrap_or_else(|| (index + 1).to_string())
}
