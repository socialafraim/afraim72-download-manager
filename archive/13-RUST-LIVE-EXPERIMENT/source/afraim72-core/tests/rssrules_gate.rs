//! rssrules gates — pure module tests for the RSS auto-rules store (H-8).
//! No network, no bridge: store semantics, validation, matching, seen memory,
//! cloning, and export/import roundtrips on temp files and fixture feeds.

use afraim72_core::rss::{parse as rss_parse, Feed, FeedItem};
use afraim72_core::rssrules::{
    apply_rule, clone_rule, export_rules, import_rules, record_seen, rule_matches, validate_rule,
    RssRule, RulesStore, RULES_SCHEMA, SEEN_CAP,
};

/// Minimal valid rule with everything defaulted except the identity fields.
fn rule(name: &str, feed_url: &str) -> RssRule {
    RssRule {
        name: name.to_string(),
        feed_url: feed_url.to_string(),
        season: None,
        episode: None,
        must_contain: Vec::new(),
        must_not_contain: Vec::new(),
        category: None,
        queue: "main".to_string(),
        save_path: None,
        enabled: true,
        seen: Vec::new(),
    }
}

/// Fixture feed parsed (not fetched) with item ordering that DIVERGES from
/// both title-sort and link-sort order (e03 first, zzz link first) — a
/// sorted-by-title or sorted-by-link implementation would fail the
/// exact-index assertions in the apply_rule gate.
fn fixture_feed() -> Feed {
    let xml = r#"<?xml version="1.0"?>
    <rss version="2.0"><channel>
      <title>Example Show RSS</title>
      <item><title>Show S01E03 720p</title><link>https://example.org/zzz-e03.mkv</link></item>
      <item><title>Extras pack</title><link>https://example.org/aaa-extras.zip</link></item>
      <item><title>Show S01E02 720p</title><link>https://example.org/mmm-e02.mkv</link></item>
    </channel></rss>"#;
    rss_parse(xml, "https://example.org/rss").unwrap()
}

// ---------- store: roundtrip / missing / corrupt / newer version ----------

#[test]
fn store_roundtrip_keeps_rules_and_seen_and_leaves_no_tmp() {
    let dir = tempfile::tempdir().unwrap();
    let store = RulesStore::at(dir.path().join("rssrules.json"));

    let mut a = rule("tv shows", "https://example.org/rss");
    a.must_contain = vec!["Show".to_string()];
    a.season = Some(1);
    a.episode = Some(2);
    a.category = Some("Video".to_string());
    a.save_path = Some("series".to_string());
    a.seen = vec!["https://example.org/e01.mkv".to_string()];
    let mut b = rule("movies", "http://example.org/movies.xml");
    b.queue = "low".to_string();
    b.enabled = false;

    store.save(&[a.clone(), b.clone()]).unwrap();
    let loaded = store.load().unwrap();
    assert_eq!(loaded, vec![a, b], "full roundtrip incl. seen + disabled");
    // The save must leave ONLY the rules file: every write uses a unique
    // temp name (pid + counter) and renames it away, so globbing the dir
    // must find no *.tmp* leftovers.
    let mut entries: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    entries.sort();
    assert_eq!(
        entries,
        vec!["rssrules.json"],
        "only the rules file remains — no *.tmp* leftovers"
    );
}

#[test]
fn concurrent_saves_use_unique_temp_names_and_stay_valid() {
    // Reviewer MAJOR fix: a shared fixed temp name let concurrent writers
    // interleave create/truncate/partial-write before the rename. Every
    // save now gets a pid+counter temp name; 8 threads × 25 saves must ALL
    // succeed and the final file must be a valid single-writer document
    // with no *.tmp* leftovers.
    let dir = tempfile::tempdir().unwrap();
    let store = std::sync::Arc::new(RulesStore::at(dir.path().join("rssrules.json")));
    let handles: Vec<_> = (0..8)
        .map(|t| {
            let store = std::sync::Arc::clone(&store);
            std::thread::spawn(move || -> Result<(), String> {
                for i in 0..25 {
                    let r = rule(&format!("t{t}-r{i}"), "https://example.org/rss");
                    store.save(&[r])?;
                }
                Ok(())
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap().unwrap();
    }
    let rules = store.load().unwrap();
    assert_eq!(
        rules.len(),
        1,
        "each rename publishes exactly one full document"
    );
    let leftovers: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.contains(".tmp"))
        .collect();
    assert!(leftovers.is_empty(), "no *.tmp* leftovers: {leftovers:?}");
}

#[test]
fn missing_rules_file_is_an_empty_store() {
    let dir = tempfile::tempdir().unwrap();
    let store = RulesStore::at(dir.path().join("nested/nope.json"));
    let rules = store.load().unwrap();
    assert!(rules.is_empty(), "missing file → empty store, not an error");
    // and an empty store saves fine, then loads back empty
    store.save(&[]).unwrap();
    assert!(store.load().unwrap().is_empty());
}

#[test]
fn corrupt_rules_file_is_a_named_error() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("rssrules.json");
    std::fs::write(&p, "this is not json {{{").unwrap();
    let err = RulesStore::at(&p).load().unwrap_err();
    assert!(
        err.contains("corrupt rss rules"),
        "corruption must be named: {err}"
    );
}

#[test]
fn newer_version_rules_file_is_refused_by_name() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("rssrules.json");
    std::fs::write(&p, r#"{"schema":"a72rss-rules","version":2,"rules":[]}"#).unwrap();
    let err = RulesStore::at(&p).load().unwrap_err();
    assert!(
        err.contains("rss rules from a newer version — refusing"),
        "newer version must refuse verbatim: {err}"
    );
}

#[test]
fn wrong_schema_is_refused_not_guessed() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("rssrules.json");
    std::fs::write(&p, r#"{"schema":"some-other-tool","version":1,"rules":[]}"#).unwrap();
    let err = RulesStore::at(&p).load().unwrap_err();
    assert!(err.contains("wrong schema"), "{err}");
    assert!(
        err.contains(RULES_SCHEMA),
        "error names the expected schema"
    );
}

// ---------- duplicate names: save + load + import ----------

#[test]
fn duplicate_rule_names_refused_on_save_and_load_and_import() {
    let dir = tempfile::tempdir().unwrap();
    let store = RulesStore::at(dir.path().join("rssrules.json"));
    let dup = vec![
        rule("same", "https://a.example/rss"),
        rule("same", "https://b.example/rss"),
    ];
    let err = store.save(&dup).unwrap_err();
    assert!(
        err.contains("duplicate rule name: same"),
        "save enforces unique names: {err}"
    );

    let text = r#"{"schema":"a72rss-rules","version":1,"rules":[
        {"name":"same","feed_url":"https://a.example/rss"},
        {"name":"same","feed_url":"https://b.example/rss"}]}"#;
    let err = import_rules(text).unwrap_err();
    assert!(err.contains("duplicate rule name: same"), "{err}");

    // A hand-crafted duplicate that bypasses save is caught on load too.
    std::fs::write(
        dir.path().join("rssrules.json"),
        r#"{"schema":"a72rss-rules","version":1,"rules":[
            {"name":"same","feed_url":"https://a.example/rss"},
            {"name":"same","feed_url":"https://b.example/rss"}]}"#,
    )
    .unwrap();
    let err = store.load().unwrap_err();
    assert!(err.contains("duplicate rule name: same"), "{err}");
}

// ---------- validate_rule matrix ----------

#[test]
fn validate_rule_matrix_refuses_each_named_failure() {
    let mut r = rule("ok", "https://example.org/rss");
    assert!(validate_rule(&r).is_ok());

    r.feed_url = "ftp://example.org/rss".into();
    let err = validate_rule(&r).unwrap_err();
    assert!(err.contains("http"), "bad scheme named: {err}");

    r = rule("   ", "https://example.org/rss");
    let err = validate_rule(&r).unwrap_err();
    assert!(
        err.contains("rule name is empty"),
        "blank name named: {err}"
    );

    r = rule("a/b", "https://example.org/rss");
    let err = validate_rule(&r).unwrap_err();
    assert!(
        err.contains("forbidden character"),
        "path separator named: {err}"
    );

    r = rule("back\\slash", "https://example.org/rss");
    assert!(validate_rule(&r).is_err(), "backslash refused");

    r = rule("ctrl\nchar", "https://example.org/rss");
    assert!(validate_rule(&r).is_err(), "control char refused");

    r = rule(&"x".repeat(65), "https://example.org/rss");
    let err = validate_rule(&r).unwrap_err();
    assert!(err.contains("too long"), "65-char name named: {err}");
    r = rule(&"x".repeat(64), "https://example.org/rss");
    assert!(
        validate_rule(&r).is_ok(),
        "64-char name is exactly at the cap"
    );

    r = rule("ok", "https://example.org/rss");
    r.queue = "   ".into();
    let err = validate_rule(&r).unwrap_err();
    assert!(err.contains("queue is empty"), "blank queue named: {err}");

    r = rule("ok", "https://example.org/rss");
    r.must_contain = vec!["Show".into(), "   ".into()];
    let err = validate_rule(&r).unwrap_err();
    assert!(
        err.contains("blank must_contain entry"),
        "blank must_contain named: {err}"
    );

    r = rule("ok", "https://example.org/rss");
    r.must_not_contain = vec!["".into()];
    let err = validate_rule(&r).unwrap_err();
    assert!(
        err.contains("blank must_not_contain entry"),
        "blank must_not_contain named: {err}"
    );

    r = rule("ok", "https://example.org/rss");
    r.season = Some(2);
    let err = validate_rule(&r).unwrap_err();
    assert!(
        err.contains("season/episode"),
        "season-without-episode named: {err}"
    );

    r.season = None;
    r.episode = Some(7);
    let err = validate_rule(&r).unwrap_err();
    assert!(
        err.contains("season/episode"),
        "episode-without-season equally named: {err}"
    );

    // Numbering itself is NOT capped beyond u32 — big numbers are legal.
    r.season = Some(u32::MAX);
    r.episode = Some(u32::MAX);
    assert!(
        validate_rule(&r).is_ok(),
        "u32 season/episode pairing accepted"
    );
}

// ---------- rule_matches matrix ----------

#[test]
fn rule_matches_requires_all_must_contain_case_insensitive() {
    let mut r = rule("m", "https://example.org/rss");
    r.must_contain = vec!["SHOW".into(), "720p".into()];
    assert!(
        rule_matches(&r, "example show S01E02 720p x264"),
        "ALL must_contain hit (case-insensitive)"
    );
    assert!(
        !rule_matches(&r, "example show 1080p"),
        "missing one must_contain token refuses"
    );
    assert!(!rule_matches(&r, "720p only"), "missing the other refuses");
}

#[test]
fn rule_matches_any_must_not_contain_refuses() {
    let mut r = rule("m", "https://example.org/rss");
    r.must_not_contain = vec!["CAM".into(), "sample".into()];
    assert!(rule_matches(&r, "Show S01E02 720p"));
    assert!(
        !rule_matches(&r, "Show S01E02 CAM rip"),
        "any must_not_contain hit refuses"
    );
    assert!(
        !rule_matches(&r, "SAMPLE clip"),
        "refusal is case-insensitive too"
    );
}

#[test]
fn rule_matches_is_unicode_case_insensitive() {
    // to_lowercase on BOTH sides (not ascii-only): ÉCOLE must match école.
    let mut r = rule("u", "https://example.org/rss");
    r.must_contain = vec!["école".into()];
    assert!(
        rule_matches(&r, "Grande ÉCOLE 720p"),
        "unicode must_contain folds ÉCOLE→école"
    );
    r.must_contain = vec!["ÉCOLE".into()];
    assert!(
        rule_matches(&r, "petite école 1080p"),
        "and the needle may carry the capitals instead"
    );
    r.must_contain.clear();
    r.must_not_contain = vec!["ÉCOLE".into()];
    assert!(
        !rule_matches(&r, "école rip"),
        "unicode must_not_contain refuses too"
    );
}

#[test]
fn rule_matches_wires_season_episode_through_episode_filter() {
    let mut r = rule("tv", "https://example.org/rss");
    r.season = Some(1);
    r.episode = Some(2);
    assert!(rule_matches(&r, "Show S01E02 720p"), "S01E02 token hit");
    assert!(rule_matches(&r, "show 1x02 720p"), "1x02 spelling also hit");
    assert!(
        !rule_matches(&r, "Show S01E03 720p"),
        "wrong episode refuses"
    );
    assert!(!rule_matches(&r, "Extras pack"), "no token refuses");
    // A title that passes substring filters but carries no SxxEyy refuses.
    r.must_contain = vec!["show".into()];
    assert!(
        !rule_matches(&r, "show extras"),
        "episode_filter gates on top of substring filters"
    );
}

// ---------- apply_rule: ordering + seen filtering ----------

#[test]
fn apply_rule_returns_matches_in_feed_order_and_skips_seen() {
    let feed = fixture_feed();
    let mut r = rule("tv", "https://example.org/rss");
    r.must_contain = vec!["Show".into()];

    let hits = apply_rule(&r, &feed);
    assert_eq!(hits.len(), 2, "substring rule catches both Show episodes");
    assert_eq!(
        hits[0].link, "https://example.org/zzz-e03.mkv",
        "FEED order (e03 listed first), not sorted order"
    );
    assert_eq!(
        hits[1].link, "https://example.org/mmm-e02.mkv",
        "sorted-by-link would put mmm first — this is feed order"
    );

    // e03 was already enqueued+recorded → only e02 comes back (still ordered).
    r.seen = vec!["https://example.org/zzz-e03.mkv".to_string()];
    let hits = apply_rule(&r, &feed);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].link, "https://example.org/mmm-e02.mkv");

    // Seen filtering is exact-link: a different link still applies, and
    // nothing here mutated the rule (apply stays side-effect free).
    assert_eq!(r.seen.len(), 1, "apply_rule must not touch seen");

    // Season/episode + seen together: the only S01E03 item is seen → empty.
    r.season = Some(1);
    r.episode = Some(3);
    assert!(apply_rule(&r, &feed).is_empty(), "seen wins over matching");

    // Disabled rules are the CALLER's concern: rule_matches still applies.
    r.enabled = false;
    r.seen.clear();
    assert_eq!(
        apply_rule(&r, &feed).len(),
        1,
        "enabled is not apply_rule's job"
    );
}

#[test]
fn apply_rule_dedupes_duplicate_links_within_one_feed() {
    // The same link listed twice in one feed must yield ONE enqueue (the
    // first occurrence), so a /check pass never double-fires.
    let feed = Feed {
        url: "https://example.org/rss".into(),
        title: "dup feed".into(),
        items: vec![
            FeedItem {
                title: "First S01E02".into(),
                link: "https://x/dup".into(),
                published: None,
            },
            FeedItem {
                title: "noise".into(),
                link: "https://x/other".into(),
                published: None,
            },
            FeedItem {
                title: "Second S01E02".into(),
                link: "https://x/dup".into(),
                published: None,
            },
        ],
    };
    let mut r = rule("d", "https://example.org/rss");
    r.season = Some(1);
    r.episode = Some(2);
    let hits = apply_rule(&r, &feed);
    assert_eq!(
        hits.len(),
        1,
        "same link twice in one feed → single enqueue"
    );
    assert_eq!(hits[0].title, "First S01E02", "first occurrence wins");
}

// ---------- record_seen: dedupe + SEEN_CAP drain ----------

#[test]
fn record_seen_dedupes_and_drains_oldest_beyond_cap() {
    let mut r = rule("m", "https://example.org/rss");
    let batch = vec![
        "https://x/1".to_string(),
        "https://x/2".to_string(),
        "https://x/1".to_string(), // duplicate inside one batch
    ];
    record_seen(&mut r, &batch);
    assert_eq!(
        r.seen,
        vec!["https://x/1".to_string(), "https://x/2".to_string()],
        "dedupe keeps first occurrence and existing order"
    );

    record_seen(&mut r, &["https://x/2".to_string()]);
    assert_eq!(r.seen.len(), 2, "duplicate across batches not re-appended");

    // 505 fresh links on top → cap at 500, five oldest drained.
    let fresh: Vec<String> = (0..505)
        .map(|i| format!("https://x/fresh/{i:04}"))
        .collect();
    record_seen(&mut r, &fresh);
    assert_eq!(r.seen.len(), SEEN_CAP, "cap enforced at SEEN_CAP");
    assert_eq!(
        r.seen[0], "https://x/fresh/0005",
        "oldest links drained from the front"
    );
    assert_eq!(
        r.seen[SEEN_CAP - 1],
        "https://x/fresh/0504",
        "newest link kept at the tail"
    );
    assert!(!r.seen.contains(&"https://x/fresh/0000".to_string()));
    assert!(
        !r.seen.contains(&"https://x/1".to_string()),
        "old memory drained too"
    );
}

#[test]
fn seen_cap_exact_boundaries() {
    let mut r = rule("m", "https://example.org/rss");
    // Exactly SEEN_CAP links → nothing drained.
    let first: Vec<String> = (0..SEEN_CAP).map(|i| format!("p{i:04}")).collect();
    record_seen(&mut r, &first);
    assert_eq!(r.seen.len(), SEEN_CAP, "exactly 500 → no drain");
    assert_eq!(r.seen[0], "p0000", "oldest still present at the boundary");
    assert_eq!(r.seen[SEEN_CAP - 1], "p0499");

    // The 501st link drains exactly the single oldest entry.
    record_seen(&mut r, &["p0500".to_string()]);
    assert_eq!(r.seen.len(), SEEN_CAP, "501st caps back to 500");
    assert_eq!(r.seen[0], "p0001", "exactly the oldest was drained");
    assert_eq!(r.seen[SEEN_CAP - 1], "p0500", "newest sits at the tail");

    // One oversized 700-link batch keeps the TAIL 500: front p0200, back p0699.
    let mut r2 = rule("m2", "https://example.org/rss");
    let batch: Vec<String> = (0..700).map(|i| format!("p{i:04}")).collect();
    record_seen(&mut r2, &batch);
    assert_eq!(r2.seen.len(), SEEN_CAP);
    assert_eq!(r2.seen[0], "p0200");
    assert_eq!(r2.seen[SEEN_CAP - 1], "p0699");
    assert!(!r2.seen.contains(&"p0000".to_string()));
    assert!(!r2.seen.contains(&"p0199".to_string()));
}

// ---------- clone_rule ----------

#[test]
fn clone_rule_not_found_duplicate_and_seen_cleared() {
    let mut a = rule("a", "https://a.example/rss");
    a.must_contain = vec!["Show".into()];
    a.season = Some(1);
    a.episode = Some(2);
    a.seen = vec!["https://a.example/e01".to_string()];
    let b = rule("b", "https://b.example/rss");
    let rules = vec![a, b];

    let err = clone_rule(&rules, "ghost", "c").unwrap_err();
    assert!(err.contains("rule not found: ghost"), "{err}");

    let err = clone_rule(&rules, "a", "b").unwrap_err();
    assert!(err.contains("duplicate rule name: b"), "{err}");

    // Uniqueness is judged on the trimmed canonical form: " b " collides
    // with the stored "b".
    let err = clone_rule(&rules, "a", " b ").unwrap_err();
    assert!(
        err.contains("duplicate rule name: b"),
        "trimmed-form uniqueness: {err}"
    );

    let err = clone_rule(&rules, "a", "").unwrap_err();
    assert!(
        err.contains("rule name is empty"),
        "new name validated: {err}"
    );

    let c = clone_rule(&rules, "a", "a-copy").unwrap();
    assert_eq!(c.name, "a-copy");
    assert_eq!(c.feed_url, "https://a.example/rss");
    assert_eq!(
        c.must_contain,
        vec!["Show".to_string()],
        "config carried over"
    );
    assert_eq!(c.season, Some(1));
    assert_eq!(c.episode, Some(2));
    assert!(
        c.seen.is_empty(),
        "clone starts with EMPTY seen (fresh, honest)"
    );
    // source untouched
    assert_eq!(rules[0].name, "a");
    assert_eq!(rules[0].seen.len(), 1, "clone must not mutate the source");

    // Stored names are the trimmed canonical form.
    let spaced = clone_rule(&rules, "a", "  spaced  ").unwrap();
    assert_eq!(
        spaced.name, "spaced",
        "clone stores the trimmed canonical name"
    );
}

// ---------- export / import roundtrip ----------

#[test]
fn export_import_roundtrip_preserves_rules_including_seen() {
    let mut a = rule("tv", "https://a.example/rss");
    a.must_contain = vec!["Show".into()];
    a.must_not_contain = vec!["CAM".into()];
    a.season = Some(1);
    a.episode = Some(2);
    a.category = Some("Video".into());
    a.save_path = Some("series".into());
    a.queue = "series-queue".into();
    a.seen = vec![
        "https://a.example/e01".to_string(),
        "https://a.example/e02".to_string(),
    ];
    let mut b = rule("movies", "http://b.example/rss");
    b.enabled = false;
    let rules = vec![a.clone(), b.clone()];

    let text = export_rules(&rules).unwrap();
    let back = import_rules(&text).unwrap();
    assert_eq!(back, rules, "roundtrip equality INCLUDING seen + enabled");

    // seen survives inside the exported text itself (state portability).
    assert!(
        text.contains("https://a.example/e01"),
        "seen links must be in the export payload"
    );
    // pretty JSON (newlines + indentation), as dictated.
    assert!(
        text.contains("\n") && text.contains("  \""),
        "export is pretty-printed"
    );
}

#[test]
fn export_stamp_is_unix_seconds_and_import_refuses_foreign_payloads() {
    let rules = vec![rule("m", "https://example.org/rss")];
    let before = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let text = export_rules(&rules).unwrap();
    let after = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();

    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["schema"], RULES_SCHEMA);
    assert_eq!(v["version"], 1);
    let stamp = v["exported_unix"].as_u64().expect("exported_unix is a u64");
    assert!(
        stamp >= before && stamp <= after,
        "exported_unix {stamp} sits between {before} and {after} (unix seconds)"
    );

    // Foreign / broken payloads refuse with named errors.
    let err = import_rules(r#"{}"#).unwrap_err();
    assert!(err.contains("missing-or-invalid schema"), "{err}");
    let err = import_rules(r#"{"schema":"a72rss-rules"}"#).unwrap_err();
    assert!(err.contains("missing-or-invalid version"), "{err}");
    let err = import_rules(r#"{"schema":"a72rss-rules","version":1}"#).unwrap_err();
    assert!(err.contains("missing-or-invalid rules array"), "{err}");
    let err = import_rules(r#"{"schema":"other","version":1,"rules":[]}"#).unwrap_err();
    assert!(err.contains("wrong schema"), "{err}");
    let err = import_rules(r#"{"schema":"a72rss-rules","version":9,"rules":[]}"#).unwrap_err();
    assert!(
        err.contains("rss rules from a newer version — refusing"),
        "import refuses newer versions verbatim: {err}"
    );
    let err = import_rules("}{ not json").unwrap_err();
    assert!(err.contains("corrupt"), "{err}");
    let imported = import_rules(r#"{"schema":"a72rss-rules","version":1,"rules":[]}"#).unwrap();
    assert!(imported.is_empty(), "empty rules array is a valid payload");
}

#[test]
fn import_canonicalizes_names_and_uniqueness_judges_trimmed_form() {
    let text = r#"{"schema":"a72rss-rules","version":1,"rules":[
        {"name":"  spaced  ","feed_url":"https://a.example/rss"}]}"#;
    let rules = import_rules(text).unwrap();
    assert_eq!(
        rules[0].name, "spaced",
        "import stores the trimmed canonical name"
    );

    let dup = r#"{"schema":"a72rss-rules","version":1,"rules":[
        {"name":"same","feed_url":"https://a.example/rss"},
        {"name":"  same ","feed_url":"https://b.example/rss"}]}"#;
    let err = import_rules(dup).unwrap_err();
    assert!(
        err.contains("duplicate rule name"),
        "uniqueness judged on the trimmed form: {err}"
    );
}
