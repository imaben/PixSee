//! Supported image format registry and magic-byte / extension detection.

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RawBrand {
    Canon,
    Nikon,
    Sony,
    Fujifilm,
    Dng,
    Olympus,
    Panasonic,
    Pentax,
    Samsung,
    Leica,
    Hasselblad,
    Other,
}

impl RawBrand {
    pub fn label(self) -> &'static str {
        match self {
            Self::Canon => "RAW (Canon)",
            Self::Nikon => "RAW (Nikon)",
            Self::Sony => "RAW (Sony)",
            Self::Fujifilm => "RAW (Fujifilm)",
            Self::Dng => "DNG RAW",
            Self::Olympus => "RAW (Olympus)",
            Self::Panasonic => "RAW (Panasonic)",
            Self::Pentax => "RAW (Pentax)",
            Self::Samsung => "RAW (Samsung)",
            Self::Leica => "RAW (Leica)",
            Self::Hasselblad => "RAW (Hasselblad)",
            Self::Other => "RAW",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ImageFormatKind {
    Png,
    Jpeg,
    Gif,
    Webp,
    Bmp,
    Ico,
    Tiff,
    Avif,
    Heic,
    Svg,
    Psd,
    Raw(RawBrand),
    Pnm,
    Tga,
    Qoi,
    Hdr,
    Exr,
    Dds,
    Unknown,
}

impl ImageFormatKind {
    pub fn from_extension(ext: &str) -> Self {
        match ext.to_ascii_lowercase().as_str() {
            "png" | "apng" => Self::Png,
            "jpg" | "jpeg" | "jpe" | "jfif" => Self::Jpeg,
            "gif" => Self::Gif,
            "webp" => Self::Webp,
            "bmp" | "dib" => Self::Bmp,
            "ico" | "cur" => Self::Ico,
            "tif" | "tiff" => Self::Tiff,
            "avif" => Self::Avif,
            "heic" | "heif" | "hif" => Self::Heic,
            "svg" | "svgz" => Self::Svg,
            "psd" | "psb" => Self::Psd,
            "cr2" | "cr3" | "crw" => Self::Raw(RawBrand::Canon),
            "nef" | "nrw" => Self::Raw(RawBrand::Nikon),
            "arw" | "srf" | "sr2" => Self::Raw(RawBrand::Sony),
            "raf" => Self::Raw(RawBrand::Fujifilm),
            "dng" => Self::Raw(RawBrand::Dng),
            "orf" => Self::Raw(RawBrand::Olympus),
            "rw2" => Self::Raw(RawBrand::Panasonic),
            "pef" => Self::Raw(RawBrand::Pentax),
            "srw" => Self::Raw(RawBrand::Samsung),
            "rwl" => Self::Raw(RawBrand::Leica),
            "3fr" | "fff" => Self::Raw(RawBrand::Hasselblad),
            "mrw" | "kdc" | "dcr" | "x3f" | "iiq" | "erf" | "mef" | "mos" => {
                Self::Raw(RawBrand::Other)
            }
            "pbm" | "pgm" | "ppm" | "pam" | "pnm" => Self::Pnm,
            "tga" => Self::Tga,
            "qoi" => Self::Qoi,
            "hdr" => Self::Hdr,
            "exr" => Self::Exr,
            "dds" => Self::Dds,
            _ => Self::Unknown,
        }
    }

    pub fn from_path(path: &Path) -> Self {
        path.extension()
            .and_then(|e| e.to_str())
            .map(Self::from_extension)
            .unwrap_or(Self::Unknown)
    }

    pub fn is_supported_path(path: &Path) -> bool {
        Self::from_path(path) != Self::Unknown
    }

    pub fn detect_from_bytes(bytes: &[u8], fallback_ext: Option<&str>) -> Self {
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Self::Png;
        }
        if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
            return Self::Jpeg;
        }
        if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
            return Self::Gif;
        }
        if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
            return Self::Webp;
        }
        if bytes.starts_with(b"8BPS") {
            return Self::Psd;
        }
        if bytes.starts_with(b"BM") {
            return Self::Bmp;
        }
        if bytes.starts_with(b"qoif") {
            return Self::Qoi;
        }
        if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
            let brand = &bytes[8..12];
            if matches!(brand, b"avif" | b"avis") {
                return Self::Avif;
            }
            if matches!(
                brand,
                b"heic" | b"heix" | b"hevc" | b"hevx" | b"mif1" | b"msf1" | b"heim" | b"heis"
            ) {
                return Self::Heic;
            }
            if brand == b"crx " {
                return Self::Raw(RawBrand::Canon);
            }
        }
        if bytes.starts_with(b"FUJIFILMCCD-RAW") {
            return Self::Raw(RawBrand::Fujifilm);
        }
        if let Some(ext) = fallback_ext {
            let ext_fmt = Self::from_extension(ext);
            if ext_fmt != Self::Unknown {
                return ext_fmt;
            }
        }
        if looks_like_svg(bytes) {
            return Self::Svg;
        }
        if bytes.len() >= 4 && (bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*")) {
            return Self::Tiff;
        }
        Self::Unknown
    }

    pub fn short_badge(self) -> &'static str {
        match self {
            Self::Png => "PNG",
            Self::Jpeg => "JPEG",
            Self::Gif => "GIF",
            Self::Webp => "WebP",
            Self::Bmp => "BMP",
            Self::Ico => "ICO",
            Self::Tiff => "TIFF",
            Self::Avif => "AVIF",
            Self::Heic => "HEIC",
            Self::Svg => "SVG",
            Self::Psd => "PSD",
            Self::Raw(RawBrand::Dng) => "DNG",
            Self::Raw(_) => "RAW",
            Self::Pnm => "PNM",
            Self::Tga => "TGA",
            Self::Qoi => "QOI",
            Self::Hdr => "HDR",
            Self::Exr => "EXR",
            Self::Dds => "DDS",
            Self::Unknown => "IMG",
        }
    }

    pub fn full_label(self) -> &'static str {
        match self {
            Self::Raw(brand) => brand.label(),
            _ => self.short_badge(),
        }
    }

    pub fn is_raw(self) -> bool {
        matches!(self, Self::Raw(_))
    }

    pub fn is_svg(self) -> bool {
        self == Self::Svg
    }

    pub fn is_psd(self) -> bool {
        self == Self::Psd
    }

    pub fn is_heic(self) -> bool {
        self == Self::Heic
    }

    pub fn supports_animation(self) -> bool {
        matches!(self, Self::Gif | Self::Webp | Self::Png)
    }

    /// All file extensions supported by PixSee (for native file open dialogs).
    pub const ALL_EXTENSIONS: &'static [&'static str] = &[
        "png", "apng", "jpg", "jpeg", "jpe", "jfif", "webp", "gif", "bmp", "ico", "tif", "tiff",
        "avif", "heic", "heif", "hif", "svg", "svgz", "psd", "cr2", "cr3", "nef", "nrw", "arw",
        "dng", "raf", "orf", "rw2", "pef", "srw", "rwl", "3fr", "mrw", "kdc", "dcr", "x3f", "iiq",
        "pbm", "pgm", "ppm", "tga", "qoi", "hdr", "exr", "dds",
    ];
}

fn looks_like_svg(bytes: &[u8]) -> bool {
    let probe = &bytes[..bytes.len().min(1024)];
    let Ok(s) = std::str::from_utf8(probe) else {
        return false;
    };
    let trimmed = s.trim_start_matches('\u{feff}').trim_start();
    trimmed.starts_with("<svg") || (trimmed.starts_with("<?xml") && trimmed.contains("<svg"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_standard_and_pro_extensions() {
        assert_eq!(ImageFormatKind::from_extension("PNG"), ImageFormatKind::Png);
        assert_eq!(
            ImageFormatKind::from_extension("heic"),
            ImageFormatKind::Heic
        );
        assert_eq!(ImageFormatKind::from_extension("SVG"), ImageFormatKind::Svg);
        assert_eq!(ImageFormatKind::from_extension("psd"), ImageFormatKind::Psd);
        assert_eq!(
            ImageFormatKind::from_extension("ARW"),
            ImageFormatKind::Raw(RawBrand::Sony)
        );
        assert_eq!(
            ImageFormatKind::from_extension("cr3"),
            ImageFormatKind::Raw(RawBrand::Canon)
        );
        assert_eq!(
            ImageFormatKind::from_extension("txt"),
            ImageFormatKind::Unknown
        );
    }

    #[test]
    fn detects_magic_headers() {
        assert_eq!(
            ImageFormatKind::detect_from_bytes(b"8BPS\x00\x01", None),
            ImageFormatKind::Psd
        );
        assert_eq!(
            ImageFormatKind::detect_from_bytes(b"\x00\x00\x00\x18ftypheic", None),
            ImageFormatKind::Heic
        );
        assert_eq!(
            ImageFormatKind::detect_from_bytes(
                b"<svg xmlns='http://www.w3.org/2000/svg'></svg>",
                None
            ),
            ImageFormatKind::Svg
        );
    }
}
