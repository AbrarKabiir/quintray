# Plan for release 0.3: Share

Written on 31 December 2026, together with `PLAN-0.4.md` and `PLAN-0.5.md`. Approved the same day, see section 10. The three are built in this order, one at a time. The questions are numbered through all three plans, so one answer can cover them.

## 1. What I found

One experiment on this PC, with a generated PDF of 5 pages: text, a small picture, and one large photo used on two pages.

| Way to make the photos in a PDF smaller | 5.9 MB became | What happened |
| --- | --- | --- |
| qpdf saves them again with less quality, as "Shrink" does now | 0.86 MB | Works, but a photo keeps all its pixels |
| PDFium puts a smaller photo in its place | 1.08 MB | **Missed a photo that is used on two pages, and photos inside grouped content** |
| **qpdf replaces the stored photo itself** | **0.33 MB** | Found all of them. The text pages stayed the same, dot for dot |

So 0.3 needs no new program. The third way is the one to build.

What the apps say today:

| App | Limit | Source |
| --- | --- | --- |
| WhatsApp, as a document | 2 GB | WhatsApp help |
| WhatsApp, as a video | 100 MB, or 64 MB on a slow connection | WhatsApp help |
| Teams chat | 100 MB | Microsoft Learn |
| Facebook video, on a Page | 10 GB | Meta help |
| Instagram photo | 1080 pixels wide. I found no size in MB | Instagram help |
| University portal | Not known to me. 10 MB is the example in the spec | |
| Email | 25 MB is the example in the preview, not checked | |

## 2. The three riskiest assumptions

| Assumption | Cheapest experiment |
| --- | --- |
| Every kind of picture in a PDF can be replaced safely | Half done above. Step 4 starts with see-through pictures, ink colours (CMYK), black-and-white scans and unusual filters. What cannot be replaced safely stays as it is |
| A video can be made to fit in one or two tries | Step 5: three clips, three limits each. It counts the tries and how far below the limit the result is |
| Secrets in an assignment can be found without annoying the person | Step 8: a list of names and beginnings of keys against generated project folders. It counts misses and false alarms |

## 3. Where the spec, the design and the facts disagree

| Point | What I suggest |
| --- | --- |
| The spec says "ship each one publicly before starting the next". You want everything built first | Question 1 |
| The spec gives every app a size limit. Instagram limits the width, and the size hardly matters for Facebook | Question 2 |
| The preview says WhatsApp allows 16 MB. That is out of date | The table above. All limits can be edited |
| "Leave out secrets" does not say what a secret is | Question 3 |
| Some PDFs cannot get below a limit without turning their pages into pictures | Quintray never does that. It says how small it can get, and offers to save that |

Small choices I made, so that you can object:

- "Remove location" also works for videos, because phones write the place into them too.
- Location is removed from a JPG without saving the picture again, so it loses no quality. The turn and the colours stay.
- A file that already fits is not made smaller.
- The assignment pattern may use `{id}`, `{course}`, `{task}`, `{name}` and `{date}`. Your id stays in the settings on this PC and is never in the project's code.
- The original folder of an assignment is only read. The zip appears next to it.

## 4. What it is built with

| Thing | For what | Version and licence | Checked in |
| --- | --- | --- | --- |
| qpdf | Replace pictures in a PDF | 12.4.4, already here | Experiment above |
| ImageMagick, FFmpeg | Smaller pictures and videos | Already here | Used since 0.1 |
| zip | Write and read the assignment | 9.10.1, MIT, already here | crates.io |
| img-parts | Take the location out of JPG, PNG and WebP without saving the picture again | 0.4.2, MIT or Apache-2.0 | crates.io. Its handling of all three is tested in step 7 before it is used |

## 5. The design in short

- **Aim, make, measure, try again.** Quintray guesses the settings, makes the file, looks at its real size and corrects. It never promises a size it has not measured.
- **At or under the limit, or not done.** The size of the finished file is part of the verifier.
- **Limits are data.** They live in a file that the settings screen edits: size, longest side, or both.
- **An assignment is checked by opening it.** The zip is unpacked into a temporary folder and every file is compared by hash with its original.

ADRs: replacing pictures with qpdf, limits as data, what counts as a secret.

## 6. Steps

As before: a failing test first, all checks at the end, one commit for each step, on the branch `release-0.3`.

### Part A: the ground

- [ ] **1. Limits as data.** Built in, edited, reset. A damaged file gives the built-in ones back. `cargo test -p quintray-core --test limits`
- [ ] **2. Test files.** Large pictures, a PDF with each kind of picture, clips of three lengths, project folders with made-up secrets. `cargo test -p quintray-core --test fixtures`

### Part B: make it fit

- [ ] **3. Pictures.** The best quality that fits, then fewer pixels. `cargo test -p quintray-core --test fit_picture`
- [ ] **4. PDF.** Starts with the experiment on kinds of pictures. Text, links and page look are compared. `cargo test -p quintray-core --test fit_pdf`
- [ ] **5. Video.** Bit rate from length and limit, then fewer pixels. Tries again when it is too large. `cargo test -p quintray-core --test fit_video`
- [ ] **6. It cannot get that small.** Says the smallest possible size, saves nothing unasked. `cargo test -p quintray-core --test fit_limits`

### Part C: before it leaves the PC

- [ ] **7. Remove place and camera.** Photos and videos. A second program reads the result and must find neither. `cargo test -p quintray-core --test place`
- [ ] **8. What goes into an assignment.** Folders to leave out, secrets, links that lead outside, the list with a reason for each file. `cargo test -p quintray-core --test pack_list`
- [ ] **9. Pack and prove.** Name, limit, zip, unpack, compare. `cargo test -p quintray-core --test pack`
- [ ] **10. The command line learns it.** `fit`, `clean`, `pack`. `cargo test -p quintray-cli`

### Part D: every screen, with a stand-in for the core

Four sizes, both seasons, by keyboard, without motion. I look at every picture.

- [ ] **11. Make it fit.** Pick, choose a limit, at work, ready, cannot get that small. `npm test -- share`
- [ ] **12. Pack an assignment.** The name, the list of files, what is left out and why, ready. `npm test -- pack`
- [ ] **13. Edit the limits and the name pattern** in the settings. `npm test -- limits`
- [ ] **14. The post room at work.** Parcel, needle, tick, paper plane. At most 100 draw calls and 100,000 triangles. `npm test -- scene`

### Part E: join and check

- [ ] **15. Real files through the real window.** `npm run test:app -- share`
- [ ] **16. Rest, speed, memory, offline.** `npm run measure`, `npm run test:offline`
- [ ] **17. Attack it.** Zip tricks, odd names, files that change while they are packed, cancel at every stage, a lying engine. `scripts/verify.ps1`, `npm run test:app -- attack`
- [ ] **18. Review and rehearsal.** `docs/REVIEW-0.3.md`, README, version 0.3.0. The small installer is built, unpacked in a temporary folder and tried from there. Nothing is installed.

## 7. Where each check in the spec is covered

| Promise | Step |
| --- | --- |
| At or under the limit in every test | 3 to 6, 15 |
| A packed assignment unzips to exactly the files listed | 9, 15 |
| Limits can be edited | 1, 13 |
| Originals are never changed | 3 to 9, every test hashes its input before and after |
| A bad output is never called done, cancel and crash are clean | 3 to 9, 17 |
| It is offline, and everything in section 6 | 11 to 16, 18 |
| A full drive, a blocked network, the real installer | **Not run** until your part at the end |

## 8. Downloads

Only the crate `img-parts` from crates.io, with its checksum in `Cargo.lock`, to `D:\dev\tools\cargo`.

## 9. Questions

1. **Build 0.3, 0.4 and 0.5 first, and publish once at the end as 0.5.0?** I suggest yes. The spec line "Ship each one publicly before starting the next" changes to say so. 0.2, 0.3 and 0.4 then never get a public release of their own, and the update is tested from 0.1 straight to 0.5.
2. **May a limit be a size, a longest side in pixels, or both?** I suggest yes. Instagram gets 1080 pixels, the others a size.
3. **Secrets: leave out `.env` files, private keys and files with a known kind of key in them, and show each with its reason?** I suggest yes, and that you can put a file back with a tick, because a false alarm must not break your assignment.

## 10. Your answers

Approved on 31 December 2026: the suggested answers to all 9 questions of the three plans, the downloads, and building 0.3, 0.4 and 0.5 without stopping, with a local commit after each step. Nothing is pushed or published without a new yes. Your own part comes once, at the end of 0.5.
