# 2. Playwright drives the real window through WebView2

Decided on 29 December 2026.

**Context.** Two kinds of tests are needed: every screen in every state, and real files through the real program.

**Decision.** Screens run in the installed Edge with a stand-in for the core, because Edge and WebView2 are the same engine and states are easy to set up there. The real program is started with `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=...` and an own data folder, and Playwright connects to it.

**Alternatives.** `tauri-driver` needs a separate Edge driver of exactly the right version. A test-only feature inside the app would mean testing a program that nobody uses.

**Result.** The release build is tested exactly as it is shipped. It has no test code.

**Cost.** The window appears on the screen while these tests run, and they run one after the other. The debugging port only opens when the variable is set by the person who starts the program.
