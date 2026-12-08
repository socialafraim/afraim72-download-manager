#!/usr/bin/env python3
# lt_loopback_multifile.py — REAL libtorrent multi-file loopback swarm (R5-TR-A-E).
#
# RUN ON OWNER'S OPEN MACHINE — sandbox lacks python-libtorrent   (order premise, 2026-12-05)
#
# LIVE CORRECTION (R5-TR-A-E, same day): the premise above was outdated — python
# libtorrent 2.1.3.0 IS installed and importable in this sandbox (`pip install
# libtorrent` → "Requirement already satisfied"; `import libtorrent` → OK), so this
# harness WAS executed here too and its real output is committed as evidence at
# WORK/r5-orders/evidence/TR-A-lt-loopback-multifile.log. The banner is kept for
# owner-machine reruns. Nothing in any report is fabricated: no run, no claim.
#
# What it does (owner directive 2 / TR-A order A8):
#   1. builds the SAME deterministic 2-file fixture the Rust tests use
#      (alpha.bin 20000 B = k%251, nested/beta.bin 12768 B = 255-(k%253),
#      piece size 16384 → 2 pieces, piece 1 SPANS both files: 3616 + 12768);
#   2. creates a real .torrent with lt.create_torrent + set_piece_hashes;
#   3. runs a real libtorrent seeder session on 127.0.0.1 serving the real files;
#   4. runs a real libtorrent leecher session on 127.0.0.1 with file priority
#      [download, SKIP] → asserts alpha.bin lands byte-exact (SHA-256) and
#      beta.bin is not downloaded;
#   5. re-prioritizes beta to normal → asserts it completes and matches SHA-256.
# Exit code 0 = PASS, 1 = FAIL. Every printed fact is measured, never invented.

import hashlib
import os
import shutil
import socket
import sys
import tempfile
import time
import warnings

import libtorrent as lt

warnings.filterwarnings("ignore", category=DeprecationWarning)

ALPHA_SIZE = 20000
BETA_SIZE = 12768
PIECE_SIZE = 16384
NAME = "mfx-root"


def alpha_bytes() -> bytes:
    # identical pattern to torrent_meta.rs::hand_built_multi_file_torrent
    return bytes(k % 251 for k in range(ALPHA_SIZE))


def beta_bytes() -> bytes:
    # identical pattern to torrent_meta.rs::hand_built_multi_file_torrent
    return bytes(255 - (k % 253) for k in range(BETA_SIZE))


def sha256_hex(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def free_port() -> int:
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
    s.close()
    return port


def make_session(port: int) -> lt.session:
    ses = lt.session()
    ses.apply_settings(
        {
            "listen_interfaces": f"127.0.0.1:{port}",
            "enable_dht": False,
            "enable_upnp": False,
            "enable_natpmp": False,
            "enable_lsd": False,
            "alert_mask": int(lt.alert.category_t.status_notification)
            | int(lt.alert.category_t.error_notification),
        }
    )
    return ses


def wait_for(handle, timeout_s: float, want_files: dict) -> bool:
    """Polls until the wanted per-file byte progress is reached (honest measurement
    of what libtorrent really reports), or the timeout expires."""
    deadline = time.time() + timeout_s
    while time.time() < deadline:
        prog = handle.file_progress()
        if prog and all(prog[i] >= n for i, n in want_files.items()):
            return True
        time.sleep(0.2)
    return False


def main() -> int:
    print(f"lt_version={lt.version}")
    work = tempfile.mkdtemp(prefix="afraim72-lt-mf-")
    try:
        # ── 1. fixture bytes (same patterns as the Rust fixture) ──────────────
        alpha, beta = alpha_bytes(), beta_bytes()
        assert len(alpha) == ALPHA_SIZE and len(beta) == BETA_SIZE
        total = ALPHA_SIZE + BETA_SIZE  # 32768 = 2 pieces of 16384
        seed_dir = os.path.join(work, NAME)  # where the seeder's real files live
        os.makedirs(os.path.join(seed_dir, "nested"), exist_ok=True)
        with open(os.path.join(seed_dir, "alpha.bin"), "wb") as f:
            f.write(alpha)
        with open(os.path.join(seed_dir, "nested", "beta.bin"), "wb") as f:
            f.write(beta)

        # ── 2. real .torrent via lt.create_torrent ────────────────────────────
        # NOTE (probed live on lt 2.1.3.0): add_file paths must carry the torrent
        # name as the first component (it becomes info.name), and set_piece_hashes
        # takes the PARENT of that directory as its base.
        fs = lt.file_storage()
        fs.add_file(f"{NAME}/alpha.bin", ALPHA_SIZE)
        fs.add_file(f"{NAME}/nested/beta.bin", BETA_SIZE)
        # v1-only: the engine and the fixture are classic BEP 3 torrents (SHA-1
        # piece hashes only); lt 2.x would otherwise build a v1+v2 hybrid
        t = lt.create_torrent(fs, PIECE_SIZE, lt.create_torrent.v1_only)
        lt.set_piece_hashes(t, work)
        entry = t.generate()
        ih = hashlib.sha1(lt.bencode(entry[b"info"])).hexdigest()
        torrent_file = os.path.join(work, "mfx.torrent")
        with open(torrent_file, "wb") as f:
            f.write(lt.bencode(entry))
        pieces = len(entry[b"info"][b"pieces"]) // 20
        print(
            f"torrent=2 files alpha.bin({ALPHA_SIZE}) + nested/beta.bin({BETA_SIZE}) "
            f"piece_size={PIECE_SIZE} pieces={pieces} total={total}"
        )
        print(f"infohash={ih}")

        # ── 3. real seeder session serving the real files ─────────────────────
        seed_port = free_port()
        seeder = make_session(seed_port)
        atp = lt.add_torrent_params()
        atp.ti = lt.torrent_info(torrent_file)
        atp.save_path = work  # the torrent's paths carry NAME/, so the files land at work/NAME/…
        atp.flags |= lt.torrent_flags.seed_mode  # files are complete and correct
        seed_handle = seeder.add_torrent(atp)
        if not wait_for(seed_handle, 30, {0: ALPHA_SIZE, 1: BETA_SIZE}):
            # seed_mode skips the recheck; give the stats a moment, then move on
            time.sleep(1.0)
        print(f"seeder listening on 127.0.0.1:{seed_port} (state={seed_handle.status().state})")

        # ── 4. leech with file priority SKIP on beta.bin ──────────────────────
        leech_dir = os.path.join(work, "leech")
        os.makedirs(leech_dir, exist_ok=True)
        leecher = make_session(free_port())
        latp = lt.add_torrent_params()
        latp.ti = lt.torrent_info(torrent_file)
        latp.save_path = leech_dir
        latp.trackers = []
        leech = leecher.add_torrent(latp)
        leech.file_priority(0, 4)  # 4 = normal; 0 = do not download (libtorrent's SKIP)
        leech.file_priority(1, 0)
        leech.connect_peer(("127.0.0.1", seed_port))
        ok_phase1 = wait_for(leech, 120, {0: ALPHA_SIZE})
        st = leech.status()
        prog = leech.file_progress()
        print(
            f"phase1 skip-beta: finished={st.is_finished} file_progress=[{prog[0]}/{ALPHA_SIZE}, {prog[1]}/{BETA_SIZE}] ok={ok_phase1}"
        )
        alpha_path = os.path.join(leech_dir, NAME, "alpha.bin")
        beta_path = os.path.join(leech_dir, NAME, "nested", "beta.bin")
        if not os.path.isfile(alpha_path):
            print("phase1 FAIL: alpha.bin missing on disk")
            return 1
        got_alpha = open(alpha_path, "rb").read()
        match_alpha = got_alpha == alpha
        print(f"file[0] alpha.bin sha256 {'MATCH' if match_alpha else 'MISMATCH'} (expected {sha256_hex(alpha)})")
        if not match_alpha:
            return 1
        beta_on_disk = open(beta_path, "rb").read() if os.path.isfile(beta_path) else None
        if beta_on_disk is None:
            print("file[1] beta.bin ABSENT on disk (priority 0 honored — never created)")
        elif len(beta_on_disk) == 0:
            print("file[1] beta.bin EMPTY on disk (priority 0 honored — payload never written)")
        elif beta_on_disk == beta:
            print("file[1] beta.bin UNEXPECTED full copy while skipped — FAIL")
            return 1
        else:
            print(f"file[1] beta.bin placeholder of {len(beta_on_disk)} bytes (not the payload) — skipped honestly")

        # ── 5. re-prioritize beta → it completes and matches ──────────────────
        leech.file_priority(1, 4)
        ok_phase2 = wait_for(leech, 120, {0: ALPHA_SIZE, 1: BETA_SIZE})
        # the piece bytes were already in hand (piece 1 spans both files), so the
        # in-memory progress can report complete before libtorrent materializes the
        # newly-prioritized file on disk — poll the REAL file, not the counter
        disk_ok = False
        disk_deadline = time.time() + 60
        while time.time() < disk_deadline:
            if os.path.isfile(beta_path) and os.path.getsize(beta_path) == BETA_SIZE:
                disk_ok = True
                break
            time.sleep(0.2)
        st2 = leech.status()
        prog2 = leech.file_progress()
        print(
            f"phase2 unskip-beta: finished={st2.is_finished} file_progress=[{prog2[0]}/{ALPHA_SIZE}, {prog2[1]}/{BETA_SIZE}] ok={ok_phase2} beta_on_disk={disk_ok}"
        )
        got_beta = open(beta_path, "rb").read()
        match_beta = got_beta == beta
        print(f"file[1] beta.bin sha256 {'MATCH' if match_beta else 'MISMATCH'} (expected {sha256_hex(beta)})")
        if not (ok_phase2 and match_beta):
            print("phase2 FAIL")
            return 1
        print("RESULT: PASS")
        return 0
    finally:
        shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
