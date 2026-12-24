//! Main `PixSeeApp` GPUI view: smooth GPU canvas, cursor-anchored zoom, drag pan,
//! async LRU preloading, SVG dynamic re-rasterization, two-stage RAW, animation driver,
//! directory watching, drag-and-drop, and multi-window bootstrap.

use crate::assets::PixSeeAssets;
use crate::i18n::{init_from_setting, t, Msg};
use crate::platform;
use crate::render_image::rgba_to_render_image;
use crate::rotate_anim::{RotateAnim, RotateAnimSample};
use crate::runtime::tokio_rt;
use crate::shortcuts::*;
use crate::theme::{set_theme_preference, Palette};
use crate::ui::{
    h_flex, icon, title_bar_window_options, v_flex, SimpleInput, SimpleInputEvent, UiButton,
};
use crate::watcher::DirectoryWatcher;
use gpui::prelude::FluentBuilder as _;
use gpui::*;
use gpui_kit_assets::IconName as Lucide;
use pixsee_core::{
    format_zoom_percent, pinch_zoom_factor, FitMode, Gallery, ImageRect, SmoothViewportMotion,
    SortOrder, TransformState, ViewportState,
};
use pixsee_decode::{DecodeCache, DecodedImage, RawDecodeStage};
use pixsee_store::{
    load_settings, save_settings, AppSettings, CanvasBackdrop, ThemePreference, WheelBehavior,
};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModalKind {
    Settings,
    Rename,
    Shortcuts,
}

pub struct PixSeeApp {
    pub(crate) settings: AppSettings,
    pub(crate) gallery: Gallery,
    pub(crate) cache: Arc<DecodeCache>,
    pub(crate) watcher: DirectoryWatcher,
    pub(crate) active_image: Option<Arc<DecodedImage>>,
    pub(crate) gpu_frames: Vec<Arc<RenderImage>>,
    pub(crate) thumb_textures: HashMap<PathBuf, Arc<RenderImage>>,
    pub(crate) loading: bool,
    pub(crate) error_message: Option<String>,
    pub(crate) load_epoch: u64,
    pub(crate) svg_reraster_epoch: u64,

    // Viewport & Picasa-style smooth VSync motion
    pub(crate) viewport: ViewportState,
    pub(crate) motion: SmoothViewportMotion,
    pub(crate) motion_last_tick: Option<Instant>,
    pub(crate) frame_scheduled: bool,
    pub(crate) zoom_badge_until: Option<Instant>,
    pub(crate) transform: TransformState,
    pub(crate) rotate_anim: Option<RotateAnim>,
    pub(crate) canvas_bounds: Bounds<Pixels>,
    pub(crate) dragging: bool,
    pub(crate) drag_last_pos: Option<Point<Pixels>>,
    pub(crate) drag_last_time: Option<Instant>,
    pub(crate) drag_vel: (f32, f32),
    pub(crate) last_click_at: Option<(Instant, Point<Pixels>)>,
    pub(crate) hud_last_poke: Option<Instant>,

    // Panels & HUD
    pub(crate) show_exif: bool,
    pub(crate) show_filmstrip: bool,
    pub(crate) exif_raw_expanded: bool,
    pub(crate) hud_visible: bool,
    pub(crate) hud_epoch: u64,
    pub(crate) pinned: bool,
    pub(crate) slideshow_active: bool,
    pub(crate) slideshow_epoch: u64,
    pub(crate) toast: Option<SharedString>,
    pub(crate) toast_epoch: u64,
    pub(crate) modal: Option<ModalKind>,
    pub(crate) setting_default_opener: bool,
    pub(crate) last_window_title: String,

    // Animation playback
    pub(crate) anim_frame: usize,
    pub(crate) anim_playing: bool,
    pub(crate) anim_epoch: u64,

    // GPUI focus & inputs
    pub(crate) focus_handle: FocusHandle,
    pub(crate) exif_search_input: Entity<SimpleInput>,
    pub(crate) rename_input: Entity<SimpleInput>,
    pub(crate) _subscriptions: Vec<Subscription>,
}

impl PixSeeApp {
    pub fn new(
        initial_paths: Vec<PathBuf>,
        cache: Arc<DecodeCache>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let settings = load_settings().unwrap_or_default();
        init_from_setting(&settings.language);
        set_theme_preference(settings.theme);

        let exif_search_input = cx.new(|cx| SimpleInput::new(t(Msg::ExifSearchPlaceholder), cx));
        let rename_input = cx.new(|cx| SimpleInput::new(t(Msg::RenameHint), cx));
        let sub_search = cx.subscribe_in(
            &exif_search_input,
            window,
            |this, _, ev: &SimpleInputEvent, window, cx| match ev {
                SimpleInputEvent::Change => cx.notify(),
                SimpleInputEvent::Escape => {
                    this.focus_handle.focus(window, cx);
                    cx.notify();
                }
                SimpleInputEvent::Submit => {}
            },
        );
        let sub_rename = cx.subscribe_in(
            &rename_input,
            window,
            |this, _, ev: &SimpleInputEvent, window, cx| match ev {
                SimpleInputEvent::Submit if this.modal == Some(ModalKind::Rename) => {
                    this.commit_rename(window, cx);
                }
                SimpleInputEvent::Escape if this.modal == Some(ModalKind::Rename) => {
                    this.close_modal(cx);
                    this.focus_handle.focus(window, cx);
                }
                _ => {}
            },
        );
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);

        let show_exif = settings.show_exif_panel;
        // Multi-file open always shows the Preview-style sidebar for this session.
        // Session-only: a single file opened from Explorer must not drag the whole folder
        // into the sidebar. Only multi-select / folder opens (handled in open_*) show it.
        let show_filmstrip = initial_paths.len() > 1;
        let gallery = Gallery::new(settings.sort_order());

        let mut app = Self {
            settings,
            gallery,
            cache,
            watcher: DirectoryWatcher::default(),
            active_image: None,
            gpu_frames: Vec::new(),
            thumb_textures: HashMap::new(),
            loading: false,
            error_message: None,
            load_epoch: 0,
            svg_reraster_epoch: 0,
            viewport: ViewportState::default(),
            motion: SmoothViewportMotion::default(),
            motion_last_tick: None,
            frame_scheduled: false,
            zoom_badge_until: None,
            transform: TransformState::default(),
            rotate_anim: None,
            canvas_bounds: Bounds::default(),
            dragging: false,
            drag_last_pos: None,
            drag_last_time: None,
            drag_vel: (0.0, 0.0),
            last_click_at: None,
            hud_last_poke: None,
            show_exif,
            show_filmstrip,
            exif_raw_expanded: false,
            hud_visible: true,
            hud_epoch: 0,
            pinned: false,
            slideshow_active: false,
            slideshow_epoch: 0,
            toast: None,
            toast_epoch: 0,
            modal: None,
            setting_default_opener: false,
            last_window_title: "PixSee".to_string(),
            anim_frame: 0,
            anim_playing: true,
            anim_epoch: 0,
            focus_handle,
            exif_search_input,
            rename_input,
            _subscriptions: vec![sub_search, sub_rename],
        };

        app.start_directory_poll_loop(cx);

        let bounds_sub = cx.observe_window_bounds(window, |this, window, _cx| {
            this.persist_window_chrome(window);
        });
        app._subscriptions.push(bounds_sub);

        window.on_window_should_close(cx, |window, _cx| {
            let fullscreen = window.is_fullscreen();
            let maximized = !fullscreen && window.is_maximized();
            if let Ok(mut settings) = load_settings() {
                if settings.window_fullscreen != fullscreen
                    || settings.window_maximized != maximized
                {
                    settings.window_fullscreen = fullscreen;
                    settings.window_maximized = maximized;
                    let _ = save_settings(&settings);
                }
            }
            true
        });

        match initial_paths.as_slice() {
            [] => {}
            [path] => app.open_path(path.clone(), window, cx),
            _ => app.open_paths(initial_paths, window, cx),
        }

        app
    }

    /// Remember fullscreen / maximized so the next launch matches the last session.
    pub(crate) fn persist_window_chrome(&mut self, window: &Window) {
        let bounds = window.bounds();
        // Ignore transient tiny/minimized window geometry so minimizing a maximized window
        // does not clear `window_maximized`.
        if bounds.size.width < px(200.) || bounds.size.height < px(200.) {
            return;
        }
        let fullscreen = window.is_fullscreen();
        let maximized = !fullscreen && window.is_maximized();
        if self.settings.window_fullscreen == fullscreen
            && self.settings.window_maximized == maximized
        {
            return;
        }
        self.settings.window_fullscreen = fullscreen;
        self.settings.window_maximized = maximized;
        let _ = save_settings(&self.settings);
    }

    fn start_directory_poll_loop(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(800))
                .await;
            let keep_going = this.update(cx, |app, cx| {
                if app.watcher.take_dirty() && app.gallery.refresh() {
                    if let Some(cur) = app.gallery.current() {
                        let cur_path = cur.path.clone();
                        let active_matches = app
                            .active_image
                            .as_ref()
                            .and_then(|img| img.path.as_ref())
                            .is_some_and(|p| p == &cur_path);
                        if !active_matches {
                            app.load_current_image(app.settings.raw_prefer_full, cx);
                        } else if app.show_filmstrip {
                            app.request_visible_thumbs(cx);
                        }
                    } else {
                        app.active_image = None;
                        app.gpu_frames.clear();
                    }
                    cx.notify();
                }
            });
            if keep_going.is_err() {
                break;
            }
        })
        .detach();
    }

    pub fn open_path(&mut self, path: PathBuf, _window: &mut Window, cx: &mut Context<Self>) {
        let is_folder = path.is_dir();
        let prev_dir = self.gallery.directory.clone();
        if self.gallery.open_path(&path).is_some() {
            if prev_dir != self.gallery.directory {
                self.thumb_textures.clear();
            }
            // Opening a folder: show the Preview-style sidebar (session only, not persisted).
            if is_folder && self.gallery.len() > 1 {
                self.show_filmstrip = true;
            }
            self.watcher.watch(self.gallery.directory.as_deref());
            self.load_current_image(self.settings.raw_prefer_full, cx);
        } else {
            self.error_message = Some(format!("{}: {}", t(Msg::DecodeFailed), path.display()));
            cx.notify();
        }
    }

    pub fn open_paths(
        &mut self,
        paths: Vec<PathBuf>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if paths.len() <= 1 {
            if let Some(path) = paths.into_iter().next() {
                self.open_path(path, _window, cx);
            }
            return;
        }
        if self.gallery.open_paths(&paths).is_some() {
            self.thumb_textures.clear();
            self.show_filmstrip = true;
            self.watcher.watch(None);
            self.load_current_image(self.settings.raw_prefer_full, cx);
        } else {
            self.error_message = Some(t(Msg::DecodeFailed).to_string());
            cx.notify();
        }
    }

    pub(crate) fn open_file_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(t(Msg::OpenImage)),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = receiver.await else {
                return;
            };
            if paths.is_empty() {
                return;
            }
            let _ = this.update_in(cx, |app, window, cx| {
                if paths.len() == 1 {
                    app.open_path(paths[0].clone(), window, cx);
                } else {
                    app.open_paths(paths, window, cx);
                }
            });
        })
        .detach();
    }

    pub(crate) fn open_folder_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(t(Msg::OpenFolder)),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(mut paths))) = receiver.await else {
                return;
            };
            let Some(dir) = paths.pop() else {
                return;
            };
            let _ = this.update_in(cx, |app, window, cx| {
                app.open_path(dir, window, cx);
            });
        })
        .detach();
    }

    fn load_current_image(&mut self, full_raw: bool, cx: &mut Context<Self>) {
        let Some(entry) = self.gallery.current().cloned() else {
            self.active_image = None;
            self.gpu_frames.clear();
            self.rotate_anim = None;
            self.loading = false;
            cx.notify();
            return;
        };

        self.load_epoch += 1;
        let epoch = self.load_epoch;
        self.transform = TransformState::default();
        self.rotate_anim = None;
        self.error_message = None;
        self.anim_frame = 0;
        self.anim_playing = true;

        // Instant hit from LRU preload cache -> zero flicker, zero spinner!
        if let Some(cached) = self.cache.get_cached(&entry.path, full_raw) {
            self.apply_decoded_image(cached, cx);
            self.kick_preload(cx);
            return;
        }

        self.loading = true;
        cx.notify();

        let cache = Arc::clone(&self.cache);
        let path = entry.path.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        tokio_rt().spawn_blocking(move || {
            let res = cache.load_or_decode(&path, full_raw);
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            let res = rx.await;
            let _ = this.update(cx, |app, cx| {
                if app.load_epoch != epoch {
                    return;
                }
                app.loading = false;
                match res {
                    Ok(Ok(decoded)) => {
                        app.apply_decoded_image(decoded, cx);
                        app.kick_preload(cx);
                    }
                    Ok(Err(err)) => {
                        app.active_image = None;
                        app.gpu_frames.clear();
                        app.error_message = Some(format!("{err}"));
                        cx.notify();
                    }
                    Err(_) => {}
                }
            });
        })
        .detach();
    }

    fn apply_decoded_image(&mut self, decoded: Arc<DecodedImage>, cx: &mut Context<Self>) {
        let mut frames = Vec::with_capacity(decoded.frames.len());
        for f in &decoded.frames {
            if let Some(tex) = rgba_to_render_image(&f.rgba, f.width, f.height) {
                frames.push(tex);
            }
        }
        let img_w = decoded.width.max(1) as f32;
        let img_h = decoded.height.max(1) as f32;
        self.active_image = Some(decoded);
        self.gpu_frames = frames;
        self.anim_frame = 0;
        self.rotate_anim = None;

        let (vp_w, vp_h) = self.effective_viewport_size();
        self.motion.stop();
        self.motion_last_tick = None;
        self.zoom_badge_until = None;
        self.viewport.reset_smart_fit(vp_w, vp_h, img_w, img_h);

        if self.active_image.as_ref().is_some_and(|i| i.is_animated()) {
            self.start_animation_loop(cx);
        } else {
            self.anim_epoch += 1;
        }

        if self.show_filmstrip {
            self.request_visible_thumbs(cx);
        }
        cx.notify();
    }

    fn kick_preload(&self, cx: &mut Context<Self>) {
        let neighbors = self.gallery.preload_neighbors(2);
        if !neighbors.is_empty() {
            self.cache
                .preload_neighbors(tokio_rt(), neighbors, self.settings.raw_prefer_full);
        }
        if self.show_filmstrip {
            self.request_visible_thumbs(cx);
        }
    }

    fn request_visible_thumbs(&self, cx: &mut Context<Self>) {
        let total = self.gallery.len();
        if total == 0 {
            return;
        }
        let active = self.gallery.current_index.unwrap_or(0);
        let start = active.saturating_sub(40);
        let end = (active + 41).min(total);
        let missing: Vec<PathBuf> = (start..end)
            .filter_map(|i| {
                let p = &self.gallery.entries[i].path;
                if !self.thumb_textures.contains_key(p) {
                    Some(p.clone())
                } else {
                    None
                }
            })
            .collect();

        if missing.is_empty() {
            return;
        }

        let cache = Arc::clone(&self.cache);
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        tokio_rt().spawn(async move {
            for path in missing {
                let c = Arc::clone(&cache);
                let p_clone = path.clone();
                let maybe = tokio::task::spawn_blocking(move || c.load_or_decode_thumb(&p_clone))
                    .await
                    .ok()
                    .flatten();
                if let Some(thumb) = maybe {
                    if tx.send((path, thumb)).is_err() {
                        break;
                    }
                }
            }
        });

        cx.spawn(async move |this, cx| {
            while let Some((path, thumb)) = rx.recv().await {
                let updated = this.update(cx, |app, cx| {
                    if let Some(tex) = rgba_to_render_image(&thumb.rgba, thumb.width, thumb.height)
                    {
                        app.thumb_textures.insert(path, tex);
                        cx.notify();
                    }
                });
                if updated.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn rebuild_transformed_frames(&mut self, cx: &mut Context<Self>) {
        self.rebuild_transformed_frames_inner(true, cx);
    }

    fn rebuild_transformed_frames_keep_zoom(&mut self, cx: &mut Context<Self>) {
        self.rebuild_transformed_frames_inner(false, cx);
    }

    fn rebuild_transformed_frames_inner(&mut self, reset_fit: bool, cx: &mut Context<Self>) {
        let Some(img) = self.active_image.clone() else {
            return;
        };
        let transform = self.transform;
        let mut next_frames = Vec::with_capacity(img.frames.len());
        for idx in 0..img.frames.len() {
            if let Some(f) = img.transform_frame(idx, transform) {
                if let Some(tex) = rgba_to_render_image(&f.rgba, f.width, f.height) {
                    next_frames.push(tex);
                }
            }
        }
        self.gpu_frames = next_frames;
        let (ew, eh) = self.effective_image_size();
        let (vp_w, vp_h) = self.effective_viewport_size();
        self.motion.stop();
        self.motion_last_tick = None;
        if reset_fit {
            self.viewport.reset_smart_fit(vp_w, vp_h, ew, eh);
        } else {
            self.viewport.fit_mode = FitMode::Custom;
            self.viewport.clamp_pan(vp_w, vp_h, ew, eh);
        }
        cx.notify();
    }

    fn maybe_rerasterize_svg(&mut self, cx: &mut Context<Self>) {
        let Some(img) = self.active_image.clone() else {
            return;
        };
        if img.svg_tree.is_none() {
            return;
        }
        // Re-rasterize SVG when zoomed > 1.4x sharper than current rasterized scale.
        let desired = (self.viewport.zoom * 1.5).clamp(1.0, 12.0);
        if desired <= img.svg_raster_scale * 1.35 || img.svg_raster_scale >= 10.0 {
            return;
        }
        self.svg_reraster_epoch += 1;
        let epoch = self.svg_reraster_epoch;
        let transform = self.transform;

        let (tx, rx) = tokio::sync::oneshot::channel();
        tokio_rt().spawn_blocking(move || {
            let rerastered = img.with_svg_scale(desired);
            let _ = tx.send(rerastered);
        });

        cx.spawn(async move |this, cx| {
            if let Ok(Some(updated)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    if app.svg_reraster_epoch != epoch {
                        return;
                    }
                    let updated = Arc::new(updated);
                    if let Some(f) = updated.transform_frame(0, transform) {
                        if let Some(tex) = rgba_to_render_image(&f.rgba, f.width, f.height) {
                            app.gpu_frames = vec![tex];
                            app.active_image = Some(updated);
                            cx.notify();
                        }
                    }
                });
            }
        })
        .detach();
    }

    fn start_animation_loop(&mut self, cx: &mut Context<Self>) {
        self.anim_epoch += 1;
        let epoch = self.anim_epoch;
        cx.spawn(async move |this, cx| loop {
            let delay_ms = this
                .read_with(cx, |app, _| {
                    if app.anim_epoch != epoch || !app.anim_playing {
                        return None;
                    }
                    let img = app.active_image.as_ref()?;
                    if img.frames.len() <= 1 {
                        return None;
                    }
                    Some(
                        img.frames[app.anim_frame % img.frames.len()]
                            .delay_ms
                            .max(16),
                    )
                })
                .ok()
                .flatten();

            let Some(ms) = delay_ms else {
                break;
            };
            cx.background_executor()
                .timer(Duration::from_millis(ms as u64))
                .await;

            let ok = this.update(cx, |app, cx| {
                if app.anim_epoch != epoch || !app.anim_playing {
                    return false;
                }
                if let Some(img) = &app.active_image {
                    if img.frames.len() > 1 {
                        app.anim_frame = (app.anim_frame + 1) % img.frames.len();
                        cx.notify();
                        return true;
                    }
                }
                false
            });
            if !matches!(ok, Ok(true)) {
                break;
            }
        })
        .detach();
    }

    // ─── Navigation ──────────────────────────────────────────────────

    pub(crate) fn next_image(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.gallery.next().is_some() {
            self.load_current_image(self.settings.raw_prefer_full, cx);
        }
    }

    pub(crate) fn prev_image(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.gallery.prev().is_some() {
            self.load_current_image(self.settings.raw_prefer_full, cx);
        }
    }

    pub(crate) fn first_image(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.gallery.first().is_some() {
            self.load_current_image(self.settings.raw_prefer_full, cx);
        }
    }

    pub(crate) fn last_image(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.gallery.last().is_some() {
            self.load_current_image(self.settings.raw_prefer_full, cx);
        }
    }

    pub(crate) fn jump_to_index(
        &mut self,
        idx: usize,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.gallery.current_index == Some(idx) {
            return;
        }
        if self.gallery.select(idx).is_some() {
            self.load_current_image(self.settings.raw_prefer_full, cx);
        }
    }

    // ─── Zoom / Pan / Transform ──────────────────────────────────────

    fn effective_image_size(&self) -> (f32, f32) {
        if let Some(img) = &self.active_image {
            let (w, h) = self.transform.effective_dimensions(img.width, img.height);
            (w.max(1) as f32, h.max(1) as f32)
        } else {
            (1.0, 1.0)
        }
    }

    fn effective_viewport_size(&self) -> (f32, f32) {
        let w = f32::from(self.canvas_bounds.size.width);
        let h = f32::from(self.canvas_bounds.size.height);
        if w > 10.0 && h > 10.0 {
            (w, h)
        } else {
            (1100.0, 720.0)
        }
    }

    fn schedule_next_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.frame_scheduled {
            return;
        }
        self.frame_scheduled = true;
        let entity = cx.entity_id();
        window.on_next_frame(move |_, cx| cx.notify(entity));
    }

    fn kick_smooth_motion(
        &mut self,
        show_zoom_badge: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.motion_last_tick.is_none() {
            self.motion_last_tick = Some(Instant::now());
        }
        if show_zoom_badge {
            self.zoom_badge_until = Some(Instant::now() + Duration::from_millis(750));
        }
        self.schedule_next_frame(window, cx);
        cx.notify();
    }

    /// Trackpad pinch-to-zoom, anchored at the gesture center.
    ///
    /// Uses capture-phase delivery and an explicit canvas hit test: GPUI's
    /// bubble `on_pinch` requires hover, which is suppressed after keyboard
    /// paging until the pointer moves.
    fn handle_pinch_zoom(&mut self, ev: &PinchEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.modal.is_some() || self.active_image.is_none() {
            return;
        }
        if !self.canvas_bounds.contains(&ev.position) {
            return;
        }
        let Some(factor) = pinch_zoom_factor(ev.delta) else {
            return;
        };
        let local_x = f32::from(ev.position.x - self.canvas_bounds.origin.x);
        let local_y = f32::from(ev.position.y - self.canvas_bounds.origin.y);
        let (vp_w, vp_h) = self.effective_viewport_size();
        self.motion
            .impulse_zoom_at(&self.viewport, local_x, local_y, vp_w, vp_h, factor);
        self.kick_smooth_motion(true, window, cx);
        cx.stop_propagation();
    }

    pub(crate) fn zoom_step(&mut self, factor: f32, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_image.is_none() {
            return;
        }
        let (vp_w, vp_h) = self.effective_viewport_size();
        self.motion
            .impulse_zoom_at(&self.viewport, vp_w * 0.5, vp_h * 0.5, vp_w, vp_h, factor);
        self.kick_smooth_motion(true, window, cx);
    }

    pub(crate) fn reset_fit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_image.is_none() {
            return;
        }
        let (vp_w, vp_h) = self.effective_viewport_size();
        let (img_w, img_h) = self.effective_image_size();
        let fit = ViewportState::compute_fit_zoom(vp_w, vp_h, img_w, img_h, false);
        self.motion
            .animate_to(&self.viewport, fit, 0.0, 0.0, FitMode::SmartFit);
        self.kick_smooth_motion(true, window, cx);
    }

    pub(crate) fn set_actual_size(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_image.is_none() {
            return;
        }
        self.motion
            .animate_to(&self.viewport, 1.0, 0.0, 0.0, FitMode::ActualSize);
        self.kick_smooth_motion(true, window, cx);
    }

    pub(crate) fn rotate_cw(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.begin_rotate_anim(true, window, cx);
    }

    pub(crate) fn rotate_ccw(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.begin_rotate_anim(false, window, cx);
    }

    fn begin_rotate_anim(&mut self, cw: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_image.is_none() {
            return;
        }
        // Finish any in-flight spin before starting another.
        if self.rotate_anim.is_some() {
            self.commit_rotate_anim(cx);
        }

        let Some(img) = self.active_image.clone() else {
            return;
        };
        let frame_idx = self.anim_frame.min(img.frames.len().saturating_sub(1));
        let Some(frame) = img.transform_frame(frame_idx, self.transform) else {
            if cw {
                self.transform.rotate_cw();
            } else {
                self.transform.rotate_ccw();
            }
            self.rebuild_transformed_frames(cx);
            return;
        };

        let (vp_w, vp_h) = self.effective_viewport_size();
        let (img_w, img_h) = self.effective_image_size();
        let start = self.viewport.image_rect(vp_w, vp_h, img_w, img_h);
        let start_rect = (start.left, start.top, start.width, start.height);

        let anim = if cw {
            RotateAnim::start_cw(&frame.rgba, frame.width, frame.height, start_rect)
        } else {
            RotateAnim::start_ccw(&frame.rgba, frame.width, frame.height, start_rect)
        };

        if let Some(anim) = anim {
            self.motion.stop();
            self.motion_last_tick = None;
            self.rotate_anim = Some(anim);
            self.schedule_next_frame(window, cx);
            cx.notify();
        } else {
            if cw {
                self.transform.rotate_cw();
            } else {
                self.transform.rotate_ccw();
            }
            self.rebuild_transformed_frames(cx);
        }
    }

    fn commit_rotate_anim(&mut self, cx: &mut Context<Self>) {
        let Some(anim) = self.rotate_anim.take() else {
            return;
        };
        if anim.is_cw() {
            self.transform.rotate_cw();
        } else {
            self.transform.rotate_ccw();
        }
        // Keep current zoom — only swap axes; no smart-fit zoom jump after the spin.
        self.rebuild_transformed_frames_keep_zoom(cx);
    }

    pub(crate) fn flip_h(&mut self, cx: &mut Context<Self>) {
        if self.rotate_anim.is_some() {
            self.commit_rotate_anim(cx);
        }
        self.transform.toggle_flip_h();
        self.rebuild_transformed_frames(cx);
    }

    pub(crate) fn flip_v(&mut self, cx: &mut Context<Self>) {
        if self.rotate_anim.is_some() {
            self.commit_rotate_anim(cx);
        }
        self.transform.toggle_flip_v();
        self.rebuild_transformed_frames(cx);
    }

    // ─── Animation Controls ──────────────────────────────────────────

    pub(crate) fn toggle_anim_play(&mut self, cx: &mut Context<Self>) {
        if !self.active_image.as_ref().is_some_and(|i| i.is_animated()) {
            return;
        }
        self.anim_playing = !self.anim_playing;
        if self.anim_playing {
            self.start_animation_loop(cx);
        } else {
            self.anim_epoch += 1;
        }
        cx.notify();
    }

    pub(crate) fn anim_step(&mut self, delta: isize, cx: &mut Context<Self>) {
        let Some(img) = &self.active_image else {
            return;
        };
        if !img.is_animated() {
            return;
        }
        self.anim_playing = false;
        self.anim_epoch += 1;
        let len = img.frames.len() as isize;
        self.anim_frame = ((self.anim_frame as isize + delta).rem_euclid(len)) as usize;
        cx.notify();
    }

    // ─── Pro Formats (RAW Full Toggle) ───────────────────────────────

    pub(crate) fn toggle_raw_full(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(img) = &self.active_image else {
            return;
        };
        if !img.format.is_raw() {
            return;
        }
        let want_full = img.raw_stage != RawDecodeStage::FullRaw;
        if want_full {
            self.show_toast(t(Msg::ToastLoadingFullRaw), cx);
        }
        self.load_current_image(want_full, cx);
    }

    // ─── OS / Clipboard / File Actions ───────────────────────────────

    pub(crate) fn copy_current_image(&mut self, cx: &mut Context<Self>) {
        if self.rotate_anim.is_some() {
            self.commit_rotate_anim(cx);
        }
        let Some(img) = self.active_image.clone() else {
            return;
        };
        let frame_idx = self.anim_frame % img.frames.len().max(1);
        let Some(frame) = img.transform_frame(frame_idx, self.transform) else {
            return;
        };
        match platform::copy_image_to_clipboard(&frame.rgba, frame.width, frame.height) {
            Ok(()) => self.show_toast(t(Msg::ToastCopiedImage), cx),
            Err(err) => self.show_toast(SharedString::from(format!("{err}")), cx),
        }
    }

    pub(crate) fn copy_current_path(&mut self, cx: &mut Context<Self>) {
        if let Some(ent) = self.gallery.current() {
            let p = ent.path.to_string_lossy().into_owned();
            cx.write_to_clipboard(ClipboardItem::new_string(p));
            self.show_toast(t(Msg::ToastCopiedPath), cx);
        }
    }

    pub(crate) fn copy_exif_summary(&mut self, cx: &mut Context<Self>) {
        if let Some(img) = &self.active_image {
            let summary = img.exif.format_copy_summary();
            if !summary.is_empty() {
                cx.write_to_clipboard(ClipboardItem::new_string(summary));
                self.show_toast(t(Msg::ToastCopiedExif), cx);
            }
        }
    }

    pub(crate) fn paste_clipboard_image(&mut self, cx: &mut Context<Self>) {
        match platform::paste_image_from_clipboard() {
            Ok((w, h, rgba)) => {
                let decoded = Arc::new(DecodedImage::from_clipboard_rgba(w, h, rgba));
                self.transform = TransformState::default();
                self.error_message = None;
                self.apply_decoded_image(decoded, cx);
                self.show_toast(t(Msg::ToastPastedClipboard), cx);
            }
            Err(_) => {
                self.show_toast(t(Msg::ToastClipboardNoImage), cx);
            }
        }
    }

    pub(crate) fn delete_current_to_trash(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(ent) = self.gallery.current().cloned() else {
            return;
        };
        let path = ent.path.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        tokio_rt().spawn_blocking(move || {
            let _ = tx.send(platform::move_to_trash(&path));
        });
        cx.spawn(async move |this, cx| {
            let Ok(res) = rx.await else {
                return;
            };
            let _ = this.update(cx, |app, cx| match res {
                Ok(()) => {
                    app.cache.invalidate(&ent.path);
                    app.thumb_textures.remove(&ent.path);
                    app.gallery.remove_current();
                    app.show_toast(t(Msg::ToastMovedToTrash), cx);
                    app.load_current_image(app.settings.raw_prefer_full, cx);
                }
                Err(err) => {
                    app.show_toast(SharedString::from(format!("{err}")), cx);
                }
            });
        })
        .detach();
    }

    pub(crate) fn open_rename_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ent) = self.gallery.current() else {
            return;
        };
        let name = ent.file_name.clone();
        self.rename_input.update(cx, |inp, cx| {
            inp.set_value(name, cx);
            inp.focus(window, cx);
        });
        self.modal = Some(ModalKind::Rename);
        cx.notify();
    }

    pub(crate) fn commit_rename(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(ent) = self.gallery.current().cloned() else {
            self.close_modal(cx);
            return;
        };
        let new_name = self.rename_input.read(cx).value().trim().to_string();
        if new_name.is_empty() || new_name == ent.file_name {
            self.close_modal(cx);
            return;
        }
        if new_name == "." || new_name == ".." || new_name.contains('/') || new_name.contains('\\')
        {
            self.show_toast(t(Msg::ToastRenameInvalid), cx);
            return;
        }
        let Some(parent) = ent.path.parent() else {
            self.close_modal(cx);
            return;
        };
        let new_path = parent.join(&new_name);
        let case_only_rename = new_name.eq_ignore_ascii_case(&ent.file_name);
        if !case_only_rename && new_path.exists() {
            self.show_toast(t(Msg::ToastRenameExists), cx);
            return;
        }
        match std::fs::rename(&ent.path, &new_path) {
            Ok(()) => {
                self.cache.invalidate(&ent.path);
                self.thumb_textures.remove(&ent.path);
                self.gallery.rename_current(new_path);
                self.close_modal(cx);
                self.show_toast(t(Msg::ToastRenamed), cx);
                cx.notify();
            }
            Err(err) => {
                self.show_toast(SharedString::from(format!("{err}")), cx);
            }
        }
    }

    pub(crate) fn reveal_current_in_folder(&self) {
        if let Some(ent) = self.gallery.current() {
            platform::reveal_in_folder(&ent.path);
        }
    }

    // ─── Window, HUD, Panels & Settings ──────────────────────────────

    pub(crate) fn toggle_exif_panel(&mut self, cx: &mut Context<Self>) {
        self.show_exif = !self.show_exif;
        self.settings.show_exif_panel = self.show_exif;
        let _ = save_settings(&self.settings);
        cx.notify();
    }

    pub(crate) fn toggle_filmstrip(&mut self, cx: &mut Context<Self>) {
        // Not persisted: the sidebar is a per-session view, never a startup default.
        self.show_filmstrip = !self.show_filmstrip;
        if self.show_filmstrip {
            self.request_visible_thumbs(cx);
        }
        cx.notify();
    }

    pub(crate) fn toggle_fullscreen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.toggle_fullscreen();
        self.persist_window_chrome(window);
        cx.notify();
    }

    pub(crate) fn toggle_pin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next = !self.pinned;
        let hwnd = platform::window_hwnd(window);
        cx.spawn(async move |this, cx| {
            let ok = platform::set_hwnd_always_on_top(hwnd, next);
            if ok {
                let _ = this.update(cx, |app, cx| {
                    app.pinned = next;
                    app.show_toast(
                        if next {
                            t(Msg::ToastPinned)
                        } else {
                            t(Msg::ToastUnpinned)
                        },
                        cx,
                    );
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(crate) fn toggle_slideshow(&mut self, cx: &mut Context<Self>) {
        if self.gallery.len() <= 1 {
            return;
        }
        self.slideshow_active = !self.slideshow_active;
        self.slideshow_epoch += 1;
        let epoch = self.slideshow_epoch;
        if self.slideshow_active {
            self.show_toast(t(Msg::ToastSlideshowOn), cx);
            let interval = self.settings.slideshow_interval_secs.max(1);
            cx.spawn(async move |this, cx| loop {
                cx.background_executor()
                    .timer(Duration::from_secs(interval))
                    .await;
                let keep = this.update(cx, |app, cx| {
                    if !app.slideshow_active || app.slideshow_epoch != epoch {
                        return false;
                    }
                    if app.gallery.next().is_some() {
                        app.load_current_image(app.settings.raw_prefer_full, cx);
                        true
                    } else {
                        app.slideshow_active = false;
                        false
                    }
                });
                if !matches!(keep, Ok(true)) {
                    break;
                }
            })
            .detach();
        } else {
            self.show_toast(t(Msg::ToastSlideshowOff), cx);
        }
        cx.notify();
    }

    pub(crate) fn cycle_backdrop(&mut self, cx: &mut Context<Self>) {
        let next = match self.settings.backdrop {
            CanvasBackdrop::Theme => CanvasBackdrop::Black,
            CanvasBackdrop::Black => CanvasBackdrop::DarkGray,
            CanvasBackdrop::DarkGray => CanvasBackdrop::LightGray,
            CanvasBackdrop::LightGray => CanvasBackdrop::Checkerboard,
            CanvasBackdrop::Checkerboard => CanvasBackdrop::Theme,
        };
        self.set_backdrop(next, cx);
    }

    pub(crate) fn open_settings_modal(&mut self, cx: &mut Context<Self>) {
        self.modal = Some(ModalKind::Settings);
        cx.notify();
    }

    pub(crate) fn close_modal(&mut self, cx: &mut Context<Self>) {
        self.modal = None;
        cx.notify();
    }

    pub(crate) fn set_theme_pref(
        &mut self,
        pref: ThemePreference,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.settings.theme = pref;
        set_theme_preference(pref);
        let _ = save_settings(&self.settings);
        cx.notify();
    }

    pub(crate) fn set_language_pref(&mut self, lang: &str, cx: &mut Context<Self>) {
        self.settings.language = lang.to_string();
        init_from_setting(lang);
        let _ = save_settings(&self.settings);
        cx.notify();
    }

    pub(crate) fn set_backdrop(&mut self, bg: CanvasBackdrop, cx: &mut Context<Self>) {
        self.settings.backdrop = bg;
        let _ = save_settings(&self.settings);
        cx.notify();
    }

    pub(crate) fn set_wheel_behavior(&mut self, wb: WheelBehavior, cx: &mut Context<Self>) {
        self.settings.wheel_behavior = wb;
        let _ = save_settings(&self.settings);
        cx.notify();
    }

    pub(crate) fn set_sort_order(&mut self, order: SortOrder, cx: &mut Context<Self>) {
        self.settings.sort_field = order.field;
        self.settings.sort_direction = order.direction;
        self.gallery.set_sort_order(order);
        let _ = save_settings(&self.settings);
        cx.notify();
    }

    pub(crate) fn set_slideshow_interval(&mut self, secs: u64, cx: &mut Context<Self>) {
        self.settings.slideshow_interval_secs = secs;
        let _ = save_settings(&self.settings);
        cx.notify();
    }

    pub(crate) fn toggle_auto_hide_hud(&mut self, cx: &mut Context<Self>) {
        self.settings.auto_hide_hud = !self.settings.auto_hide_hud;
        if !self.settings.auto_hide_hud {
            self.hud_visible = true;
        }
        let _ = save_settings(&self.settings);
        cx.notify();
    }

    pub(crate) fn toggle_prefer_full_raw(&mut self, cx: &mut Context<Self>) {
        self.settings.raw_prefer_full = !self.settings.raw_prefer_full;
        let _ = save_settings(&self.settings);
        cx.notify();
    }

    pub(crate) fn apply_default_image_opener(&mut self, cx: &mut Context<Self>) {
        if self.setting_default_opener {
            return;
        }
        self.setting_default_opener = true;
        cx.notify();

        let (tx, rx) = tokio::sync::oneshot::channel();
        tokio_rt().spawn_blocking(move || {
            let _ = tx.send(crate::default_opener::setup_as_default_image_opener());
        });

        cx.spawn(async move |this, cx| {
            let res = rx.await;
            let _ = this.update(cx, |app, cx| {
                app.setting_default_opener = false;
                match res {
                    Ok(Ok(crate::default_opener::DefaultOpenerOutcome::OpenedSystemUi)) => {
                        app.show_toast(t(Msg::ToastDefaultOpenerOpenedUi), cx);
                    }
                    Ok(Ok(crate::default_opener::DefaultOpenerOutcome::AppliedDefaults)) => {
                        app.show_toast(t(Msg::ToastDefaultOpenerApplied), cx);
                    }
                    Ok(Err(err)) => {
                        tracing::warn!("set default image opener failed: {err:#}");
                        app.show_toast(t(Msg::ToastDefaultOpenerFailed), cx);
                    }
                    Err(_) => {
                        app.show_toast(t(Msg::ToastDefaultOpenerFailed), cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn toggle_check_for_updates(&mut self, cx: &mut Context<Self>) {
        self.settings.check_for_updates = !self.settings.check_for_updates;
        let _ = save_settings(&self.settings);
        if let Some(updater) = pixsee_update::Updater::global() {
            updater.set_auto_check(self.settings.check_for_updates);
        }
        cx.notify();
    }

    pub(crate) fn check_updates_now(&mut self, cx: &mut Context<Self>) {
        if let Some(updater) = pixsee_update::Updater::global() {
            updater.request_check();
            cx.notify();
        }
    }

    pub(crate) fn install_ready_update(&mut self, cx: &mut Context<Self>) {
        if let Some(updater) = pixsee_update::Updater::global() {
            if let Err(err) = updater.install() {
                self.show_toast(SharedString::from(format!("{err}")), cx);
            }
            cx.notify();
        }
    }

    pub(crate) fn poke_hud(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        let was_hidden = !self.hud_visible;
        if !was_hidden
            && self
                .hud_last_poke
                .is_some_and(|t0| now.duration_since(t0) < Duration::from_millis(300))
        {
            return;
        }
        self.hud_last_poke = Some(now);
        self.hud_visible = true;
        self.hud_epoch += 1;
        let epoch = self.hud_epoch;
        if was_hidden {
            cx.notify();
        }
        if self.settings.auto_hide_hud {
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(1800))
                    .await;
                let _ = this.update(cx, |app, cx| {
                    if app.hud_epoch == epoch && app.settings.auto_hide_hud && !app.dragging {
                        app.hud_visible = false;
                        cx.notify();
                    }
                });
            })
            .detach();
        }
    }

    pub(crate) fn show_toast(&mut self, msg: SharedString, cx: &mut Context<Self>) {
        self.toast = Some(msg);
        self.toast_epoch += 1;
        let epoch = self.toast_epoch;
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(2000))
                .await;
            let _ = this.update(cx, |app, cx| {
                if app.toast_epoch == epoch {
                    app.toast = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    // ─── Canvas Rendering & Pointer Interaction ──────────────────────

    fn render_empty_state(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .gap(px(14.))
            .child(
                div()
                    .w(px(64.))
                    .h(px(64.))
                    .rounded(px(16.))
                    .bg(p.surface_subtle)
                    .border_1()
                    .border_color(p.border)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(Lucide::Image, px(28.), p.accent)),
            )
            .child(
                div()
                    .text_base()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text)
                    .child(t(Msg::DropHintTitle)),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(p.text_muted)
                    .child(t(Msg::DropHintSub)),
            )
            .child(
                h_flex()
                    .pt(px(6.))
                    .gap(px(8.))
                    .child(
                        UiButton::new("empty-open-file")
                            .primary()
                            .small()
                            .icon(Lucide::FolderOpen, px(14.))
                            .label(t(Msg::OpenImage))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_file_dialog(window, cx);
                            }))
                            .render_with(p),
                    )
                    .child(
                        UiButton::new("empty-open-folder")
                            .outline()
                            .small()
                            .icon(Lucide::Folder, px(14.))
                            .label(t(Msg::OpenFolder))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_folder_dialog(window, cx);
                            }))
                            .render_with(p),
                    )
                    .child(
                        UiButton::new("empty-paste")
                            .outline()
                            .small()
                            .icon(Lucide::Clipboard, px(14.))
                            .label(t(Msg::PasteClipboard))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.paste_clipboard_image(cx);
                            }))
                            .render_with(p),
                    ),
            )
            .into_any_element()
    }

    fn render_canvas(
        &mut self,
        rotate_sample: Option<RotateAnimSample>,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let backdrop = self.settings.backdrop;
        let bg_color = p.backdrop_color(backdrop);
        let (vp_w, vp_h) = self.effective_viewport_size();
        let (img_w, img_h) = self.effective_image_size();

        // Keep fit modes responsive to window resizing or side-panel toggling when idle.
        if self.active_image.is_some() && !self.motion.is_active() && self.rotate_anim.is_none() {
            self.viewport.sync_for_viewport(vp_w, vp_h, img_w, img_h);
        }

        let current_tex = if let Some(sample) = rotate_sample.as_ref() {
            Some(sample.texture.clone())
        } else {
            self.gpu_frames
                .get(self.anim_frame.min(self.gpu_frames.len().saturating_sub(1)))
                .cloned()
        };
        let rect = if let Some(sample) = rotate_sample.as_ref() {
            ImageRect {
                left: sample.left,
                top: sample.top,
                width: sample.width,
                height: sample.height,
            }
        } else {
            self.viewport.image_rect(vp_w, vp_h, img_w, img_h)
        };

        let show_zoom_badge = self.active_image.is_some()
            && (self.motion.is_zooming()
                || self
                    .zoom_badge_until
                    .is_some_and(|until| Instant::now() < until));
        let zoom_badge = if show_zoom_badge {
            let bottom_offset = if self.settings.auto_hide_hud && !self.hud_visible {
                px(22.)
            } else {
                px(62.)
            };
            Some(
                div()
                    .absolute()
                    .bottom(bottom_offset)
                    .left_0()
                    .right_0()
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .px(px(12.))
                            .py(px(4.))
                            .rounded(px(999.))
                            .bg(p.hud_bg)
                            .border_1()
                            .border_color(p.hud_border)
                            .shadow_sm()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(format_zoom_percent(self.viewport.zoom)),
                    )
                    .into_any_element(),
            )
        } else {
            None
        };

        let hud = self.render_bottom_hud(p, cx);
        let anim_bar = self.render_animation_bar(p, cx);
        let arrows = self.render_edge_arrows(p, cx);
        let toast = self.render_toast(p);
        let view_entity = cx.entity().downgrade();
        let is_dark = p.is_dark;
        let show_checker = backdrop == CanvasBackdrop::Checkerboard;

        div()
            .id("pixsee-canvas")
            .relative()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .size_full()
            .overflow_hidden()
            .bg(bg_color)
            // Single zero-layout-overhead GPU canvas: records bounds, paints visible checkerboard,
            // and blits the texture at exact sub-pixel coordinates with hardware scissor clipping.
            .child(
                canvas(
                    move |bounds, _window, cx| {
                        let _ = view_entity.update(cx, |app, _| {
                            app.canvas_bounds = bounds;
                        });
                        bounds
                    },
                    move |bounds, _, window, _| {
                        let Some(tex) = current_tex else {
                            return;
                        };
                        // Pass exact unrounded float bounds:
                        // 1) Rounding `left` and `width` separately shifts `right` and the
                        //    image center back and forth on every zoom step (GPUI's `snap_bounds`
                        //    already snaps `left/right/top/bottom` symmetrically in device pixels).
                        // 2) Calling `paint_image(img_bounds, img_bounds, ...)` inside
                        //    `with_content_mask(bounds)` bypasses GPUI's CPU integer-texel
                        //    sub-tile cropping (`round() as i32`) and clips in exact GPU float UV
                        //    space via `clip_to_mask`, eliminating zoomed-in texel shake.
                        let img_bounds = Bounds::new(
                            point(
                                bounds.origin.x + px(rect.left),
                                bounds.origin.y + px(rect.top),
                            ),
                            size(px(rect.width.max(1.0)), px(rect.height.max(1.0))),
                        );
                        let vis = bounds.intersect(&img_bounds);
                        if vis.size.width <= Pixels::ZERO || vis.size.height <= Pixels::ZERO {
                            return;
                        }

                        if show_checker {
                            let cell = 12.0_f32;
                            let c1: Hsla = if is_dark {
                                rgb(0x26262a).into()
                            } else {
                                rgb(0xe2e2e6).into()
                            };
                            let c2: Hsla = if is_dark {
                                rgb(0x1b1b1f).into()
                            } else {
                                rgb(0xf5f5f8).into()
                            };
                            window.paint_quad(fill(vis, c2));
                            let vx0 = f32::from(vis.origin.x);
                            let vy0 = f32::from(vis.origin.y);
                            let vx1 = vx0 + f32::from(vis.size.width);
                            let vy1 = vy0 + f32::from(vis.size.height);
                            let ix0 = f32::from(img_bounds.origin.x);
                            let iy0 = f32::from(img_bounds.origin.y);
                            let c_start = ((vx0 - ix0) / cell).floor() as i32;
                            let c_end = ((vx1 - ix0) / cell).ceil() as i32;
                            let r_start = ((vy0 - iy0) / cell).floor() as i32;
                            let r_end = ((vy1 - iy0) / cell).ceil() as i32;
                            for r in r_start..r_end {
                                for c in c_start..c_end {
                                    if (r + c).rem_euclid(2) == 0 {
                                        let qx0 = (ix0 + c as f32 * cell).max(vx0);
                                        let qy0 = (iy0 + r as f32 * cell).max(vy0);
                                        let qx1 = (ix0 + (c + 1) as f32 * cell).min(vx1);
                                        let qy1 = (iy0 + (r + 1) as f32 * cell).min(vy1);
                                        if qx1 > qx0 && qy1 > qy0 {
                                            window.paint_quad(fill(
                                                Bounds::new(
                                                    point(px(qx0), px(qy0)),
                                                    size(px(qx1 - qx0), px(qy1 - qy0)),
                                                ),
                                                c1,
                                            ));
                                        }
                                    }
                                }
                            }
                        }

                        window.with_content_mask(Some(ContentMask { bounds }), |window| {
                            let _ = window.paint_image(
                                img_bounds,
                                img_bounds,
                                Corners::default(),
                                tex,
                                0,
                                false,
                            );
                        });
                    },
                )
                .absolute()
                .inset_0(),
            )
            // Drag & drop external files / folders straight onto the viewer
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                let paths: Vec<PathBuf> = paths.paths().to_vec();
                match paths.as_slice() {
                    [] => {}
                    [one] => this.open_path(one.clone(), window, cx),
                    _ => this.open_paths(paths, window, cx),
                }
            }))
            // Picasa-style smooth cursor-anchored scroll zoom (or navigate when configured)
            .on_scroll(cx.listener(|this, ev: &ScrollEvent, window, cx| {
                if this.active_image.is_none() {
                    return;
                }
                let (steps, nav_delta) = match ev.delta {
                    ScrollDelta::Lines(pt) => ((pt.y / 3.0).clamp(-4.0, 4.0), pt.y),
                    ScrollDelta::Pixels(pt) => {
                        let py = f32::from(pt.y);
                        ((py / 96.0).clamp(-3.0, 3.0), py)
                    }
                };
                if steps.abs() < 0.001 {
                    return;
                }
                match this.settings.wheel_behavior {
                    WheelBehavior::Zoom => {
                        let local_x = f32::from(ev.position.x - this.canvas_bounds.origin.x);
                        let local_y = f32::from(ev.position.y - this.canvas_bounds.origin.y);
                        let (vp_w, vp_h) = this.effective_viewport_size();
                        // ~10% per wheel notch; HUD +/- buttons stay on the larger 1.28 step.
                        let factor = 1.10_f32.powf(steps);
                        this.motion.impulse_zoom_at(
                            &this.viewport,
                            local_x,
                            local_y,
                            vp_w,
                            vp_h,
                            factor,
                        );
                        this.kick_smooth_motion(true, window, cx);
                    }
                    WheelBehavior::Navigate => {
                        if nav_delta > 0.0 {
                            this.prev_image(window, cx);
                        } else {
                            this.next_image(window, cx);
                        }
                    }
                }
            }))
            // macOS / trackpad pinch-to-zoom (NSEvent Magnify → GPUI PinchEvent)
            .capture_pinch(cx.listener(|this, ev: &PinchEvent, window, cx| {
                this.handle_pinch_zoom(ev, window, cx);
            }))
            // Left press: start pan or smooth double-click Fit <-> 100%
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                    this.focus_handle.focus(window, cx);
                    if this.active_image.is_none() {
                        return;
                    }
                    let now = Instant::now();
                    let is_double = this.last_click_at.is_some_and(|(t0, p0)| {
                        now.duration_since(t0) < Duration::from_millis(320)
                            && (f32::from(ev.position.x - p0.x)).abs() < 8.0
                            && (f32::from(ev.position.y - p0.y)).abs() < 8.0
                    });
                    if is_double {
                        this.last_click_at = None;
                        this.dragging = false;
                        this.drag_last_pos = None;
                        this.drag_vel = (0.0, 0.0);
                        let local_x = f32::from(ev.position.x - this.canvas_bounds.origin.x);
                        let local_y = f32::from(ev.position.y - this.canvas_bounds.origin.y);
                        let (vp_w, vp_h) = this.effective_viewport_size();
                        let (img_w, img_h) = this.effective_image_size();
                        this.motion.animate_double_click(
                            &this.viewport,
                            local_x,
                            local_y,
                            vp_w,
                            vp_h,
                            img_w,
                            img_h,
                        );
                        this.kick_smooth_motion(true, window, cx);
                    } else {
                        this.last_click_at = Some((now, ev.position));
                        this.motion.stop();
                        this.motion_last_tick = None;
                        let (vp_w, vp_h) = this.effective_viewport_size();
                        let (img_w, img_h) = this.effective_image_size();
                        if this.viewport.can_pan(vp_w, vp_h, img_w, img_h) {
                            this.dragging = true;
                            this.drag_last_pos = Some(ev.position);
                            this.drag_last_time = Some(now);
                            this.drag_vel = (0.0, 0.0);
                        }
                    }
                }),
            )
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _window, cx| {
                this.poke_hud(cx);
                if this.dragging {
                    if let Some(prev) = this.drag_last_pos {
                        let now = Instant::now();
                        let dx = f32::from(ev.position.x - prev.x);
                        let dy = f32::from(ev.position.y - prev.y);
                        let (vp_w, vp_h) = this.effective_viewport_size();
                        let (img_w, img_h) = this.effective_image_size();
                        this.viewport.pan_by(dx, dy, vp_w, vp_h, img_w, img_h);

                        if let Some(prev_t) = this.drag_last_time {
                            let dt = now.duration_since(prev_t).as_secs_f32();
                            if dt > 0.001 && dt < 0.1 {
                                let vx = dx / dt;
                                let vy = dy / dt;
                                // Exponential moving average for clean flick release velocity
                                this.drag_vel.0 = this.drag_vel.0 * 0.45 + vx * 0.55;
                                this.drag_vel.1 = this.drag_vel.1 * 0.45 + vy * 0.55;
                            }
                        }
                        this.drag_last_pos = Some(ev.position);
                        this.drag_last_time = Some(now);
                        cx.notify();
                    }
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _ev: &MouseUpEvent, window, cx| {
                    if this.dragging {
                        let fresh = this
                            .drag_last_time
                            .is_some_and(|t| t.elapsed() < Duration::from_millis(80));
                        this.dragging = false;
                        this.drag_last_pos = None;
                        this.drag_last_time = None;
                        if fresh {
                            let (vx, vy) = this.drag_vel;
                            this.motion.launch_pan_inertia(vx, vy);
                            if this.motion.is_active() {
                                this.kick_smooth_motion(false, window, cx);
                            }
                        }
                        this.drag_vel = (0.0, 0.0);
                    }
                }),
            )
            // Empty state
            .when(
                self.active_image.is_none() && !self.loading && self.error_message.is_none(),
                |el| el.child(self.render_empty_state(p, cx)),
            )
            // Loading spinner
            .when(self.loading, |el| {
                el.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            h_flex()
                                .px(px(14.))
                                .py(px(8.))
                                .gap(px(8.))
                                .rounded(px(999.))
                                .bg(p.hud_bg)
                                .border_1()
                                .border_color(p.hud_border)
                                .child(icon(Lucide::LoaderCircle, px(14.), p.accent))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text)
                                        .child(t(Msg::LoadingImage)),
                                ),
                        ),
                )
            })
            // Error card
            .when_some(self.error_message.clone(), |el, err| {
                el.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .p(px(24.))
                        .child(
                            v_flex()
                                .max_w(px(460.))
                                .p(px(16.))
                                .gap(px(6.))
                                .rounded(px(10.))
                                .bg(p.card_bg)
                                .border_1()
                                .border_color(p.border)
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.danger)
                                        .child(t(Msg::DecodeFailed)),
                                )
                                .child(div().text_xs().text_color(p.text_secondary).child(err)),
                        ),
                )
            })
            // Overlays: animation bar, edge arrows, zoom badge, bottom HUD pill, toast
            .when_some(anim_bar, |el, bar| el.child(bar))
            .children(arrows)
            .when_some(zoom_badge, |el, badge| el.child(badge))
            .when_some(hud, |el, h| el.child(h))
            .when_some(toast, |el, toast_el| el.child(toast_el))
            .into_any_element()
    }
}

impl Render for PixSeeApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.frame_scheduled = false;

        // Drive 90° rotate transition frames once per render so sampling and painting
        // can never disagree on the boundary frame.
        let rotate_sample = if let Some(anim) = self.rotate_anim.as_mut() {
            match anim.sample() {
                Some(sample) => {
                    self.schedule_next_frame(window, cx);
                    Some(sample)
                }
                None => {
                    self.commit_rotate_anim(cx);
                    None
                }
            }
        } else {
            None
        };

        // Step VSync-locked Picasa smooth zoom / flick-pan inertia before painting this frame.
        if self.active_image.is_some() && self.motion.is_active() && self.rotate_anim.is_none() {
            let now = Instant::now();
            let dt = self
                .motion_last_tick
                .map(|prev| now.saturating_duration_since(prev).as_secs_f32())
                .unwrap_or(1.0 / 120.0);
            self.motion_last_tick = Some(now);

            let (vp_w, vp_h) = self.effective_viewport_size();
            let (img_w, img_h) = self.effective_image_size();
            let (still_active, zoom_just_settled) =
                self.motion
                    .step(&mut self.viewport, dt, vp_w, vp_h, img_w, img_h);

            if still_active {
                if self.motion.is_zooming() {
                    self.zoom_badge_until = Some(now + Duration::from_millis(700));
                }
                self.schedule_next_frame(window, cx);
            } else {
                self.motion_last_tick = None;
                if zoom_just_settled {
                    self.maybe_rerasterize_svg(cx);
                    // Schedule one quiet refresh after the floating zoom badge expires.
                    cx.spawn(async move |this, cx| {
                        cx.background_executor()
                            .timer(Duration::from_millis(720))
                            .await;
                        let _ = this.update(cx, |app, cx| {
                            if !app.motion.is_zooming()
                                && app
                                    .zoom_badge_until
                                    .is_some_and(|until| Instant::now() >= until)
                            {
                                app.zoom_badge_until = None;
                                cx.notify();
                            }
                        });
                    })
                    .detach();
                }
            }
        }

        let win_title = if let Some(ent) = self.gallery.current() {
            format!("{} — PixSee", ent.file_name)
        } else {
            "PixSee".to_string()
        };
        if self.last_window_title != win_title {
            self.last_window_title = win_title.clone();
            window.set_window_title(&win_title);
        }

        let p = Palette::for_window(window);
        let title_bar = self.render_title_bar(p, window, cx);
        let canvas_el = self.render_canvas(rotate_sample, p, cx);
        let exif_panel = if self.show_exif {
            Some(self.render_exif_panel(p, cx))
        } else {
            None
        };
        let sidebar = if self.show_filmstrip && !self.gallery.is_empty() {
            Some(self.render_filmstrip(p, cx))
        } else {
            None
        };
        let modal = self.render_modal_overlay(p, cx);

        v_flex()
            .id("pixsee-root")
            .key_context("PixSeeViewer")
            .track_focus(&self.focus_handle)
            .relative()
            .size_full()
            .bg(p.window_bg)
            .text_color(p.text)
            .on_action(cx.listener(|this, _: &OpenFile, window, cx| {
                this.open_file_dialog(window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenFolder, window, cx| {
                this.open_folder_dialog(window, cx);
            }))
            .on_action(cx.listener(|this, _: &NextImage, window, cx| {
                if this.modal.is_none() {
                    this.next_image(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &PrevImage, window, cx| {
                if this.modal.is_none() {
                    this.prev_image(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &FirstImage, window, cx| {
                if this.modal.is_none() {
                    this.first_image(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &LastImage, window, cx| {
                if this.modal.is_none() {
                    this.last_image(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ZoomIn, window, cx| this.zoom_step(1.28, window, cx)))
            .on_action(cx.listener(|this, _: &ZoomOut, window, cx| {
                this.zoom_step(1.0 / 1.28, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ZoomResetFit, window, cx| this.reset_fit(window, cx)))
            .on_action(cx.listener(|this, _: &ZoomActualSize, window, cx| {
                this.set_actual_size(window, cx);
            }))
            .on_action(cx.listener(|this, _: &RotateCw, window, cx| this.rotate_cw(window, cx)))
            .on_action(cx.listener(|this, _: &RotateCcw, window, cx| this.rotate_ccw(window, cx)))
            .on_action(cx.listener(|this, _: &FlipH, _, cx| this.flip_h(cx)))
            .on_action(cx.listener(|this, _: &FlipV, _, cx| this.flip_v(cx)))
            .on_action(cx.listener(|this, _: &ToggleExif, _, cx| this.toggle_exif_panel(cx)))
            .on_action(cx.listener(|this, _: &ToggleFilmstrip, _, cx| this.toggle_filmstrip(cx)))
            .on_action(cx.listener(|this, _: &ToggleFullscreen, window, cx| {
                this.toggle_fullscreen(window, cx);
            }))
            .on_action(cx.listener(|this, _: &TogglePin, window, cx| {
                this.toggle_pin(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleSlideshow, _, cx| {
                this.toggle_slideshow(cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleRawFull, window, cx| {
                this.toggle_raw_full(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleAnimPlay, _, cx| {
                this.toggle_anim_play(cx);
            }))
            .on_action(cx.listener(|this, _: &AnimPrevFrame, _, cx| this.anim_step(-1, cx)))
            .on_action(cx.listener(|this, _: &AnimNextFrame, _, cx| this.anim_step(1, cx)))
            .on_action(cx.listener(|this, _: &CopyImage, _, cx| this.copy_current_image(cx)))
            .on_action(cx.listener(|this, _: &CopyPath, _, cx| this.copy_current_path(cx)))
            .on_action(cx.listener(|this, _: &PasteImage, _, cx| this.paste_clipboard_image(cx)))
            .on_action(cx.listener(|this, _: &DeleteToTrash, window, cx| {
                if this.modal.is_none() {
                    this.delete_current_to_trash(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &RenameFile, window, cx| {
                this.open_rename_modal(window, cx);
            }))
            .on_action(cx.listener(|this, _: &RevealInFolder, _, _| {
                this.reveal_current_in_folder();
            }))
            .on_action(cx.listener(|this, _: &CycleBackdrop, _, cx| this.cycle_backdrop(cx)))
            .on_action(cx.listener(|this, _: &OpenSettings, _, cx| {
                this.open_settings_modal(cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleHelp, _, cx| {
                this.modal = if this.modal == Some(ModalKind::Shortcuts) {
                    None
                } else {
                    Some(ModalKind::Shortcuts)
                };
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &DismissOverlay, window, cx| {
                if this.modal.is_some() {
                    this.close_modal(cx);
                } else if this.slideshow_active {
                    this.toggle_slideshow(cx);
                } else if window.is_fullscreen() {
                    window.toggle_fullscreen();
                    this.persist_window_chrome(window);
                } else if this.show_exif {
                    this.toggle_exif_panel(cx);
                }
            }))
            .child(title_bar)
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .when_some(sidebar, |el, sb| el.child(sb))
                    .child(v_flex().flex_1().min_w_0().h_full().child(canvas_el))
                    .when_some(exif_panel, |el, panel| el.child(panel)),
            )
            .when_some(modal, |el, m| el.child(m))
    }
}

fn window_options(cx: &App) -> WindowOptions {
    let mut opts = title_bar_window_options();
    let window_size = size(px(1200.), px(780.));
    let mut bounds = Bounds::centered(None, window_size, cx);
    let existing = cx.windows().len() as f32;
    if existing > 0.0 {
        bounds.origin.x += px(28.0 * existing);
        bounds.origin.y += px(28.0 * existing);
    }
    let settings = load_settings().unwrap_or_default();
    opts.window_bounds = Some(if settings.window_fullscreen {
        WindowBounds::Fullscreen(bounds)
    } else if settings.window_maximized {
        WindowBounds::Maximized(bounds)
    } else {
        WindowBounds::Windowed(bounds)
    });
    opts.window_min_size = Some(size(px(640.), px(440.)));
    opts
}

fn spawn_viewer_window(initial_paths: Vec<PathBuf>, cache: Arc<DecodeCache>, cx: &mut App) {
    let opts = window_options(cx);
    let task = cx.open_window(opts, move |window, cx| {
        let view = cx.new(|cx| PixSeeApp::new(initial_paths, cache, window, cx));
        crate::updater_watch::watch(view.clone(), window, cx);
        view
    });
    cx.spawn(async move |_| {
        if let Err(err) = task.await {
            tracing::error!("Failed to open PixSee window: {err:?}");
        }
    })
    .detach();
}

/// Merge forwarded launches (e.g. Explorer multi-select) into one window.
fn dispatch_paths(paths: Vec<PathBuf>, cache: &Arc<DecodeCache>, cx: &mut App) {
    let existing = cx
        .windows()
        .into_iter()
        .find_map(|w| w.downcast::<PixSeeApp>());
    match existing {
        Some(handle) => {
            let _ = handle.update(cx, |app, window, cx| {
                if !paths.is_empty() {
                    app.open_paths(paths, window, cx);
                }
                window.activate_window();
            });
        }
        None => spawn_viewer_window(paths, Arc::clone(cache), cx),
    }
    cx.activate(true);
}

pub fn run_gui(initial_paths: Vec<PathBuf>) {
    let ipc_rx = match crate::single_instance::acquire(&initial_paths) {
        crate::single_instance::Role::Forwarded => return,
        crate::single_instance::Role::Primary(rx) => rx,
    };
    let cache = DecodeCache::new(512 * 1024 * 1024);

    let app = gpui_platform::application()
        .with_assets(PixSeeAssets)
        .with_quit_mode(QuitMode::LastWindowClosed);

    let cache_reopen = Arc::clone(&cache);
    app.on_reopen(move |cx| {
        if cx.windows().is_empty() {
            spawn_viewer_window(Vec::new(), Arc::clone(&cache_reopen), cx);
        }
        cx.activate(true);
    });

    app.run(move |cx| {
        let settings = load_settings().unwrap_or_default();
        init_from_setting(&settings.language);
        set_theme_preference(settings.theme);
        let updater = pixsee_update::Updater::new(pixsee_update::UpdaterConfig {
            auto_check: settings.check_for_updates,
            ..pixsee_update::UpdaterConfig::default()
        })
        .install_global();
        tokio_rt().spawn(async move {
            updater.run().await;
        });

        cx.bind_keys(default_key_bindings());

        cx.on_action(|_: &Quit, cx| {
            cx.quit();
        });
        let cache_new = Arc::clone(&cache);
        cx.on_action(move |_: &NewWindow, cx| {
            spawn_viewer_window(Vec::new(), Arc::clone(&cache_new), cx);
            cx.activate(true);
        });

        // Explorer starts one process per selected file at nearly the same time. Collect
        // everything until arrivals go quiet, then open a single window / update it.
        let cache_ipc = Arc::clone(&cache);
        let mut pending: Vec<PathBuf> = crate::single_instance::absolutize(&initial_paths);
        let startup_with_paths = !pending.is_empty();
        if !startup_with_paths {
            spawn_viewer_window(Vec::new(), Arc::clone(&cache), cx);
            cx.activate(true);
        }
        let mut waiting = startup_with_paths;
        cx.spawn(async move |cx| {
            let mut quiet_ticks = 0u32;
            let mut total_ticks = 0u32;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(50))
                    .await;
                let mut got = false;
                if let Some(rx) = ipc_rx.as_ref() {
                    while let Ok(batch) = rx.try_recv() {
                        got = true;
                        for p in batch {
                            if !pending.contains(&p) {
                                pending.push(p);
                            }
                        }
                        // An empty batch still means "a launch happened": bring window forward.
                        waiting = true;
                    }
                }
                if !waiting {
                    continue;
                }
                total_ticks += 1;
                if got {
                    quiet_ticks = 0;
                } else {
                    quiet_ticks += 1;
                }
                // ~250 ms of silence, or 2 s hard cap for very large selections.
                if quiet_ticks >= 5 || total_ticks >= 40 {
                    let paths = std::mem::take(&mut pending);
                    waiting = false;
                    quiet_ticks = 0;
                    total_ticks = 0;
                    let cache = Arc::clone(&cache_ipc);
                    cx.update(|cx| dispatch_paths(paths, &cache, cx));
                }
            }
        })
        .detach();
    });
}
