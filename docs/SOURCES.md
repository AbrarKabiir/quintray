# Source code of everything in the installers

Quintray 0.3.0 comes with programs that other people wrote. Their licences give you the right to get their source code. This page says where it is. If an address stops working, open an issue in this repository.

The licence texts are in the folder `licences` of the installed program.

## Quintray

GPL 3 or later. The source code is this repository, at the tag `v0.3.0`. The README says how to build it. The libraries inside it are named with their exact versions in `Cargo.lock` and `apps/desktop/package-lock.json`.

## FFmpeg 9.1

GPL 3. `ffmpeg.exe` and `ffprobe.exe` are the "essentials" build by gyan.dev, unchanged.

| What | Where |
| --- | --- |
| Source code, this exact version | <https://github.com/FFmpeg/FFmpeg/commit/74e4393595> |
| The same as one file | <https://ffmpeg.org/releases/ffmpeg-9.1.tar.xz> |
| The build | <https://www.gyan.dev/ffmpeg/builds/>, `ffmpeg-9.1-essentials_build.7z` |
| How it was built | `licences\FFmpeg.txt` in the installed program |

These libraries inside it have a licence that asks for their source code (GPL, LGPL or MPL):

| Library | Licence | Source code |
| --- | --- | --- |
| x264 | GPL | <https://code.videolan.org/videolan/x264> |
| x265 | GPL | <https://bitbucket.org/multicoreware/x265_git> |
| Xvid | GPL | <https://www.xvid.com/> |
| vid.stab | GPL | <https://github.com/georgmartius/vid.stab> |
| Rubber Band | GPL | <https://github.com/breakfastquay/rubberband> |
| AviSynth+ | GPL | <https://github.com/AviSynth/AviSynthPlus> |
| LAME | LGPL | <https://lame.sourceforge.io/> |
| libssh | LGPL | <https://www.libssh.org/> |
| GnuTLS | LGPL | <https://gnutls.org/> |
| GMP | LGPL | <https://gmplib.org/> |
| FriBidi | LGPL | <https://github.com/fribidi/fribidi> |
| OpenAL Soft | LGPL | <https://github.com/kcat/openal-soft> |
| Game Music Emu | LGPL | <https://github.com/libgme/game-music-emu> |
| VapourSynth | LGPL | <https://github.com/vapoursynth/vapoursynth> |
| Cairo | LGPL or MPL | <https://gitlab.freedesktop.org/cairo/cairo> |
| SRT | MPL | <https://github.com/Haivision/srt> |
| ZeroMQ | MPL | <https://github.com/zeromq/libzmq> |

The build names these versions. Where a version ends in `-g` and letters, those letters are the commit.

```text
amf-headers         1.5.3-1
aom                 v3.15.3-196-ge0425ecc02
avisynth+           v3.7.6-82-gb5ec8855
cairo               1.18.6-9-g07adef44b
curl                curl-8_23_0-379-g9637d6b844
ffnvcodec           n13.1.15.0-4-gf205307
freetype            VER-2-15-0-30-gdbb00e52
fribidi             v1.0.18
game-music-emu      0.6.3-250-g8238afd
gsm                 1.0.24-1
harfbuzz            15.1.0-143-g7621b1cf
lame                4.0-1
libass              0.17.5-25-g21b5a54
libssh              0.12.2-1
libvo-amrwbenc      v0.1.3-7-g884dd24
libvpl              v2.17.0-2-g412c5cf
libwebp             v1.6.0-398-g7c382bd
openal-soft         255a0e2785
opencore-amr        0.1.6-1
openjpeg2           2.5.4-2
openmpt             libopenmpt-0.2.6774-beta20-11233-g8ec17a9c
opus                v1.6.1-101-g0145a624
rubberband          v4.0.0-2-ge4296ac
SDL                 release-3.4.0-1837-gfda4ece27
speex               Speex-1.2.1-58-g09b569d
srt                 v1.5.7-25-g80e0bc4
theora              v1.2.0alpha1-224-g28fd5ec
vaapi               2.11.0.pre1-281-gf052e984
vapoursynth         R82-2-gdfe97e09
vidstab             v1.1.0-291-ge2445c4
vmaf                v3.2.1-71-ga6ed0f1
vorbis              v1.3.7-37-g1b75110b
vpx                 v1.17.0-100-ge019cffb8
x264                0.165.3223
x265                4.3-107-g0aa41217
xvidcore            1.3.7-5
zeromq              4.3.5-5
zimg                release-3.0.6-253-g67e0603
```

It gives no version for GnuTLS, GMP and a few small libraries. It was made with MSYS2, whose recipes are at <https://github.com/msys2/MINGW-packages>.

## ImageMagick 7.1.2-39

ImageMagick licence. `magick.exe` is the portable build of the ImageMagick project, unchanged. Quintray adds its own `policy.xml` and two colour profiles.

| What | Where |
| --- | --- |
| Source code, this exact version | <https://github.com/ImageMagick/ImageMagick/tree/78c281cbc555634425fc09879061b6529f5201c7> |
| The build | <https://github.com/ImageMagick/ImageMagick/releases/tag/7.1.2-39> |
| Every library inside, with a link to its exact source code | `licences\ImageMagick notices.txt` in the installed program |

## qpdf 12.4.4

Apache licence 2.0. `qpdf.exe` and `qpdf30.dll` are the build of the qpdf project, unchanged.

| What | Where |
| --- | --- |
| Source code, this exact version | <https://github.com/qpdf/qpdf/tree/v12.4.4> |
| The build | <https://github.com/qpdf/qpdf/releases/tag/v12.4.4>, `qpdf-12.4.4-msvc64.zip` |

## PDFium chromium/8244

BSD licence. `pdfium.dll` is a build by the project pdfium-binaries, unchanged. It is the one that cannot run the JavaScript in a PDF.

| What | Where |
| --- | --- |
| Source code, this exact version | <https://pdfium.googlesource.com/pdfium/+/refs/heads/chromium/8244> |
| The build | <https://github.com/bblanchon/pdfium-binaries/releases/tag/chromium%2F8244>, `pdfium-win-x64.tgz` |
| The licences of the libraries inside it | `licences\PDFium.txt` in the installed program |

## Tesseract 5.5.6

Apache licence 2.0. The files come out of the installer of the Tesseract project, unchanged. `tesseract.exe.manifest` beside them is ours: it tells Windows that the program understands paths in every script.

| What | Where |
| --- | --- |
| Source code, this exact version | <https://github.com/tesseract-ocr/tesseract/tree/fd17c671c51d6f752f5497345b8cd789297042a6> |
| The build | <https://github.com/tesseract-ocr/tesseract/releases/tag/5.5.6> |
| The data for the languages | <https://github.com/tesseract-ocr/tessdata_best/tree/62367fe704461011109aafb29855b0ebb74b6f3d> |

The libraries beside it come from MSYS2. `engines\tesseract\sbom.spdx.json` in the installed program names every one with its version. These have a licence that asks for their source code:

| Library | File | Licence | Source code, this exact version |
| --- | --- | --- | --- |
| gettext 1.0 | `libintl-8.dll` | LGPL | <https://mirror.msys2.org/mingw/sources/mingw-w64-gettext-1.0-1.src.tar.zst> |
| libiconv 1.19.1 | `libiconv-2.dll` | LGPL | <https://mirror.msys2.org/mingw/sources/mingw-w64-libiconv-1.19.1-1.src.tar.zst> |
| libidn2 2.3.8 | `libidn2-0.dll` | LGPL or GPL | <https://mirror.msys2.org/mingw/sources/mingw-w64-libidn2-2.3.8-5.src.tar.zst> |
| libunistring 1.5 | `libunistring-5.dll` | LGPL or GPL | <https://mirror.msys2.org/mingw/sources/mingw-w64-libunistring-1.5-1.src.tar.zst> |

Each is a file of its own, so you can put your own version in its place.

## Parts from Microsoft

They are not open source, and Microsoft allows programs to pass them on: `vcomp140.dll`, `msvcp140.dll`, `vcruntime140.dll` and `vcruntime140_1.dll` from Visual C++, and in the large installer the WebView2 Runtime.
