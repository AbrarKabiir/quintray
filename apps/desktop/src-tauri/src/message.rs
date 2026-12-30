//! A plain message of Windows, for the moments when there is no page that could say it.
#![allow(unsafe_code)]

use windows::Win32::UI::WindowsAndMessaging::{
    MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MessageBoxW,
};
use windows::core::{HSTRING, w};

pub const NO_WEBVIEW: &str = "Quintray cannot show its window. It needs Microsoft Edge WebView2, a \
    part of Windows, which is missing or does not start.\n\nInstall the WebView2 Runtime from \
    Microsoft, or run the installer of Quintray again. Your files are safe.";
pub const NO_START: &str = "Quintray could not start. Please restart Windows and try again. If that \
    does not help, install Quintray again. Your files are safe.";
pub const ENGINE_GONE: &str = "The window of Quintray stopped working, because Microsoft Edge \
    WebView2 has ended. Files that were being converted were stopped. Your originals are safe.\n\n\
    Please start Quintray again.";

/// Returns when the person has read it.
pub fn tell(text: &str) {
    // SAFETY: both strings end with a zero and live until the call returns.
    unsafe {
        let look = MB_OK | MB_ICONWARNING | MB_SETFOREGROUND;
        MessageBoxW(None, &HSTRING::from(text), w!("Quintray"), look);
    }
}
