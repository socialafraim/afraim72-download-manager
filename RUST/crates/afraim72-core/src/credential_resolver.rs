//! Ported from CredentialResolver.cs — resolve credentials for a URL in priority order:
//! explicit args -> URL userinfo -> settings SiteLogin (host match) -> netrc-style file.
//!
//! R4-TR8 (AR-25): the live call site is the engine's request-preparation/401 seam
//! (download_engine.rs `start()`), which passes the item's credentials as the explicit
//! args so this documented precedence becomes the engine's wire behavior. The netrc
//! convention is a `netrc` file inside the caller's data dir (`data_dir/netrc`) — no
//! ~/.netrc read and no env override exists here; none was invented.

use crate::settings::AppSettings;
use std::path::Path;

pub struct Credentials {
    pub user: String,
    pub password: String,
}

pub fn resolve(
    url: &str,
    settings: &AppSettings,
    data_dir: &Path,
    explicit_user: Option<&str>,
    explicit_pass: Option<&str>,
) -> Result<Option<Credentials>, String> {
    // 1) explicit args win. R4-TR8F (challenge 3-b, probe D2): these are IN-MEMORY
    //    plaintext — the store unprotects `password_storage` at the load boundary
    //    (store.rs Store::new) and settings.rs does the same for site_logins, so
    //    re-running unprotect here would legacy-strip a real password that happens to
    //    start with the marker prefix (`a72plain:...`) and send a corrupted secret on
    //    the wire. Explicit args are used verbatim; unprotect belongs at the at-rest
    //    boundaries only.
    if let (Some(u), Some(p)) = (explicit_user, explicit_pass) {
        return Ok(Some(Credentials {
            user: u.to_string(),
            password: p.to_string(),
        }));
    }
    let parsed = url::Url::parse(url).map_err(|e| e.to_string())?;
    let host = parsed.host_str().unwrap_or("").to_string();
    // 2) URL userinfo — percent-decoded (R4-TR8F, challenge 1-b). The url crate hands
    //    userinfo through percent-encoded (`us%65r:p%40ss`), and these values go onto
    //    the wire verbatim in Basic/Digest, so any user who percent-encodes special
    //    characters (an `@` inside a password) got a silently broken authentication.
    //    The FTP path already decodes (ftp_client.rs decode_percent); the resolver now
    //    matches it (percent_decode below mirrors that exact algorithm).
    if !parsed.username().is_empty() {
        let user = percent_decode(parsed.username());
        let password = percent_decode(parsed.password().unwrap_or(""));
        return Ok(Some(Credentials { user, password }));
    }
    // 3) settings SiteLogin host match (case-insensitive). R4-TR8F (challenge 3-c):
    //    site_logins passwords are unprotected at the settings load boundary
    //    (settings.rs load) — in-memory settings always hold plaintext, exactly like
    //    the store's items — so the value is used verbatim here (no double unprotect).
    for login in &settings.site_logins {
        if login.host.eq_ignore_ascii_case(&host) && !login.user.is_empty() {
            return Ok(Some(Credentials {
                user: login.user.clone(),
                password: login.password_storage.clone(),
            }));
        }
    }
    // 4) netrc-style file in the data dir: machine <host> login <u> password <p>
    let netrc = data_dir.join("netrc");
    if netrc.exists() {
        match std::fs::read_to_string(&netrc) {
            Ok(text) => {
                let scan = parse_netrc(&text);
                // R4-TR8F (challenge 1-c): malformed input is never silently swallowed —
                // every skip is counted and logged (the resolve() signature cannot carry
                // result notes, so app_log is the honest surface).
                if scan.malformed > 0 {
                    crate::app_log::warn(&format!(
                        "netrc: skipped {} malformed or incomplete entr{} (macdef bodies excluded)",
                        scan.malformed,
                        if scan.malformed == 1 { "y" } else { "ies" }
                    ));
                }
                for h in &scan.truncated {
                    crate::app_log::warn(&format!(
                        "netrc: entry for '{h}' skipped — a value with embedded whitespace would be \
                         truncated (standard netrc cannot carry spaces unquoted)"
                    ));
                }
                if let Some((u, p)) = netrc_lookup(&scan.entries, &host) {
                    return Ok(Some(Credentials {
                        user: u,
                        password: p,
                    }));
                }
            }
            Err(e) => {
                // a MISSING file is the normal case (no ~/.netrc read exists here); an
                // unreadable EXISTING file must not disappear silently.
                crate::app_log::warn(&format!(
                    "netrc: {} exists but could not be read: {e}",
                    netrc.display()
                ));
            }
        }
    }
    Ok(None)
}

/// Mirrors ftp_client.rs `decode_percent` (that one is private to the FTP module, and
/// ftp_client.rs is outside this fix's ownership list): percent-decodes %XX byte-wise;
/// invalid escapes pass through unchanged; invalid UTF-8 falls back to lossy.
fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16);
            let lo = (bytes[i + 2] as char).to_digit(16);
            if let (Some(h), Some(l)) = (hi, lo) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

// ─────────────── R4-TR8F (challenge 1-c): the netrc scan ───────────────

/// One netrc entry: an explicit `machine <host>` or the catch-all `default`.
#[derive(Debug, Clone)]
struct NetrcEntry {
    /// None = the `default` catch-all entry.
    host: Option<String>,
    user: Option<String>,
    pass: Option<String>,
    /// A value would be truncated by embedded whitespace — the entry is skipped,
    /// never used with a partial secret.
    suspect: bool,
}

struct NetrcScan {
    entries: Vec<NetrcEntry>,
    /// machine without a host, login/password without a value or outside any entry,
    /// unknown tokens, incomplete entries — every skip is counted (and logged by the
    /// caller).
    malformed: usize,
    /// hosts whose entries were skipped because a value would be truncated.
    truncated: Vec<String>,
}

/// R4-TR8F (challenge 1-c): a LINE-AWARE netrc scan replacing the old
/// split_whitespace tokenizer, which let `macdef` bodies inject winning credentials,
/// bound `default` to the previous machine, truncated space-containing passwords, and
/// swallowed malformed input. What is implemented, precisely:
/// - `macdef <name>`: the macro body is every following line up to (not including) the
///   next blank line (netrc(5)'s null-line terminator); EOF also ends a macro. Macro
///   lines are skipped entirely and can never contribute login/password tokens.
/// - `default`: a real catch-all — explicit machine entries win (first complete match,
///   case-insensitive host); an unmatched host falls back to the FIRST complete
///   `default` entry in file order.
/// - login/password values: standard netrc cannot carry spaces unquoted, so a value
///   followed by garbage is ambiguous. An unknown (non-keyword) token where a keyword
///   was expected marks the CURRENT entry suspect — it is skipped with a logged note
///   and never used with a truncated secret — and is counted as malformed. Keywords
///   that may legitimately continue the same line:
///   machine | default | login | password | macdef | account. A `#`-leading line is a
///   comment (curl's netrc behavior) and is skipped.
/// - malformed lines (`machine` without a host, values outside any entry, unknown
///   tokens, entries with a login but no password or vice versa) are counted in
///   `malformed` — surfaced via app_log by the caller — and parsing continues.
/// - `account <v>` is accepted and ignored (we do not use accounts).
fn parse_netrc(text: &str) -> NetrcScan {
    let mut scan = NetrcScan {
        entries: Vec::new(),
        malformed: 0,
        truncated: Vec::new(),
    };
    let mut cur: Option<NetrcEntry> = None;
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        if line.trim_start().starts_with('#') {
            continue; // comment line (curl's netrc behavior)
        }
        let t: Vec<&str> = line.split_whitespace().collect();
        if t.is_empty() {
            continue; // blank line: never malformed
        }
        let mut i = 0;
        while i < t.len() {
            match t[i] {
                "machine" | "default" => {
                    if let Some(e) = cur.take() {
                        scan.entries.push(e);
                    }
                    if t[i] == "machine" {
                        i += 1;
                        if i < t.len() {
                            cur = Some(NetrcEntry {
                                host: Some(t[i].to_string()),
                                user: None,
                                pass: None,
                                suspect: false,
                            });
                            i += 1;
                        } else {
                            scan.malformed += 1; // machine without a host
                        }
                    } else {
                        cur = Some(NetrcEntry {
                            host: None,
                            user: None,
                            pass: None,
                            suspect: false,
                        });
                        i += 1;
                    }
                }
                "macdef" => {
                    // The macro name and the rest of this line are irrelevant: the body
                    // is every following line up to the next blank line (netrc(5)'s
                    // null-line terminator; EOF also ends a macro). Skip it entirely —
                    // it can never contribute login/password tokens.
                    while let Some(next) = lines.peek() {
                        if next.trim().is_empty() {
                            lines.next(); // the blank line terminates the macro body
                            break;
                        }
                        lines.next(); // macro body line: skipped entirely
                    }
                    break; // this line is fully consumed
                }
                "login" | "password" => {
                    let field = t[i];
                    i += 1;
                    let Some(entry) = cur.as_mut() else {
                        scan.malformed += 1; // value outside any machine/default entry
                        continue;
                    };
                    if i >= t.len() {
                        scan.malformed += 1; // keyword without a value
                        continue;
                    }
                    let value = t[i];
                    i += 1;
                    if field == "login" {
                        entry.user = Some(value.to_string());
                    } else {
                        entry.pass = Some(value.to_string());
                    }
                }
                "account" => {
                    i += 1;
                    if i < t.len() {
                        i += 1; // accepted and ignored
                    }
                }
                _ => {
                    // an unknown token where a keyword was expected: with the old
                    // split_whitespace parser this was silently swallowed — the exact
                    // shape of the `password two words here` truncation trap. Mark the
                    // current entry suspect (never used with a truncated secret) and
                    // count it; parsing continues.
                    scan.malformed += 1;
                    if let Some(entry) = cur.as_mut() {
                        if !entry.suspect {
                            let name = entry.host.clone().unwrap_or_else(|| "default".into());
                            scan.truncated.push(name);
                        }
                        entry.suspect = true;
                    }
                    i += 1;
                }
            }
        }
    }
    if let Some(e) = cur.take() {
        scan.entries.push(e);
    }
    // entries with a login but no password (or vice versa) can never authenticate:
    // count them as malformed instead of silently skipping (challenge B5)
    let before = scan.entries.len();
    scan.entries
        .retain(|e| e.user.is_some() && e.pass.is_some());
    scan.malformed += before - scan.entries.len();
    scan
}

/// First complete explicit machine match (case-insensitive) wins; an unmatched host
/// falls back to the first complete `default` entry (standard netrc catch-all). Suspect
/// (truncation-marked) entries never match.
fn netrc_lookup(entries: &[NetrcEntry], host: &str) -> Option<(String, String)> {
    let mut fallback = None;
    for e in entries {
        if e.suspect {
            continue;
        }
        let (Some(u), Some(p)) = (&e.user, &e.pass) else {
            continue;
        };
        match &e.host {
            Some(h) if h.eq_ignore_ascii_case(host) => return Some((u.clone(), p.clone())),
            None if fallback.is_none() => fallback = Some((u.clone(), p.clone())),
            _ => {}
        }
    }
    fallback
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("a72-cred-{tag}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn explicit_args_win_and_are_used_verbatim() {
        let d = temp_dir("explicit");
        let s = AppSettings::default();
        let c = resolve("https://h.test/f", &s, &d, Some("bob"), Some("secret"))
            .unwrap()
            .unwrap();
        assert_eq!(c.user, "bob");
        assert_eq!(c.password, "secret");
        std::fs::remove_dir_all(d).ok();
    }

    /// R4-TR8F (challenge 3-b, probe D2): explicit args are in-memory plaintext — the
    /// store unprotects at its load boundary, so a second unprotect here legacy-stripped
    /// real passwords that happen to start with a marker prefix and sent a corrupted
    /// secret on the wire. Verbatim means verbatim for the whole marked-looking class.
    #[test]
    fn explicit_args_are_verbatim_even_when_they_look_marked() {
        let d = temp_dir("explicit-marked");
        let s = AppSettings::default();
        let c = resolve(
            "https://h.test/f",
            &s,
            &d,
            Some("bob"),
            Some("a72plain:realpw"),
        )
        .unwrap()
        .unwrap();
        assert_eq!(c.password, "a72plain:realpw");
        let c = resolve(
            "https://h.test/f",
            &s,
            &d,
            Some("bob"),
            Some("a72dpapi:AAAA"),
        )
        .unwrap()
        .unwrap();
        assert_eq!(c.password, "a72dpapi:AAAA");
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn url_userinfo_is_second_priority() {
        let d = temp_dir("userinfo");
        let s = AppSettings::default();
        let c = resolve("https://alice:pw@h.test/f", &s, &d, None, None)
            .unwrap()
            .unwrap();
        assert_eq!(c.user, "alice");
        assert_eq!(c.password, "pw");
        std::fs::remove_dir_all(d).ok();
    }

    /// R4-TR8F (challenge 1-b, probe A2/A3): the url crate hands userinfo through
    /// percent-encoded and the values go onto the wire verbatim — decode them, matching
    /// ftp_client.rs's FTP path. `us%65r` → `user`, `p%40ss` → `p@ss`, and a literal `@`
    /// inside a password arrives percent-encoded from the parser and decodes back.
    #[test]
    fn url_userinfo_percent_encoding_is_decoded() {
        let d = temp_dir("pct");
        let s = AppSettings::default();
        let c = resolve("https://us%65r:p%40ss@h.test/f", &s, &d, None, None)
            .unwrap()
            .unwrap();
        assert_eq!(c.user, "user");
        assert_eq!(c.password, "p@ss");
        let c = resolve("https://user:p@ss@h.test/f", &s, &d, None, None)
            .unwrap()
            .unwrap();
        assert_eq!(c.user, "user");
        assert_eq!(c.password, "p@ss");
        std::fs::remove_dir_all(d).ok();
    }

    /// R4-TR8F (challenge 3-c): site_logins passwords are unprotected at the settings
    /// load boundary (settings.rs), so the resolver uses the in-memory value verbatim —
    /// including a real password that starts with a marker prefix.
    #[test]
    fn site_login_host_match_supplies_credentials_verbatim() {
        let d = temp_dir("site-login");
        let mut s = AppSettings::default();
        s.site_logins.push(crate::models::SiteLogin {
            host: "H.test".into(),
            user: "carol".into(),
            password_storage: "cpw".into(),
        });
        s.site_logins.push(crate::models::SiteLogin {
            host: "m.test".into(),
            user: "bob".into(),
            password_storage: "a72plain:realpw".into(),
        });
        let c = resolve("https://h.test/f", &s, &d, None, None)
            .unwrap()
            .unwrap();
        assert_eq!(c.user, "carol");
        assert_eq!(c.password, "cpw");
        let c = resolve("https://m.test/f", &s, &d, None, None)
            .unwrap()
            .unwrap();
        assert_eq!(
            c.password, "a72plain:realpw",
            "no double unprotect of in-memory plaintext"
        );
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn netrc_machine_block_matches_host() {
        let d = temp_dir("netrc");
        std::fs::write(
            d.join("netrc"),
            "machine other.host login x password y\nmachine h.test login carol password cpw\n",
        )
        .unwrap();
        let s = AppSettings::default();
        let c = resolve("https://h.test/f", &s, &d, None, None)
            .unwrap()
            .unwrap();
        assert_eq!(c.user, "carol");
        assert_eq!(c.password, "cpw");
        std::fs::remove_dir_all(d).ok();
    }

    // ─────────────── R4-TR8F (challenge 1-c): the netrc traps ───────────────

    /// Probe B1/B1b/B1c: `macdef` bodies used to inject winning credentials
    /// (`login evil password evilpw` inside a macro beat the real machine entry).
    /// The macro body is now skipped to its terminating blank line.
    #[test]
    fn netrc_macdef_bodies_are_skipped_and_never_inject_credentials() {
        let d = temp_dir("netrc-macdef");
        // macro AFTER the real entry must not override it (B1)
        std::fs::write(
            d.join("netrc"),
            "machine h.test login real password realpw\nmacdef init\nlogin evil password evilpw\n\n",
        )
        .unwrap();
        let s = AppSettings::default();
        let c = resolve("https://h.test/f", &s, &d, None, None)
            .unwrap()
            .unwrap();
        assert_eq!(c.user, "real");
        assert_eq!(c.password, "realpw");
        // macro with complete creds next to a bare machine entry must not win (B1b)
        let d2 = temp_dir("netrc-macdef-bare");
        std::fs::write(
            d2.join("netrc"),
            "machine h.test\nmacdef init\nlogin evil password evilpw\n\n",
        )
        .unwrap();
        assert!(resolve("https://h.test/f", &s, &d2, None, None)
            .unwrap()
            .is_none());
        // a macro-only file injects nothing (B1c)
        let d3 = temp_dir("netrc-macdef-only");
        std::fs::write(
            d3.join("netrc"),
            "macdef init\nlogin evil password evilpw\n\n",
        )
        .unwrap();
        assert!(resolve("https://h.test/f", &s, &d3, None, None)
            .unwrap()
            .is_none());
        std::fs::remove_dir_all(d).ok();
        std::fs::remove_dir_all(d2).ok();
        std::fs::remove_dir_all(d3).ok();
    }

    /// Probe B2/B2c/B3: `default` is a real catch-all — explicit machine entries win for
    /// their host, and any unmatched host (including one whose only explicit entry is
    /// incomplete) falls back to the first complete default entry.
    #[test]
    fn netrc_default_is_a_real_catch_all_for_unmatched_hosts() {
        let d = temp_dir("netrc-default");
        // B2: explicit wins for its host; default serves every other host
        std::fs::write(
            d.join("netrc"),
            "machine h.test login x password y\ndefault login d password dp\n",
        )
        .unwrap();
        let s = AppSettings::default();
        let c = resolve("https://h.test/f", &s, &d, None, None)
            .unwrap()
            .unwrap();
        assert_eq!((c.user.as_str(), c.password.as_str()), ("x", "y"));
        let c = resolve("https://other.host/f", &s, &d, None, None)
            .unwrap()
            .unwrap();
        assert_eq!((c.user.as_str(), c.password.as_str()), ("d", "dp"));
        // B2c: a bare machine entry does not shadow the default for that host
        let d2 = temp_dir("netrc-default-bare");
        std::fs::write(
            d2.join("netrc"),
            "machine h.test\ndefault login d password dp\n",
        )
        .unwrap();
        let c = resolve("https://h.test/f", &s, &d2, None, None)
            .unwrap()
            .unwrap();
        assert_eq!((c.user.as_str(), c.password.as_str()), ("d", "dp"));
        // B3: a default placed first still serves hosts with no explicit entry
        let d3 = temp_dir("netrc-default-first");
        std::fs::write(d3.join("netrc"), "default login d password dp\n").unwrap();
        let c = resolve("https://unknown.host/f", &s, &d3, None, None)
            .unwrap()
            .unwrap();
        assert_eq!((c.user.as_str(), c.password.as_str()), ("d", "dp"));
        std::fs::remove_dir_all(d).ok();
        std::fs::remove_dir_all(d2).ok();
        std::fs::remove_dir_all(d3).ok();
    }

    /// Probe B6: `password two words here` used to win as ("u","two") — a truncated
    /// secret. Standard netrc cannot carry spaces unquoted, so the ambiguous entry is
    /// skipped with a logged note and a later complete entry for the same host wins.
    #[test]
    fn netrc_space_containing_values_skip_the_entry_and_log_a_note() {
        let d = temp_dir("netrc-spaces");
        std::fs::write(
            d.join("netrc"),
            "machine h.test login u password two words here\nmachine h.test login v password ok\n",
        )
        .unwrap();
        let s = AppSettings::default();
        let c = resolve("https://h.test/f", &s, &d, None, None)
            .unwrap()
            .unwrap();
        assert_eq!(
            (c.user.as_str(), c.password.as_str()),
            ("v", "ok"),
            "the truncated entry is skipped, the complete one wins"
        );
        assert!(
            crate::app_log::recent(500)
                .iter()
                .any(|l| l.contains("would be truncated")),
            "the honest note must be surfaced in the log: {:?}",
            crate::app_log::recent(20)
        );
        std::fs::remove_dir_all(d).ok();
    }

    /// Probe B4/B5: malformed input (machine without a host, values outside any entry,
    /// unknown tokens, login without a password) is skipped WITH a count, logged, and
    /// parsing continues — valid entries still match.
    #[test]
    fn netrc_malformed_lines_are_skipped_with_a_count_and_parsing_continues() {
        let d = temp_dir("netrc-bad");
        std::fs::write(
            d.join("netrc"),
            "machine\nlogin lonely password x\nzzz junk\nmachine h.test login ok password fine\n",
        )
        .unwrap();
        let s = AppSettings::default();
        let c = resolve("https://h.test/f", &s, &d, None, None)
            .unwrap()
            .unwrap();
        assert_eq!((c.user.as_str(), c.password.as_str()), ("ok", "fine"));
        assert!(
            crate::app_log::recent(500)
                .iter()
                .any(|l| l.contains("malformed or incomplete")),
            "the skip count must be surfaced in the log: {:?}",
            crate::app_log::recent(20)
        );
        // login without a password (B5) is an incomplete entry: skipped with a count,
        // not silently returned as a password-less credential
        let d2 = temp_dir("netrc-no-pass");
        std::fs::write(d2.join("netrc"), "machine h.test login carol\n").unwrap();
        assert!(resolve("https://h.test/f", &s, &d2, None, None)
            .unwrap()
            .is_none());
        std::fs::remove_dir_all(d).ok();
        std::fs::remove_dir_all(d2).ok();
    }

    /// Probe B8: host matching is case-insensitive; `#`-leading lines are comments.
    #[test]
    fn netrc_host_match_is_case_insensitive_and_comments_are_ignored() {
        let d = temp_dir("netrc-case");
        std::fs::write(
            d.join("netrc"),
            "# a comment\n# machine fake login no password no\nmachine H.TEST login u password p\n",
        )
        .unwrap();
        let s = AppSettings::default();
        let c = resolve("https://h.test/f", &s, &d, None, None)
            .unwrap()
            .unwrap();
        assert_eq!((c.user.as_str(), c.password.as_str()), ("u", "p"));
        std::fs::remove_dir_all(d).ok();
    }

    #[test]
    fn nothing_matches_returns_none() {
        let d = temp_dir("none");
        let s = AppSettings::default();
        assert!(resolve("https://h.test/f", &s, &d, None, None)
            .unwrap()
            .is_none());
        std::fs::remove_dir_all(d).ok();
    }
}
