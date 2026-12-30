Quintray converts pictures, videos and sounds on your own Windows PC. Your files never leave it.

![The Convert room in winter](https://github.com/AbrarKabiir/quintray/raw/v0.1.0/apps/desktop/tests/screens/pictures/convert-ready-winter.jpg)

## What it does

- **Pictures:** JPG, PNG, WebP, AVIF, TIFF and BMP in both directions, and HEIC photos from an iPhone into any of them.
- **Videos:** MP4, MKV, WebM, MOV and AVI into MP4, MKV, WebM, MOV or GIF, or only the sound.
- **Sounds:** MP3, M4A, WAV, FLAC and OGG in both directions.
- **Your originals are never changed**, and every new file is checked before it is called ready.
- It works without the internet, and has no account, no ads and no telemetry.

## Which file do I need?

| File | For whom |
| --- | --- |
| `Quintray-0.1.0-setup.exe` (376 MB) | Everybody. It works without the internet |
| `Quintray-0.1.0-setup-online.exe` (77 MB) | A smaller download, for Windows 11 or a PC that is online |

You need Windows 10 or 11 with 64 bits. Administrator rights are not needed.

**Windows may warn you** that it does not know the publisher, because the installers are not signed. Choose "More info", then "Run anyway". To be sure that your download is the right file, compare its SHA-256:

```text
61b6ea142ed5de381cfcd13f2756ed501686cce4a7b8f1a162d471c78697c757  Quintray-0.1.0-setup.exe
effdea54eb586b66fa6c1d906938df62c7baba40edac61c26a59ba2ed4d56527  Quintray-0.1.0-setup-online.exe
```

In PowerShell: `Get-FileHash .\Quintray-0.1.0-setup.exe`

## Good to know

- Converted photos keep their date, camera and place. TIFF and BMP files do not.
- HDR pictures and films with copy protection cannot be converted.
- WebView2, the part of Windows that draws the window, sometimes connects to Microsoft by itself. The [README](https://github.com/AbrarKabiir/quintray/blob/v0.1.0/README.md#privacy) explains it.
- Faster video with an NVIDIA or AMD graphics card has not been tried on a real one yet.

Something does not work? [Open an issue](https://github.com/AbrarKabiir/quintray/issues).

Quintray is free software under the GPL 3 or later. The source code of everything inside is listed in [SOURCES](https://github.com/AbrarKabiir/quintray/blob/v0.1.0/docs/SOURCES.md).
