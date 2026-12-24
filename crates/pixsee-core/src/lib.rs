//! Core data models, format detection, gallery indexing, and viewport math for PixSee.

pub mod format;
pub mod format_util;
pub mod gallery;
pub mod viewport;

pub use format::{ImageFormatKind, RawBrand};
pub use format_util::{format_bytes, format_megapixels, format_zoom_percent};
pub use gallery::{Gallery, ImageEntry, SortDirection, SortField, SortOrder};
pub use viewport::{
    pinch_zoom_factor, FitMode, ImageRect, Rotation, SmoothViewportMotion, TransformState,
    ViewportState,
};
