# 16. Office runs through a small program that is tied to it

Word, Excel and PowerPoint are asked to work through COM. Windows starts them, not Quintray. In my experiments:

- When Quintray ended, Word went on. Nobody could see it, and it kept its memory.
- Word took more than 40 seconds to leave after it was told to quit.
- PowerPoint exists only once. Asking for it gives the one that the person has open.
- Windows can hand a document that a person opens by hand to the hidden Office that Quintray caused to start.

**So there is `quintray-office.exe`.** It finds the process of the Office it caused to start: Excel and PowerPoint tell the number of their window, and Word gets a title that nobody else has. It puts that process into a job object of its own. When the last handle to that job object is closed, Windows ends Office.

**It ends politely (step 13).** An Office that is simply killed asks a question at its next start: "Word failed to start correctly last time. Safe mode?" So for a cancel Quintray closes the input of the small program, which tidies up and leaves. The same happens when Quintray dies, because Windows then closes that input. For this the small program is outside the job object of the other engines (ADR 5), which would kill it at once. If it is not gone after 20 seconds, it is ended the hard way.

- Office gets 3 seconds to quit and is then ended.
- Every Office that is ended leaves notes about it in the registry and in the list of recent files. The small program removes them, but only those with the number of its own process or the name of its own file. All these files are named `quintray-office-` and six random letters.
- If the cancel comes while Office is starting, the new process is waited for and then ended. A Word that hangs in its start would block every later one.

The person's own documents come first:

- If PowerPoint is open, it is not used. The message asks to close it.
- As soon as the hidden Office shows a main window, somebody has opened a document in it. The tie is cut, and Office stays open.
- Before the end, the number of open documents is counted. If one is left, it is not ours, and Office is shown and not closed.
- Office only gets a copy of the file, read only. The macros are left out of the copy, and Office is told to run none.

A second thread watches how much Office works. After 60 seconds of nothing it gives up, because then Office waits for an answer that nobody can give.

What I did not choose:

- **A PowerShell script.** No new code in Rust, but it cannot look after Word while it waits for Word.
- **COM in Quintray itself.** A question that Word shows to nobody would hang a thread of the app, and a thread cannot be ended from outside.

The price: one more program to ship. Everything is asked by name and not through the types of one version, so it should work from Office 2010 on, but it is tested only with the version on my PC. And between a double click on a document and its window there is a moment in which a cancel could still end Office. The document on the drive is not changed by that, and nothing has been typed yet.
