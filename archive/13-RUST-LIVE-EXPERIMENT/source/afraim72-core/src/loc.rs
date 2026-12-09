//! loc — EN/AR string pairs. Rule: every new user-visible string ships as an EN+AR
//! pair from day one (important do §0-3 / ar_audit --strict analogue). The test
//! `every_key_has_en_and_ar` enforces this locally.

use std::collections::BTreeMap;

pub type Table = BTreeMap<&'static str, (&'static str, &'static str)>; // key -> (en, ar)

pub fn strings() -> Table {
    let mut t: Table = BTreeMap::new();
    // (key, (en, ar))
    t.insert("probe.ok", ("probe", "فحص"));
    t.insert(
        "bridge.connected",
        ("Bridge connected · live", "الجسر متصل · مباشر"),
    );
    t.insert(
        "bridge.unreachable",
        (
            "Bridge unreachable — no answer on 127.0.0.1:7272",
            "الجسر غير متصل — لا إجابة على 127.0.0.1:7272",
        ),
    );
    t.insert(
        "bridge.token_rejected",
        (
            "Bridge found · token rejected — re-pair",
            "تم العثور على جسر · تم رفض الرمز — أعد اقتران المتصفح",
        ),
    );
    t.insert(
        "err.changed_on_server",
        ("The file changed on server", "تغيّر الملف على السيرفر"),
    );
    t.insert(
        "err.nospace",
        ("Not enough disk space", "لا توجد مساحة كافية على القرص"),
    );
    t.insert(
        "err.sha_mismatch",
        (
            "SHA-256 mismatch — file failed verification",
            "عدم تطابق SHA-256 — فشل الملف في التحقق",
        ),
    );
    t.insert(
        "done.verified",
        ("SHA-256 verified", "تم التحقق من SHA-256"),
    );
    t.insert(
        "rss.offline",
        (
            "RSS engine offline — check reported honestly",
            "محرك RSS غير متصل — تم الإبلاغ بصدق",
        ),
    );
    t.insert(
        "err.port_taken",
        (
            "Port taken — hop announced (never silent, D19)",
            "المنفذ مشغول — تم الإعلان عن الانتقال (لا صمت أبدًا، D19)",
        ),
    );
    t.insert("gui.not_in_sandbox", (
        "Windows GUI (tao+wry/WebView2) not buildable in this Linux sandbox — engine+CLI+bridge are the live surface",
        "واجهة ويندوز الرسومية لا تُبنى في هذا الساندبوكس لينكس — المحرك وCLI والجسر هي السطح الحي",
    ));
    t
}

/// Lookup by key returning the EN string (CLI default language is EN; AR kept paired).
pub fn en(key: &str) -> String {
    strings()
        .get(key)
        .map(|(e, _)| e.to_string())
        .unwrap_or_else(|| format!("MISSING-STRING:{key}"))
}

/// Lookup by key returning the AR string.
pub fn ar(key: &str) -> String {
    strings()
        .get(key)
        .map(|(_, a)| a.to_string())
        .unwrap_or_else(|| format!("MISSING-STRING:{key}"))
}
