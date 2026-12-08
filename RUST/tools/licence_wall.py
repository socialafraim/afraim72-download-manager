#!/usr/bin/env python3
"""Regenerate THIRD-PARTY.md and LICENSE-WALL.md from the real Cargo.lock.

Why this exists: the wall was generated once from a single-platform `cargo metadata`
run, so it claimed 208 packages while Cargo.lock held 397 entries, and it silently
omitted every Windows-only crate this release added (wry, tao, webview2-com, rfd,
windows). A licence wall that misses the crates you ship is worse than none.

Scope of the generated wall:
  * EVERY package in RUST/Cargo.lock (the lock is the resolved universe: all targets,
    all optional features). Nothing resolved is left out of the table.
  * A column marks the packages the shipped Windows binaries actually link, from
    `cargo metadata --filter-platform x86_64-pc-windows-msvc`.
  * Licences come from the crates.io API for the exact version in the lock (the sparse
    index does not carry the licence field), and from the workspace Cargo.toml for the
    four path crates.

Verdict rules:
  * permissive alternative present (dual licence)  -> pass
  * weak copyleft only (MPL-2.0, EPL-2.0, CDDL-1.0) -> pass, but disclosed by name
  * strong copyleft only (GPL/AGPL/LGPL/OSL/CC-BY-SA) -> FAIL
  * no licence field, unfetchable, or unparsable    -> FAIL

Usage:  python3 RUST/tools/licence_wall.py           (from the repo root)
Env:    LICENCE_CACHE_FILE=/tmp/licence-cache.json   optional on-disk cache of API answers
"""
from __future__ import annotations

import concurrent.futures as futures
import json
import os
import re
import subprocess
import sys
import time
import urllib.error
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
RUST = os.path.join(ROOT, "RUST")
LOCK = os.path.join(RUST, "Cargo.lock")
THIRD_PARTY = os.path.join(ROOT, "THIRD-PARTY.md")
WALL = os.path.join(ROOT, "LICENSE-WALL.md")
API = "https://crates.io/api/v1/crates"
UA = "afraim72-licence-wall/1.0 (https://github.com/socialafraim/afraim72-download-manager)"
CACHE_FILE = os.environ.get("LICENCE_CACHE_FILE", "")

PERMISSIVE = {
    "MIT",
    "MIT-0",
    "Apache-2.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "ISC",
    "Zlib",
    "0BSD",
    "Unlicense",
    "CC0-1.0",
    "Unicode-3.0",
    "Unicode-DFS-2016",
    "BSL-1.0",
    "OpenSSL",
    "CC-BY-4.0",
}

# Weak / file-level copyleft: allowed, but must be named in the verdict.
WEAK_COPYLEFT = {
    "MPL-2.0",
    "EPL-1.0",
    "EPL-2.0",
    "CDDL-1.0",
}

# Strong copyleft: fails the wall.
STRONG_COPYLEFT = {
    "GPL-2.0",
    "GPL-2.0-only",
    "GPL-2.0-or-later",
    "GPL-3.0",
    "GPL-3.0-only",
    "GPL-3.0-or-later",
    "LGPL-2.1",
    "LGPL-2.1-only",
    "LGPL-2.1-or-later",
    "LGPL-3.0",
    "LGPL-3.0-only",
    "LGPL-3.0-or-later",
    "AGPL-3.0",
    "AGPL-3.0-only",
    "AGPL-3.0-or-later",
    "OSL-3.0",
    "CC-BY-SA-4.0",
    "SSPL-1.0",
}


def parse_lock() -> list[tuple[str, str]]:
    text = open(LOCK, encoding="utf-8").read()
    out = []
    for block in text.split("[[package]]")[1:]:
        name = re.search(r'^name = "([^"]+)"', block, re.M).group(1)
        ver = re.search(r'^version = "([^"]+)"', block, re.M).group(1)
        out.append((name, ver))
    return out


def workspace_licence() -> str:
    text = open(os.path.join(RUST, "Cargo.toml"), encoding="utf-8").read()
    m = re.search(r'^license\s*=\s*"([^"]+)"', text, re.M)
    return m.group(1) if m else ""


def fetch_one(name: str, ver: str) -> tuple[str, str, str | None, str | None]:
    """(name, version, licence, repository) - licence/repository None on failure."""
    url = f"{API}/{name}/{ver}"
    last = None
    for attempt in range(4):
        req = urllib.request.Request(url, headers={"User-Agent": UA, "Accept": "application/json"})
        try:
            with urllib.request.urlopen(req, timeout=30) as r:
                body = json.loads(r.read().decode("utf-8"))
            v = body.get("version") or {}
            return name, ver, v.get("license"), v.get("repository")
        except urllib.error.HTTPError as exc:
            last = f"HTTP {exc.code}"
            if exc.code == 404:
                break
            time.sleep(1.5 * (attempt + 1))
        except Exception as exc:  # network failure
            last = f"{type(exc).__name__}: {exc}"
            time.sleep(1.5 * (attempt + 1))
    return name, ver, None, f"crates.io API failed: {last}"


def terms(expr: str) -> list[str]:
    cleaned = re.sub(r"\s+WITH\s+\S+", "", expr)
    return [t for t in re.split(r"[()\s]+", cleaned) if t and t not in ("AND", "OR")]


def classify(expr: str | None) -> str:
    """'permissive' | 'permissive+copyleft-option' | 'weak-copyleft' | 'strong-copyleft' | 'unknown'."""
    if not expr:
        return "unknown"
    alternatives = [a.strip() for a in re.split(r"\s+OR\s+|/", expr) if a.strip()]
    cats = set()
    for alt in alternatives:
        toks = terms(alt)
        if not toks:
            continue
        if any(t in STRONG_COPYLEFT for t in toks):
            cats.add("strong")
        elif any(t in WEAK_COPYLEFT for t in toks):
            cats.add("weak")
        elif all(t in PERMISSIVE for t in toks):
            cats.add("permissive")
        else:
            cats.add("unknown")
    if "permissive" in cats:
        return "permissive+copyleft-option" if (cats & {"strong", "weak"}) else "permissive"
    if "unknown" in cats:
        return "unknown"
    if "weak" in cats:
        return "weak-copyleft"
    if "strong" in cats:
        return "strong-copyleft"
    return "unknown"


def windows_graph() -> set[tuple[str, str]]:
    out = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--filter-platform", "x86_64-pc-windows-msvc"],
        cwd=RUST,
        capture_output=True,
        text=True,
        check=True,
    )
    meta = json.loads(out.stdout)
    return {(p["name"], p["version"]) for p in meta["packages"]}


def load_cache() -> dict:
    if CACHE_FILE and os.path.exists(CACHE_FILE):
        try:
            return json.load(open(CACHE_FILE, encoding="utf-8"))
        except Exception:
            return {}
    return {}


def save_cache(cache: dict) -> None:
    if not CACHE_FILE:
        return
    try:
        json.dump(cache, open(CACHE_FILE, "w", encoding="utf-8"), indent=0, sort_keys=True)
    except Exception:
        pass


def main() -> int:
    lock = parse_lock()
    names = sorted({n for n, _ in lock})
    print(f"lock entries: {len(lock)}  unique names: {len(names)}")

    ws_licence = workspace_licence()
    ws_crates = {n for n, _ in lock if n.startswith("afraim72-")}

    cache = load_cache()
    licences: dict[tuple[str, str], tuple[str | None, str | None]] = {}
    todo = [k for k in lock if k[0] not in ws_crates and f"{k[0]} {k[1]}" not in cache]
    for k, v in cache.items():
        n, ver = k.split(" ", 1)
        licences[(n, ver)] = (v.get("license"), v.get("repository"))
    print(f"cache hits: {len(licences)}  to fetch: {len(todo)}")

    with futures.ThreadPoolExecutor(max_workers=6) as pool:
        for name, ver, lic, repo in pool.map(lambda k: fetch_one(k[0], k[1]), todo):
            licences[(name, ver)] = (lic, repo)
            if lic:
                cache[f"{name} {ver}"] = {"license": lic, "repository": repo}
    save_cache(cache)

    shipped = windows_graph()
    print(f"windows build links: {len(shipped)} packages")

    rows = []
    failures = []
    weak = []
    copyleft_options = []
    for name, ver in lock:
        if name in ws_crates:
            lic, repo = ws_licence, "workspace crate (this repository)"
        else:
            lic, repo = licences.get((name, ver), (None, None))
        kind = classify(lic)
        is_shipped = (name, ver) in shipped
        if kind in ("strong-copyleft", "unknown"):
            failures.append((name, ver, lic, kind))
        elif kind == "weak-copyleft":
            weak.append((name, ver, lic))
        elif kind == "permissive+copyleft-option":
            copyleft_options.append((name, ver, lic))
        rows.append((name, ver, lic or "NO LICENCE FIELD", is_shipped, repo or "", kind))

    rows.sort(key=lambda r: r[0].lower())
    shipped_count = sum(1 for r in rows if r[3])

    families: dict[str, int] = {}
    for r in rows:
        families[r[2]] = families.get(r[2], 0) + 1
    top = sorted(families.items(), key=lambda kv: (-kv[1], kv[0]))

    # ---------------- THIRD-PARTY.md ----------------
    lines = [
        "# THIRD-PARTY.md",
        "",
        "Dependencies of the AFRAIM72 Rust workspace, generated from `RUST/Cargo.lock` by",
        "`RUST/tools/licence_wall.py`. Do not edit by hand: re-run the script after any",
        "dependency change.",
        "",
        f"**{len(rows)} packages** are resolved in `Cargo.lock` ({len(names)} unique names, every",
        f"target and every optional feature). Of those, **{shipped_count} packages** are linked into the",
        "shipped Windows binaries (`x86_64-pc-windows-msvc`); the `Windows build` column says",
        "which. The four workspace crates are included.",
        "",
        "Licences are read from the crates.io API for the exact version in the lock (the sparse",
        "index does not carry the licence field), and from `RUST/Cargo.toml` for the workspace",
        "crates.",
        "",
        "## License summary",
        "",
        "| License expression | Packages |",
        "|---|---|",
    ]
    for expr, n in top:
        lines.append(f"| {expr} | {n} |")
    lines += [
        "",
        "## Weak copyleft packages (disclosed)",
        "",
        "These packages are under a file-level copyleft licence. They are used unmodified as",
        "dependencies; the licence text and version are named here as the licence requires.",
        "",
        "| Package | Version | License expression |",
        "|---|---|---|",
    ]
    for name, ver, lic in sorted(weak):
        lines.append(f"| {name} | {ver} | {lic} |")
    if not weak:
        lines.append("| - | - | none |")
    lines += [
        "",
        "## Dual-licensed packages with a copyleft alternative",
        "",
        "These packages offer a copyleft licence as ONE alternative. The permissive",
        "alternative is the one this project relies on; none of them is copyleft-only.",
        "",
        "| Package | Version | License expression |",
        "|---|---|---|",
    ]
    for name, ver, lic in sorted(copyleft_options):
        lines.append(f"| {name} | {ver} | {lic} |")
    if not copyleft_options:
        lines.append("| - | - | none |")
    lines += [
        "",
        "## Packages",
        "",
        "| Package | Version | License | Windows build | Source |",
        "|---|---|---|---|---|",
    ]
    for name, ver, lic, is_shipped, repo, _kind in rows:
        lines.append(f"| {name} | {ver} | {lic} | {'yes' if is_shipped else 'no'} | {repo} |")
    lines.append("")
    open(THIRD_PARTY, "w", encoding="utf-8").write("\n".join(lines))

    # ---------------- LICENSE-WALL.md ----------------
    verdict = "PASS" if not failures else "FAIL"
    wall = [
        "# LICENSE-WALL.md",
        "",
        "License wall for the AFRAIM72 Rust workspace, generated from `RUST/Cargo.lock` by",
        "`RUST/tools/licence_wall.py`. Regenerate after any dependency change.",
        "",
        "Purpose: prove that every dependency is permissively licensed, and name anything that",
        "is not. A package passes when at least one alternative in its SPDX expression is",
        "permissive (a dual licence lets us take the permissive side). File-level copyleft",
        "(MPL-2.0, EPL, CDDL) also passes, but is disclosed by name below. Strong copyleft",
        "(GPL, AGPL, LGPL, OSL, CC-BY-SA) fails the wall.",
        "",
        "## Verdict",
        "",
        f"**{verdict} - {len(rows)} packages checked** ({len(names)} unique names in `Cargo.lock`;",
        f"{shipped_count} of them linked into the shipped Windows binaries).",
        "",
        f"* {len(failures)} strong-copyleft or unlicensed packages",
        f"* {len(weak)} weak-copyleft packages, disclosed: "
        + (", ".join(f"{n} {v} ({l})" for n, v, l in sorted(weak)) if weak else "none"),
        f"* {len(copyleft_options)} dual-licensed packages where the permissive alternative is used",
        "",
    ]
    if failures:
        wall.append("These packages are strong-copyleft, unlicensed or unreadable:")
        wall.append("")
        wall.append("| Package | Version | License | Problem |")
        wall.append("|---|---|---|---|")
        for name, ver, lic, kind in sorted(failures):
            wall.append(f"| {name} | {ver} | {lic or '-'} | {kind} |")
    else:
        wall.append(
            "No package is strong-copyleft and none is missing a licence field."
        )
    wall += [
        "",
        "## Families present",
        "",
        "| Family | Packages |",
        "|---|---|",
    ]
    for expr, n in top:
        wall.append(f"| {expr} | {n} |")
    wall += [
        "",
        "## How this was produced",
        "",
        "`RUST/tools/licence_wall.py`: it reads every `[[package]]` entry in `RUST/Cargo.lock`,",
        "fetches the `license` field for that exact version from the crates.io API (the sparse",
        "index does not carry it), and marks the packages the Windows build links (`cargo",
        "metadata --filter-platform x86_64-pc-windows-msvc`). A package with no licence field,",
        "an unparsable expression, or only strong copyleft fails the wall and makes the script",
        "exit 1.",
        "",
    ]
    open(WALL, "w", encoding="utf-8").write("\n".join(wall))

    print(f"wrote {THIRD_PARTY} and {WALL}")
    print(f"weak copyleft: {len(weak)}  dual-licensed: {len(copyleft_options)}")
    for name, ver, lic in sorted(weak):
        print(f"  WEAK {name} {ver}: {lic}")
    if failures:
        print("FAILURES:")
        for row in sorted(failures):
            print("  ", row)
        return 1
    print("verdict: PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
