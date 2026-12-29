# 9. The page can only call Quintray's own commands

Decided on 30 December 2026.

**Context.** The page needs dialogs, the clipboard, Explorer and news from the queue. Tauri has a plugin with a JavaScript part for each of these, and events for the news.

**Decision.** The page gets no permission at all, not even for events. It calls 14 commands that are written in `src-tauri/src/commands.rs`. The plugins for dialogs and for Explorer are used from Rust only. News goes through two channels that the page hands over when it starts. The types of all messages are written in Rust, and a test writes them down in TypeScript.

**Alternatives.** The JavaScript parts of the plugins need less code, but then the page may open any path and any file in another program. Events work too, but Tauri's own guide recommends channels when the order matters, and anybody in the page could send an event.

**Result.** Whoever wants to know what the page can do reads one file. A file name that tries to be more than a name can at most reach a command that treats it as a path.

**Cost.** Each new wish of the page needs a command. That is about ten lines.
