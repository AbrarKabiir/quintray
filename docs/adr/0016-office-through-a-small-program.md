# 16. Office runs through a small program that is tied to it

Word, Excel and PowerPoint are asked to work through COM. Windows starts them, not Quintray. In my experiments:

- When Quintray ended, Word went on. Nobody could see it, and it kept its memory.
- Word took more than 40 seconds to leave after it was told to quit.
- PowerPoint exists only once. Asking for it gives the one that the person has open.
- Windows can hand a document that a person opens by hand to the hidden Office that Quintray caused to start.

**So there is `quintray-office.exe`.** It finds the process of the Office it caused to start: Excel and PowerPoint tell the number of their window, and Word gets a title that nobody else has. It puts that process into a job object of its own. Quintray ends the small program for a cancel, and Windows ends it when Quintray dies. Each time the last handle to the job object is closed, and Office ends with it.

The person's own documents come first:

- If PowerPoint is open, it is not used. The message asks to close it.
- As soon as the hidden Office shows a main window, somebody has opened a document in it. The tie is cut, and Office stays open.
- Before the end, the number of open documents is counted. If one is left, it is not ours, and Office is shown and not closed.
- Office only gets a copy of the file, read only, with macros switched off.

A second thread watches how much Office works. After 60 seconds of nothing it gives up, because then Office waits for an answer that nobody can give.

What I did not choose:

- **A PowerShell script.** No new code in Rust, but it cannot look after Word while it waits for Word.
- **COM in Quintray itself.** A question that Word shows to nobody would hang a thread of the app, and a thread cannot be ended from outside.

The price: one more program to ship. Everything is asked by name and not through the types of one version, so it should work from Office 2010 on, but it is tested only with the version on my PC. And between a double click on a document and its window there is a moment in which a cancel could still end Office. The document on the drive is not changed by that, and nothing has been typed yet.
