//! R6 — the REAL Windows tray icon for `serve --tray` (owner order R6-1,
//! round v2.10-R6), ported from the 13-RUST-LIVE-EXPERIMENT archive
//! (source/afraim72-cli/src/tray_win.rs) into the live serve surface.
//!
//! Windows-only module: a real Shell_NotifyIconW tray icon with the context
//! menu the owner named — إظهار (Show = open the local UI URL; a USER-initiated
//! action from the menu click only — serve itself still never opens a browser
//! on its own) · إخفاء (Hide = hide the serve console window) · خروج (Exit =
//! publishes AppEvent::ExitRequested, the SAME graceful shutdown as the bridge
//! /app/exit rpc: pause all, save, remove serve.pid, exit 0).
//!
//! UNSAFE DISCLOSURE (kept from the archive, approval register R10): this is
//! the project's single unsafe Win32 surface — Shell_NotifyIconW + a message
//! pump cannot be expressed safely. It is cfg(windows)-gated, NEVER compiled by
//! the Linux gate, compile-verified on Windows by the owner's build
//! (BUILD-ON-WINDOWS.ps1), and contains no allocator/pointer tricks: every
//! buffer is a NUL-terminated UTF-16 vector; the only pointer stored in the
//! window is our own leaked context (GWLP_USERDATA).
//!
//! Failure contract (archive, kept verbatim): the tray is spawned on a
//! dedicated thread and NEVER takes the server down — every failure prints a
//! stderr note (visible in serve.log) and the bridge keeps running.
//!
//! GATE-R10.log: ABSENT from the archive as received (no verification/ dir
//! inside 13-RUST-LIVE-EXPERIMENT, zero file matches workspace-wide on
//! 2026-12-05 — only prose mentions in its PROGRESS-R10.md §5). The absence is
//! recorded as FINAL in the R6 report; no gate log is fabricated.

#![cfg(windows)]
#![allow(non_snake_case)]

use std::sync::Arc;

use afraim72_core::app_events::{AppEvent, AppEvents};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::Console::GetConsoleWindow;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    ShellExecuteW, Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE,
    NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging as win32;

const WM_TRAY: u32 = win32::WM_APP + 0x1A72;
const ID_TRAY: u32 = 0xA72;
/// Mouse events carried in LPARAM on WM_TRAY.
const WM_LBUP: usize = 0x0202; // WM_LBUTTONUP
const WM_RBUP: usize = 0x0205; // WM_RBUTTONUP

/// Embedded icon — the SAME .ico the installer ships (RUST/installer/assets),
/// written to %TEMP% for LoadImageW(LR_LOADFROMFILE) exactly like the archive
/// did. Compiled only under cfg(windows).
// R7 fix (measured): the ported archive path resolved to crates/installer/... which does
// not exist in this tree — the ico lives at the WORKSPACE ROOT installer/assets/ (in the
// 13-RUST-LIVE-EXPERIMENT archive it sat inside the crate itself). Three levels up from
// src/ reach the workspace root. Only compiles on a Windows target, so the Linux gate
// never saw it.
const ICON_BYTES: &[u8] = include_bytes!("../../../installer/assets/afraim72.ico");

/// Leaked per-process tray context (only reachable through GWLP_USERDATA).
struct TrayCtx {
    port: u16,
    events: Arc<AppEvents>,
    ico_bytes: &'static [u8],
    /// The three menu words for this process's language — catalogue sentences, resolved
    /// once at startup by `crate::tray::MenuLabels::for_lang`.
    labels: crate::tray::MenuLabels,
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_TRAY {
        let ev = lp as usize;
        if ev == WM_LBUP || ev == WM_RBUP {
            let ptr = win32::GetWindowLongPtrW(hwnd, win32::GWLP_USERDATA) as *const TrayCtx;
            if !ptr.is_null() {
                let mut pt = POINT { x: 0, y: 0 };
                win32::GetCursorPos(&mut pt);
                let menu = win32::CreatePopupMenu();
                if !menu.is_null() {
                    // the owner-named menu, in order, in the user's language
                    for (label, id) in crate::tray::menu_items(&(*ptr).labels) {
                        win32::AppendMenuW(
                            menu,
                            win32::MF_STRING,
                            id,
                            crate::tray::wide_vec(label).as_ptr(),
                        );
                    }
                    win32::SetForegroundWindow(hwnd);
                    // TrackPopupMenu runs its own modal loop — after it returns
                    // the pump continues normally (no PostQuitMessage here;
                    // quitting on menu-close would kill the tray).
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
            let ctx = &*ptr;
            if let Some(action) = crate::tray::action_from_id(wp & 0xFFFF, ctx.port) {
                dispatch_action(hwnd, ctx, &action);
            }
        }
        return 0;
    } else if msg == win32::WM_DESTROY {
        win32::PostQuitMessage(0);
        return 0;
    } else if TASKBAR_CREATED != 0 && msg == TASKBAR_CREATED {
        // Explorer restarted (TaskbarCreated broadcast) — re-add the icon.
        let ptr = win32::GetWindowLongPtrW(hwnd, win32::GWLP_USERDATA) as *const TrayCtx;
        if !ptr.is_null() {
            let _ = tray_add(hwnd, &*ptr);
        }
        return 0;
    }
    win32::DefWindowProcW(hwnd, msg, wp, lp)
}

/// The ONE place menu ids become side effects (R6-1):
/// - Show(port)  → ShellExecuteW "open" on the LOCAL UI URL (the user asked
///   for the app's face; serve's own never-open-a-browser pin is untouched);
/// - Hide        → hide the serve console window (SW_HIDE), app keeps running;
/// - Exit        → publish ExitRequested (the shared graceful shutdown) and
///   end this pump thread; the exit consumer pauses/saves/removes pidfile.
unsafe fn dispatch_action(hwnd: HWND, ctx: &TrayCtx, action: &crate::tray::TrayAction) {
    match action {
        crate::tray::TrayAction::Show(port) => {
            let url = crate::tray::wide_vec(&crate::tray::ui_url(*port));
            // the operation is a UTF-16 string; the byte literal cast to *const u16 was
            // pairs of ASCII bytes read as u16 units, not the word "open".
            let operation = crate::tray::wide_vec("open");
            ShellExecuteW(
                hwnd,
                operation.as_ptr(),
                url.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1, // SW_SHOWNORMAL
            );
        }
        crate::tray::TrayAction::Hide => hide_console(),
        crate::tray::TrayAction::Exit => {
            ctx.events.publish(AppEvent::ExitRequested);
            win32::PostQuitMessage(0);
        }
    }
}

/// Pure decision half of Hide (testable without hiding anything): a null
/// console handle means there is nothing to hide.
fn should_hide_console(hwnd: HWND) -> bool {
    !hwnd.is_null()
}

unsafe fn hide_console() {
    let hwnd = GetConsoleWindow();
    if should_hide_console(hwnd) {
        win32::ShowWindow(hwnd, win32::SW_HIDE);
    }
}

/// Build + post the NOTIFYICONDATAW record (first add AND taskbar re-add).
unsafe fn tray_add(hwnd: HWND, ctx: &TrayCtx) -> Result<(), ()> {
    let tmp = std::env::temp_dir().join("afraim72-tray.ico");
    let hicon: win32::HICON = if std::fs::write(&tmp, ctx.ico_bytes).is_ok() {
        let wide = crate::tray::wide_vec(&tmp.to_string_lossy());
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

    let mut tip = [0u16; 128];
    let text = crate::tray::tip_text(ctx.port);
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
pub fn spawn_tray(port: u16, events: Arc<AppEvents>, labels: crate::tray::MenuLabels) {
    let ctx = Box::leak(Box::new(TrayCtx {
        port,
        events,
        ico_bytes: ICON_BYTES,
        labels,
    }));
    std::thread::spawn(move || unsafe {
        let hinstance = GetModuleHandleW(std::ptr::null());
        let class_name = crate::tray::wide_vec("AFRAIM72Tray");
        let taskbar_created = crate::tray::wide_vec("TaskbarCreated");
        TASKBAR_CREATED = win32::RegisterWindowMessageW(taskbar_created.as_ptr());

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
            eprintln!("[tray] RegisterClassW failed — tray unavailable, serve keeps running");
            return;
        }
        let title = crate::tray::wide_vec("AFRAIM72");
        let hwnd = win32::CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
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
            eprintln!("[tray] CreateWindowExW failed — tray unavailable, serve keeps running");
            return;
        }
        if tray_add(hwnd, ctx).is_err() {
            eprintln!(
                "[tray] Shell_NotifyIconW(NIM_ADD) failed — tray unavailable, serve keeps running"
            );
            return;
        }
        win32::SetWindowLongPtrW(hwnd, win32::GWLP_USERDATA, ctx as *const TrayCtx as isize);

        let mut msg: win32::MSG = std::mem::zeroed();
        while win32::GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            win32::TranslateMessage(&msg);
            win32::DispatchMessageW(&msg);
        }
        // Pump ended (خروج chosen or window destroyed): remove the icon.
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = ID_TRAY;
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        let _ = win32::DestroyWindow(hwnd);
    });
}

static mut TASKBAR_CREATED: u32 = 0;

// ---------------------------------------------------------------------------
// Unit tests for the menu and the actions — compile-gated on Windows exactly
// like the archive ("as before"): they only build where the Win32 surface
// builds. The PURE menu/action table has its own cross-platform tests in
// main.rs `mod tray::tests` (those run in the Linux gate too).
// ---------------------------------------------------------------------------
#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::tray::{self, TrayAction};

    fn arabic_labels() -> tray::MenuLabels {
        tray::MenuLabels {
            show: "إظهار".to_string(),
            hide: "إخفاء".to_string(),
            exit: "خروج".to_string(),
        }
    }

    #[test]
    fn tray_menu_appends_the_three_labels_with_their_stable_ids() {
        let owned = arabic_labels();
        let items = tray::menu_items(&owned);
        let labels: Vec<&str> = items.iter().map(|(l, _)| *l).collect();
        assert_eq!(labels, ["إظهار", "إخفاء", "خروج"]);
        let ids: Vec<usize> = items.iter().map(|(_, i)| *i).collect();
        assert_eq!(
            ids,
            [tray::MENU_SHOW_ID, tray::MENU_HIDE_ID, tray::MENU_EXIT_ID]
        );
        assert_eq!(
            [tray::MENU_SHOW_ID, tray::MENU_HIDE_ID, tray::MENU_EXIT_ID],
            [1001, 1002, 1003]
        );
    }

    #[test]
    fn tray_menu_labels_encode_as_nul_terminated_utf16_for_appendmenuw() {
        for (label, _) in tray::menu_items(&arabic_labels()) {
            let w = tray::wide_vec(label);
            assert!(
                w.len() >= 2 && *w.last().unwrap() == 0,
                "{label} must be NUL-terminated"
            );
            let back = String::from_utf16_lossy(&w[..w.len() - 1]);
            assert_eq!(
                back, *label,
                "utf16 round-trip must preserve the Arabic label"
            );
        }
    }

    #[test]
    fn tray_icon_bytes_carry_the_ico_signature_of_the_shipped_asset() {
        assert!(ICON_BYTES.len() > 4, "an embedded icon must exist");
        assert_eq!(
            &ICON_BYTES[..4],
            &[0x00, 0x00, 0x01, 0x00],
            "ICON_BYTES must be a real .ico"
        );
    }

    #[test]
    fn tray_exit_action_publishes_the_same_exit_event_as_the_bridge_rpc() {
        let events = Arc::new(AppEvents::default());
        let rx = events.subscribe();
        let ctx = TrayCtx {
            port: 8080,
            events: events.clone(),
            ico_bytes: ICON_BYTES,
            labels: arabic_labels(),
        };
        unsafe { dispatch_action(std::ptr::null_mut(), &ctx, &TrayAction::Exit) };
        assert!(
            matches!(rx.try_recv(), Ok(AppEvent::ExitRequested)),
            "خروج must publish ExitRequested — the same graceful shutdown as /app/exit"
        );
    }

    #[test]
    fn tray_show_action_carries_the_local_ui_url_only() {
        assert_eq!(tray::ui_url(8080), "http://127.0.0.1:8080");
        assert!(
            matches!(
                tray::action_from_id(tray::MENU_SHOW_ID, 8080),
                Some(TrayAction::Show(8080))
            ),
            "إظهار = Show(port) — opens the local UI, nothing else"
        );
    }

    #[test]
    fn tray_hide_action_targets_nothing_when_there_is_no_console() {
        // pure decision half only — the real ShowWindow call runs solely in
        // the pump thread, never under `cargo test`.
        assert!(!should_hide_console(std::ptr::null_mut()));
    }
}
