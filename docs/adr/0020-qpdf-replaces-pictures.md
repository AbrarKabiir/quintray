# 20. qpdf replaces the photos in a PDF

Most of a large PDF is photos. To make it fit, they need fewer pixels, and nothing else may change.

| Way | A PDF of 5.9 MB became | What happened |
| --- | --- | --- |
| qpdf saves the photos again (`--optimize-images`) | 0.86 MB | A photo keeps all its pixels, so it stops there. "Shrink" from 0.2 does this |
| PDFium puts other photos into the pages | 1.08 MB | It missed a photo that is used on two pages, and one inside a group |
| **qpdf replaces the stored photo** | **0.33 MB** | It found all of them. The text pages stayed the same, dot for dot |

**So Quintray asks qpdf for a list of everything in the PDF, makes the photos smaller with ImageMagick, and gives qpdf a list of changes** (`--update-from-json`). qpdf writes the new file. After that, PDFium draws every page of both files and compares them.

- **Pictures that are left alone**: ink colours, palettes, black and white, pictures with a colour that stands for a hole, and packing that qpdf cannot open. A JPG in their place could look different. The person is told how many there are.
- **The see-through part of a picture stays as it is.** It is a grey picture of its own, and it may have another size than the colours.
- **A page never becomes a picture.** Some programs do that to reach any size. The words could not be selected or searched after it.
- **Eleven steps, from 300 to 72 dots for each inch.** A search tries three or four of them, and each is a whole PDF that is weighed. The size is never estimated.
