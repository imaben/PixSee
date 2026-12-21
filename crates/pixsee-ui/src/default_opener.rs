//! Opt-in "make PixSee a default image opener" helpers.
//! Triggered only from Settings — never on startup, never silent steal without a click.

use anyhow::{Context, Result};
use std::path::Path;

const APP_NAME: &str = "PixSee";
#[cfg(windows)]
const PROGID: &str = "PixSee.Image";
#[cfg(windows)]
const REG_APP_KEY: &str = "Software\\PixSee";
#[cfg(all(unix, not(target_os = "macos")))]
const DESKTOP_ID: &str = "pixsee.desktop";

/// Common image extensions we register / offer as defaults (Windows ProgId).
#[cfg(windows)]
const DEFAULT_EXTS: &[&str] = &[
    "jpg", "jpeg", "jpe", "jfif", "png", "apng", "gif", "webp", "bmp", "ico", "tif", "tiff", "svg",
    "svgz", "heic", "heif", "hif", "avif", "psd", "tga", "qoi", "dng", "cr2", "cr3", "nef", "arw",
    "raf", "orf", "rw2",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefaultOpenerOutcome {
    /// Registered handlers and opened the OS UI for the user to confirm.
    OpenedSystemUi,
    /// Wrote user-level defaults directly (Linux / best-effort macOS).
    AppliedDefaults,
}

/// User clicked Settings → set as default image opener.
pub fn setup_as_default_image_opener() -> Result<DefaultOpenerOutcome> {
    let exe = std::env::current_exe().context("current_exe")?;
    #[cfg(windows)]
    {
        windows_register_and_open_ui(&exe)?;
        Ok(DefaultOpenerOutcome::OpenedSystemUi)
    }
    #[cfg(target_os = "macos")]
    {
        macos_register_and_apply(&exe)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        linux_install_desktop_and_apply(&exe)?;
        Ok(DefaultOpenerOutcome::AppliedDefaults)
    }
    #[cfg(not(any(windows, target_os = "macos", all(unix, not(target_os = "macos")))))]
    {
        let _ = exe;
        Err(anyhow::anyhow!("Unsupported platform"))
    }
}

#[cfg(windows)]
fn quoted_open_command(exe: &Path) -> String {
    format!("\"{}\" \"%1\"", exe.display())
}

#[cfg(windows)]
fn windows_register_and_open_ui(exe: &Path) -> Result<()> {
    use winreg::enums::*;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let cmd = quoted_open_command(exe);
    let exe_str = exe.display().to_string();

    // ProgId + open verb
    {
        let (prog, _) = hkcu
            .create_subkey(format!("Software\\Classes\\{PROGID}"))
            .context("create ProgId")?;
        prog.set_value("", &format!("{APP_NAME} Image"))?;
        prog.set_value("FriendlyTypeName", &format!("{APP_NAME} Image"))?;
        let (icon, _) = hkcu.create_subkey(format!("Software\\Classes\\{PROGID}\\DefaultIcon"))?;
        icon.set_value("", &format!("{},0", exe_str))?;
        let (open, _) =
            hkcu.create_subkey(format!("Software\\Classes\\{PROGID}\\shell\\open\\command"))?;
        open.set_value("", &cmd)?;
    }

    // Per-extension OpenWithProgids (appear in "Open with")
    for ext in DEFAULT_EXTS {
        let (owp, _) = hkcu.create_subkey(format!("Software\\Classes\\.{ext}\\OpenWithProgids"))?;
        let _ = owp.set_value(PROGID, &"");
    }

    // Capabilities so Win10/11 lists PixSee under Default apps
    {
        let (caps, _) = hkcu.create_subkey(format!("{REG_APP_KEY}\\Capabilities"))?;
        caps.set_value("ApplicationName", &APP_NAME)?;
        caps.set_value("ApplicationDescription", &"Minimalist GPU image viewer")?;
        let (fa, _) =
            hkcu.create_subkey(format!("{REG_APP_KEY}\\Capabilities\\FileAssociations"))?;
        for ext in DEFAULT_EXTS {
            fa.set_value(format!(".{ext}"), &PROGID)?;
        }
        let (reg_apps, _) = hkcu.create_subkey("Software\\RegisteredApplications")?;
        reg_apps.set_value(APP_NAME, &format!("{REG_APP_KEY}\\Capabilities"))?;
    }

    // Applications\pixsee.exe path (helps some Open With UIs)
    if let Some(file_name) = exe.file_name().and_then(|s| s.to_str()) {
        let (app, _) =
            hkcu.create_subkey(format!("Software\\Classes\\Applications\\{file_name}"))?;
        app.set_value("FriendlyAppName", &APP_NAME)?;
        let (open, _) = hkcu.create_subkey(format!(
            "Software\\Classes\\Applications\\{file_name}\\shell\\open\\command"
        ))?;
        open.set_value("", &cmd)?;
        let (sa, _) = hkcu.create_subkey(format!(
            "Software\\Classes\\Applications\\{file_name}\\SupportedTypes"
        ))?;
        for ext in DEFAULT_EXTS {
            let _ = sa.set_value(format!(".{ext}"), &"");
        }
    }

    // Notify Explorer that file associations changed so icons and "Open with" refresh immediately.
    unsafe {
        windows_sys::Win32::UI::Shell::SHChangeNotify(
            windows_sys::Win32::UI::Shell::SHCNE_ASSOCCHANGED as i32,
            windows_sys::Win32::UI::Shell::SHCNF_IDLIST,
            std::ptr::null(),
            std::ptr::null(),
        );
    }

    // Deep-link to PixSee's defaults page (no console). Fallback: generic default apps.
    let deep = format!("ms-settings:defaultapps?registeredAppUser={APP_NAME}");
    if !windows_shell_open(&deep) {
        windows_shell_open("ms-settings:defaultapps");
    }
    Ok(())
}

#[cfg(windows)]
fn windows_shell_open(target: &str) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    fn wide(s: &str) -> Vec<u16> {
        std::ffi::OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }
    let operation = wide("open");
    let file = wide(target);
    let rc = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            operation.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    rc as usize > 32
}

#[cfg(all(unix, not(target_os = "macos")))]
fn linux_install_desktop_and_apply(exe: &Path) -> Result<()> {
    use anyhow::anyhow;
    use std::path::PathBuf;

    let home = std::env::var_os("HOME").ok_or_else(|| anyhow!("HOME not set"))?;
    let apps = PathBuf::from(home).join(".local/share/applications");
    std::fs::create_dir_all(&apps).context("create applications dir")?;
    let desktop_path = apps.join(DESKTOP_ID);

    let mime_list = [
        "image/jpeg",
        "image/png",
        "image/gif",
        "image/webp",
        "image/bmp",
        "image/tiff",
        "image/svg+xml",
        "image/heic",
        "image/heif",
        "image/avif",
        "image/x-icon",
        "image/vnd.adobe.photoshop",
        "image/x-tga",
        "image/x-portable-anymap",
    ];
    let mime_csv = mime_list.join(";");
    let exe_str = exe.display().to_string();
    let try_exec_line = if exe_str.contains(' ') {
        String::new()
    } else {
        format!("TryExec={exe_str}\n")
    };
    let content = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Version=1.0\n\
         Name={APP_NAME}\n\
         Comment=Minimalist GPU image viewer\n\
         Exec=\"{exe}\" %F\n\
         {try_exec}\
         Icon=image-x-generic\n\
         Terminal=false\n\
         Categories=Graphics;Viewer;2DGraphics;\n\
         MimeType={mime};\n\
         StartupNotify=false\n",
        exe = exe_str,
        try_exec = try_exec_line,
        mime = mime_csv
    );
    std::fs::write(&desktop_path, content).context("write desktop file")?;

    let _ = std::process::Command::new("update-desktop-database")
        .arg(&apps)
        .status();

    let status = std::process::Command::new("xdg-mime")
        .args(["default", DESKTOP_ID])
        .args(mime_list)
        .status()
        .context("xdg-mime default")?;
    if !status.success() {
        return Err(anyhow!("xdg-mime failed with status {status}"));
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn enclosing_app_bundle(exe: &Path) -> Option<std::path::PathBuf> {
    use std::ffi::OsStr;

    let macos_dir = exe.parent()?;
    let contents_dir = macos_dir.parent()?;
    let bundle_dir = contents_dir.parent()?;
    if macos_dir.file_name() == Some(OsStr::new("MacOS"))
        && contents_dir.file_name() == Some(OsStr::new("Contents"))
        && bundle_dir.extension() == Some(OsStr::new("app"))
    {
        Some(bundle_dir.to_path_buf())
    } else {
        None
    }
}

#[cfg(target_os = "macos")]
fn macos_register_and_apply(exe: &Path) -> Result<DefaultOpenerOutcome> {
    use anyhow::anyhow;
    use std::os::unix::fs::symlink;
    use std::path::PathBuf;

    let app_dir = if let Some(bundle) = enclosing_app_bundle(exe) {
        bundle
    } else {
        let home = std::env::var_os("HOME").ok_or_else(|| anyhow!("HOME not set"))?;
        let app_dir = PathBuf::from(&home).join("Applications").join("PixSee.app");
        let contents = app_dir.join("Contents");
        let macos_dir = contents.join("MacOS");
        std::fs::create_dir_all(&macos_dir).context("create PixSee.app")?;

        let link = macos_dir.join("PixSee");
        let _ = std::fs::remove_file(&link);
        symlink(exe, &link).context("symlink MacOS/PixSee")?;

        let doc_types = r#"
    <dict>
      <key>CFBundleTypeName</key><string>Image</string>
      <key>CFBundleTypeRole</key><string>Viewer</string>
      <key>LSHandlerRank</key><string>Owner</string>
      <key>LSItemContentTypes</key>
      <array>
        <string>public.jpeg</string>
        <string>public.png</string>
        <string>public.tiff</string>
        <string>com.compuserve.gif</string>
        <string>public.heic</string>
        <string>public.svg-image</string>
        <string>public.webp</string>
        <string>com.microsoft.bmp</string>
        <string>public.camera-raw-image</string>
        <string>public.image</string>
      </array>
      <key>CFBundleTypeExtensions</key>
      <array>
        <string>jpg</string><string>jpeg</string><string>png</string><string>gif</string>
        <string>webp</string><string>tif</string><string>tiff</string><string>bmp</string>
        <string>heic</string><string>heif</string><string>svg</string><string>psd</string>
        <string>avif</string><string>dng</string><string>cr2</string><string>cr3</string>
        <string>nef</string><string>arw</string><string>raf</string><string>orf</string>
        <string>rw2</string>
      </array>
    </dict>"#;

        let ver = env!("CARGO_PKG_VERSION");
        let plist = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleExecutable</key><string>PixSee</string>
  <key>CFBundleIdentifier</key><string>com.pixsee.app</string>
  <key>CFBundleName</key><string>{APP_NAME}</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleVersion</key><string>{ver}</string>
  <key>CFBundleShortVersionString</key><string>{ver}</string>
  <key>CFBundleDocumentTypes</key>
  <array>
{doc_types}
  </array>
</dict>
</plist>
"#
        );
        std::fs::write(contents.join("Info.plist"), plist).context("write Info.plist")?;
        app_dir
    };

    let lsregister = PathBuf::from(
        "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister",
    );
    if lsregister.exists() {
        let _ = std::process::Command::new(&lsregister)
            .arg("-f")
            .arg(&app_dir)
            .status();
    }

    let utis = [
        "public.jpeg",
        "public.png",
        "public.tiff",
        "com.compuserve.gif",
        "public.heic",
        "public.svg-image",
        "org.webmproject.webp",
        "com.microsoft.bmp",
        "public.image",
    ];
    let mut any = false;
    if std::process::Command::new("duti")
        .arg("-h")
        .output()
        .is_ok()
    {
        for uti in utis {
            if std::process::Command::new("duti")
                .args(["-s", "com.pixsee.app", uti, "all"])
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
            {
                any = true;
            }
        }
    }

    if any {
        Ok(DefaultOpenerOutcome::AppliedDefaults)
    } else {
        let _ = std::process::Command::new("open")
            .arg("-R")
            .arg(&app_dir)
            .spawn();
        let _ = std::process::Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.defaultapps")
            .spawn()
            .or_else(|_| {
                std::process::Command::new("open")
                    .arg("/System/Applications/System Settings.app")
                    .spawn()
            });
        Ok(DefaultOpenerOutcome::OpenedSystemUi)
    }
}
