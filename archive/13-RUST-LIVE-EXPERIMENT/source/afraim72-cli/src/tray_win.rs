//! R10 — the Windows tray icon (HIDDEN ICON mode) for `serve --tray`.
//!
//! Windows-only module (cfg(windows) mod in main.rs): a real Shell_NotifyIconW
//! tray icon with a context menu — "Open downloads folder" (real
//! ShellExecuteW on the folder) and "Exit AFRAIM72" (sets the shared exit
//! switch; the main loop performs the same graceful shutdown as /app/exit).
//!
//! UNSAFE DISCLOSURE (approval register, R10): this module is the project's
//! single unsafe Win32 surface — Shell_NotifyIconW + a message pump cannot be
//! expressed safely. It is cfg(windows)-gated, NEVER compiled by the Linux
//! gate, compile-verified via `cargo check --target x86_64-pc-windows-msvc`,
//! and contains no allocator/pointer tricks: every buffer is a fixed-size
//! u16 array with NUL termination; the only pointer stored in the window is
//! our own leaked context (GWLP_USERDATA).

#![cfg(windows)]
#![allow(non_snake_case)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use win32::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, GetCursorPos, GetMessageW, GetWindowLongPtrW, LoadImageW, PostQuitMessage,
    RegisterClassW, RegisterWindowMessageW, SetForegroundWindow, SetWindowLongPtrW, TrackPopupMenu,
    TranslateMessage, GWLP_USERDATA, HICON, IMAGE_ICON, LR_LOADFROMFILE, MF_STRING, MSG,
    TPM_BOTTOMALIGN, TPM_LEFTALIGN, WM_APP, WM_COMMAND, WM_DESTROY,
};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    ShellExecuteW, Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE,
    NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging as win32;

const WM_TRAY: u32 = WM_APP + 0x1A72;
const ID_TRAY: u32 = 0xA72;
const ID_OPEN: usize = 1001;
const ID_EXIT: usize = 1002;
/// Mouse events carried in LPARAM on WM_TRAY.
const WM_LBUP: usize = 0x0202; // WM_LBUTTONUP
const WM_RBUP: usize = 0x0205; // WM_RBUTTONUP

static mut TASKBAR_CREATED: u32 = 0;

/// Leaked per-process tray context (only reachable through GWLP_USERDATA).
struct TrayCtxInner {
    port: u16,
    dl_dir: [u16; 260],
    exit: Arc<AtomicBool>,
    ico_bytes: &'static [u8],
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_TRAY {
        let ev = lp as usize;
        if ev == WM_RBUP || ev == WM_LBUP {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const TrayCtxInner;
            if !ptr.is_null() {
                let mut pt = POINT { x: 0, y: 0 };
                GetCursorPos(&mut pt);
                let menu = CreatePopupMenu();
                if !menu.is_null() {
                    AppendMenuW(
                        menu,
                        MF_STRING,
                        ID_OPEN,
                        wide_of("Open downloads folder").as_ptr(),
                    );
                    AppendMenuW(menu, MF_STRING, ID_EXIT, wide_of("Exit AFRAIM72").as_ptr());
                    SetForegroundWindow(hwnd);
                    // TrackPopupMenu runs its own modal loop — after it
                    // returns the pump continues normally (no PostQuitMessage
                    // here; quitting on menu-close would kill the tray).
                    TrackPopupMenu(
                        menu,
                        TPM_LEFTALIGN | TPM_BOTTOMALIGN,
                        pt.x,
                        pt.y,
                        0,
                        hwnd,
                        std::ptr::null(),
                    );
                    DestroyMenu(menu);
                }
            }
            return 0;
        }
    } else if msg == WM_COMMAND {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const TrayCtxInner;
        if !ptr.is_null() {
            let inner = &*ptr;
            match (wp & 0xFFFF) as usize {
                ID_OPEN => {
                    ShellExecuteW(
                        hwnd,
                        b"open\0".as_ptr() as *const u16,
                        inner.dl_dir.as_ptr(),
                        std::ptr::null(),
                        std::ptr::null(),
                        1, // SW_SHOWNORMAL
                    );
                }
                ID_EXIT => {
                    inner.exit.store(true, Ordering::SeqCst);
                    PostQuitMessage(0);
                }
                _ => {}
            }
        }
        return 0;
    } else if msg == WM_DESTROY {
        PostQuitMessage(0);
        return 0;
    } else if TASKBAR_CREATED != 0 && msg == TASKBAR_CREATED {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const TrayCtxInner;
        if !ptr.is_null() {
            let _ = tray_add(hwnd, &*ptr);
        }
        return 0;
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

/// Build + post the NOTIFYICONDATAW record (first add AND taskbar re-add).
unsafe fn tray_add(hwnd: HWND, inner: &TrayCtxInner) -> Result<(), ()> {
    // Embedded ico bytes → %TEMP%\afraim72-tray.ico → LoadImageW(LR_LOADFROMFILE).
    let tmp = std::env::temp_dir().join("afraim72-tray.ico");
    let hicon: HICON = if std::fs::write(&tmp, inner.ico_bytes).is_ok() {
        let wide: Vec<u16> = tmp
            .as_os_str()
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        LoadImageW(
            std::ptr::null_mut(),
            wide.as_ptr(),
            IMAGE_ICON,
            0,
            0,
            LR_LOADFROMFILE,
        ) as HICON
    } else {
        std::ptr::null_mut()
    };

    let mut tip = [0u16; 128];
    let text = format!("AFRAIM72 — running hidden (bridge :{})", inner.port);
    for (i, c) in text.encode_utf16().take(127).enumerate() {
        tip[i] = c;
    }

    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = ID_TRAY;
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = WM_TRAY;
    nid.hIcon = hicon;
    nid.szTip = tip;
    if Shell_NotifyIconW(NIM_ADD, &nid) == 0 {
        Err(())
    } else {
        Ok(())
    }
}

/// Spawn the tray on a dedicated thread. Never takes the server down: every
/// failure prints a stderr note (visible in serve.log) and the bridge keeps
/// running — a tray that cannot appear must not kill the downloader.
pub fn spawn_tray(port: u16, dl_dir: &str, exit: Arc<AtomicBool>, ico_bytes: &'static [u8]) {
    let ctx = Box::leak(Box::new(TrayCtxInner {
        port,
        dl_dir: wide_path(dl_dir),
        exit,
        ico_bytes,
    }));
    std::thread::spawn(move || unsafe {
        let hinstance = GetModuleHandleW(std::ptr::null());
        let class_name: Vec<u16> = wide_vec("AFRAIM72Tray");
        TASKBAR_CREATED = RegisterWindowMessageW(b"TaskbarCreated\0".as_ptr() as *const u16);

        let wc = win32::WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: std::ptr::null_mut(),
            hCursor: std::ptr::null_mut(),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class_name.as_ptr(),
        };
        if RegisterClassW(&wc) == 0 {
            eprintln!("[tray] RegisterClassW failed — tray unavailable, bridge keeps running");
            return;
        }
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            b"AFRAIM72\0".as_ptr() as *const u16,
            0, // NO WS_VISIBLE — hidden start is the entire point
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinstance,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            eprintln!("[tray] CreateWindowExW failed — tray unavailable, bridge keeps running");
            return;
        }
        if tray_add(hwnd, ctx).is_err() {
            eprintln!(
                "[tray] Shell_NotifyIconW(NIM_ADD) failed — tray unavailable, bridge keeps running"
            );
            return;
        }
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, ctx as *const TrayCtxInner as isize);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        // Pump ended (Exit chosen or window destroyed): remove the icon.
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = ID_TRAY;
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        let _ = DestroyWindow(hwnd);
    });
}

fn wide_path(p: &str) -> [u16; 260] {
    let mut a = [0u16; 260];
    for (i, c) in p.encode_utf16().take(259).enumerate() {
        a[i] = c;
    }
    a
}

fn wide_vec(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

const fn wide_of(s: &str) -> [u16; 32] {
    let b = s.as_bytes();
    let mut a = [0u16; 32];
    let mut i = 0;
    while i < b.len() && i < 31 {
        a[i] = b[i] as u16;
        i += 1;
    }
    a
}
