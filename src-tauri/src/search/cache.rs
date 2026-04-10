use lru::LruCache;
use std::num::NonZeroUsize;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::ipc::types::ClipItem;

const CACHE_TTL: Duration = Duration::from_secs(30);
const CACHE_CAPACITY: usize = 64;

struct CachedResult {
    items: Vec<ClipItem>,
    cached_at: Instant,
}

pub struct SearchCache {
    inner: Mutex<LruCache<String, CachedResult>>,
}

impl SearchCache {
    pub fn new() -> Self {
        let capacity = NonZeroUsize::new(CACHE_CAPACITY).unwrap();
        Self {
            inner: Mutex::new(LruCache::new(capacity)),
        }
    }

    pub fn get(&self, query: &str) -> Option<Vec<ClipItem>> {
        let mut cache = self.inner.lock().unwrap();
        let entry = cache.get(query)?;
        if entry.cached_at.elapsed() > CACHE_TTL {
            return None;
        }
        Some(entry.items.clone())
    }

    pub fn set(&self, query: String, items: Vec<ClipItem>) {
        let mut cache = self.inner.lock().unwrap();
        cache.put(
            query,
            CachedResult {
                items,
                cached_at: Instant::now(),
            },
        );
    }

    /// 新規クリップ追加時などにキャッシュ全体を無効化
    pub fn invalidate(&self) {
        let mut cache = self.inner.lock().unwrap();
        cache.clear();
    }
}

impl Default for SearchCache {
    fn default() -> Self {
        Self::new()
    }
}
