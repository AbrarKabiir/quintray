# Plan for release 0.5: Study

Written on 31 December 2026. Approved the same day, see section 11. Built after 0.4. The questions continue the numbers of `PLAN-0.4.md`.

## 1. What I found

| Thing | Result |
| --- | --- |
| FSRS in Rust | The crate `fsrs` 7.0.0 comes from the group that makes FSRS. It gives the next date for all four answers |
| Anki's text format | Lines at the top say how the file is built, such as `#separator:tab` and `#html:false`. Decks and tags can have columns |
| Proof that Anki accepts a file | Anki's own library is on PyPI, 9.7 MB for Windows. It can import our file in a test, without a window |
| Calendar files | The crate `icalendar` 0.17.23 reads them, `rrule` 0.14.0 works out dates that repeat |
| What the calendar of your portal looks like | Not known. I could not confirm how Moodle writes its times |

No experiment yet. The risky parts are small enough to start their own steps.

## 2. The three riskiest assumptions

| Assumption | Cheapest experiment |
| --- | --- |
| Generated answers are always right | Steps 5 to 8: a second method that shares no code with the first, on thousands of random questions |
| The next date of a card is right across midnight, summer time and a changed clock | Step 2 starts with these cases and a clock that the test controls |
| Deadlines show the right hour | Step 9: UTC, a named time zone, the names Windows uses, no zone at all, whole days |

## 3. Where the spec, the design and the facts disagree

| Point | What I suggest |
| --- | --- |
| Deadlines are useful as reminders, but nothing runs when Quintray is closed | Question 7 |
| "Later, only if the PC can run it": lectures to text, and questions answered by a small AI model | Question 8 |
| DESIGN has states for studying, but none for making a card, practising or importing deadlines | I design these screens by the same rules and add them to the table in DESIGN |
| "Anki accepts" can only be proven with Anki | Question 9 |

Small choices I made, so that you can object:

- Aim: you still know 90% of the cards when they come back. At most 20 new cards a day. Both can be changed.
- The day starts at 4 in the morning, so a late evening still counts as the same day.
- Cards are plain text, with a link back to the page they came from. No pictures on cards in 0.5.
- Going to and from Anki takes the questions, answers and tags along, but not the dates.
- FSRS uses its normal numbers. It does not learn yours, because that needs hundreds of answers first.
- Your cards are your work, unlike the index. A copy of the card file is kept before each update of Quintray.

## 4. What it is built with

| Thing | For what | Version and licence | Checked in |
| --- | --- | --- | --- |
| fsrs | When a card comes back | 7.0.0, BSD-3-Clause | Its docs, crates.io |
| icalendar, with rrule | Read `.ics` files | 0.17.23 and 0.14.0, MIT or Apache-2.0 | crates.io. Their limits are tested in step 9 |
| proptest | Random questions in tests | 1.12, already here | Used since 0.1 |
| anki, only for one test, never shipped | Proof that Anki accepts our file | 26.11, AGPL-3.0-or-later | PyPI |

## 5. The design in short

- **Every practice question has two solvers.** One writes the steps a person would write. The other gets the answer in a different way and lives only in the tests.
- **A wrong answer becomes a card**, with its steps. The same mistake twice makes one card, not two.
- **The answer is written, not only turned over**, when it can be checked: an address, a number, a row of a table. Spaces and capital letters do not matter.
- **The clock is a parameter.** No code asks Windows for the time in the middle of a calculation.
- **Cards and deadlines share one database** with its own version number, so later releases can change it safely.

ADRs: FSRS and its numbers, when a day starts, two solvers, time zones in calendars.

## 6. Steps

As before, on the branch `release-0.5`.

### Part A: cards

- [x] **1. Cards that are kept.** Make, change, delete, undo, a link to a page. A crash loses nothing. `cargo test -p quintray-core --test cards`
- [x] **2. When a card comes back.** FSRS with a clock that the test controls. `cargo test -p quintray-core --test schedule`
- [x] **3. To and from Anki.** Tabs, quotation marks, several lines, Bangla. Out and in again gives the same cards. Anki's own library reads them. `cargo test -p quintray-core --test anki_text`
- [x] **4. A card from a Find result.** The link still works after the file has moved inside a searched folder. `cargo test -p quintray-core --test card_source`

### Part B: practice, each with a second method

- [x] **5. Number bases and two's complement.** `cargo test -p quintray-core --test practice_numbers`
- [x] **6. IEEE 754.** 32 bits, with zero, very small numbers and rounding. Compared with the processor's own numbers. `cargo test -p quintray-core --test practice_float`
- [x] **7. Subnets.** Which subnet, how many hosts, cut a network into parts. Compared with counting every address. `cargo test -p quintray-core --test practice_subnet`
- [x] **8. Truth tables.** Compared with a second evaluator. `cargo test -p quintray-core --test practice_truth`

### Part C: deadlines

- [x] **9. Read an `.ics` file.** Time zones, whole days, repeats, the same file twice, a cancelled date, a damaged file. `cargo test -p quintray-core --test deadlines`
- [x] **10. The command line learns it.** `cards`, `practise`, `deadlines`. `cargo test -p quintray-cli`

### Part D: every screen, with a stand-in for the core

- [x] **11. Today's cards.** None yet, question, answer with working, done for today. `npm test -- study`
- [x] **12. Make and look after cards.** By hand, from Find, import, export. `npm test -- cards`
- [x] **13. Practise.** Choose a topic, answer, right, wrong with the steps. `npm test -- practise`
- [x] **14. Deadlines.** Import, list, over, and the line in the greeting: "3 cards and 1 deadline today." `npm test -- deadlines`
- [x] **15. The attic at work.** Blackboard, cards, the finished pile, the cap once. Now all five rooms are open. `npm test -- scene`

### Part E: join and check

- [x] **16. A whole study day through the real window.** `npm run test:app -- study`
- [x] **17. Rest, speed, memory, offline**, for all five rooms, with 10,000 cards. `npm run measure`, `npm run test:offline`
- [x] **18. Attack it.** Harmful `.ics` and card files, a clock set back, a crash during an answer. `scripts/verify.ps1`, `npm run test:app -- attack`
- [x] **19. Review all five rooms together.** Every screen since 0.1 once more. `docs/REVIEW-0.5.md`
- [ ] **20. README, sources, licences and installers for 0.5.0.** Both installers are built. The update from 0.1 with history and settings kept is part of your list below. `npm run release:check` **Not run yet:** Quintray 0.1 is installed on this PC. Both installers are built, and `npm run release:try` passed.

## 7. Where each check in the spec is covered

| Promise | Step |
| --- | --- |
| Generated answers are checked by property tests against an independent method | 5 to 8 |
| Cards with a link back to the source page | 4, 12, 16 |
| Text that Anki accepts | 3 |
| Missed questions become cards | 5 to 8, 13 |
| Deadlines from an `.ics` file | 9, 14 |
| It is offline, and everything in section 6 | 11 to 17, 19 |

## 8. Downloads

- The crates `fsrs`, `icalendar`, `rrule` and what they need, from crates.io, to `D:\dev\tools\cargo`.
- Only if question 9 is a yes: `anki` 26.11 from PyPI, 9.7 MB, and the few libraries it needs, into `D:\dev\tools\anki-check`. PyPI's SHA-256 is compared.

## 9. Questions

7. **Show deadlines only inside Quintray, with no message from Windows?** I suggest yes. A reminder while Quintray is closed would need a program that runs all the time.
8. **Leave lectures to text and the small AI model out of these three releases?** I suggest yes. The spec puts them under "Later". Step 17 of 0.4 gives the numbers to decide with, and the models are large downloads.
9. **May I download Anki's library for one test?** I suggest yes. It is never part of Quintray. Without it I can only say that the file follows Anki's manual.

## 10. Your part, once, at the end

1. Uninstall Quintray 0.1 and keep its data. Then I run the installer test, with the update from 0.1 to 0.5.
2. Run `scripts/admin-checks.ps1` once. It covers the blocked network and the full drive for all rooms.
3. Try it with things I cannot have: your own WhatsApp export, a Teams transcript, the calendar of your portal, a real assignment. Do not send me the files, only what looked wrong.
4. Confirm the licences, then say yes or no to publishing.

Until then these are marked "not run" in every review.

## 11. Your answers

Approved on 31 December 2026: the suggested answers to all 9 questions of the three plans, the downloads, and building 0.3, 0.4 and 0.5 without stopping, with a local commit after each step. Nothing is pushed or published without a new yes. Your own part comes once, at the end of 0.5.
