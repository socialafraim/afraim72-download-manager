//! Dead-link refresh: re-resolving an expired address from the page the download started
//! from, instead of failing the item.
//!
//! This is a re-resolve, not a substitution: the page is asked for a link to the same file —
//! either the same address with a new key, or a link whose filename is the one already
//! recorded for the item — and the answer is only used when it is that file. Nothing here
//! touches the network; the engine fetches the page and probes the candidate, and this
//! module decides what counts as the same file. A download the browser itself started is
//! the only thing that can hand over a new address, so nothing in here invents one.

/// The links a page carries, resolved against the page's own address.
///
/// The scanner reads `href` attributes out of the document and skips everything else. It is
/// deliberately small: this runs on an error page or a download page, and a full HTML parser
/// would be a dependency for one attribute. A link that cannot be resolved is dropped rather
/// than guessed.
pub fn links_in(html: &str, base: &str) -> Vec<String> {
    let mut links = Vec::new();
    let lower = html.to_ascii_lowercase();
    let mut at = 0usize;
    while let Some(found) = lower[at..].find("href") {
        let start = at + found + 4;
        at = start;
        let rest = &html[start..];
        let rest = rest.trim_start();
        let Some(rest) = rest.strip_prefix('=') else {
            continue;
        };
        let rest = rest.trim_start();
        let (quote, rest) = match rest.chars().next() {
            Some(q @ ('"' | '\'')) => (q, &rest[1..]),
            _ => continue,
        };
        let Some(end) = rest.find(quote) else {
            continue;
        };
        let raw = rest[..end].trim();
        if raw.is_empty() || raw.starts_with('#') || raw.starts_with("javascript:") {
            continue;
        }
        if let Some(url) = resolve(raw, base) {
            if !links.contains(&url) {
                links.push(url);
            }
        }
    }
    links
}

/// Resolves a link the way a browser would for the cases that matter here: absolute URLs
/// stay, a root-relative path keeps the page's scheme and host, and anything else is joined
/// to the page's own directory.
fn resolve(raw: &str, base: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    if raw.contains("://") {
        return Some(raw.to_string());
    }
    let scheme_end = base.find("://")?;
    let after_scheme = scheme_end + 3;
    let host_end = base[after_scheme..]
        .find('/')
        .map(|p| after_scheme + p)
        .unwrap_or(base.len());
    let origin = &base[..host_end];
    if let Some(path) = raw.strip_prefix('/') {
        return Some(format!("{origin}/{path}"));
    }
    let directory = match base[host_end..].rfind('/') {
        Some(slash) => &base[..host_end + slash + 1],
        None => return Some(format!("{origin}/{raw}")),
    };
    Some(format!("{directory}{raw}"))
}

/// The filename a link names, without its query string.
fn link_name(link: &str) -> &str {
    let without_query = link.split('?').next().unwrap_or(link);
    without_query
        .rsplit('/')
        .next()
        .filter(|name| !name.is_empty())
        .unwrap_or(without_query)
}

/// The path a link points at, without its query string — what "the same address with a new
/// key" keeps identical.
fn link_path(link: &str) -> &str {
    link.split('?').next().unwrap_or(link)
}

/// Picks the link to continue from, or nothing.
///
/// Order of preference, and the only two things accepted:
/// 1. the same address with a different key (`.../file.zip?token=NEW` for `.../file.zip?token=OLD`);
/// 2. a link whose filename is the one this item already has.
///
/// Anything else is not the same file and is not used.
pub fn pick(links: &[String], current: &str, file_name: &str) -> Option<String> {
    let current_path = link_path(current);
    for link in links {
        if link_path(link) == current_path && *link != current {
            return Some(link.clone());
        }
    }
    if file_name.is_empty() {
        return None;
    }
    links
        .iter()
        .find(|link| link_name(link) == file_name)
        .cloned()
}

/// Whether a failure is the kind a re-resolve can answer: the address is gone (404/410) or
/// nothing answered at all. A 401/403 is a refusal to this client and stays a refusal — a
/// new address does not fix credentials or a block.
pub fn looks_dead(error: &str) -> bool {
    let lower = error.to_ascii_lowercase();
    if lower.contains("401") || lower.contains("403") {
        return false;
    }
    lower.contains("404")
        || lower.contains("410")
        || lower.contains("connection refused")
        || lower.contains("connection reset")
        || lower.contains("timed out")
        || lower.contains("dns")
        || lower.contains("error sending request")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_are_read_out_of_a_page_and_resolved() {
        let page = r##"
            <html><body>
              <a href="/files/report.zip?token=abc">Download</a>
              <a href='https://cdn.test/report.zip'>mirror</a>
              <a href="#top">top</a>
              <a href="javascript:void(0)">no</a>
              <a href="report.zip?token=xyz">again</a>
            </body></html>
        "##;
        let links = links_in(page, "https://site.test/download/page.html");
        assert_eq!(
            links,
            vec![
                "https://site.test/files/report.zip?token=abc".to_string(),
                "https://cdn.test/report.zip".to_string(),
                "https://site.test/download/report.zip?token=xyz".to_string(),
            ]
        );
    }

    #[test]
    fn the_same_address_with_a_new_key_wins() {
        let links = vec![
            "https://site.test/files/report.zip?token=NEW".to_string(),
            "https://site.test/files/report.zip?token=OLD".to_string(),
            "https://site.test/other.zip".to_string(),
        ];
        assert_eq!(
            pick(
                &links,
                "https://site.test/files/report.zip?token=OLD",
                "report.zip"
            ),
            Some("https://site.test/files/report.zip?token=NEW".to_string())
        );
    }

    #[test]
    fn a_link_whose_filename_matches_is_the_fallback() {
        let links = vec![
            "https://site.test/a/other.zip".to_string(),
            "https://cdn.test/b/report.zip".to_string(),
        ];
        assert_eq!(
            pick(&links, "https://site.test/files/report.zip", "report.zip"),
            Some("https://cdn.test/b/report.zip".to_string())
        );
    }

    #[test]
    fn a_page_with_no_link_to_the_file_picks_nothing() {
        let links = vec![
            "https://site.test/".to_string(),
            "https://site.test/a.zip".to_string(),
        ];
        assert_eq!(
            pick(&links, "https://site.test/files/report.zip", "report.zip"),
            None
        );
    }

    #[test]
    fn a_refusal_is_not_a_dead_link() {
        assert!(looks_dead("http://x.test/f.bin -> HTTP 404 Not Found"));
        assert!(looks_dead("http://x.test/f.bin -> HTTP 410 Gone"));
        assert!(looks_dead(
            "error sending request for url (http://x.test/f.bin)"
        ));
        assert!(!looks_dead("HTTP 403 Forbidden"));
        assert!(!looks_dead("authentication required (HTTP 401)"));
    }
}
