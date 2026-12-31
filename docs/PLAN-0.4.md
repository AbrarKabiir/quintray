# Plan for release 0.4: Find

Written on 31 December 2026. Approved the same day, see section 10. Built after 0.3. The questions continue the numbers of `PLAN-0.3.md`.

## 1. What I found

One experiment on this PC with SQLite's own search (FTS5): 1,000 made-up files with 20 pages each, 250 words a page, and one page of Bangla. It ran in Node, not in Quintray.

| Way to cut the text into words | To index | Size | A search | Bangla |
| --- | --- | --- | --- | --- |
| SQLite's default | 2.0 s | 66 MB | 3 to 23 ms | **Cuts words apart at vowel signs** |
| **The same, with vowel signs counted as letters** | 2.0 s | 66 MB | 3 to 23 ms | Right |
| Every three letters | 10.2 s | 265 MB | 11 to 90 ms | Right, and finds the middle of words |

The second way is the one to build. The target of 100 ms is far away for searching. **Reading the files will take much longer than indexing them**, and this experiment did not measure that.

About chat exports and transcripts:

- WhatsApp writes dates the way the phone does, so 3/4 can be March or April. iPhone and Android write lines differently.
- Teams gives `.vtt` or `.docx`. People report that some `.vtt` files have no names of speakers. I found no official description of the format.
- I have no real export. The test files are made up from these descriptions.

## 2. The three riskiest assumptions

| Assumption | Cheapest experiment |
| --- | --- |
| Reading 1,000 mixed files is fast enough and does not disturb the PC | Step 3: 1,000 generated files, measured for each kind |
| The text of a real chat export is understood | Step 7 covers both phones and four ways to write a date. Only your own export at the end is real proof |
| Changes in a folder are noticed without costing anything at rest | Step 9: Windows reports changes. It measures the processor for one minute with 10,000 files watched |

## 3. Where the spec, the design and the facts disagree

| Point | What I suggest |
| --- | --- |
| "Index when a watched folder changes", but "nothing runs in the background" | Question 4 |
| Reading the words in photos takes much longer than reading a text file | Question 5 |
| The index holds the text of private files and chats | Question 6 |
| Results show "the page". A Word file does not always know its pages | The page if Word wrote it down, otherwise the heading or the paragraph |
| "Clicking opens the file". Windows opens a PDF at its first page, not at the page found | A click opens the file, as the spec says. A second button shows the page found inside Quintray, with the words marked |
| The best known library for watching folders, `notify`, is under CC0, which is not on the list of the Open Source Initiative | I use the function of Windows directly. Our rule about licences stays whole |

Small choices I made, so that you can object:

- The folders `node_modules`, `bin`, `obj`, `target`, `.git` and hidden folders are not searched.
- Files over 100 MB, files that exist only in the cloud, and files with a password are skipped and listed. Quintray never starts a download from OneDrive.
- PDFs, photos and Office files are opened by the helper programs that already have limits, never by the window.
- Several words must all be there. Quotation marks search for a phrase. The last word may be unfinished.
- When a date in a chat can be read in two ways, Quintray looks at all lines first. If that does not settle it, it asks.

## 4. What it is built with

| Thing | For what | Version and licence | Checked in |
| --- | --- | --- | --- |
| SQLite FTS5, through rusqlite | The index | 0.44.0, MIT, already here | sqlite.org, experiment above |
| PDFium, Tesseract, zip, quick-xml | Read PDF, photos, DOCX and PPTX | Already here | Used since 0.2 |
| encoding_rs, chardetng | Text files that are not UTF-8 | 0.8.44 and 1.0.0, MIT or Apache-2.0, one part BSD-3 | crates.io |

Whether the SQLite inside rusqlite has FTS5 switched on is the first test of step 1.

## 5. The design in short

- **One index file of its own**, apart from the history. If it is damaged it is built again, because it holds nothing that is not in the files.
- **A reader for each kind of file** gives pieces of text with a place: page 18, slide 9, line 42, 12 March.
- **Only what changed is read again**: first size and time, then the hash.
- **The index works in small portions**, at low priority, one lane, and stops when a job starts, on battery, or when the person says so. Where it stopped, it goes on.
- **It never writes into a searched folder.**

ADRs: how words are cut, watching with Windows, what the index stores, order of results.

## 6. Steps

As before, on the branch `release-0.4`.

### Part A: the index

- [ ] **1. An index that finds.** English, Bangla, code names such as `next_fit`, phrases, unfinished words, order of results. `cargo test -p quintray-core --test index`
- [ ] **2. Test files.** 1,000 generated files of all kinds, made at test time and not kept in git. `cargo test -p quintray-core --test fixtures`

### Part B: readers

- [ ] **3. Text, Markdown and code.** Line numbers, encodings, very long lines, files that are not text. Starts with the experiment on speed. `cargo test -p quintray-core --test read_text`
- [ ] **4. PDF.** Page numbers. A scan without text is noticed. `cargo test -p quintray-core --test read_pdf`
- [ ] **5. DOCX and PPTX.** Pages if known, headings, slides, notes of the speaker. `cargo test -p quintray-core --test read_office`
- [ ] **6. Photos and scans.** Only where switched on. `cargo test -p quintray-core --test read_photo`
- [ ] **7. WhatsApp and Teams.** `.txt`, `.zip`, `.vtt`, `.docx`. `cargo test -p quintray-core --test read_chat`

### Part C: keeping it true

- [ ] **8. Folders.** Add, remove, forget everything. New, changed, moved, deleted files, a USB stick that is gone. `cargo test -p quintray-core --test folders`
- [ ] **9. Watching, battery, pause.** Starts with the experiment. `cargo test -p quintray-core --test watch`
- [ ] **10. The command line learns it.** `find`, `index`, `folders`. `cargo test -p quintray-cli`

### Part D: every screen, with a stand-in for the core

- [ ] **11. Pick folders.** First time, add a chat, what is skipped and why, forget. `npm test -- folders`
- [ ] **12. Indexing with a count.** Pause, go on, on battery. `npm test -- indexing`
- [ ] **13. Results.** Words marked, more results, nothing found with a suggestion, the file is gone. Also from the Ctrl K box. `npm test -- find`
- [ ] **14. The page found**, with the words marked. `npm test -- found-page`
- [ ] **15. The library at work.** Word in the book, the glass moves, up to three books slide out. `npm test -- scene`

### Part E: join and check

- [ ] **16. Real folders through the real window.** `npm run test:app -- find`
- [ ] **17. Rest, speed, memory, offline.** 1,000 files indexed, every search under 100 ms, at rest with watched folders. `npm run measure`, `npm run test:offline`
- [ ] **18. Attack it.** Harmful files in a searched folder, folders that lead in a circle, odd names, crash in the middle of indexing, search text that looks like a command. `scripts/verify.ps1`, `npm run test:app -- attack`
- [ ] **19. Review and rehearsal.** As in 0.3. `docs/REVIEW-0.4.md`, version 0.4.0.

## 7. Where each check in the spec is covered

| Promise | Step |
| --- | --- |
| 1,000 mixed files are indexed | 2, 17 |
| A search returns in under 100 ms (target) | 1, 17 |
| An edited or deleted file is reflected on the next index | 8, 16 |
| Low priority, never on battery unless allowed | 9, 12 |
| File, page or line, snippet, a click opens the file | 3 to 7, 13, 16 |
| Originals are never changed | 3 to 8, every test hashes the folder before and after |
| It is offline, and everything in section 6 | 11 to 17, 19 |

## 8. Downloads

Only the crates `encoding_rs` and `chardetng` from crates.io, to `D:\dev\tools\cargo`.

## 9. Questions

4. **Watch folders only while Quintray is open?** I suggest yes. When it opens, it first looks at what changed meanwhile. Nothing runs when it is closed.
5. **Read words in photos and scans only for folders where you switch it on?** I suggest yes, and off at first. A folder with thousands of holiday photos would otherwise keep the PC busy for a long time.
6. **Is it all right that the index keeps the text of your files and chats, not encrypted, in Quintray's data folder on this PC?** I suggest yes, with a clear sentence on the first screen and a button "Forget everything". Somebody who can open your Windows account can read the files themselves too.

## 10. Your answers

Approved on 31 December 2026: the suggested answers to all 9 questions of the three plans, the downloads, and building 0.3, 0.4 and 0.5 without stopping, with a local commit after each step. Nothing is pushed or published without a new yes. Your own part comes once, at the end of 0.5.
