# Review of release 0.3

Every screen and state that is new in 0.3 was looked at on 31 December 2026 and 1 January 2027, next to `docs/DESIGN.md` and `design/preview.html`. The older screens are in `REVIEW-0.1.md` and `REVIEW-0.2.md`. Their pictures were compared again.

## What was looked at

| Screen | States | Winter | Summer | Smallest window | Keyboard | Reduced motion |
| --- | --- | --- | --- | --- | --- | --- |
| Share | Nothing yet, choose a limit, shrinking, ready to send, cannot get that small, many files, mixed files | yes | yes | yes | yes | yes |
| Pack an assignment | First time, the list, a name that is not complete, working, ready, too large | yes | yes | yes | yes | yes |
| Limits and names | The list, a wrong limit, the pattern of names | yes | yes | yes | yes | yes |
| The post room of the house | Empty scale, a parcel, too heavy, it fits | yes | yes | no | not needed | yes |

"Yes" means that somebody looked at a picture of it, or that a test walked through it. The pictures are in `apps/desktop/tests/screens/pictures`, and `npm test` compares each of them again.

## What the measurements say

On this PC, in the release build, with nothing else running:

| What | Limit | Measured |
| --- | --- | --- |
| A photo with 12 megapixels under 1 MB | none | 3.4 s |
| A video of one minute in 720p under 10 MB | none | 9.7 s |
| The scene costs sending | 1 s at most | 0.2 s |
| The scene costs converting a video | 1 s at most | 1.0 s. It was 0.9 s before, so there is no room left |
| A project with 5,000 files | the window never stops | longest pause 0 ms |
| Memory on a screen of 2560 x 1440 | 500 MB | 434 MB |

## What the attacks found (step 17)

| Finding | What was done |
| --- | --- |
| A JPG that was cut off passed the check, because it only looked less sharp | Quintray writes the plain kind of JPG. A cut shows in it |
| Names from Linux that Windows cannot open, such as `notes.` or `NUL`, could pack another file or none | They stay at home, with the reason |
| A file that vanished or was locked while packing had no name in the message | Every message names its file |
| `aux.c`, a name that Windows allows today, was refused after packing | Quintray has its own check for paths in a ZIP |
| `/`, `\` and `:` in the name of an assignment could have led into another folder | They become `-` |

## What the rehearsal found (step 18)

The small installer was unpacked into a folder with a Bangla name and tried from there, as on a PC without the tools of a programmer (`npm run release:try`). Both faults were in the installers of 0.2 too, which were never published.

| Finding | What was done |
| --- | --- |
| `quintray-pages.exe` and `quintray-office.exe` needed a file of Visual C++ that a new PC does not have, so PDFs and Office files would have failed there | It is linked into the programs (ADR 12) |
| Reading a scan failed when the Windows user name has letters beyond English | A small file beside Tesseract switches it to UTF-8 (ADR 12). A test runs every engine from such a folder |

## Known differences from the preview

- The rooms Find and Study are dark, and say what they will do.
- The preview gives WhatsApp 16 MB. That was out of date (ADR 19).
- The preview has no screen for the list of what stays at home. It is new.

## Not reviewed

- By people who have never seen it: **not run**. Dropped by the owner on 30 December 2026.
- With a real screen reader: **not run**. Names, roles and what is announced are tested, but nobody has listened to it.
- On a PC with an NVIDIA or AMD graphics card: **not run**.
- Uploading to WhatsApp, Teams or a real portal: **not run**. Only the size of the file is checked.
- The checks for administrators, a blocked network and a full drive: **not run** yet for 0.3.
- Installing, updating and uninstalling with `npm run release:check`: **not run** yet, because Quintray 0.1 is installed on this PC. The unpacked installer was tried instead.
