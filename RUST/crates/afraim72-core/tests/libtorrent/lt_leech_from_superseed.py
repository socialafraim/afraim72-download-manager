"""libtorrent 2.1 downloads from our BEP 16 super-seeding listener.

Usage: lt_leech_from_superseed.py <save_dir> <torrent_path> <log> <seeder_port>

The seeder port is handed in directly and every other peer source is off (DHT, LSD, UPnP,
NAT-PMP), so a finished download can only have come from that one listener. libtorrent is
never told what the seeder holds: the only piece it can learn about is the one our HAVE
names, which is what makes this a proof of the super-seeding conversation and not just of
"a file arrived".

Prints READY, then one `pieces n/m` line whenever the count changes, then
VERIFIED <infohash> <downloaded_bytes> when every piece checks out, or FAILED <reason>.
"""
import sys, time
import libtorrent as lt

save_dir, torrent_path, log, port = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4])


def logline(msg):
    line = "[lt-leech] " + msg
    with open(log, "a") as f:
        f.write(line + "\n")
    try:
        print(line, flush=True)
    except BrokenPipeError:
        # the parent stopped reading once it had the verdict; the log file is the record
        pass


settings = {
    "listen_interfaces": "127.0.0.1:0",
    "enable_dht": False,
    "enable_lsd": False,
    "enable_upnp": False,
    "enable_natpmp": False,
    "alert_mask": 0xFFFFFFFF,
    # our seeder and libtorrent share 127.0.0.1, and libtorrent's default rule closes every
    # connection from an IP it already has one from ("connected to ourselves"). That is a
    # harness artefact of one loopback address, not a product finding - the same knob the
    # seeding harness sets for the same reason.
    "allow_multiple_connections_per_ip": True,
}
ses = lt.session(settings)
ti = lt.torrent_info(torrent_path)
p = lt.add_torrent_params()
p.ti = ti
p.save_path = save_dir
p.flags &= ~lt.torrent_flags.auto_managed
p.flags &= ~lt.torrent_flags.paused
p.flags &= ~lt.torrent_flags.seed_mode
# the seeder is the only peer there is: handed in directly, so nothing else can be the source
p.peers = [("127.0.0.1", port)]
h = ses.add_torrent(p)
h.resume()
logline("libtorrent %s leeching %s from 127.0.0.1:%d" % (lt.version, ti.info_hash(), port))
print("READY %d %s" % (port, ti.info_hash()), flush=True)

deadline = time.time() + 120
seen = 0
while time.time() < deadline:
    s = h.status()
    if s.num_pieces != seen:
        seen = s.num_pieces
        logline("pieces %d/%d" % (seen, ti.num_pieces()))
    if s.is_seeding or s.progress >= 1.0:
        break
    for a in ses.pop_alerts():
        if isinstance(a, lt.peer_log_alert):
            logline("peerlog: " + str(a).replace("\n", " "))
    time.sleep(0.25)

s = h.status()
if s.progress >= 1.0 or s.is_seeding:
    # libtorrent hash-checks every piece it writes, so its own verdict is the verification
    print("VERIFIED %s %d" % (ti.info_hash(), s.total_download), flush=True)
    logline(
        "verified: pieces=%d/%d downloaded=%d peers=%d"
        % (s.num_pieces, ti.num_pieces(), s.total_download, s.num_peers)
    )
    sys.exit(0)

print(
    "FAILED progress=%.3f pieces=%d/%d" % (s.progress, s.num_pieces, ti.num_pieces()),
    flush=True,
)
logline("failed: progress=%.3f peers=%d" % (s.progress, s.num_peers))
sys.exit(2)
