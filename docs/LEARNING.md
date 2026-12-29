# What each step teaches

One idea per step: the one an interviewer is most likely to ask about, with the place in this repository where you can see it. Steps with no Rust explain a React or browser idea.

## 1a. Workspaces and crates

A crate is the unit Rust compiles: a library or a program. A workspace is a group of crates that share one `Cargo.lock` and one `target` folder.

Quintray has three: `quintray-core` (a library), `quintray-cli` (a program) and `quintray-desktop` (the window). The core does not list Tauri in its `Cargo.toml`, so code in it cannot use Tauri even by accident. The compiler guards the design, not a comment.

- See: `Cargo.toml` at the top, and the three `Cargo.toml` files it names.
- Likely question: "Why split a project into crates?" Boundaries the compiler enforces, code shared by two programs, and faster rebuilds, because only the crates that changed are compiled again.
- Follow-up: "What is the difference between a crate and a module?" Modules divide the inside of one crate. Crates are compiled and versioned separately.
