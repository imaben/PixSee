//! Cross-platform keyboard actions and shortcut bindings for PixSee.

use gpui_kit::{actions, Action, KeyBinding};

actions!(
    pixsee,
    [
        Quit,
        NewWindow,
        OpenFile,
        OpenFolder,
        NextImage,
        PrevImage,
        FirstImage,
        LastImage,
        ZoomIn,
        ZoomOut,
        ZoomResetFit,
        ZoomActualSize,
        RotateCw,
        RotateCcw,
        FlipH,
        FlipV,
        ToggleExif,
        ToggleFilmstrip,
        ToggleFullscreen,
        TogglePin,
        ToggleSlideshow,
        ToggleRawFull,
        ToggleAnimPlay,
        AnimPrevFrame,
        AnimNextFrame,
        CopyImage,
        CopyPath,
        PasteImage,
        DeleteToTrash,
        RenameFile,
        RevealInFolder,
        CycleBackdrop,
        OpenSettings,
        ToggleHelp,
        DismissOverlay,
    ]
);

pub fn mod_binding<A: Action>(
    mac_key: &'static str,
    other_key: &'static str,
    action: A,
    context: Option<&str>,
) -> KeyBinding {
    let key = if cfg!(target_os = "macos") {
        mac_key
    } else {
        other_key
    };
    KeyBinding::new(key, action, context)
}

pub fn default_key_bindings() -> Vec<KeyBinding> {
    let ctx = Some("PixSeeViewer");
    vec![
        mod_binding("cmd-q", "ctrl-q", Quit, None),
        mod_binding("cmd-n", "ctrl-n", NewWindow, None),
        mod_binding("cmd-o", "ctrl-o", OpenFile, ctx),
        mod_binding("cmd-shift-o", "ctrl-shift-o", OpenFolder, ctx),
        mod_binding("cmd-c", "ctrl-c", CopyImage, ctx),
        mod_binding("cmd-shift-c", "ctrl-shift-c", CopyPath, ctx),
        mod_binding("cmd-v", "ctrl-v", PasteImage, ctx),
        mod_binding("cmd-shift-r", "ctrl-shift-r", RevealInFolder, ctx),
        mod_binding("cmd-,", "ctrl-,", OpenSettings, ctx),
        // Navigation
        KeyBinding::new("right", NextImage, ctx),
        KeyBinding::new("d", NextImage, ctx),
        KeyBinding::new("pagedown", NextImage, ctx),
        KeyBinding::new("left", PrevImage, ctx),
        KeyBinding::new("a", PrevImage, ctx),
        KeyBinding::new("pageup", PrevImage, ctx),
        KeyBinding::new("home", FirstImage, ctx),
        KeyBinding::new("end", LastImage, ctx),
        // Zoom
        KeyBinding::new("=", ZoomIn, ctx),
        KeyBinding::new("+", ZoomIn, ctx),
        KeyBinding::new("-", ZoomOut, ctx),
        KeyBinding::new("0", ZoomResetFit, ctx),
        KeyBinding::new("1", ZoomActualSize, ctx),
        // Transforms
        KeyBinding::new("r", RotateCw, ctx),
        KeyBinding::new("shift-r", RotateCcw, ctx),
        KeyBinding::new("h", FlipH, ctx),
        KeyBinding::new("v", FlipV, ctx),
        // Panels & Modes
        KeyBinding::new("i", ToggleExif, ctx),
        KeyBinding::new("b", ToggleFilmstrip, ctx),
        KeyBinding::new("f", ToggleFullscreen, ctx),
        KeyBinding::new("f11", ToggleFullscreen, ctx),
        KeyBinding::new("t", TogglePin, ctx),
        KeyBinding::new("s", ToggleSlideshow, ctx),
        KeyBinding::new("shift-d", ToggleRawFull, ctx),
        KeyBinding::new("g", CycleBackdrop, ctx),
        // Animation
        KeyBinding::new("space", ToggleAnimPlay, ctx),
        KeyBinding::new(",", AnimPrevFrame, ctx),
        KeyBinding::new(".", AnimNextFrame, ctx),
        // File operations
        KeyBinding::new("delete", DeleteToTrash, ctx),
        KeyBinding::new("f2", RenameFile, ctx),
        KeyBinding::new("?", ToggleHelp, ctx),
        KeyBinding::new("escape", DismissOverlay, ctx),
    ]
}
