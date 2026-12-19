//! Zuno Forensics: tools for investigating disk images.
//!
//! The golden rule: the evidence file is only ever **read**, never changed.
//!
//! Commands:
//!   zuno-forensics carve <evidence>   find and recover deleted photos
//!   zuno-forensics hash <evidence>    show the SHA-256 fingerprint of a file
//!   zuno-forensics --version
//!   zuno-forensics --help

mod carve;
mod fingerprint;

use std::fs::File;
use std::path::Path;
use std::process::ExitCode;

const VERSION: &str = env!("CARGO_PKG_VERSION");

const HELP: &str = "Zuno Forensics: recover deleted photos from disk images

Usage:
  zuno-forensics carve <evidence>   find and recover deleted photos (JPEG, PNG)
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
        ["carve", file] => carve_command(file),
        ["hash" | "carve"] => Err(format!(
            "'{}' needs an evidence file, like: zuno-forensics {} disk.img",
            args[0], args[0]
        )),
        [command, ..] if matches!(*command, "hash" | "carve") => Err(format!(
            "'{command}' takes one evidence file, but got {}",
            args.len() - 1
        )),
        [other, ..] => Err(format!(
            "unknown command '{other}'. Try: zuno-forensics --help"
        )),
    }
}

/// `zuno-forensics carve <evidence>`: the evidence's fingerprint, then a
/// table of every photo found inside it.
fn carve_command(file: &str) -> Result<Vec<String>, String> {
    let print = fingerprint::of_file(Path::new(file))?;
    let mut evidence = File::open(file).map_err(|e| format!("can't read '{file}': {e}"))?;
    let found = carve::scan(&mut evidence).map_err(|e| format!("can't read '{file}': {e}"))?;

    let mut lines = vec![
        format!("evidence: {file}"),
        format!("size:     {} bytes", print.size),
        format!("sha256:   {}", print.sha256),
        String::new(),
    ];
    if found.is_empty() {
        lines.push("no photos found".to_string());
        return Ok(lines);
    }
    lines.push(format!(
        "{:>4}  {:<4}  {:>14}  {:>12}",
        "#", "type", "offset", "size"
    ));
    for (i, f) in found.iter().enumerate() {
        lines.push(format!(
            "{:>4}  {:<4}  {:>14}  {:>12}",
            i + 1,
            f.kind.name(),
            f.offset,
            f.size
        ));
    }
    let word = if found.len() == 1 { "photo" } else { "photos" };
    lines.push(format!("found {} {word}", found.len()));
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
            "'hash' takes one evidence file, but got 2"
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
    fn carve_lists_the_photos() {
        let dir = std::env::temp_dir().join("zf-carve-test");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("disk.img");
        let jpg = include_bytes!("../tests/data/plain.jpg");
        let png = include_bytes!("../tests/data/plain.png");
        let mut disk = vec![0u8; 512];
        disk.extend_from_slice(jpg);
        disk.extend(vec![0u8; 100]);
        disk.extend_from_slice(png);
        std::fs::write(&file, &disk).unwrap();
        let path = file.to_str().unwrap();

        let lines = run(&["carve", path]).unwrap();
        assert_eq!(lines[0], format!("evidence: {path}"));
        assert_eq!(lines[1], format!("size:     {} bytes", disk.len()));
        let png_at = 512 + jpg.len() + 100;
        assert_eq!(
            lines[4..],
            [
                format!(
                    "{:>4}  {:<4}  {:>14}  {:>12}",
                    "#", "type", "offset", "size"
                ),
                format!("{:>4}  {:<4}  {:>14}  {:>12}", 1, "JPEG", 512, jpg.len()),
                format!("{:>4}  {:<4}  {:>14}  {:>12}", 2, "PNG", png_at, png.len()),
                "found 2 photos".to_string(),
            ]
        );

        std::fs::write(&file, [0u8; 64]).unwrap();
        assert_eq!(
            run(&["carve", path]).unwrap().last().unwrap(),
            "no photos found"
        );
    }
}
