//! File carving: finding whole files inside the raw bytes of a disk image.
//!
//! When a photo is deleted, the disk usually just forgets where it is; its
//! bytes are often still there. Every JPEG starts with `FF D8 FF` and every
//! PNG with `89 50 4E 47 0D 0A 1A 0A`, so the carver:
//!
//! 1. reads the image piece by piece and notes every place a start mark
//!    appears, then
//! 2. at each of those places, follows the file's own structure to find
//!    where it really ends:
//!    - a JPEG is a row of segments, each saying how long it is; after the
//!      picture data comes the end mark `FF D9`
//!    - a PNG is a row of chunks, each saying how long it is; the last one
//!      is called `IEND`
//!
//! Following the structure (instead of just looking for the next `FF D9`)
//! matters: many photos hold a small preview picture inside them, with its
//! own `FF D9`. The structure skips over it, so the photo is not cut short,
//! and the preview is not reported as a second photo.
//!
//! The evidence is only read, never changed.

use std::io::{self, Read, Seek, SeekFrom};

/// The kinds of file the carver can find.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Jpeg,
    Png,
}

impl Kind {
    /// The usual file extension: `jpg` or `png`.
    pub fn extension(self) -> &'static str {
        match self {
            Kind::Jpeg => "jpg",
            Kind::Png => "png",
        }
    }

    /// How the kind is shown: `JPEG` or `PNG`.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Jpeg => "JPEG",
            Kind::Png => "PNG",
        }
    }

    fn signature(self) -> &'static [u8] {
        match self {
            Kind::Jpeg => &[0xFF, 0xD8, 0xFF],
            Kind::Png => &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A],
        }
    }

    fn length(self, bytes: &[u8], at_end: bool) -> Parse {
        let found = match self {
            Kind::Jpeg => jpeg_length(bytes),
            Kind::Png => png_length(bytes),
        };
        match found {
            Parse::NeedMore if at_end => Parse::Invalid,
            other => other,
        }
    }
}

const KINDS: [Kind; 2] = [Kind::Jpeg, Kind::Png];

/// A whole file found inside the evidence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub kind: Kind,
    /// Where it starts: bytes from the start of the evidence.
    pub offset: u64,
    /// How many bytes long it is.
    pub size: u64,
}

/// The biggest photo the carver will follow. A start mark with no end
/// within this many bytes is not a whole photo.
pub const MAX_FILE_SIZE: u64 = 100 * 1024 * 1024;

/// How much is read at a time while looking for start marks.
const PIECE: usize = 1024 * 1024;

/// Finds every whole JPEG and PNG in the evidence, in order.
pub fn scan<R: Read + Seek>(evidence: &mut R) -> io::Result<Vec<Found>> {
    scan_in_pieces(evidence, PIECE)
}

fn scan_in_pieces<R: Read + Seek>(evidence: &mut R, piece: usize) -> io::Result<Vec<Found>> {
    let total = evidence.seek(SeekFrom::End(0))?;
    let starts = find_starts(evidence, piece)?;

    let mut found = Vec::new();
    let mut covered_until = 0u64;
    for (offset, kind) in starts {
        // A start mark inside a photo already found (like its preview
        // picture) is part of that photo, not a new one.
        if offset < covered_until {
            continue;
        }
        if let Some(size) = follow(evidence, kind, offset, total)? {
            found.push(Found { kind, offset, size });
            covered_until = offset + size;
        }
    }
    Ok(found)
}

/// Step 1: every place a start mark appears, in order. The evidence is read
/// piece by piece; each piece keeps the last few bytes of the one before,
/// so a mark split across two pieces is still seen.
fn find_starts<R: Read + Seek>(evidence: &mut R, piece: usize) -> io::Result<Vec<(u64, Kind)>> {
    let longest = KINDS.iter().map(|k| k.signature().len()).max().unwrap_or(1);
    let keep = longest - 1;

    evidence.seek(SeekFrom::Start(0))?;
    let mut starts = Vec::new();
    let mut window: Vec<u8> = Vec::with_capacity(piece + keep);
    let mut window_start = 0u64; // where window[0] is in the evidence
    let mut buffer = vec![0u8; piece];

    loop {
        let n = read_full(evidence, &mut buffer)?;
        let last = n == 0;
        window.extend_from_slice(&buffer[..n]);

        // Marks that start in the part we won't keep for the next round.
        let check_until = if last {
            window.len()
        } else {
            window.len().saturating_sub(keep)
        };
        for i in 0..check_until {
            for kind in KINDS {
                if window[i..].starts_with(kind.signature()) {
                    starts.push((window_start + i as u64, kind));
                }
            }
        }
        if last {
            return Ok(starts);
        }
        window.drain(..check_until);
        window_start += check_until as u64;
    }
}

/// Step 2: follows a file from its start mark. Reads a little first, and
/// more only when needed, up to `MAX_FILE_SIZE`.
fn follow<R: Read + Seek>(
    evidence: &mut R,
    kind: Kind,
    offset: u64,
    total: u64,
) -> io::Result<Option<u64>> {
    let available = (total - offset).min(MAX_FILE_SIZE);
    let mut want = 64 * 1024u64;
    loop {
        let size = want.min(available);
        let mut bytes = vec![0u8; size as usize];
        evidence.seek(SeekFrom::Start(offset))?;
        read_full(evidence, &mut bytes)?;
        match kind.length(&bytes, size == available) {
            Parse::Whole(length) => return Ok(Some(length as u64)),
            Parse::Invalid => return Ok(None),
            Parse::NeedMore => want *= 4,
        }
    }
}

/// Reads until the buffer is full or the evidence ends.
fn read_full<R: Read>(evidence: &mut R, buffer: &mut [u8]) -> io::Result<usize> {
    let mut filled = 0;
    while filled < buffer.len() {
        match evidence.read(&mut buffer[filled..])? {
            0 => break,
            n => filled += n,
        }
    }
    Ok(filled)
}

/// What following a file's structure found.
#[derive(Debug, PartialEq)]
enum Parse {
    /// A whole file this many bytes long.
    Whole(usize),
    /// The structure is fine so far, but more bytes are needed.
    NeedMore,
    /// Not a real file (or a broken one).
    Invalid,
}

fn be16(bytes: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_be_bytes([*bytes.get(at)?, *bytes.get(at + 1)?]) as usize)
}

fn be32(bytes: &[u8], at: usize) -> Option<usize> {
    let b = bytes.get(at..at + 4)?;
    Some(u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize)
}

/// A JPEG: `FF D8`, then segments `FF xx` with a 2-byte length, then after
/// "start of scan" (`FF DA`) the picture data, until the end mark `FF D9`.
/// Inside picture data, `FF 00` is a plain `FF` byte and `FF D0`..`FF D7`
/// are restart marks; any other `FF xx` is the next segment (progressive
/// JPEGs have several scans).
fn jpeg_length(bytes: &[u8]) -> Parse {
    let mut i = 2; // after FF D8
    let mut seen_scan = false;
    loop {
        // A segment: FF (maybe several), then the marker.
        match bytes.get(i) {
            None => return Parse::NeedMore,
            Some(0xFF) => {}
            Some(_) => return Parse::Invalid,
        }
        while bytes.get(i + 1) == Some(&0xFF) {
            i += 1;
        }
        let Some(&marker) = bytes.get(i + 1) else {
            return Parse::NeedMore;
        };
        match marker {
            0xD9 if seen_scan => return Parse::Whole(i + 2),
            0xD9 | 0x00 | 0xD8 => return Parse::Invalid,
            0x01 | 0xD0..=0xD7 => {
                i += 2;
                continue;
            }
            _ => {}
        }
        let Some(length) = be16(bytes, i + 2) else {
            return Parse::NeedMore;
        };
        if length < 2 {
            return Parse::Invalid;
        }
        i += 2 + length;
        if marker != 0xDA {
            continue;
        }
        // Picture data, until a real marker.
        seen_scan = true;
        loop {
            let Some(&byte) = bytes.get(i) else {
                return Parse::NeedMore;
            };
            if byte != 0xFF {
                i += 1;
                continue;
            }
            match bytes.get(i + 1) {
                None => return Parse::NeedMore,
                Some(0x00 | 0xD0..=0xD7) => i += 2,
                Some(0xFF) => i += 1,
                Some(_) => break, // the next segment, or the end mark
            }
        }
    }
}

/// A PNG: the 8-byte signature, then chunks: a 4-byte length, a 4-letter
/// name, the data, and a 4-byte check code. The first chunk is `IHDR` (13
/// bytes of data) and the last is `IEND`.
fn png_length(bytes: &[u8]) -> Parse {
    let mut i = 8;
    let mut first = true;
    loop {
        let (Some(length), Some(name)) = (be32(bytes, i), bytes.get(i + 4..i + 8)) else {
            return Parse::NeedMore;
        };
        if length > 0x7FFF_FFFF || !name.iter().all(u8::is_ascii_alphabetic) {
            return Parse::Invalid;
        }
        if first && (name != b"IHDR" || length != 13) {
            return Parse::Invalid;
        }
        first = false;
        i += 12 + length;
        if name == b"IEND" {
            return if i <= bytes.len() {
                Parse::Whole(i)
            } else {
                Parse::NeedMore
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    const PLAIN_JPG: &[u8] = include_bytes!("../tests/data/plain.jpg");
    const PROGRESSIVE_JPG: &[u8] = include_bytes!("../tests/data/progressive.jpg");
    const THUMBNAIL_JPG: &[u8] = include_bytes!("../tests/data/thumbnail.jpg");
    const PLAIN_PNG: &[u8] = include_bytes!("../tests/data/plain.png");

    fn scan_bytes(bytes: &[u8]) -> Vec<Found> {
        scan(&mut Cursor::new(bytes)).unwrap()
    }

    /// Some bytes that are not a photo: they change, and never contain
    /// FF or 89, so they can't look like a start mark.
    fn junk(n: usize) -> Vec<u8> {
        (0..n).map(|i| (i * 7 % 128) as u8).collect()
    }

    #[test]
    fn real_photos_have_the_right_length() {
        assert_eq!(jpeg_length(PLAIN_JPG), Parse::Whole(PLAIN_JPG.len()));
        assert_eq!(
            jpeg_length(PROGRESSIVE_JPG),
            Parse::Whole(PROGRESSIVE_JPG.len())
        );
        assert_eq!(
            jpeg_length(THUMBNAIL_JPG),
            Parse::Whole(THUMBNAIL_JPG.len())
        );
        assert_eq!(png_length(PLAIN_PNG), Parse::Whole(PLAIN_PNG.len()));
    }

    #[test]
    fn a_photo_alone() {
        assert_eq!(
            scan_bytes(PLAIN_JPG),
            [Found {
                kind: Kind::Jpeg,
                offset: 0,
                size: PLAIN_JPG.len() as u64
            }]
        );
    }

    #[test]
    fn photos_hidden_among_other_bytes() {
        let mut disk = junk(5000);
        let jpg_at = disk.len() as u64;
        disk.extend_from_slice(PROGRESSIVE_JPG);
        disk.extend(junk(777));
        let png_at = disk.len() as u64;
        disk.extend_from_slice(PLAIN_PNG);
        disk.extend(vec![0u8; 3000]);

        assert_eq!(
            scan_bytes(&disk),
            [
                Found {
                    kind: Kind::Jpeg,
                    offset: jpg_at,
                    size: PROGRESSIVE_JPG.len() as u64
                },
                Found {
                    kind: Kind::Png,
                    offset: png_at,
                    size: PLAIN_PNG.len() as u64
                },
            ]
        );
    }

    #[test]
    fn a_preview_inside_a_photo_is_not_a_second_photo() {
        // thumbnail.jpg holds a small JPEG (with its own FF D8 ... FF D9)
        // inside it. A carver that just looks for the next FF D9 would cut
        // the photo short and report two photos.
        let inner = THUMBNAIL_JPG[3..]
            .windows(3)
            .position(|w| w == [0xFF, 0xD8, 0xFF]);
        assert!(inner.is_some(), "the test photo must hold a preview");

        let found = scan_bytes(THUMBNAIL_JPG);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].size, THUMBNAIL_JPG.len() as u64);
    }

    #[test]
    fn photos_right_next_to_each_other() {
        let disk = [PLAIN_JPG, PLAIN_PNG, PLAIN_JPG].concat();
        let found = scan_bytes(&disk);
        let places: Vec<(Kind, u64)> = found.iter().map(|f| (f.kind, f.offset)).collect();
        let png_at = PLAIN_JPG.len() as u64;
        let jpg2_at = png_at + PLAIN_PNG.len() as u64;
        assert_eq!(
            places,
            [(Kind::Jpeg, 0), (Kind::Png, png_at), (Kind::Jpeg, jpg2_at)]
        );
    }

    #[test]
    fn a_start_mark_split_between_two_pieces_is_found() {
        // With 100-byte pieces, put the PNG mark across a boundary at every
        // possible split.
        for split in 1..8 {
            let mut disk = junk(100 - split);
            disk.extend_from_slice(PLAIN_PNG);
            disk.extend(junk(250));
            let found = scan_in_pieces(&mut Cursor::new(&disk), 100).unwrap();
            assert_eq!(found.len(), 1, "split after {split} bytes");
            assert_eq!(found[0].offset, (100 - split) as u64);
        }
    }

    #[test]
    fn broken_photos_are_not_reported() {
        // Cut off before the end: not a whole photo.
        let mut disk = junk(100);
        disk.extend_from_slice(&PLAIN_JPG[..PLAIN_JPG.len() / 2]);
        assert_eq!(scan_bytes(&disk), []);

        let mut disk = junk(100);
        disk.extend_from_slice(&PLAIN_PNG[..PLAIN_PNG.len() - 5]);
        assert_eq!(scan_bytes(&disk), []);

        // A start mark followed by nonsense.
        let mut disk = vec![0xFF, 0xD8, 0xFF, 0x12, 0x34];
        disk.extend(junk(500));
        assert_eq!(scan_bytes(&disk), []);
        let mut disk = Kind::Png.signature().to_vec();
        disk.extend(junk(500));
        assert_eq!(scan_bytes(&disk), []);
    }

    #[test]
    fn a_jpeg_needs_picture_data_before_its_end() {
        // FF D8, one header segment, then FF D9 at once: no picture at all.
        let empty = [0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0x00, 0x00, 0xFF, 0xD9];
        assert_eq!(jpeg_length(&empty), Parse::Invalid);
    }

    #[test]
    fn a_png_must_start_with_its_header_chunk() {
        // PLAIN_PNG with its IHDR chunk (8 + 13 + 4 bytes) taken out.
        let mut no_header = PLAIN_PNG[..8].to_vec();
        no_header.extend_from_slice(&PLAIN_PNG[8 + 25..]);
        assert_eq!(png_length(&no_header), Parse::Invalid);
    }

    #[test]
    fn a_broken_photo_before_a_good_one() {
        // The half photo is skipped, and the good one after it is found.
        let mut disk = PLAIN_JPG[..400].to_vec();
        let good_at = disk.len() as u64;
        disk.extend_from_slice(PROGRESSIVE_JPG);
        let found = scan_bytes(&disk);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].offset, good_at);
        assert_eq!(found[0].size, PROGRESSIVE_JPG.len() as u64);
    }

    #[test]
    fn empty_and_tiny_evidence() {
        assert_eq!(scan_bytes(&[]), []);
        assert_eq!(scan_bytes(&[0xFF]), []);
        assert_eq!(scan_bytes(&[0xFF, 0xD8, 0xFF]), []);
    }

    #[test]
    fn a_photo_bigger_than_the_first_look_is_followed() {
        // A JPEG with a 200 KB comment segment: bigger than the first
        // 64 KB read, so the carver must read more.
        let comment = vec![b'a'; 65_000];
        let mut big = PLAIN_JPG[..2].to_vec();
        for _ in 0..3 {
            big.extend_from_slice(&[0xFF, 0xFE]);
            big.extend_from_slice(&((comment.len() + 2) as u16).to_be_bytes());
            big.extend_from_slice(&comment);
        }
        big.extend_from_slice(&PLAIN_JPG[2..]);
        let found = scan_bytes(&big);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].size, big.len() as u64);
    }

    #[test]
    fn kinds() {
        assert_eq!(Kind::Jpeg.name(), "JPEG");
        assert_eq!(Kind::Png.name(), "PNG");
    }
}
