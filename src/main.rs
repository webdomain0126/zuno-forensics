//! Zuno Forensics: tools for investigating disk images.
//!
//! The golden rule: the evidence file is only ever **read**, never changed.
//!
//! Commands:
//!   zuno-forensics carve <evidence> [--out <folder>]
//!                                     find and recover deleted photos
//!   zuno-forensics hash <evidence>    show the SHA-256 fingerprint of a file
//!   zuno-forensics --version
//!   zuno-forensics --help

mod carve;
mod fingerprint;
mod recover;

use std::path::Path;
use std::process::ExitCode;
use std::time::SystemTime;

const VERSION: &str = env!("CARGO_PKG_VERSION");

const HELP: &str = "Zuno Forensics: recover deleted photos from disk images

Usage:
  zuno-forensics carve <evidence>   find and save deleted photos (JPEG, PNG)
                                    into a new folder called 'recovered'
      --out <folder>                save into another (new or empty) folder
  zuno-forensics hash <evidence>    show the SHA-256 fingerprint of a file
  zuno-forensics --version          show the version
  zuno-forensics --help             show this help

The evidence file is only read, never changed.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match start(&args) {
        Ok(lines) => {
            for line in lines {
                println!("{line}");
            }
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Runs one command and gives back the lines to show, or an error message.
fn start(args: &[String]) -> Result<Vec<String>, String> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        [] | ["--help"] | ["-h"] | ["help"] => Ok(vec![HELP.to_string()]),
        ["--version"] | ["-V"] | ["version"] => Ok(vec![format!("zuno-forensics {VERSION}")]),
        ["hash", file] => {
            let print = fingerprint::of_file(Path::new(file))?;
            Ok(vec![
                format!("{}  {file}", print.sha256),
                format!("{} bytes", print.size),
            ])
        }
        ["carve", file] => carve_command(file, "recovered"),
        ["carve", file, "--out", out] | ["carve", "--out", out, file] => carve_command(file, out),
        ["hash" | "carve"] => Err(format!(
            "'{}' needs an evidence file, like: zuno-forensics {} disk.img",
            args[0], args[0]
        )),
        ["carve", .., "--out"] => {
            Err("'--out' needs a folder name, like: --out recovered".to_string())
        }
        ["hash", ..] => Err(format!("'hash' takes one file, but got {}", args.len() - 1)),
        ["carve", ..] => {
            Err("use: zuno-forensics carve <evidence> (or add --out <folder>)".to_string())
        }
        [other, ..] => Err(format!(
            "unknown command '{other}'. Try: zuno-forensics --help"
        )),
    }
}

/// `zuno-forensics carve <evidence> [--out <folder>]`: saves every photo
/// found, with the reports, and shows a table of them.
fn carve_command(file: &str, out: &str) -> Result<Vec<String>, String> {
    let recovery = recover::recover(Path::new(file), Path::new(out), SystemTime::now())?;

    let mut lines = vec![
        format!("evidence: {file}"),
        format!("size:     {} bytes", recovery.evidence.size),
        format!("sha256:   {}", recovery.evidence.sha256),
        String::new(),
    ];
    if recovery.saved.is_empty() {
        lines.push("no photos found".to_string());
    } else {
        lines.push(format!(
            "{:>4}  {:<4}  {:>14}  {:>12}  {}",
            "#", "type", "offset", "size", "file"
        ));
        for (i, s) in recovery.saved.iter().enumerate() {
            lines.push(format!(
                "{:>4}  {:<4}  {:>14}  {:>12}  {}",
                i + 1,
                s.found.kind.name(),
                s.found.offset,
                s.found.size,
                s.file
            ));
        }
        let word = if recovery.saved.len() == 1 {
            "photo"
        } else {
            "photos"
        };
        lines.push(format!("found {} {word}", recovery.saved.len()));
    }
    lines.push(String::new());
    lines.push(if recovery.unchanged {
        "evidence unchanged: same fingerprint before and after".to_string()
    } else {
        "WARNING: the evidence's fingerprint changed during the scan".to_string()
    });
    lines.push(format!(
        "saved to: {out} (with report.csv and evidence.txt)"
    ));
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Result<Vec<String>, String> {
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        start(&args)
    }

    #[test]
    fn help_and_version() {
        assert!(run(&[]).unwrap()[0].contains("Usage:"));
        assert!(run(&["--help"]).unwrap()[0].contains("never changed"));
        assert_eq!(run(&["--version"]).unwrap(), ["zuno-forensics 0.1.0"]);
        assert_eq!(run(&["-V"]).unwrap(), ["zuno-forensics 0.1.0"]);
    }

    #[test]
    fn command_mistakes() {
        assert_eq!(
            run(&["carve"]).unwrap_err(),
            "'carve' needs an evidence file, like: zuno-forensics carve disk.img"
        );
        assert_eq!(
            run(&["hash", "a", "b"]).unwrap_err(),
            "'hash' takes one file, but got 2"
        );
        assert_eq!(
            run(&["scan"]).unwrap_err(),
            "unknown command 'scan'. Try: zuno-forensics --help"
        );
        assert!(
            run(&["hash", "no-such-file.img"])
                .unwrap_err()
                .starts_with("can't read 'no-such-file.img'")
        );
    }

    #[test]
    fn hash_shows_the_fingerprint() {
        let dir = std::env::temp_dir().join("zf-main-test");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("abc.img");
        std::fs::write(&file, b"abc").unwrap();
        let path = file.to_str().unwrap();
        let lines = run(&["hash", path]).unwrap();
        assert_eq!(
            lines,
            [
                format!("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  {path}"),
                "3 bytes".to_string()
            ]
        );
    }

    #[test]
    fn carve_saves_and_lists_the_photos() {
        let dir = recover::test_folder("main-carve");
        let file = dir.join("disk.img");
        let jpg = include_bytes!("../tests/data/plain.jpg");
        let png = include_bytes!("../tests/data/plain.png");
        let mut disk = vec![0u8; 512];
        disk.extend_from_slice(jpg);
        disk.extend(vec![0u8; 100]);
        disk.extend_from_slice(png);
        std::fs::write(&file, &disk).unwrap();
        let path = file.to_str().unwrap();
        let out = dir.join("found");
        let out = out.to_str().unwrap();

        let lines = run(&["carve", path, "--out", out]).unwrap();
        assert_eq!(lines[0], format!("evidence: {path}"));
        assert_eq!(lines[1], format!("size:     {} bytes", disk.len()));
        let png_at = 512 + jpg.len() + 100;
        let row = |n: &str, t: &str, o: String, s: String, f: String| {
            format!("{n:>4}  {t:<4}  {o:>14}  {s:>12}  {f}")
        };
        assert_eq!(
            lines[4..],
            [
                row("#", "type", "offset".into(), "size".into(), "file".into()),
                row(
                    "1",
                    "JPEG",
                    "512".into(),
                    jpg.len().to_string(),
                    "001_512.jpg".into()
                ),
                row(
                    "2",
                    "PNG",
                    png_at.to_string(),
                    png.len().to_string(),
                    format!("002_{png_at}.png")
                ),
                "found 2 photos".to_string(),
                String::new(),
                "evidence unchanged: same fingerprint before and after".to_string(),
                format!("saved to: {out} (with report.csv and evidence.txt)"),
            ]
        );
        assert_eq!(std::fs::read(dir.join("found/001_512.jpg")).unwrap(), jpg);

        // --out can also come first.
        let out2 = dir.join("again");
        let out2 = out2.to_str().unwrap();
        assert!(run(&["carve", "--out", out2, path]).is_ok());

        std::fs::write(&file, [0u8; 64]).unwrap();
        let out3 = dir.join("none");
        let lines = run(&["carve", path, "--out", out3.to_str().unwrap()]).unwrap();
        assert_eq!(lines[4], "no photos found");
    }

    #[test]
    fn carve_mistakes() {
        assert_eq!(
            run(&["carve", "disk.img", "--out"]).unwrap_err(),
            "'--out' needs a folder name, like: --out recovered"
        );
        assert_eq!(
            run(&["carve", "a.img", "b.img"]).unwrap_err(),
            "use: zuno-forensics carve <evidence> (or add --out <folder>)"
        );
    }
}
