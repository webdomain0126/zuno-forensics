//! Runs the real `zuno-forensics` program on a tiny real disk where photos
//! were deleted (see tests/data/README.md for how it was made).

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use sha2::{Digest, Sha256};

const DISK: &[u8] = include_bytes!("data/practice-disk.img");
const LOGO_PNG: &[u8] = include_bytes!("data/plain.png"); // deleted, not overwritten
const CAMERA_JPG: &[u8] = include_bytes!("data/thumbnail.jpg"); // never deleted
const HOLIDAY_JPG: &[u8] = include_bytes!("data/plain.jpg"); // deleted and overwritten
const FRIENDS_JPG: &[u8] = include_bytes!("data/progressive.jpg"); // deleted and overwritten

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("zf-it-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn carve(evidence: &PathBuf, out: &PathBuf) -> (bool, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_zuno-forensics"))
        .arg("carve")
        .arg(evidence)
        .arg("--out")
        .arg(out)
        .output()
        .unwrap();
    (
        output.status.success(),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

#[test]
fn a_deleted_photo_is_recovered_from_a_real_disk() {
    let dir = folder("disk");
    let evidence = dir.join("practice-disk.img");
    fs::write(&evidence, DISK).unwrap();
    let out = dir.join("recovered");

    let (ok, shown, errors) = carve(&evidence, &out);
    assert!(ok, "{errors}");
    assert!(shown.contains("found 2 photos"), "{shown}");
    assert!(shown.contains("evidence unchanged"), "{shown}");

    // What was saved, by fingerprint.
    let mut photos: Vec<(String, Vec<u8>)> = fs::read_dir(&out)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| matches!(p.extension().and_then(|e| e.to_str()), Some("jpg" | "png")))
        .map(|p| {
            (
                p.file_name().unwrap().to_str().unwrap().to_string(),
                fs::read(&p).unwrap(),
            )
        })
        .collect();
    photos.sort();
    assert_eq!(photos.len(), 2);

    // The deleted logo.png, byte for byte.
    assert!(photos[0].0.ends_with(".png"));
    assert_eq!(photos[0].1, LOGO_PNG);
    // camera.jpg, with its preview inside, whole.
    assert!(photos[1].0.ends_with(".jpg"));
    assert_eq!(photos[1].1, CAMERA_JPG);

    // holiday.jpg and friends.jpg were overwritten: not recovered.
    let found: Vec<&Vec<u8>> = photos.iter().map(|(_, b)| b).collect();
    assert!(!found.contains(&&HOLIDAY_JPG.to_vec()));
    assert!(!found.contains(&&FRIENDS_JPG.to_vec()));

    // The reports.
    let csv = fs::read_to_string(out.join("report.csv")).unwrap();
    assert_eq!(csv.lines().count(), 3, "{csv}");
    assert!(csv.contains(&sha256(LOGO_PNG)));
    assert!(csv.contains(&sha256(CAMERA_JPG)));
    let txt = fs::read_to_string(out.join("evidence.txt")).unwrap();
    assert!(
        txt.contains(&format!("sha256:    {}", sha256(DISK))),
        "{txt}"
    );
    assert!(txt.contains("size:      524288 bytes"), "{txt}");

    // The golden rule: the disk is exactly as it was.
    assert_eq!(fs::read(&evidence).unwrap(), DISK);
}

#[test]
fn running_twice_into_the_same_folder_stops() {
    let dir = folder("twice");
    let evidence = dir.join("practice-disk.img");
    fs::write(&evidence, DISK).unwrap();
    let out = dir.join("recovered");

    assert!(carve(&evidence, &out).0);
    let (ok, _, errors) = carve(&evidence, &out);
    assert!(!ok);
    assert!(errors.contains("already has files in it"), "{errors}");
}
