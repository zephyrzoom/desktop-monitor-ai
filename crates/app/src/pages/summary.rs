//! 季度 / 年度汇总：选择任意周期查看，也可以手动触发重新生成。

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

pub struct SummaryState {
    pub kind_quarter: bool,
    /// 当前查看的年份 / 季度，季度页两个都生效
    pub year: i32,
    pub quarter: u32,
    pub loading: bool,
    pub content: Option<SummaryContent>,
    /// 已生成过汇总的周期标签，用于在选择器上打点
    pub available: Vec<String>,
}

impl Default for SummaryState {
    fn default() -> Self {
        let now = chrono::Local::now();
        Self {
            kind_quarter: true,
            year: chrono::Datelike::year(&now),
            quarter: (chrono::Datelike::month(&now) - 1) / 3 + 1,
            loading: false,
            content: None,
            available: Vec::new(),
        }
    }
}

impl SummaryState {
    fn label(&self, kind: SummaryKind) -> String {
        match kind {
            SummaryKind::Quarter => format!("{}-Q{}", self.year, self.quarter),
            SummaryKind::Year => self.year.to_string(),
        }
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
        if self.summary.kind_quarter != (kind == SummaryKind::Quarter) {
            // 切换页面时回到当前周期
            let now = chrono::Local::now();
            self.summary.kind_quarter = kind == SummaryKind::Quarter;
            self.summary.year = chrono::Datelike::year(&now);
            self.summary.quarter = (chrono::Datelike::month(&now) - 1) / 3 + 1;
            self.summary.content = None;
        }

        let label = self.summary.label(kind);
        let period_type = kind.period_type().to_string();
        let runtime = self.core.runtime.clone();
        self.summary.loading = true;

        cx.spawn(async move |this, cx| {
            let result = crate::spawn_blocking(move || {
                let rows: Vec<PeriodicSummary> = runtime
                    .db
                    .periodic_summaries_by_type(&period_type)
                    .unwrap_or_default();
                let available: Vec<String> =
                    rows.iter().map(|row| row.period_label.clone()).collect();
                let content = rows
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
                (available, content)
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
        let busy = self.is_busy();
        let period_label = self.summary.label(kind);

        let header = self.header(
            kind.title(),
            Some(kind.description().to_string()),
            Some(
                components::button(
                    "generate-summary",
                    if busy {
                        "生成中…"
                    } else if self.summary.available.contains(&period_label) {
                        "重新生成"
                    } else {
                        "生成汇总"
                    },
                    Some(icons::SPARKLES),
                    ButtonKind::Primary,
                    &theme,
                    busy,
                    cx.listener(move |this, _, _, cx| {
                        this.generate_summary(kind, cx);
                    }),
                )
                .into_any_element(),
            ),
            cx,
        );

        let mut root = div().flex().flex_col().gap(px(16.)).child(header);

        if let Some(card) = self.analysis_progress(cx) {
            root = root.child(card);
        }

        root = root.child(self.summary_toolbar(kind, cx));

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
                    root = root.child(self.quarter_content(&period_label, data, cx));
                }
                (Some(SummaryContent::Year(data)), SummaryKind::Year) => {
                    root = root.child(self.year_content(&period_label, data, cx));
                }
                _ => {
                    root = root.child(components::empty_state(
                        if kind == SummaryKind::Quarter {
                            icons::CHART
                        } else {
                            icons::LAYERS
                        },
                        format!("{} 还没有汇总", self.period_display(kind)),
                        "点击右上角「生成汇总」，AI 会读取该周期的日报内容整理成汇总",
                        &theme,
                    ));
                }
            }
        }

        root.into_any_element()
    }

    fn period_display(&self, kind: SummaryKind) -> String {
        match kind {
            SummaryKind::Quarter => {
                format!("{} 年第 {} 季度", self.summary.year, self.summary.quarter)
            }
            SummaryKind::Year => format!("{} 年", self.summary.year),
        }
    }

    /// 周期选择：年份左右切换；季度页再加 Q1~Q4，已生成的季度打绿点。
    fn summary_toolbar(&self, kind: SummaryKind, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let year = self.summary.year;
        let this_year = chrono::Datelike::year(&chrono::Local::now());

        let mut toolbar = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(components::icon_button(
                "prev-year",
                icons::CHEVRON_LEFT,
                &theme,
                year <= 2000,
                cx.listener(|this, _, _, cx| this.shift_year(-1, cx)),
            ))
            .child(
                div()
                    .min_w(px(64.))
                    .text_center()
                    .text_size(px(13.))
                    .font_weight(medium())
                    .text_color(theme.text)
                    .child(format!("{year} 年")),
            )
            .child(components::icon_button(
                "next-year",
                icons::CHEVRON_RIGHT,
                &theme,
                year >= this_year,
                cx.listener(|this, _, _, cx| this.shift_year(1, cx)),
            ));

        if kind == SummaryKind::Quarter {
            let mut quarters = div().flex().flex_row().items_center().gap_1();
            for quarter in 1..=4u32 {
                let label = format!("{year}-Q{quarter}");
                let selected = self.summary.quarter == quarter;
                let generated = self.summary.available.contains(&label);
                quarters = quarters.child(
                    div()
                        .id(format!("quarter-{quarter}"))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.select_quarter(quarter, cx);
                        }))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .px(px(10.))
                                .h(px(26.))
                                .rounded(px(999.))
                                .border_1()
                                .border_color(if selected {
                                    theme.accent
                                } else {
                                    theme.border
                                })
                                .bg(if selected {
                                    theme.accent_soft
                                } else {
                                    theme.surface
                                })
                                .text_size(px(12.))
                                .text_color(if selected {
                                    theme.accent
                                } else {
                                    theme.text_2
                                })
                                .child(format!("Q{quarter}"))
                                .when(generated, |el| {
                                    el.child(
                                        div()
                                            .size(px(5.))
                                            .rounded(px(999.))
                                            .bg(theme.success),
                                    )
                                }),
                        ),
                );
            }
            toolbar = toolbar
                .child(components::vertical_divider(&theme))
                .child(quarters);
        }

        components::card(&theme)
            .flex_row()
            .items_center()
            .gap_3()
            .px(px(14.))
            .py(px(8.))
            .child(toolbar)
            .child(div().flex_1())
            .child(components::hint(
                if self.summary.available.is_empty() {
                    "尚无已生成的汇总".to_string()
                } else {
                    format!("已生成 {} 个周期", self.summary.available.len())
                },
                &theme,
            ))
            .into_any_element()
    }

    fn shift_year(&mut self, delta: i32, cx: &mut Context<Self>) {
        let next = self.summary.year + delta;
        let this_year = chrono::Datelike::year(&chrono::Local::now());
        if next < 2000 || next > this_year {
            return;
        }
        self.summary.year = next;
        self.summary.content = None;
        self.load_summary(cx);
    }

    fn select_quarter(&mut self, quarter: u32, cx: &mut Context<Self>) {
        if self.summary.quarter == quarter {
            return;
        }
        self.summary.quarter = quarter;
        self.summary.content = None;
        self.load_summary(cx);
    }

    fn generate_summary(&mut self, kind: SummaryKind, cx: &mut Context<Self>) {
        let label = self.summary.label(kind);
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
                        this.toast(components::Tone::Success, "汇总已生成".into(), cx);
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
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(18.))
                        .font_weight(semibold())
                        .text_color(theme.text)
                        .child(format!("{} 工作汇总", format_quarter_label(label))),
                )
                .child(self.copy_button(build_quarter_text(label, data), cx)),
        );

        if !data.summary.trim().is_empty() {
            root = root.child(self.text_section("概述", vec![data.summary.clone()], None, cx));
        }
        if !data.highlights.is_empty() {
            root = root.child(self.text_section("工作亮点", data.highlights.clone(), None, cx));
        }
        if !data.problems.is_empty() {
            root = root.child(self.text_section(
                "工作中存在的主要问题和不足",
                data.problems.clone(),
                Some(icons::ALERT),
                cx,
            ));
        }
        if !data.improvements.is_empty() {
            root = root.child(self.text_section(
                "下一步的改进计划",
                data.improvements.clone(),
                Some(icons::CHECK),
                cx,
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

        root.into_any_element()
    }

    fn year_content(&self, label: &str, data: &YearSummary, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let mut root = div().flex().flex_col().gap(px(12.)).child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(18.))
                        .font_weight(semibold())
                        .text_color(theme.text)
                        .child(format!("{label} 年度工作总结")),
                )
                .child(self.copy_button(build_year_text(label, data), cx)),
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
            root = root.child(self.text_section("总结", vec![data.summary.clone()], None, cx));
        }

        root.into_any_element()
    }

    fn copy_button(&self, text: String, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let disabled = text.trim().is_empty();
        components::button(
            "copy-summary",
            "复制全文",
            Some(icons::COPY),
            ButtonKind::Secondary,
            &theme,
            disabled,
            cx.listener(move |this, _, _, cx| {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(text.clone()));
                this.toast(components::Tone::Success, "已复制到剪贴板".into(), cx);
            }),
        )
        .into_any_element()
    }

    fn text_section(
        &self,
        title: &str,
        items: Vec<String>,
        icon_data: Option<&'static [u8]>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let section_text = {
            let mut text = format!("【{title}】");
            if !items.is_empty() {
                text.push('\n');
                text.push_str(&numbered(&items));
            }
            text
        };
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
                    )
                    .child(div().flex_1())
                    .child(components::icon_button(
                        format!("copy-section-{title}"),
                        icons::COPY,
                        &theme,
                        false,
                        cx.listener(move |this, _, _, cx| {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                section_text.clone(),
                            ));
                            this.toast(components::Tone::Success, "已复制本节".into(), cx);
                        }),
                    )),
            )
            .child(div().flex().flex_col().gap(px(6.)).children(rows))
            .into_any_element()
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

fn numbered(items: &[String]) -> String {
    items
        .iter()
        .enumerate()
        .map(|(index, item)| format!("{}. {item}", index + 1))
        .collect::<Vec<_>>()
        .join("\n")
}

/// 与旧版 renderer 的「复制全文」保持一致的分节格式
fn build_quarter_text(label: &str, data: &QuarterSummary) -> String {
    let mut blocks = vec![format!("{}工作汇总", format_quarter_label(label))];
    if !data.summary.trim().is_empty() {
        blocks.push(format!("【概述】\n{}", data.summary));
    }
    if !data.highlights.is_empty() {
        blocks.push(format!("【工作亮点】\n{}", numbered(&data.highlights)));
    }
    if !data.problems.is_empty() {
        blocks.push(format!(
            "【工作中存在的主要问题和不足】\n{}",
            numbered(&data.problems)
        ));
    }
    if !data.improvements.is_empty() {
        blocks.push(format!(
            "【下一步的改进计划】\n{}",
            numbered(&data.improvements)
        ));
    }
    blocks.join("\n\n")
}

fn build_year_text(label: &str, data: &YearSummary) -> String {
    let mut blocks = vec![format!("{label} 年度工作总结")];
    if !data.opening.trim().is_empty() {
        blocks.push(data.opening.clone());
    }

    for (index, category) in data.categories.iter().enumerate() {
        let heading = format!("{}、{}", chinese_number(index), category.title);
        let items = category
            .items
            .iter()
            .enumerate()
            .map(|(item_index, item)| {
                format!(
                    "{}）{}\n{}",
                    item_index + 1,
                    item.subtitle,
                    item.description
                )
                .trim()
                .to_string()
            })
            .collect::<Vec<_>>()
            .join("\n\n");
        blocks.push(if items.is_empty() {
            heading
        } else {
            format!("{heading}\n\n{items}")
        });
    }

    if !data.summary.trim().is_empty() {
        blocks.push(format!("【总结】\n{}", data.summary));
    }
    blocks.join("\n\n")
}
