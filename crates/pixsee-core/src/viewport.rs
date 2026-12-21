//! Viewport zoom, cursor-anchored scaling, Picasa-style log-space smooth motion,
//! inertial pan glide, pan clamping, and rotation/flip math.

use serde::{Deserialize, Serialize};

pub const MIN_ZOOM: f32 = 0.05;
pub const MAX_ZOOM: f32 = 32.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Rotation {
    #[default]
    Deg0,
    Deg90,
    Deg180,
    Deg270,
}

impl Rotation {
    pub fn cw(self) -> Self {
        match self {
            Self::Deg0 => Self::Deg90,
            Self::Deg90 => Self::Deg180,
            Self::Deg180 => Self::Deg270,
            Self::Deg270 => Self::Deg0,
        }
    }

    pub fn ccw(self) -> Self {
        match self {
            Self::Deg0 => Self::Deg270,
            Self::Deg90 => Self::Deg0,
            Self::Deg180 => Self::Deg90,
            Self::Deg270 => Self::Deg180,
        }
    }

    pub fn swaps_axes(self) -> bool {
        matches!(self, Self::Deg90 | Self::Deg270)
    }

    pub fn degrees(self) -> u16 {
        match self {
            Self::Deg0 => 0,
            Self::Deg90 => 90,
            Self::Deg180 => 180,
            Self::Deg270 => 270,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct TransformState {
    pub rotation: Rotation,
    pub flip_h: bool,
    pub flip_v: bool,
}

impl TransformState {
    pub fn is_identity(self) -> bool {
        self.rotation == Rotation::Deg0 && !self.flip_h && !self.flip_v
    }

    pub fn rotate_cw(&mut self) {
        self.rotation = self.rotation.cw();
    }

    pub fn rotate_ccw(&mut self) {
        self.rotation = self.rotation.ccw();
    }

    pub fn toggle_flip_h(&mut self) {
        self.flip_h = !self.flip_h;
    }

    pub fn toggle_flip_v(&mut self) {
        self.flip_v = !self.flip_v;
    }

    pub fn effective_dimensions(self, width: u32, height: u32) -> (u32, u32) {
        if self.rotation.swaps_axes() {
            (height, width)
        } else {
            (width, height)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FitMode {
    #[default]
    SmartFit,
    FitWindow,
    ActualSize,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImageRect {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewportState {
    pub zoom: f32,
    pub pan_x: f32,
    pub pan_y: f32,
    pub fit_mode: FitMode,
}

impl Default for ViewportState {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
            fit_mode: FitMode::SmartFit,
        }
    }
}

impl ViewportState {
    pub fn reset_smart_fit(&mut self, vp_w: f32, vp_h: f32, img_w: f32, img_h: f32) {
        self.fit_mode = FitMode::SmartFit;
        self.zoom = Self::compute_fit_zoom(vp_w, vp_h, img_w, img_h, false);
        self.pan_x = 0.0;
        self.pan_y = 0.0;
    }

    pub fn set_fit_window(&mut self, vp_w: f32, vp_h: f32, img_w: f32, img_h: f32) {
        self.fit_mode = FitMode::FitWindow;
        self.zoom = Self::compute_fit_zoom(vp_w, vp_h, img_w, img_h, true);
        self.pan_x = 0.0;
        self.pan_y = 0.0;
    }

    pub fn set_actual_size(&mut self, vp_w: f32, vp_h: f32, img_w: f32, img_h: f32) {
        self.fit_mode = FitMode::ActualSize;
        self.zoom = 1.0;
        self.pan_x = 0.0;
        self.pan_y = 0.0;
        self.clamp_pan(vp_w, vp_h, img_w, img_h);
    }

    /// Re-evaluate zoom when window resizes while in a fit mode.
    pub fn sync_for_viewport(&mut self, vp_w: f32, vp_h: f32, img_w: f32, img_h: f32) {
        match self.fit_mode {
            FitMode::SmartFit => {
                self.zoom = Self::compute_fit_zoom(vp_w, vp_h, img_w, img_h, false);
                self.pan_x = 0.0;
                self.pan_y = 0.0;
            }
            FitMode::FitWindow => {
                self.zoom = Self::compute_fit_zoom(vp_w, vp_h, img_w, img_h, true);
                self.pan_x = 0.0;
                self.pan_y = 0.0;
            }
            FitMode::ActualSize | FitMode::Custom => {
                self.clamp_pan(vp_w, vp_h, img_w, img_h);
            }
        }
    }

    pub fn compute_fit_zoom(
        vp_w: f32,
        vp_h: f32,
        img_w: f32,
        img_h: f32,
        allow_upscale: bool,
    ) -> f32 {
        if vp_w <= 1.0 || vp_h <= 1.0 || img_w <= 1.0 || img_h <= 1.0 {
            return 1.0;
        }
        let scale = (vp_w / img_w).min(vp_h / img_h);
        let z = if allow_upscale { scale } else { scale.min(1.0) };
        z.clamp(MIN_ZOOM, MAX_ZOOM)
    }

    /// Zoom immediately around `(cursor_x, cursor_y)` in viewport-local coordinates.
    pub fn zoom_at_cursor(
        &mut self,
        cursor_x: f32,
        cursor_y: f32,
        vp_w: f32,
        vp_h: f32,
        img_w: f32,
        img_h: f32,
        factor: f32,
    ) {
        let old_zoom = self.zoom.max(MIN_ZOOM);
        let new_zoom = (old_zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        self.set_zoom_at_cursor(cursor_x, cursor_y, vp_w, vp_h, img_w, img_h, new_zoom);
    }

    pub fn set_zoom_at_cursor(
        &mut self,
        cursor_x: f32,
        cursor_y: f32,
        vp_w: f32,
        vp_h: f32,
        img_w: f32,
        img_h: f32,
        target_zoom: f32,
    ) {
        let old_zoom = self.zoom.max(MIN_ZOOM);
        let new_zoom = target_zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        if (new_zoom - old_zoom).abs() < 1e-5 {
            return;
        }
        let cx = vp_w * 0.5;
        let cy = vp_h * 0.5;
        let rel_x = cursor_x - cx - self.pan_x;
        let rel_y = cursor_y - cy - self.pan_y;
        let ratio = new_zoom / old_zoom;
        self.pan_x = cursor_x - cx - rel_x * ratio;
        self.pan_y = cursor_y - cy - rel_y * ratio;
        self.zoom = new_zoom;
        self.fit_mode = FitMode::Custom;
        self.clamp_pan(vp_w, vp_h, img_w, img_h);
    }

    pub fn pan_by(&mut self, dx: f32, dy: f32, vp_w: f32, vp_h: f32, img_w: f32, img_h: f32) {
        self.pan_x += dx;
        self.pan_y += dy;
        self.clamp_pan(vp_w, vp_h, img_w, img_h);
    }

    pub fn can_pan(&self, vp_w: f32, vp_h: f32, img_w: f32, img_h: f32) -> bool {
        img_w * self.zoom > vp_w + 1.0 || img_h * self.zoom > vp_h + 1.0
    }

    pub fn clamp_pan(&mut self, vp_w: f32, vp_h: f32, img_w: f32, img_h: f32) {
        let (cx, cy) = clamp_pan_coords(self.pan_x, self.pan_y, self.zoom, vp_w, vp_h, img_w, img_h);
        self.pan_x = cx;
        self.pan_y = cy;
    }

    pub fn image_rect(&self, vp_w: f32, vp_h: f32, img_w: f32, img_h: f32) -> ImageRect {
        let width = img_w * self.zoom;
        let height = img_h * self.zoom;
        let left = (vp_w - width) * 0.5 + self.pan_x;
        let top = (vp_h - height) * 0.5 + self.pan_y;
        ImageRect {
            left,
            top,
            width,
            height,
        }
    }
}

pub fn clamp_pan_coords(
    pan_x: f32,
    pan_y: f32,
    zoom: f32,
    vp_w: f32,
    vp_h: f32,
    img_w: f32,
    img_h: f32,
) -> (f32, f32) {
    clamp_pan_coords_ex(pan_x, pan_y, zoom, vp_w, vp_h, img_w, img_h, true)
}

/// Soft clamp used mid-zoom: only limits overflow, never force-centers.
/// Force-centering while `disp <= viewport` fights cursor anchoring and causes a
/// visible snap/jitter every time zoom crosses the fit threshold.
pub fn soft_clamp_pan_coords(
    pan_x: f32,
    pan_y: f32,
    zoom: f32,
    vp_w: f32,
    vp_h: f32,
    img_w: f32,
    img_h: f32,
) -> (f32, f32) {
    clamp_pan_coords_ex(pan_x, pan_y, zoom, vp_w, vp_h, img_w, img_h, false)
}

fn clamp_pan_coords_ex(
    pan_x: f32,
    pan_y: f32,
    zoom: f32,
    vp_w: f32,
    vp_h: f32,
    img_w: f32,
    img_h: f32,
    force_center_when_fitting: bool,
) -> (f32, f32) {
    let disp_w = img_w * zoom;
    let disp_h = img_h * zoom;

    let px = if disp_w <= vp_w {
        if force_center_when_fitting {
            0.0
        } else {
            pan_x
        }
    } else {
        let max_x = (disp_w - vp_w) * 0.5;
        pan_x.clamp(-max_x, max_x)
    };

    let py = if disp_h <= vp_h {
        if force_center_when_fitting {
            0.0
        } else {
            pan_y
        }
    } else {
        let max_y = (disp_h - vp_h) * 0.5;
        pan_y.clamp(-max_y, max_y)
    };

    (px, py)
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum ZoomMotionMode {
    /// Cursor-anchored glide: keeps image coordinate `(anchor_u, anchor_v)` locked
    /// directly under `(cursor_x, cursor_y)` on every frame!
    Anchored {
        cursor_x: f32,
        cursor_y: f32,
        anchor_u: f32,
        anchor_v: f32,
    },
    /// Smoothly glides zoom & pan together to an explicit target (e.g. Fit or 100% reset).
    Direct {
        target_pan_x: f32,
        target_pan_y: f32,
    },
}

/// Picasa-style VSync-driven log-zoom ease-out + flick-inertia motion controller.
#[derive(Debug, Clone, Copy, Default)]
pub struct SmoothViewportMotion {
    zoom_active: bool,
    target_zoom: f32,
    target_fit_mode: FitMode,
    mode: Option<ZoomMotionMode>,
    // Flick inertia velocity in pixels/sec after releasing a drag
    vel_x: f32,
    vel_y: f32,
}

impl SmoothViewportMotion {
    /// Exponential decay rate (rad/s) for zoom glide.
    /// `18.0` gives a snappy, buttery ~180–240ms Picasa-like settle with zero overshoot.
    const ZOOM_SPEED: f32 = 18.0;
    /// Exponential friction decay (rad/s) for flick-pan inertia.
    const PAN_FRICTION: f32 = 10.5;

    pub fn stop(&mut self) {
        self.zoom_active = false;
        self.mode = None;
        self.vel_x = 0.0;
        self.vel_y = 0.0;
    }

    pub fn is_active(&self) -> bool {
        self.zoom_active || self.vel_x.abs() > 8.0 || self.vel_y.abs() > 8.0
    }

    pub fn is_zooming(&self) -> bool {
        self.zoom_active
    }

    pub fn target_zoom(&self, fallback: f32) -> f32 {
        if self.zoom_active {
            self.target_zoom
        } else {
            fallback
        }
    }

    /// Accumulate a smooth cursor-anchored zoom impulse (from scroll wheel or pinch).
    pub fn impulse_zoom_at(
        &mut self,
        vp: &ViewportState,
        cursor_x: f32,
        cursor_y: f32,
        vp_w: f32,
        vp_h: f32,
        factor: f32,
    ) {
        self.vel_x = 0.0;
        self.vel_y = 0.0;

        let base_target = if self.zoom_active {
            self.target_zoom
        } else {
            vp.zoom
        };
        let next_target = (base_target * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        self.target_zoom = next_target;
        self.target_fit_mode = FitMode::Custom;

        // Continuous wheel/trackpad events must NOT re-lock the anchor every tick.
        // Recomputing from a clamp-adjusted pan (or a 1px cursor wobble) makes the
        // locked image point drift and reads as zoom jitter.
        if let Some(ZoomMotionMode::Anchored { .. }) = self.mode {
            self.zoom_active = (self.target_zoom - vp.zoom).abs() > 1e-4;
            let _ = (cursor_x, cursor_y, vp_w, vp_h);
            return;
        }

        // First impulse of a gesture: lock the image point under the cursor.
        let cur_zoom = vp.zoom.max(MIN_ZOOM);
        let anchor_u = (cursor_x - vp_w * 0.5 - vp.pan_x) / cur_zoom;
        let anchor_v = (cursor_y - vp_h * 0.5 - vp.pan_y) / cur_zoom;
        self.mode = Some(ZoomMotionMode::Anchored {
            cursor_x,
            cursor_y,
            anchor_u,
            anchor_v,
        });
        self.zoom_active = (self.target_zoom - vp.zoom).abs() > 1e-4;
    }

    /// Smoothly glide to an explicit zoom + centered pan (e.g. `0` Fit or `1` 100%).
    pub fn animate_to(
        &mut self,
        vp: &ViewportState,
        target_zoom: f32,
        target_pan_x: f32,
        target_pan_y: f32,
        fit_mode: FitMode,
    ) {
        self.vel_x = 0.0;
        self.vel_y = 0.0;
        self.target_zoom = target_zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        self.target_fit_mode = fit_mode;
        self.mode = Some(ZoomMotionMode::Direct {
            target_pan_x,
            target_pan_y,
        });
        self.zoom_active = (self.target_zoom - vp.zoom).abs() > 1e-4
            || (target_pan_x - vp.pan_x).abs() > 0.5
            || (target_pan_y - vp.pan_y).abs() > 0.5;
    }

    /// Picasa-style smooth double-click: glide between SmartFit and 100% (or 200%) at cursor.
    pub fn animate_double_click(
        &mut self,
        vp: &ViewportState,
        cursor_x: f32,
        cursor_y: f32,
        vp_w: f32,
        vp_h: f32,
        img_w: f32,
        img_h: f32,
    ) {
        let smart_fit = ViewportState::compute_fit_zoom(vp_w, vp_h, img_w, img_h, false);
        let effective_zoom = self.target_zoom(vp.zoom);
        let near_fit = (effective_zoom - smart_fit).abs() < 0.03;

        if near_fit {
            let target = if smart_fit >= 0.99 { 2.0 } else { 1.0 };
            let cur_zoom = vp.zoom.max(MIN_ZOOM);
            let anchor_u = (cursor_x - vp_w * 0.5 - vp.pan_x) / cur_zoom;
            let anchor_v = (cursor_y - vp_h * 0.5 - vp.pan_y) / cur_zoom;
            self.vel_x = 0.0;
            self.vel_y = 0.0;
            self.target_zoom = target;
            self.target_fit_mode = if (target - 1.0).abs() < 1e-4 {
                FitMode::ActualSize
            } else {
                FitMode::Custom
            };
            self.mode = Some(ZoomMotionMode::Anchored {
                cursor_x,
                cursor_y,
                anchor_u,
                anchor_v,
            });
            self.zoom_active = true;
        } else {
            self.animate_to(vp, smart_fit, 0.0, 0.0, FitMode::SmartFit);
        }
    }

    /// Launch subtle flick-pan inertia when releasing a fast drag.
    pub fn launch_pan_inertia(&mut self, vx: f32, vy: f32) {
        if self.zoom_active {
            return;
        }
        let speed = vx.hypot(vy);
        if speed > 140.0 {
            let max_speed = 3200.0;
            let scale = if speed > max_speed {
                max_speed / speed
            } else {
                1.0
            };
            self.vel_x = vx * scale;
            self.vel_y = vy * scale;
        } else {
            self.vel_x = 0.0;
            self.vel_y = 0.0;
        }
    }

    /// Advance animation by real frame delta `dt` (seconds).
    /// Returns `(still_active, zoom_just_settled)`.
    pub fn step(
        &mut self,
        vp: &mut ViewportState,
        dt: f32,
        vp_w: f32,
        vp_h: f32,
        img_w: f32,
        img_h: f32,
    ) -> (bool, bool) {
        let dt = dt.clamp(0.001, 0.05);
        let mut zoom_just_settled = false;

        if self.zoom_active {
            let alpha = 1.0 - (-Self::ZOOM_SPEED * dt).exp();
            let cur_ln = vp.zoom.max(MIN_ZOOM).ln();
            let tgt_ln = self.target_zoom.max(MIN_ZOOM).ln();
            let next_ln = cur_ln + (tgt_ln - cur_ln) * alpha;
            let next_zoom = next_ln.exp().clamp(MIN_ZOOM, MAX_ZOOM);

            let zoom_done = (tgt_ln - next_ln).abs() < 0.0012;
            let applied_zoom = if zoom_done {
                self.target_zoom
            } else {
                next_zoom
            };

            vp.zoom = applied_zoom;
            vp.fit_mode = FitMode::Custom;

            match self.mode {
                Some(ZoomMotionMode::Anchored {
                    cursor_x,
                    cursor_y,
                    anchor_u,
                    anchor_v,
                }) => {
                    let desired_x = cursor_x - vp_w * 0.5 - anchor_u * applied_zoom;
                    let desired_y = cursor_y - vp_h * 0.5 - anchor_v * applied_zoom;
                    let (mut cx, mut cy) = soft_clamp_pan_coords(
                        desired_x,
                        desired_y,
                        applied_zoom,
                        vp_w,
                        vp_h,
                        img_w,
                        img_h,
                    );
                    // Once the image fits, ease pan back to center with the same
                    // smoothing alpha so settling does not hard-snap.
                    let disp_w = img_w * applied_zoom;
                    let disp_h = img_h * applied_zoom;
                    if disp_w <= vp_w {
                        cx += (0.0 - cx) * alpha;
                    }
                    if disp_h <= vp_h {
                        cy += (0.0 - cy) * alpha;
                    }
                    if zoom_done {
                        (cx, cy) = clamp_pan_coords(
                            cx,
                            cy,
                            applied_zoom,
                            vp_w,
                            vp_h,
                            img_w,
                            img_h,
                        );
                    }
                    vp.pan_x = cx;
                    vp.pan_y = cy;
                    if zoom_done {
                        vp.fit_mode = self.target_fit_mode;
                        self.zoom_active = false;
                        self.mode = None;
                        zoom_just_settled = true;
                    }
                }
                Some(ZoomMotionMode::Direct {
                    target_pan_x,
                    target_pan_y,
                }) => {
                    vp.pan_x += (target_pan_x - vp.pan_x) * alpha;
                    vp.pan_y += (target_pan_y - vp.pan_y) * alpha;
                    vp.clamp_pan(vp_w, vp_h, img_w, img_h);
                    let pan_done = (target_pan_x - vp.pan_x).abs() < 0.4
                        && (target_pan_y - vp.pan_y).abs() < 0.4;
                    if zoom_done && pan_done {
                        vp.zoom = self.target_zoom;
                        vp.pan_x = target_pan_x;
                        vp.pan_y = target_pan_y;
                        vp.clamp_pan(vp_w, vp_h, img_w, img_h);
                        vp.fit_mode = self.target_fit_mode;
                        self.zoom_active = false;
                        self.mode = None;
                        zoom_just_settled = true;
                    }
                }
                None => {
                    self.zoom_active = false;
                    zoom_just_settled = true;
                }
            }
        } else if self.vel_x.abs() > 8.0 || self.vel_y.abs() > 8.0 {
            let decay = (-Self::PAN_FRICTION * dt).exp();
            let dx = self.vel_x * dt;
            let dy = self.vel_y * dt;
            let old_x = vp.pan_x;
            let old_y = vp.pan_y;
            vp.pan_by(dx, dy, vp_w, vp_h, img_w, img_h);

            // Kill velocity immediately along any axis that hits the edge.
            if (vp.pan_x - old_x).abs() < 0.05 {
                self.vel_x = 0.0;
            } else {
                self.vel_x *= decay;
            }
            if (vp.pan_y - old_y).abs() < 0.05 {
                self.vel_y = 0.0;
            } else {
                self.vel_y *= decay;
            }
            if self.vel_x.abs() <= 8.0 {
                self.vel_x = 0.0;
            }
            if self.vel_y.abs() <= 8.0 {
                self.vel_y = 0.0;
            }
        }

        (self.is_active(), zoom_just_settled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smart_fit_does_not_upscale_small_images() {
        let z = ViewportState::compute_fit_zoom(1200.0, 800.0, 300.0, 200.0, false);
        assert!((z - 1.0).abs() < 1e-4);
        let z_large = ViewportState::compute_fit_zoom(1200.0, 800.0, 2400.0, 1600.0, false);
        assert!((z_large - 0.5).abs() < 1e-4);
    }

    #[test]
    fn cursor_anchored_zoom_keeps_image_point_under_cursor() {
        let mut vp = ViewportState::default();
        vp.set_zoom_at_cursor(500.0, 400.0, 1000.0, 800.0, 4000.0, 3000.0, 1.0);
        let cursor_x = 700.0;
        let cursor_y = 250.0;
        let before = vp.image_rect(1000.0, 800.0, 4000.0, 3000.0);
        let u_before = (cursor_x - before.left) / before.width;
        let v_before = (cursor_y - before.top) / before.height;

        vp.zoom_at_cursor(cursor_x, cursor_y, 1000.0, 800.0, 4000.0, 3000.0, 2.0);
        let after = vp.image_rect(1000.0, 800.0, 4000.0, 3000.0);
        let u_after = (cursor_x - after.left) / after.width;
        let v_after = (cursor_y - after.top) / after.height;

        assert!((u_before - u_after).abs() < 1e-4);
        assert!((v_before - v_after).abs() < 1e-4);
    }

    #[test]
    fn smooth_log_zoom_glides_monotonically_with_locked_anchor() {
        let mut vp = ViewportState::default();
        vp.set_zoom_at_cursor(500.0, 400.0, 1000.0, 800.0, 4000.0, 3000.0, 1.0);
        let cursor_x = 680.0;
        let cursor_y = 290.0;
        let before = vp.image_rect(1000.0, 800.0, 4000.0, 3000.0);
        let u0 = (cursor_x - before.left) / before.width;
        let v0 = (cursor_y - before.top) / before.height;

        let mut motion = SmoothViewportMotion::default();
        motion.impulse_zoom_at(&vp, cursor_x, cursor_y, 1000.0, 800.0, 2.0);

        let mut prev_z = vp.zoom;
        let mut settled = false;
        for _ in 0..80 {
            let (active, just_settled) = motion.step(&mut vp, 1.0 / 120.0, 1000.0, 800.0, 4000.0, 3000.0);
            assert!(vp.zoom >= prev_z);
            assert!(vp.zoom <= 2.0001);
            let r = vp.image_rect(1000.0, 800.0, 4000.0, 3000.0);
            let u = (cursor_x - r.left) / r.width;
            let v = (cursor_y - r.top) / r.height;
            assert!((u - u0).abs() < 1e-3);
            assert!((v - v0).abs() < 1e-3);
            prev_z = vp.zoom;
            if just_settled || !active {
                settled = true;
                break;
            }
        }
        assert!(settled);
        assert!((vp.zoom - 2.0).abs() < 1e-3);
    }

    #[test]
    fn repeated_wheel_impulses_keep_the_same_anchor() {
        let mut vp = ViewportState::default();
        vp.set_zoom_at_cursor(500.0, 400.0, 1000.0, 800.0, 4000.0, 3000.0, 1.0);
        let mut motion = SmoothViewportMotion::default();
        motion.impulse_zoom_at(&vp, 680.0, 290.0, 1000.0, 800.0, 1.2);
        let ZoomMotionMode::Anchored {
            anchor_u,
            anchor_v,
            cursor_x,
            cursor_y,
        } = motion.mode.expect("anchored")
        else {
            panic!("expected anchored mode");
        };

        // Later wheel ticks with a slightly different cursor must not re-lock.
        motion.impulse_zoom_at(&vp, 682.0, 291.0, 1000.0, 800.0, 1.2);
        let ZoomMotionMode::Anchored {
            anchor_u: u2,
            anchor_v: v2,
            cursor_x: x2,
            cursor_y: y2,
        } = motion.mode.expect("anchored")
        else {
            panic!("expected anchored mode");
        };
        assert_eq!((anchor_u, anchor_v, cursor_x, cursor_y), (u2, v2, x2, y2));
        assert!((motion.target_zoom - 1.2 * 1.2).abs() < 1e-4);
    }

    #[test]
    fn soft_clamp_does_not_force_center_while_image_fits() {
        let (px, py) = soft_clamp_pan_coords(40.0, -25.0, 0.5, 1000.0, 800.0, 800.0, 600.0);
        assert!((px - 40.0).abs() < 1e-4);
        assert!((py + 25.0).abs() < 1e-4);
        let (hx, hy) = clamp_pan_coords(40.0, -25.0, 0.5, 1000.0, 800.0, 800.0, 600.0);
        assert_eq!((hx, hy), (0.0, 0.0));
    }
}
