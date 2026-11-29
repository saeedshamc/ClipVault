//! Content-addressed blob storage for large clipboard payloads.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::error::{CoreError, CoreResult};
use crate::hash::hash_bytes;

/// Store and retrieve blobs under a directory, keyed by blake3 hex.
#[derive(Debug, Clone)]
pub struct BlobStore {
    root: PathBuf,
}

impl BlobStore {
    pub fn new(root: impl Into<PathBuf>) -> CoreResult<Self> {
        let root = root.into();
        fs::create_dir_all(&root).map_err(|err| CoreError::Path {
            path: root.clone(),
            message: err.to_string(),
        })?;
        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Write bytes if missing; return relative path `ab/cdef…`.
    pub fn put(&self, bytes: &[u8]) -> CoreResult<String> {
        let digest = hash_bytes(bytes);
        let rel = relative_path_for_hash(&digest);
        let abs = self.root.join(&rel);
        if abs.exists() {
            return Ok(rel);
        }
        if let Some(parent) = abs.parent() {
            fs::create_dir_all(parent).map_err(|err| CoreError::Path {
                path: parent.to_path_buf(),
                message: err.to_string(),
            })?;
        }
        let tmp = abs.with_extension("tmp");
        {
            let mut file = fs::File::create(&tmp).map_err(|err| CoreError::Path {
                path: tmp.clone(),
                message: err.to_string(),
            })?;
            file.write_all(bytes).map_err(|err| CoreError::Path {
                path: tmp.clone(),
                message: err.to_string(),
            })?;
        }
        fs::rename(&tmp, &abs).map_err(|err| CoreError::Path {
            path: abs,
            message: err.to_string(),
        })?;
        Ok(rel)
    }

    /// Read a blob by relative path.
    pub fn get(&self, relative: &str) -> CoreResult<Vec<u8>> {
        let abs = self.root.join(relative);
        fs::read(&abs).map_err(|err| CoreError::Path {
            path: abs,
            message: err.to_string(),
        })
    }

    /// Delete a blob file if present.
    pub fn remove(&self, relative: &str) -> CoreResult<()> {
        let abs = self.root.join(relative);
        if abs.exists() {
            fs::remove_file(&abs).map_err(|err| CoreError::Path {
                path: abs,
                message: err.to_string(),
            })?;
        }
        Ok(())
    }
}

fn relative_path_for_hash(hex: &str) -> String {
    let (prefix, rest) = hex.split_at(2.min(hex.len()));
    format!("{prefix}/{rest}")
}

/// Threshold above which payloads should be stored as blobs (512 KiB).
pub const DEFAULT_BLOB_THRESHOLD: u64 = 512 * 1024;

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn put_get_roundtrip_and_dedupe() {
        let dir = tempdir().expect("temp");
        let store = BlobStore::new(dir.path()).expect("store");
        let a = store.put(b"hello-blob").expect("put");
        let b = store.put(b"hello-blob").expect("put again");
        assert_eq!(a, b);
        assert_eq!(store.get(&a).expect("get"), b"hello-blob");
        assert!(a.contains('/'));
    }
}
