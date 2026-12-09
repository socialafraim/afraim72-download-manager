//! listio — .a72list download-list export/import (owner request O-3): one JSON
//! document carrying the item list for cross-device sync. Our own format.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::time::SystemTime;

pub const A72LIST_SCHEMA: &str = "a72list";
pub const A72LIST_VERSION: u64 = 1;

/// One exported download item (contract = 11 fields; the "12 fields" in the
/// coordinator brief was a miscount — reconciled with Reviewer X). `state` is
/// carried verbatim as a string so the format stays decoupled from the
/// engine's in-memory state machine; the importer decides what to do with it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct A72Record {
    pub id: String,
    pub url: String,
    pub name: String,
    pub category: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    pub queue: String,
    pub state: String,
    pub bytes_total: u64,
    pub bytes_done: u64,
    pub dest: Option<String>,
    pub sha256: Option<String>,
}

/// Export records to a pretty-printed .a72list document:
/// `{"schema":"a72list","version":1,"exported_unix":<now>,"items":[...]}`.
pub fn export(records: &[A72Record]) -> Result<String, String> {
    let doc = serde_json::json!({
        "schema": A72LIST_SCHEMA,
        "version": A72LIST_VERSION,
        "exported_unix": now_unix(),
        "items": records,
    });
    serde_json::to_string_pretty(&doc).map_err(|e| format!("a72list export failed: {e}"))
}

/// Import an .a72list document. Refusals are named, never silent:
/// wrong schema → "not an a72list document"; version above ours → refusal
/// (one-way forward compatibility, like settings); duplicate ids → refusal.
/// An empty items array is valid and yields an empty list.
pub fn import(text: &str) -> Result<Vec<A72Record>, String> {
    let mut v: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("a72list import: not valid JSON: {e}"))?;
    if v.get("schema").and_then(|s| s.as_str()) != Some(A72LIST_SCHEMA) {
        return Err("not an a72list document".to_string());
    }
    let version = v
        .get("version")
        .and_then(|s| s.as_u64())
        .ok_or_else(|| "a72list document has no version".to_string())?;
    if version > A72LIST_VERSION {
        return Err("a72list from a newer version — refusing".to_string());
    }
    let Some(items) = v.get_mut("items") else {
        return Err("a72list document has no items array".to_string());
    };
    // take() moves the array out instead of cloning it (half the peak memory
    // on large lists; the envelope is not needed afterwards).
    let records: Vec<A72Record> =
        serde_json::from_value(items.take()).map_err(|e| format!("a72list items corrupt: {e}"))?;
    let mut seen = BTreeSet::new();
    for r in &records {
        if !seen.insert(r.id.as_str()) {
            return Err(format!("a72list duplicate item id: {}", r.id));
        }
    }
    Ok(records)
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(id: &str) -> A72Record {
        A72Record {
            id: id.to_string(),
            url: format!("https://example.org/{id}.iso"),
            name: format!("{id}.iso"),
            category: Some("Programs".to_string()),
            tags: vec!["linux".to_string(), "rescue".to_string()],
            queue: "main".to_string(),
            state: "done".to_string(),
            bytes_total: 734_003_200,
            bytes_done: 734_003_200,
            dest: Some(format!("/data/incoming/{id}.iso")),
            sha256: Some("ab".repeat(32)),
        }
    }

    #[test]
    fn export_import_roundtrip_keeps_items_verbatim() {
        let items = vec![rec("d-1"), rec("d-2")];
        let text = export(&items).unwrap();
        // Envelope contract: pretty JSON with schema/version/exported_unix.
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["schema"], A72LIST_SCHEMA);
        assert_eq!(v["version"], A72LIST_VERSION);
        assert!(
            v["exported_unix"].is_u64(),
            "export stamps a real unix time"
        );
        // Roundtrip: items equality (exported_unix is envelope-only and
        // deliberately not part of the comparison).
        let back = import(&text).unwrap();
        assert_eq!(back, items);
    }

    #[test]
    fn import_refuses_wrong_schema_and_bad_json() {
        let e = import(r#"{"schema":"otherlist","version":1,"items":[]}"#).unwrap_err();
        assert!(e.contains("not an a72list"), "{e}");
        let e = import(r#"{"version":1,"items":[]}"#).unwrap_err();
        assert!(e.contains("not an a72list"), "{e}");
        let e = import("}{ not json").unwrap_err();
        assert!(e.contains("not valid JSON"), "{e}");
    }

    #[test]
    fn import_refuses_newer_version() {
        let doc = r#"{"schema":"a72list","version":2,"items":[]}"#;
        let e = import(doc).unwrap_err();
        assert!(e.contains("newer version"), "{e}");
    }

    #[test]
    fn import_refuses_duplicate_ids() {
        // Export itself stays permissive (the engine owns state validity);
        // the gate is on import: a document with colliding ids is refused.
        let text = export(&[rec("d-1"), rec("d-1")]).unwrap();
        let e = import(&text).unwrap_err();
        assert!(e.contains("duplicate item id: d-1"), "{e}");
    }

    #[test]
    fn empty_list_is_valid() {
        let text = export(&[]).unwrap();
        let back = import(&text).unwrap();
        assert!(back.is_empty(), "empty items array roundtrips to []");
    }

    #[test]
    fn tags_default_to_empty_on_import() {
        // Older/hand-written items without a tags array still import.
        let doc = r#"{"schema":"a72list","version":1,"items":[
            {"id":"d-9","url":"https://x/y","name":"y","category":null,
             "queue":"main","state":"paused","bytes_total":0,"bytes_done":0,
             "dest":null,"sha256":null}]}"#;
        let back = import(doc).unwrap();
        assert_eq!(back.len(), 1);
        assert!(back[0].tags.is_empty(), "missing tags default to []");
    }
}
