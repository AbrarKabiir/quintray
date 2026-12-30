# Quintray

Converts pictures, videos and sounds, and works on your documents, on your own Windows PC. Your files never leave it.

![The Convert room in winter: a small house in the snow, and beside it three files that wait to be converted](apps/desktop/tests/screens/pictures/convert-ready-winter.jpg)

This is version 0.2. Its house has five rooms. The workshop and the office are open, and the other three follow in later versions: sharing, finding and studying.

## What it converts

| From | To |
| --- | --- |
| JPG, PNG, WebP, AVIF, TIFF, BMP | Any of the others |
| HEIC (iPhone photos) | JPG, PNG, WebP, AVIF, TIFF, BMP |
| MP4, MKV, WebM, MOV, AVI | MP4, MKV, WebM, MOV or GIF, or only the sound |
| MP3, M4A, WAV, FLAC, OGG | Any of the others |

- **Your originals are never changed.** A new file appears next to the original, or in a folder you choose. If the name is taken, it gets a number.
- **Every new file is checked before it is called ready.** Pictures are opened again, and videos and sounds are played to the end and compared with the original. If something is missing, the file is not kept, and you are told why.
- **Nothing is made worse without need.** If a video only needs another container, its picture and sound are copied as they are.

## What it does with documents

![The Documents room in summer: the pages of a PDF, ready to be moved, turned or left out](apps/desktop/tests/screens/pictures/pages-summer.jpg)

| You have | You can |
| --- | --- |
| PDFs | Join them, put pages in order, turn them, leave some out, split, shrink, or make pictures of the pages |
| Pictures | Make one PDF of them |
| A scan or a photo of a printed page | Get its text, or a PDF that you can search. English and Bangla come along |
| Word, PowerPoint or Excel files | Make PDFs. This needs Microsoft Office or [LibreOffice](https://www.libreoffice.org) on your PC |
| A PDF with text | Make a Word document. This needs Microsoft Word on your PC |

- **Every page is checked.** A second program opens the new PDF, draws every page and compares it with the page it came from.
- **PDF to Word is never perfect, and Quintray says how far it is.** You see how many pages, words and pictures were kept, and which pages to look at.
- **Reading scans is for printed text, not for handwriting.** Words that were hard to read are marked.
- **Another language:** put its file from [tessdata_best](https://github.com/tesseract-ocr/tessdata_best) into the folder that `quintray languages` shows.
- A PDF with a password is not opened. A signed PDF loses its signature when its pages change, and Quintray says so before.

## Good to know

- Converted photos keep their date, camera and place. If you send them to somebody, that goes along. TIFF and BMP files made by Quintray do not have it.
- HDR pictures are refused, because their colours would come out wrong.
- Films with copy protection cannot be converted.

## Install

You need Windows 10 or 11 with 64 bits. There are two installers on the [release page](https://github.com/AbrarKabiir/quintray/releases):

| File | For whom |
| --- | --- |
| `Quintray-0.2.0-setup.exe` | Everybody. It works without the internet |
| `Quintray-0.2.0-setup-online.exe` | A smaller download. It needs the internet only if your PC does not have WebView2, which Windows 11 always has |

Neither needs administrator rights. They are not signed yet, so Windows may say that it does not know the publisher.

If you have version 0.1, install the new one over it. Your history and settings stay.

To remove Quintray, use "Installed apps" in the settings of Windows. Your converted files stay where they are. The list of past jobs and your settings stay too, unless you ask for them to be deleted.

## Command line

The installer puts `quintray.exe` into `%LOCALAPPDATA%\Quintray`. It does the same work without a window:

```
quintray convert *.heic --to jpg
quintray convert lecture.mkv --to mp4 --smallest --folder D:\Videos
quintray join chapter1.pdf chapter2.pdf
quintray split book.pdf --at 1-3,4-10
quintray read scan.pdf --language eng,ben
quintray to-word notes.pdf
quintray formats
quintray history
```

It returns 0 when every file is ready, 1 when one is not, 2 when the command is not understood and 130 after Ctrl+C.

## Privacy

Quintray works without the internet. It never sends your files, their names or anything about you, and it has no telemetry and no update check.

**Microsoft Office is different.** Word, PowerPoint and Excel are programs by Microsoft, and they connect to Microsoft by themselves. So Quintray asks you once before it uses them for the first time, and you can take your answer back in the settings. Without them, everything works except PDF to Word. For Office files to PDF, LibreOffice can do it instead.

There is one more thing that Quintray cannot switch off. Its window is drawn by WebView2, a part of Windows made by Microsoft. WebView2 sometimes connects to Microsoft by itself, to `substrate.office.com`, for its own sign-in feature. The connection is encrypted, so we cannot see what it contains. WebView2 draws the window, so it knows the names and small previews on the screen. We have no sign that it sends them, but we cannot prove that it does not. Everything works without this connection: if you want to be sure, disconnect from the internet while you use Quintray.

## Build it yourself

You need Rust 1.101, Node 24 and the Visual C++ build tools. The scripts look for the engines and the build tools in a folder `tools` beside the repository.

```
powershell -File scripts/get-engines.ps1     # all five engines, with their checksums tested
cd apps/desktop
npm ci
npm run tauri dev                            # the app
npm run release                              # both installers, in target/installers
```

| Command | What it does |
| --- | --- |
| `powershell -File scripts/verify.ps1` | The five checks that every commit has to pass: format, Clippy, Rust tests, page checks, page tests |
| `npm run test:app` | Drives the real window |
| `npm run test:offline` | The same, and fails if anything wants out to the network |
| `npm run measure` | Speed, memory, and that nothing is drawn at rest |
| `npm run release:check` | Installs each installer, converts files with it and uninstalls it. It stops if you use Quintray on this PC |
| `scripts/admin-checks.ps1` | With administrator rights: everything with the network blocked, and on a drive that is really full |

`docs/SPEC.md` says what Quintray promises, `docs/DESIGN.md` how it looks, `docs/adr` why it is built this way, and `docs/REVIEW-0.1.md` and `docs/REVIEW-0.2.md` what was looked at.

## Licence

Quintray is free software under the GNU General Public License, version 3 or later. FFmpeg (GPL 3), ImageMagick (ImageMagick licence), qpdf (Apache 2.0), PDFium (BSD) and Tesseract (Apache 2.0) are programs of their own that come with it. The installer brings all licences along, in the folder `licences`. [Where the source code of each part is](docs/SOURCES.md).
