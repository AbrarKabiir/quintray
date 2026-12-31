# Test files

Every file here is drawn by a script: pictures, video and sound by `scripts/make-fixtures.mjs`, documents by `scripts/make-papers.mjs`. No photo, voice, name, place or signature in them is real, so they are free to use (CC0). To draw them again, run both with `node`, in this order.

Broken files are not kept here. The tests make them from these by cutting, emptying or damaging a copy.

## Pictures, 320 x 240

The four corners are red, green, blue and yellow, so a wrong turn or a wrong colour shows.

| File | What is special |
| --- | --- |
| `photo.jpg` | Stored on its side with a note that says which way is up. Phone colours (Display P3), camera, date and place |
| `photo.heic` | Like an iPhone photo: made of tiles, turned by the container, and with a second note about the turn that must not be followed twice |
| `photo.png` | A see-through hole in the middle. Display P3 |
| `photo.webp` | The same |
| `photo.avif` | The same |
| `photo.tiff` | The same |
| `photo.bmp` | Plain sRGB without a colour profile |

## Video and sound, 2 seconds

| File | What is special |
| --- | --- |
| `clip.mp4` | H.264 and AAC |
| `clip.mkv` | The same streams, with subtitles in English and Bangla |
| `clip.mov` | H.264 with uncompressed sound, as some cameras write it |
| `clip.webm` | VP9 and Opus |
| `clip.avi` | Old MPEG-4 and MP3 |
| `phone.mov` | HEVC, held upright, so the picture has to be turned |
| `silent.mp4` | No sound |
| `live.webm` | Its length was never written down |
| `locked.mp4` | Encrypted like a rented film. The key is in the script |
| `tone.mp3` | Has a cover picture, which looks like a video stream |
| `tone.m4a`, `tone.wav`, `tone.flac`, `tone.ogg` | The same tone with a title and an artist |

## Documents

The words were made up for the tests. The PDFs hold parts of two fonts, Instrument Sans and Noto Sans Bengali, both under the SIL Open Font License.

| File | What is special |
| --- | --- |
| `notes.pdf` | 3 pages with text, a table with lines and a picture |
| `bangla.pdf` | 1 page in Bangla and English |
| `turned.pdf` | 3 pages. The second is stored on its side, the third is wider than high |
| `locked.pdf` | Needs a password to open. It is in the script |
| `guarded.pdf` | Opens without a password, but its owner does not allow changes or copies |
| `signed.pdf` | Has a signature field. The signature is zeros |
| `repairable.pdf` | The list of where things are points to the wrong place, as after a bad download. Every page is still there |
| `scan.pdf` | 2 pages that are only photos of paper, the second in Bangla. Not quite straight, not quite clean |
| `page-photo.jpg` | A photo of the first page of the scan: crooked, on a table, with a shadow |
| `scan.txt` | What stands on the two scanned pages, to count wrong letters |
| `letter.docx` | 2 pages with text, a table, a picture and a line of Bangla |
| `marks.xlsx` | 1 sheet with 3 columns and a sum |
| `slides.pptx` | 2 slides |

## Files that are not here

Some tests need large files: a photo of several megabytes, long clips, a PDF with ten kinds of pictures, a project folder with made-up keys. `crates/core/tests/common/made.rs` makes them when a test asks for them, and they are deleted after it. Git should not carry them, and a made-up key in a repository looks like a real one to every scanner.
