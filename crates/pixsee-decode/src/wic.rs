//! Windows Imaging Component (WIC) native decoder for HEIC / HEIF / AVIF and OS codecs.

use crate::{DecodedImage, RawDecodeStage, RgbaFrame};
use anyhow::{anyhow, Result};
use pixsee_core::ImageFormatKind;
use pixsee_exif::{ExifReport, Histogram};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows::core::PCWSTR;
use windows::Win32::Foundation::GENERIC_READ;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppRGBA, IWICBitmapDecoder,
    IWICFormatConverter, IWICImagingFactory, WICBitmapDitherTypeNone,
    WICBitmapPaletteTypeMedianCut, WICDecodeMetadataCacheOnLoad,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};

pub fn decode_wic(
    path: &Path,
    format: ImageFormatKind,
    exif: ExifReport,
) -> Result<DecodedImage> {
    unsafe {
        // Ignore RPC_E_CHANGED_MODE if COM is already initialized on this worker thread.
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);

        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
                .map_err(|e| anyhow!("Failed to initialize Windows Imaging Component: {e}"))?;

        let wide_path: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        let decoder: IWICBitmapDecoder = factory
            .CreateDecoderFromFilename(
                PCWSTR::from_raw(wide_path.as_ptr()),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnLoad,
            )
            .map_err(|e| {
                if format == ImageFormatKind::Heic {
                    anyhow!(
                        "HEIC decode failed ({e}). Please ensure Microsoft 'HEIF Image Extensions' is installed on Windows."
                    )
                } else {
                    anyhow!("Windows WIC failed to decode {}: {e}", path.display())
                }
            })?;

        let frame = decoder
            .GetFrame(0)
            .map_err(|e| anyhow!("WIC GetFrame failed: {e}"))?;

        let mut width = 0u32;
        let mut height = 0u32;
        frame
            .GetSize(&mut width, &mut height)
            .map_err(|e| anyhow!("WIC GetSize failed: {e}"))?;

        let converter: IWICFormatConverter = factory
            .CreateFormatConverter()
            .map_err(|e| anyhow!("WIC CreateFormatConverter failed: {e}"))?;

        converter
            .Initialize(
                &frame,
                &GUID_WICPixelFormat32bppRGBA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeMedianCut,
            )
            .map_err(|e| anyhow!("WIC format convert to RGBA failed: {e}"))?;

        let stride = width
            .checked_mul(4)
            .ok_or_else(|| anyhow!("Image dimensions overflow"))?;
        let buf_len = (stride as usize)
            .checked_mul(height as usize)
            .ok_or_else(|| anyhow!("Image buffer size overflow"))?;
        let mut rgba = vec![0u8; buf_len];

        converter
            .CopyPixels(std::ptr::null(), stride, &mut rgba)
            .map_err(|e| anyhow!("WIC CopyPixels failed: {e}"))?;

        Ok(DecodedImage {
            path: Some(path.to_path_buf()),
            format,
            width,
            height,
            frames: vec![RgbaFrame {
                width,
                height,
                rgba,
                delay_ms: 0,
            }],
            color_info: format!("{} · RGBA 8-bit (WIC)", format.short_badge()),
            exif,
            histogram: Histogram::default(),
            raw_stage: RawDecodeStage::NotRaw,
            svg_tree: None,
            svg_raster_scale: 1.0,
        })
    }
}
