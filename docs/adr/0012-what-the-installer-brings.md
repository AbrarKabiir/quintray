# 12. What the installer brings, and where it puts things

**Two installers.** Tauri builds both with NSIS, for one person and without administrator rights. The full one contains WebView2 for a PC that is never online. The small one fetches it, and only if it is missing.

**The program and the data are apart.** The installer uses `%LOCALAPPDATA%\Quintray`. The history and the settings were in the same folder until now. They have moved to `%LOCALAPPDATA%\app.quintray.desktop`, the folder that Tauri's uninstaller offers to delete. So an update never touches them, and a person who wants everything gone gets that.

**Nothing may be missing on a new PC.** Two programs worked here only because this PC has the tools of a programmer:

- `magick.exe` needs `vcomp140.dll` from Microsoft. It now lies beside it. Microsoft lists the file as one that programs may pass on, `scripts/get-engines.ps1` takes it from the build tools and checks the signature. The other choice was the whole Visual C++ installer from Microsoft, which needs administrator rights.
- `quintray.exe` needed `vcruntime140.dll`. It is now linked into the program, as Tauri does for the window.

`npm run release:check` reads the import table of every installed program and fails for each file that is neither beside it nor in every Windows.

**The command line comes along** as `quintray.exe`, and the window is `quintray-desktop.exe`. The installer does not change the PATH, because that is a setting of the person.

**Licences are collected by a script** of our own, `apps/desktop/scripts/licences.mjs`. It lists what is really inside, and stops the build for a licence that does not go with the GPL or has no text. `cargo about` does this for Rust, but would have been one more tool to install, and does not know the npm packages.

**Uninstalling leaves nothing** but the converted files, and the history and settings unless the person ticks the box. Tauri's uninstaller also keeps the folder in the registry for the next time. `installer.nsh` removes that. It deletes only files that it brought, by name, so a folder with other files in it is safe.

**Not signed.** A certificate costs money every year. Without one, Windows warns about an unknown publisher.
