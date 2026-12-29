//! Quintray's window. It shows what `quintray-core` does and passes on what the person asks for.

use tauri::window::Color;
use tauri::{WebviewUrl, WebviewWindowBuilder};

/// The colour of the winter sky's darkest part, shown before the page has painted anything.
const NIGHT: Color = Color(0x0b, 0x14, 0x28, 0xff);

/// Opens the window and returns when it is closed.
pub fn run() -> tauri::Result<()> {
    tauri::Builder::default()
        .setup(|app| {
            WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title("Quintray")
                .inner_size(1440.0, 860.0)
                .min_inner_size(960.0, 640.0)
                .background_color(NIGHT)
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
}
