# Zuno Forensics

**Zuno Forensics** recovers deleted photos from disk images, and proves the evidence was not
changed. Written in Rust by Tisa Akhter, as part of the [Zuno](https://github.com/webdomain0126/zuno-lang) family.

> Status: **in progress.** Step 1 (the photo carver) is being built.

## The golden rule

The evidence file is **only ever read, never changed**. Every scan records the SHA-256
fingerprint of the whole evidence file, so anyone can check later that it is the same.

## What is a fingerprint?

A SHA-256 fingerprint is a 64-character code made from every byte of a file. If even one byte
changes, the code is completely different. The same code later proves the file was not changed.

## Use it

```
cargo run -- hash disk.img      # the fingerprint of a file
cargo run -- carve disk.img     # find and recover photos (coming in step 1)
cargo run -- --help
```

## Plan

- [x] Project, `hash` command, read-only fingerprints
- [ ] Find JPEG (`FF D8 FF` … `FF D9`) and PNG (`89 50 4E 47` … `IEND`) inside a disk image
- [ ] Save recovered files, each with its fingerprint, plus `report.csv`
- [ ] Tests with a small practice disk image
- Later: a timeline of events, a forensics query language built on Zuno

Practice only on your own drives or on public practice images (like
[Digital Corpora](https://digitalcorpora.org)).

## License

MIT
