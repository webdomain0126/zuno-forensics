# Zuno Forensics

**Zuno Forensics** recovers deleted photos from disk images, and proves the evidence was not
changed. Written in Rust by Tisa Akhter, as part of the [Zuno](https://github.com/webdomain0126/zuno-lang) family.

> Status: **v0.1.0**, the first release: the photo carver finds and saves JPEG and PNG photos.
> See [CHANGELOG.md](CHANGELOG.md).

## The golden rule

The evidence file is **only ever read, never changed**. Every scan records the SHA-256
fingerprint of the whole evidence file, so anyone can check later that it is the same.

## What is a fingerprint?

A SHA-256 fingerprint is a 64-character code made from every byte of a file. If even one byte
changes, the code is completely different. The same code later proves the file was not changed.

## Install

**Download (no Rust needed):** open the [latest release](https://github.com/webdomain0126/zuno-forensics/releases/latest),
download the file for your computer, and unzip it:

| Computer | File |
|---|---|
| Windows | `zuno-forensics-…-x86_64-pc-windows-msvc.zip` |
| Linux | `zuno-forensics-…-x86_64-unknown-linux-gnu.tar.gz` |
| Mac (M1 and newer) | `zuno-forensics-…-aarch64-apple-darwin.tar.gz` |
| Mac (Intel) | `zuno-forensics-…-x86_64-apple-darwin.tar.gz` |

Each download includes `practice-disk.img`, a tiny disk where photos were deleted, to try it on.

**With Rust:** `cargo install zuno-forensics`

## Use it

```
zuno-forensics carve practice-disk.img          # find the photos and save them into 'recovered'
zuno-forensics carve disk.img --out case-42     # or into another new folder
zuno-forensics hash disk.img                    # the fingerprint of a file
zuno-forensics --help
```

(On Windows, write `zuno-forensics.exe`. From the source code, use `cargo run -- carve ...`.)

## How carving works

When a photo is deleted, the disk usually just forgets where it is; its bytes are often still
there. The carver reads the disk image piece by piece and notes every place a start mark
appears (`FF D8 FF` for JPEG, `89 50 4E 47 0D 0A 1A 0A` for PNG). At each place it follows the
file's own structure (JPEG segments, PNG chunks) to find its real end. Broken or cut-off files
are not reported.

```
$ zuno-forensics carve disk.img
evidence: disk.img
size:     314612360 bytes
sha256:   …

   #  type          offset          size  file
   1  JPEG        10485760          1001  001_10485760.jpg
   2  PNG         20972543           211  002_20972543.png
found 2 photos

evidence unchanged: same fingerprint before and after
saved to: recovered (with report.csv and evidence.txt)
```

The output folder (new or empty, so results never mix) gets:

- each photo, named by its number and where it was found: `001_10485760.jpg`
- `report.csv`: one row per photo with its SHA-256 fingerprint (opens in Excel)
- `evidence.txt`: the evidence's name, size and fingerprint, whether it was unchanged after the
  scan, the time (UTC) and the tool version

Every saved photo is read back to check its fingerprint.

## Plan

**Step 1: the photo carver**


- [x] Project, `hash` command, read-only fingerprints
- [x] Find JPEG (`FF D8 FF` … `FF D9`) and PNG (`89 50 4E 47` … `IEND`) inside a disk image,
  following each file's own structure, so a preview picture inside a photo doesn't cut it short
- [x] Save recovered files, each with its fingerprint, plus `report.csv` and `evidence.txt`
- [x] Tests with a real practice disk: a tiny FAT disk where photos were deleted, and one was
  overwritten by a new file (see [tests/data](tests/data/README.md))

**Next steps** (v1.0 planned for December 2027, together with Zuno v1.0):

| Step | What | When |
|---|---|---|
| 2 | More file types: PDF, ZIP (also Word/Excel/PowerPoint), GIF, then video and audio | Jan–Mar 2027 |
| 3 | A timeline: when files were made, changed and deleted | Apr–Jun 2027 |
| 4 | A query language in Zuno style: `find photos where size > 1MB` | Jul–Sep 2027 |
| 5 | A Zuno library: forensics tools inside Zuno programs | Oct–Nov 2027 |

Practice only on your own drives or on public practice images (like
[Digital Corpora](https://digitalcorpora.org)).

## License

MIT
