# 14. PDFium lives in a program of its own

Quintray needs PDFium to draw pages, to read their text and to check every PDF. It is a library in C++ and not a program. The usual way is to load it into Quintray itself.

A PDF can come from anywhere, and a library that reads complicated files has mistakes that such a file can hit. In our own process, a crash would take the window, the queue and all other jobs with it. A `Result` or `catch_unwind` cannot catch that, because the memory itself may be broken.

**So there is `quintray-pages.exe`.** It is ours, it is small, and it is the only one that loads `pdfium.dll`. Quintray starts it like every other engine: a list of arguments, below-normal priority, inside the job object, with a cancel and a watch for hanging. It opens the file for reading only and answers with one line of JSON for each page. If it crashes, the job ends with "This file is damaged".

- The price is about 30 ms for each start. A job with a hundred pages starts it once or a few times, not a hundred times.
- The build has no JavaScript and no XFA forms, so a PDF cannot run a script.
- `pdfium-render` crashes at the first page when its feature `thread_safe` is off. It stays on, although we use one thread.
- Its text function `all()` finds nothing on a page that is stored on its side. We read letter by letter instead, and a test keeps it that way.
- It does not know the newer protection (AES-256) and cannot say what the owner allows there. We ask qpdf.

**The writer is never the judge.** qpdf writes pages and PDFium draws them. A page of the new file must have the same size, the same letters and the same look as the page it came from. For the look both are drawn small and mixed down to 32 x 32 colours. That finds a missing picture, a wrong colour, a wrong turn or a lost line, and it does not mind that the edge of a letter differs a little after a turn.

PDFium reads a page from its top to its bottom. After a turn the same lines come in another order, so for a turned page only the letters are counted, and the sketch says where they stand.
