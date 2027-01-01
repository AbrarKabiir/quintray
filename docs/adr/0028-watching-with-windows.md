# 28. Watching folders with Windows itself

The index follows the folders while Quintray is open. At rest that must cost nothing (SPEC, "nothing runs in the background").

| Way | For | Against |
| --- | --- | --- |
| The library `notify` | Well known | CC0, which is not on the list of the Open Source Initiative |
| Look every few minutes | Simple | Wakes the PC for nothing, and is late |
| `ReadDirectoryChangesW` | Windows wakes one sleeping thread, and says which file it was | `unsafe`, about 300 lines |

**Quintray uses `ReadDirectoryChangesW`, with one thread for all folders.**

Measured on this PC in the release build with 10,000 files watched: 16 ms of processor time in a minute of rest, which is the smallest step that Windows counts. A new look at all 10,000 files takes 50 ms.

- **It waits two seconds after a change.** Programs save a file in several steps.
- **After its work it rests twenty times as long as the work took.** A log file that is written all day never keeps the PC busy.
- **Changes in `node_modules`, `target`, hidden folders and half-made files wake nobody.** Building a program changes thousands of them.
- **Too many changes at once** make Windows forget the names. Then Quintray looks at the whole folder.
- **Only drives inside the PC are watched.** An open folder keeps Windows from letting go of a USB stick, and a folder on another PC may not tell of its changes. These are read when Quintray starts and when somebody presses "Look again".
- **A job comes first.** The work on the index stops at once, and goes on from the same file when the job is over. The same on battery, unless the person allows it. While it waits for the plug, it looks every 20 seconds.
