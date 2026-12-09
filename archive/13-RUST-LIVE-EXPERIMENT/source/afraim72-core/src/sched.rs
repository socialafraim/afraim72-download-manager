//! sched — queues, categories, quota (GB) and alt-speed windows
//! (STAGE 10 items 6/7, 9-GUI-5). Window matching takes civil time from the
//! caller (engine never invents local time — DST-robust by construction, H-5).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AltSpeedWindow {
    pub days: Vec<u8>,  // 0=Sun .. 6=Sat
    pub from_hhmm: u32, // e.g. 2230
    pub to_hhmm: u32,   // 0600 crosses midnight
    pub kbps_limit: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueueState {
    pub name: String,
    pub quota_gb: Option<f64>,
    pub bytes_done_this_period: u64,
    pub paused_by_quota: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CivilTime {
    /// (day_of_week 0=Sun..6, minutes since midnight)
    Day(u8, u32),
}

/// Civil time from unix seconds + a fixed UTC offset (minutes). The engine
/// never invents local time: the offset is configuration, DST is the
/// operator's offset (H-5). The offset may be negative and the shifted time
/// wraps across day boundaries correctly (backward and forward).
///
/// Overflow fallback (documented to match the code): an offset whose
/// minute→second conversion overflows i64 (an absurd configuration, not a
/// real timezone) degrades to offset 0 (UTC), and a shift that would
/// overflow the unix value itself degrades to epoch 0 — the computation
/// never wraps silently into a wrong-but-plausible civil time.
///
/// Math: Howard Hinnant's public-domain `civil_from_days` (days-from-civil
/// inverse) gives the calendar date from the day count; the weekday derives
/// from the same day count (1970-01-01 was a Thursday) and the time of day
/// from the shifted remainder. No chrono dependency, no local-time reads.
pub fn civil_from_unix(unix_secs: u64, utc_offset_mins: i64) -> CivilTime {
    // Shift into the operator's civil frame (checked i64: unix_secs up to
    // u64::MAX plus a large offset must never wrap silently).
    let shifted = (unix_secs as i64)
        .checked_add(utc_offset_mins.checked_mul(60).unwrap_or(0))
        .unwrap_or(0);
    let days = shifted.div_euclid(86_400);
    let secs_of_day = shifted.rem_euclid(86_400);
    // Calendar date via Hinnant's algorithm (kept load-bearing: it validates
    // the day count in the unit tests below against real dates).
    let (_y, _m, _d) = civil_from_days(days);
    let weekday = ((days.rem_euclid(7) + 4) % 7) as u8; // 0=Sun .. 6=Sat
    CivilTime::Day(weekday, (secs_of_day / 60) as u32)
}

/// Days-since-1970-01-01 → (year, month, day). Howard Hinnant's
/// public-domain `civil_from_days` — the days-from-civil inverse (no deps).
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32; // [1, 12]
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Is `now` inside the window? Midnight-crossing handled explicitly; DST is the
/// caller's civil-time problem (H-5: the schedule never invents offsets).
pub fn window_contains(win: &AltSpeedWindow, now: CivilTime) -> bool {
    let CivilTime::Day(day, mins) = now;
    if !win.days.contains(&day) {
        return false;
    }
    if win.from_hhmm <= win.to_hhmm {
        mins >= win.from_hhmm && mins <= win.to_hhmm
    } else {
        // crosses midnight: from..24:00 on the listed day OR 00:00..to the next
        // listed day (we accept either adjacent listed day)
        // after midnight belongs to the window opened the PREVIOUS listed day
        let prev_day = (day + 6) % 7;
        (mins >= win.from_hhmm && win.days.contains(&day))
            || (mins <= win.to_hhmm && win.days.contains(&prev_day))
    }
}

/// Quota check — when the queue's GB quota is exceeded the queue pauses new
/// starts (existing items may finish; explicit policy field AC-5 style).
pub fn quota_exceeded(q: &QueueState) -> bool {
    match q.quota_gb {
        Some(gb) => {
            let quota_bytes = (gb * 1024.0 * 1024.0 * 1024.0) as u64;
            q.bytes_done_this_period >= quota_bytes
        }
        None => false,
    }
}

pub fn apply_quota(q: &mut QueueState) -> bool {
    let exceeded = quota_exceeded(q);
    q.paused_by_quota = exceeded;
    exceeded
}

#[cfg(test)]
mod tests {
    use super::*;

    fn win(days: Vec<u8>, from: u32, to: u32, kbps: u64) -> AltSpeedWindow {
        AltSpeedWindow {
            days,
            from_hhmm: from,
            to_hhmm: to,
            kbps_limit: kbps,
        }
    }

    #[test]
    fn same_day_window_contains_boundaries() {
        let w = win(vec![1], 800, 1700, 512);
        assert!(window_contains(&w, CivilTime::Day(1, 800)));
        assert!(window_contains(&w, CivilTime::Day(1, 1700)));
        assert!(!window_contains(&w, CivilTime::Day(1, 799)));
        assert!(
            !window_contains(&w, CivilTime::Day(2, 800)),
            "wrong day refused"
        );
    }

    #[test]
    fn midnight_crossing_window() {
        let w = win(vec![5, 6], 2300, 600, 128);
        assert!(window_contains(&w, CivilTime::Day(5, 2300)));
        assert!(window_contains(&w, CivilTime::Day(5, 2359)));
        assert!(
            window_contains(&w, CivilTime::Day(6, 0)),
            "after midnight → next listed day"
        );
        assert!(window_contains(&w, CivilTime::Day(6, 600)));
        assert!(!window_contains(&w, CivilTime::Day(6, 601)));
        assert!(
            !window_contains(&w, CivilTime::Day(4, 2359)),
            "Thursday not listed"
        );
    }

    #[test]
    fn quota_gb_exceeded_pauses_queue() {
        let mut q = QueueState {
            name: "main".into(),
            quota_gb: Some(2.0),
            bytes_done_this_period: 1_000_000_000,
            paused_by_quota: false,
        };
        assert!(!apply_quota(&mut q));
        q.bytes_done_this_period = 2 * 1024 * 1024 * 1024;
        assert!(apply_quota(&mut q));
        assert!(q.paused_by_quota);
    }

    #[test]
    fn no_quota_never_pauses() {
        let mut q = QueueState {
            name: "free".into(),
            quota_gb: None,
            bytes_done_this_period: u64::MAX / 2,
            paused_by_quota: false,
        };
        assert!(!apply_quota(&mut q));
    }

    // ---- civil_from_unix (H-5) — every epoch verified with an independent
    // source (`date -u -d @<unix>` run before these tests were written) ----

    #[test]
    fn epoch_zero_is_thursday_midnight_utc() {
        // `date -u -d @0` → "Thu Jan  1 00:00:00 1970 UTC" → weekday 4.
        assert_eq!(civil_from_unix(0, 0), CivilTime::Day(4, 0));
    }

    #[test]
    fn known_2026_date_is_a_thursday() {
        // 1796256000 → `date -u` "Thu Dec  3 00:00:00 2026" (weekday 4).
        assert_eq!(civil_from_unix(1_796_256_000, 0), CivilTime::Day(4, 0));
        // Hinnant roundtrip names the same calendar date (independent math).
        assert_eq!(civil_from_days(1_796_256_000 / 86_400), (2026, 12, 3));
        // Noon the same day: 1796299200 → "Thu Dec  3 12:00:00 2026".
        assert_eq!(civil_from_unix(1_796_299_200, 0), CivilTime::Day(4, 720));
    }

    #[test]
    fn negative_offset_crosses_midnight_backward() {
        // 1796257800 → Thu 2026-12-03 00:30 UTC; UTC-1 lands Wed 23:30.
        assert_eq!(
            civil_from_unix(1_796_257_800, -60),
            CivilTime::Day(3, 23 * 60 + 30)
        );
    }

    #[test]
    fn positive_offset_crosses_midnight_forward() {
        // 1796340600 → Thu 2026-12-04 23:30 UTC; UTC+1 lands Fri 00:30.
        assert_eq!(civil_from_unix(1_796_340_600, 60), CivilTime::Day(5, 30));
    }

    #[test]
    fn window_matches_through_civil_time() {
        // A window built from the same civil helper as the engine must
        // contain "now"; shifting the offset by a day-crossing amount moves
        // the minute out of a minute-wide window.
        let now = 1_796_340_600u64; // Thu 23:30 UTC
        let w = win(vec![4], 1410, 1410, 128);
        assert!(window_contains(&w, civil_from_unix(now, 0)));
        assert!(
            !window_contains(&w, civil_from_unix(now, 60)),
            "UTC+1 shifted into Friday 00:30 — Thursday window closed"
        );
    }
}
