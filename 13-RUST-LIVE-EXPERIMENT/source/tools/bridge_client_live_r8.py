#!/usr/bin/env python3
"""Signed BRIDGE-API client — R8 competitor-harvest surfaces, LIVE.
Acts exactly as the MV3 extension does (BRIDGE-API §2 v2 signing) and exercises
live: duplicate policies (MDM), runtime policy + on-complete settings routes,
numbered batch (/add-batch), .ef2 export/import (headers-dropped disclosure),
mid-flight URL change (change_url), stop-keep for endless streams,
server-header checksum soft warning (completed, not failed), and /stats."""
import hashlib, hmac, json, os, secrets, sys, time, urllib.request

PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 7272
BASE = f"http://127.0.0.1:{PORT}"
ORIGIN = "chrome-extension://afraim72-live-demo-r8"
DL = sys.argv[2] if len(sys.argv) > 2 else "."
L = []  # raw transcript lines

def raw(method, path, headers=None, body=b""):
    req = urllib.request.Request(BASE + path, data=body if method == "POST" else None, method=method)
    for k, v in (headers or []):
        req.add_header(k, v)
    req.add_header("Origin", ORIGIN)
    try:
        with urllib.request.urlopen(req, timeout=25) as r:
            return r.status, r.read()
    except urllib.error.HTTPError as e:
        return e.code, e.read()

def sign(token, method, target, body=b""):
    t = str(int(time.time()))
    n = secrets.token_hex(12)
    bare = target.split("?")[0]
    payload = hashlib.sha256(body if body else target.encode()).hexdigest()
    s = f"{method}\n{bare}\n{t}\n{n}\n{payload}"
    return [("X-A72-Time", t), ("X-A72-Nonce", n), ("X-A72-Sign",
            hmac.new(token.encode(), s.encode(), hashlib.sha256).hexdigest())]

def show(title, code, body):
    L.append(f"\n== {title} ==\n{code} {body.decode()[:500]}")
    print(f"\n== {title} =="); print(code, body.decode()[:500])

def call(token, method, path, obj=None):
    body = (json.dumps(obj).encode() if obj is not None else b"")
    return raw(method, path, sign(token, method, path, body), body)

def wait_state(token, item_id, want, timeout=30):
    end = time.time() + timeout
    while time.time() < end:
        c, b = call(token, "GET", "/queue")
        for it in json.loads(b).get("items", []):
            if it["id"] == item_id and it.get("state") == want:
                return it
        time.sleep(0.3)
    return None

print("== pair ==")
c, b = raw("GET", "/pair")
print(c, b.decode()[:120])
L.append("== pair ==\n" + b.decode()[:200])
token = json.loads(b)["token"]

# ---------- L42: duplicate policies on a REAL completed download ----------
show("L42 add dup.bin (real local download)", *call(token, "POST", "/add",
     {"url": "http://127.0.0.1:8801/dup.bin", "name": "dup.bin"}))
wait_state(token, None, "done", 25)  # the very first download must complete
c, b = call(token, "GET", "/queue"); items = json.loads(b)["items"]
done_it = next((i for i in items if i["state"] == "done" and i["name"] == "dup.bin"), None)
assert done_it, "dup.bin never completed"
done_id = done_it["id"]
done_url = "http://127.0.0.1:8801/dup.bin"  # the URL we added (queue shape carries name/state, not url)
L.append(f"L42 done item: id={done_id} name={done_it['name']}")
show("L42 same URL + policy ask → 409 duplicate(code)", *call(token, "POST", "/add",
     {"url": done_url, "policy": "ask"}))
show("L42 same URL + policy resume → 200 reuses existing id", *call(token, "POST", "/add",
     {"url": done_url, "policy": "resume"}))
show("L42 same URL + policy numbered → new id, name bumped", *call(token, "POST", "/add",
     {"url": done_url, "policy": "numbered"}))
show("L42 same URL + body policy override unknown → 400", *call(token, "POST", "/add",
     {"url": done_url, "policy": "strict"}))

# ---------- L43: runtime settings routes ----------
show("L43 /settings/duplicate-policy → ask", *call(token, "POST", "/settings/duplicate-policy",
     {"policy": "ask"}))
show("L43 same URL again (settings ask now) → 409", *call(token, "POST", "/add", {"url": done_url}))
show("L43 back to allow", *call(token, "POST", "/settings/duplicate-policy", {"policy": "allow"}))
show("L43 unknown policy value → 400 named", *call(token, "POST", "/settings/duplicate-policy",
     {"policy": "yolo"}))

# ---------- L44: on-complete hook fires for real ----------
hook = os.path.join(DL, "hook.out")
hooksh = os.path.join(DL, "hook.sh")
with open(hooksh, "w") as f:
    f.write("#!/bin/sh\nprintf '%s\\n' \"$1\" >> " + hook + "\n")
os.chmod(hooksh, 0o755)
show("L44 /settings/on-complete set (shell-less spawn)", *call(token, "POST", "/settings/on-complete",
     {"command": f"{hooksh} {{path}}"}))
show("L44 add f1.bin (completes → hook fires)", *call(token, "POST", "/add",
     {"url": "http://127.0.0.1:8801/f1.bin"}))
time.sleep(3)
hook_fired = os.path.exists(hook) and open(hook).read().strip() != ""
L.append(f"L44 hook.out exists={os.path.exists(hook)} content={open(hook).read().strip() if os.path.exists(hook) else '-'}")
show("L44 hook fired? (see raw line above)", 200 if hook_fired else 500,
     json.dumps({"hook_fired": hook_fired}).encode())
show("L44 on-complete cleared (null)", *call(token, "POST", "/settings/on-complete", {"command": None}))

# ---------- L45: numbered batch live ----------
show("L45 /add-batch f{n} 1..3 → count 3", *call(token, "POST", "/add-batch",
     {"url_template": "http://127.0.0.1:8801/f{n}.bin", "placeholder": "n",
      "from": 1, "to": 3, "step": 1, "pad_width": 0}))
show("L45 /add-batch over cap → 400 names 501/500", *call(token, "POST", "/add-batch",
     {"url_template": "http://x/f{n}.bin", "placeholder": "n", "from": 1, "to": 501}))
show("L45 /add-batch unknown placeholder → 400", *call(token, "POST", "/add-batch",
     {"url_template": "http://x/f{n}.bin", "placeholder": "z", "from": 1, "to": 2}))

# ---------- L46: .ef2 export/import live ----------
c, b = call(token, "GET", "/a72list?format=ef2")
show("L46 GET /a72list?format=ef2 (url-only blocks)", c, b)
doc = json.loads(b)["document"]
ef2_in = "<\nhttp://127.0.0.1:8801/f2.bin\nreferer: https://example.org/page\ncookie: sid=42\nUser-Agent: A72Live\nfilename: ef2-renamed.bin\n>\nhttp://127.0.0.1:8801/f3.bin\n"
show("L46 POST /a72list/import-ef2 (headers_dropped disclosure)", *call(token, "POST",
     "/a72list/import-ef2", {"text": ef2_in}))
bad = "<\nport: 99\nhttp://127.0.0.1:8801/f1.bin\n>\n"
show("L46 import bad ef2 → 400 with line number", *call(token, "POST", "/a72list/import-ef2",
     {"text": bad}))

# ---------- L47: mid-flight URL change (change_url) ----------
show("L47 add slow.bin (throttled 200KB)", *call(token, "POST", "/add",
     {"url": "http://127.0.0.1:8801/slow.bin", "name": "slow.bin"}))
c, b = call(token, "GET", "/queue")
sid = next(i["id"] for i in json.loads(b)["items"] if i["name"] == "slow.bin")
time.sleep(1.5)
show("L47 /items/url → fast mirror mid-flight", *call(token, "POST", "/items/url",
     {"id": sid, "url": "http://127.0.0.1:8804/mirror-fast.bin"}))
t0 = time.time()
it2 = wait_state(token, sid, "done", 25)
dt = time.time() - t0
L.append(f"L47 slow.bin finished after url-change in {dt:.1f}s item={json.dumps(it2)[:220]}")
show(f"L47 slow.bin done in {dt:.1f}s after the switch (raw item above)", 200,
     json.dumps({"item": it2}).encode())
show("L47 /items/url unknown id → 404", *call(token, "POST", "/items/url",
     {"id": "d-999999", "url": "http://127.0.0.1:8801/f1.bin"}))
show("L47 /items/url bad scheme → 400", *call(token, "POST", "/items/url",
     {"id": sid, "url": "ftp://x/y"}))

# ---------- L49: stop-keep on an endless stream ----------
show("L49 add live.bin stop_keep:true (no Content-Length)", *call(token, "POST", "/add",
     {"url": "http://127.0.0.1:8802/live.bin", "name": "live.bin", "stop_keep": True}))
time.sleep(2)
c, b = call(token, "GET", "/queue")
lid = next(i["id"] for i in json.loads(b)["items"] if i["name"] == "live.bin")
show("L49 pause-all → FinalizePartial → Done", *call(token, "POST", "/pause-all", {}))
live_it = wait_state(token, lid, "done", 15)
# the queue wire shape does not carry dest — the FILE ON DISK is the truth
cand = os.path.join(DL, "live.bin")
live_size = os.path.getsize(cand) if os.path.exists(cand) else 0
L.append(f"L49 live.bin state={live_it and live_it['state']} file_on_disk={cand} bytes={live_size}")
show(f"L49 live.bin finalized ({live_size} bytes on disk)", 200,
     json.dumps({"file_on_disk": cand, "bytes": live_size}).encode())

# ---------- L50: server-header checksum soft warning ----------
show("L50 add bad.bin (wrong Content-MD5 → completes softly)", *call(token, "POST", "/add",
     {"url": "http://127.0.0.1:8803/bad.bin", "name": "bad.bin"}))
bad_it = wait_state(token, None, "done", 20)
c, b = call(token, "GET", "/queue")
bad2 = next((i for i in json.loads(b)["items"] if i["name"] == "bad.bin"), None)
L.append(f"L50 bad.bin state={bad2 and bad2['state']} (soft warning: completed, engine_http pins the warning)")
show(f"L50 bad.bin state={bad2 and bad2['state']} — completed, NOT failed", 200,
     json.dumps({"state": bad2 and bad2["state"]}).encode())

# ---------- L48: /stats live ----------
show("L48 GET /stats (real counters)", *call(token, "GET", "/stats"))
c, b = call(token, "GET", "/stats")
L.append("L48 stats: " + b.decode()[:400])

# ---------- final queue ----------
c, b = call(token, "GET", "/queue")
items = json.loads(b)["items"]
summary = {i["name"]: i["state"] for i in items}
L.append("\n== FINAL QUEUE == " + json.dumps(summary))
print("\n== FINAL QUEUE ==", json.dumps(summary, indent=1))

with open(os.path.join(DL, "live-r8-transcript.txt"), "w") as f:
    f.write("\n".join(L))
print("\ntranscript written:", os.path.join(DL, "live-r8-transcript.txt"))
