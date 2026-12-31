# 25. One small program reads many files

The search opens files that nobody has chosen one by one. Among a thousand files, one may be damaged or made to do harm.

**`quintray-pages` reads them all, text files too. It gets a list and starts once for many files.** Quintray's window never opens a file for the search.

Measured on this PC with 1,000 made-up files, release build:

| Kind | To read one, with the start of the program shared |
| --- | --- |
| Text, Markdown, code | 1 to 2 ms |
| Ten files that are no text, so almost only the start of the program | 88 ms together |

One start for each file would take more than a minute for 1,000 files.

- **If the program ends or hangs at a file,** that file is listed as damaged, and the program starts again with the next one. No other file is lost.
- **A limit for silence:** it says something after every page. After 60 seconds without a word, the file is given up. The older limit looks at how much a program works, and a file made to do harm keeps it busy for ever.
- **2 GB of memory at most, and low priority,** as for every PDF (ADR 14).
- **It gets the list through its standard input.** So a name is never part of a command, and the list can be as long as it wants.
- **The hash comes from Windows** (BCrypt, SHA-256). It uses the processor's own instructions, and Quintray needs no other library for it.
