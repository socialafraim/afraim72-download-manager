//! The real Windows tray for the DESKTOP shell.
//!
//! Same three owner-named commands as `afraim72-webui`'s tray (Show · Hide · Exit, ids
//! 1001/1002/1003), but the actions drive THIS app's window: a desktop app's tray must
//! raise its own window. The words come from the catalogue (`t.tray-show`, `t.tray-hide`,
//! `t.tray-exit`) for the language the app is running in, not from a literal here.
//!
//! Event loop: the tray is a thread with its own hidden window and its own
//! `GetMessageW` pump — that is what `Shell_NotifyIconW` needs, and it is why the tray
//! does not need to own the application loop. Every command becomes a `ShellEvent` on
//! the shell's channel; iced owns the loop and receives them as a subscription.
//!
//! UNSAFE DISCLOSURE (same register as webui/src/tray_win.rs, approval R10):
//! Shell_NotifyIconW + a message pump cannot be expressed safely. Every buffer
//! is a NUL-terminated UTF-16 vector; the only pointer stored in the window is
//! our own leaked context (GWLP_USERDATA).
//!
//! Failure contract: the tray is spawned on its own thread and never takes the
//! app down. Every failure prints a stderr note and the window keeps working.

#![allow(non_snake_case)]

use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::mpsc::Sender;

use afraim72_native_ui::ShellEvent;
use windows_sys::core::w;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging as win32;

const WM_TRAY: u32 = win32::WM_APP + 0x1A73;
const ID_TRAY: u32 = 0xA73;
const WM_LBUP: usize = 0x0202;
const WM_RBUP: usize = 0x0205;

pub const MENU_SHOW_ID: usize = 1001;
pub const MENU_HIDE_ID: usize = 1002;
pub const MENU_EXIT_ID: usize = 1003;
/// The tooltip the tray icon has always carried: the product's own name.
///
/// It is not resolved from `t.tray-tooltip` yet even though the catalogue has that key,
/// because three locales translate it (`ar` "مدير التنزيل AFRAIM72", `hi`, `zh`) and
/// renaming the product in the tray is the owner's call, not a wiring detail.
const TOOLTIP_BRAND: &str = "AFRAIM72 Download Manager";

/// The words the tray shows, resolved once for the language the app runs in.
///
/// Every one of them is a catalogue key the interface already carries, resolved through
/// `i18n::t` - the same lookup the screens use, which reads the same data directory this
/// shell loads, so the tray and the window cannot disagree.
pub struct TrayLabels {
    pub show: String,
    pub hide: String,
    pub exit: String,
    pub tooltip: String,
}

impl TrayLabels {
    pub fn for_lang(lang: &str) -> TrayLabels {
        let t = |key: &str| afraim72_core::i18n::t(lang, key);
        TrayLabels {
            show: t("t.tray-show"),
            hide: t("t.tray-hide"),
            exit: t("t.tray-exit"),
            tooltip: TOOLTIP_BRAND.to_string(),
        }
    }

    /// The menu rows in the reference's order. The ids are fixed; only the words move.
    fn items(&self) -> [(&str, usize); 3] {
        [
            (self.show.as_str(), MENU_SHOW_ID),
            (self.hide.as_str(), MENU_HIDE_ID),
            (self.exit.as_str(), MENU_EXIT_ID),
        ]
    }
}

/// Fills a catalogue sentence's `{0}`, `{1}` … placeholders, in order.
///
/// A balloon is drawn on the tray thread, which has no window and no catalogue of its own,
/// so the sentence is resolved where the language is known and filled here. A sentence with
/// more placeholders than values keeps the ones it could not fill, which is how a missing
/// value stays visible instead of turning into a plausible blank.
pub fn fill_template(template: &str, values: &[&str]) -> String {
    let mut out = template.to_string();
    for (i, value) in values.iter().enumerate() {
        out = out.replace(&format!("{{{i}}}"), value);
    }
    out
}

/// The same .ico the installer ships.
const ICON_BYTES: &[u8] = include_bytes!("../../../installer/assets/afraim72.ico");

static TRAY_HWND: AtomicIsize = AtomicIsize::new(0);
static mut TASKBAR_CREATED: u32 = 0;

struct TrayCtx {
    tx: Sender<ShellEvent>,
    ico_bytes: &'static [u8],
    labels: TrayLabels,
}

pub fn wide_vec(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn fill(buf: &mut [u16], s: &str) {
    for (i, c) in s
        .encode_utf16()
        .take(buf.len().saturating_sub(1))
        .enumerate()
    {
        buf[i] = c;
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_TRAY {
        let ev = lp as usize;
        if ev == WM_LBUP || ev == WM_RBUP {
            let ptr = win32::GetWindowLongPtrW(hwnd, win32::GWLP_USERDATA) as *const TrayCtx;
            if !ptr.is_null() {
                // Left click raises the window; right click opens the menu.
                if ev == WM_LBUP {
                    let _ = (*ptr).tx.send(ShellEvent::Show);
                    return 0;
                }
                let mut pt = POINT { x: 0, y: 0 };
                win32::GetCursorPos(&mut pt);
                let menu = win32::CreatePopupMenu();
                if !menu.is_null() {
                    for (label, id) in (*ptr).labels.items() {
                        win32::AppendMenuW(menu, win32::MF_STRING, id, wide_vec(label).as_ptr());
                    }
                    win32::SetForegroundWindow(hwnd);
                    win32::TrackPopupMenu(
                        menu,
                        win32::TPM_LEFTALIGN | win32::TPM_BOTTOMALIGN,
                        pt.x,
                        pt.y,
                        0,
                        hwnd,
                        std::ptr::null(),
                    );
                    win32::DestroyMenu(menu);
                }
            }
            return 0;
        }
    } else if msg == win32::WM_COMMAND {
        let ptr = win32::GetWindowLongPtrW(hwnd, win32::GWLP_USERDATA) as *const TrayCtx;
        if !ptr.is_null() {
            let ev = match wp & 0xFFFF {
                MENU_SHOW_ID => Some(ShellEvent::Show),
                MENU_HIDE_ID => Some(ShellEvent::Hide),
                MENU_EXIT_ID => Some(ShellEvent::Quit),
                _ => None,
            };
            if let Some(ev) = ev {
                let _ = (*ptr).tx.send(ev);
            }
        }
        return 0;
    } else if msg == win32::WM_DESTROY {
        win32::PostQuitMessage(0);
        return 0;
    } else if TASKBAR_CREATED != 0 && msg == TASKBAR_CREATED {
        let ptr = win32::GetWindowLongPtrW(hwnd, win32::GWLP_USERDATA) as *const TrayCtx;
        if !ptr.is_null() {
            let _ = tray_add(hwnd, &*ptr);
        }
        return 0;
    }
    win32::DefWindowProcW(hwnd, msg, wp, lp)
}

unsafe fn tray_add(hwnd: HWND, ctx: &TrayCtx) -> Result<(), ()> {
    let tmp = std::env::temp_dir().join("afraim72-tray.ico");
    let hicon: win32::HICON = if std::fs::write(&tmp, ctx.ico_bytes).is_ok() {
        let wide = wide_vec(&tmp.to_string_lossy());
        win32::LoadImageW(
            std::ptr::null_mut(),
            wide.as_ptr(),
            win32::IMAGE_ICON,
            0,
            0,
            win32::LR_LOADFROMFILE,
        ) as win32::HICON
    } else {
        std::ptr::null_mut()
    };

    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = ID_TRAY;
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = WM_TRAY;
    nid.hIcon = hicon;
    fill(&mut nid.szTip, &ctx.labels.tooltip);
    if Shell_NotifyIconW(NIM_ADD, &nid) == 0 {
        Err(())
    } else {
        Ok(())
    }
}

/// Balloon/toast from the tray icon. Silent no-op if the tray never came up.
pub fn notify(title: &str, body: &str) {
    // The tray thread publishes TRAY_HWND once its window and icon exist. A balloon asked
    // for in the first moments after boot would otherwise be dropped silently, so wait for
    // the icon — bounded, because a tray that never comes up must not block its caller.
    let mut h = TRAY_HWND.load(Ordering::Relaxed);
    let mut waited = 0u32;
    while h == 0 && waited < 40 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        waited += 1;
        h = TRAY_HWND.load(Ordering::Relaxed);
    }
    if h == 0 {
        return;
    }
    unsafe {
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = h as usize as HWND;
        nid.uID = ID_TRAY;
        nid.uFlags = NIF_INFO;
        nid.dwInfoFlags = NIIF_INFO;
        fill(&mut nid.szInfoTitle, title);
        fill(&mut nid.szInfo, body);
        let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

/// Put the icon away and stop the tray thread. Called once, when the window has closed.
///
/// `WM_CLOSE` on the tray's own window is the whole shutdown: the default handler
/// destroys it, `WM_DESTROY` posts the quit message, and the thread's tail deletes the
/// icon and clears `TRAY_HWND` — so `notify` after this point is the silent no-op it
/// already promises to be.
pub fn remove() {
    let h = TRAY_HWND.load(Ordering::Relaxed);
    if h == 0 {
        return;
    }
    unsafe {
        win32::PostMessageW(h as usize as HWND, win32::WM_CLOSE, 0, 0);
    }
}

pub fn spawn(tx: Sender<ShellEvent>, labels: TrayLabels) {
    let ctx = Box::leak(Box::new(TrayCtx {
        tx,
        ico_bytes: ICON_BYTES,
        labels,
    }));
    std::thread::spawn(move || unsafe {
        let hinstance = GetModuleHandleW(std::ptr::null());
        let class_name = wide_vec("AFRAIM72DesktopTray");
        TASKBAR_CREATED = win32::RegisterWindowMessageW(w!("TaskbarCreated"));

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
        if win32::RegisterClassW(&wc) == 0 {
            eprintln!("[tray] RegisterClassW failed — no tray icon, the window still works");
            return;
        }
        let hwnd = win32::CreateWindowExW(
            0,
            class_name.as_ptr(),
            w!("AFRAIM72"),
            0,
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
            eprintln!("[tray] CreateWindowExW failed — no tray icon, the window still works");
            return;
        }
        if tray_add(hwnd, ctx).is_err() {
            eprintln!("[tray] Shell_NotifyIconW(NIM_ADD) failed — no tray icon");
            return;
        }
        win32::SetWindowLongPtrW(hwnd, win32::GWLP_USERDATA, ctx as *const TrayCtx as isize);
        TRAY_HWND.store(hwnd as isize, Ordering::Relaxed);

        let mut msg: win32::MSG = std::mem::zeroed();
        while win32::GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            win32::TranslateMessage(&msg);
            win32::DispatchMessageW(&msg);
        }
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = ID_TRAY;
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        let _ = win32::DestroyWindow(hwnd);
        TRAY_HWND.store(0, Ordering::Relaxed);
    });
}
