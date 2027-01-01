Quintray 0.1 could convert files. With 0.5, all five rooms of the house are open. Everything still happens on your own Windows PC, and your files never leave it.

![The Study room: a question from today's cards, and the same question on the blackboard of the attic](https://github.com/AbrarKabiir/quintray/raw/v0.5.0/apps/desktop/tests/screens/pictures/study-question-winter.jpg)

## New since 0.1

- **Documents:** join, split, turn and shrink PDFs, and put their pages in order. Get the text of a scan, in English or Bangla. Make PDFs of Office files, and a Word document of a PDF.
- **Share:** make a file small enough for WhatsApp, Teams, email or your portal. Take the place out of a photo. Pack an assignment with the right name and without passwords, `node_modules` and `.git`.
- **Find:** search your lectures, slides, code, WhatsApp chats and Teams transcripts while you type, and see the page with the words marked.
- **Study:** a few cards a day, each shortly before you would forget it. Cards go to Anki and come from there. Exercises about number bases, floating point numbers, subnets and logic show every step. Deadlines come from the calendar file of your course page.
- **Your originals are never changed,** and every new file is checked before it is called ready.

## Which file do I need?

| File | For whom |
| --- | --- |
| `Quintray-0.5.0-setup.exe` (418 MB) | Everybody. It works without the internet |
| `Quintray-0.5.0-setup-online.exe` (118 MB) | A smaller download, for Windows 11 or a PC that is online |

You need Windows 10 or 11 with 64 bits. Administrator rights are not needed. If you have 0.1, install this one over it: your history and settings stay.

**Windows may warn you** that it does not know the publisher, because the installers are not signed. Choose "More info", then "Run anyway". To be sure that your download is the right file, compare its SHA-256:

```text
3a0a468ab5f6f276a0bc57f09d6b7c8ac51496f7abd20927022a1e10fc8d9832  Quintray-0.5.0-setup.exe
4e9514de7f329cc79d1f1d6299ce7809e9129b5d84516bc9538e0083f665509f  Quintray-0.5.0-setup-online.exe
```

In PowerShell: `Get-FileHash .\Quintray-0.5.0-setup.exe`

## Good to know

- Reading scans is for printed text, not for handwriting. PDF to Word is never perfect, so read the result once.
- Look at the list before you send code. No list of secrets is complete.
- The list of words for the search is not encrypted. "Forget everything" deletes it.
- Deadlines are shown in Quintray only. It sends no reminder while it is closed.
- Microsoft Office connects to Microsoft by itself. Quintray asks you once before it uses it. WebView2, which draws the window, sometimes does so too. The [README](https://github.com/AbrarKabiir/quintray/blob/v0.5.0/README.md#privacy) explains both.
- Faster video with an NVIDIA or AMD graphics card has not been tried on a real one yet.

Something does not work? [Open an issue](https://github.com/AbrarKabiir/quintray/issues).

Quintray is free software under the GPL 3 or later. The source code of everything inside is listed in [SOURCES](https://github.com/AbrarKabiir/quintray/blob/v0.5.0/docs/SOURCES.md).
