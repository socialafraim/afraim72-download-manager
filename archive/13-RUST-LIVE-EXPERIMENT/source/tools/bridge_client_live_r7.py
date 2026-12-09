#!/usr/bin/env python3
"""Signed BRIDGE-API client — R7 extension surfaces (cycle-1/2/3 features).
Acts exactly as the MV3 extension does (BRIDGE-API §2 signing) and exercises,
live: categories (H-6 ask/move law), tags, advanced search (O-8), .a72list
export/import (O-3), trash+restore (H-1), alt-speed windows (D14), watched
folders + a real drop import, RSS rules (H-8) with an honest engine check,
partial-loss (O-10) and the empty-dir sweep (O-9). Prints raw responses."""
import hashlib, hmac, json, os, secrets, sys, time, urllib.request

PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 7272
BASE = f"http://127.0.0.1:{PORT}"
ORIGIN = "chrome-extension://afraim72-live-demo"
DL = sys.argv[2] if len(sys.argv) > 2 else "."

def raw(method, path, headers=None, body=b""):
    req = urllib.request.Request(BASE + path, data=body if method == "POST" else None, method=method)
    for k, v in (headers or []):
        req.add_header(k, v)
    req.add_header("Origin", ORIGIN)
    try:
        with urllib.request.urlopen(req, timeout=20) as r:
            return r.status, r.read()
    except urllib.error.HTTPError as e:
        return e.code, e.read()

def sign(token, method, target, body=b""):
    # v2 wire law (bridge verify): PATH field is BARE (no query) and the
    # URL digest covers the full "path?query" (live-found L39: signing the
    # full target in the path field → 401 bad-token).
    t = str(int(time.time()))
    n = secrets.token_hex(12)
    bare = target.split("?")[0]
    payload = hashlib.sha256(body if body else target.encode()).hexdigest()
    s = f"{method}\n{bare}\n{t}\n{n}\n{payload}"
    sig = hmac.new(token.encode(), s.encode(), hashlib.sha256).hexdigest()
    return [("X-A72-Time", t), ("X-A72-Nonce", n), ("X-A72-Sign", sig)]

def show(title, code, body):
    print(f"\n== {title} ==")
    print(code, body.decode()[:400])

print("== pair ==")
c, b = raw("GET", "/pair")
print(c, b.decode()[:120])
token = json.loads(b)["token"]
H = lambda m, p, bd=b"": sign(token, m, p, bd)

show("categories add Movies (save_path=movies, auto_tmm)", *raw("POST", "/categories/add",
     H("POST", "/categories/add", b'{"name":"Movies","save_path":"movies","auto_tmm":true}'),
     b'{"name":"Movies","save_path":"movies","auto_tmm":true}'))
show("categories add TV under Movies (subcategory H-6)", *raw("POST", "/categories/add",
     H("POST", "/categories/add", b'{"name":"TV","parent":"Movies"}'),
     b'{"name":"TV","parent":"Movies"}'))
show("categories duplicate → 400 named", *raw("POST", "/categories/add",
     H("POST", "/categories/add", b'{"name":"Movies"}'), b'{"name":"Movies"}'))
show("GET /categories", *raw("GET", "/categories", H("GET", "/categories")))

# a real download lands in the queue
add_body = json.dumps({"url": "https://test-videos.co.uk/vids/bigbuckbunny/mp4/h264/720/Big_Buck_Bunny_720_10s_1MB.mp4",
                       "kind": "link", "name": "bunny.mp4"}).encode()
show("POST /add bunny.mp4 (real internet download)", *raw("POST", "/add", H("POST", "/add", add_body), add_body))
time.sleep(1)
c, b = raw("GET", "/queue", H("GET", "/queue"))
qid = json.loads(b)["items"][0]["id"]
show(f"POST /items/{qid} category=Movies (ask law)", *raw("POST", "/items/category",
     H("POST", "/items/category", json.dumps({"id": qid, "category": "Movies"}).encode()),
     json.dumps({"id": qid, "category": "Movies"}).encode()))
show("POST /items/tags add", *raw("POST", "/items/tags",
     H("POST", "/items/tags", json.dumps({"id": qid, "add": ["Favorite", "HD 720"]}).encode()),
     json.dumps({"id": qid, "add": ["Favorite", "HD 720"]}).encode()))
Q1 = "/queue?q=bunny&tag=favorite"
Q2 = "/queue?min_size=999999"
show("GET /queue?q=bunny&tag=favorite (O-8 search)", *raw("GET", Q1, H("GET", Q1)))
show("GET /queue?min_size=999999 (size filter excludes)", *raw("GET", Q2, H("GET", Q2)))

show("GET /a72list export (O-3)", *raw("GET", "/a72list", H("GET", "/a72list")))
doc = json.loads(raw("GET", "/a72list", H("GET", "/a72list"))[1])["document"]
doc_text = json.dumps(doc)  # the route wants the document TEXT
show("POST /a72list import merge", *raw("POST", "/a72list",
     H("POST", "/a72list", json.dumps({"list": doc_text}).encode()),
     json.dumps({"list": doc_text}).encode()))
show("POST /a72list import of a NEWER version → named refusal", *raw("POST", "/a72list",
     H("POST", "/a72list", json.dumps({"list": '{"schema":"a72list","version":99,"items":[]}'}).encode()),
     json.dumps({"list": '{"schema":"a72list","version":99,"items":[]}'}).encode()))

show("categories remove with items force=false → 409 count (H-6)", *raw("POST", "/categories/remove",
     H("POST", "/categories/remove", b'{"name":"Movies"}'), b'{"name":"Movies"}'))
show("POST /pause-all (real stop → Paused)", *raw("POST", "/pause-all", H("POST", "/pause-all", b"{}"), b"{}"))
time.sleep(1)
show("POST /items/remove list-only → trash (H-1)", *raw("POST", "/items/remove",
     H("POST", "/items/remove", json.dumps({"id": qid, "scope": "list-only"}).encode()),
     json.dumps({"id": qid, "scope": "list-only"}).encode()))
show("GET /trash (the record is there)", *raw("GET", "/trash", H("GET", "/trash")))
show("POST /trash/restore (undo)", *raw("POST", "/trash/restore",
     H("POST", "/trash/restore", json.dumps({"id": qid}).encode()),
     json.dumps({"id": qid}).encode()))

show("POST /speed/windows/add 0000-2359 all-days 128kbps", *raw("POST", "/speed/windows/add",
     H("POST", "/speed/windows/add", b'{"days":[0,1,2,3,4,5,6],"from_hhmm":0,"to_hhmm":1439,"kbps_limit":128}'),
     b'{"days":[0,1,2,3,4,5,6],"from_hhmm":0,"to_hhmm":1439,"kbps_limit":128}'))
show("GET /speed (effective_kbps_now honest)", *raw("GET", "/speed", H("GET", "/speed")))
show("POST /speed/windows/remove 0", *raw("POST", "/speed/windows/remove",
     H("POST", "/speed/windows/remove", b'{"index":0}'), b'{"index":0}'))

# watched folder: drop an .a72list with a REAL url → scanner imports → download
watch = os.path.join(DL, "watched")
os.makedirs(watch, exist_ok=True)
show("POST /watched/add", *raw("POST", "/watched/add",
     H("POST", "/watched/add", json.dumps({"path": watch}).encode()),
     json.dumps({"path": watch}).encode()))
drop = {"schema": "a72list", "version": 1, "items": [{
    "id": "w-9001", "url": "https://download.blender.org/peach/trailer/trailer_480p.mov",
    "name": "peach-trailer.mov", "category": None, "tags": [], "queue": "main",
    "state": "queued", "bytes_total": 0, "bytes_done": 0, "dest": None, "sha256": None}]}
with open(os.path.join(watch, "drop1.a72list"), "w") as f:
    json.dump(drop, f)
show("POST /watched/scan-now (real drop imported)", *raw("POST", "/watched/scan-now",
     H("POST", "/watched/scan-now", b"{}"), b"{}"))
time.sleep(2)
c, b = raw("GET", "/queue", H("GET", "/queue"))
print("\n== /queue after the watched drop ==")
print(json.dumps(json.loads(b), ensure_ascii=False)[:500])
import glob
print("watched dir now:", [os.path.basename(p) for p in glob.glob(watch + "/*")])

show("POST /rss/rules/add (real feed)", *raw("POST", "/rss/rules/add",
     H("POST", "/rss/rules/add", json.dumps({"name": "demo", "feed_url": "https://hnrss.org/frontpage",
        "must_contain": ["show"], "queue": "main"}).encode()),
     json.dumps({"name": "demo", "feed_url": "https://hnrss.org/frontpage",
        "must_contain": ["show"], "queue": "main"}).encode()))
show("POST /rss/rules/check (honest engine answer)", *raw("POST", "/rss/rules/check",
     H("POST", "/rss/rules/check", b'{"name":"demo"}'), b'{"name":"demo"}'), )
show("GET /rss/rules (seen_count only — no leak)", *raw("GET", "/rss/rules", H("GET", "/rss/rules")))
show("POST /rss/rules/clone", *raw("POST", "/rss/rules/clone",
     H("POST", "/rss/rules/clone", b'{"name":"demo","new_name":"demo-2"}'), b'{"name":"demo","new_name":"demo-2"}'))

show("POST /maintenance/sweep-empty-dirs without confirm → 400", *raw("POST", "/maintenance/sweep-empty-dirs",
     H("POST", "/maintenance/sweep-empty-dirs", b'{}'), b"{}"))
show("POST /maintenance/sweep-empty-dirs confirmed", *raw("POST", "/maintenance/sweep-empty-dirs",
     H("POST", "/maintenance/sweep-empty-dirs", b'{"confirm":true}'), b'{"confirm":true}'))

print("\n== final /queue ==")
c, b = raw("GET", "/queue", H("GET", "/queue"))
print(json.dumps(json.loads(b), ensure_ascii=False)[:600])
