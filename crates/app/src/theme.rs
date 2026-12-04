use gpui::{px, rgb, rgba, App, FontWeight, Global, Pixels, Rgba};

/// 设计令牌，对应旧版 renderer 的 CSS 变量。
/// 浅色为主，深色跟随系统外观。
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    #[allow(dead_code)]
    pub dark: bool,

    pub bg: Rgba,
    pub surface: Rgba,
    pub surface_2: Rgba,
    pub surface_3: Rgba,
    pub border: Rgba,
    pub border_strong: Rgba,

    pub text: Rgba,
    pub text_2: Rgba,
    pub text_3: Rgba,

    pub accent: Rgba,
    pub accent_hover: Rgba,
    pub accent_soft: Rgba,

    pub success: Rgba,
    pub success_soft: Rgba,
    pub success_text: Rgba,

    pub warning: Rgba,
    pub warning_soft: Rgba,
    pub warning_text: Rgba,

    pub danger: Rgba,
    pub danger_soft: Rgba,
    pub danger_text: Rgba,

    pub sidebar_width: Pixels,
    pub radius: Pixels,
}

impl Theme {
    pub fn light() -> Self {
        Self {
            dark: false,
            bg: rgb(0xf6f7f9),
            surface: rgb(0xffffff),
            surface_2: rgb(0xf2f4f7),
            surface_3: rgb(0xe8ebf1),
            border: rgb(0xe6e8ee),
            border_strong: rgb(0xd5d9e2),

            text: rgb(0x16181d),
            text_2: rgb(0x596070),
            text_3: rgb(0x8b92a1),

            accent: rgb(0x3b5bdb),
            accent_hover: rgb(0x2f4bc4),
            accent_soft: rgb(0xeef1fe),

            success: rgb(0x12a05c),
            success_soft: rgb(0xe9f8f0),
            success_text: rgb(0x0a6b45),

            warning: rgb(0xc2760a),
            warning_soft: rgb(0xfff6e6),
            warning_text: rgb(0x8a5300),

            danger: rgb(0xd92d20),
            danger_soft: rgb(0xfdeceb),
            danger_text: rgb(0xa01d17),

            sidebar_width: px(236.),
            radius: px(12.),
        }
    }

    pub fn dark() -> Self {
        Self {
            dark: true,
            bg: rgb(0x0e1014),
            surface: rgb(0x161920),
            surface_2: rgb(0x1c2028),
            surface_3: rgb(0x252a35),
            border: rgb(0x262b35),
            border_strong: rgb(0x363d4b),

            text: rgb(0xe9ecf2),
            text_2: rgb(0x9aa3b2),
            text_3: rgb(0x6f7787),

            accent: rgb(0x4a63e8),
            accent_hover: rgb(0x5b74f0),
            accent_soft: rgba(0x7a8fff24),

            success: rgb(0x3ddc97),
            success_soft: rgba(0x3ddc971f),
            success_text: rgb(0x7ce9b9),

            warning: rgb(0xf2b544),
            warning_soft: rgba(0xf2b5441f),
            warning_text: rgb(0xf8cd7a),

            danger: rgb(0xff6b62),
            danger_soft: rgba(0xff6b621f),
            danger_text: rgb(0xff9a93),

            sidebar_width: px(236.),
            radius: px(12.),
        }
    }

    pub fn for_appearance(appearance: gpui::WindowAppearance) -> Self {
        match appearance {
            gpui::WindowAppearance::Dark | gpui::WindowAppearance::VibrantDark => Self::dark(),
            _ => Self::light(),
        }
    }
}

pub const FONT_UI: &str = "PingFang SC";
pub const FONT_MONO: &str = "SF Mono";

impl Global for Theme {}

/// 当前窗口主题：启动时写入全局，组件通过它取色。
pub fn current(cx: &App) -> &Theme {
    cx.global::<Theme>()
}

pub fn medium() -> FontWeight {
    FontWeight::MEDIUM
}

pub fn semibold() -> FontWeight {
    FontWeight::SEMIBOLD
}
