//! PixSee GPUI desktop shell — minimalist, silky-smooth native image viewer.

pub mod assets;
pub mod exif_panel;
pub mod filmstrip;
pub mod hud;
pub mod i18n;
pub mod modals;
pub mod platform;
pub mod render_image;
pub mod runtime;
pub mod shortcuts;
pub mod theme;
pub mod updater_watch;
pub mod viewer;
pub mod watcher;

pub use viewer::run_gui;
