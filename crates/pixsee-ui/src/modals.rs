//! Clean Ace-style modal overlays: Settings (with auto-update), Rename (`F2`), and Shortcuts (`?`).

use crate::i18n::{current_locale, t, Locale, Msg};
use crate::platform;
use crate::theme::Palette;
use crate::ui::{h_flex, v_flex, UiButton};
use crate::viewer::{ModalKind, PixSeeApp};
use gpui::prelude::FluentBuilder as _;
use gpui::*;
use gpui_kit_assets::IconName as Lucide;
use pixsee_core::{SortDirection, SortField, SortOrder};
use pixsee_store::{CanvasBackdrop, ThemePreference, WheelBehavior};
use pixsee_update::{UpdatePhase, Updater};

impl PixSeeApp {
    pub(crate) fn render_modal_overlay(
        &self,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let modal = self.modal.as_ref()?;
        let card = match modal {
            ModalKind::Settings => self.render_settings_card(p, cx),
            ModalKind::Rename => self.render_rename_card(p, cx),
            ModalKind::Shortcuts => self.render_shortcuts_card(p, cx),
        };

        Some(
            div()
                .id("modal-backdrop")
                .absolute()
                .inset_0()
                .occlude()
                .bg(rgba(0x00000066))
                .flex()
                .items_center()
                .justify_center()
                .p(px(24.))
                .on_click(cx.listener(|this, _, _, cx| this.close_modal(cx)))
                .child(card)
                .into_any_element(),
        )
    }

    fn render_settings_card(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let s = &self.settings;

        let body = v_flex()
            .w_full()
            .gap(px(12.))
            .child(setting_row(
                t(Msg::ThemeLabel),
                h_flex()
                    .gap(px(4.))
                    .child(seg_btn(
                        "set-th-sys",
                        t(Msg::ThemeSystem),
                        s.theme == ThemePreference::System,
                        p,
                        cx.listener(|this, _, window, cx| {
                            this.set_theme_pref(ThemePreference::System, window, cx);
                        }),
                    ))
                    .child(seg_btn(
                        "set-th-dark",
                        t(Msg::ThemeDark),
                        s.theme == ThemePreference::Dark,
                        p,
                        cx.listener(|this, _, window, cx| {
                            this.set_theme_pref(ThemePreference::Dark, window, cx);
                        }),
                    ))
                    .child(seg_btn(
                        "set-th-light",
                        t(Msg::ThemeLight),
                        s.theme == ThemePreference::Light,
                        p,
                        cx.listener(|this, _, window, cx| {
                            this.set_theme_pref(ThemePreference::Light, window, cx);
                        }),
                    ))
                    .into_any_element(),
                p,
            ))
            .child(setting_row(
                t(Msg::LanguageLabel),
                h_flex()
                    .gap(px(4.))
                    .child(seg_btn(
                        "set-lang-sys",
                        t(Msg::LangSystem),
                        s.language == "system",
                        p,
                        cx.listener(|this, _, _, cx| this.set_language_pref("system", cx)),
                    ))
                    .child(seg_btn(
                        "set-lang-zh",
                        "简体中文".into(),
                        s.language == "zh-CN",
                        p,
                        cx.listener(|this, _, _, cx| this.set_language_pref("zh-CN", cx)),
                    ))
                    .child(seg_btn(
                        "set-lang-en",
                        "English".into(),
                        s.language == "en",
                        p,
                        cx.listener(|this, _, _, cx| this.set_language_pref("en", cx)),
                    ))
                    .into_any_element(),
                p,
            ))
            .child(setting_row(
                t(Msg::BackdropLabel),
                h_flex()
                    .flex_wrap()
                    .gap(px(4.))
                    .child(seg_btn(
                        "set-bg-th",
                        t(Msg::BackdropTheme),
                        s.backdrop == CanvasBackdrop::Theme,
                        p,
                        cx.listener(|this, _, _, cx| this.set_backdrop(CanvasBackdrop::Theme, cx)),
                    ))
                    .child(seg_btn(
                        "set-bg-blk",
                        t(Msg::BackdropBlack),
                        s.backdrop == CanvasBackdrop::Black,
                        p,
                        cx.listener(|this, _, _, cx| this.set_backdrop(CanvasBackdrop::Black, cx)),
                    ))
                    .child(seg_btn(
                        "set-bg-dk",
                        t(Msg::BackdropDarkGray),
                        s.backdrop == CanvasBackdrop::DarkGray,
                        p,
                        cx.listener(|this, _, _, cx| {
                            this.set_backdrop(CanvasBackdrop::DarkGray, cx);
                        }),
                    ))
                    .child(seg_btn(
                        "set-bg-lt",
                        t(Msg::BackdropLightGray),
                        s.backdrop == CanvasBackdrop::LightGray,
                        p,
                        cx.listener(|this, _, _, cx| {
                            this.set_backdrop(CanvasBackdrop::LightGray, cx);
                        }),
                    ))
                    .child(seg_btn(
                        "set-bg-chk",
                        t(Msg::BackdropCheckerboard),
                        s.backdrop == CanvasBackdrop::Checkerboard,
                        p,
                        cx.listener(|this, _, _, cx| {
                            this.set_backdrop(CanvasBackdrop::Checkerboard, cx);
                        }),
                    ))
                    .into_any_element(),
                p,
            ))
            .child(setting_row(
                t(Msg::WheelBehaviorLabel),
                h_flex()
                    .gap(px(4.))
                    .child(seg_btn(
                        "set-wh-zoom",
                        t(Msg::WheelZoom),
                        s.wheel_behavior == WheelBehavior::Zoom,
                        p,
                        cx.listener(|this, _, _, cx| {
                            this.set_wheel_behavior(WheelBehavior::Zoom, cx);
                        }),
                    ))
                    .child(seg_btn(
                        "set-wh-nav",
                        t(Msg::WheelNavigate),
                        s.wheel_behavior == WheelBehavior::Navigate,
                        p,
                        cx.listener(|this, _, _, cx| {
                            this.set_wheel_behavior(WheelBehavior::Navigate, cx);
                        }),
                    ))
                    .into_any_element(),
                p,
            ))
            .child(setting_row(
                t(Msg::SortOrderLabel),
                h_flex()
                    .gap(px(4.))
                    .child(seg_btn(
                        "set-sort-name",
                        t(Msg::SortName),
                        s.sort_field == SortField::Name,
                        p,
                        cx.listener(|this, _, _, cx| {
                            let dir = this.settings.sort_direction;
                            this.set_sort_order(
                                SortOrder {
                                    field: SortField::Name,
                                    direction: dir,
                                },
                                cx,
                            );
                        }),
                    ))
                    .child(seg_btn(
                        "set-sort-mod",
                        t(Msg::SortModified),
                        s.sort_field == SortField::Modified,
                        p,
                        cx.listener(|this, _, _, cx| {
                            let dir = this.settings.sort_direction;
                            this.set_sort_order(
                                SortOrder {
                                    field: SortField::Modified,
                                    direction: dir,
                                },
                                cx,
                            );
                        }),
                    ))
                    .child(seg_btn(
                        "set-sort-size",
                        t(Msg::SortSize),
                        s.sort_field == SortField::Size,
                        p,
                        cx.listener(|this, _, _, cx| {
                            let dir = this.settings.sort_direction;
                            this.set_sort_order(
                                SortOrder {
                                    field: SortField::Size,
                                    direction: dir,
                                },
                                cx,
                            );
                        }),
                    ))
                    .child(seg_btn(
                        "set-sort-dir",
                        if s.sort_direction == SortDirection::Asc {
                            t(Msg::SortAsc)
                        } else {
                            t(Msg::SortDesc)
                        },
                        false,
                        p,
                        cx.listener(|this, _, _, cx| {
                            let field = this.settings.sort_field;
                            let next_dir = if this.settings.sort_direction == SortDirection::Asc {
                                SortDirection::Desc
                            } else {
                                SortDirection::Asc
                            };
                            this.set_sort_order(
                                SortOrder {
                                    field,
                                    direction: next_dir,
                                },
                                cx,
                            );
                        }),
                    ))
                    .into_any_element(),
                p,
            ))
            .child(setting_row(
                t(Msg::SlideshowIntervalLabel),
                h_flex()
                    .gap(px(4.))
                    .children([2u64, 4, 6, 10].into_iter().map(|secs| {
                        seg_btn(
                            SharedString::from(format!("set-ss-{secs}")),
                            SharedString::from(format!("{secs}s")),
                            s.slideshow_interval_secs == secs,
                            p,
                            cx.listener(move |this, _, _, cx| {
                                this.set_slideshow_interval(secs, cx);
                            }),
                        )
                    }))
                    .into_any_element(),
                p,
            ))
            .child(setting_row(
                t(Msg::AutoHideHudLabel),
                seg_btn(
                    "set-hud-auto",
                    if s.auto_hide_hud {
                        "ON".into()
                    } else {
                        "OFF".into()
                    },
                    s.auto_hide_hud,
                    p,
                    cx.listener(|this, _, _, cx| this.toggle_auto_hide_hud(cx)),
                )
                .into_any_element(),
                p,
            ))
            .child(setting_row(
                t(Msg::PreferFullRawLabel),
                seg_btn(
                    "set-raw-full",
                    if s.raw_prefer_full {
                        "ON".into()
                    } else {
                        "OFF".into()
                    },
                    s.raw_prefer_full,
                    p,
                    cx.listener(|this, _, _, cx| this.toggle_prefer_full_raw(cx)),
                )
                .into_any_element(),
                p,
            ))
            .child(
                v_flex()
                    .w_full()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_secondary)
                            .child(t(Msg::DefaultOpenerLabel)),
                    )
                    .child(
                        UiButton::new("set-default-opener")
                            .outline()
                            .xsmall()
                            .disabled(self.setting_default_opener)
                            .label(t(Msg::DefaultOpenerAction))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.apply_default_image_opener(cx);
                            }))
                            .render_with(p),
                    ),
            )
            .child(div().w_full().h(px(1.)).bg(p.hairline))
            .child(self.render_update_section(p, cx));

        let footer = h_flex()
            .w_full()
            .justify_between()
            .items_center()
            .child(
                UiButton::new("set-show-shortcuts")
                    .ghost()
                    .small()
                    .icon(Lucide::Keyboard, px(13.))
                    .label(t(Msg::Shortcuts))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.modal = Some(ModalKind::Shortcuts);
                        cx.notify();
                    }))
                    .render_with(p),
            )
            .child(
                UiButton::new("set-done")
                    .primary()
                    .small()
                    .label(t(Msg::Close))
                    .on_click(cx.listener(|this, _, _, cx| this.close_modal(cx)))
                    .render_with(p),
            )
            .into_any_element();

        modal_shell(
            t(Msg::SettingsTitle),
            px(540.),
            p,
            body.into_any_element(),
            footer,
            cx,
        )
    }

    fn render_update_section(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let status = Updater::global().map(|u| u.status());
        let current_ver = format!("v{}", pixsee_update::current_version());

        let (status_text, is_busy, is_ready, is_disabled, notes_url) = match status {
            Some(st) => {
                let text = match st.phase {
                    UpdatePhase::Disabled => t(Msg::UpdateDisabledDev).to_string(),
                    UpdatePhase::Idle => format!("PixSee {current_ver}"),
                    UpdatePhase::Checking => t(Msg::UpdateChecking).to_string(),
                    UpdatePhase::UpToDate => format!("{} ({current_ver})", t(Msg::UpdateUpToDate)),
                    UpdatePhase::Available | UpdatePhase::Downloading => {
                        let pct = st
                            .total
                            .filter(|&tot| tot > 0)
                            .map(|tot| format!(" {}%", (st.received * 100 / tot).min(100)))
                            .unwrap_or_default();
                        format!("{}{pct}", t(Msg::UpdateDownloading))
                    }
                    UpdatePhase::Ready => format!(
                        "{}: v{}",
                        t(Msg::UpdateReady),
                        st.available_version.as_deref().unwrap_or("")
                    ),
                    UpdatePhase::Installing => t(Msg::UpdateInstalling).to_string(),
                    UpdatePhase::Error => st
                        .error
                        .unwrap_or_else(|| "Update check failed".to_string()),
                };
                (
                    text,
                    matches!(
                        st.phase,
                        UpdatePhase::Checking | UpdatePhase::Downloading | UpdatePhase::Installing
                    ),
                    st.phase == UpdatePhase::Ready,
                    st.phase == UpdatePhase::Disabled,
                    st.notes_url,
                )
            }
            None => (
                t(Msg::UpdateDisabledDev).to_string(),
                false,
                false,
                true,
                None,
            ),
        };

        v_flex()
            .w_full()
            .gap(px(8.))
            .child(setting_row(
                t(Msg::AutoCheckUpdatesLabel),
                seg_btn(
                    "set-upd-auto",
                    if self.settings.check_for_updates {
                        "ON".into()
                    } else {
                        "OFF".into()
                    },
                    self.settings.check_for_updates,
                    p,
                    cx.listener(|this, _, _, cx| this.toggle_check_for_updates(cx)),
                )
                .into_any_element(),
                p,
            ))
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        v_flex()
                            .min_w_0()
                            .flex_1()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.text)
                                    .child(format!(
                                        "{} · {current_ver}",
                                        t(Msg::UpdateSectionLabel)
                                    )),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .overflow_hidden()
                                    .child(status_text),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap(px(4.))
                            .items_center()
                            .when_some(notes_url, |el, url| {
                                el.child(
                                    UiButton::new("set-upd-notes")
                                        .ghost()
                                        .xsmall()
                                        .icon(Lucide::ExternalLink, px(11.))
                                        .label(t(Msg::ViewReleaseNotes))
                                        .on_click(move |_, _, _| {
                                            platform::open_url(&url);
                                        })
                                        .render_with(p),
                                )
                            })
                            .when(is_ready, |el| {
                                el.child(
                                    UiButton::new("set-upd-install")
                                        .primary()
                                        .xsmall()
                                        .label(t(Msg::InstallAndRestart))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.install_ready_update(cx);
                                        }))
                                        .render_with(p),
                                )
                            })
                            .when(!is_ready, |el| {
                                el.child(
                                    UiButton::new("set-upd-check")
                                        .outline()
                                        .xsmall()
                                        .disabled(is_disabled || is_busy)
                                        .icon(Lucide::RefreshCw, px(11.))
                                        .label(t(Msg::CheckForUpdates))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.check_updates_now(cx);
                                        }))
                                        .render_with(p),
                                )
                            }),
                    ),
            )
            .into_any_element()
    }

    fn render_rename_card(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let body = v_flex()
            .w_full()
            .gap(px(8.))
            .child(
                div()
                    .text_xs()
                    .text_color(p.text_secondary)
                    .child(t(Msg::RenameHint)),
            )
            .child(self.rename_input.clone())
            .into_any_element();

        let footer = h_flex()
            .w_full()
            .justify_end()
            .gap(px(8.))
            .child(
                UiButton::new("ren-cancel")
                    .outline()
                    .small()
                    .label(t(Msg::Cancel))
                    .on_click(cx.listener(|this, _, _, cx| this.close_modal(cx)))
                    .render_with(p),
            )
            .child(
                UiButton::new("ren-ok")
                    .primary()
                    .small()
                    .label(t(Msg::Confirm))
                    .on_click(cx.listener(|this, _, window, cx| this.commit_rename(window, cx)))
                    .render_with(p),
            )
            .into_any_element();

        modal_shell(t(Msg::RenameTitle), px(420.), p, body, footer, cx)
    }

    fn render_shortcuts_card(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let zh = current_locale() == Locale::ChineseSimplified;
        let rows: &[(&str, &str)] = if zh {
            &[
                ("滚轮 / 捏合 / + / -", "光标锚点缩放"),
                ("双击 / 0 / 1", "适应窗口 ↔ 100% 原尺寸"),
                ("← / → 或 A / D", "上一张 / 下一张"),
                ("Home / End", "首张 / 末张"),
                ("R / Shift+R / H / V", "顺时针 / 逆时针旋转 / 翻转"),
                ("I", "显示/隐藏 EXIF 检视面板"),
                ("B", "显示/隐藏缩略图侧边栏"),
                ("F / F11", "切换全屏"),
                ("T", "窗口置顶"),
                ("S", "幻灯片播放"),
                ("Shift+D", "切换 RAW 预览 / 全尺寸原片"),
                ("Space / , / .", "动图暂停与逐帧步进"),
                ("G", "切换画布背景（含棋盘格）"),
                ("Ctrl+C / Ctrl+V", "复制图片 / 粘贴剪贴板"),
                ("Ctrl+O / F2 / Del", "打开 / 重命名 / 移入回收站"),
            ]
        } else {
            &[
                ("Wheel / Pinch / + / -", "Zoom at cursor"),
                ("Double-click / 0 / 1", "Fit window ↔ 100%"),
                ("← / →  or  A / D", "Previous / Next image"),
                ("Home / End", "First / Last image"),
                ("R / Shift+R / H / V", "Rotate CW / CCW / Flip H / V"),
                ("I", "Toggle EXIF & Inspector"),
                ("B", "Toggle Thumbnail Sidebar"),
                ("F / F11", "Toggle Fullscreen"),
                ("T", "Pin Window on Top"),
                ("S", "Toggle Slideshow"),
                ("Shift+D", "Toggle RAW Preview / Full"),
                ("Space / , / .", "Play/Pause GIF & Frame Step"),
                ("G", "Cycle Canvas Backdrop"),
                ("Ctrl+C / Ctrl+V", "Copy Image / Paste Clipboard"),
                ("Ctrl+O / F2 / Del", "Open / Rename / Recycle Bin"),
            ]
        };

        let mut list = v_flex().w_full().gap(px(5.));
        for (keys, desc) in rows {
            list = list.child(
                h_flex()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .px(px(6.))
                            .py(px(2.))
                            .rounded(px(4.))
                            .bg(p.surface_subtle)
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.text)
                            .child(*keys),
                    )
                    .child(div().text_xs().text_color(p.text_secondary).child(*desc)),
            );
        }

        let footer = h_flex()
            .w_full()
            .justify_end()
            .child(
                UiButton::new("sc-close")
                    .primary()
                    .small()
                    .label(t(Msg::Close))
                    .on_click(cx.listener(|this, _, _, cx| this.close_modal(cx)))
                    .render_with(p),
            )
            .into_any_element();

        modal_shell(
            t(Msg::Shortcuts),
            px(440.),
            p,
            list.into_any_element(),
            footer,
            cx,
        )
    }
}

fn modal_shell(
    title: SharedString,
    width: Pixels,
    p: Palette,
    body: AnyElement,
    footer: AnyElement,
    cx: &mut Context<PixSeeApp>,
) -> AnyElement {
    v_flex()
        .id("modal-card")
        .w(width)
        .max_w_full()
        .max_h_full()
        .rounded(px(10.))
        .overflow_hidden()
        .bg(p.card_bg)
        .border_1()
        .border_color(p.border)
        .shadow_lg()
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(
            h_flex()
                .h(px(40.))
                .w_full()
                .flex_shrink_0()
                .px(px(16.))
                .items_center()
                .justify_between()
                .border_b_1()
                .border_color(p.hairline)
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text)
                        .child(title),
                )
                .child(
                    UiButton::new("modal-x")
                        .ghost()
                        .xsmall()
                        .icon(Lucide::X, px(13.))
                        .tooltip(t(Msg::Close))
                        .on_click(cx.listener(|this, _, _, cx| this.close_modal(cx)))
                        .render_with(p),
                ),
        )
        .child(
            div()
                .id("modal-body")
                .w_full()
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .p(px(16.))
                .child(body),
        )
        .child(
            div()
                .w_full()
                .flex_shrink_0()
                .px(px(16.))
                .py(px(12.))
                .border_t_1()
                .border_color(p.hairline)
                .child(footer),
        )
        .into_any_element()
}

fn setting_row(label: SharedString, control: AnyElement, p: Palette) -> Div {
    h_flex()
        .w_full()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .child(div().text_xs().text_color(p.text_secondary).child(label))
        .child(control)
}

fn seg_btn(
    id: impl Into<ElementId>,
    label: SharedString,
    active: bool,
    p: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let b = UiButton::new(id).xsmall().label(label).on_click(on_click);
    if active {
        b.primary().render_with(p)
    } else {
        b.outline().render_with(p)
    }
}
