"""libtorrent 2.1 downloads what our engine seeds. Evidence goes to the log path."""
import sys, os, hashlib, time
import libtorrent as lt

torrent, save_dir, peer_port, expected, log = sys.argv[1:6]
enc = sys.argv[6] if len(sys.argv) > 6 else "prefer"


def logline(msg):
    line = "[lt-download] " + msg
    print(line, flush=True)
    with open(log, "a") as f:
        f.write(line + "\n")


settings = {
    "listen_interfaces": "127.0.0.1:0",
    "enable_dht": False, "enable_lsd": False,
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
logline("policy read-back: enc=%s out=%s in=%s (pe_forced=%d pe_disabled=%d pe_enabled=%d)" % (
    enc, st["out_enc_policy"], st["in_enc_policy"],
    int(lt.enc_policy.pe_forced), int(lt.enc_policy.pe_disabled),
    int(lt.enc_policy.pe_enabled)))
ti = lt.torrent_info(torrent)
p = lt.add_torrent_params()
p.ti = ti
p.save_path = save_dir
p.peers = [("127.0.0.1", int(peer_port))]
h = ses.add_torrent(p)
h.resume()
logline("added %s (%s)" % (ti.name(), ti.info_hash()))
logline("encryption policy: %s" % enc)
logline("connect_peer -> %s" % h.connect_peer(("127.0.0.1", int(peer_port))))
logline("handle valid=%s paused=%s" % (h.is_valid(), h.status().paused))
logline("connecting to our engine at 127.0.0.1:%s" % peer_port)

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
