//! First-class EXIF & Metadata Inspector drawer (live-updated while flipping images).

use crate::i18n::{t, Msg};
use crate::platform;
use crate::theme::Palette;
use crate::viewer::PixSeeApp;
use chrono::{DateTime, Local};
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{h_flex, v_flex, Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use pixsee_core::{format_bytes, format_megapixels};
use pixsee_decode::RawDecodeStage;
use pixsee_exif::Histogram;

impl PixSeeApp {
    pub(crate) fn render_exif_panel(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let decoded = self.active_image.as_ref();
        let entry = self.gallery.current();

        let header = h_flex()
            .h(px(40.))
            .w_full()
            .px(px(14.))
            .items_center()
            .justify_between()
            .border_b_1()
            .border_color(p.hairline)
            .child(
                h_flex()
                    .gap(px(6.))
                    .items_center()
                    .child(Icon::new(Lucide::Camera).size(px(13.)).text_color(p.accent))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(t(Msg::ExifPanelTitle)),
                    ),
            )
            .child(
                h_flex()
                    .gap(px(4.))
                    .items_center()
                    .when(decoded.is_some_and(|d| d.exif.has_exif), |el| {
                        el.child(
                            Button::new("exif-copy-summary")
                                .ghost()
                                .xsmall()
                                .icon(Icon::new(Lucide::Copy).size(px(12.)))
                                .label(t(Msg::CopyExifSummary))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.copy_exif_summary(cx);
                                })),
                        )
                    })
                    .child(
                        Button::new("exif-close")
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(Lucide::X).size(px(13.)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toggle_exif_panel(cx);
                            })),
                    ),
            );

        let mut content = v_flex()
            .id("exif-scroll-body")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .p(px(12.))
            .gap(px(10.));

        if let Some(img) = decoded {
            let exif = &img.exif;

            // 1. Camera & Exposure Summary Card (when camera EXIF exists)
            let has_shooting = exif.summary.camera.is_some()
                || exif.summary.lens.is_some()
                || exif.summary.focal_length.is_some()
                || exif.summary.aperture.is_some()
                || exif.summary.shutter_speed.is_some()
                || exif.summary.iso.is_some();

            if has_shooting {
                let pills: Vec<String> = [
                    exif.summary.focal_length.clone(),
                    exif.summary.aperture.clone(),
                    exif.summary.shutter_speed.clone(),
                    exif.summary.iso.clone(),
                    exif.summary.exposure_bias.clone(),
                ]
                .into_iter()
                .flatten()
                .collect();

                let mut cam_card = v_flex()
                    .w_full()
                    .p(px(10.))
                    .gap(px(6.))
                    .rounded(px(8.))
                    .bg(p.card_bg)
                    .border_1()
                    .border_color(p.hairline);

                if let Some(ref cam) = exif.summary.camera {
                    cam_card = cam_card.child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(cam.clone()),
                    );
                }
                if let Some(ref lens) = exif.summary.lens {
                    cam_card = cam_card.child(
                        div()
                            .text_xs()
                            .text_color(p.text_secondary)
                            .child(lens.clone()),
                    );
                }
                if !pills.is_empty() {
                    let mut pill_row = h_flex().w_full().flex_wrap().gap(px(5.)).pt(px(2.));
                    for pill in pills {
                        pill_row = pill_row.child(
                            div()
                                .px(px(7.))
                                .py(px(2.))
                                .rounded(px(5.))
                                .bg(p.accent_subtle)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.text)
                                .child(pill),
                        );
                    }
                    cam_card = cam_card.child(pill_row);
                }
                if let Some(ref dt) = exif.summary.date_taken {
                    cam_card = cam_card.child(
                        div()
                            .pt(px(2.))
                            .text_xs()
                            .text_color(p.text_muted)
                            .child(dt.clone()),
                    );
                }
                content = content.child(cam_card);
            }

            // 2. Mini RGB / Luminance Histogram
            content = content.child(render_histogram_card(&img.histogram, p));

            // 3. File & Format Info Card (always visible)
            let dims = format!(
                "{} × {} ({})",
                img.width,
                img.height,
                format_megapixels(img.width, img.height)
            );
            let format_label = match img.raw_stage {
                RawDecodeStage::EmbeddedPreview => {
                    format!("{} · {}", img.format.full_label(), t(Msg::RawPreviewBadge))
                }
                RawDecodeStage::FullRaw => {
                    format!("{} · {}", img.format.full_label(), t(Msg::RawFullBadge))
                }
                RawDecodeStage::NotRaw => img.format.full_label().to_string(),
            };

            let mut file_card = section_card(t(Msg::ExifFileInfo), p);
            file_card = file_card
                .child(kv_row(t(Msg::ExifFormat), format_label, p))
                .child(kv_row(t(Msg::ExifDimensions), dims, p))
                .child(kv_row(t(Msg::ExifColorInfo), img.color_info.clone(), p));

            if let Some(ent) = entry {
                file_card = file_card.child(kv_row(
                    t(Msg::ExifFileSize),
                    format_bytes(ent.file_size),
                    p,
                ));
                if let Some(mod_time) = ent.modified {
                    let dt: DateTime<Local> = mod_time.into();
                    file_card = file_card.child(kv_row(
                        t(Msg::ExifModified),
                        dt.format("%Y-%m-%d %H:%M:%S").to_string(),
                        p,
                    ));
                }
                let path_str = ent.path.to_string_lossy().into_owned();
                let path_for_reveal = ent.path.clone();
                file_card = file_card.child(
                    v_flex()
                        .w_full()
                        .pt(px(4.))
                        .gap(px(4.))
                        .child(
                            h_flex()
                                .w_full()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .child(t(Msg::ExifPath)),
                                )
                                .child(
                                    h_flex()
                                        .gap(px(2.))
                                        .child(
                                            Button::new("exif-copy-path")
                                                .ghost()
                                                .xsmall()
                                                .icon(Icon::new(Lucide::Copy).size(px(11.)))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.copy_current_path(cx);
                                                })),
                                        )
                                        .child(
                                            Button::new("exif-reveal-path")
                                                .ghost()
                                                .xsmall()
                                                .icon(Icon::new(Lucide::FolderOpen).size(px(11.)))
                                                .on_click(move |_, _, _| {
                                                    platform::reveal_in_folder(&path_for_reveal);
                                                }),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .w_full()
                                .text_xs()
                                .text_color(p.text_secondary)
                                .overflow_hidden()
                                .child(path_str),
                        ),
                );
            }
            content = content.child(file_card);

            // 4. Detailed Shooting Parameters (only render non-empty fields)
            let detail_rows: Vec<(Msg, &Option<String>)> = vec![
                (Msg::ExifDateTaken, &exif.summary.date_taken),
                (Msg::ExifProgram, &exif.details.exposure_program),
                (Msg::ExifMetering, &exif.details.metering_mode),
                (Msg::ExifWhiteBalance, &exif.details.white_balance),
                (Msg::ExifFlash, &exif.details.flash),
                (Msg::ExifColorSpace, &exif.details.color_space),
                (Msg::ExifOrientation, &exif.details.orientation_label),
                (Msg::ExifSoftware, &exif.details.software),
                (Msg::ExifArtist, &exif.details.artist),
                (Msg::ExifCopyright, &exif.details.copyright),
            ];
            let populated: Vec<_> = detail_rows
                .into_iter()
                .filter_map(|(m, v)| v.as_ref().map(|s| (m, s.clone())))
                .collect();
            if !populated.is_empty() && exif.has_exif {
                let mut shoot_card = section_card(t(Msg::ExifShootingDetails), p);
                for (lbl, val) in populated {
                    shoot_card = shoot_card.child(kv_row(t(lbl), val, p));
                }
                content = content.child(shoot_card);
            }

            // 5. GPS Location Card
            if let Some(ref gps) = exif.gps {
                let coords = gps.coords_decimal.clone();
                let url = gps.maps_url.clone();
                let mut gps_card = section_card(t(Msg::ExifGpsLocation), p)
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.text)
                            .child(format!("{}  {}", gps.latitude_dms, gps.longitude_dms)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child(coords.clone()),
                    );
                if let Some(alt) = gps.altitude_m {
                    gps_card = gps_card.child(kv_row(
                        t(Msg::ExifAltitude),
                        format!("{alt:.1} m"),
                        p,
                    ));
                }
                gps_card = gps_card.child(
                    h_flex()
                        .pt(px(4.))
                        .gap(px(6.))
                        .child(
                            Button::new("exif-copy-gps")
                                .outline()
                                .xsmall()
                                .icon(Icon::new(Lucide::Copy).size(px(11.)))
                                .label(t(Msg::CopyCoords))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(coords.clone()));
                                    this.show_toast(t(Msg::ToastCopiedTag), cx);
                                })),
                        )
                        .child(
                            Button::new("exif-open-map")
                                .outline()
                                .xsmall()
                                .icon(Icon::new(Lucide::MapPin).size(px(11.)))
                                .label(t(Msg::OpenInMap))
                                .on_click(move |_, _, _| {
                                    platform::open_url(&url);
                                }),
                        ),
                );
                content = content.child(gps_card);
            }

            // 6. Collapsible Searchable All Raw EXIF Tags
            if exif.has_exif {
                let expanded = self.exif_raw_expanded;
                let filter_text = self
                    .exif_search_input
                    .read(cx)
                    .value()
                    .trim()
                    .to_ascii_lowercase();

                let mut raw_section = v_flex()
                    .w_full()
                    .p(px(10.))
                    .gap(px(6.))
                    .rounded(px(8.))
                    .bg(p.card_bg)
                    .border_1()
                    .border_color(p.hairline)
                    .child(
                        h_flex()
                            .id("exif-raw-toggle")
                            .w_full()
                            .items_center()
                            .justify_between()
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.exif_raw_expanded = !this.exif_raw_expanded;
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(format!(
                                        "{} ({})",
                                        t(Msg::ExifAllTags),
                                        exif.raw_tags.len()
                                    )),
                            )
                            .child(
                                Icon::new(if expanded {
                                    Lucide::ChevronUp
                                } else {
                                    Lucide::ChevronDown
                                })
                                .size(px(13.))
                                .text_color(p.text_muted),
                            ),
                    );

                if expanded {
                    raw_section = raw_section.child(
                        div().w_full().pt(px(2.)).child(
                            Input::new(&self.exif_search_input)
                                .xsmall()
                                .cleanable(true),
                        ),
                    );

                    let mut list = v_flex().w_full().gap(px(3.)).pt(px(2.));
                    for (idx, tag) in exif.raw_tags.iter().enumerate() {
                        if !filter_text.is_empty()
                            && !tag.name.to_ascii_lowercase().contains(&filter_text)
                            && !tag.value.to_ascii_lowercase().contains(&filter_text)
                        {
                            continue;
                        }
                        let copy_line = format!("{}: {}", tag.name, tag.value);
                        list = list.child(
                            h_flex()
                                .id(SharedString::from(format!("raw-tag-{idx}")))
                                .w_full()
                                .px(px(6.))
                                .py(px(3.))
                                .rounded(px(4.))
                                .gap(px(6.))
                                .items_start()
                                .justify_between()
                                .cursor_pointer()
                                .hover(|s| s.bg(p.hover_bg))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        copy_line.clone(),
                                    ));
                                    this.show_toast(t(Msg::ToastCopiedTag), cx);
                                }))
                                .child(
                                    div()
                                        .w(px(108.))
                                        .flex_shrink_0()
                                        .text_xs()
                                        .text_color(p.text_muted)
                                        .overflow_hidden()
                                        .child(tag.name.clone()),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_xs()
                                        .text_color(p.text_secondary)
                                        .overflow_hidden()
                                        .child(tag.value.clone()),
                                ),
                        );
                    }
                    raw_section = raw_section.child(list);
                }
                content = content.child(raw_section);
            } else {
                content = content.child(
                    div()
                        .w_full()
                        .p(px(10.))
                        .rounded(px(8.))
                        .bg(p.card_bg)
                        .border_1()
                        .border_color(p.hairline)
                        .text_xs()
                        .text_color(p.text_muted)
                        .child(t(Msg::ExifNoData)),
                );
            }
        }

        v_flex()
            .w(px(304.))
            .h_full()
            .flex_shrink_0()
            .bg(p.panel_bg)
            .border_l_1()
            .border_color(p.border)
            .child(header)
            .child(content)
            .into_any_element()
    }
}

fn section_card(title: SharedString, p: Palette) -> Div {
    v_flex()
        .w_full()
        .p(px(10.))
        .gap(px(5.))
        .rounded(px(8.))
        .bg(p.card_bg)
        .border_1()
        .border_color(p.hairline)
        .child(
            div()
                .pb(px(2.))
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.text)
                .child(title),
        )
}

fn kv_row(label: SharedString, value: String, p: Palette) -> Div {
    h_flex()
        .w_full()
        .gap(px(8.))
        .items_start()
        .justify_between()
        .child(
            div()
                .w(px(84.))
                .flex_shrink_0()
                .text_xs()
                .text_color(p.text_muted)
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_xs()
                .text_color(p.text_secondary)
                .text_right()
                .overflow_hidden()
                .child(value),
        )
}

fn render_histogram_card(hist: &Histogram, p: Palette) -> Div {
    let chart_h = 52.0f32;
    let mut bars = h_flex()
        .w_full()
        .h(px(chart_h))
        .items_end()
        .gap(px(1.))
        .px(px(2.))
        .pt(px(4.))
        .rounded(px(5.))
        .bg(if p.is_dark {
            rgb(0x141416)
        } else {
            rgb(0xededf0)
        });

    for i in 0..hist.bins {
        let l = hist.luma.get(i).copied().unwrap_or(0.0);
        let r = hist.r.get(i).copied().unwrap_or(0.0);
        let g = hist.g.get(i).copied().unwrap_or(0.0);
        let b = hist.b.get(i).copied().unwrap_or(0.0);
        let h_l = (l * (chart_h - 6.0)).max(1.0);
        let h_r = r * (chart_h - 6.0);
        let h_g = g * (chart_h - 6.0);
        let h_b = b * (chart_h - 6.0);

        bars = bars.child(
            div()
                .relative()
                .flex_1()
                .h_full()
                .flex()
                .items_end()
                .child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .right_0()
                        .h(px(h_r))
                        .bg(rgba(0xff453a44)),
                )
                .child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .right_0()
                        .h(px(h_g))
                        .bg(rgba(0x30d15844)),
                )
                .child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .right_0()
                        .h(px(h_b))
                        .bg(rgba(0x0a84ff44)),
                )
                .child(
                    div()
                        .w_full()
                        .h(px(h_l))
                        .bg(if p.is_dark {
                            rgba(0xebebf099)
                        } else {
                            rgba(0x1d1d1f88)
                        }),
                ),
        );
    }

    section_card(t(Msg::ExifHistogram), p).child(bars)
}
