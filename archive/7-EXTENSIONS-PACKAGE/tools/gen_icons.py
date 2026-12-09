#!/usr/bin/env python3
"""
AFRAIM72 Connector 2.5 — icon generator (pure stdlib: zlib + struct, no PIL).

Draws the brand mark at 256x256 (2x supersampled): rounded square with the
official vertical accent gradient (#4E96EE -> #1B70DB, guide §9) and the white
download arrow (stem + triangle head — the brand's own arrow geometry), then
box-downsamples to 128/48/32/16 and writes real PNGs into chrome/icons and
firefox/icons.

Usage: python3 tools/gen_icons.py   (run from the package root)
"""
import struct
import zlib
import os

TOP = (0x4E, 0x96, 0xEE)
BOT = (0x1B, 0x70, 0xDB)
WHITE = (255, 255, 255, 255)

def lerp(a, b, t):
    return tuple(int(a[i] + (b[i] - a[i]) * t) for i in range(3))

def in_rounded(x, y, size, radius):
    r = radius
    if r <= 0:
        return 0 <= x < size and 0 <= y < size
    if r <= x < size - r or r <= y < size - r:
        return 0 <= x < size and 0 <= y < size
    cx = r if x < r else size - r - 1
    cy = r if y < r else size - r - 1
    dx, dy = (x - cx) / r, (y - cy) / r
    return dx * dx + dy * dy <= 1.0

def draw_master(size=256):
    radius = int(size * 0.24)          # ~24% corner radius
    ss = 2                             # supersampling
    px = size * ss
    buf = bytearray(px * px * 4)
    stem_top = int(px * 0.24)
    stem_bot = int(px * 0.58)
    stem_l = int(px * 0.435)
    stem_r = int(px * 0.565)
    head_top = stem_bot
    head_bot = int(px * 0.78)
    head_l = int(px * 0.24)
    head_r = int(px * 0.76)
    mid = head_l + (head_r - head_l) // 2
    for y in range(px):
        t = y / (px - 1)
        rowcol = lerp(TOP, BOT, t)
        bg = (rowcol[0], rowcol[1], rowcol[2], 255)
        base = y * px * 4
        for x in range(px):
            o = base + x * 4
            if not in_rounded(x // ss, y // ss, size, radius):
                continue
            c = bg
            if stem_l <= x < stem_r and stem_top <= y < head_bot:
                c = WHITE
            elif head_top <= y < head_bot:
                half = head_l + (head_r - head_l) * (y - head_top) // (head_bot - head_top)
                if mid - half <= x < mid + half:
                    c = WHITE
            buf[o:o + 4] = bytes(c)
    return buf, px

def downsample(buf, px, size):
    step = px // size
    out = bytearray(size * size * 4)
    for y in range(size):
        for x in range(size):
            r = g = b = a = 0
            n = 0
            for yy in range(y * step, (y + 1) * step):
                base = yy * px * 4
                for xx in range(x * step, (x + 1) * step):
                    o = base + xx * 4
                    r += buf[o]; g += buf[o + 1]; b += buf[o + 2]; a += buf[o + 3]; n += 1
            o = (y * size + x) * 4
            out[o] = r // n; out[o + 1] = g // n; out[o + 2] = b // n; out[o + 3] = a // n
    return out

def write_png(path, size, rgba):
    def chunk(tag, data):
        raw = tag + data
        return struct.pack(">I", len(data)) + raw + struct.pack(">I", zlib.crc32(raw) & 0xFFFFFFFF)
    ihdr = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)  # 8-bit RGBA
    rows = b"".join(b"\x00" + rgba[y * size * 4:(y + 1) * size * 4] for y in range(size))
    data = chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b"")
    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n" + data)

def main():
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    buf, px = draw_master(256)
    for target in ("chrome", "firefox"):
        d = os.path.join(root, target, "icons")
        os.makedirs(d, exist_ok=True)
        for size in (128, 48, 32, 16):
            write_png(os.path.join(d, f"icon{size}.png"), size, downsample(buf, px, size))
            print("wrote", os.path.join(target, "icons", f"icon{size}.png"))

if __name__ == "__main__":
    main()
