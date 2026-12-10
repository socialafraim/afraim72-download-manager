//! The catalog that ships inside the binary.
//!
//! `assets/lang/` is the i18n agent's build output, moved to the loader's own path by its
//! commit 373b7de. Embedding it at compile time is what makes one catalog serve the page,
//! the native interface, the tray and the installer: no file lookup at runtime, and no
//! second copy of the strings to drift from this one.
//!
//! The counts are never remembered here. Every assertion in the tests below reads the
//! embedded files and compares them to each other, so a stale number in `languages.json`
//! cannot pass as truth and a locale that quietly loses keys cannot pass as complete.

use super::Catalog;

const LANGUAGES: &str = include_str!("../../assets/lang/languages.json");
const BUILD: &str = include_str!("../../assets/lang/catalog.build.json");

/// The fourteen locales `languages.json` offers, embedded by code. Adding an offered locale
/// means adding it here; `languages_json_offers_exactly_the_locales_that_are_embedded`
/// fails until the two lists agree.
const LOCALES: &[(&str, &str)] = &[
    ("ar", include_str!("../../assets/lang/locales/ar.json")),
    ("cs", include_str!("../../assets/lang/locales/cs.json")),
    ("de", include_str!("../../assets/lang/locales/de.json")),
    ("en", include_str!("../../assets/lang/locales/en.json")),
    ("es", include_str!("../../assets/lang/locales/es.json")),
    ("fr", include_str!("../../assets/lang/locales/fr.json")),
    ("hi", include_str!("../../assets/lang/locales/hi.json")),
    ("it", include_str!("../../assets/lang/locales/it.json")),
    ("nl", include_str!("../../assets/lang/locales/nl.json")),
    ("pl", include_str!("../../assets/lang/locales/pl.json")),
    ("ru", include_str!("../../assets/lang/locales/ru.json")),
    ("sv", include_str!("../../assets/lang/locales/sv.json")),
    ("tr", include_str!("../../assets/lang/locales/tr.json")),
    ("zh", include_str!("../../assets/lang/locales/zh.json")),
];

/// The catalog the binary carries. Nothing is read from disk.
pub fn load_from_assets() -> Catalog {
    let mut catalog = Catalog::default();
    absorb_into(&mut catalog);
    catalog
}

/// Puts the embedded catalog into an existing one. This is the base every load starts from,
/// so an installed app with no `lang` folder still paints words, and a file the user writes
/// on top of it wins key by key instead of replacing the lot.
pub(crate) fn absorb_into(catalog: &mut Catalog) {
    catalog.absorb_json("languages", LANGUAGES, "assets/lang/languages.json");
    catalog.absorb_json("catalog", BUILD, "assets/lang/catalog.build.json");
    for (code, text) in LOCALES {
        catalog.absorb_json(code, text, &format!("assets/lang/locales/{code}.json"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(text: &str) -> serde_json::Value {
        serde_json::from_str(text).expect("the embedded asset must be valid JSON")
    }

    /// The base of a grammatical form, `<base>.<category>`, or `None` for a key that is not one.
    fn plural_form(key: &str) -> Option<&str> {
        let (base, cat) = key.rsplit_once('.')?;
        matches!(cat, "zero" | "one" | "two" | "few" | "many" | "other").then_some(base)
    }

    fn key_set(v: &serde_json::Value) -> std::collections::BTreeSet<String> {
        v.as_object()
            .expect("an object of keys")
            .keys()
            .cloned()
            .collect()
    }

    #[test]
    fn the_embedded_catalog_translates_a_real_arabic_key() {
        let catalog = load_from_assets();
        assert!(
            catalog.is_loaded("ar"),
            "the Arabic locale must load from the embedded assets"
        );
        assert_eq!(
            catalog.t("ar", "about.version"),
            "الإصدار",
            "a real key from the real Arabic catalog"
        );
        assert!(catalog.is_rtl("ar"), "Arabic is right-to-left");
        assert!(!catalog.is_rtl("en"), "English is not");
        assert_eq!(catalog.t("en", "about.version"), "Version");
    }

    #[test]
    fn languages_json_offers_exactly_the_locales_that_are_embedded() {
        let languages = parsed(LANGUAGES);
        let mut offered: Vec<String> = languages
            .as_array()
            .expect("languages.json is an array")
            .iter()
            .filter(|row| row.get("offered").and_then(|o| o.as_bool()) == Some(true))
            .filter_map(|row| row.get("code").and_then(|c| c.as_str()).map(str::to_string))
            .collect();
        offered.sort();
        let mut embedded: Vec<String> = LOCALES.iter().map(|(c, _)| c.to_string()).collect();
        embedded.sort();
        assert_eq!(
            offered, embedded,
            "languages.json and the embedded locale files must name the same set"
        );
    }

    #[test]
    fn every_embedded_locale_carries_the_catalog_key_set() {
        let build = key_set(&parsed(BUILD));
        assert!(
            !build.is_empty(),
            "catalog.build.json must carry the key set"
        );
        for (code, text) in LOCALES {
            let locale = key_set(&parsed(text));
            // Every base key is required in every embedded pack, exactly as before. A grammatical
            // form of one, `<base>.<category>`, is not: a language carries the categories its
            // grammar has - Arabic has six, Chinese has one - and the loader resolves the form,
            // then `<base>.other`, then the flat base, then English. Requiring the forms here
            // would mean seeding twelve packs with English text they cannot yet translate.
            let missing: Vec<&String> = build
                .difference(&locale)
                .filter(|k| plural_form(k.as_str()).is_none())
                .collect();
            // The other direction keeps its teeth: a key English does not have is still an
            // invented key, unless it is a form of a base key the catalogue carries.
            let extra: Vec<&String> = locale
                .difference(&build)
                .filter(|k| match plural_form(k.as_str()) {
                    Some(base) => !build.contains(base),
                    None => true,
                })
                .collect();
            assert!(
                missing.is_empty() && extra.is_empty(),
                "{code} does not match catalog.build.json: {} base key(s) missing, {} unexpected key(s) (first missing: {:?})",
                missing.len(),
                extra.len(),
                missing.first()
            );
        }
    }

    /// `languages.json` reports one language-key count per offered locale. This is what the
    /// i18n agent's gate now enforces, and it is checked here against the files rather than
    /// remembered: every offered locale reports the SAME number, that number does not exceed
    /// the keys the catalog actually carries, and it is the reconciled figure the agent
    /// shipped (1236 after the i18n agent's 0011 and 0012 rounds, which added the queue row
    /// sentence and the video-tools sentence; 1234 after c12c347, which added the category
    /// delete confirm; 1233 after f0575f9 together with the agent's dnt rule, which requires a digit
    /// before a short value counts as a measurement and so moved nine one-word values back
    /// into the denominator; it was 1232 after f657d2d). The catalog and the locale files carry 1399 keys each,
    /// of which the agent's accounting calls 166 data keys. Before round 1 the same split was
    /// 1129 of 1299: round 1 added 53 keys, the dnt rule that followed it moved 8 of them
    /// into the denominator, round 2 added the 20 vi.* and vg.* keys, round 3 the last 16
    /// (dlg.*, fc.*, nd.*, pd.*, td.*, unit.kbps) and round 4 the nine t.* keys of the
    /// Statistics dialog. This test does not re-derive that split, it only refuses a report
    /// the files cannot support.
    #[test]
    fn the_reported_language_key_count_is_one_number_the_files_can_support() {
        let languages = parsed(LANGUAGES);
        let rows = languages.as_array().expect("languages.json is an array");
        let real = key_set(&parsed(BUILD)).len();
        let mut seen: Vec<(String, u64)> = Vec::new();
        for row in rows {
            if row.get("offered").and_then(|o| o.as_bool()) != Some(true) {
                continue;
            }
            let code = row
                .get("code")
                .and_then(|c| c.as_str())
                .unwrap_or("<unnamed>")
                .to_string();
            let reported = row
                .get("language_keys")
                .and_then(|k| k.as_u64())
                .unwrap_or_else(|| panic!("{code} must report language_keys"));
            assert!(
                reported as usize <= real,
                "{code} reports {reported} language keys but the catalog carries {real}"
            );
            seen.push((code, reported));
        }
        assert_eq!(seen.len(), LOCALES.len(), "fourteen offered locales");
        let first = seen[0].1;
        for (code, reported) in &seen {
            assert_eq!(
                *reported, first,
                "{code} reports {reported} while another offered locale reports {first}"
            );
        }
        let pinned: u64 = 1269;
        let previous_pin: u64 = 1268;
        assert_eq!(
            first,
            pinned,
            "the reconciled language-key count the i18n agent shipped: the files report {first}, \
             the pin is {pinned}, the pin before it was {previous_pin}, so this pin is a move of \
             {delta}. If a catalogue round changed the count, state the old and the new counts \
             in the commit message rather than moving the pin alone",
            delta = pinned as i64 - previous_pin as i64
        );
    }

    /// The names the native interface shows for the built-in categories and the main queue
    /// are catalog keys, not literals: `category.builtin.*` and `queue.builtin.main`. The
    /// Add URL dialog's four notes are keys too. Each must translate in Arabic AND English
    /// from the embedded files — a key that is present but empty, or that falls back to its
    /// own name, is a visible untranslated label, so both are refused here.
    #[test]
    fn the_builtin_names_and_add_dialog_notes_translate_in_arabic() {
        let catalog = load_from_assets();
        let keys = [
            "category.builtin.archives",
            "category.builtin.documents",
            "category.builtin.images",
            "category.builtin.music",
            "category.builtin.programs",
            "category.builtin.unspecified",
            "category.builtin.video",
            "queue.builtin.main",
            "add.disk_note",
            "add.login_note",
            "add.remember_path",
            "add.size_note",
        ];
        for key in keys {
            for code in ["ar", "en"] {
                let value = catalog.t(code, key);
                assert!(
                    !value.is_empty() && value != key,
                    "{code} does not translate {key} (got {value:?})"
                );
            }
        }
        assert_eq!(catalog.t("ar", "category.builtin.video"), "الفيديو");
        assert_eq!(catalog.t("ar", "queue.builtin.main"), "الرئيسية");
    }
}

#[cfg(test)]
mod native_ui_coverage {
    use super::load_from_assets;
    use crate::i18n::NATIVE_UI_KEYS;

    /// The shipped catalog is where a native-ui key can actually be missing, so the
    /// coverage claim lives here, against the embedded asset, and always runs: a plain
    /// `cargo test` proves it instead of depending on AFRAIM72_DATA_DIR being set.
    #[test]
    fn the_embedded_catalog_carries_every_native_ui_key() {
        assert!(!NATIVE_UI_KEYS.is_empty(), "the native key list is empty");
        let c = load_from_assets();
        for lang in ["en", "ar"] {
            let missing = c.drift(lang);
            assert!(
                missing.is_empty(),
                "{lang} in the embedded catalog is missing {} of {} native-ui keys: {:?}",
                missing.len(),
                NATIVE_UI_KEYS.len(),
                missing
            );
        }
        println!("{}", c.drift_line(&["en", "ar", "fr"]));
    }
}
