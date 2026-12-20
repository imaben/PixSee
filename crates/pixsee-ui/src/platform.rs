//! Native OS integrations: Recycle Bin, Clipboard image I/O, Always-on-Top, Reveal in Folder, File Dialogs.

use anyhow::{anyhow, Result};
use gpui_kit::Window;
use std::path::Path;

/// Extract the native Win32 HWND as an integer handle (0 on non-Windows).
pub fn window_hwnd(window: &Window) -> isize {
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(handle) = HasWindowHandle::window_handle(window) {
            if let RawWindowHandle::Win32(win32) = handle.as_raw() {
                return win32.hwnd.get();
            }
        }
        0
    }
    #[cfg(not(windows))]
    {
        let _ = window;
        0
    }
}

/// Toggle native window Always-on-Top state using a previously extracted HWND.
/// Call outside GPUI `App` borrows so synchronous Win32 `WM_WINDOWPOSCHANGED` cannot re-enter.
pub fn set_hwnd_always_on_top(hwnd_raw: isize, pinned: bool) -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            SetWindowPos, HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        };
        if hwnd_raw == 0 {
            return false;
        }
        let hwnd = hwnd_raw as windows_sys::Win32::Foundation::HWND;
        let insert_after = if pinned { HWND_TOPMOST } else { HWND_NOTOPMOST };
        unsafe {
            SetWindowPos(
                hwnd,
                insert_after,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            ) != 0
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (hwnd_raw, pinned);
        false
    }
}

/// Move a file safely into the OS Recycle Bin / Trash.
pub fn move_to_trash(path: &Path) -> Result<()> {
    trash::delete(path).map_err(|e| anyhow!("Failed to move to Recycle Bin: {e}"))
}

/// Reveal and select a file in Windows Explorer / macOS Finder / Linux file manager.
pub fn reveal_in_folder(path: &Path) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer")
            .arg(format!("/select,{}", path.display()))
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open")
            .arg("-R")
            .arg(path)
            .spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(parent) = path.parent() {
            let _ = std::process::Command::new("xdg-open").arg(parent).spawn();
        }
    }
}

/// Open an external HTTPS URL (used for GPS OpenStreetMap location links).
pub fn open_url(url: &str) {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return;
    }
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

/// Copy decoded RGBA image pixels onto the system clipboard.
pub fn copy_image_to_clipboard(rgba: &[u8], width: u32, height: u32) -> Result<()> {
    let mut cb = arboard::Clipboard::new().map_err(|e| anyhow!("Clipboard init failed: {e}"))?;
    let data = arboard::ImageData {
        width: width as usize,
        height: height as usize,
        bytes: std::borrow::Cow::Borrowed(rgba),
    };
    cb.set_image(data)
        .map_err(|e| anyhow!("Clipboard image write failed: {e}"))
}

/// Read an RGBA image from the system clipboard (`Ctrl+V` instant screenshot viewer).
pub fn paste_image_from_clipboard() -> Result<(u32, u32, Vec<u8>)> {
    let mut cb = arboard::Clipboard::new().map_err(|e| anyhow!("Clipboard init failed: {e}"))?;
    let img = cb
        .get_image()
        .map_err(|e| anyhow!("No image in clipboard: {e}"))?;
    Ok((img.width as u32, img.height as u32, img.bytes.into_owned()))
}
