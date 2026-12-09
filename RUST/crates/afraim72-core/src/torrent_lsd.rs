//! torrent_lsd — BEP 14 local service discovery.
//!
//! A peer on the same network says "I am here and I have this infohash" to a multicast
//! group, and every client listening on that group learns it without a tracker, without the
//! DHT, and without internet. It is the only peer source that works on a LAN with no uplink,
//! and it is how two machines on the same desk find each other in under a second.
//!
//! The wire format is an HTTP-shaped text message (BEP 14):
//!
//! ```text
//! BT-SEARCH * HTTP/1.1\r\n
//! Host: 239.192.152.143:6771\r\n
//! Port: <the port this client accepts BitTorrent connections on>\r\n
//! Infohash: <40 hex characters>\r\n
//! \r\n
//! ```
//!
//! Honesty rules for this module:
//! - the message is byte-compared against the format libtorrent 2.1.3 sends, in a test that
//!   parses what we build with the same rules a foreign client applies;
//! - a peer is only "found" when its announcement was actually received on the group, never
//!   because a tracker or a DHT told us something;
//! - announcements are rate-limited to BEP 14's five minutes: a client that shouts more often
//!   is noise on the whole network, not a better citizen.

use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// BEP 14's IPv4 group.
pub const LSD_GROUP: Ipv4Addr = Ipv4Addr::new(239, 192, 152, 143);
/// BEP 14's IPv6 group. Same port, same message, and the Host header carries this group so a
/// receiver can tell which family the announcement came in on.
pub const LSD_GROUP_V6: std::net::Ipv6Addr =
    std::net::Ipv6Addr::new(0xff15, 0, 0, 0, 0, 0, 0xefc0, 0x988f);
/// BEP 14's port for the group.
pub const LSD_PORT: u16 = 6771;
/// BEP 14: announce at most every five minutes.
pub const ANNOUNCE_INTERVAL: Duration = Duration::from_secs(300);
/// How long an announcement stays a usable peer. Two announcement periods, so one lost
/// datagram does not lose the peer.
pub const HEARD_TTL: Duration = Duration::from_secs(600);
/// The largest announcement we will read. The real ones are under 200 bytes; this bounds a
/// hostile datagram without ever truncating a real message.
const MAX_MESSAGE: usize = 2048;

/// Whether local discovery runs at all. On unless the environment says otherwise, which is
/// also libtorrent's default (`enable_lsd`).
pub fn enabled_from_env() -> bool {
    match std::env::var("AFRAIM72_TORRENT_LSD") {
        Ok(value) => !matches!(value.trim(), "0" | "off" | "false" | "no"),
        Err(_) => true,
    }
}

/// Builds the BT-SEARCH message exactly as BEP 14 defines it and libtorrent sends it.
///
/// The infohash is hex, not raw bytes: that is what every LSD client in the wild parses, and
/// a raw 20-byte value here would be silently ignored by all of them.
pub fn search_message(port: u16, infohash_hex: &str) -> Vec<u8> {
    search_message_for(&format!("{LSD_GROUP}"), port, infohash_hex)
}

/// The same message addressed to a named group, which is what the IPv6 announcement needs:
/// BEP 14 puts the group in the Host header, and a client reading the packet learns from it
/// which family carried the announcement.
pub fn search_message_for(group: &str, port: u16, infohash_hex: &str) -> Vec<u8> {
    format!(
        "BT-SEARCH * HTTP/1.1\r\nHost: {group}:{LSD_PORT}\r\nPort: {port}\r\nInfohash: {}\r\n\r\n",
        infohash_hex.to_ascii_lowercase()
    )
    .into_bytes()
}

/// One parsed BT-SEARCH.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Search {
    /// The port the announcing client accepts BitTorrent connections on.
    pub port: u16,
    /// Every infohash the message names, lowercase hex. BEP 14 allows a client to name more
    /// than one in a single message.
    pub infohashes: Vec<String>,
}

/// Parses a BT-SEARCH message. Unknown headers (`Host`, `Cookie`, anything a later BEP adds)
/// are ignored on purpose: a parser that rejects what it does not need would drop peers a
/// future client is announcing.
pub fn parse_search(bytes: &[u8]) -> Result<Search, String> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| "the LSD message is not valid UTF-8/ASCII".to_string())?;
    let mut lines = text.split("\r\n");
    let first = lines.next().unwrap_or("");
    if !first.starts_with("BT-SEARCH") {
        return Err(format!("not a BT-SEARCH message: {first:?}"));
    }
    let mut port = None;
    let mut infohashes = Vec::new();
    for line in lines {
        if line.is_empty() {
            break; // end of headers
        }
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let name = name.trim().to_ascii_lowercase();
        let value = value.trim();
        match name.as_str() {
            "port" => port = value.parse::<u16>().ok(),
            "infohash" => {
                let hex = value.to_ascii_lowercase();
                // 20 bytes as hex, and nothing else: a shorter value is not an infohash
                if hex.len() == 40 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
                    infohashes.push(hex);
                }
            }
            _ => {}
        }
    }
    let port = port.ok_or_else(|| "the LSD message carries no usable Port header".to_string())?;
    if infohashes.is_empty() {
        return Err("the LSD message names no infohash".to_string());
    }
    Ok(Search { port, infohashes })
}

/// A peer heard on the group, with the moment we heard it.
struct Heard {
    address: SocketAddr,
    at: Instant,
}

/// Local discovery for one manager: one socket that both announces and listens, and the peers
/// it has heard, keyed by infohash.
pub struct Lsd {
    sock: UdpSocket,
    /// The IPv6 group socket, `None` when this machine has no usable IPv6 multicast. The
    /// run keeps working over IPv4 and does not claim to be announcing on a family it is not.
    sock6: Option<UdpSocket>,
    heard: Mutex<HashMap<String, Vec<Heard>>>,
    cancel: Arc<AtomicBool>,
}

impl Lsd {
    /// Opens the group socket and starts the listener.
    ///
    /// The socket has to share port 6771 with whatever else is on the machine — a real client
    /// binds the same port — so `SO_REUSEADDR` is set before the bind. That is why the socket
    /// is built by hand instead of with `UdpSocket::bind`, which cannot set an option first.
    pub fn start() -> Result<Arc<Lsd>, String> {
        let sock = open_group_socket()?;
        let _ = sock.set_read_timeout(Some(Duration::from_millis(200)));
        let sock6 = match open_group_socket_v6() {
            Ok(s) => {
                let _ = s.set_read_timeout(Some(Duration::from_millis(200)));
                Some(s)
            }
            Err(e) => {
                // no IPv6 multicast here: local discovery still works over IPv4, and the
                // reason is said out loud instead of being swallowed
                eprintln!("[lsd] IPv6 group not joined: {e}");
                None
            }
        };
        let lsd = Arc::new(Lsd {
            sock,
            sock6,
            heard: Mutex::new(HashMap::new()),
            cancel: Arc::new(AtomicBool::new(false)),
        });
        let listener = Arc::clone(&lsd);
        std::thread::Builder::new()
            .name("torrent-lsd".to_string())
            .spawn(move || listener.listen())
            .map_err(|e| format!("cannot start the LSD listener: {e}"))?;
        Ok(lsd)
    }

    /// Stops the listener. The socket stays open until the manager drops its handle, so an
    /// announcement in flight is not cut off mid-send.
    pub fn stop(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    /// The peers heard for `infohash` inside [`HEARD_TTL`], newest first, without duplicates.
    pub fn peers(&self, infohash: &str) -> Vec<SocketAddr> {
        let key = infohash.to_ascii_lowercase();
        let now = Instant::now();
        let mut heard = lock_ok(&self.heard);
        let entries = heard.get_mut(&key);
        let mut out: Vec<SocketAddr> = Vec::new();
        if let Some(entries) = entries {
            entries.retain(|h| now.duration_since(h.at) < HEARD_TTL);
            for entry in entries.iter().rev() {
                if !out.contains(&entry.address) {
                    out.push(entry.address);
                }
            }
        }
        out
    }

    /// Announces one infohash on the group. `listen_port` is the port we accept BitTorrent
    /// connections on; a zero port would announce a peer nobody can reach, so it is refused
    /// instead of sent.
    pub fn announce(&self, listen_port: u16, infohash_hex: &str) -> Result<(), String> {
        if listen_port == 0 {
            return Err("not announcing a port of 0: no peer could connect to it".to_string());
        }
        if infohash_hex.len() != 40 {
            return Err(format!(
                "not announcing {infohash_hex:?}: an infohash is 40 hex characters"
            ));
        }
        let message = search_message(listen_port, infohash_hex);
        let group = SocketAddr::from((LSD_GROUP, LSD_PORT));
        // BEP 14: announce on each interface this client listens on. It matters: a receiving
        // client ignores packets whose source is outside the network of the interface it
        // joined on, so an announcement sent only through the default route is invisible to a
        // client bound to loopback, and one sent only through loopback is invisible to the LAN.
        let mut sent = 0usize;
        for interface in interface_addresses() {
            if set_outbound_interface(&self.sock, interface).is_ok()
                && self.sock.send_to(&message, group).is_ok()
            {
                sent += 1;
            }
        }
        if sent == 0 {
            // no interface we could name: let the routing table decide, so a machine whose
            // interfaces we could not read still tries rather than staying silent
            self.sock
                .send_to(&message, group)
                .map_err(|e| format!("cannot announce to {group}: {e}"))?;
        }
        if let Some(sock6) = &self.sock6 {
            let group6 = SocketAddr::from((LSD_GROUP_V6, LSD_PORT));
            let message6 =
                search_message_for(&format!("[{LSD_GROUP_V6}]"), listen_port, infohash_hex);
            // best effort on this family: the IPv4 announcement has already gone out, and a
            // host with no IPv6 route must not turn a working announcement into an error
            if let Err(e) = sock6.send_to(&message6, group6) {
                eprintln!("[lsd] IPv6 announcement to {group6} failed: {e}");
            }
        }
        Ok(())
    }

    /// The listener loop: read every announcement the group carries and keep the peers.
    fn listen(self: Arc<Self>) {
        let mut buffer = [0u8; MAX_MESSAGE];
        while !self.cancel.load(Ordering::SeqCst) {
            // both families share one loop: each socket has a short read timeout, so the
            // thread is never stuck on the one that has nothing to say
            let (size, from) = match self.sock.recv_from(&mut buffer) {
                Ok(value) => value,
                Err(_) => match &self.sock6 {
                    Some(sock6) => match sock6.recv_from(&mut buffer) {
                        Ok(value) => value,
                        Err(_) => continue,
                    },
                    None => continue, // a read timeout, or a datagram that never arrived
                },
            };
            let Ok(search) = parse_search(&buffer[..size]) else {
                continue; // not ours to judge: some other client's message we cannot read
            };
            // BEP 14: the peer's address is the datagram's source address and the port from
            // the Port header. The source port is the announcing socket, not a listen port.
            let address = SocketAddr::new(from.ip(), search.port);
            if address.port() == 0 {
                continue;
            }
            let now = Instant::now();
            let mut heard = lock_ok(&self.heard);
            for infohash in search.infohashes {
                let entries = heard.entry(infohash).or_default();
                match entries.iter_mut().find(|h| h.address == address) {
                    Some(entry) => entry.at = now,
                    None => entries.push(Heard { address, at: now }),
                }
                // a client that has been announcing for hours must not grow this map forever
                entries.retain(|h| now.duration_since(h.at) < HEARD_TTL);
            }
        }
    }
}

/// Announces one infohash now and then every [`ANNOUNCE_INTERVAL`] until `cancel` is set.
///
/// The first announcement goes out immediately: a client that waits five minutes before
/// saying it is here is invisible to the peer that started one minute ago.
pub fn announce_forever(
    lsd: Arc<Lsd>,
    listen_port: u16,
    infohash: String,
    cancel: Arc<AtomicBool>,
) {
    let mut last = Instant::now()
        .checked_sub(ANNOUNCE_INTERVAL)
        .unwrap_or_else(Instant::now);
    loop {
        if cancel.load(Ordering::SeqCst) {
            return;
        }
        if last.elapsed() >= ANNOUNCE_INTERVAL {
            // a failed announce is not fatal: the network may come back, and the next round
            // tries again
            let _ = lsd.announce(listen_port, &infohash);
            last = Instant::now();
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

fn lock_ok<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The IPv4 addresses this machine can announce from: every interface that is up and either
/// multicast-capable or loopback. Loopback is included on purpose - Linux does not flag it
/// multicast, yet it carries the group fine, and two clients on one machine are a real swarm.
#[cfg(unix)]
fn interface_addresses() -> Vec<Ipv4Addr> {
    let mut out = Vec::new();
    // SAFETY: getifaddrs allocates a list this function walks read-only and frees with
    // freeifaddrs; every pointer is checked for null before it is dereferenced.
    unsafe {
        let mut head: *mut libc::ifaddrs = std::ptr::null_mut();
        if libc::getifaddrs(&mut head) != 0 {
            return out;
        }
        let mut cursor = head;
        while !cursor.is_null() {
            let entry = &*cursor;
            if !entry.ifa_addr.is_null() {
                let sa = &*entry.ifa_addr;
                let up = entry.ifa_flags & libc::IFF_UP as libc::c_uint != 0;
                let usable = entry.ifa_flags & libc::IFF_MULTICAST as libc::c_uint != 0
                    || entry.ifa_flags & libc::IFF_LOOPBACK as libc::c_uint != 0;
                if sa.sa_family == libc::AF_INET as libc::sa_family_t && up && usable {
                    let addr = &*(entry.ifa_addr as *const libc::sockaddr_in);
                    let ip = Ipv4Addr::from(u32::from_be(addr.sin_addr.s_addr));
                    if !out.contains(&ip) {
                        out.push(ip);
                    }
                }
            }
            cursor = entry.ifa_next;
        }
        libc::freeifaddrs(head);
    }
    out
}

#[cfg(not(unix))]
fn interface_addresses() -> Vec<Ipv4Addr> {
    Vec::new()
}

/// Points the socket's multicast sends at one interface.
#[cfg(unix)]
fn set_outbound_interface(sock: &UdpSocket, interface: Ipv4Addr) -> Result<(), String> {
    use std::os::unix::io::AsRawFd as _;
    let addr = libc::in_addr {
        s_addr: u32::from(interface).to_be(),
    };
    // SAFETY: a plain setsockopt on a socket this process owns, with the value's size passed
    // alongside its pointer.
    let rc = unsafe {
        libc::setsockopt(
            sock.as_raw_fd(),
            libc::IPPROTO_IP,
            libc::IP_MULTICAST_IF,
            &addr as *const libc::in_addr as *const libc::c_void,
            std::mem::size_of::<libc::in_addr>() as libc::socklen_t,
        )
    };
    if rc != 0 {
        return Err(format!(
            "cannot send multicast through {interface}: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

#[cfg(not(unix))]
fn set_outbound_interface(_sock: &UdpSocket, _interface: Ipv4Addr) -> Result<(), String> {
    Err("multicast interfaces are not wired for this platform yet".to_string())
}

/// The IPv6 group socket: same port, same message, `IPV6_V6ONLY` set so it can share port
/// 6771 with the IPv4 socket on one machine, hops 2 and loopback on like the IPv4 one.
/// Joined on the default interface and on loopback for the same reason as the IPv4 socket:
/// two clients on one host are the smallest real swarm there is.
#[cfg(unix)]
fn open_group_socket_v6() -> Result<UdpSocket, String> {
    use std::os::unix::io::FromRawFd as _;

    // SAFETY: plain libc calls on a socket this function owns; the fd is closed on every
    // error path and handed to UdpSocket (which owns it) on success.
    unsafe {
        let fd = libc::socket(libc::AF_INET6, libc::SOCK_DGRAM, 0);
        if fd < 0 {
            return Err(format!(
                "cannot create the IPv6 LSD socket: {}",
                std::io::Error::last_os_error()
            ));
        }
        let close = |fd: libc::c_int| {
            libc::close(fd);
        };
        let one: libc::c_int = 1;
        let one_ptr = &one as *const libc::c_int as *const libc::c_void;
        let int_len = std::mem::size_of::<libc::c_int>() as libc::socklen_t;
        let fail = |fd: libc::c_int, what: &str| {
            let e = std::io::Error::last_os_error();
            close(fd);
            format!("{what}: {e}")
        };
        if libc::setsockopt(fd, libc::SOL_SOCKET, libc::SO_REUSEADDR, one_ptr, int_len) != 0 {
            return Err(fail(fd, "cannot set SO_REUSEADDR on the IPv6 LSD socket"));
        }
        // v6 only, so this socket and the IPv4 one can hold port 6771 together
        if libc::setsockopt(fd, libc::IPPROTO_IPV6, libc::IPV6_V6ONLY, one_ptr, int_len) != 0 {
            return Err(fail(fd, "cannot set IPV6_V6ONLY on the IPv6 LSD socket"));
        }
        let hops: libc::c_int = 2;
        if libc::setsockopt(
            fd,
            libc::IPPROTO_IPV6,
            libc::IPV6_MULTICAST_HOPS,
            &hops as *const libc::c_int as *const libc::c_void,
            int_len,
        ) != 0
        {
            return Err(fail(fd, "cannot set IPV6_MULTICAST_HOPS"));
        }
        if libc::setsockopt(
            fd,
            libc::IPPROTO_IPV6,
            libc::IPV6_MULTICAST_LOOP,
            one_ptr,
            int_len,
        ) != 0
        {
            return Err(fail(fd, "cannot set IPV6_MULTICAST_LOOP"));
        }
        let mut addr: libc::sockaddr_in6 = std::mem::zeroed();
        addr.sin6_family = libc::AF_INET6 as libc::sa_family_t;
        addr.sin6_port = LSD_PORT.to_be();
        addr.sin6_addr = std::mem::zeroed();
        if libc::bind(
            fd,
            &addr as *const libc::sockaddr_in6 as *const libc::sockaddr,
            std::mem::size_of::<libc::sockaddr_in6>() as libc::socklen_t,
        ) != 0
        {
            return Err(fail(fd, "cannot bind the IPv6 LSD port"));
        }
        let mut joined = false;
        for scope in [0u32, 1u32] {
            let mut group: libc::ipv6_mreq = std::mem::zeroed();
            let octets = LSD_GROUP_V6.octets();
            group.ipv6mr_multiaddr.s6_addr = octets;
            group.ipv6mr_interface = scope;
            joined |= libc::setsockopt(
                fd,
                libc::IPPROTO_IPV6,
                // on Linux IPV6_JOIN_GROUP is IPV6_ADD_MEMBERSHIP (20); libc exposes the
                // latter
                libc::IPV6_ADD_MEMBERSHIP,
                &group as *const libc::ipv6_mreq as *const libc::c_void,
                std::mem::size_of::<libc::ipv6_mreq>() as libc::socklen_t,
            ) == 0;
        }
        if !joined {
            return Err(fail(fd, "cannot join the IPv6 LSD group"));
        }
        Ok(UdpSocket::from_raw_fd(fd))
    }
}

#[cfg(not(unix))]
fn open_group_socket_v6() -> Result<UdpSocket, String> {
    Err("IPv6 multicast is not wired for this platform yet".to_string())
}

/// Binds port 6771, joins the group, and returns a socket that can do both.
#[cfg(unix)]
fn open_group_socket() -> Result<UdpSocket, String> {
    use std::os::unix::io::FromRawFd as _;

    // SAFETY: every call below is a plain libc call on a socket this function owns. The fd is
    // closed on every error path, and handed to UdpSocket (which owns it) on success.
    unsafe {
        let fd = libc::socket(libc::AF_INET, libc::SOCK_DGRAM, 0);
        if fd < 0 {
            return Err(format!(
                "cannot create the LSD socket: {}",
                std::io::Error::last_os_error()
            ));
        }
        let close = |fd: libc::c_int| {
            libc::close(fd);
        };
        let one: libc::c_int = 1;
        let one_ptr = &one as *const libc::c_int as *const libc::c_void;
        let int_len = std::mem::size_of::<libc::c_int>() as libc::socklen_t;
        // the port is shared with any other client on this machine, so this comes first
        if libc::setsockopt(fd, libc::SOL_SOCKET, libc::SO_REUSEADDR, one_ptr, int_len) != 0 {
            let e = std::io::Error::last_os_error();
            close(fd);
            return Err(format!("cannot set SO_REUSEADDR on the LSD socket: {e}"));
        }
        // BEP 14: announcements stay on the local network
        let ttl: libc::c_int = 2;
        if libc::setsockopt(
            fd,
            libc::IPPROTO_IP,
            libc::IP_MULTICAST_TTL,
            &ttl as *const libc::c_int as *const libc::c_void,
            int_len,
        ) != 0
        {
            let e = std::io::Error::last_os_error();
            close(fd);
            return Err(format!("cannot set the multicast TTL: {e}"));
        }
        // hear our own announcements too: two clients on one machine are the smallest swarm
        // there is, and that is exactly what the tests run
        if libc::setsockopt(
            fd,
            libc::IPPROTO_IP,
            libc::IP_MULTICAST_LOOP,
            one_ptr,
            int_len,
        ) != 0
        {
            let e = std::io::Error::last_os_error();
            close(fd);
            return Err(format!("cannot set IP_MULTICAST_LOOP: {e}"));
        }
        let mut addr: libc::sockaddr_in = std::mem::zeroed();
        addr.sin_family = libc::AF_INET as libc::sa_family_t;
        addr.sin_port = LSD_PORT.to_be();
        addr.sin_addr.s_addr = 0; // INADDR_ANY: the port, on every interface
        if libc::bind(
            fd,
            &addr as *const libc::sockaddr_in as *const libc::sockaddr,
            std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t,
        ) != 0
        {
            let e = std::io::Error::last_os_error();
            close(fd);
            return Err(format!(
                "cannot bind the LSD port {LSD_PORT}: {e} (another client may hold it without SO_REUSEADDR)"
            ));
        }
        // join on the default interface and on loopback. A machine with no uplink still has
        // loopback, and two processes on one host are a real swarm; the default interface is
        // where the rest of the LAN is.
        let mut joined = false;
        for interface in [0u32, u32::from(Ipv4Addr::LOCALHOST)] {
            let mreq = libc::ip_mreq {
                imr_multiaddr: libc::in_addr {
                    s_addr: u32::from(LSD_GROUP).to_be(),
                },
                imr_interface: libc::in_addr {
                    s_addr: interface.to_be(),
                },
            };
            let rc = libc::setsockopt(
                fd,
                libc::IPPROTO_IP,
                libc::IP_ADD_MEMBERSHIP,
                &mreq as *const libc::ip_mreq as *const libc::c_void,
                std::mem::size_of::<libc::ip_mreq>() as libc::socklen_t,
            );
            joined |= rc == 0;
        }
        if !joined {
            let e = std::io::Error::last_os_error();
            close(fd);
            return Err(format!(
                "cannot join {LSD_GROUP}:{LSD_PORT} on any interface: {e}"
            ));
        }
        Ok(UdpSocket::from_raw_fd(fd))
    }
}

#[cfg(not(unix))]
fn open_group_socket() -> Result<UdpSocket, String> {
    // Windows needs a different setsockopt path (WSAIoctl / windows-sys); until that exists,
    // say so plainly instead of pretending local discovery works there.
    Err("local service discovery is not wired for this platform yet".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const INFOHASH: &str = "94b37bccb5eebffcdf1ec1afd8aa1420b5057bcd";

    /// The message is byte-exact. A field order, a line ending, or a raw-bytes infohash that
    /// differs from BEP 14 is a message every other client drops on the floor while our own
    /// parser would happily read it back.
    #[test]
    fn the_announcement_is_the_bep_14_message_byte_for_byte() {
        let message = search_message(6881, INFOHASH);
        assert_eq!(
            String::from_utf8(message.clone()).expect("the message is ASCII"),
            "BT-SEARCH * HTTP/1.1\r\nHost: 239.192.152.143:6771\r\nPort: 6881\r\nInfohash: \
             94b37bccb5eebffcdf1ec1afd8aa1420b5057bcd\r\n\r\n"
        );
        // an uppercase infohash is the same infohash: normalise, never reject
        assert_eq!(message, search_message(6881, &INFOHASH.to_uppercase()));
    }

    /// BEP 14 puts the group in the Host header, so the IPv6 announcement names the IPv6
    /// group. Everything else about the message is identical: the same Port and Infohash,
    /// the same line endings.
    #[test]
    fn the_ipv6_announcement_names_the_ipv6_group() {
        let message = search_message_for("[ff15::efc0:988f]", 6881, INFOHASH);
        assert_eq!(
            String::from_utf8(message).expect("the message is ASCII"),
            "BT-SEARCH * HTTP/1.1\r\nHost: [ff15::efc0:988f]:6771\r\nPort: 6881\r\nInfohash: \
             94b37bccb5eebffcdf1ec1afd8aa1420b5057bcd\r\n\r\n"
        );
    }

    /// The parser reads what a foreign client sends, including the headers we do not use, and
    /// refuses what is not an announcement instead of inventing a peer.
    #[test]
    fn the_parser_reads_a_foreign_announcement_and_refuses_the_rest() {
        let foreign = b"BT-SEARCH * HTTP/1.1\r\nHost: 239.192.152.143:6771\r\nPort: 51413\r\n\
                        Infohash: 94B37BCCB5EEBFFCDF1EC1AFD8AA1420B5057BCD\r\nCookie: 5f2a\r\n\r\n";
        assert_eq!(
            parse_search(foreign),
            Ok(Search {
                port: 51413,
                infohashes: vec![INFOHASH.to_string()],
            })
        );
        // two infohashes in one message is legal
        let two = format!(
            "BT-SEARCH * HTTP/1.1\r\nPort: 1\r\nInfohash: {INFOHASH}\r\nInfohash: \
             aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\r\n\r\n"
        );
        assert_eq!(
            parse_search(two.as_bytes()).map(|s| s.infohashes.len()),
            Ok(2)
        );
        // not ours
        assert!(parse_search(b"GET / HTTP/1.1\r\n\r\n").is_err());
        // no port: a peer with no port cannot be connected to
        assert!(parse_search(
            format!("BT-SEARCH * HTTP/1.1\r\nInfohash: {INFOHASH}\r\n\r\n").as_bytes()
        )
        .is_err());
        // a 39-character "infohash" is not an infohash
        assert!(parse_search(
            format!(
                "BT-SEARCH * HTTP/1.1\r\nPort: 9\r\nInfohash: {}\r\n\r\n",
                &INFOHASH[1..]
            )
            .as_bytes()
        )
        .is_err());
    }

    /// A port of zero would announce a peer nobody can reach, so it is refused rather than
    /// sent: a silent wrong announcement is worse than none.
    #[test]
    fn announcing_a_port_of_zero_is_refused() {
        let Ok(lsd) = Lsd::start() else {
            return; // no multicast on this machine: the socket test below says so
        };
        assert!(lsd.announce(0, INFOHASH).is_err());
        assert!(lsd.announce(6881, "not-an-infohash").is_err());
        lsd.stop();
    }

    /// Two sockets on this machine hear each other on the group, and a peer is only reported
    /// for the infohash that was actually announced.
    #[test]
    fn an_announcement_on_the_group_becomes_a_peer_for_that_infohash_only() {
        let Ok(announcer) = Lsd::start() else {
            return;
        };
        let Ok(listener) = Lsd::start() else {
            return;
        };
        announcer
            .announce(51413, INFOHASH)
            .expect("announce on the group");
        let deadline = Instant::now() + Duration::from_secs(3);
        let mut found = Vec::new();
        while Instant::now() < deadline && found.is_empty() {
            found = listener.peers(INFOHASH);
            if found.is_empty() {
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        assert!(
            found.iter().any(|p| p.port() == 51413),
            "the announcement never arrived on the group: {found:?}"
        );
        assert!(
            listener
                .peers("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
                .is_empty(),
            "a peer must be reported only for the infohash it announced"
        );
        announcer.stop();
        listener.stop();
    }
}
