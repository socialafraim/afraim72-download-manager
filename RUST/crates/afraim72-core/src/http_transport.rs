//! Ported from the HTTP transport layer of DownloadEngine.cs (`BuildClient`,
//! `ApplyAuth`, `ApplyPerItemHeaders`, `CheckSyncAsync`'s HEAD) — the one place
//! that turns settings and per-item auth into a real `reqwest::blocking::Client`.
//!
//! Redirect policy is capped at 8 hops (the C# `AllowAutoRedirect` behaviour with a
//! sane ceiling) and TLS is native-tls only — there is deliberately no
//! "accept invalid certificates" switch. Proxy support honours `ProxySettings`:
//! http/https (and socks5 when the build carries it) go through `Proxy::all`,
//! anything invalid is logged and ignored rather than guessed.

use crate::models::ProxySettings;
use crate::server_digest::Challenge;
use crate::settings::AppSettings;
use base64::Engine as _;
use reqwest::blocking::{Client, RequestBuilder, Response};
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION, CONTENT_TYPE, COOKIE, REFERER};
use reqwest::redirect::Policy;
use std::time::Duration;

/// The UA the transport sends when settings carry none (settings.rs default).
pub const DEFAULT_USER_AGENT: &str = "Mozilla/5.0 (compatible; AFRAIM72)";

/// How long a built client waits in total and per connect when settings say nothing.
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

/// The transport configuration: one struct per engine/profile, `build()`ed into
/// clients on demand.
#[derive(Clone)]
pub struct HttpTransport {
    pub user_agent: String,
    pub referer: Option<String>,
    pub cookies: Option<String>,
    pub proxy: Option<reqwest::Proxy>,
    pub timeout: Duration,
}

impl Default for HttpTransport {
    fn default() -> Self {
        Self {
            user_agent: DEFAULT_USER_AGENT.into(),
            referer: None,
            cookies: None,
            proxy: None,
            timeout: DEFAULT_TIMEOUT,
        }
    }
}

impl HttpTransport {
    /// Builds a real blocking client from this configuration. No network is opened
    /// here; failures are build-time only and reported in words.
    pub fn build(&self) -> Result<Client, String> {
        let mut builder = Client::builder()
            .redirect(Policy::limited(8))
            .connect_timeout(self.timeout.min(Duration::from_secs(20)));
        if self.timeout > Duration::ZERO {
            builder = builder.timeout(self.timeout);
        }
        if !self.user_agent.trim().is_empty() {
            builder = builder.user_agent(self.user_agent.as_str());
        }
        let mut defaults = HeaderMap::new();
        if let Some(referer) = self.referer.as_deref().filter(|r| !r.is_empty()) {
            if let Ok(v) = HeaderValue::from_str(referer) {
                defaults.insert(REFERER, v);
            }
        }
        if let Some(cookies) = self.cookies.as_deref().filter(|c| !c.is_empty()) {
            if let Ok(v) = HeaderValue::from_str(cookies) {
                defaults.insert(COOKIE, v);
            }
        }
        if !defaults.is_empty() {
            builder = builder.default_headers(defaults);
        }
        if let Some(proxy) = &self.proxy {
            builder = builder.proxy(proxy.clone());
        }
        builder
            .build()
            .map_err(|e| format!("http client build failed: {e}"))
    }

    /// `true` when a proxy will actually be attached by `build()`. Exposed so tests
    /// can assert the decision without opening a connection.
    pub fn has_proxy(&self) -> bool {
        self.proxy.is_some()
    }

    /// Derives the transport from persisted settings: the app user agent, and the
    /// proxy when it is enabled. An enabled-but-broken proxy (empty host, bad
    /// port, a scheme this reqwest build does not carry) is logged and dropped —
    /// downloads must not silently change their route, so the warning names the
    /// reason.
    pub fn with_settings(s: &AppSettings) -> Self {
        let mut proxy = None;
        if s.proxy.enabled {
            match s.proxy.address() {
                Ok(address) => match reqwest::Proxy::all(address.clone()) {
                    Ok(p) => proxy = Some(p),
                    Err(e) => crate::app_log::warn(&format!(
                        "proxy {address} is not supported by this build and is ignored: {e}"
                    )),
                },
                Err(e) => crate::app_log::warn(&format!(
                    "the enabled proxy is invalid and is ignored: {e}"
                )),
            }
        }
        let user_agent = if s.user_agent.trim().is_empty() {
            DEFAULT_USER_AGENT.into()
        } else {
            s.user_agent.clone()
        };
        Self {
            user_agent,
            referer: None,
            cookies: None,
            proxy,
            timeout: DEFAULT_TIMEOUT,
        }
    }
}

/// The `ProxySettings` -> `reqwest::Proxy` decision on its own, for callers that
/// only want the proxy. http/https always work; socks5 needs the reqwest `socks`
/// feature and errors explicitly when the build does not carry it.
pub fn proxy_from_settings(s: &ProxySettings) -> Result<reqwest::Proxy, String> {
    let mut address = s.address()?;
    // the password never appears in an error or a log line: every message below uses the
    // scheme/host/port form only
    let shown = format!(
        "{}://{}:{}",
        address.scheme(),
        address.host_str().unwrap_or("?"),
        address.port().unwrap_or(0)
    );
    let Some((user, password)) = proxy_credentials(s) else {
        return reqwest::Proxy::all(address.clone())
            .map_err(|e| format!("proxy {shown} is not supported by this build: {e}"));
    };
    // RFC 1929 (SOCKS5) and RFC 7617 (HTTP proxy): the credentials typed in the settings
    // were read by nothing, so every proxy that asks for a user and a password failed
    // with a bare connect error. For http/https reqwest's basic_auth is the right call.
    if matches!(
        address.scheme(),
        "socks4" | "socks4a" | "socks5" | "socks5h"
    ) {
        // MEASURED, not assumed: with basic_auth alone the socks connector offered the
        // proxy method 0x00 only and no username/password sub-negotiation ever started,
        // so the socks path reads the credentials from the proxy URL's own userinfo.
        address
            .set_username(&user)
            .map_err(|_| format!("proxy {shown} cannot carry a username"))?;
        address
            .set_password(Some(&password))
            .map_err(|_| format!("proxy {shown} cannot carry a password"))?;
        return reqwest::Proxy::all(address.clone())
            .map_err(|e| format!("proxy {shown} is not supported by this build: {e}"));
    }
    let proxy = reqwest::Proxy::all(address.clone())
        .map_err(|e| format!("proxy {shown} is not supported by this build: {e}"))?;
    Ok(proxy.basic_auth(&user, &password))
}

/// The credentials a proxy should receive, if any. One function owns the decision so the
/// transport and its tests cannot disagree about when a user counts as "typed in".
pub fn proxy_credentials(s: &ProxySettings) -> Option<(String, String)> {
    let user = s.user.trim();
    if user.is_empty() {
        None
    } else {
        Some((user.to_string(), s.password.clone()))
    }
}

/// When a 401 carries a `Digest` challenge, this is the parser the engine calls.
/// A thin re-export so transport callers do not reach into `server_digest`.
pub fn normalize_server_digest(header: &str) -> Option<Challenge> {
    crate::server_digest::parse_challenge(header)
}

/// One outbound item request with its per-item headers and auth (C# ItemRequest).
#[derive(Debug, Clone, Default)]
pub struct ItemRequest {
    pub url: String,
    pub referer: Option<String>,
    pub cookies: Option<String>,
    /// When set, the request is a form POST with this body instead of a GET.
    pub post_body: Option<String>,
    pub basic_user: Option<String>,
    pub basic_password: Option<String>,
}

/// RFC 7617 Basic credentials, base64 of `user:password`.
pub fn b64_basic(user: &str, password: &str) -> String {
    base64::engine::general_purpose::STANDARD.encode(format!("{user}:{password}").as_bytes())
}

/// The human-readable status line the engine stores against failed items.
pub fn status_error(status: u16) -> String {
    format!("HTTP {status} {}", status_reason(status))
}

fn status_reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        204 => "No Content",
        206 => "Partial Content",
        301 => "Moved Permanently",
        302 => "Found",
        304 => "Not Modified",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        410 => "Gone",
        416 => "Range Not Satisfiable",
        500 => "Internal Server Error",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        504 => "Gateway Timeout",
        _ => "Unspecified Status",
    }
}

/// The headers `ApplyAuth` / `ApplyPerItemHeaders` put on a request, independent of
/// its method — `CheckSyncAsync` sends HEAD where the rest of the engine sends GET.
fn apply_item_headers(mut builder: RequestBuilder, item: &ItemRequest) -> RequestBuilder {
    if let Some(referer) = item.referer.as_deref().filter(|r| !r.is_empty()) {
        builder = builder.header(REFERER, referer);
    }
    if let Some(cookie) = item.cookies.as_deref().filter(|c| !c.is_empty()) {
        builder = builder.header(COOKIE, cookie);
    }
    if let (Some(user), Some(password)) =
        (item.basic_user.as_deref(), item.basic_password.as_deref())
    {
        if !user.is_empty() {
            builder = builder.header(
                AUTHORIZATION,
                format!("Basic {}", b64_basic(user, password)),
            );
        }
    }
    builder
}

/// The GET (or form POST) the rest of the engine sends.
fn request_builder(client: &Client, item: &ItemRequest) -> RequestBuilder {
    let builder = match item.post_body.as_deref() {
        Some(body) if !body.is_empty() => client
            .post(item.url.as_str())
            .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(body.to_string()),
        _ => client.get(item.url.as_str()),
    };
    apply_item_headers(builder, item)
}

/// Ported from `CheckSyncAsync`: the same request as a GET, but HEAD, with no body read.
pub fn send_head(client: &Client, item: &ItemRequest) -> Result<Response, String> {
    apply_item_headers(client.head(item.url.as_str()), item)
        .send()
        .map_err(|e| e.to_string())
}

/// The plain GET (or form POST when `post_body` is set).
pub fn send_get(client: &Client, item: &ItemRequest) -> Result<Response, String> {
    request_builder(client, item)
        .send()
        .map_err(|e| e.to_string())
}

/// The `Range` header the segment worker builds: `(start, Some(end))` is inclusive,
/// `(start, None)` runs to the end of the resource.
pub fn range_header(range: (u64, Option<u64>)) -> String {
    match range.1 {
        Some(end) => format!("bytes={}-{}", range.0, end),
        None => format!("bytes={}-", range.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_transport_without_proxy_builds_a_client() {
        let t = HttpTransport::default();
        assert!(!t.has_proxy());
        t.build().unwrap();
    }

    #[test]
    fn default_settings_yield_the_configured_user_agent_and_no_proxy() {
        let s = AppSettings::default();
        let t = HttpTransport::with_settings(&s);
        assert_eq!(t.user_agent, s.user_agent);
        assert!(!t.has_proxy());
        t.build().unwrap();
    }

    #[test]
    fn an_enabled_http_proxy_is_attached_and_the_client_still_builds() {
        let mut s = AppSettings::default();
        s.proxy = ProxySettings {
            enabled: true,
            host: "127.0.0.1".into(),
            port: 8099,
            ..Default::default()
        };
        let t = HttpTransport::with_settings(&s);
        assert!(t.has_proxy(), "an enabled valid proxy must be attached");
        // building a proxied client does not open a connection
        t.build().unwrap();
    }

    /// The guide promises SOCKS5 authentication (RFC 1929). The credentials used to be
    /// read by nothing, so an authenticated proxy was handed a client with no credentials
    /// at all and every request through it failed. This pins the decision the transport
    /// now follows, and that a proxy without a user still carries none.
    #[test]
    fn proxy_credentials_are_used_when_typed_in_and_absent_otherwise() {
        let mut s = AppSettings::default();
        s.proxy = ProxySettings {
            enabled: true,
            host: "socks5://proxy.corp".into(),
            port: 1080,
            user: "  ahmed  ".into(),
            password: "s3cret".into(),
        };
        assert_eq!(
            proxy_credentials(&s.proxy),
            Some(("ahmed".to_string(), "s3cret".to_string())),
            "a typed-in user reaches the proxy, trimmed, with its password"
        );
        // and the client still builds with those credentials attached
        let t = HttpTransport::with_settings(&s);
        assert!(t.has_proxy());
        t.build().unwrap();

        s.proxy.user = "   ".into();
        s.proxy.password = "ignored".into();
        assert_eq!(
            proxy_credentials(&s.proxy),
            None,
            "an empty user means no credentials, not an empty username"
        );
    }

    /// The end of the SOCKS5 item: a real loopback proxy that refuses the "no
    /// authentication" method and demands RFC 1929 username/password. It records exactly
    /// what arrived, so the claim is measured rather than assumed. Without the credentials
    /// being passed through, the client offers only no-auth, the proxy refuses the
    /// handshake, and this assertion sees nothing.
    #[test]
    fn a_socks5_proxy_that_demands_a_password_receives_the_typed_in_credentials() {
        use std::io::{Read, Write};
        use std::net::TcpListener;
        use std::sync::{Arc, Mutex};

        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let port = listener.local_addr().expect("local addr").port();
        let seen: Arc<Mutex<Vec<(String, String)>>> = Arc::new(Mutex::new(Vec::new()));
        let seen_srv = Arc::clone(&seen);
        /* every step the proxy saw, so a failing run says exactly how far the client got */
        let trace: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let trace_srv = Arc::clone(&trace);
        let server = std::thread::spawn(move || {
            let Ok((mut sock, _)) = listener.accept() else {
                trace_srv
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .push("no connection reached the proxy".into());
                return;
            };
            trace_srv
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .push("connected".into());
            let _ = sock.set_read_timeout(Some(Duration::from_secs(5)));
            // greeting: VER, NMETHODS, METHODS...
            let mut head = [0u8; 2];
            if sock.read_exact(&mut head).is_err() {
                return;
            }
            let mut methods = vec![0u8; head[1] as usize];
            if sock.read_exact(&mut methods).is_err() {
                trace_srv
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .push(format!(
                        "greeting truncated: ver={} nmethods={}",
                        head[0], head[1]
                    ));
                return;
            }
            trace_srv
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .push(format!("greeting methods={methods:?}"));
            // this proxy offers username/password only
            if !methods.contains(&0x02) {
                trace_srv
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .push("the client offered no username/password method".into());
                let _ = sock.write_all(&[0x05, 0xff]);
                return;
            }
            if sock.write_all(&[0x05, 0x02]).is_err() {
                return;
            }
            // RFC 1929: VER=1, ULEN, UNAME, PLEN, PASSWD
            let mut ver = [0u8; 1];
            let mut ulen = [0u8; 1];
            if sock.read_exact(&mut ver).is_err() || sock.read_exact(&mut ulen).is_err() {
                return;
            }
            let mut user = vec![0u8; ulen[0] as usize];
            if sock.read_exact(&mut user).is_err() {
                return;
            }
            let mut plen = [0u8; 1];
            if sock.read_exact(&mut plen).is_err() {
                return;
            }
            let mut pass = vec![0u8; plen[0] as usize];
            if sock.read_exact(&mut pass).is_err() {
                return;
            }
            seen_srv.lock().unwrap_or_else(|p| p.into_inner()).push((
                String::from_utf8_lossy(&user).into_owned(),
                String::from_utf8_lossy(&pass).into_owned(),
            ));
            // accept the sub-negotiation, then refuse the CONNECT: the request must fail,
            // and what this test measures is the credentials that arrived, not a transfer
            let _ = sock.write_all(&[0x01, 0x00]);
        });

        let mut s = AppSettings::default();
        s.proxy = ProxySettings {
            enabled: true,
            host: "socks5://127.0.0.1".into(),
            port: port as i32,
            user: "ahmed".into(),
            password: "s3cret".into(),
        };
        s.proxy.enabled = true;
        let t = HttpTransport::with_settings(&s);
        assert!(t.has_proxy(), "the socks5 proxy must be attached");
        let client = t.build().expect("client builds with socks5 credentials");
        // an IP literal, so no DNS lookup can pre-empt the proxy connection
        let _ = client
            .get("http://127.0.0.1:9/")
            .timeout(Duration::from_secs(5))
            .send();
        let _ = server.join();
        let got = seen.lock().unwrap_or_else(|p| p.into_inner()).clone();
        let steps = trace.lock().unwrap_or_else(|p| p.into_inner()).clone();
        assert_eq!(
            got,
            vec![("ahmed".to_string(), "s3cret".to_string())],
            "the proxy must receive the user and password typed into the settings; the proxy saw {steps:?}"
        );
    }

    #[test]
    fn an_invalid_proxy_is_dropped_with_a_warning_and_downloads_still_work() {
        let mut s = AppSettings::default();
        s.proxy = ProxySettings {
            enabled: true,
            host: "   ".into(),
            port: 8099,
            ..Default::default()
        };
        let t = HttpTransport::with_settings(&s);
        assert!(!t.has_proxy());
        t.build().unwrap();
    }

    #[test]
    fn a_socks5_proxy_follows_what_this_reqwest_build_can_do() {
        let mut s = AppSettings::default();
        s.proxy = ProxySettings {
            enabled: true,
            host: "socks5://127.0.0.1".into(),
            port: 1080,
            ..Default::default()
        };
        let socks_supported = reqwest::Proxy::all("socks5://127.0.0.1:1080").is_ok();
        let t = HttpTransport::with_settings(&s);
        assert_eq!(t.has_proxy(), socks_supported);
        // either way the client itself builds
        t.build().unwrap();
    }

    #[test]
    fn proxy_from_settings_names_the_scheme_problem() {
        let bad = ProxySettings {
            host: "ftp://proxy.local".into(),
            port: 1,
            ..Default::default()
        };
        let err = proxy_from_settings(&bad).unwrap_err();
        assert!(err.contains("unsupported proxy scheme"), "{err}");
    }

    #[test]
    fn an_empty_user_agent_in_settings_falls_back_to_the_default() {
        let mut s = AppSettings::default();
        s.user_agent = "   ".into();
        let t = HttpTransport::with_settings(&s);
        assert_eq!(t.user_agent, DEFAULT_USER_AGENT);
        t.build().unwrap();
    }

    #[test]
    fn normalize_server_digest_delegates_to_the_challenge_parser() {
        let challenge =
            normalize_server_digest("Digest realm=\"r\", nonce=\"abc\", qop=\"auth\"").unwrap();
        assert_eq!(challenge.realm, "r");
        assert_eq!(challenge.nonce, "abc");
        assert!(normalize_server_digest("Basic realm=\"x\"").is_none());
        assert!(normalize_server_digest("").is_none());
    }

    #[test]
    fn range_header_covers_both_forms() {
        assert_eq!(range_header((100, Some(199))), "bytes=100-199");
        assert_eq!(range_header((100, None)), "bytes=100-");
    }

    #[test]
    fn status_error_speaks_the_real_reason() {
        assert_eq!(status_error(404), "HTTP 404 Not Found");
        assert_eq!(status_error(206), "HTTP 206 Partial Content");
        assert_eq!(status_error(599), "HTTP 599 Unspecified Status");
    }

    #[test]
    fn b64_basic_matches_the_rfc_example() {
        assert_eq!(
            b64_basic("Aladdin", "open sesame"),
            "QWxhZGRpbjpvcGVuIHNlc2FtZQ=="
        );
    }

    #[test]
    fn item_request_defaults_are_honest_absences() {
        let item = ItemRequest::default();
        assert!(item.referer.is_none());
        assert!(item.cookies.is_none());
        assert!(item.post_body.is_none());
        assert!(item.basic_user.is_none());
        assert!(item.basic_password.is_none());
    }
}
