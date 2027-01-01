# Review of release 0.5

All five rooms are open now. Every picture of every screen since 0.1 was looked at once more on 1 January 2027, side by side, next to `docs/DESIGN.md` and `design/preview.html`. There are 195 of them.

## What is new

| Screen | States | Winter | Summer | Smallest window | Keyboard | Reduced motion |
| --- | --- | --- | --- | --- | --- | --- |
| Study: Today | No cards yet, question, answer with working, done for today, cards that cannot be read | yes | yes | yes | yes | yes |
| Study: Cards | All cards, one card on paper | yes | yes | yes | yes | yes |
| Study: Practise | Question, right, wrong with the steps | yes | yes | yes | yes | yes |
| Study: Deadlines | None yet, what is due | yes | yes | yes | yes | yes |
| The attic of the house | No cards, asked, answered, done | yes | yes | no | not needed | yes |

"Yes" means that somebody looked at a picture of it, or that a test walked through it. The pictures are in `apps/desktop/tests/screens/pictures`, and `npm test` compares each of them again.

## What the last look at all rooms found

| Finding | What was done |
| --- | --- |
| "FFmpeg is missing" and "May Quintray use Word?" had lost the lines between their points, because of a change for Study | Mended |
| In a long list, the ring around the chosen button was cut off at the lower edge | The list scrolls a little further |
| The first screen of all did not say that Quintray finds things and helps to study | It does now |
| "There are no cards in this file" stayed when somebody went on to another page of Study | It goes with the page |
| Enter in "New cards a day" opened a new card | It only takes the number |
| The key for an answer, 1 to 4, was also typed into the field of the next card | It is not |

## What the measurements say

On this PC, in the release build, with nothing else running:

| What | Limit | Measured |
| --- | --- | --- |
| Ten thousand cards from Anki | none | 3 to 7 s, and the window never stops |
| A search in them | 100 ms | 30 ms at most |
| From an answer to the next card | 100 ms | 21 ms. The slowest took 40 ms |
| Processor at rest | 1% | 0.0% |
| Memory at rest after all five rooms, 1366 x 768 | 300 MB | 283 to 294 MB. It was 306 MB before ADR 36, so there is little room left |
| Memory on larger screens | 500 MB | 403 MB and 445 MB |
| The house | 60 frames a second | 59.9 |
| The scene costs converting a video | 1 s | 0.9 s |

## What the attacks found (step 18)

| Finding | What was done |
| --- | --- |
| A card that was answered while the clock of the PC was wrong, for example in 2099, did not come back for many years | Answers from the future do not count for the next day. They stay written down |
| A short calendar file with a rule like "every second" kept Quintray busy for minutes | Each rule has 0.3 seconds, and all of them together have 3. What was left out is counted and said |
| A card file with very many tags took far too long | Even 19 MB of them are done in four seconds |
| When an engine crashed, Windows could send a report about it to Microsoft | No crash of Quintray or its engines is reported (ADR 37) |
| When the window and the command line both wrote to the list of words, one of them could stop with "database is locked" | They wait for each other, for up to ten seconds |

Nothing else broke: not by tests that press everything at random in every room, not by harmful files, and not by ending the program in the middle of an answer.

## Known differences from the preview

- The preview shows only a question in the attic. The four trays, the exercises and the deadlines are new.
- From some rooms the house is seen at an angle, and then the card in the attic covers a part of the blackboard. In Study itself it does not.

## Checked at the very end

- The checks for administrators, a blocked network and a full drive: passed on 2 January 2027. All 69 window tests ran with the network blocked. The test with a full drive had asked for a smaller copy of a PDF that cannot get smaller, so it uses another one now. It also allows a file below 1 KB, which Windows keeps in its list of files.
- Installing, updating from 0.1 and 0.2 and uninstalling with `npm run release:check`: passed on 2 January 2027.

## Not reviewed

- **With the calendar of a real course page: not run.** The tests imitate the calendar of Moodle and follow the standard. Only your own file proves it.
- By people who have never seen it: **not run**. Dropped by the owner on 30 December 2026.
- With a real screen reader: **not run**. Names, roles and what is announced are tested, but nobody has listened to it.
- On a PC with an NVIDIA or AMD graphics card: **not run**.
- With a real Teams transcript: **not run**.
