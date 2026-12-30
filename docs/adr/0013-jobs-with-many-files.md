# 13. A job may take many files and make many files

Until now a job was one file in and one file out, written down as a `Request`. Joining takes many files, and splitting makes many.

**The queue asks for a `Task`.** `Task` is a trait with three questions: which files go in, which lane the job belongs to, and do it. The queue, the cancel, the clean-up and the history know nothing else about the work. An `enum` with one case for each kind of work was the other choice. Then the queue would change with every new kind, and a test could not bring its own small task.

**Many new files are one new folder.** A job writes into `<name>.partial`, a folder now, and gives it its name when every file in it has passed. So the person never sees half of a split document, and one rename is all that can go wrong at the end. Renaming twenty files one after the other could stop at the tenth.

- A folder made by a job never has a folder inside. The clean-up deletes files one by one, never a tree, and only those that are younger than the job. If somebody has put a folder in there, it stays.
- Windows refuses to rename a folder while a program reads a file in it, and virus scanners read every new file. So the rename waits up to two seconds.
- When a split makes only one file, it is saved as a file and not as a folder with one file.

**The history has one new column**, `others`: how many files went in besides the first. An old history gets it at the first start, and version 0.1 can still use that file afterwards, because the column has a default.

**Two new lanes.** A scan reads several pages at once by itself, and Word must be alone. So each of the two has a lane with one worker. An idle lane is a sleeping thread and costs nothing.
