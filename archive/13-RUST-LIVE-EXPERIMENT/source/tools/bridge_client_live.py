#!/usr/bin/env python3
"""Signed BRIDGE-API client — acts exactly as the MV3 extension does
(BRIDGE-API.md §2): HMAC-SHA256 over method\\npath\\ntime\\nnonce (+sha256 body for v2).
Live-run helper for the v2.10-R5 experiment. Prints raw responses."""
import hashlib, hmac, json, sys, time, urllib.request, secrets

PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 7272
BASE = f"http://127.0.0.1:{PORT}"
ORIGIN = "chrome-extension://afraim72-live-demo"

def raw(method, path, headers=None, body=b""):
    req = urllib.request.Request(BASE + path, data=body if method == "POST" else None, method=method)
    for k, v in (headers or []):
        req.add_header(k, v)
    req.add_header("Origin", ORIGIN)
    try:
        with urllib.request.urlopen(req, timeout=10) as r:
            return r.status, r.read()
    except urllib.error.HTTPError as e:
        return e.code, e.read()

def sign_headers(token, method, path, body=b"", v2=False, nonce=None, time_s=None):
    t = str(time_s if time_s is not None else int(time.time()))
    n = nonce or secrets.token_hex(12)
    if v2:
        payload = hashlib.sha256(body if body else path.encode()).hexdigest()
        s = f"{method}\n{path}\n{t}\n{n}\n{payload}"
    else:
        s = f"{method}\n{path}\n{t}\n{n}"
    sig = hmac.new(token.encode(), s.encode(), hashlib.sha256).hexdigest()
    return [("X-A72-Time", t), ("X-A72-Nonce", n), ("X-A72-Sign", sig)]

print("== pair (unsigned, extension origin, auto-pair ON) ==")
c, b = raw("GET", "/pair")
print(c, b.decode())
token = json.loads(b)["token"]

print("\n== signed GET /ping (v1) ==")
c, b = raw("GET", "/ping", sign_headers(token, "GET", "/ping"))
print(c, b.decode())

print("\n== signed GET /ping (v2 — body-digest string) ==")
c, b = raw("GET", "/ping", sign_headers(token, "GET", "/ping", v2=True))
print(c, b.decode())

print("\n== signed GET /queue (honest empty) ==")
c, b = raw("GET", "/queue", sign_headers(token, "GET", "/queue"))
print(c, b.decode())

print("\n== signed POST /add — REAL download through the bridge (test-videos 1MB) ==")
add_body = json.dumps({"url": "https://test-videos.co.uk/vids/bigbuckbunny/mp4/h264/720/Big_Buck_Bunny_720_10s_1MB.mp4",
                       "kind": "link", "name": "bridge-live-1MB.mp4"}).encode()
c, b = raw("POST", "/add", sign_headers(token, "POST", "/add", add_body, v2=True), add_body)
print(c, b.decode())

print("\n== duplicate /add while active → 409 already-in-queue ==")
c, b = raw("POST", "/add", sign_headers(token, "POST", "/add", add_body, v2=True), add_body)
print(c, b.decode())

print("\n== poll /queue until the item completes (engine downloading for real) ==")
t0 = time.time()
while time.time() - t0 < 60:
    c, b = raw("GET", "/queue", sign_headers(token, "GET", "/queue"))
    items = json.loads(b)["items"]
    it = items[0] if items else None
    if it and it["state"] in ("done", "failed"):
        print(f"{time.time()-t0:5.1f}s  state={it['state']} percent={it['percent']:.1f} kbps={it['kbps']}")
        break
    print(f"{time.time()-t0:5.1f}s  state={it['state'] if it else '-'} percent={(it['percent'] if it else 0):.1f} kbps={(it['kbps'] if it else 0)}")
    time.sleep(2)

print("\n== signed POST /pause-all + /resume-all ==")
for p in ("/pause-all", "/resume-all"):
    c, b = raw("POST", p, sign_headers(token, "POST", p, b"{}", v2=True), b"{}")
    print(p, c, b.decode())

print("\n== signed GET /rss/check (engine answers honestly) ==")
c, b = raw("GET", "/rss/check", sign_headers(token, "GET", "/rss/check"))
print(c, b.decode())

print("\n== tamper law: wrong token → 401 bad-signature ==")
c, b = raw("GET", "/ping", sign_headers("00" * 32, "GET", "/ping"))
print(c, b.decode())

print("\n== tamper law: replayed nonce → 401 replay ==")
t = str(int(time.time()))
n = secrets.token_hex(12)
h1 = sign_headers(token, "GET", "/ping", nonce=n, time_s=t)
c1, b1 = raw("GET", "/ping", h1); print("first :", c1, b1.decode())
c2, b2 = raw("GET", "/ping", h1); print("replay:", c2, b2.decode())

print("\n== tamper law: stale time (>±120s) → 401 bad-time ==")
c, b = raw("GET", "/ping", sign_headers(token, "GET", "/ping", time_s=int(time.time()) - 1000))
print(c, b.decode())

print("\n== tamper law: web-page origin → 403 origin-denied (no extension origin) ==")
c, b = raw("GET", "/ping", sign_headers(token, "GET", "/ping"))
# rebuild with a web origin
req = urllib.request.Request(BASE + "/ping")
for k, v in sign_headers(token, "GET", "/ping"): req.add_header(k, v)
req.add_header("Origin", "https://evil.example.com")
try:
    with urllib.request.urlopen(req, timeout=10) as r: print(r.status, r.read().decode())
except urllib.error.HTTPError as e: print(e.code, e.read().decode())
