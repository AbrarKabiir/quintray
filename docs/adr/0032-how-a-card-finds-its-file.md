# 32. How a card finds its file

A card from a search result has a link to its page. Students tidy up: the file gets another folder, another name, or a new version.

**A card keeps the path, the place, the words that were asked for and the SHA-256 of the file.** The file is looked for in this order:

1. The old path, if the file there has the same content, or if the index does not know it.
2. Any searched file with the same content, whatever its name is. The card then keeps the new path.
3. The old path with other content. The page opens, and Quintray says that the file has changed.
4. A searched file with the same name, if there is exactly one.

Otherwise the page says that the file is gone. The card itself still works.

- **Content before path.** "lecture-04.pdf" is replaced by a new version, and the old one goes to a folder "old". The card belongs to the old one, because the page number does.
- **Only in searched folders.** Looking through the whole drive would take minutes, and nobody has asked for it.
- **Windows has numbers for files that stay the same when a file moves.** They change when a program saves a file by replacing it, and they are lost on the way to another drive. The hash is in the index anyway.
