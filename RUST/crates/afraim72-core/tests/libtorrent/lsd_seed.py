"""libtorrent 2.1.3 seeds a torrent and announces it ONLY on the BEP 14 multicast group.

No tracker, no DHT, no explicit peer list: the only way our engine can find this seeder is by
listening on the local discovery group.

The torrent document is written by the test and handed in here, never rebuilt in this script:
a document rebuilt here came out with a different infohash than the one libtorrent reported for
the same data, which would have made the two sides talk about two different torrents.

Usage: lsd_seed.py <share_dir> <torrent_path> <log>
Prints READY <listen_port> <infohash> once the session is up, then serves until <log>.stop.
"""
import sys, os, time
import libtorrent as lt

share_dir, torrent_path, log = sys.argv[1:4]


def logline(msg):
    line = "[lt-lsd-seed] " + msg
    print(line, flush=True)
    with open(log, "a") as f:
        f.write(line + "\n")


if not os.path.exists(torrent_path):
    raise SystemExit("no torrent document at %s" % torrent_path)

settings = {
    "listen_interfaces": "0.0.0.0:0",
    "enable_lsd": True,
    "enable_dht": False,
    "enable_upnp": False,
    "enable_natpmp": False,
}
ses = lt.session(settings)
st = ses.get_settings()
logline("libtorrent " + lt.version)
logline("settings: lsd=%s dht=%s listen=%s" % (
    st["enable_lsd"], st["enable_dht"], st["listen_interfaces"]))
ti = lt.torrent_info(torrent_path)
p = lt.add_torrent_params()
p.ti = ti
p.save_path = share_dir
h = ses.add_torrent(p)
h.resume()
infohash = str(ti.info_hash())
port = ses.listen_port()
logline("added %s infohash=%s listen_port=%s announce_urls=%s" % (
    ti.name(), infohash, port, [str(u) for u in ti.trackers()]))
print("READY %d %s %s" % (port, infohash, torrent_path), flush=True)

stop = log + ".stop"
deadline = time.time() + int(os.environ.get("LT_DEADLINE", "120"))
while time.time() < deadline and not os.path.exists(stop):
    for a in ses.pop_alerts():
        logline("alert: " + a.message())
    s = h.status()
    if s.num_peers:
        logline("peers=%d up=%d state=%s" % (s.num_peers, s.total_upload, s.state))
    time.sleep(0.25)
logline("stopping; uploaded=%d" % h.status().total_upload)
