//! Two-stage Camera RAW decoder (`rawler`):
//! - Stage 1 (`full_raw = false`): millisecond embedded preview JPEG extraction.
//! - Stage 2 (`full_raw = true`): full sensor demosaicing + sRGB development.

use crate::{DecodedImage, RawDecodeStage, RgbaFrame};
use anyhow::{anyhow, Context, Result};
use image::{DynamicImage, Limits};
use pixsee_core::ImageFormatKind;
use pixsee_exif::{ExifReport, Histogram};
use rawler::decoders::RawDecodeParams;
use rawler::imgop::develop::RawDevelop;
use rawler::rawsource::RawSource;
use std::path::Path;

pub fn decode_raw(
    path: &Path,
    format: ImageFormatKind,
    exif: ExifReport,
    full_raw: bool,
) -> Result<DecodedImage> {
    if !full_raw {
        // Stage 1: try rawler's embedded full/preview image first (super fast).
        if let Ok(img) = extract_embedded_preview(path) {
            let rgba = img.into_rgba8();
            let (width, height) = rgba.dimensions();
            return Ok(DecodedImage {
                path: Some(path.to_path_buf()),
                format,
                width,
                height,
                frames: vec![RgbaFrame {
                    width,
                    height,
                    rgba: rgba.into_raw(),
                    delay_ms: 0,
                }],
                color_info: format!("{} · Embedded Preview", format.full_label()),
                exif,
                histogram: Histogram::default(),
                raw_stage: RawDecodeStage::EmbeddedPreview,
                svg_tree: None,
                svg_raster_scale: 1.0,
            });
        }
    }

    // Stage 2: Full RAW demosaic development.
    let raw_image = rawler::decode_file(path)
        .map_err(|e| anyhow!("RAW decode failed for {}: {e}", path.display()))?;
    let developer = RawDevelop::default();
    let developed = developer
        .develop_intermediate(&raw_image)
        .map_err(|e| anyhow!("RAW develop failed: {e}"))?;
    let dyn_img = developed
        .to_dynamic_image()
        .ok_or_else(|| anyhow!("Failed to convert developed RAW to RGB image"))?;
    let rgba = dyn_img.into_rgba8();
    let (width, height) = rgba.dimensions();

    Ok(DecodedImage {
        path: Some(path.to_path_buf()),
        format,
        width,
        height,
        frames: vec![RgbaFrame {
            width,
            height,
            rgba: rgba.into_raw(),
            delay_ms: 0,
        }],
        color_info: format!("{} · Full Sensor RAW", format.full_label()),
        exif,
        histogram: Histogram::default(),
        raw_stage: RawDecodeStage::FullRaw,
        svg_tree: None,
        svg_raster_scale: 1.0,
    })
}

fn extract_embedded_preview(path: &Path) -> Result<DynamicImage> {
    let raw_source = RawSource::new(path).map_err(|e| anyhow!("RawSource failed: {e}"))?;
    if let Ok(decoder) = rawler::get_decoder(&raw_source) {
        let params = RawDecodeParams::default();
        if let Ok(Some(img)) = decoder.full_image(&raw_source, &params) {
            return Ok(img);
        }
        if let Ok(Some(img)) = decoder.preview_image(&raw_source, &params) {
            return Ok(img);
        }
        if let Ok(Some(img)) = decoder.thumbnail_image(&raw_source, &params) {
            return Ok(img);
        }
    }

    // Fallback: scan for the largest embedded JPEG inside the RAW container.
    let bytes = std::fs::read(path).with_context(|| format!("Read RAW {}", path.display()))?;
    let jpeg_slice = find_largest_embedded_jpeg(&bytes)
        .ok_or_else(|| anyhow!("No embedded JPEG preview found"))?;
    let mut reader = image::ImageReader::new(std::io::Cursor::new(jpeg_slice));
    reader.set_format(image::ImageFormat::Jpeg);
    reader.limits(Limits::no_limits());
    reader.decode().context("Decode embedded RAW preview JPEG")
}

fn find_largest_embedded_jpeg(data: &[u8]) -> Option<&[u8]> {
    let mut best: Option<&[u8]> = None;
    let mut i = 0;
    while i + 4 < data.len() {
        if data[i] == 0xFF && data[i + 1] == 0xD8 && data[i + 2] == 0xFF {
            let start = i;
            // Find matching EOI (0xFF 0xD9) within a reasonable bound (up to 16 MiB).
            let search_end = (start + 16 * 1024 * 1024).min(data.len());
            let mut j = start + 3;
            let mut found_end = None;
            while j + 1 < search_end {
                if data[j] == 0xFF && data[j + 1] == 0xD9 {
                    found_end = Some(j + 2);
                    // Keep scanning only if tiny thumbnail (< 32 KiB)
                    if j + 2 - start > 32 * 1024 {
                        break;
                    }
                }
                j += 1;
            }
            if let Some(end) = found_end {
                let candidate = &data[start..end];
                if candidate.len() >= 8 * 1024
                    && best.is_none_or(|b| candidate.len() > b.len())
                {
                    best = Some(candidate);
                }
                i = end;
                continue;
            }
        }
        i += 1;
    }
    best
}
