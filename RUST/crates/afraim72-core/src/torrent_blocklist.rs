//! torrent_blocklist — P2P plaintext blocklist for peer filtering (the MonoTorrent
//! `BanListParser`/`BanList` half of the C# `TorrentJob.cs` stack), no torrent crate (decision D6).
//!
//! The accepted format is the common P2P plaintext list: one range per line, written
//! `name:from-ip-to-ip`, for example `Spyware:1.2.3.0-1.2.3.255`. `#` comments and blank lines
//! are ignored, and the PeerGuardian/eMule habit of padding IPv4 octets to three digits
//! (`010.000.000.000`) is normalized instead of failing, because std rejects leading zeros.
//! A line that is just `name:ip` becomes a one-address range; anything else is an explicit
//! error naming the line — a blocklist never silently guesses.
//!
//! Lookup honesty: ranges are kept in file order and `is_blocked` scans linearly, checking
//! every range inclusively. This is correct with overlapping/duplicate ranges (a merged or
//! single-probe index would not be), which the spec allows at these sizes; a scanned range
//! can never match across address families.
//!
//! The RPC-facing registry (`configure`/`current`/`error`) is the state the shell's
//! `blocklist`/`blocklistSet`/`blocklistClear` kit RPCs already call: `configure` loads a file
//! into the process-wide list and remembers the chosen path in `torrent-blocklist.json` so the
//! shell can re-apply it on the next start with [`stored_path`]. `record_blocked_attempt` is
//! the engine's counter — it counts only peers the engine actually drops, never guesses.

use serde::{Deserialize, Serialize};
use std::net::{IpAddr, Ipv4Addr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

/// One named blocklist range, inclusive on both ends: `(from, to, name)`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Blocklist {
    ranges: Vec<(IpAddr, IpAddr, String)>,
}

impl Blocklist {
    /// Parses a P2P plaintext list. Every non-comment line must be `name:from-ip-to-ip`
    /// (or `name:ip` for a single address); the first offending line is reported with its
    /// 1-based line number and its text.
    pub fn load_p2p_text(text: &str) -> Result<Blocklist, String> {
        let mut ranges = Vec::new();
        for (index, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((name, rest)) = line.split_once(':') else {
                return Err(format!(
                    "blocklist line {}: '{}' is not 'name:from-ip-to-ip'",
                    index + 1,
                    line
                ));
            };
            let name = name.trim();
            if name.is_empty() {
                return Err(format!(
                    "blocklist line {}: a range needs a name: '{}'",
                    index + 1,
                    line
                ));
            }
            let (from_text, to_text) = match rest.split_once('-') {
                Some((from, to)) => (from.trim(), to.trim()),
                None => (rest.trim(), rest.trim()),
            };
            let from = parse_ip(from_text)
                .map_err(|error| format!("blocklist line {}: {error}", index + 1))?;
            let to = parse_ip(to_text)
                .map_err(|error| format!("blocklist line {}: {error}", index + 1))?;
            // A list may write the ends in either order; store them smallest-first.
            let (from, to) = if from > to { (to, from) } else { (from, to) };
            ranges.push((from, to, name.to_string()));
        }
        Ok(Blocklist { ranges })
    }

    /// True when `ip` falls inside any range, both ends inclusive. An IPv4 address can never
    /// fall inside an IPv6 range and vice versa.
    pub fn is_blocked(&self, ip: IpAddr) -> bool {
        self.ranges
            .iter()
            .any(|(from, to, _)| match (*from, *to, ip) {
                (IpAddr::V4(from), IpAddr::V4(to), IpAddr::V4(ip)) => from <= ip && ip <= to,
                (IpAddr::V6(from), IpAddr::V6(to), IpAddr::V6(ip)) => from <= ip && ip <= to,
                _ => false,
            })
    }

    /// The number of parsed ranges.
    pub fn len(&self) -> usize {
        self.ranges.len()
    }

    /// Whether the list carries no ranges at all.
    pub fn is_empty(&self) -> bool {
        self.ranges.is_empty()
    }

    /// The ranges in file order: `(from, to, name)`.
    pub fn ranges(&self) -> &[(IpAddr, IpAddr, String)] {
        &self.ranges
    }

    /// The source path this snapshot came from (the registry fills it; a list built by
    /// [`Blocklist::load_p2p_text`] alone has none).
    pub fn path(&self) -> String {
        BLOCKLIST_PATH
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Peers the engine has actually dropped because of this list (the live global counter).
    pub fn blocked_attempts(&self) -> u64 {
        BLOCKED_ATTEMPTS.load(Ordering::Relaxed)
    }
}

/// An IPv4 or IPv6 address; the PeerGuardian leading-zero IPv4 form is normalized first.
fn parse_ip(text: &str) -> Result<IpAddr, String> {
    if let Ok(addr) = text.parse::<IpAddr>() {
        return Ok(addr);
    }
    let parts: Vec<&str> = text.split('.').collect();
    let looks_like_dotted_quad = parts.len() == 4
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()));
    if looks_like_dotted_quad {
        let mut octets = [0u8; 4];
        for (index, part) in parts.iter().enumerate() {
            // u32, not u8: "000000010" must survive the parse before the range check
            match part.parse::<u32>() {
                Ok(value) if value <= 255 => octets[index] = value as u8,
                _ => return Err(format!("'{text}' is not a valid IP address")),
            }
        }
        return Ok(IpAddr::V4(Ipv4Addr::from(octets)));
    }
    Err(format!("'{text}' is not a valid IP address"))
}

// ── Registry: the state the shell RPCs already call ─────────────────────────

static BLOCKLIST: Mutex<Option<Blocklist>> = Mutex::new(None);
static BLOCKLIST_PATH: Mutex<String> = Mutex::new(String::new());
static BLOCKLIST_ERROR: Mutex<String> = Mutex::new(String::new());
static BLOCKED_ATTEMPTS: AtomicU64 = AtomicU64::new(0);
const REGISTRY_FILE: &str = "torrent-blocklist.json";

#[derive(Serialize, Deserialize)]
struct StoredBlocklistPath {
    path: String,
}

fn registry_state_path(data_dir: &Path) -> PathBuf {
    data_dir.join(REGISTRY_FILE)
}

fn set_error(message: String) {
    *BLOCKLIST_ERROR
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = message;
}

/// Loads a blocklist file into the process-wide list, or clears it with `None`.
///
/// `Some(path)`: the file is read as P2P text; on success the list and the path are published
/// and the choice is recorded in `<data_dir>/torrent-blocklist.json`; on failure the registry
/// is left empty and [`error`] explains why (explicit English, never a fake empty list that
/// claims to be loaded). `None`: everything is cleared, including the recorded choice.
pub fn configure(path: Option<&str>, data_dir: &Path) {
    match path {
        None => {
            *BLOCKLIST
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
            *BLOCKLIST_PATH
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = String::new();
            set_error(String::new());
            let _ = std::fs::remove_file(registry_state_path(data_dir));
        }
        Some(path) => {
            let trimmed = path.trim();
            let loaded = std::fs::read_to_string(trimmed)
                .map_err(|error| format!("cannot read the blocklist file '{trimmed}': {error}"))
                .and_then(|text| {
                    Blocklist::load_p2p_text(&text).map_err(|error| {
                        format!("the blocklist '{trimmed}' was not loaded: {error}")
                    })
                });
            match loaded {
                Ok(list) => {
                    let count = list.len();
                    *BLOCKLIST
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(list);
                    *BLOCKLIST_PATH
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner()) = trimmed.to_string();
                    set_error(String::new());
                    let state = registry_state_path(data_dir);
                    let payload = StoredBlocklistPath {
                        path: trimmed.to_string(),
                    };
                    if let Ok(bytes) = serde_json::to_vec_pretty(&payload) {
                        if let Err(error) = std::fs::write(&state, bytes) {
                            set_error(format!(
                                "the blocklist is active, but the choice could not be recorded \
                                 in {} : {error}",
                                state.display()
                            ));
                        }
                    }
                    crate::app_log::info(&format!(
                        "blocklist '{trimmed}' loaded with {count} ranges"
                    ));
                }
                Err(error) => {
                    *BLOCKLIST
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
                    *BLOCKLIST_PATH
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner()) = String::new();
                    set_error(error);
                }
            }
        }
    }
}

/// The currently configured list; empty (blocks nothing) when none is loaded or the last load
/// failed.
pub fn current() -> Blocklist {
    BLOCKLIST
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
        .unwrap_or_default()
}

/// Why the last `configure` failed, or "" when the list loaded cleanly.
pub fn error() -> String {
    BLOCKLIST_ERROR
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
}

/// The engine calls this once per peer it actually drops because of the blocklist; nothing
/// else may invent a number.
pub fn record_blocked_attempt() {
    BLOCKED_ATTEMPTS.fetch_add(1, Ordering::Relaxed);
}

/// The blocklist source the shell recorded earlier, so it can be re-applied on start.
pub fn stored_path(data_dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(registry_state_path(data_dir)).ok()?;
    serde_json::from_str::<StoredBlocklistPath>(&text)
        .ok()
        .map(|stored| stored.path)
        .filter(|path| !path.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::MutexGuard;

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("a72block-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// The registry is process-global, so its tests run one at a time.
    static SERIAL: Mutex<()> = Mutex::new(());

    fn serial() -> MutexGuard<'static, ()> {
        SERIAL
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    // ── P2P text parsing ─────────────────────────────────────────────────────

    #[test]
    fn a_p2p_line_parses_into_a_named_range() {
        let list = Blocklist::load_p2p_text("Spyware:1.2.3.0-1.2.3.255").unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(
            list.ranges(),
            &[(
                "1.2.3.0".parse::<IpAddr>().unwrap(),
                "1.2.3.255".parse::<IpAddr>().unwrap(),
                "Spyware".to_string()
            )]
        );
        assert!(list.is_blocked("1.2.3.0".parse().unwrap()));
        assert!(list.is_blocked("1.2.3.128".parse().unwrap()));
        assert!(list.is_blocked("1.2.3.255".parse().unwrap()));
        assert!(!list.is_blocked("1.2.4.0".parse().unwrap()));
    }

    #[test]
    fn comments_and_blank_lines_are_ignored() {
        let text = "# tracking list\n\n   \nAnti-P2P:8.8.8.0-8.8.8.255\n  # trailing comment\n";
        let list = Blocklist::load_p2p_text(text).unwrap();
        assert_eq!(list.len(), 1);
        assert!(list.is_blocked("8.8.8.8".parse().unwrap()));
    }

    #[test]
    fn leading_zero_ipv4_octets_are_normalized() {
        let list = Blocklist::load_p2p_text("Emule:010.000.000.000-010.255.255.255").unwrap();
        assert_eq!(list.len(), 1);
        assert!(list.is_blocked("10.1.2.3".parse().unwrap()));
        assert!(!list.is_blocked("11.0.0.1".parse().unwrap()));
    }

    #[test]
    fn ipv6_ranges_are_supported() {
        let list = Blocklist::load_p2p_text("v6:2001:db8::1-2001:db8::ff").unwrap();
        assert_eq!(list.len(), 1);
        assert!(list.is_blocked("2001:db8::1".parse().unwrap()));
        assert!(list.is_blocked("2001:db8::10".parse().unwrap()));
        assert!(list.is_blocked("2001:db8::ff".parse().unwrap()));
        assert!(!list.is_blocked("2001:db8::100".parse().unwrap()));
    }

    #[test]
    fn mixed_families_never_cross_match() {
        let list =
            Blocklist::load_p2p_text("v6:2001:db8::1-2001:db8::ff\nv4:1.2.3.0-1.2.3.255").unwrap();
        // each address family matches only its own ranges
        assert!(list.is_blocked("1.2.3.4".parse().unwrap()));
        assert!(list.is_blocked("2001:db8::10".parse().unwrap()));
        assert!(!list.is_blocked("4.3.2.1".parse().unwrap()));
        assert!(!list.is_blocked("2001:db9::1".parse().unwrap()));
    }

    #[test]
    fn a_single_address_line_is_a_one_ip_range() {
        let list = Blocklist::load_p2p_text("solo:9.9.9.9").unwrap();
        assert_eq!(list.len(), 1);
        assert!(list.is_blocked("9.9.9.9".parse().unwrap()));
        assert!(!list.is_blocked("9.9.9.8".parse().unwrap()));
    }

    #[test]
    fn reversed_ends_are_stored_smallest_first() {
        let list = Blocklist::load_p2p_text("back:5.5.5.9-5.5.5.1").unwrap();
        assert!(list.is_blocked("5.5.5.5".parse().unwrap()));
        assert_eq!(list.ranges()[0].0, "5.5.5.1".parse::<IpAddr>().unwrap());
    }

    #[test]
    fn a_malformed_line_is_an_error_not_a_guess() {
        let no_colon = Blocklist::load_p2p_text("just some words").unwrap_err();
        assert!(no_colon.contains("line 1"), "{no_colon}");
        assert!(no_colon.contains("just some words"), "{no_colon}");

        let bad_ip = Blocklist::load_p2p_text("name:not-an-ip-1.2.3.4-1.2.3.5").unwrap_err();
        assert!(bad_ip.contains("line 1"), "{bad_ip}");
        assert!(bad_ip.contains("not a valid IP address"), "{bad_ip}");

        let unnamed = Blocklist::load_p2p_text("# ok\n:1.2.3.4-1.2.3.5").unwrap_err();
        assert!(unnamed.contains("line 2"), "{unnamed}");
        assert!(unnamed.contains("needs a name"), "{unnamed}");
    }

    #[test]
    fn an_empty_list_blocks_nothing() {
        let list = Blocklist::load_p2p_text("# nothing but comments\n").unwrap();
        assert!(list.is_empty());
        assert_eq!(list.len(), 0);
        assert!(!list.is_blocked("1.2.3.4".parse().unwrap()));
    }

    #[test]
    fn overlapping_ranges_are_both_checked() {
        let text = "wide:10.0.0.0-10.0.0.9\nlate:10.0.0.5-10.0.0.20\n";
        let list = Blocklist::load_p2p_text(text).unwrap();
        assert_eq!(list.len(), 2);
        // only the second range covers 10.0.0.15 — a single-probe index would miss it
        assert!(list.is_blocked("10.0.0.15".parse().unwrap()));
        assert!(list.is_blocked("10.0.0.5".parse().unwrap()));
        assert!(list.is_blocked("10.0.0.2".parse().unwrap()));
        assert!(!list.is_blocked("10.0.0.21".parse().unwrap()));
    }

    // ── Registry: the RPC-facing state ───────────────────────────────────────

    fn write_list(dir: &Path, text: &str) -> String {
        let path = dir.join("guarding.p2p");
        std::fs::write(&path, text).unwrap();
        path.to_string_lossy().into_owned()
    }

    #[test]
    fn configure_loads_a_file_and_the_registry_reports_it() {
        let _guard = serial();
        let dir = scratch("configure");
        let path = write_list(&dir, "Spyware:1.2.3.0-1.2.3.255\n");

        configure(Some(&path), &dir);
        let list = current();
        assert_eq!(list.len(), 1);
        assert!(list.is_blocked("1.2.3.4".parse().unwrap()));
        assert_eq!(list.path(), path);
        assert_eq!(error(), "");
        assert_eq!(stored_path(&dir).as_deref(), Some(path.as_str()));

        configure(None, &dir);
        assert!(current().is_empty());
        assert_eq!(error(), "");
        assert_eq!(stored_path(&dir), None);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_failed_configure_is_reported_and_leaves_no_list() {
        let _guard = serial();
        let dir = scratch("badfile");
        let path = dir.join("broken.p2p");
        std::fs::write(&path, "not a p2p line").unwrap();

        configure(Some(&path.to_string_lossy()), &dir);
        assert!(current().is_empty());
        let problem = error();
        assert!(problem.contains("was not loaded"), "{problem}");
        assert!(problem.contains("line 1"), "{problem}");
        assert_eq!(stored_path(&dir), None);

        // a missing file is a different explicit error
        configure(Some(&dir.join("missing.p2p").to_string_lossy()), &dir);
        assert!(
            error().contains("cannot read the blocklist file"),
            "{}",
            error()
        );
        configure(None, &dir);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn blocked_attempts_count_only_recorded_drops() {
        let _guard = serial();
        let dir = scratch("attempts");
        configure(None, &dir);
        let before = current().blocked_attempts();
        record_blocked_attempt();
        record_blocked_attempt();
        assert_eq!(current().blocked_attempts(), before + 2);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
