Quintray 0.2 opens its second room: documents. Everything still happens on your own Windows PC, and your files never leave it.

![The pages of a PDF, ready to be moved, turned or left out](https://github.com/AbrarKabiir/quintray/raw/v0.2.0/apps/desktop/tests/screens/pictures/pages-summer.jpg)

## New in 0.2

- **PDFs:** join them, put pages in order, turn them, leave some out, split, shrink, or make pictures of the pages.
- **Scans:** get the text of a scan or of a photo of a printed page, or a PDF that you can search. English and Bangla come along.
- **Office files to PDF,** with Microsoft Office or LibreOffice on your PC.
- **PDF to Word,** with Microsoft Word on your PC. Quintray says what was kept, and which pages to look at.
- **Pictures to one PDF.**
- **Your originals are never changed,** and every new page is compared with the page it came from.

Converting pictures, videos and sounds works as before.

## Which file do I need?

| File | For whom |
| --- | --- |
| `Quintray-0.2.0-setup.exe` (415 MB) | Everybody. It works without the internet |
| `Quintray-0.2.0-setup-online.exe` (116 MB) | A smaller download, for Windows 11 or a PC that is online |

You need Windows 10 or 11 with 64 bits. Administrator rights are not needed. If you have 0.1, install this one over it: your history and settings stay.

**Windows may warn you** that it does not know the publisher, because the installers are not signed. Choose "More info", then "Run anyway". To be sure that your download is the right file, compare its SHA-256:

```text
06052496e325154a711aa748cca2e903165bed24d29228551936541ef24a5611  Quintray-0.2.0-setup.exe
69aeea89eb279245f37ffb948ec0d65b3137a473cca75c8952c45d05d00e77b5  Quintray-0.2.0-setup-online.exe
```

In PowerShell: `Get-FileHash .\Quintray-0.2.0-setup.exe`

## Good to know

- Reading scans is for printed text, not for handwriting.
- PDF to Word is never perfect. Read the result once.
- A PDF with a password is not opened. A signed PDF loses its signature when its pages change.
- Microsoft Office connects to Microsoft by itself. Quintray asks you once before it uses it. WebView2, which draws the window, sometimes does so too. The [README](https://github.com/AbrarKabiir/quintray/blob/v0.2.0/README.md#privacy) explains both.
- Faster video with an NVIDIA or AMD graphics card has not been tried on a real one yet.

Something does not work? [Open an issue](https://github.com/AbrarKabiir/quintray/issues).

Quintray is free software under the GPL 3 or later. The source code of everything inside is listed in [SOURCES](https://github.com/AbrarKabiir/quintray/blob/v0.2.0/docs/SOURCES.md).
