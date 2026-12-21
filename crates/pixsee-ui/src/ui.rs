//! Ultra-lightweight pure-GPUI UI primitives (TitleBar, Icon, Button, TextInput, Flex helpers)
//! replacing heavy multi-megabyte component suites with zero feature loss.

use crate::theme::Palette;
use gpui::prelude::FluentBuilder as _;
use gpui::*;
use gpui_kit_assets::IconName;

#[inline]
pub fn h_flex() -> Div {
    div().flex().flex_row()
}

#[inline]
pub fn v_flex() -> Div {
    div().flex().flex_col()
}

/// Crisp vector icon rendered directly from bundled Lucide SVG bytes.
pub fn icon(name: IconName, sz: Pixels, color: Rgba) -> Svg {
    svg()
        .path(name.path())
        .size(sz)
        .flex_shrink_0()
        .text_color(color)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BtnKind {
    Ghost,
    Outline,
    Primary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BtnSize {
    Xs,
    Sm,
}

/// Lightweight hover tip rendered via GPUI's built-in tooltip layer.
pub struct SimpleTooltip {
    text: SharedString,
}

impl SimpleTooltip {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self { text: text.into() }
    }
}

impl Render for SimpleTooltip {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::for_window(window);
        div()
            .m(px(6.))
            .px(px(8.))
            .py(px(4.))
            .rounded(px(6.))
            .bg(p.hud_bg)
            .border_1()
            .border_color(p.hud_border)
            .shadow_md()
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(p.text)
            .child(self.text.clone())
    }
}

/// Minimalist, snappy pure-GPUI button with Ghost / Outline / Primary variants.
pub struct UiButton {
    id: ElementId,
    kind: BtnKind,
    size: BtnSize,
    icon_name: Option<IconName>,
    icon_size: Pixels,
    label: Option<SharedString>,
    tooltip: Option<SharedString>,
    selected: bool,
    disabled: bool,
    on_click: Option<Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>>,
}

impl UiButton {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            kind: BtnKind::Ghost,
            size: BtnSize::Xs,
            icon_name: None,
            icon_size: px(13.),
            label: None,
            tooltip: None,
            selected: false,
            disabled: false,
            on_click: None,
        }
    }

    pub fn ghost(mut self) -> Self {
        self.kind = BtnKind::Ghost;
        self
    }

    pub fn outline(mut self) -> Self {
        self.kind = BtnKind::Outline;
        self
    }

    pub fn primary(mut self) -> Self {
        self.kind = BtnKind::Primary;
        self
    }

    pub fn xsmall(mut self) -> Self {
        self.size = BtnSize::Xs;
        self
    }

    pub fn small(mut self) -> Self {
        self.size = BtnSize::Sm;
        self
    }

    pub fn icon(mut self, name: IconName, size: Pixels) -> Self {
        self.icon_name = Some(name);
        self.icon_size = size;
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn tooltip(mut self, tip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tip.into());
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }

    pub fn render_with(self, p: Palette) -> Stateful<Div> {
        let (h, px_pad) = match self.size {
            BtnSize::Xs => (px(24.), if self.label.is_some() { px(7.) } else { px(5.) }),
            BtnSize::Sm => (px(28.), px(10.)),
        };

        let (bg, hover_bg, border_color, fg) = match self.kind {
            BtnKind::Primary => (
                p.accent,
                if p.is_dark {
                    rgb(0x2894ff)
                } else {
                    rgb(0x0066d6)
                },
                p.accent,
                rgb(0xffffff),
            ),
            BtnKind::Outline => (
                if self.selected {
                    p.accent_subtle
                } else {
                    rgba(0x00000000)
                },
                p.hover_bg,
                if self.selected { p.accent } else { p.border },
                if self.selected { p.accent } else { p.text },
            ),
            BtnKind::Ghost => (
                if self.selected {
                    p.accent_subtle
                } else {
                    rgba(0x00000000)
                },
                p.hover_bg,
                rgba(0x00000000),
                if self.selected {
                    p.accent
                } else {
                    p.text_secondary
                },
            ),
        };

        let fg = if self.disabled { p.text_muted } else { fg };
        let disabled = self.disabled;
        let on_click = self.on_click;
        let tooltip = self.tooltip;

        h_flex()
            .id(self.id)
            .h(h)
            .px(px_pad)
            .gap(px(5.))
            .items_center()
            .justify_center()
            .rounded(px(6.))
            .bg(bg)
            .when(
                self.kind == BtnKind::Outline || self.kind == BtnKind::Primary,
                |el| el.border_1().border_color(border_color),
            )
            .when(disabled, |el| el.opacity(0.45))
            .when(!disabled, |el| {
                el.cursor_pointer().hover(move |s| s.bg(hover_bg))
            })
            .when_some(tooltip, |el, tip| {
                el.tooltip(move |_, cx| cx.new(|_| SimpleTooltip::new(tip.clone())).into())
            })
            .when_some(self.icon_name, |el, ic| {
                el.child(icon(ic, self.icon_size, fg))
            })
            .when_some(self.label, |el, lbl| {
                el.child(
                    div()
                        .text_xs()
                        .font_weight(if self.kind == BtnKind::Primary {
                            FontWeight::MEDIUM
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(fg)
                        .child(lbl),
                )
            })
            .when(!disabled, |el| {
                el.when_some(on_click, |el, handler| {
                    el.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |ev, window, cx| handler(ev, window, cx))
                })
            })
    }
}

/// Custom integrated minimalist TitleBar with native OS drag and Windows/Linux window controls.
pub fn title_bar_window_options() -> WindowOptions {
    WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some("PixSee".into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(10.0), px(10.0))),
        }),
        ..Default::default()
    }
}

pub fn render_title_bar_shell(
    p: Palette,
    window: &Window,
    content: impl IntoElement,
) -> AnyElement {
    let left_pad = if cfg!(target_os = "macos") {
        px(76.)
    } else {
        px(12.)
    };

    // Drag must live only on the content strip. Putting it on the whole bar
    // makes GPUI's hit-test prefer Drag over Min/Max/Close (first match wins).
    let bar = h_flex()
        .id("pixsee-titlebar")
        .h(px(34.))
        .w_full()
        .flex_shrink_0()
        .pl(left_pad)
        .items_center()
        .justify_between()
        .bg(p.titlebar_bg)
        .border_b_1()
        .border_color(p.hairline)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .window_control_area(WindowControlArea::Drag)
                .child(content),
        );

    #[cfg(target_os = "macos")]
    {
        let _ = window;
        bar.into_any_element()
    }

    #[cfg(not(target_os = "macos"))]
    {
        use crate::i18n::{t, Msg};

        // In fullscreen GPUI's Windows hit-test returns None for the whole window, so
        // WindowControlArea never fires. Fall back to plain click handlers there.
        let is_fullscreen = window.is_fullscreen();
        let is_maximized = window.is_maximized();
        let max_tip = if is_fullscreen || is_maximized {
            t(Msg::RestoreWindow)
        } else {
            t(Msg::MaximizeWindow)
        };
        let min_tip = t(Msg::MinimizeWindow);
        let close_tip = t(Msg::CloseWindow);

        bar.child(
            h_flex()
                .h_full()
                .flex_shrink_0()
                .items_center()
                .child(
                    div()
                        .id("win-min")
                        .w(px(40.))
                        .h_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .window_control_area(WindowControlArea::Min)
                        .when(is_fullscreen, |el| {
                            el.cursor_pointer()
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(|_, window, _| window.minimize_window())
                        })
                        .hover(|s| s.bg(p.hover_bg))
                        .tooltip(move |_, cx| {
                            cx.new(|_| SimpleTooltip::new(min_tip.clone())).into()
                        })
                        .child(icon(IconName::Minus, px(12.), p.text_secondary)),
                )
                .child(
                    div()
                        .id("win-max")
                        .w(px(40.))
                        .h_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .window_control_area(WindowControlArea::Max)
                        .when(is_fullscreen, |el| {
                            el.cursor_pointer()
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(|_, window, _| window.toggle_fullscreen())
                        })
                        .hover(|s| s.bg(p.hover_bg))
                        .tooltip(move |_, cx| {
                            cx.new(|_| SimpleTooltip::new(max_tip.clone())).into()
                        })
                        .child(icon(
                            if is_fullscreen || is_maximized {
                                IconName::Minimize2
                            } else {
                                IconName::Maximize2
                            },
                            px(12.),
                            p.text_secondary,
                        )),
                )
                .child(
                    div()
                        .id("win-close")
                        .w(px(40.))
                        .h_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .window_control_area(WindowControlArea::Close)
                        .when(is_fullscreen, |el| {
                            el.cursor_pointer()
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(|_, window, _| window.remove_window())
                        })
                        .hover(|s| s.bg(p.danger))
                        .tooltip(move |_, cx| {
                            cx.new(|_| SimpleTooltip::new(close_tip.clone())).into()
                        })
                        .child(icon(IconName::X, px(13.), p.text_secondary)),
                ),
        )
        .into_any_element()
    }
}

// ─── Minimal Pure-GPUI Single-Line Text Input ────────────────────────────────

#[derive(Debug, Clone)]
pub enum SimpleInputEvent {
    Change,
    Submit,
    Escape,
}

pub struct SimpleInput {
    value: String,
    placeholder: SharedString,
    focus_handle: FocusHandle,
}

impl EventEmitter<SimpleInputEvent> for SimpleInput {}

impl SimpleInput {
    pub fn new(placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self {
            value: String::new(),
            placeholder: placeholder.into(),
            focus_handle: cx.focus_handle(),
        }
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn set_value(&mut self, val: String, cx: &mut Context<Self>) {
        self.value = val;
        cx.notify();
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.focus_handle.focus(window, cx);
    }

    pub fn is_focused(&self, window: &Window) -> bool {
        self.focus_handle.is_focused(window)
    }

    pub fn render_styled(&self, p: Palette, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let focused = self.focus_handle.is_focused(window);
        let empty = self.value.is_empty();
        let display: SharedString = if empty {
            self.placeholder.clone()
        } else if focused {
            SharedString::from(format!("{}│", self.value))
        } else {
            SharedString::from(self.value.clone())
        };

        h_flex()
            .id("simple-input-box")
            .track_focus(&self.focus_handle)
            .w_full()
            .h(px(28.))
            .px(px(8.))
            .items_center()
            .justify_between()
            .gap(px(4.))
            .rounded(px(6.))
            .bg(p.surface_subtle)
            .border_1()
            .border_color(if focused { p.accent } else { p.border })
            .cursor_text()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    this.focus_handle.focus(window, cx);
                    cx.notify();
                }),
            )
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _window, cx| {
                cx.stop_propagation();
                let key = ev.keystroke.key.as_str();
                let mods = ev.keystroke.modifiers;
                match key {
                    "enter" => {
                        cx.emit(SimpleInputEvent::Submit);
                    }
                    "escape" => {
                        cx.emit(SimpleInputEvent::Escape);
                    }
                    "backspace" => {
                        if this.value.pop().is_some() {
                            cx.emit(SimpleInputEvent::Change);
                            cx.notify();
                        }
                    }
                    "v" if mods.control || mods.platform => {
                        if let Some(item) = cx.read_from_clipboard() {
                            if let Some(text) = item.text() {
                                let clean: String =
                                    text.chars().filter(|c| !matches!(c, '\r' | '\n')).collect();
                                if !clean.is_empty() {
                                    this.value.push_str(&clean);
                                    cx.emit(SimpleInputEvent::Change);
                                    cx.notify();
                                }
                            }
                        }
                    }
                    "u" if mods.control || mods.platform => {
                        if !this.value.is_empty() {
                            this.value.clear();
                            cx.emit(SimpleInputEvent::Change);
                            cx.notify();
                        }
                    }
                    _ => {
                        if !mods.control && !mods.alt && !mods.platform {
                            if let Some(ch) = &ev.keystroke.key_char {
                                if !ch.chars().any(|c| c.is_control()) {
                                    this.value.push_str(ch);
                                    cx.emit(SimpleInputEvent::Change);
                                    cx.notify();
                                }
                            }
                        }
                    }
                }
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .text_xs()
                    .text_color(if empty { p.text_muted } else { p.text })
                    .child(display),
            )
            .when(!empty, |el| {
                el.child(
                    div()
                        .id("simple-input-clear")
                        .p(px(2.))
                        .rounded(px(4.))
                        .cursor_pointer()
                        .hover(|s| s.bg(p.hover_bg))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.value.clear();
                            cx.emit(SimpleInputEvent::Change);
                            cx.notify();
                        }))
                        .child(icon(IconName::X, px(11.), p.text_muted)),
                )
            })
            .into_any_element()
    }
}

impl Render for SimpleInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::for_window(window);
        self.render_styled(p, window, cx)
    }
}
