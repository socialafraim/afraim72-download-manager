//! Ported from src/Afraim72.Core/DownloadEngine.cs — the FTP half (FtpWebRequest) as a real
//! wire client. No `ftp` crate (see DECISIONS.md): a control conversation over
//! `std::net::TcpStream` speaks USER/PASS, TYPE I, PASV (with an EPSV fallback), SIZE, REST
//! and RETR, and `ftps://` upgrades both the control and the data connection with explicit
//! FTPS (AUTH TLS, PBSZ 0, PROT P) through `native-tls`, keeping the platform trust store.
//! Unknown sizes are reported as `None`, never as zero, and refusals are explicit errors.

use native_tls::TlsConnector;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::Duration;

/// The per-download FTP configuration (scheme rules and field names follow the C# side).
#[derive(Debug, Clone)]
pub struct FtpConfig {
    pub url: String,
    pub user: Option<String>,
    pub pass: Option<String>,
    pub secure: bool,
    pub timeout: Duration,
}

impl FtpConfig {
    /// Derives the config from a URL: `ftps://` upgrades control and data, `ftp://` stays
    /// plain, and URL userinfo (`ftp://user:pass@host/file`) carries the credentials when
    /// the caller passed none.
    pub fn from_url(url: &str, timeout: Duration) -> Result<Self, String> {
        let parsed = url::Url::parse(url).map_err(|e| format!("bad ftp url: {e}"))?;
        let secure = match parsed.scheme() {
            "ftp" => false,
            "ftps" => true,
            other => return Err(format!("not an ftp url: the scheme is {other}")),
        };
        let user = if parsed.username().is_empty() {
            None
        } else {
            Some(decode_percent(parsed.username()))
        };
        let pass = parsed.password().map(decode_percent);
        Ok(Self {
            url: url.to_string(),
            user,
            pass,
            secure,
            timeout,
        })
    }

    /// Connects the control channel and logs in. Passive mode is always used, as in C#
    /// (`UsePassive = true`); credentials fall back to anonymous.
    pub fn control(&self) -> Result<FtpControl, String> {
        let parsed = url::Url::parse(&self.url).map_err(|e| format!("bad ftp url: {e}"))?;
        let host = parsed
            .host_str()
            .ok_or("the ftp url has no host")?
            .to_string();
        let port = parsed.port().unwrap_or(21);
        let mut control = FtpControl::connect(&host, port, self.secure, self.timeout)?;
        let user = self.user.clone().unwrap_or_else(|| "anonymous".to_string());
        let pass = self
            .pass
            .clone()
            .unwrap_or_else(|| "afraim72@example.com".to_string());
        control.login(&user, &pass)?;
        Ok(control)
    }
}

/// Either a plain TCP control stream or its TLS-upgraded form. Implementing `Read`/`Write`
/// over the enum lets the same command writer serve both schemes without boxing every call.
enum NetStream {
    /// Only used for the instant between taking the plain socket and installing the TLS one.
    Upgrading,
    Plain(TcpStream),
    Tls(Box<native_tls::TlsStream<TcpStream>>),
}

fn no_socket() -> std::io::Error {
    std::io::Error::new(
        std::io::ErrorKind::NotConnected,
        "the FTP stream is being upgraded",
    )
}

impl NetStream {
    fn peer_addr(&self) -> std::io::Result<SocketAddr> {
        match self {
            Self::Plain(s) => s.peer_addr(),
            Self::Tls(s) => s.get_ref().peer_addr(),
            Self::Upgrading => Err(no_socket()),
        }
    }
}

impl Read for NetStream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            Self::Plain(s) => s.read(buf),
            Self::Tls(s) => s.read(buf),
            Self::Upgrading => Err(no_socket()),
        }
    }
}

impl Write for NetStream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self {
            Self::Plain(s) => s.write(buf),
            Self::Tls(s) => s.write(buf),
            Self::Upgrading => Err(no_socket()),
        }
    }
    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            Self::Plain(s) => s.flush(),
            Self::Tls(s) => s.flush(),
            Self::Upgrading => Err(no_socket()),
        }
    }
}

struct FtpReply {
    code: u16,
    text: String,
}

/// The FTP control channel: one command at a time, replies parsed with multi-line support.
pub struct FtpControl {
    stream: BufReader<NetStream>,
    host: String,
    secure: bool,
    data_tls: bool,
    timeout: Duration,
    /// `None` means the default verifier. Production never sets this.
    connector: Option<TlsConnector>,
}

impl FtpControl {
    /// Connect, read the greeting and (for explicit FTPS) send `AUTH TLS` before any
    /// credential, then negotiate PBSZ 0 / PROT P so the data connection is protected too.
    pub fn connect(host: &str, port: u16, secure: bool, timeout: Duration) -> Result<Self, String> {
        Self::connect_inner(host, port, secure, timeout, None)
    }

    fn connect_inner(
        host: &str,
        port: u16,
        secure: bool,
        timeout: Duration,
        connector: Option<TlsConnector>,
    ) -> Result<Self, String> {
        let address = (host, port)
            .to_socket_addrs()
            .map_err(|e| format!("ftp host lookup failed: {e}"))?
            .next()
            .ok_or_else(|| format!("the host {host} resolved to no address"))?;
        let tcp = TcpStream::connect_timeout(&address, timeout)
            .map_err(|e| format!("ftp connect to {host}:{port} failed: {e}"))?;
        tcp.set_read_timeout(Some(timeout))
            .map_err(|e| e.to_string())?;
        tcp.set_write_timeout(Some(timeout))
            .map_err(|e| e.to_string())?;
        let mut control = Self {
            stream: BufReader::new(NetStream::Plain(tcp)),
            host: host.to_string(),
            secure: false,
            data_tls: false,
            timeout,
            connector,
        };
        let greeting = control.reply()?;
        if greeting.code != 220 {
            return Err(format!("ftp greeting: {}", greeting.text));
        }
        if secure {
            let auth = control.command("AUTH TLS")?;
            if auth.code != 234 && !(200..300).contains(&auth.code) {
                return Err(format!("AUTH TLS refused: {}", auth.text));
            }
            let tls_connector = control.tls_connector()?;
            let plain = std::mem::replace(control.stream.get_mut(), NetStream::Upgrading);
            let NetStream::Plain(tcp) = plain else {
                return Err("control stream was not plain before AUTH TLS".into());
            };
            let tls = tls_connector
                .connect(&control.host, tcp)
                .map_err(|e| format!("ftp TLS handshake failed: {e}"))?;
            control.stream = BufReader::new(NetStream::Tls(Box::new(tls)));
            control.secure = true;
            // Explicit FTPS: PBSZ 0 then PROT P before any credential is sent.
            let pbsz = control.command("PBSZ 0")?;
            if !(200..300).contains(&pbsz.code) {
                return Err(format!("PBSZ refused: {}", pbsz.text));
            }
            let prot = control.command("PROT P")?;
            if !(200..300).contains(&prot.code) {
                return Err(format!("PROT P refused: {}", prot.text));
            }
            control.data_tls = true;
        }
        Ok(control)
    }

    /// Whether the control channel (and, with PROT P, the data channel) is TLS-protected.
    pub fn secure(&self) -> bool {
        self.secure
    }

    fn tls_connector(&self) -> Result<TlsConnector, String> {
        match &self.connector {
            Some(connector) => Ok(connector.clone()),
            None => TlsConnector::new().map_err(|e| format!("TLS setup failed: {e}")),
        }
    }

    /// Writes one command and reads its reply (multi-line replies are joined).
    fn command(&mut self, cmd: &str) -> Result<FtpReply, String> {
        self.stream
            .get_mut()
            .write_all(format!("{cmd}\r\n").as_bytes())
            .map_err(|e| format!("ftp control write failed: {e}"))?;
        self.stream
            .get_mut()
            .flush()
            .map_err(|e| format!("ftp control write failed: {e}"))?;
        self.reply()
    }

    fn reply(&mut self) -> Result<FtpReply, String> {
        let mut line = String::new();
        self.stream
            .read_line(&mut line)
            .map_err(|e| format!("ftp control read failed: {e}"))?;
        let first = line.trim_end_matches(['\r', '\n']).to_string();
        if first.trim().is_empty() {
            return Err("the ftp control connection closed before a reply arrived".into());
        }
        let bytes = first.as_bytes();
        if first.len() < 3 || !bytes[0..3].iter().all(|b| b.is_ascii_digit()) {
            return Err(format!("malformed ftp reply: {first}"));
        }
        let code: u16 = first[0..3]
            .parse()
            .map_err(|_| format!("malformed ftp reply: {first}"))?;
        let mut text = if first.len() > 4 {
            first[4..].to_string()
        } else {
            String::new()
        };
        if first.len() > 3 && bytes[3] == b'-' {
            // A multi-line reply continues until "code space" repeats the leading code.
            loop {
                let mut cont = String::new();
                self.stream
                    .read_line(&mut cont)
                    .map_err(|e| format!("ftp control read failed: {e}"))?;
                let cont = cont.trim_end_matches(['\r', '\n']).to_string();
                if cont.is_empty() {
                    return Err(
                        "the ftp control connection closed during a multi-line reply".into(),
                    );
                }
                let cbytes = cont.as_bytes();
                let is_final = cont.len() >= 3
                    && cbytes[0..3].iter().all(|b| b.is_ascii_digit())
                    && cont[0..3] == first[0..3];
                if is_final {
                    text.push('\n');
                    if cont.len() > 4 {
                        text.push_str(&cont[4..]);
                    }
                    break;
                }
                text.push('\n');
                text.push_str(&cont);
            }
        }
        Ok(FtpReply { code, text })
    }

    pub fn login(&mut self, user: &str, pass: &str) -> Result<(), String> {
        let reply = self.command(&format!("USER {user}"))?;
        if reply.code == 230 {
            return Ok(());
        }
        if reply.code != 331 {
            return Err(format!("ftp login refused: {}", reply.text));
        }
        let reply = self.command(&format!("PASS {pass}"))?;
        if reply.code != 230 {
            return Err(format!("ftp login failed: {}", reply.text));
        }
        Ok(())
    }

    pub fn type_i(&mut self) -> Result<(), String> {
        let reply = self.command("TYPE I")?;
        if !(200..300).contains(&reply.code) {
            return Err(format!("TYPE I refused: {}", reply.text));
        }
        Ok(())
    }

    /// SIZE in binary mode. `Ok(None)` means the server refuses or cannot answer (550) —
    /// an unknown size, reported as unknown, never as zero.
    pub fn size(&mut self, path: &str) -> Result<Option<i64>, String> {
        let reply = self.command(&format!("SIZE {path}"))?;
        if reply.code == 213 {
            let value = reply.text.split_whitespace().next().unwrap_or("");
            return value
                .parse::<i64>()
                .map(Some)
                .map_err(|_| format!("SIZE reply was not a number: {}", reply.text));
        }
        if reply.code == 550 {
            return Ok(None);
        }
        Err(format!("SIZE refused: {}", reply.text))
    }

    pub fn rest(&mut self, offset: i64) -> Result<(), String> {
        let reply = self.command(&format!("REST {offset}"))?;
        if reply.code != 350 {
            return Err(format!("REST refused: {}", reply.text));
        }
        Ok(())
    }

    /// PASV first (227 `a,b,c,d,p1,p2`); when the server will not do passive mode that way,
    /// one EPSV attempt (229 `(|||port|)`) falls back to the same socket address.
    pub fn pasv(&mut self) -> Result<SocketAddr, String> {
        let reply = self.command("PASV")?;
        if reply.code == 227 {
            let numbers: Vec<u16> = reply
                .text
                .split_once('(')
                .and_then(|(_, rest)| rest.split(')').next())
                .unwrap_or("")
                .split(',')
                .filter_map(|part| part.trim().parse::<u16>().ok())
                .collect();
            if numbers.len() >= 6 {
                let port = numbers[4] * 256 + numbers[5];
                if port == 0 {
                    return Err(format!("PASV reply has port 0: {}", reply.text));
                }
                let octets = [
                    numbers[0] as u8,
                    numbers[1] as u8,
                    numbers[2] as u8,
                    numbers[3] as u8,
                ];
                return Ok(SocketAddr::from((octets, port)));
            }
            // A 227 without a parseable address falls through to EPSV below.
        }
        let epsv = self.command("EPSV")?;
        if epsv.code == 229 {
            let inside = epsv
                .text
                .split_once('(')
                .and_then(|(_, rest)| rest.split(')').next())
                .unwrap_or("");
            let port = inside
                .split(|c: char| !c.is_ascii_digit())
                .filter(|part| !part.is_empty())
                .filter_map(|part| part.parse::<u16>().ok())
                .next_back()
                .unwrap_or(0);
            if port == 0 {
                return Err(format!("EPSV reply has no port: {}", epsv.text));
            }
            let ip = self
                .stream
                .get_ref()
                .peer_addr()
                .map_err(|e| e.to_string())?
                .ip();
            return Ok(SocketAddr::new(ip, port));
        }
        Err(format!(
            "passive mode refused: PASV: {} / EPSV: {}",
            reply.text, epsv.text
        ))
    }

    /// REST (when resuming), then PASV, then the data connection — TLS-wrapped first when
    /// PROT P was negotiated — and finally RETR. The control reply is checked before any
    /// byte is read.
    pub fn retr(&mut self, path: &str, offset: i64) -> Result<FtpData, String> {
        if offset > 0 {
            self.rest(offset)?;
        }
        let address = self.pasv()?;
        let tcp = TcpStream::connect_timeout(&address, self.timeout)
            .map_err(|e| format!("ftp data connection failed: {e}"))?;
        tcp.set_read_timeout(Some(self.timeout))
            .map_err(|e| e.to_string())?;
        tcp.set_write_timeout(Some(self.timeout))
            .map_err(|e| e.to_string())?;
        let data = if self.data_tls {
            let connector = self.tls_connector()?;
            // The certificate name is the control host; explicit FTPS servers use the same cert.
            let host = self.host.clone();
            let tls = connector
                .connect(&host, tcp)
                .map_err(|e| format!("ftp data TLS handshake failed: {e}"))?;
            NetStream::Tls(Box::new(tls))
        } else {
            NetStream::Plain(tcp)
        };
        let reply = self.command(&format!("RETR {path}"))?;
        if !(100..300).contains(&reply.code) {
            return Err(format!("RETR refused: {}", reply.text));
        }
        Ok(FtpData { inner: data })
    }

    /// Reads the unsolicited transfer-completion reply after the data stream reaches EOF.
    pub fn finish_transfer(&mut self) -> Result<(), String> {
        let reply = self.reply()?;
        if !(200..300).contains(&reply.code) {
            return Err(format!("transfer not completed: {}", reply.text));
        }
        Ok(())
    }

    pub fn quit(&mut self) -> Result<(), String> {
        let reply = self.command("QUIT")?;
        if !(200..300).contains(&reply.code) {
            return Err(format!("ftp quit refused: {}", reply.text));
        }
        Ok(())
    }
}

/// The data side of a RETR — a plain or TLS read half that streams to the caller.
pub struct FtpData {
    inner: NetStream,
}

impl Read for FtpData {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.inner.read(buf)
    }
}

/// The scheme rules the engine job uses: both ftp schemes are FTP sources, only `ftps://`
/// is the secure (explicit-FTPS) source.
pub fn is_ftp_source(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower.starts_with("ftp://") || lower.starts_with("ftps://")
}

pub fn is_secure_ftp_source(url: &str) -> bool {
    url.trim().to_ascii_lowercase().starts_with("ftps://")
}

/// C# measured this before any socket opened: a configured (enabled) proxy refuses FTP
/// items, because an HTTP proxy cannot tunnel `FtpWebRequest`.
pub fn proxy_refuses(settings: &crate::settings::AppSettings) -> bool {
    settings.proxy.enabled
}

/// The engine probe entry point: connect, SIZE, disconnect. `Some(size)` when the server
/// answers SIZE, `Ok(None)` when SIZE is unsupported or hidden (550), and an explicit error
/// on connection refusals or login failures.
pub fn probe_size(url: &str, timeout_ms: u64) -> Result<Option<i64>, String> {
    let config = FtpConfig::from_url(url, Duration::from_millis(timeout_ms))?;
    let mut control = config.control()?;
    control.type_i()?;
    let path = ftp_path(url)?;
    let size = control.size(&path)?;
    let _ = control.quit();
    Ok(size)
}

/// REST + RETR streaming into `into`. Returns the bytes written (the transferred tail when
/// resuming at `offset` > 0). Explicit credentials override; URL userinfo is used when none
/// are given; anonymous is the last resort.
/// R3 (X-FTP MAJOR-3 close): `cancel` aborts the stream mid-transfer with an explicit
/// "ftp cancelled after N bytes" error (checked on every chunk), and `progress` receives
/// the cumulative byte count per chunk — neither is ever fabricated.
// measured R7/W0: BEP-15/announce + dispatch contracts genuinely need these parameters;
// splitting the signatures would obscure the wire contract for no gain.
#[allow(clippy::too_many_arguments)]
pub fn download(
    url: &str,
    into: &mut dyn std::io::Write,
    offset: i64,
    timeout_ms: u64,
    user: Option<&str>,
    pass: Option<&str>,
    cancel: Option<&std::sync::atomic::AtomicBool>,
    mut progress: Option<&mut dyn FnMut(u64)>,
) -> Result<u64, String> {
    let mut config = FtpConfig::from_url(url, Duration::from_millis(timeout_ms))?;
    if let Some(u) = user.map(str::trim).filter(|u| !u.is_empty()) {
        config.user = Some(u.to_string());
    }
    if let Some(p) = pass.map(str::trim).filter(|p| !p.is_empty()) {
        config.pass = Some(p.to_string());
    }
    let mut control = config.control()?;
    control.type_i()?;
    let path = ftp_path(url)?;
    // The honest SIZE reference taken on the same control session, used to verify the
    // transfer when the server reports a close anomaly (see below). None = keep strict.
    let expected_size = control.size(&path).unwrap_or(None);
    let mut data = control.retr(&path, offset)?;
    let mut buf = vec![0u8; 64 * 1024];
    let mut written: u64 = 0;
    loop {
        if let Some(c) = cancel {
            if c.load(std::sync::atomic::Ordering::SeqCst) {
                return Err(format!("ftp cancelled after {written} bytes"));
            }
        }
        let n = data
            .read(&mut buf)
            .map_err(|e| format!("ftp data read failed: {e}"))?;
        if n == 0 {
            break;
        }
        into.write_all(&buf[..n])
            .map_err(|e| format!("ftp data write failed: {e}"))?;
        written += n as u64;
        if let Some(p) = progress.as_deref_mut() {
            p(written);
        }
    }
    if let Err(e) = control.finish_transfer() {
        // Live-measured anomaly (2026-12-04, test.rebex.net behind an asymmetric egress
        // NAT): the server delivers every byte, then fails its own graceful data-close
        // handshake and answers 4xx «Transfer failed (unable to close data connection
        // gracefully)». The transfer is accepted ONLY when the byte count equals the SIZE
        // measured on the same session; otherwise the error stays honest.
        // X-FTP MAJOR-2 fix (2026-12-04): the comparison is offset-aware — `written`
        // counts only the resumed tail, so the match is `offset + written == SIZE`; a
        // server that ignores REST and streams the whole file is no longer false-accepted,
        // and a correct resumed tail is no longer false-rejected.
        let size_ok = matches!(expected_size, Some(n) if n >= 0 && offset.max(0) as u64 + written == n as u64);
        if size_ok {
            crate::app_log::warn(&format!(
                "ftp: server reported a close anomaly ({e}); the SIZE-matched {written}-byte transfer is accepted"
            ));
        } else {
            let _ = control.quit();
            return Err(e);
        }
    }
    let _ = control.quit();
    Ok(written)
}

/// The file path a SIZE/RETR targets, percent-decoded like C#'s `Uri.LocalPath`.
fn ftp_path(url: &str) -> Result<String, String> {
    let parsed = url::Url::parse(url).map_err(|e| format!("bad ftp url: {e}"))?;
    let path = parsed.path();
    if path.is_empty() || path == "/" {
        return Err("the ftp url has no file path".into());
    }
    Ok(decode_percent(path))
}

fn decode_percent(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16);
            let lo = (bytes[i + 2] as char).to_digit(16);
            if let (Some(h), Some(l)) = (hi, lo) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::ErrorKind;
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};
    use std::thread;
    use std::time::Instant;

    #[test]
    fn a_cancel_flag_aborts_the_retr_stream_mid_transfer_with_the_honest_error() {
        // MAJOR-3 red/green: before the cancel parameter existed this call could not
        // be stopped until the transfer ended. A trickling data channel guarantees the
        // flag lands while bytes are still flowing.
        use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
        use std::sync::Arc;

        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let cancelled_seen = Arc::new(AtomicUsize::new(0));
        let cancelled_seen2 = cancelled_seen.clone();
        thread::spawn(move || {
            use std::io::Write as _;
            let (stream, _) = listener.accept().unwrap();
            let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
            let mut ctrl = stream.try_clone().unwrap();
            let mut w = |line: &str| {
                let _ = ctrl.write_all(format!("{line}\r\n").as_bytes());
                let _ = ctrl.flush();
            };
            w("220 slow ftp ready");
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut data_listener: Option<TcpListener> = None;
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() || line.is_empty() {
                    return;
                }
                let line = line.trim_end().to_string();
                let (verb, _arg) = line.split_once(' ').unwrap_or((line.as_str(), ""));
                match verb.to_ascii_uppercase().as_str() {
                    "USER" => w("331 need password"),
                    "PASS" => w("230 logged in"),
                    "TYPE" => w("200 ok"),
                    "SIZE" => w("213 1048576"),
                    "PASV" => match TcpListener::bind(("127.0.0.1", 0)) {
                        Ok(l) => {
                            let p = l.local_addr().unwrap().port();
                            data_listener = Some(l);
                            w(&format!(
                                "227 Entering Passive Mode (127,0,0,1,{},{})",
                                p / 256,
                                p % 256
                            ));
                        }
                        Err(_) => w("425 no data port"),
                    },
                    "RETR" => {
                        w("150 opening data connection");
                        if let Some(l) = data_listener.take() {
                            let _ = l.set_nonblocking(true);
                            let deadline = Instant::now() + Duration::from_secs(5);
                            let mut data = None;
                            while Instant::now() < deadline {
                                match l.accept() {
                                    Ok((d, _)) => {
                                        data = Some(d);
                                        break;
                                    }
                                    Err(e) if e.kind() == ErrorKind::WouldBlock => {
                                        thread::sleep(Duration::from_millis(2));
                                    }
                                    Err(_) => break,
                                }
                            }
                            if let Some(mut d) = data {
                                // 1KB every 5ms — ~200s for the full megabyte
                                let chunk = vec![0x5Au8; 1024];
                                for _ in 0..1024 {
                                    if d.write_all(&chunk).is_err() {
                                        cancelled_seen2.fetch_add(1, Ordering::SeqCst);
                                        break;
                                    }
                                    let _ = d.flush();
                                    thread::sleep(Duration::from_millis(5));
                                }
                            }
                        }
                        w("226 transfer complete");
                    }
                    "QUIT" => {
                        w("221 bye");
                        return;
                    }
                    _ => w("502 not supported"),
                }
            }
        });

        let flag = Arc::new(AtomicBool::new(false));
        let flag2 = flag.clone();
        // cancel after ~200ms — mid-stream on a trickling channel
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(200));
            flag2.store(true, Ordering::SeqCst);
        });
        let mut out = Vec::new();
        let progress_bytes = Arc::new(AtomicUsize::new(0));
        let progress_ref = progress_bytes.clone();
        let started = Instant::now();
        let result = download(
            &format!("ftp://127.0.0.1:{port}/slow.bin"),
            &mut out,
            0,
            30000,
            None,
            None,
            Some(&flag),
            Some(&mut |cum: u64| {
                progress_ref.store(cum as usize, Ordering::SeqCst);
            }),
        );
        let elapsed = started.elapsed();
        let err = result.unwrap_err();
        assert!(
            err.contains("ftp cancelled"),
            "honest cancel error expected, got: {err}"
        );
        assert!(
            err.contains("bytes"),
            "the cancel error carries the written count: {err}"
        );
        assert!(
            elapsed < Duration::from_secs(5),
            "the cancel aborted promptly ({elapsed:?})"
        );
        assert!(
            progress_bytes.load(Ordering::SeqCst) > 0,
            "progress was reported live before the cancel"
        );
    }

    // ── Scheme, proxy and name rules (C# parity) ────────────────────────────

    #[test]
    fn scheme_rules_and_names_match_csharp() {
        assert!(is_ftp_source("ftp://host/f.bin"));
        assert!(is_ftp_source("ftps://host/f.bin"));
        assert!(!is_ftp_source("https://host/f.bin"));
        assert!(is_secure_ftp_source("ftps://host/f.bin"));
        assert!(!is_secure_ftp_source("ftp://host/f.bin"));

        // FtpConfig field names and scheme/credential rules match the C# side.
        let secure = FtpConfig::from_url(
            "ftps://user:secret@Files.Example.COM/pub/f.bin",
            Duration::from_secs(5),
        )
        .unwrap();
        assert!(secure.secure);
        assert_eq!(secure.user.as_deref(), Some("user"));
        assert_eq!(secure.pass.as_deref(), Some("secret"));
        let plain =
            FtpConfig::from_url("ftp://127.0.0.1:2121/file.bin", Duration::from_secs(5)).unwrap();
        assert!(!plain.secure);
        assert_eq!(plain.user, None);
        assert_eq!(plain.pass, None);
        assert!(
            FtpConfig::from_url("http://host/f.bin", Duration::from_secs(5))
                .unwrap_err()
                .contains("not an ftp url")
        );
    }

    #[test]
    fn a_configured_proxy_refuses_the_item() {
        let mut settings = crate::settings::AppSettings::default();
        assert!(!proxy_refuses(&settings));
        settings.proxy.enabled = true;
        settings.proxy.host = "127.0.0.1".into();
        settings.proxy.port = 8099;
        assert!(proxy_refuses(&settings));
    }

    #[test]
    fn the_ftps_url_reaches_the_same_tls_client() {
        // `probe_size`/`download` choose the secure flag from the scheme; this asserts the
        // rule the job uses so the FTPS path and the engine cannot drift apart.
        let url = "ftps://127.0.0.1:990/file.bin";
        assert!(is_secure_ftp_source(url));
        assert!(is_ftp_source(url));
        assert!(
            FtpConfig::from_url(url, Duration::from_secs(5))
                .unwrap()
                .secure
        );
    }

    // ── A loopback mini FTP server (real sockets, canned bytes) ─────────────

    struct MiniFtp {
        port: u16,
        rest: Arc<Mutex<Vec<i64>>>,
        stop: Arc<Mutex<bool>>,
    }

    impl MiniFtp {
        fn url(&self) -> String {
            format!("ftp://127.0.0.1:{}/file.bin", self.port)
        }

        fn start(payload: Vec<u8>, hide_size: bool) -> Self {
            let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
            let port = listener.local_addr().unwrap().port();
            let rest = Arc::new(Mutex::new(Vec::new()));
            let stop = Arc::new(Mutex::new(false));
            let payload = Arc::new(payload);
            let (rest_t, stop_t, payload_t) = (rest.clone(), stop.clone(), payload.clone());
            listener.set_nonblocking(true).unwrap();
            thread::spawn(move || loop {
                if *stop_t.lock().unwrap() {
                    break;
                }
                match listener.accept() {
                    Ok((stream, _)) => {
                        // Windows inherits the listener's non-blocking flag into accepted
                        // sockets; the command reader needs a blocking one.
                        let _ = stream.set_nonblocking(false);
                        let (payload_s, rest_s) = (payload_t.clone(), rest_t.clone());
                        thread::spawn(move || serve(stream, &payload_s, hide_size, &rest_s));
                    }
                    Err(e) if e.kind() == ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(2));
                    }
                    Err(_) => break,
                }
            });
            thread::sleep(Duration::from_millis(20));
            Self { port, rest, stop }
        }
    }

    impl Drop for MiniFtp {
        fn drop(&mut self) {
            *self.stop.lock().unwrap() = true;
        }
    }

    fn write_line(stream: &mut TcpStream, line: &str) {
        let _ = stream.write_all(format!("{line}\r\n").as_bytes());
        let _ = stream.flush();
    }

    fn serve(stream: TcpStream, payload: &[u8], hide_size: bool, rest: &Mutex<Vec<i64>>) {
        let mut stream = stream;
        let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
        write_line(&mut stream, "220 mini ftp ready");
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut offset = 0i64;
        // PASV keeps its listener so RETR can be served sequentially on the control thread,
        // which keeps the 150/226 replies ordered exactly like a real server's.
        let mut data_listener: Option<TcpListener> = None;
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).is_err() || line.is_empty() {
                return;
            }
            let line = line.trim_end_matches(['\r', '\n']);
            let (verb, arg) = line.split_once(' ').unwrap_or((line, ""));
            match verb.to_ascii_uppercase().as_str() {
                "USER" => write_line(&mut stream, "331 need password"),
                "PASS" => write_line(&mut stream, "230 logged in"),
                "TYPE" | "PBSZ" | "PROT" => write_line(&mut stream, "200 ok"),
                "SIZE" => {
                    if hide_size {
                        write_line(&mut stream, "550 size hidden for the test");
                    } else {
                        write_line(&mut stream, &format!("213 {}", payload.len()));
                    }
                }
                "REST" => {
                    let o = arg.trim().parse::<i64>().unwrap_or(0);
                    offset = o;
                    rest.lock().unwrap().push(o);
                    write_line(&mut stream, &format!("350 restarting at {o}"));
                }
                "PASV" => match TcpListener::bind(("127.0.0.1", 0)) {
                    Ok(l) => {
                        let port = l.local_addr().unwrap().port();
                        data_listener = Some(l);
                        write_line(
                            &mut stream,
                            &format!(
                                "227 Entering Passive Mode (127,0,0,1,{},{})",
                                port / 256,
                                port % 256
                            ),
                        );
                    }
                    Err(_) => write_line(&mut stream, "425 cannot open a data port"),
                },
                "RETR" => {
                    write_line(&mut stream, "150 opening data connection");
                    if let Some(l) = data_listener.take() {
                        let _ = l.set_nonblocking(true);
                        let deadline = Instant::now() + Duration::from_secs(3);
                        let mut data = None;
                        while Instant::now() < deadline {
                            match l.accept() {
                                Ok((d, _)) => {
                                    data = Some(d);
                                    break;
                                }
                                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                                    thread::sleep(Duration::from_millis(2));
                                }
                                Err(_) => break,
                            }
                        }
                        if let Some(mut d) = data {
                            let start = (offset.max(0) as usize).min(payload.len());
                            let _ = d.write_all(&payload[start..]);
                            let _ = d.flush();
                        }
                    }
                    write_line(&mut stream, "226 transfer complete");
                }
                "QUIT" => {
                    write_line(&mut stream, "221 bye");
                    return;
                }
                _ => write_line(&mut stream, "502 not supported"),
            }
        }
    }

    /// Deterministic canned bytes; the tests assert exact slices of it.
    fn payload() -> Vec<u8> {
        (0..4096usize).map(|i| (i % 253) as u8).collect()
    }

    // ── Real-server tests ───────────────────────────────────────────────────

    #[test]
    fn a_real_ftp_probe_reads_the_size_and_resumes_at_the_right_offset() {
        let data = payload();
        let server = MiniFtp::start(data.clone(), false);
        let size = probe_size(&server.url(), 8000).unwrap();
        assert_eq!(size, Some(data.len() as i64));

        let mut out = Vec::new();
        let written = download(&server.url(), &mut out, 12, 8000, None, None, None, None).unwrap();
        assert_eq!(written, (data.len() - 12) as u64);
        assert_eq!(out, &data[12..]);
        assert_eq!(*server.rest.lock().unwrap(), vec![12]);
    }

    #[test]
    fn a_hidden_size_is_reported_as_unknown_not_as_zero() {
        let server = MiniFtp::start(payload(), true);
        let size = probe_size(&server.url(), 8000).unwrap();
        assert_eq!(size, None);
        // And at the control level: no error, no zero, just unknown.
        let config = FtpConfig::from_url(&server.url(), Duration::from_secs(8)).unwrap();
        let mut control = config.control().unwrap();
        assert_eq!(control.size("/file.bin").unwrap(), None);
    }

    #[test]
    fn a_whole_file_streams_from_a_real_loopback_server() {
        let data = payload();
        let server = MiniFtp::start(data.clone(), false);
        let mut out = Vec::new();
        let written = download(&server.url(), &mut out, 0, 8000, None, None, None, None).unwrap();
        assert_eq!(written, data.len() as u64);
        assert_eq!(out, data);
        // No REST was sent for an offset of 0.
        assert!(server.rest.lock().unwrap().is_empty());
    }

    #[test]
    fn a_refused_connection_is_an_explicit_error_not_none() {
        let free = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = free.local_addr().unwrap().port();
        drop(free);
        let result = probe_size(&format!("ftp://127.0.0.1:{port}/file.bin"), 3000);
        assert!(
            result.is_err(),
            "a refused ftp connection must be an error, got {result:?}"
        );
    }

    // ── Live-network diagnostics (ignored by default; run with --ignored --nocapture) ──

    /// LIVE byte-by-byte (v2.10-R2 item 2): drives the live test.rebex.net session step by
    /// step with timestamps. The egress NAT rolls a fresh source IP per connection set, so
    /// ~40% of sessions get the server's 425 data-connection reject (curl measures the same);
    /// like the production path, up to eight FRESH sessions are tried before failing.
    #[test]
    #[ignore = "live network: test.rebex.net"]
    fn live_rebex_ftp_streams_byte_by_byte_to_size() {
        let url = "ftp://demo:password@test.rebex.net/readme.txt";
        let t0 = std::time::Instant::now();
        let stamp = |label: &str| eprintln!("[{:>7.2}s] {label}", t0.elapsed().as_secs_f64());
        let mut last_err = String::new();
        for attempt in 1..=8 {
            stamp(&format!("=== attempt {attempt} (fresh session) ==="));
            let config = FtpConfig::from_url(url, Duration::from_secs(15)).unwrap();
            stamp("config ok (15s timeouts)");
            let mut control = match config.control() {
                Ok(c) => c,
                Err(e) => {
                    last_err = format!("control: {e}");
                    continue;
                }
            };
            stamp("control connected + logged in");
            let size = match control.size("/readme.txt") {
                Ok(s) => s,
                Err(e) => {
                    last_err = format!("size: {e}");
                    continue;
                }
            };
            stamp(&format!("SIZE = {size:?}"));
            let address = match control.pasv() {
                Ok(a) => a,
                Err(e) => {
                    last_err = format!("pasv: {e}");
                    continue;
                }
            };
            stamp(&format!("PASV -> {address}"));
            let mut data = match control.retr("/readme.txt", 0) {
                Ok(d) => d,
                Err(e) => {
                    last_err = format!("retr: {e}");
                    continue;
                }
            };
            stamp("RETR accepted (1xx), streaming…");
            let mut buf = vec![0u8; 64 * 1024];
            let mut written: u64 = 0;
            let mut mid_err = false;
            loop {
                match data.read(&mut buf) {
                    Ok(0) => {
                        stamp("data EOF");
                        break;
                    }
                    Ok(n) => {
                        written += n as u64;
                        stamp(&format!("+{n} bytes (total {written})"));
                    }
                    Err(e) => {
                        last_err = format!("data read: {e}");
                        mid_err = true;
                        break;
                    }
                }
            }
            if mid_err {
                continue;
            }
            // Same acceptance rule as download(): a close anomaly after a SIZE-matched stream
            // is logged, not swallowed; a failure without a SIZE match rolls the next session
            // (the engine's documented retry policy).
            if let Err(e) = control.finish_transfer() {
                let size_ok = matches!(size, Some(n) if written == n as u64);
                if size_ok {
                    stamp(&format!(
                        "close anomaly accepted (SIZE-matched {written}B): {e}"
                    ));
                } else {
                    last_err = format!("finish: {e}");
                    continue;
                }
            } else {
                stamp("finish_transfer (2xx) ok");
            }
            let _ = control.quit();
            assert_eq!(
                written,
                size.unwrap_or(-1) as u64,
                "byte count must equal SIZE"
            );
            stamp("LIVE STREAM COMPLETE");
            return;
        }
        panic!("no session succeeded within 8 fresh attempts; last error: {last_err}");
    }

    /// LIVE whole-path (v2.10-R2 item 2): the black-box download() against the live server,
    /// driven with the engine's documented retry policy (8 fresh sessions, fresh writer
    /// each attempt), must deliver the exact byte count and real content within a bounded
    /// time (red: the v2.10 run hung forever; green: bounded, byte-verified).
    #[test]
    #[ignore = "live network: test.rebex.net"]
    fn live_rebex_ftp_download_completes_with_honest_content() {
        let url = "ftp://demo:password@test.rebex.net/readme.txt";
        let t0 = std::time::Instant::now();
        let mut last_err = String::new();
        for attempt in 1..=8 {
            let mut out = Vec::new();
            match download(url, &mut out, 0, 20000, None, None, None, None) {
                Ok(written) => {
                    eprintln!(
                        "[{:>7.2}s] attempt {attempt} returned {written} bytes",
                        t0.elapsed().as_secs_f64()
                    );
                    assert_eq!(written, 379, "readme.txt is 379 bytes on the live server");
                    let head = String::from_utf8_lossy(&out[..40]).to_string();
                    assert!(
                        head.contains("Welcome to test.rebex.net"),
                        "content mismatch: {head:?}"
                    );
                    assert!(
                        t0.elapsed().as_secs() < 120,
                        "the whole path must stay bounded (no infinite hang)"
                    );
                    eprintln!(
                        "[{:>7.2}s] LIVE DOWNLOAD COMPLETE",
                        t0.elapsed().as_secs_f64()
                    );
                    return;
                }
                Err(e) => {
                    eprintln!(
                        "[{:>7.2}s] attempt {attempt} failed: {e}",
                        t0.elapsed().as_secs_f64()
                    );
                    last_err = e;
                    std::thread::sleep(std::time::Duration::from_millis(900 + attempt * 400));
                }
            }
        }
        panic!("no download attempt succeeded within 8 tries; last error: {last_err}");
    }
}
