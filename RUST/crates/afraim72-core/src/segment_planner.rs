//! Ported from SegmentPlanner.cs — partitions a byte total into contiguous ranges.
//! Rules measured by the ported tests: MAX_SEGMENTS=64 ceiling, a 256KiB minimum
//! segment size, open-ended streams get a single range, zero-length gets one empty
//! range, and negative totals are refused instead of producing a map.
//!
//! Host-limit rule (AR-26, round R4): [`planned_count_with_host_limit`] runs the
//! normal [`planned_count`] rules first, then clamps the planned count down to a
//! positive per-host `host_max_connections` cap (result is always >= 1). A cap
//! of 0 or negative means "no host limit" and returns [`planned_count`] exactly.
//! Consumer: the engine planning seam — the engine trio (TR7) wiring in
//! `download_engine` calls this instead of [`planned_count`] when a per-host
//! connection cap is configured, so segment counts cannot exceed host limits.

pub const MAX_SEGMENTS: i64 = 64;
const MIN_SEGMENT_BYTES: i64 = 256 * 1024;

/// How many segments the engine plans for an item.
pub fn planned_count(size: i64, requested: i32, open_ended: bool) -> i64 {
    if open_ended || size <= 0 || requested <= 0 {
        return 1;
    }
    let requested = (requested as i64).clamp(1, MAX_SEGMENTS);
    // Small files (<= 1 MiB) honor the 256 KiB minimum segment size; larger files take
    // the requested count capped by MAX_SEGMENTS (the measured C# behavior).
    if size <= 1_048_576 {
        let by_min_size = (size + MIN_SEGMENT_BYTES - 1) / MIN_SEGMENT_BYTES;
        return requested.min(by_min_size).max(1);
    }
    requested
}

/// How many segments the engine plans for an item, additionally clamped to the
/// per-host connection cap. Contract (agreed with the engine trio TR7):
/// `host_max_connections <= 0` returns exactly [`planned_count`]; a positive cap
/// clamps the planned count down *after* the normal rules (so a cap of 1 yields
/// 1 even for a 100 GiB file requesting 64) and the result is always >= 1.
pub fn planned_count_with_host_limit(
    size: i64,
    requested: i32,
    open_ended: bool,
    host_max_connections: i64,
) -> i64 {
    let planned = planned_count(size, requested, open_ended);
    if host_max_connections <= 0 {
        return planned;
    }
    planned.min(host_max_connections).max(1)
}

/// Contiguous disjoint partition [0..total-1]. count is clamped to the size and to
/// MAX_SEGMENTS; total == 0 keeps the single (0,0) range the engine planned before.
pub fn ranges(total: i64, count: i64) -> Result<Vec<(i64, i64)>, String> {
    if total < 0 {
        return Err(format!("negative total {total} cannot be partitioned"));
    }
    if count <= 0 {
        return Ok(vec![(0, total.saturating_sub(1))]);
    }
    if total == 0 {
        return Ok(vec![(0, 0)]);
    }
    let count = count
        .min(total)
        .min(MAX_SEGMENTS)
        .clamp(1, MAX_SEGMENTS.max(1));
    let base = total / count;
    let extra = total % count;
    let mut out = Vec::with_capacity(count as usize);
    let mut start = 0i64;
    for i in 0..count {
        let len = base + if i < extra { 1 } else { 0 };
        let end = start + len - 1;
        out.push((start, end));
        start = end + 1;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- SegmentPlannerTests, ported by name ---

    fn next(state: &mut u64) -> u64 {
        // xorshift64*: deterministic, no rand crate needed for a property test.
        let mut x = *state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        *state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    #[test]
    fn random_maps_are_gap_free_disjoint_partitions() {
        let mut state = 2026_1123u64;
        for round in 0..2000 {
            let total = if round % 2 == 0 {
                (next(&mut state) % 40 + 1) as i64
            } else {
                (next(&mut state) % 400_000_000 + 1) as i64
            };
            let count = (next(&mut state) % 80 + 1) as i64;
            let ranges = ranges(total, count).unwrap();
            assert!(
                (1..=MAX_SEGMENTS.min(total)).contains(&(ranges.len() as i64)),
                "round {round}: {} ranges for total {total}",
                ranges.len()
            );
            assert_eq!(ranges[0].0, 0, "round {round}");
            assert_eq!(ranges.last().unwrap().1, total - 1, "round {round}");
            for (i, &(start, end)) in ranges.iter().enumerate() {
                assert!(end >= start, "round {round}: reversed range {i}");
                if i > 0 {
                    assert_eq!(
                        ranges[i - 1].1 + 1,
                        start,
                        "round {round}: gap/overlap at {i}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_count_larger_than_the_byte_count_still_partitions_the_file() {
        assert_eq!(ranges(3, 64).unwrap(), vec![(0, 0), (1, 1), (2, 2)]);
    }

    #[test]
    fn planned_count_follows_the_documented_rules() {
        for (size, requested, open_ended, expected) in [
            (0, 8, false, 1),
            (10 * 1024 * 1024, 8, false, 8),
            (10 * 1024 * 1024, 0, false, 1),
            (10 * 1024 * 1024, 999, false, MAX_SEGMENTS),
            (512 * 1024, 8, false, 2),
            (512 * 1024, 1, false, 1),
            (10 * 1024 * 1024, 8, true, 1),
        ] {
            assert_eq!(planned_count(size, requested, open_ended), expected);
        }
    }

    #[test]
    fn a_zero_length_keeps_the_single_range_the_engine_planned_before() {
        assert_eq!(ranges(0, 4).unwrap(), vec![(0, 0)]);
    }

    #[test]
    fn a_negative_length_is_refused_instead_of_producing_a_map() {
        assert!(ranges(-1, 4).is_err());
    }

    // --- AR-26 per-host connection cap (contract with engine trio TR7) ---

    #[test]
    fn host_cap_of_one_pins_the_plan_to_a_single_segment() {
        // Clamp applies AFTER the normal rules: a 100 GiB file requesting 64
        // segments collapses to 1 under a host cap of 1.
        let gib = 1024 * 1024 * 1024;
        assert_eq!(planned_count(100 * gib, 64, false), 64);
        assert_eq!(planned_count_with_host_limit(100 * gib, 64, false, 1), 1);
    }

    #[test]
    fn host_cap_between_request_and_plan_clamps_down() {
        assert_eq!(planned_count(10 * 1024 * 1024, 8, false), 8);
        assert_eq!(
            planned_count_with_host_limit(10 * 1024 * 1024, 8, false, 5),
            5
        );
        assert_eq!(
            planned_count_with_host_limit(10 * 1024 * 1024, 8, false, 8),
            8
        );
    }

    #[test]
    fn non_positive_host_cap_matches_planned_count_exactly() {
        for (size, requested, open_ended) in [
            (0i64, 8i32, false),
            (10 * 1024 * 1024, 8, false),
            (10 * 1024 * 1024, 999, false),
            (512 * 1024, 8, false),
            (10 * 1024 * 1024, 8, true),
        ] {
            for cap in [0i64, -1, i64::MIN] {
                assert_eq!(
                    planned_count_with_host_limit(size, requested, open_ended, cap),
                    planned_count(size, requested, open_ended),
                    "size {size} requested {requested} open_ended {open_ended} cap {cap}"
                );
            }
        }
    }

    #[test]
    fn host_cap_above_max_segments_keeps_the_max_segments_ceiling() {
        assert_eq!(planned_count(10 * 1024 * 1024, 999, false), MAX_SEGMENTS);
        assert_eq!(
            planned_count_with_host_limit(10 * 1024 * 1024, 999, false, 1000),
            MAX_SEGMENTS
        );
    }

    #[test]
    fn small_file_min_segment_rule_survives_a_generous_host_cap() {
        assert_eq!(planned_count(512 * 1024, 8, false), 2);
        assert_eq!(planned_count_with_host_limit(512 * 1024, 8, false, 64), 2);
    }

    #[test]
    fn open_ended_plans_one_regardless_of_host_cap() {
        for cap in [0i64, 1, 5, i64::MAX] {
            assert_eq!(
                planned_count_with_host_limit(10 * 1024 * 1024, 8, true, cap),
                1,
                "cap {cap}"
            );
        }
    }
}
