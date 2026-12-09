//! Pure decision logic ported 1:1 from the shipped WebUI JS (`app.js`,
//! `bridge-real.js`). Every public function here mirrors one JS decision
//! point (formatting rule, status mapping, RPC envelope, filter semantics,
//! cadence constant) and is unit-tested in `tests.rs` against concrete
//! vectors derived from the JS source. Each port cites its JS origin;
//! browser/DOM-bound glue is intentionally NOT ported (see the report /
//! module bottom list) — a browser still needs the original files as-is.
//!
//! JS semantics notes:
//! * `js_to_fixed` reproduces ECMAScript `Number.prototype.toFixed` for the
//!   non-negative finite domain the shipped files use (ties pick the larger
//!   integer, per spec).
//! * `js_round` reproduces `Math.round` (ties toward +∞).
//! * `js_num_string` reproduces `String(number)` for the domain in use
//!   (integers print without decimals, `NaN`/`Infinity` spelled out).
//! * Inputs are `f64` because the JS sources do float arithmetic throughout.

// ============================ JS-numeric primitives ============================

/// ECMAScript `toFixed(places)` for the non-negative finite domain used by the
/// shipped files. `places` is 0, 1 or 2 at every call site.
pub fn js_to_fixed(x: f64, places: u32) -> String {
    debug_assert!(
        x.is_finite() && x >= 0.0,
        "ported domain is non-negative finite"
    );
    let scale = 10f64.powi(places as i32);
    let n = ((x * scale) + 0.5).floor() as i128; // ties -> larger integer, per toFixed spec
    let digits = n.to_string();
    if places == 0 {
        digits
    } else if digits.len() > places as usize {
        let cut = digits.len() - places as usize;
        format!("{}.{}", &digits[..cut], &digits[cut..])
    } else {
        format!("0.{}{}", "0".repeat(places as usize - digits.len()), digits)
    }
}

/// ECMAScript `Math.round` (nearest integer, ties toward +∞).
pub fn js_round(x: f64) -> f64 {
    let f = x.floor();
    let d1 = x - f;
    let d2 = f + 1.0 - x;
    if d1 >= d2 {
        f + 1.0
    } else {
        f
    }
}

/// `Number.isInteger`.
pub fn js_is_integer(x: f64) -> bool {
    x.is_finite() && x.fract() == 0.0
}

/// `+value || 0` coercion (NaN -> 0; zero/negative pass through unchanged).
pub fn js_num_or_zero(x: f64) -> f64 {
    if x.is_nan() {
        0.0
    } else {
        x
    }
}

/// `String(number)` for the domain in use: integers without decimals,
/// `NaN`/`Infinity`/`-Infinity` spelled out, `-0` prints as `"0"`.
/// Non-integer finite values use Rust's shortest round-trip formatting, which
/// matches the ES2019+ shortest-representation rule in practice.
pub fn js_num_string(x: f64) -> String {
    if x.is_nan() {
        return "NaN".to_string();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity" } else { "-Infinity" }.to_string();
    }
    if x == 0.0 {
        return "0".to_string();
    }
    if js_is_integer(x) && x.abs() < 1e15 {
        return format!("{}", x as i128);
    }
    format!("{}", x)
}

/// JS `"" + value` string concatenation for the value kinds that occur in the
/// shipped files (numbers/strings). `None` models `undefined` (prints `"undefined"`).
pub fn js_concat(value: Option<&JsVal>) -> String {
    match value {
        None => "undefined".to_string(),
        Some(JsVal::Str(s)) => s.clone(),
        Some(JsVal::Num(x)) => js_num_string(*x),
        Some(JsVal::Bool(b)) => b.to_string(),
        Some(JsVal::Null) => "null".to_string(),
        Some(other) => other.to_json(), // arrays/objects never hit this path in the shipped code
    }
}

/// JS `String.prototype.trim()`.
fn js_trim(s: &str) -> &str {
    s.trim()
}

// ============================ fmt helpers (app.js + bridge-real.js) ============================

const JS_KB: f64 = 1024.0;
const JS_MB: f64 = 1024.0 * JS_KB;
const JS_GB: f64 = 1024.0 * JS_MB;

/// `app.js::fmtSize` (lines 8–12): >=GB → 2 decimals; >=MB → 0 decimals when
/// `v >= 100` or integer, else 1; else KB with 0 decimals.
pub fn fmt_size_app(b: f64) -> String {
    if b >= JS_GB {
        return format!("{} GB", js_to_fixed(b / JS_GB, 2));
    }
    if b >= JS_MB {
        let v = b / JS_MB;
        let s = if v >= 100.0 || js_is_integer(v) {
            js_to_fixed(v, 0)
        } else {
            js_to_fixed(v, 1)
        };
        return format!("{} MB", s);
    }
    format!("{} KB", js_to_fixed(b / JS_KB, 0))
}

/// `bridge-real.js::fmtSize` (lines 32–37): same ladder, but the input is
/// coerced `b = +b || 0` (NaN -> 0) and the KB branch is `Math.round(b/KB)`.
pub fn fmt_size_bridge(b: f64) -> String {
    let b = js_num_or_zero(b);
    if b >= JS_GB {
        return format!("{} GB", js_to_fixed(b / JS_GB, 2));
    }
    if b >= JS_MB {
        let v = b / JS_MB;
        let s = if v >= 100.0 || js_is_integer(v) {
            js_to_fixed(v, 0)
        } else {
            js_to_fixed(v, 1)
        };
        return format!("{} MB", s);
    }
    format!("{} KB", js_num_string(js_round(b / JS_KB)))
}

/// `app.js::fmtSpeed` (line 13): `b >= MB ? (b/MB).toFixed(1)+" MB/s" : (b/KB).toFixed(0)+" KB/s"`.
pub fn fmt_speed_app(b: f64) -> String {
    if b >= JS_MB {
        format!("{} MB/s", js_to_fixed(b / JS_MB, 1))
    } else {
        format!("{} KB/s", js_to_fixed(b / JS_KB, 0))
    }
}

/// `bridge-real.js::fmtSpeed` (line 304): identical ladder after `b = +b || 0`
/// (so NaN prints "0 KB/s" here where the app.js variant prints "NaN KB/s").
pub fn fmt_speed_bridge(b: f64) -> String {
    fmt_speed_app(js_num_or_zero(b))
}

/// `app.js::fmtEta` (line 14) and `bridge-real.js::fmtEta` (line 303) — identical:
/// non-finite or <= 0 → "00:00"; round to seconds; "h:mm:ss" when h > 0 else "mm:ss".
pub fn fmt_eta(s: f64) -> String {
    if !s.is_finite() || s <= 0.0 {
        return "00:00".to_string();
    }
    let s = js_round(s);
    let h = (s / 3600.0).floor();
    let m = ((s % 3600.0) / 60.0).floor();
    let x = s % 60.0;
    let mm = pad2(&js_num_string(m));
    let ss = pad2(&js_num_string(x));
    if h > 0.0 {
        format!("{}:{}:{}", js_num_string(h), mm, ss)
    } else {
        format!("{}:{}", mm, ss)
    }
}

fn pad2(digits: &str) -> String {
    if digits.len() < 2 {
        format!("0{}", digits)
    } else {
        digits.to_string()
    }
}

/// `app.js::esc` (line 15) and `bridge-real.js::esc` (line 30) — identical:
/// `&` → `&amp;` first, then `<` → `&lt;` (the inserted `&` is never re-escaped).
pub fn esc_html(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;")
}

// ============================ URL / filename derivation ============================

/// `/^https?:\/\//i` — strict scheme+`//` test (`app.js` clipboard sensing
/// lines 466/626, `bridge-real.js::importList` line 528, `handleLinkDrop` line 1600).
pub fn is_http_url_strict(s: &str) -> bool {
    let l = s.to_lowercase();
    l.starts_with("http://") || l.starts_with("https://")
}

/// `/^https?:/i` — loose scheme-only test (`bridge-real.js::probePageLinks`
/// lines 453/461 — note: one slash after the colon is accepted).
pub fn is_http_scheme_loose(s: &str) -> bool {
    let l = s.to_lowercase();
    l.starts_with("http:") || l.starts_with("https:")
}

/// `decodeURIComponent` (subset: percent-escapes decoded as UTF-8, `+` kept
/// literal). `None` = JS would throw `URIError`.
pub fn percent_decode(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if c != b'%' {
            out.push(c);
            i += 1;
            continue;
        }
        // need two hex digits after '%'; anything else = JS URIError
        let hi = hex_val(*bytes.get(i + 1)?)?;
        let lo = hex_val(*bytes.get(i + 2)?)?;
        out.push(hi * 16 + lo);
        i += 3;
    }
    String::from_utf8(out).ok()
}

fn hex_val(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

/// `app.js` "start-now" filename derivation (line 805):
/// `decodeURIComponent((u.split("?")[0].split("/").pop() || "download.bin").slice(0,64)) || "download.bin"`
/// — query stripped, last path segment taken, **empty-segment fallback applied
/// before the 64-unit cut**, then percent-decoded (a malformed escape throws in
/// JS; here it returns `None`), and an empty decode falls back again.
pub fn derive_start_now_name(url: &str) -> Option<String> {
    let base = url.split('?').next().unwrap_or("");
    let popped = base.rsplit('/').next().unwrap_or("");
    let pre = if popped.is_empty() {
        "download.bin"
    } else {
        popped
    };
    // JS `slice(0,64)` cuts UTF-16 units; the shipped inputs are ASCII here.
    let cut: String = pre.chars().take(64).collect();
    let decoded = percent_decode(&cut)?;
    if decoded.is_empty() {
        Some("download.bin".to_string())
    } else {
        Some(decoded)
    }
}

/// `app.js` "start-now" host derivation (line 807): `u.split("/")[2] || "unknown-host"`.
pub fn derive_host(url: &str) -> String {
    let host = url.split('/').nth(2).unwrap_or("");
    if host.is_empty() {
        "unknown-host".to_string()
    } else {
        host.to_string()
    }
}

/// Extension → kind: `(name.split(".").pop() || "bin").toUpperCase().slice(0,4)`
/// (`app.js` line 808 for "start-now"; `bridge-real.js` line 175 for adapt).
/// Note JS `split(".").pop()` on a dot-less name returns the whole name.
pub fn derive_kind(name: &str) -> String {
    let last = name.split('.').next_back().unwrap_or("");
    let base = if last.is_empty() { "bin" } else { last };
    base.to_uppercase().chars().take(4).collect()
}

/// `(fname.split(".").pop() || "").toUpperCase().slice(0,4)` — the adapt()-side
/// variant whose fallback is the empty string (bridge-real.js line 175).
pub fn ext_upper4(name: &str) -> String {
    let last = name.split('.').next_back().unwrap_or("");
    last.to_uppercase().chars().take(4).collect()
}

/// `bridge-real.js::adapt` css badge class (line 176):
/// `({ISO:"iso", HLS:"hls", TAR:"tar", MP3:"mp3", PDF:"pdf", EXE:"exe"})[ext] || ""`.
pub fn css_cls_for_name(fname: &str) -> &'static str {
    match ext_upper4(fname).as_str() {
        "ISO" => "iso",
        "HLS" => "hls",
        "TAR" => "tar",
        "MP3" => "mp3",
        "PDF" => "pdf",
        "EXE" => "exe",
        _ => "",
    }
}

/// `bridge-real.js::adapt` display-name chain (line 172):
/// `String(raw.file_name || "") || (url ? url.split("?")[0].split("/").pop() : "") || "download.bin"`
/// (no percent-decoding, no length cut on this path).
pub fn derive_display_name(file_name: &str, url: &str) -> String {
    if !file_name.is_empty() {
        return file_name.to_string();
    }
    if !url.is_empty() {
        let popped = url
            .split('?')
            .next()
            .unwrap_or("")
            .rsplit('/')
            .next()
            .unwrap_or("");
        if !popped.is_empty() {
            return popped.to_string();
        }
    }
    "download.bin".to_string()
}

/// `bridge-real.js::adapt` host fallback chain (lines 173–174): the browser's
/// `new URL(url).host` (or "" on parse failure) is passed in; the pure decision
/// is `host || folder || "—"`.
pub fn display_host(url_host: &str, folder: &str) -> String {
    if !url_host.is_empty() {
        url_host.to_string()
    } else if !folder.is_empty() {
        folder.to_string()
    } else {
        "—".to_string()
    }
}

/// `bridge-real.js::realProbe` Content-Disposition filename suggestion (lines 565–573):
/// `/filename\*?=(?:UTF-8''|")?([^";]+)/i`, capture minus quotes, then
/// `decodeURIComponent` with a raw fallback when decoding throws.
pub fn suggested_filename(content_disposition: &str) -> Option<String> {
    let hay = content_disposition.as_bytes();
    let mut from = 0usize;
    while let Some(pos) = find_sub_ci(&hay[from..], b"filename") {
        let abs = from + pos;
        let mut i = abs + b"filename".len();
        if hay.get(i) == Some(&b'*') {
            i += 1;
        }
        if hay.get(i) != Some(&b'=') {
            from = abs + 1;
            continue;
        }
        i += 1; // past '='
                // Optional group `(?:UTF-8''|")?` with JS backtracking: try UTF-8'', then '"', then empty.
        let try_variants: [Option<usize>; 3] = [
            if starts_with_ci(hay, i, b"utf-8''") {
                Some(i + 7)
            } else {
                None
            },
            if hay.get(i) == Some(&b'"') {
                Some(i + 1)
            } else {
                None
            },
            Some(i),
        ];
        for start in try_variants.into_iter().flatten() {
            if let Some(end) = capture_end(hay, start) {
                let raw = &content_disposition[start..end];
                let cleaned = raw.replace('"', "");
                return Some(match percent_decode(&cleaned) {
                    Some(decoded) => decoded,
                    None => cleaned,
                });
            }
        }
        from = abs + 1;
    }
    None
}

/// Case-insensitive substring search over ASCII bytes (JS `/.../i` equivalent
/// for the ASCII needles used here); positions refer to the original bytes.
fn find_sub_ci(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() {
        return None;
    }
    (0..=hay.len() - needle.len()).find(|&i| eq_ci(&hay[i..i + needle.len()], needle))
}

fn eq_ci(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .all(|(x, y)| x.eq_ignore_ascii_case(y))
}

fn starts_with_ci(hay: &[u8], at: usize, needle: &[u8]) -> bool {
    hay.len() >= at + needle.len() && eq_ci(&hay[at..at + needle.len()], needle)
}

/// End of a `[^";]+` capture starting at `start` (needs at least 1 char).
fn capture_end(hay: &[u8], start: usize) -> Option<usize> {
    let mut end = start;
    while end < hay.len() && hay[end] != b'"' && hay[end] != b';' {
        end += 1;
    }
    if end == start {
        None
    } else {
        Some(end)
    }
}

// ============================ EF2 export/import (app.js) ============================

/// `app.js::exportList` EF2 entry text (line 657):
/// `r.url+"\r\nReferer: https://"+r.url.split("/")[2]+"/\r\nFilename: "+r.name+"\r\n"`
/// (the `https://` prefix is literal in the JS even for http URLs; a URL with
/// fewer than two slashes would concat the string "undefined" — kept faithful).
pub fn ef2_export_entry(url: &str, name: &str) -> String {
    let host = url.split('/').nth(2).unwrap_or("undefined");
    format!(
        "{}\r\nReferer: https://{}/\r\nFilename: {}\r\n",
        url, host, name
    )
}

/// `app.js::exportList` EF2 export (line 657): entries joined with a single "\r\n".
pub fn ef2_export_text(rows: &[(String, String)]) -> String {
    rows.iter()
        .map(|(u, n)| ef2_export_entry(u, n))
        .collect::<Vec<String>>()
        .join("\r\n")
}

/// `app.js::importList` EF2 branch (lines 675–679): split on `/\r?\n/`, walk
/// 3-line blocks, the first line of each block must match `/^https?:\/\//i`;
/// the name comes from the third line after stripping an optional
/// case-insensitive `Filename:` prefix, else the URL's last path segment,
/// else "imported-file".
pub fn ef2_parse(text: &str) -> Vec<(String, String)> {
    let lines: Vec<&str> = text
        .split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l))
        .collect();
    let mut rows = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let url = js_trim(lines[i]);
        if is_http_url_strict(url) {
            let raw_name = js_trim(strip_filename_prefix(
                lines.get(i + 2).copied().unwrap_or(""),
            ));
            let name = if raw_name.is_empty() {
                let seg = url.rsplit('/').next().unwrap_or("");
                if seg.is_empty() {
                    "imported-file".to_string()
                } else {
                    seg.to_string()
                }
            } else {
                raw_name.to_string()
            };
            rows.push((url.to_string(), name));
        }
        i += 3;
    }
    rows
}

/// `replace(/^Filename:\s*/i, "")` at string start (no-op when the prefix is absent).
fn strip_filename_prefix(line: &str) -> &str {
    if starts_with_ci(line.as_bytes(), 0, b"filename:") {
        line["filename:".len()..].trim_start()
    } else {
        line
    }
}

// ============================ status → chip / row action ============================

/// Chip tone in the kit visuals (maps onto `s-acc`/`s-warn`/neutral/`s-bad`/`s-good`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChipTone {
    /// `s-acc` — active accent.
    Acc,
    /// `s-warn`.
    Warn,
    /// Neutral chip (no tone class).
    Neutral,
    /// `s-bad`.
    Bad,
    /// `s-good`.
    Good,
}

/// `app.js::statChip` decision (lines 85–92): status → (tone, label).
/// `paused` label embeds `Math.round(done/size*100)`; `failed` label is
/// `err || "Failed"`; anything unlisted is Complete.
pub fn stat_chip_app(status: &str, done: f64, size: f64, err: &str) -> (ChipTone, String) {
    match status {
        "downloading" => (ChipTone::Acc, "Downloading".to_string()),
        "paused" => (
            ChipTone::Warn,
            format!("Paused {}%", js_num_string(js_round(done / size * 100.0))),
        ),
        "queued" => (ChipTone::Neutral, "Queued".to_string()),
        "missing" => (ChipTone::Bad, "Missing — files deleted".to_string()),
        "failed" => (
            ChipTone::Bad,
            if err.is_empty() {
                "Failed".to_string()
            } else {
                err.to_string()
            },
        ),
        _ => (ChipTone::Good, "Complete".to_string()),
    }
}

/// `bridge-real.js` `window.statChip` override (lines 482–491): NaN-safe paused
/// chip ("Paused — size unknown" when size <= 0) and an honest raw-engine-state
/// chip for any unlisted status.
pub fn stat_chip_bridge(
    status: &str,
    engine_state: &str,
    done: f64,
    size: f64,
    err: &str,
) -> (ChipTone, String) {
    match status {
        "downloading" => (ChipTone::Acc, "Downloading".to_string()),
        "paused" => {
            if size > 0.0 {
                (
                    ChipTone::Warn,
                    format!("Paused {}%", js_num_string(js_round(done / size * 100.0))),
                )
            } else {
                (ChipTone::Warn, "Paused — size unknown".to_string())
            }
        }
        "queued" => (ChipTone::Neutral, "Queued".to_string()),
        "missing" => (ChipTone::Bad, "Missing — files deleted".to_string()),
        "failed" => (
            ChipTone::Bad,
            if err.is_empty() {
                "Failed".to_string()
            } else {
                err.to_string()
            },
        ),
        "complete" => (ChipTone::Good, "Complete".to_string()),
        _ => (
            ChipTone::Neutral,
            if engine_state.is_empty() {
                status.to_string()
            } else {
                engine_state.to_string()
            },
        ),
    }
}

/// `app.js::rowAction` decision (lines 93–99): status → (data-act2, label).
pub fn row_action(status: &str) -> (&'static str, &'static str) {
    match status {
        "downloading" => ("pause", "Pause"),
        "paused" => ("resume", "Resume"),
        "queued" => ("resume", "Start"),
        "failed" => ("retry", "Retry"),
        "missing" => ("retry", "Redownload"),
        _ => ("open", "Open"),
    }
}

/// `app.js::queueList` filter semantics (lines 123–133): never downloading rows;
/// `search_q` (already trimmed+lowercased upstream, as in the JS pipeline) must
/// appear in `name+host` lowercased when non-empty; the chip filter then picks
/// the subset (`queued` shows everything not downloading).
pub fn queue_visible(status: &str, name: &str, host: &str, filter: &str, search_q: &str) -> bool {
    if status == "downloading" {
        return false;
    }
    if !search_q.is_empty()
        && !format!("{}{}", name, host)
            .to_lowercase()
            .contains(search_q)
    {
        return false;
    }
    match filter {
        "queued" => true,
        "paused" => status == "paused",
        "failed" => status == "failed",
        "complete" => status == "complete",
        _ => true,
    }
}

/// `bridge-real.js::paintCounts` filter-chip counts (lines 341–348): explicit
/// counters for paused/failed/complete/all, everything else (incl. the
/// `queued` chip) counts `queued || paused`.
pub fn filter_chip_count(filter: &str, statuses: &[&str]) -> usize {
    match filter {
        "paused" => statuses.iter().filter(|&&s| s == "paused").count(),
        "failed" => statuses.iter().filter(|&&s| s == "failed").count(),
        "complete" => statuses.iter().filter(|&&s| s == "complete").count(),
        "all" => statuses.len(),
        _ => statuses
            .iter()
            .filter(|&&s| s == "queued" || s == "paused")
            .count(),
    }
}

/// `bridge-real.js` `HANDLED_ACT` bulk filters via `opAll` (lines 877–881):
/// which statuses each bulk action targets.
pub fn bulk_action_filter(action: &str, status: &str) -> bool {
    match action {
        "resume-all" => status != "complete" && status != "downloading",
        "pause-all" => status == "downloading",
        "retry-failed" => status == "failed",
        "del-done" => status == "complete",
        _ => false,
    }
}

// ============================ connection-map decisions ============================

/// `app.js::connState` (line 278) / `bridge-real.js` inline copy (line 396):
/// frac >= 1 → "done", > 0 → "act", else "wait".
pub fn conn_state(frac: f64) -> &'static str {
    if frac >= 1.0 {
        "done"
    } else if frac > 0.0 {
        "act"
    } else {
        "wait"
    }
}

/// `app.js::connInfo` (line 279) / `bridge-real.js` inline copy (line 397).
/// Note the trailing characters are the U+2026 ellipsis used by the shipped files.
pub fn conn_info(frac: f64) -> &'static str {
    if frac >= 1.0 {
        "Completed"
    } else if frac > 0.0 {
        "Receiving data…"
    } else {
        "Send GET…"
    }
}

/// `app.js::seg8Html` (line 83) / `bridge-real.js` inline copies (lines 299/409):
/// frac >= 1 → "on", > 0 → "on act", else "".
pub fn seg_class(frac: f64) -> &'static str {
    if frac >= 1.0 {
        "on"
    } else if frac > 0.0 {
        "on act"
    } else {
        ""
    }
}

/// `app.js::mkFr` (lines 47–49): part fractions 1 until `full`, `partial` once
/// at index `full`, 0 afterwards.
pub fn mk_fr(n: usize, full: usize, partial: f64) -> Vec<f64> {
    (0..n)
        .map(|i| {
            if i < full {
                1.0
            } else if i == full {
                partial
            } else {
                0.0
            }
        })
        .collect()
}

/// `app.js::mkParts` default fractions when no fracs are given (line 55):
/// `i===0 ? 1 : i===1 ? .7 : i===2 ? .35 : 0`.
pub fn default_part_frac(i: usize) -> f64 {
    if i == 0 {
        1.0
    } else if i == 1 {
        0.7
    } else if i == 2 {
        0.35
    } else {
        0.0
    }
}

/// `app.js::taUpdate` folder tri-state (lines 1060–1061):
/// `checked = ksel===kids.length && kids.length>0; indeterminate = ksel>0 && ksel<kids.length`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TriState {
    Checked,
    Indeterminate,
    Unchecked,
}

pub fn folder_tristate(selected: usize, total: usize) -> TriState {
    if selected == total && total > 0 {
        TriState::Checked
    } else if selected > 0 && selected < total {
        TriState::Indeterminate
    } else {
        TriState::Unchecked
    }
}

// ============================ progress-dialog status text/colors ============================

/// `app.js` tick() status map (line 259) with `|| status` fallback.
pub fn pd_status_label_app(status: &str) -> String {
    match status {
        "downloading" => "Receiving data…".to_string(),
        "paused" => "Paused — resume to continue".to_string(),
        "complete" => "Completed — verified ✓".to_string(),
        "queued" => "Waiting in queue…".to_string(),
        "failed" => "Connection failed — retrying".to_string(),
        other => other.to_string(),
    }
}

/// `bridge-real.js::paintProgressNow` status map (lines 369–371) with the
/// honest engine-state suffix appended when the raw engine state differs from
/// the mapped status.
pub fn pd_status_label_bridge(status: &str, engine_state: &str) -> String {
    let base = match status {
        "downloading" => "Receiving data…",
        "paused" => "Paused — resume to continue",
        "complete" => "Completed — verified ✓",
        "queued" => "Waiting in queue…",
        "failed" => "Connection failed — see the engine error",
        "missing" => "Files deleted from disk",
        other => other,
    }
    .to_string();
    if !engine_state.is_empty() && engine_state.to_lowercase() != status {
        format!("{} · engine: {}", base, engine_state)
    } else {
        base
    }
}

/// `app.js` tick() status color decision (line 263).
pub fn pd_status_color_app(status: &str) -> &'static str {
    if status == "downloading" {
        "var(--accInk)"
    } else if status == "complete" {
        "var(--good)"
    } else if status == "failed" {
        "var(--bad)"
    } else {
        "var(--warn)"
    }
}

/// `bridge-real.js::paintProgressNow` color decision (line 375) — `missing`
/// joins `failed` on the bad color.
pub fn pd_status_color_bridge(status: &str) -> &'static str {
    if status == "downloading" {
        "var(--accInk)"
    } else if status == "complete" {
        "var(--good)"
    } else if status == "failed" || status == "missing" {
        "var(--bad)"
    } else {
        "var(--warn)"
    }
}

/// `bridge-real.js::paintMiniNow` background-pill state (line 417):
/// complete → "completed", downloading → "downloading in background", else the status itself.
pub fn bg_pill_state_bridge(status: &str) -> String {
    match status {
        "complete" => "completed".to_string(),
        "downloading" => "downloading in background".to_string(),
        other => other.to_string(),
    }
}

/// `app.js` tick() minimized-pill state (line 272): complete → "completed",
/// everything else says "downloading in background".
pub fn bg_pill_state_app(status: &str) -> String {
    if status == "complete" {
        "completed".to_string()
    } else {
        "downloading in background".to_string()
    }
}

// ============================ engine item adaptation (bridge-real.js::adapt) ============================

/// One raw engine segment (`raw.seg[]` / `raw.segments[]` entries) as adapt()
/// reads it. `f64::NAN` models a missing field (`+s.x || 0` → 0).
#[derive(Clone, Copy, Debug)]
pub struct RawSeg {
    pub start: f64,
    pub end: f64,
    pub received: f64,
}

/// One adapted part: byte span and clamped fraction, as painted by the kit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub size: f64,
    pub frac: f64,
}

/// `bridge-real.js::adapt` seg → parts (lines 150–157):
/// `span = Math.max(0, end-start+1)`; `frac = span>0 ? Math.min(1, received/span) : 0`;
/// returns (parts, total received).
pub fn adapt_parts(segs: &[RawSeg]) -> (Vec<Part>, f64) {
    let mut parts = Vec::with_capacity(segs.len());
    let mut recv = 0.0;
    for seg in segs {
        let r = js_num_or_zero(seg.received);
        recv += r;
        let span = ((js_num_or_zero(seg.end)) - (js_num_or_zero(seg.start)) + 1.0).max(0.0);
        let frac = if span > 0.0 { (r / span).min(1.0) } else { 0.0 };
        parts.push(Part { size: span, frac });
    }
    (parts, recv)
}

/// `bridge-real.js::adapt` active-connection count (line 177): parts with
/// `frac > 0 && frac < 1`.
pub fn active_conn_count(parts: &[Part]) -> usize {
    parts
        .iter()
        .filter(|p| p.frac > 0.0 && p.frac < 1.0)
        .count()
}

/// `bridge-real.js::adapt` state mapping (lines 158–162): lowercase the raw
/// engine state, then the fixed table; unknown/empty → "queued".
pub fn engine_state_to_status(state: &str) -> &'static str {
    match state.to_lowercase().as_str() {
        "queued" => "queued",
        "probing" => "downloading",
        "downloading" => "downloading",
        "assembling" => "downloading",
        "paused" => "paused",
        "completed" => "complete",
        "failed" => "failed",
        "missing" => "missing",
        _ => "queued",
    }
}

/// `bridge-real.js::adapt` total-size guard (line 163): `+raw.total_size || 0`,
/// negatives (engine "-1 unknown") → 0.
pub fn adapt_total_size(total_size: f64) -> f64 {
    let t = js_num_or_zero(total_size);
    if t < 0.0 {
        0.0
    } else {
        t
    }
}

/// `bridge-real.js::adapt` per-poll speed estimate (lines 165–169): only while
/// downloading, only with a previous sample, only when the elapsed wall time
/// exceeds 0.25 s; floor of 1 B/s (below that → 0).
pub fn sample_speed(
    is_downloading: bool,
    has_prev_sample: bool,
    prev_recv: f64,
    recv: f64,
    dt_s: f64,
) -> f64 {
    if !is_downloading || !has_prev_sample {
        return 0.0;
    }
    if dt_s <= parity_cadence::SPEED_CALC_MIN_DT_S {
        return 0.0;
    }
    let speed = (recv - prev_recv).max(0.0) / dt_s;
    if speed < parity_cadence::SPEED_FLOOR_BPS {
        0.0
    } else {
        speed
    }
}

/// `bridge-real.js::ringPct` (lines 285–288): size <= 0 → 0, else clamp(done/size, 0, 1).
pub fn ring_pct(done: f64, size: f64) -> f64 {
    if size <= 0.0 {
        0.0
    } else {
        (done / size).clamp(0.0, 1.0)
    }
}

/// `bridge-real.js::paintQueueChipsInPlace` paused chip (line 310).
pub fn paused_chip_label_bridge(done: f64, size: f64) -> String {
    if size > 0.0 {
        format!("Paused {}%", js_num_string(js_round(done / size * 100.0)))
    } else {
        "Paused — size unknown".to_string()
    }
}

/// `bridge-real.js::fmtAdded` decision skeleton (lines 137–147): the calendar
/// comparison (`toDateString`) is browser/timezone-bound and stays JS-only;
/// this port carries the decision given its outcomes. `locale_date` is the
/// browser's `d.toLocaleDateString()` output passed through.
pub fn added_label(
    empty: bool,
    valid: bool,
    is_today: bool,
    is_yesterday: bool,
    hm: &str,
    locale_date: &str,
) -> String {
    if empty || !valid {
        "—".to_string()
    } else if is_today {
        format!("Today {}", hm)
    } else if is_yesterday {
        "Yesterday".to_string()
    } else {
        locale_date.to_string()
    }
}

// ============================ RPC surface (bridge-real.js) ============================

/// Minimal JSON value with insertion-ordered objects — exactly what the RPC
/// envelope and its reply shapes need. Numbers follow [`js_num_string`].
#[derive(Clone, Debug, PartialEq)]
pub enum JsVal {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<JsVal>),
    Obj(Vec<(String, JsVal)>),
}

impl JsVal {
    /// `JSON.stringify` output (no spaces; strings escaped as JS does; control
    /// chars below 0x20 as `\u00xx`).
    pub fn to_json(&self) -> String {
        match self {
            JsVal::Null => "null".to_string(),
            JsVal::Bool(b) => b.to_string(),
            JsVal::Num(x) => js_num_string(*x),
            JsVal::Str(s) => escape_json_string(s),
            JsVal::Arr(items) => {
                let parts: Vec<String> = items.iter().map(JsVal::to_json).collect();
                format!("[{}]", parts.join(","))
            }
            JsVal::Obj(pairs) => {
                let parts: Vec<String> = pairs
                    .iter()
                    .map(|(k, v)| format!("{}:{}", escape_json_string(k), v.to_json()))
                    .collect();
                format!("{{{}}}", parts.join(","))
            }
        }
    }

    /// First value for `key` in an object (insertion order), if this is an object.
    pub fn get(&self, key: &str) -> Option<&JsVal> {
        match self {
            JsVal::Obj(pairs) => pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
}

/// Object constructor helper.
pub fn jobj(pairs: Vec<(&str, JsVal)>) -> JsVal {
    JsVal::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

/// String constructor helper.
pub fn jstr(s: &str) -> JsVal {
    JsVal::Str(s.to_string())
}

/// Number constructor helper.
pub fn jnum(x: f64) -> JsVal {
    JsVal::Num(x)
}

fn escape_json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0C}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Minimal JSON parser (objects/arrays/strings/numbers/true/false/null) used to
/// parse raw RPC replies for the [`rpc_parse_reply`] port. Surrogate pairs are
/// combined; lone surrogates and raw control chars are rejected (returns `None`).
pub fn parse_json(text: &str) -> Option<JsVal> {
    let mut p = JsonParser {
        b: text.as_bytes(),
        i: 0,
    };
    p.ws();
    let v = p.value()?;
    p.ws();
    if p.i != p.b.len() {
        return None;
    }
    Some(v)
}

struct JsonParser<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> JsonParser<'a> {
    fn ws(&mut self) {
        while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\t' | b'\n' | b'\r') {
            self.i += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }

    fn value(&mut self) -> Option<JsVal> {
        match self.peek()? {
            b'{' => self.object(),
            b'[' => self.array(),
            b'"' => self.string().map(JsVal::Str),
            b't' => self.lit("true", JsVal::Bool(true)),
            b'f' => self.lit("false", JsVal::Bool(false)),
            b'n' => self.lit("null", JsVal::Null),
            _ => self.number(),
        }
    }

    fn lit(&mut self, word: &str, v: JsVal) -> Option<JsVal> {
        if self.b[self.i..].starts_with(word.as_bytes()) {
            self.i += word.len();
            Some(v)
        } else {
            None
        }
    }

    fn object(&mut self) -> Option<JsVal> {
        self.i += 1;
        let mut pairs = Vec::new();
        self.ws();
        if self.peek()? == b'}' {
            self.i += 1;
            return Some(JsVal::Obj(pairs));
        }
        loop {
            self.ws();
            let key = self.string()?;
            self.ws();
            if self.peek()? != b':' {
                return None;
            }
            self.i += 1;
            self.ws();
            let value = self.value()?;
            pairs.push((key, value));
            self.ws();
            match self.peek()? {
                b',' => self.i += 1,
                b'}' => {
                    self.i += 1;
                    return Some(JsVal::Obj(pairs));
                }
                _ => return None,
            }
        }
    }

    fn array(&mut self) -> Option<JsVal> {
        self.i += 1;
        let mut items = Vec::new();
        self.ws();
        if self.peek()? == b']' {
            self.i += 1;
            return Some(JsVal::Arr(items));
        }
        loop {
            self.ws();
            items.push(self.value()?);
            self.ws();
            match self.peek()? {
                b',' => self.i += 1,
                b']' => {
                    self.i += 1;
                    return Some(JsVal::Arr(items));
                }
                _ => return None,
            }
        }
    }

    fn string(&mut self) -> Option<String> {
        if self.peek()? != b'"' {
            return None;
        }
        self.i += 1;
        let mut out: Vec<u8> = Vec::new();
        loop {
            let c = self.peek()?;
            self.i += 1;
            match c {
                b'"' => break,
                b'\\' => {
                    let e = self.peek()?;
                    self.i += 1;
                    match e {
                        b'"' => out.push(b'"'),
                        b'\\' => out.push(b'\\'),
                        b'/' => out.push(b'/'),
                        b'b' => out.push(0x08),
                        b'f' => out.push(0x0C),
                        b'n' => out.push(b'\n'),
                        b'r' => out.push(b'\r'),
                        b't' => out.push(b'\t'),
                        b'u' => {
                            let hi = self.hex4()?;
                            let cp = if (0xD800..0xDC00).contains(&hi) {
                                if self.b[self.i..].starts_with(b"\\u") {
                                    self.i += 2;
                                    let lo = self.hex4()?;
                                    if (0xDC00..0xE000).contains(&lo) {
                                        0x10000 + (hi - 0xD800) * 0x400 + (lo - 0xDC00)
                                    } else {
                                        return None;
                                    }
                                } else {
                                    return None;
                                }
                            } else {
                                hi
                            };
                            let ch = char::from_u32(cp)?;
                            let mut buf = [0u8; 4];
                            out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                        }
                        _ => return None,
                    }
                }
                _ => out.push(c),
            }
        }
        String::from_utf8(out).ok()
    }

    fn hex4(&mut self) -> Option<u32> {
        if self.i + 4 > self.b.len() {
            return None;
        }
        let s = std::str::from_utf8(&self.b[self.i..self.i + 4]).ok()?;
        let v = u32::from_str_radix(s, 16).ok()?;
        self.i += 4;
        Some(v)
    }

    fn number(&mut self) -> Option<JsVal> {
        let start = self.i;
        if self.peek()? == b'-' {
            self.i += 1;
        }
        while self.i < self.b.len()
            && matches!(
                self.b[self.i],
                b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-'
            )
        {
            self.i += 1;
        }
        let s = std::str::from_utf8(&self.b[start..self.i]).ok()?;
        s.parse::<f64>().ok().map(JsVal::Num)
    }
}

/// The RPC request envelope: `bridge-real.js::rpc` (lines 113–127) POSTs to
/// `/rpc` with `JSON.stringify({ id: ++rpcSeq, method, params })` — id starts
/// at 1 (pre-increment), keys in exactly this order, no whitespace.
/// `params` defaults to `{}` at the call site when absent.
pub fn rpc_request_body(id: u64, method: &str, params: &JsVal) -> String {
    format!(
        "{{\"id\":{},\"method\":{},\"params\":{}}}",
        id,
        escape_json_string(method),
        params.to_json()
    )
}

/// `bridge-real.js::rpc` transport error (line 121): `new Error("HTTP "+r.status+" from /rpc")`.
pub fn rpc_http_error(status: u32) -> String {
    format!("HTTP {} from /rpc", status)
}

/// Failure modes of [`rpc_parse_reply`].
#[derive(Clone, Debug, PartialEq)]
pub enum RpcFailure {
    /// `r.json()` itself rejected (transport/body garbage) — JS surfaces the
    /// browser's parse error message.
    Json,
    /// `j.error` present: the JS throws `new Error(j.error.message || ("rpc error "+code))`.
    Rpc {
        code: Option<JsVal>,
        message: String,
    },
}

/// JS truthiness for the value kinds JSON can produce (`if (j && j.error)` /
/// `message || fallback` semantics).
fn js_truthy(v: &JsVal) -> bool {
    match v {
        JsVal::Null => false,
        JsVal::Bool(b) => *b,
        JsVal::Num(x) => !(*x == 0.0 || x.is_nan()),
        JsVal::Str(s) => !s.is_empty(),
        JsVal::Arr(_) | JsVal::Obj(_) => true,
    }
}

/// `bridge-real.js::rpc` reply decision (lines 123–126): `if (j && j.error)` —
/// `j.error` must be TRUTHY (`null`/`false`/`0`/`""` are NOT errors and the
/// reply resolves with `j.result`); when it is, the JS throws
/// `new Error(j.error.message || ("rpc error "+code))` — any TRUTHY message
/// becomes the Error message (non-string truthy values stringify like `""+v`),
/// otherwise `"rpc error "+code` where a missing code stringifies as
/// `"rpc error undefined"`. Otherwise it resolves with `j.result` (`None`
/// models JS `null`/`undefined`).
pub fn rpc_parse_reply(text: &str) -> Result<Option<JsVal>, RpcFailure> {
    let j = match parse_json(text) {
        Some(v) => v,
        None => return Err(RpcFailure::Json),
    };
    let error = j.get("error").cloned();
    if let Some(e) = error.filter(js_truthy) {
        let message_field = e.get("message").cloned();
        let code_field = e.get("code").cloned();
        let message = match message_field {
            Some(m) if js_truthy(&m) => js_concat(Some(&m)),
            _ => format!("rpc error {}", js_concat(code_field.as_ref())),
        };
        return Err(RpcFailure::Rpc {
            code: code_field,
            message,
        });
    }
    Ok(j.get("result").cloned())
}

/// Every RPC method name dispatched by `bridge-real.js` (header comment lines
/// 3–8 + the `window.A72` surface, lines 1125–1169, + `statsGet` line 1757).
/// The parity test pins each name into the shipped bytes.
pub const RPC_METHODS: &[&str] = &[
    "list",
    "state",
    "add",
    "pause",
    "resume",
    "retry",
    "remove",
    "probe",
    "probeLinks",
    "settings",
    "settingsWrite",
    "openFile",
    "openFolder",
    "moveRename",
    "queueMove",
    "itemMeta",
    "schedulerGet",
    "schedulerSet",
    "rssAdd",
    "rssList",
    "rssRemove",
    "rssRefresh",
    "videoProbe",
    "videoDownload",
    "bridgeRegenerate",
    "feedbackSend",
    "torrentAdd",
    "torrentList",
    "torrentDetails",
    "torrentPause",
    "torrentResume",
    "torrentRecheck",
    "torrentRemove",
    "statsGet",
];

/// `bridge-real.js::itemAction` op → RPC method map (line 652) with `|| op` fallback.
pub fn item_action_method(op: &str) -> String {
    match op {
        "pause" => "pause".to_string(),
        "resume" => "resume".to_string(),
        "retry" => "retry".to_string(),
        "open" => "openFile".to_string(),
        "openFolder" => "openFolder".to_string(),
        other => other.to_string(),
    }
}

/// `bridge-real.js::CTX_ACT` (lines 922–928): row context-menu element id → RPC op.
pub fn ctx_action_method(ctx_id: &str) -> Option<&'static str> {
    match ctx_id {
        "ctxOpen" => Some("open"),
        "ctxOpenFolder" => Some("openFolder"),
        "ctxRedownload" => Some("retry"),
        "ctxResume" => Some("resume"),
        "ctxStop" => Some("pause"),
        _ => None,
    }
}

/// `bridge-real.js::addFlow` Save-As split (lines 681–686): trim, strip
/// trailing `/`+`\`, split on either separator, last segment becomes
/// `fileName`, the rest (joined back with `\`) becomes `folder`.
pub fn save_as_split(value: &str) -> (Option<String>, Option<String>) {
    let v = js_trim(value);
    let v = v.trim_end_matches(['\\', '/']);
    if v.is_empty() {
        return (None, None);
    }
    let mut segs: Vec<&str> = v.split(['\\', '/']).collect();
    let file_name = segs.pop().unwrap_or("").to_string();
    let file_name = if file_name.is_empty() {
        None
    } else {
        Some(file_name)
    };
    let folder = if segs.is_empty() {
        None
    } else {
        Some(segs.join("\\"))
    };
    (file_name, folder)
}

/// `bridge-real.js::addFlow` per-download speed limit decision (lines 692–701):
/// a valid positive MB value → `Math.round(mb * MB)`; otherwise the engine's
/// global `speed_limit_kbps * 1024` when positive; otherwise the UI refuses
/// (`None`). `None` for `mb_input` models `parseFloat` yielding NaN.
pub fn per_item_limit_bps(mb_input: Option<f64>, global_kbps: f64) -> Option<u64> {
    if let Some(mb) = mb_input {
        if !mb.is_nan() && mb > 0.0 {
            return Some(js_round(mb * JS_MB) as u64);
        }
    }
    if global_kbps > 0.0 {
        Some((global_kbps * 1024.0) as u64)
    } else {
        None
    }
}

// ============================ probe rendering (bridge-real.js) ============================

/// `bridge-real.js::probePageLinks` per-link row number (line 466):
/// `(r.length!=null ? fmtSize(+r.length) : "size ?") + " · HTTP " + r.status + " · " + r.latency_ms + " ms"`.
pub fn probe_row_num(length: Option<f64>, status: u32, latency_ms: f64) -> String {
    let size = match length {
        Some(l) => fmt_size_bridge(l),
        None => "size ?".to_string(),
    };
    format!(
        "{} · HTTP {} · {} ms",
        size,
        status,
        js_num_string(latency_ms)
    )
}

/// `bridge-real.js::probePageLinks` per-link row title (line 467):
/// `accept_ranges ? "resumable" : "no range support"` + `" · "` + `content_type || "type ?"`.
pub fn probe_row_title(accept_ranges: bool, content_type: Option<&str>) -> String {
    let range = if accept_ranges {
        "resumable"
    } else {
        "no range support"
    };
    let ct = match content_type {
        Some(ct) if !ct.is_empty() => ct.to_string(),
        _ => "type ?".to_string(),
    };
    format!("{} · {}", range, ct)
}

/// `bridge-real.js::probePageLinks` URL collection (lines 451–454): keep
/// `/^https?:/i` matches only, de-duplicated in first-seen order.
pub fn collect_probe_urls(candidates: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    for c in candidates {
        if is_http_scheme_loose(c) && !out.iter().any(|u: &String| u == c) {
            out.push(c.to_string());
        }
    }
    out
}

// ============================ drops / toasts / scheduler (bridge-real.js) ============================

/// `bridge-real.js::handleLinkDrop` routing (lines 1600–1607): a kept line is
/// either a magnet (`torrentAdd{uri}`) or a strict http(s) URL (`add{url,autoStart:false}`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropRoute {
    /// `rpc("torrentAdd", { uri })`.
    Magnet,
    /// `rpc("add", { url, autoStart:false })`.
    Url,
}

pub fn drop_route(line: &str) -> Option<DropRoute> {
    if line.to_lowercase().starts_with("magnet:") {
        Some(DropRoute::Magnet)
    } else if is_http_url_strict(line) {
        Some(DropRoute::Url)
    } else {
        None
    }
}

/// `bridge-real.js::classifyToast` (lines 929–938): the first matching bucket
/// decides which honest message replaces a fake toast. The `prototype 🙂` test
/// is case-sensitive in the JS source; every other regex carries `/i`.
pub fn classify_toast(text: &str) -> &'static str {
    if text.contains("prototype 🙂") {
        return "keep";
    }
    let t = text.to_lowercase();
    if t.contains("torrent")
        || t.contains("dht")
        || t.contains("magnet")
        || t.contains("tag picker")
    {
        return "torrent";
    }
    const NATIVE: [&str; 12] = [
        "save-as",
        "folder picker",
        "browse for folder",
        "disk cleanup",
        "choose folder",
        "restarting from byte",
        "keep partial",
        "new tab",
        "new window",
        "incognito",
        "save link as",
        "devtools",
    ];
    if NATIVE.iter().any(|n| t.contains(n)) {
        return "native";
    }
    if t.contains("a72_") || t.contains("pack") || t.contains("italiano") {
        return "packs";
    }
    const YTDLP: [&str; 5] = [
        "subtitles",
        "audio streams",
        "quality menu",
        "clip mode",
        "queued 1080p",
    ];
    if YTDLP.iter().any(|n| t.contains(n)) {
        return "ytdlp";
    }
    const ENGINE_WRITE: [&str; 5] = [
        "category",
        "settings reset",
        "staging",
        "bridge token",
        "queue",
    ];
    if ENGINE_WRITE.iter().any(|n| t.contains(n)) {
        return "engine-write";
    }
    "generic"
}

/// `bridge-real.js::msg` honest-message catalog key decision (line 62):
/// known key → itself, unknown → "generic" (the AR/EN selection is `isAr()`
/// DOM state and stays JS-only).
pub fn msg_kind(key: &str) -> &'static str {
    match key {
        "torrent" => "torrent",
        "ytdlp" => "ytdlp",
        "scheduler" => "scheduler",
        "settings" => "settings",
        "feedback" => "feedback",
        "native" => "native",
        "packs" => "packs",
        "engine-write" => "engine-write",
        "bridge" => "bridge",
        "offline" => "offline",
        _ => "generic",
    }
}

/// `bridge-real.js::schedulerDayIndices` (lines 1353–1357): the selected day
/// chips, or every day (0..=6) when none is selected (the engine validates 0..=6).
pub fn scheduler_days_or_all(selected: &[usize]) -> Vec<usize> {
    if selected.is_empty() {
        vec![0, 1, 2, 3, 4, 5, 6]
    } else {
        selected.to_vec()
    }
}

/// `bridge-real.js::schedulerConfigFromDialog` (lines 1358–1363): the exact
/// `schedulerSet` config shape — one window with `start_hm`/`end_hm`
/// (empty/absent input values fall back to "23:00"/"07:30"), the day list, and
/// `speed_limit_kbps: 0`.
pub fn scheduler_config(start: Option<&str>, end: Option<&str>, days: &[usize]) -> JsVal {
    let start_hm = start.filter(|s| !s.is_empty()).unwrap_or("23:00");
    let end_hm = end.filter(|s| !s.is_empty()).unwrap_or("07:30");
    jobj(vec![(
        "windows",
        JsVal::Arr(vec![jobj(vec![
            ("start_hm", jstr(start_hm)),
            ("end_hm", jstr(end_hm)),
            (
                "days",
                JsVal::Arr(
                    scheduler_days_or_all(days)
                        .into_iter()
                        .map(|d| JsVal::Num(d as f64))
                        .collect(),
                ),
            ),
            ("speed_limit_kbps", JsVal::Num(0.0)),
        ])]),
    )])
}

/// `bridge-real.js::paintStats` uptime row (lines 1744–1748):
/// `run = max(0, seconds)`; `h? h+":" : ""` + zero-padded `mm:ss`, floored.
pub fn fmt_uptime(seconds: f64) -> String {
    let run = seconds.max(0.0);
    let hh = (run / 3600.0).floor();
    let mm = ((run % 3600.0) / 60.0).floor();
    let ss = (run % 60.0).floor();
    let head = if hh > 0.0 {
        format!("{}:", js_num_string(hh))
    } else {
        String::new()
    };
    format!(
        "{}{}:{}",
        head,
        pad2(&js_num_string(mm)),
        pad2(&js_num_string(ss))
    )
}

// ============================ app.js settings/language decisions ============================

/// `app.js::switchSet` settings-page subtitle map (line 396); unknown page → "".
pub fn settings_subtitle(page: &str) -> &'static str {
    match page {
        "general" => "General — startup, tray, clipboard",
        "connection" => "Connection — concurrency, proxy, headers",
        "downloads" => "Downloads — integrity, staging, disk checks",
        "categories" => "Categories — folders and extensions",
        "queues" => "Queues & scheduler — defaults",
        "browser" => "Browser integration — Connector 2.5",
        "language" => "Language — 8 packs · live switch · RTL",
        "appearance" => "Appearance — themes · mini-monitor · RTL",
        "security" => "Security & tools — DPAPI · video engine",
        _ => "",
    }
}

/// `app.js::LANGS` (lines 549–554) → `applyLanguage` dir decision (line 573):
/// known code → `Some(is_rtl)` (only Arabic is RTL), unknown → `None` (JS: `if(!conf) return`).
pub fn lang_is_rtl(code: &str) -> Option<bool> {
    match code {
        "en" | "fr" | "es" | "de" | "pt" | "tr" | "ru" => Some(false),
        "ar" => Some(true),
        _ => None,
    }
}

/// `app.js::updNewer` (lines 481–486): parse `tag`/`cur` (trim, strip one
/// leading `v`/`V`, keep `[0-9.]`, split, drop empties, map to numbers) and
/// compare numerically to the longer length with `a[i] || 0`; no numeric parts
/// in `tag` → `false`.
pub fn upd_newer(tag: &str, cur: &str) -> bool {
    let a = version_parts(tag);
    let b = version_parts(cur);
    if a.is_empty() {
        return false;
    }
    for i in 0..a.len().max(b.len()) {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return x > y;
        }
    }
    false
}

fn version_parts(s: &str) -> Vec<u64> {
    let t = js_trim(s);
    let t = t
        .strip_prefix('v')
        .or_else(|| t.strip_prefix('V'))
        .unwrap_or(t);
    let filtered: String = t
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    filtered
        .split('.')
        .filter(|p| !p.is_empty())
        .filter_map(|p| p.parse::<u64>().ok()) // JS Number() would float-huge values; the domain is release tags
        .collect()
}

/// `app.js::UPD` display-version formatting per component (lines 477–479):
/// app → `v`+tag, yt-dlp → `stable@`+tag, ffmpeg → tag as-is.
pub fn upd_pretty(kind: &str, tag: &str) -> Option<String> {
    match kind {
        "app" => Some(format!("v{}", tag)),
        "ytdlp" => Some(format!("stable@{}", tag)),
        "ffmpeg" => Some(tag.to_string()),
        _ => None,
    }
}

// ============================ cadence constants ============================

/// Polling/interval constants, pinned byte-for-byte against the shipped JS by
/// the `cadence_constants_match_shipped_bytes` test (see `tests.rs`).
pub mod parity_cadence {
    /// `app.js` line 1124: `setInterval(tick, 800)`.
    pub const TICK_INTERVAL_MS: u64 = 800;
    /// `bridge-real.js` line 130: `POLL_MS = 800` (state poll cadence).
    pub const STATE_POLL_MS: u64 = 800;
    /// `app.js` line 167 / `bridge-real.js` line 130: `HIST_MAX = 120`.
    pub const HIST_MAX: usize = 120;
    /// `app.js` lines 245–246 / `bridge-real.js` line 323: `hist.slice(-60)`.
    pub const GRAPH_WINDOW: usize = 60;
    /// `app.js` line 458: probe result reveal delay.
    pub const PROBE_RESULT_DELAY_MS: u64 = 1400;
    /// `app.js` line 431: toast lifetime.
    pub const TOAST_LIFETIME_MS: u64 = 3200;
    /// `app.js` line 431: toast fade-out delay.
    pub const TOAST_OUT_MS: u64 = 300;
    /// `bridge-real.js` line 72: bridge toast lifetime.
    pub const BRIDGE_TOAST_LIFETIME_MS: u64 = 4200;
    /// `bridge-real.js` line 72: bridge toast fade-out delay.
    pub const BRIDGE_TOAST_OUT_MS: u64 = 300;
    /// `bridge-real.js` line 1761: stats dialog poll interval.
    pub const STATS_POLL_MS: u64 = 2000;
    /// `bridge-real.js` line 168: `dt > 0.25` gate for speed estimation (seconds).
    pub const SPEED_CALC_MIN_DT_S: f64 = 0.25;
    /// `bridge-real.js` line 168: `if (speed<1) speed=0` floor (B/s).
    pub const SPEED_FLOOR_BPS: f64 = 1.0;
    /// `app.js` line 206: the real simulation speed cap (`25*MB`).
    pub const DEMO_SPEED_CAP_MBPS: f64 = 25.0;
    /// `app.js` line 195: screenshot mode slows the fake progress (`?shot=1`).
    pub const SIM_SCALE_SHOT: f64 = 0.22;
    /// `app.js` line 214: `it.done += it.speed*0.64*SIM_SCALE` — the demo
    /// progress-rate factor.
    pub const DONE_RATE_FACTOR: f64 = 0.64;
    /// `app.js` line 17 / `bridge-real.js` line 293: small progress-ring radius.
    pub const RING_RADIUS: f64 = 26.0;
    /// `app.js` line 18 / `bridge-real.js` line 356: progress-dialog ring radius.
    pub const PD_RING_RADIUS: f64 = 59.0;
    /// `app.js` line 269: minimized-pill ring dash offset denominator (81.7).
    pub const MINIMON_RING_VAL: f64 = 81.7;
    /// `app.js` line 256 / `bridge-real.js` line 366: "N of 64" connections cap.
    pub const PD_CONNS_MAX: u32 = 64;
    /// `app.js` line 287: per-connection row animation stagger (ms).
    pub const CONN_ROW_STAGGER_MS: u64 = 45;
}
