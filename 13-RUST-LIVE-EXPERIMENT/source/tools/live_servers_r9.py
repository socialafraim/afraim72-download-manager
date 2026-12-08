#!/usr/bin/env python3
"""Raw local test servers for the R9 live run — same hand-rolled wire pattern
as live_servers_r8.py / tests (raw sockets, Connection: close). Zero deps.

  files   8805  any-path deterministic octet-stream files (Accept-Ranges,
                stable per-path ETag); 404 for *.sha256 / SHA256SUMS (honest
                no-sidecar); paths starting /slow- are GLOBALLY throttled
                ~1 MiB/s (shared token bucket across connections)
  html    8806  one resource: 200 text/html web page named like a file
                (/page.bin) — the R9-2 web-page-instead-of-file case; the
                EXACT html bytes are stable so allow_html saves can be
                byte-compared
  capture 8807  header/cookie capture (records every request line + headers
                to /tmp/my-project/r9-live/capture-8807.jsonl); answers with
                Set-Cookie: live=ok; Path=/ on GET
  capture2 8808 second capture server, NO Set-Cookie (cross-host isolation
                probe — reached via http://localhost:PORT, a different HOST
                string; cookies are port-agnostic per RFC 6265, so isolation
                is proven across host names, not ports)
  big     8809  /big.bin 64 MiB deterministic content, Accept-Ranges + 206,
                stable ETag, GLOBAL token-bucket throttle ~2.5 MiB/s across
                all connections (deterministic mid-flight kill window)
  proxy   8880  raw HTTP proxy: CONNECT tunnel (https) + absolute-form relay
                (http, what ureq sends); prints every request it relayed to
                stdout (captured by the live run)

usage: live_servers_r9.py <name>
"""
import hashlib
import json
import socket
import sys
import threading
import time

LIVE_DIR = "/tmp/my-project/r9-live"
BLOCK = bytes((i * 7 + 3) % 256 for i in range(65536))
BIG_SIZE = 64 * 1024 * 1024  # 67108864 bytes (>32 MiB)
HTML_BODY = (b"<!doctype html><html><head><title>r9 live page</title></head>"
             b"<body><p>web page, not a file (R9-2 live)</p></body></html>")
HTML_BYTES_SHA = hashlib.sha256(HTML_BODY).hexdigest()


def read_request(conn):
    data = b""
    while b"\r\n\r\n" not in data:
        try:
            chunk = conn.recv(65536)
        except (ConnectionResetError, OSError):
            return None  # peer aborted mid-head — close the thread quietly
        if not chunk:
            return None
        data += chunk
    head = data.split(b"\r\n\r\n", 1)[0].decode("latin1")
    lines = head.split("\r\n")
    method, target, _ = lines[0].split(" ", 2)
    headers = {}
    for ln in lines[1:]:
        if ":" in ln:
            k, v = ln.split(":", 1)
            headers[k.strip().lower()] = v.strip()
    return method, target, headers


def parse_range(header, total):
    if not header or not header.startswith("bytes="):
        return None
    spec = header[6:].split(",")[0]
    a, _, b = spec.partition("-")
    if a == "":
        n = int(b or 0)
        return (max(0, total - n), total - 1)
    start = int(a or 0)
    end = int(b) if b else total - 1
    return (start, min(end, total - 1))


def path_bytes(path):
    """Deterministic content for the generic files server: seeded by path,
    same (i*7+seed)%256 formula; 64 KiB default."""
    seed = sum(path.encode()) % 251
    return bytes((i * 7 + seed) % 256 for i in range(65536))


class TokenBucket:
    """Global bytes/sec rate shared across ALL handler threads of a server —
    the deterministic throttle for multi-connection segmented downloads."""

    def __init__(self, rate_bps, burst=256 * 1024):
        self.rate = rate_bps
        self.burst = burst
        self.allow = float(burst)
        self.last = time.monotonic()
        self.lock = threading.Lock()

    def take(self, n):
        while True:
            with self.lock:
                now = time.monotonic()
                self.allow = min(self.burst, self.allow + (now - self.last) * self.rate)
                self.last = now
                if self.allow >= n:
                    self.allow -= n
                    return
            time.sleep(0.01)


SLOW_BUCKET = TokenBucket(1024 * 1024)   # /slow-* paths: 1 MiB/s total
BIG_BUCKET = TokenBucket(int(2.5 * 1024 * 1024))  # big.bin: 2.5 MiB/s total


def big_slice(start, end):
    """bytes [start, end] of the repeating 64 KiB block pattern."""
    span = end - start + 1
    pre = BLOCK[start % 65536:]
    reps = (span - len(pre) + 65536 - 1) // 65536 if span > len(pre) else 0
    data = pre + BLOCK * reps
    return data[:span]


def files_handler(conn):
    while True:
        try:
            req = read_request(conn)
            if req is None:
                return
        except (ConnectionResetError, OSError):
            return
        method, target, headers = req
        p = target.split("?")[0]
        if p.endswith(".sha256") or p == "/SHA256SUMS":
            # honest no-sidecar server: never fake a checksum companion
            conn.sendall(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n"
                         b"Connection: close\r\n\r\n")
            return
        if p == "/slow-log.bin":
            total = 4 * 1024 * 1024
            etag = '"slow-log"'
        else:
            total = 65536
            etag = '"r9-%s"' % hashlib.sha1(p.encode()).hexdigest()[:12]
        rng = parse_range(headers.get("range"), total)
        try:
            if rng is None:
                start, end = 0, total - 1
            else:
                start, end = rng
            body = big_slice(start, end) if total > len(BLOCK) else path_bytes(p)[start:end + 1]
            if p == "/slow-log.bin":
                # throttled: serve in 32 KiB slices through the shared bucket
                hdr = None
                if rng is None:
                    hdr = (f"HTTP/1.1 200 OK\r\nContent-Length: {total}\r\n"
                           f"Accept-Ranges: bytes\r\nETag: {etag}\r\n"
                           f"Connection: close\r\n\r\n")
                else:
                    hdr = (f"HTTP/1.1 206 Partial Content\r\n"
                           f"Content-Length: {len(body)}\r\n"
                           f"Content-Range: bytes {start}-{end}/{total}\r\n"
                           f"Accept-Ranges: bytes\r\nETag: {etag}\r\n"
                           f"Connection: close\r\n\r\n")
                conn.sendall(hdr.encode())
                for i in range(0, len(body), 32768):
                    SLOW_BUCKET.take(32768)
                    conn.sendall(body[i:i + 32768])
                return
            if rng is None:
                hdr = (f"HTTP/1.1 200 OK\r\nContent-Length: {total}\r\n"
                       f"Accept-Ranges: bytes\r\nETag: {etag}\r\n"
                       f"Content-Type: application/octet-stream\r\n"
                       f"Connection: close\r\n\r\n")
                conn.sendall(hdr.encode() + body)
            else:
                hdr = (f"HTTP/1.1 206 Partial Content\r\n"
                       f"Content-Length: {len(body)}\r\n"
                       f"Content-Range: bytes {start}-{end}/{total}\r\n"
                       f"Accept-Ranges: bytes\r\nETag: {etag}\r\n"
                       f"Content-Type: application/octet-stream\r\n"
                       f"Connection: close\r\n\r\n")
                conn.sendall(hdr.encode() + body)
        except Exception:
            return


def html_handler(conn):
    while True:
        try:
            req = read_request(conn)
            if req is None:
                return
        except (ConnectionResetError, OSError):
            return
        method, target, headers = req
        if target.split("?")[0] != "/page.bin":
            conn.sendall(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n"
                         b"Connection: close\r\n\r\n")
            return
        try:
            conn.sendall(
                b"HTTP/1.1 200 OK\r\nContent-Length: " + str(len(HTML_BODY)).encode() +
                b"\r\nContent-Type: text/html; charset=utf-8\r\n"
                b'ETag: "r9-html"\r\nConnection: close\r\n\r\n')
            if method != "HEAD":
                conn.sendall(HTML_BODY)
        except Exception:
            return


def capture_writer(port):
    path = f"{LIVE_DIR}/capture-{port}.jsonl"
    lock = threading.Lock()

    def record(entry):
        with lock:
            with open(path, "a") as f:
                f.write(json.dumps(entry) + "\n")

    return record


def capture_handler_factory(port, set_cookie):
    record = capture_writer(port)

    def handler(conn):
        while True:
            try:
                req = read_request(conn)
                if req is None:
                    return
            except (ConnectionResetError, OSError):
                return
            method, target, headers = req
            record({"method": method, "path": target, "headers": headers})
            try:
                body = bytes((i % 97) for i in range(4096))
                rng = parse_range(headers.get("range"), len(body))
                if rng is None:
                    start, end, slice_ = 0, len(body) - 1, body
                    head = (f"HTTP/1.1 200 OK\r\nContent-Length: {len(body)}\r\n")
                else:
                    start, end = rng
                    slice_ = body[start:end + 1]
                    head = (f"HTTP/1.1 206 Partial Content\r\n"
                            f"Content-Length: {len(slice_)}\r\n"
                            f"Content-Range: bytes {start}-{end}/{len(body)}\r\n")
                head += ("Content-Type: application/octet-stream\r\n"
                         "Accept-Ranges: bytes\r\n"
                         f'ETag: "cap-{port}"\r\n')
                if method != "HEAD" and set_cookie:
                    head += f"Set-Cookie: {set_cookie}\r\n"
                head += "Connection: close\r\n\r\n"
                conn.sendall(head.encode())
                if method != "HEAD":
                    conn.sendall(slice_)
            except Exception:
                return

    return handler


def big_handler(conn):
    while True:
        try:
            req = read_request(conn)
            if req is None:
                return
        except (ConnectionResetError, OSError):
            return
        method, target, headers = req
        if target.split("?")[0] != "/big.bin":
            conn.sendall(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n"
                         b"Connection: close\r\n\r\n")
            return
        rng = parse_range(headers.get("range"), BIG_SIZE)
        start, end = rng if rng else (0, BIG_SIZE - 1)
        body = big_slice(start, end)
        try:
            if rng is None:
                hdr = (f"HTTP/1.1 200 OK\r\nContent-Length: {BIG_SIZE}\r\n"
                       f"Accept-Ranges: bytes\r\nETag: \"big-1\"\r\n"
                       f"Content-Type: application/octet-stream\r\n"
                       f"Connection: close\r\n\r\n")
            else:
                hdr = (f"HTTP/1.1 206 Partial Content\r\n"
                       f"Content-Length: {len(body)}\r\n"
                       f"Content-Range: bytes {start}-{end}/{BIG_SIZE}\r\n"
                       f"Accept-Ranges: bytes\r\nETag: \"big-1\"\r\n"
                       f"Content-Type: application/octet-stream\r\n"
                       f"Connection: close\r\n\r\n")
            conn.sendall(hdr.encode())
            for i in range(0, len(body), 65536):
                BIG_BUCKET.take(65536)
                conn.sendall(body[i:i + 65536])
        except Exception:
            return


def parse_host_port(authority):
    """"host:port" → (host, port) — create_connection needs a TUPLE; the
    string form made it try to resolve "127.0.0.1:8805" as a hostname and
    every relay died with "too many values to unpack" (live-run L60 harness
    defect — the engine's proxy route was correct all along)."""
    authority = authority.split("/")[0]
    if ":" in authority:
        host, _, port = authority.rpartition(":")
        return host, int(port)
    return authority, 80


def proxy_handler(conn):
    """CONNECT tunnel (https) + absolute-form relay (http) — the same shape
    the engine_http.rs test proxy uses. Every relayed request line is
    printed to stdout (the live run captures it)."""
    try:
        conn.settimeout(10)
        data = b""
        while b"\r\n\r\n" not in data:
            chunk = conn.recv(65536)
            if not chunk:
                return
            data += chunk
        head = data.split(b"\r\n\r\n", 1)[0].decode("latin1")
        first = head.split("\r\n")[0]
        parts = first.split(" ")
        method, target = parts[0], parts[1] if len(parts) > 1 else ""
        version = parts[2] if len(parts) > 2 else "HTTP/1.1"
        print(f"[r9-proxy] request line: {first}", flush=True)
        if method == "CONNECT":
            print(f"[r9-proxy] CONNECT tunnel to {target}", flush=True)
            conn.sendall(b"HTTP/1.1 200 Connection established\r\n\r\n")
            try:
                origin = socket.create_connection(parse_host_port(target), timeout=10)
            except Exception as e:
                print(f"[r9-proxy] connect to {target} failed: {e}", flush=True)
                return
            pipe(conn, origin)
            return
        if target.startswith("http://"):
            rest = target[len("http://"):]
            authority, _, path = rest.partition("/")
            path = "/" + path
            print(f"[r9-proxy] absolute-form relay to {authority}{path}", flush=True)
            try:
                origin = socket.create_connection(parse_host_port(authority), timeout=10)
            except Exception as e:
                print(f"[r9-proxy] connect to {authority} failed: {e}", flush=True)
                return
            rest_head = head.split("\r\n", 1)[1] if "\r\n" in head else ""
            rewritten = f"{method} {path} {version}\r\n{rest_head}\r\n\r\n"
            origin.sendall(rewritten.encode())
            # relay the (possibly pipelined) body if any
            body = data.split(b"\r\n\r\n", 1)[1]
            if body:
                origin.sendall(body)
            relay_response(origin, conn)
        else:
            print(f"[r9-proxy] origin-form refused: {first}", flush=True)
    except Exception as e:
        print(f"[r9-proxy] handler error: {e}", flush=True)


def pipe(a, b):
    done = threading.Event()

    def one(x, y):
        try:
            while True:
                d = x.recv(65536)
                if not d:
                    break
                y.sendall(d)
        except Exception:
            pass
        finally:
            done.set()
            try:
                y.shutdown(socket.SHUT_WR)
            except Exception:
                pass

    t = threading.Thread(target=one, args=(a, b), daemon=True)
    t.start()
    one(b, a)
    t.join(10)


def relay_response(origin, client):
    try:
        while True:
            d = origin.recv(65536)
            if not d:
                break
            client.sendall(d)
    except Exception:
        pass


def serve(port, handler):
    srv = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    srv.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    srv.bind(("127.0.0.1", port))
    srv.listen(256)
    print(f"[live_servers_r9] {handler.__name__} listening on 127.0.0.1:{port}", flush=True)
    while True:
        conn, _ = srv.accept()
        threading.Thread(target=handler, args=(conn,), daemon=True).start()


if __name__ == "__main__":
    which = sys.argv[1] if len(sys.argv) > 1 else ""
    m = {
        "files": (8805, files_handler),
        "html": (8806, html_handler),
        "capture": (8807, capture_handler_factory(8807, "live=ok; Path=/")),
        "capture2": (8808, capture_handler_factory(8808, None)),
        "big": (8809, big_handler),
        "proxy": (8880, proxy_handler),
    }
    if which == "shas":
        # convenience: print the big-file expected SHA-256 + html SHA-256
        h = hashlib.sha256()
        for _ in range(BIG_SIZE // 65536):
            h.update(BLOCK)
        print("big.bin sha256 =", h.hexdigest())
        print("page.bin sha256 =", HTML_BYTES_SHA)
        sys.exit(0)
    port, h = m[which]
    serve(port, h)
