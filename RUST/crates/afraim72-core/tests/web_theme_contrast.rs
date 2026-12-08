//! v2.18.3 — theme contrast is measured, not eyeballed.
//!
//! The shipped kit (`RUST/web/index.html`) carries the token sets and the theme map.
//! This test parses them straight out of that file and asserts a WCAG contrast floor
//! for every theme, in light and in dark, so a token edit that makes text disappear
//! fails here instead of in the user's window:
//!
//!   * body text on every surface it is drawn on           >= 4.5:1
//!   * the primary button label on its own fill            >= 4.5:1
//!   * the accent used as text on a card                   >= 4.5:1
//!   * the status inks on their soft fills                 >= 4.5:1
//!
//! A missing token is a failure too: a surface that stopped being themed is exactly
//! how text vanished before this release.

use std::collections::HashMap;

const HTML: &str = include_str!("../../../web/index.html");

/// The tokens a themed surface can be drawn from, and the floor each pair must clear.
const PAIRS: [(&str, &str); 14] = [
    ("txt", "bg"),
    ("txt", "card"),
    ("txt2", "card"),
    ("txt2", "surface2"),
    ("txt3", "card"),
    ("txt3", "surface2"),
    ("ink2", "surface2"),
    ("ink3", "surface4"),
    ("accInk", "accSoft"),
    ("goodInk", "goodSoft"),
    ("badInk", "badSoft"),
    ("warnInk", "warnSoft"),
    ("onAcc", "accBtn"),
    ("accText", "card"),
];
const FLOOR: f64 = 4.5;

#[derive(Debug)]
struct Theme {
    label: String,
    btn: String,
    on: String,
    text: String,
    acc: String,
    dark: bool,
}

/// The `:root` token set, taken as the region between `:root{` and the dark override.
fn root_region(html: &str) -> &str {
    let start = html
        .find(":root{")
        .expect("the :root token block is missing from the kit")
        + ":root{".len();
    let end = html[start..]
        .find("#app.dark{")
        .map(|i| start + i)
        .unwrap_or(html.len());
    &html[start..end]
}

/// The dark token set: the `#app.dark{` rule's own body (the next rule starts after it).
fn dark_region(html: &str) -> &str {
    let start = html
        .find("#app.dark{")
        .expect("the #app.dark token block is missing from the kit")
        + "#app.dark{".len();
    let rest = &html[start..];
    let end = rest.find('}').unwrap_or(rest.len());
    &rest[..end]
}

/// Every `--name:#rrggbb` declaration in a region. Scanned by hand so CRLF checkouts,
/// comments and multi-declaration lines cannot shift the parse.
fn tokens(region: &str) -> HashMap<String, String> {
    let b = region.as_bytes();
    let mut map = HashMap::new();
    let mut i = 0usize;
    while i + 3 < b.len() {
        if b[i] == b'-' && b[i + 1] == b'-' {
            let mut j = i + 2;
            while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'-') {
                j += 1;
            }
            if j < b.len() && b[j] == b':' {
                let name = &region[i + 2..j];
                let mut k = j + 1;
                while k < b.len() && (b[k] == b' ' || b[k] == b'\t') {
                    k += 1;
                }
                if k + 7 <= b.len()
                    && b[k] == b'#'
                    && b[k + 1..k + 7].iter().all(u8::is_ascii_hexdigit)
                {
                    map.insert(name.to_string(), region[k..k + 7].to_string());
                }
            }
            i = j;
        } else {
            i += 1;
        }
    }
    map
}

fn field(entry: &str, name: &str) -> Option<String> {
    let pat = format!("{name}:\"");
    let i = entry.find(&pat)? + pat.len();
    let rest = &entry[i..];
    let j = rest.find('"')?;
    Some(rest[..j].to_string())
}

fn themes(html: &str) -> Vec<Theme> {
    let i = html
        .find("const THEMES = {")
        .expect("the THEMES map is missing from the kit");
    let rest = &html[i..];
    let end = rest.find("\n};").expect("the THEMES map is unterminated");
    let body = &rest[..end];
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start: Option<usize> = None;
    for (idx, ch) in body.char_indices() {
        match ch {
            '{' => {
                depth += 1;
                if depth == 2 {
                    start = Some(idx + 1);
                }
            }
            '}' => {
                if depth == 2 {
                    if let Some(s) = start.take() {
                        let entry = &body[s..idx];
                        out.push(Theme {
                            label: field(entry, "label").unwrap_or_else(|| "?".into()),
                            btn: field(entry, "btn").expect("a theme without a button fill"),
                            on: field(entry, "on").expect("a theme without a button label ink"),
                            text: field(entry, "text").expect("a theme without an accent ink"),
                            acc: field(entry, "acc").unwrap_or_else(|| "#000000".into()),
                            dark: entry.contains("dark:true"),
                        });
                    }
                }
                depth -= 1;
            }
            _ => {}
        }
    }
    out
}

fn channel(c: f64) -> f64 {
    if c <= 0.039_28 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn luminance(hex: &str) -> f64 {
    let h = hex.trim_start_matches('#');
    assert_eq!(h.len(), 6, "not a #rrggbb colour: {hex}");
    let r = u8::from_str_radix(&h[0..2], 16).expect("red channel") as f64 / 255.0;
    let g = u8::from_str_radix(&h[2..4], 16).expect("green channel") as f64 / 255.0;
    let b = u8::from_str_radix(&h[4..6], 16).expect("blue channel") as f64 / 255.0;
    0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
}

fn ratio(fg: &str, bg: &str) -> f64 {
    let a = luminance(fg);
    let b = luminance(bg);
    let (hi, lo) = if a > b { (a, b) } else { (b, a) };
    (hi + 0.05) / (lo + 0.05)
}

#[test]
fn the_kit_ships_the_full_theme_set_and_both_token_sets() {
    let root = tokens(root_region(HTML));
    let dark = tokens(dark_region(HTML));
    let list = themes(HTML);
    assert_eq!(list.len(), 14, "the kit ships 14 themes: {list:?}");
    assert!(
        list.iter().any(|t| t.dark) && list.iter().any(|t| !t.dark),
        "both a light and a dark theme must exist"
    );
    // surfaces and inks must exist in BOTH sets: a dark theme that leaves one behind
    // is exactly how text vanished in v2.18.2
    for key in [
        "txt", "txt2", "txt3", "bg", "card", "surface2", "surface3", "surface4", "ink2", "ink3",
        "accInk", "accSoft", "goodInk", "goodSoft", "badInk", "badSoft", "warnInk", "warnSoft",
    ] {
        assert!(root.contains_key(key), "--{key} is missing from :root");
        assert!(
            dark.contains_key(key),
            "--{key} is missing from #app.dark — a surface left on a light literal is \
             exactly how text vanished in v2.18.2"
        );
    }
    // the accent family is per theme, but the defaults still have to exist
    for key in ["acc", "accBtn", "onAcc", "accText"] {
        assert!(root.contains_key(key), "--{key} is missing from :root");
    }
}

#[test]
fn every_theme_clears_the_contrast_floor() {
    let root = tokens(root_region(HTML));
    let dark = tokens(dark_region(HTML));
    let list = themes(HTML);
    let mut failures = Vec::new();
    for theme in &list {
        let mut t = root.clone();
        if theme.dark {
            t.extend(dark.clone());
        }
        t.insert("acc".into(), theme.acc.clone());
        t.insert("accBtn".into(), theme.btn.clone());
        t.insert("onAcc".into(), theme.on.clone());
        t.insert("accText".into(), theme.text.clone());
        for (fg, bg) in PAIRS {
            let (Some(f), Some(b)) = (t.get(fg), t.get(bg)) else {
                failures.push(format!(
                    "{}: --{fg} on --{bg} — a token is missing",
                    theme.label
                ));
                continue;
            };
            let r = ratio(f, b);
            if r < FLOOR {
                failures.push(format!(
                    "{} ({fg} {f} on {bg} {b}): {r:.2}:1 < {FLOOR}:1",
                    theme.label
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "theme contrast failures ({} of {} themes):\n{}",
        failures.len(),
        list.len(),
        failures.join("\n")
    );
}
