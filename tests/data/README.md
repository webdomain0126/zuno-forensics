# Test data

Small real photos, made for these tests:

| File | What it is |
|---|---|
| `plain.jpg` | a normal JPEG (32×24) |
| `progressive.jpg` | a progressive JPEG (several scans) |
| `thumbnail.jpg` | a JPEG with a small preview JPEG inside it |
| `plain.png` | a normal PNG (20×20) |

## practice-disk.img

A tiny 512 KB FAT disk, like a USB stick or memory card, made like this:

```
mkfs.fat -C -i 2026121 -n PRACTICE practice-disk.img 512
mcopy -i practice-disk.img plain.jpg       ::holiday.jpg
mcopy -i practice-disk.img notes.txt       ::notes.txt
mcopy -i practice-disk.img progressive.jpg ::friends.jpg
mcopy -i practice-disk.img plain.png       ::logo.png
mcopy -i practice-disk.img thumbnail.jpg   ::camera.jpg
mdel  -i practice-disk.img ::holiday.jpg ::friends.jpg ::logo.png
mcopy -i practice-disk.img song.txt        ::song.txt     # 2,700 bytes
```

So three photos were deleted, and then a new file was saved. The disk reused the free space
at its start for `song.txt`, which overwrote `holiday.jpg` and `friends.jpg`. They are gone for
real. `logo.png` was deleted too, but nothing was written over it, so it can be recovered.
`camera.jpg` was never deleted.
