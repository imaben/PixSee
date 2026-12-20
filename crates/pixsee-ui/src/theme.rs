//! Minimalist Light & Dark design system inspired by Ace.

use gpui_kit::component::{ActiveTheme as _, Theme, ThemeMode};
use gpui_kit::*;
use pixsee_store::{CanvasBackdrop, ThemePreference};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub is_dark: bool,
    pub window_bg: Rgba,
    pub canvas_bg: Rgba,
    pub titlebar_bg: Rgba,
    pub panel_bg: Rgba,
    pub card_bg: Rgba,
    pub hud_bg: Rgba,
    pub hud_border: Rgba,
    pub surface_subtle: Rgba,
    pub border: Rgba,
    pub hairline: Rgba,
    pub text: Rgba,
    pub text_secondary: Rgba,
    pub text_muted: Rgba,
    pub accent: Rgba,
    pub accent_subtle: Rgba,
    pub hover_bg: Rgba,
    pub danger: Rgba,
    pub success: Rgba,
    pub warning: Rgba,
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            is_dark: true,
            window_bg: rgb(0x161618),
            canvas_bg: rgb(0x141416),
            titlebar_bg: rgb(0x1c1c1e),
            panel_bg: rgb(0x1e1e21),
            card_bg: rgb(0x252529),
            hud_bg: rgba(0x1c1c1ee6),
            hud_border: rgba(0xffffff1f),
            surface_subtle: rgb(0x2b2b30),
            border: rgb(0x36363b),
            hairline: rgb(0x2c2c30),
            text: rgb(0xededf2),
            text_secondary: rgb(0xb8b8c0),
            text_muted: rgb(0x84848c),
            accent: rgb(0x0a84ff),
            accent_subtle: rgba(0x0a84ff28),
            hover_bg: rgba(0xffffff12),
            danger: rgb(0xff453a),
            success: rgb(0x30d158),
            warning: rgb(0xffd60a),
        }
    }

    pub fn light() -> Self {
        Self {
            is_dark: false,
            window_bg: rgb(0xf5f5f7),
            canvas_bg: rgb(0xf0f0f2),
            titlebar_bg: rgb(0xfafafc),
            panel_bg: rgb(0xf8f8fa),
            card_bg: rgb(0xffffff),
            hud_bg: rgba(0xffffffeb),
            hud_border: rgba(0x00000018),
            surface_subtle: rgb(0xededf0),
            border: rgb(0xd8d8dc),
            hairline: rgb(0xe6e6ea),
            text: rgb(0x1d1d1f),
            text_secondary: rgb(0x4a4a4f),
            text_muted: rgb(0x787880),
            accent: rgb(0x007aff),
            accent_subtle: rgba(0x007aff1c),
            hover_bg: rgba(0x0000000c),
            danger: rgb(0xd70015),
            success: rgb(0x248a3d),
            warning: rgb(0xb25000),
        }
    }

    pub fn for_app(cx: &App) -> Self {
        if cx.theme().is_dark() {
            Self::dark()
        } else {
            Self::light()
        }
    }

    pub fn backdrop_color(self, backdrop: CanvasBackdrop) -> Rgba {
        match backdrop {
            CanvasBackdrop::Theme => self.canvas_bg,
            CanvasBackdrop::Black => rgb(0x09090a),
            CanvasBackdrop::DarkGray => rgb(0x262629),
            CanvasBackdrop::LightGray => rgb(0xe6e6e8),
            CanvasBackdrop::Checkerboard => {
                if self.is_dark {
                    rgb(0x202024)
                } else {
                    rgb(0xdedee2)
                }
            }
        }
    }
}

pub fn resolve_is_dark(pref: ThemePreference, window: Option<&Window>, cx: &App) -> bool {
    match pref {
        ThemePreference::Dark => true,
        ThemePreference::Light => false,
        ThemePreference::System => {
            let appearance = window
                .map(|w| w.appearance())
                .unwrap_or_else(|| cx.window_appearance());
            matches!(
                appearance,
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            )
        }
    }
}

pub fn apply_theme(dark: bool, window: Option<&mut Window>, cx: &mut App) {
    let mode = if dark {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    Theme::change(mode, window, cx);
}
