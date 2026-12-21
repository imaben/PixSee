//! PixSee pure-GPUI desktop shell — minimalist, silky-smooth, ultra-lightweight native image viewer.

pub mod assets;
pub mod default_opener;
pub mod exif_panel;
pub mod filmstrip;
pub mod hud;
pub mod i18n;
pub mod modals;
pub mod platform;
pub mod render_image;
pub mod rotate_anim;
pub mod runtime;
pub mod shortcuts;
pub mod single_instance;
pub mod theme;
pub mod ui;
pub mod updater_watch;
pub mod viewer;
pub mod watcher;

pub use viewer::run_gui;
