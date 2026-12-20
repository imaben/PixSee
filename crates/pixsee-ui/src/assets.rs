//! Cherry-picked Lucide SVG icons only (no unused default catalog embedded).

use gpui::*;

gpui_kit_assets::icon_assets!(
    PixSeeLucideAssets,
    [
        Camera,
        ChevronDown,
        ChevronLeft,
        ChevronRight,
        ChevronUp,
        Clipboard,
        Copy,
        ExternalLink,
        FlipHorizontal2,
        Folder,
        FolderOpen,
        Grid2x2,
        Image,
        Images,
        Info,
        Keyboard,
        LoaderCircle,
        MapPin,
        Maximize2,
        Minimize2,
        Minus,
        Pause,
        Pin,
        PinOff,
        Play,
        RefreshCw,
        RotateCcw,
        RotateCw,
        Settings,
        SkipBack,
        SkipForward,
        Sparkles,
        Trash,
        X,
        ZoomIn,
        ZoomOut,
    ]
);

pub struct PixSeeAssets;

impl AssetSource for PixSeeAssets {
    fn load(&self, path: &str) -> Result<Option<std::borrow::Cow<'static, [u8]>>> {
        PixSeeLucideAssets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        PixSeeLucideAssets.list(path)
    }
}
