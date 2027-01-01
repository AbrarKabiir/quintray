# 27. When a file counts as changed, and when as gone

The index has to say what the folders say. Reading everything each time would take minutes and warm the PC.

**First size and time, then the hash, and only then the words.** With 1,000 files where nothing has changed, no file is opened.

- **The time is kept as Windows keeps it,** ten million steps in a second. With whole seconds, two changes in one second would look like one.
- **A file is gone only if its folder was read and it was not in it.** A USB stick that was pulled out, or a folder that did not open, says nothing about the files in it. Their words stay and can still be found.
- **A moved file is read again under its new name.** For photos that would take long, so there the words are taken from the copy with the same hash.
- **A folder inside another one has an entry of its own** and its own answer about photos. Each file belongs to the nearest one, so nothing is found twice.
- **Files with a problem are written down too,** with the reason. Otherwise each of them would be opened again every time. Only a file that another program holds is tried again.
- **Links are not followed.** They can lead in a circle or out of the folder that was chosen.
- **A file that exists only in the cloud is not opened,** because Windows would fetch it.
- **Removing a folder packs the index anew.** SQLite only writes down that words have gone. A test looks through the bytes of the file for them.
- **At most 200,000 files in a folder.** More means that somebody has chosen a whole drive.
