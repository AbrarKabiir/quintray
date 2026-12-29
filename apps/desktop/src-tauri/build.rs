fn main() {
    // The page is compiled into the program, so the folder has to exist even before the first
    // `npm run build`. Without this a fresh clone could not run `cargo test`.
    if let Err(error) = std::fs::create_dir_all("../dist") {
        println!("cargo::error=could not create apps/desktop/dist: {error}");
    }
    tauri_build::build();
}
