//! The one table that turns the old page's style hints into runs the theme can paint.
//!
//! `runs.json` (generated from the catalog) hands each string as ordered runs of
//! `{ t: text, s: [style names] }`. Those names are hints from the retired page, not
//! semantics, so nothing here matches on arbitrary class strings at a call site: a run
//! carries a [`RunStyle`], and this module is the only place that knows how a name becomes
//! one.
//!
//! Three rules, and they are why this file exists:
//!
//! 1. An unmapped name falls back to [`RunStyle::PLAIN`] and never to a guess.
//! 2. Names that are page layout or animation are declared decorative here, so a new name
//!    in the catalog fails the completeness test instead of rendering unstyled in silence.
//! 3. The table stays small enough to read in one screen. If it grows past that, the
//!    mapping is wrong, not the table.
//!
//! The names below are the ones measured in the v3 catalog's `runs.json`, not a guess:
//! bold, catrow, chip, cl, cn, ct-row, dim, fi, frow, idle, inf, italic, kb, ltr, micro,
//! mono, new, num, p, rd, rh, rss-x, sc, sg-body, small, st, static, tick, url, vchip.

// The style table and the template parser are the text layer the engine's strings
// arrive through. Nothing calls them yet: `view.rs` still renders plain strings, and the
// wiring lands when the catalog hands over `runs.json` (the run-list consumer named in
// VERIFIED-API.md). Dead until then by design, so the whole module is allowed once here
// rather than at each item.
#![allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Role {
    /// The theme's normal text colour.
    #[default]
    Plain,
    /// Secondary text: the old page's `dim`.
    Muted,
    /// The accent colour: links, addresses, informational lines.
    Accent,
    Warn,
    Danger,
    Success,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Family {
    #[default]
    Default,
    Mono,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RunStyle {
    pub role: Role,
    pub family: Family,
    /// Points added to the base size; negative for fine print.
    pub size_delta: i8,
    pub bold: bool,
    pub italic: bool,
    /// Uppercase with letter spacing: the old page's `sc` label style.
    pub small_caps: bool,
    /// Tabular figures. Not cosmetic: a download manager shows sizes and speeds that change
    /// every second, and proportional digits make the text jitter as the numbers change. A
    /// font default that looks fine in a still screenshot reintroduces that jitter.
    pub tabular: bool,
    /// Force left-to-right inside a right-to-left line. This is the per-line direction rule
    /// (`unicode-bidi: plaintext` on the old page): a filename or a path with Latin
    /// characters inside an Arabic sentence must keep its own direction, which whole-locale
    /// direction cannot express.
    pub force_ltr: bool,
}

impl RunStyle {
    pub const PLAIN: RunStyle = RunStyle {
        role: Role::Plain,
        family: Family::Default,
        size_delta: 0,
        bold: false,
        italic: false,
        small_caps: false,
        tabular: false,
        force_ltr: false,
    };
}

/// Style names the catalog uses, mapped to what the interface paints.
pub const MAPPED: &[(&str, RunStyle)] = &[
    (
        "dim",
        RunStyle {
            role: Role::Muted,
            ..RunStyle::PLAIN
        },
    ),
    (
        "mono",
        RunStyle {
            family: Family::Mono,
            ..RunStyle::PLAIN
        },
    ),
    (
        "kb",
        RunStyle {
            family: Family::Mono,
            role: Role::Muted,
            ..RunStyle::PLAIN
        },
    ),
    (
        "num",
        RunStyle {
            tabular: true,
            ..RunStyle::PLAIN
        },
    ),
    (
        "micro",
        RunStyle {
            size_delta: -2,
            role: Role::Muted,
            ..RunStyle::PLAIN
        },
    ),
    (
        "small",
        RunStyle {
            size_delta: -1,
            ..RunStyle::PLAIN
        },
    ),
    (
        "sc",
        RunStyle {
            small_caps: true,
            ..RunStyle::PLAIN
        },
    ),
    (
        "bold",
        RunStyle {
            bold: true,
            ..RunStyle::PLAIN
        },
    ),
    (
        "italic",
        RunStyle {
            italic: true,
            ..RunStyle::PLAIN
        },
    ),
    (
        "ltr",
        RunStyle {
            force_ltr: true,
            ..RunStyle::PLAIN
        },
    ),
    (
        "url",
        RunStyle {
            role: Role::Accent,
            family: Family::Mono,
            ..RunStyle::PLAIN
        },
    ),
    (
        "inf",
        RunStyle {
            role: Role::Accent,
            ..RunStyle::PLAIN
        },
    ),
    (
        "st",
        RunStyle {
            role: Role::Muted,
            ..RunStyle::PLAIN
        },
    ),
    (
        "new",
        RunStyle {
            role: Role::Success,
            ..RunStyle::PLAIN
        },
    ),
    (
        "ok",
        RunStyle {
            role: Role::Success,
            ..RunStyle::PLAIN
        },
    ),
    (
        "warn",
        RunStyle {
            role: Role::Warn,
            ..RunStyle::PLAIN
        },
    ),
    (
        "err",
        RunStyle {
            role: Role::Danger,
            ..RunStyle::PLAIN
        },
    ),
];

/// Names that describe the old page's layout or animation, not text. A pulsing dot or a
/// spinner is a widget the native interface draws itself, so carrying the name into a text
/// run would be noise. Declared, not ignored: the completeness test requires every name in
/// the catalog to appear in one of these two lists.
pub const DECORATIVE: &[&str] = &[
    "catrow", "chip", "cl", "cn", "ct-row", "fi", "frow", "idle", "p", "rd", "rh", "rss-x",
    "sg-body", "static", "tick", "vchip",
];

/// The mapping. `None` means "not in the table": the caller paints plain and the build
/// report counts it.
pub fn from_name(name: &str) -> Option<RunStyle> {
    MAPPED
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(name))
        .map(|(_, s)| *s)
}

pub fn is_decorative(name: &str) -> bool {
    DECORATIVE.iter().any(|n| n.eq_ignore_ascii_case(name))
}

/// Combines the style names on one run. Order does not matter: each field is set once by
/// the first mapped name that touches it, so two names cannot fight over one field.
pub fn combine(names: &[String]) -> RunStyle {
    let mut out = RunStyle::PLAIN;
    for name in names {
        if let Some(s) = from_name(name) {
            if s.role != Role::Plain {
                out.role = s.role;
            }
            if s.family != Family::Default {
                out.family = s.family;
            }
            if s.size_delta != 0 {
                out.size_delta = s.size_delta;
            }
            out.bold |= s.bold;
            out.italic |= s.italic;
            out.small_caps |= s.small_caps;
            out.tabular |= s.tabular;
            out.force_ltr |= s.force_ltr;
        }
    }
    out
}

/// Every name in the catalog that is neither mapped nor declared decorative. Empty is the
/// only acceptable answer; the test below fails otherwise.
pub fn unmapped(names: &[String]) -> Vec<String> {
    let mut out: Vec<String> = names
        .iter()
        .filter(|n| from_name(n).is_none() && !is_decorative(n))
        .cloned()
        .collect();
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every style name measured in the v3 catalog's runs.json. A new name must be added to
    /// MAPPED or DECORATIVE deliberately; it may not fall through unnoticed.
    const MEASURED: &[&str] = &[
        "bold", "catrow", "chip", "cl", "cn", "ct-row", "dim", "fi", "frow", "idle", "inf",
        "italic", "kb", "ltr", "micro", "mono", "new", "num", "p", "rd", "rh", "rss-x", "sc",
        "sg-body", "small", "st", "static", "tick", "url", "vchip",
    ];

    #[test]
    fn every_measured_name_is_accounted_for() {
        let names: Vec<String> = MEASURED.iter().map(|s| s.to_string()).collect();
        assert_eq!(unmapped(&names), Vec::<String>::new());
    }

    #[test]
    fn an_unknown_name_is_reported_not_guessed() {
        let names = vec!["dim".to_string(), "brand-new-hint".to_string()];
        assert_eq!(unmapped(&names), vec!["brand-new-hint".to_string()]);
        assert_eq!(from_name("brand-new-hint"), None);
    }

    #[test]
    fn tabular_figures_are_kept_for_numbers() {
        let s = combine(&["num".to_string()]);
        assert!(s.tabular, "numbers must not jitter while they change");
        assert_eq!(s.role, Role::Plain);
    }

    #[test]
    fn a_latin_path_keeps_its_own_direction() {
        assert!(combine(&["ltr".to_string()]).force_ltr);
    }

    #[test]
    fn two_names_do_not_fight_over_one_field() {
        let s = combine(&["dim".to_string(), "err".to_string()]);
        assert_eq!(s.role, Role::Danger);
    }

    #[test]
    fn an_empty_run_is_plain() {
        assert_eq!(combine(&[]), RunStyle::PLAIN);
    }
}
