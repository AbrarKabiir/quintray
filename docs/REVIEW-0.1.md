# Review of release 0.1

Every screen and state of 0.1 was looked at on 30 December 2026, next to `docs/DESIGN.md` and `design/preview.html`.

## What was looked at

| Screen | States | Winter | Summer | Smallest window | Keyboard | Reduced motion |
| --- | --- | --- | --- | --- | --- | --- |
| Convert | Nothing yet, dragging, files ready, converting, checking, more files during work, some failed, all ready, after a crash | yes | yes | yes | yes | yes |
| The four rooms that are still dark | One each | yes | yes | no | yes | yes |
| Do something | Suggestions, filtered, nothing matches | yes | yes | yes | yes | yes |
| First run | Engines found | yes | yes | yes | yes | yes |
| Missing engine | From the first run and from a file | yes | yes | no | yes | yes |
| Settings | Upper and lower end, with a folder | yes | yes | yes | yes | yes |
| History | Past jobs, empty | yes | yes | yes | yes | yes |
| Closing | "Stop them?" | yes | yes | no | yes | yes |
| Without 3D | A picture in place of the house | yes | yes | no | no | yes |
| Windows contrast theme | Converting, Settings | yes | no | no | no | yes |
| Text at 200% | Files, Do something | yes | one | yes | yes | yes |

"Yes" means that somebody looked at a picture of it, or that a test walked through it. The pictures are in `apps/desktop/tests/screens/pictures`, and `npm test` compares each of them again.

"Keyboard" is `tests/app/keyboard.spec.ts`: from the first page to the end in the real window without a mouse, once in each season with and without reduced motion. It chooses files, changes a type, converts, looks into History, changes room and season, starts a video, closes the window and answers the question. `tests/screens/access.spec.ts` tabs through every control of eight screens and measures its name, ring and size.

## What was found

| Finding | What was done |
| --- | --- |
| The first page said "nothing ever leaves this PC". WebView2's own call (ADR 11) makes that too large a promise | It now says "Your files never leave this PC" |
| No picture showed the lower end of the settings, with the licences | Two pictures added |
| With reduced motion, the house changes its season two frames before the sky | Left. It was measured at 31 to 39 ms the first time and 6 to 13 ms after that. The sky is decoded first, as the design asks |
| Enter works before anything has the focus, and then nothing gets the focus | Left on purpose. If the main button took the focus, a second Enter could stop the work |

## What the attacks found (step 25)

| Finding | What was done |
| --- | --- |
| A folder that vanished during a job gave "os error -2147024893" | Windows errors are translated, and shown without their number |
| After a crash of the page the window stayed white | The page is loaded again and says what happened |
| When the whole browser engine was gone, or WebView2 was missing, nothing was said | A message from Windows says what to do, and the program ends |
| A double click on "Choose files" opened two dialogs | One dialog at a time |

## What the last run of every check found

| Finding | What was done |
| --- | --- |
| While a file was converted, each movement of the mouse drew the resting snow once more | It stays at rest until the work is over |
| The watcher for the offline check remembered whose number a process had. Windows gives numbers out again, so it could have missed a connection. Its own control noticed | Each new connection is looked up again |
| On a PC without the tools of a programmer, ImageMagick and the command line program would not have started | See ADR 12. The release check now looks for missing files |

## Known differences from the preview

- The four rooms of later releases are dark, and say what they will do.
- A soft shade lies behind the tool name, and the frame of fields is darker, so both can be read (ADR 8).

## Not reviewed

- By five people who have never seen it: **not run**. Dropped for 0.1 on 30 December 2026.
- With a real screen reader: **not run**. Names, roles and what is announced are tested, but nobody has listened to it.
- On a PC with an NVIDIA or AMD graphics card: **not run**.

## To mend in 0.2

- The greeting stands a little higher than the name Quintray beside it. Both are centred in the header, but their letters should stand on one line (`.header` in `apps/desktop/src/styles.css`).
