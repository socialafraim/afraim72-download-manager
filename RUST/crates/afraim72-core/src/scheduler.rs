//! Ported from Scheduler.cs — time-window speed scheduling (alt-speed scheduler).

use chrono::{DateTime, Datelike as _, Timelike as _, Utc};

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ScheduleWindow {
    /// "HH:MM" start, inclusive.
    pub start_hm: String,
    /// "HH:MM" end, exclusive; windows may cross midnight.
    pub end_hm: String,
    /// 0=Sunday .. 6=Saturday (chrono weekday().num_days_from_sunday()).
    pub days: Vec<u8>,
    pub speed_limit_kbps: i32,
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Scheduler {
    pub windows: Vec<ScheduleWindow>,
}

fn parse_hm(s: &str) -> Option<u32> {
    let (h, m) = s.trim().split_once(':')?;
    let h: u32 = h.trim().parse().ok()?;
    let m: u32 = m.trim().parse().ok()?;
    if h > 23 || m > 59 {
        return None;
    }
    Some(h * 60 + m)
}

impl Scheduler {
    /// R2-03: validation used by the settings-write path (settingsWrite/schedulerSet).
    /// Every window must carry a parseable "HH:MM" pair, days inside 0..=6 and a
    /// non-negative limit; anything else is refused by name instead of repaired.
    pub fn validate(&self) -> Result<(), String> {
        for (i, w) in self.windows.iter().enumerate() {
            if parse_hm(&w.start_hm).is_none() {
                return Err(format!(
                    "scheduler window {i}: bad start time {:?} (want HH:MM)",
                    w.start_hm
                ));
            }
            if parse_hm(&w.end_hm).is_none() {
                return Err(format!(
                    "scheduler window {i}: bad end time {:?} (want HH:MM)",
                    w.end_hm
                ));
            }
            for d in &w.days {
                if *d > 6 {
                    return Err(format!(
                        "scheduler window {i}: day {d} is out of range 0..=6 (0=Sunday)"
                    ));
                }
            }
            if w.speed_limit_kbps < 0 {
                return Err(format!(
                    "scheduler window {i}: speed limit must be >= 0 kbps"
                ));
            }
        }
        Ok(())
    }

    pub fn active_window(
        &self,
        at: DateTime<Utc>,
        tz_offset_minutes: i32,
    ) -> Option<&ScheduleWindow> {
        let shifted = at + chrono::Duration::minutes(tz_offset_minutes as i64);
        let day = shifted.weekday().num_days_from_sunday() as u8;
        let minutes = shifted.hour() * 60 + shifted.minute();
        let prev_day = if day == 0 { 6 } else { day - 1 };
        self.windows.iter().find(|w| {
            let (Some(s), Some(e)) = (parse_hm(&w.start_hm), parse_hm(&w.end_hm)) else {
                return false;
            };
            if s <= e {
                w.days.contains(&day) && minutes >= s && minutes < e
            } else if minutes >= s {
                // pre-midnight side: the window starts today
                w.days.contains(&day)
            } else if minutes < e {
                // after-midnight side: belongs to the day the window started
                w.days.contains(&prev_day)
            } else {
                false
            }
        })
    }

    pub fn speed_limit_now(&self, at: DateTime<Utc>, tz_offset_minutes: i32) -> Option<i32> {
        self.active_window(at, tz_offset_minutes)
            .map(|w| w.speed_limit_kbps)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(y: i32, mo: u32, d: u32, h: u32, mi: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(y, mo, d, h, mi, 0).unwrap()
    }
    use chrono::TimeZone as _;

    #[test]
    fn inside_a_window_applies_its_limit() {
        let s = Scheduler {
            windows: vec![ScheduleWindow {
                start_hm: "09:00".into(),
                end_hm: "18:00".into(),
                days: vec![1, 2, 3, 4, 5],
                speed_limit_kbps: 512,
            }],
        };
        let monday = at(2026, 12, 7, 10, 0); // 2026-12-07 is a Monday
        assert_eq!(s.speed_limit_now(monday, 0), Some(512));
        let sunday = at(2026, 12, 6, 10, 0);
        assert_eq!(s.speed_limit_now(sunday, 0), None);
        let saturday = at(2026, 12, 12, 10, 0);
        assert_eq!(s.speed_limit_now(saturday, 0), None);
        let too_early = at(2026, 12, 7, 8, 30);
        assert_eq!(s.speed_limit_now(too_early, 0), None);
    }

    #[test]
    fn midnight_crossing_window_spans_two_days() {
        let s = Scheduler {
            windows: vec![ScheduleWindow {
                start_hm: "23:00".into(),
                end_hm: "06:00".into(),
                days: vec![1, 2],
                speed_limit_kbps: 128,
            }],
        };
        let monday_2330 = at(2026, 12, 7, 23, 30);
        assert_eq!(
            s.speed_limit_now(monday_2330, 0),
            Some(128),
            "inside the pre-midnight side"
        );
        // after-midnight side belongs to the START day: Tuesday 03:00 is Monday's window tail
        let tuesday_0300 = at(2026, 12, 8, 3, 0);
        assert_eq!(s.speed_limit_now(tuesday_0300, 0), Some(128));
        let wednesday_0100 = at(2026, 12, 9, 1, 0);
        // Wednesday 01:00 belongs to Tuesday's window tail (Tuesday is in the list)
        assert_eq!(s.speed_limit_now(wednesday_0100, 0), Some(128));
        // Saturday 23:30 starts a tail whose start day (Saturday) is not in the list
        let saturday_2330 = at(2026, 12, 12, 23, 30);
        assert_eq!(s.speed_limit_now(saturday_2330, 0), None);
    }

    #[test]
    fn bad_hm_strings_are_skipped_not_crashed() {
        let s = Scheduler {
            windows: vec![ScheduleWindow {
                start_hm: "99:99".into(),
                end_hm: "".into(),
                days: vec![1],
                speed_limit_kbps: 1,
            }],
        };
        assert_eq!(s.speed_limit_now(at(2026, 12, 7, 10, 0), 0), None);
    }
}
