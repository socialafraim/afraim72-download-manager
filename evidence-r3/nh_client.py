#!/usr/bin/env python3
"""R3-WAKE step 4: real native-messaging handshake with `afraim72-cli --native-host`.

Framing = 4-byte LITTLE-ENDIAN length prefix + JSON bytes (same contract the
extension uses via chrome.runtime.connectNative -> port.postMessage; Chrome adds
the same 4-byte LE frame on the wire). We replay the messages byte-for-byte:
  1) {"cmd":"wake"}      — the message the session plan asked to test (NOT the
                           real extension message; tested to record the honest reply)
  2) {"type":"show"}     — the REAL wake/launch message of Connector 2.5
                           (7-EXTENSIONS-PACKAGE/chrome/background.js:199)
  3) {"type":"state"}    — engine answer proof
  4) {"type":"exit"}     — clean shutdown of the host
"""
import json, os, struct, subprocess, sys, time

CLI = "/home/z/my-project/afraim/RUST/target/release/afraim72-cli"
ENV = dict(os.environ)
ENV.update({
    "AFRAIM72_DATA_DIR": "/tmp/a72-wake-data",
    "AFRAIM72_WEBUI_PORT": "8095",
    "AFRAIM72_WEB_DIR": "/home/z/my-project/afraim/webui-test",
})

def frame(payload: bytes) -> bytes:
    return struct.pack("<I", len(payload)) + payload   # 4-byte LE length prefix

def read_frame(f):
    head = f.read(4)
    if len(head) < 4:
        return None
    (n,) = struct.unpack("<I", head)
    if n == 0 or n > 10 * 1024 * 1024:
        return None
    return f.read(n)

proc = subprocess.Popen([CLI, "--native-host"], stdin=subprocess.PIPE,
                        stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=ENV)

MESSAGES = [
    b'{"cmd":"wake"}',      # literal request of the session plan
    b'{"type":"show"}',     # real extension launch message
    b'{"type":"state"}',    # real engine state request
    b'{"type":"exit"}',     # clean end
]

for msg in MESSAGES:
    wire = frame(msg)
    print(f"--> sent wire frame: {wire[:4].hex()} (len={len(msg)}) + {msg.decode()}")
    proc.stdin.write(wire)
    proc.stdin.flush()
    if b'"exit"' in msg:
        break
    # give the host a moment, then read the framed reply
    reply = read_frame(proc.stdout)
    if reply is None:
        print("<-- NO REPLY (host closed stream)")
    else:
        print(f"<-- reply frame len={len(reply)} raw={reply!r}")
        try:
            print("<-- reply json:", json.dumps(json.loads(reply), ensure_ascii=False))
        except Exception as e:
            print("<-- reply NOT json:", e)
    print("-" * 60)

proc.stdin.close()
rc = proc.wait(timeout=10)
err = proc.stderr.read().decode(errors="replace").strip()
print(f"host exit code: {rc}")
print(f"host stderr: {err!r}" if err else "host stderr: (empty)")
