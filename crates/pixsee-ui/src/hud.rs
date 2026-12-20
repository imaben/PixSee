//! Minimalist integrated TitleBar, auto-hiding translucent bottom pill HUD,
//! edge navigation hot zones, animation controls, and Toast banner.

use crate::i18n::{t, Msg};
use crate::theme::Palette;
use crate::viewer::PixSeeApp;
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{h_flex, Disableable as _, Icon, Selectable as _, Sizable as _, TitleBar};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use pixsee_core::format_zoom_percent;
use pixsee_decode::RawDecodeStage;

impl PixSeeApp {
    pub(crate) fn render_title_bar(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let entry = self.gallery.current();
        let active_img = self.active_image.as_ref();

        let title_text = if let Some(ent) = entry {
            ent.file_name.clone()
        } else if active_img.is_some() {
            "Clipboard Image".to_string()
        } else {
            "PixSee".to_string()
        };

        let index_badge = if !self.gallery.is_empty() {
            let cur = self.gallery.current_index.unwrap_or(0) + 1;
            Some(format!("{cur} / {}", self.gallery.len()))
        } else {
            None
        };

        let meta_badge = active_img.map(|img| {
            let (ew, eh) = self.transform.effective_dimensions(img.width, img.height);
            format!(
                "{ew}×{eh} · {}",
                format_zoom_percent(self.viewport.zoom)
            )
        });

        let format_badge = active_img.map(|img| img.format.short_badge().to_string());
        let raw_stage = active_img.map(|img| img.raw_stage).unwrap_or(RawDecodeStage::NotRaw);

        TitleBar::new()
            .child(
                h_flex()
                    .w_full()
                    .h_full()
                    .items_center()
                    .justify_between()
                    .pr(px(6.))
                    .gap(px(8.))
                    // Left: App / filename + compact metadata
                    .child(
                        h_flex()
                            .min_w_0()
                            .flex_1()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                Icon::new(Lucide::Image)
                                    .size(px(14.))
                                    .text_color(p.accent),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .overflow_hidden()
                                    .child(title_text),
                            )
                            .when_some(index_badge, |el, idx| {
                                el.child(
                                    div()
                                        .px(px(6.))
                                        .py(px(1.))
                                        .rounded(px(4.))
                                        .bg(p.surface_subtle)
                                        .text_xs()
                                        .text_color(p.text_secondary)
                                        .child(idx),
                                )
                            })
                            .when_some(format_badge, |el, fmt| {
                                el.child(
                                    div()
                                        .px(px(5.))
                                        .py(px(1.))
                                        .rounded(px(4.))
                                        .bg(p.accent_subtle)
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.accent)
                                        .child(fmt),
                                )
                            })
                            .when(raw_stage == RawDecodeStage::EmbeddedPreview, |el| {
                                el.child(
                                    Button::new("tb-raw-upgrade")
                                        .outline()
                                        .xsmall()
                                        .icon(Icon::new(Lucide::Sparkles).size(px(11.)))
                                        .label(t(Msg::RawPreviewBadge))
                                        .tooltip(t(Msg::LoadFullRaw))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.toggle_raw_full(window, cx);
                                        })),
                                )
                            })
                            .when(raw_stage == RawDecodeStage::FullRaw, |el| {
                                el.child(
                                    div()
                                        .px(px(6.))
                                        .py(px(1.))
                                        .rounded(px(4.))
                                        .bg(rgba(0x30d15824))
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.success)
                                        .child(t(Msg::RawFullBadge)),
                                )
                            })
                            .when_some(meta_badge, |el, meta| {
                                el.child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child(meta),
                                )
                            }),
                    )
                    // Right: Quick unobtrusive window actions
                    .child(
                        h_flex()
                            .items_center()
                            .gap(px(2.))
                            .child(
                                Button::new("tb-open")
                                    .ghost()
                                    .xsmall()
                                    .icon(Icon::new(Lucide::FolderOpen).size(px(13.)))
                                    .tooltip(t(Msg::OpenImage))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_file_dialog(window, cx);
                                    })),
                            )
                            .child(
                                Button::new("tb-backdrop")
                                    .ghost()
                                    .xsmall()
                                    .icon(Icon::new(Lucide::Grid2x2).size(px(13.)))
                                    .tooltip(t(Msg::BackdropLabel))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.cycle_backdrop(cx);
                                    })),
                            )
                            .child(
                                Button::new("tb-pin")
                                    .ghost()
                                    .xsmall()
                                    .selected(self.pinned)
                                    .icon(
                                        Icon::new(if self.pinned {
                                            Lucide::Pin
                                        } else {
                                            Lucide::PinOff
                                        })
                                        .size(px(13.)),
                                    )
                                    .tooltip(if self.pinned {
                                        t(Msg::UnpinWindow)
                                    } else {
                                        t(Msg::PinWindow)
                                    })
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.toggle_pin(window, cx);
                                    })),
                            )
                            .child(
                                Button::new("tb-exif")
                                    .ghost()
                                    .xsmall()
                                    .selected(self.show_exif)
                                    .icon(Icon::new(Lucide::Info).size(px(13.)))
                                    .tooltip(t(Msg::ExifInfo))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.toggle_exif_panel(cx);
                                    })),
                            )
                            .child(
                                Button::new("tb-settings")
                                    .ghost()
                                    .xsmall()
                                    .icon(Icon::new(Lucide::Settings).size(px(13.)))
                                    .tooltip(t(Msg::Settings))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.open_settings_modal(cx);
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }

    pub(crate) fn render_bottom_hud(&self, p: Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.active_image.as_ref()?;
        if self.settings.auto_hide_hud && !self.hud_visible {
            return None;
        }

        let has_multi = self.gallery.len() > 1;
        let has_file = self.gallery.current().is_some();

        let pill = h_flex()
            .id("hud-bottom-pill")
            .px(px(10.))
            .py(px(5.))
            .gap(px(2.))
            .items_center()
            .rounded(px(999.))
            .bg(p.hud_bg)
            .border_1()
            .border_color(p.hud_border)
            .shadow_md()
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            })
            // Navigation
            .child(
                Button::new("hud-prev")
                    .ghost()
                    .xsmall()
                    .disabled(!has_multi)
                    .icon(Icon::new(Lucide::ChevronLeft).size(px(14.)))
                    .tooltip(t(Msg::PrevImage))
                    .on_click(cx.listener(|this, _, window, cx| this.prev_image(window, cx))),
            )
            .child(
                Button::new("hud-next")
                    .ghost()
                    .xsmall()
                    .disabled(!has_multi)
                    .icon(Icon::new(Lucide::ChevronRight).size(px(14.)))
                    .tooltip(t(Msg::NextImage))
                    .on_click(cx.listener(|this, _, window, cx| this.next_image(window, cx))),
            )
            .child(hud_sep(p))
            // Zoom
            .child(
                Button::new("hud-zoom-out")
                    .ghost()
                    .xsmall()
                    .icon(Icon::new(Lucide::ZoomOut).size(px(14.)))
                    .tooltip(t(Msg::ZoomOut))
                    .on_click(cx.listener(|this, _, window, cx| this.zoom_step(1.0 / 1.28, window, cx))),
            )
            .child(
                Button::new("hud-zoom-fit")
                    .ghost()
                    .xsmall()
                    .label(format_zoom_percent(self.viewport.zoom))
                    .tooltip(t(Msg::FitWindow))
                    .on_click(cx.listener(|this, _, window, cx| this.reset_fit(window, cx))),
            )
            .child(
                Button::new("hud-zoom-in")
                    .ghost()
                    .xsmall()
                    .icon(Icon::new(Lucide::ZoomIn).size(px(14.)))
                    .tooltip(t(Msg::ZoomIn))
                    .on_click(cx.listener(|this, _, window, cx| this.zoom_step(1.28, window, cx))),
            )
            .child(hud_sep(p))
            // Rotate / Flip
            .child(
                Button::new("hud-rot-ccw")
                    .ghost()
                    .xsmall()
                    .icon(Icon::new(Lucide::RotateCcw).size(px(13.)))
                    .tooltip(t(Msg::RotateLeft))
                    .on_click(cx.listener(|this, _, _, cx| this.rotate_ccw(cx))),
            )
            .child(
                Button::new("hud-rot-cw")
                    .ghost()
                    .xsmall()
                    .icon(Icon::new(Lucide::RotateCw).size(px(13.)))
                    .tooltip(t(Msg::RotateRight))
                    .on_click(cx.listener(|this, _, _, cx| this.rotate_cw(cx))),
            )
            .child(
                Button::new("hud-flip-h")
                    .ghost()
                    .xsmall()
                    .icon(Icon::new(Lucide::FlipHorizontal2).size(px(13.)))
                    .tooltip(t(Msg::FlipHorizontal))
                    .on_click(cx.listener(|this, _, _, cx| this.flip_h(cx))),
            )
            .child(hud_sep(p))
            // Copy / Trash
            .child(
                Button::new("hud-copy")
                    .ghost()
                    .xsmall()
                    .icon(Icon::new(Lucide::Copy).size(px(13.)))
                    .tooltip(t(Msg::CopyImage))
                    .on_click(cx.listener(|this, _, _, cx| this.copy_current_image(cx))),
            )
            .child(
                Button::new("hud-trash")
                    .ghost()
                    .xsmall()
                    .disabled(!has_file)
                    .icon(Icon::new(Lucide::Trash).size(px(13.)))
                    .tooltip(t(Msg::DeleteToTrash))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.delete_current_to_trash(window, cx);
                    })),
            )
            .child(hud_sep(p))
            // Filmstrip / Slideshow / EXIF / Fullscreen
            .child(
                Button::new("hud-filmstrip")
                    .ghost()
                    .xsmall()
                    .selected(self.show_filmstrip)
                    .icon(Icon::new(Lucide::Images).size(px(13.)))
                    .tooltip(t(Msg::Filmstrip))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_filmstrip(cx))),
            )
            .child(
                Button::new("hud-slideshow")
                    .ghost()
                    .xsmall()
                    .selected(self.slideshow_active)
                    .icon(
                        Icon::new(if self.slideshow_active {
                            Lucide::Pause
                        } else {
                            Lucide::Play
                        })
                        .size(px(13.)),
                    )
                    .tooltip(t(Msg::Slideshow))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_slideshow(cx))),
            )
            .child(
                Button::new("hud-exif")
                    .ghost()
                    .xsmall()
                    .selected(self.show_exif)
                    .icon(Icon::new(Lucide::Info).size(px(13.)))
                    .tooltip(t(Msg::ExifInfo))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_exif_panel(cx))),
            )
            .child(
                Button::new("hud-fullscreen")
                    .ghost()
                    .xsmall()
                    .icon(Icon::new(Lucide::Maximize2).size(px(13.)))
                    .tooltip(t(Msg::Fullscreen))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.toggle_fullscreen(window, cx);
                    })),
            );

        Some(
            div()
                .absolute()
                .bottom(px(16.))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(pill)
                .into_any_element(),
        )
    }

    pub(crate) fn render_animation_bar(&self, p: Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        let img = self.active_image.as_ref()?;
        if !img.is_animated() {
            return None;
        }
        let total = img.frames.len();
        let cur = (self.anim_frame % total) + 1;

        Some(
            h_flex()
                .id("anim-controls")
                .absolute()
                .top(px(12.))
                .left(px(12.))
                .px(px(8.))
                .py(px(4.))
                .gap(px(4.))
                .items_center()
                .rounded(px(999.))
                .bg(p.hud_bg)
                .border_1()
                .border_color(p.hud_border)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    Button::new("anim-prev")
                        .ghost()
                        .xsmall()
                        .icon(Icon::new(Lucide::SkipBack).size(px(12.)))
                        .tooltip(t(Msg::AnimPrevFrame))
                        .on_click(cx.listener(|this, _, _, cx| this.anim_step(-1, cx))),
                )
                .child(
                    Button::new("anim-play")
                        .ghost()
                        .xsmall()
                        .icon(
                            Icon::new(if self.anim_playing {
                                Lucide::Pause
                            } else {
                                Lucide::Play
                            })
                            .size(px(12.)),
                        )
                        .tooltip(if self.anim_playing {
                            t(Msg::AnimPause)
                        } else {
                            t(Msg::AnimPlay)
                        })
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_anim_play(cx))),
                )
                .child(
                    Button::new("anim-next")
                        .ghost()
                        .xsmall()
                        .icon(Icon::new(Lucide::SkipForward).size(px(12.)))
                        .tooltip(t(Msg::AnimNextFrame))
                        .on_click(cx.listener(|this, _, _, cx| this.anim_step(1, cx))),
                )
                .child(
                    div()
                        .px(px(4.))
                        .text_xs()
                        .text_color(p.text_secondary)
                        .child(format!("{cur}/{total}")),
                )
                .into_any_element(),
        )
    }

    pub(crate) fn render_edge_arrows(&self, p: Palette, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if self.gallery.len() <= 1 || !self.hud_visible {
            return Vec::new();
        }
        let left_arrow = div()
            .id("edge-prev")
            .absolute()
            .left(px(14.))
            .top_0()
            .bottom_0()
            .flex()
            .items_center()
            .child(
                div()
                    .id("edge-prev-btn")
                    .w(px(36.))
                    .h(px(36.))
                    .rounded(px(999.))
                    .bg(p.hud_bg)
                    .border_1()
                    .border_color(p.hud_border)
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|s| s.bg(p.surface_subtle))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|this, _, window, cx| this.prev_image(window, cx)))
                    .child(
                        Icon::new(Lucide::ChevronLeft)
                            .size(px(18.))
                            .text_color(p.text),
                    ),
            )
            .into_any_element();

        let right_arrow = div()
            .id("edge-next")
            .absolute()
            .right(px(14.))
            .top_0()
            .bottom_0()
            .flex()
            .items_center()
            .child(
                div()
                    .id("edge-next-btn")
                    .w(px(36.))
                    .h(px(36.))
                    .rounded(px(999.))
                    .bg(p.hud_bg)
                    .border_1()
                    .border_color(p.hud_border)
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|s| s.bg(p.surface_subtle))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|this, _, window, cx| this.next_image(window, cx)))
                    .child(
                        Icon::new(Lucide::ChevronRight)
                            .size(px(18.))
                            .text_color(p.text),
                    ),
            )
            .into_any_element();

        vec![left_arrow, right_arrow]
    }

    pub(crate) fn render_toast(&self, p: Palette) -> Option<AnyElement> {
        let msg = self.toast.as_ref()?;
        Some(
            div()
                .absolute()
                .top(px(16.))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(
                    div()
                        .px(px(14.))
                        .py(px(6.))
                        .rounded(px(999.))
                        .bg(p.hud_bg)
                        .border_1()
                        .border_color(p.hud_border)
                        .shadow_md()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.text)
                        .child(msg.clone()),
                )
                .into_any_element(),
        )
    }
}

fn hud_sep(p: Palette) -> Div {
    div().w(px(1.)).h(px(16.)).mx(px(4.)).bg(p.hairline)
}
