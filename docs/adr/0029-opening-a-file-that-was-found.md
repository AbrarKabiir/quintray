# 29. Opening a file that was found

A click on a result shall open the file. In a folder with code there are files that Windows does not show but run: a double click on `tool.js` or `setup.bat` starts it.

| Way | For | Against |
| --- | --- | --- |
| Open everything | One rule | Somebody who searches for a word starts a program that came with a download |
| Name the kinds that run | Few surprises | The list is never complete. Every installed program can add a kind |
| Name the kinds that only show something, and show the folder for all others | Nothing unknown is ever started | Code opens with one click more |

**Quintray opens only the kinds that it knows as harmless: PDF, Word and PowerPoint without macros, text, Markdown, ZIP and pictures.** For everything else, the folder opens with the file selected, and the page says why.

- Code can be read without opening it, because the page of a result shows the lines around the place.
- The window may only ask for files in folders that the person has chosen. A path with `..` in it is refused, because it could lead out of such a folder.
