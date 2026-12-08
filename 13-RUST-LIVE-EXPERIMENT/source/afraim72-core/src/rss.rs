//! rss — RSS/Atom fetch + parse + episode filter (SxxEyy token injection,
//! 9-GUI-2 contract). Honest: fetch failure returns the named error; nothing
//! is invented. The v1 HTTP-fetch engine measured on a real HTTP checker.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FeedItem {
    pub title: String,
    pub link: String,
    pub published: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Feed {
    pub url: String,
    pub title: String,
    pub items: Vec<FeedItem>,
}

/// Fetch and parse an RSS 2.0 / Atom feed over HTTP(S).
pub fn fetch(url: &str) -> Result<Feed, String> {
    let resp = ureq::get(url)
        .timeout(std::time::Duration::from_secs(30))
        .set("User-Agent", "AFRAIM72/0.1 (+bridge)")
        .call()
        .map_err(|e| format!("rss fetch failed: {e}"))?;
    let body = resp
        .into_string()
        .map_err(|e| format!("rss read failed: {e}"))?;
    parse(&body, url)
}

/// Parse RSS 2.0 or Atom (minimal, deterministic — enough for feeds:
/// item/title/link/pubDate, atom:entry/title/link href/updated).
pub fn parse(xml: &str, source_url: &str) -> Result<Feed, String> {
    let t = xml.trim_start();
    let is_atom = t.contains("<feed") && !t.contains("<rss");
    let title = if is_atom {
        extract_tag(t, "title").unwrap_or_else(|| "feed".into())
    } else {
        inner(t, "channel")
            .and_then(|c| extract_tag(c, "title"))
            .unwrap_or_else(|| "feed".into())
    };
    let mut items = Vec::new();
    let blocks: Vec<&str> = if is_atom {
        split_blocks(t, "entry")
    } else {
        split_blocks(t, "item")
    };
    for b in blocks {
        let title = extract_tag(b, "title").ok_or("feed item missing title")?;
        let (link, published) = if is_atom {
            let link = extract_href(b).unwrap_or_default();
            (link, extract_tag(b, "updated"))
        } else {
            (
                extract_tag(b, "link").ok_or("feed item missing link")?,
                extract_tag(b, "pubdate").or_else(|| extract_tag(b, "pubDate")),
            )
        };
        if !link.is_empty() {
            items.push(FeedItem {
                title,
                link,
                published,
            });
        }
    }
    Ok(Feed {
        url: source_url.to_string(),
        title,
        items,
    })
}

/// Episode filter — SxxEyy (also 1x02) with padding tolerance. Used by RSS
/// auto-rules (9-GUI-2) and download-name matching.
pub fn episode_filter(text: &str, season: u32, episode: u32) -> bool {
    let t = text.to_ascii_lowercase();
    let pat1 = format!("s{season:02}e{episode:02}");
    let pat2 = format!("{season}x{episode:02}");
    let pat3 = format!("s{season}e{episode}");
    t.contains(&pat1) || t.contains(&pat2) || t.contains(&pat3)
}

fn inner<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}");
    let start = xml.find(&open)?;
    let body_start = xml[start..].find('>')? + start + 1;
    let close = format!("</{tag}>");
    let end = xml[body_start..].find(&close)? + body_start;
    Some(&xml[body_start..end])
}

fn extract_tag(xml: &str, tag: &str) -> Option<String> {
    let lower = xml.to_ascii_lowercase();
    let tag_lower = tag.to_ascii_lowercase();
    let open = format!("<{tag_lower}");
    let start = lower.find(&open)?;
    let body_start = xml[start..].find('>')? + start + 1;
    let close = format!("</{tag_lower}>");
    let end = lower[body_start..].find(&close)? + body_start;
    Some(xml[body_start..end].trim().to_string())
}

fn extract_href(xml: &str) -> Option<String> {
    let lower = xml.to_ascii_lowercase();
    let mut from = 0;
    while let Some(pos) = lower[from..].find("<link") {
        let abs = from + pos;
        let end = lower[abs..].find('>')? + abs;
        let seg = &xml[abs..end + 1];
        if let Some(h) = attr(seg, "href") {
            return Some(h);
        }
        from = end + 1;
    }
    None
}

fn attr(seg: &str, name: &str) -> Option<String> {
    let lower = seg.to_ascii_lowercase();
    let pat = format!("{name}=\"");
    let start = lower.find(&pat)? + pat.len();
    let end = lower[start..].find('"')? + start;
    Some(seg[start..end].to_string())
}

fn split_blocks<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let mut out = Vec::new();
    let lower = xml.to_ascii_lowercase();
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut from = 0;
    while let Some(s) = lower[from..].find(&open) {
        let abs_s = from + s;
        let body_start = lower[abs_s..]
            .find('>')
            .map(|p| abs_s + p + 1)
            .unwrap_or(abs_s);
        match lower[body_start..].find(&close) {
            Some(e) => {
                let abs_e = body_start + e + close.len();
                out.push(&xml[body_start..abs_e - close.len()]);
                from = abs_e;
            }
            None => break,
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const RSS: &str = r#"<?xml version="1.0"?>
    <rss version="2.0"><channel>
      <title>Example Show RSS</title>
      <item><title>Show S01E02 720p</title><link>https://example.org/e02.mkv</link><pubDate>Mon, 24 Nov 2026 10:00:00 GMT</pubDate></item>
      <item><title>Show S01E03 720p</title><link>https://example.org/e03.mkv</link></item>
      <item><title>Extras pack</title><link>https://example.org/extras.zip</link></item>
    </channel></rss>"#;

    #[test]
    fn parses_items_links_and_dates() {
        let f = parse(RSS, "https://example.org/rss").unwrap();
        assert_eq!(f.title, "Example Show RSS");
        assert_eq!(f.items.len(), 3);
        assert_eq!(f.items[0].link, "https://example.org/e02.mkv");
        assert_eq!(
            f.items[0].published.as_deref(),
            Some("Mon, 24 Nov 2026 10:00:00 GMT")
        );
    }

    #[test]
    fn episode_filter_matches_sxxeyy_and_1x02() {
        assert!(episode_filter("Show S01E02 720p", 1, 2));
        assert!(episode_filter("show 1x02 720p", 1, 2));
        assert!(!episode_filter("Show S01E03 720p", 1, 2));
        assert!(!episode_filter("Extras pack", 1, 2));
    }

    #[test]
    fn atom_feeds_parse_with_href_links() {
        let atom = r#"<feed xmlns="http://www.w3.org/2005/Atom">
          <title>Atom Feed</title>
          <entry><title>One</title><link href="https://example.org/1"/><updated>2026-12-01T00:00:00Z</updated></entry>
        </feed>"#;
        let f = parse(atom, "u").unwrap();
        assert_eq!(f.title, "Atom Feed");
        assert_eq!(f.items[0].link, "https://example.org/1");
    }
}
