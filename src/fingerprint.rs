//! SHA-256 fingerprints.
//!
//! A fingerprint is a 64-character code made from every byte of a file. If
//! even one byte changes, the code is completely different. Investigators
//! write it down when they collect evidence; the same code later proves the
//! evidence was not changed.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use sha2::{Digest, Sha256};

/// A file's size and SHA-256 fingerprint.
#[derive(Debug, PartialEq)]
pub struct Fingerprint {
    pub size: u64,
    pub sha256: String,
}

/// The fingerprint of some bytes. (Only tests use it for now; the carver
/// will use it for each recovered file.)
#[cfg(test)]
pub fn of_bytes(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// The fingerprint of a file. The file is read in pieces (so huge disk
/// images don't need huge memory) and is opened read-only: it is never
/// changed.
pub fn of_file(path: &Path) -> Result<Fingerprint, String> {
    let shown = path.display();
    let mut file = File::open(path).map_err(|e| format!("can't read '{shown}': {e}"))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1024 * 1024];
    let mut size = 0u64;
    loop {
        let n = file
            .read(&mut buffer)
            .map_err(|e| format!("can't read '{shown}': {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
        size += n as u64;
    }
    Ok(Fingerprint {
        size,
        sha256: hex(&hasher.finalize()),
    })
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_fingerprints() {
        // Official SHA-256 test values.
        assert_eq!(
            of_bytes(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            of_bytes(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn one_changed_byte_changes_everything() {
        assert_ne!(of_bytes(b"evidence"), of_bytes(b"evidencf"));
    }

    #[test]
    fn a_file_is_read_in_pieces_and_not_changed() {
        let dir = std::env::temp_dir().join("zf-fingerprint-test");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("big.img");
        // Bigger than one 1 MB piece, so the pieces must join up correctly.
        let bytes: Vec<u8> = (0..3_000_000u32).map(|i| (i % 251) as u8).collect();
        std::fs::write(&file, &bytes).unwrap();
        let before = std::fs::metadata(&file).unwrap().modified().unwrap();

        let print = of_file(&file).unwrap();
        assert_eq!(print.size, 3_000_000);
        assert_eq!(print.sha256, of_bytes(&bytes));

        assert_eq!(std::fs::read(&file).unwrap(), bytes);
        assert_eq!(
            std::fs::metadata(&file).unwrap().modified().unwrap(),
            before
        );
    }
}
