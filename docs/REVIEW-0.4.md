# Review of release 0.4

Every screen and state that is new in 0.4 was looked at on 1 January 2027, next to `docs/DESIGN.md` and `design/preview.html`. The older screens are in the reviews before this one. Their pictures were compared again.

## What was looked at

| Screen | States | Winter | Summer | Smallest window | Keyboard | Reduced motion |
| --- | --- | --- | --- | --- | --- | --- |
| Find | No folder yet, a folder without files, reading, waiting for the plug, results, nothing found, more than fits | yes | yes | yes | yes | yes |
| A page that was found | PDF with marks, photo with marks, lines of code, a file that is gone | yes | yes | yes | yes | yes |
| Where Quintray looks | The folders, photos on and off, what is left out and why, forget everything | yes | yes | yes | yes | yes |
| The library of the house | Nothing searched, a word in the open book, the same in Bangla | yes | no | no | not needed | yes |

"Yes" means that somebody looked at a picture of it, or that a test walked through it. The pictures are in `apps/desktop/tests/screens/pictures`, and `npm test` compares each of them again.

## What the measurements say

On this PC, in the release build, with nothing else running:

| What | Limit | Measured |
| --- | --- | --- |
| Reading 1,000 mixed files for the first time | none | 13 s, at most 409 MB |
| A search in them | 100 ms | 13 ms. The slowest took 43 ms |
| The window while it reads | never stops | no task as long as 50 ms |
| Processor at rest, with the folders watched | 1% | 0.0% |
| Memory at rest, 1366 x 768, with the folders watched | 300 MB | 293 MB. It was 322 MB before ADR 35 |
| Memory on larger screens | 500 MB | 423 MB and 472 MB |
| A new file is found | none | after 8 s |
| A start with 1,000 known files | 2 s | 0.5 s |
| The house | 60 frames a second | 59.9 |
| The scene costs converting a video | 1 s | 0.9 s |

## What the attacks found (step 18)

| Finding | What was done |
| --- | --- |
| One file with half a letter in its name stopped the whole index | It is named as left out, and the others are read |
| A long file full of the word hid every other file | The search goes in rounds, each without the files that it has |
| A "word" of thousands of letters was shown as "…" only | Its beginning is shown |

## Known differences from the preview

- The attic is dark, and says what it will do.
- The preview has no page for the folders and none for what is left out. Both are new.

## Checked at the very end

- The checks for administrators, a blocked network and a full drive: passed on 2 January 2027, with 0.5.
- Installing, updating and uninstalling with `npm run release:check`: passed on 2 January 2027, with 0.5.

## Not reviewed

- **With a real Teams transcript: not run.** The shape of these files is known from examples of other people. Only an export of your own proves it.
- By people who have never seen it: **not run**. Dropped by the owner on 30 December 2026.
- With a real screen reader: **not run**. Names, roles and what is announced are tested, but nobody has listened to it.
- On a PC with an NVIDIA or AMD graphics card: **not run**.
- Word writes wrong letters into some PDFs in Bangla, so their words cannot be found. This is not a fault of Quintray, and it cannot be mended here.
