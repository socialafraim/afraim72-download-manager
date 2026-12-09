//! R7-8 (S-22, comparison row 85): settings backup/restore — one integrity-checked file.
//!
//! The export envelope is typed and `deny_unknown_fields`: a smuggled field (e.g. a
//! raw secret) is structurally impossible to carry. The `settings` payload holds the
//! nine settingsWrite-whitelisted keys ONLY — the proxy password and every other
//! secret live outside the whitelist, so they cannot ride the export by construction.
//! The digest is an UNKEYED sha256 integrity checksum over the canonical serialization
//! of the settings payload — it detects corruption, not tampering (anyone can recompute
//! it); the tampering defenses are structural: deny_unknown_fields + the whitelist path.
//! (recursively sorted keys, compact), verified fail-closed on restore. Restore does
//! NOT write anything itself: it re-applies through `apply_settings_patch` — the very
//! same whitelist path `settingsWrite` uses — so an unknown key inside the payload is
//! refused by name exactly like a direct settingsWrite would refuse it.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::sync::{Arc, Mutex};

/// The first thing a restore checks: the file IS an AFRAIM72 settings backup.
pub const BACKUP_MAGIC: &str = "AFRAIM72-SETTINGS-BACKUP";
/// Only version 1 exists; anything else is refused with its number.
pub const BACKUP_VERSION: u32 = 1;

/// The typed envelope. `deny_unknown_fields` is the security property: any field the
/// struct never declared (a "helpful" tool adding a secret, a future format drift)
/// makes the whole parse fail with the field's name — nothing is skipped silently.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SettingsBackupEnvelope {
    pub kind: String,
    pub version: u32,
    pub exported_at: String,
    pub settings: Value,
    pub digest: String,
}

/// Canonical serialization: objects sorted key-by-key at EVERY depth, arrays keep
/// their order, compact separators. serde_json's map is already a BTreeMap (sorted),
/// but the canonicalization is spelled out so the digest contract does not depend on
/// that implementation detail.
pub fn canonical_json(v: &Value) -> String {
    match v {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let body: Vec<String> = keys
                .iter()
                .map(|k| {
                    format!(
                        "{}:{}",
                        serde_json::to_string(k).unwrap_or_default(),
                        canonical_json(&map[*k])
                    )
                })
                .collect();
            format!("{{{}}}", body.join(","))
        }
        Value::Array(arr) => {
            let body: Vec<String> = arr.iter().map(canonical_json).collect();
            format!("[{}]", body.join(","))
        }
        other => other.to_string(),
    }
}

/// sha256 hex over the canonical form — the digest written into the envelope.
pub fn settings_digest(settings: &Value) -> String {
    let mut h = Sha256::new();
    h.update(canonical_json(settings).as_bytes());
    hex::encode(h.finalize())
}

/// Builds the envelope from the engine's CURRENT effective settings, filtered to the
/// settingsWrite whitelist (the same list `apply_settings_patch` enforces). No secret
/// key can be present by construction — the whitelist has none.
pub fn build_envelope(
    engine: &Arc<Mutex<crate::download_engine::DownloadEngine>>,
) -> Result<SettingsBackupEnvelope, String> {
    let e = engine.lock().unwrap();
    let full = serde_json::to_value(&e.settings)
        .map_err(|err| format!("settings serialization failed: {err}"))?;
    drop(e);
    let obj = full
        .as_object()
        .ok_or_else(|| "settings serialization is not an object".to_string())?;
    let mut picked = serde_json::Map::new();
    for k in crate::browser_api::SETTINGS_WHITELIST {
        if let Some(v) = obj.get(k) {
            picked.insert((*k).to_string(), v.clone());
        }
    }
    // The engine stores the limit as `speed_limit_kbps`, while the settings write (and so
    // the restore) takes `speed_limit_bps`. Without this line the whitelisted key never
    // matched a field and a backup silently dropped the limit's value.
    if let Some(kbps) = obj.get("speed_limit_kbps").and_then(Value::as_i64) {
        picked.insert(
            "speed_limit_bps".to_string(),
            Value::from(kbps.saturating_mul(1024)),
        );
    }
    let settings = Value::Object(picked);
    Ok(SettingsBackupEnvelope {
        kind: BACKUP_MAGIC.to_string(),
        version: BACKUP_VERSION,
        exported_at: chrono::Utc::now().to_rfc3339(),
        digest: settings_digest(&settings),
        settings,
    })
}

/// Parses a backup file's text with every fail-closed gate, in order, each refusal
/// naming the gate: magic → version → digest → (then, via apply_settings_patch) the
/// settingsWrite whitelist itself.
pub fn restore_from_text(
    text: &str,
    engine: &Arc<Mutex<crate::download_engine::DownloadEngine>>,
) -> Result<Value, String> {
    let env: SettingsBackupEnvelope = serde_json::from_str(text)
        .map_err(|err| format!("not a valid AFRAIM72 settings backup: {err}"))?;
    if env.kind != BACKUP_MAGIC {
        return Err(format!(
            "wrong backup magic {:?} — expected {:?}",
            env.kind, BACKUP_MAGIC
        ));
    }
    if env.version != BACKUP_VERSION {
        return Err(format!(
            "unsupported backup version {} — this build understands version {BACKUP_VERSION} only",
            env.version
        ));
    }
    let actual = settings_digest(&env.settings);
    if actual != env.digest {
        return Err(format!(
            "backup digest mismatch: the file is corrupted or tampered (declared {}, computed {actual})",
            env.digest
        ));
    }
    // THE settingsWrite path itself — no bypass, no extra keys, no direct struct writes.
    let effective = crate::browser_api::apply_settings_patch(&env.settings, engine)?;
    Ok(serde_json::json!({
        "ok": true,
        "restored": env.settings.as_object().map(|o| o.len()).unwrap_or(0),
        "settings": effective,
    }))
}

/// RPC-side export: builds the envelope, writes ONE file (default under the engine's
/// data dir when no path is given), returns the reply with the digest and byte count.
pub fn export_to_file(
    path: Option<&str>,
    engine: &Arc<Mutex<crate::download_engine::DownloadEngine>>,
) -> Result<Value, String> {
    let env = build_envelope(engine)?;
    let text = serde_json::to_string_pretty(&env).map_err(|e| e.to_string())?;
    let stamp = chrono::Utc::now().format("%Y%m%d-%H%M%S");
    let final_path = match path {
        Some(p) if !p.trim().is_empty() => std::path::PathBuf::from(p.trim().to_string()),
        _ => {
            let e = engine.lock().unwrap();
            e.data_dir.join(format!("settings-backup-{stamp}.json"))
        }
    };
    if let Some(parent) = final_path.parent() {
        std::fs::create_dir_all(crate::paths::to_extended(parent))
            .map_err(|e| format!("backup dir create failed: {e}"))?;
    }
    std::fs::write(crate::paths::to_extended(&final_path), &text)
        .map_err(|e| format!("backup write failed: {e}"))?;
    let bytes = text.len() as u64;
    Ok(serde_json::json!({
        "ok": true,
        "path": final_path.to_string_lossy(),
        "bytes": bytes,
        "digest": env.digest,
        "version": env.version,
        "exportedAt": env.exported_at,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_events::AppEvents;
    use crate::download_engine::DownloadEngine;
    use std::sync::Arc;

    fn rig(tag: &str) -> (std::path::PathBuf, Arc<Mutex<DownloadEngine>>) {
        let d = std::env::temp_dir().join(format!("a72-sbackup-{tag}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        let engine = Arc::new(Mutex::new(
            DownloadEngine::new(d.clone(), Arc::new(AppEvents::default())).unwrap(),
        ));
        (d, engine)
    }

    #[test]
    fn canonical_json_sorts_recursively() {
        let v: Value =
            serde_json::from_str(r#"{"b":{"d":1,"c":2},"a":[3,{"z":1,"y":2}]}"#).unwrap();
        assert_eq!(
            canonical_json(&v),
            r#"{"a":[3,{"y":2,"z":1}],"b":{"c":2,"d":1}}"#
        );
    }

    #[test]
    fn the_export_carries_the_nine_settings_the_old_ui_wrote() {
        let (d, engine) = rig("nine");
        let env = build_envelope(&engine).unwrap();
        for k in [
            "max_segments",
            "max_concurrent_per_host",
            "mark_web_files",
            "auto_virus_scan",
            "virus_cmd",
            "auto_extract_archives",
            "ytdlp_enabled",
            "ytdlp_path",
            "clipboard_monitor",
        ] {
            assert!(
                env.settings.get(k).is_some(),
                "{k} is in the backup: {}",
                env.settings
            );
        }
        assert_eq!(
            env.settings.as_object().unwrap().len(),
            crate::browser_api::SETTINGS_WHITELIST.len(),
            "every whitelisted key is exported, none more"
        );
        let _ = d;
    }

    #[test]
    fn the_export_carries_the_speed_limit_value_in_the_unit_a_restore_takes() {
        let (d, engine) = rig("speed");
        engine.lock().unwrap().settings.speed_limit_kbps = 256;
        let env = build_envelope(&engine).unwrap();
        assert_eq!(env.settings["speed_limit_bps"], 262144, "{}", env.settings);
        let _ = d;
    }

    #[test]
    fn export_envelope_holds_whitelist_keys_only_and_digest_verifies() {
        let (d, engine) = rig("envelope");
        let env = build_envelope(&engine).unwrap();
        assert_eq!(env.kind, BACKUP_MAGIC);
        assert_eq!(env.version, BACKUP_VERSION);
        assert_eq!(env.digest, settings_digest(&env.settings));
        for k in env.settings.as_object().unwrap().keys() {
            assert!(
                crate::browser_api::SETTINGS_WHITELIST.contains(&k.as_str()),
                "exported key {k} is outside the settingsWrite whitelist"
            );
        }
        let _ = d;
    }

    #[test]
    fn restore_refuses_each_gate_by_name() {
        let (d, engine) = rig("gates");
        let env = build_envelope(&engine).unwrap();
        let good = serde_json::to_string(&env).unwrap();
        assert!(restore_from_text(&good, &engine).is_ok());

        // wrong magic
        let mut bad = env.clone();
        bad.kind = "OTHER".into();
        let err = restore_from_text(&serde_json::to_string(&bad).unwrap(), &engine).unwrap_err();
        assert!(err.contains("magic"));
        // unsupported version
        let mut bad = env.clone();
        bad.version = 2;
        let err = restore_from_text(&serde_json::to_string(&bad).unwrap(), &engine).unwrap_err();
        assert!(err.contains("version"));
        // tampered digest
        let mut bad = env.clone();
        bad.digest = "00".repeat(32);
        let err = restore_from_text(&serde_json::to_string(&bad).unwrap(), &engine).unwrap_err();
        assert!(err.contains("digest"));
        // smuggled field
        let err = restore_from_text(
            r#"{"kind":"AFRAIM72-SETTINGS-BACKUP","version":1,"exported_at":"x","settings":{},"digest":"x","extra":1}"#,
            &engine,
        )
        .unwrap_err();
        assert!(err.contains("unknown field") || err.contains("extra"));
        let _ = d;
    }

    #[test]
    fn restore_applies_through_the_whitelist_path_and_rejects_unknown_settings_keys() {
        let (d, engine) = rig("apply");
        let mut env = build_envelope(&engine).unwrap();
        env.settings["language"] = serde_json::json!("ar");
        env.settings["speed_limit_bps"] = serde_json::json!(1024 * 256);
        env.digest = settings_digest(&env.settings);
        let text = serde_json::to_string(&env).unwrap();
        let res = restore_from_text(&text, &engine).expect("valid payload must apply");
        assert_eq!(res["ok"], true);
        let e = engine.lock().unwrap();
        assert_eq!(e.settings.language, "ar");
        drop(e);
        // unknown key INSIDE the payload — the settingsWrite whitelist refuses it by name
        let mut env = build_envelope(&engine).unwrap();
        env.settings["notASettingsKey"] = serde_json::json!(1);
        env.digest = settings_digest(&env.settings);
        let err = restore_from_text(&serde_json::to_string(&env).unwrap(), &engine).unwrap_err();
        assert!(err.contains("unknown settings keys"), "{err}");
        assert!(err.contains("notASettingsKey"), "{err}");
        let _ = d;
    }

    #[test]
    fn export_to_file_writes_one_digest_signed_file() {
        let (d, engine) = rig("file");
        let res = export_to_file(None, &engine).unwrap();
        assert_eq!(res["ok"], true);
        let p = std::path::PathBuf::from(res["path"].as_str().unwrap());
        let text = std::fs::read_to_string(&p).unwrap();
        let env: SettingsBackupEnvelope = serde_json::from_str(&text).unwrap();
        assert_eq!(env.digest, res["digest"].as_str().unwrap());
        assert_eq!(res["bytes"].as_u64().unwrap(), text.len() as u64);
        let _ = d;
    }
}
