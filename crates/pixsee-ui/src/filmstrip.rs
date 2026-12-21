//! Left sidebar thumbnail strip (macOS Preview–style) for quick browsing.

use crate::theme::Palette;
use crate::ui::{icon, v_flex};
use crate::viewer::PixSeeApp;
use gpui::prelude::FluentBuilder as _;
use gpui::*;
use gpui_kit_assets::IconName as Lucide;

impl PixSeeApp {
    pub(crate) fn render_filmstrip(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let total = self.gallery.len();
        let active = self.gallery.current_index.unwrap_or(0);

        // Keep a generous window around the active item so scrolling feels continuous.
        let window_radius = 40usize;
        let start = active.saturating_sub(window_radius);
        let end = (active + window_radius + 1).min(total);

        let mut strip = v_flex()
            .id("sidebar-thumbs")
            .w(px(112.))
            .h_full()
            .flex_shrink_0()
            .px(px(10.))
            .py(px(10.))
            .gap(px(8.))
            .items_center()
            .overflow_y_scroll()
            .bg(p.panel_bg)
            .border_r_1()
            .border_color(p.border);

        for idx in start..end {
            let entry = &self.gallery.entries[idx];
            let is_active = idx == active;
            let thumb_img = self.thumb_textures.get(&entry.path).cloned();

            let tile = div()
                .id(SharedString::from(format!("thumb-{idx}")))
                .w(px(88.))
                .h(px(88.))
                .flex_shrink_0()
                .rounded(px(6.))
                .overflow_hidden()
                .cursor_pointer()
                .bg(p.surface_subtle)
                .border_2()
                .border_color(if is_active { p.accent } else { p.hairline })
                .when(is_active, |el| el.shadow_sm())
                .flex()
                .items_center()
                .justify_center()
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.jump_to_index(idx, window, cx);
                }))
                .when_some(thumb_img, |el, render_img| {
                    el.child(img(render_img).size_full().object_fit(ObjectFit::Cover))
                })
                .when(!self.thumb_textures.contains_key(&entry.path), |el| {
                    el.child(icon(Lucide::Image, px(18.), p.text_muted))
                });

            strip = strip.child(tile);
        }

        strip.into_any_element()
    }
}
