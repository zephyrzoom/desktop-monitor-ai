use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    div, px, AnyElement, Context, IntoElement, Render, SharedString, Window,
};
use dm_core::db::{AnalysisProgress, MonitorStatus};
use dm_core::{AnalysisStatus, AppCore, CoreEvent};

use crate::components::{self, ButtonKind};
use crate::icons;
use crate::pages;
use crate::theme::{medium, semibold, FONT_UI, Theme};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Today,
    Daily,
    Quarterly,
    Yearly,
    Settings,
}

impl Page {
    fn title(self) -> &'static str {
        match self {
            Page::Today => "今日概览",
            Page::Daily => "日报",
            Page::Quarterly => "季度汇总",
            Page::Yearly => "年度汇总",
            Page::Settings => "配置",
        }
    }

    fn icon(self) -> &'static [u8] {
        match self {
            Page::Today => icons::ACTIVITY,
            Page::Daily => icons::FILE_TEXT,
            Page::Quarterly => icons::CHART,
            Page::Yearly => icons::LAYERS,
            Page::Settings => icons::SLIDERS,
        }
    }
}

pub struct DesktopMonitorApp {
    pub core: Arc<AppCore>,
    pub theme: Theme,
    pub page: Page,

    pub monitor_status: MonitorStatus,
    pub analyzing: Option<AnalysisStatus>,
    pub progress: Option<AnalysisProgress>,

    pub today: pages::today::TodayState,
    pub daily: pages::daily::DailyState,
    pub summary: pages::summary::SummaryState,
    pub settings: pages::settings::SettingsState,

    pub version: SharedString,
    pub build_time: Option<SharedString>,
    /// 页面级提示条（保存成功 / 分析失败等）
    pub notice: Option<(components::Tone, String)>,
}

impl DesktopMonitorApp {
    pub fn new(core: Arc<AppCore>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let theme = Theme::for_appearance(window.appearance());
        cx.set_global(theme);

        let monitor_status = core.monitors.get_status();
        let analyzing = core.runtime.analysis_status();

        let mut app = Self {
            core,
            theme,
            page: Page::Today,
            monitor_status,
            analyzing,
            progress: None,
            today: pages::today::TodayState::default(),
            daily: pages::daily::DailyState::default(),
            summary: pages::summary::SummaryState::default(),
            settings: pages::settings::SettingsState::default(),
            version: format!("v{}", env!("CARGO_PKG_VERSION")).into(),
            build_time: option_env!("BUILD_TIME").map(|s| s.into()),
            notice: None,
        };

        app.subscribe_events(cx);
        app.load_current_page(cx);
        let core = app.core.clone();
        app.settings_load(core, cx);
        app
    }

    fn subscribe_events(&mut self, cx: &mut Context<Self>) {
        let mut receiver = self.core.runtime.subscribe();
        cx.spawn(async move |this, cx| {
            loop {
                match receiver.recv().await {
                    Ok(event) => {
                        let keep = this.update(cx, |this, cx| {
                            this.handle_core_event(event, cx);
                            cx.notify();
                        });
                        if keep.is_err() {
                            break;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(_) => break,
                }
            }
        })
        .detach();
    }

    fn handle_core_event(&mut self, event: CoreEvent, cx: &mut Context<Self>) {
        match event {
            CoreEvent::MonitorStatus(status) => {
                self.monitor_status = status;
            }
            CoreEvent::AnalysisStarted(status) => {
                self.analyzing = Some(status);
                self.progress = None;
            }
            CoreEvent::AnalysisProgress(progress) => {
                self.progress = Some(progress);
            }
            CoreEvent::AnalysisCancelling(status) => {
                self.analyzing = Some(status);
            }
            CoreEvent::AnalysisFinished(_) => {
                self.analyzing = None;
                self.progress = None;
                self.refresh_after_analysis(cx);
            }
            CoreEvent::AnalysisResult(_) => {
                self.refresh_after_analysis(cx);
            }
            CoreEvent::SummaryResult(_) => {
                self.refresh_after_analysis(cx);
            }
        }
    }

    fn refresh_after_analysis(&mut self, cx: &mut Context<Self>) {
        self.load_current_page(cx);
    }

    pub fn load_current_page(&mut self, cx: &mut Context<Self>) {
        match self.page {
            Page::Today => self.load_today(cx),
            Page::Daily => self.load_daily(cx),
            Page::Quarterly | Page::Yearly => self.load_summary(cx),
            Page::Settings => {}
        }
    }

    pub fn switch_page(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.page == page {
            return;
        }
        self.page = page;
        self.load_current_page(cx);
        cx.notify();
    }

    pub fn is_busy(&self) -> bool {
        self.analyzing.is_some()
    }

    pub fn busy_label(&self) -> Option<String> {
        let status = self.analyzing.as_ref()?;
        Some(match status.kind.as_str() {
            "rerun" => "正在批量补算历史日报".to_string(),
            "summary" => format!("正在生成 {} 汇总", status.target),
            "scheduled" => format!("正在分析 {}（定时）", status.target),
            _ => format!("正在分析 {}", status.target),
        })
    }

    fn nav_item(&self, page: Page, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let active = self.page == page;
        div()
            .id(format!("nav-{}", page.title()))
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .h(px(34.))
            .px(px(10.))
            .rounded(px(8.))
            .text_size(px(13.))
            .font_weight(if active {
                medium()
            } else {
                gpui::FontWeight::NORMAL
            })
            .text_color(if active { theme.accent } else { theme.text_2 })
            .when(active, |el| el.bg(theme.accent_soft))
            .when(!active, |el| el.hover(move |style| style.bg(theme.surface_2)))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.switch_page(page, cx);
            }))
            .child(icons::icon(
                page.icon(),
                15.,
                if active { theme.accent } else { theme.text_3 },
            ))
            .child(page.title())
    }

    fn nav_group(&self, label: &'static str, pages: &[Page], cx: &mut Context<Self>) -> gpui::Div {
        let theme = self.theme;
        let items: Vec<AnyElement> = pages
            .iter()
            .map(|page| self.nav_item(*page, cx).into_any_element())
            .collect();

        div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(
                div()
                    .px(px(10.))
                    .pt(px(14.))
                    .pb(px(4.))
                    .text_size(px(11.))
                    .font_weight(semibold())
                    .text_color(theme.text_3)
                    .child(label),
            )
            .children(items)
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;

        div()
            .flex()
            .flex_col()
            .w(theme.sidebar_width)
            .h_full()
            .flex_shrink_0()
            .bg(theme.surface)
            .border_r_1()
            .border_color(theme.border)
            .child(
                // 品牌区
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .px(px(16.))
                    .py(px(18.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(30.))
                            .rounded(px(9.))
                            .bg(theme.accent_soft)
                            .child(icons::icon(icons::ACTIVITY, 17., theme.accent)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .font_weight(semibold())
                                    .text_color(theme.text)
                                    .child("Desktop Monitor"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(theme.text_3)
                                    .child("AI 工作记录与分析"),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .px(px(8.))
                    .child(self.nav_group("概览", &[Page::Today], cx))
                    .child(self.nav_group("报告", &[Page::Daily, Page::Quarterly, Page::Yearly], cx))
                    .child(self.nav_group("系统", &[Page::Settings], cx)),
            )
            .child(
                // 底部：分析状态 + 版本
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .px(px(16.))
                    .py(px(14.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .when_some(self.busy_label(), |el, label| {
                                let cancelling = self
                                    .analyzing
                                    .as_ref()
                                    .map(|status| status.cancelling)
                                    .unwrap_or(false);
                                el.child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .size(px(7.))
                                                .rounded(px(999.))
                                                .bg(theme.accent),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .text_size(px(11.5))
                                                .text_color(theme.text_2)
                                                .child(label),
                                        )
                                        .child(components::button(
                                            "sidebar-cancel",
                                            if cancelling { "取消中" } else { "取消" },
                                            None,
                                            ButtonKind::Ghost,
                                            &theme,
                                            cancelling,
                                            cx.listener(|this, _, _, cx| this.cancel_analysis(cx)),
                                        )),
                                )
                            })
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(theme.text_3)
                                    .child(self.version.clone()),
                            ),
                    ),
            )
    }

    fn page_content(&self, cx: &mut Context<Self>) -> AnyElement {
        match self.page {
            Page::Today => self.render_today(cx),
            Page::Daily => self.render_daily(cx),
            Page::Quarterly => self.render_quarterly(cx),
            Page::Yearly => self.render_yearly(cx),
            Page::Settings => self.render_settings(cx),
        }
    }

    pub fn header(
        &self,
        title: &str,
        description: Option<String>,
        action: Option<AnyElement>,
        _cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        div()
            .flex()
            .flex_row()
            .items_end()
            .justify_between()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(components::page_title(title, &theme))
                    .when_some(description, |el, desc| {
                        el.child(components::page_desc(desc, &theme))
                    }),
            )
            .when_some(action, |el, action| el.child(action))
            .into_any_element()
    }

    /// 页面右上角的主行动按钮（立即分析 / 重新分析）
    /// 分析进度卡片：所有页面共用，正在跑分析时插在页头下面。
    pub fn analysis_progress(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let analyzing = self.analyzing.as_ref()?;
        let cancelling = analyzing.cancelling;
        let label = self.busy_label().unwrap_or_else(|| "正在分析".to_string());

        let progress = self.progress.clone();
        let step = progress
            .as_ref()
            .map(|item| item.step.clone())
            .filter(|step| !step.is_empty());
        let counts = progress
            .as_ref()
            .filter(|item| item.total > 0)
            .map(|item| (item.current, item.total));
        let ratio = counts
            .map(|(current, total)| current as f32 / total as f32)
            .unwrap_or(0.);

        let card = components::card(&theme)
            .p(px(14.))
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .size(px(7.))
                                    .rounded(px(999.))
                                    .bg(theme.accent),
                            )
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(medium())
                                    .text_color(theme.text)
                                    .child(label),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_3()
                            .when_some(counts, |el, (current, total)| {
                                el.child(components::hint(
                                    format!("{current} / {total}"),
                                    &theme,
                                ))
                            })
                            .child(components::button(
                                "cancel-analysis",
                                if cancelling { "取消中…" } else { "取消" },
                                None,
                                ButtonKind::Ghost,
                                &theme,
                                cancelling,
                                cx.listener(|this, _, _, cx| this.cancel_analysis(cx)),
                            )),
                    ),
            )
            .when_some(step, |el, step| {
                el.child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.text_2)
                        .child(step),
                )
            })
            .when_some(counts, |el, _| el.child(components::progress_bar(ratio, &theme)));

        Some(card.into_any_element())
    }

    pub fn analyze_button(
        &self,
        target: &str,
        label: &'static str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let busy = self.is_busy();
        let target = target.to_string();
        components::button(
            "analyze-button",
            label,
            Some(icons::SPARKLES),
            ButtonKind::Primary,
            &theme,
            busy,
            cx.listener(move |this, _, _, cx| {
                this.trigger_analysis(target.clone(), cx);
            }),
        )
        .into_any_element()
    }

    pub fn trigger_analysis(&mut self, date: String, cx: &mut Context<Self>) {
        if self.core.runtime.begin_analysis("daily", &date) {
            self.analyzing = Some(AnalysisStatus {
                kind: "daily".into(),
                target: date.clone(),
                cancelling: false,
            });
            self.progress = None;
            cx.notify();
        }
        let core = self.core.clone();
        let task = dm_core::spawn(async move {
            let result = dm_core::analyzer::analyze_daily(&core.runtime, &date).await;
            core.runtime.end_analysis();
            result
        });
        cx.spawn(async move |this, cx| {
            let result = task.await.unwrap_or_else(|err| Err(err.to_string()));
            let _ = this.update(cx, |this, cx| {
                if let Err(err) = &result {
                    if !dm_core::analyzer::is_cancelled_error(err) {
                        this.toast_error(err.clone(), cx);
                    }
                }
                this.analyzing = None;
                this.progress = None;
                this.refresh_after_analysis(cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn toast_error(&mut self, message: String, cx: &mut Context<Self>) {
        self.toast(components::Tone::Danger, message, cx);
    }

    pub fn toast(&mut self, tone: components::Tone, message: String, cx: &mut Context<Self>) {
        self.notice = Some((tone, message));
        cx.notify();
    }

    pub fn cancel_analysis(&mut self, cx: &mut Context<Self>) {
        self.core.runtime.request_cancel();
        cx.notify();
    }
}

impl Render for DesktopMonitorApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 系统切换深浅色时下一次重绘就跟上
        let appearance_theme = Theme::for_appearance(window.appearance());
        if appearance_theme.dark != self.theme.dark {
            self.theme = appearance_theme;
            cx.set_global(appearance_theme);
        }
        let theme = self.theme;

        div()
            .flex()
            .flex_row()
            .size_full()
            .font_family(FONT_UI)
            .bg(theme.bg)
            .text_color(theme.text)
            .child(self.sidebar(cx))
            .child(
                div()
                    .id("main-scroll")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .h_full()
                    .overflow_y_scroll()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(16.))
                            .w_full()
                            .max_w(px(1040.))
                            .mx_auto()
                            .px(px(28.))
                            .py(px(24.))
                            .when_some(self.notice.clone(), |el, (tone, message)| {
                                el.child(components::alert(message, tone, &theme))
                            })
                            .child(self.page_content(cx)),
                    ),
            )
    }
}
