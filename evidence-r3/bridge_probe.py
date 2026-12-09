#!/usr/bin/env python3
"""R3-WAKE: replay the extension's REAL bridge probe (bridgeInfo) against 127.0.0.1:7272.

Connector 2.5 (7-EXTENSIONS-PACKAGE/chrome/background.js) probes
POST http://127.0.0.1:7272/rpc {"id":1,"method":"bridgeInfo"} with headers
X-A72-Token (64-hex pairing token) + X-A72-Nonce (unique) + X-A72-Stamp (epoch ms).
The token is read from the data dir file the engine writes (bridge-token.txt).
"""
import json, sys, time, urllib.request, uuid

base = "http://127.0.0.1:7272/rpc"
token = open("/tmp/a72-wake-data/bridge-token.txt").read().strip()
print(f"token loaded from bridge-token.txt: len={len(token)} (never echoed)")

def rpc(method, rid=1, params=None):
    body = json.dumps({"id": rid, "method": method, "params": params or {}}).encode()
    nonce = uuid.uuid4().hex
    stamp = str(int(time.time() * 1000))
    req = urllib.request.Request(base, data=body, method="POST", headers={
        "Content-Type": "application/json",
        "X-A72-Token": token,
        "X-A72-Nonce": nonce,
        "X-A72-Stamp": stamp,
    })
    t0 = time.time()
    with urllib.request.urlopen(req, timeout=5) as r:
        ms = (time.time() - t0) * 1000
        raw = r.read().decode()
        print(f"--> {method}: HTTP {r.status} in {ms:.1f} ms  headers: X-A72-Nonce={nonce[:8]}… X-A72-Stamp={stamp}")
        print(f"<-- {raw}")
        return json.loads(raw)

print("=== bridgeInfo (probe what the extension sends on every click) ===")
rpc("bridgeInfo")
print()
print("=== list (real items array) ===")
rpc("list")
print()
print("=== wrong token must be refused 401 (honesty of auth) ===")
req = urllib.request.Request(base, data=json.dumps({"id": 9, "method": "bridgeInfo"}).encode(),
                             method="POST", headers={
    "Content-Type": "application/json",
    "X-A72-Token": "0" * 64,
    "X-A72-Nonce": uuid.uuid4().hex,
    "X-A72-Stamp": str(int(time.time() * 1000)),
})
try:
    with urllib.request.urlopen(req, timeout=5) as r:
        print(f"HTTP {r.status} {r.read().decode()}")
except urllib.error.HTTPError as e:
    print(f"HTTP {e.code} {e.read().decode(errors='replace')}")
