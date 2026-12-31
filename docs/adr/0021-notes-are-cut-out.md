# 21. Notes are cut out of a photo, and the photo is not saved again

"Remove place and camera" could open the photo and save it without notes. Each saving of a JPG loses a little quality, and people do this before they post, where the photo is saved again anyway.

**So Quintray copies the file part by part and leaves the notes out.** JPG, PNG and WebP are rows of parts with a name and a length. The parts with the picture, the colours and the profile are copied byte for byte. This is 200 lines in `strip.rs`.

- **The plan had named the crate `img-parts` for this.** It can take the EXIF and the profile out, but not the many other places for notes (XMP, IPTC, comments, text in a PNG, a second picture behind the end). For those the code has to walk through the parts itself, and then the crate has nothing left to do.
- **A list says what stays, not what goes.** A part that nobody knows is left out. A list of what goes would let the next invention of a phone company through.
- **Which way is up stays.** It is a note like the others. The first version left it out of PNG and WebP, and the verifier caught that: the picture lay on its side.
- **HEIC, AVIF and TIFF are saved again,** as JPG, AVIF and PNG. Their notes are woven into the file. Quintray says so.
- **Videos are copied without their notes.** Only picture and sound come along. GoPro and others keep the place in a track of its own, and drones write it into the subtitles, so both are left out.
- **Two programs look at the result:** ImageMagick or ffprobe, and the decoder in Rust. One note that is still there, and the file is not saved.
