#!/usr/bin/env python3
"""Signed BRIDGE-API client — R9 features, LIVE (L51..L61 companion).
Acts exactly as the MV3 extension does (BRIDGE-API §2 v2 signing, token from
the H-19 token FILE — the token is NEVER printed; masked as «masked-64-hex»).

phases (each fits a <120s bounded command; the queue is in-memory so every
phase runs against its own fresh serve lifetime — checks are self-contained):
  p1   L58 inspect (zero-write) · L51 content-type guard · L52 filename hygiene
  p2   L53 structured logs (during a real download + level filter + 400s)
  p3   L55 headers+cookies+jar+isolation · L56 queue query
  p4   L57 /sync (two pollers + idle size) · L59 free-disk vs df
  p5   L60 proxy live (relay sha, dead-proxy naming, clear, masked echo)
  p6   L54 auth ban + security headers + X-Forwarded-For spoof + level-filter
       cross-check + (server-side restart recovery happens after the phase)
  p7   L61 add the 64MiB throttled download (killed mid-flight by the runner)
  p8   L61 resume after the kill/restart → sha256 check
  persist-pre / persist-post — jar persistence across a serve restart
"""
import hashlib
import hmac
import json
import os
import secrets
import socket
import subprocess
import sys
import time
import urllib.request

PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 7272
BASE = f"http://127.0.0.1:{PORT}"
ORIGIN = "chrome-extension://afraim72-live-demo-r9"
LIVE = "/tmp/my-project/r9-live"
TOKEN_FILE = os.path.join(LIVE, "token")
DL = os.path.join(LIVE, "dl")
PHASE = sys.argv[2] if len(sys.argv) > 2 else "p1"
TOKEN = open(TOKEN_FILE).read().strip()
MASKED = "«masked-64-hex»"
L = []

BIG_SHA = "8d3bcc0db7c383b87727416a9cd8b817cec9b828a42748f195fe317cd19cb4bf"
HTML_SHA = "446ae41126f000c850bd88229802c371a4346ada3a9a3bc2d943cc0ce9ef7fa4"


def raw(method, path, headers=None, body=b"", extra_headers=None):
    req = urllib.request.Request(BASE + path, data=body if method == "POST" else None, method=method)
    for k, v in (headers or []):
        req.add_header(k, v)
    for k, v in (extra_headers or []):
        req.add_header(k, v)
    req.add_header("Origin", ORIGIN)
    try:
        with urllib.request.urlopen(req, timeout=90) as r:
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
    b = body.decode(errors="replace")
    L.append(f"\n== {title} ==\n{code} {b[:600]}")
    print(f"\n== {title} ==")
    print(code, b[:600])


def call(method, path, obj=None, garbage=False, extra_headers=None):
    body = (json.dumps(obj).encode() if obj is not None else b"")
    hs = sign("0" * 64 if garbage else TOKEN, method, path, body)
    return raw(method, path, hs, body, extra_headers=extra_headers)


def note(line):
    L.append(line)
    print(line)


def queue_items(extra=""):
    c, b = call("GET", "/queue" + extra)
    return c, json.loads(b)


def wait_id(item_id, want, timeout=60):
    end = time.time() + timeout
    last = None
    while time.time() < end:
        c, b = queue_items()
        match = [i for i in b.get("items", []) if i["id"] == item_id]
        if match:
            last = match[0]
            if last.get("state") == want:
                return last
        time.sleep(0.4)
    return last


def wait_name(item_name, want, timeout=60):
    end = time.time() + timeout
    last = None
    while time.time() < end:
        c, b = queue_items()
        match = [i for i in b["items"] if i["name"] == item_name]
        if match:
            last = match[0]
            if last.get("state") == want:
                return last
        time.sleep(0.4)
    return last


def dl_dir_listing():
    out = []
    for root, dirs, files in os.walk(DL):
        for f in sorted(files):
            out.append(os.path.relpath(os.path.join(root, f), DL))
        for d in sorted(dirs):
            out.append(os.path.relpath(os.path.join(root, d), DL) + "/")
    return sorted(out)


def artifacts():
    return [x for x in dl_dir_listing() if "a72part" in x]


def dead_port():
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    p = s.getsockname()[1]
    s.close()
    return p


def sec_headers_probe(path="/queue"):
    """Raw-socket GET without auth → the raw response head (curl -i
    equivalent) — security headers must ride EVERY response."""
    s = socket.create_connection(("127.0.0.1", PORT), timeout=10)
    s.sendall((f"GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{PORT}\r\n"
               f"Origin: {ORIGIN}\r\nConnection: close\r\n\r\n").encode())
    buf = b""
    while True:
        d = s.recv(65536)
        if not d:
            break
        buf += d
    s.close()
    return buf.split(b"\r\n\r\n", 1)[0].decode(errors="replace")


print("== pair (token masked) ==")
c, b = raw("GET", "/pair")
try:
    pj = json.loads(b)
    shown = {k: (MASKED if k == "token" else v) for k, v in pj.items()}
    print(c, json.dumps(shown))
    L.append("== pair ==\n" + f"{c} " + json.dumps(shown))
    pair_ok = c == 200 and pj.get("token") == TOKEN
except Exception:
    pair_ok = False
    print(c, b.decode()[:200])
note(f"L-pair token-file law: pair token == token-file token → {pair_ok}")

if PHASE == "p1":
    # ---------------- L58 FIRST: inspect is read-only on the live dir ----------
    base_ls = dl_dir_listing()
    note(f"L58 dl-dir baseline listing ({len(base_ls)} entries): {base_ls}")
    show("L58 POST /inspect → real file server (8805)", *call("POST", "/inspect",
         {"url": "http://127.0.0.1:8805/inspect-target.bin"}))
    c, b = call("GET", "/sync")
    rid_before = json.loads(b).get("rid")
    after_ls = dl_dir_listing()
    note(f"L58 dl-dir after inspect identical={after_ls == base_ls} · "
         f"download artifacts={artifacts()} · rid_before={rid_before}")
    show("L58 POST /inspect → html server (8806) — web page visible BEFORE add",
         *call("POST", "/inspect", {"url": "http://127.0.0.1:8806/page.bin"}))
    show("L58 POST /inspect missing url → 400 named", *call("POST", "/inspect", {}))

    # ---------------- L51: content-type guard ---------------------------------
    c, b = call("POST", "/add", {"url": "http://127.0.0.1:8806/page.bin"})
    show("L51 /add page.bin (server 200 text/html) → refused", c, b)
    refused_id = json.loads(b).get("id")
    it = wait_id(refused_id, "failed", 20)
    note(f"L51 refused item id={refused_id} state={it and it.get('state')} "
         f"error={it and it.get('error')}")
    ls_after = dl_dir_listing()
    note(f"L51 dl-dir after REFUSED add: {ls_after}")
    zero_ok = not artifacts() and not os.path.exists(os.path.join(DL, "page.bin"))
    note(f"L51 ZERO-bytes law: page.bin on disk={os.path.exists(os.path.join(DL,'page.bin'))} "
         f"artifacts={artifacts()} → {'PASS' if zero_ok else 'FAIL'}")
    c, b = call("POST", "/add",
                {"url": "http://127.0.0.1:8806/page.bin", "allow_html": True})
    show("L51 /add again with allow_html:true → page saved", c, b)
    html_id = json.loads(b).get("id")
    it = wait_id(html_id, "done", 30)
    note(f"L51 allow_html item id={html_id} state={it and it.get('state')} dest={it and it.get('dest')}")
    p = os.path.join(DL, "page.bin")
    if os.path.exists(p):
        got = hashlib.sha256(open(p, "rb").read()).hexdigest()
        note(f"L51 page.bin bytes={os.path.getsize(p)} sha256={got} expected={HTML_SHA} "
             f"exact-match={got == HTML_SHA}")
    else:
        note(f"L51 page.bin MISSING on disk (allow_html add did not save) — "
             f"state={it and it.get('state')} error={it and it.get('error') if it else None}")

    # ---------------- L52: filename hygiene ------------------------------------
    show("L52 /add URL ending /CON (no name)", *call("POST", "/add",
         {"url": "http://127.0.0.1:8805/CON"}))
    long_stem = "L" * 300
    show(f"L52 /add URL with {len(long_stem)}-byte name (no name)", *call("POST", "/add",
         {"url": f"http://127.0.0.1:8805/{long_stem}.bin"}))
    show("L52 /add normal name (no name)", *call("POST", "/add",
         {"url": "http://127.0.0.1:8805/normal-name.bin"}))
    c, b = queue_items()
    hy = [i for i in b["items"] if i["name"] in ("CON", "normal-name.bin") or
          (i["name"].startswith("L") and i["name"].endswith(".bin"))]
    for i in hy:
        wait_id(i["id"], "done", 30)
    c, b = queue_items()
    names = {i["name"]: i["state"] for i in b["items"]}
    note("L52 queue after hygiene adds: " + json.dumps(
        {("LLL…" + k[-8:]) if k.startswith("L") else k: v for k, v in names.items()}))
    disk = [x for x in dl_dir_listing() if x not in
            ("settings.json", "rss-rules.json", "secrets/")]
    note(f"L52 dl-dir files now (state files excluded): {disk}")
    con_file = [x for x in disk if "CON" in x]
    long_file = [x for x in disk if "LLL" in x]
    norm_file = [x for x in disk if x == "normal-name.bin"]
    if con_file:
        note(f"L52 CON on-disk name: {con_file[0]!r} starts with file_={con_file[0].startswith('file_')}")
    else:
        note("L52 CON on-disk name NOT FOUND — hygiene or download failed")
    if long_file:
        nb = len(long_file[0].encode())
        note(f"L52 long name on disk: {long_file[0][:12]}…(len {len(long_file[0])} chars/"
             f"{nb} bytes) ≤255={nb <= 255} extension preserved={long_file[0].endswith('.bin')}")
    else:
        note("L52 long name on disk NOT FOUND")
    note(f"L52 normal name unchanged: normal-name.bin on disk={bool(norm_file)}")

elif PHASE == "p2":
    # ---------------- L53: structured logs live --------------------------------
    c, b = call("GET", "/log?limit=1")
    cursor = json.loads(b)["events"][-1]["seq"] if json.loads(b)["events"] else 0
    note(f"L53 cursor (last seq before the run): {cursor}")
    show("L53 /add slow-log.bin (throttled ~1MiB/s, 4MiB)", *call("POST", "/add",
         {"url": "http://127.0.0.1:8805/slow-log.bin"}))
    show("L53 /add dead-port item (fail path for Critical)", *call("POST", "/add",
         {"url": f"http://127.0.0.1:{dead_port()}/deadlog.bin"}))
    time.sleep(1.2)
    c, b = call("GET", f"/log?since={cursor}")
    mid = json.loads(b)["events"]
    note(f"L53 DURING download: {len(mid)} new entries since={cursor} · "
         f"seqs={[e['seq'] for e in mid]} · all>{cursor}={all(e['seq'] > cursor for e in mid)}")
    for e in mid:
        note(f"L53   seq={e['seq']} level={e['level']} topic={e['topic']} "
             f"id={e.get('download_id')} text={e['text'][:80]!r}")
    c, b = queue_items()
    for i in b["items"]:
        if i["name"] in ("slow-log.bin", "deadlog.bin"):
            wait_id(i["id"], "done" if i["name"] == "slow-log.bin" else "failed", 40)
    c, b = call("GET", f"/log?since={cursor}")
    after = json.loads(b)["events"]
    seqs = [e["seq"] for e in after]
    note(f"L53 AFTER settle: {len(after)} entries · seqs first={seqs[0] if seqs else None} "
         f"last={seqs[-1] if seqs else None} ascending={all(y > x for x, y in zip(seqs, seqs[1:]))} "
         f"first==cursor+1={bool(seqs) and seqs[0] == cursor + 1}")
    note(f"L53 exactly-the-new law: mid prefix of after={[e['seq'] for e in mid] == seqs[:len(mid)]}")
    show("L53 /log?level=warning → only warning+critical", *call("GET", "/log?level=warning&limit=50"))
    c, b = call("GET", "/log?level=warning&limit=50")
    wv = json.loads(b)["events"]
    note(f"L53 level-filter: {len(wv)} entries · levels={sorted(set(e['level'] for e in wv))} "
         f"all>=warning={all(e['level'] in ('warning', 'critical') for e in wv)}")
    show("L53 /log?level=bogus → 400 named", *call("GET", "/log?level=bogus"))
    show("L53 /log?since=notanumber → 400 named", *call("GET", "/log?since=notanumber"))

elif PHASE == "p3":
    # ---------------- L55: headers + cookies + jar -----------------------------
    l55_body = {"url": "http://127.0.0.1:8807/cap1.bin",
                "headers": {"X-Probe": "r9-live"},
                "cookies": [{"name": "preset", "value": "PRESETVALUE99",
                             "domain": "127.0.0.1", "path": "/"}]}
    c, b = call("POST", "/add", l55_body)
    show("L55 /add with headers {X-Probe} + cookie entry (capture server)", c, b)
    cap1_id = json.loads(b).get("id")
    wait_id(cap1_id, "done", 40)
    time.sleep(0.5)
    cap = [json.loads(x) for x in open(f"{LIVE}/capture-8807.jsonl")]
    probe_seen = any(x["headers"].get("x-probe") == "r9-live" for x in cap)
    preset_seen = any("preset=PRESETVALUE99" in (x["headers"].get("cookie") or "") for x in cap)
    note(f"L55 server saw {len(cap)} requests · X-Probe: r9-live seen={probe_seen} · "
         f"preset cookie seen={preset_seen}")
    show("L55 GET /cookies → absorbed entry masked", *call("GET", "/cookies"))
    c, b = call("GET", "/cookies")
    jar = json.loads(b)["cookies"]
    note(f"L55 jar: {json.dumps(jar)} · values masked={all(x['value'] == '***' for x in jar)} "
         f"absorbed live entry present={any(x['name'] == 'live' and x['domain'] == '127.0.0.1' for x in jar)}")
    c, b = call("POST", "/add", {"url": "http://127.0.0.1:8807/cap2.bin"})
    show("L55 second download SAME host (no explicit cookies) → absorbed cookie rides", c, b)
    cap2_id = json.loads(b).get("id")
    wait_id(cap2_id, "done", 40)
    time.sleep(0.5)
    cap = [json.loads(x) for x in open(f"{LIVE}/capture-8807.jsonl")]
    cap2_gets = [x for x in cap if x["path"].startswith("/cap2.bin")]
    cookie_vals = sorted(set((x["headers"].get("cookie") or "") for x in cap2_gets))
    note(f"L55 cap2.bin requests={len(cap2_gets)} · Cookie headers seen={cookie_vals} · "
         f"absorbed cookie sent={any('live=ok' in v for v in cookie_vals)}")
    c, b = call("POST", "/add", {"url": "http://localhost:8808/cross.bin"})
    show("L55 third download DIFFERENT host (localhost:8808) → NO cookie", c, b)
    cross_id = json.loads(b).get("id")
    wait_id(cross_id, "done", 40)
    time.sleep(0.5)
    cap2 = [json.loads(x) for x in open(f"{LIVE}/capture-8808.jsonl")]
    cross_gets = [x for x in cap2 if x["path"].startswith("/cross.bin")]
    cookie_vals2 = sorted(set((x["headers"].get("cookie") or "") for x in cross_gets))
    note(f"L55 cross.bin requests={len(cross_gets)} · Cookie headers seen={cookie_vals2} · "
         f"cross-host isolation (no cookie)={all(v == '' for v in cookie_vals2)}")

    # ---------------- L56: queue query live -------------------------------------
    deads = []
    for n in range(1, 6):
        dp = dead_port()
        c, b = call("POST", "/add", {"url": f"http://127.0.0.1:{dp}/f{n}.bin", "name": f"f{n}.bin"})
        deads.append(json.loads(b).get("id"))
    note(f"L56 added 5 dead-port items ids={deads} (they settle failed via the retry ladder)")
    end = time.time() + 45
    st = {}
    while time.time() < end:
        c, b = queue_items()
        st = {i["name"]: i["state"] for i in b["items"]
              if i["name"] in [f"f{n}.bin" for n in range(1, 6)]}
        if len(st) == 5 and all(v == "failed" for v in st.values()):
            break
        time.sleep(0.5)
    note(f"L56 dead items settled: {json.dumps(st)}")
    c, b = queue_items()
    default_order = [i["id"] for i in b["items"]]
    default_names = [i["name"] for i in b["items"]]
    note(f"L56 default order (position): {default_names}")
    c, b = queue_items("?sort=name&dir=desc")
    got_names = [i["name"] for i in b["items"]]
    want_names = sorted(default_names, key=str.casefold, reverse=True)
    note(f"L56 sort=name&dir=desc → correct={got_names == want_names} · got {got_names}")
    c, b = queue_items("?limit=2&offset=1")
    page = [i["id"] for i in b["items"]]
    note(f"L56 limit=2&offset=1 → {page} · expected(default[1:3])={default_order[1:3]} · "
         f"correct={page == default_order[1:3]}")
    id3, id1 = deads[2], deads[0]
    c, b = queue_items(f"?ids={id3}|{id1}")
    given = [i["id"] for i in b["items"]]
    note(f"L56 ids={id3}|{id1} → {given} · given order preserved={given == [id3, id1]}")
    show("L56 unknown sort → 400 bad-sort", *call("GET", "/queue?sort=bogus"))
    show("L56 bad limit → 400 named", *call("GET", "/queue?limit=xx"))

elif PHASE == "p4":
    # ---------------- L57: /sync live -------------------------------------------
    c, b = call("GET", "/sync")
    s0 = json.loads(b)
    R0 = s0["rid"]
    note(f"L57 /sync (rid=0) → full={s0['full']} rid={R0} items={len(s0['items'])} "
         f"removed={s0['removed']} bytes={len(b)}")
    show("L57 /add slow-log.bin (active, throttled 4MiB @ ~1MiB/s)", *call("POST", "/add",
         {"url": "http://127.0.0.1:8805/slow-log.bin"}))
    time.sleep(1.5)
    c, b = call("GET", "/sync")
    R1 = json.loads(b)["rid"]
    note(f"L57 poller B joins (after add): rid={R1}")
    show("L57 pause-all (the ONLY active item is slow-log.bin, mid-flight)", *call("POST", "/pause-all", {}))
    sp = wait_name("slow-log.bin", "paused", 15)
    note(f"L57 pause landed: {bool(sp)} (state={sp and sp.get('state')})")
    c, b = call("GET", f"/sync?rid={R0}")
    dA = json.loads(b)
    c, b = call("GET", f"/sync?rid={R1}")
    dB = json.loads(b)
    idsA = [i["id"] for i in dA["items"]]
    idsB = [i["id"] for i in dB["items"]]
    note(f"L57 poller A (rid={R0}): full={dA['full']} items={idsA} removed={dA['removed']} "
         f"rid_now={dA['rid']} — exactly the paused item={idsA == [sp and sp['id']]}")
    note(f"L57 poller B (rid={R1}): full={dB['full']} items={idsB} removed={dB['removed']} "
         f"rid_now={dB['rid']} — consistent (same final rid)={dA['rid'] == dB['rid']}")
    c, b = call("GET", f"/sync?rid={dA['rid']}")
    idle = json.loads(b)
    with open(f"{LIVE}/logs/sync-idle-body.json", "wb") as f:
        f.write(b)
    note(f"L57 idle /sync → full={idle['full']} items={len(idle['items'])} "
         f"removed={len(idle['removed'])} RESPONSE BYTES={len(b)} (tiny; body saved "
         f"to logs/sync-idle-body.json for the wc -c record)")
    show("L57 /sync?rid=garbage → 400 named", *call("GET", "/sync?rid=garbage"))

    # ---------------- L59: free-disk live ----------------------------------------
    show("L59 GET /stats → disk_free_bytes (real provider)", *call("GET", "/stats"))
    c, b = call("GET", "/stats")
    df_engine = json.loads(b).get("disk_free_bytes")
    df_os = int(subprocess.check_output(
        ["df", "-B1", "--output=avail", "/tmp/my-project/r9-live"]).split()[-1])
    ratio = df_engine / df_os if df_os else 0
    note(f"L59 engine disk_free_bytes={df_engine} · df -B1 avail={df_os} · "
         f"equal={df_engine == df_os} · ratio={ratio:.6f}")
    note("L59 disk-full item error text: cannot be triggered live without a tiny "
         "filesystem — the stats line + warn-once behavior are the live-proven "
         "surface; pause/resume path is unit-pinned (r9_gate disk_full_* tests).")

elif PHASE == "p5":
    # ---------------- L60: proxy live ---------------------------------------------
    show("L60 GET /settings/proxy (before)", *call("GET", "/settings/proxy"))
    show("L60 POST /settings/proxy → http://127.0.0.1:8880", *call("POST", "/settings/proxy",
         {"proxy_url": "http://127.0.0.1:8880"}))
    c, b = call("POST", "/add", {"url": "http://127.0.0.1:8805/proxy.bin"})
    show("L60 /add proxy.bin (must ride the proxy)", c, b)
    pbin_id = json.loads(b).get("id")
    it = wait_id(pbin_id, "done", 60)
    note(f"L60 proxy.bin state={it and it.get('state')}")
    p = os.path.join(DL, "proxy.bin")
    if os.path.exists(p):
        content = bytes((i * 7 + (sum(b"/proxy.bin") % 251)) % 256 for i in range(65536))
        want = hashlib.sha256(content).hexdigest()
        got = subprocess.check_output(["sha256sum", p]).decode().split()[0]
        note(f"L60 sha256sum {p} = {got} · expected={want} · match={got == want}")
    show("L60 POST /settings/proxy → dead port", *call("POST", "/settings/proxy",
         {"proxy_url": f"http://127.0.0.1:{dead_port()}"}))
    c, b = call("POST", "/add", {"url": "http://127.0.0.1:8805/dead-proxy.bin"})
    show("L60 /add dead-proxy.bin → item fails proxy-unreachable", c, b)
    dpid = json.loads(b).get("id")
    it = wait_id(dpid, "failed", 30)
    note(f"L60 dead-proxy error={it and it.get('error')!r} · named="
         f"{'proxy-unreachable' in (it and it.get('error') or '')}")
    show("L60 POST /settings/proxy null (clear)", *call("POST", "/settings/proxy", {"proxy_url": None}))
    c, b = call("POST", "/add", {"url": "http://127.0.0.1:8805/after-proxy.bin"})
    show("L60 /add after-proxy.bin (direct again)", c, b)
    apid = json.loads(b).get("id")
    it = wait_id(apid, "done", 60)
    note(f"L60 after-proxy.bin state={it and it.get('state')} (direct download works again)")
    show("L60 GET /settings/proxy after clear → masked/null", *call("GET", "/settings/proxy"))
    show("L60 POST /settings/proxy missing key → 400 named", *call("POST", "/settings/proxy", {}))
    show("L60 POST /settings/proxy socks5 → 400 named", *call("POST", "/settings/proxy",
         {"proxy_url": "socks5://127.0.0.1:1080"}))

elif PHASE == "p6":
    # ---------------- L54: auth ban + headers + XFF + level cross-check ---------
    # X-Forwarded-For spoofing must NOT change outcomes: the two spoofed
    # garbage requests below count against the REAL peer exactly like the
    # plain ones (the ban table is keyed by the socket peer, never by the
    # spoofable header).
    for i in range(3):
        c, b = call("GET", "/queue", garbage=True)
        print(f"garbage {i+1}: {c} {b.decode()[:80]}")
        L.append(f"L54 garbage-signature request {i+1} → {c} {b.decode()[:80]}")
    for i in range(2):
        c, b = call("GET", "/queue", garbage=True,
                    extra_headers=[("X-Forwarded-For", "203.0.113.9")])
        print(f"garbage+XFF {i+1}: {c} {b.decode()[:80]}")
        L.append(f"L54 garbage-signature request {i+3} (X-Forwarded-For: 203.0.113.9 "
                 f"spoofed) → {c} {b.decode()[:80]} — same verdict, XFF never consulted")
    show("L54 6th request VALID-signed → 403 banned", *call("GET", "/stats"))
    c, b = call("GET", "/stats")
    try:
        body = json.loads(b)
        note(f"L54 banned body has retry_after_secs={'retry_after_secs' in body} "
             f"value={body.get('retry_after_secs')} (≤600 = BAN_DURATION_SECS)")
    except Exception:
        note(f"L54 banned body parse: {b[:200]}")
    show("L54 /ping VALID-signed → still 200 (open)", *call("GET", "/ping"))
    show("L54 signed /queue while banned → 403 (gated route)", *call("GET", "/queue"))
    for path in ("/ping", "/queue", "/definitely/missing"):
        head = sec_headers_probe(path)
        hdrs_ok = all(h in head for h in ("X-Frame-Options: DENY",
                                          "X-Content-Type-Options: nosniff",
                                          "Referrer-Policy: no-referrer"))
        note(f"L54 raw no-auth GET {path} response head:\n{head.splitlines()[0] if head else ''} "
             f"+ 3 security headers present={hdrs_ok}")
        L.append(f"L54 raw response head for {path}:\n{head}")
    c, b = call("GET", "/log?level=warning&limit=50")
    wv = json.loads(b)["events"]
    auth_w = [e for e in wv if "auth" in e["text"].lower() or e["level"] == "warning"]
    note(f"L53/L54 cross-check: /log?level=warning → {len(wv)} entries · "
         f"levels={sorted(set(e['level'] for e in wv))} · auth-failure warnings present="
         f"{any('auth' in e['text'].lower() for e in wv)} · all>=warning="
         f"{all(e['level'] in ('warning', 'critical') for e in wv)}")
    note("L54 ban window: BAN_AFTER=5 failures / FAIL_WINDOW=300s / BAN_DURATION=600s — "
         "expiry NOT waited live (600s); expiry is unit-pinned (bridge_gate ban tests); "
         "the documented live recovery is a serve restart (in-memory tables) — the "
         "runner restarts serve right after this phase and re-pings.")

elif PHASE == "persist-pre":
    show("persist-pre /cookies/add probe entry", *call("POST", "/cookies/add",
         {"cookies": [{"name": "persist-check", "value": "SURVIVEME42",
                       "domain": "example.com", "path": "/"}]}))
    show("persist-pre GET /cookies", *call("GET", "/cookies"))

elif PHASE == "persist-post":
    show("persist-post GET /cookies (after serve restart)", *call("GET", "/cookies"))

elif PHASE == "p7":
    c, b = call("GET", "/log?limit=1")
    cursor = json.loads(b)["events"][-1]["seq"] if json.loads(b)["events"] else 0
    note(f"L61 cursor before add: {cursor}")
    c, b = call("POST", "/add", {"url": "http://127.0.0.1:8809/big.bin", "name": "big.bin"})
    show("L61 /add big.bin (64MiB throttled ~2.5MiB/s → ~27s)", c, b)
    note(f"L61 id={json.loads(b).get('id')}")
    time.sleep(10)
    c, b = queue_items()
    it = next((i for i in b["items"] if i["name"] == "big.bin"), None)
    note(f"L61 mid-flight after ~10s: state={it and it.get('state')} "
         f"percent={it and it.get('percent')} bytes={it and it.get('bytes_done')}")

elif PHASE == "p8":
    c, b = call("POST", "/add", {"url": "http://127.0.0.1:8809/big.bin", "name": "big.bin"})
    show("L61 re-add big.bin after kill+restart (journal resume)", c, b)
    rid_ = json.loads(b).get("id")
    it = wait_id(rid_, "done", 90)
    note(f"L61 resumed item id={rid_} state={it and it.get('state')}")
    c, b = call("GET", "/log?since=0&limit=200")
    evs = json.loads(b)["events"]
    resumed = [e["text"] for e in evs if "resum" in e["text"].lower()]
    tail = [e["text"] for e in evs if "journal-tail" in e["text"].lower()]
    note(f"L61 resume-related events on the live log: {resumed}")
    note(f"L61 journal-tail-beyond-data warnings: {tail if tail else 'NONE (never claimed beyond disk)'}")
    p = os.path.join(DL, "big.bin")
    if os.path.exists(p):
        got = subprocess.check_output(["sha256sum", p]).decode().split()[0]
        note(f"L61 sha256sum {p} = {got} · expected={BIG_SHA} · match={got == BIG_SHA}")
    else:
        note("L61 big.bin MISSING — resume did not complete")

c, b = call("GET", "/queue")
try:
    summary = {i["name"]: i["state"] for i in json.loads(b)["items"]}
    L.append("\n== FINAL QUEUE == " + json.dumps(summary))
    print("\n== FINAL QUEUE ==", json.dumps(summary, indent=1))
except Exception as e:
    print("queue summary failed:", e)

out = f"{LIVE}/live-r9-transcript-{PHASE}.txt"
with open(out, "w") as f:
    f.write("\n".join(L))
print("\ntranscript written:", out)
