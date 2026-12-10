//! Which copied links the clipboard watcher may offer.
//!
//! The reference's "Auto-capture extensions" row is a list of file extensions
//! (`mp4, .zip, .iso, .pdf, .exe` there); a copied link is offered only when the file it
//! names ends in one of them. Everything here is pure — no Windows, no clipboard — so the
//! rule can be tested anywhere, and the watcher only has to call it.

/// Normalise a typed list: `" MP4, .Zip ,, .iso "` → `["mp4", "zip", "iso"]`.
///
/// The reference's field is one comma-separated string, but a settings backup or an API
/// caller may hand over a list; both arrive here. Case, a leading dot and surrounding
/// spaces are the user's formatting, not part of the extension, so they are removed. Empty
/// pieces (a trailing comma, a doubled one) are dropped, and order is kept so the stored
/// list reads back the way it was typed.
pub fn normalize_extensions(raw: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for chunk in raw {
        for piece in chunk.split(',') {
            let e = piece
                .trim()
                .trim_start_matches('.')
                .trim()
                .to_ascii_lowercase();
            if e.is_empty() || out.contains(&e) {
                continue;
            }
            out.push(e);
        }
    }
    out
}

/// Does the file named by `url` end in one of `exts`?
///
/// An empty list captures NOTHING. That is the deliberate safe direction: a watcher that
/// offered every link would be noise nobody asked for, so an emptied list stays silent
/// instead of turning into "capture everything".
///
/// A magnet link is the one thing that passes without an extension. It has no file name to
/// read one from, and there is nothing else it could mean, so the filter — whose whole job is
/// to reject links that are not downloads — has nothing to say about it. (The reference sensed
/// only http(s); that was a gap in the reference, not a rule.)
pub fn matches_capture_extensions(url: &str, exts: &[String]) -> bool {
    if exts.is_empty() {
        return false;
    }
    if is_magnet(url) {
        return true;
    }
    let Some(ext) = url_extension(url) else {
        return false;
    };
    exts.iter().any(|e| {
        // A list that reached here without `normalize_extensions` is still read the same
        // way, so one forgotten call cannot make a listed extension stop matching.
        let e = e.trim().trim_start_matches('.').to_ascii_lowercase();
        !e.is_empty() && e == ext
    })
}

fn is_magnet(url: &str) -> bool {
    url.trim().to_ascii_lowercase().starts_with("magnet:")
}

/// The extension of the file `url` names, lowercased, or `None` when it names no file.
fn url_extension(url: &str) -> Option<String> {
    let t = url.trim();
    // A query and a fragment are not part of the file name: `file.zip?token=...` is a zip.
    let head = t.split(['?', '#']).next().unwrap_or("");
    // The host is not part of the path either — `https://files.example.com` names no file,
    // and a dot in the host must never be read as an extension.
    let path = match head.find("://") {
        Some(i) => {
            let rest = &head[i + 3..];
            match rest.find('/') {
                Some(j) => &rest[j..],
                None => return None,
            }
        }
        None => head,
    };
    let name = path.rsplit('/').next().unwrap_or("");
    let (stem, ext) = name.rsplit_once('.')?;
    if stem.is_empty() || ext.is_empty() {
        return None;
    }
    Some(ext.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn an_empty_list_captures_nothing() {
        assert!(!matches_capture_extensions(
            "https://example.com/file.mp4",
            &[]
        ));
        assert!(!matches_capture_extensions(
            "https://example.com/file.zip",
            &list(&["", "  ", "."])
        ));
    }

    #[test]
    fn a_link_that_names_no_file_is_not_captured() {
        for url in [
            "https://example.com/article",
            "https://example.com/",
            "https://example.com",
            "https://example.com/news/2026/the-year-in-review",
            "https://files.example.com",
        ] {
            assert!(
                !matches_capture_extensions(url, &list(&["mp4", "zip", "pdf", "exe", "iso"])),
                "{url} names no file with a listed extension"
            );
        }
    }

    #[test]
    fn a_magnet_link_passes_without_an_extension() {
        let exts = list(&["mp4", "zip"]);
        assert!(matches_capture_extensions(
            "magnet:?xt=urn:btih:0123456789abcdef&dn=Something",
            &exts
        ));
        assert!(matches_capture_extensions(
            "MAGNET:?xt=urn:btih:0123456789abcdef",
            &exts
        ));
        // but an emptied list still silences everything, magnets included
        assert!(!matches_capture_extensions(
            "magnet:?xt=urn:btih:0123456789abcdef",
            &[]
        ));
    }

    #[test]
    fn a_listed_extension_is_captured() {
        let exts = list(&["mp4", "zip", "pdf", "exe", "iso"]);
        for url in [
            "https://example.com/a/file.mp4",
            "https://example.com/file.zip",
            "https://example.com/deep/path/report.pdf",
            "https://cdn.example.com/setup.exe",
            "https://example.com/image.iso",
        ] {
            assert!(
                matches_capture_extensions(url, &exts),
                "{url} is a listed file"
            );
        }
    }

    #[test]
    fn an_unlisted_extension_is_not_captured() {
        let exts = list(&["mp4", "zip"]);
        for url in [
            "https://example.com/file.exe",
            "https://example.com/file.rar",
            "https://example.com/file.html",
        ] {
            assert!(
                !matches_capture_extensions(url, &exts),
                "{url} is not listed"
            );
        }
    }

    #[test]
    fn a_query_or_a_fragment_is_not_part_of_the_name() {
        let exts = list(&["zip", "pdf"]);
        assert!(matches_capture_extensions(
            "https://example.com/file.zip?token=abc123",
            &exts
        ));
        assert!(matches_capture_extensions(
            "https://example.com/report.pdf#page=2",
            &exts
        ));
        // and a dot inside the query must not become the extension
        assert!(!matches_capture_extensions(
            "https://example.com/article?ref=a.zip",
            &exts
        ));
    }

    #[test]
    fn the_extension_is_read_without_its_case() {
        let exts = list(&["zip"]);
        assert!(matches_capture_extensions(
            "https://example.com/FILE.ZIP",
            &exts
        ));
    }

    #[test]
    fn a_list_typed_with_dots_spaces_and_caps_still_matches() {
        let exts = list(&["MP4", " .Zip ", "iso"]);
        for url in [
            "https://example.com/file.mp4",
            "https://example.com/file.zip",
            "https://example.com/file.iso",
        ] {
            assert!(matches_capture_extensions(url, &exts), "{url}");
        }
    }

    #[test]
    fn normalize_lowercases_strips_dots_and_drops_the_empty_pieces() {
        assert_eq!(
            normalize_extensions(&list(&[" MP4, .Zip ,, .iso "])),
            list(&["mp4", "zip", "iso"])
        );
        assert_eq!(
            normalize_extensions(&list(&["pdf", "PDF", ".pdf"])),
            list(&["pdf"]),
            "the same extension typed twice is one entry"
        );
        assert_eq!(
            normalize_extensions(&list(&["", " , ", "."])),
            Vec::<String>::new()
        );
        assert_eq!(
            normalize_extensions(&list(&["mp4", "zip"])),
            list(&["mp4", "zip"]),
            "a list that arrives already split is read the same way"
        );
    }
}
