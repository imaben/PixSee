#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use clap::Parser;
use std::path::PathBuf;
use tracing_subscriber::EnvFilter;

#[cfg(target_os = "windows")]
fn attach_parent_console_if_cli() {
    let cli_flag = std::env::args_os().skip(1).any(|arg| {
        matches!(
            arg.to_str(),
            Some("--update-check" | "--help" | "-h" | "--version" | "-V")
        )
    });
    if cli_flag {
        const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
        extern "system" {
            fn AttachConsole(dw_process_id: u32) -> i32;
        }
        unsafe {
            let _ = AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}

#[derive(Parser, Debug)]
#[command(
    name = "pixsee",
    version,
    about = "PixSee — minimalist, silky-smooth native GPU image viewer"
)]
struct Cli {
    /// Internal flag passed after a successful in-app update.
    #[arg(long = "updated", hide = true)]
    _updated: bool,

    /// Check GitHub Releases for a newer version and print the result.
    #[arg(long = "update-check")]
    update_check: bool,

    /// Image file(s) or folder(s) to open immediately.
    paths: Vec<PathBuf>,
}

fn main() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();

    #[cfg(target_os = "windows")]
    attach_parent_console_if_cli();

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::from_default_env().add_directive("pixsee=info".parse().unwrap()),
        )
        .init();

    // Filter out macOS LaunchServices `-psn_...` flags when launched as a bundle.
    let cli_args = std::env::args_os()
        .enumerate()
        .filter(|(idx, arg)| *idx == 0 || !arg.to_string_lossy().starts_with("-psn_"))
        .map(|(_, arg)| arg);

    let cli = Cli::parse_from(cli_args);

    if cli.update_check {
        let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
        let current = pixsee_update::current_version();
        match rt.block_on(pixsee_update::check_latest_version()) {
            Ok(Some(latest)) => println!("update available: {latest} (current {current})"),
            Ok(None) => println!("up to date ({current})"),
            Err(err) => {
                eprintln!("update check failed: {err}");
                std::process::exit(1);
            }
        }
        return;
    }

    pixsee_ui::run_gui(cli.paths);
}
