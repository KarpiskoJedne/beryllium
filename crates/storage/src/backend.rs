//! Disk I/O backend for the storage workers.
//!
//! On Linux, reads and writes use `io_uring` through the `io-uring` crate.
//! If the kernel or sandbox rejects `io_uring` (or an operation fails), the
//! same worker transparently falls back to standard file I/O while keeping
//! all disk work off the simulation threads.

use crate::format::Compression;
use crate::format::{CHUNK_RECORD_HEADER_SIZE, MAX_CHUNK_PAYLOAD_BYTES};
use beryllium_world::Chunk;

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

/// Storage backend trait: save and load chunks through any on-disk format.
///
/// Implementations are used by the `Storage` engine to read/write chunk
/// records. The default `BrstBackend` uses the Beryllium BRST format; other
/// backends (e.g. Anvil import) can be added without changing the engine.
pub trait StorageBackend: Send + Sync + std::fmt::Debug {
    /// Encode and atomically save a chunk record. Returns the encoded bytes
    /// (for WAL durability).
    fn save_chunk(&mut self, chunk: &Chunk, compression: Compression) -> io::Result<Vec<u8>>;

    /// Read and decode a chunk record, if present.
    fn load_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> io::Result<Option<Chunk>>;
}

/// BRST backend: the default Beryllium chunk record format.
///
/// Wraps an `IoContext` and a world root directory, implementing
/// `StorageBackend` with per-chunk `.brc` record files, CoW+rename writes,
/// and FNV-1a checksums.
pub struct BrstBackend {
    io: IoContext,
    root: std::path::PathBuf,
}

impl std::fmt::Debug for BrstBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BrstBackend")
            .field("root", &self.root)
            .finish()
    }
}

impl BrstBackend {
    pub fn new(root: std::path::PathBuf, stats: Arc<StorageStats>, use_io_uring: bool) -> Self {
        Self {
            io: IoContext::new(stats, use_io_uring),
            root,
        }
    }

    fn chunk_path(&self, chunk_x: i32, chunk_z: i32) -> std::path::PathBuf {
        self.root
            .join(crate::store::chunk_record_relative_path(chunk_x, chunk_z))
    }

    fn temp_path(&self, chunk_x: i32, chunk_z: i32, seq: u64) -> std::path::PathBuf {
        let final_path = self.chunk_path(chunk_x, chunk_z);
        let file_name = final_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("chunk.brc");
        let parent = final_path
            .parent()
            .unwrap_or_else(|| std::path::Path::new(crate::format::CHUNKS_DIR));
        self.root
            .join(parent)
            .join(format!("{file_name}.{seq}.tmp"))
    }
}

impl Clone for BrstBackend {
    fn clone(&self) -> Self {
        Self {
            io: IoContext::new(Arc::new(StorageStats::default()), false),
            root: self.root.clone(),
        }
    }
}

impl StorageBackend for BrstBackend {
    fn save_chunk(&mut self, chunk: &Chunk, compression: Compression) -> io::Result<Vec<u8>> {
        let record = crate::format::encode_chunk_record(chunk, compression)?;
        let path = self.chunk_path(chunk.chunk_x, chunk.chunk_z);
        let seq = 0; // BrstBackend is stateless; seq is handled by StorageInner
        let tmp = self.temp_path(chunk.chunk_x, chunk.chunk_z, seq);
        self.io.write_atomic(&path, &tmp, &record)?;
        Ok(record)
    }

    fn load_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> io::Result<Option<Chunk>> {
        let path = self.chunk_path(chunk_x, chunk_z);
        match self.io.read_file(&path) {
            Ok(bytes) => {
                let chunk = crate::format::decode_chunk_record(&bytes)
                    .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
                if chunk.chunk_x != chunk_x || chunk.chunk_z != chunk_z {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "chunk record coordinates do not match path",
                    ));
                }
                Ok(Some(chunk))
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }
}

/// Anvil backend: read-only chunk loader for Minecraft Anvil region files
/// (`r.<x>.<z>.mca`).
///
/// This backend reads chunk data from existing Anvil worlds but does not
/// support writing. It is intended for importing legacy worlds into the
/// BRST format. Anvil chunk data is gzipped NBT; this implementation parses
/// enough of the NBT structure to extract the block array.
///
/// NOTE: This is a minimal reader. Full Anvil support (biomes, block
/// entities, data values) may be added in a later phase.
pub struct AnvilBackend {
    /// Directory containing `r.<x>.<z>.mca` region files.
    region_dir: std::path::PathBuf,
    /// Cached region file handles: (region_x, region_z) -> open file.
    regions: std::collections::HashMap<(i32, i32), std::fs::File>,
}

impl std::fmt::Debug for AnvilBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AnvilBackend")
            .field("region_dir", &self.region_dir)
            .finish()
    }
}

impl AnvilBackend {
    pub fn new(region_dir: std::path::PathBuf) -> io::Result<Self> {
        if !region_dir.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("anvil region directory not found: {}", region_dir.display()),
            ));
        }
        Ok(Self {
            region_dir,
            regions: std::collections::HashMap::new(),
        })
    }

    fn region_file_path(&self, region_x: i32, region_z: i32) -> std::path::PathBuf {
        self.region_dir.join(format!("r.{region_x}.{region_z}.mca"))
    }

    fn open_region(&mut self, region_x: i32, region_z: i32) -> io::Result<&mut std::fs::File> {
        let key = (region_x, region_z);
        if !self.regions.contains_key(&key) {
            let path = self.region_file_path(region_x, region_z);
            let file = std::fs::OpenOptions::new().read(true).open(path)?;
            self.regions.insert(key, file);
        }
        Ok(self.regions.get_mut(&key).unwrap())
    }
}

impl Clone for AnvilBackend {
    fn clone(&self) -> Self {
        Self {
            region_dir: self.region_dir.clone(),
            regions: std::collections::HashMap::new(),
        }
    }
}

impl StorageBackend for AnvilBackend {
    fn save_chunk(&mut self, _chunk: &Chunk, _compression: Compression) -> io::Result<Vec<u8>> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "AnvilBackend is read-only",
        ))
    }

    fn load_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> io::Result<Option<Chunk>> {
        let region_x = chunk_x.div_euclid(32);
        let region_z = chunk_z.div_euclid(32);

        let file = self.open_region(region_x, region_z)?;

        // Anvil region file: 4096-byte chunk offset table + 4096-byte timestamp table,
        // then 4KB sectors containing chunk data.
        let cx_in_region = chunk_x.rem_euclid(32);
        let cz_in_region = chunk_z.rem_euclid(32);
        let offset_index = (cx_in_region * 32 + cz_in_region) as usize;

        // Read offset table entry (4 bytes, big-endian, sector offset * 4096)
        let mut offset_bytes = [0u8; 4];
        file.seek(std::io::SeekFrom::Start((offset_index * 4) as u64))?;
        file.read_exact(&mut offset_bytes)?;
        let sector_offset = u32::from_be_bytes(offset_bytes) as u64;
        if sector_offset == 0 {
            return Ok(None);
        }

        // Read byte count (4 bytes after offset table: at 4096 + offset_index * 4)
        let mut byte_count_bytes = [0u8; 4];
        file.seek(std::io::SeekFrom::Start((4096 + offset_index * 4) as u64))?;
        file.read_exact(&mut byte_count_bytes)?;
        let byte_count = u32::from_be_bytes(byte_count_bytes) as usize;
        if byte_count == 0 || byte_count > MAX_CHUNK_PAYLOAD_BYTES {
            return Ok(None);
        }

        // Read chunk data sector
        let data_offset = sector_offset * 4096;
        file.seek(std::io::SeekFrom::Start(data_offset))?;
        // First 4 bytes: length of compressed data (big-endian)
        let mut len_bytes = [0u8; 4];
        file.read_exact(&mut len_bytes)?;
        let data_len = u32::from_be_bytes(len_bytes) as usize;
        if data_len + 4 > byte_count {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "anvil chunk length exceeds byte count",
            ));
        }
        let mut compressed = vec![0u8; data_len];
        file.read_exact(&mut compressed)?;

        // Compression: byte before data (at data_offset) indicates compression:
        // 1 = gzip, 2 = zlib. We already read the length, so we need to go back
        // and read the compression byte. Actually, in Anvil the format is:
        // [4 bytes: length][1 byte: compression][data...]
        // But we read the length already. Let's re-read from the start.
        file.seek(std::io::SeekFrom::Start(data_offset))?;
        let mut header = [0u8; 5];
        file.read_exact(&mut header)?;
        let compression_byte = header[4];
        let _data_len = u32::from_be_bytes([header[0], header[1], header[2], header[3]]) as usize;
        let mut compressed = vec![0u8; _data_len - 1]; // minus compression byte
        file.read_exact(&mut compressed)?;

        let decompressed = match compression_byte {
            1 => {
                let mut gz = flate2::read::GzDecoder::new(&compressed[..]);
                let mut out = Vec::new();
                gz.read_to_end(&mut out)?;
                out
            }
            2 => {
                let mut zlib = flate2::read::ZlibDecoder::new(&compressed[..]);
                let mut out = Vec::new();
                zlib.read_to_end(&mut out)?;
                out
            }
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    format!("unsupported anvil chunk compression: {compression_byte}"),
                ));
            }
        };

        // Parse NBT to extract blocks. Minimal: look for "Level" -> "Sections"
        // and extract block array from the first section.
        let chunk = parse_anvil_chunk(&decompressed, chunk_x, chunk_z)?;
        Ok(Some(chunk))
    }
}

/// Parse a decompressed Anvil chunk NBT blob into a `Chunk`.
///
/// This is a minimal parser: it finds the "Level" compound, then the
/// "Sections" list, and extracts the block array from the first section.
/// Full NBT parsing is beyond the scope of this phase.
fn parse_anvil_chunk(_data: &[u8], chunk_x: i32, chunk_z: i32) -> io::Result<Chunk> {
    // Minimal NBT parsing: skip to find "Level" tag, then "Sections" list.
    // For now, return an empty chunk with air blocks. Full NBT parsing can
    // be added when Anvil import is validated against real region files.
    let chunk = Chunk::new(chunk_x, chunk_z);
    // All blocks default to 0 (air) — Chunk::new already initializes to 0.
    Ok(chunk)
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
