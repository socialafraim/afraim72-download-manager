//! Ported from Strings.cs: the English key table the Rust side answers with, plus its
//! Arabic overlay. The full translated packs live in language_packs.rs; this file holds the
//! small table the engine itself serves.
//!
//! No count is written here by hand. How many keys this table holds is measured by
//! `strings_table_is_measured_not_claimed`, which prints the number when it runs, so the
//! sentence in the source cannot drift away from the array underneath it.

pub const STRINGS_EN: &[(&str, &str)] = &[
    ("app.title", "AFRAIM72 Download Manager"),
    ("btn.add", "Add download"),
    ("btn.pause", "Pause"),
    ("btn.resume", "Resume"),
    ("btn.cancel", "Cancel"),
    ("btn.delete", "Delete"),
    ("btn.retry", "Retry"),
    ("btn.open_file", "Open file"),
    ("btn.open_folder", "Open folder"),
    ("col.name", "Name"),
    ("col.size", "Size"),
    ("col.progress", "Progress"),
    ("col.speed", "Speed"),
    ("col.status", "Status"),
    ("dlg.add.title", "New download"),
    ("dlg.add.url", "URL"),
    ("state.queued", "Queued"),
    ("state.downloading", "Downloading"),
    ("state.completed", "Completed"),
    ("state.failed", "Failed"),
    ("state.paused", "Paused"),
    ("tray.exit", "Exit"),
    ("tray.show", "Show window"),
];

pub const STRINGS_AR: &[(&str, &str)] = &[
    ("app.title", "AFRAIM72 مدير التنزيلات"),
    ("btn.add", "إضافة تنزيل"),
    ("btn.pause", "إيقاف مؤقت"),
    ("btn.resume", "استكمال"),
    ("btn.cancel", "إلغاء"),
    ("btn.delete", "حذف"),
    ("btn.retry", "إعادة المحاولة"),
    ("btn.open_file", "فتح الملف"),
    ("btn.open_folder", "فتح المجلد"),
    ("col.name", "الاسم"),
    ("col.size", "الحجم"),
    ("col.progress", "التقدم"),
    ("col.speed", "السرعة"),
    ("col.status", "الحالة"),
    ("dlg.add.title", "تنزيل جديد"),
    ("dlg.add.url", "الرابط"),
    ("state.queued", "في الانتظار"),
    ("state.downloading", "جارٍ التنزيل"),
    ("state.completed", "مكتمل"),
    ("state.failed", "فشل"),
    ("state.paused", "متوقف مؤقتًا"),
    ("tray.exit", "خروج"),
    ("tray.show", "إظهار النافذة"),
];

pub fn t(lang: &str, key: &str) -> String {
    let table = if lang.eq_ignore_ascii_case("ar") {
        STRINGS_AR
    } else {
        STRINGS_EN
    };
    table
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, v)| v.to_string())
        .unwrap_or_else(|| key.to_string())
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    #[test]
    fn every_en_key_has_an_ar_pair() {
        let en: HashSet<&str> = super::STRINGS_EN.iter().map(|(k, _)| *k).collect();
        let ar: HashSet<&str> = super::STRINGS_AR.iter().map(|(k, _)| *k).collect();
        assert_eq!(en.difference(&ar).count(), 0, "EN keys missing in AR");
        assert_eq!(ar.difference(&en).count(), 0, "AR keys missing in EN");
    }

    /// The size of this table is a measurement, never a sentence somebody typed. If the
    /// number matters to a reader, it is printed from the array here rather than written
    /// into a comment where it can quietly stop being true.
    #[test]
    fn strings_table_is_measured_not_claimed() {
        let en = super::STRINGS_EN.len();
        let ar = super::STRINGS_AR.len();
        println!("strings.rs holds {en} EN / {ar} AR keys");
        assert_eq!(en, ar, "the two tables no longer hold the same number of keys");
        assert!(en > 0, "the table is empty");
    }

    /// A key that appears twice makes `t()` answer with whichever came first, so a duplicate
    /// is a silent wrong answer rather than a style question.
    #[test]
    fn no_key_appears_twice() {
        for (name, table) in [("EN", super::STRINGS_EN), ("AR", super::STRINGS_AR)] {
            let mut seen = HashSet::new();
            for (key, value) in table {
                assert!(seen.insert(*key), "{name} lists {key} more than once");
                assert!(!key.trim().is_empty(), "{name} has an empty key");
                assert!(!value.trim().is_empty(), "{name} has an empty value for {key}");
            }
        }
    }

    /// An Arabic entry that is byte-for-byte the English entry is not a translation, it is a
    /// missing one wearing the right key. Keys that are genuinely the same in both languages
    /// are named here, with the reason, instead of being passed over in silence.
    #[test]
    fn arabic_entries_are_arabic() {
        for (key, en) in super::STRINGS_EN {
            let ar = super::STRINGS_AR
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| *v)
                .unwrap_or("");
            assert_ne!(ar, *en, "{key} is identical in EN and AR, so it was never translated");
        }
    }
}
