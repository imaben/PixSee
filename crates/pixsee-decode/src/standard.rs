//! Standard raster & animated (GIF / WebP / APNG) decoding via `image`.

use crate::{DecodedImage, RawDecodeStage, RgbaFrame};
use anyhow::{Context, Result};
use image::codecs::gif::GifDecoder;
use image::codecs::png::PngDecoder;
use image::codecs::webp::WebPDecoder;
use image::{AnimationDecoder, ImageReader, Limits};
use pixsee_core::ImageFormatKind;
use pixsee_exif::{ExifReport, Histogram};
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

pub fn decode_standard(
    path: &Path,
    format: ImageFormatKind,
    exif: ExifReport,
) -> Result<DecodedImage> {
    if format == ImageFormatKind::Gif {
        if let Ok(img) = decode_gif(path, exif.clone()) {
            return Ok(img);
        }
    }
    if format == ImageFormatKind::Webp {
        if let Ok(Some(img)) = decode_animated_webp(path, exif.clone()) {
            return Ok(img);
        }
    }
    if format == ImageFormatKind::Png {
        if let Ok(Some(img)) = decode_apng(path, exif.clone()) {
            return Ok(img);
        }
    }

    let mut reader = ImageReader::open(path)
        .with_context(|| format!("Cannot open {}", path.display()))?
        .with_guessed_format()
        .with_context(|| format!("Cannot detect format for {}", path.display()))?;
    reader.limits(Limits::no_limits());

    let dynamic = reader
        .decode()
        .with_context(|| format!("Cannot decode {}", path.display()))?;
    let color_info = describe_color_type(dynamic.color());
    let rgba_img = dynamic.into_rgba8();
    let (width, height) = rgba_img.dimensions();

    Ok(DecodedImage {
        path: Some(path.to_path_buf()),
        format,
        width,
        height,
        frames: vec![RgbaFrame {
            width,
            height,
            rgba: rgba_img.into_raw(),
            delay_ms: 0,
        }],
        color_info,
        exif,
        histogram: Histogram::default(),
        raw_stage: RawDecodeStage::NotRaw,
        svg_tree: None,
        svg_raster_scale: 1.0,
    })
}

fn decode_gif(path: &Path, exif: ExifReport) -> Result<DecodedImage> {
    let file = BufReader::new(File::open(path)?);
    let decoder = GifDecoder::new(file)?;
    let frames = collect_animation_frames(decoder.into_frames())?;
    let first = frames.first().context("GIF has no frames")?;
    let (width, height) = (first.width, first.height);
    let color_info = if frames.len() > 1 {
        format!("GIF · {} frames", frames.len())
    } else {
        "GIF · Indexed 8-bit".to_string()
    };
    Ok(DecodedImage {
        path: Some(path.to_path_buf()),
        format: ImageFormatKind::Gif,
        width,
        height,
        frames,
        color_info,
        exif,
        histogram: Histogram::default(),
        raw_stage: RawDecodeStage::NotRaw,
        svg_tree: None,
        svg_raster_scale: 1.0,
    })
}

fn decode_animated_webp(path: &Path, exif: ExifReport) -> Result<Option<DecodedImage>> {
    let file = BufReader::new(File::open(path)?);
    let decoder = WebPDecoder::new(file)?;
    if !decoder.has_animation() {
        return Ok(None);
    }
    let frames = collect_animation_frames(decoder.into_frames())?;
    let first = frames.first().context("Animated WebP has no frames")?;
    let (width, height) = (first.width, first.height);
    let color_info = format!("WebP · {} frames", frames.len());
    Ok(Some(DecodedImage {
        path: Some(path.to_path_buf()),
        format: ImageFormatKind::Webp,
        width,
        height,
        frames,
        color_info,
        exif,
        histogram: Histogram::default(),
        raw_stage: RawDecodeStage::NotRaw,
        svg_tree: None,
        svg_raster_scale: 1.0,
    }))
}

fn decode_apng(path: &Path, exif: ExifReport) -> Result<Option<DecodedImage>> {
    let file = BufReader::new(File::open(path)?);
    let decoder = PngDecoder::new(file)?;
    if !decoder.is_apng()? {
        return Ok(None);
    }
    let apng = decoder.apng()?;
    let frames = collect_animation_frames(apng.into_frames())?;
    if frames.len() <= 1 {
        return Ok(None);
    }
    let first = frames.first().context("APNG has no frames")?;
    let (width, height) = (first.width, first.height);
    let color_info = format!("APNG · {} frames", frames.len());
    Ok(Some(DecodedImage {
        path: Some(path.to_path_buf()),
        format: ImageFormatKind::Png,
        width,
        height,
        frames,
        color_info,
        exif,
        histogram: Histogram::default(),
        raw_stage: RawDecodeStage::NotRaw,
        svg_tree: None,
        svg_raster_scale: 1.0,
    }))
}

fn collect_animation_frames(frames: image::Frames<'_>) -> Result<Vec<RgbaFrame>> {
    let mut out = Vec::new();
    // Cap absurdly huge animations at 600 frames to keep memory bounded.
    for frame_res in frames.take(600) {
        let frame = frame_res?;
        let (num, den) = frame.delay().numer_denom_ms();
        let delay_ms = if den == 0 {
            100
        } else {
            let ms = (num as f64 / den as f64).round() as u32;
            if ms < 16 {
                100
            } else {
                ms
            }
        };
        let buf = frame.into_buffer();
        let (width, height) = buf.dimensions();
        out.push(RgbaFrame {
            width,
            height,
            rgba: buf.into_raw(),
            delay_ms,
        });
    }
    Ok(out)
}

fn describe_color_type(ct: image::ColorType) -> String {
    match ct {
        image::ColorType::L8 => "Grayscale 8-bit",
        image::ColorType::La8 => "Grayscale+Alpha 8-bit",
        image::ColorType::Rgb8 => "RGB 8-bit",
        image::ColorType::Rgba8 => "RGBA 8-bit",
        image::ColorType::L16 => "Grayscale 16-bit",
        image::ColorType::La16 => "Grayscale+Alpha 16-bit",
        image::ColorType::Rgb16 => "RGB 16-bit",
        image::ColorType::Rgba16 => "RGBA 16-bit",
        image::ColorType::Rgb32F => "RGB 32-bit Float",
        image::ColorType::Rgba32F => "RGBA 32-bit Float",
        _ => "RGBA",
    }
    .to_string()
}
