//! Disk I/O backend for the storage workers.
//!
//! On Linux, reads and writes use `io_uring` through the `io-uring` crate.
//! If the kernel or sandbox rejects `io_uring` (or an operation fails), the
//! same worker transparently falls back to standard file I/O while keeping
//! all disk work off the simulation threads.

use crate::format::{CHUNK_RECORD_HEADER_SIZE, MAX_CHUNK_PAYLOAD_BYTES};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
#[cfg(target_os = "linux")]
use tracing::warn;

#[cfg(target_os = "linux")]
use io_uring::{IoUring, opcode, types};

/// Maximum accepted size of an on-disk chunk record read into memory.
const MAX_RECORD_FILE_BYTES: u64 = (CHUNK_RECORD_HEADER_SIZE + MAX_CHUNK_PAYLOAD_BYTES) as u64;
/// Size of the per-worker io_uring submission/completion queues.
#[cfg(target_os = "linux")]
const RING_ENTRIES: u32 = 16;

/// Lock-free counters exposed for tests and diagnostics.
#[derive(Debug, Default)]
pub struct StorageStats {
    pub(crate) io_uring_active: AtomicBool,
    pub(crate) io_uring_reads: AtomicU64,
    pub(crate) io_uring_writes: AtomicU64,
    pub(crate) fallback_reads: AtomicU64,
    pub(crate) fallback_writes: AtomicU64,
    pub(crate) bytes_read: AtomicU64,
    pub(crate) bytes_written: AtomicU64,
    pub(crate) chunks_saved: AtomicU64,
    pub(crate) chunks_loaded: AtomicU64,
    pub(crate) wal_replays: AtomicU64,
    pub(crate) save_errors: AtomicU64,
    pub(crate) load_errors: AtomicU64,
}

impl StorageStats {
    pub fn io_uring_active(&self) -> bool {
        self.io_uring_active.load(Ordering::Relaxed)
    }

    pub fn io_uring_reads(&self) -> u64 {
        self.io_uring_reads.load(Ordering::Relaxed)
    }

    pub fn io_uring_writes(&self) -> u64 {
        self.io_uring_writes.load(Ordering::Relaxed)
    }

    pub fn fallback_reads(&self) -> u64 {
        self.fallback_reads.load(Ordering::Relaxed)
    }

    pub fn fallback_writes(&self) -> u64 {
        self.fallback_writes.load(Ordering::Relaxed)
    }

    pub fn bytes_read(&self) -> u64 {
        self.bytes_read.load(Ordering::Relaxed)
    }

    pub fn bytes_written(&self) -> u64 {
        self.bytes_written.load(Ordering::Relaxed)
    }

    pub fn chunks_saved(&self) -> u64 {
        self.chunks_saved.load(Ordering::Relaxed)
    }

    pub fn chunks_loaded(&self) -> u64 {
        self.chunks_loaded.load(Ordering::Relaxed)
    }

    pub fn wal_replays(&self) -> u64 {
        self.wal_replays.load(Ordering::Relaxed)
    }

    pub fn save_errors(&self) -> u64 {
        self.save_errors.load(Ordering::Relaxed)
    }

    pub fn load_errors(&self) -> u64 {
        self.load_errors.load(Ordering::Relaxed)
    }
}

/// Per-worker I/O context owning an io_uring instance when available.
pub struct IoContext {
    stats: Arc<StorageStats>,
    #[cfg(target_os = "linux")]
    ring: Option<IoUring>,
}

impl IoContext {
    pub fn new(stats: Arc<StorageStats>, use_io_uring: bool) -> Self {
        #[cfg(target_os = "linux")]
        let ring = if use_io_uring {
            match IoUring::new(RING_ENTRIES) {
                Ok(ring) => {
                    stats.io_uring_active.store(true, Ordering::Relaxed);
                    Some(ring)
                }
                Err(error) => {
                    warn!(%error, "io_uring unavailable; using standard file I/O fallback");
                    None
                }
            }
        } else {
            None
        };
        #[cfg(not(target_os = "linux"))]
        let _ = use_io_uring;

        #[cfg(target_os = "linux")]
        {
            Self { stats, ring }
        }
        #[cfg(not(target_os = "linux"))]
        {
            Self { stats }
        }
    }

    pub fn stats(&self) -> &Arc<StorageStats> {
        &self.stats
    }

    /// Read an entire file using io_uring (with fallback).
    pub fn read_file(&mut self, path: &Path) -> io::Result<Vec<u8>> {
        let metadata = fs::metadata(path)?;
        let len = metadata.len();
        if len > MAX_RECORD_FILE_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "chunk record file exceeds format size limit",
            ));
        }
        let len = len as usize;
        if len == 0 {
            return Ok(Vec::new());
        }

        #[cfg(target_os = "linux")]
        if let Some(ring) = self.ring.as_mut() {
            match read_file_uring(ring, path, len) {
                Ok(bytes) => {
                    self.stats.io_uring_reads.fetch_add(1, Ordering::Relaxed);
                    self.stats
                        .bytes_read
                        .fetch_add(bytes.len() as u64, Ordering::Relaxed);
                    return Ok(bytes);
                }
                Err(error) => {
                    warn!(%error, path = %path.display(), "io_uring read failed; falling back");
                }
            }
        }

        let mut file = File::open(path)?;
        let mut bytes = Vec::with_capacity(len);
        file.read_to_end(&mut bytes)?;
        self.stats.fallback_reads.fetch_add(1, Ordering::Relaxed);
        self.stats
            .bytes_read
            .fetch_add(bytes.len() as u64, Ordering::Relaxed);
        Ok(bytes)
    }

    /// Copy-on-write atomic replace: write `data` to `tmp_path`, fsync, then
    /// rename over `final_path`.
    pub fn write_atomic(
        &mut self,
        final_path: &Path,
        tmp_path: &Path,
        data: &[u8],
    ) -> io::Result<()> {
        if let Some(parent) = final_path.parent() {
            fs::create_dir_all(parent)?;
        }
        if let Some(parent) = tmp_path.parent() {
            fs::create_dir_all(parent)?;
        }

        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(tmp_path)?;

        #[cfg(target_os = "linux")]
        let used_uring = if let Some(ring) = self.ring.as_mut() {
            match write_file_uring(ring, &file, data) {
                Ok(()) => true,
                Err(error) => {
                    warn!(%error, path = %tmp_path.display(), "io_uring write failed; falling back");
                    false
                }
            }
        } else {
            false
        };
        #[cfg(not(target_os = "linux"))]
        let used_uring = false;

        if used_uring {
            self.stats.io_uring_writes.fetch_add(1, Ordering::Relaxed);
        } else {
            file.set_len(0)?;
            file.seek(SeekFrom::Start(0))?;
            file.write_all(data)?;
            self.stats.fallback_writes.fetch_add(1, Ordering::Relaxed);
        }
        self.stats
            .bytes_written
            .fetch_add(data.len() as u64, Ordering::Relaxed);
        file.sync_all()?;
        drop(file);

        fs::rename(tmp_path, final_path)?;
        if let Some(parent) = final_path.parent()
            && let Ok(dir) = File::open(parent)
        {
            let _ = dir.sync_all();
        }
        Ok(())
    }
}

#[cfg(target_os = "linux")]
fn read_file_uring(ring: &mut IoUring, path: &Path, len: usize) -> io::Result<Vec<u8>> {
    use std::os::fd::AsRawFd;

    let file = File::open(path)?;
    let mut bytes = vec![0u8; len];
    let mut offset = 0usize;
    while offset < len {
        let chunk_len = (len - offset).min(u32::MAX as usize) as u32;
        let entry = opcode::Read::new(
            types::Fd(file.as_raw_fd()),
            bytes[offset..].as_mut_ptr(),
            chunk_len,
        )
        .offset(offset as u64)
        .build()
        .user_data(offset as u64);

        // SAFETY: `file` stays open and `bytes` stays allocated and pinned
        // until the single submitted read completes below.
        unsafe {
            ring.submission()
                .push(&entry)
                .map_err(|_| io::Error::other("io_uring submission queue full"))?;
        }
        ring.submit_and_wait(1)?;
        let completion = ring
            .completion()
            .next()
            .ok_or_else(|| io::Error::other("io_uring completion queue empty"))?;
        let result = completion.result();
        if result < 0 {
            return Err(io::Error::from_raw_os_error(-result));
        }
        if result == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "short io_uring read",
            ));
        }
        offset += result as usize;
    }
    Ok(bytes)
}

#[cfg(target_os = "linux")]
fn write_file_uring(ring: &mut IoUring, file: &File, data: &[u8]) -> io::Result<()> {
    use std::os::fd::AsRawFd;

    let mut offset = 0usize;
    while offset < data.len() {
        let chunk_len = (data.len() - offset).min(u32::MAX as usize) as u32;
        let entry = opcode::Write::new(
            types::Fd(file.as_raw_fd()),
            data[offset..].as_ptr(),
            chunk_len,
        )
        .offset(offset as u64)
        .build()
        .user_data(offset as u64);

        // SAFETY: `file` and `data` remain alive and unmodified until the
        // submitted write completion is reaped.
        unsafe {
            ring.submission()
                .push(&entry)
                .map_err(|_| io::Error::other("io_uring submission queue full"))?;
        }
        ring.submit_and_wait(1)?;
        let completion = ring
            .completion()
            .next()
            .ok_or_else(|| io::Error::other("io_uring completion queue empty"))?;
        let result = completion.result();
        if result < 0 {
            return Err(io::Error::from_raw_os_error(-result));
        }
        if result == 0 {
            return Err(io::Error::new(
                io::ErrorKind::WriteZero,
                "short io_uring write",
            ));
        }
        offset += result as usize;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_write_and_read_roundtrip() {
        let root = std::env::temp_dir().join(format!(
            "beryllium-backend-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        let stats = Arc::new(StorageStats::default());
        let mut io = IoContext::new(Arc::clone(&stats), true);
        let final_path = root.join("chunk.brc");
        let tmp_path = root.join("chunk.brc.tmp");
        let payload = vec![0x5a; 128 * 1024];

        io.write_atomic(&final_path, &tmp_path, &payload).unwrap();
        assert!(!tmp_path.exists());
        let read = io.read_file(&final_path).unwrap();
        assert_eq!(read, payload);
        assert_eq!(stats.bytes_written(), payload.len() as u64);
        assert_eq!(stats.bytes_read(), payload.len() as u64);
        assert!(
            stats.io_uring_writes() == 1 || stats.fallback_writes() == 1,
            "write must use either io_uring or fallback"
        );
        assert!(
            stats.io_uring_reads() == 1 || stats.fallback_reads() == 1,
            "read must use either io_uring or fallback"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn fallback_io_path_works_when_io_uring_disabled() {
        let root = std::env::temp_dir().join(format!(
            "beryllium-backend-fallback-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        let stats = Arc::new(StorageStats::default());
        let mut io = IoContext::new(Arc::clone(&stats), false);
        let final_path = root.join("fallback.brc");
        let tmp_path = root.join("fallback.brc.tmp");
        let payload = vec![0xa5; 4096];

        io.write_atomic(&final_path, &tmp_path, &payload).unwrap();
        let read = io.read_file(&final_path).unwrap();
        assert_eq!(read, payload);
        assert!(!stats.io_uring_active());
        assert_eq!(stats.io_uring_reads(), 0);
        assert_eq!(stats.io_uring_writes(), 0);
        assert_eq!(stats.fallback_writes(), 1);
        assert_eq!(stats.fallback_reads(), 1);
        let _ = fs::remove_dir_all(&root);
    }
}
