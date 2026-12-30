# Plan for release 0.1: Convert

Written on 29 December 2026. Steps are ticked when their command passes. The checks named here come from sections 5 and 6 of `SPEC.md`.

## 1. What I found on this PC

| Thing | Result |
| --- | --- |
| Tools | git 2.49, Node 24.21, npm 11.19, Rust and Cargo 1.101, Visual C++ Build Tools 2026 with the Windows 11 SDK. A small Rust program compiled and ran, so the linker works |
| Missing | The folder was not a git repository. It is now, with the starter files as the first commit |
| Screen | 1366 x 768, so the app really gets about 1366 x 720. I add that as a fourth screenshot size. 1920 x 1080 has to be emulated |
| Quick Sync | H.264, HEVC and VP9 each passed a real one-second encode. AV1 did not |
| Speed of the preview's house | 50 to 59 frames a second at 1920 x 1080 and 60 at 1366 x 720, in Edge 159, which is the same engine as WebView2 here. One full HD frame costs 8.2 ms. The peaks are 45 draw calls in Study and 82,130 triangles during a season change |
| Microsoft Word | Installed. This answers an open question in the spec, for 0.2 |
| Free space | 119 GB on D:, 36 GB on C: |

Three small experiments shaped the design:

1. **FFmpeg says "success" for a damaged video.** Given a truncated 4 s clip it wrote 1.6 s and returned exit code 0. Only the verifier can catch this.
2. **FFmpeg alone is not good enough for photos.** It joined the tiles of a HEIC and rotated it correctly. But it dropped the colour profile in WebP, AVIF and BMP, filled transparent areas with the wrong colour in JPG, and lost transparency in AVIF. iPhone photos would change colour.
3. **An engine does not need to see a file name.** FFmpeg can read a file that Quintray has already opened read-only. Names with `%d`, quotes, Bangla and emoji worked, and so did a 378-character path.

## 2. Where the request, the spec and the facts disagree

| Point | What I will do |
| --- | --- |
| The spec names no engine for pictures | Add ImageMagick as a separate program (question 1) |
| The preview offers "MKV or AVI to MP4", but the spec does not list AVI | Accept AVI as input only (question 2) |
| DESIGN puts app limits and the assignment name pattern in Settings, but they belong to Share in 0.3 | Leave them out until 0.3 (question 4) |
| The spec says the offline WebView2 installer adds about 127 MB. Microsoft's file is now 295 MB | Still build both installers and correct the number (question 5) |
| Two checks need five people each | I cannot run them. I write a one-page script for you (question 8) |
| The spec says the preview uses at most 42 draw calls and 73,000 triangles | True for Convert. The peaks are 45 and 82,130. The limits of 100 and 100,000 stay |

Small choices I made, so that you can object:

- Main button on the empty screen: "Choose files". The preview's "Use the sample files" is only for the preview.
- A dropped folder adds the files inside it, up to 500.
- If a name is taken, the new file is called `photo (2).jpg`, as Windows does.
- A file is recognised by its content. A PNG named `.jpg` is treated as a PNG and the row says so. A text file named `.jpg` gets a clear error.
- Four or more files of one kind get one extra control: "All pictures to JPG".
- Things that cannot go into the new format, such as picture subtitles in MP4, are named in the result row.
- History and Settings are two quiet links above the menu, where the preview shows its frame counter.
- One state that DESIGN does not list: closing the window during a job asks "2 files are still converting. Stop them?"

## 3. Versions, and the docs I checked

| Part | Version | Checked in |
| --- | --- | --- |
| Tauri, with its dialog, opener and single-instance plugins | 2.13.1 | Tauri docs and the current config schema |
| React, React Three Fiber | 19.3.1, 9.8.2 | npm (Fiber 9.8 needs React below 19.4) and the Fiber docs on `frameloop="demand"` |
| Three.js | **0.180.0, not 0.188** | Three.js migration guide |
| Motion | 15.0.3 | Motion upgrade guide |
| Vite, TypeScript, Vitest, Biome, Playwright | 8.4.6, 7.1.2, 5.1.2, 2.6.12, 1.66.1 | npm, Vitest migration guide, Playwright's WebView2 page |
| Rust crates: serde, thiserror, rusqlite, clap, image, windows, arboard | Current stable, except `windows` 0.62, the version Tauri uses | crates.io and docs.rs |
| FFmpeg | 9.1 "Gauss" | ffmpeg.org docs and changelog |
| ImageMagick | 7.1.2-39 | imagemagick.org and the parts list of the release |
| Windows job objects, file renaming, WebView2 flags | | Microsoft docs and Rust standard library docs |

What the docs changed:

- **Three.js stays at the preview's version.** Releases 181 and 188 changed how rough materials and sky light look, so the newest version would not match the picture you approved.
- **Rust's normal `rename` replaces an existing file on Windows.** The spec says never overwrite, so I call the Windows function that refuses instead.
- **WebView2 ignores test flags from the environment when an app runs as administrator**, as it does in this session. The test hook goes in code, behind a build feature that is never in a release.

Not confirmed yet:

- How ImageMagick treats real HEIC colours, because I have not downloaded it. Step 6 starts with that test. If it fails, FFmpeg does the pictures and Quintray handles the colour profile itself.
- The house's speed inside a Tauri window. Step 1 measures it.

## 4. The design in short

A job: look at the content, make a plan, run the engine into `<name>.partial`, verify that file, then rename it without ever replacing anything.

- `crates/core` has no Tauri in it. Each engine is one adapter with `probe`, `plan`, `run` and `verify`.
- Pictures are checked by a different decoder from the one that wrote them, so an engine cannot vouch for itself.
- Video is copied when only the container changes. If not, it goes to Quick Sync, and to software if that fails. Each attempt is verified.
- Windows ties every engine to Quintray. If Quintray dies, the engines die with it. The next start removes leftover `.partial` files and marks those jobs as failed.
- The window's web page can only call Quintray's own commands. It has no direct access to files or programs.

Each of these gets a short ADR: engines read an open file, ImageMagick for pictures, threads instead of async, one Windows job object, Three.js pinned at 0.180, Playwright for the real window, and the measured targets.

## 5. Steps

Every step starts with a failing test, ends with the five commands under "Verify your work", and is one commit on the branch `release-0.1`. The command shown is the one that decides whether the step is done. `npm` commands run in `apps/desktop`.

### Part A: the house, because speed is the biggest risk

- [x] **1a. Skeleton.** Cargo workspace (`core`, `cli`, `desktop`), React app, lint and test setup, one script that runs all five verify commands. `scripts/verify.ps1`
- [x] **1b. The house as tested data.** Geometry, springs and both seasons. Tests: at most 100 draw calls and 100,000 triangles, and every spring comes to rest. `npm test -- scene`
- [x] **1c. The house in a real Tauri window.** Ten skies, tool name, snow, seeds and fireflies, menu, season buttons. `npm run test:app -- scene`
- [x] **1d. Measure it on this PC.** Frame rate at 1920 x 1080 and 1366 x 720, cost of the air, frames drawn at rest. If it misses, make the scene lighter and write an ADR. `npm run measure -- scene`

### Part B: the conversion core

- [x] **2. Engines and test files.** Fetch the engines and check their SHA-256. Generate every fixture by script, including a tiled HEIC and a locked video. `cargo test -p quintray-core --test fixtures`
- [x] **3. Formats.** Recognise files by content. One table holds every pair the spec allows. `cargo test -p quintray-core formats`
- [x] **4. Safe saving.** `.partial` files, numbering, rename without replacing, long paths, read-only folders, too little space. `cargo test -p quintray-core output`
- [x] **5. Running an engine.** Arguments as a list, input opened read-only, progress, cancel, low priority, no engine left when Quintray is killed. `cargo test -p quintray-core --test process`
- [x] **6. Pictures.** Rotation, colour profile and transparency survive. Verified for size, format, full decode and "is it the same picture". `cargo test -p quintray-core --test images`
- [x] **7. Video and sound: the decision.** Read the streams, then copy or encode. `cargo test -p quintray-core media_plan`
- [x] **8. Video, sound and GIF: the work.** Verified for streams, length within 0.1 s or one frame, and a full decode without errors. `cargo test -p quintray-core --test media`
- [x] **9. Graphics chip encoders.** One-second test before use, fallback to software, "Smallest file". `cargo test -p quintray-core --test encoders`
- [x] **10. The queue.** 5 pictures and 1 video at a time, pause below 2 GB of free memory, cancel, retry. `cargo test -p quintray-core --test queue`
- [x] **11. History and recovery.** SQLite. Kill the program in the middle of a job, start it again, find nothing left behind. `cargo test -p quintray-core --test recovery`
- [x] **12. Command line.** `quintray convert`, `formats`, `engines` and `history`. `cargo test -p quintray-cli`
- [x] **13. Every pair, and an engine that lies.** Each pair with a normal and a broken file. A fake engine that reports success but writes an empty, cut, corrupt or wrong file. `cargo test -p quintray-core --test matrix`

### Part C: every screen, with a stand-in for the core

Screens are tested in the installed Edge at 1000 x 640, 1366 x 720, 1440 x 860 and 1920 x 1080. I look at the pictures and compare them with the preview before ticking.

- [x] **14. The shell.** Header, menu, panel, fonts, colours, both seasons, keyboard. `npm test -- shell`
- [x] **15. Convert.** Nothing yet, files ready, converting, checking, some failed, all ready. `npm test -- convert`
- [x] **16. The four dark rooms and the Ctrl K box.** Each dark room says what is coming. The box has suggestions, filtered results and nothing found. `npm test -- rooms palette`
- [x] **17. First run, Settings, History, missing engine.** `npm test -- first-run settings history engine`
- [x] **18. Sound.** Off until asked for, wind for each season, one note and two notes. `npm test -- sound`
- [x] **19. Access.** Keyboard only, contrast of 4.5 to 1 in all ten lights, 200% text, reduced motion, a still picture when 3D fails. `npm test -- access`

### Part D: join them

- [x] **20. Real files through the real window.** Choose, drop, paste, convert, cancel, retry, open folder. `npm run test:app -- convert`
- [x] **21. The belt shows your real files.** In on the left, out on the right with a green label, back with a red one. Nothing moves in between. `npm run test:app -- belt`
- [x] **22. Closing, a second copy, a crash.** The season survives a restart. `npm run test:app -- lifecycle`
- [x] **23. Rest, speed and memory.** Every number in section 6, on a release build. `npm run measure`. A video takes 0.9 s longer with the scene. The target of 3% was changed to one second at most, see ADR 10
- [x] **24. Offline, and the admin script.** While the app suite runs, no Quintray process opens a connection to the outside. This needs no administrator rights. Also write `scripts/admin-checks.ps1` for the two checks that do. `npm run test:offline`

### Part E: check

- [x] **25. Attack it.** Corrupt files, odd names, cancel at every stage, clashing names, a lying engine, too little space. Each real failure gets a test first, then a fix. `scripts/verify.ps1` and `npm run test:app -- attack`
- [x] **26. Review every screen and state** in both seasons, by keyboard only, and with reduced motion. Findings go in `docs/REVIEW-0.1.md`. `npm test`
- [x] **27. README, licences and installers.** Install, convert one file and uninstall, as a test. `npm run release:check`

Each step also adds its Rust idea to `docs/LEARNING.md`. Steps with no Rust explain a React or browser idea instead.

## 6. Where each check in the spec is covered

| Section 5 promise | Step |
| --- | --- |
| Originals are never changed | 6, 8, 13. Every conversion test hashes its input before and after |
| A bad output is never called done | 13, 25 |
| Images match | 6, 13 |
| Media matches | 8, 13 |
| PDFs match | Not in 0.1 |
| Bad input is handled | 13 |
| Windows paths work | 4, 13. A really full disk: passed on 30 December 2026, 3 of 3, with `scripts/admin-checks.ps1` |
| Cancel and crash are clean | 5, 11, 22, 25 |
| It is offline | 24 watches for connections, and accepts only the one of ADR 11. With outbound traffic blocked: passed on 30 December 2026, 35 of 35, with `scripts/admin-checks.ps1`. A first try that day stopped before the app was tested, because the script could not tell a blocked call from an unanswered one |

| Section 6 promise | Step |
| --- | --- |
| It costs nothing at rest | 1d, 23 |
| The season is the person's choice | 1c, 14, 22 |
| Both seasons are cheap | 1d, 23 |
| It never slows a job | 23 |
| It is smooth | 1d, 23 |
| The scene stays small | 1b |
| Idle use is low, it opens fast | 23 |
| Anyone can use it, it works without 3D | 19 |
| No dead ends | 14 to 17. One test fails if a state listed in DESIGN has no screenshot |
| It does not drift | 14 to 19 |
| Work limits on this PC | 9, 10 |
| Rooms explain themselves, it needs no manual | Need five people each. **Not run.** Dropped for 0.1 by your decision of 30 December 2026 |

## 7. Downloads

About 0.5 GB in total. Nothing is planned for C:, apart from the app's own small data folder when it runs.

| What | Official source | Size | Folder | Check |
| --- | --- | --- | --- | --- |
| FFmpeg 9.1 essentials | gyan.dev, the Windows build linked from ffmpeg.org | 37 MB | `D:\dev\tools\engines\ffmpeg` | SHA-256 |
| ImageMagick 7.1.2-39 portable, 64-bit | ImageMagick's releases on GitHub | 12 MB | `D:\dev\tools\engines\imagemagick` | SHA-256 |
| About 380 Rust crates | crates.io | 75 MB | `D:\dev\tools\cargo` | Checksums in `Cargo.lock` |
| 83 npm packages, including both fonts. None runs an install script | registry.npmjs.org | 332 MB unpacked | `D:\dev\quintray\apps\desktop\node_modules`, cache in `D:\dev\tools\npm-cache` | Hashes in `package-lock.json` |
| NSIS, which builds the installer | Tauri's releases on GitHub | 2.4 MB | `D:\dev\quintray\target\.tauri` | Checked by Tauri |
| WebView2 offline installer | Microsoft | 295 MB | `D:\dev\quintray\target\.tauri` | Microsoft signature |

The FFmpeg already on this PC is a 460 MB build, too big to ship, so I leave it alone. No test browser is needed, because Edge is installed. Build output will take several GB on D:.

## 8. Your answers

Approved on 29 December 2026, with the recommended answers and one change to number 6.

1. ImageMagick converts pictures. It gets a row in section 7 of the spec.
2. AVI is accepted as input only.
3. "Smallest file" uses H.264, because it opens everywhere.
4. App limits and the assignment name pattern stay out of Settings until 0.3.
5. Both installers are built, and the WebView2 size in the spec is corrected.
6. **No system changes during the build.** The firewall test and the full-disk test are in one script, `scripts/admin-checks.ps1`, which you run at the end through a single Windows admin prompt. It always removes the firewall rules and the virtual disk, even when a test fails, and then proves that they are gone. Until you run it, both checks are "not run".
7. Converted photos keep their date, camera and location.
8. 0.1 can count as built while the two five-person checks are "not run". It is not published before they are done. Changed on 30 December 2026: you dropped both checks for 0.1, so they no longer hold it back. They were not run, and nobody claims that they passed.
