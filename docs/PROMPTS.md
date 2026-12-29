# Prompts for Claude Code

Use them in order. Start a new session for each release and for each review.

## 0. Set up this PC (once)

Open `D:\dev` in VS Code for this one. It is safe to run again: it skips what is already there.

```text
Set up this Windows x64 PC to build Quintray, a Tauri 2 app (Rust, React,
TypeScript). Do the downloads and installs yourself. I will only approve prompts.

Rules:
- The project goes in D:\dev\quintray. Tools and caches go in D:\dev\tools,
  beside it, so they never end up in git.
- Use C: only where an installer forces it, and tell me the size first.
- First list what is already installed and the free space on each drive. Look on
  D: too, because Git and Node.js may be there. Do not reinstall what works.
- Download only from official sources. Look up current install options in the
  official docs. Do not guess flags.
- Show me the whole plan once and wait for my yes. Then do all of it.

Do this:
1. Git and Node.js LTS.
2. Find the newest quintray-starter zip in my Downloads folder, unzip it to
   D:\dev\quintray, run git init and commit it. If that folder already has files
   in it, stop and ask. If Git has no name or email set, ask me for them.
3. Visual Studio Build Tools with "Desktop development with C++" (MSVC and a
   Windows SDK). If it is installed or installing, leave it where it is. If not,
   put its install, cache and shared folders under D:\dev\tools, because cache
   and shared can only be chosen on the first install.
4. Rust stable, MSVC toolchain, with RUSTUP_HOME and CARGO_HOME set as user
   variables under D:\dev\tools before installing.
5. The npm cache and PLAYWRIGHT_BROWSERS_PATH under D:\dev\tools.
6. WebView2 Runtime, only if it is missing.
7. The frontend-design plugin. If the claude command works in a terminal, run
   claude plugin install frontend-design@claude-plugins-official
   If it does not, tell me what to click after typing /plugins.

Add to my user PATH without removing anything from it.
Finish in a new shell: print the versions of git, node, npm, rustc and cargo, and
compile a small Rust hello-world to prove the C++ linker works. Report what was
installed, where, and the space used on C: and D:. Then tell me to restart VS
Code and open D:\dev\quintray. Do not create the app yet.
```

## 1. Start a release (Plan mode)

Change `0.1 Convert` to the release you are on.

```text
Read @CLAUDE.md, @docs/SPEC.md, @docs/DESIGN.md and @design/preview.html.
We are building release "0.1 Convert" only.

Do not write code yet. First:

1. Interview me in one round of at most 8 questions. Ask only where my answer
   would change the design, and give your recommended answer with each.
2. Name the three riskiest assumptions in the spec for this release, and the
   cheapest experiment that would settle each one.
3. Check the current official docs for every framework, crate and engine you
   plan to use. List what you checked. Do not rely on memory for APIs or
   versions, and tell me when you could not confirm something.
4. Write docs/PLAN-0.1.md as small steps. Each step ends with a command I can
   run that passes or fails. Step 1 puts the house and both seasons in a real
   Tauri window and measures them on this PC. Then build the conversion core,
   then every screen in DESIGN that this release needs, then join them. Every
   check in SPEC sections 5 and 6 that applies must appear in a step.

If the spec is wrong or too big, say so and propose the smaller version.
Wait for me to approve the plan.
```

## 2. Build one step

```text
Do the next unchecked step in docs/PLAN-0.1.md, and only that step.

Write the failing test first and show me it fails for the right reason. Then
write the least code that passes. Run every command under "Verify your work"
in CLAUDE.md and paste the real output. Tick the step, commit, and stop.
If the step needs a tool or engine I do not have, install it yourself, following
"This PC" in CLAUDE.md.

Finish with: what I should try by hand, and the one idea in this step an
interviewer is most likely to ask me about.
```

## 3. Try to break it (new session)

```text
You did not write this code. Your job is to make release 0.1 fail.

Read @docs/SPEC.md section 5, then attack the job queue, the verifiers and the
file handling. Try corrupt input, odd file names, a full disk, cancel at every
stage, two jobs with the same output name, and an engine that exits 0 but
writes a bad file.

For each real failure, add a failing test and show its output. Do not fix
anything yet. Rank what you found by harm to the user's files. If an attack
did not work, list it as tried.
```

## 4. Judge the interface (new session)

```text
Act as a strict design juror. Run the app, then take screenshots of every
screen and state in @docs/DESIGN.md at the sizes in SPEC section 6. Look at
each one.

Score it the way Awwwards weighs a site: design 40, usability 30, creativity
20, content 10. For every point lost, name the exact screen, what is wrong and
the smallest fix. Then use it in both seasons, by keyboard only, with Windows
reduced motion on, and with a failed file. Say where it stops feeling calm or
warm. Report frame rate and draw calls at rest, with the air moving, and with
the house moving.

Do not praise and do not change code. Rank the fixes, worst first.
```

## 5. Quiz me before I merge

```text
Quiz me on the code we just finished, one question at a time, as an
interviewer would: why this design, what breaks it, what the alternative was.
Do not give the answer until I have tried. At the end, list what I could not
explain and point me to the files to reread.
```

## 6. Release

```text
Prepare release 0.1.

- Run every check in SPEC sections 5 and 6 and give me a table of check, command and
  result. If one fails or was not run, say so and stop.
- Report the real numbers from this PC and how you measured them, including the
  ones that miss the target.
- Write the README: the problem, a screenshot, install steps, how verification
  works, the measured numbers, known limits.
- List every bundled engine with its version, licence and source link.
- Build the installer. Do not publish it or push a tag until I say so.
```

## When it goes wrong

```text
This fails: <paste the exact command and output>.

Reproduce it first. Then give me the most likely causes in order and the
evidence for each. Do not change code until one is proven. Add a regression
test, then fix the cause, not the symptom.
```

If two corrections in a row do not help, use `/clear` and write a new prompt that includes what you learned.
