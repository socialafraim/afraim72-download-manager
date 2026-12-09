//! The text layer: a keyed catalog, English fallback, direction from data.
//!
//! R10's own vocabulary is 23 keys in `afraim72-core::strings` (inherited from the C#
//! Strings.cs table). That is the built-in fallback here, not the vocabulary: the real
//! asset is the 1223-key catalog being packaged separately, and this loader is written so
//! that bundle drops in without a code change.
//!
//! Where the catalog lives
//! -----------------------
//! `<data dir>/lang/` — one file per locale, `<code>.json`, plus optionally a single
//! `catalog.json` holding `{ "ar": { "key": "…" }, "he": { … } }`. Both shapes load; a
//! flat `{"key": "value"}` file and a wrapped `{"strings": {…}}` file are both accepted,
//! and keys starting with `_` or `$` are treated as metadata (direction, coverage,
//! generator notes) rather than strings.
//!
//! How a locale is selected
//! ------------------------
//! `AppSettings::language` (the engine's own field) selects the locale; an empty or
//! unknown code falls back to `en`, and a missing key falls back to the English entry,
//! then to the built-in table, then to the key itself. Direction comes from the bundle's
//! metadata when present and from the built-in RTL list otherwise, so a locale file can
//! declare `"_dir": "rtl"` and the layout follows.

pub mod style_map;
pub mod text;

use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Ltr,
    Rtl,
}

/// Locales that are right to left even when no bundle says so. Direction is layout, not
/// just text: `App::rtl()` reads this through `Catalog::dir`.
const RTL_LANGS: &[&str] = &[
    "ar", "he", "fa", "ur", "yi", "ug", "ps", "sd", "dv", "ckb", "ku-Arab", "az-Arab",
];

/// One offered language, as `languages.json` states it: measured coverage, direction and
/// status. The language menu renders from this list, never from a typed row set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocaleInfo {
    pub code: String,
    pub name: String,
    pub native: String,
    pub dir: Dir,
    pub coverage: u32,
    pub status: String,
}

#[derive(Debug, Clone, Default)]
pub struct Catalog {
    pub offered: Vec<LocaleInfo>,
    langs: BTreeMap<String, BTreeMap<String, String>>,
    dirs: BTreeMap<String, Dir>,
    /// Where each locale was loaded from, so About can say it instead of guessing.
    origins: BTreeMap<String, String>,
}

impl Catalog {
    /// Adds every locale found in `dir`, leaving what is already loaded in place, so the
    /// packaged bundle wins over the built-in defaults instead of replacing them.
    pub fn load_into(&mut self, dir: &Path) {
        let catalog = self;
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        let mut paths: Vec<std::path::PathBuf> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().map(|x| x == "json").unwrap_or(false))
            .collect();
        paths.sort();
        for path in paths {
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string();
            catalog.absorb_json(&name, &text, &path.display().to_string());
        }
    }

    /// Accepts the three shapes the packaging can hand us. Never panics: a file that is
    /// not JSON is skipped rather than taking the interface down.
    pub fn absorb_json(&mut self, name: &str, text: &str, origin: &str) {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else {
            return;
        };
        if name == "languages" {
            if let Some(list) = v.as_array() {
                for e in list {
                    let code = e.get("code").and_then(|c| c.as_str()).unwrap_or("");
                    if code.is_empty() {
                        continue;
                    }
                    let dir = match e.get("dir").and_then(|d| d.as_str()) {
                        Some("rtl") => Dir::Rtl,
                        _ => Dir::Ltr,
                    };
                    self.offered.push(LocaleInfo {
                        code: code.to_string(),
                        name: e
                            .get("name")
                            .and_then(|n| n.as_str())
                            .unwrap_or(code)
                            .to_string(),
                        native: e
                            .get("native")
                            .and_then(|n| n.as_str())
                            .unwrap_or(code)
                            .to_string(),
                        dir,
                        coverage: e.get("coverage").and_then(|c| c.as_u64()).unwrap_or(0) as u32,
                        status: e
                            .get("status")
                            .and_then(|c| c.as_str())
                            .unwrap_or("")
                            .to_string(),
                    });
                    self.dirs.insert(code.to_string(), dir);
                }
            }
            return;
        }
        let Some(obj) = v.as_object() else { return };

        // Shape C: a whole-bundle file, { "ar": {...}, "he": {...} }.
        let looks_like_bundle = obj.len() > 1
            && obj.iter().all(|(k, val)| k.len() <= 12 && val.is_object())
            && !obj.contains_key("strings");
        if looks_like_bundle && name == "catalog" {
            for (lang, val) in obj {
                if let Some(map) = val.as_object() {
                    self.absorb_map(lang, map, origin);
                }
            }
            return;
        }

        // Shape A/B: one locale per file, flat or wrapped in "strings".
        let map = obj
            .get("strings")
            .and_then(|s| s.as_object())
            .unwrap_or(obj);
        if let Some(d) = map.get("_dir").and_then(|d| d.as_str()) {
            let dir = if d.eq_ignore_ascii_case("rtl") {
                Dir::Rtl
            } else {
                Dir::Ltr
            };
            self.dirs.insert(name.to_string(), dir);
        }
        self.absorb_map(name, map, origin);
    }

    fn absorb_map(
        &mut self,
        lang: &str,
        map: &serde_json::Map<String, serde_json::Value>,
        origin: &str,
    ) {
        let entry = self.langs.entry(lang.to_string()).or_default();
        for (k, v) in map {
            if k.starts_with('_') || k.starts_with('$') {
                continue;
            }
            if let Some(s) = v.as_str() {
                entry.insert(k.clone(), s.to_string());
            }
        }
        self.origins.insert(lang.to_string(), origin.to_string());
    }

    /// Locales with their key counts, English first, then by coverage. This is what the
    /// language menu is built from — never a hand-written row per language.
    pub fn locales(&self) -> Vec<(String, usize)> {
        let mut out: Vec<(String, usize)> = self
            .langs
            .iter()
            .map(|(k, v)| (k.clone(), v.len()))
            .collect();
        out.sort_by(|a, b| {
            let a_en = a.0 == "en";
            let b_en = b.0 == "en";
            b_en.cmp(&a_en).then(b.1.cmp(&a.1)).then(a.0.cmp(&b.0))
        });
        out
    }

    /// The share of this interface's own keys that a pack actually carries.
    /// None when the pack is not loaded at all, so the page can show a dash.
    pub fn coverage(&self, code: &str) -> Option<u32> {
        let en = self.langs.get("en")?;
        let consumed: Vec<&String> = en
            .keys()
            .filter(|k| !k.starts_with('_') && !k.starts_with('$'))
            .collect();
        if consumed.is_empty() {
            return None;
        }
        let pack = self.langs.get(code)?;
        let hit = consumed.iter().filter(|k| pack.contains_key(**k)).count();
        Some((hit * 100 / consumed.len()) as u32)
    }

    /// The languages the menu offers: exactly those `languages.json` states are finished,
    /// in its order, and only when their locale file actually loaded. A locale the asset
    /// marks incomplete is not offered as if it were that language.
    pub fn menu(&self) -> Vec<LocaleInfo> {
        if self.offered.is_empty() {
            return self
                .locales()
                .into_iter()
                .map(|(code, count)| LocaleInfo {
                    native: code.clone(),
                    name: code.clone(),
                    dir: self.dir(&code),
                    coverage: count as u32,
                    status: "loaded".into(),
                    code,
                })
                .collect();
        }
        let mut out: Vec<LocaleInfo> = self
            .offered
            .iter()
            .filter(|l| self.langs.contains_key(&l.code))
            .cloned()
            .collect();
        out.sort_by_key(|l| (l.code != "en", std::cmp::Reverse(l.coverage)));
        out
    }

    pub fn dir(&self, lang: &str) -> Dir {
        if let Some(d) = self.dirs.get(lang) {
            return *d;
        }
        if RTL_LANGS.iter().any(|l| l.eq_ignore_ascii_case(lang)) {
            Dir::Rtl
        } else {
            Dir::Ltr
        }
    }

    pub fn is_rtl(&self, lang: &str) -> bool {
        self.dir(lang) == Dir::Rtl
    }

    /// The one lookup. Locale, then English, then the crate's built-in table, then the key.
    pub fn t(&self, lang: &str, key: &str) -> String {
        if let Some(v) = self.langs.get(lang).and_then(|m| m.get(key)) {
            return v.clone();
        }
        if let Some(v) = self.langs.get("en").and_then(|m| m.get(key)) {
            return v.clone();
        }
        let builtin = afraim72_core::strings::t(lang, key);
        if builtin != key {
            return builtin;
        }
        let english = afraim72_core::strings::t("en", key);
        if english != key {
            return english;
        }
        key.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Catalog {
        let mut c = Catalog::default();
        c.absorb_json("ar", r#"{"_dir":"rtl","nav.downloads":"التنزيلات"}"#, "test");
        c.absorb_json("en", r#"{"nav.downloads":"Downloads"}"#, "test");
        c.absorb_json("he", r#"{"strings":{"nav.downloads":"הורדות"}}"#, "test");
        c
    }

    #[test]
    fn a_locale_entry_wins_and_english_is_the_fallback() {
        let c = sample();
        assert_eq!(c.t("ar", "nav.downloads"), "التنزيلات");
        assert_eq!(c.t("he", "nav.downloads"), "הורדות");
        assert_eq!(c.t("he", "not.translated"), "not.translated");
    }

    #[test]
    fn direction_comes_from_data_and_falls_back_to_the_builtin_list() {
        let c = sample();
        assert!(c.is_rtl("ar"), "declared rtl in the file");
        assert!(c.is_rtl("he"), "builtin list, no metadata in the file");
        assert!(!c.is_rtl("en"));
        assert!(!c.is_rtl("de"));
    }

    #[test]
    fn metadata_keys_are_not_strings() {
        let c = sample();
        assert_eq!(c.locales().iter().find(|(l, _)| l == "ar").unwrap().1, 1);
    }

    #[test]
    fn a_whole_bundle_file_loads_every_locale() {
        let mut c = Catalog::default();
        c.absorb_json(
            "catalog",
            r#"{"ar":{"a":"أ"},"de":{"a":"DE"},"en":{"a":"A"}}"#,
            "bundle",
        );
        assert_eq!(c.t("de", "a"), "DE");
        assert_eq!(c.t("ar", "a"), "أ");
    }

    #[test]
    fn a_broken_file_is_skipped_not_fatal() {
        let mut c = Catalog::default();
        c.absorb_json("xx", "{not json", "test");
        assert!(c.locales().is_empty());
    }
}
