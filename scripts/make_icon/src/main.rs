//! One-shot helper: strip white canvas → transparent PNG + multi-size ICO.

use image::{DynamicImage, ImageBuffer, Rgba, RgbaImage, imageops};
use std::collections::VecDeque;
use std::env;
use std::path::PathBuf;

fn main() {
    let mut args = env::args().skip(1);
    let input = PathBuf::from(args.next().expect("usage: make_icon <input.jpg> <out_dir>"));
    let out_dir = PathBuf::from(args.next().expect("usage: make_icon <input.jpg> <out_dir>"));

    let src = image::open(&input).expect("open input").to_rgba8();
    let (w, h) = src.dimensions();
    let mut img = src;

    // Flood-fill near-white canvas from the four corners → fully transparent.
    flood_transparent(&mut img, 0, 0);
    flood_transparent(&mut img, w - 1, 0);
    flood_transparent(&mut img, 0, h - 1);
    flood_transparent(&mut img, w - 1, h - 1);

    // Soften residual halo along the transparent/opaque boundary.
    soften_edge(&mut img, 2);

    // Tight crop to opaque content with a tiny transparent margin.
    let cropped = tight_crop(&img, 4);
    let master = DynamicImage::ImageRgba8(cropped);

    std::fs::create_dir_all(&out_dir).expect("create out dir");

    let png_path = out_dir.join("pixsee.png");
    master
        .resize(512, 512, imageops::FilterType::Lanczos3)
        .save(&png_path)
        .expect("save png");

    // Multi-resolution ICO for Windows packaging / explorer.
    let sizes = [16u32, 24, 32, 48, 64, 128, 256];
    let mut icon_images = Vec::new();
    for size in sizes {
        let resized = master.resize(size, size, imageops::FilterType::Lanczos3);
        icon_images.push(resized);
    }
    let ico_path = out_dir.join("pixsee.ico");
    save_ico(&icon_images, &ico_path);

    let verify = image::open(&png_path).expect("reopen png").to_rgba8();
    let (vw, vh) = verify.dimensions();
    let corners = [
        verify.get_pixel(0, 0).0,
        verify.get_pixel(vw - 1, 0).0,
        verify.get_pixel(0, vh - 1).0,
        verify.get_pixel(vw - 1, vh - 1).0,
    ];
    let (mut transparent, mut opaque) = (0u64, 0u64);
    for p in verify.pixels() {
        if p[3] == 0 {
            transparent += 1;
        } else {
            opaque += 1;
        }
    }
    println!("wrote {} and {}", png_path.display(), ico_path.display());
    println!(
        "verify corners alpha={:?} transparent={} opaque={}",
        corners.map(|c| c[3]),
        transparent,
        opaque
    );
}

fn is_canvas(px: Rgba<u8>) -> bool {
    // Near-white JPEG canvas (ignore already-transparent).
    px[3] > 8 && px[0] >= 235 && px[1] >= 235 && px[2] >= 235
}

fn flood_transparent(img: &mut RgbaImage, sx: u32, sy: u32) {
    let (w, h) = img.dimensions();
    if !is_canvas(*img.get_pixel(sx, sy)) {
        return;
    }
    let mut q = VecDeque::new();
    q.push_back((sx, sy));
    img.put_pixel(sx, sy, Rgba([0, 0, 0, 0]));

    while let Some((x, y)) = q.pop_front() {
        for (nx, ny) in [
            (x.wrapping_sub(1), y),
            (x + 1, y),
            (x, y.wrapping_sub(1)),
            (x, y + 1),
        ] {
            if nx >= w || ny >= h {
                continue;
            }
            let p = *img.get_pixel(nx, ny);
            if is_canvas(p) {
                img.put_pixel(nx, ny, Rgba([0, 0, 0, 0]));
                q.push_back((nx, ny));
            }
        }
    }
}

fn soften_edge(img: &mut RgbaImage, radius: i32) {
    let (w, h) = img.dimensions();
    let clone = img.clone();
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let p = *clone.get_pixel(x as u32, y as u32);
            if p[3] == 0 {
                continue;
            }
            // If any neighbor in radius is transparent canvas-adjacent, feather a bit.
            let mut near_clear = false;
            'scan: for dy in -radius..=radius {
                for dx in -radius..=radius {
                    let nx = x + dx;
                    let ny = y + dy;
                    if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                        continue;
                    }
                    if clone.get_pixel(nx as u32, ny as u32)[3] == 0 {
                        near_clear = true;
                        break 'scan;
                    }
                }
            }
            if near_clear && p[0] > 200 && p[1] > 200 && p[2] > 200 {
                // Kill leftover pale fringe.
                img.put_pixel(x as u32, y as u32, Rgba([0, 0, 0, 0]));
            }
        }
    }
}

fn tight_crop(img: &RgbaImage, pad: u32) -> RgbaImage {
    let (w, h) = img.dimensions();
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    for (x, y, p) in img.enumerate_pixels() {
        if p[3] > 8 {
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
    }
    if max_x < min_x {
        return img.clone();
    }
    let left = min_x.saturating_sub(pad);
    let top = min_y.saturating_sub(pad);
    let right = (max_x + pad + 1).min(w);
    let bottom = (max_y + pad + 1).min(h);
    let cw = right - left;
    let ch = bottom - top;
    // Square canvas so packagers keep proportions.
    let side = cw.max(ch);
    let mut out: RgbaImage = ImageBuffer::from_pixel(side, side, Rgba([0, 0, 0, 0]));
    let ox = (side - cw) / 2;
    let oy = (side - ch) / 2;
    for y in 0..ch {
        for x in 0..cw {
            out.put_pixel(ox + x, oy + y, *img.get_pixel(left + x, top + y));
        }
    }
    out
}

fn save_ico(images: &[DynamicImage], path: &PathBuf) {
    let icon_dir = image::codecs::ico::IcoEncoder::new(std::fs::File::create(path).unwrap());
    let frames: Vec<_> = images
        .iter()
        .map(|img| {
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            image::codecs::ico::IcoFrame::as_png(rgba.as_raw(), w, h, image::ExtendedColorType::Rgba8)
                .expect("ico frame")
        })
        .collect();
    icon_dir.encode_images(&frames).expect("encode ico");
}
