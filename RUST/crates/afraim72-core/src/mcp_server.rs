//! Ported from McpServer.cs (spec §9.5 McpServer) — Model Context Protocol over stdio.
//!
//! One JSON-RPC 2.0 request per stdin line; one JSON-RPC response per stdout line.
//! Everything that is not a response goes to stderr — stdout carries protocol frames
//! only. `shutdown` (and EOF) end the loop with exit code 0. Dispatch goes to the real
//! engine; a failing tool call is reported as an `isError` tool result, never invented
//! around (truth law).

use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::sync::{Arc, Mutex};

use crate::download_engine::{DownloadEngine, NewDownload};

/// MCP protocol revision this server speaks.
pub const PROTOCOL_VERSION: &str = "2025-06-18";

/// A protocol-level failure (travels as a JSON-RPC error, not a tool result).
struct ToolFailure {
    code: i64,
    message: String,
}

impl ToolFailure {
    fn protocol(message: impl Into<String>) -> Self {
        Self {
            code: -32602,
            message: message.into(),
        }
    }
    fn unknown_tool(name: &str) -> Self {
        Self {
            code: -32601,
            message: format!("unknown tool {name}"),
        }
    }
}

fn server_info() -> Value {
    json!({
        "name": "afraim72",
        "version": env!("CARGO_PKG_VERSION"),
    })
}

/// The static tool list — six tools over the real engine, with JSON-Schema inputs.
pub fn tool_list() -> Value {
    json!([
        {
            "name": "add_download",
            "description": "Add a download to the AFRAIM72 engine (http/https/ftp/ftps).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "url": { "type": "string", "description": "the direct download URL" },
                    "folder": { "type": "string", "description": "destination folder" },
                    "fileName": { "type": "string", "description": "optional file name" },
                    "autoStart": { "type": "boolean", "description": "start immediately (default false)" }
                },
                "required": ["url"]
            }
        },
        {
            "name": "list_downloads",
            "description": "List every download item with its measured state.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "pause",
            "description": "Pause a downloading item by id.",
            "inputSchema": {
                "type": "object",
                "properties": { "id": { "type": "string" } },
                "required": ["id"]
            }
        },
        {
            "name": "resume",
            "description": "Resume (restart) a paused or failed item by id.",
            "inputSchema": {
                "type": "object",
                "properties": { "id": { "type": "string" } },
                "required": ["id"]
            }
        },
        {
            "name": "remove",
            "description": "Remove an item from the list by id (keeps files on disk).",
            "inputSchema": {
                "type": "object",
                "properties": { "id": { "type": "string" } },
                "required": ["id"]
            }
        },
        {
            "name": "probe",
            "description": "Probe a URL and report measured status, length and range support.",
            "inputSchema": {
                "type": "object",
                "properties": { "url": { "type": "string" } },
                "required": ["url"]
            }
        }
    ])
}

/// JSON-RPC envelope helpers.
fn reply_ok(id: Value, result: Value) -> Option<String> {
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string())
}

fn reply_error(id: Value, code: i64, message: impl Into<String>) -> Option<String> {
    Some(
        json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message.into() } })
            .to_string(),
    )
}

fn tool_result(payload: &Value) -> Value {
    json!({
        "content": [ { "type": "text", "text": payload.to_string() } ],
        "isError": false,
    })
}

// reason: documented tolerated list (R7-ORDER-ADDENDUM §أ-2 leg 4) — reserved MCP error mapping
#[allow(dead_code)]
fn tool_error(message: &str) -> Value {
    json!({
        "content": [ { "type": "text", "text": message } ],
        "isError": true,
    })
}

fn parse_id_param(arguments: &Value) -> Result<uuid::Uuid, ToolFailure> {
    let raw = arguments
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| ToolFailure::protocol("an id argument is required"))?;
    uuid::Uuid::parse_str(raw)
        .map_err(|e| ToolFailure::protocol(format!("unparsable item id: {e}")))
}

/// The `tools/call` dispatch — the same engine rules the bridge applies.
fn call_tool(engine: &Arc<Mutex<DownloadEngine>>, params: &Value) -> Result<Value, ToolFailure> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| ToolFailure::protocol("tools/call needs params.name"))?;
    let arguments = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let mut eng = engine.lock().map_err(|_| ToolFailure {
        code: -32000,
        message: "engine lock poisoned".into(),
    })?;
    match name {
        "add_download" => {
            let url = arguments
                .get("url")
                .and_then(Value::as_str)
                .ok_or_else(|| ToolFailure::protocol("add_download needs a url argument"))?;
            let mut nd = NewDownload {
                url: url.to_string(),
                ..Default::default()
            };
            if let Some(v) = arguments.get("folder").and_then(Value::as_str) {
                nd.folder = v.to_string();
            }
            if let Some(v) = arguments.get("fileName").and_then(Value::as_str) {
                nd.file_name = v.to_string();
            }
            // MCP drives the lifecycle itself, so the default is NOT to auto-start.
            let auto_start = arguments
                .get("autoStart")
                .or_else(|| arguments.get("start"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            nd.auto_start = auto_start;
            let id = eng.add(nd).map_err(|e| ToolFailure {
                code: -32000,
                message: e,
            })?;
            let item = eng.store.find(id).ok_or_else(|| ToolFailure {
                code: -32000,
                message: format!("item {id} vanished after add"),
            })?;
            Ok(tool_result(&json!({
                "id": id.to_string(),
                "name": item.file_name,
                "state": format!("{:?}", item.state).to_ascii_lowercase(),
            })))
        }
        "list_downloads" => {
            let items = eng.list();
            let described: Vec<Value> = items
                .iter()
                .map(|item| {
                    json!({
                        "id": item.id.to_string(),
                        "name": item.file_name,
                        "url": item.url,
                        "state": format!("{:?}", item.state).to_ascii_lowercase(),
                        "received": item.received(),
                        "total": item.total_size,
                    })
                })
                .collect();
            Ok(tool_result(
                &json!({ "count": described.len(), "items": described }),
            ))
        }
        "pause" | "resume" | "remove" => {
            let id = parse_id_param(&arguments)?;
            let outcome = match name {
                "pause" => eng.pause(id),
                "resume" => eng.resume(id),
                _ => eng.remove(id, false),
            };
            outcome.map_err(|e| ToolFailure {
                code: -32000,
                message: e,
            })?;
            Ok(tool_result(&json!({ "ok": true, "id": id.to_string() })))
        }
        "probe" => {
            let url = arguments
                .get("url")
                .and_then(Value::as_str)
                .ok_or_else(|| ToolFailure::protocol("probe needs a url argument"))?;
            let result = eng.probe(url).map_err(|e| ToolFailure {
                code: -32000,
                message: e,
            })?;
            serde_json::to_value(result)
                .map(|v| tool_result(&v))
                .map_err(|e| ToolFailure {
                    code: -32000,
                    message: format!("probe serialize failed: {e}"),
                })
        }
        other => Err(ToolFailure::unknown_tool(other)),
    }
}

/// Handles one protocol line. `None` means shutdown (exit 0). An empty string means
/// "consumed, no reply" (notifications and blank lines). Everything else is one
/// JSON-RPC response line.
pub fn handle_request(engine: &Arc<Mutex<DownloadEngine>>, line: &str) -> Option<String> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Some(String::new());
    }
    let parsed: Value = match serde_json::from_str(trimmed) {
        Ok(v) => v,
        Err(e) => {
            return reply_error(Value::Null, -32700, format!("parse error: {e}"));
        }
    };
    let method = parsed.get("method").and_then(Value::as_str).unwrap_or("");
    if method == "shutdown" {
        return None;
    }
    // JSON-RPC 2.0: a request without an id member is a notification and MUST NOT be
    // answered. An explicit `"id": null` is the discouraged spelling of the same thing.
    let id = parsed.get("id").cloned().unwrap_or(Value::Null);
    let is_notification = parsed.get("id").is_none() || parsed["id"].is_null();
    if is_notification {
        return Some(String::new());
    }
    let params = parsed.get("params").cloned().unwrap_or_else(|| json!({}));
    match method {
        "initialize" => reply_ok(
            id,
            json!({
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": { "tools": {} },
                "serverInfo": server_info(),
            }),
        ),
        "tools/list" => reply_ok(id, json!({ "tools": tool_list() })),
        "tools/call" => match call_tool(engine, &params) {
            Ok(result) => reply_ok(id, result),
            // MCP semantics: a failing tool EXECUTION is an isError tool result; an unknown
            // tool name is still a transport-level protocol error (handled inside call_tool).
            Err(failure) if failure.code == -32601 => {
                reply_error(id, failure.code, failure.message)
            }
            Err(failure) => reply_ok(
                id,
                json!({
                    "content": [ { "type": "text", "text": failure.message } ],
                    "isError": true
                }),
            ),
        },
        "" => reply_error(id, -32601, "missing method"),
        other => reply_error(id, -32601, format!("unknown method {other}")),
    }
}

/// The line loop over explicit streams (the test seam for `run_stdio`).
pub fn run_lines(
    reader: &mut dyn BufRead,
    out: &mut dyn Write,
    engine: &Arc<Mutex<DownloadEngine>>,
) -> i32 {
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => return 0, // EOF — clean shutdown
            Ok(_) => {}
            Err(e) => {
                eprintln!("afraim72 mcp: stdin read failed: {e}");
                return 1;
            }
        }
        match handle_request(engine, &line) {
            None => return 0, // shutdown request
            Some(response) => {
                if response.is_empty() {
                    continue;
                }
                if writeln!(out, "{response}").is_err() {
                    // stdout closed — the client is gone; leave without noise
                    return 0;
                }
                let _ = out.flush();
            }
        }
    }
}

/// The stdio entry point: MCP-style JSON-RPC over stdin/stdout against the engine.
/// Returns the process exit code — 0 on shutdown or EOF, 1 when stdin breaks.
pub fn run_stdio(engine: Arc<Mutex<DownloadEngine>>) -> i32 {
    let mut reader = std::io::stdin().lock();
    let mut out = std::io::stdout().lock();
    run_lines(&mut reader, &mut out, &engine)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use std::path::PathBuf;

    fn temp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("a72-mcp-{tag}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn engine(tag: &str) -> (Arc<Mutex<DownloadEngine>>, PathBuf) {
        let root = temp_dir(tag);
        let e = DownloadEngine::new(
            root.clone(),
            Arc::new(crate::app_events::AppEvents::default()),
        )
        .unwrap();
        (Arc::new(Mutex::new(e)), root)
    }

    fn one(engine: &Arc<Mutex<DownloadEngine>>, line: &str) -> Value {
        let response = handle_request(engine, line).expect("a reply line");
        serde_json::from_str(&response).expect("a JSON-RPC envelope")
    }

    #[test]
    fn initialize_answers_the_protocol_version_and_server_info() {
        let (e, root) = engine("init");
        let envelope = one(
            &e,
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
        );
        assert_eq!(envelope["result"]["protocolVersion"], PROTOCOL_VERSION);
        assert_eq!(envelope["result"]["capabilities"]["tools"], json!({}));
        assert_eq!(envelope["result"]["serverInfo"]["name"], "afraim72");
        assert_eq!(
            envelope["result"]["serverInfo"]["version"],
            env!("CARGO_PKG_VERSION")
        );
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn tools_list_advertises_the_six_tools() {
        let (e, root) = engine("tools");
        let envelope = one(&e, r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#);
        let names: Vec<&str> = envelope["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "add_download",
                "list_downloads",
                "pause",
                "resume",
                "remove",
                "probe"
            ]
        );
        for tool in envelope["result"]["tools"].as_array().unwrap() {
            assert_eq!(
                tool["inputSchema"]["type"], "object",
                "every tool has a schema"
            );
        }
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn tools_call_adds_and_lists_one_real_item() {
        let (e, root) = engine("life");
        let folder = root.join("downloads").to_string_lossy().into_owned();
        let folder_json = serde_json::to_string(&folder).unwrap();
        let message = format!(
            r#"{{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{{"name":"add_download","arguments":{{"url":"https://example.com/payload.bin","folder":{folder_json},"start":false}}}}}}"#
        );
        let added = one(&e, &message);
        assert_eq!(added["result"]["isError"], false);
        let text = added["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .to_string();
        let payload: Value = serde_json::from_str(&text).unwrap();
        let id = payload["id"].as_str().unwrap().to_string();
        assert_eq!(payload["state"], "queued");

        let listed = one(
            &e,
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"list_downloads","arguments":{}}}"#,
        );
        let text = listed["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .to_string();
        let payload: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(payload["count"], 1);
        assert_eq!(payload["items"][0]["id"].as_str().unwrap(), id);
        assert_eq!(payload["items"][0]["name"], "payload.bin");

        let removed = one(
            &e,
            &format!(
                r#"{{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{{"name":"remove","arguments":{{"id":"{id}"}}}}}}"#
            ),
        );
        let text = removed["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .to_string();
        let payload: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(payload["ok"], true);
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn a_bad_link_is_a_tool_error_not_a_transport_error() {
        let (e, root) = engine("badtool");
        let envelope = one(
            &e,
            r#"{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"add_download","arguments":{"url":"gopher://not-a-web-link/x"}}}"#,
        );
        assert_eq!(envelope["result"]["isError"], true);
        assert!(
            envelope["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("unsupported scheme"),
            "the engine's own words come back: {}",
            envelope["result"]["content"][0]["text"]
        );
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn unknown_method_answers_minus_32601() {
        let (e, root) = engine("unknown");
        let envelope = one(&e, r#"{"jsonrpc":"2.0","id":7,"method":"no/such/method"}"#);
        assert_eq!(envelope["error"]["code"], -32601);
        assert_eq!(
            envelope["error"]["message"],
            "unknown method no/such/method"
        );
        let envelope = one(
            &e,
            r#"{"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"teleport","arguments":{}}}"#,
        );
        assert_eq!(envelope["error"]["code"], -32601);
        assert_eq!(envelope["error"]["message"], "unknown tool teleport");
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn a_notification_gets_no_reply() {
        let (e, root) = engine("notify");
        assert_eq!(
            handle_request(
                &e,
                r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#
            ),
            Some(String::new()),
            "no id member: consumed without output"
        );
        assert_eq!(
            handle_request(&e, r#"{"jsonrpc":"2.0","id":null,"method":"ping"}"#),
            Some(String::new()),
            "explicit null id is treated as a notification too"
        );
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn a_broken_line_answers_the_parse_error_code() {
        let (e, root) = engine("parse");
        let envelope = one(&e, "{ not json");
        assert_eq!(envelope["error"]["code"], -32700);
        assert_eq!(
            envelope["id"],
            Value::Null,
            "the id is unknown so it stays null"
        );
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn shutdown_ends_the_session_with_exit_zero() {
        let (e, root) = engine("shutdown");
        assert_eq!(
            handle_request(&e, r#"{"jsonrpc":"2.0","id":9,"method":"shutdown"}"#),
            None
        );
        // shutdown works even as a bare notification
        assert_eq!(
            handle_request(&e, r#"{"jsonrpc":"2.0","method":"shutdown"}"#),
            None
        );
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn run_lines_answers_one_json_line_per_request_and_exits_zero() {
        let (e, root) = engine("runlines");
        let input = concat!(
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
            "\n",
            "\n", // blank line: consumed, no output
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            "\n",
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
            "\n",
            r#"{"jsonrpc":"2.0","id":3,"method":"shutdown"}"#,
            "\n",
            r#"{"jsonrpc":"2.0","id":4,"method":"never-reached"}"#,
            "\n",
        );
        let mut reader = Cursor::new(input.as_bytes().to_vec());
        let mut out = Vec::new();
        assert_eq!(run_lines(&mut reader, &mut out, &e), 0);
        let printed = String::from_utf8_lossy(&out).into_owned();
        let lines: Vec<&str> = printed.lines().filter(|l| !l.is_empty()).collect();
        assert_eq!(lines.len(), 2, "initialize + tools/list only: {printed}");
        let first: Value = serde_json::from_str(lines[0]).unwrap();
        assert_eq!(first["result"]["protocolVersion"], PROTOCOL_VERSION);
        let second: Value = serde_json::from_str(lines[1]).unwrap();
        assert_eq!(second["id"], 2);
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn run_lines_reports_a_broken_stdin_as_exit_one() {
        // A reader that always errors simulates a closed/broken stdin.
        struct Broken;
        impl std::io::Read for Broken {
            fn read(&mut self, _buf: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("broken pipe"))
            }
        }
        impl BufRead for Broken {
            fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
                Err(std::io::Error::other("broken pipe"))
            }
            fn consume(&mut self, _: usize) {}
        }
        let (e, root) = engine("broken");
        let mut reader = Broken;
        let mut out = Vec::new();
        assert_eq!(run_lines(&mut reader, &mut out, &e), 1);
        std::fs::remove_dir_all(root).ok();
    }
}
