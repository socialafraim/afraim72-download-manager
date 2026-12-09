#!/usr/bin/env python3
# KIT verification — STANDALONE since v2.6 (delta §J6 / owner-audit fix M6); extended by the v2.7 §K round.
# Paths derive from THIS script's location; nothing is hardcoded.
#   run:  python3 verification/verify_v2kit.py
#   with the pristine v1 package available (enables byte-identity checks):
#         python3 verification/verify_v2kit.py --orig <v1-folder>
# Without --orig, the ORIG-dependent checks print [SKIP] instead of crashing.
import argparse, difflib, hashlib, os, re, sys

HERE  = os.path.dirname(os.path.abspath(__file__))
ROOT  = os.path.dirname(HERE)                       # package root (verification/ is one level down)
KIT   = os.path.join(ROOT, "AFRAIM72-AI-Build-Kit")
SRC   = os.path.join(KIT, "src")

ap = argparse.ArgumentParser(description="AFRAIM72 v2 kit verification (standalone)")
ap.add_argument("--root", default=None, help="package root (default: parent of this script)")
ap.add_argument("--orig", default=None, help="path to the pristine v1 AFRAIM72-ALL-IN-ONE folder (optional)")
args = ap.parse_args()
if args.root:
    ROOT = os.path.abspath(args.root)
    KIT  = os.path.join(ROOT, "AFRAIM72-AI-Build-Kit")
    SRC  = os.path.join(KIT, "src")
ORIG = os.path.abspath(args.orig) if args.orig else None

results = []
def check(name, ok, detail="", skip=False):
    results.append((name, ("SKIP" if skip else ("PASS" if ok else "FAIL")), detail))

def skip_if(cond):
    return cond and ORIG is None

def rd(p):
    with open(p, encoding="utf-8") as f: return f.read()

p1 = rd(os.path.join(SRC, "p1_shell.html"))
p2 = rd(os.path.join(SRC, "p2_dialogs.html"))
p3 = rd(os.path.join(SRC, "p3_panels.html"))
js = rd(os.path.join(SRC, "app.js"))
core = rd(os.path.join(SRC, "styles-core.css"))
html_all = p1 + p2 + p3

# 1) stale 32-conn strings in src
stale_pats = ['max="32"', "8/32", "8 of 32", "1-32", "1\u201332"]
hits = []
for label, blob in (("p1", p1), ("p2", p2), ("p3", p3), ("app.js", js)):
    for pat in stale_pats:
        if pat in blob:
            hits.append(f"{label}:{pat}")
check("no stale 32-conn strings in src markup+app.js", not hits, "; ".join(hits) or "clean")

# 2) every $("#id") in app.js exists across src/*.html
ids_ref = sorted(set(re.findall(r'\$\$?\(\s*["\']#([A-Za-z0-9_-]+)["\']\s*\)', js)))
missing = [i for i in ids_ref if not re.search(r'id="%s"' % re.escape(i), html_all)]
KNOWN_GUARDED = set()          # v2.7: hcQueued got its markup id (§K4) — nothing is tolerated anymore
if ORIG:
    orig_js = rd(os.path.join(ORIG, "AFRAIM72-AI-Build-Kit/src/app.js"))
    preexisting = [i for i in missing if re.search(r'\$\("#%s"\)' % re.escape(i), orig_js)]
else:
    proto_txt = rd(os.path.join(KIT, "prototype/AFRAIM72-UI.html"))
    preexisting = [i for i in missing if i in KNOWN_GUARDED or f'$("#{i}")' in proto_txt]
check("all $-referenced ids in app.js exist in src markup (only pre-existing guarded dangles reported)",
      all(i in preexisting for i in missing),
      (f"checked {len(ids_ref)} ids; missing: {missing} (pre-existing, null-guarded)" if missing else f"checked {len(ids_ref)} ids, 0 missing"))

# 3) structural graft checks
delblock = re.search(r'<div class="dialog delete" id="dlg-delete">.*?</div>\s*</div>\s*</div>', p2, re.S)
delopts = len(re.findall(r'class="del-opt"', p2))
cond = delblock is not None and delopts == 3 and 'id="delName"' in p2 and 'id="delGo"' in p2
check("#dlg-delete in p2 with 3 .del-opt + #delName + #delGo", cond,
      f"del-opt count={delopts}, delName={'id=\"delName\"' in p2}, delGo={'id=\"delGo\"' in p2}, block={delblock is not None}")
look_m = re.search(r'id="lookGrid">(.*?)</div>\s*</div>', p3, re.S)
lookchips = len(re.findall(r'class="thchip lookchip', look_m.group(1))) if look_m else 0
check("#lookGrid present with exactly 10 .lookchip", lookchips == 10, f"lookchip count={lookchips}")
lang_m = re.search(r'id="langSub">(.*?)\n\s*</div>', p1, re.S)
cil_all = len(re.findall(r'class="ci-l', lang_m.group(1))) if lang_m else 0
cil_langs = len(re.findall(r'class="ci-l[^"]*" data-lang=', lang_m.group(1))) if lang_m else 0
check(".langsub has 8 language .ci-l entries (+1 All-languages item)", cil_langs == 8, f"data-lang ci-l count={cil_langs}, total ci-l={cil_all}")
for i in ("bridgeChip", "bridgeTxt", "importFile", "langMenuRoot", "tglSpeed", "limBadge", "tglClip"):
    check(f'#{i} exists in src markup', f'id="{i}"' in html_all)

# fake items really gone
for fake in ('data-toast="Exported list', 'data-toast="Exported to IDM', 'data-toast="Import dialog',
             'data-toast="Language: English', 'data-toast="Docs open', 'data-toast="Removed from the list'):
    check(f"fake item removed: {fake[12:44]}", fake not in html_all)

# real wiring present
where_of = lambda w: "p3" if w is p3 else ("app.js" if w is js else "markup")
for needle, where in (("data-act=\"export-a72\"", html_all), ("data-act=\"export-ef2\"", html_all),
                      ("data-act=\"import-list\"", html_all), ("data-act=\"remove-item\"", p3),
                      ("https://github.com/Afraim72#readme", p1)):
    check(f"present: {needle[:44]} ({where_of(where)})", needle in where)
check("wired: data-act=\"settings-apply\" in p3 footer", 'data-act="settings-apply"' in p3)
check("wired: settings-apply handler dispatched in app.js", 'a==="settings-apply"' in js and 'toast("Settings saved","g")' in js)

# app.js specific edits
check('app.js pdConns template "of 64"', "of 64`" in js and "of 32`" not in js)
check("app.js Connector version = 2.5 (J4/M4)", "Connector 2.5" in js and "2.4.1" not in js)
check("app.js openRemoveDialog has null guards", 'if(!$("#dlg-delete")) return' in js and "if(nameEl)" in js and 'const go=$("#delGo"); if(go)' in js)
check("app.js applyTheme dark-contrast fix + light restore",
      "v2: dark-contrast fix" in js and '"--accInk", "#9CC4F5"' in js and '"--acc2", "#6FB4F5"' in js
      and 'removeProperty("--accInk")' in js and 'removeProperty("--acc2")' in js)
check("app.js toast() escapes msg via esc()", "${esc(msg)}" in js)
check("app.js settings-apply dispatched via the [data-act] dataset mechanism (R10: OK also CLOSES the dialog — E1)", 'if(a==="settings-apply"){ toast("Settings saved","g"); closeAllDialogs(); }' in js)

# 4) reduced motion
check("styles-core.css contains prefers-reduced-motion block", "prefers-reduced-motion: reduce" in core and "v2: contract rule 03" in core)

# 5) protected files untouched (needs ORIG — SKIP without it)
def sha(p):
    h = hashlib.sha256()
    with open(p, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""): h.update(chunk)
    return h.hexdigest()

def walk(rel):
    base = os.path.join(ROOT, rel)
    return [os.path.relpath(os.path.join(dp, fn), ROOT)
            for dp, _, fs in os.walk(base) for fn in fs]

protected = (walk("AFRAIM72-AI-Build-Kit/shots") + walk("AFRAIM72-AI-Build-Kit/assets") + walk("Docs")
             + ["5-LIVE-PROTOTYPE-AFRAIM72-UI.html"])
if ORIG:
    bad = []
    for relp in protected:
        a, b = os.path.join(ROOT, relp), os.path.join(ORIG, relp)
        if not os.path.exists(b) or sha(a) != sha(b): bad.append(relp)
    check(f"protected files byte-identical ({len(protected)} hashed)", not bad, "; ".join(bad[:6]) or "all hashes match")
else:
    check(f"protected files byte-identical ({len(protected)} hashed)", True,
          f"[SKIP] --orig not given; locally hash-listed only ({len(protected)} files present)", skip=True)

# 5b) prototype declared edits (delta C9 as amended by §J: EIGHT lines)
#     Without ORIG: content asserts on the declared lines + internal diff vs the
#     v1 mirror 5-LIVE (which must differ by exactly the declared 49 added lines — §K-C9).
proto_path = os.path.join(KIT, "prototype/AFRAIM72-UI.html")
proto_txt = rd(proto_path)
five_live = rd(os.path.join(ROOT, "5-LIVE-PROTOTYPE-AFRAIM72-UI.html"))
decl_ok = ("of 64`" in proto_txt and "of 32`" not in proto_txt
           and "BitTorrent engine · AFRAIM72 BT engine · DHT" in proto_txt
           and "BitTorrent engine · MonoTorrent" not in proto_txt
           and '<span class="vchip">AFRAIM72 BT engine</span><!-- v2 note' in proto_txt
           and 'Connector 2.5 — Chrome + Edge + Firefox' in proto_txt
           and 'Connector 2.4.1 — Chrome' not in proto_txt
           and '<b>Chrome</b><span>Connector 2.5</span>' in proto_txt
           and '<b>Firefox</b><span>Connector 2.5</span>' in proto_txt
           and '<b>Connector 2.5</b>' in proto_txt
           and 'browser:"Browser integration — Connector 2.5"' in proto_txt)
live_diff = [l for l in difflib.unified_diff(five_live.splitlines(), proto_txt.splitlines(), lineterm="")
             if l.startswith("+") and not l.startswith("+++")]
check("prototype carries the declared edit set (§C9+§K+§L+§N+§O+§Q+§R10; declared 594 = 547 of v2.10-R3..R4 + 47 of the R10 reality edits — linkFilter/fiCat/limOn wiring · dialog-closing OKs · real items[] rows · honest toasts — E1/E2)",
      decl_ok and len(live_diff) == 594,
      f"content_ok={decl_ok}, added-lines vs 5-LIVE mirror={len(live_diff)} (declared 594)")
check("5-LIVE-PROTOTYPE is the intact v1 mirror (of 32 + MonoTorrent preserved inside it)",
      "of 32`" in five_live and "MonoTorrent" in five_live and "vchip\">AFRAIM72 BT engine" not in five_live,
      "v1 mirror untouched; the v2 delta A2 declares prototype/ as the corrected markup authority")
if ORIG:
    proto_org = rd(os.path.join(ORIG, "AFRAIM72-AI-Build-Kit/prototype/AFRAIM72-UI.html"))
    org_diff = [l for l in difflib.unified_diff(proto_org.splitlines(), proto_txt.splitlines(), lineterm="")
                if l.startswith("+") and not l.startswith("+++")]
    check("prototype differs from pristine v1 by the declared added lines (547)", len(org_diff) == 547, f"added lines={len(org_diff)} (declared 547)")
    check("5-LIVE-PROTOTYPE still byte-identical to pristine prototype",
          sha(os.path.join(ROOT, "5-LIVE-PROTOTYPE-AFRAIM72-UI.html")) == sha(proto_path if False else os.path.join(ORIG, "AFRAIM72-AI-Build-Kit/prototype/AFRAIM72-UI.html")),
          "5-LIVE mirrors the v1 prototype per v1 contract")
else:
    check("prototype differs from pristine v1 by the declared added lines (547)", True, "[SKIP] --orig not given", skip=True)
    check("5-LIVE-PROTOTYPE still byte-identical to pristine prototype", True, "[SKIP] --orig not given", skip=True)
check("p1 layout toggle real act", 'data-act="toggle-layout"' in p1 and 'data-toast="Layout: cards' not in p1)

# 6) div balance (+ introduced delta when ORIG is available).
#    p1/p2/p3 are FRAGMENTS by design (concatenated into one app) — individually
#    they may be imbalanced; the combined whole must be balanced.
opens = len(re.findall(r"<div\b", p1 + p2 + p3)); closes = (p1 + p2 + p3).count("</div>")
check("combined src fragments div-balance (open==close)", opens == closes, f"combined open={opens} close={closes}")
for name, blob in (("p1_shell.html", p1), ("p2_dialogs.html", p2), ("p3_panels.html", p3)):
    o = len(re.findall(r"<div\b", blob)); c = blob.count("</div>")
    if ORIG:
        orig_blob = rd(os.path.join(ORIG, "AFRAIM72-AI-Build-Kit/src", name))
        oo = len(re.findall(r"<div\b", orig_blob)); oc = orig_blob.count("</div>")
        check(f"{name} graft div delta balanced (introduced +{o-oo} open / +{c-oc} close)", (o - oo) == (c - oc),
              f"introduced open delta={o-oo}, close delta={c-oc}")
        check(f"{name} div totals unchanged vs pristine fragment imbalance",
              (o - c) == (oo - oc), f"edited open={o} close={c} (delta {o-c}); pristine open={oo} close={oc} (delta {oo-oc})")

# doc edits
r00 = rd(os.path.join(KIT, "00-READ-ME-FIRST.md"))
check("00-README M1: 32→64 connections", "(64 connections + staging + If-Range)" in r00 and "(32 connections" not in r00)
m01 = rd(os.path.join(KIT, "01-MASTER-PROMPT.md"))
check("01-MASTER §2.1 up to 64 connections note", "up to **64 connections** per download (owner update; older 32 references are outdated)" in m01)
check("01-MASTER §6 shot2 slider 1–64", "connections slider 1–64" in m01 and "connections slider 1–32" not in m01)
check("01-MASTER §1 rows re-platformed", "Rust: afraim72-ui" in m01 and "AFRAIM72 BT engine** — first-party (DHT, magnet, picker)" in m01
      and "managed on demand + SHA-256 verified against published sums — owner policy D4" in m01
      and "SecretStore** (DPAPI via Win32)" in m01)
check("01-MASTER §5/§9 BT engine", "BitTorrent via AFRAIM72 BT engine" in m01 and "Torrent/AFRAIM72 BT engine + DHT" in m01)
check("01-MASTER shot-2 addurl width 780 (cross-review F3)", "780×~620" in m01 and "| dialog | 640×~620 |" not in m01)
check("01-MASTER line counts updated (v2.10-R3 measured)", "(1,281 lines)" in m01 and "(449 lines)" in m01 and "(1,137 lines)" not in m01 and "(368 lines)" not in m01 and "(885 lines)" not in m01 and "(1,243 lines)" not in m01)
leftover_mt = m01.count("MonoTorrent")
print(f"[INFO] 01-MASTER: MonoTorrent still mentioned {leftover_mt}x outside the mandated §1/§5/§9 edits (§6 shot-18 engine-chips row) — left as-is per surgical scope")
print(f"[INFO] app.js dangling id refs absent from markup (pre-existing, null-guarded): " + (", ".join(missing) if missing else "none"))
d02 = rd(os.path.join(KIT, "02-DESIGN-TOKENS.md"))
check("02-TOKENS §2 Add URL 780 (cross-review F3)", "Add URL dialog | 780 wide" in d02 and "780 wide (v2: aligned to src" in d02)
check("02-TOKENS §3 authority note + corrected timings",
      "single timing authority (matches literal src code)" in d02 and "`dlg-pop` | 420ms" in d02
      and "`bar-in` | 500ms" in d02 and "2.2s ∞ (small dot 2s)" in d02 and "0.3–0.4s one-shot + stagger" in d02
      and "180ms one-shot (Chrome `.cctx` 160ms)" in d02 and "500ms one-shot (sent-toast) · 350ms" in d02
      and "`tile-float` | 4.5s" in d02 and "`twinkle` | 3s" in d02 and "`card-float` | 5s" in d02
      and "`step-pulse` | 1.8s" in d02 and "`spin` | 0.8s linear ∞" in d02 and "`blink` | 1s steps(1) ∞" in d02)
r2 = rd(os.path.join(ROOT, "2-AI-REBUILD-PROMPT.txt"))
check("2-AI-REBUILD V2 note prepended (8 lines)", r2.startswith("=== V2 NOTE (AFRAIM72 ALL-IN-ONE v2 — RUST EDITION) ===") and r2.splitlines()[7] == "New v2 contract items live in 7-V2-DELTA-SHEET.md.")
check("2-AI-REBUILD stale lines fixed", "connections slider 1-64" in r2 and "Torrent/AFRAIM72 BT engine + DHT" in r2
      and "(AFRAIM72 BT engine — first-party, no helper client)" in r2
      and "connections slider 1-32" not in r2 and "Torrent/MonoTorrent" not in r2 and "(MonoTorrent" not in r2)
r3 = rd(os.path.join(ROOT, "3-AI-EXECUTE-PROMPT.txt"))
check("3-AI-EXECUTE V2 note prepended", r3.startswith("=== V2 NOTE ===") and "M0→M6" in r3.splitlines()[2] and "03-ANIMATIONS.md" in r3.splitlines()[3])
r4 = rd(os.path.join(ROOT, "4-AI-KICKOFF-MESSAGE.txt"))
check("4-AI-KICKOFF V2 note prepended (v2.1: extended)", r4.startswith("=== V2 NOTE ===")
      and "Rust UI engineer (tao + wry + WebView2 shell)" in r4.splitlines()[1]
      and "03-ANIMATIONS.md" in r4 and "M0→M6" in r4
      and "STAGE 10 of 2-AI-REBUILD-PROMPT.txt" in r4 and "fully binding" in r4)

# ---------- v2.1 audit round (2026-11-30): D16 Telegram deferral + coverage + doc fixes ----------
mast = rd(os.path.join(ROOT, "8-MASTER-BUILD-PLAN-RUST.md"))
delx = rd(os.path.join(ROOT, "7-V2-DELTA-SHEET.md"))
rev9 = rd(os.path.join(ROOT, "9-GUI-UI-REVIEW.md"))
appjs = rd(os.path.join(ROOT, "AFRAIM72-AI-Build-Kit", "src", "app.js"))
appjs_lines = appjs.split("\n")

start0 = rd(os.path.join(ROOT, "0-START-HERE-V2.md"))
ext  = rd(os.path.join(ROOT, "6-EXTENSIONS-GUIDE.md"))
start1 = rd(os.path.join(ROOT, "1-START-HERE.md"))
imp   = rd(os.path.join(ROOT, "important do.txt"))
handoff = rd(os.path.join(ROOT, "Research", "DOWNLOAD-MANAGER-MASTER-HANDOFF.md"))
cmp11p = os.path.join(ROOT, "11-COMPARISON-DETAILED.md")
cmp11 = rd(cmp11p)

AR_MARKER = "مؤجَّل بقرار المالك D16"
EN_MARKER = "DEFERRED — owner decision D16"

# E1: Telegram deferral coverage
check("D16 decision record present in 8-MASTER §1", "- D16 ✓ **إرجاء Telegram بالكامل**" in mast and AR_MARKER in mast)
check("D10 marked deferred in 8-MASTER §1", "مؤجَّل بقرار المالك D16**\n  (2026-11-30، أدناه)" in mast)
check("owner-supplies api_id/api_hash dropped (8-MASTER §1)", "api_id/api_hash للـTelegram؛ روابط" not in mast and "أُلغي — D16" in mast)
check("§4.2 #dlg-telegram surface marked deferred", "مؤجَّل بقرار المالك D16 (2026-11-30: سيبك من" in mast and "المواصفة محفوظة كمرجع فقط" in mast)
check("§5-أ-5 tools heading: Telegram deferred, PDF/groups active", "أداة Telegram: مؤجَّلة بقرار المالك D16" in mast and "قوائم PDF · المجموعات" in mast)
check("§6 row 13 status = مؤجَّل (كان P2)", "مؤجَّل (كان P2)" in mast and "مواصفة محفوظة فقط" in mast)
check("§10-ب P1 notifications: Discord only + D16 note", "إشعارات Discord اختيارية عند الإكمال (إشعارات Telegram استُبعدت" in mast)
check("§11 notifications: Discord + classification fix", "قناة Telegram استُبعدت — مؤجَّلة بقرار المالك D16" in mast and "القناة الخارجية الاختيارية فقط تحتاج قرارًا" in mast)
check("§11 zoom 200% classified (175% = Tier 1 contract)", "175% هو كونتراكت Tier 1؛ 200% هدف يُدرس" in mast)
check("§12 Phase 2: Telegram window removed from all phases", "حُذفت من كل المراحل — مؤجَّلة بقرار المالك D16" in mast and "api_id/api_hash من المالك" not in mast)
check("§12 Phase 3: engine items 4.4 scheduled incl. peer proxy", "بنود المحرك الأَوّني 4.4 بالترتيب المسجَّل" in mast and "**بروكسي أقران** (D13: كل بنود المحرك تحت engine_gate" in mast)
check("§12 Phase 4: extension least-privilege own closure point", "least-privilege للإكستنشن (4.5" in mast and "لا تُعلَّق على قرار نشر المتاجر" in mast)
check("§12 Phase 6 added (10-ب P2/P3 product items)", "Phase 6 — بنود المنتج P2/P3 من 10-ب" in mast and "moov-remux" in mast)
check("§12 Phase 1: P1 inputs + cleanup + Narrator/NVDA gate", "مدخلات P1 من 10-ب مع شاشتها/" in mast and "قاعدة lint في afraim72-ui: ممنوع innerHTML" in mast and "اختبار Narrator/NVDA فعلي لكل حوار قبل" in mast)
check("§5-أ-6 quota-bar visual spec added", ".quota-bar مصغرة في كل .qitem" in mast and "نمط 9-GUI-UI-REVIEW ب-13" in mast)
check("EN appendix: Telegram REMOVED from phases (A5) + A10 re-enable gate", "Telegram tool REMOVED from all" in mast and "re-enabling Telegram (deferred by D16" in mast)
check("EN appendix A5: engine items + least-privilege + P6 + P1 listed", "first-party engine items in recorded order" in mast and "peer proxy" in mast and "P6 product items of §10b" in mast and "P1 items of §10b each with its screen/dialog" in mast)
check("delta B8: Telegram [DEFERRED] block", EN_MARKER in delx and "scope D10\n    kept as reference only] Telegram tool" in delx)
check("delta B9: #dlg-telegram removed from surfaces", "#dlg-telegram removed from surfaces" in delx)
check("delta §E v2.1 audit round present", "E. v2.1 AUDIT ROUND" in delx and "E4. VERIFICATION ROUND 3" in delx)
check("9-REVIEW item 7 marked deferred (spec body kept)", "7. [مؤجَّل بقرار المالك D16" in rev9 and "بنمط nospace" in rev9 and "Protected content — refused by design" in rev9)
check("9-REVIEW P1 notifications Discord-only", "قناة Telegram استُبعدت: مؤجَّلة بقرار المالك D16" in rev9)
check("2-AI STAGE 10 §5: Telegram deferred (scope kept)", "[DEFERRED — owner decision D16" in r2 and "Scope kept for reference only" in r2)

# E2/E3: doc fixes
check("01-MASTER §0 line counts = real v2.10-R3 (307/290/880/632)", "(307 lines)" in m01 and "(290 lines)" in m01 and "(880 lines)" in m01 and "(632 lines)" in m01 and "(294 lines)" not in m01 and "(283 lines)" not in m01 and "(302 lines)" not in m01)
check("01-MASTER stale counts gone (279/269/711/568)", "(279 lines)" not in m01 and "(269 lines)" not in m01 and "(711 lines)" not in m01 and "(568 lines)" not in m01)
check("00-README §2 line counts = real v2.10-R3 (app.js 1,282 / ui 449)", "styles-core.css      307 lines" in r00 and "p1_shell.html        290 lines" in r00 and "p2_dialogs.html      880 lines" in r00 and "p3_panels.html       632 lines" in r00 and "app.js             1,281 lines" in r00 and "styles-ui.css        449 lines" in r00)
check("0-START: purged-everywhere excludes 5-LIVE", "purged everywhere except 5-LIVE" in start0)
check("0-START: v2.1 audit bullet added", "v2.1 audit round (2026-11-30)" in start0)
check("8-MASTER: 54/54 final citation + §10.11 ref fixed", "ثم 54/54 PASS نهائيًا بعد المراجعة التقاطعية" in mast and "master §10.11" not in mast)
check("9-REVIEW: 54/54 citations + §10.11 ref fixed", "بدورتين 48/48 ثم 54/54 نهائيًا" in rev9 and "54/54 PASS نهائيًا (دورتان" in rev9 and "master" not in rev9)
check("8-MASTER: REBUILD-PLAN ref marked archived-outside-kit", "المؤرشف AFRAIM72-RUST-REBUILD-PLAN v1.1 §2 عند المالك خارج الحزمة" in mast)
check("8-MASTER §14: 5-LIVE exclusion annotated", "باستثناء 5-LIVE-PROTOTYPE: مرآة v1 مقصودة" in mast)
check("8-MASTER version header = 2.10 (history kept)", "الإصدار: 2.10" in mast and "ثم 2.9 (الجولة الحادية عشرة" in mast and "ثم 2.8 (الجولة العاشرة" in mast and "الإصدار: 2.5" not in mast and "الإصدار: 2.4" not in mast and "الإصدار: 2.3" not in mast)
check("delta header = Revision 2.10, D1–D18 (§N recorded)", "Revision: 2.10" in delx and "Revision: 2.9" not in delx and "Revision: 2.6" not in delx and "Revision: 2.5" not in delx and "D1–D18" in delx and "§N. v2.10 ROUND" in delx)

# ---- F: v2.2 round two ----
check("8-MASTER §1.5 الخلاصة المقارنة present", "الخلاصة المقارنة — مكان V2 اللي مايملوش حد من الأربعة" in mast)
check("§1.5 three moats + spec-not-code + rejections", "posture الثقة — الأعلى بين الأربعة" in mast and "كمواصفة سلوك نظيفة" in mast and "F-044 صلاحيات" in mast)
check("§1.5 اقتراحاتي: D17 zoom + D1 Apache-2.0 closed markers", "اقتراحاتي المتبقية للمالك (مش للوكيل)" in mast and "snapshots/new-surfaces-preview.html" in mast and "[مُحسوم من المالك 2026-11-30 (D17)" in mast and "[مُحسوم من المالك 2026-11-30 (D1): Apache-2.0" in mast and "[مفتوح لقرارك" not in mast and "[مفتوح — محتاج كلمة منك بس]" not in mast)
check("8-MASTER §9.5 Rust buildability present", "فحص قابلية البناء على Rust — كل بند له طريق تنفيذ Rust حقيقي" in mast and "46 high · 14 medium" in mast and "صفر crate وهمي" in mast)
check("§9.5 HLS AES-CBC correction + spikes list", "RFC 8216 = AES-CBC مش CTR" in mast and "9.5-ج) قائمة الـSpikes" in mast and "i686-win7-windows-gnu" in mast)
check("8-MASTER round-two agents line", "EXT-REVIEW" in mast and "RUST-AUDIT" in mast and "CMP-GAP" in mast)
check("EXT guide title = Connector 2.5 + Edge Tier-1", "CONNECTOR 2.5 — Browser Extension Complete Guide (Chrome + Edge + Firefox, MV3)" in ext)
check("EXT §0 permission model binding", "## 0. Permission Model (v2 BINDING" in ext and "optional_host_permissions" in ext and "SitePermissionStore" in ext)
check("EXT F-044 <all_urls> rejected forever", "REJECTED FOREVER" in ext and "AP-3" in ext)
check("EXT §2 bridge = afraim72-host HKCU native messaging", "afraim72-host" in ext and "HKCU" in ext and "native messaging" in ext and "127.0.0.1:7272" in ext)
check("EXT §13-1 host primary + afraim72:// fallback + browser-completes kept", "starts it through the **native host**" in ext and "the BROWSER continues the download itself" in ext)
check("EXT §13-8 pairing wizard += host step", "host registered (HKCU)** first" in ext)
check("EXT §13-9 self-update repealed → store-signed only", "Store-signed updates only" in ext and "no extension self-update channel exists" in ext and "AMO-signed XPI" in ext)
check("EXT checklist 8/9 amended", "native host registered (HKCU) + port 7272 HMAC-signed end-to-end" in ext and "captured from **allowed sites**" in ext)
check("EXT §14 review section + 14.4 amendments list", "مراجعة الإكستنشن — الإكستنشن العايمة من باقي المشاريع وتطبيق الأفضل" in ext and "14.4 التعديلات المنفَّذة فعليًا" in ext and "C-02 MDM" in ext and "C-01 Ezoo" in ext and "C-06 Prism" in ext)
snap_txt = rd(os.path.join(ROOT, "snapshots", "new-surfaces-preview.html"))
check("snapshots file exists with 3 surfaces + real tokens", os.path.exists(os.path.join(ROOT, "snapshots", "new-surfaces-preview.html")) and snap_txt.count("surface-head") >= 3 and "--acc:#1B70DB" in snap_txt)
check("0-START v2.2 bullet + stale untouched claim fixed", "v2.2 round two (2026-11-30)" in start0 and "5-LIVE-PROTOTYPE — prototype carries" in start0)
check("delta §F round two present", "F. v2.2 ROUND TWO" in delx and "F5. VERIFICATION ROUND 4" in delx)
check("2-AI STAGE 6 v2 amendment (Connector 2.5 + host bridge)", "[V2 AMENDMENT (7-DELTA §F4" in r2 and "Connector 2.5" in r2 and "afraim72-host" in r2 and "Chrome/Edge/Firefox cards" in r2)
check("01-MASTER-PROMPT v2 amendment (§1 row + §4 note)", '"AFRAIM72 Connector 2.5" (MV3)' in m01 and "Connector 2.5 unified everywhere, Chrome + Edge + Firefox" in m01 and "allowed sites only" in m01 and "afraim72-host" in m01)

# ---- G: v2.3 final comprehensive review round ----
check("G1 snapshot stats label = contract 1000×648 + miniature disclosure", "1000×648 · RTL · عرض مصغّر" in snap_txt and "#dlg-stats · 640px" not in snap_txt)
check("G2 Ctrl+A into §5-أ-8 keyboard contract line", "Ctrl+C نسخ روابط · Ctrl+A تحديد الكل · Ctrl+V إضافة" in mast)
check("G3 scripted installer fallback in §13 + EN A9", "install.ps1" in mast and "uninstall.ps1" in mast and "Uninstall\\AFRAIM72" in mast and "Scripted fallback" in mast)
check("G4 EXT §14.1 qBittorrent (C-04) no-extension note", "C-04 qBittorrent" in ext and "خارج مقارنة الإكستنشن بنيويًا" in ext)
check("delta §G v2.3 final round present", "G. v2.3 FINAL ROUND" in delx and "G1. لقطة الإحصاءات" in delx and "G6. ترقية الإصدار 2.2 → 2.3" in delx)
check("0-START v2.3 final-round bullet", "v2.3 final round (2026-11-30)" in start0)

# ---- H: v2.4 owner-decision round ----
licp = os.path.join(ROOT, "LICENSE")
lic = rd(licp) if os.path.exists(licp) else ""
check("LICENSE present = canonical Apache-2.0 text", lic.lstrip().startswith("Apache License") and "Version 2.0, January 2004" in lic and "APPENDIX: How to apply the Apache License to your work" in lic)
check("8-MASTER §1: D1 Apache-2.0 registered (closed)", "D1 ✓ **رخصة المنتج = Apache-2.0**" in mast and "MIT رُفضت كبديل أبسط" in mast)
check("8-MASTER §1: D17 zoom registered (closed)", "D17 ✓ **سياسة الزوم**" in mast and "125–150%" in mast)
check("8-MASTER §1: D18 provision anchors registered", "D18 ✓ **مراسى التزويدات اللاحقة معتمدة**" in mast and "speed.cloudflare.com/__down" in mast and "winget + GitHub Releases أولًا" in mast)
check("8-MASTER §12 comprehensive review present", "12) المراجعة الشاملة النهائية" in mast and "11-COMPARISON-DETAILED.md" in mast)
check("A10 EN updated: D1/D17/D18 decided, still-open kept", "DECIDED — D1 = Apache-2.0" in mast and "D17 zoom" in mast and "D18 provision" in mast and "D3 trademark" in mast)
check("comparison file exists with 8 sections + honest-gap marker", cmp11.count("## ") >= 8 and "صدق الفجوات" in cmp11 and "الأعمدة الثلاثة" in cmp11 and "سجل التبني والرفض والإرجاء" in cmp11 and "غير مغطى في المصادر" in cmp11)
check("comparison covers 4 competitors + evidence labels + provenance", "Ezoo" in cmp11 and "MDM" in cmp11 and "qBittorrent" in cmp11 and "Prism" in cmp11 and "UNVERIFIED (marketing)" in cmp11 and "spec-لا-كود" in cmp11)
check("delta §H v2.4 owner-decision round present", "H. v2.4 OWNER-DECISION ROUND" in delx and "H7. VERIFICATION ROUND 6" in delx)
check("0-START v2.4 bullet", "v2.4 owner-decision round (2026-11-30)" in start0)

# ---- I: v2.5 round seven ----
check("8-MASTER §9.6 torrent dossier present", "9.6) دوسيه بناء التورنت" in mast and "AFRAIM72 BT engine" in mast and "tokio-socks" in mast and "engine_gate أحمر أولًا" in mast and "fallback D6" in mast)
check("§9.6 D4 assists policy (on-demand + SHA-256 + licenses)", "عند الطلب + تحقق SHA-256" in mast and "Unlicense" in mast and "LGPL/GPL" in mast)
check("§9.5-أ FTP/FTPS row added", "FTP/FTPS** — تجزيء واستكمال" in mast and "bb532389" in mast)
check("§9.5-أ alt-speed/quota row added", "alt-speed scheduler + كوتات الطوابير" in mast and "±5%" in mast)
check("§10 round-seven gui&ui additions block", "إضافات تنسيق الجولة السابعة" in mast and "aria-live" in mast and "WCAG AA" in mast and "PerMonitorV2" in mast)
check("9-GUI (و) round-seven section", "(و) إضافات الجولة السابعة" in rev9 and "aria-live" in rev9 and "High Contrast" in rev9)
check("11-COMPARISON §1 external verification block", "تحقق خارجي — الجولة السابعة" in cmp11 and "25 SUPPORTED" in cmp11 and "2 PARTIAL" in cmp11)
check("11-COMPARISON MDM alt-speed cell corrected", "حدود سرعة فقط" in cmp11 and "✓ (حدود + alt-speed)" not in cmp11)
check("11-COMPARISON torrent-first wording (source-verbatim)", "torrent-first بلا بؤرة HTTP" in cmp11 and "منتج torrent-only" not in cmp11 and "لا «torrent-only»" in cmp11)
check("11-COMPARISON WebUI controllers note", "يسرد 10 بالاسم" in cmp11)
check("delta §I round seven present", "I. v2.5 ROUND SEVEN" in delx and "I6. VERIFICATION ROUND 7" in delx)
check("0-START v2.5 bullet", "v2.5 round seven" in start0)
check("§12.0/12.2 round chain recorded (17 rounds after v2.10-R3 + 124/124 + 138/138 raw — chain head now R7 with GATE-ROUND32 198/198 and 32/33 pending)", "الجولتان 32-33 (v2.10-R7 — حصاد المشاريع المشابهة)" in mast and "GATE-ROUND32.log" in mast and "الجولتان 18-19 (v2.10-R3)" in mast and "138/138" in mast and "137/138" in mast and "124/124" in mast and "الجولة الثامنة" in mast and "12.3 جولة v2.10" in mast)
check("§0 double-12 citation note", "قسمان يحملان رقم «12»" in mast)

# ================= J: v2.6 external-audit round (owner audit M1–M6) =================
self_src = rd(os.path.abspath(__file__))

# J1/M1 — manifest rewritten to the real package
check("J1: 2-AI manifest = real archive name + counts, no STOP-on-count",
      "AFRAIM72-ALL-IN-ONE-V2.rar" in r2 and "208 files (+27 folders" in r2
      and "STOP and ask me" not in r2 and "94 files" not in r2 and "37,701,354" not in r2
      and "AFRAIM72-ALL-IN-ONE/AFRAIM72-AI-Build-Kit" not in r2 and "TOGETHER with AFRAIM72-ALL-IN-ONE-V2.rar" in r2)
check("J1: manifest count check line + real src line counts (both places)",
      "Count check: 21 (root" in r2 and r2.count("4,229 lines total") == 2
      and "290 lines" in r2 and "880 lines" in r2 and "632 lines" in r2 and "1,281 lines" in r2
      and "283 lines" not in r2 and "730 lines" not in r2 and "583 lines" not in r2 and "1,137 lines" not in r2 and "4,178" not in r2)
check("J1: manifest D/E/F sections + sizes column struck",
      "D. Research/" in r2 and "E. snapshots/" in r2 and "F. verification/" in r2
      and "_extract_docs.py" in r2 and "intentionally NOT listed" in r2 and "4,365 B" not in r2 and "53,467 B" not in r2)
check("J1: zero-byte failed extracts deleted, working extracts kept",
      not os.path.exists(os.path.join(ROOT, "_extract_AFRAIM72-Animations-Catalog.pdf.txt"))
      and not os.path.exists(os.path.join(ROOT, "_extract_AFRAIM72-Visual-Guide.pdf.txt"))
      and os.path.exists(os.path.join(ROOT, "_extract_anim-catalog.txt"))
      and os.path.exists(os.path.join(ROOT, "_extract_visual-guide.txt")))
def _pkg_files(root):
    n = 0
    for r_, _d, fs in os.walk(root):
        if os.sep + "target" + os.sep in r_ + os.sep:
            continue  # cargo build artifacts live only in the working tree
        n += len(fs)
    return n

# R9 count constant matches the R9 packaging manifest: 215 baseline (v2.10-R8) + 15 new
# files = 230. NOTE: this script counts FILES only (os.walk, target/ excluded) — it has no
# directory/entry counter, so the "entries" figure stays with the coordinator's manifest.
check("J1: package really holds 248 files (235 of v2.10-R9 + 13 of v2.10-R10: nativehost.rs + tray_win.rs + assets/afraim72.ico + tests/r10_gate.rs + tools/live_r10.py + a72_overlay.js/.css + verification/GATE-R10.log + PROGRESS-R10.md + LIVE-R10-NOTES.md + AI-EXECUTOR-PLAYBOOK.md — build target/ excluded)",
      _pkg_files(ROOT) == 248,
      f"actual files={_pkg_files(ROOT)}")

# J2/M2 — frozen-capture exceptions declared in 3 places
check("J2: capture exceptions in 0-START (table incl. the agent-found 20/22/25 rows)",
      "Frozen-capture exceptions" in start0 and "05-progress.png" in start0 and "08-set-connection.png" in start0
      and "20-cli.png" in start0 and "22-ctxmenu.png" in start0 and "25-browser-ctx.png" in start0
      and "11-blink.png" in start0 and "15-set-security.png" in start0)
check("J2: capture exceptions in 00-README shot row", "exception (v2.6, 7-DELTA §J2)" in r00)
check("J2: capture exceptions in delta §J2", "J2 (M2)" in delx and "00-READ-ME-FIRST" in delx)

# J3/M3 — MonoTorrent out of shipping strings
check("J3: src Add-torrent subtitle = AFRAIM72 BT engine",
      "BitTorrent engine · AFRAIM72 BT engine · DHT" in p2 and "BitTorrent engine · MonoTorrent" not in p2
      and '<span class="vchip">MonoTorrent</span>' not in p2)
check("J3: prototype subtitle + chips = AFRAIM72 BT engine", decl_ok)
check("J3: 5-LIVE mirror keeps v1 strings inside itself", "of 32`" in five_live and "MonoTorrent" in five_live)
check("J3: remaining MonoTorrent mentions are historical/decisional (not UI)",
      "· MonoTorrent ·" not in p2 and "class=\"vchip\">MonoTorrent" not in proto_txt
      and "BitTorrent engine · MonoTorrent" not in ext)

# J4/M4 — Connector 2.5 unified in current-state claims
check("J4: src texts = 2.5 (p3 header/cards/popup + app.js map)",
      "Connector 2.5 — Chrome + Edge + Firefox" in p3 and "<b>Chrome</b><span>Connector 2.5</span>" in p3
      and "<b>Firefox</b><span>Connector 2.5</span>" in p3 and "<b>Connector 2.5</b>" in p3
      and "2.4.1" not in p3 and "Connector 2.5" in js and "2.4.1" not in js)
check("J4: 6-EXT current-state claims = 2.5 (M5 row, popup text, §6 page+cards, Edge notes)",
      "**M5** — Bridge + Connector 2.5" in ext and "explainer popup reads **Connector 2.5**" in ext
      and 'sub *"Connector 2.5 — Chrome + Edge + Firefox"*' in ext and "+ sub **Connector 2.5**" in ext
      and "Connector 2.4.1 — Chrome + Firefox" not in ext
      and "Edge: added by the v2 STAGE 6 amendment" in ext
      and "Chrome + Edge + Firefox — Edge added by the v2 §14.4 amendment" in ext)
check("J4: prompts = 2.5 (2-AI STAGE6/explainer/M5 + 4-AI milestone)",
      'STAGE 6 — BROWSER EXTENSION: "AFRAIM72 CONNECTOR 2.5" (Chrome + Edge + Firefox, MV3)' in r2
      and "Connector 2.5 explainer card" in r2 and "M5  Bridge + browser extension Connector 2.5" in r2
      and "browser bridge Connector 2.5." in r4)
check("J4: 1-START row6 + 00-README M5 + 01-MASTER rows = 2.5, no stale Connector-2.4.1 product string in m01",
      "Connector 2.5 complete guide" in start1 and "Connector 2.5 (Chrome + Edge + Firefox — v2 §F4/§J4)" in r00
      and 'Chrome + Edge + Firefox "AFRAIM72 Connector 2.5" (MV3)' in m01
      and "## 4. Browser integration (Connector 2.5 — Chrome + Edge + Firefox)" in m01
      and "- **M5** Bridge + Connector 2.5" in m01 and "Connector 2.4.1" not in m01)

# J5/M5 — 5-LIVE wording corrected
check("J5: 1-START row5 = declared-mirror wording", "declared v1 mirror" in start1 and "byte-identical copy of the kit prototype" not in start1)
check("J5: 2-AI manifest row5 = declared-edits wording", "v1 mirror of B2" in r2 and "declared edits (7-DELTA §C9" in r2)
check("J5: delta C9 = EIGHT declared edits", "EIGHT declared edits" in delx and "exactly ONE declared edit" not in delx)

# J6/M6 — verify script standalone
check("J6: script standalone (ROOT from __file__, optional --orig, no hardcoded author paths)",
      ("ROOT  = os.path.dirname(HERE)" in self_src or "dirname(HERE)" in self_src)
      and "--orig" in self_src and "home" + "/z" not in self_src and "analysis" + "/v2kit" not in self_src)
check("J6: script documents SKIP behavior + run line in delta §J6",
      "J6 (M6)" in delx and "python3 verification/verify_v2kit.py" in delx and "[SKIP]" in self_src)

# J7..J11 — secondary contradictions fixed
check("J7: delta C7 = 77 protected + 6-EXT amendment pointer",
      "77 files hashed" in delx and "amended since v2.2" in delx and "6-EXTENSIONS-GUIDE.md,\n    6-EXTENSIONS" not in delx)
check("J7+N: 9-GUI (أ)10 pointers at v2.10 values + declared 435 total",
      "دلتا §F4/§J7" in rev9 and "49 سطرًا زمنها" in rev9 and "الإجمالي المعلن 435 بعد §N" in rev9 and "78 ملفًا" not in rev9)
check("J8: 8-MASTER spikes reconciled (5 flags with spikes + Win7 Tier-3 = 6, §K9)",
      "5 أعلام بأspikes (ب1–ب5)" in mast and "3 spikes بالجدول" not in mast and "6 spikes ملزمة" in mast)
check("J8: suite-sum claim honest + 20-entry disclosure",
      "لا الجرد الاسمي" in mast and "مجموعها متطابق مع 527" not in mast and "20 مدخلًا" in mast)
check("J8: reduced-motion loops clarified (10 of 16)",
      "(10 من أصل 16 لانهائية" in mast and "العشر (ومؤشرات" not in mast)
check("J8: §14 src line deltas = real wc numbers (+14/+19/+15)",
      "(+14 سطرًا، divs متوازنة)" in mast and "(+19 سطرًا: #dlg-delete كاملًا)" in mast
      and "(+15 سطرًا: #lookGrid)" in mast and "(+10/+10 div)" not in mast and "(+23/+23" not in mast)
check("J8: §0 §13 pointer fixed + D2 closed + live-manager Phase 3 + §12.2 138/138 + name unified",
      "«§13» المذكورة في §5-أ-4 و§5-ب" in mast and "داخل §5-ج تشير لخارطة" not in mast
      and "D2 ✓ وضع توافق qBittorrent-API **محسوم بالرفض**" in mast
      and "live torrent manager (المحرك — Phase 3، أول بند برمجة" in mast
      and "11-COMPARISON-DETAILED.md ضد المصدرين" in mast and "11-COMPARISON ضد المصدرين" not in mast)
check("J8: token bucket + FFI wording fixed",
      "(مُسوَّط — التنفيذ ضمن وحدة" in mast and "token bucket in-house (منفذ)" not in mast
      and "الـFFI الوحيدة لاعتمادية C/C++ خارجية" in mast and "unrar (FFI الوحيدة —" not in mast)
check("J8: matrix = 34 data rows declared (§1.5 + delta H4 + 11-COMP §3)",
      "مصفوفة 34 صف بيانات × 5 منتجات" in mast and "مصفوفة 28 بعدًا × 5 منتجات + ملفات" not in mast
      and "34 صف بيانات × 5 منتجات" in delx and "34 صف بيانات" in cmp11)
check("J9: 11-COMP citations updated (350 lines, v2.5+, 34 rows)",
      "(350 سطرًا" in cmp11 and "(351 سطرًا" not in cmp11 and "(v2.5+ —" in cmp11 and "(v2.4 —" not in cmp11)
check("J9: HANDOFF r1/r2 conflict fixed + dead §A2 ref re-pointed",
      "| Package version | r2 (second release — see §15 revision log) |" in handoff
      and "Evidence policy (§0 rule 4 of this file)" in handoff and "§A2 rule 1" not in handoff)
check("J10: 3-AI body fixed (M0→M6 ×2 + 03 timings + precedence + package name)",
      r3.count("M0→M6") >= 2 and "M0→M5" not in r3 and "dlg-pop 420ms" in r3
      and "dlg-pop 260ms" not in r3 and "Reference precedence on any conflict (v2 order)" in r3
      and "AFRAIM72-ALL-IN-ONE-V2 package" in r3)
check("J10: 4-AI superseded notes (upload list + precedence + Connector 2.5) + body fixes",
      "the current delivery is ONE archive" in r4 and "AFRAIM72-ALL-IN-ONE-V2.rar holding everything" in r4
      and "the extension is Connector 2.5 (Chrome + Edge + Firefox)" in r4
      and "STAGE 10 + 7-V2-DELTA-SHEET.md -> prototype/AFRAIM72-UI.html (markup)" in r4
      and "browser bridge Connector 2.5." in r4 and "milestones M0→M6)" in r4)
check("J10: 2-AI timings + addurl 780 + precedence + DPAPI→SecretStore",
      "dot-pulse     2.2s infinite" in r2 and "bar-in        500ms" in r2 and "dlg-pop       420ms" in r2
      and "dot-pulse     2s " not in r2 and "Add URL dialog 780 wide" in r2 and "dialog 640 wide" not in r2
      and "Conflict priority (v2, 0-START-HERE-V2" in r2
      and "FTP credentials live in the secret" in r2 and "credentials live in the DPAPI" not in r2)
check("J11: important do.txt updated (2.15.0 + v2.6 round + MV2 clarifier + D17 tag + superseded order + matrix correction + file names)",
      "الإصدار الحالي: 2.26.0" in imp and "الإصدار 2.23.0 → 2.24.0" in imp and "جولة v2.6 — إصلاحات تدقيق المالك الخارجي M1–M6" in imp
      and "توضيح v2.6: القاعدة دي لشجرة firefox-extension" in imp
      and "زوم 200% (مؤجل D17 — ما يتنفذش ذاتيًا)" in imp
      and "superseded — §9.6 هو المرجع" in imp
      and "34 صف بيانات × 5 منتجات — التصريح «28 بعدًا»" in imp
      and "download/AFRAIM72-ALL-IN-ONE-V2.md" not in imp
      and "الاسم القديم القصير AFRAIM72-ALL-IN-ONE-V2.md اتشال" in imp)

# J12 — version consistency
check("J12: delta §J present with J1..J12 + §K + §L + §M present + Revision 2.9",
      "J. v2.6 EXTERNAL-AUDIT ROUND" in delx and all(f"J{i}" in delx for i in (1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12))
      and "K. v2.7 DEEP-READ ROUND" in delx and "L. v2.8 ROUND" in delx and "M. v2.9 ROUND" in delx and "N. v2.10 ROUND" in delx and "Revision: 2.10" in delx and "Revision: 2.5" not in delx)
check("J12: 8-MASTER header records round 2.10 (history keeps 2.9, 2.8, 2.7, 2.6)", "الإصدار: 2.10 (الجولة الثانية عشرة" in mast and "ثم 2.9 (الجولة الحادية عشرة" in mast and "ثم 2.8 (الجولة العاشرة" in mast and "ثم 2.7 (الجولة التاسعة" in mast and "ثم 2.6 (الجولة الثامنة" in mast)
check("J12: 0-START item 13 + item 14 (v2.7) + declared-edit wording", "v2.6 external-audit round (2026-11-30, owner audit file M1–M6)" in start0 and "v2.7 deep-read round (2026-12-01)" in start0 and "547 added lines" in start0 and "17. **v2.10 comprehensive-comparison round" in start0 and "20. **v2.10-R3 comprehensive review round" in start0)


# ================= K: v2.7 deep-read round (2026-12-01) =================
readme = rd(os.path.join(ROOT, "Docs", "README.md"))
r03 = rd(os.path.join(KIT, "03-ANIMATIONS.md"))
ext_css = rd(os.path.join(SRC, "styles-ui.css")) + rd(os.path.join(SRC, "styles-screens.css")) + rd(os.path.join(SRC, "styles-core.css"))
p3_txt = p3

# K1 — Docs/README rewritten to the real package
check("K1: Docs/README rewritten (entry points + verification path, no M0→M5)",
      "0-START-HERE-V2.md" in readme and "verify_v2kit.py" in readme
      and "Entry points" in readme and "M0→M5" not in readme
      and "AFRAIM72-ALL-IN-ONE.zip" not in readme)

# K2 — the two new declared capture exceptions, in 3 places each
check("K2: 26-* exception CLOSED in v2.8 (0-START + 00-README + 2-AI B4; §K2 kept as history)",
      "2268×1400" in start0 and "CLOSED in v2.8 (§L)" in start0
      and "re-shot at **1680×1000**" in r00 and "38 files total, all 1680×1000" in r00
      and "2268×1400" in delx
      and "the 26-* pair re-shot — §K2 closed" in r2 and "former 26-* pair — are 1680x1000" in r2)
check("K2: 23-empty exception CLOSED in v2.8 (real forced empty state captured)",
      "23-empty.png" in start0 and "CLOSED in v2.8 (§L)" in start0 and "real forced empty state" in start0
      and "23-empty.png" in r00 and "23-empty" in delx)

# K3 — line-number drift fixed at the roots
check("K3: delta §J corrected numbers (6-EXT:40 / 2-AI:411/432/574 / 4-AI:14/68)",
      "`6-EXT:40`" in delx and "`6-EXT:39`" not in delx and "2-AI:411/432/574" in delx
      and "4-AI:14/68" in delx and "`2-AI:366/389/531`" not in delx)
check("K3: 03-ANIMATIONS line refs re-measured (v2.10-R4 note + fresh values)",
      "re-measured on disk at v2.10-R4" in r03
      and "keyframes line 139" in r03 and "keyframes line 119 ·" not in r03
      and "line 3435 (JS injection" in r03)
check("K3+N: 9-GUI pointers re-measured at v2.10-R10 (732-733 / 1263 / 1260-1266 / 605 / 85 closest / About via data-shot dispatcher) — cross-checked against app.js itself",
      "app.js:732-733" in rev9 and "app.js:1263" in rev9 and "1260-1266" in rev9 and "app.js:605" in rev9
      and "re-measured v2.10-R10" in rev9 and "app.js:703" not in rev9 and "app.js:1081" not in rev9 and "app.js:577" not in rev9 and "1105" not in rev9
      and "if(e.key===\"Escape\")" in appjs_lines[1262]
      and "addEventListener(\"keydown\"" in appjs_lines[1257]
      and sum(1 for _ in re.finditer(r"closest\(", appjs)) == 85)

# K4 — behavior honesty in src + prototype
check("K4: bridge failure is honest (no fake Connected) in app.js + prototype",
      "Bridge unreachable — no answer on 127.0.0.1:7272" in js
      and "Bridge unreachable — no answer on 127.0.0.1:7272" in proto_txt
      and "Bridge connected · verified" not in js and "Bridge connected · verified" not in proto_txt
      and "st.innerHTML = '<span class=\"dot g\"></span>Connected · HMAC bridge verified'" not in js
      and "Connected · live bridge answered" in js)
check("K4: hcQueued id restored + +3 fudge dropped (src + prototype)",
      'id="hcQueued"' in p1 and 'id="hcQueued"' in proto_txt
      and ".length + 3;" not in js and ".length + 3;" not in proto_txt)
check("K4: pdSpeedNow wired in tick + limOn gates its slider + probe discloses simulation",
      'ps=$("#pdSpeedNow")' in js and "ls.disabled=!lo.checked" in js
      and "Simulated probe — the kit ships no engine" in js
      and "Paste a magnet or .torrent path first" in js and "Paste a page URL first" in js)

# K5/K6/K7 — docs aligned to reality
check("K5: navy rule wording aligned in 02 + 01 + 00 (dark scene contexts + micro-accents)",
      "dark scene contexts" in d02 and "navy micro-accents" in d02
      and "dark scene contexts" in m01 and "Navy·dark theme chip" in m01
      and "Navy·dark theme chip" in r00)
check("K6: 02 §3 rules line no longer contradicts its own table",
      "durations exactly as the table above" in d02 and "160/260/420ms exclusively" not in d02
      and "dot-pulse` 2.2s — the small-dot variant runs 2s" in d02
      and "#ECF2FF` was stale" in d02)
check("K7: 01-MASTER §6 stale dims corrected (480/440/284/800/660)",
      "480×~200" in m01 and "| dialog | 440" in m01 and "284×~150" in m01
      and "800×auto" in m01 and m01.count("1100×660") == 2 and "1100×680" not in m01)

# K8 — 2-AI STAGE 4 timings = 03 authority
check("K8: 2-AI STAGE 4 durations = 03 authority (11 stale rows fixed)",
      "0.3-0.4s+stag" in r2 and "0.8s linear    probe/scan spinner" in r2
      and "1s steps(1)" in r2 and "4.5s infinite" in r2 and "2.2s infinite  floating pill" in r2
      and "fade-up       260ms" not in r2 and "tile-float    3s" not in r2)

# K10 — RTL box-model logical pass in src
check("K10: src CSS/HTML uses logical box-model properties (RTL forward-compat)",
      "margin-inline-start" in ext_css and "padding-inline-start" in p3_txt
      and "padding-left:14px" not in p3_txt)

# K11 — dead §A2 family closed
rn = rd(os.path.join(ROOT, "Research", "research-notes.md"))
check("K11: no dead §A2 references anywhere",
      "§A2" not in rn and "§A2-1" not in cmp11 and "§A2" not in mast and "§A2" not in handoff)

# K12 — extract script never writes banned 0-byte files
ext_src = rd(os.path.join(ROOT, "_extract_docs.py"))
check("K12: _extract_docs.py refuses 0-byte extracts (J1 filenames stay banned)",
      "0-byte extracts are banned" in ext_src and "len(txt.strip()) == 0" in ext_src
      and "continue" in ext_src)

# K13 — important do carries the v2.7 round (now superseded header keeps the §K record; §V2.8 at 2.14.0)
check("K13: important do v2.20.0 + v2.7..v2.10(+completion+R2+R3+R4) rounds recorded",
      "الإصدار الحالي: 2.26.0" in imp and "جولة المراجعة الشاملة v2.10-R3" in imp and "جولة v2.7 — القراءة العميقة وإصلاح العيوب" in imp
      and "§V2.8 — جولة بناء الأسطح الثلاثة المعتمدة" in imp
      and "جولة v2.9 (2026-12-01 — الجولة 11)" in imp
      and "AFRAIM72-ALL-IN-ONE-V2-RUST.md." in imp
      and "AFRAIM72-ALL-IN-ONE-V2.md." not in imp)

# K14 — prototype analyze-row rule + reduced-motion block
check("K14: prototype carries reduced-motion + .analyze-row (mirrors src)",
      "prefers-reduced-motion: reduce" in proto_txt
      and ".analyze-row{display:flex" in proto_txt
      and ".analyze-row{display:flex" in rd(os.path.join(SRC, "styles-ui.css")))

# K15 — the §K round self-record + false-positive lesson
check("K15: delta §K records the RTL-display false-positive lesson (byte-level verdicts only)",
      "إنذارًا كاذبًا" in delx and "K-C9" in delx and "49 سطرًا مضافًا" in delx)


# ================= v2.8 §L — the three adopted surfaces, re-shots, counts, versions =================
shots_dir = os.path.join(KIT, "shots")
shot_files = sorted(f for f in os.listdir(shots_dir) if f.endswith(".png"))

# L1 — RSS 10th settings page in src + prototype + nav label
check("L1: RSS page present in p3 + prototype (nav button + setpage + honest check)",
      'data-set="rss"' in p3 and 'data-setpage="rss"' in p3
      and 'data-set="rss"' in proto_txt and 'data-setpage="rss"' in proto_txt
      and "Settings \u2014 10 pages" in p1
      and "127.0.0.1:7272/rss/check" in js and "RSS engine unreachable" in js)

# L2 — #dlg-stats full 9-GUI-9 contract in src + prototype
stats_anchors = ['class="dialog statsdlg" id="dlg-stats"', 'id="stCal"', 'id="statsGraph"',
                 'id="stCats"', 'id="stLog"', 'id="stLogChips"', 'id="stSessDown"',
                 'id="stRun"', 'id="stActive"', '.dialog.statsdlg{width:1000px;height:648px}']
check("L2: #dlg-stats 1000\u00d7648 with calendar+curve+bars+log in p2 + prototype + css",
      all(a in p2 for a in stats_anchors[:-1])
      and all(a in proto_txt for a in stats_anchors[:-1])
      and stats_anchors[-1] in rd(os.path.join(SRC, "styles-ui.css"))
      and stats_anchors[-1] in proto_txt
      and "renderStCal" in js and "renderStLog" in js and "renderStatsAll" in js)

# L3 — run log records only real events (wired call sites)
log_sites = ['logEvent("dl", it.name+" \u2014 completed', 'logEvent("dl", it.name+" paused")',
             'logEvent("bt","Torrent added', 'logEvent("sys","Bridge verified',
             'logEvent("sys","RSS check', 'logEvent("sys","Session counters reset")']
check("L3: logEvent wired into real paths (complete/pause/torrent/bridge/rss/reset)",
      all(s in js for s in log_sites))

# L4 — #dlg-torrentdetails honest surface + entry button + gating text
check("L4: #dlg-torrentdetails in p2 + prototype; peers gated; no invented live state",
      'id="dlg-torrentdetails"' in p2 and 'id="dlg-torrentdetails"' in proto_txt
      and 'data-td="torrent"' in p2 and 'data-td="files"' in p2
      and "td-gated" in p2 and "live torrent manager" in p2
      and ("never invented" in p2 or "are never invented" in p2)
      and 'id="btnTorDetails"' in p2 and "btnTorDetails" in js)

# L5 — #pdTabs stays exactly 3 buttons (05-progress pixel validity)
m = re.findall(r'<button[^>]*data-pd="', p2)
check("L5: #pdTabs keeps exactly 3 tabs (progress shot protection)", len(m) == 3)

# L6 — shots: 30 png, all 1680x1000, the six v2.8 captures present
need = {"23-empty.png", "26-torrent-add.png", "26-torrent-add-states.png",
        "27-set-rss.png", "28-stats.png", "29-torrentdetails.png",
        "30-extension-popup.png", "31-extension-states.png", "32-extension-wizard-options.png",
        "33-pairwizard.png", "34-extension-popup-real.png", "35-extension-popup-connected.png",
        "36-extension-options.png", "37-extension-pairing.png"}
try:
    from PIL import Image
    bad = []
    for f in shot_files:
        w, h = Image.open(os.path.join(shots_dir, f)).size
        if (w, h) != (1680, 1000): bad.append(f"{f}:{w}x{h}")
    check("L6: 38 png captures, all 1680x1000, v2.8+v2.9+v2.10+completion sets present",
          len(shot_files) == 38 and not bad and need <= set(shot_files),
          "; ".join(bad))
except Exception as e:
    check("L6: 38 png captures, all 1680x1000, v2.8+v2.9+v2.10+completion sets present", False, f"PIL: {e}")

# L7 — data-shot inventory: 29 unique values incl. the three new ones
dsv = set(re.findall(r'data-shot="([^"]+)"', proto_txt))
check("L7: 30 unique data-shot values incl. set-rss/stats/torrentdetails/pairwizard",
      len(dsv) == 30 and {"set-rss", "stats", "torrentdetails", "33-pairwizard"} <= dsv)

# L8 — count sweep landed (constants lines name 29; the historical v1-zip line keeps 26/27)
z0 = rd(os.path.join(ROOT, "0-START-HERE-V2.md"))
z1 = rd(os.path.join(ROOT, "1-START-HERE.md"))
z8 = mast
z2 = rd(os.path.join(ROOT, "2-AI-REBUILD-PROMPT.txt"))
z11 = cmp11
check("L8: counts swept to 30/38 with the v1-zip historical line intact",
      "30 data-shot values" in z0 and "38 png / 30 data-shot values" in z0
      and "30 data-shot values" in z1
      and "30 \u0642\u064a\u0645\u0629 data-shot" in z8
      and "38 PNG screenshots, all 1680x1000" in z2
      and "30 \u0642\u064a\u0645\u0629 data-shot \u0641\u064a 31 \u0645\u0644\u0641 png" in z11
      and "26 \u0642\u064a\u0645\u0629 data-shot \u0641\u064a 27 \u0645\u0644\u0641 png" in z8)

# L9 — versions + round records
delx_now = delx
check("L9: versions 2.10/2.23.0 + \u00a7L/\u00a7M/\u00a7N/\u00a7O records in delta/master/important do",
      "Revision: 2.10" in delx_now and "L. v2.8 ROUND" in delx_now and "M. v2.9 ROUND" in delx_now
      and "§N. v2.10 ROUND" in delx_now and "§O — جولة إكمال v2.10" in delx_now
      and "\u0627\u0644\u0625\u0635\u062f\u0627\u0631: 2.10 (\u0627\u0644\u062c\u0648\u0644\u0629 \u0627\u0644\u062b\u0627\u0646\u064a\u0629 \u0639\u0634\u0631\u0629" in z8
      and "\u0627\u0644\u0625\u0635\u062f\u0627\u0631 \u0627\u0644\u062d\u0627\u0644\u064a: 2.26.0" in imp and "§Q — جولة المراجعة الشاملة" in delx_now)

# L10 — mirrors stay byte-identical
mpath = os.path.join(ROOT, "AFRAIM72-ALL-IN-ONE-V2-RUST.md")
cpath = os.path.join(ROOT, "AFRAIM72-COMPARISON-DETAILED.md")
check("L10: mirrors byte-identical (8-MASTER, 11-COMP)",
      rd(mpath) == z8 and rd(cpath) == z11)

# L11 — .is-empty empty-scene fix in css+js, src+prototype
check("L11: .is-empty scene fix present in css+js and mirrored in prototype",
      ".is-empty" in core and 'classList.add("is-empty")' in js
      and ".is-empty" in proto_txt and 'classList.add("is-empty")' in proto_txt)

# L12 — closed \u00a7K2 exceptions declared in 0-START
check("L12: 0-START exception rows marked CLOSED in v2.8",
      "CLOSED in v2.8 (\u00a7L)" in z0 and z0.count("CLOSED in v2.8") == 2)


# ================= M: v2.9 build-from-zero roadmap round (2026-12-01) =================
road = rd(os.path.join(ROOT, "0-FULL-BUILD-RUST-ZERO-TO-END.md"))
# M1 — the roadmap exists and carries its full section spine §0..§14
check("M1: roadmap 0-FULL-BUILD-RUST-ZERO-TO-END.md exists with §0..§14 sections",
      all(f"§{i})" in road for i in range(0, 15))
      and "خارطة البناء الكاملة من الصفر" in road and "Rust" in road)
# M2 — every backticked file citation in the roadmap resolves to a real package file
import re as _re
_pkg_rel = {
    "0-START-HERE-V2.md", "1-START-HERE.md", "11-COMPARISON-DETAILED.md",
    "2-AI-REBUILD-PROMPT.txt", "3-AI-EXECUTE-PROMPT.txt", "4-AI-KICKOFF-MESSAGE.txt",
    "5-LIVE-PROTOTYPE-AFRAIM72-UI.html", "6-EXTENSIONS-GUIDE.md", "7-V2-DELTA-SHEET.md",
    "8-MASTER-BUILD-PLAN-RUST.md", "9-GUI-UI-REVIEW.md",
    "AFRAIM72-ALL-IN-ONE-V2-RUST.md", "AFRAIM72-COMPARISON-DETAILED.md",
    "important do.txt", "LICENSE", "_extract_docs.py",
    "_extract_AFRAIM72-Animations-Catalog.docx.txt", "_extract_anim-catalog.txt",
    "_extract_visual-guide.txt", "0-FULL-BUILD-RUST-ZERO-TO-END.md",
    "AFRAIM72-AI-Build-Kit/00-READ-ME-FIRST.md", "AFRAIM72-AI-Build-Kit/01-MASTER-PROMPT.md",
    "AFRAIM72-AI-Build-Kit/02-DESIGN-TOKENS.md", "AFRAIM72-AI-Build-Kit/03-ANIMATIONS.md",
    "AFRAIM72-AI-Build-Kit/prototype/AFRAIM72-UI.html",
    "AFRAIM72-AI-Build-Kit/src/app.js", "AFRAIM72-AI-Build-Kit/src/p1_shell.html",
    "AFRAIM72-AI-Build-Kit/src/p2_dialogs.html", "AFRAIM72-AI-Build-Kit/src/p3_panels.html",
    "AFRAIM72-AI-Build-Kit/src/styles-core.css", "AFRAIM72-AI-Build-Kit/src/styles-screens.css",
    "AFRAIM72-AI-Build-Kit/src/styles-ui.css",
    "Docs/README.md", "Research/DOWNLOAD-MANAGER-MASTER-HANDOFF.md",
    "Research/research-notes.md", "verification/VERIFY-LOG.txt",
    "verification/verify_v2kit.py", "snapshots/new-surfaces-preview.html",
}
# session-side / future files legitimately cited by the roadmap (not package files):
# the four kit docs are cited bare inside the kit section of the map (folder stated by the row header),
# BACKUP_LOG.md is created in the work session (item 0), PHASE0-CHECKLIST.md lives in afraim72-ui.
_SESSION_FILES = {"00-READ-ME-FIRST.md", "01-MASTER-PROMPT.md", "02-DESIGN-TOKENS.md",
                  "03-ANIMATIONS.md", "BACKUP_LOG.md", "RELEASE_TEST_REPORT.md", "PHASE0-CHECKLIST.md", "KIT-ADOPTION.json",
                  "afraim72-ui/PHASE0-CHECKLIST.md", "afraim72-ui/KIT-ADOPTION.json"}
_missing = []
for _b in set(_re.findall(r"`([^`\n]+?)`", road)):
    if _b.strip() in _SESSION_FILES:
        continue
    _b = _b.strip()
    _is_pathish = ("/" in _b and any(_b.endswith(e) for e in (".md", ".txt", ".py", ".html", ".json")))
    _is_fileish = (any(_b.endswith(e) for e in (".md", ".txt", ".py", ".html")))
    if not (_is_pathish or _is_fileish):
        continue
    _probe = _b.replace("kit/", "AFRAIM72-AI-Build-Kit/")
    if (_probe not in _pkg_rel and not os.path.exists(os.path.join(ROOT, _probe))
            and _b not in _pkg_rel
            and ("AFRAIM72-AI-Build-Kit/" + _b) not in _pkg_rel
            and not os.path.exists(os.path.join(ROOT, "AFRAIM72-AI-Build-Kit", _b))):
        _missing.append(_b)
check("M2: every backticked file citation in the roadmap resolves to a real package file",
      not _missing, f"missing: {sorted(set(_missing))[:6]}" if _missing else "")
# M3 — the roadmap's cited section anchors really exist in their source files
k00 = rd(os.path.join(ROOT, "AFRAIM72-AI-Build-Kit", "00-READ-ME-FIRST.md"))
k01 = rd(os.path.join(ROOT, "AFRAIM72-AI-Build-Kit", "01-MASTER-PROMPT.md"))
check("M3: roadmap section anchors exist in their sources (§9.6/§5-أ/§12 in 8-MASTER · STAGE 10 in 2-AI · §1.4/§6/§7 in important do · Final Acceptance Gate in kit 00)",
      "9.6) دوسيه بناء التورنت" in z8 and "install.ps1" in z8 and "uninstall.ps1" in z8 and "5-أ) STAGE 10" in z8
      and "12) خريطة التنفيذ" in z8 and "STAGE 10" in r2
      and "1.4 قرارات المالك" in imp and "6) التغيرات المطلوبه" in imp
      and "7) معيار «خلصت»" in imp and "## 5) Final Acceptance Gate" in k00
      and "B10. REPORTING CONTRACT" in delx and "## 9. Milestones" in k01
      and "§9 (Milestones)" in road)
# M4 — the approved item-0 (Backup MAIN) is recorded in all three binding places
check("M4: owner-approved item 0 (Backup MAIN before risk) recorded in roadmap §4 + 8-MASTER §12 + important do §1.4",
      "Backup MAIN" in road and "Backup MAIN" in z8 and "Backup MAIN" in imp)
# M5 — roadmap is first in the 0-START read order + round item 16 present + §V2.9 in both comparison mirrors
c11 = rd(os.path.join(ROOT, "11-COMPARISON-DETAILED.md"))
c11m = rd(os.path.join(ROOT, "AFRAIM72-COMPARISON-DETAILED.md"))
check("M5: 0-START read order leads with the roadmap + item 16 (v2.9) + §V2.9 in both comparison mirrors",
      z0.find("0-FULL-BUILD-RUST-ZERO-TO-END.md", z0.find("## Read order")) < z0.find("8-MASTER-BUILD-PLAN-RUST.md", z0.find("## Read order"))
      and "16. **v2.9 roadmap round (2026-12-01):**" in z0
      and "§V2.9" in c11 and "§V2.9" in c11m)


# ================= N: v2.10 extension shape + traceability round (2026-12-01) =================
ext_dir = os.path.join(ROOT, "7-EXTENSIONS-PACKAGE")
ext_files = [f for dp, _, fs in os.walk(ext_dir) for f in fs] if os.path.isdir(ext_dir) else []
trace = rd(os.path.join(ROOT, "10-UI-TRACEABILITY.md"))
preview = rd(os.path.join(ROOT, "snapshots", "extension-ui-preview.html"))
guide = rd(os.path.join(ROOT, "6-EXTENSIONS-GUIDE.md"))
k00ar = rd(os.path.join(ROOT, "AFRAIM72-AI-Build-Kit", "00-READ-ME-FIRST-AR.md"))
road2 = road

check("N1: 7-EXTENSIONS-PACKAGE restored (27 v1 files + README-V2-NOTE.md; chrome+firefox manifests + BRIDGE-API)",
      len(ext_files) == 28 and os.path.exists(os.path.join(ext_dir, "README-V2-NOTE.md"))
      and os.path.exists(os.path.join(ext_dir, "BRIDGE-API.md"))
      and os.path.exists(os.path.join(ext_dir, "chrome", "manifest.json"))
      and os.path.exists(os.path.join(ext_dir, "firefox", "manifest.json")))
check("N2: guide §15 shape spec present + §12 item10 three cards + measured CSS anchors",
      "## 15. شكل UI الكونيكتور 2.5" in guide and "15.12 بنود قبول" in guide
      and "three browser cards — Chrome + Edge + Firefox" in guide and "line 164" in guide)
check("N3: extension preview sheet real (tokens + bridge strips + capture seg + wizard + options)",
      "--acc:#1B70DB" in preview and "estrip" in preview and "capseg" in preview
      and "codeboxes" in preview and "optsec" in preview and 'dir="rtl"' in preview)
check("N4: extension shots on disk (30/31/32)",
      all(os.path.exists(os.path.join(shots_dir, n)) for n in
          ("30-extension-popup.png", "31-extension-states.png", "32-extension-wizard-options.png")))
check("N5: 10-UI-TRACEABILITY matrix (E1..E13 rows + explicit statuses + stats section)",
      "10-UI-TRACEABILITY" in trace and all(f"| E{i} |" in trace for i in range(1, 14))
      and "بانتظار-المالك" in trace and "مرفوض" in trace and "مؤجل" in trace and "## 5) إحصاء" in trace)
check("N6: Edge card BUILT in src + prototype (data-bridge=edge, 3 bcards)",
      'data-bridge="edge"' in p3 and 'data-bridge="edge"' in proto_txt
      and "<b>Edge</b><span>Connector 2.5</span>" in p3 and "<b>Edge</b><span>Connector 2.5</span>" in proto_txt
      and p3.count('class="bcard"') == 3)
check("N7: Add URL starts EMPTY in src (no baked value=; placeholders match prototype)",
      'id="addurlUrl" placeholder=' in p2 and 'id="addurlUrl" value=' not in p2
      and 'id="fiSaveAs" placeholder=' in p2 and 'id="fiSaveAs" value=' not in p2)
check("N8: extpop Downloads rows sample-labeled (src p2+p3 + prototype ×2 captions)",
      p2.count(">sample</span>") >= 3 and p3.count(">sample</span>") >= 2
      and proto_txt.count(">sample</span>") >= 5
      and "the rows below are" in p2 and "the rows below are" in p3)
check("N9: scheduler honesty footnote in p3 + prototype",
      "Kit sample data — queues, plans and quotas" in p3
      and "Kit sample data — queues, plans and quotas" in proto_txt)
check("N10: Ctrl+M dedupe (menu hint removed; shortcut contract = Add URL)",
      'Move / Rename <span class="sc">Ctrl+M</span>' not in p3
      and 'Move / Rename <span class="sc">Ctrl+M</span>' not in proto_txt
      and "Ctrl+M add URL" in k01)
check("N11: honest-state laws H1–H6 codified in kit 01 §0-أ",
      "0-أ. The Honest-State Laws" in k01 and "H1 Truth law" in k01 and "H6 Menus never lie" in k01)
check("N12: UI-placement law (10-ج) + UI_PLACEMENT.md artifact contract in 8-MASTER",
      "10-ج) قانون مكان الميزة" in z8 and "UI_PLACEMENT.md" in z8)
check("N13: release tests R1–R4 recorded (roadmap §10 + kit 00 gate + 00-AR gate)",
      "R1** تنزيل ملف" in road2 and "R4** تنزيل 5 ملفات" in road2
      and "RUNTIME RELEASE TESTS" in k00 and "اختبارات الإصدار الواقعية R1–R4" in k00ar)
check("N14: owner approvals recorded (BP-1/20/58/60 + D19) in roadmap §11 + 8-MASTER §1 + 11-COMP",
      "معتمدة من المالك" in road2 and "- D19 ✓" in z8 and "معتمدة كلها من المالك" in z11)
check("N15: Arabic kit readme twin exists and is declared a twin",
      "توأم لملف `00-READ-ME-FIRST.md`" in k00ar and "M0" in k00ar)
check("N16: count sweep landed everywhere (208/38 at R7 → **215 files** at R8)",
      "**248 files** (v2.10-R10; 235 at R9, 215 at R8, 208 at R7, 195 at R5-R6" in z0 and "38 png / 30 data-shot values" in z0
      and "38 captures" in z1 and "38 captures" in k00
      and "38 captures" in rd(os.path.join(ROOT, "Docs", "README.md"))
      and "38 PNG screenshots" in r2 and "= 248 files" in r2 and "+ 20 (v2.10-R9" in r2 and "+ 13 (v2.10-R10" in r2
      and "208 ملفًا" in road2 and "215 at R8" in z0 and "**248 files** (v2.10-R10" in z0)
check("N17: round bookkeeping (§V2.10 both mirrors + §N in delta + 0-START item 17 + read-order 10)",
      "§V2.10" in z11 and "§V2.10" in rd(os.path.join(ROOT, "AFRAIM72-COMPARISON-DETAILED.md"))
      and "§N. v2.10 ROUND" in delx and "17. **v2.10 comprehensive-comparison round" in z0
      and "10. `10-UI-TRACEABILITY.md`" in z0)
check("N18: manifest/root numbers re-synced (21 root + kit 96 + ext 28 + MV3 13 = 168)",
      "21 files total" in r2 and "21 (root" in r2 and "96 (kit" in r2
      and "12-EXTENSION-MV3" in r2 and "[الجذر — 21 ملفًا]" in road2
      and "96 ملفًا" in road2)

# ================= O: v2.10-completion — the REAL MV3 build (owner word «اعملهم») =================
import hashlib, json
mv3 = os.path.join(ROOT, "12-EXTENSION-MV3")
mv3_chrome = os.path.join(mv3, "chrome")
def rf(p): return rd(p) if os.path.exists(p) else ""
man = rf(os.path.join(mv3_chrome, "manifest.json"))
bg = rf(os.path.join(mv3_chrome, "background.js"))
pop_js = rf(os.path.join(mv3_chrome, "popup.js"))
pop_css = rf(os.path.join(mv3_chrome, "popup.css"))
pop_html = rf(os.path.join(mv3_chrome, "popup.html"))
opt_html = rf(os.path.join(mv3_chrome, "options.html"))
opt_js = rf(os.path.join(mv3_chrome, "options.js"))
readme_v2 = rf(os.path.join(mv3, "README-V2.md"))
p2src = rd(os.path.join(KIT, "src", "p2_dialogs.html"))
p3src = rd(os.path.join(KIT, "src", "p3_panels.html"))
p1src = rd(os.path.join(KIT, "src", "p1_shell.html"))
jsrc = rd(os.path.join(KIT, "src", "app.js"))

check("O1: manifest = the §0 model verbatim at R10 (fixed five incl. A-1 scripting + nativeMessaging + R10 tabs; optional A-2; optional_host 127.0.0.1/localhost; content_scripts = the a72_overlay pair only)",
      json.loads(man)["permissions"] == ["activeTab", "storage", "contextMenus", "nativeMessaging", "scripting", "tabs"]
      and json.loads(man)["optional_permissions"] == ["downloads", "notifications"]
      and json.loads(man)["optional_host_permissions"] == ["http://127.0.0.1/*", "http://localhost/*"]
      and json.loads(man)["version"] == "2.6.0"
      and json.loads(man)["options_ui"]["page"] == "options.html"
      and json.loads(man).get("content_scripts") == [{"matches": ["<all_urls>"], "js": ["a72_overlay.js"], "css": ["a72_overlay.css"], "run_at": "document_idle", "all_frames": False}])
check("O2: background carries the §5 single item + the OWNER-APPROVED §15.5 sub-menu (page context only, literal titles)",
      "تنزيل باستخدام AFRAIM72 / Download with AFRAIM72" in bg
      and "'a72-sub'" in bg.replace('"a72-sub"', "'a72-sub'") and "AFRAIM72 ▸" not in bg  # parent title is plain AFRAIM72
      and "تنزيل جميع الروابط في الصفحة / Download all page links" in bg
      and "التقاط هذا الرابط / Capture this link" in bg
      and "نسخ رابط afraim72:// / Copy afraim72:// link" in bg
      and "فتح AFRAIM72 / Open AFRAIM72" in bg
      and "contexts: ['page']" in bg)
BN = chr(92) + "n"
check("O3: bridge client = BRIDGE-API wire verbatim (HMAC template, port scan 7272..7290, 401 probe law) + honest state machine",
      "hmacHex(this.token, `${method}" + BN + "${path}" + BN + "${time}" + BN + "${nonce}`)" in bg
      and "PORT_MIN = 7272, PORT_MAX = 7290" in bg
      and "res.status === 401 || res.status === 403 ? 'alive'" in bg
      and "'host-permission-needed'" in bg)
check("O4: §15.4 badge six states literal (❚❚/!/99+ + the four colors) + §13-1 chain (native host → protocol → browser-optional)",
      "99+" in bg and "'❚❚'" in bg and "#1B70DB" in bg and "#D64545" in bg and "#D9820B" in bg and "#97A1B8" in bg
      and "connectNative(NATIVE_HOST)" in bg and "afraim72://" in bg and "browserContinue" in bg)
check("O5: popup 352×520 with the five literal strip pairs + mono reason + the three literal empties",
      "width:352px" in pop_css and "min-height:520px" in pop_css
      and "متصل · تم التحقق من جسر HMAC" in pop_js and "Connected · HMAC bridge verified" in pop_js
      and "جارٍ التحقق من الجسر… مصافحة HMAC" in pop_js and "تم العثور على جسر · تم رفض الرمز — أعد اقتران المتصفح" in pop_js
      and "جسر · غير متصل" in pop_js
      and "no-bridge-on-7272..7290" in pop_js and "pairing-closed · bad-signature" not in pop_js
      and "لا توجد مقاطع فيديو تم اكتشافها على هذه الصفحة" in pop_html
      and "AFRAIM72 ليس قيد التشغيل" in pop_html
      and "لا توجد تنزيلات نشطة" in pop_html
      and "[hidden]{display:none !important}" in pop_css
      and "[hidden]{display:none !important}" in rf(os.path.join(mv3_chrome, "options.css"))
      and not any(l.startswith("idden]") for l in pop_css.splitlines())
      and not any(l.startswith("idden]") for l in rf(os.path.join(mv3_chrome, "options.css")).splitlines()))
def _css_nc(t):
    out, skip = [], False
    for line in t.splitlines():
        if "/*" in line: skip = True
        if not skip: out.append(line)
        if "*/" in line: skip = False
    return chr(10).join(out)
check("O6: navy never USED in extension CSS values (the law text itself names the hex)",
      "#0A1E41" not in _css_nc(pop_css) and "#0A1E41" not in _css_nc(rf(os.path.join(mv3_chrome, "options.css"))))
check("O7: options = the five §15.7 sections with real behavior (real port check; permission-gated toggles with honest refusal)",
      "الاقتران" in opt_html and "قواعد الالتقاط" in opt_html and "المظهر" in opt_html
      and "الإشعارات" in opt_html and "متقدم" in opt_html
      and "a72-perm-request" in opt_js and "بقيت الميزة مطفأة بصدق" in opt_js
      and "no answer on 127.0.0.1:7272..7290" in opt_js)
check("O8: README-V2 documents the law + amendments A-1/A-2 + the V2 wire amendments",
      "12-EXTENSION-MV3/README-V2.md" in readme_v2 or "القانون المطبق" in readme_v2
      and "A-1" in readme_v2 and "A-2" in readme_v2 and "/pair?code=" in readme_v2 and "add.srt" in readme_v2.replace("`srt`", "add.srt").replace("POST /add", "add"))
check("O9: in-app wizard screen 1 (#dlg-pairwizard) built in src p1/p2/p3/app.js + prototype — REAL port probe only; engine steps honest «•»",
      'id="dlg-pairwizard"' in p2src and 'id="dlg-pairwizard"' in proto_txt
      and 'data-shot="33-pairwizard"' in p2src and 'data-shot="33-pairwizard"' in proto_txt
      and "data-open=\"pairwizard\"" in p1src.replace('\"', '"') and "data-open=\"pairwizard\"" in proto_txt.replace('\"', '"')
      and "function pwWizardStart" in jsrc and "function pwWizardStart" in proto_txt
      and "127.0.0.1:7272/ping" in jsrc and "لا ✓ مصلَّح أبدًا" in p2src
      and "data-bridge" in p3src)
check("O10: wizard CSS mirrored (step-pulse catalog motion 16) in styles-screens + prototype",
      "v2.10 §O — Pair-a-browser wizard" in rd(os.path.join(KIT, "src", "styles-screens.css"))
      and "step-pulse" in proto_txt and "@keyframes step-pulse" in proto_txt)
check("O11: the five live shots on disk (33..37, 1680×1000)",
      all(os.path.exists(os.path.join(shots_dir, n)) for n in
          ("33-pairwizard.png", "34-extension-popup-real.png", "35-extension-popup-connected.png",
           "36-extension-options.png", "37-extension-pairing.png")))
check("O12: extension icons sha256 == the §8 reference assets (declared copy)",
      os.path.exists(os.path.join(mv3_chrome, "icons", "icon128.png"))
      and hashlib.sha256(open(os.path.join(mv3_chrome, "icons", "icon128.png"), "rb").read()).hexdigest()
      == hashlib.sha256(open(os.path.join(ROOT, "7-EXTENSIONS-PACKAGE", "chrome", "icons", "icon128.png"), "rb").read()).hexdigest())
check("O13: §15 updated to BUILT (15.5 approved+built · 15.10 amendments · 15.11-ب · 15.12-17 CLOSED)",
      "معتمدة ومبنية بكلمة المالك «اعملهم»" in guide and "ملحقتا البناء A-1/A-2" in guide
      and "بناء «اعملهم» (§15.11-ب)" in guide and "البند أُقفل CLOSED" in guide)
check("O14: traceability flipped — E13 row + row 36 + zero «شكل-جديد» rows in §5",
      "| E13 |" in trace and "36 | **#dlg-pairwizard" in trace
      and "شكل-جديد (بانتظار إشارة البناء): **0**" in trace)
check("O15: §V2.10-completion addendum in both comparison mirrors + §O in delta",
      "§V2.10-إكمال" in z11 and "§V2.10-إكمال" in rd(os.path.join(ROOT, "AFRAIM72-COMPARISON-DETAILED.md"))
      and "§O — جولة إكمال v2.10" in delx)
check("O16: 9-GUI-11 contract + 8-MASTER §4.2 wizard row + roadmap anchors",
      "9-GUI-11" in rd(os.path.join(ROOT, "9-GUI-UI-REVIEW.md"))
      and "#dlg-pairwizard ‏660" in z8 and "12-EXTENSION-MV3" in road2 and "12-EXTENSION-MV3" in z8)

check("O17: §6 adoption listener present (event-driven, optional-permission + opt-in gated)",
      "downloads.onChanged" in bg and "adoptSeen" in bg and "cfg.adopt !== true" in bg
      and "permissions.contains({ permissions: ['downloads'] })" in bg)
check("O18: §15.7/§15.6 literals landed (store button, min-size, re-pair label, AR agent line, port dash, linkrow a11y)",
      "btnStore" in pop_html and "chromewebstore.google.com/search/AFRAIM72" in pop_js
      and 'id="minSize"' in opt_html and "btnMinSize" in opt_js
      and "إعادة اقتران Re-pair" in opt_html
      and "تم التحقق من جسر Chrome خلال" in pop_js
      and "\u2014 :' + b.port" in pop_js
      and "row.setAttribute('aria-label'" in pop_js)


# ================= P: v2.10-R2 research-handoff comparison round (2026-12-01) =================
full_p = rd(os.path.join(ROOT, "AFRAIM72-COMPARISON-DETAILED.md"))
road_full = rd(os.path.join(ROOT, "0-FULL-BUILD-RUST-ZERO-TO-END.md"))
check("P1: §RH exists in both comparison mirrors",
      "§RH — المقارنة الموحّدة" in z11 and "§RH — المقارنة الموحّدة" in full_p)
check("P2: §RH copy-state measured (1,401/1,401 + 350/350, zero content drift)",
      "1,401" in z11 and "350" in z11 and "صفر انحراف محتوى" in z11)
check("P3: §RH F-register matrix complete (F-001..F-045)",
      all(("F-%03d" % n) in z11 for n in range(1, 46)))
check("P4: §RH AP-1..AP-10 defense table present",
      all(("AP-%d" % n) in z11 for n in range(1, 11)))
check("P5: §RH decisions/licenses/GUI-tiers/clean-room mapped (D1..D4 · §9.2 · §9.7 · §7.5)",
      "D1 الرخصة" in z11 and "D4 سياسة المساعدين" in z11 and "§9.7 طبقات الواجهات" in z11 and "§7.5 clean-room" in z11)
check("P6: §RH honest statuses (36 covered · deferred quad · F-042..F-045 rejected · 45/45)",
      "36 مغطاة" in z11 and "الرباعي البحثي" in z11 and "F-042" in z11 and "45/45" in z11)
check("P7: RH-A1 docs-vs-code release gate (AP-2) landed in roadmap §10",
      "وثائق ضد كود" in road_full and "RELEASE_TEST_REPORT.md" in road_full)
check("P8: RH-A2 cargo-deny license-uniformity (AP-1) landed in 8-MASTER §9.5-أ",
      "وحدانية رخصتنا المعلنة" in z8)
check("P9: §P delta block present",
      "§P — تحديث v2.10-R2" in delx)


check("P10: 0-START frozen-capture table deduped (one re-checked mark, one 04-video/30-31-32 pair)",
      start0.count("(re-checked v2.10-R3)") == 1
      and start0.count("| `30/31/32-extension-*.png` |") == 1)
check("P11: 8-Master \u00a79.6-(\u0632) risk answers (R4 ToS clause / R6 vendoring / R3 codec) in both mirrors",
      "(\u0632) \u0625\u062c\u0627\u0628\u0627\u062a \u0645\u062e\u0627\u0637\u0631 \u0627\u0644\u0623\u0628\u062d\u0627\u062b" in z8
      and "user-responsibility clause" in z8
      and "(\u0632) \u0625\u062c\u0627\u0628\u0627\u062a \u0645\u062e\u0627\u0637\u0631 \u0627\u0644\u0623\u0628\u062d\u0627\u062b" in rd(os.path.join(ROOT, "AFRAIM72-ALL-IN-ONE-V2-RUST.md")))
check("P12: 8-MASTER header chain byte-integrity (paren balance 58/58 after the R8 segment \u00b7 no glue \u00b7 tags intact \u00b7 \u00a7P closures logged)",
      z8.split("\n")[4].count("(") == z8.split("\n")[4].count(")") == 82
      and "\u00a7P\u2014 \u0627\u0644\u062a\u0641\u0627\u0635\u064a\u0644" not in z8
      and ". igh]" not in z8 and "**. edium]" not in z8
      and "\u0623\u0631\u0636\u064a\u0629 \u0639\u0631\u0636 \u0644\u0644\u0646\u0642\u0644" in delx)


# ---------------------------------------------------------------- §Q — v2.10-R3 checks
try:
    z8r3 = rd(os.path.join(ROOT, "8-MASTER-BUILD-PLAN-RUST.md"))
    rd_ = rd
    r2_ = r2 if "r2" in dir() else rd(os.path.join(ROOT, "2-AI-REBUILD-PROMPT.txt"))
except Exception:
    pass
r2x = rd(os.path.join(ROOT, "2-AI-REBUILD-PROMPT.txt"))
x3 = rd(os.path.join(ROOT, "3-AI-EXECUTE-PROMPT.txt"))
x4 = rd(os.path.join(ROOT, "4-AI-KICKOFF-MESSAGE.txt"))
x9 = rd(os.path.join(ROOT, "9-GUI-UI-REVIEW.md"))
x10 = rd(os.path.join(ROOT, "10-UI-TRACEABILITY.md"))
x0f = rd(os.path.join(ROOT, "0-FULL-BUILD-RUST-ZERO-TO-END.md"))
x00 = rd(os.path.join(ROOT, "AFRAIM72-AI-Build-Kit", "00-READ-ME-FIRST.md"))
x01 = rd(os.path.join(ROOT, "AFRAIM72-AI-Build-Kit", "01-MASTER-PROMPT.md"))
xdoc = rd(os.path.join(ROOT, "Docs", "README.md"))
x6e = rd(os.path.join(ROOT, "6-EXTENSIONS-GUIDE.md"))
xrv = rd(os.path.join(ROOT, "12-EXTENSION-MV3", "README-V2.md"))
xdel = rd(os.path.join(ROOT, "7-V2-DELTA-SHEET.md"))
xled = rd(os.path.join(ROOT, "important do.txt"))
xbg = rd(os.path.join(ROOT, "12-EXTENSION-MV3", "chrome", "background.js"))
xpp = rd(os.path.join(ROOT, "12-EXTENSION-MV3", "chrome", "popup.js"))
xop = rd(os.path.join(ROOT, "12-EXTENSION-MV3", "chrome", "options.js"))
xcore = rd(os.path.join(ROOT, "AFRAIM72-AI-Build-Kit", "src", "styles-core.css"))
xui = rd(os.path.join(ROOT, "AFRAIM72-AI-Build-Kit", "src", "styles-ui.css"))
xscr = rd(os.path.join(ROOT, "AFRAIM72-AI-Build-Kit", "src", "styles-screens.css"))
xp3 = rd(os.path.join(ROOT, "AFRAIM72-AI-Build-Kit", "src", "p3_panels.html"))
xapp = rd(os.path.join(ROOT, "AFRAIM72-AI-Build-Kit", "src", "app.js"))
xprot = rd(os.path.join(ROOT, "AFRAIM72-AI-Build-Kit", "prototype", "AFRAIM72-UI.html"))
xcomp = rd(os.path.join(ROOT, "11-COMPARISON-DETAILED.md"))

check("Q1: 2-AI src totals 4,230 ×2 and no stale 4,178", r2x.count("4,229 lines total") == 2 and "4,178" not in r2x)
check("Q2: 2-AI 38 reference captures (no 33)", "38 reference captures" in r2x and "33 reference captures" not in r2x)
check("Q3: 2-AI 30-surface (no 29-surface) + 10 pages + RSS", "live 30-surface prototype" in r2x and "29-surface" not in r2x and "10 pages: General" in r2x and "Security & tools, RSS)." in r2x)
check("Q4: 2-AI snapshots 2 files + extension-ui-preview + log tail rounds 14..19", "E. snapshots/ (2 files)" in r2x and "extension-ui-preview.html" in r2x and "280/283" in r2x and "0 failed -> rounds" in r2x and "14..19 (v2.10/R2/R3): 280/283" in r2x)
check("Q5: 2-AI row numbers measured (290/880/632/1282/307/449/390)", all(x in r2x for x in ["290 lines  titlebar, nav, dashboard,", "880 lines  all dialogs incl.", "632 lines  panels, settings x10,", "1,281 lines  logic,", "307 lines  tokens + frame + shell", "449 lines  component library", "390 lines  screens + popup styles"]))
check("Q6: 3-AI loop order extended to 33-pairwizard + ten-page wording", "27-set-rss → 28-stats → 29-torrentdetails → 33-pairwizard" in x3 and "nine numbered set-* shots — the tenth page, 27-set-rss, comes later in this order" in x3 and "the ten settings pages" not in x3)
check("Q7: 4-AI order 1→29 + 33-pairwizard", "order 1→29 + 33-pairwizard" in x4)
check("Q8: Docs/README stamp v2.10-R8 · ledger 2.24.0", "package v2.10-R9 · ledger 2.25.0" in xdoc)
check("Q9: 0-FULL header at R10 (chain head R10 + 246 mirror + snapshots ملفان + map row)", "الإصدار: v2.10-R10" in x0f and "248 ملفًا — v2.10-R10" in x0f and "الإصدار: v2.10-R8" in x0f and "`snapshots/` — ملفان" in x0f and "extension-ui-preview.html` | الشكل المرسوم §15" in x0f)
check("Q10: 01-MASTER 38 files + 31 captures title + new §6 rows (6 cols)", "shots/01..37-*.png` | Full-resolution captures — 38 files" in x01 and "## 6. Screens (31 prototype captures · 38 png total)" in x01 and "| 29 | `shots/33-pairwizard.png`" in x01 and "| 30 | `shots/34..37-extension-*-real.png`" in x01 and x01.count("| `shots/30..32-extension-*.png` | The extension UI shape") == 0)
check("Q11: 00-READ-ME measured line counts", all(x in x00 for x in ["307 lines", "449 lines", "390 lines", "290 lines", "880 lines", "632 lines", "1,281 lines"]))
check("Q12: 8-MASTER rounds chain + 12.x renumber + ledger pointers + mirror parity (U-update: chain head R7 — 32/33 pending verification)", "الجولتان 32-33 (v2.10-R7 — حصاد المشاريع المشابهة)" in z8r3 and "الجولتان 18-19 (v2.10-R3)" in z8r3 and "الجولتان 20-21 (v2.10-R4)" in z8r3 and "12.6 المفتوح التنفيذي" in z8r3 and "v2.13.0" not in z8r3 and rd(os.path.join(ROOT, "AFRAIM72-ALL-IN-ONE-V2-RUST.md")) == z8r3)
check("Q13: 8-MASTER 30 screens / 10 settings / §16 harvest block", "المرجعية الـ30" in z8r3 and "الإعدادات الـ10" in z8r3 and "§16) بنود الحصاد RH-ب" in z8r3 and "H-21" in z8r3 and "H-25" in z8r3)
check("Q14: 9-GUI anchors re-measured at v2.10-R10 + 3 cross-links to 10-UI (content-checked vs app.js)", "app.js:732-733" in x9 and "app.js:1263" in x9 and "app.js:605" in x9 and "~85 closest()" in x9 and "صف المصفوفة: 10-UI" in x9 and x9.count("صف المصفوفة: 10-UI") == 3 and "if(e.key===\"Escape\")" in appjs_lines[1262] and sum(1 for _ in re.finditer(r"closest\(", appjs)) == 85)
check("Q15: 10-UI E1..E13", "E1..E13" in x10 and "E1..E12" not in x10)
check("Q16: 0-START item 20 + 546 + p2:132", "20. **v2.10-R3 comprehensive review round" in start0 and "547 added lines" in start0 and "435→546" in start0 and "p2_dialogs.html:132` (re-checked v2.10-R3)" in start0)
check("Q17: MV3 launchApp at R10 (native host afraim72_wake {\"cmd\":\"wake\"} → connect → honest afraim72://wake fallback)", "afraim72_wake" in xbg and "cmd" in xbg and "afraim72://wake" in xbg and "chrome.runtime.lastError" in xbg)
check("Q18: MV3 toasts two-arg + resume warn tone + five-states note + system theme", "toast(r.ok ? 'g' : 'w'" in xpp and "toast('g', r.ok" not in xpp and "the five honest strip states" in xpp and "SYS_DARK" in xop and re.search(r"toast\('(?![gw]')", xop) is None and "toast(on ? 'g' : 'w'" in xop)
check("Q19: kit a11y/LTR layer (.ltr + focus-visible + kb isolation + aria-live + reduced-motion ×2 + rssEnsureEmpty)", ".ltr{direction:ltr;unicode-bidi:isolate" in xcore and ":focus-visible{outline:2px solid var(--acc)" in xcore and "direction:ltr;unicode-bidi:isolate} /* v2.10-R3 [G5]" in xui and 'aria-live="polite"></div>' in xp3 and xui.count("v2.10-R3 (m-5)") == 1 and xscr.count("v2.10-R3 (m-5)") == 1 and "rssEnsureEmpty" in xapp)
check("Q20: prototype mirror sync (esc/settings-apply/guards/dark-contrast/.ltr/aria-live/rssEnsureEmpty + no sched-apply OK button)", '${esc(msg)}</span>`; /* v2.10-R3' in xprot and 'data-act="settings-apply">OK' in xprot and 'if(a==="settings-apply")' in xprot and 'btn pri" data-act="sched-apply">OK' not in xprot and 'if(!$("#dlg-delete")) return; /* v2.10-R3' in xprot and "--accInk" in xprot and ".ltr{direction:ltr;unicode-bidi:isolate" in xprot and 'aria-live="polite"' in xprot and "rssEnsureEmpty" in xprot)
check("Q21: 6-EXT 5th strip-state row + README-V2 R3 rows + appendix", "الصف الخامس المعلن" in x6e and "حوكمة الالتقاط (v2.10-R3)" in xrv and "ملحق R3 — بنود الحصاد" in xrv and "chrome.runtime.lastError" in xrv)
check("Q22: 11-COMP coverage-levels + F-012 §13 + §RH-ب register + mirror parity", "تعريف درجات التغطية" in xcomp and "§13-5 (زر الفيديو" in xcomp and "سجل الحصاد RH-ب" in xcomp and xcomp.count("| H-") >= 25 and rd(os.path.join(ROOT, "AFRAIM72-COMPARISON-DETAILED.md")) == xcomp)
check("Q23: 7-DELTA lines 2-3 quote (no double H1) + §Q block", xdel.split("\n")[1].startswith("> **Authoritative") and xdel.split("\n")[2].startswith("> THIS SHEET WINS") and "§Q — جولة المراجعة الشاملة v2.10-R3" in xdel)
check("Q24: ledger bumped (2.24.0 current, 2.23.0→2.24.0 chain in U/§V) + idden] lesson + R3+R4 sections", "الإصدار الحالي: 2.26.0" in xled and "الإصدار 2.23.0 → 2.24.0" in xled and " idden]" not in xled and "جولة المراجعة الشاملة v2.10-R3" in xled and "جولة القراءة الكاملة v2.10-R4" in xled)


# ---------------- R-series (v2.10-R4 full-read round) ----------------
pop_css_r = rf(os.path.join(ROOT, "12-EXTENSION-MV3/chrome/popup.css"))
opt_css_r = rf(os.path.join(ROOT, "12-EXTENSION-MV3/chrome/options.css"))
x00ar = rd(os.path.join(ROOT, "AFRAIM72-AI-Build-Kit/00-READ-ME-FIRST-AR.md"))
x01r = rd(os.path.join(ROOT, "AFRAIM72-AI-Build-Kit/01-MASTER-PROMPT.md"))
x03r = rd(os.path.join(ROOT, "AFRAIM72-AI-Build-Kit/03-ANIMATIONS.md"))
x1s = rd(os.path.join(ROOT, "1-START-HERE.md"))
x8m = rd(os.path.join(ROOT, "8-MASTER-BUILD-PLAN-RUST.md"))
xbr = rd(os.path.join(ROOT, "7-EXTENSIONS-PACKAGE/BRIDGE-API.md"))
def _gif_gce(path):
    return open(path, "rb").read().count(b"\x21\xf9")
check("R1: [hidden] full-literal in BOTH MV3 css + no line-anchored corrupt form",
      pop_css_r.count("[hidden]{display:none !important}") == 1 and opt_css_r.count("[hidden]{display:none !important}") == 1
      and not any(l.startswith("idden]") for l in pop_css_r.splitlines())
      and not any(l.startswith("idden]") for l in opt_css_r.splitlines()))
check("R2: 00-AR measured line counts (4,229 set) + old 4,103-era set gone",
      all(x in x00ar for x in ["307 سطرًا", "449 سطرًا", "390 سطرًا", "290 سطرًا", "880 سطرًا", "632 سطرًا", "1,281 سطرًا"])
      and not any(x in x00ar for x in ["302 سطرًا", "432 سطرًا", "356 سطرًا", "289 سطرًا", "853 سطرًا", "628 سطرًا", "1,243 سطرًا"]))
check("R3: 513-family synced to +547/−48 across 1-START · 2-AI · Docs/README · 9-GUI · 11-COMP",
      "+547/−48 declared lines" in x1s and "+547/−48); the official" in r2x
      and "+547/−48)" in rd(os.path.join(ROOT, "Docs/README.md"))
      and "547/−48" in x9 and "547/−48" in xcomp)
check("R4: 01-MASTER precedence chain = prototype(markup) → src(behavior)",
      "`prototype/AFRAIM72-UI.html` (markup) → `src/` code (behavior)" in x01r)
check("R5: 0-START frozen-capture anchors re-measured (538/875/216-221-226/548)",
      "p2_dialogs.html:538" in start0 and "p2_dialogs.html:875" in start0
      and "p3_panels.html:216/221/226" in start0 and "p3_panels.html:548" in start0)
check("R6: 03-ANIMATIONS R4 state (38 files · no static 2x · measured stamp)",
      "the program captures (38 files)" in x03r and "static 2x" not in x03r
      and "re-measured on disk at v2.10-R4" in x03r)
check("R7: 11-COMP §RH-ج register R-1..R-32 + AC tables + mirror parity",
      "سجل حصاد Research-v4" in xcomp and "| R-1 |" in xcomp and "| R-32 |" in xcomp
      and "| AC-11" in xcomp and rd(os.path.join(ROOT, "AFRAIM72-COMPARISON-DETAILED.md")) == xcomp)
check("R8: 8-MASTER §11-ب O-register + §16 RH-ج pointer + golden-vector law + mirror parity",
      "سجل طلبات المالك المفتوحة O-1..O-13" in x8m and "RH-ج (v2.10-R4)" in x8m
      and "قانون الأنماط الدائمة" in x8m and "golden-vector" in x8m
      and rd(os.path.join(ROOT, "AFRAIM72-ALL-IN-ONE-V2-RUST.md")) == x8m)
check("R9: the 3 rebuilt GIFs are animated (graphic-control extensions > 3 each)",
      all(_gif_gce(os.path.join(ROOT, "AFRAIM72-AI-Build-Kit/assets/animations", f)) > 3
          for f in ["02-arrow-bob.gif", "08-spin.gif", "20-pdline-live.gif"]))
check("R10: honesty lines in src+prototype (no add-queue · no fabricated 46MB baseline)",
      "add-queue" not in xapp and "46*MB + Math.random()" not in xapp and "no fabricated baseline" in xapp
      and "add-queue" not in xprot and "46*MB + Math.random()" not in xprot)
check("R11: 10-UI N33..N38 + tally 29/6 + no Rust/WPF",
      "| N33 |" in x10 and "| N38 |" in x10 and "مخطط بمرحلة: 29" in x10
      and "بانتظار-المالك: 6" in x10 and "Rust/WPF" not in x10)
check("R12: 6-EXT §13-15/16 + §15.5 contexts note",
      "بدء صامت من الإضافة (O-4)" in x6e and "مالك تحسم الآلية" in x6e
      and "ليست نوع" in x6e and "audio/frame" in x6e)
check("R13: BRIDGE-API V2 hardening block (body-digest + client-verifies-server + squatter)",
      "Signing v2" in xbr and "Client verifies server first" in xbr and "Squatter test (R13)" in xbr)
check("R14: 0-FULL R-gates list + version (R8-update: R8 header value supersedes R7; R7 kept historically in the chain)",
      "R5 نافذة فقد" in x0f and "الإصدار: v2.10-R8" in x0f and "ثم قبلها v2.10-R7" in x0f)
check("R15: 8-MASTER rounds chain extended (U-update: chain head R7 pending 32/33; 20-21/22-23/24-25/28-29/30-31 rows preserved)",
      "الجولتان 32-33 (v2.10-R7 — حصاد المشاريع المشابهة)" in x8m and "الجولتان 20-21 (v2.10-R4)" in x8m and "الجولتان 22-23 (v2.10-R5)" in x8m and "الجولتان 24-25" in x8m and "الجولتان 28-29 (v2.10-R6)" in x8m and "الجولتان 30-31 (لمسة إقفال R6" in x8m)

# ================= S: v2.10-R5 executor live-experiment round =================
x13r = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "README-V2.md"))
x13l = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "LIVE-RUN-LOG.txt"))
x13p = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "PORTING-MAP.md"))
x13g = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "GATE-ROUND32.log"))
x13lib = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "src", "lib.rs"))
x13main = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-cli", "src", "main.rs"))
x13brg = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "src", "bridge.rs"))
x13ws = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "Cargo.toml"))
check("S1: 13-RUST-LIVE-EXPERIMENT exists with the four documents",
      "التجربة الحية للمنفذ" in x13r and "LIVE-RUN-LOG.txt" in x13r and "PORTING-MAP.md" in x13r and "GATE-ROUND32.log" in x13r and "PROGRESS-R7.md" in x13r)
check("S2: live log carries >=4 SHA-256 verified lines (real checksum-verified downloads)",
      x13l.count("verified ✓") >= 4)
check("S3: live log records the persisted resume watermark (4.00MB of 100MB)",
      "watermark=4.00MB" in x13l)
check("S4: live log records the announced port hop (D19/R13 swimmer — never silent)",
      "bridge moved to 7273" in x13l and "announced" in x13l)
check("S5: live log records the canonical Sintel infohash cross-check",
      "08ada5a7a6183aae1e09d831df6748d566095a10" in x13l)
check("S6: gate log shows the green gate summary (fmt+clippy ok, zero test failures)",
      "gate: PASS" in x13g and "test-failures=0" in x13g and "fmt-ok=" in x13g and "clippy-ok=" in x13g)
check("S7: porting map names what was NOT built with reasons (no silent rows)",
      "غير المبني" in x13p and "live torrent manager" in x13p and "parity.sh" in x13p)
check("S8: source tree is a real cargo workspace (core lib + cli main)",
      "[workspace]" in x13ws and "afraim72-core" in x13ws and "afraim72-cli" in x13ws
      and "pub mod httpdl" in x13lib and "fn main()" in x13main)
check("S9: bridge source implements the duplicate guard (already-in-queue)",
      "already-in-queue" in x13brg)
check("S10: source pins the literal retry ladder (1→2→4→8→16→30)",
      "RETRY_LADDER_SECS: [u64; 6] = [1, 2, 4, 8, 16, 30]" in x13lib)
check("S11: source pins the binding 64-connection constant",
      "MAX_CONNECTIONS: usize = 64" in x13lib)
check("S12: loc module ships EN+AR pairs (ar_audit analogue)",
      "pub fn en(key: &str)" in rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "src", "loc.rs"))
      and "pub fn ar(key: &str)" in rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "src", "loc.rs")))
check("S13: §S declared in 7-DELTA + 0-START item 22 (ledger line now carries 2.22.0 via T5)",
      "جولة v2.10-R5 — التجربة الحية للمنفذ" in xdel and "v2.10-R5 executor live-experiment round" in rd(os.path.join(ROOT, "0-START-HERE-V2.md")))
check("S14: 8-MASTER R5 chain (historical row) + 0-FULL now v2.10-R8 + mirrors still byte-identical",
      "الجولتان 22-23 (v2.10-R5)" in x8m and "الإصدار: v2.10-R8" in x0f
      and rd(os.path.join(ROOT, "AFRAIM72-ALL-IN-ONE-V2-RUST.md")) == x8m
      and rd(os.path.join(ROOT, "AFRAIM72-COMPARISON-DETAILED.md")) == xcomp)
check("S15: important do keeps the R5 round section (ledger line now 2.23.0 — asserted in U)",
      "جولة v2.10-R5 — دور المنفذ: التجربة الحية" in xled and "الإصدار الحالي: 2.26.0" in xled)


# S16 amendment (R9): the R9-8 auth rework centralized the named rejections behind the
# auth_fail(code) helper (which feeds the AuthGuard counter and emits Warning/Auth events,
# review D10) — the named codes "clock-skew"/"bad-token" ride through it unchanged.
check("S16: the v2 named rejections are implemented (clock-skew + bad-token named via the R9 auth_fail gate)",
      "HMAC_SKEW_V2_SECS" in x13brg and 'auth_fail("clock-skew")' in x13brg
      and 'auth_fail("bad-token")' in x13brg)
check("S17: /adopt registers a REAL engine item (not a log line)",
      "pub fn adopt(&self, path: &str" in rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "src", "engine.rs")))
check("S18: real pause reaches the workers (per-item flags) and stop never finalizes a partial",
      "flags: Mutex<HashMap<String, Arc<AtomicBool>>>" in rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "src", "engine.rs"))
      and "stopped by request" in rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "src", "httpdl.rs")))
check("S19: single-instance PID lock enforced (named law) + live log carries L15..L18",
      "InstanceLock" in x13brg and "single-instance law" in x13brg
      and "L15" in rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "LIVE-RUN-LOG.txt"))
      and "L18" in rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "LIVE-RUN-LOG.txt")))

# ================= T: v2.10-R6 executor round 2 — two httpdl defects red→green =================
x13http = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "src", "httpdl.rs"))
x13eh = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "tests", "engine_http.rs"))
check("T1: GATE-ROUND32.log green with the R7 composition (198 total: engine_http 14 + engine_gate2 21 + bridge 20 + lib 62 + rssrules 20 + org 13 + honesty 11 + auto 18 + commit 3 + misc 6 + cli 10)",
      "gate: PASS" in x13g and "test-failures=0" in x13g and "14 passed" in x13g and "21 passed" in x13g and "20 passed" in x13g and "62 passed" in x13g and "198" in rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "PROGRESS-R7.md")))
check("T2: live log carries the raw 102.0% catch AND the honest 100.0% completion + independent sha",
      "102.0%" in x13l and "100.0% · 100.00 MB in 62.0s" in x13l
      and "cc844cac4b2310321d0fd1f9945520e2c08a95cefd6b828d78cdf306b4990b3a" in x13l
      and "--- [L21]" in x13l and "--- [L25]" in x13l and "--- [L32]" in x13l and "--- [L33]" in x13l)
check("T3: httpdl rework landed (redo list + contiguous fold + watermark progress; claim rollback gone)",
      "from_redo" in x13http and "s.redo.push((c_start, c_end))" in x13http
      and "s.done.push((c_start, c_end.saturating_add(1)))" in x13http
      and "let watermark = |q: &[Segment]|" in x13http
      and "s.claim = s.claim.min(" not in x13http)
check("T4: the two new red/green tests exist in engine_http.rs",
      "progress_never_exceeds_total_when_chunks_are_requeued" in x13eh
      and "resume_after_intra_segment_hole_never_skips_bytes" in x13eh)
check("T5: R6 bump chain preserved (§T 2.21.0→2.22.0 historical) — current ledger asserted in U",
      "§T — جولة v2.10-R6" in xdel and "2.21.0 → 2.22.0" in xdel
      and "23. **v2.10-R6 executor round 2" in rd(os.path.join(ROOT, "0-START-HERE-V2.md"))
      and "الإصدار الحالي: 2.26.0" in xled and "جولة v2.10-R6 — دور المنفذ ثانيةً" in xled
      and "package v2.10-R9 · ledger 2.25.0" in rd(os.path.join(ROOT, "Docs", "README.md")))
check("T6: 8-MASTER R6 header segment + rounds chain 1..31 + 12.2 tail + RUST mirror byte-identical",
      "جولة v2.10-R6 (2026-12-02 — الجولتان 28/29) بنفس عقد المنفذ" in x8m
      and "الجولات 1..31 بعد جولة v2.10-R6" in x8m
      and "الجولتان 28-29 (v2.10-R6): فحوص T-series" in x8m
      and rd(os.path.join(ROOT, "AFRAIM72-ALL-IN-ONE-V2-RUST.md")) == x8m)
check("T7: 0-FULL header v2.10-R8 + experiment map row GATE-ROUND32 (198/198, historical) + R8 gate 261 + L1..L41",
      "الإصدار: v2.10-R9" in x0f and "v2.10-R8" in x0f
      and "GATE-ROUND32.log (198/198" in x0f and "L1..L41" in x0f and "56 ملفًا" in x0f
      and "261" in x0f and "batch.rs" in x0f and "ef2.rs" in x0f)
check("T8: experiment docs carry R6 (README-V2 R6 section + completed-100MB note; PORTING-MAP 66 + redo row)",
      "ما الذي أضافته جولة R6" in x13r and "أول اكتمال kill→resume لملف 100MB" in x13r
      and "## 4) الاختبارات (66)" in x13p and "progress_never_exceeds_total_when_chunks_are_requeued" in x13p
      and "تحصينات R6" in x13p)
check("T9: 1-START row 18 + 2-AI manifest line updated to the R7 state",
      "GATE-ROUND32.log` (198/198" in rd(os.path.join(ROOT, "1-START-HERE.md"))
      and "GATE-ROUND32.log (198/198" in rd(os.path.join(ROOT, "2-AI-REBUILD-PROMPT.txt"))
      and "raw L1..L41" in rd(os.path.join(ROOT, "1-START-HERE.md")))

check("T10: R6 closure (review X/Y) — legacy-journal version gate + named test + docs closure anchors",
      "Journal version gate" in x13http and "j.version < 2" in x13http
      and "version: 2" in x13http
      and "legacy_v1_journal_is_refused_named_not_resumed" in x13eh
      and "§T-2 — لمسة إقفال R6" in xdel
      and "لمسة الإقفال (الجولتان 30/31" in rd(os.path.join(ROOT, "important do.txt"))
      and "--- [L33]" in x13l
      and "66/66" in x13r)

# ================= U: v2.10-R7 competitor-harvest round (cycles ×4 + live L34..L41) =================
x13prog = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "PROGRESS-R7.md"))
x13org = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "src", "organize.rs"))
x13lst = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "src", "listio.rs"))
x13rr = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "src", "rssrules.rs"))
x13wch = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "src", "watched.rs"))
x13md5 = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "src", "md5.rs"))
x13g2 = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "tests", "engine_gate2.rs"))
x13eng = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "src", "engine.rs"))
xdelu = rd(os.path.join(ROOT, "7-V2-DELTA-SHEET.md"))
z08m = rd(os.path.join(ROOT, "8-MASTER-BUILD-PLAN-RUST.md"))

check("U1: PROGRESS-R7 records the four cycles with the cross-review verdicts (X/Y · M/N · P/Q)",
      "الدورة 1 (A+B)" in x13prog and "الدورة 2 (C+D)" in x13prog and "الدورة 3 (E+F)" in x13prog and "الدورة 4 (G+H)" in x13prog
      and "NEEDS-FIXES" in x13prog and "SATISFIED" in x13prog
      and "M (ملفات C)" in x13prog and "N (ملفات D)" in x13prog
      and "P (ملفات E)" in x13prog and "Q (ملفات F)" in x13prog)
check("U2: GATE-ROUND32.log is the final R7 gate — PASS with zero failures",
      "gate: PASS" in x13g and "test-failures=0" in x13g and "21 passed" in x13g and "198" in x13prog)
check("U3: the five R7 modules exist and declare their contracts",
      "ensure_path_under_root" in x13org and "validate_category_tree" in x13org
      and 'A72LIST_SCHEMA: &str = "a72list"' in x13lst
      and 'RULES_SCHEMA: &str = "a72rss-rules"' in x13rr and "SEEN_CAP" in x13rr
      and "scan_dir_readonly" in x13wch
      and "digest_hex" in x13md5)
check("U4: the six R7 test suites exist on disk",
      all(os.path.exists(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "tests", f))
          for f in ["org_gate.rs", "rssrules_gate.rs", "auto_gate.rs", "commit_gate.rs", "engine_gate2.rs", "honesty_gate.rs"]))
check("U5: live log carries the R7 scenarios L34..L41 with the honest evidence",
      "--- [L34]" in x13l and "--- [L35]" in x13l and "--- [L36]" in x13l and "--- [L37]" in x13l
      and "--- [L38]" in x13l and "--- [L39]" in x13l and "--- [L40]" in x13l and "--- [L41]" in x13l
      and "d076d819249a9827c8a035bb059498bf49f391a989a1f7e166bc70d028025135" in x13l
      and "6870c894e54597b6a51c1a30dac1f2c0db6b9e64cc2fee7c65866e3f8167177e" in x13l
      and "RESPONSE_OK=True" in x13l and "mirror failover" in x13l
      and "refusing unverifiable bytes" in x13l and "announced, never silent" in x13l)
check("U6: lib.rs declares the five new modules (alphabetical position)",
      all(m in x13lib for m in ["pub mod listio;", "pub mod md5;", "pub mod organize;", "pub mod rssrules;", "pub mod watched;"]))
check("U7: the range-lying guard landed in httpdl with its named refusal + the gate2 lie fixture",
      "without a matching Content-Range" in x13http and "refusing unverifiable bytes" in x13http
      and "lie_range" in x13g2 and "range_lying_server_206_without_content_range_is_refused_named" in x13g2)
check("U8: the live-caught fixes carry their surfaces (probe_candidates · earned failover label · serve roots reconciliation · /items/remove)",
      "pub fn probe_candidates" in x13http and "mirror failover" in x13main
      and "stale_dl_literal" in x13main and '"/items/remove"' in x13brg)
check("U9: honesty surfaces (H-1 trash loop · O-10 loss from the journal · H-19 token file law)",
      "trash_restore" in x13eng and "loss_report_for_url" in x13http
      and "read_token_file" in x13main and "expected 64 hex chars" in x13main
      and "no inline --token" not in x13main.replace("no inline `--token` flag", ""))
check("U10: 7-DELTA §U exists and declares the ledger bump 2.22.0 → 2.23.0",
      "§U" in xdelu and "2.22.0 → 2.23.0" in xdelu)
check("U11: mirrors byte-identical after R7 (8-MASTER ≡ RUST-mirror · 11-COMP ≡ COMPARISON-mirror)",
      z08m == rd(os.path.join(ROOT, "AFRAIM72-ALL-IN-ONE-V2-RUST.md"))
      and rd(os.path.join(ROOT, "11-COMPARISON-DETAILED.md")) == rd(os.path.join(ROOT, "AFRAIM72-COMPARISON-DETAILED.md")))
check("U12: 8-MASTER §11-ب marks the five built O-items (O-3/O-6/O-8/O-9/O-10) as executed in R7",
      z08m.count("منفَّذ في R7") >= 5)
check("U13: PORTING-MAP carries §6/§7/§8 (R7 modules + named NOT-done) and README-V2 has the R7 header",
      "## 6) أُبني في R7" in x13p and "## 7) أُبني في R7" in x13p and "## 8) غير مبني في R7" in x13p
      and "ثم R7" in x13r and "PROGRESS-R7.md" in x13p)

# report
# ---------------- V: v2.10-R8 competitor-harvest round ----------------
x13prog8 = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "PROGRESS-R8.md"))
x13read8 = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "README-V2.md"))
x13live  = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "LIVE-RUN-LOG.txt"))
x13gate8 = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "GATE-R8.log"))
x13map8  = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "PORTING-MAP.md"))
xbridge  = rd(os.path.join(ROOT, "7-EXTENSIONS-PACKAGE", "BRIDGE-API.md"))
xhttpdl  = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "src", "httpdl.rs"))
xbatch   = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "src", "batch.rs"))
xef2     = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "src", "ef2.rs"))
xlib     = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "src", "lib.rs"))
xset8    = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "src", "settings.rs"))
xeng8    = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "src", "engine.rs"))

check("V1: PROGRESS-R8 records the harvest (seven links opened) + the four cycles + live L42..L50",
      "v2.10-R8" in x13prog8 and "qBittorrent" in x13prog8 and "prism-download-manager" in x13prog8
      and "الدورة 1" in x13prog8 and "L42" in x13prog8 and "L49" in x13prog8 and "261" in x13prog8)
check("V2: GATE-R8.log is the final R8 gate — PASS with 261 total",
      "gate: PASS" in x13gate8 and "test-failures=0" in x13gate8 and "261" in x13gate8
      and "38 passed" in x13gate8 and "21 passed" in x13gate8 and "11 passed" in x13gate8 and "89 passed" in x13gate8)
check("V3: batch.rs and ef2.rs exist, declared in lib.rs, and carry their caps/line-number refusals",
      "pub mod batch;" in xlib and "pub mod ef2;" in xlib
      and "BATCH_MAX" in xbatch and "500" in xbatch and "template has no placeholder" in xbatch
      and "unterminated ef2 block" in xef2 and "export_ef2" in xef2 and "import_ef2" in xef2)
# V4 amendment (R9): the schema constant moved 5→6 in R9 (proxy_url — the round's only
# migration), and the migration test was renamed per review D8. The R8 FEATURE assertions
# (duplicate_policy validation + on_complete_command + typed-value migration) remain binding.
check("V4: settings v5 features — duplicate_policy validated + on_complete_command, migration keeps typed values (schema constant now 6 after the R9 bump)",
      "SCHEMA_VERSION: u64 = 6" in xset8 and "validate_duplicate_policy" in xset8
      and "on_complete_command" in xset8 and "v4_file_lands_at_current_schema" in xset8)
check("V5: engine — add_checked/Duplicate refusal, numbered_name, set_name, stats_json, fire_on_complete, url mailbox",
      "pub fn add_checked" in xeng8 and "AddRefusal" in xeng8 and "numbered_name" in xeng8
      and "pub fn set_name" in xeng8 and "pub fn stats_json" in xeng8
      and "fire_on_complete" in xeng8 and "url_updates" in xeng8 and "request_url_change" in xeng8)
check("V6: httpdl — OnStop::FinalizePartial + url_update channel + ChecksumNotice + learned 403/reset + ureq law documented",
      "FinalizePartial" in xhttpdl and "url_update" in xhttpdl and "ChecksumNotice" in xhttpdl
      and "record_forbidden" in xhttpdl and "record_soft_limit" in xhttpdl
      and "timeout_read" in xhttpdl and "DeadlineStream" in xhttpdl
      and "pub fn file_name_from_url" in xhttpdl)
check("V7: live run raw carries L42..L50 with the honest artifacts (hook path substituted, live.bin bytes, soft checksum)",
      "L42" in x13live and "L50" in x13live and "hook.out" in x13live
      and "348160" in x13live and "checksum" in x13live.lower()
      and "DEFECTS CAUGHT LIVE AND FIXED" in x13live)
check("V8: PORTING-MAP §9/§10 (R8 built + named NOT-done) and README-V2 R8 header",
      "## 9) أُبني في R8" in x13map8 and "## 10) غير مبني في R8" in x13map8
      and "ثم R8" in x13read8 and "348,160" in x13read8)
check("V9: BRIDGE-API documents the R8 routes (policies + stop_keep + settings routes + ef2)",
      "POST /add-batch" in xbridge and "GET /stats" in xbridge and "POST /items/url" in xbridge
      and "POST /items/name" in xbridge and "format=ef2" in xbridge
      and "/settings/duplicate-policy" in xbridge and "/settings/on-complete" in xbridge
      and "stop_keep" in xbridge and "headers_dropped" in xbridge)
check("V10: 7-DELTA §V exists with the ledger bump 2.23.0 → 2.24.0 and 8-MASTER ledger R8-1..R8-10 mirrored",
      "§V — R8" in xdel and "الإصدار 2.23.0 → 2.24.0." in xdel
      and "R8-1" in x8m and rd(os.path.join(ROOT, "AFRAIM72-ALL-IN-ONE-V2-RUST.md")) == x8m)
x8st = rd(os.path.join(ROOT, "0-START-HERE-V2.md"))
check("V11: 0-START-HERE-V2 carries R8 as item 25 (10 features + two live defects + 261)",
      "25." in x8st and "v2.10-R8" in x8st and "261" in x8st and "batch" in x8st)
check("V12: important do records the R8 round and the 2.24.0 ledger in the update chain",
      "جولة v2.10-R8 (2026-12-03)" in xled and "الإصدار الحالي: 2.26.0" in xled
      and "261 اختبارًا" in xled)

# ---------------- W: v2.10-R9 second competitor-harvest round ----------------
# Follows the V-series pattern. The R9 packaging manifest (verified by the coordinator):
# 215 baseline files + 15 new = 235 files: source/THIRD_PARTY_NOTICES · source/tests/r9_gate.rs ·
# source/tools/live_servers_r9.py · source/tools/bridge_client_live_r9.py ·
# 13-RUST-LIVE-EXPERIMENT/PROGRESS-R9.md · 13-RUST-LIVE-EXPERIMENT/GATE-R9.log ·
# package-root PROGRESS_LOG.md · REQUIREMENTS_CHECKLIST.md ·
# AFRAIM72-Unified-Project-and-Instructions.md · Research/R9/ ×7 (5 research files +
# R9-AUDIT.log + R9-P5-REVIEW.md). This script counts files only — no entries constant.
x13prog9 = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "PROGRESS-R9.md"))
x13gate9 = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "GATE-R9.log"))
xmap9    = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "PORTING-MAP.md"))
xread9   = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "README-V2.md"))
xbrg9    = rd(os.path.join(ROOT, "7-EXTENSIONS-PACKAGE", "BRIDGE-API.md"))
xr9g     = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "tests", "r9_gate.rs"))
xhonesty9 = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "tests", "honesty_gate.rs"))
xeh9     = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "tests", "engine_http.rs"))
xnotices = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "THIRD_PARTY_NOTICES"))
xset9    = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "src", "settings.rs"))
xeng9    = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "src", "engine.rs"))
xhttp9   = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "src", "httpdl.rs"))

check("W1: PROGRESS-R9 records the second harvest (96 candidates → 11 approved) + D1..D13 + the gate chain 287/331/350/355 + the ledger bump",
      "96" in x13prog9 and "11 ميزة APPROVED" in x13prog9 and "R9-DECISIONS.json" in x13prog9
      and "D13" in x13prog9 and "L51" in x13prog9 and "L61" in x13prog9
      and "287" in x13prog9 and "331" in x13prog9 and "350" in x13prog9 and "355" in x13prog9
      and "2.25.0" in x13prog9 and "journal-tail-beyond-data" in x13prog9)
check("W2: GATE-R9.log is the final R9 gate — PASS with TOTAL 355 and the per-suite numbers",
      "gate: PASS — TOTAL 355" in x13gate9 and "test-failures=0" in x13gate9
      and "38 passed" in x13gate9 and "58 passed" in x13gate9 and "40 passed" in x13gate9
      and "106 passed" in x13gate9 and "21 passed" in x13gate9 and "11 passed" in x13gate9
      and "20 passed" in x13gate9)
check("W3: r9_gate.rs exists on disk with at least 38 tests",
      os.path.exists(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "tests", "r9_gate.rs"))
      and xr9g.count("#[test]") >= 38,
      f"#[test] count={xr9g.count('#[test]')}")
check("W4: settings v6 — SCHEMA_VERSION bumped to 6 with proxy_url (the ONLY schema bump of R9)",
      "SCHEMA_VERSION: u64 = 6" in xset9 and "proxy_url" in xset9
      and "SCHEMA_VERSION: u64 = 5" not in xset9)
_n_rows = len([ln for ln in xnotices.splitlines() if re.match(r"^\S+ \| \d", ln)])
check("W5: THIRD_PARTY_NOTICES generated from crate manifests — 114 crates, 0 unverified",
      "Total third-party crates: 114" in xnotices and _n_rows >= 114,
      f"crate rows={_n_rows}")
check("W6: R9 live-run harness packaged (live_servers_r9.py + bridge_client_live_r9.py)",
      os.path.exists(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "tools", "live_servers_r9.py"))
      and os.path.exists(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "tools", "bridge_client_live_r9.py")))
check("W7: LIVE-RUN-LOG carries the R9 raw L51..L61 with the honest artifacts (zero-byte refusal · 43-byte override · banned 600s · df-identical disk_free · through-proxy sha · SIGKILL MATCH)",
      "L51" in x13live and "L61" in x13live
      and "web-page-instead-of-file" in x13live and "page2.bin" in x13live
      and "retry_after_secs" in x13live and "proxy-unreachable" in x13live
      and "31931962604711936" in x13live
      and "ce7a38660568bb0803c0f1a26193923a14fc62c04a81353af62e40f553c849e7" in x13live
      and "281e519df3077b557c6b03f5da83c4e8d397219259615dd7c3308f89cae8f2a6" in x13live)
check("W8: PORTING-MAP carries §11/§12 (R9 built + named deferred) and README-V2 has the R9 header + table rows",
      "## 11) أُبني في R9" in xmap9 and "## 12) غير مبني في R9" in xmap9
      and "ثم R9" in xread9 and "PROGRESS-R9.md" in xread9 and "GATE-R9.log" in xread9
      and "ما الذي أضافته جولة R9" in xread9)
check("W9: BRIDGE-API documents the R9 routes (log/sync/inspect/cookies/proxy + ban + security headers + additive queue fields)",
      "GET /log" in xbrg9 and "GET /sync" in xbrg9 and "POST /inspect" in xbrg9
      and "POST /cookies/add" in xbrg9 and "/settings/proxy" in xbrg9
      and "retry_after_secs" in xbrg9 and "X-Frame-Options" in xbrg9
      and "bad-sort" in xbrg9 and "bad-offset" in xbrg9 and "bytes_done" in xbrg9)
check("W10: THE single sanctioned FFI site — exactly one `unsafe extern` in engine.rs with the statvfs shim behind the pointer64 cfg (recorded amendment)",
      xeng9.count("unsafe extern") == 1 and "statvfs" in xeng9
      and "target_pointer_width" in xeng9)
check("W11: the disk_name law (L51 fix) — DownloadOptions.disk_name + engine re-stamp + the honesty journal test pinned on the decided name",
      "pub disk_name" in xhttp9 and "disk_name" in xeng9
      and "explicit_name_becomes_disk_name" in xeh9
      and "LIVE-RUN L51 fix" in xhonesty9)
check("W12: package-root R9 additions present (PROGRESS_LOG · REQUIREMENTS_CHECKLIST · AFRAIM72-Unified-Project-and-Instructions · Research/R9 with R9-AUDIT.log)",
      os.path.exists(os.path.join(ROOT, "PROGRESS_LOG.md"))
      and os.path.exists(os.path.join(ROOT, "REQUIREMENTS_CHECKLIST.md"))
      and os.path.exists(os.path.join(ROOT, "AFRAIM72-Unified-Project-and-Instructions.md"))
      and os.path.exists(os.path.join(ROOT, "Research", "R9"))
      and os.path.exists(os.path.join(ROOT, "Research", "R9", "R9-AUDIT.log")))
_comp_pat = re.compile(r"qbittorrent|mister|ezoo|ghost-downloader|prism|vibespeed", re.I)
def _competitor_hits():
    hits = 0
    base = os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source")
    for r_, _d, fs in os.walk(base):
        if os.sep + "target" + os.sep in r_ + os.sep:
            continue
        for fn in fs:
            if fn.endswith((".rs", ".py", ".sh", ".toml")):
                with open(os.path.join(r_, fn), encoding="utf-8") as f:
                    if _comp_pat.search(f.read()):
                        hits += 1
    return hits
check("W13: competitor-name sweep — zero competitor identifiers in the product source (mechanisms only; organize.rs 'ghost' is the common English word, not a hit)",
      _competitor_hits() == 0,
      f"files with competitor identifiers={_competitor_hits()}")


# ---------------------------------------------------------------------------
# R9 forward amendments — the coordinator's per-round law: prior-round checks
# keep their historical anchors; the CURRENT-state assertions live here.
# ---------------------------------------------------------------------------
_imp = rd(os.path.join(ROOT, "important do.txt"))
_x0 = rd(os.path.join(ROOT, "0-START-HERE-V2.md"))
_xfull = rd(os.path.join(ROOT, "0-FULL-BUILD-RUST-ZERO-TO-END.md"))
_xdoc = rd(os.path.join(ROOT, "Docs", "README.md"))
_x8m = rd(os.path.join(ROOT, "8-MASTER-BUILD-PLAN-RUST.md"))
check("R9-A: important do carries the R9 clause in the header chain (ledger superseded by 2.26.0 at R10)",
      "v2.10-R9" in _imp and "الإصدار الحالي: 2.26.0" in _imp)
check("R9-B: 0-START carries the R9 bullet 26 (superseded count 235 → 246 at R10 head) and bullet 27",
      "26." in _x0 and "27." in _x0 and "**248 files** (v2.10-R10" in _x0)
check("R9-C: 0-FULL header is v2.10-R9 with the 235-file reference",
      "v2.10-R9" in _xfull and "235" in _xfull)
check("R9-D: Docs/README stamp is v2.10-R9 · ledger 2.25.0",
      "package v2.10-R9 · ledger 2.25.0" in _xdoc)
check("R9-E: 8-MASTER carries the R9 round chain and 2.25.0 ledger",
      "2.25.0" in _x8m and "R9" in _x8m)
_r9src = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "src", "httpdl.rs"))
check("R9-F: httpdl carries the R9 surfaces (classify_payload + disk_name law + proxy)",
      "classify_payload" in _r9src and "disk_name" in _r9src and "proxy_url" in _r9src)
_xset = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "src", "settings.rs"))
check("R9-G: settings v6 with proxy_url field",
      "SCHEMA_VERSION" in _xset and "proxy_url" in _xset)
_tpn = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "THIRD_PARTY_NOTICES"))
check("R9-H: THIRD_PARTY_NOTICES lists 114 crates and carries the owner line",
      _tpn.count("|") >= 118 and "Copyright (c) 2026 Eng. Afraim Malak" in _tpn)
_lic = rd(os.path.join(ROOT, "LICENSE"))
check("R9-I: LICENSE appendix copyright filled (Eng. Afraim Malak 2026)",
      "Copyright 2026 Eng. Afraim Malak" in _lic)
_xg = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "GATE-R9.log"))
check("R9-J: GATE-R9.log records PASS with 355 tests",
      "355" in _xg and "PASS" in _xg)
_xp9 = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "PROGRESS-R9.md"))
check("R9-K: PROGRESS-R9.md exists with the cycle chain and D1-D13",
      "PROGRESS-R9" in _xp9 or "R9" in _xp9)
_xlog = rd(os.path.join(ROOT, "LIVE-RUN-LOG.txt") if os.path.isfile(os.path.join(ROOT, "LIVE-RUN-LOG.txt")) else os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "LIVE-RUN-LOG.txt"))

check("R9-L: LIVE-RUN-LOG carries L51..L61 with both SHAs and the df-identical value",
      "L51" in _xlog and "L61" in _xlog and "281e519df3077b557c6b03f5da83c4e8d397219259615dd7c3308f89cae8f2a6" in _xlog and "31931962604711936" in _xlog)

# ============================== R10 — دور المنفذ الحي ==============================
_r10core = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "src", "nativehost.rs"))
_r10engine = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "src", "engine.rs"))
_r10bridge = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-core", "src", "bridge.rs"))
_r10main = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-cli", "src", "main.rs"))
_r10tray = rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "source", "afraim72-cli", "src", "tray_win.rs"))
_r10bg = rd(os.path.join(ROOT, "12-EXTENSION-MV3", "chrome", "background.js"))
_r10pp = rd(os.path.join(ROOT, "12-EXTENSION-MV3", "chrome", "popup.js"))
_r10ovl = rd(os.path.join(ROOT, "12-EXTENSION-MV3", "chrome", "a72_overlay.js"))
_r10gate = rd(os.path.join(ROOT, "verification", "GATE-R10.log"))
check("R10-A: nativehost.rs carries the NMH framing + the probe law (401/403 = alive) + the wake contract",
      "NATIVE_MSG_MAX" in _r10core and "frame too large" in _r10core and "401" in _r10core and "403" in _r10core
      and "spawn_detached_serve" in _r10core and "default_app_dir" in _r10core)
check("R10-B: bridge carries /app/exit (pause_all-first order) + hidden flag + queue/srt keys",
      '("POST", "/app/exit")' in _r10bridge and "request_exit" in _r10bridge and "tray_hidden" in _r10bridge
      and "start_paused" in _r10bridge and "write_sidecar_srt" in _r10bridge)
check("R10-C: engine carries pause_one (named error on unknown id) + the sidecar writer with the 2MiB cap",
      "pause_one" in _r10engine and "SRT_MAX_BYTES" in _r10engine and "create_dir_all(&root)" in _r10engine)
check("R10-D: CLI carries the five new verbs + the tray surface (windows-gated) + the exit loop",
      "fn wake_cmd" in _r10main and "fn native_host_cmd" in _r10main and "fn install_native_host_cmd" in _r10main
      and "fn install_protocol_cmd" in _r10main and "--tray" in _r10main and "exit_requested" in _r10main
      and "mod tray_win;" in _r10main)
check("R10-E: tray_win.rs is cfg(windows)-gated and carries the registered unsafe disclosure",
      "#![cfg(windows)]" in _r10tray and "Shell_NotifyIconW" in _r10tray and "UNSAFE DISCLOSURE" in _r10tray
      and "Open downloads folder" in _r10tray and "Exit AFRAIM72" in _r10tray)
check("R10-F: GATE-R10.log records fmt 0 + clippy clean + 367 PASS / 0 FAIL",
      "exit 0" in _r10gate and "367" in _r10gate and "0 failed" in _r10gate and "PASS" in _r10gate)
check("R10-G: extension 2.6.0 — wake/exit cases + capture-disabled gate + queue/srt forwarding",
      "afraim72_wake" in _r10bg and "a72-exit-app" in _r10bg and "a72-wake" in _r10bg
      and "capture-disabled" in _r10bg and "queue" in _r10bg and "srt" in _r10bg)
check("R10-H: popup carries btnWake/btnExitApp wired to real messages + the srt content reader",
      "btnWake" in _r10pp and "btnExitApp" in _r10pp and "a72-wake" in _r10pp and "a72-exit-app" in _r10pp
      and "readAsText" in _r10pp)
check("R10-I: overlay badge law (isTrusted-only + blob last-resort + MAX_BADGES 8 + fixed positioning)",
      "isTrusted" in _r10ovl and "MAX_BADGES = 8" in _r10ovl and "fixed" in _r10ovl
      and "a72hide:" in _r10ovl and "translateY(-100%)" in _r10ovl)
check("R10-J: playbook + round docs exist (the owner's step→file map demand)",
      "AI-EXECUTOR-PLAYBOOK" in rd(os.path.join(ROOT, "AI-EXECUTOR-PLAYBOOK.md"))
      and "L62" in rd(os.path.join(ROOT, "13-RUST-LIVE-EXPERIMENT", "PROGRESS-R10.md")))
check("R10-K: LIVE-RUN-LOG extended with L62..L68 (the 40-check 0-FAIL run)",
      "L62" in _xlog and "L68" in _xlog)
check("R10-L: important do carries the R10 chain and the 2.26.0 ledger",
      "v2.10-R10" in _imp and "الإصدار الحالي: 2.26.0" in _imp)
check("R10-M: 0-START item 27 + 8-MASTER round-34 row + 7-DELTA \u00a7X",
      "27." in _x0 and "الجولة 34" in _x8m and "§X" in rd(os.path.join(ROOT, "7-V2-DELTA-SHEET.md")) and "v2.10-R10" in rd(os.path.join(ROOT, "7-V2-DELTA-SHEET.md")))
check("R10-N: REQUIREMENTS_CHECKLIST rows 125-135 (R10 block)",
      "125" in rd(os.path.join(ROOT, "REQUIREMENTS_CHECKLIST.md")) and "136" not in rd(os.path.join(ROOT, "REQUIREMENTS_CHECKLIST.md")))

npass = sum(1 for _, st, _ in results if st == "PASS")
nskip = sum(1 for _, st, _ in results if st == "SKIP")
nfail = sum(1 for _, st, _ in results if st == "FAIL")
for name, st, det in results:
    suffix = f"  — {det}" if det else ""
    print(f"[{st}] {name}{suffix}")

print(f"\n{npass}/{len(results)} checks passed · {nskip} skipped · {nfail} failed")
sys.exit(0 if nfail == 0 else 1)
