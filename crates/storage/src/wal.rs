//! Write-ahead log for crash-safe chunk writes (Phase 6).
//!
//! A WAL entry stores the complete chunk record before its copy-on-write
//! replacement is installed. On startup, valid entries are replayed
//! idempotently and the log is truncated. A torn/corrupt tail is discarded so
//! a crash during append cannot corrupt the store.
//!
//! Entry layout (big-endian):
//! `magic[4] = "BWAL"`, `seq u64`, `chunk_x i32`, `chunk_z i32`,
//! `record_len u32`, `checksum u32` (FNV-1a over `data`), `data[record_len]`.

use crate::format::{MAX_CHUNK_PAYLOAD_BYTES, checksum32};
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;
use tracing::warn;

/// WAL record magic.
pub const WAL_MAGIC: [u8; 4] = *b"BWAL";
/// Fixed WAL entry header size.
pub const WAL_HEADER_SIZE: usize = 28;
/// Maximum accepted record bytes in a WAL entry.
pub const MAX_WAL_ENTRY_BYTES: usize = MAX_CHUNK_PAYLOAD_BYTES + 64;

/// A single WAL entry describing a pending chunk mutation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalEntry {
    pub seq: u64,
    pub chunk_x: i32,
    pub chunk_z: i32,
    pub data: Vec<u8>,
}

/// Append-only WAL writer owned by the storage writer thread.
pub struct Wal {
    file: File,
}

impl Wal {
    /// Open (or create) the WAL for appending.
    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .read(true)
            .open(path)?;
        Ok(Self { file })
    }

    /// Append one entry and make it durable before returning.
    pub fn append(&mut self, entry: &WalEntry) -> io::Result<()> {
        self.append_entry(entry.seq, entry.chunk_x, entry.chunk_z, &entry.data)
    }

    /// Append raw record bytes without requiring an owned `WalEntry`.
    pub fn append_entry(
        &mut self,
        seq: u64,
        chunk_x: i32,
        chunk_z: i32,
        data: &[u8],
    ) -> io::Result<()> {
        if data.len() > MAX_WAL_ENTRY_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "WAL entry exceeds size limit",
            ));
        }
        let len = data.len() as u32;
        let mut header = [0u8; WAL_HEADER_SIZE];
        header[0..4].copy_from_slice(&WAL_MAGIC);
        header[4..12].copy_from_slice(&seq.to_be_bytes());
        header[12..16].copy_from_slice(&chunk_x.to_be_bytes());
        header[16..20].copy_from_slice(&chunk_z.to_be_bytes());
        header[20..24].copy_from_slice(&len.to_be_bytes());
        header[24..28].copy_from_slice(&checksum32(data).to_be_bytes());

        self.file.write_all(&header)?;
        self.file.write_all(data)?;
        self.file.sync_data()
    }

    /// Checkpoint: empty the log after a durable CoW chunk replacement.
    pub fn truncate(&mut self) -> io::Result<()> {
        self.file.set_len(0)?;
        self.file.seek(SeekFrom::Start(0))?;
        self.file.sync_data()
    }
}

/// Recover valid entries from a WAL file, discarding any torn or corrupt
/// tail. Returns an empty list when the WAL does not exist.
pub fn recover(path: impl AsRef<Path>) -> io::Result<Vec<WalEntry>> {
    let path = path.as_ref();
    let mut file = match OpenOptions::new().read(true).write(true).open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;

    let mut entries = Vec::new();
    let mut offset = 0usize;
    while offset < bytes.len() {
        let remaining = bytes.len() - offset;
        if remaining < WAL_HEADER_SIZE {
            break;
        }
        let header = &bytes[offset..offset + WAL_HEADER_SIZE];
        if header[0..4] != WAL_MAGIC {
            break;
        }
        let seq = u64::from_be_bytes(header[4..12].try_into().expect("seq field"));
        let chunk_x = i32::from_be_bytes(header[12..16].try_into().expect("chunk_x field"));
        let chunk_z = i32::from_be_bytes(header[16..20].try_into().expect("chunk_z field"));
        let record_len =
            u32::from_be_bytes(header[20..24].try_into().expect("length field")) as usize;
        let expected_checksum =
            u32::from_be_bytes(header[24..28].try_into().expect("checksum field"));
        if record_len > MAX_WAL_ENTRY_BYTES
            || remaining < WAL_HEADER_SIZE + record_len
            || offset + WAL_HEADER_SIZE + record_len > bytes.len()
        {
            break;
        }
        let start = offset + WAL_HEADER_SIZE;
        let end = start + record_len;
        let data = bytes[start..end].to_vec();
        if checksum32(&data) != expected_checksum {
            break;
        }
        entries.push(WalEntry {
            seq,
            chunk_x,
            chunk_z,
            data,
        });
        offset = end;
    }

    if offset < bytes.len() {
        warn!(
            valid_bytes = offset,
            total_bytes = bytes.len(),
            "discarding torn/corrupt WAL tail"
        );
        file.set_len(offset as u64)?;
        file.sync_data()?;
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn temp_wal(tag: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "beryllium-wal-{tag}-{}-{n}.log",
            std::process::id()
        ))
    }

    #[test]
    fn append_recover_and_truncate() {
        let path = temp_wal("roundtrip");
        let _ = std::fs::remove_file(&path);
        let mut wal = Wal::open(&path).unwrap();
        let first = WalEntry {
            seq: 1,
            chunk_x: 2,
            chunk_z: -4,
            data: vec![1, 2, 3, 4],
        };
        let second = WalEntry {
            seq: 2,
            chunk_x: -1,
            chunk_z: 9,
            data: vec![9; 128],
        };
        wal.append(&first).unwrap();
        wal.append(&second).unwrap();
        drop(wal);

        let recovered = recover(&path).unwrap();
        assert_eq!(recovered, vec![first, second]);

        let mut wal = Wal::open(&path).unwrap();
        wal.truncate().unwrap();
        drop(wal);
        assert!(recover(&path).unwrap().is_empty());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn torn_tail_is_discarded() {
        let path = temp_wal("torn");
        let _ = std::fs::remove_file(&path);
        let mut wal = Wal::open(&path).unwrap();
        let entry = WalEntry {
            seq: 7,
            chunk_x: 0,
            chunk_z: 0,
            data: vec![5; 32],
        };
        wal.append(&entry).unwrap();
        drop(wal);

        // Simulate a crash in the middle of a second append.
        let mut file = OpenOptions::new().append(true).open(&path).unwrap();
        file.write_all(&WAL_MAGIC).unwrap();
        file.write_all(&[0u8; 5]).unwrap();
        drop(file);

        let recovered = recover(&path).unwrap();
        assert_eq!(recovered, vec![entry.clone()]);
        // The torn tail was trimmed from the file.
        assert_eq!(
            std::fs::metadata(&path).unwrap().len() as usize,
            WAL_HEADER_SIZE + entry.data.len()
        );
        Wal::open(&path).unwrap().truncate().unwrap();
        assert!(recover(&path).unwrap().is_empty());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn recover_missing_file_is_empty() {
        let path = temp_wal("missing");
        let _ = std::fs::remove_file(&path);
        assert!(recover(&path).unwrap().is_empty());
    }
}
