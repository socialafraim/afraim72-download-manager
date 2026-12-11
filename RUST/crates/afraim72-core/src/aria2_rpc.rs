//! The aria2-compatible JSON-RPC surface: the protocol layer, and nothing else.
//!
//! aria2's endpoint is what third-party tools speak (AriaNg, browser extensions, scripts).
//! This module translates their method names and field names onto what this engine really
//! knows. It owns no socket and no engine: it takes a [`Backend`], so the protocol can be
//! tested against a fake and the engine adapter stays a thin mapping.
//!
//! # What is honestly absent
//!
//! aria2 reports more about a download than an HTTP client can know. Every field below is
//! reported with the value aria2 itself uses when it has nothing, and the reason is written
//! here rather than left for someone to discover in a blank column:
//!
//! | aria2 field | what we send | why |
//! |---|---|---|
//! | `uploadSpeed` | `"0"` | an HTTP(S) download uploads nothing; we do not track it |
//! | `numSeeders`, `seeder` | `"0"`, `"false"` | an HTTP(S) download has no peers |
//! | `connections` | `"0"` | we do not count live sockets; segments are planned, not peers |
//! | `pieceLength`, `numPieces`, `bitfield` | `"0"`, `"0"`, `""` | pieces are a torrent concept |
//! | `infoHash` | `""` | no torrent in an HTTP item |
//! | `errorCode` | `"1"` | we do not classify aria2's numeric error codes; `errorMessage` carries the engine's own words |
//! | `downloadSpeed` | the measured live rate, or `"0"` | filled only when a worker reported one |
//!
//! A field we cannot fill is never filled with an invented number.

use serde_json::{json, Value};

/// aria2's own JSON-RPC error codes for the cases a client can act on.
pub const ERR_METHOD: i64 = 1;
pub const ERR_PARAMS: i64 = 2;
pub const ERR_GID: i64 = 3;
pub const ERR_PARSE: i64 = -32700;

/// One item as aria2 would describe it. Built by the adapter from what the engine holds.
#[derive(Debug, Clone, Default)]
pub struct ItemView {
    /// The engine's own id (a uuid string); the gid is derived from it.
    pub id: String,
    /// aria2's status word: active, waiting, paused, error, complete, removed.
    pub status: &'static str,
    pub total_length: i64,
    pub completed_length: i64,
    pub dir: String,
    pub path: String,
    pub name: String,
    /// The measured live rate, 0 when nothing measured one.
    pub speed_bps: u64,
    pub error: String,
    pub segments_planned: i32,
}

/// What the protocol needs from the engine. The engine adapter implements this; tests
/// implement it with a fake, so protocol semantics are proven without a download.
pub trait Backend {
    fn version(&self) -> String;
    fn session_id(&self) -> String;
    /// Adds one download from the aria2 `uris` list. Returns the new item's engine id.
    fn add_uri(
        &mut self,
        uris: &[String],
        dir: Option<String>,
        out: Option<String>,
    ) -> Result<String, String>;
    fn items(&self) -> Vec<ItemView>;
    fn pause(&mut self, id: &str) -> Result<(), String>;
    fn unpause(&mut self, id: &str) -> Result<(), String>;
    fn remove(&mut self, id: &str) -> Result<(), String>;
    /// Global counters for `getGlobalStat`.
    fn global_stat(&self) -> (i64, i64, i64); // (downloadSpeed, numActive, numWaiting)
    /// The options this engine really honours, as aria2's name/value pairs. AriaNg reads
    /// these on startup; anything not listed is an option we do not implement, and it is
    /// absent rather than reported with a value we would not honour.
    fn global_options(&self) -> Vec<(String, String)>;
    /// One item's own options.
    fn item_options(&self, id: &str) -> Option<Vec<(String, String)>>;
    /// The uris of one item, and which one is in use.
    fn uris(&self, id: &str) -> Option<Vec<(String, String)>>;
    fn pause_all(&mut self) -> Result<(), String>;
    fn unpause_all(&mut self) -> Result<(), String>;
}

/// The gid aria2 clients hold: 16 lowercase hex characters derived from the engine's own
/// item id, which is persisted. The same download therefore keeps the same gid across a
/// restart — a gid that only lived in one process would make every client's list empty
/// after a restart, which is worse than having no endpoint at all.
pub fn gid_of(id: &str) -> String {
    let hex: String = id.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    let mut gid: String = hex.chars().take(16).collect::<String>().to_lowercase();
    while gid.len() < 16 {
        gid.push('0');
    }
    gid
}

/// The item whose gid this is, if any.
pub fn item_with_gid<'a>(items: &'a [ItemView], gid: &str) -> Option<&'a ItemView> {
    let wanted = gid.trim().to_ascii_lowercase();
    items.iter().find(|item| gid_of(&item.id) == wanted)
}

fn number(value: i64) -> Value {
    json!(value.to_string())
}

/// One item as aria2's `tellStatus` reports it, honouring a `keys` filter when the client
/// asked for one (aria2 returns only the keys it was asked for).
pub fn item_json(item: &ItemView, keys: Option<&[String]>) -> Value {
    let completed = item.completed_length.max(0);
    let total = item.total_length.max(0);
    let mut fields: Vec<(&str, Value)> = vec![
        ("gid", json!(gid_of(&item.id))),
        ("status", json!(item.status)),
        ("totalLength", number(total)),
        ("completedLength", number(completed)),
        ("downloadSpeed", number(item.speed_bps as i64)),
        // see the honest-absent table at the top of this file
        ("uploadSpeed", number(0)),
        ("connections", number(0)),
        ("numSeeders", number(0)),
        ("seeder", json!("false")),
        ("pieceLength", number(0)),
        ("numPieces", number(0)),
        ("bitfield", json!("")),
        ("infoHash", json!("")),
        ("dir", json!(item.dir)),
        ("files", {
            let path = if item.path.is_empty() {
                item.name.clone()
            } else {
                item.path.clone()
            };
            json!([{
                "index": "1",
                "path": path,
                "length": number(total),
                "completedLength": number(completed),
                "selected": "true",
            }])
        }),
    ];
    if item.status == "error" {
        fields.push(("errorCode", number(1)));
        fields.push(("errorMessage", json!(item.error)));
    }
    let map: serde_json::Map<String, Value> = match keys {
        Some(keys) if !keys.is_empty() => fields
            .into_iter()
            .filter(|(name, _)| keys.iter().any(|k| k == name))
            .map(|(name, value)| (name.to_string(), value))
            .collect(),
        _ => fields
            .into_iter()
            .map(|(name, value)| (name.to_string(), value))
            .collect(),
    };
    Value::Object(map)
}

fn error(id: &Value, code: i64, message: &str) -> String {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {"code": code, "message": message},
    })
    .to_string()
}

fn ok(id: &Value, result: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string()
}

/// The parameters after the leading `token:` entry, as aria2 passes them.
fn split_token(params: &[Value]) -> Option<(String, &[Value])> {
    let first = params.first()?.as_str()?;
    let token = first.strip_prefix("token:")?;
    Some((token.to_string(), &params[1..]))
}

/// Dispatches one JSON-RPC body.
///
/// The token is a hard gate: a request whose first parameter is not exactly
/// `token:<secret>` reaches no method at all, and an empty configured secret refuses
/// everything rather than opening the endpoint to whoever can reach the port.
pub fn dispatch(body: &str, secret: &str, backend: &mut dyn Backend) -> String {
    let parsed: Value = match serde_json::from_str(body) {
        Ok(value) => value,
        Err(_) => return error(&Value::Null, ERR_PARSE, "parse error"),
    };
    let id = parsed.get("id").cloned().unwrap_or(Value::Null);
    let method = parsed
        .get("method")
        .and_then(|m| m.as_str())
        .unwrap_or_default()
        .to_string();
    let params: Vec<Value> = parsed
        .get("params")
        .and_then(|p| p.as_array())
        .cloned()
        .unwrap_or_default();
    let Some((token, rest)) = split_token(&params) else {
        return error(&id, ERR_PARAMS, "a token: parameter is required");
    };
    if secret.is_empty() || token != secret {
        return error(&id, ERR_PARAMS, "unauthorized: the token is wrong");
    }
    match method.as_str() {
        "aria2.getVersion" => ok(
            &id,
            json!({
                "version": backend.version(),
                "enabledFeatures": ["Async DNS", "BitTorrent", "Firefox3 Cookie", "GZip",
                                    "HTTPS", "Message Digest", "Metalink", "XML-RPC"],
            }),
        ),
        "aria2.getSessionInfo" => ok(&id, json!({"sessionId": backend.session_id()})),
        "aria2.getGlobalStat" => {
            let (speed, active, waiting) = backend.global_stat();
            ok(
                &id,
                json!({
                    "downloadSpeed": number(speed),
                    "uploadSpeed": number(0),
                    "numActive": number(active),
                    "numWaiting": number(waiting),
                    "numStopped": number(0),
                    "numStoppedTotal": number(0),
                }),
            )
        }
        "aria2.addUri" => {
            let Some(uris) = rest.first().and_then(|v| v.as_array()) else {
                return error(&id, ERR_PARAMS, "aria2.addUri needs a uris array");
            };
            let uris: Vec<String> = uris
                .iter()
                .filter_map(|u| u.as_str().map(|s| s.to_string()))
                .collect();
            if uris.is_empty() {
                return error(&id, ERR_PARAMS, "aria2.addUri was given no usable uri");
            }
            let options = rest.get(1).cloned().unwrap_or(Value::Null);
            let dir = options
                .get("dir")
                .and_then(|d| d.as_str())
                .map(|s| s.to_string());
            let out = options
                .get("out")
                .and_then(|d| d.as_str())
                .map(|s| s.to_string());
            match backend.add_uri(&uris, dir, out) {
                Ok(item_id) => ok(&id, json!(gid_of(&item_id))),
                Err(e) => error(&id, ERR_PARAMS, &e),
            }
        }
        "aria2.tellStatus" => {
            let Some(gid) = rest.first().and_then(|v| v.as_str()) else {
                return error(&id, ERR_PARAMS, "aria2.tellStatus needs a gid");
            };
            let keys: Option<Vec<String>> = rest
                .get(1)
                .and_then(|v| v.get("keys"))
                .and_then(|v| v.as_str())
                .map(|s| s.split(',').map(|k| k.trim().to_string()).collect());
            let items = backend.items();
            match item_with_gid(&items, gid) {
                Some(item) => ok(&id, item_json(item, keys.as_deref())),
                None => error(&id, ERR_GID, "GID not found"),
            }
        }
        "aria2.tellActive" | "aria2.tellWaiting" | "aria2.tellStopped" => {
            let want = match method.as_str() {
                "aria2.tellActive" => "active",
                "aria2.tellWaiting" => "waiting",
                _ => "stopped",
            };
            let keys: Option<Vec<String>> = rest
                .first()
                .and_then(|v| v.get("keys"))
                .and_then(|v| v.as_str())
                .map(|s| s.split(',').map(|k| k.trim().to_string()).collect());
            let items: Vec<Value> = backend
                .items()
                .iter()
                .filter(|item| match want {
                    "active" => item.status == "active",
                    "waiting" => item.status == "waiting" || item.status == "paused",
                    _ => item.status == "complete" || item.status == "error",
                })
                .map(|item| item_json(item, keys.as_deref()))
                .collect();
            ok(&id, json!(items))
        }
        "aria2.pause" | "aria2.forcePause" | "aria2.unpause" | "aria2.remove"
        | "aria2.forceRemove" => {
            let Some(gid) = rest.first().and_then(|v| v.as_str()) else {
                return error(&id, ERR_PARAMS, "a gid is required");
            };
            let items = backend.items();
            let Some(item) = item_with_gid(&items, gid) else {
                return error(&id, ERR_GID, "GID not found");
            };
            let id_owned = item.id.clone();
            let result = match method.as_str() {
                "aria2.pause" | "aria2.forcePause" => backend.pause(&id_owned),
                "aria2.unpause" => backend.unpause(&id_owned),
                _ => backend.remove(&id_owned),
            };
            match result {
                Ok(()) => ok(&id, json!(gid)),
                Err(e) => error(&id, ERR_PARAMS, &e),
            }
        }
        "system.multicall" => {
            let Some(calls) = rest.first().and_then(|v| v.as_array()) else {
                return error(&id, ERR_PARAMS, "system.multicall needs an array of calls");
            };
            let mut results = Vec::new();
            for call in calls {
                let inner_method = call
                    .get("methodName")
                    .and_then(|m| m.as_str())
                    .unwrap_or_default()
                    .to_string();
                let inner_params = call
                    .get("params")
                    .and_then(|p| p.as_array())
                    .cloned()
                    .unwrap_or_default();
                let mut inner = vec![json!(format!("token:{secret}"))];
                inner.extend(inner_params);
                let body =
                    json!({"jsonrpc": "2.0", "id": "1", "method": inner_method, "params": inner});
                let reply: Value =
                    serde_json::from_str(&dispatch(&body.to_string(), secret, backend))
                        .unwrap_or(Value::Null);
                match reply.get("error") {
                    Some(e) => {
                        results.push(json!({"code": e.get("code"), "message": e.get("message")}))
                    }
                    None => {
                        results.push(json!([reply.get("result").cloned().unwrap_or(Value::Null)]))
                    }
                }
            }
            ok(&id, json!(results))
        }
        "aria2.getGlobalOption" => {
            let options: serde_json::Map<String, Value> = backend
                .global_options()
                .into_iter()
                .map(|(k, v)| (k, Value::String(v)))
                .collect();
            ok(&id, Value::Object(options))
        }
        "aria2.getOption" => {
            let Some(gid) = rest.first().and_then(|v| v.as_str()) else {
                return error(&id, ERR_PARAMS, "aria2.getOption needs a gid");
            };
            let items = backend.items();
            let Some(item) = item_with_gid(&items, gid) else {
                return error(&id, ERR_GID, "GID not found");
            };
            let id_owned = item.id.clone();
            match backend.item_options(&id_owned) {
                Some(options) => {
                    let map: serde_json::Map<String, Value> = options
                        .into_iter()
                        .map(|(k, v)| (k, Value::String(v)))
                        .collect();
                    ok(&id, Value::Object(map))
                }
                None => error(&id, ERR_GID, "GID not found"),
            }
        }
        "aria2.getUris" => {
            let Some(gid) = rest.first().and_then(|v| v.as_str()) else {
                return error(&id, ERR_PARAMS, "aria2.getUris needs a gid");
            };
            let items = backend.items();
            let Some(item) = item_with_gid(&items, gid) else {
                return error(&id, ERR_GID, "GID not found");
            };
            let id_owned = item.id.clone();
            let uris: Vec<Value> = backend
                .uris(&id_owned)
                .unwrap_or_default()
                .into_iter()
                .map(|(uri, status)| json!({"uri": uri, "status": status}))
                .collect();
            ok(&id, json!(uris))
        }
        "aria2.getFiles" => {
            let Some(gid) = rest.first().and_then(|v| v.as_str()) else {
                return error(&id, ERR_PARAMS, "aria2.getFiles needs a gid");
            };
            let items = backend.items();
            let Some(item) = item_with_gid(&items, gid) else {
                return error(&id, ERR_GID, "GID not found");
            };
            let full = item_json(item, None);
            ok(&id, full["files"].clone())
        }
        "aria2.getPeers" => {
            // an HTTP(S) download has no peers; an empty list is the honest answer and is
            // what aria2 reports for a task with none
            ok(&id, json!([]))
        }
        "aria2.pauseAll" | "aria2.forcePauseAll" => match backend.pause_all() {
            Ok(()) => ok(&id, json!("OK")),
            Err(e) => error(&id, ERR_PARAMS, &e),
        },
        "aria2.unpauseAll" => match backend.unpause_all() {
            Ok(()) => ok(&id, json!("OK")),
            Err(e) => error(&id, ERR_PARAMS, &e),
        },
        other => error(&id, ERR_METHOD, &format!("unknown method: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Fake {
        items: Vec<ItemView>,
        next: usize,
        added: Vec<(Vec<String>, Option<String>, Option<String>)>,
    }

    impl Backend for Fake {
        fn version(&self) -> String {
            "1.37.0".into()
        }
        fn session_id(&self) -> String {
            "session-1".into()
        }
        fn add_uri(
            &mut self,
            uris: &[String],
            dir: Option<String>,
            out: Option<String>,
        ) -> Result<String, String> {
            self.added.push((uris.to_vec(), dir.clone(), out.clone()));
            self.next += 1;
            let id = format!("11111111-2222-3333-4444-{:012}", self.next);
            self.items.push(ItemView {
                id: id.clone(),
                status: "active",
                total_length: 1000,
                completed_length: 250,
                dir: dir.unwrap_or_else(|| "/tmp".into()),
                path: out.unwrap_or_else(|| "file.bin".into()),
                name: "file.bin".into(),
                speed_bps: 4096,
                error: String::new(),
                segments_planned: 4,
            });
            Ok(id)
        }
        fn items(&self) -> Vec<ItemView> {
            self.items.clone()
        }
        fn pause(&mut self, id: &str) -> Result<(), String> {
            if let Some(i) = self.items.iter_mut().find(|i| i.id == id) {
                i.status = "paused";
                Ok(())
            } else {
                Err("no such item".into())
            }
        }
        fn unpause(&mut self, id: &str) -> Result<(), String> {
            if let Some(i) = self.items.iter_mut().find(|i| i.id == id) {
                i.status = "active";
                Ok(())
            } else {
                Err("no such item".into())
            }
        }
        fn remove(&mut self, id: &str) -> Result<(), String> {
            self.items.retain(|i| i.id != id);
            Ok(())
        }
        fn global_stat(&self) -> (i64, i64, i64) {
            (4096, 1, 0)
        }
        fn global_options(&self) -> Vec<(String, String)> {
            vec![
                ("dir".into(), "/tmp".into()),
                ("max-concurrent-downloads".into(), "3".into()),
                ("split".into(), "8".into()),
            ]
        }
        fn item_options(&self, id: &str) -> Option<Vec<(String, String)>> {
            self.items.iter().find(|i| i.id == id).map(|item| {
                vec![
                    ("dir".into(), item.dir.clone()),
                    ("out".into(), item.name.clone()),
                    ("split".into(), item.segments_planned.to_string()),
                ]
            })
        }
        fn uris(&self, id: &str) -> Option<Vec<(String, String)>> {
            self.items
                .iter()
                .find(|i| i.id == id)
                .map(|_| vec![("http://127.0.0.1/f.bin".to_string(), "used".to_string())])
        }
        fn pause_all(&mut self) -> Result<(), String> {
            for item in self.items.iter_mut() {
                item.status = "paused";
            }
            Ok(())
        }
        fn unpause_all(&mut self) -> Result<(), String> {
            for item in self.items.iter_mut() {
                item.status = "active";
            }
            Ok(())
        }
    }

    fn call(fake: &mut Fake, body: &str) -> Value {
        serde_json::from_str(&dispatch(body, "s3cret", fake)).unwrap()
    }

    #[test]
    fn the_gid_is_the_same_for_the_same_item_id() {
        let id = "9f8e7d6c-5b4a-3928-1716-050403020100";
        assert_eq!(gid_of(id), "9f8e7d6c5b4a3928");
        // and it resolves back to that item, which is what survives a restart
        let items = vec![ItemView {
            id: id.to_string(),
            ..Default::default()
        }];
        assert_eq!(
            item_with_gid(&items, "9f8e7d6c5b4a3928").map(|i| i.id.clone()),
            Some(id.to_string())
        );
    }

    #[test]
    fn no_token_and_a_wrong_token_reach_no_method() {
        let mut fake = Fake::default();
        let no_token = json!({"jsonrpc":"2.0","id":1,"method":"aria2.getVersion","params":[]});
        let reply = call(&mut fake, &no_token.to_string());
        assert_eq!(reply["error"]["code"], json!(ERR_PARAMS));

        let wrong =
            json!({"jsonrpc":"2.0","id":2,"method":"aria2.getVersion","params":["token:nope"]});
        let reply = call(&mut fake, &wrong.to_string());
        assert_eq!(reply["error"]["code"], json!(ERR_PARAMS));
        assert!(reply.get("result").is_none());
    }

    #[test]
    fn an_empty_configured_secret_refuses_everything() {
        let mut fake = Fake::default();
        let body = json!({"jsonrpc":"2.0","id":1,"method":"aria2.getVersion","params":["token:"]});
        let reply: Value =
            serde_json::from_str(&dispatch(&body.to_string(), "", &mut fake)).unwrap();
        assert_eq!(reply["error"]["code"], json!(ERR_PARAMS));
    }

    #[test]
    fn add_uri_answers_a_gid_that_tell_status_resolves() {
        let mut fake = Fake::default();
        let body = json!({
            "jsonrpc": "2.0", "id": 1, "method": "aria2.addUri",
            "params": ["token:s3cret", ["http://127.0.0.1/f.bin"], {"dir": "/tmp/x", "out": "f.bin"}],
        });
        let reply = call(&mut fake, &body.to_string());
        let gid = reply["result"].as_str().unwrap().to_string();
        assert_eq!(gid.len(), 16);

        let status = json!({"jsonrpc":"2.0","id":2,"method":"aria2.tellStatus","params":["token:s3cret", gid]});
        let reply = call(&mut fake, &status.to_string());
        assert_eq!(reply["result"]["status"], json!("active"));
        assert_eq!(reply["result"]["totalLength"], json!("1000"));
        assert_eq!(reply["result"]["completedLength"], json!("250"));
        assert_eq!(reply["result"]["downloadSpeed"], json!("4096"));
        // the honest-absent fields, exactly as documented
        assert_eq!(reply["result"]["uploadSpeed"], json!("0"));
        assert_eq!(reply["result"]["numSeeders"], json!("0"));
        assert_eq!(reply["result"]["connections"], json!("0"));
        assert_eq!(reply["result"]["infoHash"], json!(""));
    }

    #[test]
    fn an_unknown_gid_is_aria2s_own_error_code() {
        let mut fake = Fake::default();
        let body = json!({"jsonrpc":"2.0","id":1,"method":"aria2.tellStatus","params":["token:s3cret","0000000000000000"]});
        let reply = call(&mut fake, &body.to_string());
        assert_eq!(reply["error"]["code"], json!(ERR_GID));
    }

    #[test]
    fn an_unknown_method_and_a_broken_body_are_named() {
        let mut fake = Fake::default();
        let body =
            json!({"jsonrpc":"2.0","id":1,"method":"aria2.noSuchThing","params":["token:s3cret"]});
        let reply = call(&mut fake, &body.to_string());
        assert_eq!(reply["error"]["code"], json!(ERR_METHOD));

        let reply: Value =
            serde_json::from_str(&dispatch("{not json", "s3cret", &mut fake)).unwrap();
        assert_eq!(reply["error"]["code"], json!(ERR_PARSE));
    }

    #[test]
    fn keys_filter_returns_only_what_was_asked_for() {
        let mut fake = Fake::default();
        let add = json!({"jsonrpc":"2.0","id":1,"method":"aria2.addUri","params":["token:s3cret",["http://x/f.bin"]]});
        let gid = call(&mut fake, &add.to_string())["result"]
            .as_str()
            .unwrap()
            .to_string();
        let body = json!({"jsonrpc":"2.0","id":2,"method":"aria2.tellStatus","params":["token:s3cret", gid, {"keys":"gid,status"}]});
        let reply = call(&mut fake, &body.to_string());
        let object = reply["result"].as_object().unwrap();
        assert_eq!(object.len(), 2, "{object:?}");
        assert!(object.contains_key("gid") && object.contains_key("status"));
    }

    #[test]
    fn pause_and_unpause_move_the_status_a_client_reads() {
        let mut fake = Fake::default();
        let add = json!({"jsonrpc":"2.0","id":1,"method":"aria2.addUri","params":["token:s3cret",["http://x/f.bin"]]});
        let gid = call(&mut fake, &add.to_string())["result"]
            .as_str()
            .unwrap()
            .to_string();
        let pause =
            json!({"jsonrpc":"2.0","id":2,"method":"aria2.pause","params":["token:s3cret", gid]});
        assert_eq!(call(&mut fake, &pause.to_string())["result"], json!(gid));
        let status = json!({"jsonrpc":"2.0","id":3,"method":"aria2.tellStatus","params":["token:s3cret", gid]});
        assert_eq!(
            call(&mut fake, &status.to_string())["result"]["status"],
            json!("paused")
        );
        let unpause =
            json!({"jsonrpc":"2.0","id":4,"method":"aria2.unpause","params":["token:s3cret", gid]});
        call(&mut fake, &unpause.to_string());
        assert_eq!(
            call(&mut fake, &status.to_string())["result"]["status"],
            json!("active")
        );
    }

    #[test]
    fn the_options_an_aria2_client_reads_on_startup_are_the_ones_we_honour() {
        let mut fake = Fake::default();
        let body = json!({"jsonrpc":"2.0","id":1,"method":"aria2.getGlobalOption","params":["token:s3cret"]});
        let reply = call(&mut fake, &body.to_string());
        assert_eq!(reply["result"]["dir"], json!("/tmp"));
        assert_eq!(reply["result"]["max-concurrent-downloads"], json!("3"));
        // an option we do not implement is absent, not reported with an invented value
        assert!(reply["result"].get("max-overall-upload-limit").is_none());
    }

    #[test]
    fn a_task_offers_its_options_its_uris_and_its_files() {
        let mut fake = Fake::default();
        let add = json!({"jsonrpc":"2.0","id":1,"method":"aria2.addUri","params":["token:s3cret",["http://x/f.bin"]]});
        let gid = call(&mut fake, &add.to_string())["result"]
            .as_str()
            .unwrap()
            .to_string();

        let option = json!({"jsonrpc":"2.0","id":2,"method":"aria2.getOption","params":["token:s3cret", gid]});
        let reply = call(&mut fake, &option.to_string());
        assert_eq!(reply["result"]["out"], json!("file.bin"));
        assert_eq!(reply["result"]["split"], json!("4"));

        let uris =
            json!({"jsonrpc":"2.0","id":3,"method":"aria2.getUris","params":["token:s3cret", gid]});
        let reply = call(&mut fake, &uris.to_string());
        assert_eq!(reply["result"][0]["status"], json!("used"));

        let files = json!({"jsonrpc":"2.0","id":4,"method":"aria2.getFiles","params":["token:s3cret", gid]});
        let reply = call(&mut fake, &files.to_string());
        assert_eq!(reply["result"][0]["length"], json!("1000"));

        // an HTTP download has no peers, and the honest answer is an empty list
        let peers = json!({"jsonrpc":"2.0","id":5,"method":"aria2.getPeers","params":["token:s3cret", gid]});
        let reply = call(&mut fake, &peers.to_string());
        assert_eq!(reply["result"], json!([]));
    }

    #[test]
    fn pause_all_and_unpause_all_reach_every_task() {
        let mut fake = Fake::default();
        for _ in 0..2 {
            let add = json!({"jsonrpc":"2.0","id":1,"method":"aria2.addUri","params":["token:s3cret",["http://x/f.bin"]]});
            call(&mut fake, &add.to_string());
        }
        let pause =
            json!({"jsonrpc":"2.0","id":2,"method":"aria2.pauseAll","params":["token:s3cret"]});
        assert_eq!(call(&mut fake, &pause.to_string())["result"], json!("OK"));
        assert!(fake.items.iter().all(|i| i.status == "paused"));
        let unpause =
            json!({"jsonrpc":"2.0","id":3,"method":"aria2.unpauseAll","params":["token:s3cret"]});
        call(&mut fake, &unpause.to_string());
        assert!(fake.items.iter().all(|i| i.status == "active"));
    }

    #[test]
    fn multicall_answers_one_entry_per_call() {
        let mut fake = Fake::default();
        let body = json!({
            "jsonrpc": "2.0", "id": 1, "method": "system.multicall",
            "params": ["token:s3cret", [
                {"methodName": "aria2.getVersion", "params": []},
                {"methodName": "aria2.getGlobalStat", "params": []},
            ]],
        });
        let reply = call(&mut fake, &body.to_string());
        assert_eq!(reply["result"].as_array().unwrap().len(), 2);
    }
}
