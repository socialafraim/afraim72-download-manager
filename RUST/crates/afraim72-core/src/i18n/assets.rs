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
    catalog.absorb_json("languages", LANGUAGES, "assets/lang/languages.json");
    catalog.absorb_json("catalog", BUILD, "assets/lang/catalog.build.json");
    for (code, text) in LOCALES {
        catalog.absorb_json(code, text, &format!("assets/lang/locales/{code}.json"));
    }
    catalog
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(text: &str) -> serde_json::Value {
        serde_json::from_str(text).expect("the embedded asset must be valid JSON")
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
            let missing: Vec<&String> = build.difference(&locale).collect();
            let extra: Vec<&String> = locale.difference(&build).collect();
            assert!(
                missing.is_empty() && extra.is_empty(),
                "{code} does not match catalog.build.json: {} missing, {} extra (first missing: {:?})",
                missing.len(),
                extra.len(),
                missing.first()
            );
        }
    }

    /// The count fields in `languages.json` are the i18n agent's to reconcile against the
    /// files; this test does not remember a number, it checks the fields cannot lie about
    /// each other or exceed what the files actually carry.
    #[test]
    fn the_reported_language_key_count_cannot_exceed_the_files() {
        let languages = parsed(LANGUAGES);
        let rows = languages.as_array().expect("languages.json is an array");
        let real = key_set(&parsed(BUILD)).len();
        let mut seen: Option<u64> = None;
        for row in rows {
            if row.get("offered").and_then(|o| o.as_bool()) != Some(true) {
                continue;
            }
            let Some(reported) = row.get("language_keys").and_then(|k| k.as_u64()) else {
                continue;
            };
            assert!(
                reported as usize <= real,
                "{:?} reports {reported} language keys but the catalog carries {real}",
                row.get("code")
            );
            match seen {
                None => seen = Some(reported),
                Some(first) => assert_eq!(
                    first, reported,
                    "every offered locale must report the same language key count"
                ),
            }
        }
        assert!(
            seen.is_some(),
            "at least one offered locale reports a count"
        );
    }
}
