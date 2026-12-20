//! Bundled Lucide vector icon assets for PixSee (matching Ace's gpui-kit asset pattern).

use gpui_kit::*;

gpui_kit::assets::icon_assets!(
    PixSeeLucideAssets,
    [
        ArrowUpDown,
        Camera,
        Check,
        ChevronDown,
        ChevronLeft,
        ChevronRight,
        ChevronUp,
        Clipboard,
        Copy,
        ExternalLink,
        FlipHorizontal2,
        FlipVertical2,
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
        Monitor,
        Moon,
        Pause,
        Pencil,
        Pin,
        PinOff,
        Play,
        Plus,
        RefreshCw,
        RotateCcw,
        RotateCw,
        Search,
        Settings,
        SkipBack,
        SkipForward,
        Sparkles,
        Sun,
        Trash,
        X,
        ZoomIn,
        ZoomOut,
    ]
);

pub struct PixSeeAssets;

impl AssetSource for PixSeeAssets {
    fn load(&self, path: &str) -> Result<Option<std::borrow::Cow<'static, [u8]>>> {
        if let Some(data) = PixSeeLucideAssets.load(path)? {
            return Ok(Some(data));
        }
        assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut items = PixSeeLucideAssets.list(path)?;
        if let Ok(mut defaults) = assets::Assets.list(path) {
            items.append(&mut defaults);
        }
        Ok(items)
    }
}
