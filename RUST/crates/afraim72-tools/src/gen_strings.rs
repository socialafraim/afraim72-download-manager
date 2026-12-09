//! `a72-gen-strings` — Rust port of `tools/gen_strings.py` (R10 language conversion,
//! zero behavior loss). Emits the Rust string-table module shape the former python
//! tool produced for `src/Afraim72.Core/Strings.cs` → `strings.rs`/`language_packs.rs`.
//!
//! # Line-by-line mapping (python → Rust)
//!
//! | tools/gen_strings.py | here |
//! |---|---|
//! | `print(f"en={len(en)} ar={len(ar)}", file=sys.stderr)` (L1) | the CLI prints the identical counts line to stderr after parsing (see `main`) |
//! | `rust_str(s)` = `json.dumps(s, ensure_ascii=False)` (L5) | [`rust_str`] uses `serde_json::to_string(&s)` — for a `&str` this is byte-for-byte the same escaping: double quotes, `\` escapes, control chars as `\b \t \n \f \r` or `\u00xx`, everything ≥ 0x20 (incl. all non-ASCII) kept raw |
//! | the bidi replacement list `0x200E,0x200F,0x2066..0x2069,0x202A..0x202E` (L8) | [`BIDI_CODEPOINTS`] — the exact same 11 codepoints, in the same order |
//! | `out.replace(chr(cp), "\\u{" + format(cp,"x") + "}")` (L9) | the loop in [`rust_str`]: each raw bidi control becomes the literal `\u{…}` escape so rustc's `text_direction_codepoint_in_literal` lint sees it (the C# strings carry RTL bidi controls intentionally; parity without a denied lint) |
//! | `lines = ["//! Generated from src/Afraim72.Core/Strings.cs by tools/gen_strings.py.", ""]` (L13) | [`emit_header`] — same `//! Generated from …` header line + blank line; the generator name is honestly the Rust bin (the python file is deleted by this same conversion) |
//! | `lines.append("pub static EN: &[(&str, &str)] = &[")` (L14) | [`emit_table`] — the identical table-opening line for EN and AR; the python fragment was truncated in the R10 snapshot after this line, so the entry/closing shape below is the documented reconstruction matching the committed generated files (`pub const …: &[(&str, &str)] = &[` in `crates/afraim72-core/src/strings.rs`, "gen_strings.py output shape" per `language_packs.rs`) |
//!
//! # Input grammar (documented reconstruction)
//!
//! The surviving python fragment contains no file reading/parsing (it was cut off in
//! the R10 snapshot), so the port defines its input explicitly: pair lines in either
//! C# dictionary-initializer style (`{ "key", "value" },`) or Rust tuple style
//! (`("key", "value"),`), with string values in JSON-ish quoting (so `\"`, `\\`,
//! `\n`, `\t`, `\uXXXX` escapes and RAW bidi controls are all accepted — plus the
//! generator's own `\u{…}` escapes, so a previously generated file round-trips).
//! Section membership comes from marker lines:
//! - bare `EN` / `AR` (or `EN:` / `AR:`) switch the current section, and
//! - Rust table headers (`pub static EN` / `pub const STRINGS_EN` / the AR twins)
//!   are recognized too, so a previously generated file round-trips.
//!
//! Unmarked pairs land in EN (the original source's base layer).
//!
//! # CLI (same shape as the python tool)
//!
//! ```text
//! a72-gen-strings <input…>        # one or more input files
//! ```
//! Output = the generated Rust module on stdout; the `en=… ar=…` counts go to stderr;
//! exit 0 on success, 1 on usage/IO errors.
//!
//! This port does NOT touch `crates/afraim72-core/src/strings.rs` or
//! `language_packs.rs` — they already carry the committed generated tables.

use std::io::Write as _;

/// The exact bidi-control replacement list of the python tool (L8): LRM/RLM, the four
/// isolation controls, then LRE/RLE/PDF/LRO/RLI.
pub const BIDI_CODEPOINTS: [u32; 11] = [
    0x200E, 0x200F, 0x2066, 0x2067, 0x2068, 0x2069, 0x202A, 0x202B, 0x202C, 0x202D, 0x202E,
];

/// Python `rust_str` (L4-L10): JSON-style escaping (`json.dumps(s, ensure_ascii=False)`
/// semantics, provided by `serde_json::to_string`) followed by the bidi-control
/// replacement that makes the intentional RTL controls visible to rustc's
/// `text_direction_codepoint_in_literal` lint. The result INCLUDES the surrounding
/// double quotes, exactly like `json.dumps`.
pub fn rust_str(s: &str) -> String {
    let mut out = serde_json::to_string(s).expect("String serialization cannot fail");
    for cp in BIDI_CODEPOINTS {
        let raw = char::from_u32(cp).expect("documented codepoint");
        out = out.replace(raw, &format!("\\u{{{cp:x}}}"));
    }
    out
}

/// The two string tables, in the order the module emits them (EN first, then AR).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Tables {
    pub en: Vec<(String, String)>,
    pub ar: Vec<(String, String)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Section {
    En,
    Ar,
}

/// Decodes a scanned JSON-ish quoted string (`"…"` with escapes) via serde_json —
/// the inverse of [`rust_str`]'s escaping half. Two escape dialects are accepted, so
/// the documented round-trip really works: JSON `\uXXXX` (C#-side input) AND the
/// Rust-style `\u{…}` escapes the generator itself emits (previously generated files
/// re-parse; see [`normalize_rust_unicode_escapes`]).
fn decode_json_string(raw: &str) -> Option<String> {
    serde_json::from_str(&normalize_rust_unicode_escapes(raw)).ok()
}

/// Rewrites Rust-style `\u{…}` escapes (what [`rust_str`] emits for the bidi controls)
/// into the JSON `\uXXXX` shape (surrogate pairs above the BMP), leaving everything
/// else untouched: a `\\` escape pair stays verbatim (it produces a literal backslash,
/// so what follows must NOT be reinterpreted — `rust_str("\\u{200e}")` round-trips as
/// the literal text, never as the control), and any other escape passes through.
fn normalize_rust_unicode_escapes(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = String::with_capacity(raw.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'\\' {
            // copy up to the next backslash (UTF-8 continuation bytes are ≥ 0x80,
            // never 0x5C, so this cannot split a character)
            let stop = bytes[i..]
                .iter()
                .position(|&b| b == b'\\')
                .map_or(bytes.len(), |p| i + p);
            out.push_str(&raw[i..stop]);
            i = stop;
            continue;
        }
        match (bytes.get(i + 1), bytes.get(i + 2)) {
            (Some(b'\\'), _) => {
                out.push_str("\\\\");
                i += 2;
            }
            (Some(b'u'), Some(b'{')) => {
                let hex_len = bytes[i + 3..]
                    .iter()
                    .take_while(|b| b.is_ascii_hexdigit())
                    .count();
                let hex_end = i + 3 + hex_len;
                let cp = if (1..=6).contains(&hex_len) && bytes.get(hex_end) == Some(&b'}') {
                    u32::from_str_radix(&raw[i + 3..hex_end], 16)
                        .ok()
                        .and_then(char::from_u32)
                } else {
                    None
                };
                match cp {
                    Some(ch) => {
                        // JSON `\uXXXX` shape; codepoints above the BMP become pairs
                        let mut units = [0u16; 2];
                        for unit in ch.encode_utf16(&mut units) {
                            out.push_str(&format!("\\u{unit:04x}"));
                        }
                        i = hex_end + 1;
                    }
                    None => {
                        out.push_str("\\u");
                        i += 2;
                    }
                }
            }
            (Some(_), _) => {
                // any other escape passes through: the backslash plus its whole
                // (usually ASCII) argument character
                out.push('\\');
                let ch = raw[i + 1..].chars().next().unwrap_or('\u{FFFD}');
                out.push(ch);
                i += 1 + ch.len_utf8();
            }
            (None, _) => {
                out.push('\\');
                i += 1;
            }
        }
    }
    out
}

/// End index (exclusive) of the quoted string starting at `start` (which must point
/// at `"`), honoring backslash escapes.
fn quoted_string_end(line: &str, start: usize) -> Option<usize> {
    let bytes = line.as_bytes();
    debug_assert_eq!(bytes[start], b'"');
    let mut i = start + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'"' => return Some(i + 1),
            _ => i += 1,
        }
    }
    None
}

/// One `"key", "value"` pair extracted from a line, if the line carries one.
fn parse_pair(line: &str) -> Option<(String, String)> {
    let first = line.find('"')?;
    let first_end = quoted_string_end(line, first)?;
    let key = decode_json_string(&line[first..first_end])?;
    let mid = &line[first_end..];
    let second_rel = mid.find('"')?;
    let second = first_end + second_rel;
    let second_end = quoted_string_end(line, second)?;
    let value = decode_json_string(&line[second..second_end])?;
    Some((key, value))
}

/// Parses one input file's text into the tables (documented grammar, see module docs).
pub fn parse_input(text: &str) -> Tables {
    let mut tables = Tables::default();
    let mut section = Section::En;
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        match line {
            "EN" | "EN:" => {
                section = Section::En;
                continue;
            }
            "AR" | "AR:" => {
                section = Section::Ar;
                continue;
            }
            _ => {}
        }
        // Rust table headers round-trip as section markers
        let looks_en =
            line.starts_with("pub static EN") || line.starts_with("pub const STRINGS_EN");
        let looks_ar =
            line.starts_with("pub static AR") || line.starts_with("pub const STRINGS_AR");
        if looks_en {
            section = Section::En;
            continue;
        }
        if looks_ar {
            section = Section::Ar;
            continue;
        }
        if let Some((key, value)) = parse_pair(line) {
            match section {
                Section::En => tables.en.push((key, value)),
                Section::Ar => tables.ar.push((key, value)),
            }
        }
    }
    tables
}

/// Python L13: the `//! Generated from …` header line + one blank line. The generator
/// name is the Rust bin (honest provenance); the input paths are listed verbatim.
pub fn emit_header(inputs: &[String]) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "//! Generated from {} by a72-gen-strings (Rust port of tools/gen_strings.py).\n",
        inputs.join(", ")
    ));
    out.push('\n');
    out
}

/// Python L14 (+ reconstructed entry/closing shape): one `pub static <NAME>:
/// &[(&str, &str)] = &[` table with 4-space-indented `("key", "value"),` entries and
/// a `];` closing line. Keys and values go through [`rust_str`].
pub fn emit_table(name: &str, rows: &[(String, String)]) -> String {
    let mut out = String::new();
    out.push_str(&format!("pub static {name}: &[(&str, &str)] = &[\n"));
    for (key, value) in rows {
        out.push_str(&format!("    ({}, {}),\n", rust_str(key), rust_str(value)));
    }
    out.push_str("];\n");
    out
}

/// Full module for the parsed tables: header + EN table (+ blank line) + AR table,
/// matching the python emission order (EN first, then AR).
pub fn generate_module(inputs: &[String], tables: &Tables) -> String {
    let mut out = emit_header(inputs);
    if !tables.en.is_empty() {
        out.push_str(&emit_table("EN", &tables.en));
        if !tables.ar.is_empty() {
            out.push('\n');
        }
    }
    if !tables.ar.is_empty() {
        out.push_str(&emit_table("AR", &tables.ar));
    }
    out
}

/// Parse + generate over one input text.
pub fn generate_from_text(input_name: &str, text: &str) -> String {
    let tables = parse_input(text);
    generate_module(&[input_name.to_string()], &tables)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!(
            "usage: a72-gen-strings <input…>   # generates the Rust string-table module on stdout"
        );
        std::process::exit(1);
    }
    let mut tables = Tables::default();
    for input in &args {
        let text = match std::fs::read_to_string(input) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("a72-gen-strings: cannot read {input}: {e}");
                std::process::exit(1);
            }
        };
        let parsed = parse_input(&text);
        tables.en.extend(parsed.en);
        tables.ar.extend(parsed.ar);
    }
    // python L1: the counts line on stderr
    eprintln!("en={} ar={}", tables.en.len(), tables.ar.len());
    let module = generate_module(&args, &tables);
    let stdout = std::io::stdout();
    let mut lock = stdout.lock();
    if let Err(e) = lock.write_all(module.as_bytes()) {
        eprintln!("a72-gen-strings: cannot write stdout: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bidi replacement + JSON escaping behave exactly like the python `rust_str`:
    /// every documented codepoint becomes a `\u{…}` escape inside a JSON-style quoted
    /// string; quotes/backslashes/control chars escape like `json.dumps`.
    #[test]
    fn bidi_controls_and_json_escaping_match_the_python_tool() {
        // one probe per documented codepoint
        let probe: String = BIDI_CODEPOINTS
            .iter()
            .map(|&cp| char::from_u32(cp).unwrap())
            .collect();
        let expected: String = BIDI_CODEPOINTS
            .iter()
            .map(|&cp| format!("\\u{{{cp:x}}}"))
            .collect();
        assert_eq!(rust_str(&probe), format!("\"{expected}\""));
        // JSON-style escaping of the specials (serde_json == json.dumps for &str)
        assert_eq!(rust_str("say \"hi\""), "\"say \\\"hi\\\"\"");
        assert_eq!(rust_str("back\\slash"), "\"back\\\\slash\"");
        assert_eq!(rust_str("tab\there\nnl"), "\"tab\\there\\nnl\"");
        // non-ASCII stays raw (ensure_ascii=False semantics)
        assert_eq!(rust_str("مدير التنزيلات"), "\"مدير التنزيلات\"");
        // an already-escaped-looking sequence is escaped literally, not interpreted
        assert_eq!(rust_str("\\u{200e}"), "\"\\\\u{200e}\"");
    }

    /// Golden test on a synthetic input: C#-style pairs, raw + `\uXXXX` bidi controls,
    /// escape sequences, and both EN/AR sections → the exact emitted module.
    #[test]
    fn golden_module_from_synthetic_input() {
        let input = concat!(
            "// src/Afraim72.Core/Strings.cs — synthetic probe\n",
            "EN\n",
            "{ \"app.title\", \"AFRAIM72 Download Manager\" },\n",
            "{ \"bidi.lrm\", \"A\\u200eB\" },\n",
            "{ \"bidi.raw\", \"x\u{202E}y\u{2066}z\u{2069}\" },\n",
            "{ \"esc.quotes\", \"he said \\\"hi\\\" \\t ok\" },\n",
            "AR\n",
            "{ \"app.title\", \"مدير التنزيلات \\u2067\" },\n",
        );
        let out = generate_from_text("Strings.cs", input);
        let expected = concat!(
            "//! Generated from Strings.cs by a72-gen-strings (Rust port of tools/gen_strings.py).\n",
            "\n",
            "pub static EN: &[(&str, &str)] = &[\n",
            "    (\"app.title\", \"AFRAIM72 Download Manager\"),\n",
            "    (\"bidi.lrm\", \"A\\u{200e}B\"),\n",
            "    (\"bidi.raw\", \"x\\u{202e}y\\u{2066}z\\u{2069}\"),\n",
            "    (\"esc.quotes\", \"he said \\\"hi\\\" \\t ok\"),\n",
            "];\n",
            "\n",
            "pub static AR: &[(&str, &str)] = &[\n",
            "    (\"app.title\", \"مدير التنزيلات \\u{2067}\"),\n",
            "];\n",
        );
        assert_eq!(out, expected);
        // the counts line the python printed on stderr matches the parsed tables
        let tables = parse_input(input);
        assert_eq!(tables.en.len(), 4);
        assert_eq!(tables.ar.len(), 1);
        assert_eq!(
            tables.en[2],
            (
                "bidi.raw".to_string(),
                "x\u{202E}y\u{2066}z\u{2069}".to_string()
            )
        );
    }

    /// The header line + the table-shape lines: exact `//! Generated from …` prefix,
    /// exact `pub static EN/AR: &[(&str, &str)] = &[` openers and `];` closers, and
    /// the EN-then-AR order with a blank line between the tables.
    #[test]
    fn header_and_table_shape_lines() {
        let input = "EN\n{ \"k\", \"v\" },\nAR\n{ \"k2\", \"v2\" },\n";
        let out = generate_from_text("src/Afraim72.Core/Strings.cs", input);
        let mut lines = out.lines();
        assert_eq!(
            lines.next(),
            Some("//! Generated from src/Afraim72.Core/Strings.cs by a72-gen-strings (Rust port of tools/gen_strings.py).")
        );
        assert_eq!(lines.next(), Some(""));
        assert_eq!(lines.next(), Some("pub static EN: &[(&str, &str)] = &["));
        assert_eq!(lines.next(), Some("    (\"k\", \"v\"),"));
        assert_eq!(lines.next(), Some("];"));
        assert_eq!(lines.next(), Some(""));
        assert_eq!(lines.next(), Some("pub static AR: &[(&str, &str)] = &["));
        assert_eq!(lines.next(), Some("    (\"k2\", \"v2\"),"));
        assert_eq!(lines.next(), Some("];"));
        assert_eq!(lines.next(), None);
    }

    /// Round-trip: a previously generated module (Rust tuple style + Rust table
    /// headers) re-parses into the same tables, and the emitted shape is the exact
    /// module shape the committed `strings.rs` tables carry.
    #[test]
    fn generated_module_round_trips_and_parses_back() {
        let input = "EN\n{ \"a.b\", \"one \\u202E two\" },\nAR\n{ \"a.b\", \"واحد\" },\n";
        let out = generate_from_text("Strings.cs", input);
        let tables = parse_input(&out);
        assert_eq!(
            tables.en,
            vec![("a.b".to_string(), "one \u{202E} two".to_string())]
        );
        assert_eq!(tables.ar, vec![("a.b".to_string(), "واحد".to_string())]);
        // the emitted lines are valid inside a Rust module: the committed strings.rs
        // shape (the port must not change that file — this shape compiles HERE)
        assert!(out.contains("pub static EN: &[(&str, &str)] = &["));
        assert!(out.contains("pub static AR: &[(&str, &str)] = &["));
        assert!(
            out.contains("\\u{202e}"),
            "the bidi control stays escaped for rustc"
        );
        // and a round-tripped module generates ITSELF byte-identically (parse == emit fixed point)
        assert_eq!(generate_from_text("Strings.cs", &out), out);
    }
}
