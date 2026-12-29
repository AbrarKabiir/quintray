# Test files

Every file here is drawn by `scripts/make-fixtures.mjs`. No photo, voice, name or place in them is real, so they are free to use (CC0). To draw them again, run `node scripts/make-fixtures.mjs`.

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
