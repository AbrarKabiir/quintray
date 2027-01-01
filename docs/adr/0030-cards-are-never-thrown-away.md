# 30. Cards are never thrown away

The history and the index live in databases that Quintray may lose: a missing line in the history does no harm, and the index is made again from the files. Cards are different. Somebody wrote them, and the dates grew over months.

**Cards, answers and deadlines have a file of their own, `study.db`, with stricter rules than the other two.**

| | Index | Cards |
| --- | --- | --- |
| Damaged | Thrown away and made again | Kept under another name. The last copy takes its place, and the page says so |
| From an older Quintray | Thrown away and made again | Changed step by step, after a copy was made |
| From a newer Quintray | Thrown away and made again | Not touched. Quintray says that a newer version is needed |
| After a power cut | The last files may be missing | Everything that was saved is there (`synchronous = FULL`) |

- **Two copies.** `study.db.copy` is from the last day that Quintray was used, `study.db.from-0.5.0` from before an update. SQLite writes them itself (`VACUUM INTO`), so a copy is never half a change.
- **A deleted card stays for 30 days** and can be brought back. After that it is gone for good.
- **What this does not do:** the copies are on the same drive. If the drive dies, the cards are gone. The export to Anki's text format is the way to keep them elsewhere.
