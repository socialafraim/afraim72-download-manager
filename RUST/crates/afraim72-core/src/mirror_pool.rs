//! Simultaneous multi-source mirrors: the same-file check and the pool that decides which
//! sources may serve one file at the same time.
//!
//! The rule this module exists to keep is **never mix bytes from two sources we could not
//! prove are the same file**. It is not "never use an unverified mirror": a single
//! unverified source cannot contradict itself, so the sequential failover the engine already
//! had (`download_engine.rs`, probe and worker URL ladders) keeps working exactly as it did.
//! What must never happen is ranges from two unproven sources assembled into one file, and
//! [`admit`] is the one place that decision is made — no caller re-derives it.
//!
//! The check itself is measurement, not trust: a mirror is asked for the same three ranges
//! the original link was asked for, and it is used only when it accepts ranges, its file
//! size is identical, those bytes are identical, and any whole-file digest both sides
//! advertise agrees. A mirror that answers with a web page is not a file at all.

/// How many bytes are compared per sample range.
pub const SAMPLE_BYTES: i64 = 64 * 1024;

/// The most sources that may serve one file at the same time.
pub const MAX_SOURCES: usize = 4;

/// Consecutive retryable failures after which a mirror leaves the pool. A mirror that
/// refuses outright (no ranges, a web page, a different file) leaves on the first answer.
pub const BREAKS_BEFORE_DROP: u32 = 3;

/// The ranges two sources are compared over: the start, the middle and the end of the file.
/// A file smaller than three sample windows is compared whole, once.
pub fn sample_ranges(length: i64) -> Vec<(i64, i64)> {
    if length <= 0 {
        return Vec::new();
    }
    if length <= SAMPLE_BYTES * 3 {
        return vec![(0, length)];
    }
    let middle_start = length / 2 - SAMPLE_BYTES / 2;
    vec![
        (0, SAMPLE_BYTES),
        (middle_start, middle_start + SAMPLE_BYTES),
        (length - SAMPLE_BYTES, length),
    ]
}

/// What one source said about itself, plus the bytes it actually served for the sample
/// ranges. Samples are compared in memory only; nothing here touches the download's parts.
#[derive(Debug, Clone, Default)]
pub struct Identity {
    /// Content-Length the source declared, or -1 when it declared none.
    pub length: i64,
    /// Whether the source honours `Range`.
    pub accept_ranges: bool,
    pub content_type: Option<String>,
    /// A whole-file digest the source advertised itself, as (algorithm, hex).
    pub digest: Option<(String, String)>,
    /// (offset, bytes) for each sample range, in the order they were asked for.
    pub samples: Vec<(i64, Vec<u8>)>,
}

/// Why a mirror is not the same file as the original.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Same size, same bytes in every sampled range, digests agree (or neither advertised one).
    Same,
    /// The source does not honour `Range`, so it can never serve a slice of the file.
    NoRanges,
    /// The sizes differ; the two cannot be the same file.
    SizeMismatch { original: i64, mirror: i64 },
    /// The source answered with a document rather than a file.
    NotAFile { content_type: String },
    /// Both sides advertise a whole-file digest and the two disagree.
    DigestMismatch,
    /// The bytes at an offset differ, so the files are not identical.
    BytesDiffer { offset: i64 },
    /// The mirror never returned the sample it was asked for.
    SampleMissing { offset: i64 },
}

/// Whether a mirror may serve slices of this file at the same time as another source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Admission {
    /// Proven the same file: it joins the pool and may serve ranges alongside the rest.
    Simultaneous,
    /// Not proven, so it is used only as a whole single source — exactly the sequential
    /// failover that already existed. It never shares a file with another source.
    UnverifiedSingleSource(Verdict),
    /// Refused outright: it contradicted the original on a fact that cannot be retried.
    Refused(Verdict),
}

/// Decides what a mirror is allowed to do. The three outcomes are the whole policy:
///
/// * the original link is alive and the mirror matches it -> `Simultaneous`;
/// * the original link is alive and the mirror disagrees -> `Refused`;
/// * the original link is gone -> the mirror cannot be compared with anything, so it is
///   `Simultaneous` **only** when the item carries its own expected hash (the hash is then
///   the identity, and the assembly gate still checks it) and it otherwise becomes a plain
///   single-source download. Two unproven sources are never mixed.
pub fn admit(
    original: Option<&Identity>,
    mirror: &Identity,
    item_has_expected_hash: bool,
) -> Admission {
    let verdict = match original {
        Some(original) => verify_same_file(original, mirror),
        None => {
            // Nothing to compare against: the only identities left are the item's own hash
            // and the shape of the answer.
            if is_document(mirror.content_type.as_deref()) {
                Verdict::NotAFile {
                    content_type: mirror.content_type.clone().unwrap_or_default(),
                }
            } else if !mirror.accept_ranges {
                Verdict::NoRanges
            } else if item_has_expected_hash {
                Verdict::Same
            } else {
                Verdict::SampleMissing { offset: 0 }
            }
        }
    };
    match verdict {
        Verdict::Same => Admission::Simultaneous,
        Verdict::NotAFile { .. } | Verdict::DigestMismatch => Admission::Refused(verdict),
        other => {
            if original.is_none() {
                Admission::UnverifiedSingleSource(other)
            } else {
                Admission::Refused(other)
            }
        }
    }
}

/// Compares a mirror with the original link over size, sampled bytes, digest and shape.
pub fn verify_same_file(original: &Identity, mirror: &Identity) -> Verdict {
    if !mirror.accept_ranges {
        return Verdict::NoRanges;
    }
    if let Some(kind) = mirror.content_type.as_deref() {
        if is_document(Some(kind)) {
            return Verdict::NotAFile {
                content_type: kind.to_string(),
            };
        }
    }
    if original.length != mirror.length {
        return Verdict::SizeMismatch {
            original: original.length,
            mirror: mirror.length,
        };
    }
    if let (Some((alg_a, hex_a)), Some((alg_b, hex_b))) = (&original.digest, &mirror.digest) {
        if alg_a.eq_ignore_ascii_case(alg_b) && !hex_a.eq_ignore_ascii_case(hex_b) {
            return Verdict::DigestMismatch;
        }
    }
    for (offset, want) in &original.samples {
        match mirror.samples.iter().find(|(at, _)| at == offset) {
            Some((_, got)) if got == want => {}
            Some(_) => return Verdict::BytesDiffer { offset: *offset },
            None => return Verdict::SampleMissing { offset: *offset },
        }
    }
    Verdict::Same
}

/// Whether a content type is a document a server sends instead of the file (a landing page,
/// an error page, a login wall). Anything else is treated as a file.
fn is_document(content_type: Option<&str>) -> bool {
    let Some(kind) = content_type else {
        return false;
    };
    let kind = kind
        .split(';')
        .next()
        .unwrap_or(kind)
        .trim()
        .to_ascii_lowercase();
    kind == "text/html" || kind == "application/xhtml+xml"
}

/// The URL ladder one worker walks: the original first, then the mirrors in the item's
/// order. Once anything has been proven to be the same file, a mirror that was NOT proven
/// never joins the ladder — a fallback that reaches one is the same mixing of unproven
/// sources by another route. With nothing proven the ladder is exactly what it always was,
/// which is what keeps the plain sequential failover working.
pub fn ladder(primary: &str, mirrors: &[String], verified: &[String]) -> Vec<String> {
    let mut urls = vec![primary.to_string()];
    for mirror in mirrors {
        let mirror = mirror.trim().to_string();
        if mirror.is_empty() {
            continue;
        }
        if !verified.is_empty() && !verified.contains(&mirror) {
            continue;
        }
        urls.push(mirror);
    }
    urls
}

/// One source in the pool.
#[derive(Debug, Clone)]
pub struct Source {
    pub url: String,
    /// True when [`admit`] proved this source may serve ranges alongside the others.
    pub verified: bool,
    /// Consecutive retryable failures; a success resets it.
    pub breaks: u32,
    /// True once the source left the pool for good.
    pub dropped: bool,
    /// How many ranges this source actually served (a measured count).
    pub served: u64,
}

impl Source {
    pub fn new(url: impl Into<String>, verified: bool) -> Source {
        Source {
            url: url.into(),
            verified,
            breaks: 0,
            dropped: false,
            served: 0,
        }
    }
}

/// The sources allowed to serve one file, and their health.
#[derive(Debug, Clone, Default)]
pub struct SourcePool {
    sources: Vec<Source>,
    max: usize,
}

impl SourcePool {
    pub fn new(max: usize) -> SourcePool {
        SourcePool {
            sources: Vec::new(),
            max: max.clamp(1, MAX_SOURCES),
        }
    }

    /// Adds a source. Returns false when the pool is at its cap or the url is already in it —
    /// a caller that ignores the answer cannot grow the pool past `max`.
    pub fn push(&mut self, source: Source) -> bool {
        if self.sources.len() >= self.max || self.sources.iter().any(|s| s.url == source.url) {
            return false;
        }
        self.sources.push(source);
        true
    }

    /// The sources that may serve right now: admitted, not dropped, and (for simultaneous
    /// service) verified. An unverified source is returned by [`single_source`] instead.
    pub fn simultaneous(&self) -> Vec<&Source> {
        self.sources
            .iter()
            .filter(|s| s.verified && !s.dropped)
            .collect()
    }

    /// The whole-file source to fall back to when nothing can be served simultaneously:
    /// the first source still in the pool, verified or not.
    pub fn single_source(&self) -> Option<&Source> {
        self.sources.iter().find(|s| !s.dropped)
    }

    pub fn len(&self) -> usize {
        self.sources.len()
    }

    pub fn is_empty(&self) -> bool {
        self.sources.is_empty()
    }

    /// The urls that actually served bytes, for the item's own record.
    pub fn served_urls(&self) -> Vec<String> {
        self.sources
            .iter()
            .filter(|s| s.served > 0)
            .map(|s| s.url.clone())
            .collect()
    }

    pub fn record_served(&mut self, url: &str) {
        if let Some(source) = self.sources.iter_mut().find(|s| s.url == url) {
            source.served += 1;
            source.breaks = 0;
        }
    }

    /// A retryable failure. The third consecutive one takes the source out of the pool; the
    /// ranges it held go back to the rest, and the item does not fail because of it.
    pub fn record_break(&mut self, url: &str) -> bool {
        let Some(source) = self.sources.iter_mut().find(|s| s.url == url) else {
            return false;
        };
        source.breaks += 1;
        if source.breaks >= BREAKS_BEFORE_DROP {
            source.dropped = true;
        }
        source.dropped
    }

    /// A refusal: no ranges, a web page, a different file. Out on the first answer.
    pub fn drop_now(&mut self, url: &str) {
        if let Some(source) = self.sources.iter_mut().find(|s| s.url == url) {
            source.dropped = true;
        }
    }
}

impl Identity {
    /// What a source said about itself, from the probe the engine already ran on it. The
    /// samples start empty: a source that never answers a sample request can never be
    /// proven, and [`verify_same_file`] says so instead of guessing.
    pub fn from_probe(probe: &crate::engine_probe::ProbeResult) -> Identity {
        Identity {
            length: probe.length.unwrap_or(-1),
            accept_ranges: probe.accept_ranges,
            content_type: probe.content_type.clone(),
            digest: probe.header_checksum.clone(),
            samples: Vec::new(),
        }
    }
}

/// Fetches the bytes of `ranges` from `url`, one ranged request per window.
///
/// The request carries no cookies, no referer and no credentials: a mirror is not the site
/// the download started from, and the item's own headers are not the mirror's to see. It
/// goes through the same client — and therefore the same proxy — as everything else.
/// A source that answers 200 instead of 206 ignored the range, which is a refusal.
pub fn fetch_samples(
    client: &reqwest::blocking::Client,
    url: &str,
    ranges: &[(i64, i64)],
) -> Result<Vec<(i64, Vec<u8>)>, String> {
    let mut samples = Vec::with_capacity(ranges.len());
    for &(start, end) in ranges {
        if start < 0 || end <= start {
            return Err(format!("sample range {start}-{end} is not a range"));
        }
        let response = client
            .get(url)
            .header(
                reqwest::header::RANGE,
                crate::http_transport::range_header((start as u64, Some(end as u64 - 1))),
            )
            .send()
            .map_err(|e| format!("sample {start}-{end} of {url} failed: {e}"))?;
        let status = response.status().as_u16();
        if status != 206 {
            return Err(format!(
                "sample {start}-{end} of {url} answered HTTP {status}, not 206"
            ));
        }
        let body = response
            .bytes()
            .map_err(|e| format!("sample {start}-{end} of {url} could not be read: {e}"))?;
        let want = (end - start) as usize;
        if body.len() != want {
            return Err(format!(
                "sample {start}-{end} of {url} returned {} bytes, not {want}",
                body.len()
            ));
        }
        samples.push((start, body.to_vec()));
    }
    Ok(samples)
}

/// Probes nothing and decides nothing: it asks `url` for the sample windows its own
/// declared length implies and returns what came back. The caller compares it.
pub fn measure(
    client: &reqwest::blocking::Client,
    url: &str,
    probe: &crate::engine_probe::ProbeResult,
) -> Identity {
    let mut identity = Identity::from_probe(probe);
    if !identity.accept_ranges {
        return identity;
    }
    let ranges = sample_ranges(identity.length);
    if ranges.is_empty() {
        return identity;
    }
    if let Ok(samples) = fetch_samples(client, url, &ranges) {
        identity.samples = samples;
    }
    identity
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity(length: i64, accept_ranges: bool, body: &[u8]) -> Identity {
        let samples = sample_ranges(length)
            .into_iter()
            .map(|(start, end)| {
                let start = start as usize;
                let end = end as usize;
                (start as i64, body[start..end].to_vec())
            })
            .collect();
        Identity {
            length,
            accept_ranges,
            content_type: Some("application/octet-stream".to_string()),
            digest: None,
            samples,
        }
    }

    fn file_of(length: usize) -> Vec<u8> {
        (0..length).map(|i| (i % 251) as u8).collect()
    }

    #[test]
    fn the_three_samples_are_the_start_the_middle_and_the_end() {
        let ranges = sample_ranges(1_000_000);
        assert_eq!(ranges.len(), 3);
        assert_eq!(ranges[0], (0, SAMPLE_BYTES));
        assert_eq!(ranges[2], (1_000_000 - SAMPLE_BYTES, 1_000_000));
        assert_eq!(ranges[1].1 - ranges[1].0, SAMPLE_BYTES);
        // the middle window sits over the middle of the file, not at its start
        assert!(ranges[1].0 > 400_000 && ranges[1].1 < 600_000);
        // and no two windows overlap
        assert!(ranges[0].1 <= ranges[1].0 && ranges[1].1 <= ranges[2].0);
    }

    #[test]
    fn a_file_smaller_than_three_windows_is_compared_whole() {
        assert_eq!(sample_ranges(1000), vec![(0, 1000)]);
        assert_eq!(sample_ranges(0), Vec::new());
    }

    #[test]
    fn an_identical_mirror_is_the_same_file() {
        let body = file_of(200_000);
        let original = identity(200_000, true, &body);
        let mirror = identity(200_000, true, &body);
        assert_eq!(verify_same_file(&original, &mirror), Verdict::Same);
    }

    /// The reason this feature exists: a mirror that reports the same size and serves
    /// different bytes must never be admitted. Without this check the ranges of two
    /// different files would be assembled into one download.
    #[test]
    fn a_same_size_mirror_with_different_bytes_is_refused() {
        let body = file_of(200_000);
        let mut other = body.clone();
        // one byte, inside the middle window, differs from the original; the verdict names
        // the window that differed, not the byte inside it
        let window = 200_000 / 2 - SAMPLE_BYTES / 2;
        other[(200_000 / 2) as usize] ^= 0xFF;
        let original = identity(200_000, true, &body);
        let mirror = identity(200_000, true, &other);
        assert_eq!(
            verify_same_file(&original, &mirror),
            Verdict::BytesDiffer { offset: window }
        );
        assert_eq!(
            admit(Some(&original), &mirror, false),
            Admission::Refused(Verdict::BytesDiffer { offset: window })
        );
    }

    #[test]
    fn a_mirror_without_ranges_or_with_another_size_is_refused() {
        let body = file_of(200_000);
        let original = identity(200_000, true, &body);
        let mut no_ranges = identity(200_000, true, &body);
        no_ranges.accept_ranges = false;
        assert_eq!(verify_same_file(&original, &no_ranges), Verdict::NoRanges);

        let mut bigger = identity(200_000, true, &body);
        bigger.length = 200_001;
        assert_eq!(
            verify_same_file(&original, &bigger),
            Verdict::SizeMismatch {
                original: 200_000,
                mirror: 200_001
            }
        );
    }

    #[test]
    fn a_web_page_is_not_a_file() {
        let body = file_of(200_000);
        let original = identity(200_000, true, &body);
        let mut page = identity(200_000, true, &body);
        page.content_type = Some("text/html; charset=utf-8".to_string());
        assert_eq!(
            verify_same_file(&original, &page),
            Verdict::NotAFile {
                content_type: "text/html; charset=utf-8".to_string()
            }
        );
        assert!(matches!(
            admit(Some(&original), &page, true),
            Admission::Refused(Verdict::NotAFile { .. })
        ));
    }

    #[test]
    fn a_disagreeing_whole_file_digest_is_refused() {
        let body = file_of(200_000);
        let mut original = identity(200_000, true, &body);
        let mut mirror = identity(200_000, true, &body);
        original.digest = Some(("sha256".to_string(), "aa".to_string()));
        mirror.digest = Some(("sha256".to_string(), "bb".to_string()));
        assert_eq!(
            verify_same_file(&original, &mirror),
            Verdict::DigestMismatch
        );
    }

    /// The rule the owner set: with no original to compare against, a mirror is a plain
    /// single source unless the item carries its own hash — and it never joins the pool of
    /// simultaneous sources on an unproven identity.
    #[test]
    fn a_mirror_with_no_original_is_a_single_source_unless_the_item_has_a_hash() {
        let body = file_of(200_000);
        let mirror = identity(200_000, true, &body);
        assert!(matches!(
            admit(None, &mirror, false),
            Admission::UnverifiedSingleSource(_)
        ));
        assert_eq!(admit(None, &mirror, true), Admission::Simultaneous);
    }

    #[test]
    fn the_third_consecutive_break_takes_a_source_out_of_the_pool() {
        let mut pool = SourcePool::new(MAX_SOURCES);
        assert!(pool.push(Source::new("https://a.test/f.bin", true)));
        assert!(pool.push(Source::new("https://b.test/f.bin", true)));
        assert!(!pool.record_break("https://a.test/f.bin"));
        assert!(!pool.record_break("https://a.test/f.bin"));
        pool.record_served("https://a.test/f.bin"); // a success resets the count
        assert!(!pool.record_break("https://a.test/f.bin"));
        assert!(!pool.record_break("https://a.test/f.bin"));
        assert!(pool.record_break("https://a.test/f.bin"));
        assert_eq!(pool.simultaneous().len(), 1);
        assert_eq!(pool.simultaneous()[0].url, "https://b.test/f.bin");
        // the whole-file fallback is still there, so the download does not fail
        assert!(pool.single_source().is_some());
    }

    #[test]
    fn a_refusal_drops_a_source_at_once_and_the_cap_holds() {
        let mut pool = SourcePool::new(2);
        assert!(pool.push(Source::new("https://a.test/f.bin", true)));
        assert!(pool.push(Source::new("https://b.test/f.bin", true)));
        assert!(!pool.push(Source::new("https://c.test/f.bin", true)));
        assert!(!pool.push(Source::new("https://a.test/f.bin", true)));
        pool.drop_now("https://a.test/f.bin");
        assert_eq!(pool.simultaneous().len(), 1);
        assert_eq!(pool.len(), 2);
    }

    #[test]
    fn an_unproven_mirror_never_joins_a_ladder_that_has_proven_sources() {
        let mirrors = vec![
            "https://good.test/f.bin".to_string(),
            "https://bad.test/f.bin".to_string(),
        ];
        let proven = vec!["https://good.test/f.bin".to_string()];
        assert_eq!(
            ladder("https://origin.test/f.bin", &mirrors, &proven),
            vec![
                "https://origin.test/f.bin".to_string(),
                "https://good.test/f.bin".to_string()
            ]
        );
        // nothing proven: the ladder is the one the engine always walked
        assert_eq!(
            ladder("https://origin.test/f.bin", &mirrors, &[]),
            vec![
                "https://origin.test/f.bin".to_string(),
                "https://good.test/f.bin".to_string(),
                "https://bad.test/f.bin".to_string()
            ]
        );
    }

    #[test]
    fn only_sources_that_served_are_recorded_as_used() {
        let mut pool = SourcePool::new(MAX_SOURCES);
        pool.push(Source::new("https://a.test/f.bin", true));
        pool.push(Source::new("https://b.test/f.bin", true));
        pool.record_served("https://b.test/f.bin");
        assert_eq!(pool.served_urls(), vec!["https://b.test/f.bin".to_string()]);
    }

    // ---- the samples, over a real loopback socket ----

    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// A loopback HTTP/1.1 server: honours `Range` with a 206 when `honours_range` is set,
    /// and otherwise answers 200 with the whole body — which is a source that ignores the
    /// range it was asked for.
    fn serve(body: Vec<u8>, honours_range: bool, requests: usize) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for _ in 0..requests {
                let Ok((mut stream, _)) = listener.accept() else {
                    return;
                };
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let head = String::from_utf8_lossy(&buf[..n]).to_ascii_lowercase();
                let asked = head
                    .lines()
                    .find(|line| line.starts_with("range:"))
                    .and_then(|line| line.split('=').nth(1))
                    .map(|spec| spec.trim().to_string());
                let (status, payload) = match (honours_range, asked) {
                    (true, Some(spec)) => {
                        let (a, b) = spec.split_once('-').unwrap_or(("0", "0"));
                        let start: usize = a.trim().parse().unwrap_or(0);
                        let end: usize = b.trim().parse().unwrap_or(0);
                        ("206 Partial Content", body[start..=end].to_vec())
                    }
                    _ => ("200 OK", body.clone()),
                };
                let response = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    payload.len()
                );
                let _ = stream.write_all(response.as_bytes());
                let _ = stream.write_all(&payload);
            }
        });
        format!("http://{addr}/f.bin")
    }

    fn probe_of(length: i64, accept_ranges: bool) -> crate::engine_probe::ProbeResult {
        crate::engine_probe::ProbeResult {
            url: String::new(),
            status: 200,
            length: Some(length),
            content_type: Some("application/octet-stream".to_string()),
            accept_ranges,
            latency_ms: 0,
            final_url: String::new(),
            content_disposition: None,
            www_authenticate: None,
            header_checksum: None,
        }
    }

    #[test]
    fn the_samples_are_the_bytes_the_source_actually_served() {
        let body = file_of(200_000);
        let url = serve(body.clone(), true, 3);
        let client = reqwest::blocking::Client::new();
        let ranges = sample_ranges(200_000);
        let samples = fetch_samples(&client, &url, &ranges).expect("the fixture honours ranges");
        assert_eq!(samples.len(), 3);
        for (start, bytes) in &samples {
            let start = *start as usize;
            assert_eq!(
                bytes.as_slice(),
                &body[start..start + SAMPLE_BYTES as usize]
            );
        }
    }

    #[test]
    fn a_source_that_ignores_the_range_is_not_sampled() {
        let body = file_of(200_000);
        let url = serve(body, false, 1);
        let client = reqwest::blocking::Client::new();
        let error = fetch_samples(&client, &url, &sample_ranges(200_000))
            .expect_err("a 200 answer is a source that ignored the range");
        assert!(error.contains("not 206"), "{error}");
    }

    /// End to end over the socket: two sources serving the same file are the same file, and
    /// a same-size source serving different bytes is caught before a byte of it is used.
    #[test]
    fn a_measured_mirror_is_admitted_or_refused_on_the_bytes_it_served() {
        let body = file_of(200_000);
        let same = serve(body.clone(), true, 6); // three samples for the original, three for the mirror
        let different = {
            let mut other = body.clone();
            other[(200_000 / 2) as usize] ^= 0xFF;
            serve(other, true, 3)
        };
        let client = reqwest::blocking::Client::new();
        let probe = probe_of(200_000, true);

        let original = measure(&client, &same, &probe);
        assert_eq!(original.samples.len(), 3);
        let mirror = measure(&client, &same, &probe);
        assert_eq!(verify_same_file(&original, &mirror), Verdict::Same);

        let other = measure(&client, &different, &probe);
        assert_eq!(
            admit(Some(&original), &other, false),
            Admission::Refused(Verdict::BytesDiffer {
                offset: 200_000 / 2 - SAMPLE_BYTES / 2
            })
        );
    }
}
