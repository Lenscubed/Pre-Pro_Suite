//! Content-addressed storage for images and PDFs (storyboard frames,
//! location photos, imported scripts). Same bytes, same file, stored once.

use std::fs;
use std::path::PathBuf;

use sha2::{Digest, Sha256};

use crate::error::{Error, IoContext, Result};
use crate::project::{BLOBS_DIR, Project, write_atomic};

/// Stores `bytes` and returns their SHA-256 hash in hex, which names the blob.
pub fn put(project: &Project, bytes: &[u8]) -> Result<String> {
    let hash = hex::encode(Sha256::digest(bytes));
    let path = path(project, &hash)?;
    if !path.exists() {
        write_atomic(&path, bytes)?;
    }
    Ok(hash)
}

/// Whether a blob is stored here.
pub fn exists(project: &Project, hash: &str) -> bool {
    path(project, hash).is_ok_and(|p| p.is_file())
}

/// Reads a blob back.
pub fn get(project: &Project, hash: &str) -> Result<Vec<u8>> {
    let path = path(project, hash)?;
    fs::read(&path).at(&path)
}

fn path(project: &Project, hash: &str) -> Result<PathBuf> {
    if hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(Error::Invalid(format!("not a blob id: {hash}")));
    }
    Ok(project.root().join(BLOBS_DIR).join(hash))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_once_and_reads_back() {
        let dir = tempfile::tempdir().unwrap();
        let p = Project::create(dir.path(), "X").unwrap();
        let a = put(&p, b"frame one").unwrap();
        let b = put(&p, b"frame one").unwrap();
        assert_eq!(a, b);
        assert_eq!(get(&p, &a).unwrap(), b"frame one");
        assert_eq!(fs::read_dir(dir.path().join(BLOBS_DIR)).unwrap().count(), 1);
        assert!(get(&p, "../project.prepro.json").is_err());
    }
}
