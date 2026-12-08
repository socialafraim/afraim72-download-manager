#!/usr/bin/env python3
"""R10 LIVE run — wake / hidden-tray / EXIT / native-host / install, real.

Runs against the real release binary. Every line printed is measured:
  p1 L62 wake-from-nothing → detached hidden daemon + hidden:true + pidfile
  p2 L63 queue:true lands paused · L64 srt sidecar bytes on disk
  p3 L65 signed /app/exit → graceful shutdown (pid gone, port freed)
  p4 L66 native-messaging host over stdio frames (status/wake/bogus/EOF)
  p5 L67 install-native-host writes real manifests+launcher · install-protocol
  p6 L68 wake while running → "already running", no second instance
  p7 cleanup — signed exit again
Exit code 0 only when EVERY check passed (truth law: failures print FAIL lines).
"""
import hashlib
import hmac
import json
import os
import secrets
import shutil
import socket
import subprocess
import sys
import threading
import time
import urllib.request
import urllib.error

EXE = sys.argv[1]
LIVE = "/tmp/my-project/r10-live"
PHASE = sys.argv[2] if len(sys.argv) > 2 else "all"
LOG = os.path.join(LIVE, "LIVE-R10-LOG.txt")
FAILS = []


def log(msg):
    line = f"{time.strftime('%H:%M:%S')} {msg}"
    print(line, flush=True)
    os.makedirs(LIVE, exist_ok=True)
    with open(LOG, "a") as f:
        f.write(line + "\n")


def check(label, ok, detail=""):
    if ok:
        log(f"  PASS {label}" + (f" — {detail}" if detail else ""))
    else:
        FAILS.append(label)
        log(f"  FAIL {label}" + (f" — {detail}" if detail else ""))


def env_with_home():
    e = dict(os.environ)
    e["AFRAIM72_HOME"] = LIVE
    return e


def bridge_ports():
    return list(range(7272, 7291))


def port_open(p):
    s = socket.socket()
    s.settimeout(0.4)
    try:
        return s.connect_ex(("127.0.0.1", p)) == 0
    finally:
        s.close()


def live_port():
    for p in bridge_ports():
        if port_open(p):
            return p
    return None


def http(method, url, headers=None, body=b""):
    req = urllib.request.Request(url, data=body if method == "POST" else None, method=method)
    for k, v in (headers or []):
        req.add_header(k, v)
    try:
        with urllib.request.urlopen(req, timeout=15) as r:
            return r.status, r.read()
    except urllib.error.HTTPError as e:
        return e.code, e.read()
    except Exception as ex:
        return 0, str(ex).encode()


def sign_headers(token, method, target, body=b""):
    t = str(int(time.time()))
    n = secrets.token_hex(16)
    payload = hashlib.sha256(body if body else target.encode()).hexdigest()
    msg = f"{method}\n{target.split('?')[0]}\n{t}\n{n}\n{payload}"
    sig = hmac.new(token.encode(), msg.encode(), hashlib.sha256).hexdigest()
    return [
        ("Origin", "chrome-extension://afraim72-live-r10"),
        ("X-A72-Time", t),
        ("X-A72-Nonce", n),
        ("X-A72-Sign", sig),
    ]


def pair_token(port):
    st, b = http("GET", f"http://127.0.0.1:{port}/pair",
                 [("Origin", "chrome-extension://afraim72-live-r10")])
    if st != 200:
        return None
    return json.loads(b).get("token")


def frame_encode(v):
    body = json.dumps(v).encode()
    return len(body).to_bytes(4, "little") + body


def frame_decode(pipe):
    n = int.from_bytes(pipe.read(4), "little")
    return json.loads(pipe.read(n))


class RawFileServer:
    """A raw loopback HTTP file server for real download bytes."""

    def __init__(self, payload: bytes):
        self.payload = payload
        self.srv = socket.socket()
        self.srv.bind(("127.0.0.1", 0))
        self.srv.listen(8)
        self.port = self.srv.getsockname()[1]
        self.thread = threading.Thread(target=self._serve, daemon=True)
        self.thread.start()

    @property
    def url(self):
        return f"http://127.0.0.1:{self.port}/r10file.bin"

    def _serve(self):
        while True:
            try:
                c, _ = self.srv.accept()
            except OSError:
                return
            try:
                c.settimeout(5)
                req = c.recv(4096)
                head = (
                    "HTTP/1.1 200 OK\r\nContent-Length: %d\r\nAccept-Ranges: bytes\r\n"
                    "ETag: \"r10\"\r\nConnection: close\r\n\r\n" % len(self.payload)
                )
                c.sendall(head.encode())
                c.sendall(self.payload)
            except Exception:
                pass
            finally:
                try:
                    c.close()
                except Exception:
                    pass


def run(cmd, timeout=60):
    return subprocess.run(cmd, capture_output=True, text=True, timeout=timeout,
                          env=env_with_home())


def p1():
    log("L62 — wake from nothing: hidden detached daemon")
    # cleanup any previous instance
    run(["pkill", "-f", "afraim72 serve"])
    time.sleep(0.5)
    shutil.rmtree(LIVE, ignore_errors=True)
    os.makedirs(LIVE, exist_ok=True)
    check("pre: no bridge alive", live_port() is None)
    r = run([EXE, "wake"])
    check("wake exit 0", r.returncode == 0, r.stdout.strip()[:120])
    check("wake says started hidden", "started hidden" in r.stdout, r.stdout.strip()[:120])
    port = live_port()
    check("bridge is alive after wake", port is not None)
    if not port:
        return
    # the bridge signature: /ping WITHOUT an Origin is origin-denied (403);
    # WITH an extension Origin but no signature → 401 missing-auth-headers —
    # both shapes are unmistakably AFRAIM72 (a random server never does this)
    st, b = http("GET", f"http://127.0.0.1:{port}/ping")
    check("bare /ping → 403 origin-denied (bridge signature)", st == 403, f"got {st}")
    st, b = http("GET", f"http://127.0.0.1:{port}/ping",
                 [("Origin", "chrome-extension://afraim72-live-r10")])
    check("unsigned+Origin /ping → 401 (gate armed)", st == 401, f"got {st}")
    tok = pair_token(port)
    check("pair returns token", tok is not None and len(tok or "") == 64)
    if not tok:
        return
    st, b = http("GET", f"http://127.0.0.1:{port}/ping", sign_headers(tok, "GET", "/ping"))
    v = json.loads(b)
    check("signed /ping 200", st == 200, v)
    check("/ping hidden:true (honest tray state)", v.get("hidden") is True, v)
    pid_file = os.path.join(LIVE, "serve.pid")
    check("pidfile written beside downloads", os.path.isfile(pid_file))
    if os.path.isfile(pid_file):
        pid = int(open(pid_file).read().strip())
        with open(f"/proc/{pid}/stat") as f:
            ppid = int(f.read().split()[3])
        check("daemon is detached (ppid == 1 after setsid)", ppid == 1, f"ppid={ppid}")
    log_txt = os.path.join(LIVE, "serve.log")
    check("serve.log carries the hidden banner",
          os.path.isfile(log_txt) and "HIDDEN/tray mode" in open(log_txt).read())
    return tok, port


def p2():
    log("L63/L64 — queue:true + srt sidecar, live on the real bridge")
    port = live_port()
    tok = pair_token(port)
    srv = RawFileServer(bytes(range(256)) * 96)  # 24576 bytes
    body = json.dumps({"url": srv.url, "queue": True}).encode()
    st, b = http("POST", f"http://127.0.0.1:{port}/add", sign_headers(tok, "POST", "/add", body), body)
    v = json.loads(b)
    check("add queue:true → 200", st == 200, v)
    check("wire echoes paused:true", v.get("paused") is True, v)
    q = None
    for _ in range(30):
        st, b = http("GET", f"http://127.0.0.1:{port}/queue", sign_headers(tok, "GET", "/queue"))
        q = json.loads(b)
        items = q.get("items", [])
        if items and items[-1].get("state") == "paused":
            break
        time.sleep(0.2)
    check("queue shows the item paused", items and items[-1].get("state") == "paused",
          items[-1].get("state") if items else "no items")
    # srt sidecar
    srt = "1\n00:00:01,000 --> 00:00:02,000\nAFRAIM72 live sidecar\n"
    body = json.dumps({"url": srv.url + "?srt=1", "name": "live-movie",
                       "srt": {"name": "live-movie.srt", "content": srt}}).encode()
    st, b = http("POST", f"http://127.0.0.1:{port}/add", sign_headers(tok, "POST", "/add", body), body)
    v = json.loads(b)
    check("add with srt → 200", st == 200, v)
    srt_path = v.get("srt")
    check("wire echoes the sidecar path", bool(srt_path), v)
    if srt_path:
        got = open(srt_path).read()
        check("sidecar bytes exact on disk", got == srt, f"{len(got)} bytes")


def p3():
    log("L65 — signed /app/exit: graceful shutdown, for real")
    port = live_port()
    tok = pair_token(port)
    pid_file = os.path.join(LIVE, "serve.pid")
    pid = int(open(pid_file).read().strip()) if os.path.isfile(pid_file) else None
    st, b = http("POST", f"http://127.0.0.1:{port}/app/exit", sign_headers(tok, "POST", "/app/exit"), b"")
    v = json.loads(b)
    check("/app/exit → 200 {ok,exiting}", st == 200 and v.get("exiting") is True, v)
    gone = False
    for _ in range(40):
        if pid and not os.path.exists(f"/proc/{pid}"):
            gone = True
            break
        time.sleep(0.15)
    check("process exited within 6s", gone)
    check("pidfile removed on exit", not os.path.isfile(pid_file))
    time.sleep(0.5)
    check("bridge port freed", live_port() is None)


def p4():
    log("L66 — native-messaging host over stdio (the extension's wake pipe)")
    # nothing running right now (p3 exited) → status false, wake starts
    proc = subprocess.Popen([EXE, "--native-host"], stdin=subprocess.PIPE,
                            stdout=subprocess.PIPE, env=env_with_home())
    proc.stdin.write(frame_encode({"cmd": "status"}))
    proc.stdin.flush()
    v = frame_decode(proc.stdout)
    check("host status (nothing running) → running:false", v.get("ok") is True and v.get("running") is False, v)
    proc.stdin.write(frame_encode({"cmd": "wake"}))
    proc.stdin.flush()
    v = frame_decode(proc.stdout)
    check("host wake → started:true", v.get("ok") is True and v.get("started") is True, v)
    proc.stdin.write(frame_encode({"cmd": "status"}))
    proc.stdin.flush()
    v = frame_decode(proc.stdout)
    check("host status after wake → running:true on a real port", v.get("running") is True and 7272 <= (v.get("port") or 0) <= 7290, v)
    proc.stdin.write(frame_encode({"cmd": "self-destruct"}))
    proc.stdin.flush()
    v = frame_decode(proc.stdout)
    check("bogus cmd → named error (never guessed)", v.get("ok") is False and "unknown-cmd" in str(v.get("error")), v)
    proc.stdin.close()
    rc = proc.wait(timeout=10)
    check("host exits 0 on EOF (browser closed the pipe)", rc == 0, f"rc={rc}")


def p5():
    log("L67 — install-native-host + install-protocol (real files on disk)")
    home = os.path.expanduser("~")
    r = run([EXE, "install-native-host", "--browser", "chrome"])
    check("install-native-host exit 0", r.returncode == 0, r.stdout.strip()[:160])
    man = os.path.join(home, ".config/google-chrome/NativeMessagingHosts/afraim72_wake.json")
    lau = os.path.join(home, ".config/google-chrome/NativeMessagingHosts/afraim72_wake_host.sh")
    check("chrome manifest written", os.path.isfile(man), man)
    check("launcher written", os.path.isfile(lau), lau)
    if os.path.isfile(man):
        m = json.load(open(man))
        check("manifest shape (name/type/path)", m.get("name") == "afraim72_wake" and m.get("type") == "stdio", m)
    if os.path.isfile(lau):
        check("launcher invokes --native-host", "--native-host" in open(lau).read())
    r = run([EXE, "install-native-host", "--browser", "firefox"])
    manf = os.path.join(home, ".mozilla/native-messaging-hosts/afraim72_wake.json")
    check("firefox manifest written", r.returncode == 0 and os.path.isfile(manf), manf)
    r = run([EXE, "install-protocol"])
    desk = os.path.join(home, ".local/share/applications/afraim72-wake.desktop")
    check("protocol .desktop written", r.returncode == 0 and os.path.isfile(desk), desk)
    if os.path.isfile(desk):
        txt = open(desk).read()
        check("desktop carries the wake Exec + scheme", "wake %u" in txt and "x-scheme-handler/afraim72" in txt)


def p6():
    log("L68 — wake while running: already running, single instance")
    before = None
    pid_file = os.path.join(LIVE, "serve.pid")
    if os.path.isfile(pid_file):
        before = open(pid_file).read().strip()
    r = run([EXE, "wake"])
    check("wake exit 0", r.returncode == 0, r.stdout.strip()[:120])
    check("wake says already running", "already running" in r.stdout, r.stdout.strip()[:120])
    after = open(pid_file).read().strip() if os.path.isfile(pid_file) else None
    check("no second instance spawned (same pid)", before is not None and before == after, f"{before} vs {after}")


def p7():
    log("cleanup — signed exit")
    port = live_port()
    if port:
        tok = pair_token(port)
        http("POST", f"http://127.0.0.1:{port}/app/exit", sign_headers(tok, "POST", "/app/exit"), b"")
        time.sleep(1.0)
    check("cleanup: bridge down", live_port() is None)


PHASES = {"p1": p1, "p2": p2, "p3": p3, "p4": p4, "p5": p5, "p6": p6, "p7": p7}
if PHASE == "all":
    out = p1()
    p2()
    p3()
    p4()
    p5()
    p6()
    p7()
else:
    PHASES[PHASE]()
log(f"=== R10 live phase {PHASE}: {len(FAILS)} FAIL ===")
sys.exit(1 if FAILS else 0)
