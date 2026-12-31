# 24. What the index stores

A search has to show the sentence that was found. It can read the file again, or keep the text.

**The index keeps the text, not encrypted, in `search.db` in Quintray's data folder.** The user agreed to this on 31 December 2026 (question 6 of the plan).

- **Why the text and not only the words:** a PDF takes about a second to read, and a file on a USB stick may be gone. With the text, the results are there at once.
- **Why not encrypted:** Quintray would have to keep the key on the same PC. Whoever can open the Windows account can read the key, and the files themselves too. It would look safe and not be safer.
- **A file of its own, apart from the history.** Nothing in it is worth saving. If it is damaged, or from another version of Quintray, it is thrown away and made again.
- **"Forget everything" deletes the file itself.** SQLite is also told to overwrite what is removed (`secure_delete`), so that the text of a removed folder does not stay behind in empty places.
- **The list of folders stands elsewhere,** in `folders.json`. Otherwise a damaged index would lose what the person has chosen.
