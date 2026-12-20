//! Lossless vector SVG parsing and dynamic-scale rasterization via `usvg` + `resvg`.

use crate::{DecodedImage, RawDecodeStage, RgbaFrame};
use anyhow::{anyhow, Context, Result};
use pixsee_core::ImageFormatKind;
use pixsee_exif::{ExifReport, Histogram};
use std::path::Path;
use std::sync::Arc;

pub fn decode_svg(path: &Path, exif: ExifReport) -> Result<DecodedImage> {
    let data = std::fs::read(path).with_context(|| format!("Failed to read SVG {}", path.display()))?;
    let mut opts = usvg::Options::default();
    opts.resources_dir = path.parent().map(Path::to_path_buf);
    opts.fontdb_mut().load_system_fonts();

    let tree = usvg::Tree::from_data(&data, &opts)
        .map_err(|e| anyhow!("SVG parse failed: {e}"))?;
    let size = tree.size();
    let base_w = size.width().ceil().max(1.0) as u32;
    let base_h = size.height().ceil().max(1.0) as u32;

    // Initial render at a crisp 2x (up to 2048px) so even small icons look razor sharp.
    let initial_scale = if base_w.max(base_h) < 512 { 2.0 } else { 1.0 };
    let frame = rasterize_svg_tree(&tree, initial_scale, 2560)?;

    Ok(DecodedImage {
        path: Some(path.to_path_buf()),
        format: ImageFormatKind::Svg,
        width: base_w,
        height: base_h,
        frames: vec![frame],
        color_info: format!("Vector SVG ({base_w}×{base_h})"),
        exif,
        histogram: Histogram::default(),
        raw_stage: RawDecodeStage::NotRaw,
        svg_tree: Some(Arc::new(tree)),
        svg_raster_scale: initial_scale,
    })
}

pub fn rasterize_svg_tree(tree: &usvg::Tree, scale: f32, max_dim: u32) -> Result<RgbaFrame> {
    let size = tree.size();
    let sw = size.width().max(1.0);
    let sh = size.height().max(1.0);

    let clamped_scale = scale
        .clamp(0.25, 16.0)
        .min(max_dim as f32 / sw)
        .min(max_dim as f32 / sh);

    let pw = ((sw * clamped_scale).ceil() as u32).clamp(1, max_dim);
    let ph = ((sh * clamped_scale).ceil() as u32).clamp(1, max_dim);

    let mut pixmap = tiny_skia::Pixmap::new(pw, ph)
        .ok_or_else(|| anyhow!("Failed to allocate {pw}×{ph} SVG pixmap"))?;

    let sx = pw as f32 / sw;
    let sy = ph as f32 / sh;
    let transform = tiny_skia::Transform::from_scale(sx, sy);
    resvg::render(tree, transform, &mut pixmap.as_mut());

    // Convert premultiplied RGBA -> straight RGBA for consistent downstream handling.
    let mut rgba = pixmap.take();
    for px in rgba.as_chunks_mut::<4>().0 {
        let a = px[3] as u32;
        if a > 0 && a < 255 {
            px[0] = ((px[0] as u32 * 255) / a).min(255) as u8;
            px[1] = ((px[1] as u32 * 255) / a).min(255) as u8;
            px[2] = ((px[2] as u32 * 255) / a).min(255) as u8;
        }
    }

    Ok(RgbaFrame {
        width: pw,
        height: ph,
        rgba,
        delay_ms: 0,
    })
}
