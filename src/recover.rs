//! Saving what the carver found: each photo as its own file, plus two
//! reports.
//!
//! The output folder gets:
//! - `001_10485760.jpg`, `002_20972543.png`, ...: the number, then where in
//!   the evidence the photo was found (its offset)
//! - `report.csv`: one row per photo, with its SHA-256 fingerprint
//! - `evidence.txt`: the evidence's name, size and fingerprint, when it was
//!   scanned, and by which version
//!
//! Every saved photo is read back and its fingerprint checked. The evidence
//! is fingerprinted again at the end, to show the scan did not change it.

use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::carve::{self, Found};
use crate::fingerprint::{self, Fingerprint};

/// One saved photo.
#[derive(Debug, Clone, PartialEq)]
pub struct Saved {
    pub found: Found,
    /// The file name inside the output folder.
    pub file: String,
    pub sha256: String,
}

/// What a whole recovery did.
#[derive(Debug)]
pub struct Recovery {
    pub evidence: Fingerprint,
    /// The evidence's fingerprint was the same after the scan.
    pub unchanged: bool,
    pub saved: Vec<Saved>,
}

/// Finds every photo in `evidence` and saves them, with the reports, into
/// `out` (a new or empty folder). `scanned` is the time to write in
/// `evidence.txt`.
pub fn recover(evidence: &Path, out: &Path, scanned: SystemTime) -> Result<Recovery, String> {
    let shown = evidence.display().to_string();
    let read_error = |e: std::io::Error| format!("can't read '{shown}': {e}");

    let before = fingerprint::of_file(evidence)?;
    prepare_folder(out)?;

    let mut file = File::open(evidence).map_err(read_error)?;
    let found = carve::scan(&mut file).map_err(read_error)?;

    let mut saved = Vec::with_capacity(found.len());
    for (i, f) in found.into_iter().enumerate() {
        let mut bytes = vec![0u8; f.size as usize];
        file.seek(SeekFrom::Start(f.offset)).map_err(read_error)?;
        file.read_exact(&mut bytes).map_err(read_error)?;

        let name = format!("{:03}_{}.{}", i + 1, f.offset, f.kind.extension());
        let path = out.join(&name);
        write_new(&path, &bytes)?;

        // Read it back: the saved file must be exactly the found bytes.
        let sha256 = fingerprint::of_bytes(&bytes);
        let check = fingerprint::of_file(&path)?;
        if check.sha256 != sha256 {
            return Err(format!(
                "'{name}' did not save correctly: its fingerprint changed"
            ));
        }
        saved.push(Saved {
            found: f,
            file: name,
            sha256,
        });
    }

    let after = fingerprint::of_file(evidence)?;
    let recovery = Recovery {
        unchanged: after == before,
        evidence: before,
        saved,
    };
    write_new(&out.join("report.csv"), report_csv(&recovery).as_bytes())?;
    write_new(
        &out.join("evidence.txt"),
        evidence_txt(&shown, &recovery, scanned).as_bytes(),
    )?;
    Ok(recovery)
}

/// The output folder must be new or empty, so results never mix with older
/// ones.
fn prepare_folder(out: &Path) -> Result<(), String> {
    let shown = out.display();
    if out.exists() {
        if !out.is_dir() {
            return Err(format!("'{shown}' is a file, not a folder"));
        }
        let mut entries = fs::read_dir(out).map_err(|e| format!("can't open '{shown}': {e}"))?;
        if entries.next().is_some() {
            return Err(format!(
                "'{shown}' already has files in it: choose another folder with --out, or empty it first"
            ));
        }
        return Ok(());
    }
    fs::create_dir_all(out).map_err(|e| format!("can't create '{shown}': {e}"))
}

/// Writes a new file; never replaces one that is already there.
fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let shown = path.display();
    let mut file = File::create_new(path).map_err(|e| format!("can't create '{shown}': {e}"))?;
    file.write_all(bytes)
        .map_err(|e| format!("can't write '{shown}': {e}"))
}

/// `report.csv`: one row per photo.
pub fn report_csv(recovery: &Recovery) -> String {
    let mut csv = String::from("number,file,type,offset,size,sha256\n");
    for (i, s) in recovery.saved.iter().enumerate() {
        csv.push_str(&format!(
            "{},{},{},{},{},{}\n",
            i + 1,
            s.file,
            s.found.kind.name(),
            s.found.offset,
            s.found.size,
            s.sha256
        ));
    }
    csv
}

/// `evidence.txt`: what was scanned, when, and its fingerprint.
pub fn evidence_txt(evidence: &str, recovery: &Recovery, scanned: SystemTime) -> String {
    let unchanged = if recovery.unchanged {
        "yes (same fingerprint before and after the scan)"
    } else {
        "NO: the fingerprint changed during the scan"
    };
    format!(
        "Zuno Forensics {}\n\
         evidence:  {evidence}\n\
         size:      {} bytes\n\
         sha256:    {}\n\
         unchanged: {unchanged}\n\
         scanned:   {}\n\
         photos:    {}\n",
        env!("CARGO_PKG_VERSION"),
        recovery.evidence.size,
        recovery.evidence.sha256,
        utc(scanned),
        recovery.saved.len(),
    )
}

/// A time as `2026-12-19 13:40:05 UTC`.
pub fn utc(time: SystemTime) -> String {
    let seconds = time
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    let (year, month, day) = civil_date(days as i64);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02} UTC",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

/// Days since 1970-01-01 to a calendar date (Howard Hinnant's method).
fn civil_date(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// A folder for a test, new and empty.
#[cfg(test)]
pub fn test_folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("zf-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::carve::Kind;
    use std::time::Duration;

    const JPG: &[u8] = include_bytes!("../tests/data/progressive.jpg");
    const PNG: &[u8] = include_bytes!("../tests/data/plain.png");

    /// A small disk image: zeros, a JPEG, zeros, a PNG, zeros.
    fn disk(dir: &Path) -> (std::path::PathBuf, Vec<u8>) {
        let mut bytes = vec![0u8; 4096];
        bytes.extend_from_slice(JPG);
        bytes.extend(vec![0u8; 1000]);
        bytes.extend_from_slice(PNG);
        bytes.extend(vec![0u8; 512]);
        let path = dir.join("disk.img");
        fs::write(&path, &bytes).unwrap();
        (path, bytes)
    }

    fn time() -> SystemTime {
        // 2026-12-19 13:40:05 UTC
        UNIX_EPOCH + Duration::from_secs(1_797_687_605)
    }

    #[test]
    fn photos_and_reports_are_saved() {
        let dir = test_folder("saved");
        let (evidence, bytes) = disk(&dir);
        let out = dir.join("recovered");
        let png_at = 4096 + JPG.len() + 1000;

        let recovery = recover(&evidence, &out, time()).unwrap();
        assert!(recovery.unchanged);
        assert_eq!(recovery.saved.len(), 2);

        // The photos, byte for byte.
        let jpg_name = "001_4096.jpg".to_string();
        let png_name = format!("002_{png_at}.png");
        assert_eq!(fs::read(out.join(&jpg_name)).unwrap(), JPG);
        assert_eq!(fs::read(out.join(&png_name)).unwrap(), PNG);

        // report.csv
        let csv = fs::read_to_string(out.join("report.csv")).unwrap();
        assert_eq!(
            csv,
            format!(
                "number,file,type,offset,size,sha256\n\
                 1,{jpg_name},JPEG,4096,{},{}\n\
                 2,{png_name},PNG,{png_at},{},{}\n",
                JPG.len(),
                fingerprint::of_bytes(JPG),
                PNG.len(),
                fingerprint::of_bytes(PNG),
            )
        );

        // evidence.txt
        let txt = fs::read_to_string(out.join("evidence.txt")).unwrap();
        let expected = format!(
            "Zuno Forensics {}\n\
             evidence:  {}\n\
             size:      {} bytes\n\
             sha256:    {}\n\
             unchanged: yes (same fingerprint before and after the scan)\n\
             scanned:   2026-12-19 13:40:05 UTC\n\
             photos:    2\n",
            env!("CARGO_PKG_VERSION"),
            evidence.display(),
            bytes.len(),
            fingerprint::of_bytes(&bytes),
        );
        assert_eq!(txt, expected);

        // The golden rule: the evidence is exactly as it was.
        assert_eq!(fs::read(&evidence).unwrap(), bytes);
    }

    #[test]
    fn the_folder_must_be_new_or_empty() {
        let dir = test_folder("folder");
        let (evidence, _) = disk(&dir);

        // An empty folder that already exists is fine.
        let empty = dir.join("empty");
        fs::create_dir(&empty).unwrap();
        assert_eq!(recover(&evidence, &empty, time()).unwrap().saved.len(), 2);

        // Running again into the same folder: stop, don't mix results.
        let error = recover(&evidence, &empty, time()).unwrap_err();
        assert_eq!(
            error,
            format!(
                "'{}' already has files in it: choose another folder with --out, or empty it first",
                empty.display()
            )
        );

        // A file is not a folder.
        let error = recover(&evidence, &evidence, time()).unwrap_err();
        assert!(error.ends_with("is a file, not a folder"), "{error}");
    }

    #[test]
    fn no_photos_still_records_the_evidence() {
        let dir = test_folder("none");
        let evidence = dir.join("blank.img");
        fs::write(&evidence, vec![0u8; 2048]).unwrap();
        let out = dir.join("out");

        let recovery = recover(&evidence, &out, time()).unwrap();
        assert!(recovery.saved.is_empty());
        assert_eq!(
            fs::read_to_string(out.join("report.csv")).unwrap(),
            "number,file,type,offset,size,sha256\n"
        );
        let txt = fs::read_to_string(out.join("evidence.txt")).unwrap();
        assert!(txt.contains("photos:    0\n"), "{txt}");
        assert!(txt.contains("unchanged: yes"), "{txt}");
    }

    #[test]
    fn a_missing_evidence_file() {
        let dir = test_folder("missing");
        let error = recover(&dir.join("nope.img"), &dir.join("out"), time()).unwrap_err();
        assert!(error.starts_with("can't read"), "{error}");
        // Nothing is created when the evidence can't be read.
        assert!(!dir.join("out").exists());
    }

    #[test]
    fn a_changed_evidence_file_is_reported() {
        let recovery = Recovery {
            evidence: Fingerprint {
                size: 1,
                sha256: "ab".into(),
            },
            unchanged: false,
            saved: vec![],
        };
        let txt = evidence_txt("disk.img", &recovery, time());
        assert!(txt.contains("unchanged: NO: the fingerprint changed during the scan"));
    }

    #[test]
    fn dates() {
        assert_eq!(utc(UNIX_EPOCH), "1970-01-01 00:00:00 UTC");
        assert_eq!(utc(time()), "2026-12-19 13:40:05 UTC");
        // A leap day.
        assert_eq!(
            utc(UNIX_EPOCH + Duration::from_secs(1_709_164_800)),
            "2024-02-29 00:00:00 UTC"
        );
        assert_eq!(
            utc(UNIX_EPOCH + Duration::from_secs(951_782_400)),
            "2000-02-29 00:00:00 UTC"
        );
    }

    #[test]
    fn kinds_have_extensions() {
        assert_eq!(Kind::Jpeg.extension(), "jpg");
        assert_eq!(Kind::Png.extension(), "png");
    }
}
