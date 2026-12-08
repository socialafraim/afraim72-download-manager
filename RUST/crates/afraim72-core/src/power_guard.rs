//! Ported from PowerGuard.cs — prevent sleep while downloads are active.
#[cfg(windows)]
mod imp {
    use windows_sys::Win32::System::Power::{
        SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED,
    };
    static HELD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    pub fn prevent_sleep() -> bool {
        unsafe {
            let r = SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED);
            HELD.store(r != 0, std::sync::atomic::Ordering::SeqCst);
            r != 0
        }
    }
    pub fn allow_sleep() {
        unsafe {
            SetThreadExecutionState(ES_CONTINUOUS);
        }
        HELD.store(false, std::sync::atomic::Ordering::SeqCst);
    }
    pub fn is_held() -> bool {
        HELD.load(std::sync::atomic::Ordering::SeqCst)
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn prevent_sleep() -> bool {
        // honest no-op: this platform has no supported keep-awake API in this build
        false
    }
    pub fn allow_sleep() {}
    pub fn is_held() -> bool {
        false
    }
}

pub fn prevent_sleep() -> bool {
    imp::prevent_sleep()
}
pub fn allow_sleep() {
    imp::allow_sleep()
}
pub fn is_held() -> bool {
    imp::is_held()
}

#[cfg(test)]
mod tests {
    #[test]
    fn guard_calls_never_panic_and_report_honestly() {
        let held = super::prevent_sleep();
        let reported = super::is_held();
        assert_eq!(held, reported);
        super::allow_sleep();
        assert!(!super::is_held());
    }
}
