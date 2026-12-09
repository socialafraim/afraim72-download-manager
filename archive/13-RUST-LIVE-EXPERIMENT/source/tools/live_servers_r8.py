#!/usr/bin/env python3
"""Raw local test servers for the R8 live run — the SAME wire pattern as
tests/engine_http.rs (hand-rolled responses, Connection: close on every
answer). Ports: 8801 files / 8802 endless stream / 8803 wrong Content-MD5 /
8804 full-speed mirror twin."""
import socket, threading, time, sys

def read_request(conn):
    data = b""
    while b"\r\n\r\n" not in data:
        chunk = conn.recv(65536)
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

FILES = {
    "/dup.bin": 131072,
    "/f1.bin": 262144,
    "/f2.bin": 262144,
    "/f3.bin": 262144,
}

def files_handler(conn):
    while True:
        req = read_request(conn)
        if req is None:
            return
        method, target, headers = req
        p = target.split("?")[0]
        if p in FILES:
            n = FILES[p]
            data = bytes((i * 7 + 3) % 256 for i in range(n))
            total = n
        elif p in ("/slow.bin", "/mirror-fast.bin"):
            data = bytes((i % 251) for i in range(200_000))
            total = len(data)
        else:
            conn.sendall(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            return
        etag = '"slow"' if p in ("/slow.bin", "/mirror-fast.bin") else '"a72r8"'
        rng = parse_range(headers.get("range"), total)
        try:
            if rng is None:
                body = data
                hdr = (f"HTTP/1.1 200 OK\r\nContent-Length: {total}\r\nAccept-Ranges: bytes\r\n"
                       f"ETag: {etag}\r\nConnection: close\r\n\r\n")
                conn.sendall(hdr.encode() + body)
            else:
                start, end = rng
                body = data[start:end + 1]
                hdr = (f"HTTP/1.1 206 Partial Content\r\nContent-Length: {len(body)}\r\n"
                       f"Content-Range: bytes {start}-{end}/{total}\r\nAccept-Ranges: bytes\r\n"
                       f"ETag: {etag}\r\nConnection: close\r\n\r\n")
                conn.sendall(hdr.encode() + body)
                if p == "/slow.bin":
                    # throttle writes so the mid-flight URL change is observable
                    for i in range(0, len(body), 1024):
                        conn.sendall(body[i:i + 1024])
                        time.sleep(0.015)
                    return
                conn.sendall(body)
        except Exception:
            return
        if p == "/slow.bin":
            return  # throttled path already closed

def stream_handler(conn):
    while True:
        req = read_request(conn)
        if req is None:
            return
        try:
            hdr = ('HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\n'
                   'ETag: "live"\r\nConnection: close\r\n\r\n')
            conn.sendall(hdr.encode())
            chunk = bytes([0xB7]) * 4096
            for _ in range(400):
                conn.sendall(chunk)
                time.sleep(0.02)
        except Exception:
            return
        return

BAD_MD5 = "AAAAAAAAAAAAAAAAAAAAAAAAAAA="
def checksum_handler(conn):
    while True:
        req = read_request(conn)
        if req is None:
            return
        method, target, headers = req
        data = bytes((i % 13) for i in range(131072))
        total = len(data)
        rng = parse_range(headers.get("range"), total)
        try:
            if rng is None:
                hdr = (f"HTTP/1.1 200 OK\r\nContent-Length: {total}\r\nAccept-Ranges: bytes\r\n"
                       f'ETag: "bad"\r\nContent-MD5: {BAD_MD5}\r\nConnection: close\r\n\r\n')
                conn.sendall(hdr.encode() + data)
            else:
                start, end = rng
                body = data[start:end + 1]
                hdr = (f"HTTP/1.1 206 Partial Content\r\nContent-Length: {len(body)}\r\n"
                       f"Content-Range: bytes {start}-{end}/{total}\r\nAccept-Ranges: bytes\r\n"
                       f'ETag: "bad"\r\nContent-MD5: {BAD_MD5}\r\nConnection: close\r\n\r\n')
                conn.sendall(hdr.encode() + body)
        except Exception:
            return

def serve(port, handler):
    srv = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    srv.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    srv.bind(("127.0.0.1", port))
    srv.listen(128)
    while True:
        conn, _ = srv.accept()
        threading.Thread(target=handler, args=(conn,), daemon=True).start()

if __name__ == "__main__":
    which = sys.argv[1]
    m = {"files": (8801, files_handler), "stream": (8802, stream_handler),
         "checksum": (8803, checksum_handler), "mirror": (8804, files_handler)}
    port, h = m[which]
    serve(port, h)
