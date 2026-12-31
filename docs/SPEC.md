# Quintray: specification

Quintray means five trays: Convert, Documents, Share, Find and Study. In the interface they are the five rooms of a small house, and the open one slides out like a tray. Numbers marked (target) are goals to measure against, not results.

## 1. Purpose

A Windows desktop app and command-line tool for one CS student. It converts files, finds things inside them and helps study them, with no internet. It never uploads a file and never calls an AI service.

Two things set it apart:

- It verifies every output against the input before it reports success.
- Its interface is a small 3D house in a quiet valley, in winter or summer. Each room is a tool, and the house shows what the app is doing.

A feature is allowed in only if it is used weekly, or it replaces a website that private files are uploaded to today.

The PC it is built for: Intel Core i5-11400 (6 cores, 12 threads, 2.6 to 4.4 GHz), UHD Graphics 730 (24 execution units, Quick Sync video), 16 GB of memory shared with the graphics, Windows x64. It must stay usable on weaker PCs too.

## 2. Architecture

- `crates/core`: job model, queue, engine adapters, verifiers. No dependency on Tauri. Everything else is a thin layer over it.
- `crates/cli`: `quintray.exe`, built on `core`.
- `apps/desktop`: Tauri 2 with React and TypeScript. It displays state and sends commands. It holds no conversion logic. The 3D scene uses Three.js through React Three Fiber, and interface motion uses Motion.
- `tests/fixtures`: small generated or public-domain files, including broken ones.
- `docs/adr`: one short record per design decision.

Engines are separate programs started by `core`. On the build PC they live in `D:\dev\tools\engines`, never in the repository. Each has an adapter with four operations: `probe` (is it installed, which version), `plan` (can it do this conversion), `run` (with progress and cancel) and `verify`.

## 3. Job lifecycle

`queued -> running -> verifying -> done`

- `running` or `verifying` can end in `failed`. Any state before `done` can end in `cancelled`.
- Output goes to `<name>.partial` in the destination folder. It is renamed to its final name only after `verify` passes.
- If the final name exists, add a number. Never overwrite.
- `failed` carries a plain-language reason and the engine's log.
- A history of jobs is kept in SQLite. After a crash, unfinished jobs show as `failed` and their partial files are removed.

## 4. Releases

0.1 was published on its own. 0.2 to 0.5 are built one after the other and published together as 0.5.0 (decided on 31 December 2026). Each release opens one more room, with its full interface. Rooms that are not built yet stay dark and say what is coming.

### 0.1 Convert

- Images: JPG, PNG, WebP, AVIF, TIFF and BMP in both directions. HEIC as input only.
- Video: MP4, MKV, WebM and MOV. Audio: MP3, M4A, WAV, FLAC and OGG. Extract audio from video. Video to GIF.
- If only the container changes, copy the streams instead of re-encoding.
- Batch by drag and drop, with progress, cancel and retry.
- The same conversions from the command line.
- The app shell: the house, winter and summer with all ten skies, the two season buttons, sound, the Ctrl K box, first run, settings, history, drag and drop onto the window.

Done when: every pair above has a test on a normal fixture and a broken one, and all checks in sections 5 and 6 pass.

### 0.2 Documents

- PDF: merge, split, reorder, rotate, compress, images to PDF, PDF to images.
- Word, PowerPoint and Excel to PDF through LibreOffice.
- PDF to Word: use installed Microsoft Word when present, otherwise pdf2docx.
- OCR for scanned PDFs and photos of notes with Tesseract. Language packs are chosen by the user.
- PDF to Word is lossy by nature. Show a fidelity report (pages in and out, share of text kept, images kept, warnings). Never call the result perfect.

Done when: the fidelity report is shown for every PDF to Word job, and a scanned PDF is detected and offered OCR first.

### 0.3 Share

- Fit to a limit: enter a size such as 10 MB and get the best quality that fits. Works for PDF, images and video.
- Named presets the user can edit: university portal, WhatsApp, Instagram, Facebook, Teams. A limit is a size, a longest side in pixels, or both. The limits are editable data, not code, because the apps change them.
- Remove location and camera data from photos before posting.
- Assignment packer: apply a naming pattern such as `{id}_{course}_{task}`, leave out `node_modules`, `bin`, `obj`, `target`, `.git` and secrets, check the size limit, zip, then unzip to a temp folder and compare hashes.

Done when: output is at or under the limit in every test, and a packed assignment unzips to exactly the files listed.

### 0.4 Find

- Index folders the user picks: PDF, DOCX, PPTX, Markdown, text, source code, OCR text from images.
- Import WhatsApp chat exports (`.txt` or `.zip`) and Teams transcripts (`.vtt` or `.docx`).
- SQLite FTS5. Results show the file, the page or line, and a snippet. Clicking opens the file.
- Index only on request or when a watched folder changes, at low priority, never on battery unless allowed.

Done when: 1,000 mixed files are indexed, a query returns in under 100 ms (target), and an edited or deleted file is reflected on the next index.

### 0.5 Study

- Flashcards scheduled with FSRS, made by hand or from a Find result with a link back to the source page.
- Import and export cards as tab-separated text that Anki accepts.
- Practice generator with worked steps: subnetting, number bases, two's complement, IEEE 754, truth tables. Missed questions become cards.
- Deadlines from an imported `.ics` file.

Done when: generated answers are checked by property tests against an independent method.

### Later, only if the PC can run it

- Lecture transcription with whisper.cpp, feeding Find.
- Questions answered over the Find index by a small local model, with a link to the source page for each claim.

On 16 GB both are realistic with small models on the processor. Decide after measuring speed and memory in 0.4, and load a model only while it is in use.

## 5. Quality bar

"Fault free" means all of these pass on every commit. When a bug gets through, add a test that would have caught it before fixing it.

| Promise | Check |
| --- | --- |
| Originals are never changed | Hash of every input is equal before and after each test |
| A bad output is never called done | Tests truncate, empty and corrupt the engine's output. The job must end as `failed` |
| Images match | Output decodes fully, with the expected width, height and format |
| Media matches | ffprobe shows the expected streams, duration is within 0.1 s or one frame, and a full decode reports no errors |
| PDFs match | Page count is as expected and every page renders |
| Bad input is handled | Empty, corrupt, password-protected and wrongly named files give a clear error and no crash |
| Windows paths work | Spaces, Bangla text, emoji, paths over 260 characters, read-only folders, a full disk |
| Cancel and crash are clean | After a cancel or a killed app, no engine process and no `.partial` file is left |
| It is offline | The end-to-end suite passes with outbound traffic blocked. WebView2 may try one call of its own (ADR 11) |

## 6. Interface and efficiency bar

"Award quality" cannot be promised, so these checks stand in for it. Numbers marked (target) are measured on the real PC in 0.1 and adjusted once, in an ADR.

| Promise | Check |
| --- | --- |
| It costs nothing at rest | 45 s after the last input, or within 5 s of the window losing focus, being hidden or being minimised, no frame of any kind is drawn |
| The season is the person's choice | The snowflake and sun buttons switch it by mouse and keyboard, the choice survives a restart, and winter always has snow |
| Both seasons are cheap | Snow, seeds and fireflies run at 30 frames a second at most. Under 1 ms of script per frame and under 3% CPU in each season (target) |
| It never slows a job | Snow or breeze rests during every job, because the 3D and Quick Sync share one graphics chip. The house moves when a file starts and when it ends, and draws nothing in between. A test compares job time with the scene on and with reduced motion: one second at most for each video, whatever its length, and within 3% for a batch of photos (ADR 10) |
| It is smooth | The house moves at 60 frames a second at 1920 x 1080 on the UHD 730 (target). Resolution drops one step when it falls below 40. Changing tools blocks the window for less than 50 ms |
| The scene stays small | At most 100 draw calls and 100,000 triangles. The preview uses at most 42 and 73,000 |
| Idle use is low | Under 1% CPU. Including WebView2, under 300 MB on a screen of 1366 x 768 and under 500 MB on larger ones, up to 2560 x 1440 (ADR 10) |
| It opens fast | Usable window within 2 s (target). The 3D may arrive after the controls, never before |
| Anyone can use it | Every action works by keyboard with visible focus. Text contrast is at least 4.5 to 1. Reduced motion is respected |
| Rooms explain themselves | Show 5 people the house with the menu and tool name hidden. At least 4 match all five rooms to their tools |
| It works without 3D | Reduced motion in Windows, and an automatic fallback to a still picture when the graphics driver fails, keep every feature |
| No dead ends | Every state listed under "Every screen" in DESIGN exists and has a screenshot test |
| It needs no manual | 5 people who have never seen it each convert a file. At least 4 finish within 60 s (target) |
| It does not drift | Screenshot tests at 1000 x 640, 1440 x 860 and 1920 x 1080, plus 200% text size |

### Work limits on this PC

| Work | Limit |
| --- | --- |
| Images | 5 at a time (physical cores minus one) |
| Video | 1 at a time. Quick Sync by default (`h264_qsv`, `hevc_qsv`), software encoding when the person picks "smallest file" |
| Text recognition | 3 pages at a time (target) |
| LibreOffice or Word | 1 at a time |
| Memory while working | Pause new work when less than 2 GB is free (target) |

Set these from what the app finds at start-up, not from a list of processors. Engines run at below-normal priority. Nothing runs at login or in the background. Test each hardware encoder (Intel, NVIDIA, AMD) with a one-second encode before offering it, and fall back to software.

## 7. Engines and licences

Licence the app GPL-3.0-or-later and ship each engine as a separate program with its licence text. Confirm each row before the first public release.

| Engine | Use | Licence note |
| --- | --- | --- |
| FFmpeg | Audio and video | LGPL, or GPL when built with GPL parts such as libx264 |
| ImageMagick | Pictures. FFmpeg drops colour profiles and transparency | ImageMagick licence, close to Apache-2.0. The portable build contains LGPL parts such as libheif and libde265 |
| LibreOffice | Office to PDF | Large. Detect an installed copy first, never bundle by default |
| Microsoft Word | PDF to Word | Use only if the user already has it |
| pdf2docx | PDF to Word fallback | MIT, but it depends on PyMuPDF, which is AGPL or commercial. Its owner no longer maintains it |
| Tesseract | OCR | Apache-2.0 |

The installer must work offline, so set WebView2 to `offlineInstaller`. That adds about 295 MB. Offer a small online installer as well.

## 8. Out of scope

- Clients or automation for Facebook, WhatsApp, Instagram, Snapchat or Teams.
- Logging in to the university portal or storing its password.
- Tools DevToys already does well: JSON, Base64, regex, hashes, JWT.
- Accounts, sync, telemetry, macOS and Linux builds, plugins.

## 9. Open questions

- Real speed of the scene on the UHD 730. The first step of 0.1 measures it.
- Free disk space on the main PC.
- Is Microsoft Word installed, or only WPS Office?
- Upload size limit and accepted file types of the university portal.
- Which languages does OCR need?
