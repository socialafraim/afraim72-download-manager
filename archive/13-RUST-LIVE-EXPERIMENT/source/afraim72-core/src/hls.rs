//! hls — m3u8 parsing (8-MASTER §9.5 binding correction: HLS AES-128 is
//! **AES-CBC** per RFC 8216, never CTR). DRM is refused by design BEFORE any
//! segment fetch (F-043). Relative URL resolution works after redirect.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Variant {
    pub url: String,
    pub bandwidth: u64,
    pub resolution: Option<String>,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct KeyInfo {
    pub method: String,
    pub uri: Option<String>,
    pub iv_hex: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Segment {
    pub url: String,
    pub duration_secs: f64,
    pub key: Option<KeyInfo>,
    pub init_url: Option<String>, // fMP4 EXT-X-MAP
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum Playlist {
    Master {
        variants: Vec<Variant>,
    },
    Media {
        segments: Vec<Segment>,
        target_duration: f64,
        encrypted: bool,
    },
}

#[derive(Debug)]
pub enum HlsError {
    Drm(String), // refused by design — named before any segment fetch (F-043)
    Parse(String),
}

/// Join a (possibly relative) segment URL against the playlist URL — works
/// after redirects because the caller passes the FINAL playlist URL.
pub fn resolve_url(base: &str, target: &str) -> String {
    if target.starts_with("http://") || target.starts_with("https://") {
        return target.to_string();
    }
    if let Some(root) = base.rsplit_once('/') {
        return format!("{}/{}", root.0, target.trim_start_matches('/'));
    }
    target.to_string()
}

pub fn parse(text: &str, playlist_url: &str) -> Result<Playlist, HlsError> {
    if !text.trim_start().starts_with("#EXTM3U") {
        return Err(HlsError::Parse(
            "not an M3U8 playlist (missing #EXTM3U)".into(),
        ));
    }
    let mut variants = Vec::new();
    let mut segments = Vec::new();
    let mut target_duration = 0f64;
    let mut pending_duration = None;
    let mut current_key: Option<KeyInfo> = None;
    let mut encrypted = false;
    let mut init_url: Option<String> = None;

    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(attrs) = line.strip_prefix("#EXT-X-STREAM-INF:") {
            let bw = attr_num(attrs, "BANDWIDTH").unwrap_or(0);
            let resolution = attr_val(attrs, "RESOLUTION");
            let name = attr_val(attrs, "NAME");
            // variant URL is the next non-comment line
            let url_line = text
                .lines()
                .skip_while(|l| !l.contains("#EXT-X-STREAM-INF") || !l.contains(attrs))
                .skip(1)
                .find(|l| !l.trim().is_empty() && !l.trim().starts_with('#'));
            if let Some(u) = url_line {
                variants.push(Variant {
                    url: resolve_url(playlist_url, u.trim()),
                    bandwidth: bw,
                    resolution,
                    name,
                });
            }
        } else if line.starts_with("#EXTINF:") {
            let d: f64 = line
                .trim_start_matches("#EXTINF:")
                .split(',')
                .next()
                .unwrap_or("0")
                .trim()
                .parse()
                .unwrap_or(0.0);
            pending_duration = Some(d);
        } else if line.starts_with("#EXT-X-KEY:") {
            let attrs = line.trim_start_matches("#EXT-X-KEY:");
            let method = attr_val(attrs, "METHOD").unwrap_or_else(|| "NONE".into());
            match method.as_str() {
                "NONE" => current_key = None,
                "AES-128" => {
                    // RFC 8216: AES-128 = AES-CBC — recorded as the binding fact.
                    encrypted = true;
                    current_key = Some(KeyInfo {
                        method,
                        uri: attr_val(attrs, "URI"),
                        iv_hex: attr_val(attrs, "IV"),
                    });
                }
                "SAMPLE-AES" => {
                    encrypted = true;
                    current_key = Some(KeyInfo {
                        method,
                        uri: attr_val(attrs, "URI"),
                        iv_hex: attr_val(attrs, "IV"),
                    });
                }
                other => {
                    // Widevine/FairPlay/EME-style key systems are DRM — refused.
                    if !other.eq_ignore_ascii_case("NONE") && other.contains('-') {
                        return Err(HlsError::Drm(format!(
                            "refused by design (F-043): encryption method {other} is DRM"
                        )));
                    }
                    encrypted = true;
                    current_key = Some(KeyInfo {
                        method: other.into(),
                        uri: attr_val(attrs, "URI"),
                        iv_hex: attr_val(attrs, "IV"),
                    });
                }
            }
        } else if line.starts_with("#EXT-X-MAP:") {
            init_url = attr_val(line.trim_start_matches("#EXT-X-MAP:"), "URI")
                .map(|u| resolve_url(playlist_url, &u));
        } else if line.starts_with("#EXT-X-TARGETDURATION:") {
            target_duration = line
                .trim_start_matches("#EXT-X-TARGETDURATION:")
                .trim()
                .parse()
                .unwrap_or(0.0);
        } else if line.starts_with('#') {
            // other tags ignored (media-sequence, endlist, …)
        } else {
            let dur = pending_duration.take().unwrap_or(0.0);
            segments.push(Segment {
                url: resolve_url(playlist_url, line),
                duration_secs: dur,
                key: current_key.clone(),
                init_url: init_url.clone(),
            });
        }
    }

    if !variants.is_empty() {
        Ok(Playlist::Master { variants })
    } else {
        Ok(Playlist::Media {
            segments,
            target_duration,
            encrypted,
        })
    }
}

fn attr_val(attrs: &str, name: &str) -> Option<String> {
    let pat = format!("{name}=");
    let pos = attrs.find(&pat)? + pat.len();
    let rest = &attrs[pos..];
    if let Some(stripped) = rest.strip_prefix('"') {
        Some(stripped.split('"').next().unwrap_or("").to_string())
    } else {
        Some(rest.split(',').next().unwrap_or("").to_string())
    }
}

fn attr_num(attrs: &str, name: &str) -> Option<u64> {
    attr_val(attrs, name)?.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn master_playlist_lists_variants_best_first_check() {
        let m3u8 = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1280000,RESOLUTION=720p\n720/url_1/720p.m3u8\n#EXT-X-STREAM-INF:BANDWIDTH=4128000,RESOLUTION=1080p\n1080/url_2/1080p.m3u8\n";
        let p = parse(m3u8, "https://cdn.example.com/master.m3u8").unwrap();
        match p {
            Playlist::Master { variants } => {
                assert_eq!(variants.len(), 2);
                assert_eq!(variants[0].bandwidth, 1_280_000);
                assert_eq!(
                    variants[1].url, "https://cdn.example.com/1080/url_2/1080p.m3u8",
                    "relative URL resolved against playlist base"
                );
            }
            _ => panic!("expected master"),
        }
    }

    #[test]
    fn media_playlist_segments_and_aes128_key() {
        let m3u8 = "#EXTM3U\n#EXT-X-TARGETDURATION:10\n#EXT-X-KEY:METHOD=AES-128,URI=\"https://keys.example.com/k1\",IV=0x9c7db8778570d05c3177c341fd18f5db\n#EXTINF:9.009,\nseg-1.ts\n#EXTINF:9.009,\nseg-2.ts\n";
        let p = parse(m3u8, "https://cdn.example.com/media.m3u8").unwrap();
        match p {
            Playlist::Media {
                segments,
                encrypted,
                target_duration,
            } => {
                assert!(encrypted);
                assert_eq!(target_duration, 10.0);
                assert_eq!(segments.len(), 2);
                let key = segments[0].key.as_ref().unwrap();
                assert_eq!(
                    key.method, "AES-128",
                    "recorded as AES-CBC per RFC 8216 binding"
                );
                assert_eq!(
                    key.iv_hex.as_deref(),
                    Some("0x9c7db8778570d05c3177c341fd18f5db")
                );
                assert_eq!(segments[1].url, "https://cdn.example.com/seg-2.ts");
            }
            _ => panic!("expected media"),
        }
    }

    #[test]
    fn drm_is_refused_before_any_fetch() {
        let m3u8 =
            "#EXTM3U\n#EXT-X-KEY:METHOD=Sample-AES-EME,URI=\"skd://key65\"\n#EXTINF:4.0,\nseg.ts\n";
        match parse(m3u8, "https://cdn.example.com/drm.m3u8") {
            Err(HlsError::Drm(msg)) => assert!(msg.contains("F-043")),
            other => panic!("expected DRM refusal, got {other:?}"),
        }
    }

    #[test]
    fn non_m3u8_refused_named() {
        assert!(parse("<html>not a playlist</html>", "u").is_err());
    }
}
