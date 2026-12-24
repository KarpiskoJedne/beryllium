//! Background chunk storage engine (Phase 6).
//!
//! One dedicated writer thread owns the WAL and performs compression plus
//! copy-on-write chunk record replacement. One or more dedicated reader
//! threads decode chunk records into `Chunk`s. Producers only enqueue into
//! bounded lock-free queues, so simulation and network threads never block on
//! disk I/O.

use crate::backend::{IoContext, StorageBackend, StorageStats};
use crate::format::{
    CHUNK_RECORD_HEADER_SIZE, CHUNKS_DIR, FORMAT_FILE, STORAGE_FORMAT_VERSION, StorageFormat,
    WAL_FILE, decode_chunk_record, encode_chunk_record,
};
use crate::wal::{self, Wal};
use beryllium_core::queue::BoundedQueue;
use beryllium_core::region::REGION_SIZE_CHUNKS;
use beryllium_world::Chunk;
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::thread::{self, JoinHandle, Thread};
use std::time::{Duration, Instant};
use tracing::{debug, warn};

/// Configuration for opening a storage engine.
#[derive(Debug, Default)]
pub struct StorageConfig {
    /// World directory containing `format.bin`, `wal.log` and `chunks/`.
    pub root: PathBuf,
    /// Format used when creating a new world; an existing `format.bin` is
    /// authoritative on reopen.
    pub format: StorageFormat,
    /// Number of dedicated chunk-loading threads (writer is always 1).
    pub read_workers: usize,
    /// Capacity of each bounded background queue.
    pub queue_capacity: usize,
    /// Prefer io_uring on Linux; falls back automatically if unavailable.
    pub use_io_uring: bool,
    /// Storage backend for reading/writing chunk records. Defaults to
    /// `BrstBackend` (Beryllium's native BRST format).
    pub backend: Option<Box<dyn StorageBackend>>,
}

impl StorageConfig {
    pub fn new() -> Self {
        Self::default()
    }
}

/// Storage engine error.
#[derive(Debug)]
pub enum StorageError {
    Io(io::Error),
    QueueFull,
    Shutdown,
    Timeout,
    Corrupt(String),
}

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "storage I/O error: {error}"),
            Self::QueueFull => write!(f, "storage background queue is full"),
            Self::Shutdown => write!(f, "storage engine is shut down"),
            Self::Timeout => write!(f, "timed out waiting for storage operation"),
            Self::Corrupt(message) => write!(f, "corrupt storage data: {message}"),
        }
    }
}

impl std::error::Error for StorageError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<io::Error> for StorageError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// A chunk load result delivered asynchronously by a reader thread.
#[derive(Debug)]
pub struct LoadedChunk {
    pub request_id: u64,
    pub chunk_x: i32,
    pub chunk_z: i32,
    pub result: Result<Option<Chunk>, String>,
}

enum WriteJob {
    Save { chunk: Chunk, seq: u64 },
}

struct LoadJob {
    request_id: u64,
    chunk_x: i32,
    chunk_z: i32,
}

struct StorageInner {
    root: PathBuf,
    format: StorageFormat,
    write_jobs: BoundedQueue<WriteJob>,
    load_jobs: BoundedQueue<LoadJob>,
    load_results: BoundedQueue<LoadedChunk>,
    write_errors: BoundedQueue<String>,
    pending_saves: AtomicUsize,
    pending_loads: AtomicUsize,
    next_request: AtomicU64,
    shutdown: AtomicBool,
    stats: Arc<StorageStats>,
}

/// Cloneable non-blocking handle to a storage engine.
#[derive(Clone)]
pub struct StorageHandle {
    inner: Arc<StorageInner>,
    workers: Arc<[Thread]>,
}

impl StorageHandle {
    fn wake_workers(&self) {
        for worker in self.workers.iter() {
            worker.unpark();
        }
    }

    /// Enqueue a chunk snapshot for background compression and CoW save.
    pub fn save_chunk(&self, chunk: Chunk) -> Result<u64, StorageError> {
        if self.inner.shutdown.load(Ordering::Acquire) {
            return Err(StorageError::Shutdown);
        }
        let seq = self.inner.next_request.fetch_add(1, Ordering::AcqRel) + 1;
        self.inner.pending_saves.fetch_add(1, Ordering::Release);
        match self
            .inner
            .write_jobs
            .try_push(WriteJob::Save { chunk, seq })
        {
            Ok(()) => {
                self.wake_workers();
                Ok(seq)
            }
            Err(_) => {
                self.inner.pending_saves.fetch_sub(1, Ordering::Release);
                Err(StorageError::QueueFull)
            }
        }
    }

    /// Enqueue a chunk load and return its request id.
    pub fn request_load(&self, chunk_x: i32, chunk_z: i32) -> Result<u64, StorageError> {
        if self.inner.shutdown.load(Ordering::Acquire) {
            return Err(StorageError::Shutdown);
        }
        let request_id = self.inner.next_request.fetch_add(1, Ordering::AcqRel) + 1;
        self.inner.pending_loads.fetch_add(1, Ordering::Release);
        let job = LoadJob {
            request_id,
            chunk_x,
            chunk_z,
        };
        match self.inner.load_jobs.try_push(job) {
            Ok(()) => {
                self.wake_workers();
                Ok(request_id)
            }
            Err(_) => {
                self.inner.pending_loads.fetch_sub(1, Ordering::Release);
                Err(StorageError::QueueFull)
            }
        }
    }

    /// Non-blocking receive of one completed load.
    pub fn try_recv_loaded(&self) -> Option<LoadedChunk> {
        self.inner.load_results.try_pop()
    }

    /// Block until every queued save completes (or the first save error is
    /// reported). Never call this from a simulation tick.
    pub fn flush(&self) -> Result<(), StorageError> {
        let deadline = Instant::now() + Duration::from_secs(30);
        while self.inner.pending_saves.load(Ordering::Acquire) > 0
            || !self.inner.write_jobs.is_empty()
        {
            if Instant::now() >= deadline {
                return Err(StorageError::Timeout);
            }
            thread::sleep(Duration::from_micros(100));
        }
        let mut first_error = None;
        while let Some(message) = self.inner.write_errors.try_pop() {
            if first_error.is_none() {
                first_error = Some(message);
            }
        }
        match first_error {
            Some(message) => Err(StorageError::Corrupt(message)),
            None => Ok(()),
        }
    }

    /// Blocking load helper for startup/tests. Simulation threads should use
    /// `request_load` + `try_recv_loaded` instead.
    pub fn load_chunk_blocking(
        &self,
        chunk_x: i32,
        chunk_z: i32,
    ) -> Result<Option<Chunk>, StorageError> {
        let request_id = self.request_load(chunk_x, chunk_z)?;
        let start = Instant::now();
        let deadline = start + Duration::from_secs(30);
        let restore_deadline = deadline;
        let mut idle_since = None;

        loop {
            if let Some(loaded) = self.inner.load_results.try_pop() {
                idle_since = None;
                if loaded.request_id == request_id {
                    return loaded.result.map_err(StorageError::Corrupt);
                }

                // Another caller's result: put it back promptly instead of
                // holding it while waiting, so concurrent blocking loads do
                // not lose each other's completions.
                let mut value = loaded;
                loop {
                    match self.inner.load_results.try_push(value) {
                        Ok(()) => break,
                        Err(returned) => {
                            value = returned;
                            if Instant::now() >= restore_deadline {
                                return Err(StorageError::Timeout);
                            }
                            thread::sleep(Duration::from_micros(50));
                        }
                    }
                }
                thread::sleep(Duration::from_micros(20));
                continue;
            }

            if self.inner.pending_loads.load(Ordering::Acquire) == 0 {
                let idle = *idle_since.get_or_insert_with(Instant::now);
                if idle.elapsed() >= Duration::from_millis(100) {
                    return Err(StorageError::Corrupt(
                        "load result missing from result queue".to_string(),
                    ));
                }
            } else {
                idle_since = None;
            }
            if Instant::now() >= deadline {
                return Err(StorageError::Timeout);
            }
            thread::sleep(Duration::from_micros(100));
        }
    }

    pub fn stats(&self) -> &StorageStats {
        &self.inner.stats
    }

    pub fn root(&self) -> &Path {
        &self.inner.root
    }

    pub fn format(&self) -> &StorageFormat {
        &self.inner.format
    }

    pub fn is_shutdown(&self) -> bool {
        self.inner.shutdown.load(Ordering::Acquire)
    }
}

/// Owned background storage engine; dropping it flushes and joins workers.
pub struct Storage {
    inner: Arc<StorageInner>,
    workers: Arc<[Thread]>,
    joins: Option<Vec<JoinHandle<()>>>,
}

impl Storage {
    /// Open or create the world directory, replay any WAL entries, and start
    /// the background worker threads.
    pub fn open(config: StorageConfig) -> Result<Self, StorageError> {
        fs::create_dir_all(&config.root)?;
        fs::create_dir_all(config.root.join(CHUNKS_DIR))?;

        let format_path = config.root.join(FORMAT_FILE);
        let format = if format_path.exists() {
            let bytes = fs::read(&format_path)?;
            StorageFormat::decode_file(&bytes)?
        } else {
            let format = StorageFormat {
                version: STORAGE_FORMAT_VERSION,
                compression: config.format.compression,
                chunk_record_size: CHUNK_RECORD_HEADER_SIZE,
            };
            let bytes = format.encode_file();
            let tmp = config.root.join(format!("{FORMAT_FILE}.tmp"));
            {
                use std::io::Write;
                let mut file = OpenOptions::new()
                    .create(true)
                    .write(true)
                    .truncate(true)
                    .open(&tmp)?;
                file.write_all(&bytes)?;
                file.sync_all()?;
            }
            fs::rename(&tmp, &format_path)?;
            format
        };

        let stats = Arc::new(StorageStats::default());
        let mut replay_io = IoContext::new(Arc::clone(&stats), config.use_io_uring);
        replay_wal(&config.root, &mut replay_io, &stats)?;

        let queue_capacity = config.queue_capacity.max(16);
        let read_workers = config.read_workers.max(1);
        let inner = Arc::new(StorageInner {
            root: config.root.clone(),
            format,
            write_jobs: BoundedQueue::with_capacity(queue_capacity),
            load_jobs: BoundedQueue::with_capacity(queue_capacity),
            load_results: BoundedQueue::with_capacity(queue_capacity.saturating_mul(2)),
            write_errors: BoundedQueue::with_capacity(64),
            pending_saves: AtomicUsize::new(0),
            pending_loads: AtomicUsize::new(0),
            next_request: AtomicU64::new(0),
            shutdown: AtomicBool::new(false),
            stats: Arc::clone(&stats),
        });

        let wal_path = config.root.join(WAL_FILE);
        let mut writer_wal = Wal::open(&wal_path)?;
        writer_wal.truncate()?;
        let writer_io = IoContext::new(Arc::clone(&stats), config.use_io_uring);

        let mut joins = Vec::with_capacity(1 + read_workers);
        let mut threads = Vec::with_capacity(1 + read_workers);
        let writer_inner = Arc::clone(&inner);
        let writer_join = thread::Builder::new()
            .name("beryllium-storage-writer".to_string())
            .spawn(move || writer_loop(writer_inner, writer_io, writer_wal))?;
        threads.push(writer_join.thread().clone());
        joins.push(writer_join);

        for index in 0..read_workers {
            let reader_io = IoContext::new(Arc::clone(&stats), config.use_io_uring);
            let reader_inner = Arc::clone(&inner);
            let reader_join = thread::Builder::new()
                .name(format!("beryllium-storage-reader-{index}"))
                .spawn(move || reader_loop(reader_inner, reader_io))?;
            threads.push(reader_join.thread().clone());
            joins.push(reader_join);
        }

        Ok(Self {
            inner,
            workers: Arc::from(threads),
            joins: Some(joins),
        })
    }

    pub fn handle(&self) -> StorageHandle {
        StorageHandle {
            inner: Arc::clone(&self.inner),
            workers: Arc::clone(&self.workers),
        }
    }

    pub fn stats(&self) -> &StorageStats {
        &self.inner.stats
    }

    pub fn io_uring_active(&self) -> bool {
        self.inner.stats.io_uring_active()
    }

    pub fn format(&self) -> &StorageFormat {
        &self.inner.format
    }

    pub fn flush(&self) -> Result<(), StorageError> {
        self.handle().flush()
    }

    pub fn shutdown(mut self) -> Result<(), StorageError> {
        self.shutdown_inner()
    }

    fn shutdown_inner(&mut self) -> Result<(), StorageError> {
        let flush_result = self.handle().flush();
        self.inner.shutdown.store(true, Ordering::Release);
        if let Some(joins) = self.joins.take() {
            for worker in self.workers.iter() {
                worker.unpark();
            }
            for join in joins {
                if join.join().is_err() {
                    warn!("storage worker thread panicked");
                }
            }
        }
        flush_result
    }
}

impl Drop for Storage {
    fn drop(&mut self) {
        if self.joins.is_some() {
            let _ = self.shutdown_inner();
        }
    }
}

/// Relative path of a per-chunk record, sharded by 8×8-chunk region grid.
pub fn chunk_record_relative_path(chunk_x: i32, chunk_z: i32) -> PathBuf {
    let region_x = chunk_x.div_euclid(REGION_SIZE_CHUNKS);
    let region_z = chunk_z.div_euclid(REGION_SIZE_CHUNKS);
    PathBuf::from(CHUNKS_DIR)
        .join(format!("r.{region_x}.{region_z}"))
        .join(format!("c.{chunk_x}.{chunk_z}.brc"))
}

fn chunk_path(root: &Path, chunk_x: i32, chunk_z: i32) -> PathBuf {
    root.join(chunk_record_relative_path(chunk_x, chunk_z))
}

fn temp_path(root: &Path, chunk_x: i32, chunk_z: i32, seq: u64) -> PathBuf {
    let final_path = chunk_record_relative_path(chunk_x, chunk_z);
    let file_name = final_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("chunk.brc");
    let parent = final_path.parent().unwrap_or_else(|| Path::new(CHUNKS_DIR));
    root.join(parent).join(format!("{file_name}.{seq}.tmp"))
}

fn replay_wal(root: &Path, io: &mut IoContext, stats: &StorageStats) -> Result<(), StorageError> {
    let entries = wal::recover(root.join(WAL_FILE))?;
    if entries.is_empty() {
        return Ok(());
    }
    for entry in &entries {
        let chunk = decode_chunk_record(&entry.data)?;
        if chunk.chunk_x != entry.chunk_x || chunk.chunk_z != entry.chunk_z {
            return Err(StorageError::Corrupt(
                "WAL entry coordinates do not match chunk record".to_string(),
            ));
        }
        let path = chunk_path(root, entry.chunk_x, entry.chunk_z);
        let tmp = temp_path(root, entry.chunk_x, entry.chunk_z, entry.seq);
        io.write_atomic(&path, &tmp, &entry.data)?;
        stats.wal_replays.fetch_add(1, Ordering::Relaxed);
        debug!(
            seq = entry.seq,
            chunk_x = entry.chunk_x,
            chunk_z = entry.chunk_z,
            "replayed WAL entry"
        );
    }
    let mut wal = Wal::open(root.join(WAL_FILE))?;
    wal.truncate()?;
    Ok(())
}

fn writer_loop(inner: Arc<StorageInner>, mut io: IoContext, mut wal: Wal) {
    loop {
        while let Some(job) = inner.write_jobs.try_pop() {
            let WriteJob::Save { chunk, seq } = job;
            let result = save_chunk_job(&inner, &mut io, &mut wal, &chunk, seq);
            if let Err(error) = result {
                inner.stats.save_errors.fetch_add(1, Ordering::Relaxed);
                warn!(
                    %error,
                    chunk_x = chunk.chunk_x,
                    chunk_z = chunk.chunk_z,
                    "chunk save failed"
                );
                let message = format!(
                    "chunk ({}, {}) save failed: {error}",
                    chunk.chunk_x, chunk.chunk_z
                );
                let _ = inner.write_errors.try_push(message);
            }
            inner.pending_saves.fetch_sub(1, Ordering::Release);
        }

        if inner.shutdown.load(Ordering::Acquire) && inner.write_jobs.is_empty() {
            break;
        }
        thread::park_timeout(Duration::from_millis(50));
    }
}

fn save_chunk_job(
    inner: &StorageInner,
    io: &mut IoContext,
    wal: &mut Wal,
    chunk: &Chunk,
    seq: u64,
) -> io::Result<()> {
    let record = encode_chunk_record(chunk, inner.format.compression)?;
    let path = chunk_path(&inner.root, chunk.chunk_x, chunk.chunk_z);
    let tmp = temp_path(&inner.root, chunk.chunk_x, chunk.chunk_z, seq);

    // Write-ahead: make the record durable in the WAL before replacing the
    // old chunk record with an atomic CoW rename.
    wal.append_entry(seq, chunk.chunk_x, chunk.chunk_z, &record)?;
    io.write_atomic(&path, &tmp, &record)?;
    wal.truncate()?;
    inner.stats.chunks_saved.fetch_add(1, Ordering::Relaxed);
    Ok(())
}

fn reader_loop(inner: Arc<StorageInner>, mut io: IoContext) {
    loop {
        while let Some(job) = inner.load_jobs.try_pop() {
            let result = load_chunk_file(&inner.root, &mut io, job.chunk_x, job.chunk_z);
            match &result {
                Ok(Some(_)) => {
                    inner.stats.chunks_loaded.fetch_add(1, Ordering::Relaxed);
                }
                Ok(None) => {}
                Err(error) => {
                    inner.stats.load_errors.fetch_add(1, Ordering::Relaxed);
                    warn!(
                        %error,
                        chunk_x = job.chunk_x,
                        chunk_z = job.chunk_z,
                        "chunk load failed"
                    );
                }
            }
            let loaded = LoadedChunk {
                request_id: job.request_id,
                chunk_x: job.chunk_x,
                chunk_z: job.chunk_z,
                result,
            };
            let mut pending = Some(loaded);
            while let Some(value) = pending.take() {
                match inner.load_results.try_push(value) {
                    Ok(()) => break,
                    Err(returned) => {
                        if inner.shutdown.load(Ordering::Acquire) {
                            break;
                        }
                        pending = Some(returned);
                        thread::park_timeout(Duration::from_micros(200));
                    }
                }
            }
            inner.pending_loads.fetch_sub(1, Ordering::Release);
        }

        if inner.shutdown.load(Ordering::Acquire) && inner.load_jobs.is_empty() {
            break;
        }
        thread::park_timeout(Duration::from_millis(50));
    }
}

fn load_chunk_file(
    root: &Path,
    io: &mut IoContext,
    chunk_x: i32,
    chunk_z: i32,
) -> Result<Option<Chunk>, String> {
    let path = chunk_path(root, chunk_x, chunk_z);
    match io.read_file(&path) {
        Ok(bytes) => {
            let chunk = decode_chunk_record(&bytes).map_err(|error| error.to_string())?;
            if chunk.chunk_x != chunk_x || chunk.chunk_z != chunk_z {
                return Err("chunk record coordinates do not match path".to_string());
            }
            Ok(Some(chunk))
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::Compression;
    use crate::wal::WalEntry;
    use std::sync::atomic::AtomicU64;

    fn temp_world(tag: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!("beryllium-store-{tag}-{}-{n}", std::process::id()))
    }

    fn sample_chunk(cx: i32, cz: i32, block_id: i32) -> Chunk {
        let mut chunk = Chunk::new(cx, cz);
        for x in 0..16 {
            for z in 0..16 {
                chunk.set_block(x, 64, z, block_id);
            }
        }
        chunk.set_block(7, 70, 9, block_id + 1);
        chunk
    }

    #[test]
    fn async_save_load_roundtrip_all_compressions() {
        for compression in [Compression::None, Compression::Lz4, Compression::Zstd] {
            let root = temp_world("roundtrip");
            let _ = fs::remove_dir_all(&root);
            let config = StorageConfig {
                root: root.clone(),
                format: StorageFormat {
                    compression,
                    ..StorageFormat::default()
                },
                use_io_uring: true,
                ..StorageConfig::default()
            };
            let storage = Storage::open(config).unwrap();
            let handle = storage.handle();
            let chunk = sample_chunk(-2, 3, 11);
            handle.save_chunk(chunk.clone()).unwrap();
            storage.flush().unwrap();
            assert_eq!(storage.stats().chunks_saved(), 1);
            let loaded = handle.load_chunk_blocking(-2, 3).unwrap().unwrap();
            assert_eq!(loaded.chunk_x, -2);
            assert_eq!(loaded.chunk_z, 3);
            assert_eq!(loaded.blocks, chunk.blocks);
            assert!(
                handle.load_chunk_blocking(99, 99).unwrap().is_none(),
                "missing chunk must load as None"
            );
            let stats = storage.stats();
            assert!(
                stats.io_uring_writes() > 0 || stats.fallback_writes() > 0,
                "save must use io_uring or fallback"
            );
            assert!(
                stats.io_uring_reads() > 0 || stats.fallback_reads() > 0,
                "load must use io_uring or fallback"
            );
            storage.shutdown().unwrap();

            // Reopen and verify persistence through a fresh engine.
            let storage = Storage::open(StorageConfig {
                root: root.clone(),
                use_io_uring: true,
                ..StorageConfig::default()
            })
            .unwrap();
            let loaded = storage
                .handle()
                .load_chunk_blocking(-2, 3)
                .unwrap()
                .unwrap();
            assert_eq!(loaded.blocks, chunk.blocks);
            storage.shutdown().unwrap();
            let _ = fs::remove_dir_all(&root);
        }
    }

    #[test]
    fn wal_replay_recovers_uninstalled_chunk() {
        let root = temp_world("wal");
        let _ = fs::remove_dir_all(&root);
        let storage = Storage::open(StorageConfig {
            root: root.clone(),
            ..StorageConfig::default()
        })
        .unwrap();
        let chunk = sample_chunk(0, 0, 1);
        storage.handle().save_chunk(chunk.clone()).unwrap();
        storage.shutdown().unwrap();

        // Simulate a crash after a durable WAL append and before CoW install:
        // remove the chunk record and append a newer record to wal.log.
        let record_path = root.join(chunk_record_relative_path(0, 0));
        fs::remove_file(&record_path).unwrap();

        let mut newer = chunk.clone();
        newer.set_block(7, 70, 9, 42);
        let record = encode_chunk_record(&newer, Compression::Lz4).unwrap();
        let wal_path = root.join(WAL_FILE);
        let mut wal = Wal::open(&wal_path).unwrap();
        wal.append(&WalEntry {
            seq: 1,
            chunk_x: 0,
            chunk_z: 0,
            data: record,
        })
        .unwrap();
        drop(wal);

        let storage = Storage::open(StorageConfig {
            root: root.clone(),
            ..StorageConfig::default()
        })
        .unwrap();
        assert!(storage.stats().wal_replays() >= 1);
        let loaded = storage.handle().load_chunk_blocking(0, 0).unwrap().unwrap();
        assert_eq!(loaded.get_block(7, 70, 9), Some(42));
        storage.shutdown().unwrap();
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn corrupt_chunk_record_surfaces_as_load_error() {
        let root = temp_world("corrupt");
        let _ = fs::remove_dir_all(&root);
        let storage = Storage::open(StorageConfig {
            root: root.clone(),
            ..StorageConfig::default()
        })
        .unwrap();
        let chunk = sample_chunk(1, 1, 5);
        storage.handle().save_chunk(chunk).unwrap();
        storage.flush().unwrap();

        let path = root.join(chunk_record_relative_path(1, 1));
        let mut bytes = fs::read(&path).unwrap();
        let last = bytes.len() - 1;
        bytes[last] ^= 0x55;
        fs::write(&path, bytes).unwrap();

        let error = storage.handle().load_chunk_blocking(1, 1).unwrap_err();
        assert!(matches!(error, StorageError::Corrupt(_)));
        assert!(storage.stats().load_errors() >= 1);
        storage.shutdown().unwrap();
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn concurrent_blocking_loads_all_complete() {
        let root = temp_world("concurrent-loads");
        let _ = fs::remove_dir_all(&root);
        let storage = Storage::open(StorageConfig {
            root: root.clone(),
            format: StorageFormat {
                compression: Compression::Lz4,
                ..StorageFormat::default()
            },
            read_workers: 2,
            queue_capacity: 64,
            use_io_uring: true,
            ..StorageConfig::default()
        })
        .unwrap();
        let handle = storage.handle();
        for index in 0..8 {
            let chunk = sample_chunk(index, index, index + 1);
            handle.save_chunk(chunk).unwrap();
        }
        storage.flush().unwrap();

        let mut workers = Vec::new();
        for index in 0..8 {
            let handle = handle.clone();
            workers.push(std::thread::spawn(move || {
                let loaded = handle
                    .load_chunk_blocking(index, index)
                    .unwrap()
                    .expect("saved chunk present");
                assert_eq!(loaded.chunk_x, index);
                assert_eq!(loaded.chunk_z, index);
                assert_eq!(loaded.get_block(7, 70, 9), Some(index + 2));
            }));
        }
        for worker in workers {
            worker.join().expect("loader thread");
        }
        storage.shutdown().unwrap();
        let _ = fs::remove_dir_all(&root);
    }
}
