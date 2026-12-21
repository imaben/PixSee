//! Single-instance forwarding so Explorer / Finder multi-select "Open" (one process per
//! file) merges into one window.
//!
//! The first process owns a per-user local socket (named pipe on Windows). Later launches
//! connect, hand over their paths, and exit.

use interprocess::local_socket::{
    prelude::*, GenericFilePath, GenericNamespaced, ListenerOptions, Stream,
};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

pub enum Role {
    /// This process owns the window(s). Receives paths forwarded by later launches.
    Primary(Option<Receiver<Vec<PathBuf>>>),
    /// Paths were handed to a running instance; the caller should exit.
    Forwarded,
}

fn socket_key() -> String {
    let user = std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_else(|_| "user".to_string());
    let sanitized: String = user
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    format!("pixsee-ipc-{sanitized}")
}

fn connect() -> std::io::Result<Stream> {
    let key = socket_key();
    if GenericNamespaced::is_supported() {
        use interprocess::local_socket::ToNsName;
        Stream::connect(key.to_ns_name::<GenericNamespaced>()?)
    } else {
        use interprocess::local_socket::ToFsName;
        let path = std::env::temp_dir().join(format!("{key}.sock"));
        Stream::connect(path.to_fs_name::<GenericFilePath>()?)
    }
}

fn bind() -> std::io::Result<interprocess::local_socket::Listener> {
    let key = socket_key();
    if GenericNamespaced::is_supported() {
        use interprocess::local_socket::ToNsName;
        ListenerOptions::new()
            .name(key.to_ns_name::<GenericNamespaced>()?)
            .create_sync()
    } else {
        use interprocess::local_socket::ToFsName;
        let path = std::env::temp_dir().join(format!("{key}.sock"));
        // Safe: we only bind after a failed connect, so any existing file is stale.
        ListenerOptions::new()
            .name(path.to_fs_name::<GenericFilePath>()?)
            .try_overwrite(true)
            .create_sync()
    }
}

pub(crate) fn absolutize(paths: &[PathBuf]) -> Vec<PathBuf> {
    paths
        .iter()
        .map(|p| std::path::absolute(p).unwrap_or_else(|_| p.clone()))
        .collect()
}

fn forward(paths: &[PathBuf]) -> std::io::Result<()> {
    let mut stream = connect()?;
    for p in absolutize(paths) {
        let line = p.to_string_lossy();
        // Paths cannot contain newlines on supported platforms in practice; skip if they do.
        if line.contains('\n') {
            continue;
        }
        stream.write_all(line.as_bytes())?;
        stream.write_all(b"\n")?;
    }
    stream.flush()?;
    Ok(())
}

/// Decide whether this process is the primary instance or should forward and exit.
pub fn acquire(paths: &[PathBuf]) -> Role {
    // Several processes may start at the same instant: loop connect → bind until one wins.
    for _ in 0..40 {
        if forward(paths).is_ok() {
            return Role::Forwarded;
        }
        match bind() {
            Ok(listener) => {
                let (tx, rx) = channel::<Vec<PathBuf>>();
                std::thread::Builder::new()
                    .name("pixsee-ipc".into())
                    .spawn(move || {
                        for conn in listener.incoming().flatten() {
                            let mut batch = Vec::new();
                            for line in BufReader::new(conn).lines().map_while(Result::ok) {
                                if !line.is_empty() {
                                    batch.push(PathBuf::from(line));
                                }
                            }
                            if tx.send(batch).is_err() {
                                break;
                            }
                        }
                    })
                    .ok();
                return Role::Primary(Some(rx));
            }
            Err(err) if err.kind() == std::io::ErrorKind::AddrInUse => {
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(err) => {
                tracing::warn!("single-instance disabled: {err}");
                return Role::Primary(None);
            }
        }
    }
    Role::Primary(None)
}
