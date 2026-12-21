//! Structured EXIF metadata extraction, GPS decoding, and RGBA histogram computation.

use exif::{Exif, In, Reader, Tag, Value};
use serde::{Deserialize, Serialize};
use std::io::Cursor;
use std::path::Path;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ExifSummary {
    pub camera: Option<String>,
    pub lens: Option<String>,
    pub focal_length: Option<String>,
    pub aperture: Option<String>,
    pub shutter_speed: Option<String>,
    pub iso: Option<String>,
    pub exposure_bias: Option<String>,
    pub date_taken: Option<String>,
    pub orientation: u16,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ExifDetails {
    pub metering_mode: Option<String>,
    pub exposure_program: Option<String>,
    pub white_balance: Option<String>,
    pub flash: Option<String>,
    pub color_space: Option<String>,
    pub software: Option<String>,
    pub artist: Option<String>,
    pub copyright: Option<String>,
    pub orientation_label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GpsInfo {
    pub latitude: f64,
    pub longitude: f64,
    pub latitude_dms: String,
    pub longitude_dms: String,
    pub altitude_m: Option<f64>,
    pub coords_decimal: String,
    pub maps_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExifTagEntry {
    pub group: String,
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ExifReport {
    pub has_exif: bool,
    pub summary: ExifSummary,
    pub details: ExifDetails,
    pub gps: Option<GpsInfo>,
    pub raw_tags: Vec<ExifTagEntry>,
}

impl ExifReport {
    pub fn empty() -> Self {
        Self {
            has_exif: false,
            summary: ExifSummary {
                orientation: 1,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    /// Format a crisp multi-line EXIF summary suitable for clipboard copy.
    pub fn format_copy_summary(&self) -> String {
        let mut lines = Vec::new();
        if let Some(ref cam) = self.summary.camera {
            lines.push(format!("Camera: {cam}"));
        }
        if let Some(ref lens) = self.summary.lens {
            lines.push(format!("Lens: {lens}"));
        }
        let exposure: Vec<&str> = [
            self.summary.focal_length.as_deref(),
            self.summary.aperture.as_deref(),
            self.summary.shutter_speed.as_deref(),
            self.summary.iso.as_deref(),
            self.summary.exposure_bias.as_deref(),
        ]
        .into_iter()
        .flatten()
        .collect();
        if !exposure.is_empty() {
            lines.push(format!("Exposure: {}", exposure.join(" · ")));
        }
        if let Some(ref dt) = self.summary.date_taken {
            lines.push(format!("Date Taken: {dt}"));
        }
        if let Some(ref sw) = self.details.software {
            lines.push(format!("Software: {sw}"));
        }
        if let Some(ref gps) = self.gps {
            lines.push(format!(
                "GPS: {} ({}, {})",
                gps.coords_decimal, gps.latitude_dms, gps.longitude_dms
            ));
            if let Some(alt) = gps.altitude_m {
                lines.push(format!("Altitude: {alt:.1} m"));
            }
        }
        lines.join("\n")
    }
}

/// 64-bin normalized luminance + RGB histogram.
#[derive(Debug, Clone)]
pub struct Histogram {
    pub bins: usize,
    pub luma: Vec<f32>,
    pub r: Vec<f32>,
    pub g: Vec<f32>,
    pub b: Vec<f32>,
}

impl Default for Histogram {
    fn default() -> Self {
        Self {
            bins: 64,
            luma: vec![0.0; 64],
            r: vec![0.0; 64],
            g: vec![0.0; 64],
            b: vec![0.0; 64],
        }
    }
}

impl Histogram {
    /// Compute a 64-bin RGB + Luma histogram from RGBA bytes (subsampled for speed on large images).
    pub fn from_rgba(rgba: &[u8], width: u32, height: u32) -> Self {
        const BINS: usize = 64;
        let pixel_count = (width as usize).saturating_mul(height as usize);
        if pixel_count == 0 || rgba.len() < pixel_count * 4 {
            return Self::default();
        }

        // Sample at most ~250k pixels so even 60MP photos finish in < 1ms.
        let stride = (pixel_count / 250_000).max(1);
        let mut r_cnt = [0u32; BINS];
        let mut g_cnt = [0u32; BINS];
        let mut b_cnt = [0u32; BINS];
        let mut l_cnt = [0u32; BINS];

        let mut i = 0usize;
        while i < pixel_count {
            let off = i * 4;
            let r = rgba[off] as usize;
            let g = rgba[off + 1] as usize;
            let b = rgba[off + 2] as usize;
            let a = rgba[off + 3];
            if a > 0 {
                let luma = ((r * 77 + g * 150 + b * 29) >> 8).min(255);
                r_cnt[r >> 2] += 1;
                g_cnt[g >> 2] += 1;
                b_cnt[b >> 2] += 1;
                l_cnt[luma >> 2] += 1;
            }
            i += stride;
        }

        let max_rgb = r_cnt
            .iter()
            .chain(g_cnt.iter())
            .chain(b_cnt.iter())
            .copied()
            .max()
            .unwrap_or(1)
            .max(1) as f32;
        let max_l = l_cnt.iter().copied().max().unwrap_or(1).max(1) as f32;

        Self {
            bins: BINS,
            luma: l_cnt.iter().map(|&c| c as f32 / max_l).collect(),
            r: r_cnt.iter().map(|&c| c as f32 / max_rgb).collect(),
            g: g_cnt.iter().map(|&c| c as f32 / max_rgb).collect(),
            b: b_cnt.iter().map(|&c| c as f32 / max_rgb).collect(),
        }
    }
}

pub fn read_exif_from_path(path: &Path) -> ExifReport {
    let Ok(file) = std::fs::File::open(path) else {
        return ExifReport::empty();
    };
    let mut buf = std::io::BufReader::new(file);
    if let Ok(exif) = Reader::new().read_from_container(&mut buf) {
        return build_report(&exif);
    }
    // Fallback for CR3 / unusual ISOBMFF / embedded TIFF-in-EXIF containers:
    // inspect the first 2 MiB for an `Exif\0\0` payload or embedded TIFF header.
    let Ok(bytes) = read_head_bytes(path, 2 * 1024 * 1024) else {
        return ExifReport::empty();
    };
    read_exif_from_bytes(&bytes)
}

pub fn read_exif_from_bytes(bytes: &[u8]) -> ExifReport {
    let mut cursor = Cursor::new(bytes);
    if let Ok(exif) = Reader::new().read_from_container(&mut cursor) {
        return build_report(&exif);
    }
    if let Some(raw_tiff) = find_embedded_exif_tiff(bytes) {
        if let Ok(exif) = Reader::new().read_raw(raw_tiff.to_vec()) {
            return build_report(&exif);
        }
    }
    ExifReport::empty()
}

fn read_head_bytes(path: &Path, max_len: usize) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let file = std::fs::File::open(path)?;
    let mut buf = Vec::new();
    file.take(max_len as u64).read_to_end(&mut buf)?;
    Ok(buf)
}

/// Locate an `Exif\0\0` marker followed by a TIFF header (`II*\0` or `MM\0*`).
fn find_embedded_exif_tiff(bytes: &[u8]) -> Option<&[u8]> {
    const MARKER: &[u8] = b"Exif\0\0";
    let mut pos = 0;
    while pos + MARKER.len() + 8 <= bytes.len() {
        if let Some(rel) = bytes[pos..].windows(MARKER.len()).position(|w| w == MARKER) {
            let tiff_start = pos + rel + MARKER.len();
            if tiff_start + 8 <= bytes.len() {
                let hdr = &bytes[tiff_start..tiff_start + 4];
                if hdr == b"II*\0" || hdr == b"MM\0*" {
                    let end = (tiff_start + 256 * 1024).min(bytes.len());
                    return Some(&bytes[tiff_start..end]);
                }
            }
            pos = tiff_start;
        } else {
            break;
        }
    }
    None
}

fn build_report(exif: &Exif) -> ExifReport {
    let make = get_str(exif, Tag::Make);
    let model = get_str(exif, Tag::Model);
    let camera = combine_make_model(make.as_deref(), model.as_deref());
    let lens = get_str(exif, Tag::LensModel).or_else(|| get_str(exif, Tag::LensSpecification));

    let focal = format_focal_length(exif);
    let aperture = format_aperture(exif);
    let shutter_speed = format_shutter(exif);
    let iso = get_u32(exif, Tag::PhotographicSensitivity)
        .or_else(|| get_u32(exif, Tag::ISOSpeed))
        .map(|v| format!("ISO {v}"));
    let exposure_bias = format_exposure_bias(exif);
    let date_taken = get_str(exif, Tag::DateTimeOriginal)
        .or_else(|| get_str(exif, Tag::DateTimeDigitized))
        .or_else(|| get_str(exif, Tag::DateTime));
    let orientation = get_u32(exif, Tag::Orientation)
        .map(|v| v.clamp(1, 8) as u16)
        .unwrap_or(1);

    let details = ExifDetails {
        metering_mode: get_display(exif, Tag::MeteringMode),
        exposure_program: get_display(exif, Tag::ExposureProgram),
        white_balance: get_display(exif, Tag::WhiteBalance),
        flash: get_display(exif, Tag::Flash),
        color_space: get_display(exif, Tag::ColorSpace),
        software: get_str(exif, Tag::Software),
        artist: get_str(exif, Tag::Artist),
        copyright: get_str(exif, Tag::Copyright),
        orientation_label: Some(orientation_description(orientation).to_string()),
    };

    let gps = extract_gps(exif);

    let mut raw_tags = Vec::new();
    for field in exif.fields() {
        let val = clean_display(&field.display_value().with_unit(exif).to_string());
        if val.is_empty() {
            continue;
        }
        let group = match field.ifd_num {
            In::PRIMARY => "IFD0".to_string(),
            In::THUMBNAIL => "IFD1".to_string(),
            other => format!("{other:?}"),
        };
        let name = format!("{}", field.tag);
        // Truncate overly huge maker-note blobs in raw listing
        let value = if val.len() > 240 {
            format!("{}… ({} chars)", &val[..240], val.len())
        } else {
            val
        };
        raw_tags.push(ExifTagEntry { group, name, value });
    }
    raw_tags.sort_by(|a, b| a.group.cmp(&b.group).then_with(|| a.name.cmp(&b.name)));

    ExifReport {
        has_exif: !raw_tags.is_empty(),
        summary: ExifSummary {
            camera,
            lens,
            focal_length: focal,
            aperture,
            shutter_speed,
            iso,
            exposure_bias,
            date_taken,
            orientation,
        },
        details,
        gps,
        raw_tags,
    }
}

fn get_field(exif: &Exif, tag: Tag) -> Option<&exif::Field> {
    exif.get_field(tag, In::PRIMARY)
        .or_else(|| exif.fields().find(|f| f.tag == tag))
}

fn get_str(exif: &Exif, tag: Tag) -> Option<String> {
    let f = get_field(exif, tag)?;
    let s = clean_display(&f.display_value().to_string());
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

fn get_display(exif: &Exif, tag: Tag) -> Option<String> {
    let f = get_field(exif, tag)?;
    let s = clean_display(&f.display_value().with_unit(exif).to_string());
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

fn get_u32(exif: &Exif, tag: Tag) -> Option<u32> {
    get_field(exif, tag)?.value.get_uint(0)
}

fn get_rational_f64(exif: &Exif, tag: Tag) -> Option<f64> {
    match &get_field(exif, tag)?.value {
        Value::Rational(v) if !v.is_empty() && v[0].denom != 0 => Some(v[0].to_f64()),
        Value::SRational(v) if !v.is_empty() && v[0].denom != 0 => Some(v[0].to_f64()),
        _ => None,
    }
}

fn clean_display(s: &str) -> String {
    s.trim()
        .trim_matches('"')
        .trim_matches('\0')
        .trim()
        .to_string()
}

fn combine_make_model(make: Option<&str>, model: Option<&str>) -> Option<String> {
    match (make, model) {
        (Some(mk), Some(md)) => {
            let mk_t = mk.trim();
            let md_t = md.trim();
            if md_t
                .to_ascii_lowercase()
                .starts_with(&mk_t.to_ascii_lowercase())
            {
                Some(md_t.to_string())
            } else {
                Some(format!("{mk_t} {md_t}"))
            }
        }
        (None, Some(md)) => Some(md.trim().to_string()),
        (Some(mk), None) => Some(mk.trim().to_string()),
        (None, None) => None,
    }
}

fn format_focal_length(exif: &Exif) -> Option<String> {
    let fl = get_rational_f64(exif, Tag::FocalLength)?;
    let fl_str = if (fl - fl.round()).abs() < 0.05 {
        format!("{:.0}mm", fl)
    } else {
        format!("{:.1}mm", fl)
    };
    if let Some(eq) = get_u32(exif, Tag::FocalLengthIn35mmFilm) {
        if eq > 0 && (eq as f64 - fl).abs() >= 1.0 {
            return Some(format!("{fl_str} ({eq}mm eq)"));
        }
    }
    Some(fl_str)
}

fn format_aperture(exif: &Exif) -> Option<String> {
    let fnum = get_rational_f64(exif, Tag::FNumber).or_else(|| {
        get_rational_f64(exif, Tag::ApertureValue).map(|apex| 2.0_f64.powf(apex / 2.0))
    })?;
    if fnum <= 0.0 {
        return None;
    }
    if (fnum - fnum.round()).abs() < 0.05 && fnum >= 10.0 {
        Some(format!("f/{:.0}", fnum))
    } else {
        Some(format!("f/{:.1}", fnum))
    }
}

fn format_shutter(exif: &Exif) -> Option<String> {
    let secs = get_rational_f64(exif, Tag::ExposureTime).or_else(|| {
        get_rational_f64(exif, Tag::ShutterSpeedValue).map(|apex| 2.0_f64.powf(-apex))
    })?;
    if secs <= 0.0 {
        return None;
    }
    if secs >= 1.0 {
        if (secs - secs.round()).abs() < 0.05 {
            Some(format!("{:.0}s", secs))
        } else {
            Some(format!("{:.1}s", secs))
        }
    } else {
        let denom = (1.0 / secs).round().max(1.0) as u64;
        Some(format!("1/{denom}s"))
    }
}

fn format_exposure_bias(exif: &Exif) -> Option<String> {
    let ev = get_rational_f64(exif, Tag::ExposureBiasValue)?;
    if ev.abs() < 0.01 {
        Some("0 EV".to_string())
    } else {
        Some(format!("{ev:+.1} EV"))
    }
}

fn extract_gps(exif: &Exif) -> Option<GpsInfo> {
    let lat_dms = extract_dms_triple(exif, Tag::GPSLatitude)?;
    let lon_dms = extract_dms_triple(exif, Tag::GPSLongitude)?;
    let lat_ref = get_str(exif, Tag::GPSLatitudeRef).unwrap_or_else(|| "N".into());
    let lon_ref = get_str(exif, Tag::GPSLongitudeRef).unwrap_or_else(|| "E".into());

    let mut lat = lat_dms.0 + lat_dms.1 / 60.0 + lat_dms.2 / 3600.0;
    let mut lon = lon_dms.0 + lon_dms.1 / 60.0 + lon_dms.2 / 3600.0;
    let lat_hemi = if lat_ref.starts_with('S') {
        lat = -lat.abs();
        'S'
    } else {
        'N'
    };
    let lon_hemi = if lon_ref.starts_with('W') {
        lon = -lon.abs();
        'W'
    } else {
        'E'
    };

    let altitude_m = get_rational_f64(exif, Tag::GPSAltitude).map(|alt| {
        let below = get_u32(exif, Tag::GPSAltitudeRef) == Some(1);
        if below {
            -alt
        } else {
            alt
        }
    });

    let latitude_dms = format!(
        "{:.0}°{:.0}'{:.1}\"{lat_hemi}",
        lat_dms.0, lat_dms.1, lat_dms.2
    );
    let longitude_dms = format!(
        "{:.0}°{:.0}'{:.1}\"{lon_hemi}",
        lon_dms.0, lon_dms.1, lon_dms.2
    );
    let coords_decimal = format!("{lat:.6}, {lon:.6}");
    let maps_url = format!(
        "https://www.openstreetmap.org/?mlat={lat:.6}&mlon={lon:.6}#map=16/{lat:.6}/{lon:.6}"
    );

    Some(GpsInfo {
        latitude: lat,
        longitude: lon,
        latitude_dms,
        longitude_dms,
        altitude_m,
        coords_decimal,
        maps_url,
    })
}

fn extract_dms_triple(exif: &Exif, tag: Tag) -> Option<(f64, f64, f64)> {
    if let Value::Rational(v) = &get_field(exif, tag)?.value {
        if v.len() >= 3 && v[0].denom != 0 && v[1].denom != 0 && v[2].denom != 0 {
            return Some((v[0].to_f64(), v[1].to_f64(), v[2].to_f64()));
        }
    }
    None
}

pub fn orientation_description(code: u16) -> &'static str {
    match code {
        1 => "Normal (0°)",
        2 => "Flipped Horizontal",
        3 => "Rotated 180°",
        4 => "Flipped Vertical",
        5 => "Transposed",
        6 => "Rotated 90° CW",
        7 => "Transverse",
        8 => "Rotated 90° CCW",
        _ => "Normal",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_histogram_from_rgba() {
        let mut rgba = Vec::with_capacity(4 * 4);
        // 2 dark pixels, 2 bright red pixels
        rgba.extend_from_slice(&[0, 0, 0, 255, 0, 0, 0, 255, 255, 0, 0, 255, 255, 0, 0, 255]);
        let h = Histogram::from_rgba(&rgba, 2, 2);
        assert_eq!(h.bins, 64);
        assert!((h.r[0] - 0.5).abs() < 1e-4);
        assert!((h.r[63] - 0.5).abs() < 1e-4);
        assert!((h.g[0] - 1.0).abs() < 1e-4);
    }

    #[test]
    fn combines_make_and_model_without_duplicating_brand() {
        assert_eq!(
            combine_make_model(Some("SONY"), Some("SONY ILCE-7M4")).as_deref(),
            Some("SONY ILCE-7M4")
        );
        assert_eq!(
            combine_make_model(Some("Canon"), Some("EOS R5")).as_deref(),
            Some("Canon EOS R5")
        );
    }
}
