//! Bilingual localization (Simplified Chinese & English) with system auto-detection.

use gpui::SharedString;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Locale {
    English,
    ChineseSimplified,
}

static ACTIVE_LOCALE: AtomicU8 = AtomicU8::new(0);

pub fn init_from_setting(setting: &str) {
    let locale = match setting {
        "zh-CN" | "zh" => Locale::ChineseSimplified,
        "en" | "en-US" => Locale::English,
        _ => detect_system_locale(),
    };
    set_locale(locale);
}

pub fn detect_system_locale() -> Locale {
    if let Some(loc) = sys_locale::get_locale() {
        if loc.to_ascii_lowercase().starts_with("zh") {
            return Locale::ChineseSimplified;
        }
    }
    Locale::English
}

pub fn set_locale(locale: Locale) {
    let v = match locale {
        Locale::English => 0,
        Locale::ChineseSimplified => 1,
    };
    ACTIVE_LOCALE.store(v, Ordering::Relaxed);
}

pub fn current_locale() -> Locale {
    if ACTIVE_LOCALE.load(Ordering::Relaxed) == 1 {
        Locale::ChineseSimplified
    } else {
        Locale::English
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Msg {
    AppName,
    ClipboardImage,
    OpenImage,
    OpenFolder,
    PasteClipboard,
    DropHintTitle,
    DropHintSub,
    PrevImage,
    NextImage,
    ZoomIn,
    ZoomOut,
    FitWindow,
    ActualSize,
    RotateLeft,
    RotateRight,
    FlipHorizontal,
    FlipVertical,
    DeleteToTrash,
    ExifInfo,
    Filmstrip,
    Fullscreen,
    PinWindow,
    UnpinWindow,
    CycleBackdrop,
    Slideshow,
    Settings,
    Shortcuts,
    MinimizeWindow,
    MaximizeWindow,
    RestoreWindow,
    CloseWindow,
    Rename,
    RevealInFolder,
    CopyImage,
    CopyPath,
    CopyExifSummary,
    CopyCoords,
    OpenInMap,
    Close,
    Cancel,
    Confirm,
    Save,
    RawPreviewBadge,
    RawFullBadge,
    LoadFullRaw,
    LoadingImage,
    DecodeFailed,
    // EXIF sections
    ExifPanelTitle,
    ExifNoData,
    ExifHistogram,
    ExifFileInfo,
    ExifShootingDetails,
    ExifGpsLocation,
    ExifAllTags,
    ExifSearchPlaceholder,
    ExifFormat,
    ExifDimensions,
    ExifFileSize,
    ExifColorInfo,
    ExifModified,
    ExifPath,
    ExifDateTaken,
    ExifMetering,
    ExifProgram,
    ExifWhiteBalance,
    ExifFlash,
    ExifColorSpace,
    ExifOrientation,
    ExifSoftware,
    ExifArtist,
    ExifCopyright,
    ExifAltitude,
    // Settings
    SettingsTitle,
    ThemeLabel,
    ThemeSystem,
    ThemeDark,
    ThemeLight,
    LanguageLabel,
    LangSystem,
    BackdropLabel,
    BackdropTheme,
    BackdropBlack,
    BackdropDarkGray,
    BackdropLightGray,
    BackdropCheckerboard,
    WheelBehaviorLabel,
    WheelZoom,
    WheelNavigate,
    SortOrderLabel,
    SortName,
    SortModified,
    SortSize,
    SortAsc,
    SortDesc,
    SlideshowIntervalLabel,
    AutoHideHudLabel,
    PreferFullRawLabel,
    // Default opener (opt-in registration)
    DefaultOpenerLabel,
    DefaultOpenerAction,
    // Updates
    UpdateSectionLabel,
    AutoCheckUpdatesLabel,
    CheckForUpdates,
    InstallAndRestart,
    ViewReleaseNotes,
    UpdateChecking,
    UpdateUpToDate,
    UpdateDownloading,
    UpdateReady,
    UpdateInstalling,
    UpdateDisabledDev,
    // Rename
    RenameTitle,
    RenameHint,
    // Toasts
    ToastMovedToTrash,
    ToastCopiedImage,
    ToastCopiedPath,
    ToastCopiedExif,
    ToastCopiedTag,
    ToastPastedClipboard,
    ToastClipboardNoImage,
    ToastRenamed,
    ToastRenameInvalid,
    ToastRenameExists,
    ToastPinned,
    ToastUnpinned,
    ToastSlideshowOn,
    ToastSlideshowOff,
    ToastLoadingFullRaw,
    ToastDefaultOpenerFailed,
    ToastDefaultOpenerOpenedUi,
    ToastDefaultOpenerApplied,
    // Animation
    AnimPause,
    AnimPlay,
    AnimPrevFrame,
    AnimNextFrame,
}

pub fn t_str(msg: Msg) -> &'static str {
    let zh = current_locale() == Locale::ChineseSimplified;
    match msg {
        Msg::AppName => "PixSee",
        Msg::ClipboardImage => {
            if zh {
                "剪贴板图片"
            } else {
                "Clipboard Image"
            }
        }
        Msg::OpenImage => {
            if zh {
                "打开图片"
            } else {
                "Open Image"
            }
        }
        Msg::OpenFolder => {
            if zh {
                "打开文件夹"
            } else {
                "Open Folder"
            }
        }
        Msg::PasteClipboard => {
            if zh {
                "粘贴剪贴板"
            } else {
                "Paste Clipboard"
            }
        }
        Msg::DropHintTitle => {
            if zh {
                "拖入图片或文件夹开始浏览"
            } else {
                "Drop an image or folder to view"
            }
        }
        Msg::DropHintSub => {
            if zh {
                "支持 JPG · PNG · WebP · GIF · SVG · HEIC · PSD · 相机 RAW"
            } else {
                "Supports JPG · PNG · WebP · GIF · SVG · HEIC · PSD · Camera RAW"
            }
        }
        Msg::PrevImage => {
            if zh {
                "上一张"
            } else {
                "Previous"
            }
        }
        Msg::NextImage => {
            if zh {
                "下一张"
            } else {
                "Next"
            }
        }
        Msg::ZoomIn => {
            if zh {
                "放大"
            } else {
                "Zoom In"
            }
        }
        Msg::ZoomOut => {
            if zh {
                "缩小"
            } else {
                "Zoom Out"
            }
        }
        Msg::FitWindow => {
            if zh {
                "适应窗口"
            } else {
                "Fit to Window"
            }
        }
        Msg::ActualSize => {
            if zh {
                "100% 原尺寸"
            } else {
                "Actual Size (100%)"
            }
        }
        Msg::RotateLeft => {
            if zh {
                "向左旋转"
            } else {
                "Rotate Left"
            }
        }
        Msg::RotateRight => {
            if zh {
                "向右旋转"
            } else {
                "Rotate Right"
            }
        }
        Msg::FlipHorizontal => {
            if zh {
                "水平翻转"
            } else {
                "Flip Horizontal"
            }
        }
        Msg::FlipVertical => {
            if zh {
                "垂直翻转"
            } else {
                "Flip Vertical"
            }
        }
        Msg::DeleteToTrash => {
            if zh {
                "移入回收站"
            } else {
                "Move to Recycle Bin"
            }
        }
        Msg::ExifInfo => {
            if zh {
                "EXIF 与图片信息"
            } else {
                "EXIF & Info"
            }
        }
        Msg::Filmstrip => {
            if zh {
                "缩略图"
            } else {
                "Thumbnails"
            }
        }
        Msg::Fullscreen => {
            if zh {
                "全屏"
            } else {
                "Fullscreen"
            }
        }
        Msg::PinWindow => {
            if zh {
                "窗口置顶"
            } else {
                "Pin on Top"
            }
        }
        Msg::UnpinWindow => {
            if zh {
                "取消置顶"
            } else {
                "Unpin Window"
            }
        }
        Msg::CycleBackdrop => {
            if zh {
                "切换画布背景"
            } else {
                "Cycle Backdrop"
            }
        }
        Msg::Slideshow => {
            if zh {
                "幻灯片播放"
            } else {
                "Slideshow"
            }
        }
        Msg::Settings => {
            if zh {
                "设置"
            } else {
                "Settings"
            }
        }
        Msg::Shortcuts => {
            if zh {
                "快捷键"
            } else {
                "Shortcuts"
            }
        }
        Msg::MinimizeWindow => {
            if zh {
                "最小化"
            } else {
                "Minimize"
            }
        }
        Msg::MaximizeWindow => {
            if zh {
                "最大化"
            } else {
                "Maximize"
            }
        }
        Msg::RestoreWindow => {
            if zh {
                "还原"
            } else {
                "Restore"
            }
        }
        Msg::CloseWindow => {
            if zh {
                "关闭窗口"
            } else {
                "Close Window"
            }
        }
        Msg::Rename => {
            if zh {
                "重命名"
            } else {
                "Rename"
            }
        }
        Msg::RevealInFolder => {
            if zh {
                "在文件夹中显示"
            } else {
                "Reveal in Folder"
            }
        }
        Msg::CopyImage => {
            if zh {
                "复制图片"
            } else {
                "Copy Image"
            }
        }
        Msg::CopyPath => {
            if zh {
                "复制路径"
            } else {
                "Copy Path"
            }
        }
        Msg::CopyExifSummary => {
            if zh {
                "复制摘要"
            } else {
                "Copy Summary"
            }
        }
        Msg::CopyCoords => {
            if zh {
                "复制坐标"
            } else {
                "Copy Coords"
            }
        }
        Msg::OpenInMap => {
            if zh {
                "地图查看"
            } else {
                "Open Map"
            }
        }
        Msg::Close => {
            if zh {
                "关闭"
            } else {
                "Close"
            }
        }
        Msg::Cancel => {
            if zh {
                "取消"
            } else {
                "Cancel"
            }
        }
        Msg::Confirm => {
            if zh {
                "确定"
            } else {
                "Confirm"
            }
        }
        Msg::Save => {
            if zh {
                "保存"
            } else {
                "Save"
            }
        }
        Msg::RawPreviewBadge => {
            if zh {
                "RAW 预览"
            } else {
                "RAW Preview"
            }
        }
        Msg::RawFullBadge => {
            if zh {
                "RAW 原片"
            } else {
                "RAW Full"
            }
        }
        Msg::LoadFullRaw => {
            if zh {
                "加载 RAW 原片"
            } else {
                "Decode Full RAW"
            }
        }
        Msg::LoadingImage => {
            if zh {
                "正在解码…"
            } else {
                "Decoding…"
            }
        }
        Msg::DecodeFailed => {
            if zh {
                "无法解码此图片"
            } else {
                "Unable to decode image"
            }
        }
        Msg::ExifPanelTitle => {
            if zh {
                "图片信息 & EXIF"
            } else {
                "Inspector & EXIF"
            }
        }
        Msg::ExifNoData => {
            if zh {
                "此文件不包含 EXIF 拍摄信息"
            } else {
                "No EXIF camera metadata"
            }
        }
        Msg::ExifHistogram => {
            if zh {
                "直方图"
            } else {
                "Histogram"
            }
        }
        Msg::ExifFileInfo => {
            if zh {
                "文件信息"
            } else {
                "File Info"
            }
        }
        Msg::ExifShootingDetails => {
            if zh {
                "拍摄参数"
            } else {
                "Shooting Details"
            }
        }
        Msg::ExifGpsLocation => {
            if zh {
                "GPS 位置"
            } else {
                "GPS Location"
            }
        }
        Msg::ExifAllTags => {
            if zh {
                "全部 EXIF 标签"
            } else {
                "All EXIF Tags"
            }
        }
        Msg::ExifSearchPlaceholder => {
            if zh {
                "筛选标签名或值…"
            } else {
                "Filter tags or values…"
            }
        }
        Msg::ExifFormat => {
            if zh {
                "格式"
            } else {
                "Format"
            }
        }
        Msg::ExifDimensions => {
            if zh {
                "分辨率"
            } else {
                "Dimensions"
            }
        }
        Msg::ExifFileSize => {
            if zh {
                "文件大小"
            } else {
                "File Size"
            }
        }
        Msg::ExifColorInfo => {
            if zh {
                "色彩/细节"
            } else {
                "Color / Detail"
            }
        }
        Msg::ExifModified => {
            if zh {
                "修改时间"
            } else {
                "Modified"
            }
        }
        Msg::ExifPath => {
            if zh {
                "路径"
            } else {
                "Path"
            }
        }
        Msg::ExifDateTaken => {
            if zh {
                "拍摄时间"
            } else {
                "Date Taken"
            }
        }
        Msg::ExifMetering => {
            if zh {
                "测光模式"
            } else {
                "Metering"
            }
        }
        Msg::ExifProgram => {
            if zh {
                "曝光程序"
            } else {
                "Exposure Mode"
            }
        }
        Msg::ExifWhiteBalance => {
            if zh {
                "白平衡"
            } else {
                "White Balance"
            }
        }
        Msg::ExifFlash => {
            if zh {
                "闪光灯"
            } else {
                "Flash"
            }
        }
        Msg::ExifColorSpace => {
            if zh {
                "色彩空间"
            } else {
                "Color Space"
            }
        }
        Msg::ExifOrientation => {
            if zh {
                "方向"
            } else {
                "Orientation"
            }
        }
        Msg::ExifSoftware => {
            if zh {
                "软件"
            } else {
                "Software"
            }
        }
        Msg::ExifArtist => {
            if zh {
                "作者"
            } else {
                "Artist"
            }
        }
        Msg::ExifCopyright => {
            if zh {
                "版权"
            } else {
                "Copyright"
            }
        }
        Msg::ExifAltitude => {
            if zh {
                "海拔"
            } else {
                "Altitude"
            }
        }
        Msg::SettingsTitle => {
            if zh {
                "PixSee 设置"
            } else {
                "PixSee Settings"
            }
        }
        Msg::ThemeLabel => {
            if zh {
                "外观主题"
            } else {
                "Appearance"
            }
        }
        Msg::ThemeSystem => {
            if zh {
                "跟随系统"
            } else {
                "System"
            }
        }
        Msg::ThemeDark => {
            if zh {
                "深色"
            } else {
                "Dark"
            }
        }
        Msg::ThemeLight => {
            if zh {
                "浅色"
            } else {
                "Light"
            }
        }
        Msg::LanguageLabel => {
            if zh {
                "界面语言"
            } else {
                "Language"
            }
        }
        Msg::LangSystem => {
            if zh {
                "跟随系统"
            } else {
                "System"
            }
        }
        Msg::BackdropLabel => {
            if zh {
                "画布背景"
            } else {
                "Canvas Backdrop"
            }
        }
        Msg::BackdropTheme => {
            if zh {
                "跟随主题"
            } else {
                "Match Theme"
            }
        }
        Msg::BackdropBlack => {
            if zh {
                "纯黑"
            } else {
                "Black"
            }
        }
        Msg::BackdropDarkGray => {
            if zh {
                "深灰"
            } else {
                "Dark Gray"
            }
        }
        Msg::BackdropLightGray => {
            if zh {
                "浅灰"
            } else {
                "Light Gray"
            }
        }
        Msg::BackdropCheckerboard => {
            if zh {
                "透明棋盘格"
            } else {
                "Checkerboard"
            }
        }
        Msg::WheelBehaviorLabel => {
            if zh {
                "鼠标滚轮"
            } else {
                "Mouse Wheel"
            }
        }
        Msg::WheelZoom => {
            if zh {
                "缩放图片（默认）"
            } else {
                "Zoom Image (Default)"
            }
        }
        Msg::WheelNavigate => {
            if zh {
                "切换上一张 / 下一张"
            } else {
                "Prev / Next Image"
            }
        }
        Msg::SortOrderLabel => {
            if zh {
                "目录排序"
            } else {
                "Sort Order"
            }
        }
        Msg::SortName => {
            if zh {
                "文件名"
            } else {
                "Name"
            }
        }
        Msg::SortModified => {
            if zh {
                "修改时间"
            } else {
                "Modified"
            }
        }
        Msg::SortSize => {
            if zh {
                "文件大小"
            } else {
                "Size"
            }
        }
        Msg::SortAsc => {
            if zh {
                "升序"
            } else {
                "Asc"
            }
        }
        Msg::SortDesc => {
            if zh {
                "降序"
            } else {
                "Desc"
            }
        }
        Msg::SlideshowIntervalLabel => {
            if zh {
                "幻灯片间隔"
            } else {
                "Slideshow Interval"
            }
        }
        Msg::AutoHideHudLabel => {
            if zh {
                "鼠标静止自动隐藏工具栏"
            } else {
                "Auto-hide bottom toolbar"
            }
        }
        Msg::PreferFullRawLabel => {
            if zh {
                "打开 RAW 时自动解全尺寸原片"
            } else {
                "Auto-decode full RAW sensor data"
            }
        }
        Msg::DefaultOpenerLabel => {
            if zh {
                "默认图片打开器"
            } else {
                "Default Image Opener"
            }
        }
        Msg::DefaultOpenerAction => {
            if zh {
                "设为默认打开器"
            } else {
                "Set as Default Opener"
            }
        }
        Msg::UpdateSectionLabel => {
            if zh {
                "软件更新"
            } else {
                "Software Update"
            }
        }
        Msg::AutoCheckUpdatesLabel => {
            if zh {
                "自动检查更新"
            } else {
                "Check for updates automatically"
            }
        }
        Msg::CheckForUpdates => {
            if zh {
                "检查更新"
            } else {
                "Check Now"
            }
        }
        Msg::InstallAndRestart => {
            if zh {
                "安装并重启"
            } else {
                "Install & Restart"
            }
        }
        Msg::ViewReleaseNotes => {
            if zh {
                "更新日志"
            } else {
                "Release Notes"
            }
        }
        Msg::UpdateChecking => {
            if zh {
                "正在检查新版本…"
            } else {
                "Checking for updates…"
            }
        }
        Msg::UpdateUpToDate => {
            if zh {
                "已是最新版本"
            } else {
                "You're up to date"
            }
        }
        Msg::UpdateDownloading => {
            if zh {
                "正在下载更新…"
            } else {
                "Downloading update…"
            }
        }
        Msg::UpdateReady => {
            if zh {
                "新版本已校验就绪"
            } else {
                "Update verified & ready"
            }
        }
        Msg::UpdateInstalling => {
            if zh {
                "正在启动安装程序…"
            } else {
                "Launching installer…"
            }
        }
        Msg::UpdateDisabledDev => {
            if zh {
                "开发构建或未配置签名公钥（发布版自动启用）"
            } else {
                "Disabled in dev/unsigned builds (enabled in signed releases)"
            }
        }
        Msg::RenameTitle => {
            if zh {
                "重命名文件"
            } else {
                "Rename File"
            }
        }
        Msg::RenameHint => {
            if zh {
                "输入新文件名（含扩展名）"
            } else {
                "Enter new file name (with extension)"
            }
        }
        Msg::ToastMovedToTrash => {
            if zh {
                "已移入回收站"
            } else {
                "Moved to Recycle Bin"
            }
        }
        Msg::ToastCopiedImage => {
            if zh {
                "已复制图片到剪贴板"
            } else {
                "Image copied to clipboard"
            }
        }
        Msg::ToastCopiedPath => {
            if zh {
                "已复制文件路径"
            } else {
                "File path copied"
            }
        }
        Msg::ToastCopiedExif => {
            if zh {
                "已复制 EXIF 摘要"
            } else {
                "EXIF summary copied"
            }
        }
        Msg::ToastCopiedTag => {
            if zh {
                "已复制到剪贴板"
            } else {
                "Copied to clipboard"
            }
        }
        Msg::ToastPastedClipboard => {
            if zh {
                "已粘贴剪贴板图片"
            } else {
                "Opened clipboard image"
            }
        }
        Msg::ToastClipboardNoImage => {
            if zh {
                "剪贴板中没有图片"
            } else {
                "No image in clipboard"
            }
        }
        Msg::ToastRenamed => {
            if zh {
                "重命名成功"
            } else {
                "Renamed file"
            }
        }
        Msg::ToastRenameInvalid => {
            if zh {
                "文件名不能包含路径分隔符"
            } else {
                "File name cannot contain path separators"
            }
        }
        Msg::ToastRenameExists => {
            if zh {
                "目标文件名已存在"
            } else {
                "A file with that name already exists"
            }
        }
        Msg::ToastPinned => {
            if zh {
                "窗口已置顶"
            } else {
                "Window pinned on top"
            }
        }
        Msg::ToastUnpinned => {
            if zh {
                "已取消置顶"
            } else {
                "Window unpinned"
            }
        }
        Msg::ToastSlideshowOn => {
            if zh {
                "开始幻灯片播放"
            } else {
                "Slideshow started"
            }
        }
        Msg::ToastSlideshowOff => {
            if zh {
                "已停止幻灯片"
            } else {
                "Slideshow stopped"
            }
        }
        Msg::ToastLoadingFullRaw => {
            if zh {
                "正在解码 RAW 原片…"
            } else {
                "Developing full RAW…"
            }
        }
        Msg::ToastDefaultOpenerFailed => {
            if zh {
                "设置默认打开器失败，请检查权限后重试"
            } else {
                "Could not set default opener — check permissions and try again"
            }
        }
        Msg::ToastDefaultOpenerOpenedUi => {
            if zh {
                "已注册 PixSee，请在打开的系统页里确认设为默认"
            } else {
                "PixSee registered — confirm it as default in the system page that opened"
            }
        }
        Msg::ToastDefaultOpenerApplied => {
            if zh {
                "已设为默认图片打开器"
            } else {
                "PixSee is now the default image opener"
            }
        }
        Msg::AnimPause => {
            if zh {
                "暂停"
            } else {
                "Pause"
            }
        }
        Msg::AnimPlay => {
            if zh {
                "播放"
            } else {
                "Play"
            }
        }
        Msg::AnimPrevFrame => {
            if zh {
                "上一帧"
            } else {
                "Prev Frame"
            }
        }
        Msg::AnimNextFrame => {
            if zh {
                "下一帧"
            } else {
                "Next Frame"
            }
        }
    }
}

pub fn t(msg: Msg) -> SharedString {
    SharedString::from(t_str(msg))
}
