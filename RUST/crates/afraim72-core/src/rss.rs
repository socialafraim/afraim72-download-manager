//! Ported from Rss.cs — RSS/Atom feeds, rules with episode filter, honest dedupe by guid.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RssItem {
    pub title: String,
    pub link: String,
    pub guid: String,
    pub published: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RssFeed {
    pub name: String,
    pub url: String,
    pub enabled: bool,
    pub interval_minutes: i32,
    pub last_checked: Option<DateTime<Utc>>,
    pub last_guids: Vec<String>,
    /// R2-03: honest measured result of the LAST check — how many items were new
    /// (deduped by guid) at that check. 0 before the first check. Not invented data;
    /// set only by check_feed from its real result.
    #[serde(default)]
    pub last_new_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RssRule {
    pub feed_name: String,
    pub pattern: String,
    pub category: String,
    pub auto_start: bool,
    pub episode_filter: Option<String>,
}

fn unescape(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
}

fn cdata_or_text(inner: &str) -> String {
    if let Some(start) = inner.find("<![CDATA[") {
        let rest = &inner[start + 9..];
        if let Some(end) = rest.find("]]>") {
            return rest[..end].to_string();
        }
    }
    unescape(inner.trim())
}

fn tag_value(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let start = xml.find(&open)?;
    let after_open = &xml[start..];
    let inner_start = after_open.find('>')? + 1;
    let rest = &after_open[inner_start..];
    let end = rest.find(&close)?;
    Some(cdata_or_text(&rest[..end]))
}

/// Parses RSS2 items and Atom entries from one XML document.
pub fn parse_feed(xml: &str) -> Result<Vec<RssItem>, String> {
    if xml.trim().is_empty() {
        return Err("empty feed document".into());
    }
    if !xml.contains("<item") && !xml.contains("<entry") {
        return Err("no <item> or <entry> elements found".into());
    }
    let mut out = Vec::new();
    for block in split_blocks(xml, "<item>", "</item>")
        .into_iter()
        .chain(split_blocks(xml, "<entry>", "</entry>"))
    {
        let title = tag_value(&block, "title").unwrap_or_default();
        let link = tag_value(&block, "link")
            .filter(|l| !l.trim().is_empty())
            .or_else(|| {
                // Atom: <link href="..."/>
                let b = &block;
                let start = b.find("<link ")?;
                let rest = &b[start..];
                let end = rest.find('>')?;
                let attrs = &rest[..end];
                let h = attrs.find("href=\"")? + 6;
                let h_end = attrs[h..].find('"')? + h;
                Some(unescape(&attrs[h..h_end]))
            })
            .unwrap_or_default();
        let guid = tag_value(&block, "guid")
            .or_else(|| tag_value(&block, "id"))
            .filter(|g| !g.trim().is_empty())
            .unwrap_or_else(|| link.clone());
        if link.is_empty() && guid.is_empty() {
            continue;
        }
        let published = tag_value(&block, "pubDate")
            .or_else(|| tag_value(&block, "published"))
            .and_then(|p| parse_rfc822(&p));
        out.push(RssItem {
            title,
            link,
            guid,
            published,
        });
    }
    Ok(out)
}

fn split_blocks(xml: &str, open_tag: &str, close_tag: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut rest = xml;
    while let Some(s) = rest.find(open_tag) {
        let after = &rest[s + open_tag.len()..];
        let Some(e) = after.find(close_tag) else {
            break;
        };
        blocks.push(after[..e].to_string());
        rest = &after[e + close_tag.len()..];
    }
    blocks
}

/// RFC-822-ish date: accept the common RFC 2822 shape via chrono's parser.
fn parse_rfc822(s: &str) -> Option<DateTime<Utc>> {
    for fmt in [
        "%a, %d %b %Y %H:%M:%S %z",
        "%Y-%m-%dT%H:%M:%S%z",
        "%Y-%m-%dT%H:%M:%SZ",
        "%d %b %Y %H:%M:%S",
    ] {
        if let Ok(dt) = DateTime::parse_from_str(s.trim(), fmt) {
            return Some(dt.with_timezone(&Utc));
        }
    }
    None
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RssEngine {
    pub feeds: Vec<RssFeed>,
    pub rules: Vec<RssRule>,
}

impl RssEngine {
    pub fn load(data_dir: &std::path::Path) -> Self {
        std::fs::read_to_string(data_dir.join("rss.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }
    pub fn save(&self, data_dir: &std::path::Path) -> Result<(), String> {
        let path = data_dir.join("rss.json");
        let tmp = data_dir.join("rss.json.tmp");
        std::fs::write(
            &tmp,
            serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
    }

    /// Checks one feed through the injected fetch closure (tests feed canned XML);
    /// new items are those whose guid was not seen before; last_guids updated.
    pub fn check_feed(
        &mut self,
        feed_index: usize,
        fetch: &dyn Fn(&str) -> Result<String, String>,
        now: DateTime<Utc>,
    ) -> Result<Vec<RssItem>, String> {
        let Some(feed) = self.feeds.get(feed_index) else {
            return Err(format!("unknown feed index {feed_index}"));
        };
        if !feed.enabled {
            return Ok(Vec::new());
        }
        let xml = fetch(&feed.url)?;
        let items = parse_feed(&xml)?;
        let mut new_items = Vec::new();
        let mut seen = feed.last_guids.clone();
        for it in items {
            if !seen.contains(&it.guid) {
                seen.push(it.guid.clone());
                new_items.push(it);
            }
        }
        if seen.len() > 1000 {
            seen.drain(0..seen.len() - 1000);
        }
        let feed = self.feeds.get_mut(feed_index).unwrap();
        feed.last_guids = seen;
        feed.last_checked = Some(now);
        feed.last_new_count = new_items.len() as u32;
        Ok(new_items)
    }

    /// Applies the rules to items: returns (item, category, auto_start) for matches.
    pub fn matching_items(&self, items: &[RssItem]) -> Vec<(RssItem, String, bool)> {
        let mut out = Vec::new();
        for it in items {
            for rule in &self.rules {
                if rule.feed_name.is_empty() || self.feeds.iter().any(|f| f.name == rule.feed_name)
                {
                    let matched =
                        std::panic::catch_unwind(|| regex::Regex::new(&rule.pattern).ok())
                            .ok()
                            .flatten()
                            .map(|re| re.is_match(&it.title))
                            .unwrap_or_else(|| it.title.contains(&rule.pattern));
                    if matched && episode_filter_matches(rule.episode_filter.as_deref(), &it.title)
                    {
                        out.push((it.clone(), rule.category.clone(), rule.auto_start));
                        break;
                    }
                }
            }
        }
        out
    }
}

/// The R2-03 RPC-layer feed store: the same `RssEngine` model persisted under
/// <data_dir>/feedstore.json (one file for the engine data dir), so rssAdd/rssList/
/// rssRemove/rssRefresh round-trip across restarts. Atomic write like the other stores.
pub struct FeedStore {
    pub engine: RssEngine,
    path: std::path::PathBuf,
}

impl FeedStore {
    pub fn load(data_dir: &std::path::Path) -> Self {
        let path = data_dir.join("feedstore.json");
        let engine = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        Self { engine, path }
    }
    pub fn save(&self) -> Result<(), String> {
        let tmp = self.path.with_extension("json.tmp");
        std::fs::write(
            &tmp,
            serde_json::to_vec_pretty(&self.engine).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &self.path).map_err(|e| e.to_string())
    }
}

/// Episode filter shape "S01E01-S01E12" (numeric inclusive range on SxxEyy) or a plain
/// substring. A title without a recognizable SxxEyy token never matches a range filter.
pub fn episode_filter_matches(filter: Option<&str>, title: &str) -> bool {
    let Some(f) = filter else { return true };
    let f = f.trim();
    if f.is_empty() {
        return true;
    }
    let title_token = sxxeyy_of(title);
    if let Some((a, b)) = f.split_once('-') {
        let (Some(a), Some(b), Some(t)) = (sxxeyy_of(a), sxxeyy_of(b), title_token) else {
            return false;
        };
        return t >= a && t <= b;
    }
    // single SxxEyy or plain substring
    if let Some(want) = sxxeyy_of(f) {
        return title_token == Some(want);
    }
    title.to_uppercase().contains(&f.to_uppercase())
}

/// Extracts (season*10000 + episode) from an "S01E02"-style token via a strict pattern.
fn sxxeyy_of(s: &str) -> Option<u32> {
    let re = regex::Regex::new(r"S(\d{1,3})E(\d{1,4})").ok()?;
    let owned = s.to_uppercase();
    let caps = re.captures(&owned)?;
    let season: u32 = caps.get(1)?.as_str().parse().ok()?;
    let episode: u32 = caps.get(2)?.as_str().parse().ok()?;
    Some(season * 10000 + episode)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RSS: &str = r#"<?xml version="1.0"?><rss version="2.0"><channel>
<item><title><![CDATA[Show S01E01 Pilot]]></title><link>https://f.test/e1</link><guid>g1</guid><pubDate>Tue, 01 Dec 2026 10:00:00 +0000</pubDate></item>
<item><title>Show S01E02 Next</title><link>https://f.test/e2</link><guid>g2</guid></item>
</channel></rss>"#;

    #[test]
    fn rss_items_parse_with_cdata_and_dates() {
        let items = parse_feed(RSS).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "Show S01E01 Pilot");
        assert_eq!(items[0].guid, "g1");
        assert!(items[0].published.is_some());
    }

    #[test]
    fn atom_entries_parse_through_the_href_form() {
        let atom = r#"<feed xmlns="http://www.w3.org/2005/Atom"><entry><title>Video 1</title><link href="https://v.test/1" rel="alternate"/><id>id-1</id></entry></feed>"#;
        let items = parse_feed(atom).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].link, "https://v.test/1");
        assert_eq!(items[0].guid, "id-1");
    }

    #[test]
    fn check_feed_dedupes_by_guid_across_runs() {
        let mut eng = RssEngine {
            feeds: vec![RssFeed {
                name: "f".into(),
                url: "http://loop/feed".into(),
                enabled: true,
                interval_minutes: 30,
                last_checked: None,
                last_guids: vec![],
                last_new_count: 0,
            }],
            rules: vec![],
        };
        let fetch = |_u: &str| Ok::<String, String>(RSS.into());
        let now = Utc::now();
        let first = eng.check_feed(0, &fetch, now).unwrap();
        assert_eq!(first.len(), 2);
        assert_eq!(
            eng.feeds[0].last_new_count, 2,
            "the honest last-check count"
        );
        let second = eng.check_feed(0, &fetch, now).unwrap();
        assert_eq!(second.len(), 0, "second run must dedupe everything");
        assert_eq!(eng.feeds[0].last_new_count, 0);
    }

    #[test]
    fn rules_match_by_regex_and_episode_filter() {
        let eng = RssEngine {
            feeds: vec![RssFeed {
                name: "f".into(),
                url: String::new(),
                enabled: true,
                interval_minutes: 30,
                last_checked: None,
                last_guids: vec![],
                last_new_count: 0,
            }],
            rules: vec![RssRule {
                feed_name: "f".into(),
                pattern: "Show".into(),
                category: "Video".into(),
                auto_start: true,
                episode_filter: Some("S01E01-S01E12".into()),
            }],
        };
        let items = parse_feed(RSS).unwrap();
        let m = eng.matching_items(&items);
        assert_eq!(m.len(), 2, "both episodes fall inside S01E01..S01E12");
        assert_eq!(m[0].0.guid, "g1");
        assert!(m[0].2);
    }
}
