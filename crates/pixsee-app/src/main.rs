#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use std::path::PathBuf;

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

fn print_help() {
    println!(
        "PixSee {}\nMinimalist, silky-smooth native GPU image viewer\n\nUsage:\n  pixsee [OPTIONS] [PATH]...\n\nOptions:\n  --update-check    Check GitHub Releases for a newer version\n  -V, --version     Print version\n  -h, --help        Print help",
        pixsee_update::current_version()
    );
}

fn main() {
    #[cfg(target_os = "windows")]
    attach_parent_console_if_cli();

    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    let mut update_check = false;
    let mut paths = Vec::new();

    for arg in std::env::args_os().skip(1) {
        let s = arg.to_string_lossy();
        if s.starts_with("-psn_") || s == pixsee_update::UPDATED_ARG {
            continue;
        }
        match s.as_ref() {
            "-h" | "--help" => {
                print_help();
                return;
            }
            "-V" | "--version" => {
                println!("pixsee {}", pixsee_update::current_version());
                return;
            }
            "--update-check" => {
                update_check = true;
            }
            _ => paths.push(PathBuf::from(arg)),
        }
    }

    if update_check {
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

    pixsee_ui::run_gui(paths);
}
