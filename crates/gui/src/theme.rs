//! Colours for the window: a restrained dark desktop palette with a light
//! counterpart, chosen so the memory cards stay readable for hours.

use gpui::{Hsla, rgb, rgba};

#[derive(Clone, Copy)]
pub struct Theme {
    pub window_bg: Hsla,
    pub sidebar_bg: Hsla,
    pub card_bg: Hsla,
    pub card_border: Hsla,
    pub divider: Hsla,
    pub text: Hsla,
    pub text_muted: Hsla,
    pub accent: Hsla,
    pub accent_text: Hsla,
    pub danger: Hsla,
    pub warning: Hsla,
    pub track: Hsla,
    pub overlay: Hsla,
}

impl Theme {
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                window_bg: rgb(0x14161a).into(),
                sidebar_bg: rgb(0x1a1d23).into(),
                card_bg: rgb(0x20242b).into(),
                card_border: rgb(0x2d323b).into(),
                divider: rgb(0x272c34).into(),
                text: rgb(0xe6e9ef).into(),
                text_muted: rgb(0x98a1b0).into(),
                accent: rgb(0x3b82f6).into(),
                accent_text: rgb(0xffffff).into(),
                danger: rgb(0xef4444).into(),
                warning: rgb(0xf59e0b).into(),
                track: rgb(0x2f343d).into(),
                overlay: rgba(0x000000a8).into(),
            }
        } else {
            Self {
                window_bg: rgb(0xf5f6f8).into(),
                sidebar_bg: rgb(0xebedf1).into(),
                card_bg: rgb(0xffffff).into(),
                card_border: rgb(0xd9dde4).into(),
                divider: rgb(0xe1e4ea).into(),
                text: rgb(0x1b1f27).into(),
                text_muted: rgb(0x626b7a).into(),
                accent: rgb(0x2563eb).into(),
                accent_text: rgb(0xffffff).into(),
                danger: rgb(0xdc2626).into(),
                warning: rgb(0xd97706).into(),
                track: rgb(0xe2e5ea).into(),
                overlay: rgba(0x00000066).into(),
            }
        }
    }

    /// The colour of a usage bar: green-ish below the warning level, amber in
    /// between and red above the danger level.
    pub fn usage(&self, percent: f32, warning: u32, danger: u32) -> Hsla {
        if percent >= danger as f32 {
            self.danger
        } else if percent >= warning as f32 {
            self.warning
        } else {
            self.accent
        }
    }
}
