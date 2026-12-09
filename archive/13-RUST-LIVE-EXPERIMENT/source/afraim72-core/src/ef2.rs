//! ef2 — `.ef2` download-list interchange compatibility (a widely-used list
//! publicly documented format behavior (no proprietary source consulted).
//! A block opens with a line holding exactly `<` and closes with a line
//! holding exactly `>`; its first useful line is the mandatory URL and the
//! remaining lines are optional case-insensitive keys (`referer:`,
//! `cookie:`, `user-agent:`/`useragent:`, `filename:` — the value is
//! everything after the first `:`, trimmed; a repeated key is last-wins).
//! Bare URLs outside blocks import as plain entries. Only http/https/ftp
//! URLs are accepted; every malformed line is a named refusal carrying its
//! line number — never a silently dropped entry (truth law).

/// One imported entry. Detail fields stay `None` when the source carried no
/// such key — the importer never invents values.
#[derive(Debug, Clone, PartialEq)]
pub struct Ef2Entry {
    pub url: String,
    pub referer: Option<String>,
    pub cookie: Option<String>,
    pub user_agent: Option<String>,
    pub filename: Option<String>,
}

/// True when `line` is a bare URL line we accept (http/https/ftp only; any
/// other scheme fails import with a named error, it is never guessed).
fn is_url_line(line: &str) -> bool {
    line.starts_with("http://") || line.starts_with("https://") || line.starts_with("ftp://")
}

/// Split a `key: value` line at the first `:`, lowercasing the key and
/// trimming the value. `None` when the line carries no colon at all.
fn split_key(line: &str) -> Option<(String, &str)> {
    let (k, v) = line.split_once(':')?;
    Some((k.trim().to_ascii_lowercase(), v.trim()))
}

fn plain_entry(url: &str) -> Ef2Entry {
    Ef2Entry {
        url: url.to_string(),
        referer: None,
        cookie: None,
        user_agent: None,
        filename: None,
    }
}

/// Import an `.ef2` document. Blocks open with `<` alone and close with `>`
/// alone; inside a block the first useful line must be the URL (a key before
/// the URL, or a second URL, is a named refusal). Outside blocks a bare URL
/// line becomes an entry without details. Refusals (all named with line
/// numbers): unknown keys, unrecognized lines, stray `>`, blocks closed
/// without a URL, unterminated blocks (`"unterminated ef2 block (line N)"`).
pub fn import_ef2(text: &str) -> Result<Vec<Ef2Entry>, String> {
    let mut out = Vec::new();
    let mut in_block = false;
    let mut block_start = 0usize;
    let mut current: Option<Ef2Entry> = None;

    for (i, raw) in text.lines().enumerate() {
        let line_no = i + 1;
        let line = raw.trim();
        if in_block {
            match line {
                ">" => {
                    match current.take() {
                        Some(e) => out.push(e),
                        None => {
                            return Err(format!(
                            "ef2 import: block opened at line {block_start} closed without a url"
                        ))
                        }
                    }
                    in_block = false;
                }
                "" => {}
                l if is_url_line(l) => {
                    if current.is_some() {
                        return Err(format!(
                            "ef2 import line {line_no}: second url inside the block opened at line {block_start}"
                        ));
                    }
                    current = Some(plain_entry(l));
                }
                l => {
                    let Some(entry) = current.as_mut() else {
                        return Err(format!(
                            "ef2 import line {line_no}: expected the url first inside the block opened at line {block_start}"
                        ));
                    };
                    let Some((key, val)) = split_key(l) else {
                        return Err(format!(
                            "ef2 import line {line_no}: unrecognized line {l:?}"
                        ));
                    };
                    match key.as_str() {
                        "referer" => entry.referer = Some(val.to_string()),
                        "cookie" => entry.cookie = Some(val.to_string()),
                        "user-agent" | "useragent" => entry.user_agent = Some(val.to_string()),
                        "filename" => entry.filename = Some(val.to_string()),
                        other => {
                            return Err(format!("ef2 import line {line_no}: unknown key {other:?}"))
                        }
                    }
                }
            }
        } else {
            match line {
                "" => {}
                "<" => {
                    in_block = true;
                    block_start = line_no;
                }
                ">" => {
                    return Err(format!(
                        "ef2 import line {line_no}: stray '>' outside a block"
                    ))
                }
                l if is_url_line(l) => out.push(plain_entry(l)),
                l => {
                    return Err(format!(
                        "ef2 import line {line_no}: unrecognized line {l:?}"
                    ))
                }
            }
        }
    }
    if in_block {
        return Err(format!("unterminated ef2 block (line {block_start})"));
    }
    Ok(out)
}

/// Export bare URLs as minimal valid `.ef2` cards. The exporter invents no
/// values — referer/cookie/user-agent are not part of today's plain-url
/// model, so every URL becomes the minimum legal block (`<`, url, `>`).
/// An empty slice yields an empty document.
pub fn export_ef2(urls: &[String]) -> String {
    let mut s = String::new();
    for u in urls {
        s.push_str("<\n");
        s.push_str(u);
        s.push_str("\n>\n");
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_block_with_keys_imports_all_fields() {
        let text = "<\nhttps://example.org/a.zip\nreferer: https://example.org/\nCOOKIE: sid=42\nUser-Agent: AFRAIM72/2\nfilename: a.zip\n>\n";
        let out = import_ef2(text).unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].url, "https://example.org/a.zip");
        assert_eq!(out[0].referer.as_deref(), Some("https://example.org/"));
        assert_eq!(out[0].cookie.as_deref(), Some("sid=42"));
        assert_eq!(out[0].user_agent.as_deref(), Some("AFRAIM72/2"));
        assert_eq!(out[0].filename.as_deref(), Some("a.zip"));
    }

    #[test]
    fn bare_url_outside_block_is_plain_entry() {
        let out = import_ef2("https://example.org/b.zip\n").unwrap();
        assert_eq!(out, vec![plain_entry("https://example.org/b.zip")]);
    }

    #[test]
    fn several_blocks_and_bare_urls_mix() {
        let text = "https://x/1.iso\n<\nhttps://x/2.iso\nreferer: https://x/\n>\n\n<\nhttps://x/3.iso\n>\nhttps://x/4.iso\n";
        let out = import_ef2(text).unwrap();
        let urls: Vec<&str> = out.iter().map(|e| e.url.as_str()).collect();
        assert_eq!(
            urls,
            vec![
                "https://x/1.iso",
                "https://x/2.iso",
                "https://x/3.iso",
                "https://x/4.iso"
            ]
        );
        assert_eq!(out[1].referer.as_deref(), Some("https://x/"));
        assert!(out[0].referer.is_none());
        assert!(out[2].cookie.is_none());
    }

    #[test]
    fn unknown_key_refused_with_line_number() {
        let text = "<\nhttps://x/a.zip\nport: 8080\n>\n";
        let e = import_ef2(text).unwrap_err();
        assert!(e.contains("line 3") && e.contains("port"), "{e}");
    }

    #[test]
    fn unterminated_block_refused_with_opening_line() {
        let text = "https://x/1.iso\n<\nhttps://x/2.iso\nreferer: https://x/\n";
        let e = import_ef2(text).unwrap_err();
        assert_eq!(e, "unterminated ef2 block (line 2)");
    }

    #[test]
    fn key_case_is_insensitive_including_useragent_alias() {
        let text =
            "<\nhttps://x/a.zip\nUSER-AGENT: UA1\n>\n<\nhttps://x/b.zip\nuseragent: UA2\n>\n";
        let out = import_ef2(text).unwrap();
        assert_eq!(out[0].user_agent.as_deref(), Some("UA1"));
        assert_eq!(out[1].user_agent.as_deref(), Some("UA2"));
    }

    #[test]
    fn export_import_roundtrip_keeps_plain_entries() {
        let urls = vec!["https://x/1.iso".to_string(), "ftp://y/2.bin".to_string()];
        let text = export_ef2(&urls);
        let back = import_ef2(&text).unwrap();
        assert!(back.iter().all(|e| e.referer.is_none()
            && e.cookie.is_none()
            && e.user_agent.is_none()
            && e.filename.is_none()));
        let urls_back: Vec<String> = back.into_iter().map(|e| e.url).collect();
        assert_eq!(urls_back, urls);
    }

    #[test]
    fn ftp_url_accepted_and_empty_input_ok() {
        let out = import_ef2("ftp://files.example.org/pub/x.iso\n").unwrap();
        assert_eq!(out[0].url, "ftp://files.example.org/pub/x.iso");
        assert!(import_ef2("").unwrap().is_empty());
    }

    #[test]
    fn junk_line_outside_block_refused_by_line_number() {
        let e = import_ef2("https://x/1.iso\nnotaurl\n").unwrap_err();
        assert!(e.contains("line 2"), "{e}");
    }
}
