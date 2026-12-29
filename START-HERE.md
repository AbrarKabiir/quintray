# Start here

Claude Code does the downloads and installs. You approve its commands and click Yes when Windows asks.

1. Leave `quintray-starter.zip` in your Downloads folder. Make an empty folder `D:\dev` and open it in VS Code with the Claude Code extension.
2. Paste the setup prompt (prompt 0 in `docs/PROMPTS.md`, also in the plan document). Say yes to its plan.
3. Restart VS Code and open `D:\dev\quintray`.
4. Switch to Plan mode by clicking the mode name under the prompt box, and paste prompt 1. Answer its questions and approve the plan.
5. Use prompt 2 for every step after that.

Tools and caches go in `D:\dev\tools`. The Microsoft C++ Build Tools may still put some files on C:. Claude Code tells you how much before it installs them.

Open `design/preview.html` in a browser to see what you are building. It needs the internet once, for Three.js and the fonts. The app itself will not.

| File | What it is |
| --- | --- |
| `CLAUDE.md` | Rules Claude Code reads every session |
| `docs/SPEC.md` | What to build, in which order, and the checks it must pass |
| `docs/DESIGN.md` | How every screen looks, moves and speaks |
| `docs/PROMPTS.md` | The prompts, in the order you use them |
| `design/preview.html` | The clickable reference |
| `design/skies/` | The ten backgrounds, five for winter and five for summer |
| `design/sky-painter.html` | The page that painted them, if you want to change a colour |
