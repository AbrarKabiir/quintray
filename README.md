# Quintray

Converts pictures, videos and sounds, works on your documents, gets files ready to send, finds what is in them and helps you to remember it, on your own Windows PC. Your files never leave it.

![The Convert room in winter: a small house in the snow, and beside it three files that wait to be converted](apps/desktop/tests/screens/pictures/convert-ready-winter.jpg)

This is version 0.5. Its house has five rooms, and all of them are open.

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

## What it does before you send something

![The Share room in winter: a parcel on a scale, and the limits of the places it can go to](apps/desktop/tests/screens/pictures/share-limit-winter.jpg)

| You want to | Quintray |
| --- | --- |
| Get a file below a limit | Makes a picture, video, sound or PDF small enough for WhatsApp, Teams, email, your portal or any size you type. You see how much quality that costs before you use it |
| Send a photo without saying where you live | Takes the place, the time and the camera out. The photo itself is not saved again, so it loses nothing |
| Hand in an assignment | Puts the folder into a ZIP with the name your teacher wants, and leaves out what does not belong there |

- **You see the list before anything is packed.** Passwords and keys (`.env`, private keys, known kinds of access keys), `node_modules`, `.git` and what a compiler makes again stay at home, each with the reason. You can put any of it back.
- **The ZIP is unpacked again and compared with your folder,** file by file, before it is called ready.
- **If a file cannot get small enough, Quintray says how small it can get.** It never turns the pages of a PDF into pictures to get there.
- **The limits can be edited,** because apps change them. No list of secrets is complete, so look at the list before you send code.

## What it finds

![The Find room in winter: the results of a search, with the words marked in each of them](apps/desktop/tests/screens/pictures/find-results-winter.jpg)

Choose the folders with your lectures, code and chats. Quintray reads them once, and after that an answer comes while you type.

| It reads | And shows you |
| --- | --- |
| PDF, Word, PowerPoint | The page or the slide. For a PDF you see the page itself, with the words marked |
| Text, Markdown, source code | The line |
| WhatsApp chats and Teams transcripts that you have exported | Who said it, and when |
| Photos and scans with printed text, in folders where you switch it on | The photo, with the words marked |

- **Only the folders that you choose, and only on this PC.** The list of words is not encrypted, so whoever can use your Windows account can read it. "Forget everything" deletes it.
- **Changes are found by themselves** while Quintray is open. It waits while the PC runs on its battery, unless you allow it.
- **English and Bangla.** The beginning of a word is enough, and a small typing mistake does not matter.
- **Nothing that could be a program is ever started.** For such a file, Quintray opens its folder.
- What it cannot read is named with the reason: a password, a file that is only in the cloud, or a damaged one.
- Word writes wrong letters into some PDFs in Bangla. They look right, but their words cannot be found.

## How it helps you to study

![The Study room in winter: a question from today's cards, and the same question on the blackboard of the attic](apps/desktop/tests/screens/pictures/study-question-winter.jpg)

| You want to | Quintray |
| --- | --- |
| Remember what you have learned | Asks a few cards a day. Each comes back shortly before you would forget it. The timing comes from [FSRS](https://github.com/open-spaced-repetition), which Anki uses too |
| Make a card from your lecture | Takes the sentence from a page that you found. The card keeps the way back to the page |
| Use your cards from Anki, or take them there | Reads and writes the text files of Anki. Pictures and sounds do not come along |
| Practise | Makes up questions about number bases, two's complement, floating point numbers, subnets and truth tables, and shows each step. What goes wrong becomes a card |
| Know what is due | Reads the calendar file (`.ics`) of your course page, with repeats and time zones |

- **Your cards are only on this PC.** Quintray keeps a copy of the day before, in case the file gets damaged.
- **The answers of the exercises are worked out twice, in two different ways, in thousands of tests.**
- A deadline is shown in Quintray only. It sends no reminder while it is closed, and it does not follow your calendar online: bring a new file when something has changed.
- The day of your cards begins at four in the morning, so a late evening still counts.

## Good to know

- Converted photos keep their date, camera and place. If you send them to somebody, that goes along, unless you switch on "Take out where it was made" in Share. TIFF and BMP files made by Quintray do not have it.
- HDR pictures are refused, because their colours would come out wrong.
- Films with copy protection cannot be converted.

## Install

You need Windows 10 or 11 with 64 bits. There are two installers on the [release page](https://github.com/AbrarKabiir/quintray/releases):

| File | For whom |
| --- | --- |
| `Quintray-0.5.0-setup.exe` | Everybody. It works without the internet |
| `Quintray-0.5.0-setup-online.exe` | A smaller download. It needs the internet only if your PC does not have WebView2, which Windows 11 always has |

Neither needs administrator rights. They are not signed yet, so Windows may say that it does not know the publisher.

If you have an older version, install the new one over it. Your history and settings stay.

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
quintray fit lecture.mp4 --under whatsapp
quintray fit report.pdf --under 10mb
quintray clean *.jpg
quintray pack homework --name CSE321_lab2 --list
quintray limits
quintray folders add D:\University
quintray index
quintray find deadlock "circular wait"
quintray cards study
quintray practise subnets --count 5
quintray deadlines import moodle.ics
quintray formats
quintray history
```

It returns 0 when every file is ready, 1 when one is not, 2 when the command is not understood and 130 after Ctrl+C.

## Privacy

Quintray works without the internet. It never sends your files, their names or anything about you, and it has no telemetry and no update check. If it crashes, Windows sends no report about it to Microsoft.

**Microsoft Office is different.** Word, PowerPoint and Excel are programs by Microsoft, and they connect to Microsoft by themselves. So Quintray asks you once before it uses them for the first time, and you can take your answer back in the settings. Without them, everything works except PDF to Word. For Office files to PDF, LibreOffice can do it instead.

There is one more thing that Quintray cannot switch off. Its window is drawn by WebView2, a part of Windows made by Microsoft. WebView2 sometimes connects to Microsoft by itself, to `substrate.office.com`, for its own sign-in feature. The connection is encrypted, so we cannot see what it contains. WebView2 draws the window, so it knows the names and small previews on the screen. We have no sign that it sends them, but we cannot prove that it does not. Everything works without this connection: if you want to be sure, disconnect from the internet while you use Quintray.

## Build it yourself

You need Rust 1.101, Node 24 and the Visual C++ build tools. The scripts look for the engines and the build tools in a folder `tools` beside the repository.

```
powershell -File scripts/get-engines.ps1     # all five engines, with their checksums tested
powershell -File scripts/get-anki.ps1        # Anki's library, only for one test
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
| `npm run release:try` | Unpacks the smaller installer and tries what is in it. Nothing is installed |
| `npm run release:check` | Installs each installer, converts files with it and uninstalls it. It stops if you use Quintray on this PC |
| `scripts/admin-checks.ps1` | With administrator rights: everything with the network blocked, and on a drive that is really full |

`docs/SPEC.md` says what Quintray promises, `docs/DESIGN.md` how it looks, `docs/adr` why it is built this way, and the files `docs/REVIEW-….md` what was looked at.

## Licence

Quintray is free software under the GNU General Public License, version 3 or later. FFmpeg (GPL 3), ImageMagick (ImageMagick licence), qpdf (Apache 2.0), PDFium (BSD) and Tesseract (Apache 2.0) are programs of their own that come with it. The installer brings all licences along, in the folder `licences`. [Where the source code of each part is](docs/SOURCES.md).
