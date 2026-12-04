//! 轻量单行输入框，支持系统输入法（中文预编辑、候选窗）。
//!
//! GPUI 没有内置 Input，这里实现 `EntityInputHandler`：
//! - 元素在 paint 前用 `window.handle_input` 注册，系统输入法会把
//!   `setMarkedText` / `insertText` 转成 `replace_and_mark_text_in_range` /
//!   `replace_text_in_range`；
//! - 普通按键在 `on_key_down` 里直接插入，但 `prefer_character_input` 为真时
//!   必须放行给输入法，否则拼音组合会被拆成字母塞进输入框。

use std::ops::Range;

use gpui::prelude::*;
use gpui::{
    div, px, App, Bounds, Context, ElementInputHandler, EntityInputHandler, FocusHandle, Focusable,
    KeyDownEvent, Pixels, SharedString, TextRun, UTF16Selection, Window,
};

use crate::theme::{FONT_MONO, FONT_UI};

pub struct TextInput {
    id: SharedString,
    content: SharedString,
    placeholder: SharedString,
    focus_handle: FocusHandle,
    /// 字节范围；空范围表示光标位置
    selected_range: Range<usize>,
    /// 输入法预编辑范围（字节）
    marked_range: Option<Range<usize>>,
    monospace: bool,
    disabled: bool,
    /// 元素最近一次布局位置，用于把点击坐标换算成光标位置
    last_bounds: Option<Bounds<Pixels>>,
}

impl TextInput {
    pub fn new(
        id: impl Into<SharedString>,
        cx: &mut Context<Self>,
        value: impl Into<SharedString>,
        placeholder: impl Into<SharedString>,
    ) -> Self {
        let content: SharedString = value.into();
        let end = content.len();
        Self {
            id: id.into(),
            content,
            placeholder: placeholder.into(),
            focus_handle: cx.focus_handle(),
            selected_range: end..end,
            marked_range: None,
            monospace: false,
            disabled: false,
            last_bounds: None,
        }
    }

    #[allow(dead_code)]
    pub fn monospace(mut self) -> Self {
        self.monospace = true;
        self
    }

    pub fn value(&self) -> &str {
        &self.content
    }

    pub fn set_value(&mut self, value: impl Into<SharedString>) {
        self.content = value.into();
        let end = self.content.len();
        self.selected_range = end..end;
        self.marked_range = None;
    }

    fn move_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        let offset = offset.min(self.content.len());
        self.selected_range = offset..offset;
        self.marked_range = None;
        cx.notify();
    }

    fn previous_boundary(&self, offset: usize) -> usize {
        self.content
            .char_indices()
            .rev()
            .find(|(index, _)| *index < offset)
            .map(|(index, _)| index)
            .unwrap_or(0)
    }

    fn next_boundary(&self, offset: usize) -> usize {
        self.content
            .char_indices()
            .find(|(index, _)| *index > offset)
            .map(|(index, _)| index)
            .unwrap_or(self.content.len())
    }

    fn range_from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        utf16_to_byte(&self.content, range.start)..utf16_to_byte(&self.content, range.end)
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        byte_to_utf16(&self.content, range.start)..byte_to_utf16(&self.content, range.end)
    }

    /// 实际要替换的范围：显式范围 > 预编辑范围 > 当前选区
    fn replace_target(&self, range: Option<Range<usize>>) -> Range<usize> {
        range
            .map(|range| self.range_from_utf16(&range))
            .or_else(|| self.marked_range.clone())
            .unwrap_or_else(|| self.selected_range.clone())
    }

    fn apply_replacement(&mut self, target: Range<usize>, text: &str) {
        let start = target.start.min(self.content.len());
        let end = target.end.min(self.content.len()).max(start);
        let mut next = String::with_capacity(self.content.len() + text.len());
        next.push_str(&self.content[..start]);
        next.push_str(text);
        next.push_str(&self.content[end..]);
        self.content = next.into();
        let cursor = start + text.len();
        self.selected_range = cursor..cursor;
        self.marked_range = None;
    }

    /// 把点击处的 x 换算成字节偏移：shape 一行文本后按字符宽度定位
    fn byte_index_at(&self, x: Pixels, window: &mut Window) -> usize {
        if self.content.is_empty() {
            return 0;
        }

        let style = window.text_style();
        let run = TextRun {
            len: self.content.len(),
            font: style.font(),
            color: style.color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line =
            window
                .text_system()
                .shape_line(self.content.clone(), font_size, &[run], None);

        line.index_for_x(x)
            .unwrap_or(self.content.len())
            .min(self.content.len())
    }

    fn handle_key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled {
            return;
        }

        // 输入法组合中：交给系统处理，自己插手会把拼音拆成字母
        if event.prefer_character_input {
            return;
        }

        let keystroke = &event.keystroke;
        let command = keystroke.modifiers.control || keystroke.modifiers.platform;

        if command {
            match keystroke.key.as_str() {
                "a" => {
                    self.selected_range = 0..self.content.len();
                    self.marked_range = None;
                    cx.notify();
                }
                "c" => {
                    let range = self.selected_range.clone();
                    let text = if range.is_empty() {
                        self.content.to_string()
                    } else {
                        self.content[range].to_string()
                    };
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                }
                "v" => {
                    if let Some(item) = cx.read_from_clipboard() {
                        if let Some(text) = item.text() {
                            let text: String =
                                text.chars().filter(|c| !c.is_control()).collect();
                            let target = self.selected_range.clone();
                            self.apply_replacement(target, &text);
                            cx.notify();
                        }
                    }
                }
                _ => {}
            }
            cx.stop_propagation();
            return;
        }

        match keystroke.key.as_str() {
            "backspace" => {
                let range = if self.selected_range.is_empty() {
                    let start = self.previous_boundary(self.selected_range.start);
                    start..self.selected_range.end
                } else {
                    self.selected_range.clone()
                };
                if !range.is_empty() {
                    self.apply_replacement(range, "");
                    cx.notify();
                }
            }
            "delete" => {
                let range = if self.selected_range.is_empty() {
                    self.selected_range.start..self.next_boundary(self.selected_range.end)
                } else {
                    self.selected_range.clone()
                };
                if !range.is_empty() {
                    self.apply_replacement(range, "");
                    cx.notify();
                }
            }
            "left" => {
                let offset = if self.selected_range.is_empty() {
                    self.previous_boundary(self.selected_range.start)
                } else {
                    self.selected_range.start
                };
                self.move_to(offset, cx);
            }
            "right" => {
                let offset = if self.selected_range.is_empty() {
                    self.next_boundary(self.selected_range.end)
                } else {
                    self.selected_range.end
                };
                self.move_to(offset, cx);
            }
            "home" => self.move_to(0, cx),
            "end" => {
                let end = self.content.len();
                self.move_to(end, cx);
            }
            _ => {
                if let Some(text) = &keystroke.key_char {
                    if !text.is_empty() && !text.chars().any(char::is_control) {
                        let target = self.selected_range.clone();
                        self.apply_replacement(target, text);
                        cx.notify();
                    }
                }
            }
        }

        cx.stop_propagation();
    }
}

impl Focusable for TextInput {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EntityInputHandler for TextInput {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        *actual_range = Some(self.range_to_utf16(&range));
        Some(self.content[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected_range),
            reversed: false,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.marked_range = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = self.replace_target(range);
        self.apply_replacement(target, text);
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new_text: &str,
        new_selected_range: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = self.replace_target(range);
        let start = target.start.min(self.content.len());
        let end = target.end.min(self.content.len()).max(start);
        let mut next = String::with_capacity(self.content.len() + new_text.len());
        next.push_str(&self.content[..start]);
        next.push_str(new_text);
        next.push_str(&self.content[end..]);
        self.content = next.into();

        let marked_end = start + new_text.len();
        self.marked_range = if new_text.is_empty() {
            None
        } else {
            Some(start..marked_end)
        };
        // 输入法给的选区相对新文本，换算成全文偏移
        self.selected_range = match new_selected_range {
            Some(selection) => {
                let sel_start = utf16_to_byte(new_text, selection.start);
                let sel_end = utf16_to_byte(new_text, selection.end);
                (start + sel_start)..(start + sel_end)
            }
            None => marked_end..marked_end,
        };

        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        _range_utf16: Range<usize>,
        element_bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        // 简化实现：候选窗贴着输入框，不做逐字符测量
        Some(element_bounds)
    }

    fn character_index_for_point(
        &mut self,
        _point: gpui::Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *crate::theme::current(cx);
        let focused = self.focus_handle.is_focused(window);

        let content = self.content.clone();
        let selection = self.selected_range.clone();
        let start = selection.start.min(content.len());
        let end = selection.end.min(content.len()).max(start);

        let before = content[..start].to_string();
        let selected = content[start..end].to_string();
        let after = content[end..].to_string();
        let empty = content.is_empty();

        let font = if self.monospace { FONT_MONO } else { FONT_UI };
        let cursor = div().w(px(1.5)).h(px(16.)).bg(theme.accent);

        let body = if empty {
            div()
                .flex()
                .items_center()
                .when(focused, |el| el.child(cursor))
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(theme.text_3)
                        .child(self.placeholder.clone()),
                )
        } else {
            div()
                .flex()
                .items_center()
                .whitespace_nowrap()
                .child(div().text_size(px(13.)).text_color(theme.text).child(before))
                .when(!selected.is_empty(), |el| {
                    el.child(
                        div()
                            .rounded(px(2.))
                            .bg(theme.accent_soft)
                            .text_size(px(13.))
                            .text_color(theme.text)
                            .child(selected),
                    )
                })
                .when(focused && start == end, |el| el.child(cursor))
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(theme.text)
                        .whitespace_nowrap()
                        .child(after),
                )
        };

        // 注册输入法处理器：与官方示例一致，在 paint 阶段绑定元素 bounds
        let handle = self.focus_handle.clone();
        let entity = cx.entity();
        let bounds_keeper = entity.clone();
        let input_probe = gpui::canvas(
            |bounds, _window, _cx| bounds,
            move |bounds, _, window, cx| {
                window.handle_input(
                    &handle,
                    ElementInputHandler::new(bounds, entity.clone()),
                    cx,
                );
                bounds_keeper.update(cx, |this, _| this.last_bounds = Some(bounds));
            },
        )
        .absolute()
        .top(px(0.))
        .left(px(0.))
        .w_full()
        .h_full();

        div()
            .id(self.id.clone())
            .relative()
            .flex()
            .items_center()
            .h(px(32.))
            .w_full()
            .px(px(10.))
            .rounded(px(8.))
            .border_1()
            .border_color(if focused {
                theme.accent
            } else {
                theme.border_strong
            })
            .bg(if self.disabled {
                theme.surface_2
            } else {
                theme.surface
            })
            .overflow_hidden()
            .font_family(font)
            .track_focus(&self.focus_handle)
            .when(!self.disabled, |this| {
                this.cursor_pointer()
                    .on_click(cx.listener(|this, event: &gpui::ClickEvent, window, cx| {
                        window.focus(&this.focus_handle, cx);
                        if let Some(bounds) = this.last_bounds {
                            // 减去左右内边距，得到相对文本行的偏移
                            let x = event.position().x - bounds.left() - px(10.);
                            let offset = if x <= px(0.) {
                                0
                            } else {
                                this.byte_index_at(x, window)
                            };
                            this.selected_range = offset..offset;
                            this.marked_range = None;
                        }
                        cx.notify();
                    }))
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                        this.handle_key(event, window, cx);
                    }))
            })
            .child(body)
            .child(input_probe)
    }
}

fn utf16_to_byte(text: &str, utf16_offset: usize) -> usize {
    let mut count = 0;
    for (index, ch) in text.char_indices() {
        if count >= utf16_offset {
            return index;
        }
        count += ch.len_utf16();
    }
    text.len()
}

fn byte_to_utf16(text: &str, byte_offset: usize) -> usize {
    let byte_offset = byte_offset.min(text.len());
    text[..byte_offset].encode_utf16().count()
}
