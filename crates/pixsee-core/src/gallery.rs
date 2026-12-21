//! Directory image scanning, natural sorting, and active gallery navigation.

use crate::ImageFormatKind;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SortField {
    #[default]
    Name,
    Modified,
    Size,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SortDirection {
    #[default]
    Asc,
    Desc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SortOrder {
    pub field: SortField,
    pub direction: SortDirection,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageEntry {
    pub path: PathBuf,
    pub file_name: String,
    pub file_size: u64,
    pub modified: Option<SystemTime>,
    pub format: ImageFormatKind,
}

impl ImageEntry {
    pub fn from_path(path: PathBuf) -> Option<Self> {
        let format = ImageFormatKind::from_path(&path);
        if format == ImageFormatKind::Unknown {
            return None;
        }
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let meta = std::fs::metadata(&path).ok();
        let file_size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let modified = meta.and_then(|m| m.modified().ok());
        Some(Self {
            path,
            file_name,
            file_size,
            modified,
            format,
        })
    }
}

#[derive(Debug, Clone, Default)]
pub struct Gallery {
    pub directory: Option<PathBuf>,
    pub entries: Vec<ImageEntry>,
    pub current_index: Option<usize>,
    pub sort_order: SortOrder,
}

impl Gallery {
    pub fn new(sort_order: SortOrder) -> Self {
        Self {
            directory: None,
            entries: Vec::new(),
            current_index: None,
            sort_order,
        }
    }

    /// Open a single file (indexing its parent folder) or a directory (selecting its first image).
    pub fn open_path(&mut self, target: &Path) -> Option<&ImageEntry> {
        let canonical_target =
            std::fs::canonicalize(target).unwrap_or_else(|_| target.to_path_buf());
        if canonical_target.is_dir() {
            self.directory = Some(canonical_target.clone());
            self.entries = scan_dir_entries(&canonical_target, self.sort_order);
            self.current_index = if self.entries.is_empty() {
                None
            } else {
                Some(0)
            };
        } else {
            let dir = canonical_target.parent().map(Path::to_path_buf);
            self.directory = dir.clone();
            let mut entries = dir
                .as_deref()
                .map(|d| scan_dir_entries(d, self.sort_order))
                .unwrap_or_default();

            let found_idx = entries
                .iter()
                .position(|e| paths_match(&e.path, &canonical_target));
            if let Some(idx) = found_idx {
                self.entries = entries;
                self.current_index = Some(idx);
            } else if let Some(single) = ImageEntry::from_path(canonical_target) {
                entries.push(single);
                sort_entries(&mut entries, self.sort_order);
                self.current_index = Some(0);
                self.entries = entries;
            } else {
                self.entries.clear();
                self.current_index = None;
            }
        }
        self.current()
    }

    /// Open an explicit multi-file selection in one gallery (order preserved, no folder expand).
    /// Directories in the list are expanded in place; duplicates are skipped.
    pub fn open_paths(&mut self, paths: &[PathBuf]) -> Option<&ImageEntry> {
        let mut entries = Vec::new();
        for path in paths {
            let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.clone());
            if canonical.is_dir() {
                for entry in scan_dir_entries(&canonical, self.sort_order) {
                    if entries
                        .iter()
                        .any(|e: &ImageEntry| paths_match(&e.path, &entry.path))
                    {
                        continue;
                    }
                    entries.push(entry);
                }
            } else if let Some(entry) = ImageEntry::from_path(canonical) {
                if entries.iter().any(|e| paths_match(&e.path, &entry.path)) {
                    continue;
                }
                entries.push(entry);
            }
        }

        // Selection session: don't watch/refresh as a folder index.
        self.directory = None;
        self.entries = entries;
        self.current_index = if self.entries.is_empty() {
            None
        } else {
            Some(0)
        };
        self.current()
    }

    /// Re-scan the current directory, preserving the currently focused file if it still exists.
    pub fn refresh(&mut self) -> bool {
        let Some(dir) = self.directory.clone() else {
            return false;
        };
        let prev_path = self.current().map(|e| e.path.clone());
        let prev_idx = self.current_index.unwrap_or(0);
        let new_entries = scan_dir_entries(&dir, self.sort_order);
        let changed = new_entries.len() != self.entries.len()
            || new_entries.iter().zip(self.entries.iter()).any(|(a, b)| {
                a.path != b.path || a.file_size != b.file_size || a.modified != b.modified
            });

        self.entries = new_entries;
        if self.entries.is_empty() {
            self.current_index = None;
        } else if let Some(ref prev) = prev_path {
            if let Some(idx) = self.entries.iter().position(|e| paths_match(&e.path, prev)) {
                self.current_index = Some(idx);
            } else {
                self.current_index = Some(prev_idx.min(self.entries.len() - 1));
            }
        } else {
            self.current_index = Some(0);
        }
        changed
    }

    pub fn set_sort_order(&mut self, order: SortOrder) {
        if self.sort_order == order {
            return;
        }
        let active_path = self.current().map(|e| e.path.clone());
        self.sort_order = order;
        sort_entries(&mut self.entries, order);
        if let Some(path) = active_path {
            self.current_index = self
                .entries
                .iter()
                .position(|e| paths_match(&e.path, &path));
        }
    }

    pub fn current(&self) -> Option<&ImageEntry> {
        self.current_index.and_then(|idx| self.entries.get(idx))
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Option<&ImageEntry> {
        if self.entries.is_empty() {
            return None;
        }
        let next = match self.current_index {
            Some(i) => (i + 1) % self.entries.len(),
            None => 0,
        };
        self.current_index = Some(next);
        self.current()
    }

    pub fn prev(&mut self) -> Option<&ImageEntry> {
        if self.entries.is_empty() {
            return None;
        }
        let prev = match self.current_index {
            Some(i) => (i + self.entries.len() - 1) % self.entries.len(),
            None => 0,
        };
        self.current_index = Some(prev);
        self.current()
    }

    pub fn first(&mut self) -> Option<&ImageEntry> {
        if self.entries.is_empty() {
            return None;
        }
        self.current_index = Some(0);
        self.current()
    }

    pub fn last(&mut self) -> Option<&ImageEntry> {
        if self.entries.is_empty() {
            return None;
        }
        self.current_index = Some(self.entries.len() - 1);
        self.current()
    }

    pub fn select(&mut self, index: usize) -> Option<&ImageEntry> {
        if index < self.entries.len() {
            self.current_index = Some(index);
            self.current()
        } else {
            None
        }
    }

    /// Remove the current entry (e.g. after moving to Recycle Bin) and select the next neighbor.
    pub fn remove_current(&mut self) -> Option<&ImageEntry> {
        let idx = self.current_index?;
        if idx >= self.entries.len() {
            return None;
        }
        self.entries.remove(idx);
        if self.entries.is_empty() {
            self.current_index = None;
            None
        } else {
            self.current_index = Some(idx.min(self.entries.len() - 1));
            self.current()
        }
    }

    /// Update the path/name of the current entry after an in-place rename and re-sort.
    pub fn rename_current(&mut self, new_path: PathBuf) {
        if let Some(idx) = self.current_index {
            if let Some(updated) = ImageEntry::from_path(new_path.clone()) {
                self.entries[idx] = updated;
                sort_entries(&mut self.entries, self.sort_order);
                self.current_index = self
                    .entries
                    .iter()
                    .position(|e| paths_match(&e.path, &new_path));
            }
        }
    }

    /// Return neighbor paths prioritized for background preloading: `+1, -1, +2, -2`.
    pub fn preload_neighbors(&self, radius: usize) -> Vec<PathBuf> {
        let Some(idx) = self.current_index else {
            return Vec::new();
        };
        let n = self.entries.len();
        if n <= 1 {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(radius * 2);
        for offset in 1..=radius {
            let fwd = (idx + offset) % n;
            if fwd != idx && !out.contains(&self.entries[fwd].path) {
                out.push(self.entries[fwd].path.clone());
            }
            let bwd = (idx + n - (offset % n)) % n;
            if bwd != idx && !out.contains(&self.entries[bwd].path) {
                out.push(self.entries[bwd].path.clone());
            }
        }
        out
    }
}

pub fn scan_dir_entries(dir: &Path, sort_order: SortOrder) -> Vec<ImageEntry> {
    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut entries = Vec::new();
    for item in read_dir.flatten() {
        let path = item.path();
        if !path.is_file() {
            continue;
        }
        let format = ImageFormatKind::from_path(&path);
        if format == ImageFormatKind::Unknown {
            continue;
        }
        let file_name = item.file_name().to_string_lossy().into_owned();
        let meta = item.metadata().ok();
        let file_size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let modified = meta.and_then(|m| m.modified().ok());
        let canonical = std::fs::canonicalize(&path).unwrap_or(path);
        entries.push(ImageEntry {
            path: canonical,
            file_name,
            file_size,
            modified,
            format,
        });
    }
    sort_entries(&mut entries, sort_order);
    entries
}

pub fn sort_entries(entries: &mut [ImageEntry], order: SortOrder) {
    entries.sort_by(|a, b| {
        let cmp = match order.field {
            SortField::Name => natord::compare_ignore_case(&a.file_name, &b.file_name),
            SortField::Modified => a
                .modified
                .cmp(&b.modified)
                .then_with(|| natord::compare_ignore_case(&a.file_name, &b.file_name)),
            SortField::Size => a
                .file_size
                .cmp(&b.file_size)
                .then_with(|| natord::compare_ignore_case(&a.file_name, &b.file_name)),
        };
        match order.direction {
            SortDirection::Asc => cmp,
            SortDirection::Desc => match cmp {
                Ordering::Less => Ordering::Greater,
                Ordering::Greater => Ordering::Less,
                Ordering::Equal => Ordering::Equal,
            },
        }
    });
}

fn paths_match(a: &Path, b: &Path) -> bool {
    #[cfg(windows)]
    {
        a.to_string_lossy()
            .eq_ignore_ascii_case(&b.to_string_lossy())
    }
    #[cfg(not(windows))]
    {
        a == b
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_entry(name: &str, size: u64) -> ImageEntry {
        ImageEntry {
            path: PathBuf::from(name),
            file_name: name.to_string(),
            file_size: size,
            modified: None,
            format: ImageFormatKind::Png,
        }
    }

    #[test]
    fn natural_sorting_places_img2_before_img10() {
        let mut items = vec![
            make_entry("img10.png", 100),
            make_entry("img2.png", 300),
            make_entry("img1.png", 200),
        ];
        sort_entries(&mut items, SortOrder::default());
        let names: Vec<_> = items.iter().map(|e| e.file_name.as_str()).collect();
        assert_eq!(names, vec!["img1.png", "img2.png", "img10.png"]);
    }

    #[test]
    fn preload_neighbors_interleaves_forward_and_backward() {
        let mut g = Gallery::new(SortOrder::default());
        g.entries = (0..5)
            .map(|i| make_entry(&format!("{i}.png"), 10))
            .collect();
        g.current_index = Some(2);
        let neighbors: Vec<String> = g
            .preload_neighbors(2)
            .into_iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        assert_eq!(neighbors, vec!["3.png", "1.png", "4.png", "0.png"]);
    }

    #[test]
    fn remove_current_selects_seamless_next() {
        let mut g = Gallery::new(SortOrder::default());
        g.entries = vec![
            make_entry("a.png", 1),
            make_entry("b.png", 1),
            make_entry("c.png", 1),
        ];
        g.current_index = Some(1);
        let next = g.remove_current().unwrap();
        assert_eq!(next.file_name, "c.png");
        let prev = g.remove_current().unwrap();
        assert_eq!(prev.file_name, "a.png");
        assert!(g.remove_current().is_none());
    }

    #[test]
    fn open_paths_preserves_order_without_folder_expand() {
        use std::fs;
        use std::time::{SystemTime, UNIX_EPOCH};

        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("pixsee-open-paths-{stamp}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.png");
        let b = dir.join("b.png");
        let c = dir.join("c.png");
        // Minimal valid 1x1 PNG
        let png = [
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00,
            0x00, 0x90, 0x77, 0x53, 0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x08,
            0xD7, 0x63, 0xF8, 0xCF, 0xC0, 0x00, 0x00, 0x00, 0x03, 0x00, 0x01, 0x00, 0x05, 0xFE,
            0x02, 0xFE, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
        ];
        fs::write(&a, png).unwrap();
        fs::write(&b, png).unwrap();
        fs::write(&c, png).unwrap();

        let mut g = Gallery::new(SortOrder::default());
        assert!(g.open_paths(&[c.clone(), a.clone()]).is_some());
        assert_eq!(g.len(), 2);
        assert_eq!(g.entries[0].path, std::fs::canonicalize(&c).unwrap_or(c));
        assert_eq!(g.entries[1].path, std::fs::canonicalize(&a).unwrap_or(a));
        assert!(g.directory.is_none());
        assert!(!g.refresh());

        let _ = fs::remove_dir_all(&dir);
    }
}
