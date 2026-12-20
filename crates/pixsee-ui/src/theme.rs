//! Minimalist Light & Dark design system inspired by Ace (pure GPUI, zero component bloat).

use gpui::*;
use pixsee_store::{CanvasBackdrop, ThemePreference};
use std::sync::atomic::{AtomicU8, Ordering};

// 0 = System, 1 = Dark, 2 = Light
static THEME_PREF: AtomicU8 = AtomicU8::new(0);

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

    pub fn for_window(window: &Window) -> Self {
        let dark = match THEME_PREF.load(Ordering::Relaxed) {
            1 => true,
            2 => false,
            _ => matches!(
                window.appearance(),
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            ),
        };
        if dark {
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

pub fn set_theme_preference(pref: ThemePreference) {
    let v = match pref {
        ThemePreference::System => 0,
        ThemePreference::Dark => 1,
        ThemePreference::Light => 2,
    };
    THEME_PREF.store(v, Ordering::Relaxed);
}
