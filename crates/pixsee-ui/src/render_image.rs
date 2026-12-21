//! Fast RGBA -> GPUI `RenderImage` conversion (BGRA channel order expected by GPUI GPU textures).

use gpui::RenderImage;
use smallvec::SmallVec;
use std::sync::Arc;

/// Convert a straight-alpha RGBA pixel buffer into a GPU-ready `Arc<RenderImage>`.
pub fn rgba_to_render_image(rgba: &[u8], width: u32, height: u32) -> Option<Arc<RenderImage>> {
    if width == 0 || height == 0 {
        return None;
    }
    let expected = (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(4)?;
    if rgba.len() < expected {
        return None;
    }
    let mut bgra = Vec::with_capacity(expected);
    for px in rgba[..expected].as_chunks::<4>().0 {
        bgra.push(px[2]); // B
        bgra.push(px[1]); // G
        bgra.push(px[0]); // R
        bgra.push(px[3]); // A
    }
    let img = image::RgbaImage::from_raw(width, height, bgra)?;
    let frame = image::Frame::new(img);
    let mut frames = SmallVec::new();
    frames.push(frame);
    Some(Arc::new(RenderImage::new(frames)))
}
