# 37. Crashes stay on this PC

When a program crashes, Windows Error Reporting can send a report to Microsoft. A part of the memory can be in it, and so a part of a document. The last run of the offline test saw it happen: a test makes `quintray-pages` crash on purpose, and Windows connected to Microsoft for it. Quintray makes no network call, but this one would be made because of Quintray.

| Way | What a trial with a crashing program showed |
| --- | --- |
| Leave it, and name it in the README | A damaged PDF that crashes an engine is the case where a report is likely |
| `WerSetFlags` | The report was made all the same |
| Put the programs on the list of exceptions in the registry | Not tried. It changes the settings of the PC, and the unpacked program has no installer |
| `SetErrorMode` with `SEM_NOGPFAULTERRORBOX` | No report and no entry in the event log, for a bad memory access and for `abort` |

**Every program of Quintray calls `SetErrorMode` first.** A process hands its mode to the processes that it starts, so all engines are covered too. A test reads the mode inside a started engine, and another one reads the first line of every `main`.

The price: a crash leaves no trace in the event log of Windows. Quintray notices by itself when an engine ends badly, and says so at the job. WebView2 has its own way to report, which was switched off already (ADR 11). Word, Excel and PowerPoint are started by Windows, not by Quintray, and keep their own settings.
