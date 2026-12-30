//! Talks to Office through COM, the way Windows lets one program use another. Every object is asked
//! by name, as in a script, so it works with every version of Office.
#![allow(unsafe_code)]

use std::mem::ManuallyDrop;
use std::path::Path;
use std::thread;
use std::time::Duration;

use windows::Win32::Foundation::{
    DISP_E_EXCEPTION, RPC_E_CALL_REJECTED, RPC_E_SERVERCALL_RETRYLATER,
};
use windows::Win32::System::Com::{
    CLSCTX_LOCAL_SERVER, CLSIDFromProgID, COINIT_APARTMENTTHREADED, CoCreateInstance,
    CoInitializeEx, DISPATCH_FLAGS, DISPATCH_METHOD, DISPATCH_PROPERTYGET, DISPATCH_PROPERTYPUT,
    DISPPARAMS, EXCEPINFO, IDispatch,
};
use windows::Win32::System::Ole::DISPID_PROPERTYPUT;
use windows::Win32::System::Variant::VARIANT;
use windows::core::{BSTR, Error, GUID, HSTRING, PCWSTR, Result};

/// The language in which names and numbers are given: English.
const ENGLISH: u32 = 0x409;
/// Office says "busy" while it starts or draws. Half a minute is enough even on a slow PC.
const TRIES: u32 = 150;
const PAUSE: Duration = Duration::from_millis(200);

/// Has to be called once in a thread, before anything else here.
pub fn start() -> Result<()> {
    // SAFETY: the thread is ours and has not used COM yet.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok()
}

/// Something in Office: the program, a document, a list of documents.
pub struct Object(IDispatch);

impl Object {
    /// Starts a program by its COM name.
    pub fn create(name: &str) -> Result<Self> {
        // SAFETY: the text ends with a zero and lives until the call returns.
        let class = unsafe { CLSIDFromProgID(&HSTRING::from(name)) }?;
        // SAFETY: COM was started in this thread, and `class` is a valid number.
        unsafe { CoCreateInstance(&raw const class, None, CLSCTX_LOCAL_SERVER) }.map(Object)
    }

    pub fn get(&self, name: &str) -> Result<VARIANT> {
        self.invoke(name, DISPATCH_PROPERTYGET, Vec::new())
    }

    pub fn number(&self, name: &str) -> Result<i32> {
        i32::try_from(&self.get(name)?)
    }

    pub fn object(&self, name: &str) -> Result<Object> {
        IDispatch::try_from(&self.get(name)?).map(Object)
    }

    pub fn set(&self, name: &str, value: impl Into<VARIANT>) -> Result<()> {
        self.invoke(name, DISPATCH_PROPERTYPUT, vec![value.into()])
            .map(drop)
    }

    pub fn call(&self, name: &str, values: Vec<VARIANT>) -> Result<VARIANT> {
        // Some of these are properties with an argument, and Office does not mind which one we say.
        self.invoke(name, DISPATCH_METHOD | DISPATCH_PROPERTYGET, values)
    }

    pub fn open(&self, name: &str, values: Vec<VARIANT>) -> Result<Object> {
        IDispatch::try_from(&self.call(name, values)?).map(Object)
    }

    fn invoke(&self, name: &str, how: DISPATCH_FLAGS, mut values: Vec<VARIANT>) -> Result<VARIANT> {
        let mut number = 0;
        let wide = HSTRING::from(name);
        let wide = PCWSTR(wide.as_ptr());
        patiently(|| {
            // SAFETY: there is one name and one place for its number, and both outlive the call.
            unsafe {
                self.0.GetIDsOfNames(
                    &GUID::zeroed(),
                    &raw const wide,
                    1,
                    ENGLISH,
                    &raw mut number,
                )
            }
        })?;
        // COM wants the last argument first.
        values.reverse();
        let mut put = DISPID_PROPERTYPUT;
        let is_put = how == DISPATCH_PROPERTYPUT;
        let given = DISPPARAMS {
            rgvarg: values.as_mut_ptr(),
            rgdispidNamedArgs: if is_put {
                &raw mut put
            } else {
                std::ptr::null_mut()
            },
            cArgs: u32::try_from(values.len()).unwrap_or(u32::MAX),
            cNamedArgs: u32::from(is_put),
        };
        let mut answer = VARIANT::default();
        patiently(|| {
            let mut trouble = EXCEPINFO::default();
            // SAFETY: `given` points into `values` and `put`, which live until the end of this
            // function, and the counts are right. `answer` and `trouble` are ours.
            let done = unsafe {
                self.0.Invoke(
                    number,
                    &GUID::zeroed(),
                    ENGLISH,
                    how,
                    &raw const given,
                    Some(&raw mut answer),
                    Some(&raw mut trouble),
                    None,
                )
            };
            done.map_err(|error| explained(error, name, &mut trouble))
        })?;
        Ok(answer)
    }
}

/// Office refuses calls while it is busy, and asks to be called again.
fn patiently(mut call: impl FnMut() -> Result<()>) -> Result<()> {
    for _ in 0..TRIES {
        match call() {
            Err(e) if [RPC_E_CALL_REJECTED, RPC_E_SERVERCALL_RETRYLATER].contains(&e.code()) => {
                thread::sleep(PAUSE);
            }
            other => return other,
        }
    }
    Err(RPC_E_SERVERCALL_RETRYLATER.into())
}

/// Adds Office's own words, which are only for the log.
fn explained(error: Error, name: &str, trouble: &mut EXCEPINFO) -> Error {
    // SAFETY: Windows filled in the three texts, or left them empty. Each is freed here, once.
    let words = unsafe {
        ManuallyDrop::drop(&mut trouble.bstrSource);
        ManuallyDrop::drop(&mut trouble.bstrHelpFile);
        ManuallyDrop::take(&mut trouble.bstrDescription)
    };
    if error.code() == RPC_E_CALL_REJECTED || error.code() == RPC_E_SERVERCALL_RETRYLATER {
        return error;
    }
    let code = if error.code() == DISP_E_EXCEPTION && trouble.scode != 0 {
        windows::core::HRESULT(trouble.scode)
    } else {
        error.code()
    };
    Error::new(code, format!("{name}: {words} {}", error.message()))
}

/// A path as Office takes it. PowerPoint does not know that "/" means the same as "\\".
pub fn path(path: &Path) -> VARIANT {
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    text(&path.to_string_lossy())
}

pub fn text(text: &str) -> VARIANT {
    VARIANT::from(BSTR::from(text))
}

/// Leaves out an argument in the middle.
pub fn left_out() -> VARIANT {
    // This is what Visual Basic sends for it.
    use windows::Win32::System::Variant::{VARIANT_0, VARIANT_0_0, VARIANT_0_0_0, VT_ERROR};
    VARIANT {
        Anonymous: VARIANT_0 {
            Anonymous: ManuallyDrop::new(VARIANT_0_0 {
                vt: VT_ERROR,
                wReserved1: 0,
                wReserved2: 0,
                wReserved3: 0,
                Anonymous: VARIANT_0_0_0 {
                    scode: windows::Win32::Foundation::DISP_E_PARAMNOTFOUND.0,
                },
            }),
        },
    }
}
