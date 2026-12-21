//! Adobe Photoshop PSD composite preview decoder via pure-Rust `psd`.

use crate::{DecodedImage, RawDecodeStage, RgbaFrame};
use anyhow::{anyhow, Context, Result};
use pixsee_core::ImageFormatKind;
use pixsee_exif::{ExifReport, Histogram};
use psd::Psd;
use std::path::Path;

pub fn decode_psd(path: &Path, exif: ExifReport) -> Result<DecodedImage> {
    let bytes =
        std::fs::read(path).with_context(|| format!("Failed to read PSD {}", path.display()))?;
    let psd = Psd::from_bytes(&bytes).map_err(|e| anyhow!("PSD parse failed: {e}"))?;

    let width = psd.width();
    let height = psd.height();
    let rgba = psd.rgba();
    let layers = psd.layers().len();
    let color_mode = format!("{:?}", psd.color_mode());
    let depth = format!("{:?}", psd.depth());

    Ok(DecodedImage {
        path: Some(path.to_path_buf()),
        format: ImageFormatKind::Psd,
        width,
        height,
        frames: vec![RgbaFrame {
            width,
            height,
            rgba,
            delay_ms: 0,
        }],
        color_info: format!("PSD · {color_mode} {depth} · {layers} layers"),
        exif,
        histogram: Histogram::default(),
        raw_stage: RawDecodeStage::NotRaw,
        svg_tree: None,
        svg_raster_scale: 1.0,
    })
}
