# 11. WebView2 is told to talk to nobody, and one call of its own is accepted

Decided on 30 December 2026. The person who owns the project accepted the exception.

**Context.** Quintray makes no network call. WebView2, the part of Windows that draws the window, made several: it asked Microsoft for settings at each start and gave a number for this PC, it looked for a proxy, and it was ready to send a dump after a crash. Rules for the page cannot stop that.

**Decision.** Quintray starts the engine with its own orders (`src-tauri/src/browser.rs`): no name leads to an address, there is no proxy, nothing is fetched in the background, and crash dumps are not sent. It also answers every foreign address itself with "forbidden", through a documented event. That part does not depend on flags.

One call stays. The engine's sign-in library, `oneauth.dll`, sometimes connects to `substrate.office.com`. It uses the HTTP functions of Windows, so the orders do not reach it. It happened in 3 of 91 windows. The connection is encrypted, and we do not know what it says. The engine draws the window, so it knows the file names and small previews on the screen. Nothing suggests that they are in this call, and nothing proves that they are not.

**What was tried.** Switching off `msLazyLoadOneAuthInWebView` makes the call happen in every window, so a cure can be tested. These did not help: switching off `msEdgeOSAccountInfoSubstrate`, `msOneAuthWAM`, `msLoadOneAuthInBackground`, `msImplicitSignin` or `msIdentityCore`, and the switches `--allow-browser-signin=false`, `--disable-sync`, `--inprivate` and `--guest`.

**Alternatives.**

- *An own copy of the engine without the library.* It was silent in 6 of 6 windows. It adds about 850 MB, gets security updates only with a new Quintray, and the licence may forbid it. An old browser engine is a greater risk than this call.
- *A firewall rule from the installer.* It would also cut off every other program that uses WebView2.

**How it is checked.** `npm run test:offline` watches every connection while the window suite runs. It accepts a connection only if it comes from the WebView2 that Quintray started, that process has loaded `oneauth.dll`, and Windows knows the address as `substrate.office.com`. Anything else fails the run, FFmpeg going to the same address included.

**Cost.** Microsoft calls these flags unsupported, and WebView2 updates itself. So this test belongs to every release, and the list of failed cures is worth another look then. The README tells people about the call.
