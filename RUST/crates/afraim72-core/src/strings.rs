//! Ported from Strings.cs — EN strings with the AR overlay layer (1,830 EN / 1,831 AR
//! in the full build; the generated packs live in language_packs.rs).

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
    #[test]
    fn every_en_key_has_an_ar_pair() {
        let en: std::collections::HashSet<&str> =
            super::STRINGS_EN.iter().map(|(k, _)| *k).collect();
        let ar: std::collections::HashSet<&str> =
            super::STRINGS_AR.iter().map(|(k, _)| *k).collect();
        assert_eq!(en.difference(&ar).count(), 0, "EN keys missing in AR");
        assert_eq!(ar.difference(&en).count(), 0, "AR keys missing in EN");
    }
}
