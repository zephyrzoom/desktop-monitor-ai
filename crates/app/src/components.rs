//! 通用 UI 组件：卡片、按钮、标题、空状态、进度、标签等。
//! 视觉与旧版 renderer 的 CSS 保持一致，只从 [`Theme`] 取色。

use gpui::prelude::*;
use gpui::{
    div, px, relative, ClickEvent, Div, ElementId, FontWeight, IntoElement, SharedString, Window,
};

use crate::icons;
use crate::theme::{medium, semibold, Theme};

#[derive(Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum ButtonKind {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

pub fn card(theme: &Theme) -> Div {
    div()
        .flex()
        .flex_col()
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border)
        .rounded(theme.radius)
        .shadow_sm()
}

pub fn page_title(text: impl Into<SharedString>, theme: &Theme) -> Div {
    div()
        .text_size(px(20.))
        .font_weight(semibold())
        .text_color(theme.text)
        .child(text.into())
}

pub fn page_desc(text: impl Into<SharedString>, theme: &Theme) -> Div {
    div()
        .mt(px(4.))
        .text_size(px(13.))
        .text_color(theme.text_2)
        .child(text.into())
}

pub fn section_title(text: impl Into<SharedString>, theme: &Theme) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .text_size(px(14.))
        .font_weight(semibold())
        .text_color(theme.text)
        .child(text.into())
}

pub fn hint(text: impl Into<SharedString>, theme: &Theme) -> Div {
    div()
        .text_size(px(12.))
        .text_color(theme.text_3)
        .child(text.into())
}

/// 通用按钮。`disabled` 时不绑定点击事件并降低不透明度。
pub fn button<F>(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    icon_data: Option<&'static [u8]>,
    kind: ButtonKind,
    theme: &Theme,
    disabled: bool,
    on_click: F,
) -> impl IntoElement
where
    F: Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
{
    let theme = *theme;
    let (bg, fg, border) = match kind {
        ButtonKind::Primary => (theme.accent, gpui::rgb(0xffffff), theme.accent),
        ButtonKind::Secondary => (theme.surface, theme.text, theme.border_strong),
        ButtonKind::Ghost => (gpui::rgba(0x00000000), theme.text_2, gpui::rgba(0x00000000)),
        ButtonKind::Danger => (theme.danger_soft, theme.danger_text, theme.danger),
    };

    let hover_bg = match kind {
        ButtonKind::Primary => theme.accent_hover,
        ButtonKind::Secondary => theme.surface_2,
        ButtonKind::Ghost => theme.surface_2,
        ButtonKind::Danger => theme.danger_soft,
    };

    let label: SharedString = label.into();

    div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap_2()
        .h(px(32.))
        .px(px(12.))
        .rounded(px(8.))
        .border_1()
        .border_color(border)
        .bg(bg)
        .text_size(px(13.))
        .font_weight(medium())
        .text_color(fg)
        .when(!disabled, |this| {
            this.cursor_pointer()
                .hover(move |style| style.bg(hover_bg))
                .on_click(move |event, window, cx| on_click(event, window, cx))
        })
        .when(disabled, |this| this.opacity(0.55))
        .when_some(icon_data, |this, data| {
            this.child(icons::icon(data, 14., fg))
        })
        .child(label)
}

pub fn icon_button<F>(
    id: impl Into<ElementId>,
    icon_data: &'static [u8],
    theme: &Theme,
    disabled: bool,
    on_click: F,
) -> impl IntoElement
where
    F: Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
{
    let theme = *theme;
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(28.))
        .rounded(px(7.))
        .text_color(theme.text_2)
        .when(!disabled, |this| {
            this.cursor_pointer()
                .hover(move |style| style.bg(theme.surface_2))
                .on_click(move |event, window, cx| on_click(event, window, cx))
        })
        .when(disabled, |this| this.opacity(0.5))
        .child(icons::icon(icon_data, 15., theme.text_2))
}

pub fn stat_card(
    icon_data: &'static [u8],
    tone_fg: gpui::Rgba,
    tone_bg: gpui::Rgba,
    label: impl Into<SharedString>,
    value: impl Into<SharedString>,
    unit: impl Into<SharedString>,
    theme: &Theme,
) -> Div {
    card(theme)
        .flex_row()
        .items_center()
        .gap_3()
        .p(px(16.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(36.))
                .rounded(px(9.))
                .bg(tone_bg)
                .child(icons::icon(icon_data, 17., tone_fg)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.text_2)
                        .child(label.into()),
                )
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap_1()
                        .text_size(px(20.))
                        .font_weight(semibold())
                        .text_color(theme.text)
                        .child(value.into())
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::NORMAL)
                                .text_color(theme.text_3)
                                .child(unit.into()),
                        ),
                ),
        )
}

pub fn empty_state(
    icon_data: &'static [u8],
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
    theme: &Theme,
) -> Div {
    card(theme)
        .items_center()
        .justify_center()
        .gap_3()
        .py(px(48.))
        .px(px(24.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(44.))
                .rounded(px(12.))
                .bg(theme.surface_2)
                .child(icons::icon(icon_data, 20., theme.text_3)),
        )
        .child(
            div()
                .text_size(px(14.))
                .font_weight(medium())
                .text_color(theme.text)
                .child(title.into()),
        )
        .child(
            div()
                .max_w(px(420.))
                .text_center()
                .text_size(px(12.5))
                .text_color(theme.text_2)
                .child(description.into()),
        )
}

pub fn pill(label: impl Into<SharedString>, active: bool, theme: &Theme) -> Div {
    let theme = *theme;
    div()
        .flex()
        .items_center()
        .h(px(26.))
        .px(px(10.))
        .rounded(px(999.))
        .border_1()
        .border_color(if active { theme.accent } else { theme.border })
        .bg(if active { theme.accent_soft } else { theme.surface })
        .text_size(px(12.))
        .text_color(if active { theme.accent } else { theme.text_2 })
        .child(label.into())
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum Tone {
    Info,
    Success,
    Warning,
    Danger,
}

pub fn alert(message: impl Into<SharedString>, tone: Tone, theme: &Theme) -> Div {
    let (fg, bg, border, icon_data) = match tone {
        Tone::Info => (theme.accent, theme.accent_soft, theme.accent, icons::INFO),
        Tone::Success => (
            theme.success_text,
            theme.success_soft,
            theme.success,
            icons::CHECK,
        ),
        Tone::Warning => (
            theme.warning_text,
            theme.warning_soft,
            theme.warning,
            icons::ALERT,
        ),
        Tone::Danger => (
            theme.danger_text,
            theme.danger_soft,
            theme.danger,
            icons::ALERT,
        ),
    };

    div()
        .flex()
        .flex_row()
        .items_start()
        .gap_2()
        .px(px(14.))
        .py(px(11.))
        .rounded(px(9.))
        .border_1()
        .border_color(border)
        .bg(bg)
        .text_size(px(12.5))
        .text_color(fg)
        .child(div().mt(px(2.)).child(icons::icon(icon_data, 14., fg)))
        .child(div().flex_1().child(message.into()))
}

/// 横向进度条；`ratio` 取值 0..=1。
pub fn progress_bar(ratio: f32, theme: &Theme) -> Div {
    let ratio = ratio.clamp(0., 1.);
    div()
        .w_full()
        .h(px(6.))
        .rounded(px(999.))
        .bg(theme.surface_3)
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .w(relative(ratio))
                .rounded(px(999.))
                .bg(theme.accent),
        )
}

/// 应用时长排行的一行：名称 + 条形 + 时长。
pub fn usage_row(
    name: impl Into<SharedString>,
    ratio: f32,
    value: impl Into<SharedString>,
    theme: &Theme,
) -> Div {
    let ratio = ratio.clamp(0.03, 1.);
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .py(px(5.))
        .child(
            div()
                .w(px(160.))
                .text_size(px(12.5))
                .text_color(theme.text)
                .overflow_hidden()
                .child(name.into()),
        )
        .child(
            div()
                .flex_1()
                .h(px(8.))
                .rounded(px(999.))
                .bg(theme.surface_2)
                .overflow_hidden()
                .child(
                    div()
                        .h_full()
                        .w(relative(ratio))
                        .rounded(px(999.))
                        .bg(theme.accent),
                ),
        )
        .child(
            div()
                .w(px(88.))
                .text_right()
                .text_size(px(12.))
                .text_color(theme.text_2)
                .child(value.into()),
        )
}

pub fn vertical_divider(theme: &Theme) -> Div {
    div().w(px(1.)).h(px(18.)).bg(theme.border)
}

pub fn label_text(text: impl Into<SharedString>, theme: &Theme) -> Div {
    div()
        .text_size(px(12.))
        .font_weight(medium())
        .text_color(theme.text_2)
        .child(text.into())
}
