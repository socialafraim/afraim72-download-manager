"""BEP 12 tier order, measured on libtorrent 2.1.3 as the other side.

Two loopback trackers: one answers with a real bencoded reply, the other accepts the
connection, reads the request line, and closes without answering (a tracker that is up but
broken, which is exactly the case a tier list exists for). The torrent document declares them
in two tiers. Two scenarios:

  dead-first   tier 0 = broken, tier 1 = alive   -> tier 0 must be hit, then tier 1
  alive-first  tier 0 = alive,  tier 1 = broken  -> tier 0 answered, tier 1 must never be hit

The log records every request libtorrent actually made, in order, so the claim rests on
observed traffic and not on what the document asked for.
"""
import sys, os, socket, threading, time
import libtorrent as lt

mode = sys.argv[1] if len(sys.argv) > 1 else "dead-first"
log_path = sys.argv[2] if len(sys.argv) > 2 else "/tmp/tracker-tiers.log"

hits = []  # (monotonic ts, label, request line)
lock = threading.Lock()


def logline(msg):
    line = "[tier-tracker] " + msg
    print(line, flush=True)
    with open(log_path, "a") as f:
        f.write(line + "\n")


def record(label, line):
    with lock:
        hits.append((time.monotonic(), label, line))
    logline("hit %s: %s" % (label, line))


def serve_alive(sock, label):
    while True:
        try:
            conn, _ = sock.accept()
        except OSError:
            return
        def handle(c, label=label):
            try:
                c.settimeout(5)
                data = b""
                while b"\r\n\r\n" not in data and len(data) < 16384:
                    chunk = c.recv(4096)
                    if not chunk:
                        break
                    data += chunk
                line = data.split(b"\r\n")[0].decode("latin-1") if data else ""
                record(label, line)
                body = b"d8:completei0e10:incompletei0e8:intervali60e5:peers0:e"
                c.sendall(b"HTTP/1.0 200 OK\r\nContent-Type: text/plain\r\nContent-Length: "
                          + str(len(body)).encode() + b"\r\n\r\n" + body)
            except OSError:
                pass
            finally:
                try:
                    c.close()
                except OSError:
                    pass
        threading.Thread(target=handle, args=(conn,), daemon=True).start()


def serve_broken(sock, label):
    """Up, accepts, records the request, and answers 500: a tracker that fails fast."""
    while True:
        try:
            conn, _ = sock.accept()
        except OSError:
            return
        def handle(c, label=label):
            try:
                c.settimeout(5)
                data = b""
                while b"\r\n\r\n" not in data and len(data) < 16384:
                    chunk = c.recv(4096)
                    if not chunk:
                        break
                    data += chunk
                line = data.split(b"\r\n")[0].decode("latin-1") if data else ""
                record(label, line)
                c.sendall(b"HTTP/1.0 500 Internal Server Error\r\nContent-Length: 0\r\n\r\n")
            except OSError:
                pass
            finally:
                try:
                    c.close()
                except OSError:
                    pass
        threading.Thread(target=handle, args=(conn,), daemon=True).start()


def start(handler, label):
    sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    sock.bind(("127.0.0.1", 0))
    sock.listen(16)
    threading.Thread(target=handler, args=(sock, label), daemon=True).start()
    return sock.getsockname()[1]


alive_port = start(serve_alive, "alive")
broken_port = start(serve_broken, "broken")
if mode == "dead-first":
    tier0, tier1 = ("broken", broken_port), ("alive", alive_port)
else:
    tier0, tier1 = ("alive", alive_port), ("broken", broken_port)
logline("mode %s: tier0=%s:%d tier1=%s:%d" % (mode, tier0[0], tier0[1], tier1[0], tier1[1]))

# The document is written here, byte by byte, so the tiers are exactly the ones this run
# means to declare - not a rebuild through an API that could regroup them.
import hashlib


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


payload = bytes(range(256)) * 64  # 16384 bytes: exactly one piece
info = {
    "length": len(payload),
    "name": "payload.bin",
    "piece length": 16384,
    "pieces": hashlib.sha1(payload).digest(),
}
tier0_url = "http://127.0.0.1:%d/announce" % tier0[1]
tier1_url = "http://127.0.0.1:%d/announce" % tier1[1]
doc = {
    "announce": tier0_url,
    "announce-list": [[tier0_url], [tier1_url]],
    "info": info,
}
torrent_path = "/tmp/tier-payload/tier.torrent"
os.makedirs("/tmp/tier-payload", exist_ok=True)
with open(torrent_path, "wb") as f:
    f.write(benc(doc))

ti = lt.torrent_info(torrent_path)
logline("document tiers: " + ", ".join("%d:%s" % (t.tier, t.url) for t in ti.trackers()))

settings = {
    "listen_interfaces": "127.0.0.1:0",
    "enable_lsd": False,
    "enable_dht": False,
    "enable_upnp": False,
    "enable_natpmp": False,
    "announce_to_all_tiers": False,
    "announce_to_all_trackers": False,
}
ses = lt.session(settings)
ses.set_alert_mask(lt.alert.category_t.all_categories)
logline("libtorrent " + lt.version)
st = ses.get_settings()
logline("policy read-back: announce_to_all_tiers=%s announce_to_all_trackers=%s"
        % (st["announce_to_all_tiers"], st["announce_to_all_trackers"]))
params = {"ti": ti, "save_path": "/tmp/tier-save"}
os.makedirs("/tmp/tier-save", exist_ok=True)
handle = ses.add_torrent(params)

# libtorrent's own account of which tracker URL it spoke to, in order: every tracker_*_alert
# carries the url, so the order of the alerts is the order of the announces.
announces = []


def drain_alerts():
    for a in ses.pop_alerts():
        name = type(a).__name__
        url = getattr(a, "url", None)
        if name.startswith("tracker_") and url:
            announces.append((name, url))
            logline("alert %s %s" % (name, url))


deadline = time.monotonic() + 25
while time.monotonic() < deadline:
    time.sleep(0.5)
    drain_alerts()
    st = handle.status()
    if len(hits) >= 2 and mode == "dead-first":
        break
    if len(hits) >= 1 and mode == "alive-first" and time.monotonic() > deadline - 15:
        break
drain_alerts()
ses.pause()

logline("libtorrent announces: " + " -> ".join("%s %s" % (n, u) for n, u in announces))
urls_in_order = [u for _, u in announces]
tier0_url = "http://127.0.0.1:%d/announce" % tier0[1]
tier1_url = "http://127.0.0.1:%d/announce" % tier1[1]
if mode == "dead-first":
    seen0 = next((i for i, u in enumerate(urls_in_order) if u == tier0_url), None)
    seen1 = next((i for i, u in enumerate(urls_in_order) if u == tier1_url), None)
    said = seen0 is not None and seen1 is not None and seen0 < seen1
    logline("VERDICT(libtorrent log) %s: tier 0 (%s) then tier 1 (%s) - %s"
            % ("PASS" if said else "FAIL", tier0_url, tier1_url, urls_in_order))
else:
    said = tier0_url in urls_in_order and tier1_url not in urls_in_order
    logline("VERDICT(libtorrent log) %s: tier 1 (%s) never named - %s"
            % ("PASS" if said else "FAIL", tier1_url, urls_in_order))

with lock:
    order = [(label, line) for _, label, line in sorted(hits)]
logline("order: " + " -> ".join("%s" % label for label, _ in order))
labels = [label for label, _ in order]
if mode == "dead-first":
    ok = labels[:2] == ["broken", "alive"]
    logline("VERDICT %s: tier 0 was tried first, then tier 1 answered (%s)"
            % ("PASS" if ok else "FAIL", labels))
else:
    ok = "alive" in labels and "broken" not in labels
    logline("VERDICT %s: tier 0 answered and tier 1 was never contacted (%s)"
            % ("PASS" if ok else "FAIL", labels))
sys.exit(0 if ok else 1)
