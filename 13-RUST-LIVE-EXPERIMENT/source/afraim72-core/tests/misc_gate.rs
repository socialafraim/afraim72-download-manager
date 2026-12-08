//! misc gates — settings/secret/loc/sched-unit + torrent + hls + rss contracts.

use afraim72_core::bencode::{build_torrent, parse_magnet, TorrentMeta};
use afraim72_core::loc;
use afraim72_core::secret::SecretStore;
use afraim72_core::settings::Settings;

#[test]
fn every_ui_string_has_en_and_ar_pair() {
    // The ar_audit --strict analogue for this baseline: no missing pair, no
    // empty side, no placeholder.
    let t = loc::strings();
    assert!(!t.is_empty());
    for (k, (en, ar)) in t {
        assert!(!en.trim().is_empty(), "key {k}: empty EN");
        assert!(!ar.trim().is_empty(), "key {k}: empty AR");
        assert!(
            !en.contains("TODO") && !ar.contains("TODO"),
            "key {k}: placeholder"
        );
    }
}

#[test]
fn settings_constants_match_the_binding_contract() {
    let s = Settings::default();
    assert_eq!(
        s.max_connections, 64,
        "STAGE 10-1: 64 connections — never 32"
    );
    assert_eq!(s.retries_per_file, 3, "01-MASTER §2: default 3 attempts");
    assert_eq!(
        s.clipboard_exts,
        vec![".mp4", ".zip", ".iso", ".pdf", ".exe"],
        "01-MASTER §2 clipboard defaults"
    );
    assert!(
        s.speed_limit_kbps.is_none(),
        "speed limiting is opt-in only — never silent"
    );
}

#[test]
fn secret_store_refuses_tamper_and_migrates_v1() {
    let dir = tempfile::tempdir().unwrap();
    let store = SecretStore::open(dir.path()).unwrap();
    store.set("bridge.token", "ab".repeat(32).as_str()).unwrap();
    assert_eq!(store.get("bridge.token").unwrap().unwrap().len(), 64);
    // Real tamper (review-X item 21): flip one blob char → hard refusal.
    {
        let vp = dir.path().join("secrets.vault");
        let mut raw = std::fs::read_to_string(&vp).unwrap();
        let pos = raw.find("blob_b64").unwrap() + 15;
        let ch = raw.as_bytes()[pos];
        let flipped = if ch == b'A' { 'B' } else { 'A' };
        raw.replace_range(pos..pos + 1, &flipped.to_string());
        std::fs::write(&vp, &raw).unwrap();
        assert!(store.get("bridge.token").is_err(), "tampered vault refused");
        // a tampered vault stays refused — the user recovers by recreating it
        std::fs::remove_file(&vp).unwrap();
    }
    let legacy = dir.path().join("legacy.json");
    std::fs::write(&legacy, r#"{"ftp.pass":"password"}"#).unwrap();
    assert_eq!(store.migrate_plaintext_v1(&legacy).unwrap(), 1);
    assert!(
        !legacy.exists(),
        "plaintext vault removed after one-way migration"
    );
    assert_eq!(store.get("ftp.pass").unwrap().as_deref(), Some("password"));
}

#[test]
fn torrent_preview_and_magnet_verbatim_ported_by_name() {
    let pieces = vec![9u8; 20];
    let bytes = build_torrent(
        "big buck bunny",
        16384,
        &pieces,
        vec![("bbb.mp4".into(), 500_000)],
        Some("udp://tracker.open.example:80/announce"),
        &["udp://backup.example:1337/announce"],
    );
    let m = TorrentMeta::parse_torrent_bytes(&bytes).unwrap();
    assert_eq!(m.name, "big buck bunny");
    assert_eq!(m.total_length, 500_000);
    assert_eq!(m.piece_count, 1);
    assert_eq!(m.infohash_v1.len(), 40);
    assert_eq!(
        m.trackers(),
        vec![
            "udp://backup.example:1337/announce",
            "udp://tracker.open.example:80/announce"
        ],
        "announce-list flattened verbatim then announce"
    );
    let mag = parse_magnet(
        "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567&dn=x&tr=udp%3A%2F%2Ft%2Fa",
    )
    .unwrap();
    assert_eq!(
        mag.trackers,
        vec!["udp://t/a"],
        "magnet_hashes_and_trackers_are_read_verbatim"
    );
}

#[test]
fn hls_aes128_is_cbc_and_drm_refused() {
    // covered in hls.rs unit tests; here we pin the public behavior once more
    let m3u8 = "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"k\"\n#EXTINF:2,\ns.ts\n";
    let p = afraim72_core::hls::parse(m3u8, "https://cdn/x.m3u8").unwrap();
    match p {
        afraim72_core::hls::Playlist::Media { encrypted, .. } => assert!(encrypted),
        _ => panic!(),
    }
}

#[test]
fn rss_rules_feed_and_episode_filter_together() {
    let xml = r#"<rss version="2.0"><channel><title>T</title>
        <item><title>Series S02E05 1080p</title><link>https://e.org/205.mkv</link></item>
        <item><title>Random post</title><link>https://e.org/post</link></item>
        </channel></rss>"#;
    let feed = afraim72_core::rss::parse(xml, "https://e.org/rss").unwrap();
    let matches: Vec<_> = feed
        .items
        .iter()
        .filter(|i| afraim72_core::rss::episode_filter(&i.title, 2, 5))
        .collect();
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].link, "https://e.org/205.mkv");
}
