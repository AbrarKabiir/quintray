# What each step teaches

One idea per step: the one an interviewer is most likely to ask about, with the place in this repository where you can see it. Steps with no Rust explain a React or browser idea.

## 1a. Workspaces and crates

A crate is the unit Rust compiles: a library or a program. A workspace is a group of crates that share one `Cargo.lock` and one `target` folder.

Quintray has three: `quintray-core` (a library), `quintray-cli` (a program) and `quintray-desktop` (the window). The core does not list Tauri in its `Cargo.toml`, so code in it cannot use Tauri even by accident. The compiler guards the design, not a comment.

- See: `Cargo.toml` at the top, and the three `Cargo.toml` files it names.
- Likely question: "Why split a project into crates?" Boundaries the compiler enforces, code shared by two programs, and faster rebuilds, because only the crates that changed are compiled again.
- Follow-up: "What is the difference between a crate and a module?" Modules divide the inside of one crate. Crates are compiled and versioned separately.

## 1b. No Rust here: a spring instead of a timer

The house moves on springs. Each frame a spring gets a pull towards its target and a brake against its speed, and both are turned into a new speed and place. That is a small physics simulation, not an animation with a fixed length, so a new target in the middle of a movement never makes it jump.

What matters for this app is that it ends. When speed and distance are both smaller than a pixel, the spring is set to its target and says it is done. When every spring is done, no frame is drawn.

- See: `apps/desktop/src/scene/springs.ts`, and the test that pushes every spring and waits for it to rest.
- Likely question: "Why cap the time step?" After a pause the next frame may be 30 s late. One huge step would throw the spring far past its target, and it could grow without end.
- Follow-up: "Why build the shapes once and merge them?" Each mesh is one call to the graphics chip, and calls cost more than triangles. A room has over a hundred shapes and one call.

## 1c. The builder pattern

`WebviewWindowBuilder::new(...).title("Quintray").inner_size(1440.0, 860.0).build()?` sets up a window one choice at a time. Each method takes the builder by value and gives it back, so the calls chain. `build()` uses the builder up and returns the finished window or an error.

Rust has no default arguments and no overloading, so this is how you make something with many optional settings.

- See: `apps/desktop/src-tauri/src/lib.rs`.
- Likely question: "Why do the methods take `self` and not `&mut self`?" Taking `self` moves the builder. After `build()` it is gone, and the compiler refuses to use it a second time.
- Follow-up: "What does the `?` at the end do?" If `build()` returned an error, it returns that error from the current function. Otherwise it unwraps the value.

## 1d. No Rust here: measuring a page

`requestAnimationFrame` runs a function just before the next picture is shown, 60 times a second on this screen. The time between two calls is the real frame time. If a frame takes 38 ms, two pictures were missed.

Two habits made these numbers worth something. The release build was measured, because a debug build is slower in ways nobody will see. And nothing else ran at the same time, because the house shares one graphics chip with everything on the screen.

- See: `apps/desktop/tests/measure/scene.spec.ts` and `docs/MEASUREMENTS.md`.
- Likely question: "How do you keep an app from using power when nothing happens?" Do not run a loop that checks whether to draw. Ask for one frame when something changes, and ask again only while it is still moving.

## 2. `Result`, and an error that is a value

`Engines::version` returns `io::Result<String>`: either the version or the reason there is none. A missing `ffmpeg.exe` does not stop the program. It is a value that the caller has to look at, and later it becomes the "Missing engine" screen.

- See: `crates/core/src/engines.rs`. The line with `.output()?` hands the error on, and `ok_or_else` turns "nothing found" into an error with a sentence.
- Likely question: "When do you use `panic!` and when `Result`?" `Result` for anything that can go wrong in a correct program: a missing file, a full disk, bad input. `panic!` only for a bug in the program itself. This repository forbids `unwrap` and `expect` outside tests, and Clippy checks it.
- Follow-up: "What is an enum with data?" `Result` is one: `Ok(T)` or `Err(E)`. You cannot read the value without saying what happens in the other case.

## 3. Enums and `match` that must cover every case

`Format` is an enum with eighteen variants. `match self { Jpg => "JPG", ... }` has no default arm, so when someone adds a nineteenth format, the program does not compile until every `match` says what to do with it. In many languages that would be a bug found by a user.

- See: `crates/core/src/formats.rs`. `from_content` returns `Option<Format>`, because "I do not know this file" is a normal answer.
- Likely question: "What is a slice?" `&[u8]` is a pointer and a length: a view into bytes owned by someone else. `start.get(8..12)` returns `None` when the file is too short, where `start[8..12]` would panic.
- Follow-up: "What is a property test?" One that states a rule ("no bytes can make it crash") and lets `proptest` try hundreds of random inputs, then shrink a failing one to the smallest example.

## 4. Ownership and `Drop`: cleaning up without being asked

`Output` owns a half-made file. When it goes out of scope, Rust calls its `drop`, and the file is removed. That happens on every way out: an early `?`, a cancelled job, even a panic. Nobody has to remember it.

`finish(mut self)` takes the value itself, not a reference to it. After that call the `Output` is gone, so "save the same file twice" does not compile.

- See: `crates/core/src/output.rs`.
- Likely question: "What is RAII?" A resource belongs to a value, and the end of that value frees it. A `File` closes the same way, and a `MutexGuard` unlocks.
- Follow-up: "What does `unsafe` mean?" That the compiler cannot check a promise and the author makes it. `crates/core/src/sys.rs` calls Windows directly, and each block has a `SAFETY` comment with the promise. Everywhere else `unsafe` is an error.

## 5. Threads, channels and `Arc`

An engine writes to two pipes. If nobody empties one of them, it fills up and the engine waits for ever. So two threads read, and each sends what it reads through a channel to the one thread that decides.

The threads share no data. Each piece of text is moved into the channel, and after `send` the sender cannot use it any more. That is how Rust rules out a data race: a value is either moved, or shared for reading only, or behind a lock.

`Cancel` is the one shared thing. It is an `Arc<AtomicBool>`: `Arc` counts its owners across threads, and `AtomicBool` can be changed by several threads without a lock.

- See: `listen`, `forward` and `Cancel` in `crates/core/src/process.rs`.
- Likely question: "What are `Send` and `Sync`?" `Send` means a value may move to another thread. `Sync` means several threads may look at it at once. The compiler works both out by itself and refuses `thread::spawn` when they are missing.
- Follow-up: "What does `move` do in `thread::spawn(move || ...)`?" The new thread can outlive this function, so it must own what it uses.

## 6. Lifetimes

`struct Job<'a> { input: &'a Path, ... }` holds references, not copies. `'a` is a name for "as long as the things it points to". The compiler uses it to refuse a `Job` that outlives the path it points to. At run time a lifetime costs nothing, because it is only a check.

`Look::of` reads a file and gives back a `Look` that owns its data, so it needs no lifetime and can be kept as long as you like. The rule of thumb: borrow for the length of a call, own what you keep.

- See: `Job` in `crates/core/src/convert.rs` and `Look` in `crates/core/src/look.rs`.
- Likely question: "What does the borrow checker prevent?" Using memory after it is freed, and changing something while somebody else is reading it.
- Follow-up: "Why does `bytes.get(4..8)?` appear everywhere?" The bytes come from a stranger's file. `get` returns `None` when the file is too short, and `?` passes that on. An index in brackets would stop the program.

## 7. Iterators and closures

`media.streams.iter().filter(|s| s.kind == Sound).find(|s| s.is_default)` reads like a sentence and makes no list on the way. An iterator does nothing until something asks for the next item, and the compiler turns the whole chain into one loop. That is what "zero-cost abstraction" means.

The part between the bars is a closure: a function that can use the variables around it. `let mut add = |stream, how| parts.push(...)` borrows `parts`, so nobody else can touch `parts` while `add` is still in use.

- See: `plan` in `crates/core/src/media_plan.rs`.
- Likely question: "What is the difference between `iter`, `iter_mut` and `into_iter`?" They hand out shared references, changeable references, and the items themselves. The last one uses the collection up.
- Follow-up: "Why is the decision apart from the work?" This file starts no program and reads no file, so its tests run in a hundredth of a second and can try every mix of streams.

## 8. Traits: `From`, `Deserialize` and `derive`

A trait is a list of abilities that a type can have. `#[derive(Deserialize)]` lets serde write the code that turns ffprobe's JSON into our `ProbeOutput`. `impl From<ProbeStream> for Stream` says how one of ffprobe's streams becomes one of ours, and after that `.map(Stream::from)` does it for a whole list.

So the messy names of another program stay in one file. The rest of the core sees only `Stream`, where a turned video is `is_turned: true` and not a matrix of nine numbers.

- See: the `probe` part of `crates/core/src/media.rs`.
- Likely question: "Static or dynamic dispatch?" `impl FnMut(&str)` makes one copy of the function for each caller, which is fast. `&mut dyn FnMut(Stage)` is one function that looks up the right code at run time. Both are in this file.
- Follow-up: "What does `?` do with the error type?" It calls `From::from` on the error. That is why an `io::Error` becomes a `Problem` without a word of code at the place where it happens.

## 9. Changing something behind a shared reference

Five jobs share one `Engines`. The test of the graphics chip takes half a second and must run once. `Arc<OnceLock<Option<Chip>>>` does that: the first caller of `get_or_init` runs the test, others wait for it, and everybody gets the same answer.

`chip(&self)` takes a shared reference and still changes something. That is called interior mutability. The normal rule, "many readers or one writer", is not dropped. `OnceLock`, `Mutex` and `AtomicBool` keep it at run time.

- See: `Engines::chip` in `crates/core/src/engines.rs`.
- Likely question: "`Rc` or `Arc`?" Both count owners. `Arc` counts in a way that is safe across threads and costs a little more. The compiler refuses an `Rc` in another thread.
- Follow-up: "What is the difference between `RefCell` and `Mutex`?" Both check the rule at run time. `RefCell` is for one thread and panics when the rule is broken. `Mutex` is for many and waits.

## 10. `Mutex`, `Condvar` and why there is no `unlock`

`Mutex<List>` holds the list of jobs. The only way to the list is `lock()`, which returns a guard. When the guard goes out of scope, the lock opens. You cannot forget to unlock, and you cannot touch the list without the lock, because the data is inside it.

A `Condvar` is a bell. A worker with nothing to do calls `wait(guard)`: it gives the lock back and sleeps, both in one step. When a job arrives the bell rings, and the worker has the lock again. It then looks once more, in a loop, because another worker may have been faster.

- See: `Shared::next` in `crates/core/src/queue.rs`.
- Likely question: "How can this deadlock?" If `on_change` called the queue, it would wait for a lock that its own thread holds. The comment on `Queue::new` forbids that.
- Follow-up: "What happens when a thread panics while it holds the lock?" The mutex is poisoned, and `lock()` returns an error from then on. Here the list is always complete between two steps, so the code goes on with it.

## 11. Closures as parameters, and `FnOnce`

Every function of the history has to lock the database, do one thing and ignore a failure. `fn with<T>(&self, work: impl FnOnce(&mut Connection) -> Sql<T>) -> Option<T>` writes that down once, and each caller passes only the one thing. `T` is generic, so the same function returns a list of jobs or nothing at all.

The three closure traits differ in what the closure does with the things it caught. `Fn` only looks at them, `FnMut` changes them, and `FnOnce` may use them up, so it can run once. Asking for `FnOnce` accepts all three.

- See: `History::with` in `crates/core/src/history.rs`.
- Likely question: "How do you stop SQL injection?" The values never become part of the SQL text. `params![id, name]` sends them separately, so a file named `'); DROP TABLE jobs; --` is just a strange name.
- Follow-up: "How does the next start know that a run was killed, and is not still working?" Each run holds a file open that nobody else may open. Windows closes it when the program ends, whatever the reason. If the file can be opened, its owner is gone.

## 12. Enums that hold data, and the match that must be complete

The command line is one enum, `Command`, with a variant for each command. `Convert` carries its files and its format, `Formats` carries nothing. `clap` derives the parser from it, so the help text, the options and the types cannot drift apart.

- `match` on it has no `default`. When a fifth command is added, the program does not compile until every `match` handles it.
- A variant holds only what makes sense for it. There is no `Option<PathBuf>` that is "only set when converting".
- `State` in the queue works the same way. Only `Failed` has a reason, so nobody can read the reason of a job that went well.
- Likely question: "How does a Rust enum differ from an enum in C or Java?" It is a tagged union: a number that says which variant it is, and room for the largest one. `Option` and `Result` are ordinary enums of this kind.
- A bug worth telling: `quintray convert a.avi --to mp4` failed while every test passed. The command line passed the folder `.`, and FFmpeg runs in another folder, where `.` is somewhere else. The check noticed that the new file was empty, so nothing wrong was saved.

## 13. A type instead of a `bool`, and constants that belong to it

`before.is_same_as(&after, false)` compiled, but nobody can read what `false` means. It is now `before.is_same_as(&after, Allowed::LITTLE)`. `Allowed` is a small struct with private fields and three constants, so nobody can pass a number that was made up on the spot. The constants are computed by a `const fn` while the program compiles, and cost nothing when it runs.

- When GIFs needed limits of their own, the compiler listed every call that had to choose.
- `#[derive(Clone, Copy)]` means the struct is copied like a number. Without it, passing it on would move it, and the next use would not compile.
- Likely question: "When is a type `Copy`?" When a copy of its bytes is a complete and independent value. A `String` is not: two copies would own the same memory and free it twice. That is why `Copy` and `Drop` cannot be combined.
- How the check was tested: a stand-in sits between Quintray and the real engine and spoils the new file, then reports success. It found three holes. A MOV named `.mp4` passed. A WAV with rubbish in the middle passed, because any number is a sound. A valid video that showed only green passed, and some graphics chips really make those.

## 14. React: compare with what is shown, do not skip "the first time"

The house fades from one light to the next when the tool changes. On the first render there is nothing to fade from, so the effect had a flag: `if (first.current) { first.current = false; return; }`. That is a common pattern, and it was wrong. The 3D canvas starts a moment after the component is created. A click in that moment was "the first time", so it was skipped, and the evening light stayed on in the wrong room.

The effect now keeps the name of the light that is shown and returns only when the wanted light is the same. It does not matter any more how often it runs, or when.

- React runs effects twice in development (`StrictMode`) to show exactly this kind of mistake: an effect must give the same result however often it runs.
- Likely question: "What is the difference between a ref and state?" Changing state draws the component again. Changing a ref does not, so a ref suits things that the screen does not show, such as a DOM node or a timer.
- How it was found: a test compares each screen with a picture in the repository, and one picture was different in one run out of four. A flaky test is a report about something. Here it was a bug in the app, not in the test.

## 15. React: rows that are replaced, and a race that cannot happen

A row in the list is never changed. `hear()` returns a new list in which only the row with news is a new object. All the others are the same objects as before, and `memo(FileRow)` sees that with one comparison (`===`) and does not draw them again. With 500 files and four progress messages a second that is the difference between 1 row and 500.

- The logic (`files.ts`) is plain functions from a list to a list. They need no browser, so 22 of the tests run in milliseconds. The hook (`useConvert.ts`) only connects them to the outside.
- Likely question: "What is a race condition?" The result depends on which of two things comes first. My first plan was that Rust picks a number for each job and sends it back. Then "job 7 is done" could arrive before the window knew that 7 was its file. Now the window picks the number and sends it along, so there is no order that goes wrong. It is better to remove a race than to handle it.
- Three small ones between a person and the screen: the second half of a double click on "Convert" must not hit "Stop", which appears in the same place. Enter held down must not either. And a click meant for "Stop" must not clear the list when the work ends in that moment. Each has a test.
- The other side, in Rust: the list of formats exists once. `tests/same_formats.rs` compares the file the window uses with the enum in the core, and fails when they differ.

## 16. Browser events travel, and a `<dialog>` that knows its job

Enter in the Ctrl K box chose "Convert videos to MP4", and the conversion started at once, before anyone had looked at the list. One key press was used twice: a key event starts at the field and then travels up through its parents to `window` (it "bubbles"). The box handled it and closed. Then the panel's own listener on `window` saw the same event, found that nothing had the focus, and pressed the main button.

- The box calls `event.preventDefault()`, which marks the event as used. The panel now looks at `event.defaultPrevented`. `stopPropagation()` would work too, but it hides the event from everybody, also from code that only wants to count key presses.
- `<dialog>` with `showModal()` does what used to need a library: the rest of the page cannot be reached, Esc closes it, and `close()` gives the focus back to where it was.
- Likely question: "What is event delegation?" One listener on a parent handles events from many children, because events bubble. React does this for the whole app with one listener on the root.
- About tests: the picture tests passed although the header had a new button. I allowed 0.5% different pixels, and a button is less. A test that cannot fail tests nothing. With the limit at 100 pixels, one picture in three runs differed by a hair, and that was a real fault: the words in a select jumped by one pixel when the font arrived late. The app now waits for its fonts.

## 17. React: state goes up, and what is saved comes after what is shown

The season can be changed in the header, in the Settings and in the Ctrl K box. All three must agree, so none of them owns it. It lives in the closest parent they share (`App`, through `useSettings`), goes down as a value, and changes come up through one function. React calls this "lifting state up".

- A change counts at once and is written to disk behind it. If writing fails, the choice stays and the panel says that it only counts until the window closes. This is an "optimistic update": show the likely result, then correct it if the likely thing did not happen.
- Likely question: "Why not put everything into a global store?" Most state has one user. Then a store only makes it harder to see who changes what. Here two hooks in `App` are enough.
- `now` in `useSettings` is a ref with the newest settings. Two changes in the same moment would otherwise both start from the old object, and the second would undo the first.
- Dates: "Yesterday" is not "24 hours ago". The code compares midnights and rounds, because a day has 23 or 25 hours when the clocks change.
- `memo` compares properties with `===`. I passed a new arrow function to each row on every render, so all 500 rows were drawn again for each piece of news. `useCallback` keeps the function the same. A test counts the rows now: before 1000, after 2 (React draws twice in development).
- One test reads the table "Every screen" in `docs/DESIGN.md` and fails when a state in it has no picture in both seasons. Documents get old because nothing breaks when they are wrong. This one breaks.

## 18. Sound as a graph, and testing something you cannot see

The Web Audio API connects small parts: a source of noise, a filter that takes the high parts away, a gain that makes it louder or softer, the loudspeaker. The wind is 6 seconds of noise in a loop. Its strength changes on a second thread, which the browser runs for sound only, so a busy window never makes it stutter.

- A sound that ends in the middle of a wave makes a click, and so does a loop whose end does not fit its start. The first samples are blended with what follows the end.
- Quiet is not the same as off. A running audio context computes silence 48,000 times a second. When the wind has faded out, the context is suspended. A note wakes it for 2.5 seconds.
- `OfflineAudioContext` renders the same graph into memory, faster than real time and without a loudspeaker. So a test can measure what nobody listens to: how loud it gets, whether it jumps from one sample to the next, whether summer is lighter than winter.
- Likely question: "Why does my page not play sound at first?" Browsers start sound only after a click or a key. If sound was on last time, Quintray waits for the first touch.
- Every screen test now also fails when the page writes an error to the console. That found a promise that nobody handled: the context was closed while it was still starting.

## 19. React: identity, or what stays when the screen changes

Access is mostly about things that stay. Each tool has a component of its own, so React removed the whole panel and built a new one when the tool changed. Two things broke without anybody seeing it. The content should rise into place, but each new panel thought it was the first one of all. And the line for screen readers was new each time, while they read only changes inside a line that is already there.

The frame of the panel is now one component that never goes, and only the page in it is replaced.

- Likely question: "When does React keep a component and when does it make a new one?" It keeps it when the same type is at the same place with the same `key`. Otherwise the old one is unmounted, and its state and DOM nodes are gone. A new `key` is also the way to ask for a fresh start on purpose.
- Contrast is a formula, so it can be tested: brighter light + 0.05, divided by darker light + 0.05. The test takes a screenshot without the words and compares the colour of each word with every pixel behind it.
- `failIfMajorPerformanceCaveat` asks the browser for WebGL only if the graphics chip does the work. If the answer is no, or if the driver stops later, a picture of the house takes its place. `webglcontextlost` and `webglcontextrestored` are events like a click. The test causes them with an extension that was made for that.
- Text at 200% is the same as a window half as large. Under 860 pixels the page becomes one column, and the main button stays at the bottom with `position: sticky`. `scroll-padding` keeps the focused control from hiding under it.
- An error boundary is still a class in React. It catches errors while its children are drawn, so a broken scene ends the scene and not the app. It does not catch errors in event handlers or in promises.
- A rule kept me honest here. My check for the frame of a field failed, and I was about to delete it because the colour came from the preview. The check was right and the colour was wrong.

## 20. `Send`, `Sync` and a channel between threads

Seven worker threads report progress, and one page wants to hear it. The queue takes a function for this, and its type says more than a function's type does in most languages: `impl Fn(&Job) + Send + Sync + 'static`. `Send` means that a value may move to another thread. `Sync` means that several threads may use it at the same time through a reference. `'static` means that it borrows nothing that could end before the threads do.

Nobody writes `Send` or `Sync` for normal types. The compiler gives them to a type when all its parts have them. An `Rc` has neither, because it counts its owners without a lock. If my function had held one, the program would not compile. In C++ or Java that is a crash once a month.

- Inside the function there is only `sender.send(news)`. A channel (`std::sync::mpsc`) carries the news to one thread that owns the connection to the page. It gathers for 40 ms and sends only the last state of each job, so the page draws at most 25 times a second.
- Likely question: "Channel or `Mutex`?" A mutex when several threads look at the same state, as with the queue's list. A channel when a value changes hands and the sender has no more interest in it.
- The end is part of the design too: when the queue is dropped, the last `Sender` goes, `recv()` returns an error, and the thread ends by itself. There is no flag to forget.
- `impl From<&State> for JobState` turns a value of the core into a message for the page. The `match` in it has no `_`, so a new state in the core cannot be forgotten here.
- Commands run side by side. A quick "Stop" could overtake "Convert", stop nothing, and the job would run anyway. In TypeScript each command about jobs now waits for the one before: `last.then(work, work)`.
- Test the real thing: with a stand-in, 159 screen tests passed. The first real window still showed that a drag is something else than an event called "dropped". The test now makes a true Windows drag, answers Windows' own dialogs, and asks Explorer which file it has marked.

## 21. React and a 3D scene: two clocks

React draws when state changes. A 3D scene draws 60 times a second while something moves. If each frame went through React state, all components would be compared 60 times a second for nothing. So the two have different jobs here.

React decides *what* is on the belt: `belt(rows)` turns the list of files into cards, a plain function from data to data. The scene decides *where* each card is at this moment. Its positions live in springs outside of React, and `useFrame` writes them straight into the 3D objects. An effect connects the two: when the list of cards changes, it moves the goals of the springs and asks for one frame. Each frame asks for the next only while a spring still moves.

- With `frameloop="demand"` the canvas draws nothing unless it is asked. The test counts frames: while a video is converted, the list in the panel changes several times a second, and the house and the snow draw 0 frames.
- For that, `useBelt` has to return the *same* array while nothing on the belt has changed. A new array with equal cards would start the effect again with each percent. In JavaScript `[1] === [1]` is false, because objects are compared by identity.
- Likely question: "When do you use a ref and not state?" For values that change without a new render: timers, DOM nodes, and here everything that moves.
- The test does not compare pictures. The scene reports which cards it has drawn, with label, colour and place, and the test reads that. A picture says that something is different. A value says what.

## 22. `Drop`, and why it is not enough

In Rust a value cleans up after itself. When a `Queue` goes out of scope, its `drop` runs, stops the engines and waits for the worker threads. When a `Session` goes, its scratch folder is removed. This is called RAII, and it replaces both the garbage collector and the `finally` block for most things: files, locks and child processes are let go at a known moment, also when a function returns early or panics.

It has one hole. When the program ends with `std::process::exit`, the operating system takes the memory back and no `drop` runs. Tauri ends like that. All tests of the queue passed, and in the real window the clean-up would never have happened. So the queue has a normal method `stop(&self)`, the window calls it at the last event before the end, and `drop` calls the same method.

- `stop` takes `&self`, not `self`, because several parts of the program share the queue. To empty the list of workers through a shared reference, the list is in a `Mutex`. This is called interior mutability: the borrow is checked while the program runs and not by the compiler. `stop` can run twice, since the second time finds an empty list.
- Likely question: "Is `Drop` guaranteed to run?" No. Not at `process::exit`, not at `mem::forget`, not when the power goes. So the *next* start has to be able to clean up too. A lock file that Windows closes with the process tells which session has died, and its `.partial` files are removed.
- The engines sit in a Windows job object with "kill on close". That is an RAII idea of the operating system: when the last handle goes, for any reason, so do the engines. The test kills Quintray in the middle of a video and looks.
- A window that asks "Stop them?" must not depend on the page that asks. If the page is stuck, closing the window a second time ends the program.
- A second copy finds a named mutex of the first one, sends it a message and ends. The name contains the data folder, because two copies that share no data do not disturb each other.

## 23. Release builds, and measuring before changing

`cargo build` and `cargo build --release` make two very different programs from the same code. The first one is quick to build, keeps every function call and checks each addition for overflow. The second one puts small functions into their callers, removes checks it can prove to be needless, and with `lto = "thin"` does so across crates too. "Zero-cost abstractions" is a promise about the second one: an iterator chain becomes the same machine code as a loop. So a number from a debug build says nothing about speed. `npm run measure` always builds a release.

The measurements found two things that no test had seen. A minimised window went on snowing, because WebView2 does not notice that it is minimised. And a video of 10 seconds took longer with the house on.

- Likely question: "How do you make something faster?" Measure, change one thing, measure again. My first explanation for the slow video was the shadow picture. Switching off one part after the other showed that a frame without any pixel already costs a quarter of the speed. What counts is how long the house moves, not how it looks.
- Compare in turns. All runs with the scene and then all runs without it would also compare a cold PC with a warm one. The order is still, moving, still, still, moving, moving, still, the first run is not counted, and the middle value of each three is used. An average would let one bad run decide.
- A spring never arrives. It gets closer by the same share in each moment, so somebody has to say when it is over. The old limit was a speed. The new one asks how far the speed would still carry it, and compares that with a third of a pixel.
- `AsRef` in `let page: &Webview = page.as_ref()` is a cheap view of one type as another. The type on the left picks which view, because one type can offer several.
- A test on a real PC shares it with a person. Some runs failed because somebody moved the mouse over the window. The test now watches for that and starts again, so a disturbance costs time but never changes a result.

## 24. `unsafe`, and talking to Windows

The browser engine is a Windows component written in C++. The compiler cannot look inside it, so every call to it is `unsafe`. The word does not mean "dangerous code". It means "here I promise what the compiler cannot check". The promise is written down as a `// SAFETY:` comment: the strings live until the call returns, the call is made on the thread of the window, the engine keeps the callback alive. All of it sits in one file, `browser.rs`, behind two ordinary safe functions. The rest of the program cannot do anything wrong with them.

- Likely question: "What can `unsafe` do that safe Rust cannot?" Five things: follow a raw pointer, call an `unsafe` function, use a mutable `static`, implement an `unsafe` trait and read a field of a `union`. The borrow checker stays on inside the block.
- Windows components use COM. An object counts who uses it, and the `windows` crate turns that into ordinary Rust: `clone()` adds one, `drop` takes one away. `page.cast::<ICoreWebView2_22>()?` asks at run time whether the object also has a newer set of functions, and an old engine answers with an error, not with a crash.
- COM has to be started on each thread that uses it. The first version forgot that, compiled without a warning and stopped at the first start with "CoInitialize has not been called". An API can have rules that no type expresses.
- The engine answers through a callback. An `mpsc` channel turns that into a value to wait for: the callback sends, the function receives. The wait has to go on handling window messages, because the answer itself arrives as one.
- Trust a measurement, not a list of settings. The first order to the engine was spelled as in most guides, `~NOTFOUND`, and today's engine silently takes that for the name of a computer. Only its log showed it.

## 25. Error types, and turning one into another

`Result<T, E>` makes an error an ordinary value with a type. Each layer has its own: the `windows` crate answers with `windows::core::Error`, the standard library with `io::Error`, and Quintray with `Problem`, which is what a person reads. `map_err` and the `From` trait turn one into the next, and `?` calls `From` by itself.

A conversion that compiles can still lose something. When the output folder was deleted during a job, the message was "os error -2147024893". Windows packs its error number 3 into a larger one, `0x80070003`. The ready-made `From` copied the large number, so the standard library did not know it, `kind()` said "something else", and the code that recognises a missing folder never ran. The function `as_io` takes the packing off, and three messages became right at once.

- Likely question: "What does `?` do?" It returns early with the error, after `From::from`. So a function can use several libraries and have one error type.
- The bug was found by an attack and not by reading. The test deletes the folder at the worst moment and then checks the sentence, not only that there was an error.
- `Mutex::try_lock` answers at once instead of waiting. A double click on "Choose files" had opened two dialogs. Now the second call finds the lock taken and leaves. The guard is named `_only_one`, because a plain `_` would drop it immediately and lock nothing.
- `Cell` changes a value through a shared reference, without a lock, in one thread. The crash handler must be a `Fn`, which may not change what it has captured, and still it has to remember when the last crash was.
- A crash is a state like any other. The page runs in a process of its own, so the program survives it, loads the page again and says what happened. If it crashes twice in ten seconds, loading again would go on for ever, so the program stops its work, says so and ends.

## 26. Focus, and testing without a mouse

Exactly one element of a page has the focus, and the keyboard talks to that one. When React removes it, for example because a row is gone, the browser gives the focus to `body`. The next Tab then starts at the top of the page. For somebody who does not use a mouse, that is like the pointer jumping into a corner after each click. `useKeepFocus` notices it and moves the focus to the nearest control that is left.

- `document.activeElement` tells where the focus is. The test reads it after every change and asks for the ring around it too. A focus that nobody can see is lost as well.
- In the menu, Tab stops at each room and the arrow keys work as well. Many toolbars stop once for the whole group: only one button has `tabIndex={0}` and the others `-1`, which is called a roving tabindex. For five buttons the simple way is easier to understand, and nothing is hidden from Tab.
- Likely question: "What is the difference between `:focus` and `:focus-visible`?" `:focus` is also true after a mouse click. `:focus-visible` is true when the browser thinks that the ring helps, which means mostly after a key.
- `prefers-reduced-motion` is a setting of Windows that a page can read in CSS and in JavaScript. It can change while the app is open. So the code listens to it and does not only ask at the start.
- My first version of the test failed, and the app was right: nobody had pressed Tab yet, so there was no focus to lose. A failing test is a question, not a verdict.

## 27. Linking, and what a program needs to start

A Rust program is one file, but it is not alone. Crates are linked *statically*: their machine code is copied into the `.exe`. Libraries of the operating system are linked *dynamically*: the file only has a list with names such as `KERNEL32.dll`, and Windows looks for them when the program starts. If one is missing, the program does not start at all, and no line of its code runs.

That is why "it works on my PC" is not a test. The command line program needed `VCRUNTIME140.dll` and ImageMagick needed `VCOMP140.dll`. Both came to this PC with the build tools. A normal PC does not have them, so every picture would have failed for the people who install Quintray. The release check now reads the list out of every program in the installer.

- Likely question: "What is a build script?" `build.rs` is a small Rust program that Cargo runs before it compiles the crate. It talks to Cargo by printing lines. `cargo:rustc-link-arg=...` gives an order to the linker. Ours is three lines and calls a crate that knows which orders put the Visual C++ runtime into the file.
- `[dependencies]`, `[dev-dependencies]` and `[build-dependencies]` are three separate worlds. Only the first one ends up in the program. The licence script asks `cargo metadata` for exactly these, so a tool for tests is not listed as part of Quintray.
- `std::env::current_exe()` finds the engines beside the program, wherever it was installed. The folder that the program was *started from* is something else and can be anywhere.
- Static or dynamic? Static is simpler to give away. Dynamic saves space and gets security updates from the system. For a small runtime of Microsoft the first counts more, for WebView2 the second.
- A sentence for one file, "Your file is ready.", needs its own arm in the `match`. `(_, 1)` after `(1, 1)` means "one file, but not ready": arms are tried from top to bottom.

# Release 0.2

## 1. The line that letters stand on

Letters stand on an invisible line, the *baseline*. "Quintray" and "Good evening" were centred in the header, each in its own box. But a large letter has more room below its baseline than a small one. So two centred boxes of different size have their baselines at different heights, here 5.4 pixels apart. `align-items: baseline` lines up the letters and not the boxes.

- The two words got a box of their own. The buttons beside them are still centred, because a button is a shape and not a line of text.
- How does a test find the baseline? No function of the browser tells it. But an empty `inline-block` stands exactly on it. The test puts one into each word, asks where its lower edge is, and takes it out again.
- Likely question: "How do you change a design when 52 reference pictures say that it must not change?" Take the pictures again, but do not trust that. A script covered the greeting and counted what else was different: at most 10 pixels of over a million. So nothing else moved.

## 2. An `enum` that nobody can forget

`Engine` is an `enum`: a value is exactly one of the engines in the list. Two joined the list, qpdf and Tesseract. The compiler then refused to build until every `match` said what to do with them. It checks that a `match` covers all cases, which is called *exhaustive*. With a text such as `"qpdf"` or a number instead of an enum, the forgotten place would show itself at the person's PC.

- Likely question: "Why no `_ =>` arm at the end?" It means "everything else" and makes the compiler silent. Inside our own crate that is a loss. For an enum of another crate marked `#[non_exhaustive]` it is required, because that crate may add cases later.
- The fixtures are tested before anything else uses them. "This PDF needs a password" is a claim, and qpdf answers it with an exit code. A test that uses a wrong fixture proves nothing.
- The PDF library crashed at the first page. The first idea, a wrong version of PDFium, was wrong too: the version it was made for crashed in the same way. The reason was a *feature* that I had switched off. Features are parts of a crate that Cargo leaves out unless you ask for them, and few people test a crate without its default ones.
- Every download is compared with a SHA-256 that stands in the script. If one byte is different, the script stops. It protects against a broken download and against a file that somebody has replaced.

## 3. A `trait`, so that the queue need not know the work

The queue could only do one thing: turn one file into another. Now it holds `Arc<dyn Task>`. `Task` is a *trait*, a list of functions that a type promises to have. `dyn` means that the queue finds out while the program runs whose `run` it has to call. A job that joins PDFs and a job that converts a photo stand in the same list, although they are different types.

- Likely question: "What is the difference between `fn add<T: Task>(..)` and `Vec<Arc<dyn Task>>`?" The first is *static*: the compiler writes one copy of the function for each type, and the call is direct. The second is *dynamic*: one copy, and a small table of addresses (a *vtable*) travels with the pointer. A list of mixed types needs the second. `add` uses the first at the door, because one batch has one type, and the list behind it uses the second.
- Why `Arc` and not `Box`? A worker takes the task with it and works for minutes, and meanwhile the list still shows it. Both own it. `Box` has one owner.
- `Task: Debug + Send + Sync` are promises about the promise: every task can be printed and may be used from several threads. Without `Send + Sync` the compiler would refuse to give it to a worker.
- The test brings a task of its own that is ten lines long and copies three files. So the test is about the queue and not about PDFs.
- An old database gets its new column with `ALTER TABLE ... DEFAULT 0`. The test writes a database word for word as version 0.1 did, and opens it three times. A change to stored data that is tried only on new data is not tested.

## 4. A wall between our memory and a stranger's file

Safe Rust promises that no pointer is wrong. PDFium is C++ and promises nothing. The place where the two meet is called FFI, *foreign function interface*, and there the promise of Rust ends. If a strange PDF makes PDFium write to a wrong address, the whole process is broken, and no `Result` comes back. So PDFium has a process of its own, and Windows is the wall. When it falls, Quintray sees an exit code and says "This file is damaged".

- Likely question: "Why not `catch_unwind`?" It catches a *panic*, which is Rust stopping itself in an orderly way. A wrong memory access is not a panic. Windows ends the process on the spot.
- The two programs talk in lines of JSON. Both sides use the same `enum Line` from the same crate, with `#[derive(Serialize, Deserialize)]`. If I change it, both change, and a wrong guess about the format cannot happen.
- `temporary value dropped while borrowed` was the compiler's word for a real mistake of mine: `text.chars().iter()` made a list, borrowed from it, and threw the list away at the end of the line. In C++ this compiles and sometimes works. The cure is a name: `let letters = text.chars();` keeps the list alive.
- How do you compare two pages? Not byte by byte, because the same page can be written in many ways. By what a person would notice: size, letters, look. My first version also compared the order of the letters and refused a page that was only turned.

## 5. Who has the file, and until when

The page numbers go to qpdf in a small file, because Windows limits a command line to 32,767 letters. My first version wrote the file, kept it open, and started qpdf. qpdf could not open it, and said "an output file name is required". It had taken the name of the list for the name of a PDF. The message was about something else, because qpdf did not know what had gone wrong.

- In Rust the owner decides how long something lives. `NamedTempFile` owns two things: the open file and its name on the disk. `into_temp_path()` takes `self`, not `&self`. It uses up the old value, closes the file, and gives back a `TempPath` that owns only the name. When that one is dropped, at the end of the function, the file is deleted. After `into_temp_path` nobody can write to the closed file by mistake, because the variable is gone for the compiler too.
- Likely question: "What does it mean when a method takes `self`?" The value moves in and cannot be used afterwards. This is how a type shows a change of state: open, then closed. The compiler checks it. In most languages it is a line in the manual.
- `chunk_by` cuts a slice where two neighbours do not belong together. `[1, 2, 3, 7, 5, 6]` becomes `1-3`, `7`, `5-6` with one line of code and without an index that could be wrong by one.
- `Box<Problem>` inside `Problem::OneOfThem`: a type cannot contain itself, because then its size would have no end. A `Box` is a pointer, and a pointer has a size.
- A name in Windows may contain half a letter. `to_str()` returns `None` for it, and the person reads what to do. `to_string_lossy()` would have put another letter there, and qpdf would have looked for a file that does not exist.

## 6. Refusing to report a success

"Make this PDF smaller" can end with a file that is not smaller. The engine calls that a success: it ran and wrote a good file. For the person it is a useless copy. So the job measures the result, and if less than 3 % was saved, it returns `Err(Problem::NotSmaller)`. The new file is not kept, and the message says that the PDF is already as small as Quintray can make it.

- Who deletes the half-made file? Nobody writes that line. `Output` implements `Drop`, and Rust calls `drop` when a value goes out of scope, on *every* way out: after `return Err(..)`, after `?`, even after a panic. Only `finish()` turns the cleaning off. This pattern is called RAII, a guard.
- Likely question: "Why is `finish(self)` not simply part of `drop`?" `drop` cannot return an error, and renaming can fail. Work that can fail belongs in a method that returns a `Result`.
- `[OsString; 9]` is an array: its length is part of its type and it needs no memory from the heap. A `Vec` can grow. Here the number of arguments never changes, and the compiler counts them.
- The first test was wrong. It expected a scan to shrink that had already been packed as tightly as possible. The new test makes the kind of scan that a real scanner writes. The old case stayed as a test of its own, because "nothing to gain" is a result too.

## 7. Writing bytes to anything

`Writer<W: Write>` puts a PDF together. `W` can be a file, a `Vec<u8>` in memory or a network connection: everything that has the trait `Write`. The writer does not know which one it is, and the compiler makes a version for each type that is really used. So the same code can write to the drive in the app and into memory in a test.

- `BufWriter::new(file)` collects small pieces and gives them to Windows in blocks of 8 KB. Without it, every `write!` would be a call into the system. Likely question: "What is dangerous about it?" When it is dropped, it writes the rest, and an error at that moment is lost. So `finish()` calls `flush()?` and reports it.
- `finish(mut self)` takes the writer itself. After it nobody can add a page to a file that has its end already.
- A PDF is a list of numbered objects and, at the end, a table with the place of each one. That table has to be right to the byte. qpdf checks the finished file in the test, because my own code would believe my own table.
- A JPG goes into the PDF byte for byte. Only the parts that talk *about* the photo stay out: camera, date and place. Unpacking and packing it again would lose quality each time.
- The check compared the page with the photo and said "different, by 16 of 255". It was tempting to allow 20. A map of the differences showed the reason: only the edge of the photo was off, by half a pixel, because PDFium fills every pixel that a picture touches. Now the expected page is drawn by the same rule, and the limit is still 12.

## 8. A closure that reports back

`draw(.., &mut |n| { .. on_stage(..) })` gets a *closure*: a small function that may use the variables around it. PDFium draws one page after the other, and after each one the closure turns "3 pages are ready" into "the whole job is at 47 %". `draw` knows nothing about the job, and the job knows nothing about lines of JSON.

- Likely question: "What are `Fn`, `FnMut` and `FnOnce`?" They say what a closure does with what it has captured. `Fn` only reads it, so it can run in several threads at once. `FnMut` changes it, so there may be only one caller at a time. `FnOnce` uses it up and runs once. The compiler finds out which one fits.
- `&mut dyn FnMut(usize)` is a borrowed closure of unknown type. Every closure has its own type that cannot be written down. `dyn` hides it behind a pointer, and `draw` exists only once in the program.
- `File::create_new` fails when the file is there already. "Look first, then create" has a gap in between in which another program can create the same name. Asking Windows to do both in one step has no gap.
- A page of a poster can be two metres wide. At 300 dots for each inch that is hundreds of megabytes for one picture. The program limits a picture to 60 megapixels and draws coarser instead of failing.

## 9. Three pages at a time

Tesseract needs one core for a second or two on each page. So three pages are read at once. `side_by_side` starts three threads. Each takes the next number from a counter, reads that page and sends the result through a *channel*. The first thread listens, sorts the results into their places and shows the progress.

- Likely question: "What is `thread::scope` for?" A normal thread may live longer than the function that started it, so it must not borrow anything from it. A scoped thread is guaranteed to end inside the scope. So it may borrow `sheets` and `languages`, and no `Arc` and no copy is needed. The compiler checks it.
- `AtomicUsize::fetch_add` adds one and returns the old number, in a single step that no other thread can interrupt. With `n = n + 1` two threads could both read 4, and page 4 would be read twice.
- The loop `for (i, result) in heard` ends by itself when every sender is gone. That is why `drop(send)` stands before it. Without that line the first thread would hold a sender itself and wait for ever.
- A test pressed "cancel" after the last page was read, and the job still said "done": from there on no engine ran that would have noticed. Now the job asks once more before it saves.
- Tesseract gives every word a score. The mark `(?)` in the file is honest about it, and so is the sentence under the result: a word without a mark can be wrong too.

## 10. Words that nobody sees

A searchable scan is the old picture with invisible words in front of it. Each word needs its place, its size and its direction. But Tesseract read a page that had been turned until its lines were level. So every place has to be turned back, with the sine and cosine of the same angle.

- Likely question: "How do you test something invisible?" Not by comparing with my own formula, because then both could be wrong in the same way. The test asks PDFium where each word is, draws the page, and counts dark pixels there and just above it. The words must lie on the ink. It found a real mistake: a photo does not fill its page, and I had measured from the edge of the paper.
- `OnceLock` holds a value that is made at the first use and then never changes. PDFium can be loaded only once in a process, but the tests of one file run in several threads. `get_or_init` lets the first one load it, and the others wait and get the same one.
- A type for a rectangle: `Area { left, bottom, width, height }`. The first version passed `(f32, f32)` and a list of four numbers around. With names, "the width of the area" and "the width of the page" cannot be mixed up so easily. That was exactly the mistake.
- The font has no shapes at all. It only says which letter each number means. So one tiny font works for every language, and the file grows by a few kilobytes and not by a whole font for Bangla.

## 11. A question mark on `Option`

`microsoft(app)` asks the registry two things, and each answer can be missing. A `?` behind the call says: when there is nothing, leave the function now and return `None`. So the function reads like a list of conditions, and forgetting one is not possible: an `Option<PathBuf>` cannot be used as a path before somebody has looked inside.

- Likely question: "Is `?` only for errors?" No. In a function that returns `Result` it hands on the error, and in one that returns `Option` it hands on the `None`. The two cannot be mixed without saying how: `ok_or(..)` turns a missing value into an error.
- `(condition).then_some(path)` makes an `Option` out of a yes or no.
- Windows' registry functions are `unsafe`, because the compiler cannot check the length of the buffer that I hand over. They are called in one small function in `sys.rs`, which asks for the length first and returns a normal `Option<String>`. All other code is safe and cannot get it wrong.
- An entry can stay behind when a program is removed. So the answer counts only when the file is there too. Nothing is started to find out: starting Word takes seconds and could show a window.
- The checks take less time now. The tests that use Office mostly wait, so they run beside the others. A test that is in no list runs in the large group, so a new one cannot fall through the gap.
- With more going on at once, a test failed that had always passed: a cancelled scan left a file of ImageMagick behind. Now every run of ImageMagick gets a `TempDir` of its own. It is deleted in `Drop`, so also when the function is left early by a `?`.
- Another test measures that a glance at a PDF takes less than 1.5 seconds. It failed because the PC was busy. The limit stayed. The tests with a clock now run at the end, when nothing else does. My first idea, two groups that both keep the processor busy, made one test 18 times slower and saved almost nothing.

## 12. A thing that tidies up when it is dropped

Windows starts Word, not Quintray. So Word would go on when Quintray dies, and nobody could see it. A small program, `quintray-office.exe`, holds a `Tie`: a job object of Windows with that Word in it. When the last handle to the job object is closed, Windows ends everything inside.

- Likely question: "What is RAII?" A value owns something, such as a handle, and gives it back in `Drop`. In Rust the compiler decides where a value ends, so nobody can forget it: not at an early `?`, and not at a panic. Here it reaches one step further. When the program itself is killed, no `Drop` runs, but Windows closes all of its handles. That is why the tie is a handle and not a line of code at the end.
- `OwnedHandle` closes its handle, and `BorrowedHandle<'a>` only looks at one. The lifetime `'a` stops me from using it after the owner is gone.
- COM asks an object by name: "do you have `ExportAsFixedFormat`, and with which number?" The arguments go as a list of `VARIANT`, a box that can hold a number, a text or another object. All of this `unsafe` code is in one file, `com.rs`, behind a type with safe functions.
- Office gets a copy of the file. In it, pictures that lie on a server point to nothing. Office would fetch them without asking, and the server would learn who opened the document and when.
- Two findings of the first run. PowerPoint does not tell the number of its window, but there is only ever one PowerPoint, so its number is easy to find. And LibreOffice ends at once with code 81 on its first start. That means "start me again".

## 13. A function that never returns

`Ours::leave` ends the small program. Its type is `-> !`, "never". The compiler knows then that nothing comes after a call to it. So a thread can end in `ours.leave(STOPPED);` whatever type it should return, because `!` fits everywhere.

- Likely question: "What does `Arc<(Mutex<T>, Condvar)>` do, and why not a loop that looks again and again?" The thread that listens for a cancel may have to wait until Office has a process. With a `Condvar` it sleeps, and the other thread wakes it when the state changes. `wait` stands inside a `while`, which checks the state again after each wake-up, because a thread can wake without a reason. While it sleeps, `wait` gives the lock back, or the other thread could never change the state.
- `enum State { None, Starting, Runs(Arc<Tie>) }` has no value for "runs, but nobody knows which process". With an `Option` and a `bool`, one of the four combinations would make no sense.
- `eprintln!` panics when nobody reads the other end. After Quintray was killed, the small program wrote its last message, panicked, and did not tidy up. Now the message is written with `writeln!`, and an error there is ignored on purpose.
- The macro test first proves that its file is dangerous: opened in the normal way, the macro writes a file. Only then it converts the same file and looks that nothing was written. Without the first half the test would also pass with a broken macro. And it did find something: Quintray had renamed a `.docm` file to `.docx`, and Word refused it. Now the macros are left out of the copy, so there is nothing that could run.

## 14. An enum that carries the reason

The report has a list of pages to look at: `Vec<(usize, Why)>`. `Why` is either `WordsMissing(19, [...])` or `LooksDifferent`. The number and the words exist only in the first case, and nobody can ask for them in the second one.

- Likely question: "How is a Rust enum different from one in Java or C?" Each variant can hold its own data, and `match` must handle all of them. When I add a third reason, every place that has to show it stops compiling until it does.
- `..Report::default()` fills in the fields that I do not name. It works because the struct derives `Default`.
- `impl From<windows::core::Error> for Trouble` lets a `?` turn an error of COM into one of ours. The code of the job reads as if nothing could go wrong.
- Word is not asked whether its document is right. It prints the document once more, and Quintray reads that print with PDFium and compares it with the original, page by page.
- The test with a Bangla PDF showed a limit that no code of mine can remove. A PDF stores the shapes of Bangla letters in the order of the ink, and Word writes them down like that: 19 of 39 words were wrong. So the report says it, and sends the person to the reader for scans, which looks at the picture and gets them right.

## 15. One list for ten kinds of work

The command line now has ten commands that make files. Each one builds its own type, such as `Shrink` or `ToWord`. The queue takes them all, because they are put into a `Vec<Arc<dyn Task>>`.

- Likely question: "What is the difference between `impl Task` and `dyn Task`?" With `impl Task` the compiler makes one copy of the function for each type, and knows the type. With `dyn Task` there is one function, and the right `run` is looked up while the program runs, in a small table behind the pointer. A list can hold only one type, so a list with a `Shrink` and a `ToWord` needs `dyn`.
- `impl Task for Arc<dyn Task>` passes every call on. In it, `self.run(..)` would call itself for ever. `(**self).run(..)` goes through the reference and through the `Arc` to the real thing.
- `each(files, |files| ...)` and `together(files, |files| ...)` take a closure. The type `impl FnOnce(..)` says that it is called at most once, so the closure may give its captured values away.
- "1-999999999999" is a valid range for the parser. A list of all these pages would fill the memory, so the number has a limit before the list is made. What comes from outside is checked at the door.

## 16. A question with three answers

The settings remember whether Microsoft Office may be used. The type is `Option<bool>`: `Some(true)` is a yes, `Some(false)` is a no, and `None` means that nobody has been asked. With a plain `bool`, "not asked" and "no" would look the same, and Quintray would either ask for ever or never.

- Likely question: "Why does Rust have `Option` and no null?" The type says where something can be missing, and the compiler makes me handle it. A `bool` is always there. An `Option<bool>` has to be opened first, with `match`, `?` or `is_none()`.
- `#[serde(tag = "does", rename_all = "kebab-case")]` on `enum Work` turns `Work::SplitEvery { pages: 3 }` into `{ "does": "split-every", "pages": 3 }`. In TypeScript that is a union type, and `switch (work.does)` checks there too that no case is forgotten. The TypeScript is written from the Rust types, and a test fails when the two differ.
- `#[serde(default)]` on the settings lets a file from version 0.1 be read, though it knows nothing about Office.
- What is on the PC can change while Quintray is open. So `office()` returns a new `Office` each time and not a reference into a cache. It costs a few milliseconds, and "Look again" tells the truth.
- A test that presses Tab through the whole page found a real mistake: passing through a field changed what was chosen. Focus must never do something by itself.

## 17. Changing a list, in TypeScript and in Rust

Each act on the pages (turn, move, leave out) takes the old list and returns a new one. The old list stays as it was. React compares with `===`, so a page whose object is the same is not drawn again, even in a PDF of 900 pages.

- Likely question: "Why copy in TypeScript, when Rust changes a `Vec` in place?" In TypeScript anybody may hold the same list, and `readonly` is only a promise at compile time that a cast can break. In Rust, `&mut Vec<Page>` is the proof that nobody else can see the list at this moment. Either many readers or one writer, never both. So changing it in place is safe there.
- The pulled page lies under the mouse all the time. So "which page is under the mouse?" always found the pulled page itself. My first test pulled a page to the front, where the mistake did not show. The second one pulled it to the end and found it. A test for one direction proves one direction.
- The list rolls by time and not by frames: pixels = speed × milliseconds since the last frame. With a fixed step per frame it would be twice as fast on a 120 Hz screen.
- `content-visibility: auto` lets the browser skip pages out of sight, and an `IntersectionObserver` asks for the pictures of those that come near, 12 at a time.
- Everything that the mouse can do also works with keys: Alt and an arrow move the chosen pages, and a hidden line says the new place aloud.

## 18. A result that carries its own doubts

After "To Word" the job is done, and still something may be missing. So "done" is more than a yes. In Rust the success is `Ok(Done { path, proof, notes, report, .. })`, and the report says what was counted on both sides and which pages to look at.

- Likely question: "When do you use `Result`, and when a field in the success value?" An `Err` means that there is no usable file. Nothing is saved, and the caller has to deal with it, because the compiler warns about a `Result` that is not used. A Word file with 98% of its words is usable, so it is an `Ok` with a warning inside. If it were an `Err`, the person would lose the file. If the warning were only in a log, nobody would see it.
- `..Done::default()` fills all fields that I do not name. When the report was added, the other nine kinds of work did not have to change.
- Rounding can lie. 9,999 of 10,000 words round to 100%, and then nobody would look for the missing one. So 100% is said only when nothing is missing, and a test holds that.
- The picture of a page is drawn while the person may already be on the next page. The answer that comes too late has to be thrown away. That is what `isOver` in the clean-up function of `useEffect` is for.

## 19. An iterator that is a promise

The words of a scan lie in pages, lines and words. `fn words(&self) -> impl Iterator<Item = &Word>` gives them out as one row, without building a list. Whoever wants the number of unclear ones writes `words().filter(|w| w.unclear()).count()`.

- Likely question: "Iterators are *lazy*. What does that mean?" `flat_map` and `filter` do no work. They only build a value that knows how. The work starts when something asks for the next item, such as `count()`, `collect()` or a `for`. So three steps in a row still walk through the words once, and need no memory for lists in between.
- `impl Iterator` in the return type hides the real type, which would be three lines long. The compiler still knows it, so nothing is slower than a loop by hand.
- The text for the clipboard has no marks, and the text in the file has a "(?)" behind each unclear word. The file has to carry the doubt itself. On the screen the doubt is a colour, and for a screen reader it is the word "unclear", because a colour says nothing to somebody who does not see it.
- "Copied" appears only after Windows has said yes. Another program can hold the clipboard at that moment. Then the panel says so, and that the words are in the file too.

## 20. Same thing, or same content?

The house must be drawn again only when something on the desk is different. `onDesk(sheets, jobs, wanted)` works out the whole desk each time, as a new object. In TypeScript `===` asks whether two objects are the same thing in memory, so a new one always looks "different". `useDesk` therefore compares the written-out JSON and hands the old object back when nothing has changed.

- Likely question: "What does `#[derive(PartialEq)]` do?" It writes `==` for my type, and that compares the content, field by field. To ask whether two references point to the same place, Rust has `std::ptr::eq` and `Arc::ptr_eq`. So in Rust the content is the normal case, and in JavaScript the place is.
- `PartialEq` is only "partial" because of numbers like `f32`: `NaN == NaN` is false. A type where everything equals itself can also be `Eq`, and a key in a `HashMap` has to be.
- `placeOnDesk` is a plain function from papers to places. It knows nothing of 3D, so its tests run in a millisecond and need no graphics chip.
- There are five sheets for three papers, because two may still be shrinking away while new ones come. They are made once and used again. Making a new texture for every file would let the memory of the graphics chip grow.
- My first test looked at the desk a few milliseconds before the house had drawn it. The fix is a test that waits for what it expects, not a pause with a guessed length.

## 21. What only the real window could show

Until now the page was tested with a stand-in that I wrote myself. It behaves as I believe the program behaves. In the real window two things were different:

- The page asks for twelve small pictures at a time. For a PDF with three pages the program answered "a page is missing" and gave none, so the last pages of nearly every PDF would have stayed blank. The stand-in had simply given three. Now there is a test in Rust for it.
- "Copy the text" can wait for ever. Windows asks the last owner of the clipboard before another program may write to it, and a program that hangs never answers.

The second one is a good Rust question: "How do you put a time limit on a call that has none?"

- `thread::spawn(move || ...)` does the work, and `let (done, copied) = mpsc::channel()` carries the answer back. `copied.recv_timeout(3 seconds)` waits for the answer or for the clock, whichever comes first.
- `move` gives `text` and `done` to the thread. It has to own them, because the function may have returned long before the thread ends. Without `move` the compiler refuses.
- When nobody listens any more, `done.send(..)` returns an error and does not panic. Here that is no mistake, and `let _ =` says so.
- The thread itself cannot be stopped from outside. Rust has no "kill thread", because the thread could hold a lock or half-written data. For an engine I use a process, because a process can be ended safely.

## 22. A ruler can be wrong too

The first run said that a book of 900 pages needs four seconds and 730 MB. Neither was true. Playwright's `expect` describes the whole page when its first look finds nothing, and with 900 pages that description was all I measured. Now the page itself waits for its picture: 0.2 seconds. The other way round, a longest pause of "0 ms" looked too good. So I made a pause of 120 ms on purpose, and the ruler said 120.

One failure was real: on a large screen the window took more memory than it may. The limit stayed, and the program changed (ADR 10).

- Likely question: "Rust has no garbage collector. When is memory freed?" When its owner goes out of scope. The compiler puts the call to `drop` there, so the moment is known when the program is built. That is why Quintray itself stays at 5 MB. The page is JavaScript, and there a collector decides when. After rolling through the book the memory falls from 630 to 370 MB, but only half a minute later.
- `Vec::with_capacity(n)` asks for the memory once. A `Vec` that grows doubles its room again and again, and copies everything each time. For a drawn page of 8 million bytes that matters. For ten names it does not.
- `Box<dyn Task>` is one owner, `Arc<T>` is many: the last one frees it. Two `Arc`s that point at each other never reach zero. Such a leak is allowed in safe Rust, and `Weak` is the way out.
- Always compare with a run that does nothing. "With the scene 5.64 s, without 5.54 s" says something. "5.64 s" alone does not.

## 23. A limit that somebody else keeps

One of the attack files has 2 KB. In it each drawing contains the next one ten times, nine levels deep. PDFium took all the memory it could get. A check in my own code would come too late, so Windows keeps the limit now (ADR 18). The engine asks for more, Windows says no, the engine ends, and the job says that the file is damaged.

- Likely question: "What happens in Rust when there is no more memory?" `Vec::push` and `Box::new` do not return a `Result`. The program ends at once (*abort*), and `catch_unwind` cannot stop that. `Vec::try_reserve` is the version that returns an error. So work that can explode belongs into a process of its own, and that is one more reason for `quintray-pages`.
- `limit_memory(process: BorrowedHandle, ..)` borrows the handle: the compiler makes sure that the process is not closed meanwhile. The job object is an `OwnedHandle`, and its `drop` closes it at the end of the function. The limit stays, because Windows keeps the job object as long as a process is in it.
- `const GIB: usize = 1 << 30;` is worked out by the compiler. `2 * GIB` says more than `2147483648`.
- What the attacks found: a turn of 45 degrees was ignored and called done, and now it is refused. When the writer made nothing, the message blamed the person's file. A page as thin as a ribbon was called damaged. The engines that lie on purpose were all caught.
- The test that lies has a test of its own: the same stand-in must do good work when it does not lie. Without it, "caught" could mean that the stand-in never worked.

## 24. Colour is a statement

A finished job showed two things in one green line: what was checked, and what the person should still look at. Green says "all is well", also about the second one. In Rust the two were apart from the start (`proof: String` and `notes: Vec<String>`), but the page had glued them together. Now each has its own line, and only the proof is green.

- Likely question: "Why a struct with named fields and not one text?" Because a text cannot be taken apart again. Whoever shows it can choose the colour, the order and the words, and a test can ask for one part. Turning data into a sentence belongs at the very end.
- `ts-rs` writes the TypeScript types from the Rust ones, and a test fails when the two differ. So the page could not forget that `notes` exists. It could only show it badly, and no compiler finds that. That is what looking at every picture is for.
- The review compares pictures in both seasons and at three sizes. 8 of them changed here, and all 8 at the places I had touched. A ninth would have been a surprise worth following.

## 25. Two versions of one file

Somebody with 0.1 installs 0.2 over it. Its settings and history were written by the old program, and the new one has to read them. A test installs 0.1, uses it, installs 0.2 over it and looks for the same season and the same old job.

- Likely question: "How does serde deal with a file from an older version?" A field that is missing is an error, unless the field has `#[serde(default)]`. Then it gets its `Default` value. So a new setting can be added, and old files still open. A field that serde does not know is skipped, unless the type says `deny_unknown_fields`.
- The table of past jobs got one new column in 0.2, for jobs with several files. Quintray looks whether the column is there and adds it if not, with a default. So 0.1 can still use the same table when somebody goes back. A test holds the words that 0.1 wrote, letter for letter, because nobody can change them on a person's PC any more.
- `Cargo.toml` says `0.2.0` once, in `[workspace.package]`. Every crate takes it with `version.workspace = true`, and `env!("CARGO_PKG_VERSION")` puts it into the program when it is built. A version that is written in two places is wrong in one of them sooner or later.
- An installer that works on my PC proves little, because I have every library already. The test reads which DLLs each program asks for and looks whether they come along or belong to Windows.

# Release 0.3

## 1. Checked at the border

A limit comes from a person or from a file, so it can be nonsense: no name, no size, the same name twice. One function, `tidy`, looks at the whole list, and both `load` and `save` go through it. After that the rest of the program can trust a limit.

- Likely question: "When do you return `Option` and when `Result`?" `load` has a sensible answer for every trouble, the built-in list, so it returns a plain `Vec`. `save` has to say why it refused, so it returns `Result<(), LimitError>`. `bytes: Option<u64>` says something else again: having no size is allowed.
- `HashSet::insert` returns `false` when the value was there already. One line asks and remembers.
- `..limit.clone()` fills the fields that I did not name. When a field is added later, it is not forgotten here.
- `#[from] io::Error` writes the `From` that `?` needs. That is why `keep::replace(..)?` turns an `io::Error` into a `LimitError` without a word.

## 2. Made once, when somebody asks

The large test files are made by the tests themselves. Drawing the photo takes a second, and a dozen tests want it. `OnceLock` holds a value that is worked out by whoever comes first. All others get a reference to the same one.

- Likely question: "How do you share something between threads without `static mut`?" A plain `static` cannot change, and `static mut` needs `unsafe`, because two threads could write at once. `OnceLock<Vec<u8>>` can be filled exactly once. When two threads come together, one works and the other waits.
- `get_or_init` returns `&'static [u8]`. The lifetime says that it is valid until the program ends, so any thread may keep it.
- The picture is always the same, because the noise in it has a fixed start. A test with real chance in it fails on some days and nobody can say why.

## 3. Half of the half

A photo has 33 possible qualities. Trying all of them would take a minute. The search tries the middle one: if that fits, everything below it fits too, so only the upper half is left. After five or six tries one quality is left, and it was really written and weighed.

- Likely question: "What must be true for a binary search?" The answers have to be in order: once a quality is too large, every higher one is too. Then each try halves what is left, so n choices need about log2(n) tries.
- `RangeInclusive<u8>` is a type like any other. `60..=92` can be returned from a function, and `range.start()` asks for its lower end.
- `Shape { quality: Some(middle), ..best.shape }` copies the other fields. It works without a move because `Shape` is `Copy`: a few small numbers.
- `let Maker { job, colours, .. } = maker;` takes a struct apart. The borrowed `job` comes back out of it, so it can be used again. The fields behind `..` are not taken, and they stay until the end of the function.

## 4. The compiler said no, and it was right

Four threads make the photos smaller. My first version gave each of them the whole job. It did not compile: ``dyn FnMut(Stage)` cannot be shared between threads safely`. The job also holds the function that tells the window how far it is, and two threads that call it at once would write into each other's data. Now the threads get only what they need: the engines, the photos, and the switch for cancelling.

- Likely question: "What are `Send` and `Sync`?" `Send`: the value may move to another thread. `Sync`: many threads may look at it at the same time, so `&T` is `Send`. The compiler works both out from the fields. One field that is not `Sync` makes the whole struct not `Sync`.
- `thread::scope` waits for its threads before it returns. That is why they may borrow local variables, which `thread::spawn` forbids.
- `AtomicUsize::fetch_add(1)` hands out the numbers 0, 1, 2. Each thread takes the next photo when it is done, so a slow one does not hold up the rest.
- `Mutex::lock()` can fail when another thread panicked while it held the lock. `unwrap_or_else(|e| e.into_inner())` takes the value anyway: here a half-written map cannot happen.

## 5. A size that jumps

The bits for each second come from a division: the limit in bits, through the length in seconds. x264 goes through the video twice to hit that number, and mostly it is off by one or two percent. My worst test video was off by 160 percent: it is made of random dots, and with a little less room they all disappear at once. So Quintray does not trust the division. It weighs the file, moves between "too large" and "too small", and keeps the best one that fits.

- Likely question: "Why `match` on a tuple?" `match (fits, &best, too_much)` looks at three things at once, and the compiler complains when a combination is forgotten. The same with nested `if` would compile with a hole in it.
- `Pass<'a>` borrows a path and says so with `'a`. The compiler makes sure that the folder is not deleted while an engine still writes into it.
- `Option<Target>` inside `Plan` means "no limit" with `None`. The code of release 0.1 goes on as it was, because it sets `None`.
- `let Some(most) = most else { break };` takes the value out, or leaves the loop. After that line `most` is a plain number.

## 6. An error that carries a number

"It cannot get that small" is only half an answer. `Problem::CannotFit { smallest }` brings the size along, so the sentence can name it and the window can offer to save that. My test found a mistake here: for a picture of 16 pixels the "smallest" file was larger than the original. Now that case is a different error.

- Likely question: "What can a Rust `enum` do that one in C or Java cannot?" Each variant can carry its own data. `FitsAlready` has none, `CannotFit` has a number, `Damaged` has a text. Whoever wants the number has to look at the variant first, so nobody can read it from the wrong one.
- `let Problem::CannotFit { smallest } = problem else { panic!(..) };` takes the number out, or stops. The part behind `else` has to leave the function.
- Adding a variant broke every `match` that lists them all, and the compiler named each place. That is why `next()` has no `_ =>` at its end.

## 7. Reading bytes that a stranger wrote

A photo says "the next part is 60,000 bytes long". Maybe the file ends after 10. In C this is how programs get broken into. Here `bytes.get(at..at + long)?` gives `None` when the range is not there, and `?` leaves the function. No line of `strip.rs` can read outside the file, whatever the file claims.

- Likely question: "What does `?` do on an `Option`?" On `None` it returns `None` from the whole function at once. On `Some(x)` it gives you `x`. With a `Result` it does the same for `Err`.
- `bytes[a..b]` panics when the range is wrong, `bytes.get(a..b)` does not. For data from outside, take the second one.
- `checked_add` gives `None` when the number would get too large to store. A length of 4,294,967,295 plus 12 is a trap that some files set on purpose.
- `proptest` feeds the function with thousands of random and damaged files. It does not check that the result is right, only that the function always comes back.
- `u32::from_be_bytes` and `from_le_bytes`: a PNG writes the large end of a number first, a WebP the small one.

## 8. Walking through a folder without getting lost

A folder can hold a link that leads back into itself. A walk that follows it never ends. So the walk asks for the kind of each entry before it goes in, and a link is written down and left alone.

- Likely question: "Recursion or your own stack?" `folder` calls itself, which reads well, and folders are rarely more than 20 deep. `weigh` keeps a `Vec` of folders that are still open and works in a loop. `node_modules` can be very deep, and a loop cannot overflow the stack.
- `struct Walk<'a>` borrows the folder and the list of exceptions instead of copying them. It lives only as long as the call that made it.
- `Reason::Secret(&'static str)`: the text is built into the program, so no memory has to be asked for. It is valid as long as the program runs.
- `fs::FileType` comes with the entry of the folder and costs nothing. `metadata()` opens each file again.

## 9. Proof by doing it

A ZIP that was written without an error can still be wrong: a file changed while it was read, or a name was stored in a way that Windows does not like. So Quintray unpacks it into an empty folder and compares that folder with the original, name by name and byte by byte. The spec asks for hashes. Comparing the bytes says more and costs the same, because both files are read to the end anyway.

- Likely question: "Why `BufReader` and `BufWriter`?" Each `read` or `write` on a `File` asks Windows, and that is slow for small pieces. A buffer collects them in memory and asks once for many.
- A `BufWriter` that is dropped writes the rest and hides any error. That is why `flush()?` stands at the end: a full drive has to be noticed.
- `symmetric_difference` of two sets gives what is in only one of them. One line finds files that are missing and files that are too many.
- `value: &dyn Fn(&str) -> Option<String>` takes any function that looks up a word. The tests give a small list, the program gives the settings.
- `Box<Problem>` inside `Problem`: a type that holds itself directly would have no fixed size. The box is a pointer, and that has one.

## 10. Mistakes that are found before the work starts

`--under whatsapp` has to become a limit. clap calls a function of mine for that, `share::limit`, while it reads the command line. When it returns an `Err`, clap prints my sentence, shows how the command is used and ends with code 2. Nothing has been started by then.

- Likely question: "Why a type for each command, and not a list of words?" After `Cli::parse()` the values are a `PathBuf`, a `Limit`, a `bool`. No later line has to ask again whether the text was a number. People call this "parse, don't validate".
- `#[derive(Parser)]` is a macro that writes code from the struct. The `///` comments become the help text, so the help cannot be out of date.
- `match names[..]` looks at a slice: `[]` is none, `[_]` is exactly one, `_` is more. Three cases, three answers for the person.
- `limit.cloned()` turns an `Option<&Limit>` into an `Option<Limit>`. Every job gets a copy of its own, because the jobs run in other threads and may outlive the function.

## 11. Two types for one thing

`Limit` exists twice in Rust: in the core, and in `wire.rs` for the page. They look the same today. The core's one is written into `limits.json`, and the page's one is turned into TypeScript. If they were one type, a new field for the file would change the page, and a new name for the page would make old files unreadable.

- Likely question: "Is that not repetition?" It is a border. `impl From<limits::Limit> for Limit` is the only place where one becomes the other, and after it `.into()` is enough. Take the fields apart by name, `let Limit { name, bytes, width } = …`, and the compiler complains as soon as one side gets a new field.
- `fine: bool` is only sent when it is true: `skip_serializing_if = "std::ops::Not::not"`. `Not::not` is the function behind `!`, so it reads "skip it when not fine".
- `matches!(self, Problem::FitsAlready | Problem::NothingToRemove)` is a `match` that answers yes or no.
- On the page: the field keeps what somebody has written, even when it makes no sense. A field that corrects a person while they write is hard to use.

## 12. An `enum` that crosses the border

The page asks what an assignment would contain. The answer is `PackSeen`: either `Seen` with the list, or `Refused` with a sentence. In JSON it becomes `{"is":"seen","count":14,…}` or `{"is":"refused","reason":"…"}`, and in TypeScript a union with the same two shapes. TypeScript lets me read `count` only after I have asked for `is === 'seen'`, just as `match` does in Rust.

- Likely question: "Why not return a `Result`?" Tauri turns an `Err` into a rejected promise, and a page easily forgets to catch one. A folder that is gone is an ordinary answer here, so it is a value like the other.
- `#[serde(tag = "is")]` decides that the name of the case stands inside the object. Without it serde writes `{"Seen":{…}}`.
- `BTreeSet<PathBuf>` holds what the person has put back: each path once, always in the same order. A `HashSet` would have its order change with every start, and a test on it would fail now and then.
- Found by a test that failed once in many runs: a virus scanner can hold a file that has just been made, and then Windows refuses to delete it. `when_nobody_reads(end, || …)` takes the deletion as a closure and tries again for up to two seconds. `impl Fn() -> io::Result<()>` means "anything that can be called more than once".

## 13. A command that saves everything or nothing

`save_limits` takes the whole list. If one limit makes no sense, nothing is written and the old list stays. Two lines carry that: `limits::save(…).map_err(|error| error.to_string())?` ends the command with the sentence for the person, and only behind it the saved list is read again and sent back. The page shows what the drive holds now, and not what it hoped for.

- Likely question: "What does `map_err` do?" It changes only the error of a `Result` and leaves a success alone. Here a `LimitError` becomes a `String`, because Tauri has to send it to the page as JSON.
- `into_iter()` gives the list away and `iter()` only lends it. The command owns the list that came from the page, so it gives it away and no name is copied.
- `State<Desk>` is not a parameter that the page sends. Tauri keeps one `Desk` for the whole app and hands it to every command that asks for the type.
- On the page: a press takes the focus out of a field first, and only then does it become a click. If a message appears in between, the button moves away from under the pointer and the click is lost. So the check waits until the press is over.

## 14. A number that has to be seen

A photo has 3 MB and a video has 900 MB. On a dial with even steps every photo would lie at the far left. So the dial counts in steps of ten times as much: `log(value / least) / log(most / least)` is 0 for 100 KB, 1 for 1 GB, and a limit of 10 MB stands in the middle.

- Likely question: "Why is that sum in a file of its own?" `weigh()` takes what the person has chosen and gives back a size, an angle and a text. It knows nothing about 3D, so a test needs no graphics chip and runs in a millisecond. The scene only draws what it is told.
- The same idea in Rust is a "pure function": the same input always gives the same output, and nothing else changes. The core has many, such as `media_plan`, which decides everything before FFmpeg starts.
- A spring does not know how long it takes. It has a stiffness and a brake, and it comes to rest by itself. After that no picture is drawn any more, and a test counts the pictures to prove it.
- The dial is a picture that is painted once for each number and then kept. When a new one comes, the old one is given back with `dispose()`. JavaScript cleans up its own memory, but not the memory of the graphics chip. In Rust `Drop` would do that by itself.

## 15. Somebody else has to agree

Quintray says "No place, time or camera is in it". A test that asks Quintray again would only repeat its opinion. So the test for the real window asks ImageMagick, which has read the notes in photos for decades. The ZIP file is unpacked by Windows, as a teacher would do it, and not by the library that packed it.

- Likely question: "What is the difference between a unit test and these?" A unit test calls one function in the same program. These start the finished program, drop real files into its window and look at the drive afterwards. They are slow, so there are few of them, and they find what falls between the parts.
- The program under test writes its data into a folder of its own: `QUINTRAY_DATA_DIR`. Without that, a test would change the settings of the person who runs it.
- `file.fill(…)`, `blur()` and `press('Enter')` go through the real keyboard and the real focus. The restart in the last test closes the whole program and opens it again, so only what is on the drive can survive.

## 16. A number that can be believed

"It feels fast" is no result. So each number has a limit from the spec, and the test fails above it. The one that needs the most care is "the house costs one second at most": the same video is made three times with the 3D scene and three times without it, in turns, and the middle of each three counts.

- Likely question: "Why the middle and not the average?" If Windows starts an update during one run, the average is wrong and the middle one is not. In turns, because a PC that gets warm becomes slower, and then both sides lose the same.
- "Longest task 0 ms" comes from the browser: a `PerformanceObserver` reports every piece of work that holds up the page for more than 50 ms. Nothing was reported while 5,000 files were looked through, because Rust does that in a thread of its own.
- In Rust `Instant::now()` and `elapsed()` measure time. `SystemTime` is for dates: it can jump when Windows sets its clock, and `Instant` never goes back.
- A measurement is only fair when it has the PC for itself. The same test is slower beside a compiler, and that says nothing about Quintray.

## 17. Try to break it yourself

`attack_share.rs` does what a careful user never does: it cuts a new photo in half before the check, changes a file while it is packed, gives names that Windows cannot open, and puts a liar in the place of FFmpeg. Four of the attacks got through, and each of them became a fix with the test that found it.

- Likely question: "What did you find?" A cut photo passed the check. JPG has a kind that is saved in several rounds, from rough to sharp. When the last rounds are missing, the photo opens well and only looks a little softer. Quintray now writes the plain kind, where a cut leaves an empty stripe that the check sees.
- `path.components().all(|part| matches!(part, Component::Normal(_)))` is true only for a path that goes down. `..`, `C:\` and `\\server` are other kinds of `Component`. Looking for the text `..` would forget half of them.
- `let named = |error| one_of_them(&entry.path, error);` is a closure that borrows the path. It stands once and serves three `map_err`, so every message names its file.
- For its rules about names, Windows itself is asked, through `std::path::absolute`. A list of forbidden names in my code would be out of date one day: `aux.c` was forbidden for thirty years, and today it is not.

## 18. Code that runs before the program exists

A program that works here can still fail on a new PC. The rehearsal unpacks the installer into a folder with a Bangla name and looks into every `.exe` for the libraries that it asks for. Two of ours asked for `vcruntime140.dll`, which only came to this PC with the tools of a programmer.

- Likely question: "What is `build.rs`?" A small Rust program that Cargo compiles and runs before the crate itself. It tells Cargo what to do by printing lines such as `cargo:rustc-link-arg=…`. Here it links that library into the program. What it needs stands under `[build-dependencies]` and does not end up in the finished program.
- `std::env::var("PROFILE")` is read while building. `env!("CARGO_BIN_EXE_quintray-pages")` in a test is different: the compiler replaces it with the path, and a wrong name is a compile error.
- A path in Rust is an `OsString` and not a `String`, so names in every script arrive whole. Tesseract is written in C++ and used the old way of Windows, with one byte for a letter. `ছবি` became `???`.
- `Drop` runs when a value has no owner any more. In my first draft of the test `let Home { work, .. } = Home::new();` threw the rest away at once, and with it the temporary folder. A name for it, `place: _place`, keeps it until the end.
# Release 0.4

## 1. An iterator that carries its own place

`words(text)` gives one word after the other. It is a function that returns `impl Iterator<Item = Word>`: "something that can be asked for the next word". No list is built, so a book of 500 pages costs no more memory than one line.

- Likely question: "What does `std::iter::from_fn` do?" It takes a closure and calls it for every `next()`. The closure owns `letters`, because of `move`, and that is its memory between two calls. `None` ends it.
- A `String` is UTF-8. `text[3..7]` counts bytes, and a letter of Bangla has three. Cutting inside a letter is a panic, not a wrong letter. A test found exactly that: I had added 1 for a space, and the space in many PDFs has two bytes. `len_utf8()` knows.
- `Mutex<Connection>` twice, one to write and one to read. SQLite in WAL mode lets both work at the same time, so nobody waits for a file that is just being read in.
- `proptest!` makes up hundreds of texts and looks for one that breaks a rule. A rule such as "a folded word stays as it is when it is folded again" is easy to state and hard to test by hand.

## 2. Chance that is always the same

A thousand test files are made while the test runs. They look mixed, but every run makes the same ones. Each file gets a `Dice` that starts with its number, and from there on every roll is a sum. If a test fails today, it fails tomorrow with the same file.

- Likely question: "Why `wrapping_mul`?" In a debug build Rust stops the program when a number gets too large. Here the overflow is wanted, and the name of the function says so to the next reader.
- `fn pick<'a>(&mut self, from: &[&'a str]) -> &'a str`: the result lives as long as the texts in the list, and not as long as the dice. Without `'a` the compiler would tie it to the dice, and I could not roll again while I hold a word.
- `(condition).then_some(value)` makes `Some(value)` or `None`. It is an `if` that gives an `Option`.
- Each file holds one word that is nowhere else. So a test can ask "do you find it, and on the right page?" for all files at once, without anybody writing down a thousand answers.

## 3. Two programs, one type

Quintray and its small helper program talk in lines of JSON. Both are built from the same `enum Reply`, so neither can say something that the other does not know. `#[derive(Serialize, Deserialize)]` writes the code for both directions.

- Likely question: "Why a second program and not a thread?" A crash in a thread that runs C++ takes the whole program with it. A second program can crash, hang or eat its memory, and Windows takes only that one away.
- `File::open(path).map_err(unreadable)?` is the usual way from an error of the standard library to one of mine. The `?` leaves the function at once, so the rest reads as if nothing could go wrong.
- `&mut dyn FnMut(Piece)` is a closure that is lent to somebody who may call it often. `FnMut` means that it may change what it has caught, here a list. The reader does not know whether the pieces go into a pipe or into a test.
- `impl Drop for Sha256` gives the number back to Windows when the value goes out of scope, also when an error ends the function early. Nobody can forget it.
- `String::from_utf8(bytes)` checks every byte and gives the same memory back as a `String`. If it fails, the error holds the bytes, and `into_bytes()` returns them. Nothing is copied.

## 4. What a page says and what a person sees

A PDF does not store text. It stores signs and where to paint them, and beside it a list that says which letters a sign stands for. PDFium guesses the gaps between words from the places of the signs. For Bangla it guessed wrong, and half of all words fell apart. The fix looks at every sign on the line and asks whether there is really an empty place.

- Likely question: "What is `OnceCell`?" A place that is empty at first and is filled once, when somebody asks. `signs.get_or_init(all_signs)` measures the signs only on pages in such a script. All other pages pay nothing.
- `f32` has no full order, because "not a number" is neither smaller nor larger than anything. So `sort()` does not exist for it, and `sort_by(|a, b| a.total_cmp(b))` says which order I mean.
- `is_some_and(|x| …)` asks whether there is a value and whether it fits, in one step.
- Word writes wrong letters into its Bangla PDFs. No program can undo that, but it can be noticed: two vowel signs never follow each other in a real word. Such a page is read like a photo. I found this only because I tried PDFs from three programs and not one.

## 5. Walking through XML without building a tree

A Word file is a ZIP with XML inside. The reader does not build a tree of it. It gets one event after the other: a tag begins, some text, a tag ends. What it has to remember between two events is a handful of variables, so a report of 300 pages costs no more memory than its text.

- Likely question: "Where does the borrow checker help here?" `Part::Text(&'a str)` points into the text of the event. The compiler makes sure that nobody keeps it after the next event is read. In C++ that would be a pointer to memory that is used again.
- `std::mem::take(&mut self.text)` moves the text out and leaves an empty `String` behind. Moving it out of `self.text` directly is not allowed, because `self` would then have a hole.
- `impl From<Problem> for Skip` lets `?` turn one error into the other by itself. The functions for Office files are older than the search and have their own errors.
- The number of a slide is its place in a list inside the file, and not the number in the name `slide7.xml`. Those names keep the order in which the slides were made. The test numbers them backwards on purpose.

## 6. An error inside a result

`read_photo` returns `Result<Result<Vec<Piece>, Skip>, Problem>`. That looks odd and says something exact: the outer error stops everything, such as a missing language or a cancel. The inner one is about this file alone, and the next one can go on.

- Likely question: "How do you use such a thing?" `only_this_file(read)?` takes the outer error away with `?`. What is left is an ordinary `Result` for the file. Two different types make it impossible to mix the two up.
- `problem @ (Problem::Cancelled | Problem::NoLanguage(_))` in a `match` asks for the shape and keeps the whole value under a name.
- `condition.then_some(value)` and `return None` at the top both keep the main road of a function on the left. Rust people call the second a "guard".
- The first rule I wrote threw away every word that Tesseract was not sure of. A test showed that it had read "circle" correctly and given it 19 of 100. Now the page is judged as a whole. Numbers that a program says about itself have to be looked at before they are used.

## 7. A parser that takes one letter after the other

WhatsApp writes `12/03/2026, 14:05 - Nadia: …`, and every country has its own way. One pattern for all of them would be a line that nobody can read. `Letters` holds what is left of the line and has three small steps: `peek`, `take` and `number`. `head` puts them together in the order in which they stand in the line.

- Likely question: "What does `?` do on an `Option`?" The same as on a `Result`: with `None` the function ends at once and returns `None`. So each line of `head` says "this has to be here, or no message begins here", and no `if` is needed.
- `struct Letters<'a>(&'a str)` copies nothing. Taking a letter only moves the start of the slice. A chat of 20 MB is looked at twice, and no line is ever copied for that.
- `take(|c| c == sign)` gets a closure that remembers `sign` from outside. `impl Fn(char) -> bool` means that the compiler writes a version of `take` for every closure. That costs nothing while it runs.
- `Cow<'_, str>` is text that is either borrowed or owned. Almost every place in the index only lends its text, and just one kind has to build a new one.

## 8. What a lock protects

A person can remove a folder while it is being read. If the last file is written down a moment later, words come back that somebody wanted gone. `Library::put` holds the lock on the list of folders while it writes. So a folder is either still in the list and its words may go in, or it is gone and they may not.

- Likely question: "Why `Mutex<Folders>` and not a `Mutex` beside the list?" In Rust the lock owns what it protects. Without `lock()` nobody can reach the list at all, so it cannot be forgotten. In most other languages that rule only stands in a comment.
- The lock ends when its guard goes out of scope. `let _one = …lock()` keeps it to the end of the function, but `let _ = …lock()` would drop it at once. One letter decides.
- `PoisonError::into_inner` takes the data even after another thread has panicked while it held the lock. Here that is right, because every change is made in a copy first and only then put in its place.
- `Todo { hash: None, ..todo }` makes a new value from an old one with one field changed.

## 9. Memory that somebody else writes into

`ReadDirectoryChangesW` gets an address from me and writes the names of changed files there, some day later. The compiler cannot know that, so this is `unsafe`, and I have to promise what it cannot check: the place must not move and must not be freed while Windows holds its address.

- **It does not move,** because it lies in a `Box`. Moving the `Box` only moves the pointer to it.
- **It is not freed too early.** `unwatch` asks Windows to stop and keeps the memory in the list `ending`. Only when Windows says "stopped" is it dropped. If Windows never says it, `mem::forget` leaves the memory behind on purpose. A small leak is harmless, and a write into freed memory is not.
- Likely question: "Is leaking memory `unsafe`?" No. Rust promises that memory is never used after it was freed. It does not promise that all of it is freed.
- `unsafe impl Send for Watched` says that it may go to another thread. Raw pointers inside take that away, and I give it back after thinking about it. The comment above says why it is right.
- All of this is one file with a safe outside. `keeper.rs` calls `watch` and `wait` and has no `unsafe` in it.
- `impl Drop for Keeper` tells the thread to end and waits for it. Whoever drops the keeper cannot forget to stop it.

## 10. Errors at the edge of a program

Inside the core an error is an `enum`, so that code can decide by its kind. At the edge there is only a person who reads, so in `find.rs` every error becomes a sentence: `type Said<T> = Result<T, String>`.

- Likely question: "What does `?` do?" It takes the value out of `Ok`, or leaves the function with the error. Before it leaves, it calls `From::from` on the error. A `String` cannot be made from every error by itself, so `map_err(said)?` says how.
- `fn said(error: impl ToString) -> String` takes everything that can be shown. For each type that is used, the compiler makes a copy of the function. That is called monomorphization: nothing has to be looked up while the program runs.
- The exit code is part of the promise, because scripts read it and not the words: 0 for found, 1 for nothing found, like `grep`. What is found goes to `stdout`, and what is said about it to `stderr`, so `quintray find x > list.txt` holds only results.
- A test that sometimes failed was right. Windows names a hidden folder itself when a file in it changes, and that woke the index for nothing. It was easy to call it "slow PC". A printed list of what Windows really says took five minutes and showed the mistake.

## 11. A value that is made once, later

The window must open quickly, and opening the index takes a moment. So the index is made in a thread of its own, and everybody who needs it waits for it. That is `OnceLock<Result<Made, String>>`: a place that is empty at first, filled exactly once, and read by any number of threads after that.

- Likely question: "Why not `Mutex<Option<Made>>`?" Every reader would have to lock it, also long after it was filled, and only one could look at a time. A `OnceLock` gives out `&Made` without any lock once it is full.
- `made.wait()` blocks until somebody fills it, and `made.get()` returns at once with `None` when it is empty. A question from the page waits. A job that begins does not, because nothing may hold up a conversion.
- The inner `Result` is filled also when the index could not be opened. Otherwise everybody would wait for ever.

## 12. News that nobody could read

The index reads hundreds of small files in a second. If the page heard of each one, it would do nothing but draw names. So `tell_index` lets a name through at most every 100 ms, and every change of state at once.

- `matches!(news, IndexNews::Working { .. })` asks for the kind and ignores what is inside.
- The last news is kept. A page that starts listening later gets it first, so it never shows a state from before.
- Likely question: "Where would you slow it down, in Rust or in the page?" As early as possible. What is never sent costs nothing on the way.

## 13. One question at a time

Somebody types eight letters in a second, and each one is a new question. The page asks one at a time and remembers only the newest wish. What was typed in between is never asked.

- That is safer than numbering the answers. An old answer cannot arrive after a new one, because there is never more than one on its way.
- On the Rust side, `impl From<Results> for Answer` turns what the core found into what the page may know. The core does not know the page. If a name in the page changes, only this file does.
- `std::iter::once(first).chain(others)` makes one list out of a single value and a list, without a `Vec` in between.

## 14. A closure that is lent

The page that was found is drawn, and the words are marked on it. For that, each letter has to come with its place. The code that puts letters together to words existed already, and it only gave back a `String`. Now it is `each_letter(page, on_letter)`: it calls `on_letter` for every letter and does not know what happens with it. The search collects a text, and the marking collects the places too.

- Likely question: "What does `&mut dyn FnMut(char, Option<&Sign>)` mean?" Something that can be called, that may change what it has caught, and that is only lent. `dyn` means that the choice is made while the program runs, so the long function is compiled once and not once for each caller.
- `Option<&Sign>` has a reason: a space is often not in the PDF at all. Quintray concludes it from the gap, and so it has no place.
- `marks()` walks through the letters and the words together, only once. `whole = Some(match whole { … })` lets a box grow, and begins a second one when the word goes on in the next line.
- Two answers come from the core, the words and the picture, with `Promise.all`. If the picture fails, the words are still there.
- React: an effect may give back only a function that tidies up. `() => element.scrollIntoView()` gives back a Promise in new browsers, and React complained. With `{ void …; }` nothing is given back.

## 15. The same word at the same place

In the house, the word that was found stands in the open book, and the glass moves there. Where it stands comes from the letters of the word, so typing it again moves nothing. That is a hash function by hand: `sum * 31 + letter`, and the rest of a division chooses one of six places.

- Likely question: "What makes a good hash?" The same input gives always the same output, and small differences in the input give very different ones. For security that is not enough: there, nobody may be able to find two inputs with the same output. Quintray uses SHA-256 where that matters.
- The picture of the page is drawn once and shown twice: on the book, and larger through the glass. Only which part of it is shown changes from frame to frame, and that costs nothing.

## 16. A thread that has to be told

The keeper of the index sleeps until Windows says that something has changed. The test with real folders showed what Windows never says: that the watched folder itself has a new name. Windows goes on with the folder that was opened, wherever it is now. So the page asks when somebody comes back to it, and `Keeper::check()` compares the folders with those of the last look.

- Likely question: "How do two threads share a value?" With `Arc<Mutex<Wishes>>`. `Arc` counts the owners, and `Mutex` lets one of them in at a time. Whoever calls writes a wish, and then wakes the thread. The thread takes the wish with `std::mem::take`, which leaves an empty one behind.
- `let is_new = { let wishes = lock(…); … };` The braces end the life of the lock before `self.look()` asks for it again. Without them the thread would wait for itself for ever.
- `wishes.seen.as_ref().is_some_and(|seen| *seen != now)`: before the first look there is nothing to compare, and then nothing happens. `Vec<(Folder, bool)>` can be compared with `!=` because `Folder` has `#[derive(PartialEq)]`.
- The person in the test renames, deletes and writes with the same functions as every program. Its own folder is in Bangla.

## 17. Measure, guess, measure again

The window needed 22 MB too much. My first guess was the index, and it was wrong: Quintray itself had 8 MB. The browser engine can write down what each of its processes holds, and that led to the graphics process. Five settings were tried in the same walk through the rooms. Only one of them helped, and I would not have bet on it.

- Likely question: "How do you find out where memory goes?" Ask the operating system for each process first. Then ask the largest one for its own list. Change one thing at a time, and do exactly the same each time.
- "Private working set" is the memory that only this process has. The sum of the normal "working set" counts shared parts several times.
- In Rust, memory is given back when its owner goes out of scope. That makes 8 MB possible with a thousand files in the index: each file is read, its words go into SQLite, and the text is gone before the next one comes.

## 18. What a file name really is

On Windows, a name is a row of 16-bit numbers, and nobody checks that they are letters. One file with half an emoji in its name stopped the whole index. `OsString` can hold such a name, and `String` cannot.

- `path.to_str()` gives an `Option`, and this is why. `to_string_lossy()` always works, but the name it gives may belong to no file, or to another one. So Quintray names the file as left out, and does not open it.
- Likely question: "Why are there `String`, `OsString` and `PathBuf`?" Each promises something else: real text, a text of the operating system, and the way to a file. The compiler does not let you mix them up by accident.
- A long file that was full of the searched word took all 400 places that were looked at, and every other file was missing. Now the search goes in rounds, and each round leaves out the files that it has already.
- All of this was found by tests that try to do harm. A test for what should work would never have asked.

## 19. What a version number promises

A release is rehearsed like a play: the installer is built, the program in it is unpacked, and a test searches a word with it. That finds what no other test can, a file that only this PC has.

- Likely question: "What does `rusqlite = "0.44"` mean?" Any version that promises to fit 0.44, so 0.44.1 but not 0.45. Before 1.0, the second number counts as the large one. `Cargo.lock` holds the exact version and its checksum, and that is why it is committed: every build takes the same code.
- `--locked` makes Cargo stop when `Cargo.lock` would have to change. A release must not choose new versions by itself.
- A program commits its `Cargo.lock`. For a library it has no effect on those who use it: their own lock file decides.
# Release 0.5

## 1. All of it, or nothing

`change_db` takes a closure. It opens a transaction, gives it to the closure, and commits only when the closure says `Ok`. With `?` inside, an error leaves the function early, the `Transaction` is dropped, and dropping it undoes everything. Nobody can forget to undo, because nobody has to write it.

- Likely question: "What is `Drop`?" A piece of code that runs when a value ends, whatever the reason: the end of a function, a `?`, or a panic. Files, locks and transactions clean up that way. In C++ this is called RAII.
- `impl FnOnce(&Transaction) -> Result<T>` says: may be called once, borrows the transaction, and may give back anything. So one function serves for adding, changing and deleting.
- SQLite writes a change to the drive before it says yes (`synchronous = FULL`). The index does not wait for that, because it can be made again. Cards cannot. The test starts a second program, ends it by force while it writes, and counts.
- A damaged file gets another name and is never deleted. The copy of the last day takes its place.

## 2. The clock is a parameter

`study.next(now)` gets the time from whoever calls. If the function asked Windows itself, a test could not know the answer, and the night when the clocks change comes twice a year. Now a test says "it is 28 March 2027, four in the morning in Berlin" and looks what happens.

- Likely question: "How do you test code that depends on the time?" Pass the time in. The same works for chance, for files and for the network.
- `DateTime<FixedOffset>` is a moment together with the difference to UTC. The day comes from the clock on the wall (`naive_local`), but the time between two answers from the seconds in UTC. So a flight to New York does not make a card younger.
- `#[derive(Clone, Copy)] enum Grade { Again = 1, Hard, … }`: each value has a number, and `grade as u8` gives it. The way back is not free. `from_number` gives an `Option`, because 7 is no grade. In C, a wrong number would just go on.
- `proptest` answers three cards in 60 random ways at random moments in random time zones, and checks that no card is lost.

## 3. Ask the other program

The manual of Anki says how a file has to look. Whether Anki agrees is another question. So a test starts Anki's own library in Python, lets it read our file, and compares every field. Then Anki writes a file, and Quintray reads that. Two programs that understand each other in both directions prove more than one that understands itself.

- Likely question: "Why not `line.split('\t')`?" A question can have a tab, a line break and quotation marks in it. `split` goes through the text letter by letter and remembers one thing: am I between two quotation marks? That is a state machine, the smallest one there is.
- `letters.next_if_eq(&'"')` on a `Peekable` takes the next letter only when it is a quotation mark. So `""` becomes one mark, and a single one ends the field.
- A line that begins with `#` is a comment in Anki. The card "#include does what?" would have disappeared without a word. It stands in quotation marks now. This was on the list of difficult cards before the code was written.
- `ok_or(Error::NoCards)?` turns "there is nothing" (`Option`) into "this went wrong" (`Result`).

## 4. One `impl` in two files

`Library` lives in `library.rs`, but the two methods for cards stand in `source.rs`, in a second `impl Library { … }`. Rust allows as many of them as you like within one crate. So a file can be about one question, "where is the file of this card?", and not about one type.

- `pub(super) index` lets the files beside it use the field, and nobody else. Rust has more steps than public and private: `pub(super)`, `pub(crate)`, `pub`.
- `match (named.next(), named.next())` looks at the first two results at once. `(Some(path), None)` means "exactly one". Counting all of them first would open every file.
- Likely question: "What is a hash good for here?" It is a short name for the content. Two files with the same SHA-256 are the same file, whatever they are called. That is how git finds a file that was moved, too.
- `hash.flatten()` makes one `Option` out of two: "the index knows no such file" and "it was never read" are the same answer here.

## 5. Two ways to one answer

Quintray works out −18 in two's complement as a person does: write 18, flip every digit, add 1. The test gets the answer in another way: it reads the question as a text, puts the number into an `i8`, and lets Rust print its bits. The two share no code. A mistake would have to be made twice, in two different ways, and give the same wrong answer.

- Likely question: "What is property testing?" No list of examples, but a rule that holds for everything: "both ways agree". `proptest` tries it with 10,000 random questions. When one fails, it looks for the smallest one that still fails.
- `i8::from_ne_bytes([byte])` takes the same 8 bits and reads them as a number with a sign. `byte as i8` does the same. In C, a cast like that is where many bugs begin, because it also happens without being asked for.
- `wrapping_add` and `wrapping_mul` say that running over is wanted. A plain `+` would panic in a test build. That is how Rust finds overflows that nobody meant.
- The steps are checked as well: every "12 × 16 + 10 = 202" in them is worked out again. A right answer with a wrong way to it teaches nothing.

## 6. The processor as a witness

0.1 has no end in binary, as 1/3 has none in decimal. So 32 bits hold only a neighbour of it. Quintray finds the bits as on paper: double what is behind the point, write down the 1 or 0 before it, and round the 24th digit. The test asks the processor: `"0.1".parse::<f32>().to_bits()`. They agreed on 20,000 random questions.

- Likely question: "Why is 0.1 + 0.2 not 0.3?" All three are rounded, and the two mistakes add up to another neighbour than the one of 0.3. So nobody compares floats with `==`, and money is counted in whole cents.
- There are no floats in the code that makes these questions. It counts in millionths, with whole numbers. A program that explains rounding must not round by accident.
- Exactly half of the last place goes to the even neighbour. Always up would make every long sum a little too large.
- `f32::to_bits` changes nothing. It gives the same 32 bits another type, and it is not `unsafe`, because every pattern of bits is a valid `u32`.

## 7. The slow way as a judge

A person finds a subnet with blocks: /26 means steps of 64, and 77 falls between 64 and 127. The test does something nobody would do on paper: it starts at the address, walks up and down one by one as long as the first 26 bits stay the same, and looks where it ends. That is slow and simple, and simple code is easy to believe.

- `1 << (32 - prefix)` is a power of two. Shifting left by one place doubles a number, in binary as ten times does in decimal.
- Likely question: "How many hosts fit into a /26?" 32 − 26 = 6 bits are left, 2^6 = 64 addresses, minus the subnet itself and the broadcast address: 62.
- `std::iter::from_fn(move || …)` makes an iterator from a closure. `then_some` ends it: `None` means "no more".
- My first version of the test never ended. It asked how large a /0 is and began to count 4 billion addresses. "Try every prefix" was the mistake, and "every prefix from the old one on" is right.

## 8. A tree and a text

A formula like (A ∨ B) ∧ ¬C is a tree: ∧ at the top, with a part on each side. In Rust that is an `enum` that contains itself.

- Likely question: "Why `Box<Formula>`?" The compiler has to know how large a `Formula` is. One that holds two others directly would be endlessly large. A `Box` is a pointer, and its size is known: 8 bytes. The formula itself lies on the heap.
- `match` on the tree calls itself for the parts (recursion). The compiler checks that no kind of formula was forgotten.
- The test has no tree. It writes the digits of a row into the text, `(0∨1)∧¬0`, and replaces small pieces, `0∨1` by `1`, until one digit is left. Its rules are a table of 24 lines, so it does not even use the `&&` and `||` of Rust.
- Every column in the steps is checked in this way, and not only the answer.

## 9. An hour without a place is only a picture

`NaiveDateTime` in the crate `chrono` is what a clock shows: 23:59 on 14 January. `DateTime<Utc>` is a moment. Between the two stands a time zone, and Rust does not let you forget it, because they are two types. A function that wants a moment does not take the picture of a clock.

- Likely question: "Why save times in UTC?" It has no summer time and no gaps, and two moments can be compared by their numbers. Only the last step, showing it, asks where the person is.
- `from_local_datetime` gives three possible answers: `Single`, `Ambiguous` for the hour that comes twice, and `None` for the one that is skipped. Other languages pick one and say nothing. Here `match` makes me decide.
- `Home` is a parameter, like the clock in step 2. The tests live in Berlin, wherever the PC is.
- A calendar is read in three passes: cut it into entries, understand each one, put those with the same `UID` together. Each pass is simple. One that did all of it would not be.
- `proptest` writes 300 calendars from random pieces, such as an end without a beginning. None may crash Quintray.

## 10. A conversation in the terminal

`quintray cards study` asks and waits for an answer. Two things can go wrong with that. The person may be gone: `read_line` then gives 0 bytes, which is not an error but the end of the input. And the answer may never have been shown, because `print!` without a new line waits in a buffer. `flush` sends it.

- `Option<String>` is the answer of `ask()`. `None` means "stop", for a Q as well as for the end of the input. Whoever calls it writes `let Some(typed) = ask()? else { break };`, and cannot forget the case.
- Likely question: "How do you test a program that asks questions?" The test starts it with `Stdio::piped()` and writes all answers at once. The program does not notice that nobody sits there. `--seed 7` always makes the same questions, so the test knows the answers.
- `(0..most).zip(topics.into_iter().cycle())` takes one topic after the other and begins again after the last. The range ends it.
- The small helpers `said` and `end` were needed in two files, so they have a file of their own now. Copying ten lines twice is fine. Copying them a third time is how two versions of the truth begin.
- A card or a calendar can hold the letters that clear a terminal. `one_line` replaces them, and a test looks for it.

## 11. One database, many hands

The window asks for cards, the calendar is read and an answer is saved, perhaps in the same second. Tauri runs each command on any thread it likes. SQLite's `Connection` may move to another thread (`Send`), but two threads may not use it at once (it is not `Sync`).

- `Mutex<Study>` makes it safe: `lock()` gives a guard, and only the guard can reach the database. When the guard goes out of scope, the lock is open again. Nobody can forget to open it.
- Likely question: "What is the difference between `Send` and `Sync`?" `Send`: it may be given to another thread. `Sync`: many threads may look at it at the same time. The compiler works both out by itself, and refuses the program if I share something that is not `Sync`.
- `OnceLock` opens the database at the first question and not at the start. Whoever never studies waits for nothing.
- On the page, an answer counts for the card it was given to. The second press of a double click comes too early, so one flag (`isBusy`) lets only one thing happen at a time.

## 12. One word for "there is none"

A card has a source page, or it has none. The answer is typed, or it is only turned over. In Rust both are an `Option`, and `ts-rs` writes them for TypeScript as `CardFrom | null` and `Typed | null`.

- Likely question: "How do the two languages stay the same?" The types are written once, in Rust. A test writes them again and compares. If somebody changes a field and forgets the page, the test fails, and then the TypeScript compiler shows every place that has to change.
- `deserialize` is a border. Whatever comes from the page is checked there. After it, a `CardWords` is always whole, and no function behind it has to ask again.
- Deleting is a date in a column, not a `DELETE`. "Bring it back" sets the date to nothing. That is cheaper than a dialog that asks "Are you sure?", and kinder.

## 13. A number that is too large for JavaScript

An exercise is made from a seed, a `u64`. The page keeps the seed and sends it back with the answer, so Rust can make the same exercise again and check it. Nothing has to be remembered in between.

- JavaScript has only `f64` for numbers, and that is exact up to 2⁵³. A `u64` goes up to 2⁶⁴. The last digits would change silently, and the answer would be checked against another question. So the seed travels as text.
- Likely question: "When do you use `parse`?" `"42".parse::<u64>()` gives a `Result`. A seed that is no number becomes an error message here and not a crash.
- The answer is not sent along with the question. It would be in the page, and a page can be looked into. This is no exam, but it costs nothing to do it right.

## 14. Which day is it?

Three days are in the attic. The day of the cards begins at four in the morning, because studying until one at night belongs to the evening before. The day of a deadline begins at midnight, as on the wall. And the day in UTC is a third one, which nobody lives in.

- `new Date("2027-01-31")` in JavaScript means midnight in UTC. In Dhaka that is six in the morning, in New York it is still the 30th. So days are compared as text or as whole days in UTC, and never shown through the clock of the PC.
- In Rust, `NaiveDate` has no hour and no zone, so this mistake cannot be written down.
- Likely question: "What does `Naive` mean in `chrono`?" That it does not know a time zone. It is no insult. For a birthday or a deadline "on Friday" it is the honest type.
- A `.ics` file finds its way to the attic from every room, because it can only be a calendar. A `.txt` could be many things, so the room decides.

## 15. A card that stays the same card

Six cards lie in the attic: three to come and three that are done. After an answer, one card has to fly from the hand to the pile. If I simply drew "the first of the hand" and "the top of the pile" again, every card would change its face and none would fly.

- So a card has a number, its place in the day, and sits on slab `number % 6`. The next card moves up on its own slab, and only the slab that falls off the bottom of the pile becomes a new card.
- This is a ring buffer. Rust has one in `VecDeque`: a block of memory with a start that moves. `push_back` and `pop_front` are fast because nothing is copied.
- Likely question: "`Vec` or `VecDeque` for a queue?" `Vec::remove(0)` moves every other element, so it is O(n). `VecDeque::pop_front` is O(1).
- `%` of a negative number is negative in Rust, in C and in JavaScript. `rem_euclid` in Rust is never negative. In TypeScript I wrote it by hand, and the test with a day that has just begun needs it.
- A test found a loop without an end in my first version. A single letter that was wider than the board was cut again and again. Now a word is cut only while it has more than one letter.

## 16. When is something really written?

A test walks through a whole evening in the real window: a card by hand, two from Anki, a calendar, an answer. Then the program is ended hard, as in the Task Manager. When it starts again, the answer is still there.

- `write()` only gives the bytes to Windows, which keeps them in memory for a while. They survive when the program is killed. When the power goes, they do not. Only `File::sync_all()` waits for the disk.
- Likely question: "What is a write-ahead log?" Each change is first added to the end of a second file, and later moved to its place. A crash in the middle leaves a half line at the end of the log, and the database itself is whole.
- The cards use `synchronous = FULL`: each answer waits for the disk. The index for the search uses `NORMAL`, which can lose the last moments but never breaks. An index can be made again, and an answer cannot.
- The page shows the next card only after Rust has said that the answer is kept. So nobody sees a card go that was lost.

## 17. Two runs are not a measurement

With all five rooms open, the window needed 301 MB, and the limit is 300. I tried five settings, and one of them needed only 279 MB. I nearly kept it. Then I ran it three more times, with the old setting in between: 301, 286 and 292 against 294 and 295. It had been luck.

- Likely question: "How do you know that a change helped?" Measure the old and the new version several times and in turns. If the two groups overlap, nothing is proven.
- What did help was a question: what is in there that nobody needs just now? The picture of the shadows takes 19 MB and is used only while a frame is drawn. At rest it is given back.
- In Rust that would be an `Option`: `take()` gives the value away and leaves `None` behind, and `get_or_insert_with` makes it again when somebody asks. TypeScript has `null` and `??=`, but nothing forces the caller to look.
- Ten thousand cards are searched in 30 ms without an index. SQLite reads them one after the other, and that is fast enough. An index would be one more thing that can be wrong.

## 18. A clock that lies, and a file that never ends

A PC with an empty battery can believe that it is 2099. Whoever answers a card on that evening has "remembered" it for 72 years, and FSRS plans the next question for the year 2140. So answers that lie in the future are left out when the next day is worked out. They stay written down, because nothing is thrown away.

- `.rev()` walks through the answers from the newest to the oldest, and `break` ends at the first one that can be believed. `is_none_or` is the opposite of `is_some_and`: no earlier answer is fine as well.
- A calendar may say "every second, except these million days". It is a short file with a correct rule, and it took minutes. Now each rule has 0.3 seconds, all of them together have 3, and what does not fit is counted and said.
- Likely question: "What is a denial of service, in one file?" A small input that causes very much work. Limits for the size do not help against it. A limit for time does.
- Likely question: "Why was adding tags quadratic?" `Vec::contains` looks at every element, and it was called for every new tag. A `HashSet` beside the `Vec` answers in the same time however many there are, and the `Vec` keeps the order.

## 19. What a compiler cannot see

For Study I deleted a few lines of CSS that seemed to belong to the dark room only. Two other panels used them, and their lists got round dots. No test for behaviour saw it, and no compiler could. The pictures did: 158 of them had changed for a good reason, and a small program told me which ones had changed in a place where they should not.

- Likely question: "Why is Rust so strict about `match`?" Every case has to be there. A new room in `enum Room` stops the build at each place that forgot it, and the compiler gives a list. With names in strings, as in CSS, nobody gives that list.
- `#[non_exhaustive]` is for libraries: it says that more cases may come, so others need a `_` arm. In a program of your own, `_` is a place where a new case gets lost.
- `cargo clippy` warns about code that nobody calls, because in Rust every use has a name that is looked up. `pub` in a library ends that: somebody outside could use it.
- A review needs a fixed order. I looked at all 195 pictures side by side, and not only at the new ones. That is how an old sentence on the first screen was found.

## 20. Five releases, one program

Five rooms are in one program now, and the first one still does what it did in version 0.1. What kept it that way is the border between the parts: `quintray-core` knows nothing about the window, the command line and the window ask it for the same things, and the page sees only the types in `wire.rs`.

- Likely question: "Tell me about a project of yours." Say what it does in one sentence, then one decision and what it cost. For example: every file is written beside its target, checked by a second program and only then renamed. That takes time, and in return Quintray never calls a broken file ready.
- Likely question: "Why Rust?" Files from strangers are read here, and in safe Rust a wrong length in a file is an error and not a hole. The compiler also finds two threads that change the same thing.
- Likely question: "What would you do differently?" Measure memory from the first day. The limit of 300 MB was met three times at the last moment.
- `unsafe` stands in only a few files, those that speak with Windows. `unsafe_code = "deny"` in `Cargo.toml` makes sure that it stays so.
