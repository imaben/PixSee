//! Human-friendly numeric and byte-size formatting helpers.

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;

    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.2} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

pub fn format_megapixels(width: u32, height: u32) -> String {
    let mp = (width as f64 * height as f64) / 1_000_000.0;
    if mp >= 10.0 {
        format!("{mp:.1} MP")
    } else if mp >= 0.1 {
        format!("{mp:.2} MP")
    } else {
        format!("{} px", width as u64 * height as u64)
    }
}

pub fn format_zoom_percent(zoom: f32) -> String {
    let pct = (zoom * 100.0).round() as i32;
    format!("{pct}%")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_sizes_and_mp() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2.0 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.00 MB");
        assert_eq!(format_megapixels(6000, 4000), "24.0 MP");
        assert_eq!(format_zoom_percent(1.0), "100%");
    }
}
