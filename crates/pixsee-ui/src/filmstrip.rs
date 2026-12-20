//! Collapsible bottom thumbnail filmstrip for quick visual directory browsing.

use crate::theme::Palette;
use crate::viewer::PixSeeApp;
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::{h_flex, Icon};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

impl PixSeeApp {
    pub(crate) fn render_filmstrip(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let total = self.gallery.len();
        let active = self.gallery.current_index.unwrap_or(0);

        // Render a smooth centered window of up to 41 thumbnails around the active index
        // so folders with thousands of photos stay 120fps instant!
        let window_radius = 20usize;
        let start = active.saturating_sub(window_radius);
        let end = (active + window_radius + 1).min(total);

        let mut strip = h_flex()
            .id("filmstrip-scroll")
            .h(px(78.))
            .w_full()
            .px(px(12.))
            .gap(px(6.))
            .items_center()
            .justify_center()
            .overflow_x_scroll()
            .bg(p.panel_bg)
            .border_t_1()
            .border_color(p.border);

        for idx in start..end {
            let entry = &self.gallery.entries[idx];
            let is_active = idx == active;
            let thumb_img = self.thumb_textures.get(&entry.path).cloned();

            let tile = div()
                .id(SharedString::from(format!("thumb-{idx}")))
                .w(px(64.))
                .h(px(58.))
                .flex_shrink_0()
                .rounded(px(6.))
                .overflow_hidden()
                .cursor_pointer()
                .bg(p.surface_subtle)
                .border_2()
                .border_color(if is_active { p.accent } else { p.hairline })
                .flex()
                .items_center()
                .justify_center()
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.jump_to_index(idx, window, cx);
                }))
                .when_some(thumb_img, |el, render_img| {
                    el.child(
                        img(render_img)
                            .size_full()
                            .object_fit(ObjectFit::Cover),
                    )
                })
                .when(!self.thumb_textures.contains_key(&entry.path), |el| {
                    el.child(
                        Icon::new(Lucide::Image)
                            .size(px(16.))
                            .text_color(p.text_muted),
                    )
                });

            strip = strip.child(tile);
        }

        strip.into_any_element()
    }
}
