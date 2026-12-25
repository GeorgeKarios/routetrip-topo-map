//! A disk cache with a byte budget and a global cache-miss rate limit.
//!
//! Past the budget the cache stops writing and tiles are served uncached (simpler and safer than eviction: nothing
//! is ever deleted under a reader). The size is measured once at start and then kept as a running total.
use std::env;
use std::time::Instant;
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
};
use tokio::fs as files;

/// 2 GiB unless TOPO_TILE_CACHE_BYTES says otherwise.
pub const DEFAULT_BUDGET: u64 = 2 << 30;
/// Cache misses per second, all clients together (TOPO_TILE_MISS_RATE), and the burst allowed on top
/// (TOPO_TILE_MISS_BURST): enough for one person panning a map with a few terrain layers on.
pub const DEFAULT_MISS_RATE: f64 = 20.0;
pub const DEFAULT_MISS_BURST: f64 = 200.0;
/// Disk usage is counted in whole blocks of this size, as the file system does.
pub const BLOCK: u64 = 4096;

pub struct TileCache {
    root: PathBuf,
    budget: u64,
    used: AtomicU64,
    bucket: Mutex<Bucket>,
    /// Files being written right now: one writer per file at a time, so the running total can't count a file twice.
    writing: Mutex<HashSet<String>>,
}

struct Bucket {
    tokens: f64,
    rate: f64,
    burst: f64,
    at: Instant,
}

impl TileCache {
    /// Walks `root` once to learn how much is already there (a missing folder is empty).
    pub fn new(root: PathBuf, budget: u64, miss_rate: f64, miss_burst: f64) -> TileCache {
        let used = size_of(&root);
        TileCache {
            root,
            budget,
            used: AtomicU64::new(used),
            bucket: Mutex::new(Bucket {
                tokens: miss_burst,
                rate: miss_rate.max(0.0),
                burst: miss_burst.max(0.0),
                at: Instant::now(),
            }),
            writing: Mutex::new(HashSet::new()),
        }
    }

    /// Limits from the environment, defaults otherwise.
    pub fn from_env(root: PathBuf) -> TileCache {
        let num = |k: &str, d: f64| {
            env::var(k)
                .ok()
                .and_then(|v| v.trim().parse::<f64>().ok())
                .filter(|v| v.is_finite() && *v >= 0.0)
                .unwrap_or(d)
        };
        TileCache::new(
            root,
            num("TOPO_TILE_CACHE_BYTES", DEFAULT_BUDGET as f64) as u64,
            num("TOPO_TILE_MISS_RATE", DEFAULT_MISS_RATE),
            num("TOPO_TILE_MISS_BURST", DEFAULT_MISS_BURST),
        )
    }

    /// Bytes under the cache root, as far as this cache knows.
    #[cfg(test)]
    pub fn used(&self) -> u64 {
        self.used.load(Ordering::Relaxed)
    }

    /// A cached file (`rel` like "dem/12/2421/1623.png"), if there is one.
    pub async fn read(&self, rel: &str) -> Option<Vec<u8>> {
        files::read(self.root.join(rel)).await.ok()
    }

    /// May one more cache miss be worked out now? A global token bucket; false means answer "no tile for now".
    pub fn allow_miss(&self) -> bool {
        self.allow_miss_at(Instant::now())
    }

    pub fn allow_miss_at(&self, now: Instant) -> bool {
        let mut b = self.bucket.lock().unwrap_or_else(|e| e.into_inner());
        let dt = now.saturating_duration_since(b.at).as_secs_f64();
        b.tokens = (b.tokens + dt * b.rate).min(b.burst);
        b.at = b.at.max(now);
        if b.tokens >= 1.0 {
            b.tokens -= 1.0;
            true
        } else {
            false
        }
    }

    /// Keeps `bytes` at `rel`, unless that would take the cache past its budget. Written to a temporary file and
    /// renamed, so a reader never sees half a tile. True when it was written; a failure only costs the cache. While
    /// one write of a file is under way, others of the same file are skipped (false): the first one keeps it.
    pub async fn write(&self, rel: &str, bytes: &[u8]) -> bool {
        let Some(_turn) = Writing::claim(&self.writing, rel) else {
            return false;
        };
        let len = on_disk(bytes.len() as u64);
        let path = self.root.join(rel);
        // Only this writer touches `rel` until it is done, so the size read here is the one the rename replaces.
        let old = files::metadata(&path)
            .await
            .ok()
            .filter(|m| m.is_file())
            .map_or(0, |m| on_disk(m.len()));
        // Reserve only what the file grows by, first, so racing writers of different files can't overshoot the
        // budget together, and a same-size refresh at the budget still goes through.
        let grow = len.saturating_sub(old);
        if self
            .used
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |u| {
                (u.saturating_add(grow) <= self.budget).then_some(u + grow)
            })
            .is_err()
        {
            return false;
        }
        let ok = save(&path, bytes).await;
        // A smaller file gives the difference back; a failure gives the reservation back.
        self.release(if ok { old.saturating_sub(len) } else { grow });
        ok
    }

    /// Deletes the file at `rel` (if there is one) and gives its blocks back. Skipped while it is being written.
    #[cfg(test)]
    pub async fn remove(&self, rel: &str) {
        let Some(_turn) = Writing::claim(&self.writing, rel) else {
            return;
        };
        let path = self.root.join(rel);
        let Some(len) = files::metadata(&path)
            .await
            .ok()
            .filter(|m| m.is_file())
            .map(|m| on_disk(m.len()))
        else {
            return;
        };
        if files::remove_file(&path).await.is_ok() {
            self.release(len);
        }
    }

    fn release(&self, n: u64) {
        self.used.update(Ordering::Relaxed, Ordering::Relaxed, |u| {
            u.saturating_sub(n)
        });
    }
}

/// A file's claim on being written; dropped (also when the request is cancelled), it lets the next writer in.
struct Writing<'a> {
    set: &'a Mutex<HashSet<String>>,
    rel: String,
}

impl<'a> Writing<'a> {
    fn claim(set: &'a Mutex<HashSet<String>>, rel: &str) -> Option<Writing<'a>> {
        let mut s = set.lock().unwrap_or_else(|e| e.into_inner());
        s.insert(rel.to_owned()).then(|| Writing {
            set,
            rel: rel.to_owned(),
        })
    }
}

impl Drop for Writing<'_> {
    fn drop(&mut self) {
        self.set
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&self.rel);
    }
}

/// What a file of `len` bytes takes on disk: whole 4 KiB blocks, so thousands of small tiles count for what
/// they really use.
fn on_disk(len: u64) -> u64 {
    len.div_ceil(BLOCK) * BLOCK
}

fn size_of(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => size_of(&e.path()),
            Ok(t) if t.is_file() => e.metadata().map(|m| on_disk(m.len())).unwrap_or(0),
            _ => 0,
        })
        .sum()
}

async fn save(path: &Path, bytes: &[u8]) -> bool {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let Some(dir) = path.parent() else {
        return false;
    };
    if files::create_dir_all(dir).await.is_err() {
        return false;
    }
    let tmp = path.with_extension(format!(
        "{}.{}.tmp",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    let ok = files::write(&tmp, bytes).await.is_ok() && files::rename(&tmp, path).await.is_ok();
    if !ok {
        let _ = files::remove_file(&tmp).await; // a failed write or rename leaves nothing behind
    }
    ok
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::Arc;
    use std::time::Duration;

    pub(crate) fn tmp(tag: &str) -> PathBuf {
        static N: AtomicU64 = AtomicU64::new(0);
        std::env::temp_dir().join(format!(
            "rt-tilecache-{tag}-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ))
    }

    const B: u64 = BLOCK;

    #[tokio::test]
    async fn tilecache_stops_writing_past_its_budget_and_serves_what_it_has() {
        let c = TileCache::new(tmp("budget"), 3 * B, 1.0, 1.0);
        assert_eq!(c.used(), 0);
        assert!(c.write("a/1.png", &vec![1; 2 * B as usize]).await);
        assert!(
            !c.write("a/2.png", &vec![2; 2 * B as usize]).await,
            "2 + 2 blocks is over 3"
        );
        assert!(c.read("a/2.png").await.is_none());
        assert!(
            c.write("a/3.png", &[3; 40]).await,
            "exactly the budget: 40 bytes take a block"
        );
        assert_eq!(c.used(), 3 * B);
        assert_eq!(c.read("a/1.png").await.unwrap(), vec![1; 2 * B as usize]);
        // Replacing a file counts its new size, not both.
        let c = TileCache::new(tmp("replace"), 3 * B, 1.0, 1.0);
        assert!(c.write("x.png", &[0; 50]).await);
        assert!(c.write("x.png", &vec![0; B as usize + 1]).await);
        assert_eq!(c.used(), 2 * B);
        assert!(c.write("x.png", &[0; 50]).await);
        assert_eq!(c.used(), B);
    }

    #[tokio::test]
    async fn tilecache_refreshing_a_file_at_the_budget_reserves_only_the_growth() {
        let c = TileCache::new(tmp("refresh"), 2 * B, 1.0, 1.0);
        assert!(c.write("x.tile", &vec![1; 2 * B as usize]).await);
        assert!(
            c.write("x.tile", &vec![2; 2 * B as usize]).await,
            "same size at the budget"
        );
        assert_eq!(c.used(), 2 * B);
        assert!(
            !c.write("x.tile", &vec![3; 2 * B as usize + 1]).await,
            "one block more is over"
        );
        assert_eq!(c.read("x.tile").await.unwrap(), vec![2; 2 * B as usize]);
        assert!(c.write("x.tile", &[4; 10]).await, "smaller");
        assert_eq!(c.used(), B);
    }

    #[tokio::test]
    async fn tilecache_removes_a_file_and_gives_its_blocks_back() {
        let c = TileCache::new(tmp("remove"), 4 * B, 1.0, 1.0);
        assert!(c.write("a/x.tile", &vec![0; B as usize + 1]).await);
        assert_eq!(c.used(), 2 * B);
        c.remove("a/x.tile").await;
        assert!(c.read("a/x.tile").await.is_none());
        assert_eq!(c.used(), 0);
        c.remove("a/x.tile").await; // already gone: nothing changes
        assert_eq!(c.used(), 0);
    }

    #[tokio::test]
    async fn tilecache_counts_disk_blocks_not_bytes() {
        // a 100-byte tile still takes a 4 KiB block on disk; small proxy tiles must not slip past the budget.
        let root = tmp("blocks");
        let c = TileCache::new(root.clone(), 1 << 30, 1.0, 1.0);
        assert!(c.write("t/1.png", &[0; 100]).await);
        assert!(c.write("t/2.png", &vec![0; 4097]).await);
        assert_eq!(c.used(), 3 * B);
        assert_eq!(
            TileCache::new(root, 1 << 30, 1.0, 1.0).used(),
            3 * B,
            "and the same at start"
        );
    }

    #[tokio::test]
    async fn tilecache_counts_racing_first_writes_of_one_file_once() {
        // many requests for the same missing tile finish together; the file is on disk once.
        let c = Arc::new(TileCache::new(tmp("race"), 1 << 30, 1.0, 1.0));
        let writes = (0..16).map(|_| {
            let c = c.clone();
            async move { c.write("z/1/2/3.png", &[7; 300]).await }
        });
        futures_util::future::join_all(writes).await;
        assert_eq!(c.used(), B, "one file, one block");
        assert_eq!(c.read("z/1/2/3.png").await.unwrap(), vec![7; 300]);
    }

    #[tokio::test]
    async fn tilecache_learns_its_size_at_start() {
        let root = tmp("start");
        let c = TileCache::new(root.clone(), 10 * B, 1.0, 1.0);
        assert!(c.write("dem/1/2/3.png", &vec![0; 3 * B as usize]).await);
        assert!(
            c.write("terrain/v1/slope/1/2/3.png", &vec![0; 2 * B as usize])
                .await
        );
        let again = TileCache::new(root, 6 * B, 1.0, 1.0);
        assert_eq!(again.used(), 5 * B);
        assert!(!again.write("more.png", &vec![0; B as usize + 1]).await);
    }

    #[tokio::test]
    async fn tilecache_leaves_no_temporary_file_when_a_write_fails() {
        let root = tmp("fail");
        // A directory where the file should go: the rename fails.
        std::fs::create_dir_all(root.join("t/x.png/inside")).unwrap();
        let c = TileCache::new(root.clone(), 1 << 20, 1.0, 1.0);
        let before = c.used();
        assert!(!c.write("t/x.png", b"tile").await);
        assert_eq!(c.used(), before, "the reservation is given back");
        let names: Vec<String> = std::fs::read_dir(root.join("t"))
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["x.png".to_string()], "no .tmp left: {names:?}");
    }

    #[test]
    fn tilecache_rate_limits_misses_with_a_token_bucket() {
        let c = TileCache::new(tmp("rate"), 0, 2.0, 3.0);
        let t0 = Instant::now();
        assert!(
            c.allow_miss_at(t0) && c.allow_miss_at(t0) && c.allow_miss_at(t0),
            "the burst"
        );
        assert!(!c.allow_miss_at(t0), "then refused");
        assert!(
            c.allow_miss_at(t0 + Duration::from_millis(500)),
            "2 per second: one after 0.5 s"
        );
        assert!(!c.allow_miss_at(t0 + Duration::from_millis(500)));
        // A long pause refills only up to the burst.
        let later = t0 + Duration::from_secs(60);
        assert_eq!((0..10).filter(|_| c.allow_miss_at(later)).count(), 3);
        // Rate 0, burst 0: every miss refused.
        let off = TileCache::new(tmp("off"), 0, 0.0, 0.0);
        assert!(!off.allow_miss());
    }
}
