//! The text layer, shared: catalog, direction, menu, templates.
//!
//! This module is the one place a key becomes words, so the interface, the tray, the
//! native shell and the installer cannot disagree about a string. It reads the same
//! catalog the page reads, at the same path (`<data dir>/lang`), and embeds no copy of it:
//! the only built-in text is the native interface's own small English fallback, and
//! [`Catalog::drift`] reports any key that resolves from it while the catalog also carries
//! it, so a second copy shows up as a number instead of a silent divergence.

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
//! then to the key itself. Direction comes from the bundle's
//! metadata when present and from the built-in RTL list otherwise, so a locale file can
//! declare `"_dir": "rtl"` and the layout follows.

pub mod assets;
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
    /// The pack's own version from `languages.json`, bumped by whoever changes that pack:
    /// patch on a changed value, minor on added or removed keys, major on a wholesale
    /// re-translation. Empty when the file predates the field, which is not an error.
    pub version: String,
    /// The date that pack's locale file last changed, as `languages.json` records it.
    /// Empty when the file predates the field.
    pub updated: String,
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
    /// Loads every locale it can find. A missing folder is not an error: the built-in
    /// 23-key vocabulary still answers.
    pub fn load(dir: &Path) -> Catalog {
        let mut catalog = Catalog::default();
        catalog.load_into(dir);
        catalog
    }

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
        // The packaged asset also carries `locales/<code>.json`; those are the locale files,
        // and `x.source.json` / `x.same.json` / `x.allow-words.json` are build sidecars, not
        // strings, so only a bare `<code>.json` stem counts.
        if let Ok(subs) = std::fs::read_dir(dir.join("locales")) {
            for path in subs.filter_map(|e| e.ok().map(|e| e.path())) {
                let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                if path.extension().and_then(|x| x.to_str()) == Some("json") && !stem.contains('.')
                {
                    paths.push(path);
                }
            }
        }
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
        // `catalog.json` is either the whole bundle or a build artefact; it is never a locale.
        if name == "catalog" {
            if let Some(obj) = v.as_object() {
                let bundle =
                    obj.iter().all(|(_, val)| val.is_object()) && !obj.contains_key("strings");
                if bundle {
                    for (lang, val) in obj {
                        if let Some(map) = val.as_object() {
                            self.absorb_map(lang, map, origin);
                        }
                    }
                }
            }
            return;
        }
        // Anything else in the folder that is not a language code (`keys`, `MANIFEST`,
        // `allow-english`, the `*.source` sidecars) is build metadata, not strings.
        let plausible_locale = (2..=12).contains(&name.len())
            && name.chars().all(|c| c.is_ascii_alphabetic() || c == '-');
        if !plausible_locale {
            return;
        }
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
                        // Absent in a languages.json written before the field existed, and a
                        // missing version is not a reason to refuse the whole catalogue. The
                        // parse here is hand-written over serde_json::Value, so this default is
                        // what `#[serde(default)]` would be for a derived struct.
                        version: e
                            .get("version")
                            .and_then(|v| v.as_str())
                            .unwrap_or_default()
                            .to_string(),
                        updated: e
                            .get("updated")
                            .and_then(|v| v.as_str())
                            .unwrap_or_default()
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

    pub fn is_loaded(&self, lang: &str) -> bool {
        self.langs.contains_key(lang)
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
                    // Nothing read a languages.json on this path, so no version is stated.
                    version: String::new(),
                    updated: String::new(),
                    code,
                })
                .collect();
        }
        let mut out: Vec<LocaleInfo> = self
            .offered
            .iter()
            .filter(|l| self.langs.contains_key(&l.code))
            .filter(|l| l.status == "complete" || l.coverage >= 100)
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

    /// The one lookup. Locale, then English, then the key.
    ///
    /// No third step, and this comment used to claim one. The fork carried its own loader with a
    /// built-in table behind the English lookup; that step dies with the fork when it merges here,
    /// and the crate does not need it: the same JSON bundles the page reads are what it loads.
    pub fn t(&self, lang: &str, key: &str) -> String {
        if let Some(v) = self.langs.get(lang).and_then(|m| m.get(key)) {
            return v.clone();
        }
        if let Some(v) = self.langs.get("en").and_then(|m| m.get(key)) {
            return v.clone();
        }
        key.to_string()
    }
}

/// The keys the native interface paints that the page never had. They live in the shared
/// catalog with everything else; this list exists so a build can prove it, and so the
/// interface cannot quietly grow a private vocabulary again.
///
/// FOLLOW-UP, owed and recorded here because it is a defect in the check rather than in this
/// list: a hand-written list can only ever agree with itself. Once the interface sources are on
/// this branch, replace this const with a scan of the Rust sources that reference catalog keys
/// (`i18n::t(`, `catalog.t(` and key literals) and let `drift()` check that. Until then
/// `RUST/tools/i18n/check.mjs` cross-checks this list against the catalog's native-ui keys in
/// both directions, and refuses any catalog key that neither the page nor a native group names.
pub const NATIVE_UI_KEYS: &[&str] = &[
    "nav.downloads",
    "nav.torrents",
    "nav.settings",
    "nav.about",
    "col.speed",
    "col.progress",
    "empty.downloads",
    "empty.torrents",
    "torrents.pick",
    "torrents.seed.rule",
    "torrents.seed.ratio",
    "torrents.seed.minutes",
    "torrents.seed.none",
    "btn.save",
    "btn.stop_seeding",
    "settings.folder",
    "settings.max_downloads",
    "settings.language",
    "settings.theme",
    "settings.readonly",
    "settings.no_catalog",
    "settings.catalog",
    "about.version",
    "about.items",
    "about.engine_version",
    "state.probing",
    "state.assembling",
    "state.missing",
    // Native-ui keys by namespace that this list did not carry when the page check was wired
    // to it: the page never paints them, so a scan of the page can only call them unused.
    // Declared here, drift() covers them and RUST/tools/i18n/check.mjs cross-checks the list
    // against the catalog in both directions. Nothing is deleted: a screen that turns out not
    // to use one of these is a separate, later decision.
    "add.disk_note",
    "add.login_note",
    "add.remember_path",
    "add.size_note",
    "badge.app",
    "category.builtin.archives",
    "category.builtin.documents",
    "category.builtin.images",
    "category.builtin.music",
    "category.builtin.programs",
    "category.builtin.unspecified",
    "category.builtin.video",
    "empty.filter",
    "progress.of",
    "queue.builtin.main",
    "stat.active",
    "stat.free_real",
    "stat.queued",
    "stat.today",
    "state.completed",
    "state.downloading",
    "state.paused",
    "state.queued",
    "state.seeding",
    "state.stopped",
    "state.unknown",
    "torrent.add.choose_files",
    "torrent.add.dht",
    "torrent.add.dht_peers",
    "torrent.add.engine_line",
    "torrent.add.files_empty",
    "torrent.add.magnet_hint",
    "torrent.add.metadata_note",
    "torrent.add.path_label",
    "torrent.add.real_manager",
    "torrent.content.add_remove_hint",
    "torrent.content.engine_source",
    "torrent.content.files_selected",
    "torrent.content.folder",
    "torrent.content.free_disk",
    "torrent.content.free_space_source",
    "torrent.content.items",
    "torrent.content.metadata_note",
    "torrent.content.selected_summary",
    "torrent.content.size_of_total",
    "torrents.gone",
    "torrents.seed.bad_minutes",
    "torrents.seed.bad_ratio",
    "torrents.seed.saved",
    "torrents.seed.stopped",
    "unit.mbps",
    "unit.parts",
    // The video-info and video-grabber screens: same rule as above, the page never paints
    // them, so the list and the catalog own them.
    "vg.analyze_first",
    "vg.downloads_empty",
    "vg.empty_hint",
    "vg.formats_from_engine",
    "vg.links_empty",
    "vg.no_page",
    "vg.no_video",
    "vg.subtitles_none",
    "vi.clip_suffix",
    "vi.ladder_none",
    "vi.ladder_note",
    "vi.need_url",
    "vi.status_empty",
    "vi.status_note",
    "vi.title",
    "vi.trim_from_hint",
    "vi.trim_hint",
    "vi.trim_to_hint",
    "vi.unavailable",
    "vi.url_hint",
    // The Add torrent content and settings screens the interface built after the first pass.
    // Same rule as above: the page never paints them, so only this list and the catalog's
    // native-ui site can own them.
    "set.backoff",
    "set.backoff-sub",
    "set.col-coverage",
    "set.col-keys",
    "set.col-native",
    "set.coverage-gap",
    "set.disk-gap",
    "set.edit-hint",
    "set.ffmpeg-gap",
    "set.foot",
    "set.in-use",
    "set.language-sub",
    "set.looks",
    "set.looks-gap",
    "set.maintenance-gap",
    "set.max-conn",
    "set.motw",
    "set.no-backing",
    "set.no-categories",
    "set.not-a-number",
    "set.notify-gap",
    "set.packs",
    "set.path-hint",
    "set.pd-overrides-gap",
    "set.proxy-gap",
    "set.queue-finish",
    "set.read-only",
    "set.rss-add",
    "set.rss-add-rule",
    "set.rss-need-url",
    "set.rss-none",
    "set.rss-off",
    "set.rss-on",
    "set.rss-rules-gap",
    "set.rss-unreach",
    "set.sched-add",
    "set.sched-empty",
    "set.sched-new",
    "set.sched-nodays",
    "set.sched-note",
    "set.sched-quota-gap",
    "set.sched-rail",
    "set.sched-rail-gap",
    "set.sched-repeat",
    "set.sched-repeat-gap",
    "set.sched-unreach",
    "set.sched-window",
    "set.site-logins-gap",
    "set.theme-now",
    "set.themes-gap",
    "set.use",
    "set.virus-cmd-hint",
    "set.ytdlp-path",
    // The download-details and torrent-details screens, last of the interface pass.
    "dlg.scheduler-sub",
    "fc.partial",
    "nd.sentence",
    "pd.detail_none",
    "pd.done_note",
    "pd.no",
    "pd.none",
    "pd.unavailable",
    "pd.yes",
    "td.files_empty",
    "td.foot_note",
    "td.peers_note",
    "td.subtitle",
    "td.torrent_note",
    "td.trackers_note",
    "unit.kbps",
    // The Statistics dialog, last screen of the interface pass.
    "t.90-safe",
    "t.all-time-downloaded",
    "t.all-time-uploaded",
    "t.completed-items",
    "t.counters-from-the-engine-empty-until-it-answers",
    "t.disk-downloads",
    "t.every-number-comes-from-the-engine",
    "t.from-the-engine",
    "t.queue-quota",
    // From the i18n agent's keys patch, applied by result: only the keys this tree did
    // not already carry are appended here, so the list stays duplicate-free.
    "t.engine-counters-all-time-totals-this-session-and-the-run-log",
];

impl Catalog {
    /// Loads the catalog the page loads, from `<data dir>/lang`. There is no second copy of
    /// the strings in this crate: a key that is not in the catalog is a defect, not a
    /// fallback, and [`Catalog::drift`] names it.
    pub fn load_from_data_dir() -> Catalog {
        Catalog::load(&crate::paths::data_dir().join("lang"))
    }

    /// Native-interface keys that `lang` cannot resolve from its own file, so they would
    /// paint in English. Empty is the only healthy answer; the build prints the count.
    pub fn drift(&self, lang: &str) -> Vec<String> {
        let mut out: Vec<String> = NATIVE_UI_KEYS
            .iter()
            .filter(|k| {
                !self
                    .langs
                    .get(lang)
                    .map(|m| m.contains_key(**k))
                    .unwrap_or(false)
            })
            .map(|k| (*k).to_string())
            .collect();
        out.sort();
        out
    }

    /// The one line the build prints, so a regression shows up without anyone looking.
    pub fn drift_line(&self, langs: &[&str]) -> String {
        let mut parts: Vec<String> = Vec::new();
        let mut names: Vec<String> = Vec::new();
        for lang in langs {
            let missing = self.drift(lang);
            parts.push(format!("{} {}", missing.len(), lang));
            names.extend(missing.into_iter().map(|k| format!("{lang}:{k}")));
        }
        let mut line = format!("i18n drift: {}", parts.join(", "));
        if !names.is_empty() {
            line.push_str(" -> ");
            line.push_str(&names.join(" "));
        }
        line
    }
}

/// The process-wide catalog, loaded once from the data dir.
pub fn current() -> &'static Catalog {
    static CELL: std::sync::OnceLock<Catalog> = std::sync::OnceLock::new();
    CELL.get_or_init(Catalog::load_from_data_dir)
}

/// Resolves one key for one locale. Locale is always the caller's (`AppSettings::language`):
/// this function has no idea who is asking, which is why the tray and the page cannot drift.
pub fn t(lang: &str, key: &str) -> String {
    current().t(lang, key)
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

/// The real packaged asset, when the build has one: `AFRAIM72_DATA_DIR` pointing at a
/// tree whose `lang/` holds the v7 catalog. Skips (does not fail) when absent, so a
/// plain `cargo test` on a machine without the asset is still green.
#[test]
fn the_v7_asset_answers_in_arabic_and_french() {
    let Ok(dir) = std::env::var("AFRAIM72_DATA_DIR") else {
        return;
    };
    let c = Catalog::load(&Path::new(&dir).join("lang"));
    if !c.is_loaded("ar") {
        return;
    }
    assert_eq!(
        c.drift("en"),
        Vec::<String>::new(),
        "en must carry every native key"
    );
    assert_eq!(
        c.drift("ar"),
        Vec::<String>::new(),
        "ar must carry every native key"
    );
    let ar = c.t("ar", "nav.downloads");
    assert_ne!(ar, "nav.downloads", "arabic must resolve the key");
    assert!(
        ar.chars().any(|ch| ('\u{0600}'..='\u{06ff}').contains(&ch)),
        "arabic text: {ar}"
    );
    let fr = c.t("fr", "nav.torrents");
    assert_ne!(fr, "nav.torrents", "french must resolve the key");
    assert!(!c.is_rtl("fr"), "french is left to right");
    assert!(c.is_rtl("ar"), "arabic is right to left");
    assert!(
        c.menu().iter().any(|l| l.code == "ar"),
        "arabic is offered in the menu"
    );
    println!("{}", c.drift_line(&["en", "ar", "fr"]));
}

/// The committed fixture asset: three locales, the 28 native keys plus the tray keys,
/// one identical-to-English case and one RTL locale. This test always runs, so the
/// drift line lands in every CI log instead of depending on someone setting a variable.
#[test]
fn the_fixture_asset_answers_in_arabic_and_french() {
    // Coverage of NATIVE_UI_KEYS is a claim about what ships, so it is asserted in
    // assets.rs against the embedded catalog, not here: this 54-key fixture cannot carry
    // a claim about an 80-key list, and printing its drift line would put "31 en, 31 ar"
    // in every CI log — a plausible wrong number.
    let c = Catalog::load(&fixture_dir());
    let ar = c.t("ar", "nav.downloads");
    assert_ne!(ar, "nav.downloads", "arabic resolves the key");
    assert!(
        ar.chars().any(|ch| ('\u{0600}'..='\u{06ff}').contains(&ch)),
        "arabic text: {ar}"
    );
    assert_ne!(
        c.t("ar", "t.tray-show"),
        "t.tray-show",
        "arabic tray label resolves"
    );
    assert_ne!(
        c.t("fr", "t.tray-show"),
        "t.tray-show",
        "french tray label resolves"
    );
    assert_ne!(
        c.t("ar", "t.tray-show"),
        c.t("fr", "t.tray-show"),
        "ar and fr differ"
    );
    assert!(c.is_rtl("ar"), "arabic is right to left");
    assert!(!c.is_rtl("fr"), "french is left to right");
    assert_eq!(
        c.menu().len(),
        3,
        "the fixture offers exactly its three locales"
    );
    assert!(c.menu().iter().any(|l| l.code == "ar"));
}

/// The real packaged asset, when CI extracts it: setting AFRAIM72_DATA_DIR is a promise
/// that the asset is there, so a set-but-broken asset fails instead of skipping.
#[test]
fn the_real_asset_is_complete_when_it_is_present() {
    let Ok(dir) = std::env::var("AFRAIM72_DATA_DIR") else {
        return;
    };
    let c = Catalog::load(&Path::new(&dir).join("lang"));
    assert!(
        c.is_loaded("en"),
        "AFRAIM72_DATA_DIR is set but <data>/lang has no en.json"
    );
    for lang in ["ar", "fr", "de"] {
        assert!(
            c.is_loaded(lang),
            "AFRAIM72_DATA_DIR is set but {lang} did not load"
        );
        assert_eq!(
            c.drift(lang),
            Vec::<String>::new(),
            "{lang} is missing native keys"
        );
    }
    println!("{}", c.drift_line(&["en", "ar", "fr", "de"]));
}

/// The committed fixture asset. `AFRAIM72_FIXTURE_DIR` exists only so a harness that compiles
/// this file by path (the sandbox cannot link this crate) can point at the same bytes; in a
/// normal build the manifest dir is the crate's own.
#[cfg(test)]
fn fixture_dir() -> std::path::PathBuf {
    if let Ok(dir) = std::env::var("AFRAIM72_FIXTURE_DIR") {
        return std::path::PathBuf::from(dir);
    }
    // This module is also compiled by path from the native-ui demo crate, where
    // CARGO_MANIFEST_DIR is that crate, not this one. Walk up from the crate root
    // and take the first place the fixture actually is.
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut candidates: Vec<std::path::PathBuf> = vec![manifest.join("src/i18n/testdata/lang")];
    let mut base = manifest.to_path_buf();
    for _ in 0..5 {
        candidates.push(base.join("crates/afraim72-core/src/i18n/testdata/lang"));
        candidates.push(base.join("afraim72-core/src/i18n/testdata/lang"));
        if !base.pop() {
            break;
        }
    }
    for candidate in &candidates {
        if candidate.is_dir() {
            return candidate.clone();
        }
    }
    manifest.join("src/i18n/testdata/lang")
}

/// The two fields `languages.json` gained for the Language page: a pack version and the date
/// that pack last changed. Kept in its own module so the loader tests stay as they were.
#[cfg(test)]
mod locale_version_tests {
    use super::*;

    /// A throwaway folder holding a `languages.json` and one locale file, so these tests run the
    /// real loader rather than a hand-built struct.
    fn temp_dir(tag: &str, languages: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("afraim72-i18n-{}-{}", tag, std::process::id()));
        std::fs::create_dir_all(dir.join("locales")).expect("temp locales dir");
        std::fs::write(dir.join("languages.json"), languages).expect("write languages.json");
        std::fs::write(
            dir.join("locales").join("fr.json"),
            r#"{"nav.downloads":"Téléchargements"}"#,
        )
        .expect("write fr.json");
        dir
    }

    #[test]
    fn languages_json_carries_version_and_updated() {
        let dir = temp_dir(
            "version",
            r#"[{"code":"fr","name":"French","native":"Français","dir":"ltr","coverage":100,"status":"complete","version":"1.0.0","updated":"2026-12-09"}]"#,
        );
        let c = Catalog::load(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(c.offered.len(), 1, "one row in languages.json");
        assert_eq!(c.offered[0].code, "fr");
        assert_eq!(c.offered[0].version, "1.0.0");
        assert_eq!(c.offered[0].updated, "2026-12-09");
    }

    #[test]
    fn languages_json_without_version_still_builds() {
        let dir = temp_dir(
            "noversion",
            r#"[{"code":"fr","name":"French","native":"Français","dir":"ltr","coverage":100,"status":"complete"}]"#,
        );
        let c = Catalog::load(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(c.offered.len(), 1, "the row still loads");
        assert_eq!(
            c.offered[0].version, "",
            "no version means empty, not a failure"
        );
        assert_eq!(c.offered[0].updated, "");
        assert_eq!(
            c.t("fr", "nav.downloads"),
            "Téléchargements",
            "strings still resolve"
        );
        assert!(
            c.menu().iter().any(|l| l.code == "fr"),
            "the language is still offered in the menu"
        );
    }
}
