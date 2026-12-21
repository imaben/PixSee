//! In-place 90° spin: fixed zoom, content rotates around center, then dims swap.

use crate::render_image::rgba_to_render_image;
use gpui::RenderImage;
use std::sync::Arc;
use std::time::{Duration, Instant};

const PREVIEW_MAX_EDGE: u32 = 640;
const DURATION_MS: u64 = 200;

#[derive(Clone)]
pub struct RotateAnim {
    started: Instant,
    duration: Duration,
    /// +90 = CW, -90 = CCW
    target_deg: f32,
    /// Downscaled source (pre-rotate orientation).
    src_rgba: Arc<Vec<u8>>,
    src_w: u32,
    src_h: u32,
    /// Screen rect before spin.
    start_left: f32,
    start_top: f32,
    start_w: f32,
    start_h: f32,
    /// Last baked frame cache: quantized degree bucket → texture.
    cache_bucket: i32,
    cache_tex: Option<Arc<RenderImage>>,
}

impl RotateAnim {
    pub fn start_cw(
        rgba: &[u8],
        width: u32,
        height: u32,
        start_rect: (f32, f32, f32, f32),
    ) -> Option<Self> {
        Self::start(rgba, width, height, start_rect, 90.0)
    }

    pub fn start_ccw(
        rgba: &[u8],
        width: u32,
        height: u32,
        start_rect: (f32, f32, f32, f32),
    ) -> Option<Self> {
        Self::start(rgba, width, height, start_rect, -90.0)
    }

    fn start(
        rgba: &[u8],
        width: u32,
        height: u32,
        start_rect: (f32, f32, f32, f32),
        target_deg: f32,
    ) -> Option<Self> {
        if width == 0 || height == 0 || rgba.len() < (width as usize) * (height as usize) * 4 {
            return None;
        }
        let (pw, ph, preview) = downscale_rgba(rgba, width, height, PREVIEW_MAX_EDGE);
        let (left, top, w, h) = start_rect;
        Some(Self {
            started: Instant::now(),
            duration: Duration::from_millis(DURATION_MS),
            target_deg,
            src_rgba: Arc::new(preview),
            src_w: pw,
            src_h: ph,
            start_left: left,
            start_top: top,
            start_w: w.max(1.0),
            start_h: h.max(1.0),
            cache_bucket: i32::MIN,
            cache_tex: None,
        })
    }

    pub fn is_cw(&self) -> bool {
        self.target_deg > 0.0
    }

    /// Returns `None` when finished (caller should commit the discrete rotate).
    pub fn sample(&mut self) -> Option<RotateAnimSample> {
        let elapsed = self.started.elapsed();
        if elapsed >= self.duration {
            return None;
        }
        let linear = (elapsed.as_secs_f32() / self.duration.as_secs_f32()).clamp(0.0, 1.0);
        let t = ease_out_cubic(linear);
        let angle = self.target_deg * t;

        let bucket = (angle * 2.0).round() as i32; // ~0.5° cache steps
        if self.cache_bucket != bucket || self.cache_tex.is_none() {
            let (rw, rh, rotated) = bake_angle(
                &self.src_rgba,
                self.src_w,
                self.src_h,
                angle,
                self.target_deg,
                t,
            );
            self.cache_tex = rgba_to_render_image(&rotated, rw, rh);
            self.cache_bucket = bucket;
        }
        let texture = self.cache_tex.clone()?;

        // Keep content scale fixed (no zoom). Bounds follow the rotated AABB directly
        // from start_w / start_h so 0° and 90° match full-res bounds with zero rounding pop.
        let cx = self.start_left + self.start_w * 0.5;
        let cy = self.start_top + self.start_h * 0.5;
        let rad = angle.to_radians();
        let (ca, sa) = (rad.cos().abs(), rad.sin().abs());
        let disp_w = self.start_w * ca + self.start_h * sa;
        let disp_h = self.start_w * sa + self.start_h * ca;

        Some(RotateAnimSample {
            texture,
            left: cx - disp_w * 0.5,
            top: cy - disp_h * 0.5,
            width: disp_w.max(1.0),
            height: disp_h.max(1.0),
        })
    }
}

pub struct RotateAnimSample {
    pub texture: Arc<RenderImage>,
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

fn bake_angle(
    src: &[u8],
    w: u32,
    h: u32,
    angle: f32,
    target_deg: f32,
    t: f32,
) -> (u32, u32, Vec<u8>) {
    if t >= 0.999 {
        if target_deg > 0.0 {
            return rotate_90_cw(src, w, h);
        }
        return rotate_270_cw(src, w, h);
    }
    if angle.abs() < 0.01 {
        return (w, h, src.to_vec());
    }
    rotate_bilinear(src, w, h, angle)
}

fn ease_out_cubic(t: f32) -> f32 {
    let u = 1.0 - t;
    1.0 - u * u * u
}

fn downscale_rgba(rgba: &[u8], w: u32, h: u32, max_edge: u32) -> (u32, u32, Vec<u8>) {
    let long = w.max(h);
    if long <= max_edge {
        return (w, h, rgba.to_vec());
    }
    let scale = max_edge as f32 / long as f32;
    let nw = (w as f32 * scale).round().max(1.0) as u32;
    let nh = (h as f32 * scale).round().max(1.0) as u32;
    let src = image::RgbaImage::from_raw(w, h, rgba.to_vec())
        .unwrap_or_else(|| image::RgbaImage::new(w.max(1), h.max(1)));
    let resized = image::imageops::resize(&src, nw, nh, image::imageops::FilterType::Triangle);
    (nw, nh, resized.into_raw())
}

fn rotate_90_cw(src: &[u8], w: u32, h: u32) -> (u32, u32, Vec<u8>) {
    let nw = h;
    let nh = w;
    let mut dst = vec![0u8; (nw as usize) * (nh as usize) * 4];
    let uw = w as usize;
    let uh = h as usize;
    let unw = nw as usize;
    for y in 0..uh {
        let dx = uh - 1 - y;
        for x in 0..uw {
            let s = (y * uw + x) * 4;
            let d = (x * unw + dx) * 4;
            dst[d..d + 4].copy_from_slice(&src[s..s + 4]);
        }
    }
    (nw, nh, dst)
}

fn rotate_270_cw(src: &[u8], w: u32, h: u32) -> (u32, u32, Vec<u8>) {
    let nw = h;
    let nh = w;
    let mut dst = vec![0u8; (nw as usize) * (nh as usize) * 4];
    let uw = w as usize;
    let uh = h as usize;
    let unw = nw as usize;
    for y in 0..uh {
        for x in 0..uw {
            let dy = uw - 1 - x;
            let s = (y * uw + x) * 4;
            let d = (dy * unw + y) * 4;
            dst[d..d + 4].copy_from_slice(&src[s..s + 4]);
        }
    }
    (nw, nh, dst)
}

fn rotate_bilinear(src: &[u8], w: u32, h: u32, deg: f32) -> (u32, u32, Vec<u8>) {
    let rad = deg.to_radians();
    let (c, s) = (rad.cos(), rad.sin());
    let wf = w as f32;
    let hf = h as f32;
    let nw = (wf * c.abs() + hf * s.abs()).ceil().max(1.0) as u32;
    let nh = (wf * s.abs() + hf * c.abs()).ceil().max(1.0) as u32;
    let mut dst = vec![0u8; (nw as usize) * (nh as usize) * 4];

    let cx_src = (w as f32 - 1.0) * 0.5;
    let cy_src = (h as f32 - 1.0) * 0.5;
    let cx_dst = (nw as f32 - 1.0) * 0.5;
    let cy_dst = (nh as f32 - 1.0) * 0.5;
    let inv_c = c;
    let inv_s = -s;

    let uw = w as i32;
    let uh = h as i32;
    let unw = nw as usize;

    for dy in 0..nh as i32 {
        for dx in 0..nw as i32 {
            let x = dx as f32 - cx_dst;
            let y = dy as f32 - cy_dst;
            let sx = inv_c * x - inv_s * y + cx_src;
            let sy = inv_s * x + inv_c * y + cy_src;
            let d = (dy as usize * unw + dx as usize) * 4;
            sample_bilinear(src, uw, uh, sx, sy, &mut dst[d..d + 4]);
        }
    }
    (nw, nh, dst)
}

fn sample_bilinear(src: &[u8], w: i32, h: i32, x: f32, y: f32, out: &mut [u8]) {
    if x < -1.0 || y < -1.0 || x > w as f32 || y > h as f32 {
        out.fill(0);
        return;
    }
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let x1 = x0 + 1;
    let y1 = y0 + 1;
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;

    let mut acc = [0.0f32; 4];
    let mut weight = 0.0f32;
    for (ix, wx) in [(x0, 1.0 - fx), (x1, fx)] {
        for (iy, wy) in [(y0, 1.0 - fy), (y1, fy)] {
            if ix >= 0 && iy >= 0 && ix < w && iy < h {
                let wgt = wx * wy;
                let s = ((iy as usize) * (w as usize) + (ix as usize)) * 4;
                for c in 0..4 {
                    acc[c] += src[s + c] as f32 * wgt;
                }
                weight += wgt;
            }
        }
    }
    if weight <= 1e-6 {
        out.fill(0);
        return;
    }
    for c in 0..4 {
        out[c] = (acc[c] / weight).round().clamp(0.0, 255.0) as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotate_90_cw_and_270_cw_are_inverses() {
        // 3x2 distinct pixels
        let src: Vec<u8> = (0u8..24).collect();
        let (rw, rh, rot90) = rotate_90_cw(&src, 3, 2);
        assert_eq!((rw, rh), (2, 3));
        let (bw, bh, back) = rotate_270_cw(&rot90, rw, rh);
        assert_eq!((bw, bh), (3, 2));
        assert_eq!(back, src);
    }

    #[test]
    fn start_rejects_empty_or_short_buffer() {
        assert!(RotateAnim::start_cw(&[], 0, 10, (0.0, 0.0, 10.0, 10.0)).is_none());
        assert!(RotateAnim::start_ccw(&[0u8; 8], 2, 2, (0.0, 0.0, 2.0, 2.0)).is_none());
    }
}
