//! 轻量单行文本输入框。
//!
//! GPUI 没有内置 Input 控件，这里实现一个够用的版本：
//! 点击聚焦、字符输入、退格/删除、左右移动光标、全选与复制粘贴。
//! 中文输入法走系统 IME 的部分尚未接入（可先用粘贴）。

use gpui::prelude::*;
use gpui::{
    div, px, App, Context, EventEmitter, FocusHandle, Focusable, KeyDownEvent, SharedString,
    Window,
};

use crate::theme::FONT_UI;

pub struct TextInput {
    id: SharedString,
    value: SharedString,
    /// 光标位置（字符索引，不是字节索引）
    cursor: usize,
    placeholder: SharedString,
    focus_handle: FocusHandle,
    monospace: bool,
    disabled: bool,
}

impl EventEmitter<()> for TextInput {}

impl TextInput {
    pub fn new(
        id: impl Into<SharedString>,
        cx: &mut Context<Self>,
        value: impl Into<SharedString>,
        placeholder: impl Into<SharedString>,
    ) -> Self {
        let value: SharedString = value.into();
        Self {
            id: id.into(),
            cursor: value.chars().count(),
            value,
            placeholder: placeholder.into(),
            focus_handle: cx.focus_handle(),
            monospace: false,
            disabled: false,
        }
    }

    #[allow(dead_code)]
    pub fn monospace(mut self) -> Self {
        self.monospace = true;
        self
    }

    #[allow(dead_code)]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    #[allow(dead_code)]
    pub fn set_value(&mut self, value: impl Into<SharedString>) {
        self.value = value.into();
        self.cursor = self.value.chars().count();
    }

    fn byte_index(&self, char_index: usize) -> usize {
        self.value
            .char_indices()
            .nth(char_index)
            .map(|(idx, _)| idx)
            .unwrap_or(self.value.len())
    }

    fn insert(&mut self, text: &str, cx: &mut Context<Self>) {
        let at = self.byte_index(self.cursor);
        let mut next = String::with_capacity(self.value.len() + text.len());
        next.push_str(&self.value[..at]);
        next.push_str(text);
        next.push_str(&self.value[at..]);
        self.value = next.into();
        self.cursor += text.chars().count();
        cx.emit(());
        cx.notify();
    }

    fn backspace(&mut self, cx: &mut Context<Self>) {
        if self.cursor == 0 {
            return;
        }
        let end = self.byte_index(self.cursor);
        let start = self.byte_index(self.cursor - 1);
        let mut next = String::with_capacity(self.value.len());
        next.push_str(&self.value[..start]);
        next.push_str(&self.value[end..]);
        self.value = next.into();
        self.cursor -= 1;
        cx.emit(());
        cx.notify();
    }

    fn delete_forward(&mut self, cx: &mut Context<Self>) {
        if self.cursor >= self.value.chars().count() {
            return;
        }
        let start = self.byte_index(self.cursor);
        let end = self.byte_index(self.cursor + 1);
        let mut next = String::with_capacity(self.value.len());
        next.push_str(&self.value[..start]);
        next.push_str(&self.value[end..]);
        self.value = next.into();
        cx.emit(());
        cx.notify();
    }

    fn handle_key(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled {
            return;
        }

        let keystroke = &event.keystroke;
        let control = keystroke.modifiers.control || keystroke.modifiers.platform;

        if control {
            match keystroke.key.as_str() {
                "a" => {
                    // 全选简化为把光标移到末尾，避免维护选区状态
                    self.cursor = self.value.chars().count();
                    cx.notify();
                }
                "c" => {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                        self.value.to_string(),
                    ));
                }
                "v" => {
                    if let Some(item) = cx.read_from_clipboard() {
                        if let Some(text) = item.text() {
                            let text: String = text.chars().filter(|c| !c.is_control()).collect();
                            self.insert(&text, cx);
                        }
                    }
                }
                _ => {}
            }
            cx.stop_propagation();
            return;
        }

        match keystroke.key.as_str() {
            "backspace" => self.backspace(cx),
            "delete" => self.delete_forward(cx),
            "left" => {
                self.cursor = self.cursor.saturating_sub(1);
                cx.notify();
            }
            "right" => {
                self.cursor = (self.cursor + 1).min(self.value.chars().count());
                cx.notify();
            }
            "home" => {
                self.cursor = 0;
                cx.notify();
            }
            "end" => {
                self.cursor = self.value.chars().count();
                cx.notify();
            }
            _ => {
                if let Some(text) = &keystroke.key_char {
                    if !text.is_empty() {
                        self.insert(text, cx);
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

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *crate::theme::current(cx);
        let focused = self.focus_handle.is_focused(window);

        let chars: Vec<char> = self.value.chars().collect();
        let cursor = self.cursor.min(chars.len());
        let before: String = chars[..cursor].iter().collect();
        let after: String = chars[cursor..].iter().collect();

        let empty = chars.is_empty();
        let font = if self.monospace {
            crate::theme::FONT_MONO
        } else {
            FONT_UI
        };

        let body = if empty {
            div()
                .flex()
                .items_center()
                .when(focused, |this| {
                    this.child(div().w(px(1.5)).h(px(16.)).bg(theme.accent))
                })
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
                .when(focused, |this| {
                    this.child(div().w(px(1.5)).h(px(16.)).bg(theme.accent))
                })
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(theme.text)
                        .whitespace_nowrap()
                        .child(after),
                )
        };

        div()
            .id(self.id.clone())
            .flex()
            .items_center()
            .h(px(32.))
            .w_full()
            .px(px(10.))
            .rounded(px(8.))
            .border_1()
            .border_color(if focused { theme.accent } else { theme.border_strong })
            .bg(if self.disabled { theme.surface_2 } else { theme.surface })
            .overflow_hidden()
            .font_family(font)
            .track_focus(&self.focus_handle)
            .when(!self.disabled, |this| {
                this.cursor_pointer()
                    .on_click(cx.listener(|this, _event, window, cx| {
                        window.focus(&this.focus_handle, cx);
                        cx.notify();
                    }))
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                        this.handle_key(event, window, cx);
                    }))
            })
            .child(body)
    }
}
