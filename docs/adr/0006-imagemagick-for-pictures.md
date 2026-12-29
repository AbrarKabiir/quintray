# 6. ImageMagick converts pictures, and another decoder checks them

Decided on 29 December 2026.

**Context.** The spec named no engine for pictures. FFmpeg dropped the colour profile in WebP, AVIF and BMP, painted see-through parts in the wrong colour in JPG, and lost transparency in AVIF. Photos from an iPhone would have changed colour.

**Decision.** ImageMagick converts. The new file is then opened by a different decoder: the Rust `image` crate, or FFmpeg for AVIF. It must have the same size, show the same picture on a grid of 32 x 32 cells, and carry the same colour profile.

**Alternatives.** The `image` crate alone cannot read HEIC or write lossy WebP. FFmpeg plus our own colour code would mean writing profiles into five formats by hand.

**Safety.** ImageMagick can do far more than convert, and pictures come from strangers. Our `policy.xml` forbids every format but the eight we need, and every helper program. A test tries SVG, scripts, web addresses and `@file`.

**What we found.** The sRGB profile that comes with ImageMagick is meant for print and shifts every colour. Quintray brings a plain one.

**Limits.** Date, camera and place are not written to TIFF or BMP, and the result says so. HDR pictures are refused.
