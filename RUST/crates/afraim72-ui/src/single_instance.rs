//! Single instance: a named mutex decides who owns the app, and a named event
//! carries "bring the window back" from a second launch to the first.
//!
//! Launching `afraim72.exe` twice must not start a second engine over the same
//! data dir (the serve.pid / bind checks would refuse it anyway, but the user
//! should get their window raised, not an error dialog).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
use windows_sys::Win32::System::Threading::{
    CreateEventW, CreateMutexW, OpenEventW, SetEvent, WaitForSingleObject,
};

const MUTEX_NAME: &str = "Local\\AFRAIM72.Desktop.SingleInstance";
const EVENT_NAME: &str = "Local\\AFRAIM72.Desktop.Activate";
const EVENT_MODIFY_STATE: u32 = 0x0002;
const WAIT_OBJECT_0: u32 = 0;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Keeps the mutex handle alive for the process lifetime.
pub struct Guard(HANDLE);

impl Drop for Guard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

pub enum Acquired {
    First(Guard),
    Already,
}

pub fn acquire() -> Acquired {
    let name = wide(MUTEX_NAME);
    let h = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    if h.is_null() {
        // Cannot create the guard: behave as the first instance rather than
        // refusing to start. The bind/pidfile checks still protect the data dir.
        return Acquired::First(Guard(h));
    }
    let err = unsafe { GetLastError() };
    if err == ERROR_ALREADY_EXISTS {
        unsafe {
            CloseHandle(h);
        }
        Acquired::Already
    } else {
        Acquired::First(Guard(h))
    }
}

/// Called by the SECOND instance: poke the running one, then exit quietly.
pub fn signal_activation() {
    let name = wide(EVENT_NAME);
    unsafe {
        let ev = OpenEventW(EVENT_MODIFY_STATE, 0, name.as_ptr());
        if !ev.is_null() {
            SetEvent(ev);
            CloseHandle(ev);
        }
    }
}

/// Called by the FIRST instance: run `on_activate` whenever another launch pokes us.
pub fn watch_activation(on_activate: impl Fn() + Send + 'static) {
    let name = wide(EVENT_NAME);
    let ev = unsafe { CreateEventW(std::ptr::null(), 0, 0, name.as_ptr()) };
    if ev.is_null() {
        return;
    }
    let stop = Arc::new(AtomicBool::new(false));
    // HANDLE is a raw pointer: not Send. Carry it as an address and rebuild it
    // inside the thread — the handle stays valid for the process lifetime.
    let ev_addr = ev as isize;
    std::thread::spawn(move || {
        let ev = ev_addr as HANDLE;
        while !stop.load(Ordering::Relaxed) {
            let r = unsafe { WaitForSingleObject(ev, 500) };
            if r == WAIT_OBJECT_0 {
                on_activate();
            }
        }
        unsafe {
            CloseHandle(ev);
        }
    });
}
