//! Ported from src/Afraim72.Core/UrlList.cs — importing and exporting lists of URLs.
//!
//! One address per line; `#` and `;` lines are comments; blank lines are skipped;
//! `[a-b]` ranges expand (zero-padded ranges keep their width, several ranges multiply
//! out in reading order); duplicates collapse to the first sighting case-insensitively;
//! the list is capped at MAX_LINKS entries. Two range shapes are refused through the
//! same recorded skip reasons as any other bad line instead of misbehaving (R4 fix
//! round, AR-24). First, a span whose item count does not fit in a `u64`
//! (`[0-18446744073709551615]`) is reported as too large: the count is computed with
//! checked arithmetic, so there is no overflow panic and no silent zero-item expansion,
//! and a size refusal names the requested range endpoints rather than a computed count
//! (past the cap a `saturating_mul` total would print u64::MAX as if it were real).
//! Second, a nested range (`f[1-[2-3]]`) is reported as "nested range not supported":
//! when an expansion would emit an address that still contains a range pattern, the
//! whole line is refused, because that address would re-expand on the next import and
//! mutate the queue. Every address the import emits is range-free, so the txt
//! export→import roundtrip is idempotent. Addresses outside the queueable schemes are
//! skipped with a recorded reason. Reading handles UTF-8 (with or without BOM) and
//! UTF-16 LE/BE (with BOM, plus a BOM-less heuristic) — the KNOWN_BUGS #1 lesson from
//! Ef2Import, applied here so a plain UTF-8 list never comes through as mojibake.
//!
//! Every import entry point (`import_txt`, `import_bytes`, `import_sourced` — the path
//! the RPC `a72listImport` rides on, browser_api.rs:893) feeds each non-comment line
//! through the same shared `collect` core that `parse_and_expand` uses, so an `[a-b]`
//! range line expands no matter which door the text enters (R4, AR-24). `export_json`
//! wraps the list in a `{"schema":"a72list","version":1}` envelope; `import_json`
//! still loads the bare pre-envelope shape.

use serde::{Deserialize, Serialize};

/// The list-size cap. The original fragment only proves it is below 5000; 1000 is the
/// chosen value for this port.
pub const MAX_LINKS: usize = 1000;

/// The JSON envelope schema tag `export_json` writes (R4, AR-24) and `import_json`
/// expects; a bare pre-envelope export is still accepted.
pub const A72LIST_SCHEMA: &str = "a72list";
/// The envelope version this crate writes and reads.
pub const A72LIST_VERSION: u32 = 1;

/// One queued address with the metadata the UI lets you attach to it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UrlListItem {
    pub url: String,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub referer: Option<String>,
}

/// A line that was skipped on import, with the reason it was skipped.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SkippedLine {
    pub line: usize,
    pub reason: String,
}

/// One queued address that remembers the 1-based source line it came from. An `[a-b]`
/// range line expands into several addresses that all share the originating line, so a
/// caller can point back at the exact input line. (R4, AR-24: kept out of `UrlListItem`
/// itself so the existing `UrlListItem { .. }` construction sites — e.g. the RPC export
/// in browser_api.rs — keep compiling unchanged.)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourcedUrl {
    pub line: usize,
    pub url: String,
}

/// A whole imported list: the addresses plus everything that was skipped and why.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UrlList {
    pub items: Vec<UrlListItem>,
    #[serde(default)]
    pub errors: Vec<SkippedLine>,
}

/// The schemes the import path is willing to queue. C# `Uri.TryCreate` accepts ed2k
/// addresses, which the `url` crate rejects (no registered scheme handler), so the C#
/// acceptance is reproduced explicitly.
pub fn is_download_address(address: &str) -> bool {
    let lower = address.to_ascii_lowercase();
    if lower.starts_with("ed2k:") && address.len() > 5 {
        return true;
    }
    match url::Url::parse(address) {
        Ok(u) => matches!(
            u.scheme(),
            "http" | "https" | "ftp" | "ftps" | "magnet" | "ed2k"
        ),
        Err(_) => false,
    }
}

/// Imports one-URL-per-line text. Comments, blanks and skipped lines are handled per the
/// module rules; every skipped line carries its 1-based line number and the reason.
/// Range lines (`[a-b]`) expand exactly as in `parse_and_expand` — one shared core.
pub fn import_txt(text: &str) -> UrlList {
    let sourced = import_sourced(text);
    UrlList {
        items: sourced
            .items
            .into_iter()
            .map(|s| UrlListItem {
                url: s.url,
                category: None,
                referer: None,
            })
            .collect(),
        errors: sourced.errors,
    }
}

/// The `import_txt` report with every queued address carrying its originating 1-based
/// line (the same numbers the skip report uses).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourcedList {
    pub items: Vec<SourcedUrl>,
    pub errors: Vec<SkippedLine>,
}

/// Like `import_txt`, but keeps which source line produced each address — honest
/// bookkeeping for callers that report back to a user (an `[a-b]` range line expands
/// into several addresses that all share that line).
pub fn import_sourced(text: &str) -> SourcedList {
    let (items, skipped) = collect_sourced(text);
    SourcedList {
        items,
        errors: skipped
            .into_iter()
            .map(|(line, reason)| SkippedLine { line, reason })
            .collect(),
    }
}

/// Imports bytes read from a file: UTF-8/UTF-16 encodings are detected before parsing.
pub fn import_bytes(bytes: &[u8]) -> UrlList {
    import_txt(&read_text(bytes))
}

/// The R4 JSON envelope: schema tag + version, with the list fields flattened so the
/// document stays one object.
#[derive(Debug, Serialize, Deserialize)]
struct UrlListEnvelope {
    schema: String,
    version: u32,
    #[serde(flatten)]
    list: UrlList,
}

impl UrlList {
    /// Exports one URL per line. (Category and referer are kept by the JSON export; the
    /// txt format, like the C# one, carries addresses only.)
    pub fn export_txt(&self) -> String {
        let mut out = String::new();
        for item in &self.items {
            out.push_str(&item.url);
            out.push('\n');
        }
        out
    }

    /// Exports the full list (addresses, categories, referers, skip reasons) as JSON
    /// under the `a72list` envelope:
    /// `{"schema":"a72list","version":1,"items":[…],"errors":[…]}`.
    pub fn export_json(&self) -> Result<String, String> {
        let envelope = UrlListEnvelope {
            schema: A72LIST_SCHEMA.to_string(),
            version: A72LIST_VERSION,
            list: self.clone(),
        };
        serde_json::to_string_pretty(&envelope)
            .map_err(|e| format!("url list serialization failed: {e}"))
    }

    /// Imports a list saved by `export_json` (enveloped since R4) or a bare pre-R4
    /// `{"items":…,"errors":…}` export. A recognized envelope with a foreign schema or a
    /// future version is refused with the reason, not silently loaded.
    pub fn import_json(text: &str) -> Result<UrlList, String> {
        if let Ok(envelope) = serde_json::from_str::<UrlListEnvelope>(text) {
            if envelope.schema != A72LIST_SCHEMA {
                return Err(format!(
                    "url list JSON carries schema {:?}; this importer reads {:?}",
                    envelope.schema, A72LIST_SCHEMA
                ));
            }
            if envelope.version != A72LIST_VERSION {
                return Err(format!(
                    "url list JSON carries version {}; this importer reads version {}",
                    envelope.version, A72LIST_VERSION
                ));
            }
            return Ok(envelope.list);
        }
        serde_json::from_str(text).map_err(|e| format!("url list JSON was unreadable: {e}"))
    }
}

/// The flat address list (compatibility with the C# parser entry point).
pub fn parse(text: &str) -> Vec<String> {
    collect(text).0
}

/// The flat address list with the skip reasons collected into `errors` (compatibility
/// with the C# parser entry point that reports bad lines).
pub fn parse_and_expand(text: &str, errors: &mut Vec<String>) -> Vec<String> {
    let (urls, skipped) = collect(text);
    errors.extend(skipped.into_iter().map(|(_, reason)| reason));
    urls
}

/// The flat-import view of `collect_sourced` (source lines dropped).
fn collect(text: &str) -> (Vec<String>, Vec<(usize, String)>) {
    let (items, skipped) = collect_sourced(text);
    (items.into_iter().map(|s| s.url).collect(), skipped)
}

/// The shared import core: returns the queued addresses (expanded, deduplicated, capped)
/// each with its originating 1-based line, and the skipped lines with their numbers.
fn collect_sourced(text: &str) -> (Vec<SourcedUrl>, Vec<(usize, String)>) {
    let mut items: Vec<SourcedUrl> = Vec::new();
    let mut skipped: Vec<(usize, String)> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let mut capped = false;
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    for (idx, raw) in text.lines().enumerate() {
        let number = idx + 1;
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        // Control characters are rejected, not smuggled through (KNOWN_BUGS #1 lesson).
        if line.chars().any(|c| c.is_control()) {
            skipped.push((number, "the line contains control characters".to_string()));
            continue;
        }
        if !is_download_address(line) {
            skipped.push((number, format!("not a download address: {line}")));
            continue;
        }
        let expanded = match expand_line(line) {
            Ok(list) => list,
            Err(reason) => {
                skipped.push((number, reason));
                continue;
            }
        };
        for url in expanded {
            let key = url.to_ascii_lowercase();
            if seen.contains(&key) {
                continue;
            }
            if items.len() >= MAX_LINKS {
                if !capped {
                    capped = true;
                    skipped.push((
                        number,
                        format!("limit reached at {MAX_LINKS} addresses; the rest were skipped"),
                    ));
                }
                continue;
            }
            seen.push(key);
            items.push(SourcedUrl { line: number, url });
        }
    }
    (items, skipped)
}

/// Expands every `[a-b]` range in the line. Zero-padded ranges keep their width; several
/// ranges multiply out in reading order (the leftmost varies slowest). Two shapes are
/// refused through the same skip report as any other expansion failure (R4 fix round,
/// AR-24): a span whose item count cannot be represented (`[0-18446744073709551615]` —
/// checked arithmetic instead of the overflowing `hi - lo + 1`), and an expansion whose
/// output still contains a range pattern (nested ranges like `f[1-[2-3]]`, which would
/// re-expand on the next import and mutate the queue).
fn expand_line(line: &str) -> Result<Vec<String>, String> {
    let spans = range_spans(line);
    if spans.is_empty() {
        return Ok(vec![line.to_string()]);
    }
    let mut counts: Vec<u64> = Vec::with_capacity(spans.len());
    let mut total: u64 = 1;
    for (_, _, lo, hi, _) in &spans {
        if hi < lo {
            return Err(format!(
                "the range [{lo}-{hi}] runs backwards and queues nothing"
            ));
        }
        // D1 (AR-24): the old `hi - lo + 1` overflowed for [0-u64::MAX] — a panic in
        // debug builds and a silent zero-item expansion with no skip reason in release.
        // Checked arithmetic refuses the line honestly, identically in both profiles.
        let count = hi
            .checked_sub(*lo)
            .and_then(|span| span.checked_add(1))
            .ok_or_else(|| {
                format!("the range [{lo}-{hi}] span is too large to expand and queues nothing")
            })?;
        counts.push(count);
        total = total.saturating_mul(count);
    }
    if total > MAX_LINKS as u64 {
        // The refusal names the requested endpoints and never a computed count: past
        // the cap the total can saturate, and printing it would show u64::MAX
        // (18446744073709551615) as if it were a real expansion count (D1, AR-24).
        let rendered: Vec<String> = spans
            .iter()
            .map(|(_, _, lo, hi, _)| format!("[{lo}-{hi}]"))
            .collect();
        return Err(format!(
            "the ranges {} expand past max {} addresses; nothing was queued",
            rendered.join(" x "),
            MAX_LINKS
        ));
    }
    // Strides so the leftmost range varies slowest (reading order).
    let mut strides = vec![1u64; counts.len()];
    let mut acc = 1u64;
    for g in (0..counts.len()).rev() {
        strides[g] = acc;
        acc = acc.saturating_mul(counts[g]);
    }
    let mut out = Vec::with_capacity(total as usize);
    for n in 0..total {
        let mut built = String::with_capacity(line.len());
        let mut cursor = 0usize;
        for (g, (open, close, lo, _, width)) in spans.iter().enumerate() {
            built.push_str(&line[cursor..*open]);
            let value = lo + (n / strides[g]) % counts[g];
            if *width > 0 {
                built.push_str(&format!("{value:0width$}"));
            } else {
                built.push_str(&value.to_string());
            }
            cursor = *close + 1;
        }
        built.push_str(&line[cursor..]);
        // D2 (AR-24): an expanded address that still contains a range pattern (nested
        // ranges: f[1-[2-3]] → f[1-2], f[1-3]) would re-expand on the next import, so
        // export→import mutated the queue (2→4→3). Refusing the whole line keeps every
        // emitted address range-free and the txt export→import roundtrip idempotent.
        if !range_spans(&built).is_empty() {
            return Err(format!(
                "nested range not supported: {built} still contains a range pattern"
            ));
        }
        out.push(built);
    }
    Ok(out)
}

/// Every `[lo-hi]` numeric span in `s`, in reading order: (open byte, close byte, lo,
/// hi, width) — the same recognition `expand_line` substitutes, and the D2 test for
/// whether an expanded address still carries a range. Brackets that cannot parse as a
/// numeric range (percent-encoded, a bound beyond u64, non-numeric) are not spans and
/// stay literal.
fn range_spans(s: &str) -> Vec<(usize, usize, u64, u64, usize)> {
    let bytes = s.as_bytes();
    let mut spans: Vec<(usize, usize, u64, u64, usize)> = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'[' {
            if let Some(close) = bytes[i + 1..]
                .iter()
                .position(|&b| b == b']')
                .map(|p| p + i + 1)
            {
                if let Some((lo, hi, width)) = parse_range(s[i + 1..close].trim()) {
                    spans.push((i, close, lo, hi, width));
                    i = close + 1;
                    continue;
                }
            }
        }
        i += 1;
    }
    spans
}

/// `[lo-hi]` numeric content only; the width is kept when either bound is zero-padded.
fn parse_range(content: &str) -> Option<(u64, u64, usize)> {
    let (a, b) = content.split_once('-')?;
    let a = a.trim();
    let b = b.trim();
    if a.is_empty() || b.is_empty() {
        return None;
    }
    if !a.chars().all(|c| c.is_ascii_digit()) || !b.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let lo: u64 = a.parse().ok()?;
    let hi: u64 = b.parse().ok()?;
    let width = if a.starts_with('0') || b.starts_with('0') {
        a.len().max(b.len())
    } else {
        0
    };
    Some((lo, hi, width))
}

/// Decodes file bytes to text: UTF-8 (BOM stripped), UTF-16 LE/BE (BOM detected), and a
/// BOM-less UTF-16 heuristic (every second byte is NUL), like the C# reader aimed for.
pub fn read_text(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(&bytes[3..]).into_owned();
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        return decode_utf16(&bytes[2..], false);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        return decode_utf16(&bytes[2..], true);
    }
    if bytes.len() >= 4 && bytes.len().is_multiple_of(2) {
        let first = bytes[0];
        let second = bytes[1];
        if second == 0 && first != 0 && first.is_ascii() {
            return decode_utf16(bytes, false);
        }
        if first == 0 && second != 0 && second.is_ascii() {
            return decode_utf16(bytes, true);
        }
    }
    String::from_utf8_lossy(bytes).into_owned()
}

fn decode_utf16(bytes: &[u8], big_endian: bool) -> String {
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            if big_endian {
                u16::from_be_bytes([pair[0], pair[1]])
            } else {
                u16::from_le_bytes([pair[0], pair[1]])
            }
        })
        .collect();
    String::from_utf16_lossy(&units)
}

// ─────────────────────────────────────────────────────────────────────────────
// R5 (owner item 21): the numbered add-batch template expander.
//
// CROSS-TRIO CONTRACT — pinned verbatim (TR-F-order.md §3-د; TR-D order §P): the
// consumer is `browser_api.rs addBatch` (TR-D, R5) and it calls this EXACT
// signature. Any drift must be reported as a blocker, never fixed sideways.
// ─────────────────────────────────────────────────────────────────────────────

/// Hard cap on one batch expansion (owner item 21: ≤500 expansions, named refusal
/// beyond). Independent of MAX_LINKS, which stays the import cap.
pub const BATCH_EXPANSION_CAP: u64 = 500;

/// A zero-pad width above this would only produce giant strings, not addresses.
const MAX_PAD: usize = 64;

/// The batch options the `addBatch` RPC arm collects from the caller. `from`/`to`
/// bound the sequence (inclusive), `step` strides it, `pad` zero-pads the number
/// tokens (`pad > 0` ⇒ width `pad`, `0` ⇒ unpadded). Pinned shape — do not drift.
#[derive(Debug, Clone, serde::Serialize)]
pub struct BatchOpts {
    pub from: u64,
    pub to: u64,
    pub step: u64,
    pub pad: usize,
}

/// One placeholder site found in the template.
#[derive(Debug, Clone, Copy, PartialEq)]
enum BatchToken {
    /// `*` or `{n}` — the number, zero-padded to the given width when > 0.
    Number(usize),
    /// `{a}` — bijective base-26 letters: 1→a … 26→z, 27→aa … (so `{a}` and `{n}`
    /// align in mixed templates: ep{a}_p{n} with from=1 gives ep a_p1, b_p2, c_p3).
    Letter,
}

/// Expands a numbered batch template into concrete addresses.
///
/// Tokens: `*` and `{n}` render the sequence number (zero-padded to `opts.pad`
/// when `pad > 0`; `{n:W}` pads THAT token to width W inline), `{a}` renders it
/// as letters (1=a, 26=z, 27=aa). Several tokens may combine in one template
/// (`ep{a}_p{n}.mp4`).
///
/// STEP (D-4, fix round): the striding comes ONLY from `opts.step` — there is
/// NO `+<digits>` template suffix. The challenger proved the suffix silently
/// mangled URLs that legitimately carry a literal `+N` in their query strings
/// (a `+` in a query is a form-encoded space): `v=a+2` was swallowed and
/// stepped by 2 with no error. Every `+` in the template is literal data now,
/// and the `addBatch` reply must echo the resolved step (see
/// [`resolved_batch_step`]) so the striding is always visible, never silent.
///
/// Refusals (named, nothing queued): `bad step` (opts.step 0), `the batch runs
/// backwards and queues nothing` (to < from — the same wording family as the
/// `[a-b]` range refusals), `batch expansion cap 500 exceeded` past 500
/// expansions, `no placeholder in template`, unknown/unclosed placeholders,
/// pad widths over 64. All arithmetic is checked (the D1/AR-24 rule) — no
/// overflow panic, no silent wraparound.
pub fn expand_batch(template: &str, opts: &BatchOpts) -> Result<Vec<String>, String> {
    // the template is used verbatim — every `+` is data (D-4: the `+<digits>`
    // suffix feature was removed as contract drift; step rides opts.step only)
    let body = template;
    let step = opts.step;
    if step == 0 {
        return Err("bad step".into());
    }
    if opts.pad > MAX_PAD {
        return Err(format!("batch pad {} must be at most {MAX_PAD}", opts.pad));
    }
    if opts.to < opts.from {
        return Err("the batch runs backwards and queues nothing".into());
    }
    // 2) the cap, checked: ((to - from) / step) + 1 — a full u64 span with a big
    //    step is legal, a full span with step 1 overflows the +1 (D1 rule)
    let stride = (opts.to - opts.from) / step;
    let count = stride
        .checked_add(1)
        .ok_or_else(|| "batch expansion cap 500 exceeded".to_string())?;
    if count > BATCH_EXPANSION_CAP {
        return Err("batch expansion cap 500 exceeded".into());
    }
    // 3) token scan: every `{…}` and bare `*` is a placeholder; anything else is
    //    literal. A template with no placeholder queues nothing (it would just
    //    add the SAME url count times).
    let mut tokens: Vec<(usize, usize, BatchToken)> = Vec::new(); // (start, end_excl, token)
    let bytes = body.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'*' => {
                tokens.push((i, i + 1, BatchToken::Number(opts.pad)));
                i += 1;
            }
            b'{' => {
                let Some(close_rel) = bytes[i + 1..].iter().position(|&b| b == b'}') else {
                    return Err("the batch template has an unclosed '{'".into());
                };
                let close = i + 1 + close_rel;
                let content = &body[i + 1..close];
                let token = match content {
                    "n" => BatchToken::Number(opts.pad),
                    "a" => BatchToken::Letter,
                    pad_form if pad_form.starts_with("n:") => {
                        let w = &pad_form[2..];
                        if w.is_empty() || !w.chars().all(|c| c.is_ascii_digit()) || w.len() > 3 {
                            return Err(format!(
                                "unknown placeholder {{{content}}} in the batch template"
                            ));
                        }
                        let width: usize = w
                            .parse()
                            .map_err(|_| format!("batch pad {w} in {{{content}}} is too large"))?;
                        if width > MAX_PAD {
                            return Err(format!("batch pad {width} must be at most {MAX_PAD}"));
                        }
                        BatchToken::Number(width)
                    }
                    other => {
                        return Err(format!(
                            "unknown placeholder {{{other}}} in the batch template"
                        ))
                    }
                };
                tokens.push((i, close + 1, token));
                i = close + 1;
            }
            _ => i += 1,
        }
    }
    if tokens.is_empty() {
        return Err("no placeholder in template".into());
    }
    // 4) the letter token cannot start at 0 (bijective base-26 has no zero) —
    //    refuse before anything is produced
    if tokens.iter().any(|(_, _, t)| *t == BatchToken::Letter) && opts.from == 0 {
        return Err("the letter token {a} starts at 1 (a); from 0 has no first letter".into());
    }
    // 5) expand — the value is from + i*step; checked per the D1 rule even though
    //    the bounds above already prove it fits
    let mut out = Vec::with_capacity(count as usize);
    for idx in 0..count {
        let value = opts
            .from
            .checked_add(
                idx.checked_mul(step)
                    .ok_or_else(|| "batch sequence overflowed while expanding".to_string())?,
            )
            .ok_or_else(|| "batch sequence overflowed while expanding".to_string())?;
        let mut built = String::with_capacity(body.len() + 16);
        let mut cursor = 0usize;
        for (start, end, token) in &tokens {
            built.push_str(&body[cursor..*start]);
            match token {
                BatchToken::Number(width) => {
                    if *width > 0 {
                        built.push_str(&format!("{value:0width$}", width = *width));
                    } else {
                        built.push_str(&value.to_string());
                    }
                }
                BatchToken::Letter => built.push_str(&letter_sequence(value)),
            }
            cursor = *end;
        }
        built.push_str(&body[cursor..]);
        out.push(built);
    }
    Ok(out)
}

/// Bijective base-26 letters: 1→a, 2→b, … 26→z, 27→aa, 28→ab, 702→zz, 703→aaa.
fn letter_sequence(mut v: u64) -> String {
    let mut out = Vec::new();
    while v > 0 {
        let rem = ((v - 1) % 26) as u8;
        out.push((b'a' + rem) as char);
        v = (v - 1) / 26;
    }
    out.into_iter().rev().collect()
}

/// The step the caller must ECHO in the addBatch reply (D-4: the striding that
/// will actually run is visible in the reply, never silent). With the
/// `+<digits>` template suffix removed, the resolved step IS `opts.step` —
/// validated exactly like [`expand_batch`]'s head so the echo never contradicts
/// the expansion (TR-D consumer: the browser_api.rs addBatch reply arm).
pub fn resolved_batch_step(opts: &BatchOpts) -> Result<u64, String> {
    if opts.step == 0 {
        return Err("bad step".into());
    }
    if opts.to < opts.from {
        return Err("the batch runs backwards and queues nothing".into());
    }
    Ok(opts.step)
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── UrlListTests, ported by name ─────────────────────────────────────────

    fn list_path(tag: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "afraim72-urllist-{}-{tag}.txt",
            uuid::Uuid::new_v4()
        ))
    }

    #[test]
    fn one_address_per_line_with_blanks_crlf_and_comments_ignored() {
        let text = "\u{FEFF}# exported from somewhere\r\nhttps://host/a.zip\r\n\r\n  http://host/b.iso  \r\n; not this one\r\n";
        let list = parse(text);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0], "https://host/a.zip");
        assert_eq!(list[1], "http://host/b.iso");
    }

    #[test]
    fn duplicates_are_removed_in_first_seen_order() {
        let list = parse("https://host/a.zip\nHTTPS://HOST/A.ZIP\nhttps://host/b.zip\n");
        assert_eq!(list, vec!["https://host/a.zip", "https://host/b.zip"]);
    }

    #[test]
    fn a_zero_padded_range_keeps_its_width() {
        let list = parse("https://host/img[001-003].jpg");
        assert_eq!(
            list,
            vec![
                "https://host/img001.jpg",
                "https://host/img002.jpg",
                "https://host/img003.jpg"
            ]
        );
    }

    #[test]
    fn an_unpadded_range_stays_bare_across_a_digit_boundary() {
        let list = parse("http://host/part[9-11].bin");
        assert_eq!(
            list,
            vec![
                "http://host/part9.bin",
                "http://host/part10.bin",
                "http://host/part11.bin"
            ]
        );
    }

    #[test]
    fn two_ranges_multiply_out_in_reading_order() {
        let list = parse("ftp://host/s[1-2]/f[3-4].dat");
        assert_eq!(
            list,
            vec![
                "ftp://host/s1/f3.dat",
                "ftp://host/s1/f4.dat",
                "ftp://host/s2/f3.dat",
                "ftp://host/s2/f4.dat"
            ]
        );
    }

    #[test]
    fn a_backwards_range_is_reported_and_queues_nothing() {
        let mut errors = Vec::new();
        let list = parse_and_expand(
            "https://host/f[5-1].zip\nhttps://host/ok.zip\n",
            &mut errors,
        );
        assert_eq!(list, vec!["https://host/ok.zip"]);
        assert_eq!(errors.len(), 1);
        assert!(errors[0].contains("runs backwards"), "{}", errors[0]);
    }

    #[test]
    fn an_oversized_range_is_reported_with_the_limit() {
        let mut errors = Vec::new();
        let list = parse_and_expand("https://host/f[1-5000].zip", &mut errors);
        assert!(list.is_empty());
        assert_eq!(errors.len(), 1);
        assert!(
            errors[0].contains(&format!("max {}", MAX_LINKS)),
            "{}",
            errors[0]
        );
    }

    #[test]
    fn a_list_beyond_the_cap_is_cut_and_says_so() {
        let mut text = String::new();
        for i in 0..=MAX_LINKS {
            text.push_str(&format!("https://host/file{i}.zip\n"));
        }
        let mut errors = Vec::new();
        let list = parse_and_expand(&text, &mut errors);
        assert_eq!(list.len(), MAX_LINKS);
        assert!(
            errors.iter().any(|e| e.contains("limit reached")),
            "{errors:?}"
        );
    }

    #[test]
    fn a_line_that_is_not_a_download_address_is_reported_not_queued() {
        let mut errors = Vec::new();
        let list = parse_and_expand(
            "C:\\Users\\me\\file.zip\njavascript:alert(1)\nhttps://host/ok.zip\n",
            &mut errors,
        );
        assert_eq!(list, vec!["https://host/ok.zip"]);
        assert_eq!(errors.len(), 2);
        assert!(errors.iter().all(|e| e.contains("not a download address")));
    }

    #[test]
    fn a_utf16_list_with_a_bom_is_read_as_text() {
        let path = list_path("utf16-bom");
        let text = "# قائمة\r\nhttps://host/a.zip\r\nhttps://host/b.zip\r\n";
        let mut bytes = vec![0xFF, 0xFE];
        bytes.extend(text.encode_utf16().flat_map(|u| u.to_le_bytes()));
        std::fs::write(&path, &bytes).unwrap();
        let list = parse(&read_text(&std::fs::read(&path).unwrap()));
        assert_eq!(list, vec!["https://host/a.zip", "https://host/b.zip"]);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_utf16_list_saved_without_a_bom_is_still_read_not_mojibake() {
        let path = list_path("utf16-nobom");
        let bytes: Vec<u8> = "https://host/one.zip\r\nhttps://host/two.zip\r\n"
            .encode_utf16()
            .flat_map(|u| u.to_le_bytes())
            .collect();
        std::fs::write(&path, &bytes).unwrap();
        let list = parse(&read_text(&std::fs::read(&path).unwrap()));
        assert_eq!(list, vec!["https://host/one.zip", "https://host/two.zip"]);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_utf8_list_with_arabic_comments_is_read_as_utf8() {
        let path = list_path("utf8-arabic");
        std::fs::write(&path, "# قائمة عربية\nhttps://host/a.zip\n").unwrap();
        let list = parse(&read_text(&std::fs::read(&path).unwrap()));
        assert_eq!(list, vec!["https://host/a.zip"]);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_magnet_link_and_a_star_are_passed_through_untouched() {
        let magnet = "magnet:?xt=urn:btih:abcdef0123456789abcdef0123456789abcdef01";
        let list = parse(&format!("{magnet}\nhttps://host/report*2026.pdf\n"));
        assert_eq!(list, vec![magnet, "https://host/report*2026.pdf"]);
    }

    #[test]
    fn reads_utf8_bom_utf16_le_and_utf16_without_bom() {
        let u8bom = b"\xEF\xBB\xBFhttps://a/1.jpg";
        assert_eq!(read_text(u8bom), "https://a/1.jpg");
        let le: Vec<u8> = "https://a/2.jpg"
            .encode_utf16()
            .flat_map(|u| u.to_le_bytes())
            .collect();
        let mut with_bom = vec![0xFF, 0xFE];
        with_bom.extend_from_slice(&le);
        assert_eq!(read_text(&with_bom), "https://a/2.jpg");
        assert_eq!(read_text(&le), "https://a/2.jpg");
        assert!(!is_download_address("C:\\a.txt"));
    }

    // ── Import/export surface (the KNOWN_BUGS #1 lessons applied) ───────────

    #[test]
    fn utf8_without_a_bom_imports_urls() {
        // The Ef2Import bug must not repeat here: plain UTF-8 text imports every URL.
        let list = import_txt("https://host/one.zip\nhttps://host/two.zip\n");
        assert_eq!(list.items.len(), 2);
        assert_eq!(list.items[0].url, "https://host/one.zip");
        assert!(list.errors.is_empty());
    }

    #[test]
    fn a_line_with_control_characters_is_rejected_with_a_recorded_reason() {
        let list = import_txt("https://host/ok.zip\nhttps://host/b\u{0}ad.zip\n");
        assert_eq!(list.items.len(), 1);
        assert_eq!(list.items[0].url, "https://host/ok.zip");
        assert_eq!(list.errors.len(), 1);
        assert_eq!(list.errors[0].line, 2);
        assert!(list.errors[0].reason.contains("control characters"));
    }

    #[test]
    fn ftps_is_a_download_address() {
        assert!(is_download_address("ftps://host/f.bin"));
        assert!(is_download_address("ftp://host/f.bin"));
        assert!(is_download_address("magnet:?xt=urn:btih:abcd"));
    }

    #[test]
    fn txt_export_and_reimport_keep_the_urls() {
        let list = import_txt("https://host/a.zip\nftp://host/b.bin\nftps://host/c.bin\n");
        let exported = list.export_txt();
        assert_eq!(
            exported,
            "https://host/a.zip\nftp://host/b.bin\nftps://host/c.bin\n"
        );
        let back = import_txt(&exported);
        assert_eq!(back.items, list.items);
    }

    #[test]
    fn json_roundtrip_keeps_category_and_referer() {
        let list = UrlList {
            items: vec![
                UrlListItem {
                    url: "https://host/a.zip".into(),
                    category: Some("Video".into()),
                    referer: Some("https://host/".into()),
                },
                UrlListItem {
                    url: "ftp://host/b.bin".into(),
                    category: None,
                    referer: None,
                },
            ],
            errors: Vec::new(),
        };
        let json = list.export_json().unwrap();
        let back = UrlList::import_json(&json).unwrap();
        assert_eq!(back.items, list.items);
        assert_eq!(back.items[0].category.as_deref(), Some("Video"));
        assert_eq!(back.items[0].referer.as_deref(), Some("https://host/"));
        assert_eq!(back.items[1].category, None);
    }

    // ── R4 (AR-24): range expansion proven through the actual import entry points ──

    #[test]
    fn import_txt_expands_a_zero_padded_range() {
        // The exact syntax the owner named — the existing `[a-b]` form, zero-padded.
        let list = import_txt("# batch\nhttp://h/f[001-003].zip\n");
        let urls: Vec<&str> = list.items.iter().map(|i| i.url.as_str()).collect();
        assert_eq!(
            urls,
            vec![
                "http://h/f001.zip",
                "http://h/f002.zip",
                "http://h/f003.zip"
            ]
        );
        assert!(list.errors.is_empty());
    }

    #[test]
    fn import_txt_and_parse_and_expand_agree_line_for_line() {
        let text = "http://h/f[001-003].zip\nftp://host/s[1-2]/f[3-4].dat\nhttps://host/ok.zip\n";
        let flat: Vec<String> = import_txt(text).items.into_iter().map(|i| i.url).collect();
        assert_eq!(flat, parse(text));
        assert_eq!(flat.len(), 8);
    }

    #[test]
    fn mixed_lines_keep_line_numbers_and_reasons_through_import() {
        let list = import_txt(
            "https://host/ok.zip\nC:\\bad.zip\nhttps://host/f[5-1].zip\njavascript:alert(1)\n",
        );
        assert_eq!(list.items.len(), 1);
        let expected = [
            (2usize, "not a download address"),
            (3, "runs backwards"),
            (4, "not a download address"),
        ];
        assert_eq!(list.errors.len(), expected.len(), "{:?}", list.errors);
        for (err, (line, hint)) in list.errors.iter().zip(expected) {
            assert_eq!(err.line, line, "{:?}", list.errors);
            assert!(err.reason.contains(hint), "{}", err.reason);
        }
    }

    #[test]
    fn an_oversized_range_through_import_txt_reports_the_cap_honestly() {
        let list = import_txt("https://host/f[1-5000].zip\n");
        assert!(list.items.is_empty());
        assert_eq!(list.errors.len(), 1);
        assert_eq!(list.errors[0].line, 1);
        assert!(
            list.errors[0]
                .reason
                .contains(&format!("max {}", MAX_LINKS)),
            "{}",
            list.errors[0].reason
        );
    }

    #[test]
    fn a_cap_hit_mid_file_names_the_line_where_it_happened() {
        let mut text = String::new();
        for i in 0..MAX_LINKS {
            text.push_str(&format!("https://host/file{i}.zip\n"));
        }
        text.push_str("https://host/extra[1-2].zip\n");
        let list = import_txt(&text);
        assert_eq!(list.items.len(), MAX_LINKS);
        let cap = list
            .errors
            .iter()
            .find(|e| e.reason.contains("limit reached"))
            .expect("cap error recorded");
        assert_eq!(cap.line, MAX_LINKS + 1);
    }

    #[test]
    fn a_utf16_file_with_a_range_expands_through_import_bytes() {
        let text = "# batch\r\nhttps://host/f[001-002].zip\r\n";
        let mut bytes = vec![0xFF, 0xFE];
        bytes.extend(text.encode_utf16().flat_map(|u| u.to_le_bytes()));
        let list = import_bytes(&bytes);
        let urls: Vec<&str> = list.items.iter().map(|i| i.url.as_str()).collect();
        assert_eq!(urls, vec!["https://host/f001.zip", "https://host/f002.zip"]);
        assert!(list.errors.is_empty());
    }

    #[test]
    fn sourced_import_records_the_line_every_address_came_from() {
        let sourced =
            import_sourced("# batch\nhttp://h/f[001-003].zip\nhttps://host/ok.zip\nC:\\bad\n");
        assert_eq!(sourced.items.len(), 4);
        assert!(
            sourced.items[..3].iter().all(|s| s.line == 2),
            "{:?}",
            sourced.items
        );
        assert_eq!(sourced.items[3].line, 3);
        assert_eq!(sourced.errors.len(), 1);
        assert_eq!(sourced.errors[0].line, 4);
    }

    #[test]
    fn json_roundtrip_carries_the_envelope_and_still_loads_bare_files() {
        let list = import_txt("https://host/a.zip\nhttp://h/f[001-002].zip\n");
        let json = list.export_json().unwrap();
        assert!(json.contains("\"schema\": \"a72list\""), "{json}");
        assert!(json.contains("\"version\": 1"), "{json}");
        let back = UrlList::import_json(&json).unwrap();
        assert_eq!(back.items, list.items);
        assert!(back.errors.is_empty());

        // A pre-R4 export (bare items/errors, no envelope) keeps loading.
        let bare = "{\"items\":[{\"url\":\"https://host/old.zip\"}],\"errors\":[]}";
        let old = UrlList::import_json(bare).unwrap();
        assert_eq!(old.items.len(), 1);
        assert_eq!(old.items[0].url, "https://host/old.zip");
    }

    #[test]
    fn a_foreign_schema_or_future_version_is_refused_not_silently_loaded() {
        let wrong_schema = r#"{"schema":"otherlist","version":1,"items":[{"url":"https://host/a.zip"}],"errors":[]}"#;
        assert!(UrlList::import_json(wrong_schema)
            .unwrap_err()
            .contains("schema"));
        let future = r#"{"schema":"a72list","version":2,"items":[{"url":"https://host/a.zip"}],"errors":[]}"#;
        assert!(UrlList::import_json(future)
            .unwrap_err()
            .contains("version"));
    }

    #[test]
    fn a_range_free_file_imports_exactly_as_before() {
        let magnet = "magnet:?xt=urn:btih:abcdef0123456789abcdef0123456789abcdef01";
        let text = format!("# c\r\n{magnet}\r\n\r\n  https://host/a.zip  \r\nftp://host/b.bin\n");
        let list = import_txt(&text);
        let urls: Vec<String> = list.items.into_iter().map(|i| i.url).collect();
        assert_eq!(urls, parse(&text));
        assert_eq!(urls.len(), 3);
    }

    // ── R4 fix round (AR-24): D1 honest oversized-range refusals, D2 nested ranges ──

    #[test]
    fn a_full_u64_range_is_skipped_honestly_not_panicked_or_silently_dropped() {
        // D1: `hi - lo + 1` overflowed here — a panic in debug (these tests run with
        // overflow checks on) and a silent zero-item expansion with no skip reason in
        // release. The ed2k gate passes the bracketed link raw, so the line reaches
        // the same arithmetic through the a72listImport path.
        let line = "ed2k:|file|f[0-18446744073709551615].zip|5|";
        let mut errors = Vec::new();
        let list = parse_and_expand(&format!("{line}\nhttps://host/ok.zip\n"), &mut errors);
        assert_eq!(list, vec!["https://host/ok.zip"]);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].contains("span is too large"), "{}", errors[0]);

        let list = import_txt(&format!("{line}\nhttps://host/ok.zip\n"));
        let urls: Vec<&str> = list.items.iter().map(|i| i.url.as_str()).collect();
        assert_eq!(urls, vec!["https://host/ok.zip"]);
        assert_eq!(list.errors.len(), 1, "{:?}", list.errors);
        assert_eq!(list.errors[0].line, 1);
        assert!(
            list.errors[0].reason.contains("span is too large"),
            "{}",
            list.errors[0].reason
        );
    }

    #[test]
    fn a_range_counting_to_u64_max_is_refused_with_endpoints_not_a_count() {
        // D1 boundary: [0-u64::MAX-1] does not overflow (the count is exactly
        // u64::MAX), but the old refusal printed 18446744073709551615 as if it were a
        // real expansion count. Now the requested endpoints are printed instead.
        let list = import_txt("ed2k:|file|f[0-18446744073709551614].zip|5|\n");
        assert!(list.items.is_empty());
        assert_eq!(list.errors.len(), 1);
        assert_eq!(list.errors[0].line, 1);
        let reason = &list.errors[0].reason;
        assert!(reason.contains("expand past max"), "{}", reason);
        assert!(reason.contains("[0-18446744073709551614]"), "{}", reason);
        assert!(!reason.contains("18446744073709551615"), "{}", reason);
    }

    #[test]
    fn a_saturated_multi_range_refusal_names_endpoints_not_a_bogus_count() {
        // D1 (challenger attack 1b): four [1-99999] ranges saturate `saturating_mul`;
        // the old message printed the saturated 18446744073709551615 as the count.
        let line = "ed2k:|file|f[1-99999]g[1-99999]h[1-99999]i[1-99999].zip|5|";
        let list = import_txt(line);
        assert!(list.items.is_empty());
        assert_eq!(list.errors.len(), 1);
        assert_eq!(list.errors[0].line, 1);
        let reason = &list.errors[0].reason;
        assert!(reason.contains("expand past max"), "{}", reason);
        assert_eq!(reason.matches("[1-99999]").count(), 4, "{}", reason);
        assert!(!reason.contains("18446744073709551615"), "{}", reason);
    }

    #[test]
    fn a_nested_range_line_is_skipped_with_reason_and_line_number() {
        // D2: f[1-[2-3]] used to expand into f[1-2] and f[1-3] — items still carrying
        // ranges, so export→import re-expanded them and mutated the queue (2→4→3).
        let list = import_txt(
            "https://host/ok.zip\ned2k:|file|f[1-[2-3]].zip|5|\nhttps://host/also-ok.zip\n",
        );
        let urls: Vec<&str> = list.items.iter().map(|i| i.url.as_str()).collect();
        assert_eq!(
            urls,
            vec!["https://host/ok.zip", "https://host/also-ok.zip"]
        );
        assert_eq!(list.errors.len(), 1, "{:?}", list.errors);
        assert_eq!(list.errors[0].line, 2);
        assert!(
            list.errors[0].reason.contains("nested range not supported"),
            "{}",
            list.errors[0].reason
        );
    }

    #[test]
    fn brackets_that_cannot_expand_are_not_refused_as_nested() {
        // D2 no-regression: brackets that are not a numeric range pattern (a bound
        // beyond u64, percent-encoded brackets) pass through untouched as before.
        let list = import_txt(
            "ed2k:|file|f[99999999999999999999999-1].zip|5|\nhttps://host/%5B1-3%5D/x.zip\n",
        );
        assert_eq!(list.errors.len(), 0, "{:?}", list.errors);
        assert_eq!(list.items.len(), 2);
        assert_eq!(
            list.items[0].url,
            "ed2k:|file|f[99999999999999999999999-1].zip|5|"
        );
        assert_eq!(list.items[1].url, "https://host/%5B1-3%5D/x.zip");
    }

    #[test]
    fn export_then_import_roundtrip_is_idempotent_twice() {
        // D2: the emitted set is range-free, so export→import preserves it exactly —
        // twice — and no line is refused on the way back.
        let start = import_txt(
            "https://host/a.zip\nhttp://h/f[001-003].zip\ned2k:|file|f[1-[2-3]].zip|5|\nftp://host/b.bin\n",
        );
        assert_eq!(start.items.len(), 5, "{:?}", start.items); // a.zip + f001..f003 + b.bin
        assert_eq!(start.errors.len(), 1, "{:?}", start.errors); // the nested line refused

        let once = import_txt(&start.export_txt());
        assert_eq!(once.items, start.items, "first reimport changed the set");
        assert!(once.errors.is_empty(), "{:?}", once.errors);

        let twice = import_txt(&once.export_txt());
        assert_eq!(twice.items, once.items, "second reimport changed the set");
        assert!(twice.errors.is_empty(), "{:?}", twice.errors);
        assert_eq!(twice.export_txt(), start.export_txt());
    }

    // ── R5 (item 21): expand_batch — the pinned addBatch contract (TR-D R5) ──

    fn opts(from: u64, to: u64, step: u64, pad: usize) -> BatchOpts {
        BatchOpts {
            from,
            to,
            step,
            pad,
        }
    }

    #[test]
    fn expand_batch_numbers_with_star_and_n_tokens() {
        // `*` walks from..=to sequentially; `{n}` is the same number spelled out
        let star = expand_batch("https://host/file*.jpg", &opts(1, 3, 1, 0)).unwrap();
        assert_eq!(
            star,
            vec![
                "https://host/file1.jpg",
                "https://host/file2.jpg",
                "https://host/file3.jpg"
            ]
        );
        let n = expand_batch("https://host/p{n}.bin", &opts(10, 12, 1, 0)).unwrap();
        assert_eq!(
            n,
            vec![
                "https://host/p10.bin",
                "https://host/p11.bin",
                "https://host/p12.bin"
            ]
        );
        // a single-value batch (to == from) expands exactly once
        let one = expand_batch("https://host/x{n}.zip", &opts(7, 7, 1, 0)).unwrap();
        assert_eq!(one, vec!["https://host/x7.zip"]);
    }

    #[test]
    fn expand_batch_letter_token_a_walks_a_to_z_then_aa() {
        // bijective base-26: 1=a … 26=z, then it crosses to aa (the order's case)
        let out = expand_batch("ep{a}.mp4", &opts(25, 28, 1, 0)).unwrap();
        assert_eq!(out, vec!["epy.mp4", "epz.mp4", "epaa.mp4", "epab.mp4"]);
        let wide = expand_batch("f{a}", &opts(702, 703, 1, 0)).unwrap();
        assert_eq!(wide, vec!["fzz", "faaa"]);
        // from 0 has no first letter in bijective base-26 — refused, not guessed
        let err = expand_batch("f{a}", &opts(0, 2, 1, 0)).unwrap_err();
        assert!(err.contains("no first letter"), "{err}");
    }

    #[test]
    fn expand_batch_honors_step_and_zero_pad() {
        // step 2 over 1..=5 → three items; pad 3 zero-pads them
        let out = expand_batch("https://host/img*.jpg", &opts(1, 5, 2, 3)).unwrap();
        assert_eq!(
            out,
            vec![
                "https://host/img001.jpg",
                "https://host/img003.jpg",
                "https://host/img005.jpg"
            ]
        );
        // {n} honors opts.pad too
        let out = expand_batch("https://host/p{n}.bin", &opts(9, 10, 1, 4)).unwrap();
        assert_eq!(
            out,
            vec!["https://host/p0009.bin", "https://host/p0010.bin"]
        );
        // pad 0 stays bare across a digit boundary
        let out = expand_batch("https://host/p{n}.bin", &opts(9, 11, 1, 0)).unwrap();
        assert_eq!(
            out,
            vec![
                "https://host/p9.bin",
                "https://host/p10.bin",
                "https://host/p11.bin"
            ]
        );
    }

    #[test]
    fn expand_batch_refuses_past_the_500_cap_with_a_named_error() {
        // exactly 500 is allowed; 501 is refused with the pinned wording
        let ok = expand_batch("https://host/f{n}.zip", &opts(1, 500, 1, 0)).unwrap();
        assert_eq!(ok.len(), 500);
        assert_eq!(ok[0], "https://host/f1.zip");
        assert_eq!(ok[499], "https://host/f500.zip");
        let err = expand_batch("https://host/f{n}.zip", &opts(1, 501, 1, 0)).unwrap_err();
        assert_eq!(err, "batch expansion cap 500 exceeded");
        // a wide step keeps a huge span legal (checked arithmetic, no overflow)
        let ok =
            expand_batch("https://host/f{n}.zip", &opts(0, u64::MAX, u64::MAX / 4, 0)).unwrap();
        assert_eq!(ok.len(), 5);
        // a full span with step 1 overflows the +1 — the same named cap refusal
        let err = expand_batch("https://host/f{n}.zip", &opts(0, u64::MAX, 1, 0)).unwrap_err();
        assert_eq!(err, "batch expansion cap 500 exceeded");
        // the cap is checked BEFORE any expansion happens: nothing partial leaks out
        // (span 99999 / step 200 → exactly 500 — allowed; one more → refused)
        let ok = expand_batch("https://host/f*.zip", &opts(1, 100_000, 200, 0)).unwrap();
        assert_eq!(ok.len(), 500);
        let err = expand_batch("https://host/f*.zip", &opts(1, 100_001, 200, 0)).unwrap_err();
        assert_eq!(err, "batch expansion cap 500 exceeded");
    }

    #[test]
    fn expand_batch_refuses_zero_step_backwards_and_missing_placeholder() {
        // step 0 (opts.step — the only step that exists) is refused with the
        // pinned word
        assert_eq!(
            expand_batch("f{n}", &opts(1, 3, 0, 0)).unwrap_err(),
            "bad step"
        );
        // backwards batches queue nothing — the range-refusal wording family
        let err = expand_batch("https://host/f{n}.zip", &opts(5, 1, 1, 0)).unwrap_err();
        assert_eq!(err, "the batch runs backwards and queues nothing");
        // a template with no token would add the SAME url count times — refused
        let err = expand_batch("https://host/none.zip", &opts(1, 3, 1, 0)).unwrap_err();
        assert_eq!(err, "no placeholder in template");
        // unknown and unclosed placeholders are named, never smuggled through
        let err = expand_batch("https://host/f{x}.zip", &opts(1, 2, 1, 0)).unwrap_err();
        assert!(err.contains("unknown placeholder {x}"), "{err}");
        let err = expand_batch("https://host/f{n.zip", &opts(1, 2, 1, 0)).unwrap_err();
        assert!(err.contains("unclosed"), "{err}");
    }

    #[test]
    fn expand_batch_mixes_tokens_aligning_letters_and_numbers() {
        // the prompt's combined shape: {a} and {n} ride the SAME value per expansion
        let out = expand_batch("https://host/ep{a}_p{n}.mp4", &opts(1, 3, 1, 0)).unwrap();
        assert_eq!(
            out,
            vec![
                "https://host/epa_p1.mp4",
                "https://host/epb_p2.mp4",
                "https://host/epc_p3.mp4"
            ]
        );
        // repeated tokens substitute everywhere
        let out = expand_batch("s{n}/f{n}", &opts(1, 2, 1, 0)).unwrap();
        assert_eq!(out, vec!["s1/f1", "s2/f2"]);
    }

    #[test]
    fn expand_batch_step_comes_only_from_opts_and_every_plus_is_literal() {
        // D-4 closure: the `+<digits>` suffix feature is GONE (contract drift —
        // it silently rewrote URLs carrying a literal +N in the query, e.g. a
        // form-encoded space). The striding rides opts.step ONLY, and the
        // trailing +2 stays in every produced address:
        let out = expand_batch("https://host/file*.jpg+2", &opts(1, 3, 1, 0)).unwrap();
        assert_eq!(
            out,
            vec![
                "https://host/file1.jpg+2",
                "https://host/file2.jpg+2",
                "https://host/file3.jpg+2"
            ]
        );
        // the challenger's exact repro (p5-J2): the query's literal `+2`
        // survives untouched and opts.step strides — no silent mangling
        let out = expand_batch("http://x/f?ep=*&v=a+2", &opts(1, 4, 1, 0)).unwrap();
        assert_eq!(
            out,
            vec![
                "http://x/f?ep=1&v=a+2",
                "http://x/f?ep=2&v=a+2",
                "http://x/f?ep=3&v=a+2",
                "http://x/f?ep=4&v=a+2"
            ]
        );
        // stepping WITHOUT any suffix: opts.step=2 over 1..=5
        let out = expand_batch("https://host/file*.jpg", &opts(1, 5, 2, 0)).unwrap();
        assert_eq!(
            out,
            vec![
                "https://host/file1.jpg",
                "https://host/file3.jpg",
                "https://host/file5.jpg"
            ]
        );
        // a '+' that is not a digit run stays literal (unchanged behavior)
        let out = expand_batch("https://host/a+b*.jpg", &opts(1, 2, 1, 0)).unwrap();
        assert_eq!(out, vec!["https://host/a+b1.jpg", "https://host/a+b2.jpg"]);
    }

    #[test]
    fn resolved_batch_step_echoes_opts_step_and_refuses_like_expand_batch() {
        // the reply-side helper: the resolved step is opts.step, validated
        assert_eq!(resolved_batch_step(&opts(1, 5, 2, 0)).unwrap(), 2);
        assert_eq!(
            resolved_batch_step(&opts(1, 5, 0, 0)).unwrap_err(),
            "bad step"
        );
        assert_eq!(
            resolved_batch_step(&opts(5, 1, 1, 0)).unwrap_err(),
            "the batch runs backwards and queues nothing"
        );
    }

    #[test]
    fn expand_batch_inline_pad_and_pad_refusals() {
        // {n:3} pads that token to width 3, independent of opts.pad
        let out = expand_batch("https://host/p{n:3}.bin", &opts(7, 8, 1, 0)).unwrap();
        assert_eq!(out, vec!["https://host/p007.bin", "https://host/p008.bin"]);
        // mixed inline + star: the inline width overrides PER TOKEN only — `*`
        // keeps opts.pad (the order §3-د rule; the C-round F probe expected a
        // template-wide override that would make opts.pad dead — adjudicated to
        // the order's reading)
        let out = expand_batch("ep{n:5}_p*", &opts(1, 2, 1, 2)).unwrap();
        assert_eq!(out, vec!["ep00001_p01", "ep00002_p02"]);
        // an opts.pad above the sane ceiling is refused (giant strings, not addresses)
        let err = expand_batch("f{n}", &opts(1, 2, 1, 65)).unwrap_err();
        assert!(err.contains("at most 64"), "{err}");
        // an inline width above the ceiling too
        let err = expand_batch("f{n:99}", &opts(1, 2, 1, 0)).unwrap_err();
        assert!(err.contains("at most 64"), "{err}");
        // {n:abc} is an unknown placeholder, not a guess
        let err = expand_batch("f{n:abc}", &opts(1, 2, 1, 0)).unwrap_err();
        assert!(err.contains("unknown placeholder"), "{err}");
    }

    #[test]
    fn expand_batch_every_plus_shape_stays_literal_no_suffix_no_escape() {
        // D-4 no-regression: with the suffix feature removed there is no escape
        // hatch either — BOTH plus shapes are data, byte-for-byte:
        let out = expand_batch("http://x/f?ep=*&v=a++2", &opts(1, 2, 1, 0)).unwrap();
        assert_eq!(
            out,
            vec!["http://x/f?ep=1&v=a++2", "http://x/f?ep=2&v=a++2"]
        );
        let out = expand_batch("http://x/f?ep=*&v=a+2", &opts(1, 2, 1, 0)).unwrap();
        assert_eq!(out, vec!["http://x/f?ep=1&v=a+2", "http://x/f?ep=2&v=a+2"]);
    }

    #[test]
    fn expand_batch_rerun_is_idempotent() {
        // calling the expander twice with the same inputs yields the same list —
        // a re-click in the UI never mutates the queue shape
        let a = expand_batch("https://host/ep{a}_p{n}.mp4", &opts(1, 4, 1, 2)).unwrap();
        let b = expand_batch("https://host/ep{a}_p{n}.mp4", &opts(1, 4, 1, 2)).unwrap();
        assert_eq!(a, b);
        assert_eq!(a.len(), 4);
        // and the produced addresses are range-free, so a txt import accepts them
        let list = import_txt(&a.join("\n"));
        assert_eq!(list.items.len(), 4, "{:?}", list.errors);
        assert!(list.errors.is_empty());
    }
}
