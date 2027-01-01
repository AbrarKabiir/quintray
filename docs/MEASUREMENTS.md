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

## Release 0.2, 30 December 2026

Everything was measured again with the documents and the new office in the house.

| Promise in SPEC section 6 | Limit | Measured |
| --- | --- | --- |
| Frames a second at 1920 x 1080 | 60 (target) | 59.8 on average. Slowest single frame 37 ms |
| Frames a second at 1366 x 720 | none given | 59.9 on average. Slowest single frame 27 ms |
| Changing tools blocks the window | 50 ms | No task as long as 50 ms |
| Draw calls | 100 | 17 |
| Triangles | 100,000 | 80,010 |
| Script for each frame of air | 1 ms (target) | 0.24 ms snow, 0.13 ms seeds, 0.08 ms fireflies |
| Processor while the air moves | 3% (target) | 0.8% snow, 0.6% seeds, 0.6% fireflies |
| Processor at rest | 1% | 0.04% |
| Memory at rest, 1366 x 768 | 300 MB | 280 MB |
| Memory at rest, 1920 x 1080 | 500 MB | 416 to 421 MB |
| Memory at rest, 2560 x 1440 | 500 MB | 424 to 430 MB. It was 735 MB in the first run, see ADR 10 |
| A usable window | 2 s | 0.5 s. The very first start took 0.8 s |
| One video, longer because of the scene | 1 s | 0.8 s |
| 200 photos, longer because of the scene | 3% | No difference that can be measured |
| Reading a scan, longer because of the scene | 1 s | 0.1 s |
| Joining PDFs, longer because of the scene | 1 s | 0.0 s |

**A book of 900 pages.** It is looked at in less than two seconds, one second of which is the drop itself. The first small pages are there 0.2 s after a click on "Pages". Rolling from the first page to the last never blocks the window for 50 ms. It takes up to 630 MB while it rolls, and 370 MB half a minute later. Leaving out one page, saving the other 899 and checking each of them takes 9 seconds.

The spec limits memory only for a window at rest. The 630 MB are pictures that WebView2 has not let go of yet.

**Offline.** `npm run test:offline` drove 46 tests through the real window and looked at every connection. Quintray and its own engines opened none, LibreOffice opened none, and WebView2 made its own sign-in call twice (ADR 11). `npm run watch-office` looks at Microsoft Office apart: while Word turned one PDF into a Word file, it connected four times by itself. Quintray asks before the first use (ADR 17).

## Release 0.5, 1 January 2027

All five rooms are open. Somebody has been in each of them before the window comes to rest.

| Promise in SPEC section 6 | Limit | Measured |
| --- | --- | --- |
| Frames a second at 1920 x 1080 | 60 (target) | 59.9 on average. Slowest single frame 21 ms |
| Frames a second at 1366 x 720 | none given | 59.9 on average. Slowest single frame 18 ms |
| Changing tools blocks the window | 50 ms | No task as long as 50 ms |
| Draw calls and triangles | 100 and 100,000 | Below both in every room. `npm test` checks it |
| Script for each frame of air | 1 ms (target) | 0.24 ms snow, 0.13 ms seeds, 0.08 ms fireflies |
| Processor while the air moves | 3% (target) | 0.7% snow, 0.6% seeds, 0.5% fireflies |
| Processor at rest, also with watched folders | 1% | 0.01 to 0.06% |
| Memory at rest, 1366 x 768 | 300 MB | 283 to 294 MB, see ADR 35 and 36 |
| Memory at rest, 1920 x 1080 | 500 MB | 403 MB |
| Memory at rest, 2560 x 1440 | 500 MB | 445 MB |
| A usable window | 2 s | 0.9 s. Earlier on the same day it was 0.5 s, and version 0.4 takes 0.9 s now too |
| One video, longer because of the scene | 1 s | 0.9 s |
| A batch of photos, longer because of the scene | 3% | No difference that can be measured |

**A thousand files in Find.** They are read in 9 to 13 seconds. A search takes 13 ms, and the slowest took 53 ms. A new file is found after 9 seconds.

**Ten thousand cards in Study.** They come in from Anki in 3 to 7 seconds, and the window never stops meanwhile. A search in them takes 30 ms at most, and the next card is there 40 ms after an answer at the latest.
