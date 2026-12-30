# 15. qpdf for the pages, not Ghostscript

| | qpdf | Ghostscript | PDFium |
| --- | --- | --- | --- |
| Join, split, order, turn | Moves pages without touching what is on them | Draws every page again and writes a new file | Can copy pages, loses links and bookmarks |
| Shrink | Packs better, saves pictures again as JPG | Makes pictures smaller too, the best of the three | Cannot |
| Licence | Apache-2.0 | AGPL-3.0, or paid | BSD |

qpdf keeps text, links, fonts and forms exactly as they were, because it moves them and does not understand them. For "never damage the content" that is the best property a tool can have. Ghostscript shrinks better, but it rebuilds the page. Fonts and Bangla letters can suffer from that, and a mistake there is hard to see.

So shrinking in 0.2 is modest: a PDF full of photos gets much smaller, a PDF with only text hardly at all. If the result is not smaller, Quintray says so and saves nothing. "Fit into 10 MB" belongs to release 0.3 and may need more than qpdf.
