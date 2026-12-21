//! custom binary world storage format (LZ4/Zstd, CoW/WAL, background I/O)

#![warn(rust_2018_idioms)]

pub mod format;
pub mod wal;

pub use format::StorageFormat;

#[cfg(test)]
mod tests {
    #[test]
    fn storage_compiles() {
        assert_eq!(1 + 1, 2);
    }
}
