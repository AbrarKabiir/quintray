# Plan for release 0.2: Documents

Written on 30 December 2026. Approved the same day, see section 10. Steps are ticked when their command passes. The checks named here come from sections 5 and 6 of `SPEC.md`.

## 1. What I found on this PC

| Thing | Result |
| --- | --- |
| Microsoft Office | Word, PowerPoint and Excel 2024 are installed and can be controlled by another program |
| LibreOffice, Tesseract, qpdf | Not installed |
| Windows' own text recognition | Only English. No Bangla, so it cannot replace Tesseract |
| Free space | 96 GB on D:, 28 GB on C: |

One experiment, with a test page of my own (a heading, text, a line of Bangla, a table without lines, two pages). Word made a PDF of it and turned that PDF back into a Word file:

| Question | Answer |
| --- | --- |
| Can Word do it without showing a window or a question? | Yes, in 4.6 s with starting and closing |
| Was everything kept? | **No.** The table became plain words, two pages became one, and Bangla letters were damaged |
| Does Word stay offline? | **No.** It opened connections to 5 addresses outside by itself. I did not look at what it sends |
| Does it close when told to? | **Not at once.** One Word process was still there 40 s later, and I ended it |

## 2. The three riskiest assumptions

| Assumption | Cheapest experiment |
| --- | --- |
| Word turns PDFs into useful Word files, and can be controlled safely | Half done above. Step 13 repeats it with a real table, pictures, a password, a file with macros, and Word already open with other work. If it is not safe, PDF to Word leaves this release |
| Tesseract reads photos of printed notes well enough, in English and Bangla | Step 9 starts with it: ten generated pages, straight and crooked, sharp and blurred. It counts wrong letters before any screen is built |
| A PDF can be checked by a different program from the one that wrote it | Step 4: qpdf writes, PDFium draws every page, and damaged files must be caught |

## 3. Where the spec, the design and the facts disagree

| Point | What I suggest |
| --- | --- |
| "Never make a network call at runtime", but Word, PowerPoint and Excel connect by themselves | Question 1 |
| The spec makes PDFs from Office files with LibreOffice. This PC has Office, not LibreOffice | Question 2 |
| pdf2docx, the way without Word, is no longer maintained. It also needs Python and PyMuPDF inside the installer | Question 3 |
| "Language packs are chosen by the user", but Quintray may not download anything | Question 4 |
| The preview says "Handwriting works best in good light". Tesseract is made for printed text | Question 5 |
| The spec has nine document jobs. The design has screens for three | Question 6 |
| qpdf can shrink a PDF only by packing it better and saving its pictures again. It does not make pictures smaller in width and height | Question 7 |
| The two checks with five people are still in the spec | You dropped them for 0.1. I list them as "not run" again and they do not hold 0.2 back, unless you object |

Small choices I made, so that you can object:

- A PDF with a password gets a clear message. Quintray does not ask for the password and never removes one.
- A job with several results, such as split, makes one new folder beside the original. The folder appears only when every file in it has passed its check.
- A signed PDF loses its signature when its pages change. Quintray says so before it starts.
- Office files are opened from a copy, because Word leaves small files beside the one it opens. Macros are switched off.
- Quintray never closes a Word, PowerPoint or Excel window that is yours. Older Microsoft pages say that PowerPoint always shares one window, so if it is open, Quintray may have to ask you to close it first. Step 13 tests this.

## 4. Engines, and what I checked

| Engine | For what | Version | Checked in |
| --- | --- | --- | --- |
| qpdf | Join, split, order, turn, shrink | 12.4.4, Apache-2.0 | qpdf manual |
| PDFium | Draw and read pages, make a PDF from pictures, check every PDF | chromium/8244, a build by bblanchon on GitHub | pdfium-render docs, release page |
| Tesseract | Read a scan, with a score for each word | 5.5.6, Apache-2.0 | Tesseract docs |
| Language data, "best" | English and Bangla | Apache-2.0 | tessdata_best |
| Word, PowerPoint, Excel | PDF to Word, Office to PDF | Whatever is installed | Microsoft Learn |
| Rust crates pdfium-render, zip, quick-xml | PDFium from Rust, reading what is inside a Word file | 0.9.8, 9.10.1, 0.43.0 | crates.io |

Not confirmed yet:

- ~~Whether pdfium-render 0.9.8 works with this PDFium build.~~ Step 2: it does. Without its feature `thread_safe` it crashes with every build, so that one stays on.
- How well shrinking works on real lecture PDFs. Step 6 measures it.
- Whether other versions of Office behave like the one here. I can only test this one.

## 5. The design in short

- **A job may now have many files in and many files out.** Until now it was one of each. The queue, the history, the safe saving and the messages to the window all have to learn this. It is the biggest change to the code, so it comes before any new feature.
- **PDFium runs in a small program of its own**, `quintray-pages.exe`. A damaged PDF can then crash only that program.
- **Office runs through another small program**, `quintray-office.exe`. Windows does not end Word when Quintray dies, so this program finds the Word it has started and ties it to Quintray. My experiment showed that this is needed.
- **The writer never checks itself.** What qpdf writes, PDFium draws. What Word writes, Quintray opens and compares with the PDF.
- **The report for PDF to Word** counts pages, words, pictures and tables on both sides, and names the pages to look at. It never says "perfect".
- **A scan is noticed first.** A PDF with pictures but almost no text is offered "Read a scan" before "To Word".

Each of these gets a short ADR: jobs with many files, PDFium in its own program, how Office is controlled, what Office may do on the network, qpdf instead of Ghostscript.

## 6. Steps

As in 0.1: every step starts with a failing test, ends with the five commands under "Verify your work", and is one commit, on the branch `release-0.2`. `npm` commands run in `apps/desktop`.

### Part A: the ground

- [x] **1. The greeting stands on one line with the name.** Your note from 0.1. `npm test -- shell`
- [x] **2. Engines and test files.** Fetch and check qpdf, PDFium, Tesseract and the languages. Generate the fixtures: PDFs with text, pictures, a table, turned pages, a password, a signature, a scan, a damaged one, and Word, PowerPoint and Excel files. `cargo test -p quintray-core --test fixtures`
- [x] **3. Jobs with many files.** Many in, many out, one folder that appears at once. A history written by 0.1 still opens. `cargo test -p quintray-core --test queue`
- [x] **4. Look at a PDF and check it.** Page count, every page draws, text or scan, password. Empty, cut and wrongly named files. `cargo test -p quintray-core --test pdf_check`

### Part B: pages

- [x] **5. Join, split, order and turn.** Every page is compared with the page it came from. `cargo test -p quintray-core --test pages`
- [x] **6. Shrink.** A result that is not smaller is not kept, and says so. `cargo test -p quintray-core --test shrink`
- [x] **7. Pictures to PDF.** HEIC too. Colours, turn and order survive. `cargo test -p quintray-core --test picture_pdf`
- [x] **8. PDF to pictures.** PNG or JPG. `cargo test -p quintray-core --test pdf_pictures`

### Part C: scans

- [x] **9. Read a scan.** Starts with the experiment. Three pages at a time, unclear words marked, cancel. `cargo test -p quintray-core --test scan`
  The experiment, 10 pages with 42 to 102 words each: straight pages were read without a mistake, even at 100 dots for each inch or blurred, in English and in Bangla. A page turned by 3 degrees and one in a shadow could not be read at all. With the light evened out and the lines set level first, all ten had at most 2.4 % wrong letters. Marking every word below 80 of 100 caught 7 of 10 wrong words on 21 bad pages, and marked 1 of 8 correct ones.
- [x] **10. A PDF you can search.** The scan looks the same, with the text behind it. `cargo test -p quintray-core --test scan_pdf`

### Part D: Office

- [x] **11. Which Office is here?** Found without starting it. The missing-engine message when there is none. `cargo test -p quintray-core --test office_found`
- [x] **12. Office to PDF.** One at a time. The number of pages and the words are compared. `cargo test -p quintray-core --test office_pdf`
- [x] **13. Controlling Office safely.** Starts with the experiment. Quintray killed in the middle, a question nobody answers, macros, your own Word open. `cargo test -p quintray-core --test office_safe`
  The experiment: Word, Excel and PowerPoint can be tied to Quintray and ended without a question at their next start (ADR 16). A PDF with a table and a picture became a good Word document. Bangla did not: Word mixes up its letters, so Quintray says so and offers to read the PDF like a scan.
- [x] **14. PDF to Word, with the report.** A scan is stopped and sent to "Read a scan". `cargo test -p quintray-core --test to_word`
- [x] **15. The command line learns all of it.** `cargo test -p quintray-cli`

### Part E: every screen, with a stand-in for the core

Same four sizes as before, both seasons, by keyboard, without motion. I look at every picture.

- [x] **16. The office opens its door.** Bring something in, and choose what it becomes. `npm test -- documents`
- [x] **17. Pages.** Join, order, turn, leave out, split, shrink. Order by keyboard too. `npm test -- pages`
- [x] **18. To Word.** Pick, working, report, pages to check. `npm test -- to-word`
- [ ] **19. Read a scan.** Pick, working, text with unclear words, copied, languages. `npm test -- scan`
- [ ] **20. The room shows the real work.** Papers with real names, the clip after a join, the light of the scanner. At most 100 draw calls and 100,000 triangles. `npm test -- scene`

### Part F: join and check

- [ ] **21. Real documents through the real window.** `npm run test:app -- documents`
- [ ] **22. Rest, speed, memory, offline.** Every number of section 6 again. Quintray and its own engines still open no connection. Office is watched apart, and only as question 1 allows. `npm run measure`, `npm run test:offline`
- [ ] **23. Attack it.** PDFs made to do harm, odd names, cancel at every stage, a lying engine, a full drive. `scripts/verify.ps1` and `npm run test:app -- attack`
- [ ] **24. Review every screen.** Findings go in `docs/REVIEW-0.2.md`. `npm test`
- [ ] **25. README, sources, licences and installers.** From 0.1 to 0.2 with history and settings kept. For this test Quintray has to be uninstalled on this PC for a few minutes, and I ask you before. `npm run release:check`

The admin script gets the new engines too. You run it once at the end, as before.

## 7. Where each check in the spec is covered

| Promise | Step |
| --- | --- |
| Originals are never changed | 5 to 14, every test hashes its input before and after |
| A bad output is never called done | 4 to 14, 23 |
| PDFs match | 4 to 8, 10, 12 |
| Images match | 8 |
| Media matches | Unchanged since 0.1, its tests run on every commit |
| Bad input is handled | 4, 13, 23 |
| Windows paths work | 3, 21, and the admin script for a full drive |
| Cancel and crash are clean | 3, 9, 13, 23 |
| It is offline | 22, and the admin script |
| The report is shown for every PDF to Word job | 14, 18 |
| A scan is noticed and offered reading first | 4, 14, 18 |
| Everything in section 6 | 16 to 20, 22, 24 |
| Work limits: 3 pages of a scan, 1 Office program | 9, 12 |
| The two checks with five people | **Not run**, see section 3 |

## 8. Downloads

About 80 MB and a few more for the Rust crates, all to D:. Approved on 30 December 2026, with LibreOffice and 7-Zip (2 MB, unpacked and not installed). Step 2 added one more for the test files: the font Noto Sans Bengali from npm, 0.6 MB, SIL Open Font License.

| What | Official source | Size | Folder | Check |
| --- | --- | --- | --- | --- |
| qpdf 12.4.4, msvc64 zip | qpdf's releases on GitHub | 18.5 MB | `D:\dev\tools\engines\qpdf` | SHA-256 |
| PDFium for Windows x64 | bblanchon/pdfium-binaries on GitHub | 4.2 MB | `D:\dev\tools\engines\pdfium` | SHA-256 |
| Tesseract 5.5.6 | tesseract-ocr's releases on GitHub | 20.5 MB | `D:\dev\tools\engines\tesseract` | SHA-256 |
| English, Bangla and page direction | tessdata_best on GitHub | 37 MB | `D:\dev\tools\engines\tesseract\tessdata` | SHA-256, written down at the first download |
| Rust crates | crates.io | a few MB | `D:\dev\tools\cargo` | `Cargo.lock` |

Tesseract comes only as an installer. I want to unpack it, not install it, so that nothing in Windows changes. That may need the free program 7-Zip, a small extra download. I ask you first.

Only if you want LibreOffice tested (question 2): LibreOffice 26.8.4 from documentfoundation.org, 376 MB, unpacked into `D:\dev\tools\libreoffice`.

## 9. Questions

1. **May Quintray use Word, PowerPoint and Excel, although they connect to Microsoft by themselves?** I suggest yes, as a second written exception to the offline rule. Before the first time, Quintray says it in one sentence and asks the person. Everything else stays offline. Without this there is no PDF to Word.
2. **Office files to PDF: installed Microsoft Office first, and an installed LibreOffice second?** I suggest yes, and to test LibreOffice too (376 MB). If neither is there, Quintray says what is missing.
3. **Leave out pdf2docx?** I suggest yes. PDF to Word then needs Word, and the screen says so.
4. **Languages: English and Bangla inside the installer?** I suggest yes, about 27 MB more. Other languages work when the person puts the file into a folder, and Quintray says where to get it.
5. **Say plainly that scans are for printed text, not handwriting?** I suggest yes.
6. **One start screen: bring files in, then Quintray shows only what fits them?** For three PDFs: join, order, shrink. For a scan: read it. I suggest yes, because nine tabs do not fit the panel.
7. **Shrinking: only what qpdf can do now, and "make it fit 10 MB" in 0.3 as the spec says?** I suggest yes.
8. **All of it in one release?** It is a lot. I suggest yes, with Office late, so that the rest can go out alone if Word is not safe enough.

## 10. Your answers

Approved on 30 December 2026: the suggested answer to all 8 questions, the downloads of section 8 including LibreOffice, and building step by step with a commit after each step. Nothing is pushed or published without a new yes. As in 0.1, there are no system changes during the build, and the admin script runs once at the end.
