//! The browser engine of Windows, WebView2, which draws the window. Left alone it has its own ideas
//! about the network: at each start it asks Microsoft for settings and gives a number for this PC,
//! it looks for a proxy, and it sends a dump when it crashes. Here it is told to talk to nobody. Its
//! sign-in part does not listen and now and then calls Microsoft, see ADR 11.
//!
//! `npm run test:offline` proves it with the engine's own log. A new version of WebView2 comes with
//! Windows Update and may need other orders, so that test belongs to every release.
#![allow(unsafe_code)]

use std::cell::Cell;
use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use tauri::Url;
use tauri::webview::PlatformWebview;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
    COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL, CreateCoreWebView2EnvironmentWithOptions,
    ICoreWebView2_22, ICoreWebView2Environment, ICoreWebView2EnvironmentOptions,
};
use webview2_com::{
    CoreWebView2EnvironmentOptions, CreateCoreWebView2EnvironmentCompletedHandler,
    ProcessFailedEventHandler, WebResourceRequestedEventHandler, take_pwstr, wait_with_pump,
};
use windows::Win32::Foundation::E_POINTER;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::core::{Error, HSTRING, Interface, PCWSTR, PWSTR, Result, w};

const ORDERS: &[&str] = &[
    // No name leads to an address, so there is nowhere to go. The page needs none: it is answered
    // inside the program, before the network is asked. Older engines wrote `~NOTFOUND`, and a new
    // one takes that for the name of a computer.
    "--host-resolver-rules=\"MAP * ^NOTFOUND\"",
    // Otherwise it asks the local network whether there is a proxy.
    "--no-proxy-server",
    // These would only fail, so they are not even tried.
    "--disable-background-networking",
    "--disable-component-update",
    "--disable-domain-reliability",
    "--no-pings",
    // The words and buttons of the page are painted by the processor. They change seldom, and the
    // graphics chip kept 60 to 80 MB for them after each change of room. The house and the last step,
    // putting all layers together, stay with the chip.
    "--disable-gpu-rasterization",
    // The three that wry sets when nobody else does. The last one asks Microsoft about addresses.
    "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection",
];

/// Starts the engine. It keeps its files in `data`.
pub fn environment(data: &Path) -> webview2_com::Result<ICoreWebView2Environment> {
    let (sender, answer) = mpsc::channel();
    let ready = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
        move |result, environment| {
            let environment =
                result.and_then(|()| environment.ok_or_else(|| Error::from(E_POINTER)));
            // Nobody waits any more only if the program is ending.
            let _ = sender.send(environment);
            Ok(())
        },
    ));
    let options = CoreWebView2EnvironmentOptions::default();
    // SAFETY: nobody else has the options yet. The strings live until the call returns, and the
    // call is made on the thread of the window, as WebView2 demands.
    unsafe {
        // The window does this too, but it comes later. A second time does no harm.
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(webview2_com::Error::WindowsError)?;
        options.set_additional_browser_arguments(ORDERS.join(" "));
        // "Custom" means that the program sees to it, and Quintray sends nothing.
        options.set_is_custom_crash_reporting_enabled(true);
        CreateCoreWebView2EnvironmentWithOptions(
            PCWSTR::null(),
            &HSTRING::from(data),
            &ICoreWebView2EnvironmentOptions::from(options),
            &ready,
        )
    }
    .map_err(webview2_com::Error::WindowsError)?;
    wait_with_pump(answer)?.map_err(webview2_com::Error::WindowsError)
}

/// Answers every request to somebody else with "forbidden", before the network hears of it. The
/// orders above are flags that Microsoft may change, and this is not.
pub fn refuse_strangers(view: &PlatformWebview) -> Result<()> {
    let environment = view.environment();
    let refuse = WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        let mut address = PWSTR::null();
        // SAFETY: the engine gives us the address, and `take_pwstr` frees it.
        unsafe {
            args.Request()?.Uri(&mut address)?;
            if !stays_here(&take_pwstr(address)) {
                let no =
                    environment.CreateWebResourceResponse(None, 403, w!("Forbidden"), w!(""))?;
                args.SetResponse(&no)?;
            }
        }
        Ok(())
    }));
    // SAFETY: Tauri calls this on the thread of the window. The engine keeps `refuse` alive.
    unsafe {
        let page = view.controller().CoreWebView2()?;
        // Every address, from the page, from frames and from workers.
        page.cast::<ICoreWebView2_22>()?
            .AddWebResourceRequestedFilterWithRequestSourceKinds(
                w!("*"),
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
            )?;
        page.add_WebResourceRequested(&refuse, &mut 0)
    }
}

/// A page that crashes again so soon will not get better.
const SOON: Duration = Duration::from_secs(10);

/// The page and the engine run in processes of their own and can crash without us. The page is
/// loaded again. `gone` hears of it when that is no use. It must not wait for anything.
pub fn survive_crashes(view: &PlatformWebview, gone: impl Fn() + 'static) -> Result<()> {
    let last = Cell::new(None::<Instant>);
    let look = ProcessFailedEventHandler::create(Box::new(move |page, args| {
        let (Some(page), Some(args)) = (page, args) else {
            return Ok(());
        };
        let mut what = COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED;
        // SAFETY: the engine gives us both, and `what` outlives the call.
        unsafe { args.ProcessFailedKind(&mut what) }?;
        match what {
            COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => gone(),
            COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => {
                let again = last.replace(Some(Instant::now()));
                if again.is_some_and(|at| at.elapsed() < SOON) {
                    gone();
                } else {
                    // SAFETY: this is the thread of the window.
                    unsafe { page.Reload() }?;
                }
            }
            // The others are started again by the engine itself.
            _ => {}
        }
        Ok(())
    }));
    // SAFETY: Tauri calls this on the thread of the window. The engine keeps `look` alive.
    unsafe {
        view.controller()
            .CoreWebView2()?
            .add_ProcessFailed(&look, &mut 0)
    }
}

/// `tauri.localhost` is the page and `ipc.localhost` its way to the program. Both are answered
/// inside the program. An address without a host, such as `data:`, carries its own answer.
fn stays_here(address: &str) -> bool {
    Url::parse(address).is_ok_and(|url| {
        url.host_str()
            .is_none_or(|host| host == "localhost" || host.ends_with(".localhost"))
    })
}

#[cfg(test)]
mod tests {
    use super::stays_here;

    #[test]
    fn only_our_own_addresses_stay_here() {
        for ours in [
            "http://tauri.localhost/index.html",
            "http://ipc.localhost/plan",
            "http://localhost:1420/src/main.tsx",
            "data:image/png;base64,AAAA",
            "blob:http://tauri.localhost/1234",
        ] {
            assert!(stays_here(ours), "{ours}");
        }
        for stranger in [
            "https://192.0.2.1/",
            "https://example.com/",
            "https://localhost.example.com/",
            "https://tauri.localhost@example.com/",
            "https://notlocalhost/",
            "file://server/share/photo.jpg",
            "not an address",
        ] {
            assert!(!stays_here(stranger), "{stranger}");
        }
    }
}
