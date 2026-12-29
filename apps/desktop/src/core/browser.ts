type Key = Pick<KeyboardEvent, 'key' | 'code' | 'ctrlKey' | 'altKey'>;

/** Loading the page again would forget the files in it. The others open parts of a browser. */
const ALONE = ['F3', 'F5', 'F7', 'BrowserBack', 'BrowserForward', 'BrowserRefresh'];
/** Find, find again, downloads, open, print, reload, save, source. By place, for any keyboard. */
const WITH_CTRL = ['KeyF', 'KeyG', 'KeyJ', 'KeyO', 'KeyP', 'KeyR', 'KeyS', 'KeyU'];
const WITH_ALT = ['ArrowLeft', 'ArrowRight'];

/** Does WebView2 do something with this key that only makes sense in a browser? */
export function isForBrowser({ key, code, ctrlKey, altKey }: Key): boolean {
  if (ALONE.includes(key)) return true;
  // AltGr counts as both on Windows, and types a letter.
  if (ctrlKey && !altKey) return WITH_CTRL.includes(code);
  return altKey && !ctrlKey && WITH_ALT.includes(code);
}

/** The window is a browser inside. The person should never notice. */
export function keepBrowserOut(): void {
  window.addEventListener('keydown', (event) => {
    if (isForBrowser(event)) event.preventDefault();
  });
  window.addEventListener('contextmenu', (event) => {
    // It has "Copy" and "Paste" here, and "Refresh" everywhere else.
    const isText = event.target instanceof HTMLInputElement || !getSelection()?.isCollapsed;
    if (!isText) event.preventDefault();
  });
}
