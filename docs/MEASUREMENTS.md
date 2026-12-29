# Measurements

Measured on the PC in SPEC section 1 (i5-11400, UHD Graphics 730, 16 GB) with the release build in its real window. Run `npm run measure` in `apps/desktop` to repeat them.

## The house, 29 December 2026

| Promise in SPEC section 6 | Limit | Measured |
| --- | --- | --- |
| Frames a second at 1920 x 1080 | 60 (target) | 59.7 on average over both seasons and all five rooms. Slowest single frame 38 ms |
| Frames a second at 1366 x 720 | none given | 59.8 on average. Slowest single frame 27 ms |
| Changing tools blocks the window | 50 ms | No task as long as 50 ms |
| Draw calls | 100 | 12 with an empty belt |
| Triangles | 100,000 | 80,174 while one season fades into the other |
| Script for each frame of air | 1 ms (target) | 0.24 ms snow, 0.12 ms seeds, 0.08 ms fireflies |
| Processor while the air moves | 3% (target) | 0.9% snow, 0.5% seeds, 0.5% fireflies |
| Frames 45 s after the last input | 0 | 0, with 0.0% processor |

Processor use is the share of the whole PC, as Task Manager shows it, for Quintray and its WebView2 processes together. 1920 x 1080 is emulated, because the screen of this PC has 1366 x 768.

The scene did not have to be made lighter. The picture stayed at full sharpness.
