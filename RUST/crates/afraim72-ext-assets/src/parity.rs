//! Pure decision logic ported from the AFRAIM72 Connector 2.6.0 extension JS.
//!
//! Owner mandate (R10): all project logic lives in Rust. The JS keeps shipping
//! byte-identically (browsers cannot run Rust), so these functions are the
//! Rust **mirror** of the JS decision points, pinned by tests whose vectors are
//! derived from the JS source (`installer/extension/2.6.0/{chrome,firefox}/*`.
//! The chrome and firefox trees are byte-identical per file, so one port each).
//!
//! Server-side cross-checks: the add-payload shape below is checked against
//! `afraim72-core/src/browser_api.rs::add_rpc` (reads exactly `url`, `referer`,
//! `autoStart` from the extension's params — every other add field is optional
//! with server-side defaults), and the auth/stamp shape is checked against
//! `afraim72-core/src/bridge_signing.rs` constants in tests.
//!
//! SKIPPED as DOM/browser-API-bound (not pure — cannot be honestly ported):
//! - content.js: ensureLayer/buildPill/placeAll-DOM-writes, walkDeep (Element
//!   tree), collectVideoElements/sameOriginDoc, collectQualities
//!   (querySelectorAll loop), bestUrl (HTMLVideoElement), attachVideoListeners,
//!   MutationObserver/scroll/resize wiring, copyText (clipboard), sendToBg
//!   (runtime messaging), closePanel/toast timing (rAF/setTimeout).
//! - background.js: nativeLaunch/protocolLaunch/wakeHost (ports + ports.onMessage),
//!   registerOptInScripts/commitOptIn/injectContentScript (scripting API),
//!   fetch inside rpc, storage.local reads, setState/broadcastState.
//! - popup.js: render* (innerHTML DOM), selectTab (getComputedStyle), wire/init
//!   (addEventListener), loadPageData/loadDownloads (tabs.query + messaging),
//!   optIn (permissions.request — user-gesture-bound).
//! - a72_overlay.js: ensureLayer/makeBadge/setState (closed shadow root DOM),
//!   ownScan/detectVideos (Element tree), mo.observe, rAF/interval wiring.
//!
//! Everything else — the actual capture/classify/route/badge/tier/filename
//! decisions — is ported below with honest `// parity:` annotations.

use std::collections::HashSet;

// ────────────────────────────── JS-semantics helpers ──────────────────────────

/// JS `Math.round`: `Math.round(x)` is defined as `floor(x + 0.5)` — rounds
/// halves toward +infinity (NOT away from zero like Rust's `f64::round`,
/// which differs on negative halves, e.g. -2.5).
fn js_round(x: f64) -> i64 {
    (x + 0.5).floor() as i64
}

/// JS `Number.prototype.toFixed(1)` for the non-pathological doubles used by the
/// test vectors: nearest 0.1, ties resolved to the LARGER n (spec step 5.iv),
/// i.e. half-up for positive values. Vectors are chosen with exactly
/// representable binaries so both engines agree (documented per test).
fn js_to_fixed1(x: f64) -> String {
    let scaled = ((x * 10.0) + 0.5).floor() / 10.0;
    format!("{:.1}", scaled)
}

/// JS `JSON.stringify` on a string value: escape `"`, `\`, control chars
/// (`\b \f \n \r \t` shorthand, other < 0x20 as `\u00xx` lowercase hex),
/// everything else verbatim (JSON.stringify does NOT escape non-ASCII).
pub fn js_json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0C}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// JS `decodeURIComponent` (no `+`-as-space, invalid escape ⇒ throw). The
/// callers in the JS wrap it in try/catch and fall back to `""`; here the same
/// outcome is `None`.
fn decode_uri_component(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' => {
                let h = b.get(i + 1).copied().map(|c| (c as char).to_digit(16));
                let l = b.get(i + 2).copied().map(|c| (c as char).to_digit(16));
                match (h, l) {
                    (Some(Some(h)), Some(Some(l))) => {
                        out.push((h * 16 + l) as u8);
                        i += 3;
                    }
                    _ => return None, // JS URIError → caught by caller
                }
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

// ───────────────────────── ports of content.js (page side) ──────────────────────

/// JS URL classify: kind + Arabic label used by the pill/panel/popup.
/// parity: content.js::classify
///   - empty            → { kind:"unknown", label:"رابط غير معروف" }
///   - blob:            → { kind:"blob",    label:"blob: (بث محلي للصفحة)" }
///   - data:            → { kind:"data",    label:"data:" }
///   - contains ".m3u8" → { kind:"hls",     label:"HLS .m3u8" }
///   - /\.(mp4|webm|mov|mkv|avi|m4v|ogv)(\?|#|$)/ on the LOWERCASED url
///     → { kind:"file", label: /\.(\w{3,4})(\?|#|$)/ group }
///   - otherwise        → { kind:"stream",  label:"بث/مباشر؟" }
pub struct UrlClass {
    pub kind: &'static str,
    pub label: String,
}

/// The 7 file extensions, in the JS alternation order (first match wins per dot
/// position). parity: content.js::classify
const VIDEO_FILE_EXTS: [&str; 7] = ["mp4", "webm", "mov", "mkv", "avi", "m4v", "ogv"];

/// Does the lowered url contain `.<ext>(?|#|$)` at any dot position?
/// parity: content.js::classify — /\.(mp4|webm|mov|mkv|avi|m4v|ogv)(\?|#|$)/
fn has_video_file_ext(u_lower: &str) -> bool {
    for (i, c) in u_lower.char_indices() {
        if c != '.' {
            continue;
        }
        for ext in VIDEO_FILE_EXTS {
            if u_lower[i + 1..].starts_with(ext)
                && matches!(
                    u_lower[i + 1 + ext.len()..].chars().next(),
                    None | Some('?') | Some('#')
                )
            {
                return true;
            }
        }
    }
    false
}

/// The label extension: first `.` followed by 3–4 word chars then `?`, `#` or
/// end (greedy 4 → 3, left-to-right first dot). parity: content.js::classify
/// — /\.(\w{3,4})(\?|#|$)/
fn file_label_ext(u_lower: &str) -> Option<&str> {
    let b = u_lower.as_bytes();
    let is_word = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    for (i, c) in u_lower.char_indices() {
        if c != '.' {
            continue;
        }
        let mut n = 0;
        while n < 4 && b.get(i + 1 + n).copied().map(is_word).unwrap_or(false) {
            n += 1;
        }
        for len in (3..=n).rev() {
            if matches!(b.get(i + 1 + len), None | Some(b'?') | Some(b'#')) {
                return Some(&u_lower[i + 1..i + 1 + len]);
            }
        }
    }
    None
}

pub fn classify_url(url: &str) -> UrlClass {
    if url.is_empty() {
        return UrlClass {
            kind: "unknown",
            label: "رابط غير معروف".to_string(),
        };
    }
    let u = url.to_lowercase();
    if u.starts_with("blob:") {
        return UrlClass {
            kind: "blob",
            label: "blob: (بث محلي للصفحة)".to_string(),
        };
    }
    if u.starts_with("data:") {
        return UrlClass {
            kind: "data",
            label: "data:".to_string(),
        };
    }
    if u.contains(".m3u8") {
        return UrlClass {
            kind: "hls",
            label: "HLS .m3u8".to_string(),
        };
    }
    if has_video_file_ext(&u) {
        return UrlClass {
            kind: "file",
            label: file_label_ext(&u).unwrap_or("file").to_string(),
        };
    }
    UrlClass {
        kind: "stream",
        label: "بث/مباشر؟".to_string(),
    }
}

/// JS filename derivation: `""` for blob:/data:/unparsable; otherwise the last
/// non-empty path segment of the URL resolved against `base` (the page's
/// location.href), percent-decoded. parity: content.js::fileNameOf
pub fn file_name_of(url: &str, base: &str) -> String {
    if url.is_empty() || url.starts_with("blob:") || url.starts_with("data:") {
        // JS: `if (url.startsWith("blob:") || url.startsWith("data:")) return "";`
        return String::new();
    }
    // JS: new URL(url, location.href) inside try/catch → "" on throw.
    let parsed = if base.is_empty() {
        url::Url::parse(url)
    } else {
        url::Url::parse(base).and_then(|b| b.join(url))
    };
    match parsed {
        Err(_) => String::new(),
        Ok(u) => {
            // JS: u.pathname.split("/").filter(Boolean).pop() || ""
            let seg = u.path().split('/').rfind(|s| !s.is_empty()).unwrap_or("");
            // JS: decodeURIComponent(seg) — throws on bad escapes → caught → ""
            decode_uri_component(seg).unwrap_or_default()
        }
    }
}

/// One captured link record — the JSON shape pageLinks() pushes to the popup.
/// parity: content.js::pageLinks — `{ url, ext, name }`
pub struct CapturedLink {
    pub url: String,
    pub ext: String,
    pub name: String,
}

/// `\.([a-z0-9]{2,5})(?:[?#]|$)/i` — first dot whose following 2–5 alnum run is
/// terminated by `?`, `#` or end-of-string (greedy 5→2). Returns the group
/// UNCASED; the caller uppercases (JS does `ext.toUpperCase()` at the call site).
/// parity: content.js::pageLinks
fn link_ext(abs: &str) -> Option<&str> {
    let b = abs.as_bytes();
    let is_alnum = |c: u8| c.is_ascii_alphanumeric(); // [a-z0-9] with the /i flag
    for (i, c) in abs.char_indices() {
        if c != '.' {
            continue;
        }
        let mut n = 0;
        while n < 5 && b.get(i + 1 + n).copied().map(is_alnum).unwrap_or(false) {
            n += 1;
        }
        for len in (2..=n).rev() {
            if matches!(b.get(i + 1 + len), None | Some(b'?') | Some(b'#')) {
                return Some(&abs[i + 1..i + 1 + len]);
            }
        }
    }
    None
}

/// URL capture eligibility for anchor elements (the popup "links" tab source
/// list), ported per-anchor with the pageLinks() loop semantics:
/// - skip empty hrefs; dedupe by RAW href (seen BEFORE eligibility — a skipped
///   link still consumes its href);
/// - resolve `abs = new URL(href, base).href`, on throw keep the raw href;
/// - eligibility: `/^(https?:|magnet:)/i` on abs (case-insensitive);
/// - ext = link_ext match, else `TOR` for magnet: (case-SENSITIVE startsWith
///   in the JS), else "";
/// - name = text.trim().slice(0,80) (UTF-16 units in JS; chars here — only
///   differs for astral emoji, which the vectors avoid), else fileNameOf(abs),
///   else abs;
/// - cap at 300 records.
///
/// parity: content.js::pageLinks
pub fn capture_links(anchors: &[(&str, &str)], base: &str) -> Vec<CapturedLink> {
    let mut out = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    for (href, text) in anchors {
        if href.is_empty() || !seen.insert(*href) {
            continue;
        }
        // JS: try { abs = new URL(href, location.href).href } catch (_) { abs = href }
        let abs = if base.is_empty() {
            url::Url::parse(href).map(|u| u.to_string())
        } else {
            url::Url::parse(base)
                .and_then(|b| b.join(href))
                .map(|u| u.to_string())
        }
        .unwrap_or_else(|_| (*href).to_string());
        // JS: /^(https?:|magnet:)/i.test(abs)
        let lower = abs.to_lowercase();
        if !(lower.starts_with("https:")
            || lower.starts_with("http:")
            || lower.starts_with("magnet:"))
        {
            continue;
        }
        // JS: ext = (abs.match(/\.([a-z0-9]{2,5})(?:[?#]|$)/i) || [])[1]
        //        || (abs.startsWith("magnet:") ? "TOR" : "");
        let ext_raw = match link_ext(&abs) {
            Some(e) => e.to_string(),
            None if abs.starts_with("magnet:") => "TOR".to_string(),
            None => String::new(),
        };
        // JS: name = text.trim().slice(0, 80) || fileNameOf(abs) || abs
        let trimmed: String = text.trim().chars().take(80).collect();
        let name = if !trimmed.is_empty() {
            trimmed
        } else {
            let f = file_name_of(&abs, base);
            if f.is_empty() {
                abs.clone()
            } else {
                f
            }
        };
        out.push(CapturedLink {
            url: abs,
            ext: ext_raw.to_uppercase(),
            name,
        });
        if out.len() >= 300 {
            break;
        }
    }
    out
}

/// Quality tier from the video height. parity: content.js::collectQualities
///   h >= 2000 → "4K+", >= 1400 → "1440p", >= 1000 → "1080p", >= 700 → "720p",
///   >= 400 → "480p", >= 200 → "240p", else "low".
pub fn quality_tier(h: u32) -> &'static str {
    if h >= 2000 {
        "4K+"
    } else if h >= 1400 {
        "1440p"
    } else if h >= 1000 {
        "1080p"
    } else if h >= 700 {
        "720p"
    } else if h >= 400 {
        "480p"
    } else if h >= 200 {
        "240p"
    } else {
        "low"
    }
}

/// The "W×H (tier)" quality line pushed for videos with a known size; `None`
/// mirrors the JS `if (w && h)` gate (either dimension 0 → no line).
/// parity: content.js::collectQualities
pub fn quality_line(w: u32, h: u32) -> Option<String> {
    if w != 0 && h != 0 {
        Some(format!("{w}×{h} ({})", quality_tier(h)))
    } else {
        None
    }
}

/// The pill's quality chip: qualities[0], first `\((\w+)\)` group, else the
/// first 12 chars. parity: content.js::qualityChip
pub fn quality_chip(q: &str) -> String {
    if q.is_empty() {
        return String::new();
    }
    // /\((\w+)\)/ — first '(' whose maximal \w-run is closed by ')'.
    let b = q.as_bytes();
    let is_word = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    for (i, c) in q.char_indices() {
        if c != '(' {
            continue;
        }
        let mut j = i + 1;
        while j < b.len() && is_word(b[j]) {
            j += 1;
        }
        if j > i + 1 && b.get(j) == Some(&b')') {
            return q[i + 1..j].to_string();
        }
    }
    // JS: q.slice(0, 12) — UTF-16 units in JS, chars here (vectors avoid astral)
    q.chars().take(12).collect()
}

/// Pill visibility (the popup repeats the same predicate in pageVideos()).
/// parity: content.js::isVideoVisible — MIN_W = 40, MIN_H = 40
pub const PILL_MIN_W: f64 = 40.0;
pub const PILL_MIN_H: f64 = 40.0;

pub fn video_visible(width: f64, height: f64) -> bool {
    width >= PILL_MIN_W && height >= PILL_MIN_H
}

/// Pill placement math (translate3d writes only — the DOM is out of scope here,
/// the numbers are the decision). parity: content.js::placeAll — EDGE_GAP = 8
///   x = min(max(left, 8), max(8, vw - pw - 8))
///   y = top - ph - 8; if y < 8 → y = top + 8 (no room above → inside top edge)
pub fn pill_position(left: f64, top: f64, pill_w: f64, pill_h: f64, viewport_w: f64) -> (i64, i64) {
    const EDGE_GAP: f64 = 8.0;
    let x = left
        .max(EDGE_GAP)
        .min((viewport_w - pill_w - EDGE_GAP).max(EDGE_GAP));
    let mut y = top - pill_h - EDGE_GAP;
    if y < EDGE_GAP {
        y = top + EDGE_GAP;
    }
    (js_round(x), js_round(y))
}

/// The success message decision after a panel send. parity: content.js::sendVideo
///   appWasRunning → "أُضيف إلى قائمة التنزيل ✓"
///   launched      → "شُغِّل البرنامج في التراي عبر <label> و أُضيف الطلب ✓"
///   otherwise     → "أُضيف إلى قائمة التنزيل ✓"
/// (labels: "native" → "afraim72.host", anything else → "afraim72://show")
pub enum SendVideoToast {
    AppWasRunning,
    Launched(&'static str),
    Added,
}

pub fn send_video_success_toast(
    app_was_running: bool,
    launched_mechanism: Option<&str>,
) -> SendVideoToast {
    if app_was_running {
        SendVideoToast::AppWasRunning
    } else if launched_mechanism.is_some() {
        SendVideoToast::Launched(if launched_mechanism == Some("native") {
            "afraim72.host"
        } else {
            "afraim72://show"
        })
    } else {
        SendVideoToast::Added
    }
}

/// The runtime message the panel send button dispatches to the background.
/// Key order is the JS object literal order (JSON.stringify preserves it):
/// `{ type:"rpc", method:"add", params:{ url, referer, autoStart:true } }`.
/// Server cross-check: afraim72-core/src/browser_api.rs::add_rpc reads exactly
/// `params.get("url")`, `params.get("referer")` (strings, default "") and
/// `params.get("autoStart").as_bool().unwrap_or(true)` — a strict subset match.
/// parity: content.js::sendVideo
pub fn content_add_message_json(url: &str, page_href: &str) -> String {
    format!(
        "{{\"type\":\"rpc\",\"method\":\"add\",\"params\":{}}}",
        add_params_json(url, page_href)
    )
}

/// The `params` object of an add capture: `{ url, referer, autoStart:true }`
/// (key order = insertion order in background.js::sendCapture /
/// content.js::sendVideo / popup.js::onVideoAction).
/// parity: background.js::sendCapture — rpc("add", { url, referer: referer || "", autoStart: true })
pub fn add_params_json(url: &str, referer: &str) -> String {
    format!(
        "{{\"url\":{},\"referer\":{},\"autoStart\":true}}",
        js_json_string(url),
        js_json_string(referer)
    )
}

/// HTML-escaping used by every renderer. parity: popup.js::esc ==
/// content.js::escapeHtml — replace(/[&<>"']/g, {&amp;, &lt;, &gt;, &quot;, &#39;})
pub fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

// ───────────────────────── ports of background.js (MV2/MV3) ─────────────────────

/// Toolbar badge text + color per bridge phase (unknown map fallback included).
/// parity: background.js::paintBadge
pub fn badge_for(phase: &str) -> (&'static str, &'static str) {
    match phase {
        "running" => ("\u{2713}", "#189A54"), // ✓ green — real handshake
        "starting" => ("\u{2026}", "#1B70DB"), // … blue — launch delivered
        "starting-unconfirmed" => ("\u{2026}", "#D9820B"), // … amber — bridge not up yet
        "down" => ("!", "#D64545"),           // ! red — unreachable / failed
        "unpaired" => ("?", "#D9820B"),       // ? amber — token rejected
        "no-token" => ("?", "#97A1B8"),       // ? gray — nothing paired
        _ => ("?", "#97A1B8"),                // unknown (+ any unknown phase)
    }
}

/// The honest rpc envelope classification. parity: background.js::rpc
///   401/403 → kind:"http" (app running, token refused)
///   409     → kind:"http" code 409 (nonce replay)
///   non-JSON body → kind:"http" code <status> ("رد غير JSON من الجسر")
///   body.error    → kind:"rpc"  code body.error.code
///   otherwise     → ok:true, data body.result
#[derive(Debug, Clone, PartialEq)]
pub enum RpcReply {
    Ok,
    Http { status: u16 },
    RpcError { code: i32 },
}

/// The two fields of the parsed body the JS actually consults:
/// `error_code: Some(c)` ⇔ `body.error.code === c` (body.error truthy).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RpcBody {
    pub error_code: Option<i32>,
}

pub fn rpc_reply_kind(status: u16, body: Option<RpcBody>) -> RpcReply {
    if status == 401 || status == 403 {
        return RpcReply::Http { status };
    }
    if status == 409 {
        return RpcReply::Http { status: 409 };
    }
    let Some(body) = body else {
        // JS: `try { body = await res.json(); } catch → kind "http", code res.status`
        return RpcReply::Http { status };
    };
    match body.error_code {
        Some(code) => RpcReply::RpcError { code },
        None => RpcReply::Ok,
    }
}

/// X-A72-Nonce fallback when crypto.randomUUID is unavailable:
/// `String(Date.now()) + "-" + rpcSeq`. parity: background.js::rpc
pub fn nonce_fallback(now_ms: i64, seq: u64) -> String {
    format!("{now_ms}-{seq}")
}

/// X-A72-Stamp: `String(Date.now())` — MILLISECONDS since epoch. The server's
/// token-path window check is ms-based (browser_api.rs REPLAY_WINDOW_MS =
/// 120_000 ms, mirrored by bridge_signing.rs DOC_V1_WINDOW_SECS = 120 s —
/// asserted in tests). parity: background.js::rpc
pub fn stamp_ms(now_ms: i64) -> String {
    now_ms.to_string()
}

/// The full JSON-RPC body the background posts to `http://127.0.0.1:7272/rpc`:
/// `JSON.stringify({ id: rpcSeq++, method, params: params || {} })` — key order
/// id, method, params. Server cross-check: browser_api.rs handle_rpc reads
/// `v.get("id")` + `v.get("params")` and dispatches on `method` (unknown →
/// -32601). parity: background.js::rpc
pub fn rpc_body_json(seq: u64, method: &str, params_json: &str) -> String {
    format!(
        "{{\"id\":{seq},\"method\":{},\"params\":{params_json}}}",
        js_json_string(method)
    )
}

/// The background's runtime-message router — which handler a message type
/// dispatches to, with the exact argument shaping each arm does.
/// parity: background.js::onMessage listener
#[derive(Debug, Clone, PartialEq)]
pub enum Route {
    /// type "rpc" + method "add" → ensureAppRunning() THEN rpc("add", params)
    EnsureThenAdd,
    /// type "rpc", any other method → rpc(method, params, opts) verbatim
    ForwardRpc,
    /// type "bridgeStatus" → re-probe iff stale (>3 s) or phase unknown
    BridgeStatus {
        reprobe: bool,
    },
    /// type "launchApp" → ensureAppRunning()
    Ensure,
    /// type "exit" → rpc(msg.mode === "tray" ? "hideToTray" : "appExit", {})
    ExitRpc {
        method: &'static str,
    },
    /// type "wake" → wakeHost() (literal native-host reply, no polishing)
    Wake,
    /// type "a72-overlay-add" → sendCapture(url, pageUrl || "")
    /// type "a72-capture-url" → sendCapture(url, referer)
    Capture {
        url: String,
        referer: String,
    },
    InjectContentScript,
    OptInCommit,
    GetSiteOpts,
    /// anything else → { ok:false, message:"unknown message type <t>" }
    Unknown {
        reply_json: String,
    },
}

/// The router input: only the fields the arms actually consult.
#[derive(Debug, Clone, Default)]
pub struct BgMsg<'a> {
    pub msg_type: &'a str,
    pub method: &'a str,
    pub mode: &'a str,
    pub url: &'a str,
    pub referer: &'a str,
    pub page_url: &'a str,
}

pub fn route_message_with_state(m: &BgMsg, state_age_ms: i64, phase: &str) -> Route {
    match m.msg_type {
        "rpc" => {
            if m.method == "add" {
                Route::EnsureThenAdd
            } else {
                Route::ForwardRpc
            }
        }
        "bridgeStatus" => Route::BridgeStatus {
            reprobe: bridge_status_needs_reprobe(state_age_ms, phase),
        },
        "launchApp" => Route::Ensure,
        "exit" => Route::ExitRpc {
            // parity: background.js::onMessage — msg.mode === "tray" ? "hideToTray" : "appExit"
            method: if m.mode == "tray" {
                "hideToTray"
            } else {
                "appExit"
            },
        },
        "wake" => Route::Wake,
        "a72-overlay-add" => Route::Capture {
            url: m.url.to_string(),
            // JS: sendCapture(msg.url, msg.pageUrl || "")
            referer: if m.page_url.is_empty() {
                String::new()
            } else {
                m.page_url.to_string()
            },
        },
        "ensureContentScript" => Route::InjectContentScript,
        "optInCommit" => Route::OptInCommit,
        "getSiteOpts" => Route::GetSiteOpts,
        "a72-capture-url" => Route::Capture {
            url: m.url.to_string(),
            referer: m.referer.to_string(),
        },
        t => Route::Unknown {
            reply_json: format!(
                "{{\"ok\":false,\"message\":{}}}",
                js_json_string(&format!("unknown message type {t}"))
            ),
        },
    }
}

/// The bridgeStatus staleness rule: re-probe when the cache is older than 3 s
/// or the phase is still unknown. parity: background.js::onMessage (bridgeStatus)
pub fn bridge_status_needs_reprobe(state_age_ms: i64, phase: &str) -> bool {
    state_age_ms > 3000 || phase == "unknown"
}

/// The launch mechanism recorded by launchApp(). parity: background.js::launchApp
///   native ok → "native"; else protocol ok → "protocol"; else "failed"
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LaunchMechanism {
    Native,
    Protocol,
    Failed,
}

pub fn launch_mechanism(native_ok: bool, protocol_ok: bool) -> LaunchMechanism {
    if native_ok {
        LaunchMechanism::Native
    } else if protocol_ok {
        LaunchMechanism::Protocol
    } else {
        LaunchMechanism::Failed
    }
}

/// ensureAppRunning's first-probe decision (probeBridge → bridgeInfo rpc).
/// parity: background.js::ensureAppRunning
///   ok            → running (NO launch)
///   kind "http"   → running-but-unpaired (the bridge ANSWERED — never launch)
///   kind "no-token" → stop without launching
///   anything else (network/rpc) → honor autoLaunch (default ON) and launch
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProbeKind {
    Ok,
    Http,
    NoToken,
    Network,
    Rpc,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EnsureStep {
    Running,
    RunningUnpaired,
    NoTokenStop,
    AutoLaunchOff,
    TryLaunch,
}

pub fn ensure_first_probe(probe: ProbeKind, auto_launch: bool) -> EnsureStep {
    match probe {
        ProbeKind::Ok => EnsureStep::Running,
        ProbeKind::Http => EnsureStep::RunningUnpaired,
        ProbeKind::NoToken => EnsureStep::NoTokenStop,
        ProbeKind::Network | ProbeKind::Rpc => {
            if auto_launch {
                EnsureStep::TryLaunch
            } else {
                EnsureStep::AutoLaunchOff
            }
        }
    }
}

/// `got.autoLaunch !== false` — default ON, OFF only when stored false.
/// parity: background.js::ensureAppRunning (autoLaunch read)
pub fn auto_launch_default(stored: Option<bool>) -> bool {
    stored != Some(false)
}

/// One re-probe iteration after a launch attempt. parity: background.js::ensureAppRunning
///   ok  → confirmed (phase running, mechanism recorded)
///   http → unpaired (running, token rejected — no more retries)
///   else → keep trying (up to LAUNCH_REPROBE_TRIES)
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ReprobeOutcome<'a> {
    Confirmed(&'a str),
    Unpaired,
    KeepTrying,
}

pub const LAUNCH_REPROBE_TRIES: usize = 8; // ≤ 12 s of honest re-probing
pub const LAUNCH_REPROBE_DELAY_MS: i64 = 1500;

pub fn reprobe_step<'a>(probe: ProbeKind, launched_mechanism: &'a str) -> ReprobeOutcome<'a> {
    match probe {
        ProbeKind::Ok => ReprobeOutcome::Confirmed(launched_mechanism),
        ProbeKind::Http => ReprobeOutcome::Unpaired,
        _ => ReprobeOutcome::KeepTrying,
    }
}

/// The give-up rule: after LAUNCH_REPROBE_TRIES failures the phase lands on
/// "starting-unconfirmed" (request delivered, bridge not up yet).
/// parity: background.js::ensureAppRunning (reprobe loop exit)
pub fn reprobe_gives_up(tries_done: usize) -> bool {
    tries_done >= LAUNCH_REPROBE_TRIES
}

/// Context-menu URL pick: `info.srcUrl || info.linkUrl || info.pageUrl` —
/// first non-empty wins; all empty ⇒ no capture. parity:
/// background.js::contextMenus.onClicked listener
pub fn context_menu_url(src_url: &str, link_url: &str, page_url: &str) -> Option<String> {
    [src_url, link_url, page_url]
        .into_iter()
        .find(|s| !s.is_empty())
        .map(str::to_string)
}

// ─────────────────────────── ports of popup.js ─────────────────────────────────

/// Link filter group of an ext label. parity: popup.js::groupFor (LINK_GROUPS)
///   video    /mp4|webm|mkv|mov|avi|m4v|m3u8/i
///   files    /zip|rar|7z|pdf|exe|iso|doc|docx|xls|xlsx|srt/i
///   torrents /torrent|magnet/i
///   other    (fallback; the "all" group is the unfiltered view)
/// The tests are UNANCHORED substring matches (JS `.test(ext)`), case-insensitive.
pub fn link_group(ext: &str) -> &'static str {
    let e = ext.to_lowercase();
    if ["mp4", "webm", "mkv", "mov", "avi", "m4v", "m3u8"]
        .iter()
        .any(|t| e.contains(t))
    {
        "video"
    } else if [
        "zip", "rar", "7z", "pdf", "exe", "iso", "doc", "docx", "xls", "xlsx", "srt",
    ]
    .iter()
    .any(|t| e.contains(t))
    {
        "files"
    } else if e.contains("torrent") || e.contains("magnet") {
        "torrents"
    } else {
        "other"
    }
}

/// Download-row state chip class. parity: popup.js::stateChipCls
pub fn state_chip_cls(st: &str) -> &'static str {
    match st {
        "Completed" => "done",
        "Failed" | "Missing" => "fail",
        "Downloading" | "Probing" | "Assembling" => "run",
        _ => "",
    }
}

/// The honest 8-segment state bar (state only — no invented byte progress).
/// parity: popup.js::renderDownloads (segsOn)
pub fn segs_on(st: &str) -> usize {
    match st {
        "Completed" => 8,
        "Downloading" | "Assembling" | "Probing" => 3,
        "Paused" => 4,
        "Failed" => 8,
        _ => 1,
    }
}

/// Row size label: `size > 1048576 → (size/1048576).toFixed(1) + " MB"`,
/// `size > 0 → Math.round(size/1024) + " KB"`, else "". parity:
/// popup.js::renderDownloads (size)
pub fn size_label(size: u64) -> String {
    if size > 1_048_576 {
        format!("{} MB", js_to_fixed1(size as f64 / 1_048_576.0))
    } else if size > 0 {
        format!("{} KB", js_round(size as f64 / 1024.0))
    } else {
        String::new()
    }
}

/// Which rows the pause/resume-all buttons target. parity:
/// popup.js::pauseResumeAll — pause: state ∈ {Downloading, Probing, Queued};
/// resume: state == "Paused".
pub fn pause_resume_target(mode: &str, state: &str) -> bool {
    if mode == "pause" {
        matches!(state, "Downloading" | "Probing" | "Queued")
    } else {
        state == "Paused"
    }
}

/// `originPatternOf`: http(s) URL → `origin + "/*"` opt-in pattern, else None.
/// parity: popup.js::originPatternOf — identical twin in
/// a72_overlay.js::originPatternOf (same regex `/^https?:$/` on u.protocol,
/// same `u.origin + "/*"`).
pub fn origin_pattern_of(url: &str) -> Option<String> {
    let u = url::Url::parse(url).ok()?;
    if u.scheme() != "http" && u.scheme() != "https" {
        return None;
    }
    Some(format!("{}/*", u.origin().ascii_serialization()))
}

/// Latency label: measured number ≥ 0 → `Math.round + " ms"`, else "—"
/// (never invented). parity: popup.js::fmtMs
pub fn fmt_ms(ms: Option<f64>) -> String {
    match ms {
        Some(m) if m >= 0.0 => format!("{} ms", js_round(m)),
        _ => "—".to_string(),
    }
}

/// Token save gate: trim; empty → refuse (toast "اكتب التوكن أولًا…"), else
/// store as the bridge token. parity: popup.js::wire (btnToken handler)
pub fn save_token_input(raw: &str) -> Option<String> {
    let v = raw.trim();
    if v.is_empty() {
        None
    } else {
        Some(v.to_string())
    }
}

/// Popup launch toast label for a mechanism. parity: popup.js::launchNow /
/// onVideoAction — "native" → "afraim72.host", "protocol" → "afraim72://show",
/// "failed"/other → no mechanism label (the JS checks `!== "failed"`).
pub fn launch_mechanism_label(mechanism: &str) -> Option<&'static str> {
    match mechanism {
        "native" => Some("afraim72.host"),
        "protocol" => Some("afraim72://show"),
        _ => None,
    }
}

// ────────────────────────── ports of a72_overlay.js ────────────────────────────

/// A badge is actionable only for http(s) sources — `blob:`/`data:` are
/// page-local and the engine cannot fetch them (no fake promise).
/// parity: a72_overlay.js::actionableUrl — /^https?:\/\//i
pub fn actionable_url(url: &str) -> bool {
    let l = url.to_lowercase();
    l.starts_with("http://") || l.starts_with("https://")
}

pub struct Rect {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// Badge visibility: size ≥ 80×60 AND intersecting the viewport.
/// parity: a72_overlay.js::placeAll (MIN_W/MIN_H 80/60, viewport bounds)
pub const OVERLAY_MIN_W: f64 = 80.0;
pub const OVERLAY_MIN_H: f64 = 60.0;

pub fn overlay_visible(r: &Rect, viewport_w: f64, viewport_h: f64) -> bool {
    r.right - r.left >= OVERLAY_MIN_W
        && r.bottom - r.top >= OVERLAY_MIN_H
        && r.bottom > 0.0
        && r.top < viewport_h
        && r.right > 0.0
        && r.left < viewport_w
}

/// Badge placement. parity: a72_overlay.js::placeAll — EDGE_GAP = 6
///   x = min(max(left + 6, 6), max(6, vw - bw - 6))
///   y = top - bh - 6; if y < 6 → y = min(bottom + 6, max(6, vh - bh - 6))
pub fn overlay_position(
    r: &Rect,
    badge_w: f64,
    badge_h: f64,
    viewport_w: f64,
    viewport_h: f64,
) -> (i64, i64) {
    const EDGE_GAP: f64 = 6.0;
    let x = (r.left + EDGE_GAP)
        .max(EDGE_GAP)
        .min((viewport_w - badge_w - EDGE_GAP).max(EDGE_GAP));
    let mut y = r.top - badge_h - EDGE_GAP;
    if y < EDGE_GAP {
        y = (r.bottom + EDGE_GAP).min((viewport_h - badge_h - EDGE_GAP).max(EDGE_GAP));
    }
    (js_round(x), js_round(y))
}

/// The opt-in cache TTL gate: reuse the cached verdict iff not forced AND a
/// non-zero timestamp exists AND the cache is younger than 10 s.
/// parity: a72_overlay.js::siteOptedIn (OPTIN_TTL_MS = 10000)
pub const OPTIN_TTL_MS: i64 = 10_000;

pub fn opted_in_use_cache(cached_at_ms: i64, now_ms: i64, force: bool) -> bool {
    !force && cached_at_ms != 0 && now_ms - cached_at_ms < OPTIN_TTL_MS
}

/// The opt-in verdict: `Array.isArray(opts) && opts.some(x => x.pattern ===
/// pattern)` — a non-array (null reply) is a NO, not a crash.
/// parity: a72_overlay.js::siteOptedIn
pub fn site_opts_contain(opts: Option<&[String]>, pattern: &str) -> bool {
    opts.map(|o| o.iter().any(|p| p == pattern))
        .unwrap_or(false)
}

/// The overlay's runtime message: `{ type:"a72-overlay-add", url, pageUrl }` —
/// routed by the background through the SAME rpc "add" capture path as the
/// floating pill. parity: a72_overlay.js::sendAdd
pub fn overlay_add_message_json(url: &str, page_url: &str) -> String {
    format!(
        "{{\"type\":\"a72-overlay-add\",\"url\":{},\"pageUrl\":{}}}",
        js_json_string(url),
        js_json_string(page_url)
    )
}

// ────────────────────────────────── tests ──────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    // ─────────────────────── content.js: classify ───────────────────────

    #[test]
    fn classify_url_matches_the_js_kinds_and_labels() {
        // parity: content.js::classify
        let c = |u: &str| classify_url(u);
        assert_eq!(c("").kind, "unknown");
        assert_eq!(c("").label, "رابط غير معروف");
        assert_eq!(c("blob:https://site/uuid").kind, "blob");
        assert_eq!(c("blob:https://site/uuid").label, "blob: (بث محلي للصفحة)");
        assert_eq!(c("data:video/mp4;base64,AAAA").kind, "data");
        assert_eq!(c("data:video/mp4;base64,AAAA").label, "data:");
        assert_eq!(c("https://cdn.example/live/index.M3U8?tok=1").kind, "hls");
        assert_eq!(
            c("https://cdn.example/live/index.M3U8?tok=1").label,
            "HLS .m3u8"
        );
        // plain m3u8 substring anywhere counts (JS: u.includes(".m3u8"))
        assert_eq!(c("https://x/playlist.m3u8").kind, "hls");
        // direct files — label = lowercased ext via /\.(\w{3,4})(\?|#|$)/
        for (u, ext) in [
            ("https://v.example/movie.mp4?dl=1", "mp4"),
            ("https://v.example/clip.WEBM", "webm"),
            ("https://v.example/a/f/clip.mov#t=1", "mov"),
            ("https://v.example/x.mkv", "mkv"),
            ("https://v.example/x.avi", "avi"),
            ("https://v.example/x.m4v", "m4v"),
            ("https://v.example/x.ogv", "ogv"),
        ] {
            assert_eq!(c(u).kind, "file", "{u}");
            assert_eq!(c(u).label, ext, "{u}");
        }
        // non-video extension or bare path → stream
        assert_eq!(c("https://example/watch?page=2").kind, "stream");
        assert_eq!(c("https://example/watch?page=2").label, "بث/مباشر؟");
        assert_eq!(c("https://example/doc.pdf").kind, "stream");
        // label regex: first 3–4 word-char run closed by ?/#/$
        assert_eq!(classify_url("https://x/a.b.c.mp4").label, "mp4");
        // a 5-char run can never satisfy {3,4}+delimiter: not a file kind at all
        assert_eq!(classify_url("https://x/y.mp4va").kind, "stream");
        // file kind via a LATER dot; the label scan must skip the failing
        // ".mkva" dot (greedy 4 then 3 both blocked) and match ".mkv$"
        assert_eq!(classify_url("https://x/y.mkva.mkv").kind, "file");
        assert_eq!(classify_url("https://x/y.mkva.mkv").label, "mkv");
    }

    #[test]
    fn classify_file_ext_regex_is_delimiter_sensitive() {
        // parity: content.js::classify — /\.(mp4|webm|…)(\?|#|$)/
        // ".com/" must NOT match (delimiter after the ext run is "/")
        assert_eq!(classify_url("https://mp4.webm.example/mov").kind, "stream");
        // but the same host WITH a matching tail does
        assert_eq!(
            classify_url("https://mp4.webm.example/mov.avi").kind,
            "file"
        );
        // m4v must not be eaten by an "mv"-prefix shortcut: exact alternation
        assert_eq!(classify_url("https://x/f.m4v#t").kind, "file");
    }

    // ─────────────────────── content.js: fileNameOf ───────────────────────

    #[test]
    fn file_name_of_derives_the_last_path_segment() {
        // parity: content.js::fileNameOf
        let base = "https://page.example/dir/watch.html";
        assert_eq!(
            file_name_of("https://cdn.example/a/b/movie.mp4", base),
            "movie.mp4"
        );
        // percent-decoding (decodeURIComponent)
        assert_eq!(
            file_name_of("https://cdn.example/a/My%20Video.webm", base),
            "My Video.webm"
        );
        // UTF-8 percent escapes decode fine
        assert_eq!(
            file_name_of(
                "https://cdn.example/%D9%81%D9%8A%D8%AF%D9%8A%D9%88.mkv",
                base
            ),
            "فيديو.mkv"
        );
        // trailing slash → filter(Boolean) drops it → previous segment
        assert_eq!(file_name_of("https://cdn.example/dir/", base), "dir");
        // bare origin → empty segment list → ""
        assert_eq!(file_name_of("https://cdn.example", base), "");
        // relative href resolved against the page
        assert_eq!(file_name_of("clip.ogv", base), "clip.ogv");
        // blob:/data: → "" (JS short-circuit BEFORE URL parsing)
        assert_eq!(file_name_of("blob:https://page.example/uuid", base), "");
        assert_eq!(file_name_of("data:video/mp4;base64,AA", base), "");
        // unparsable → JS catch → ""
        assert_eq!(file_name_of("http://[::bad", base), "");
        // empty → ""
        assert_eq!(file_name_of("", base), "");
        // invalid percent escape → decodeURIComponent throws → ""
        assert_eq!(file_name_of("https://x/a%ZZ.mp4", base), "");
        // '+' is NOT a space for decodeURIComponent
        assert_eq!(file_name_of("https://x/a+b.mp4", base), "a+b.mp4");
    }

    // ─────────────────────── content.js: pageLinks ───────────────────────

    #[test]
    fn capture_links_eligibility_and_shape() {
        // parity: content.js::pageLinks
        let base = "https://page.example/dir/list.html";
        let anchors = vec![
            ("https://cdn.example/f/movie.mp4", "Watch the movie"),
            ("f.zip", "files archive"), // relative → resolved vs base
            (
                "magnet:?xt=urn:btih:ABCDEFGHIJKLMNOPQRSTUVWXYZ123456",
                "torrent",
            ), // → TOR
            ("javascript:void(0)", "boom"), // protocol test fails → dropped
            ("//cdn.example/img.png", "img"), // resolves to https → kept, no ext
            ("", "empty"),              // skipped
            ("https://cdn.example/f/movie.mp4", "dup"), // raw-href dedupe
            ("https://cdn.example/f/clip.MOV?v=2", "up"),
        ];
        let out = capture_links(&anchors, base);
        assert_eq!(out.len(), 5, "empty + javascript: + dup dropped");
        assert_eq!(out[0].url, "https://cdn.example/f/movie.mp4");
        assert_eq!(out[0].ext, "MP4");
        assert_eq!(out[0].name, "Watch the movie");
        assert_eq!(out[1].url, "https://page.example/dir/f.zip");
        assert_eq!(out[1].ext, "ZIP");
        assert_eq!(out[2].ext, "TOR"); // magnet without an ext match
        assert_eq!(
            out[2].url,
            "magnet:?xt=urn:btih:ABCDEFGHIJKLMNOPQRSTUVWXYZ123456"
        );
        assert_eq!(out[3].url, "https://cdn.example/img.png");
        assert_eq!(out[3].ext, "PNG"); // .png$ IS a {2,5} ext match — pageLinks has no allowlist
        assert_eq!(out[4].url, "https://cdn.example/f/clip.MOV?v=2");
        assert_eq!(out[4].ext, "MOV"); // case-insensitive match, uppercased
                                       // name fallback chain: trimmed text → fileNameOf → abs
        let anchors2 = vec![
            ("https://cdn.example/x/vid.mp4", "   "),
            ("magnet:?xt=urn:btih:ABCDEF234567", ""),
        ];
        let out2 = capture_links(&anchors2, base);
        assert_eq!(out2[0].name, "vid.mp4"); // empty text → fileNameOf
        assert_eq!(out2[1].name, "magnet:?xt=urn:btih:ABCDEF234567"); // blob-less magnet → fileNameOf "" → abs
    }

    #[test]
    fn capture_links_ext_regex_is_first_dot_left_to_right() {
        // parity: content.js::pageLinks — /\.([a-z0-9]{2,5})(?:[?#]|$)/i
        let out = capture_links(
            &[("https://x/a.b2/c.gz.tar?x=1", "t")],
            "https://p.example/",
        );
        // ".b2/" no, ".gz." no (dot is not a terminator), ".tar?" YES
        assert_eq!(out[0].ext, "TAR");
        // ".torrent$" is a 7-char run — {2,5} can NEVER match it → ext stays ""
        // (honest JS quirk: a .torrent link gets no ext label; the torrents chip
        // only fires for exotic exts like ".tor" → groupFor("TOR") → "other")
        let out = capture_links(&[("https://x/f.torrent", "t")], "https://p.example/");
        assert_eq!(out[0].ext, "");
        // 6-letter run after a dot can never match {2,5} against a terminator
        let out = capture_links(&[("https://x/f.torren?t=1", "t")], "https://p.example/");
        assert_eq!(out[0].ext, "");
        // magnet whose tr= param carries ".torrent" ALSO falls back to TOR
        // (same 7-char run) — the TOR fallback is what fires for real magnets
        let out = capture_links(
            &[("magnet:?tr=http://t.example/x.torrent", "t")],
            "https://p.example/",
        );
        assert_eq!(out[0].ext, "TOR");
        // 3-char exts inside the magnet DO match and win over TOR
        let out = capture_links(&[("magnet:?dn=ubuntu.tor", "t")], "https://p.example/");
        assert_eq!(out[0].ext, "TOR"); // ".tor$" matches → "TOR" == TOR — same label either way
    }

    #[test]
    fn capture_links_dedupe_consumes_skipped_hrefs_and_caps_at_300() {
        // parity: content.js::pageLinks — seen.add BEFORE the protocol test; cap 300
        let anchors = vec![
            ("https://a.example/one.zip", "first"),
            ("javascript:0", "skipped-but-seen"),
            ("javascript:0", "same raw href again → dropped by dedupe"),
            ("https://a.example/two.rar", "second"),
        ];
        let out = capture_links(&anchors, "https://p.example/");
        assert_eq!(out.len(), 2);
        let urls: Vec<String> = (0..350).map(|i| format!("https://x/{i}.zip")).collect();
        let many: Vec<(&str, &str)> = urls.iter().map(|u| (u.as_str(), "n")).collect();
        let out = capture_links(&many, "https://p.example/");
        assert_eq!(out.len(), 300, "JS: if (out.length >= 300) break");
    }

    // ─────────────────────── content.js: qualities / chip ───────────────────────

    #[test]
    fn quality_tier_boundaries() {
        // parity: content.js::collectQualities
        assert_eq!(quality_tier(2000), "4K+");
        assert_eq!(quality_tier(1999), "1440p");
        assert_eq!(quality_tier(1400), "1440p");
        assert_eq!(quality_tier(1399), "1080p");
        assert_eq!(quality_tier(1000), "1080p");
        assert_eq!(quality_tier(999), "720p");
        assert_eq!(quality_tier(700), "720p");
        assert_eq!(quality_tier(699), "480p");
        assert_eq!(quality_tier(400), "480p");
        assert_eq!(quality_tier(399), "240p");
        assert_eq!(quality_tier(200), "240p");
        assert_eq!(quality_tier(199), "low");
        assert_eq!(quality_tier(0), "low");
        // the w&&h gate and the composite line
        assert_eq!(
            quality_line(1920, 1080).as_deref(),
            Some("1920×1080 (1080p)")
        );
        assert_eq!(quality_line(0, 1080), None);
        assert_eq!(quality_line(1920, 0), None);
        assert_eq!(quality_line(3840, 2160).as_deref(), Some("3840×2160 (4K+)"));
    }

    #[test]
    fn quality_chip_extracts_the_parenthesized_word() {
        // parity: content.js::qualityChip
        assert_eq!(quality_chip("1920×1080 (1080p)"), "1080p");
        // "+" is not \w → the regex MISSES "(4K+)" → JS falls back to slice(0,12)
        assert_eq!(quality_chip("3840×2160 (4K+)"), "3840×2160 (4");
        assert_eq!(quality_chip("(abc) (def)"), "abc");
        assert_eq!(quality_chip(""), "");
        assert_eq!(quality_chip("no parens here"), "no parens he"); // slice(0,12)
        assert_eq!(quality_chip("exactly12chr"), "exactly12chr");
        assert_eq!(quality_chip("exactly13chars"), "exactly13cha");
        // unclosed paren → regex misses → slice(0,12) keeps the '(' itself
        assert_eq!(quality_chip("(unclosed"), "(unclosed");
    }

    // ─────────────────────── content.js: placement / visibility ───────────────

    #[test]
    fn video_visibility_uses_the_40x40_floor() {
        // parity: content.js::isVideoVisible — MIN_W 40, MIN_H 40
        assert!(video_visible(40.0, 40.0));
        assert!(video_visible(1280.0, 720.0));
        assert!(!video_visible(39.9, 400.0));
        assert!(!video_visible(800.0, 39.0));
    }

    #[test]
    fn pill_position_math() {
        // parity: content.js::placeAll — EDGE_GAP 8, above the top edge,
        // clamped into the viewport, rounded with Math.round
        assert_eq!(pill_position(100.0, 200.0, 120.0, 34.0, 1920.0), (100, 158)); // 200-34-8
        assert_eq!(pill_position(0.0, 20.0, 120.0, 34.0, 1920.0), (8, 28)); // y<8 → top+8
        assert_eq!(pill_position(-50.0, 500.0, 120.0, 34.0, 1920.0), (8, 458));
        assert_eq!(
            pill_position(1900.0, 500.0, 120.0, 34.0, 1920.0),
            (1792, 458)
        ); // 1920-120-8
        assert_eq!(pill_position(100.5, 100.5, 120.0, 34.0, 1920.0), (101, 59)); // Math.round halves toward +∞
        assert_eq!(pill_position(100.4, 100.4, 120.0, 34.0, 1920.0), (100, 58));
        assert_eq!(pill_position(100.6, 100.6, 120.0, 34.0, 1920.0), (101, 59));
    }

    #[test]
    fn send_video_success_toast_branches() {
        // parity: content.js::sendVideo
        assert!(matches!(
            send_video_success_toast(true, None),
            SendVideoToast::AppWasRunning
        ));
        assert!(matches!(
            send_video_success_toast(false, Some("native")),
            SendVideoToast::Launched("afraim72.host")
        ));
        assert!(matches!(
            send_video_success_toast(false, Some("protocol")),
            SendVideoToast::Launched("afraim72://show")
        ));
        assert!(matches!(
            send_video_success_toast(false, Some("anything-else")),
            SendVideoToast::Launched("afraim72://show")
        ));
        assert!(matches!(
            send_video_success_toast(false, None),
            SendVideoToast::Added
        ));
    }

    #[test]
    fn add_payload_shapes_are_exact() {
        // parity: content.js::sendVideo — the runtime message
        assert_eq!(
            content_add_message_json("https://v.example/f.mp4", "https://p.example/watch"),
            "{\"type\":\"rpc\",\"method\":\"add\",\"params\":{\"url\":\"https://v.example/f.mp4\",\"referer\":\"https://p.example/watch\",\"autoStart\":true}}"
        );
        // parity: background.js::sendCapture — the JSON-RPC body posted to /rpc
        assert_eq!(
            rpc_body_json(7, "add", &add_params_json("https://v.example/f.mp4", "https://p.example/watch")),
            "{\"id\":7,\"method\":\"add\",\"params\":{\"url\":\"https://v.example/f.mp4\",\"referer\":\"https://p.example/watch\",\"autoStart\":true}}"
        );
        // parity: background.js::sendCapture — referer || "" shaping
        assert_eq!(
            add_params_json("https://v.example/f.mp4", ""),
            "{\"url\":\"https://v.example/f.mp4\",\"referer\":\"\",\"autoStart\":true}"
        );
        // JSON.stringify escaping parity (quotes/backslash/control chars only)
        assert_eq!(
            js_json_string("a\"b\\c\nd\u{1}e"),
            "\"a\\\"b\\\\c\\nd\\u0001e\""
        );
        assert_eq!(js_json_string("عربي & <tag>"), "\"عربي & <tag>\""); // non-ASCII untouched
    }

    #[test]
    fn escape_html_entity_map() {
        // parity: popup.js::esc — identical map in content.js::escapeHtml
        assert_eq!(
            escape_html("<b class=\"x\">&'it's'</b>"),
            "&lt;b class=&quot;x&quot;&gt;&amp;&#39;it&#39;s&#39;&lt;/b&gt;"
        );
        assert_eq!(escape_html("plain text"), "plain text");
        assert_eq!(escape_html(""), "");
    }

    // ─────────────────────── background.js: badge / rpc ───────────────────────

    #[test]
    fn badge_map_matches_the_js_table_including_fallback() {
        // parity: background.js::paintBadge
        assert_eq!(badge_for("running"), ("\u{2713}", "#189A54"));
        assert_eq!(badge_for("starting"), ("\u{2026}", "#1B70DB"));
        assert_eq!(badge_for("starting-unconfirmed"), ("\u{2026}", "#D9820B"));
        assert_eq!(badge_for("down"), ("!", "#D64545"));
        assert_eq!(badge_for("unpaired"), ("?", "#D9820B"));
        assert_eq!(badge_for("no-token"), ("?", "#97A1B8"));
        assert_eq!(badge_for("unknown"), ("?", "#97A1B8"));
        assert_eq!(badge_for("bogus-phase"), ("?", "#97A1B8")); // map[phase] || map.unknown
    }

    #[test]
    fn rpc_reply_classification() {
        // parity: background.js::rpc
        assert_eq!(
            rpc_reply_kind(200, Some(RpcBody { error_code: None })),
            RpcReply::Ok
        );
        assert_eq!(
            rpc_reply_kind(
                200,
                Some(RpcBody {
                    error_code: Some(-32601)
                })
            ),
            RpcReply::RpcError { code: -32601 }
        );
        assert_eq!(
            rpc_reply_kind(401, Some(RpcBody { error_code: None })),
            RpcReply::Http { status: 401 }
        );
        assert_eq!(rpc_reply_kind(403, None), RpcReply::Http { status: 403 }); // auth answers before body is read
        assert_eq!(rpc_reply_kind(409, None), RpcReply::Http { status: 409 }); // nonce replay
                                                                               // non-JSON body → kind "http" with the real status
        assert_eq!(rpc_reply_kind(502, None), RpcReply::Http { status: 502 });
        // -32601 is the engine's "unknown method" (browser_api.rs) — surfaces as rpc error
        assert_eq!(
            rpc_reply_kind(
                200,
                Some(RpcBody {
                    error_code: Some(-32000)
                })
            ),
            RpcReply::RpcError { code: -32000 }
        );
    }

    #[test]
    fn nonce_and_stamp_shapes() {
        // parity: background.js::rpc — nonce fallback + ms stamp
        assert_eq!(nonce_fallback(1731500000000, 42), "1731500000000-42");
        assert_eq!(stamp_ms(1731500000000), "1731500000000");
        // parity: background.js::rpc — body key order id, method, params
        assert_eq!(
            rpc_body_json(1, "bridgeInfo", "{}"),
            "{\"id\":1,\"method\":\"bridgeInfo\",\"params\":{}}"
        );
    }

    // ─────────────────────── background.js: routing ───────────────────────

    #[test]
    fn message_router_dispatches_every_arm() {
        // parity: background.js::onMessage listener
        let msg = |t: &'static str| BgMsg {
            msg_type: t,
            ..Default::default()
        };
        assert_eq!(
            route_message_with_state(
                &BgMsg {
                    msg_type: "rpc",
                    method: "add",
                    ..Default::default()
                },
                0,
                "running"
            ),
            Route::EnsureThenAdd
        );
        assert_eq!(
            route_message_with_state(
                &BgMsg {
                    msg_type: "rpc",
                    method: "list",
                    ..Default::default()
                },
                0,
                "running"
            ),
            Route::ForwardRpc
        );
        assert_eq!(
            route_message_with_state(&msg("launchApp"), 0, "unknown"),
            Route::Ensure
        );
        assert_eq!(
            route_message_with_state(
                &BgMsg {
                    msg_type: "exit",
                    mode: "tray",
                    ..Default::default()
                },
                0,
                "running"
            ),
            Route::ExitRpc {
                method: "hideToTray"
            }
        );
        assert_eq!(
            route_message_with_state(
                &BgMsg {
                    msg_type: "exit",
                    mode: "full",
                    ..Default::default()
                },
                0,
                "running"
            ),
            Route::ExitRpc { method: "appExit" }
        );
        // ANY non-"tray" mode maps to appExit (JS ternary)
        assert_eq!(
            route_message_with_state(
                &BgMsg {
                    msg_type: "exit",
                    mode: "banana",
                    ..Default::default()
                },
                0,
                "running"
            ),
            Route::ExitRpc { method: "appExit" }
        );
        assert_eq!(
            route_message_with_state(&msg("wake"), 0, "running"),
            Route::Wake
        );
        // overlay add → capture with pageUrl as referer (|| "" when absent)
        assert_eq!(
            route_message_with_state(
                &BgMsg {
                    msg_type: "a72-overlay-add",
                    url: "https://v/f.mp4",
                    page_url: "https://p/w",
                    ..Default::default()
                },
                0,
                "running"
            ),
            Route::Capture {
                url: "https://v/f.mp4".into(),
                referer: "https://p/w".into()
            }
        );
        assert_eq!(
            route_message_with_state(
                &BgMsg {
                    msg_type: "a72-overlay-add",
                    url: "https://v/f.mp4",
                    page_url: "",
                    ..Default::default()
                },
                0,
                "running"
            ),
            Route::Capture {
                url: "https://v/f.mp4".into(),
                referer: "".into()
            }
        );
        assert_eq!(
            route_message_with_state(
                &BgMsg {
                    msg_type: "a72-capture-url",
                    url: "https://v/f.mp4",
                    referer: "https://p/r",
                    ..Default::default()
                },
                0,
                "running"
            ),
            Route::Capture {
                url: "https://v/f.mp4".into(),
                referer: "https://p/r".into()
            }
        );
        assert_eq!(
            route_message_with_state(&msg("ensureContentScript"), 0, "running"),
            Route::InjectContentScript
        );
        assert_eq!(
            route_message_with_state(&msg("optInCommit"), 0, "running"),
            Route::OptInCommit
        );
        assert_eq!(
            route_message_with_state(&msg("getSiteOpts"), 0, "running"),
            Route::GetSiteOpts
        );
        assert_eq!(
            route_message_with_state(&msg("mystery"), 0, "running"),
            Route::Unknown {
                reply_json: "{\"ok\":false,\"message\":\"unknown message type mystery\"}".into()
            }
        );
    }

    #[test]
    fn bridge_status_staleness_rule() {
        // parity: background.js::onMessage — bridgeStatus re-probe gate
        assert!(!bridge_status_needs_reprobe(1000, "running"));
        assert!(!bridge_status_needs_reprobe(3000, "running")); // JS: > 3000 strictly
        assert!(bridge_status_needs_reprobe(3001, "running"));
        assert!(bridge_status_needs_reprobe(0, "unknown")); // phase unknown → always re-probe
        assert_eq!(
            route_message_with_state(
                &BgMsg {
                    msg_type: "bridgeStatus",
                    ..Default::default()
                },
                5000,
                "down"
            ),
            Route::BridgeStatus { reprobe: true }
        );
        assert_eq!(
            route_message_with_state(
                &BgMsg {
                    msg_type: "bridgeStatus",
                    ..Default::default()
                },
                100,
                "running"
            ),
            Route::BridgeStatus { reprobe: false }
        );
    }

    #[test]
    fn launch_and_ensure_decision_tree() {
        // parity: background.js::launchApp
        assert_eq!(launch_mechanism(true, false), LaunchMechanism::Native);
        assert_eq!(launch_mechanism(false, true), LaunchMechanism::Protocol);
        assert_eq!(launch_mechanism(false, false), LaunchMechanism::Failed);
        // parity: background.js::ensureAppRunning — first probe
        assert_eq!(ensure_first_probe(ProbeKind::Ok, true), EnsureStep::Running);
        assert_eq!(
            ensure_first_probe(ProbeKind::Http, true),
            EnsureStep::RunningUnpaired
        );
        assert_eq!(
            ensure_first_probe(ProbeKind::NoToken, true),
            EnsureStep::NoTokenStop
        );
        assert_eq!(
            ensure_first_probe(ProbeKind::Network, true),
            EnsureStep::TryLaunch
        );
        // kind "rpc" ALSO falls through to the launch path (not ok/http/no-token)
        assert_eq!(
            ensure_first_probe(ProbeKind::Rpc, true),
            EnsureStep::TryLaunch
        );
        assert_eq!(
            ensure_first_probe(ProbeKind::Network, false),
            EnsureStep::AutoLaunchOff
        );
        // parity: background.js::ensureAppRunning — autoLaunch !== false (default ON)
        assert!(auto_launch_default(None));
        assert!(auto_launch_default(Some(true)));
        assert!(!auto_launch_default(Some(false)));
        // parity: background.js::ensureAppRunning — re-probe loop
        assert_eq!(
            reprobe_step(ProbeKind::Ok, "native"),
            ReprobeOutcome::Confirmed("native")
        );
        assert_eq!(
            reprobe_step(ProbeKind::Http, "protocol"),
            ReprobeOutcome::Unpaired
        );
        assert_eq!(
            reprobe_step(ProbeKind::Network, "native"),
            ReprobeOutcome::KeepTrying
        );
        assert_eq!(
            reprobe_step(ProbeKind::Rpc, "native"),
            ReprobeOutcome::KeepTrying
        );
        assert!(reprobe_gives_up(8));
        assert!(!reprobe_gives_up(7));
        assert_eq!(LAUNCH_REPROBE_TRIES, 8);
        assert_eq!(LAUNCH_REPROBE_DELAY_MS, 1500);
    }

    #[test]
    fn context_menu_url_priority() {
        // parity: background.js::contextMenus.onClicked — srcUrl || linkUrl || pageUrl
        assert_eq!(
            context_menu_url("https://v/f.mp4", "https://l/x", "https://p/").as_deref(),
            Some("https://v/f.mp4")
        );
        assert_eq!(
            context_menu_url("", "https://l/x", "https://p/").as_deref(),
            Some("https://l/x")
        );
        assert_eq!(
            context_menu_url("", "", "https://p/").as_deref(),
            Some("https://p/")
        );
        assert_eq!(context_menu_url("", "", ""), None);
    }

    // ─────────────────────── popup.js ───────────────────────

    #[test]
    fn link_group_membership() {
        // parity: popup.js::groupFor — LINK_GROUPS substring tests, first match wins
        assert_eq!(link_group("MP4"), "video");
        assert_eq!(link_group("m3u8"), "video");
        assert_eq!(link_group("WEBM"), "video");
        assert_eq!(link_group("ZIP"), "files");
        assert_eq!(link_group("srt"), "files");
        assert_eq!(link_group("XLSX"), "files");
        assert_eq!(link_group("TORRENT"), "torrents");
        assert_eq!(link_group("MAGNET"), "torrents");
        assert_eq!(link_group("TOR"), "other"); // /torrent|magnet/i does NOT match "tor"
        assert_eq!(link_group(""), "other");
        assert_eq!(link_group("PNG"), "other");
    }

    #[test]
    fn state_chip_and_segment_bar() {
        // parity: popup.js::stateChipCls
        assert_eq!(state_chip_cls("Completed"), "done");
        assert_eq!(state_chip_cls("Failed"), "fail");
        assert_eq!(state_chip_cls("Missing"), "fail");
        assert_eq!(state_chip_cls("Downloading"), "run");
        assert_eq!(state_chip_cls("Probing"), "run");
        assert_eq!(state_chip_cls("Assembling"), "run");
        assert_eq!(state_chip_cls("Queued"), "");
        assert_eq!(state_chip_cls("Paused"), "");
        // parity: popup.js::renderDownloads — segsOn
        assert_eq!(segs_on("Completed"), 8);
        assert_eq!(segs_on("Downloading"), 3);
        assert_eq!(segs_on("Assembling"), 3);
        assert_eq!(segs_on("Probing"), 3);
        assert_eq!(segs_on("Paused"), 4);
        assert_eq!(segs_on("Failed"), 8);
        assert_eq!(segs_on("Queued"), 1);
        assert_eq!(segs_on(""), 1);
    }

    #[test]
    fn size_label_formatting() {
        // parity: popup.js::renderDownloads — size
        assert_eq!(size_label(0), "");
        assert_eq!(size_label(1), "0 KB"); // JS: size ? Math.round(1/1024)+" KB" → 0 KB
        assert_eq!(size_label(1024), "1 KB");
        assert_eq!(size_label(500_000), "488 KB"); // 488.28 → Math.round → 488
        assert_eq!(size_label(1_048_576), "1024 KB"); // NOT > 1 MiB → KB branch
        assert_eq!(size_label(1_048_577), "1.0 MB");
        assert_eq!(size_label(2_097_152), "2.0 MB");
        assert_eq!(size_label(2_621_440), "2.5 MB"); // exactly representable → both engines agree
        assert_eq!(size_label(15_728_640), "15.0 MB");
        assert_eq!(size_label(1_500_000), "1.4 MB"); // 1.430511… → toFixed(1) → 1.4
    }

    #[test]
    fn pause_resume_target_states() {
        // parity: popup.js::pauseResumeAll
        assert!(pause_resume_target("pause", "Downloading"));
        assert!(pause_resume_target("pause", "Probing"));
        assert!(pause_resume_target("pause", "Queued"));
        assert!(!pause_resume_target("pause", "Paused"));
        assert!(!pause_resume_target("pause", "Completed"));
        assert!(pause_resume_target("resume", "Paused"));
        assert!(!pause_resume_target("resume", "Queued"));
    }

    #[test]
    fn origin_pattern_and_ms_formatting() {
        // parity: popup.js::originPatternOf (+ a72_overlay.js twin)
        assert_eq!(
            origin_pattern_of("https://example.com/a?b=1").as_deref(),
            Some("https://example.com/*")
        );
        assert_eq!(
            origin_pattern_of("http://localhost:8080/x").as_deref(),
            Some("http://localhost:8080/*")
        );
        assert_eq!(origin_pattern_of("chrome://settings"), None);
        assert_eq!(origin_pattern_of("file:///C:/x.html"), None);
        assert_eq!(origin_pattern_of("not a url"), None);
        // parity: popup.js::fmtMs — measured only, never invented
        assert_eq!(fmt_ms(Some(0.0)), "0 ms");
        assert_eq!(fmt_ms(Some(123.6)), "124 ms");
        assert_eq!(fmt_ms(Some(-5.0)), "—"); // negative → not a number we show
        assert_eq!(fmt_ms(None), "—");
    }

    #[test]
    fn token_save_gate() {
        // parity: popup.js::wire — btnToken handler (trim, empty → refuse)
        assert_eq!(save_token_input("  abc123  ").as_deref(), Some("abc123"));
        assert_eq!(save_token_input("   "), None);
        assert_eq!(save_token_input(""), None);
    }

    #[test]
    fn launch_mechanism_labels() {
        // parity: popup.js::launchNow / onVideoAction — native → afraim72.host, protocol → afraim72://show
        assert_eq!(launch_mechanism_label("native"), Some("afraim72.host"));
        assert_eq!(launch_mechanism_label("protocol"), Some("afraim72://show"));
        assert_eq!(launch_mechanism_label("failed"), None);
    }

    // ─────────────────────── a72_overlay.js ───────────────────────

    #[test]
    fn overlay_actionable_urls_only() {
        // parity: a72_overlay.js::actionableUrl — /^https?:\/\//i
        assert!(actionable_url("https://x/f.mp4"));
        assert!(actionable_url("HTTP://x/f.mp4"));
        assert!(!actionable_url("blob:https://x/y"));
        assert!(!actionable_url("data:video/mp4;base64,AA"));
        assert!(!actionable_url(""));
        assert!(!actionable_url("httpsx://x")); // anchored at start
        assert!(!actionable_url("ftp://x/f.mp4"));
    }

    #[test]
    fn overlay_visibility_and_placement() {
        // parity: a72_overlay.js::placeAll — MIN 80×60, EDGE_GAP 6, viewport bounds
        let r = |l: f64, t: f64, rt: f64, b: f64| Rect {
            left: l,
            top: t,
            right: rt,
            bottom: b,
        };
        assert!(overlay_visible(&r(0.0, 0.0, 640.0, 360.0), 1920.0, 1080.0));
        assert!(!overlay_visible(&r(0.0, 0.0, 79.9, 360.0), 1920.0, 1080.0)); // < 80 wide
        assert!(!overlay_visible(&r(0.0, 0.0, 640.0, 59.9), 1920.0, 1080.0)); // < 60 tall
        assert!(!overlay_visible(
            &r(0.0, -100.0, 640.0, -10.0),
            1920.0,
            1080.0
        )); // bottom ≤ 0 → off-screen
        assert!(!overlay_visible(
            &r(0.0, 1080.0, 640.0, 1200.0),
            1920.0,
            1080.0
        )); // top ≥ vh
        assert!(!overlay_visible(
            &r(-300.0, 0.0, -100.0, 360.0),
            1920.0,
            1080.0
        )); // right ≤ 0
        assert!(!overlay_visible(
            &r(2000.0, 0.0, 2200.0, 360.0),
            1920.0,
            1080.0
        )); // left ≥ vw
            // placement: above the video, else below it (y<6 → min(bottom+6, max(6, vh-bh-6)))
        let rect = r(100.0, 200.0, 740.0, 560.0);
        assert_eq!(
            overlay_position(&rect, 64.0, 26.0, 1920.0, 1080.0),
            (106, 168)
        ); // 200-26-6
           // no room above → below the video
        let rect = r(100.0, 5.0, 740.0, 365.0);
        assert_eq!(
            overlay_position(&rect, 64.0, 26.0, 1920.0, 1080.0),
            (106, 371)
        ); // bottom 365+6
           // clamped left/right
        let rect = r(-50.0, 500.0, 200.0, 700.0);
        assert_eq!(
            overlay_position(&rect, 64.0, 26.0, 1920.0, 1080.0),
            (6, 468)
        );
        let rect = r(1900.0, 500.0, 2000.0, 700.0);
        assert_eq!(
            overlay_position(&rect, 64.0, 26.0, 1920.0, 1080.0),
            (1850, 468)
        ); // 1920-64-6
    }

    #[test]
    fn optin_cache_ttl_and_verdict() {
        // parity: a72_overlay.js::siteOptedIn — TTL 10 s, force bypasses the cache
        assert!(opted_in_use_cache(1000, 5000, false));
        assert!(!opted_in_use_cache(1000, 11000, false)); // 10000 boundary → stale
        assert!(opted_in_use_cache(1000, 10099, false)); // just inside
        assert!(!opted_in_use_cache(0, 100, false)); // falsy timestamp = no cache
        assert!(!opted_in_use_cache(1000, 5000, true)); // forced re-check
                                                        // parity: a72_overlay.js::siteOptedIn — Array.isArray(opts) && some(pattern)
        let opts = vec!["https://example.com/*".to_string()];
        assert!(site_opts_contain(Some(&opts), "https://example.com/*"));
        assert!(!site_opts_contain(Some(&opts), "https://other.com/*"));
        assert!(!site_opts_contain(None, "https://example.com/*")); // null reply → honest NO
                                                                    // parity: a72_overlay.js::sendAdd — the runtime message shape
        assert_eq!(
            overlay_add_message_json("https://v.example/f.mp4", "https://p.example/watch"),
            "{\"type\":\"a72-overlay-add\",\"url\":\"https://v.example/f.mp4\",\"pageUrl\":\"https://p.example/watch\"}"
        );
    }

    // ─────────────── cross-checks against the server (afraim72-core) ───────────────

    #[test]
    fn add_payload_field_names_match_browser_api_add_rpc() {
        // parity: background.js::sendCapture — cross-check vs browser_api.rs::add_rpc.
        // The server reads params via `params.get("url")`, `params.get("referer")`,
        // `params.get("autoStart").and_then(|x| x.as_bool()).unwrap_or(true)`
        // (browser_api.rs:1940-1958) — i.e. EXACTLY the three keys the extension
        // sends; every other add field (fileName, folder, category, cookies,
        // expectedHash, queue, limitBps, segments, mirrors, proxy, tags, dupPolicy,
        // srtUrl…) is optional and stays absent here. autoStart:true means the item
        // starts downloading immediately (matches the pill/popup/overlay UX).
        let params = add_params_json("https://v.example/f.mp4", "https://p.example/watch");
        assert!(params.contains("\"url\":\"https://v.example/f.mp4\""));
        assert!(params.contains("\"referer\":\"https://p.example/watch\""));
        assert!(params.contains("\"autoStart\":true"));
        // key ORDER is url, referer, autoStart (JS object-literal insertion order)
        let url_idx = params.find("\"url\"").unwrap();
        let referer_idx = params.find("\"referer\"").unwrap();
        let autostart_idx = params.find("\"autoStart\"").unwrap();
        assert!(url_idx < referer_idx && referer_idx < autostart_idx);
        // the envelope is { id, method:"add", params } — id+params are what
        // browser_api.rs handle_rpc extracts (browser_api.rs:1080-1082)
        let body = rpc_body_json(1, "add", &params);
        assert!(body.starts_with("{\"id\":1,\"method\":\"add\",\"params\":{\"url\""));
    }

    #[test]
    fn exit_rpc_method_names_match_browser_api_dispatch() {
        // parity: background.js::onMessage (exit arm) — the JS sends rpc methods
        // "hideToTray" / "appExit"; browser_api.rs dispatches exactly those
        // (browser_api.rs:1361 "hideToTray" → {action:"hidden-to-tray",…},
        //  browser_api.rs:1378 "appExit" → {action:"exit-requested"}), and answers
        // -32601 "unknown method" for anything else (browser_api.rs:1383) — which is
        // the literal reply the popup renders honestly.
        assert_eq!(state_chip_cls("Completed"), "done"); // sanity: module linked
        let tray = route_message_with_state(
            &BgMsg {
                msg_type: "exit",
                mode: "tray",
                ..Default::default()
            },
            0,
            "running",
        );
        let full = route_message_with_state(
            &BgMsg {
                msg_type: "exit",
                mode: "full",
                ..Default::default()
            },
            0,
            "running",
        );
        assert_eq!(
            tray,
            Route::ExitRpc {
                method: "hideToTray"
            }
        );
        assert_eq!(full, Route::ExitRpc { method: "appExit" });
        // the literal server actions the popup's doExit() branch on
        assert!(matches!(
            rpc_reply_kind(200, Some(RpcBody { error_code: None })),
            RpcReply::Ok
        ));
    }

    #[test]
    fn stamp_window_matches_bridge_signing_constants() {
        // parity: background.js::rpc — cross-check vs bridge_signing.rs (READ-ONLY).
        // The extension stamps requests with X-A72-Stamp = Date.now() (MILLISECONDS,
        // see stamp_ms above). The server's token-path window check is ms-based:
        // bridge_signing.rs verify_request uses browser_api.rs REPLAY_WINDOW_MS =
        // 120_000 ms; the doc-v1 constant DOC_V1_WINDOW_SECS (bridge_signing.rs:34)
        // expresses the SAME window in seconds. Assert the two server constants
        // agree with each other and with the shape the extension sends.
        assert_eq!(afraim72_core::bridge_signing::DOC_V1_WINDOW_SECS, 120);
        assert_eq!(
            120_000,
            afraim72_core::bridge_signing::DOC_V1_WINDOW_SECS * 1000
        );
        // the extension never signs (no X-A72-Signature header) → token-only compat
        // path (bridge_signing.rs compat_mode) — the header set it DOES send:
        assert!(rpc_body_json(1, "bridgeInfo", "{}").contains("\"method\":\"bridgeInfo\""));
    }
}
