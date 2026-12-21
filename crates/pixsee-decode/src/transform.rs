//! Fast RGBA rotation, flipping, EXIF orientation normalization, and thumbnail downsampling.

use crate::DecodedThumbnail;
use pixsee_core::{Rotation, TransformState};

/// Apply interactive viewer rotation + flip to an RGBA buffer.
pub fn apply_transform_rgba(
    src: &[u8],
    w: u32,
    h: u32,
    transform: TransformState,
) -> (Vec<u8>, u32, u32) {
    if transform.is_identity() || w == 0 || h == 0 {
        return (src.to_vec(), w, h);
    }

    let (mut buf, mut cw, mut ch) = match transform.rotation {
        Rotation::Deg0 => (src.to_vec(), w, h),
        Rotation::Deg90 => rotate_90_cw(src, w, h),
        Rotation::Deg180 => rotate_180(src, w, h),
        Rotation::Deg270 => rotate_270_cw(src, w, h),
    };

    if transform.flip_h {
        buf = flip_horizontal(&buf, cw, ch);
    }
    if transform.flip_v {
        buf = flip_vertical(&buf, cw, ch);
    }
    let _ = (&mut cw, &mut ch);
    (buf, cw, ch)
}

/// Apply EXIF orientation codes 1..=8 to an RGBA buffer.
pub fn apply_exif_orientation(src: &[u8], w: u32, h: u32, orientation: u16) -> (Vec<u8>, u32, u32) {
    match orientation {
        2 => (flip_horizontal(src, w, h), w, h),
        3 => rotate_180(src, w, h),
        4 => (flip_vertical(src, w, h), w, h),
        5 => {
            let (r, nw, nh) = rotate_90_cw(src, w, h);
            (flip_horizontal(&r, nw, nh), nw, nh)
        }
        6 => rotate_90_cw(src, w, h),
        7 => {
            let (r, nw, nh) = rotate_270_cw(src, w, h);
            (flip_horizontal(&r, nw, nh), nw, nh)
        }
        8 => rotate_270_cw(src, w, h),
        _ => (src.to_vec(), w, h),
    }
}

fn rotate_90_cw(src: &[u8], w: u32, h: u32) -> (Vec<u8>, u32, u32) {
    let nw = h;
    let nh = w;
    let mut dst = vec![0u8; src.len()];
    let uw = w as usize;
    let uh = h as usize;
    let unw = nw as usize;
    for y in 0..uh {
        let dst_x = uh - 1 - y;
        for x in 0..uw {
            let s = (y * uw + x) * 4;
            let d = (x * unw + dst_x) * 4;
            dst[d..d + 4].copy_from_slice(&src[s..s + 4]);
        }
    }
    (dst, nw, nh)
}

fn rotate_270_cw(src: &[u8], w: u32, h: u32) -> (Vec<u8>, u32, u32) {
    let nw = h;
    let nh = w;
    let mut dst = vec![0u8; src.len()];
    let uw = w as usize;
    let uh = h as usize;
    let unw = nw as usize;
    for y in 0..uh {
        let dst_x = y;
        for x in 0..uw {
            let dst_y = uw - 1 - x;
            let s = (y * uw + x) * 4;
            let d = (dst_y * unw + dst_x) * 4;
            dst[d..d + 4].copy_from_slice(&src[s..s + 4]);
        }
    }
    (dst, nw, nh)
}

fn rotate_180(src: &[u8], w: u32, h: u32) -> (Vec<u8>, u32, u32) {
    let total = (w as usize) * (h as usize);
    let mut dst = vec![0u8; src.len()];
    for i in 0..total {
        let s = i * 4;
        let d = (total - 1 - i) * 4;
        dst[d..d + 4].copy_from_slice(&src[s..s + 4]);
    }
    (dst, w, h)
}

fn flip_horizontal(src: &[u8], w: u32, h: u32) -> Vec<u8> {
    let uw = w as usize;
    let uh = h as usize;
    let mut dst = vec![0u8; src.len()];
    for y in 0..uh {
        let row = y * uw;
        for x in 0..uw {
            let s = (row + x) * 4;
            let d = (row + (uw - 1 - x)) * 4;
            dst[d..d + 4].copy_from_slice(&src[s..s + 4]);
        }
    }
    dst
}

fn flip_vertical(src: &[u8], w: u32, h: u32) -> Vec<u8> {
    let row_bytes = (w as usize) * 4;
    let uh = h as usize;
    let mut dst = vec![0u8; src.len()];
    for y in 0..uh {
        let s = y * row_bytes;
        let d = (uh - 1 - y) * row_bytes;
        dst[d..d + row_bytes].copy_from_slice(&src[s..s + row_bytes]);
    }
    dst
}

/// Fast aspect-preserving bilinear thumbnail resize for filmstrip previews.
pub fn make_thumbnail(rgba: &[u8], w: u32, h: u32, max_w: u32, max_h: u32) -> DecodedThumbnail {
    if w == 0 || h == 0 || max_w == 0 || max_h == 0 {
        return DecodedThumbnail {
            width: 1,
            height: 1,
            rgba: vec![0, 0, 0, 0],
        };
    }
    let scale = (max_w as f32 / w as f32)
        .min(max_h as f32 / h as f32)
        .min(1.0);
    let tw = ((w as f32 * scale).round() as u32).max(1);
    let th = ((h as f32 * scale).round() as u32).max(1);

    if tw == w && th == h {
        return DecodedThumbnail {
            width: w,
            height: h,
            rgba: rgba.to_vec(),
        };
    }

    let Some(img) = image::RgbaImage::from_raw(w, h, rgba.to_vec()) else {
        return DecodedThumbnail {
            width: 1,
            height: 1,
            rgba: vec![0, 0, 0, 0],
        };
    };
    let resized = image::imageops::resize(&img, tw, th, image::imageops::FilterType::Triangle);
    DecodedThumbnail {
        width: tw,
        height: th,
        rgba: resized.into_raw(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_cw_rotations_return_to_original() {
        // 2x3 image with distinct pixels
        let src: Vec<u8> = (0u8..24).collect();
        let (r1, w1, h1) = apply_transform_rgba(
            &src,
            2,
            3,
            TransformState {
                rotation: Rotation::Deg90,
                ..Default::default()
            },
        );
        assert_eq!((w1, h1), (3, 2));
        let (r2, w2, h2) = apply_transform_rgba(
            &r1,
            w1,
            h1,
            TransformState {
                rotation: Rotation::Deg90,
                ..Default::default()
            },
        );
        assert_eq!((w2, h2), (2, 3));
        let (r4, w4, h4) = apply_transform_rgba(
            &r2,
            w2,
            h2,
            TransformState {
                rotation: Rotation::Deg180,
                ..Default::default()
            },
        );
        assert_eq!((w4, h4), (2, 3));
        assert_eq!(r4, src);
    }
}
