//! Quintray's window. It shows what `quintray-core` does and passes on what the person asks for.

use std::error::Error;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::sync::mpsc;
use std::{env, process, thread};

use quintray_core::session::data_folder;
use tauri::window::Color;
use tauri::{
    App, AppHandle, DragDropEvent, Manager, PhysicalSize, RunEvent, Url, Webview, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, Window, WindowEvent,
};
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment;
use windows::Foundation::TypedEventHandler;
use windows::UI::ViewManagement::UISettings;

use crate::desk::Desk;
use crate::news::Page;
use crate::wire::{Drag, text};

mod browser;
mod commands;
mod desk;
mod find_commands;
mod message;
mod news;
mod settings;
mod shelves;
mod study_commands;
pub mod wire;
pub mod wire_find;
pub mod wire_study;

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
            // Without a window nobody would hear of an error, so it is told here.
            let Ok(engine) = browser::environment(&data.join("webview")) else {
                message::tell(message::NO_WEBVIEW);
                process::exit(1);
            };
            if let Err(error) = open(app, page, &data, engine) {
                eprintln!("Quintray could not start: {error}");
                message::tell(message::NO_START);
                process::exit(1);
            }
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
            commands::work,
            commands::glance,
            commands::draw_pages,
            commands::office,
            commands::languages,
            commands::show_languages,
            commands::limits,
            commands::save_limits,
            commands::reset_limits,
            commands::folders,
            commands::pack_list,
            commands::pack_name,
            commands::copy_text,
            commands::cancel,
            commands::cancel_all,
            commands::show,
            commands::save,
            commands::engines,
            commands::show_licences,
            commands::history,
            commands::forget_history,
            find_commands::searched,
            find_commands::add_folders,
            find_commands::remove_folder,
            find_commands::read_photos,
            find_commands::day_first,
            find_commands::photos_are_in,
            find_commands::forget_everything,
            find_commands::not_searched,
            find_commands::search,
            find_commands::open_found,
            find_commands::see_found,
            find_commands::picture_of_found,
            find_commands::pause_index,
            find_commands::look_again,
            study_commands::study_day,
            study_commands::answer_card,
            study_commands::take_back,
            study_commands::compare,
            study_commands::answered_today,
            study_commands::set_aim,
            study_commands::cards,
            study_commands::add_card,
            study_commands::change_card,
            study_commands::delete_card,
            study_commands::bring_back_card,
            study_commands::card_page,
            study_commands::import_cards,
            study_commands::export_cards,
            study_commands::make_exercise,
            study_commands::check_exercise,
            study_commands::deadlines,
            study_commands::import_deadlines,
            study_commands::finish_deadline,
            study_commands::leave_out_deadline,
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

/// Makes everything that lives as long as the window, and then the window.
fn open(
    app: &App,
    page: Page,
    data: &Path,
    engine: ICoreWebView2Environment,
) -> Result<(), Box<dyn Error>> {
    let pictures = app
        .path()
        .picture_dir()
        .or_else(|_| app.path().home_dir())?;
    app.manage(Desk::new(page, data.to_owned(), pictures)?);
    let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
        .title("Quintray")
        // Everything that Quintray keeps on this PC is in one folder.
        .with_environment(engine)
        .on_navigation(is_our_page)
        .inner_size(1440.0, 860.0)
        .min_inner_size(960.0, 640.0)
        .prevent_overflow()
        .center()
        .zoom_hotkeys_enabled(true)
        .background_color(NIGHT)
        .build()?;
    let (sender, prepared) = mpsc::channel();
    let handle = app.handle().clone();
    window.with_webview(move |view| {
        let ready = browser::refuse_strangers(&view)
            .and_then(|()| browser::survive_crashes(&view, move || give_up(handle.clone())));
        // The other end is two lines below.
        let _ = sender.send(ready);
    })?;
    prepared.recv()??;
    app.manage(follow_text_size(window)?);
    Ok(())
}

/// The window is gone for good. Whoever calls this must not wait, so a thread does it.
fn give_up(app: AppHandle) {
    thread::spawn(move || {
        app.state::<Desk>().queue.stop();
        message::tell(message::ENGINE_GONE);
        app.exit(1);
    });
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
