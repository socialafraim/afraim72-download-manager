"""libtorrent 2.1 seeds a torrent and answers our engine's HTTP announce.

Prints READY <bt_port> <tracker_port> once both are bound, then waits for the
.torrent file to appear, seeds it, and serves an announce reply pointing at
itself until <log>.stop exists or 120 s pass.
"""
import sys, os, time, socket, threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import libtorrent as lt

save_dir, torrent_path, log = sys.argv[1:4]


def logline(msg):
    line = "[lt-seed] " + msg
    print(line, flush=True)
    with open(log, "a") as f:
        f.write(line + "\n")


# The listen address is a knob so the same proof can run with our engine on a different
# loopback address, which is the only way to exercise libtorrent's duplicate-peer rule the
# way a real swarm does: two peers, two IPs. AFRAIM72_LT_LISTEN_HOST picks the address.
listen_host = os.environ.get("AFRAIM72_LT_LISTEN_HOST", "127.0.0.1")


def sock_for(host):
    # a v6 host needs an AF_INET6 socket: an AF_INET one answers EAI_ADDRFAMILY, which reads
    # like "the machine has no IPv6" when it means "the probe asked for the wrong family"
    family = socket.AF_INET6 if ":" in host else socket.AF_INET
    return socket.socket(family, socket.SOCK_STREAM)


def free_port():
    s = sock_for(listen_host)
    s.bind((listen_host, 0))
    port = s.getsockname()[1]
    s.close()
    return port


# print the bind result before anything else: a harness that cannot bind the address it was
# asked for must say so, or a bind failure looks like a product finding
try:
    probe = sock_for(listen_host)
    probe.bind((listen_host, 0))
    logline("bind %s: ok (port %d)" % (listen_host, probe.getsockname()[1]))
    probe.close()
except OSError as error:
    logline("bind %s: FAILED (%s)" % (listen_host, error))
    raise

listen = free_port()
tracker_port = free_port()
# libtorrent's listen_interfaces wants an IPv6 address in brackets; "::1:0" is not a pair
listen_spec = ("[%s]:%d" if ":" in listen_host else "%s:%d") % (listen_host, listen)
settings = {
    "listen_interfaces": listen_spec,
    "enable_dht": False, "enable_lsd": False,
    "enable_upnp": False, "enable_natpmp": False,
}
# The policy numbers come from the binding, never from the C++ header: in this binding
# pe_forced is 0 and pe_disabled is 2, the reverse of the header's order, and a literal 2
# here once meant "never encrypt" while the log said "forced".
enc_mode = os.environ.get("LT_ENC", "prefer")
ENV_POLICY = {
    "plain": int(lt.enc_policy.pe_disabled),   # plaintext only, in and out
    "forced": int(lt.enc_policy.pe_forced),    # refuses any peer that cannot encrypt
    "prefer": int(lt.enc_policy.pe_enabled),   # either, MSE first
}
policy = ENV_POLICY[enc_mode]
settings["out_enc_policy"] = policy
settings["in_enc_policy"] = policy
# every category, including peer_log: the reason a strict client hangs up on a
# connection is in that log, not in the summary alerts
settings["alert_mask"] = 0xFFFFFFFF
# On loopback our engine and libtorrent share one IP, and libtorrent's default rule closes
# EVERY connection from an IP it already has one from ("connected to ourselves"). That is a
# harness artefact, not a product bug, so the default here is to allow it — but the knob
# exists so the proof can also be run with libtorrent's real default and two loopback IPs.
allow_multiple = os.environ.get("AFRAIM72_LT_ALLOW_MULTIPLE", "1") not in ("0", "false", "no")
settings["allow_multiple_connections_per_ip"] = allow_multiple
ses = lt.session(settings)
logline("libtorrent " + lt.version + " enc=" + enc_mode)
# the pack that actually landed on the session, not the one we meant to build: read every
# policy back after setting it, and print the enum values beside it so a reader can check
# the number against the binding instead of the header
st = ses.get_settings()
logline("policy read-back: enc=%s wanted=%d out=%s in=%s (pe_forced=%d pe_disabled=%d pe_enabled=%d)" % (
    enc_mode, policy, st["out_enc_policy"], st["in_enc_policy"],
    int(lt.enc_policy.pe_forced), int(lt.enc_policy.pe_disabled),
    int(lt.enc_policy.pe_enabled)))
for key in ("in_enc_policy", "out_enc_policy", "listen_interfaces",
            "allow_multiple_connections_per_ip", "enable_incoming_tcp",
            "enable_incoming_utp", "alert_mask", "prefer_rc4"):
    try:
        logline("setting %s = %s" % (key, st[key]))
    except Exception as e:
        logline("setting %s = <unreadable: %s>" % (key, e))

# The announced peer list follows the family the seeder actually listens on: an IPv6 seeder
# is announced in BEP 7's peers6 (16-byte address + port), never as a 127.0.0.1 that the
# client could not reach.
if ":" in listen_host:
    peers_key = b"peers6"
    peers = socket.inet_pton(socket.AF_INET6, listen_host) + int(listen).to_bytes(2, "big")
else:
    peers_key = b"peers"
    peers = bytes([127, 0, 0, 1]) + int(listen).to_bytes(2, "big")


class H(BaseHTTPRequestHandler):
    def do_GET(self):
        body = (b"d8:intervali5e" + str(len(peers_key)).encode() + b":" + peers_key
                + str(len(peers)).encode() + b":" + peers + b"e")
        self.send_response(200)
        self.send_header("Content-Type", "text/plain")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)
        logline("announce %s -> %s peer %s:%d"
                % (self.path[:80], peers_key.decode(), listen_host, listen))

    def log_message(self, *args):
        pass


srv = ThreadingHTTPServer(("127.0.0.1", tracker_port), H)
threading.Thread(target=srv.serve_forever, daemon=True).start()
# the host is part of the answer: a seeder on 127.0.0.2 is not reachable at 127.0.0.1,
# and a client that assumes the address is a client testing nothing
print("READY %d %d %s" % (listen, tracker_port, listen_host), flush=True)

deadline = time.time() + 30
while not os.path.exists(torrent_path) and time.time() < deadline:
    time.sleep(0.05)
if not os.path.exists(torrent_path):
    logline("FAILED: the torrent file never appeared")
    sys.exit(2)
ti = lt.torrent_info(torrent_path)
p = lt.add_torrent_params()
p.ti = ti
p.save_path = save_dir
p.flags &= ~lt.torrent_flags.auto_managed
p.flags |= lt.torrent_flags.seed_mode
p.flags &= ~lt.torrent_flags.paused
h = ses.add_torrent(p)
h.resume()
logline("seeding %s from %s paused=%s" % (ti.info_hash(), save_dir, h.status().paused))
# the session must know the torrent before our engine connects: libtorrent resets a
# connection for an unknown info hash instead of holding it
time.sleep(1.0)
print("SEEDING %s" % ti.info_hash(), flush=True)

deadline = time.time() + 120
while time.time() < deadline and not os.path.exists(log + ".stop"):
    s = h.status()
    for a in ses.pop_alerts():
        if isinstance(a, lt.peer_log_alert):
            logline("peerlog: " + str(a).replace("\n", " "))
        else:
            logline("alert: " + a.message())
    logline("state=%s peers=%d up=%d down=%d" % (s.state, s.num_peers, s.total_upload, s.total_download))
    try:
        infos = h.get_peer_info()
    except Exception as error:
        infos = []
        logline("peer info unavailable: %s" % error)
    for peer in infos:
        # libtorrent's own verdict on this connection: "encrypted" in the flags is its
        # statement that the session is MSE, not ours
        logline("peer %s flags=%s" % (peer.ip, peer.flags))
    time.sleep(1.0)
logline("done")
