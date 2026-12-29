# 7. The graphics chip encodes H.264, and software does the rest

Decided on 29 December 2026.

**Context.** Encoding takes most of the time of a video job. The spec wants Quick Sync first and software for "Smallest file".

**Decision.** For MP4, MKV and MOV, Quintray lets each kind of chip (Intel, NVIDIA, AMD) encode one second, once, and uses the first that works. If the chip fails in a real job, the same job runs again in software. "Smallest file" always uses software. WebM always uses software too.

**Why WebM is different.** On this PC the Intel encoder for VP9 stopped for ever in 3 of 5 runs of the same 6 s clip. The software encoder in its fast mode took 1.2 s, against 2.6 s when the chip did finish.

| 6 s at 1920 x 1080 | Time | Size | Likeness (SSIM) |
| --- | --- | --- | --- |
| H.264, Quick Sync, quality 23 | not timed | 5.5 MB | 0.9963 |
| H.264, software, quality 23 | 1.3 s | 4.6 MB | 0.9957 |
| VP9, software, fast mode | 1.6 s | 6.5 MB | 0.9821 |

The clip is drawn by a program, so these numbers compare the encoders and say little about real films.

**Limits.** NVIDIA and AMD chips were never tried, because this PC has neither. The test shows only that Quintray falls back to software when they are missing.
