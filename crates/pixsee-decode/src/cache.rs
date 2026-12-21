//! Memory-bounded LRU decoded image cache + thumbnail cache + async preloader.

use crate::{decode_path, make_thumbnail, DecodedImage, DecodedThumbnail};
use anyhow::Result;
use lru::LruCache;
use parking_lot::Mutex;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct CacheKey {
    path: PathBuf,
    full_raw: bool,
}

struct ImageCacheInner {
    lru: LruCache<CacheKey, Arc<DecodedImage>>,
    total_bytes: usize,
    max_bytes: usize,
}

impl ImageCacheInner {
    fn new(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            lru: LruCache::new(NonZeroUsize::new(max_entries.max(4)).unwrap()),
            total_bytes: 0,
            max_bytes,
        }
    }

    fn get(&mut self, key: &CacheKey) -> Option<Arc<DecodedImage>> {
        self.lru.get(key).cloned()
    }

    fn insert(&mut self, key: CacheKey, img: Arc<DecodedImage>) {
        let size = img.approx_bytes();
        if let Some(old) = self.lru.put(key, img) {
            self.total_bytes = self.total_bytes.saturating_sub(old.approx_bytes());
        }
        self.total_bytes += size;

        // Evict oldest entries while over memory budget (always keep at least 2 entries).
        while self.total_bytes > self.max_bytes && self.lru.len() > 2 {
            if let Some((_, evicted)) = self.lru.pop_lru() {
                self.total_bytes = self.total_bytes.saturating_sub(evicted.approx_bytes());
            } else {
                break;
            }
        }
    }

    fn invalidate_path(&mut self, path: &Path) {
        for full in [false, true] {
            let key = CacheKey {
                path: path.to_path_buf(),
                full_raw: full,
            };
            if let Some(old) = self.lru.pop(&key) {
                self.total_bytes = self.total_bytes.saturating_sub(old.approx_bytes());
            }
        }
    }
}

pub struct DecodeCache {
    images: Mutex<ImageCacheInner>,
    thumbs: Mutex<LruCache<PathBuf, Arc<DecodedThumbnail>>>,
    preload_epoch: AtomicU64,
}

impl DecodeCache {
    /// Default 512 MiB decoded image budget + up to 400 filmstrip thumbnails.
    pub fn new(max_image_bytes: usize) -> Arc<Self> {
        Arc::new(Self {
            images: Mutex::new(ImageCacheInner::new(24, max_image_bytes)),
            thumbs: Mutex::new(LruCache::new(NonZeroUsize::new(400).unwrap())),
            preload_epoch: AtomicU64::new(0),
        })
    }

    pub fn get_cached(&self, path: &Path, full_raw: bool) -> Option<Arc<DecodedImage>> {
        let key = CacheKey {
            path: path.to_path_buf(),
            full_raw,
        };
        self.images.lock().get(&key)
    }

    pub fn get_thumb(&self, path: &Path) -> Option<Arc<DecodedThumbnail>> {
        self.thumbs.lock().get(path).cloned()
    }

    pub fn invalidate(&self, path: &Path) {
        self.images.lock().invalidate_path(path);
        self.thumbs.lock().pop(path);
    }

    /// Decode or fetch from cache synchronously (call inside `spawn_blocking`).
    pub fn load_or_decode(&self, path: &Path, full_raw: bool) -> Result<Arc<DecodedImage>> {
        if let Some(hit) = self.get_cached(path, full_raw) {
            return Ok(hit);
        }
        let decoded = Arc::new(decode_path(path, full_raw)?);
        let key = CacheKey {
            path: path.to_path_buf(),
            full_raw,
        };
        self.images.lock().insert(key, decoded.clone());

        // Populate filmstrip thumbnail opportunistically from already-decoded pixels.
        if self.thumbs.lock().peek(path).is_none() {
            if let Some(first) = decoded.frames.first() {
                let thumb = Arc::new(make_thumbnail(
                    &first.rgba,
                    first.width,
                    first.height,
                    144,
                    96,
                ));
                self.thumbs.lock().put(path.to_path_buf(), thumb);
            }
        }
        Ok(decoded)
    }

    /// Decode a lightweight filmstrip thumbnail without bloating the full-res cache.
    pub fn load_or_decode_thumb(&self, path: &Path) -> Option<Arc<DecodedThumbnail>> {
        if let Some(hit) = self.get_thumb(path) {
            return Some(hit);
        }
        if let Some(full) = self.get_cached(path, false) {
            if let Some(first) = full.frames.first() {
                let thumb = Arc::new(make_thumbnail(
                    &first.rgba,
                    first.width,
                    first.height,
                    144,
                    96,
                ));
                self.thumbs.lock().put(path.to_path_buf(), thumb.clone());
                return Some(thumb);
            }
        }
        let decoded = decode_path(path, false).ok()?;
        let first = decoded.frames.first()?;
        let thumb = Arc::new(make_thumbnail(
            &first.rgba,
            first.width,
            first.height,
            144,
            96,
        ));
        self.thumbs.lock().put(path.to_path_buf(), thumb.clone());
        Some(thumb)
    }

    /// Trigger background preloading for neighboring images (`+1, -1, +2, -2`),
    /// cancelling any older preload batch immediately.
    pub fn preload_neighbors(
        self: &Arc<Self>,
        rt: &tokio::runtime::Runtime,
        neighbors: Vec<PathBuf>,
        full_raw: bool,
    ) {
        let epoch = self.preload_epoch.fetch_add(1, Ordering::SeqCst) + 1;
        let cache = Arc::clone(self);
        rt.spawn(async move {
            for path in neighbors {
                if cache.preload_epoch.load(Ordering::SeqCst) != epoch {
                    return;
                }
                if cache.get_cached(&path, full_raw).is_some() {
                    continue;
                }
                let cache_clone = Arc::clone(&cache);
                let _ = tokio::task::spawn_blocking(move || {
                    let _ = cache_clone.load_or_decode(&path, full_raw);
                })
                .await;
            }
        });
    }
}
