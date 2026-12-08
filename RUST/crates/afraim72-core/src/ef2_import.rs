//! Ported from src/Afraim72.Core/Ef2Import.cs — importing download lists.
//!
//! Two surfaces, both real:
//! 1. `import` — the `.ef2`-style XML document: a `<downloadlist>` root whose `item`
//!    elements carry a `url` attribute (or `<url>` child) plus optional `category` /
//!    `referer` (attribute or child). Parsed with quick-xml events; attribute values are
//!    decoded from XML entities by a small scanner that is tested below.
//! 2. `parse` — the legacy text `.ef2` (`URL=` / `FILE=` / `FOLDER=` lines), kept with the
//!    C# decoding behaviour: UTF-16 BOMs are honoured, and a UTF-8 file **without** a BOM
//!    is decoded as UTF-16 LE first — the suspected C# bug kept for parity
//!    (KNOWN_BUGS.md #1).

use quick_xml::events::Event;
use quick_xml::Reader;

/// One imported XML entry: (url, category, referer). Category/referer are empty strings
/// when the item did not carry them.
pub fn import(text: &str) -> Result<Vec<(String, String, String)>, String> {
    // A BOM before the XML declaration must not poison the parse (KNOWN_BUGS #1 lesson).
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let mut reader = Reader::from_str(text);
    let mut items: Vec<(String, String, String)> = Vec::new();
    let mut in_item = false;
    let mut field: Option<String> = None;
    let mut url = String::new();
    let mut category = String::new();
    let mut referer = String::new();
    let mut root_checked = false;
    loop {
        let event = reader
            .read_event()
            .map_err(|e| format!("malformed ef2 xml: {e}"))?;
        match event {
            Event::Start(e) => {
                let name = e.name().as_ref().to_ascii_lowercase();
                if !root_checked {
                    root_checked = true;
                    if name != b"downloadlist" {
                        return Err(format!(
                            "expected a downloadlist root element, found {}",
                            String::from_utf8_lossy(&name)
                        ));
                    }
                    continue;
                }
                if name == b"item" {
                    in_item = true;
                    url.clear();
                    category.clear();
                    referer.clear();
                    field = None;
                    for (key, value) in attributes_of(e.as_ref()) {
                        match key.as_str() {
                            "url" => url = value,
                            "category" => category = value,
                            "referer" => referer = value,
                            _ => {}
                        }
                    }
                    continue;
                }
                if in_item && (name == b"url" || name == b"category" || name == b"referer") {
                    field = Some(String::from_utf8_lossy(&name).into_owned());
                }
            }
            Event::Empty(e) => {
                let name = e.name().as_ref().to_ascii_lowercase();
                if !root_checked {
                    root_checked = true;
                    if name != b"downloadlist" {
                        return Err(format!(
                            "expected a downloadlist root element, found {}",
                            String::from_utf8_lossy(&name)
                        ));
                    }
                    continue;
                }
                if name == b"item" {
                    // A self-closing item carries everything in its attributes.
                    let mut item_url = String::new();
                    let mut item_category = String::new();
                    let mut item_referer = String::new();
                    for (key, value) in attributes_of(e.as_ref()) {
                        match key.as_str() {
                            "url" => item_url = value,
                            "category" => item_category = value,
                            "referer" => item_referer = value,
                            _ => {}
                        }
                    }
                    if !item_url.trim().is_empty() {
                        items.push((
                            item_url.trim().to_string(),
                            item_category.trim().to_string(),
                            item_referer.trim().to_string(),
                        ));
                    }
                }
            }
            Event::End(e) => {
                let name = e.name().as_ref().to_ascii_lowercase();
                if name == b"item" && in_item {
                    if !url.trim().is_empty() {
                        items.push((
                            url.trim().to_string(),
                            category.trim().to_string(),
                            referer.trim().to_string(),
                        ));
                    }
                    in_item = false;
                    url.clear();
                    category.clear();
                    referer.clear();
                }
                if in_item && field.as_deref() == Some(std::str::from_utf8(&name).unwrap_or("")) {
                    field = None;
                }
            }
            Event::Text(t) => {
                if let Some(f) = field.as_deref() {
                    // XML entities are decoded like C#'s XDocument does.
                    let piece = t
                        .unescape()
                        .unwrap_or_else(|_| String::from_utf8_lossy(t.as_ref()))
                        .into_owned();
                    match f {
                        "url" => url.push_str(&piece),
                        "category" => category.push_str(&piece),
                        "referer" => referer.push_str(&piece),
                        _ => {}
                    }
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if !root_checked {
        return Err("expected a downloadlist root element; the document had no elements".into());
    }
    Ok(items)
}

/// The raw bytes of a start tag (name plus attributes) scanned into decoded key/value
/// pairs, handling `"`, `'` and unquoted values. Returns an empty value for boolean
/// attributes.
fn attributes_of(tag: &[u8]) -> Vec<(String, String)> {
    let raw = String::from_utf8_lossy(tag).into_owned();
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    let mut out = Vec::new();
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let start = i;
        while i < bytes.len() && bytes[i] != b'=' && !bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let name = raw[start..i].to_string();
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b'\'') {
                let quote = bytes[i];
                i += 1;
                let vstart = i;
                while i < bytes.len() && bytes[i] != quote {
                    i += 1;
                }
                out.push((name, decode_entities(&raw[vstart..i])));
                if i < bytes.len() {
                    i += 1;
                }
            } else {
                let vstart = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                out.push((name, decode_entities(&raw[vstart..i])));
            }
        } else {
            out.push((name, String::new()));
        }
    }
    out
}

/// Decodes `&amp; &lt; &gt; &quot; &apos;` and numeric (`&#62;` / `&#x3E;`) entities;
/// unknown entities are kept verbatim.
fn decode_entities(value: &str) -> String {
    if !value.contains('&') {
        return value.to_string();
    }
    let bytes = value.as_bytes();
    let mut out = String::with_capacity(value.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'&' {
            if let Some(semi) = value[i..].find(';') {
                let entity = &value[i + 1..i + semi];
                let decoded = match entity {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    _ => {
                        if let Some(hex) = entity
                            .strip_prefix("#x")
                            .or_else(|| entity.strip_prefix("#X"))
                        {
                            u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
                        } else {
                            entity
                                .strip_prefix('#')
                                .and_then(|dec| dec.parse::<u32>().ok())
                                .and_then(char::from_u32)
                        }
                    }
                };
                if let Some(c) = decoded {
                    out.push(c);
                    i += semi + 1;
                    continue;
                }
            }
        }
        let ch = value[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// One legacy text entry: the `URL=`, `FILE=` and `FOLDER=` values of one group.
#[derive(Debug, Clone, PartialEq)]
pub struct Ef2Entry {
    pub url: String,
    pub file: Option<String>,
    pub folder: Option<String>,
}

/// Reads a legacy text `.ef2` file with the C# decoding behaviour (see the module docs):
/// the bytes are decoded as UTF-16 LE unless a BOM says otherwise, which is exactly why a
/// BOM-less UTF-8 file imports nothing (KNOWN_BUGS.md #1, kept for parity).
pub fn parse(path: &std::path::Path) -> Vec<Ef2Entry> {
    let bytes = std::fs::read(path).unwrap_or_default();
    let text = if bytes.starts_with(&[0xFF, 0xFE]) {
        decode_utf16(&bytes[2..], false)
    } else if bytes.starts_with(&[0xFE, 0xFF]) {
        decode_utf16(&bytes[2..], true)
    } else if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        String::from_utf8_lossy(&bytes[3..]).into_owned()
    } else if looks_like_utf16le(&bytes) {
        decode_utf16(&bytes, false)
    } else {
        // Owner decision (2026-12-08): a BOM-less file is read as UTF-8, and UTF-16 LE
        // only when the bytes actually look UTF-16 (NULs on the odd offsets). The C#
        // original decoded UTF-16 first, so a plain UTF-8 `.ef2` became mojibake and
        // imported ZERO entries without an error (KNOWN_BUGS #1). A silent empty import
        // on a migration path is worse than a parity difference.
        String::from_utf8_lossy(&bytes).into_owned()
    };
    entries_from_text(&text)
}

pub fn entries_from_text(text: &str) -> Vec<Ef2Entry> {
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let mut entries: Vec<Ef2Entry> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if has_key(line, "URL=") {
            entries.push(Ef2Entry {
                url: line[4..].trim().to_string(),
                file: None,
                folder: None,
            });
            continue;
        }
        if let Some(value) = key_value(line, "FILE=") {
            if let Some(last) = entries.last_mut() {
                last.file = Some(value);
            }
            continue;
        }
        if let Some(value) = key_value(line, "FOLDER=") {
            if let Some(last) = entries.last_mut() {
                last.folder = Some(value);
            }
        }
    }
    entries.retain(|e| !e.url.is_empty());
    entries
}

/// Byte-safe prefix check (no char-boundary panics on multibyte lines).
fn has_key(line: &str, key: &str) -> bool {
    let bytes = line.as_bytes();
    bytes.len() >= key.len() && bytes[..key.len()].eq_ignore_ascii_case(key.as_bytes())
}

fn key_value(line: &str, key: &str) -> Option<String> {
    if has_key(line, key) {
        Some(line[key.len()..].trim().to_string())
    } else {
        None
    }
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

/// Does this byte string look like UTF-16 LE text? ASCII in UTF-16 LE puts a NUL on
/// every odd offset; requiring half of them to be NUL keeps a UTF-8 file with a stray
/// NUL from being mistaken for UTF-16.
fn looks_like_utf16le(bytes: &[u8]) -> bool {
    if bytes.len() < 4 || !bytes.len().is_multiple_of(2) {
        return false;
    }
    let odd = bytes.len() / 2;
    let odd_zeros = bytes.iter().skip(1).step_by(2).filter(|b| **b == 0).count();
    odd_zeros * 2 >= odd
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str, bytes: &[u8]) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("a72-ef2-{tag}-{}.ef2", uuid::Uuid::new_v4()));
        std::fs::write(&p, bytes).unwrap();
        p
    }

    // ── Fragment tests, kept by name (legacy text `.ef2`) ────────────────────

    #[test]
    fn parses_utf16_tokens() {
        let text = "URL=https://host/a.zip\nFILE=a.zip\nFOLDER=D:\\dl\n\nURL=https://host/b.exe\n";
        let mut bytes: Vec<u8> = vec![0xFF, 0xFE];
        bytes.extend(text.encode_utf16().flat_map(|u| u.to_le_bytes()));
        let p = tmp("utf16", &bytes);
        let entries = parse(&p);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].url, "https://host/a.zip");
        assert_eq!(entries[0].file.as_deref(), Some("a.zip"));
        assert_eq!(entries[0].folder.as_deref(), Some("D:\\dl"));
        std::fs::remove_file(p).unwrap();
    }

    /// KNOWN_BUGS #1, FIXED (owner decision 2026-12-08): a UTF-8 `.ef2` without a BOM
    /// used to decode as UTF-16 LE and import nothing. It now imports its entries, and
    /// a real BOM-less UTF-16 LE file is still recognised by its NUL pattern.
    #[test]
    fn utf8_without_bom_now_imports_its_entries() {
        let p = tmp(
            "utf8",
            b"URL=https://host/x.bin\nFILE=x.bin\n\nURL=https://host/y.bin\n",
        );
        let entries = parse(&p);
        assert_eq!(entries.len(), 2, "both UTF-8 URLs import");
        assert_eq!(entries[0].url, "https://host/x.bin");
        assert_eq!(entries[0].file.as_deref(), Some("x.bin"));
        assert_eq!(entries[1].url, "https://host/y.bin");
        std::fs::remove_file(p).unwrap();
    }

    /// The UTF-16 LE path the C# code meant to serve still works without a BOM.
    #[test]
    fn utf16le_without_bom_is_still_decoded_as_utf16() {
        let text = "URL=https://host/c.zip\nFILE=c.zip\n";
        let bytes: Vec<u8> = text.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        let p = tmp("utf16-nobom", &bytes);
        let entries = parse(&p);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].url, "https://host/c.zip");
        std::fs::remove_file(p).unwrap();
    }

    #[test]
    fn a_utf8_file_with_a_bom_is_decoded_as_utf8() {
        let mut bytes = b"\xEF\xBB\xBF".to_vec();
        bytes.extend_from_slice(b"URL=https://host/a.zip\nFOLDER=Downloads\n");
        let p = tmp("utf8-bom", &bytes);
        let entries = parse(&p);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].url, "https://host/a.zip");
        assert_eq!(entries[0].folder.as_deref(), Some("Downloads"));
        std::fs::remove_file(p).unwrap();
    }

    // ── The XML surface (`import`) ───────────────────────────────────────────

    #[test]
    fn an_xml_download_list_imports_urls_categories_and_referers() {
        let xml = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
                   <downloadlist>\n\
                   \x20 <item url=\"https://host/a.zip\" category=\"Video\" referer=\"https://host/\"/>\n\
                   \x20 <item url=\"https://host/b.exe\">\n\
                   \x20   <category>Programs</category>\n\
                   \x20   <referer>https://host/page</referer>\n\
                   \x20 </item>\n\
                   </downloadlist>";
        let items = import(xml).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(
            items[0],
            (
                "https://host/a.zip".into(),
                "Video".into(),
                "https://host/".into()
            )
        );
        assert_eq!(
            items[1],
            (
                "https://host/b.exe".into(),
                "Programs".into(),
                "https://host/page".into()
            )
        );
    }

    #[test]
    fn xml_entities_in_attribute_values_are_decoded() {
        let xml = "<downloadlist><item url=\"https://host/a?x=1&amp;y=2&#38;z=3\"/></downloadlist>";
        let items = import(xml).unwrap();
        assert_eq!(items[0].0, "https://host/a?x=1&y=2&z=3");
    }

    #[test]
    fn a_document_without_a_downloadlist_root_is_refused() {
        let err = import("<list><item url=\"https://host/a.zip\"/></list>").unwrap_err();
        assert!(err.contains("downloadlist"), "{err}");
        assert!(import("").is_err());
        assert!(import("   ").is_err());
    }

    #[test]
    fn a_malformed_document_is_an_explicit_error() {
        let err = import("<downloadlist><item url=\"https://host/a.zip>").unwrap_err();
        assert!(err.contains("malformed ef2 xml"), "{err}");
    }

    #[test]
    fn a_bom_before_the_xml_declaration_is_ignored() {
        let xml = "\u{FEFF}<downloadlist><item url=\"https://host/a.zip\"/></downloadlist>";
        let items = import(xml).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].0, "https://host/a.zip");
    }

    #[test]
    fn an_item_without_a_url_is_skipped() {
        let xml = "<downloadlist>\
                   <item category=\"Video\"/>\
                   <item url=\"https://host/a.zip\"/>\
                   </downloadlist>";
        let items = import(xml).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].0, "https://host/a.zip");
        assert_eq!(items[0].1, "");
    }
}
