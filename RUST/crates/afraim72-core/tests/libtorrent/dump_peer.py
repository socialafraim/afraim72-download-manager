"""A raw TCP listener that logs exactly what our engine puts on the wire.

It is advertised to our engine as the peer by the same tiny HTTP tracker the
libtorrent seeder serves, then it dumps the 68-byte handshake field by field and
every frame that follows, so the bytes can be checked against BEP 3 and BEP 10.
"""
import sys, os, time, socket, threading, binascii
from http.server import BaseHTTPRequestHandler, HTTPServer

save_dir, torrent_path, log = sys.argv[1:4]


def logline(msg):
    line = "[dump-peer] " + msg
    print(line, flush=True)
    with open(log, "a") as f:
        f.write(line + "\n")


def free_port():
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
    s.close()
    return port


bt_port = free_port()
tracker_port = free_port()
peers = bytes([127, 0, 0, 1]) + int(bt_port).to_bytes(2, "big")


class H(BaseHTTPRequestHandler):
    def do_GET(self):
        body = b"d8:intervali5e5:peers6:" + peers + b"e"
        self.send_response(200)
        self.send_header("Content-Type", "text/plain")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)
        logline("announce -> peer 127.0.0.1:%d" % bt_port)

    def log_message(self, *args):
        pass


srv = HTTPServer(("127.0.0.1", tracker_port), H)
threading.Thread(target=srv.serve_forever, daemon=True).start()
print("READY %d %d" % (bt_port, tracker_port), flush=True)

deadline = time.time() + 30
while not os.path.exists(torrent_path) and time.time() < deadline:
    time.sleep(0.05)
print("SEEDING dump", flush=True)


def read_exact(conn, n):
    buf = b""
    while len(buf) < n:
        chunk = conn.recv(n - len(buf))
        if not chunk:
            return buf
        buf += chunk
    return buf


srv_bt = socket.socket()
srv_bt.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
srv_bt.bind(("127.0.0.1", bt_port))
srv_bt.listen(4)
srv_bt.settimeout(30)
conn, addr = srv_bt.accept()
logline("connection from %s:%d" % addr)
conn.settimeout(10)
hs = read_exact(conn, 68)
logline("handshake bytes=%d hex=%s" % (len(hs), binascii.hexlify(hs).decode()))
if len(hs) >= 68:
    logline("  pstrlen=%d pstr=%r" % (hs[0], hs[1:20]))
    logline("  reserved=%s" % binascii.hexlify(hs[20:28]).decode())
    logline("  infohash=%s" % binascii.hexlify(hs[28:48]).decode())
    logline("  peer_id=%r" % hs[48:68])
    infohash = hs[28:48]
    reply = bytes([19]) + b"BitTorrent protocol" + bytes(8) + infohash + b"-DP0001-123456789012"
    conn.sendall(reply)
    logline("sent our handshake reply")
start = time.time()
while time.time() - start < 12:
    try:
        head = read_exact(conn, 4)
    except socket.timeout:
        logline("read timeout, nothing more")
        break
    if len(head) < 4:
        logline("connection closed after %d bytes of a length prefix" % len(head))
        break
    length = int.from_bytes(head, "big")
    if length == 0:
        logline("frame: keep-alive")
        continue
    body = read_exact(conn, length)
    logline("frame: len=%d id=%d payload=%s" % (length, body[0] if body else -1,
                                                binascii.hexlify(body[:80]).decode()))
    if length > len(body):
        logline("short frame: wanted %d got %d" % (length, len(body)))
        break
logline("done")
