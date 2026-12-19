# Zuno Forensics

**Zuno Forensics** recovers deleted photos from disk images, and proves the evidence was not
changed. Written in Rust by Tisa Akhter, as part of the [Zuno](https://github.com/webdomain0126/zuno-lang) family.

> Status: **in progress.** Step 1 (the photo carver) finds photos; saving them comes next.

## The golden rule

The evidence file is **only ever read, never changed**. Every scan records the SHA-256
fingerprint of the whole evidence file, so anyone can check later that it is the same.

## What is a fingerprint?

A SHA-256 fingerprint is a 64-character code made from every byte of a file. If even one byte
changes, the code is completely different. The same code later proves the file was not changed.

## Use it

```
cargo run -- hash disk.img      # the fingerprint of a file
cargo run -- carve disk.img     # find the photos inside a disk image
cargo run -- --help
```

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

   #  type          offset          size
   1  JPEG        10485760          1001
   2  PNG         20972543           211
found 2 photos
```

## Plan

- [x] Project, `hash` command, read-only fingerprints
- [x] Find JPEG (`FF D8 FF` … `FF D9`) and PNG (`89 50 4E 47` … `IEND`) inside a disk image,
  following each file's own structure, so a preview picture inside a photo doesn't cut it short
- [ ] Save recovered files, each with its fingerprint, plus `report.csv`
- [ ] Tests with a small practice disk image
- Later: a timeline of events, a forensics query language built on Zuno

Practice only on your own drives or on public practice images (like
[Digital Corpora](https://digitalcorpora.org)).

## License

MIT
