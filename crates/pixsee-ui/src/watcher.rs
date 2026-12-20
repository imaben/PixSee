//! Live filesystem watcher for the active gallery directory.

use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub struct DirectoryWatcher {
    watched_dir: Option<PathBuf>,
    _watcher: Option<RecommendedWatcher>,
    dirty: Arc<AtomicBool>,
}

impl Default for DirectoryWatcher {
    fn default() -> Self {
        Self {
            watched_dir: None,
            _watcher: None,
            dirty: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl DirectoryWatcher {
    pub fn watch(&mut self, dir: Option<&Path>) {
        if self.watched_dir.as_deref() == dir {
            return;
        }
        self._watcher = None;
        self.watched_dir = None;
        self.dirty.store(false, Ordering::Relaxed);

        let Some(target) = dir else {
            return;
        };

        let flag = Arc::clone(&self.dirty);
        if let Ok(mut watcher) =
            notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
                if let Ok(ev) = res {
                    if matches!(
                        ev.kind,
                        EventKind::Create(_) | EventKind::Remove(_) | EventKind::Modify(_)
                    ) {
                        flag.store(true, Ordering::Relaxed);
                    }
                }
            })
        {
            if watcher.watch(target, RecursiveMode::NonRecursive).is_ok() {
                self.watched_dir = Some(target.to_path_buf());
                self._watcher = Some(watcher);
            }
        }
    }

    pub fn take_dirty(&self) -> bool {
        self.dirty.swap(false, Ordering::Relaxed)
    }
}
