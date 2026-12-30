//! Quintray's window. It shows what `quintray-core` does and passes on what the person asks for.

use std::env;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::mpsc;

use quintray_core::session::data_folder;
use tauri::window::Color;
use tauri::{
    AppHandle, DragDropEvent, Manager, PhysicalSize, RunEvent, Url, Webview, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, Window, WindowEvent,
};
use windows::Foundation::TypedEventHandler;
use windows::UI::ViewManagement::UISettings;

use crate::desk::Desk;
use crate::news::Page;
use crate::wire::{Drag, text};

mod browser;
mod commands;
mod desk;
mod news;
mod settings;
pub mod wire;

/// The colour of the winter sky's darkest part, shown before the page has painted anything.
const NIGHT: Color = Color(0x0b, 0x14, 0x28, 0xff);

/// Opens the window and returns when it is closed.
pub fn run() -> tauri::Result<()> {
    let page = Page::default();
    let listener = page.clone();
    let data = data_folder();
    let mut context = tauri::generate_context!();
    // One copy for each data folder. The name of the usual one stays as it is.
    if env::var_os("QUINTRAY_DATA_DIR").is_some() {
        let mut hash = DefaultHasher::new();
        data.hash(&mut hash);
        let id = &mut context.config_mut().identifier;
        *id = format!("{id}.{:x}", hash.finish());
    }
    tauri::Builder::default()
        // It has to be the first one, so that a second copy ends before it does anything.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            come_forward(app)
        }))
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            let pictures = app
                .path()
                .picture_dir()
                .or_else(|_| app.path().home_dir())?;
            app.manage(Desk::new(page, data.clone(), pictures)?);
            let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title("Quintray")
                // Everything that Quintray keeps on this PC is in one folder.
                .with_environment(browser::environment(&data.join("webview"))?)
                .on_navigation(is_our_page)
                .inner_size(1440.0, 860.0)
                .min_inner_size(960.0, 640.0)
                .prevent_overflow()
                .center()
                .zoom_hotkeys_enabled(true)
                .background_color(NIGHT)
                .build()?;
            let (sender, refuses) = mpsc::channel();
            window.with_webview(move |view| {
                // The other end is two lines below.
                let _ = sender.send(browser::refuse_strangers(&view));
            })?;
            refuses.recv()??;
            app.manage(follow_text_size(window)?);
            Ok(())
        })
        .on_window_event(move |window, event| match event {
            WindowEvent::DragDrop(event) => {
                if let Some(drag) = drag_of(event) {
                    listener.tell_drag(&drag);
                }
            }
            WindowEvent::CloseRequested { api, .. } if !window.state::<Desk>().may_close() => {
                api.prevent_close();
                // The page has a question now. It can be closed from the taskbar too.
                come_forward(window.app_handle());
            }
            WindowEvent::Resized(size) => rest_while_minimised(window, *size),
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            commands::start,
            commands::close,
            commands::stay_open,
            commands::look,
            commands::choose_files,
            commands::choose_folder,
            commands::paste,
            commands::convert,
            commands::cancel,
            commands::cancel_all,
            commands::show,
            commands::save,
            commands::engines,
            commands::show_licences,
            commands::history,
            commands::forget_history,
        ])
        .build(context)?
        .run(|app, event| {
            if let RunEvent::Exit = event
                && let Some(desk) = app.try_state::<Desk>()
            {
                desk.end();
            }
        });
    Ok(())
}

/// The window shows Quintray and nothing else.
fn is_our_page(address: &Url) -> bool {
    match (address.scheme(), address.host_str()) {
        ("http", Some("tauri.localhost")) => true,
        // `npm run tauri dev` brings the page from Vite.
        ("http", Some("localhost")) => tauri::is_dev(),
        _ => false,
    }
}

/// Somebody started Quintray again. One window is enough, so the one that is there comes forward.
fn come_forward(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        // If Windows refuses, the button in the taskbar still leads to it.
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// Windows gives a minimised window no size, and WebView2 does not notice by itself: the page would
/// think that somebody looks at it, and let it snow.
fn rest_while_minimised(window: &Window, size: PhysicalSize<u32>) {
    if let Some(page) = window.app_handle().get_webview_window("main") {
        let page: &Webview = page.as_ref();
        let _ = match (size.width, size.height) {
            (0, 0) => page.hide(),
            _ => page.show(),
        };
    }
}

/// Text and other things without files can be dragged too. They mean nothing here.
fn drag_of(event: &DragDropEvent) -> Option<Drag> {
    match event {
        DragDropEvent::Enter { paths, .. } if !paths.is_empty() => Some(Drag::Over),
        DragDropEvent::Drop { paths, .. } if !paths.is_empty() => Some(Drag::Dropped {
            paths: paths.iter().map(|path| text(path)).collect(),
        }),
        DragDropEvent::Leave | DragDropEvent::Drop { .. } => Some(Drag::Gone),
        _ => None,
    }
}

/// "Text size" in the settings of Windows. WebView2 leaves it to the program to follow it.
fn follow_text_size(window: WebviewWindow) -> windows::core::Result<UISettings> {
    let windows_settings = UISettings::new()?;
    let set = move |settings: &UISettings| {
        let size = settings.TextScaleFactor()?;
        // If this fails, the text is as large as before.
        let _ = window.set_zoom(size);
        windows::core::Result::Ok(())
    };
    set(&windows_settings)?;
    windows_settings.TextScaleFactorChanged(&TypedEventHandler::new(
        move |settings: windows::core::Ref<UISettings>, _| settings.ok().and_then(&set),
    ))?;
    // Whoever drops this stops hearing of changes.
    Ok(windows_settings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri::PhysicalPosition;

    #[test]
    fn only_files_count_as_something_over_the_window() {
        let position = PhysicalPosition::new(1.0, 2.0);
        let paths = vec![r"D:\ছবি.jpg".into()];
        let told = |event| drag_of(&event);
        let over = DragDropEvent::Enter {
            paths: paths.clone(),
            position,
        };
        assert_eq!(told(over), Some(Drag::Over));
        let text = DragDropEvent::Enter {
            paths: vec![],
            position,
        };
        assert_eq!(told(text), None);
        assert_eq!(told(DragDropEvent::Over { position }), None);
        assert_eq!(told(DragDropEvent::Leave), Some(Drag::Gone));
        let text = DragDropEvent::Drop {
            paths: vec![],
            position,
        };
        assert_eq!(told(text), Some(Drag::Gone));
        let dropped = Drag::Dropped {
            paths: vec![r"D:\ছবি.jpg".into()],
        };
        assert_eq!(told(DragDropEvent::Drop { paths, position }), Some(dropped));
    }
}
