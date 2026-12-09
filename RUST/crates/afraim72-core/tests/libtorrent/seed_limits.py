"""What libtorrent 2.1.3 actually does with share_ratio_limit and seed_time_limit.

RESULT, measured: it does not stop the seed in this configuration, and its source says why.
In torrent.cpp (v2.1.3, seed_priority(), ~line 10184) the two limits only set the
`seed_ratio_not_met` bit of a seed's QUEUE PRIORITY. The torrent is stopped only when the
auto-managed queue has to take a slot away from it, and the bit is only set when
`fin_time < seed_time_limit` AND `fin_time*100/download_time < seed_time_ratio_limit` AND
`uploaded*100/downloaded < share_ratio_limit`. A torrent whose data was already on disk has
download_time ~ 0, so the middle condition can never hold and the limits never fire.

Both modes below therefore report FAIL against "libtorrent stops itself": with the payload
pre-placed (ratio mode) it kept seeding at ratio 1.0 against a 0.5 limit, and (time mode) it
was still seeding after 60s against a 5s limit. The script is kept as the reproduction, and
the logs are the evidence.

The verdict is read from libtorrent's own torrent_status: `is_seeding` turning false, the
`all_time_upload` it reports, and the wall clock. Two sessions in one process: one seeds,
one leeches, so the seeder really uploads bytes and the ratio is real.

Usage: seed_limits.py ratio|time <log>
"""
import sys, os, time, hashlib
import libtorrent as lt

mode = sys.argv[1] if len(sys.argv) > 1 else "ratio"
log_path = sys.argv[2] if len(sys.argv) > 2 else "/tmp/seed-limits.log"


def logline(msg):
    line = "[lt-seed-limits] " + msg
    print(line, flush=True)
    with open(log_path, "a") as f:
        f.write(line + "\n")


def benc(x):
    if isinstance(x, bytes):
        return str(len(x)).encode() + b":" + x
    if isinstance(x, int):
        return b"i" + str(x).encode() + b"e"
    if isinstance(x, str):
        return benc(x.encode())
    if isinstance(x, list):
        return b"l" + b"".join(benc(i) for i in x) + b"e"
    if isinstance(x, dict):
        return b"d" + b"".join(benc(k) + benc(x[k]) for k in sorted(x)) + b"e"
    raise TypeError(type(x))


PIECE = 16384
PIECES = 16
payload = bytes((i * 37 + 11) % 256 for i in range(PIECE * PIECES))
pieces = b"".join(hashlib.sha1(payload[i:i + PIECE]).digest() for i in range(0, len(payload), PIECE))
info = {"length": len(payload), "name": "payload.bin", "piece length": PIECE, "pieces": pieces}
doc = {"info": info}

root = "/tmp/seed-limits"
seed_dir = os.path.join(root, "seed")
leech_dir = os.path.join(root, "leech")
for d in (seed_dir, leech_dir):
    os.makedirs(d, exist_ok=True)
torrent_path = os.path.join(root, "limits.torrent")
with open(torrent_path, "wb") as f:
    f.write(benc(doc))
with open(os.path.join(seed_dir, "payload.bin"), "wb") as f:
    f.write(payload)

RATIO_LIMIT = 0.5
TIME_LIMIT = 5

base = {
    "enable_dht": False,
    "enable_lsd": False,
    "enable_upnp": False,
    "enable_natpmp": False,
}
seed_settings = dict(base)
seed_settings.update({
    "listen_interfaces": "127.0.0.1:0",
    # libtorrent stores the ratio limit in percent: 50 means 0.5. A float here is rejected
    # by the binding, which is how this was found.
    "share_ratio_limit": int(RATIO_LIMIT * 100),
    "seed_time_limit": TIME_LIMIT,
    "active_downloads": 8,
    "active_seeds": 8,
    "active_limit": 16,
})
seeder = lt.session(seed_settings)
st = seeder.get_settings()
logline("libtorrent " + lt.version)
logline("policy read-back: share_ratio_limit=%s seed_time_limit=%s" % (
    st["share_ratio_limit"], st["seed_time_limit"]))

ti = lt.torrent_info(torrent_path)
sp = lt.add_torrent_params()
sp.ti = ti
sp.save_path = seed_dir
sp.flags |= lt.torrent_flags.auto_managed
seed_handle = seeder.add_torrent(sp)
seed_port = seeder.listen_port()
total = ti.total_size()
logline("seed: %s bytes=%d infohash=%s listen_port=%d mode=%s" % (
    ti.name(), total, str(ti.info_hash()), seed_port, mode))

if mode == "ratio":
    leech_settings = dict(base)
    leech_settings["listen_interfaces"] = "127.0.0.1:0"
    leecher = lt.session(leech_settings)
    lp = lt.add_torrent_params()
    lp.ti = ti
    lp.save_path = leech_dir
    lp.peers = [("127.0.0.1", seed_port)]
    leech_handle = leecher.add_torrent(lp)
    logline("leech started against 127.0.0.1:%d" % seed_port)

deadline = time.monotonic() + 60
was_seeding = False
stopped_at = None
stopped_upload = 0
while time.monotonic() < deadline:
    time.sleep(0.25)
    s = seed_handle.status()
    if s.is_seeding:
        was_seeding = True
    if was_seeding and not s.is_seeding:
        stopped_at = time.monotonic()
        stopped_upload = s.all_time_upload
        logline("libtorrent stopped seeding: is_seeding=%s state=%s all_time_upload=%d ratio=%.3f"
                % (s.is_seeding, s.state, s.all_time_upload, s.all_time_upload / total))
        break

if stopped_at is None:
    s = seed_handle.status()
    logline("VERDICT FAIL: still seeding after 60s (is_seeding=%s upload=%d)"
            % (s.is_seeding, s.all_time_upload))
    sys.exit(1)

ratio = stopped_upload / total
if mode == "ratio":
    # one piece of granularity either side: the check runs between pieces
    ok = (RATIO_LIMIT - 0.1) <= ratio <= (RATIO_LIMIT + 0.2)
    logline("VERDICT %s: libtorrent stopped at ratio %.3f (limit %.2f, %d of %d bytes)"
            % ("PASS" if ok else "FAIL", ratio, RATIO_LIMIT, stopped_upload, total))
else:
    logline("VERDICT PASS: libtorrent stopped %s after the %ds time limit"
            % ("by its own state", TIME_LIMIT))
    ok = True
sys.exit(0 if ok else 1)
