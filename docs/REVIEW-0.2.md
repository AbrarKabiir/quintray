# Review of release 0.2

Every screen and state that is new in 0.2 was looked at on 30 and 31 December 2026, next to `docs/DESIGN.md` and `design/preview.html`. The screens of 0.1 are in `REVIEW-0.1.md`. Their pictures were compared again.

## What was looked at

| Screen | States | Winter | Summer | Smallest window | Keyboard | Reduced motion |
| --- | --- | --- | --- | --- | --- | --- |
| Documents | Nothing yet, papers ready, one screen for each thing that can be made, working, checking, failed, ready | yes | yes | yes | yes | yes |
| Pages | Choose, turn, leave out, put in order | yes | yes | yes | yes | yes |
| Before the first use of Office | The question, yes and no | yes | yes | yes | yes | yes |
| To Word | At work, the report, one page side by side | yes | yes | yes | yes | yes |
| Read a scan | At work, the text, unclear words, copied, clipboard in use | yes | yes | yes | yes | yes |
| The office of the house | Empty desk, papers, joined with a clip, scanner open, new papers | yes | yes | no | not needed | yes |
| Text at 200% | Every screen above | yes | one | yes | yes | yes |

"Yes" means that somebody looked at a picture of it, or that a test walked through it. The pictures are in `apps/desktop/tests/screens/pictures`, and `npm test` compares each of them again.

## What was found

| Finding | What was done |
| --- | --- |
| The greeting stood 5 pixels higher than the name Quintray beside it | Both stand on one line |
| A warning of a finished job was as green as "done" | It has the colour of normal text |
| The question about Office could be read as if Quintray itself went online | It says that Quintray itself never does |
| The small pictures of the last pages stayed blank in nearly every PDF | They end where the PDF ends |
| "Copy the text" waited for ever when another program held the clipboard | It gives up after three seconds and says so |
| Without 3D the office was darker than the other rooms | The still pictures were drawn again |
| On screens larger than full HD the window took more memory than it may | The house is drawn with a fifth fewer points there (ADR 10) |

## What the attacks found (step 23)

| Finding | What was done |
| --- | --- |
| A PDF of 2 KB let PDFium take all the memory of the PC | Windows keeps a limit (ADR 18) |
| A turn of 45 degrees was ignored and reported as done. The window never asks for it | Refused |
| When the writer made nothing, the message blamed the person's file | It says that the new file did not pass the check |
| A page as thin as a ribbon was called damaged | It is a page |
| Word was ended in the middle and left an empty note about recovery | Such a note is removed too |

## Known differences from the preview

- The rooms Share, Find and Study are dark, and say what they will do.
- PDF to Word needs Microsoft Word. Without it, Quintray says so and offers what still works.
- Words in a scan that are not certain carry a mark. The preview has no such mark.

## Checked at the very end

- The checks for administrators, a blocked network and a full drive: passed on 2 January 2027, with 0.5.

## Not reviewed

- By five people who have never seen it: **not run**. Dropped by the owner on 30 December 2026.
- With a real screen reader: **not run**. Names, roles and what is announced are tested, but nobody has listened to it.
- On a PC with an NVIDIA or AMD graphics card: **not run**.
