# Changelog

All notable changes to Zuno Forensics are listed here.

## [0.1.0] - 2026-12-20

The first release: Step 1, the photo carver.

### Added

- **`carve`:** finds deleted JPEG and PNG photos inside a disk image and saves them into a new
  folder (`recovered`, or `--out <folder>`), named by number and place: `001_10485760.jpg`.
  - Follows each file's own structure (JPEG segments, PNG chunks), so a preview picture inside
    a photo doesn't cut it short, and broken or cut-off files are not reported.
  - Reads big disk images piece by piece, so they don't need big memory.
- **Reports:** `report.csv` (one row per photo, with its SHA-256 fingerprint) and
  `evidence.txt` (the evidence's name, size, fingerprint, scan time and tool version).
- **The golden rule:** the evidence is only read, never changed. It is fingerprinted before and
  after the scan, and every saved photo is read back to check its fingerprint.
- **`hash`:** the SHA-256 fingerprint of any file.
- A real practice disk (`practice-disk.img`): a tiny FAT disk where photos were deleted, and one
  was overwritten by a new file.
- Downloads for Windows, Linux and macOS on every GitHub release.
