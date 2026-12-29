# 3. Engines read a file that Quintray has opened

Decided on 29 December 2026.

**Context.** File names are untrusted input. ImageMagick gives `%d`, `[0]`, `@` and `:` in a name a meaning, and FFmpeg does so with `%d` and `:`. The original must never be changed.

**Decision.** Quintray opens the input for reading only and hands the open file to the engine as its standard input. The engine never sees the name. FFmpeg reads it as `fd:`, which can still jump to any place in the file.

**Alternatives.** Passing the path with a safe prefix (`file:`) works for FFmpeg, but ImageMagick has no such prefix. A copy with a simple name would double the disk use of every video.

**Result.** Windows refuses a write through that handle, and a test proves it. Names with quotes, Bangla, emoji and more than 260 characters need no special care.

**Cost.** ImageMagick reads its whole input into memory first. For pictures that is fine.
