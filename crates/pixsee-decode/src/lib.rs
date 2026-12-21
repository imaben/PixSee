//! Multi-format image decoder, EXIF auto-orientation, SVG dynamic rasterizer,
//! two-stage Camera RAW pipeline, PSD/HEIC support, and memory-bounded LRU preloader.

pub mod cache;
pub mod psd_dec;
pub mod raw_dec;
pub mod standard;
pub mod svg;
pub mod transform;
#[cfg(windows)]
pub mod wic;

use anyhow::{Context, Result};
use pixsee_core::{ImageFormatKind, TransformState};
use pixsee_exif::{read_exif_from_path, ExifReport, Histogram};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub use cache::DecodeCache;
pub use svg::rasterize_svg_tree;
pub use transform::{apply_exif_orientation, apply_transform_rgba, make_thumbnail};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RawDecodeStage {
    NotRaw,
    EmbeddedPreview,
    FullRaw,
}

#[derive(Debug, Clone)]
pub struct RgbaFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub delay_ms: u32,
}

#[derive(Debug, Clone)]
pub struct DecodedThumbnail {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone)]
pub struct DecodedImage {
    pub path: Option<PathBuf>,
    pub format: ImageFormatKind,
    pub width: u32,
    pub height: u32,
    pub frames: Vec<RgbaFrame>,
    pub color_info: String,
    pub exif: ExifReport,
    pub histogram: Histogram,
    pub raw_stage: RawDecodeStage,
    pub svg_tree: Option<Arc<usvg::Tree>>,
    pub svg_raster_scale: f32,
}

impl std::fmt::Debug for DecodedImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DecodedImage")
            .field("path", &self.path)
            .field("format", &self.format)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("frames", &self.frames.len())
            .field("raw_stage", &self.raw_stage)
            .finish()
    }
}

impl DecodedImage {
    pub fn is_animated(&self) -> bool {
        self.frames.len() > 1
    }

    pub fn approx_bytes(&self) -> usize {
        self.frames.iter().map(|f| f.rgba.len()).sum::<usize>() + 4096
    }

    pub fn from_clipboard_rgba(width: u32, height: u32, rgba: Vec<u8>) -> Self {
        let histogram = Histogram::from_rgba(&rgba, width, height);
        Self {
            path: None,
            format: ImageFormatKind::Png,
            width,
            height,
            frames: vec![RgbaFrame {
                width,
                height,
                rgba,
                delay_ms: 0,
            }],
            color_info: "RGBA 8-bit (Clipboard)".to_string(),
            exif: ExifReport::empty(),
            histogram,
            raw_stage: RawDecodeStage::NotRaw,
            svg_tree: None,
            svg_raster_scale: 1.0,
        }
    }

    /// Re-rasterize an SVG at a sharper scale when zoomed in.
    pub fn with_svg_scale(&self, scale: f32) -> Option<Self> {
        let tree = self.svg_tree.as_ref()?;
        let frame = svg::rasterize_svg_tree(tree, scale, 4096).ok()?;
        let mut next = self.clone();
        next.svg_raster_scale = scale;
        next.frames = vec![frame];
        Some(next)
    }

    /// Produce transformed pixel buffers (cached by the UI when user rotates/flips).
    pub fn transform_frame(
        &self,
        frame_idx: usize,
        transform: TransformState,
    ) -> Option<RgbaFrame> {
        let frame = self.frames.get(frame_idx)?;
        if transform.is_identity() {
            return Some(frame.clone());
        }
        let (rgba, width, height) =
            transform::apply_transform_rgba(&frame.rgba, frame.width, frame.height, transform);
        Some(RgbaFrame {
            width,
            height,
            rgba,
            delay_ms: frame.delay_ms,
        })
    }
}

/// Decode an image file synchronously (designed to run on Tokio blocking threads).
///
/// For Camera RAW files:
/// - `full_raw = false`: extracts embedded preview JPEG in milliseconds (Stage 1).
/// - `full_raw = true`: performs full RAW sensor demosaicing (Stage 2).
pub fn decode_path(path: &Path, full_raw: bool) -> Result<DecodedImage> {
    let ext = path.extension().and_then(|e| e.to_str());
    let head = read_magic_prefix(path, 512)
        .with_context(|| format!("Failed to read {}", path.display()))?;
    let format = ImageFormatKind::detect_from_bytes(&head, ext);

    let exif = read_exif_from_path(path);
    let orientation = exif.summary.orientation;

    let mut decoded = match format {
        ImageFormatKind::Svg => svg::decode_svg(path, exif)?,
        ImageFormatKind::Psd => psd_dec::decode_psd(path, exif)?,
        ImageFormatKind::Raw(_) => raw_dec::decode_raw(path, format, exif, full_raw)?,
        ImageFormatKind::Heic | ImageFormatKind::Avif => decode_heic_or_avif(path, format, exif)?,
        _ => match standard::decode_standard(path, format, exif.clone()) {
            Ok(img) => img,
            Err(std_err) => {
                // Fallback to Windows WIC for exotic codecs installed on the host.
                #[cfg(windows)]
                {
                    wic::decode_wic(path, format, exif).map_err(|_| std_err)?
                }
                #[cfg(not(windows))]
                {
                    return Err(std_err);
                }
            }
        },
    };

    // Apply EXIF orientation for formats that do not already bake orientation into pixels.
    if orientation > 1 && !matches!(decoded.format, ImageFormatKind::Svg | ImageFormatKind::Psd) {
        for frame in &mut decoded.frames {
            let (rotated, nw, nh) = transform::apply_exif_orientation(
                &frame.rgba,
                frame.width,
                frame.height,
                orientation,
            );
            frame.rgba = rotated;
            frame.width = nw;
            frame.height = nh;
        }
        if let Some(first) = decoded.frames.first() {
            decoded.width = first.width;
            decoded.height = first.height;
        }
    }

    if let Some(first) = decoded.frames.first() {
        decoded.histogram = Histogram::from_rgba(&first.rgba, first.width, first.height);
    }
    decoded.path = Some(path.to_path_buf());
    Ok(decoded)
}

fn decode_heic_or_avif(
    path: &Path,
    format: ImageFormatKind,
    exif: ExifReport,
) -> Result<DecodedImage> {
    #[cfg(windows)]
    {
        wic::decode_wic(path, format, exif)
    }
    #[cfg(not(windows))]
    {
        standard::decode_standard(path, format, exif)
    }
}

fn read_magic_prefix(path: &Path, max_len: usize) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let file = std::fs::File::open(path)?;
    let mut buf = Vec::with_capacity(max_len);
    file.take(max_len as u64).read_to_end(&mut buf)?;
    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgba};

    #[test]
    fn decodes_png_svg_animated_gif_and_caches() {
        let dir = std::env::temp_dir().join(format!("pixsee_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);

        // 1. PNG decode + histogram + thumbnail
        let png_path = dir.join("sample.png");
        let img_buf: ImageBuffer<Rgba<u8>, Vec<u8>> =
            ImageBuffer::from_fn(32, 16, |x, _| Rgba([x as u8 * 8, 120, 200, 255]));
        img_buf.save(&png_path).unwrap();

        let cache = DecodeCache::new(32 * 1024 * 1024);
        let decoded = cache.load_or_decode(&png_path, false).unwrap();
        assert_eq!(decoded.format, ImageFormatKind::Png);
        assert_eq!((decoded.width, decoded.height), (32, 16));
        assert!(!decoded.is_animated());
        assert!(cache.get_cached(&png_path, false).is_some());
        assert!(cache.get_thumb(&png_path).is_some());

        // 2. SVG vector decode + dynamic sharp re-rasterization
        let svg_path = dir.join("vector.svg");
        std::fs::write(
            &svg_path,
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"><rect width="100" height="50" fill="#0a84ff"/></svg>"##,
        )
        .unwrap();
        let svg_img = decode_path(&svg_path, false).unwrap();
        assert_eq!(svg_img.format, ImageFormatKind::Svg);
        assert_eq!((svg_img.width, svg_img.height), (100, 50));
        assert!(svg_img.svg_tree.is_some());
        let zoomed_svg = svg_img.with_svg_scale(4.0).unwrap();
        assert_eq!(zoomed_svg.frames[0].width, 400);
        assert_eq!(zoomed_svg.frames[0].height, 200);

        // 3. Multi-frame animated GIF decode
        let gif_path = dir.join("anim.gif");
        {
            let file = std::fs::File::create(&gif_path).unwrap();
            let mut enc = image::codecs::gif::GifEncoder::new(file);
            let f1 = image::Frame::from_parts(
                ImageBuffer::from_pixel(8, 8, Rgba([255, 0, 0, 255])),
                0,
                0,
                image::Delay::from_numer_denom_ms(50, 1),
            );
            let f2 = image::Frame::from_parts(
                ImageBuffer::from_pixel(8, 8, Rgba([0, 255, 0, 255])),
                0,
                0,
                image::Delay::from_numer_denom_ms(80, 1),
            );
            enc.encode_frames([f1, f2]).unwrap();
        }
        let gif_img = decode_path(&gif_path, false).unwrap();
        assert_eq!(gif_img.format, ImageFormatKind::Gif);
        assert!(gif_img.is_animated());
        assert_eq!(gif_img.frames.len(), 2);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
