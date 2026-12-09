"""libtorrent 2.1 downloads what our engine seeds. Evidence goes to the log path."""
import sys, os, socket, hashlib, time
import libtorrent as lt

torrent, save_dir, peer_port, expected, log = sys.argv[1:6]
enc = sys.argv[6] if len(sys.argv) > 6 else "prefer"


def logline(msg):
    line = "[lt-download] " + msg
    print(line, flush=True)
    with open(log, "a") as f:
        f.write(line + "\n")


# Which loopback address this leecher sits on is part of the scenario, not a constant: a
# real swarm has peers on different addresses, and a test that always dials from 127.0.0.1
# cannot tell "our accept path refused the peer" from "the peer was never where we looked".
listen_host = os.environ.get("AFRAIM72_LT_LISTEN_HOST", "127.0.0.1")
peer_host = os.environ.get("AFRAIM72_LT_PEER_HOST", "127.0.0.1")
allow_multiple = os.environ.get("AFRAIM72_LT_ALLOW_MULTIPLE", "1") not in ("0", "false", "no")
# BEP 14: with lsd on and no explicit peer, the only way this client can learn where we are is
# the multicast group. That is the whole point of the run.
lsd = os.environ.get("AFRAIM72_LT_LSD", "0") not in ("0", "false", "no")
no_peers = os.environ.get("AFRAIM72_LT_NO_PEERS", "0") not in ("0", "false", "no")

# The bind line comes first: if the address cannot be bound the run is a harness problem,
# and the log has to say so before anything else can be blamed on the engine.
try:
    probe = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    probe.bind((listen_host, 0))
    logline("bind %s: ok (port %d)" % (listen_host, probe.getsockname()[1]))
    probe.close()
except OSError as error:
    logline("bind %s: FAILED (%s)" % (listen_host, error))

settings = {
    "listen_interfaces": "%s:0" % listen_host,
    "allow_multiple_connections_per_ip": allow_multiple,
    "enable_lsd": lsd,
    # no second enable_lsd here: a duplicate key in a dict literal is silently overridden by
    # the later one, which is how the first version of this run had local discovery off while
    # the environment said it was on
    "enable_dht": False,
    "enable_upnp": False, "enable_natpmp": False,
}
if enc == "plain":
    settings["out_enc_policy"] = int(lt.enc_policy.pe_disabled)
    settings["in_enc_policy"] = int(lt.enc_policy.pe_disabled)
elif enc == "forced":
    # pe_forced: libtorrent will not speak to a peer that cannot encrypt, so a successful
    # download is proof the session really was encrypted, not a fallback.
    # Take the number from the binding, never from the C++ header: in this binding
    # pe_forced is 0 and pe_disabled is 2, the reverse of the header's order, and a literal
    # 2 here silently meant "never encrypt".
    settings["out_enc_policy"] = int(lt.enc_policy.pe_forced)
    settings["in_enc_policy"] = int(lt.enc_policy.pe_forced)
ses = lt.session(settings)
logline("libtorrent " + lt.version)
st = ses.get_settings()
logline("policy read-back: enc=%s out=%s in=%s (pe_forced=%d pe_disabled=%d pe_enabled=%d)"
        " listen=%s multiple=%s lsd=%s" % (
    enc, st["out_enc_policy"], st["in_enc_policy"],
    int(lt.enc_policy.pe_forced), int(lt.enc_policy.pe_disabled),
    int(lt.enc_policy.pe_enabled),
    st["listen_interfaces"], st["allow_multiple_connections_per_ip"],
    st["enable_lsd"]))
ti = lt.torrent_info(torrent)
p = lt.add_torrent_params()
p.ti = ti
p.save_path = save_dir
if not no_peers:
    p.peers = [(peer_host, int(peer_port))]
h = ses.add_torrent(p)
h.resume()
logline("added %s (%s)" % (ti.name(), ti.info_hash()))
logline("encryption policy: %s" % enc)
if no_peers:
    logline("peer source: local service discovery only (no tracker, no explicit peer)")
else:
    logline("connect_peer -> %s" % h.connect_peer((peer_host, int(peer_port))))
    logline("connecting to our engine at %s:%s" % (peer_host, peer_port))
logline("handle valid=%s paused=%s" % (h.is_valid(), h.status().paused))

deadline = time.time() + int(os.environ.get("LT_DEADLINE", "90"))
s = h.status()
while time.time() < deadline:
    s = h.status()
    try:
        peers = h.get_peer_info()
    except Exception as error:  # never hide a binding difference
        peers = []
        logline("peer info unavailable: %s" % error)
    for peer in peers:
        logline("peer %s flags=%s" % (peer.ip, peer.flags))
    if s.is_seeding:
        break
    for a in ses.pop_alerts():
        if isinstance(a, lt.peer_log_alert):
            # mse.cpp names every stage of the encrypted handshake here; it is the only
            # place that says where a failed handshake stopped
            logline("peerlog: " + str(a).replace("\n", " "))
        else:
            logline("alert: " + a.message())
    time.sleep(0.2)
logline("state=%s progress=%.4f done=%d peers=%d down=%d up=%d" % (
    s.state, s.progress, s.total_done, s.num_peers, s.total_download, s.total_upload))
if not s.is_seeding:
    logline("FAILED: the download never completed")
    sys.exit(2)
path = os.path.join(save_dir, ti.name())
got = hashlib.sha1(open(path, "rb").read()).hexdigest()
logline("file=%s bytes=%d sha1=%s" % (path, os.path.getsize(path), got))
if got != expected:
    logline("FAILED: sha1 %s != expected %s" % (got, expected))
    sys.exit(3)
logline("VERIFIED byte-exact sha1=" + got)
