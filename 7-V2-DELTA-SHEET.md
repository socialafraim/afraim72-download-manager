# 7-V2-DELTA-SHEET — AFRAIM72 ALL-IN-ONE v1 → v2 (RUST EDITION)
# Authoritative amendment sheet. On any conflict between v1 text and this sheet,
# THIS SHEET WINS. Everything not listed here keeps its v1 binding force.

Revision: 2.6 | Date: 2026-11-30 | Basis: owner decisions D1–D18 (see
8-MASTER-BUILD-PLAN-RUST.md §1) + verified kit audit (agents KIT-PROMPT / UI-REVIEW /
KIT-FIX; automated verification in two rounds (48/48 then 54/54 PASS after the
cross-review); raw log shipped at verification/VERIFY-LOG.txt; rounds v2.1→v2.6 in
§E–§J below).
In-package edit waiver: the important do §8.2 rule («kit files are not modified;
transformations are recorded at build time») governs the FROZEN v1 package. This v2
package is a NEW artifact explicitly authorized by owner decision D15 — its edits are
declared below, and v1 remains frozen in the owner's archive.

--------------------------------------------------------------------------------------
A. AUTHORITY OVERRIDES (v1 texts updated inside this package)
--------------------------------------------------------------------------------------
A1. ANIMATION TIMINGS — 03-ANIMATIONS.md is the single authority (literal src values).
    Corrected inside 02-DESIGN-TOKENS.md §3 (+ authority line) — before→after:
      dlg-pop 260ms→420ms · bar-in 420ms→500ms · dot-pulse 2s→2.2s (small dot 2s) ·
      fade-up 260ms→0.3–0.4s+stagger · ctx-in 160ms→180ms app/160ms Chrome ·
      toast-in 160ms→500ms sent/350ms general · tile-float 3s→4.5s · twinkle 2.4s→3s ·
      card-float 4s→5s · pill-pulse 2s→2.2s · step-pulse 2s→1.8s · hl-pulse 2s→2.2s ·
      spin —→0.8s · blink —→1s steps(1). Unchanged in both: win-in 500ms, arrow-bob
      2.6s, seg-slide 1.6s linear infinite.
    2-AI-REBUILD-PROMPT STAGE 4, 3-AI-EXECUTE rule 4, 4-AI-KICKOFF rule 4 repeat the
    stale 02 numbers → V2 notes prepended to all three declaring 03 authoritative.
A2. CONNECTIONS = 64 (owner STAGE 10 item 1). Stale "32" purged from this package:
      01-MASTER-PROMPT §2.1 (32→64 + note) · §6 shot-2 slider (1–32→1–64) ·
      00-READ-ME M1 · 2-AI-REBUILD STAGE 3 · src connSlider/#maxConn max+value ·
      "8 of 32"→"8 of 64" · CLI "8/32"→"8/64" · app.js template "of 32"→"of 64" ·
      prototype/AFRAIM72-UI.html line 2874 JS template `${p1.conns} of 32` → `of 64`
      (cross-review F1 — the single declared prototype edit; 5-LIVE stays the
      byte-identical v1 mirror).
      Also fixed (cross-review F3/F4): 02-DESIGN-TOKENS §2 Add-URL row 640→780;
      01-MASTER §6 shot-2 640×~620→780×~620; 01 §0 line counts 885→1,124 / 311→365.
    Note (v2.1): numbers inside Research/ (e.g. "32 connections") describe the
    competitor products as researched — they are never our contract constants; the
    kit constants (64) always win per 8-MASTER §0.
A3. MARKUP AUTHORITY = prototype/AFRAIM72-UI.html. v1 src/p1+p2+p3 was a stale split
    (older revision) missing 8 ids referenced by src JS: #bridgeChip, #bridgeTxt,
    #delName, #delGo, #importFile, #langMenuRoot, #langSub, #limBadge — and missing
    #dlg-delete, #lookGrid (10 chips), language submenu (8 languages), real docs link,
    real export/import wiring. All grafted byte-for-byte from prototype (see C).
    After the graft, src and prototype agree; precedence stays prototype→markup.
A4. RUNTIME = RUST (owner D5). 01-MASTER-PROMPT §1 rows re-platformed:
      App framework: ".NET 8 + WPF (or Avalonia later)… WebView2" →
        "Rust: afraim72-ui (tao + wry WebView2 shell) — markup re-platform allowed,
         pixel-faithful" (rule §0.3 kept).
      Torrent: "MonoTorrent (file selection + DHT)" →
        "AFRAIM72 BT engine — first-party (DHT, magnet, picker)".
      yt-dlp: "(bundled, self-updating from GitHub Releases)" →
        "(managed on demand + SHA-256 verified against published sums — owner policy D4)".
      Secrets: "DPAPI (ProtectedData)" → "SecretStore (DPAPI via Win32)".
    01 §5 "BitTorrent via MonoTorrent" → AFRAIM72 BT engine; §9 M4 same;
    00-READ-ME M4 same; 2-AI-REBUILD STAGE 10 §3 parenthetical
    "(MonoTorrent — no helper client)" → "(AFRAIM72 BT engine — first-party, no helper
    client)"; 01 §6 shot-18 About engine chip → "AFRAIM72 BT engine" (the single
    allowed exception to the verbatim-text rule — UI honesty decision, recorded).
    4-AI-KICKOFF "Front-End / WPF developer" → Rust UI engineer (V2 note).
    Note (v2.1): the About engine-chip swap is a BUILD-TIME rule — src/p2_dialogs,
    the prototype markup and the protected shots/18-about.png still render the old
    string verbatim today (protected). When afraim72-ui renders About, the chip text
    is "AFRAIM72 BT engine" per this row; the About pixel-compare waives the
    chip-text difference (the single declared exception, recorded).
A5. MILESTONES = M0→M6 (3-AI-EXECUTE said M0→M5; V2 note corrects; M6 exists in
    01-MASTER §9 / 00-READ-ME §4).
A6. STORAGE — the four a72-* keys (a72-lang/theme/look/clip) are PROTOTYPE-ONLY
    contract. The real product store is the Rust store with schema_version migrations
    + safe deletion (8-MASTER §7 item 4.3). No new localStorage keys in the kit.
A7. ASSISTS POLICY (owner D4, recorded 2026-11-30): helpers are downloaded on demand
    and verified against published SHA-256 sums; measured evidence exists (yt-dlp
    12.5s / FFmpeg 72.8s, cancel works, recheck newer=false). The v1 "bundled,
    self-updating" phrasing is demoted to an OPTIONAL non-default item requiring a new
    explicit owner decision.
A8. TARGET = Windows 10 & 11 primary (owner D11). All installer/packaging contract
    items target Tier 1; Win7/8.1 (F-037/D8) remains deferred LAST and never
    complicates Tier 1.

--------------------------------------------------------------------------------------
B. NEW CONTRACT ITEMS (numbered after v1's STAGE 10 → treat as STAGE 11 scope)
--------------------------------------------------------------------------------------
B1. ED25519 SIGNED SELF-UPDATE (F-017, owner D12): public key in binary; manifest
    schema version/urls/sha256/sig/min-version; signing from CI secrets, never in-tree
    artifacts (AP-8); dual-key grace rotation; keep-previous-until-new-boots. UI:
    "Install and restart" primary button + signature status line in #dlg-upd.
B2. ENGINE DISCIPLINE — Prism-clean behavior spec (owner D12): probe GET Range: 0- as
    first stream; If-Range with stored ETag/Last-Modified and visible "Validating /
    Restarted (file changed)" state; snapshot→fsync→persist journal; per-worker
    clients; per-host connection-limit memory; sparse NTFS preallocation.
B3. ADVERSARIAL TEST SERVER + engine_gate (owner D12): in-repo test server with
    throttle/drops/no-range/416/auth; engine_gate runs red-before-green for every
    engine fix (Phase 2 gate).
B4. STORE MIGRATIONS + SAFE DELETE (owner D12): schema_version + staged migration with
    backup/rollback; scrub/vacuum deletion of removed-item data (answers AP-6/AP-7).
B5. EXTENSION LEAST-PRIVILEGE (owner D12): activeTab + optional_host_permissions +
    per-site opt-in — deliberately unlike MDM's <all_urls> (AP-3). Reviewed before any
    store submission.
B6. MCP SPEC ALIGNMENT (owner D12): align the existing stdio JSON-RPC McpServer with
    the open MCP spec (spec/SDKs MIT); own tool names; agents docs surface (#dlg-docs).
B7. FIRST-PARTY ENGINE UNLOCKS (owner D13): sequential download, per-file priority
    during operation, peer proxy — build directly on AFRAIM72 BT engine (these were
    blockers on MonoTorrent 2.0.7). Plus: live per-tracker state feeding torrentDetails,
    reannounce on IP change, hashing threads, fast-resume.
B8. APPROVED ADDITIONS (owner D14 — the "15 items"; placements per 8-MASTER §6):
    tags+smart lists+per-category save paths · RSS auto-rules+episode filter ·
    watched folders · mirrors+Digest/NTLM · alt-speed clock scheduler+token bucket ·
    supply-chain (SHA-pinned CI, cargo-audit/deny, unsafe deny w/ logged FFI
    exception, fuzz on piece table+parsers on Linux CI/WSL2, SBOM, THIRD-PARTY.md) ·
    benchmark harness (loopback, published methodology) · signed self-update (B1) ·
    WebUI (sync-ordering design + visible recovery states + first-load contract tests,
    AP-5) · MCP alignment (B6) · Hugging Face downloader (GGUF, SHA-256, gated tokens
    via SecretStore) · Win7/8.1 (LAST, Tier-3 toolchain per public rustc docs) ·
    [DEFERRED — owner decision D16, 2026-11-30: leave Telegram, not important now —
    out of all active phases/lists; owner api_id/api_hash supply dropped; scope D10
    kept as reference only] Telegram tool (scope D10 verbatim in 8-MASTER §5) ·
    statistics/execution log from engine (minimon style) ·
    full proxy (UA/Headers/Cookies/Referrer per download + PAC + SOCKS4/5 + encrypted
    DNS).
    DEFERRED (explicit owner decision required): F-033 debrid · F-039 search plugins ·
    F-040 BT power (creation/super-seeding/share-limits) · F-041 IP filters/anonymous.
    REJECTED FOREVER (unchanged): F-042, F-043, F-044, F-045.
B9. NEW UI SURFACES (need owner-approved shots after first build — pattern-consistent
    with the kit): 10th settings tab "rss" · #dlg-hf · #dlg-stats 1000×648 · #dlg-docs · third
    (#dlg-telegram removed from surfaces — deferred per owner decision D16,
    2026-11-30; spec kept as reference in 9-REVIEW ب-7)
    browser-integration card "WebUI" · 4th Progress tab "Torrent" (gated on live
    torrent manager) · #dlg-upd install+signature row.
B10. REPORTING CONTRACT: any completion report = HEAD hashes + raw `test result:` lines
     + raw parity line + PORTING_STATUS diff. Prose without raw output is not evidence.

--------------------------------------------------------------------------------------
C. KIT FILE EDITS APPLIED IN v2 (mechanical, verified 48/48 PASS + cross-review
    checks — raw log: verification/VERIFY-LOG.txt)
--------------------------------------------------------------------------------------
C1. src/p1_shell.html (+10/+10 div balance): bridge chip ids (#bridgeChip/#bridgeTxt);
    export/import real acts (data-act="export-a72"/"export-ef2"/"import-list" +
    hidden #importFile accept=".a72list,.ef2,.txt"); language .langroot/#langMenuRoot +
    #langSub with 8 .ci-l + "All languages & packs…"; real docs anchor
    (github.com/Afraim72#readme); hero toggles #tglSpeed/#limBadge/#tglClip;
    "Layout · Cards" → data-act="toggle-layout".
C2. src/p2_dialogs.html (+13/+13): #dlg-delete dialog (3 .del-opt radios value=
    list/files/both + #delName + #delGo) placed between #dlg-upd and #dlg-cli;
    connSlider max/value 32→64 (#connVal 64); "8 of 32"→"8 of 64"; CLI "8/64".
C3. src/p3_panels.html (+23/+23): "Looks — 10 appearance modes" panel with #lookGrid
    (10 .lookchip: flat/soft/paper/ivory/slate/glass/d3/clay/neon/carbon) next to
    #themeGrid; #maxConn 1–64; ctxmenu Remove → data-act="remove-item"; Settings
    footer OK → data-act="settings-apply".
C4. src/app.js: "of 32"→"of 64"; openRemoveDialog null-guards; applyTheme dark
    remap --accInk:#9CC4F5 + --acc2:#6FB4F5 (restored on light; "v2: dark-contrast
    fix"); toast() escapes msg via esc(); new dispatch `settings-apply` →
    "Settings saved" beside sched-apply.
C5. src/styles-core.css: appended @media (prefers-reduced-motion: reduce) killing the
    10 decorative loops (selectors from literal animation usages) — contract rule
    03 §0.4, previously missing everywhere.
C6. Docs: 00-READ-ME M1/M4; 01-MASTER §1/§2.1/§5/§6-shot2/§6-shot18/§9-M4;
    02-TOKENS §3 (A1); 2-AI-REBUILD (V2 note + STAGE 3 slider + STAGE 9 M4 +
    STAGE 10 §3 parenthetical); 3-AI-EXECUTE (V2 note M0→M6+03 timings);
    4-AI-KICKOFF (V2 note Rust UI engineer); 1-START-HERE (v2 index).
C7. UNTOUCHED (verified byte-identical, 77 files hashed): shots/ (27 png),
    assets/ (3 logos + 42 animation files), Docs/ (4), 5-LIVE-PROTOTYPE-AFRAIM72-UI.html.
    (6-EXTENSIONS-GUIDE.md was listed here in v2.0–v2.1 and is amended since v2.2 —
    see §F4; the count is 77 protected + the amended guide.)
C9. prototype/AFRAIM72-UI.html carries EIGHT declared edits (verified by diff against
    the v1 mirror 5-LIVE-PROTOTYPE to be exactly these lines, nothing else):
    1. pdConns JS template `of 32` → `of 64` (cross-review F1);
    2. Add-torrent subtitle «MonoTorrent» → «AFRAIM72 BT engine» (§J/M3);
    3. About engine-chips row «MonoTorrent» → «AFRAIM72 BT engine» + v2 note (§J/M3);
    4. Browser-integration sub «Connector 2.4.1 — Chrome + Firefox» →
       «Connector 2.5 — Chrome + Edge + Firefox» (§J/M4);
    5. Chrome card sub «Connector 2.4.1» → «Connector 2.5» (§J/M4);
    6. Firefox card sub «Connector 2.4.1» → «Connector 2.5» (§J/M4);
    7. browserctx popup header «Connector 2.4.1» → «Connector 2.5» (§J/M4);
    8. settings sub map «Browser integration — Connector 2.4.1» → «…Connector 2.5» (§J/M4).
C8. Known leftovers documented (not errors): 01-MASTER §6 shot-18 carries the v2
    engine-chip note inline; #hcQueued id dangle pre-exists in pristine kit+prototype
    behind an `if(q)` guard — harmless, left as-is; Docs/README.md still says
    "M0→M5" and references an old filename — protected byte-identical file, waived
    the same way (v2.1 audit note).

--------------------------------------------------------------------------------------
D. VERIFIED BASELINE CARRIED INTO v2 (do not rebuild)
--------------------------------------------------------------------------------------
gate PASS: fmt 0 · clippy 0 · 527 core + 4 UI tests; parity 7/7; commit chain
…f09b06ca→68e8ce26 (branch rust-port under 123456/RUST); 21 ported C# suites
(PORTING_STATUS); wire-level torrent engine + DHT BEP-5 + full magnet e2e green;
FTPS on real TLS; tray; Bridge 7272 HMAC/replay/CORS; ~40 engine-wired RPCs; Loc
1,830 EN/1,831 AR; packaging + SHA256SUMS verified. Named open items: live torrent
manager; tool-update RPCs; real installer (Inno via winget); tray visual capture;
full screen-vs-kit comparison; porting-closure confirmation.
--------------------------------------------------------------------------------------
E. v2.1 AUDIT ROUND (2026-11-30 — owner instruction: full inspection + drop Telegram)
--------------------------------------------------------------------------------------
E1. D16 TELEGRAM DEFERRAL (owner text 2026-11-30: «سيبك من telegram مش مهم دلوقتي»):
    declared edits across 8-MASTER (§1 D10/D16 records · §1 owner-supplies · §4.2
    surface · §5-أ-5 · §6 row 13 status → مؤجَّل · §10-ب P1 · §11 · §12 Phase 2 window
    removed · EN A5/A10), this sheet (B8/B9 above), 9-GUI-UI-REVIEW (item 7 marker +
    P1 notifications) and 2-AI-REBUILD (STAGE 10 §5). Canonical markers: Arabic
    «مؤجَّل بقرار المالك D16 — 2026-11-30» / English [DEFERRED — owner decision D16,
    2026-11-30]. The #dlg-telegram spec text is KEPT as reference everywhere (nothing
    deleted) — it is out of every active list until a new written owner decision.
E2. COVERAGE CLOSURES (audit agent AUDIT-COVERAGE — the 23 unscheduled suggestion
    items are now scheduled): §12 Phase 1 += P1 inputs of §10-ب (8 items) + documented
    cleanup (dead CSS, #ringGrad, innerHTML lint rule) + Narrator/NVDA per-dialog gate;
    §12 Phase 3 += engine items 4.4 in recorded order incl. peer proxy (D13); §12
    Phase 4 += extension least-privilege as its own closure point; §12 Phase 6 (new)
    = §10-ب P2/P3 product items behind written owner decisions; §5-أ-6 += .quota-bar
    visual spec; §11 += 200%-zoom classification + notifications classification fix.
E3. DOC FIXES (audit agent AUDIT-KIT): stale line-count tables corrected to real v2
    numbers (01-MASTER §0 + 00-READ-ME §2: styles-core 279→294 · p1 269→283 · p2
    711→730 · p3 568→583 · app.js 1114→1124); 48/48 citations updated to the final
    54/54 (two rounds); 4-AI-KICKOFF V2 note extended (03-ANIMATIONS authoritative —
    dlg-pop 420ms / bar-in 500ms / dot-pulse 2.2s — and M0→M6 superseding rule 4/9
    stale values); dangling refs fixed (9-REVIEW + 8-MASTER "master §10.11" →
    "10-أ هنا"; 8-MASTER §5-ج REBUILD-PLAN ref marked archived-outside-kit);
    0-START "purged everywhere" now excludes 5-LIVE (declared v1 mirror); §14
    overclaim annotated.
E4. VERIFICATION ROUND 3: verify_v2kit.py extended with the D16/coverage/doc checks
    above; raw output appended to verification/VERIFY-LOG.txt.
--------------------------------------------------------------------------------------
F. v2.2 ROUND TWO (2026-11-30 — owner instruction: add the comparison summary +
   remaining suggestions + gui&ui suggestions + confirm all-Rust buildability +
   review the floating extension and apply the best one + everything in ONE file)
--------------------------------------------------------------------------------------
F1. COMPARISON SUMMARY (CMP-GAP agent + 8-MASTER §1.5 NEW): the owner's quoted
    «الخلاصة المقارنة» inserted as §1.5 — three unique moats (organizational trio /
    first-party engine unlocks sequential + runtime priority + peer proxy vs Ezoo/MDM
    prebuilt engines / trust posture Ed25519 + least-privilege + supply-chain highest
    of the four) + spec-not-code attributions (qBittorrent org layer = spec, GPL
    reason; Prism engine discipline = clean behavioral spec) + fixed rejections
    F-042..F-045 + deferred list (Telegram D16 + research quad + platform/language).
F2. OWNER'S REMAINING SUGGESTIONS (§1.5 closing block): (a) HTML mini-snapshots of
    the three new surfaces — DELIVERED as snapshots/new-surfaces-preview.html
    (RSS 10th settings tab + #dlg-stats + Torrent 4th tab, tokens per §2 verbatim,
    honest-state rules per §9 item 1); (b) zoom 200% left as owner decision (175%
    stays the Tier-1 contract); (c) license D1 recorded OPEN — owner word required.
F3. RUST BUILDABILITY AUDIT (RUST-AUDIT agent + 8-MASTER §9.5 NEW): owner rule
    «اهم حاجه تتاكد ان كل حاجه هتتبني علي rust» verified item-by-item — 63 items
    mapped: 46 high · 14 medium · 3 needs-spike · ZERO .NET/C# dependency · zero
    phantom crates. Spec correction locked: HLS AES-128 = AES-CBC (RFC 8216), NOT
    CTR — engine_gate test required before Phase-1 HLS ships. Six binding one-day
    spikes registered (PAC engine · NTLM via sspi · RAR via unrar FFI + unsafe
    ledger · balloon/toast AUMID · OLE drag-to-desktop · Win7 Tier-3 toolchain).
    Binding conditions: librqbit stays recorded fallback (D6) · FFI-exception
    ledger never violated (unrar + unified win32 module only) · WebUI/extension
    stay RPC-thin presentation surfaces.
F4. EXTENSION REVIEW APPLIED (EXT-REVIEW agent + 6-EXTENSIONS-GUIDE §14 NEW + the
    nine amendments declared in its §14.4 — resolves delta C7): guide upgraded
    Connector 2.4.1 → 2.5; new §0 permission model (MV3 · activeTab + storage +
    contextMenus + nativeMessaging static, optional_host_permissions only, per-site
    opt-in SitePermissionStore, <all_urls> REJECTED FOREVER, red/green manifest gate);
    §2 bridge = extension ⇄ afraim72-host (Rust native messaging, HKCU per-user,
    in-house stdio framing §7-4.9) ⇄ loopback 7272 HMAC end-to-end; host = primary
    app launcher, afraim72:// + IDM-style helper = fallback (§13-1 browser-completes
    guarantee kept verbatim); §6.3 + checklist 8/9 amended; §13-8 pairing wizard +=
    host step; §13-9 self-update repealed → store-signed only (CWS/Edge Add-ons/AMO,
    AMO-signed XPI sideload, AP-8 lesson); Edge added Tier-1. All §3–§12 UI laws
    unchanged. Build-time verification tasks for the executor: Firefox MV3 optional
    host-permission parity + per-browser native-messaging manifest keys.
    Plus two declared v2 notes killing stale claims in kit docs: 2-AI-REBUILD STAGE 6
    (Connector 2.5 amendment block + Chrome/Edge/Firefox cards) and 01-MASTER-PROMPT
    (§1 Extension row + Browser-bridge v2 note + §4 allowed-sites note).
F5. VERIFICATION ROUND 4: verify_v2kit.py extended with the §1.5/§9.5/§14/snapshots
    checks; raw output appended to verification/VERIFY-LOG.txt.

=========================================================================================
G. v2.3 FINAL ROUND — المراجعة الشاملة النهائية (2026-11-30)
=========================================================================================
أساس الطلب (نص المالك): «وخد وقتك في التفكير واستخدم اكتر agent للشغل والتنفيذ
والمراجعه ولو في اي اقتراحات قولها ... وفي الاخر اعمل مراجعه شامله عن كل حاجه وحطهم
وجمعهم في ملف واحد».
- الوكلاء (قراءة-تحقق فقط، لا تعديل منهم): AUDIT-ZIP (سلامة الحزمة: 8/8) ·
  AUDIT-COVERAGE-FINAL (مصفوفة متطلبات R1..R20: 19/20 PRESENT — فجوة وحيدة R8) ·
  COMPARE-V1-V2 (مقارنة v1→v2 نهائية: 8/9 OK والباقي تسوية عدّية) · GUI-EXT-FINAL
  (gui&ui 6/6 · لقطة PASS بعيب واحد · إكستنشن 6/6) — والتعديل بالمنسق + تحقق آلي
  (الجولة الخامسة؛ اللوج الخام في verification/VERIFY-LOG.txt داخل الحزمة).
- G1. لقطة الإحصاءات: الليبل كان «#dlg-stats · 640px» والكونتراكت الملزم 1000×648
      (§4.2 · §6 صف 14 · 9-GUI ب-9) → صار «#dlg-stats · 1000×648 · RTL · عرض مصغّر» —
      الرندر مصغَّر عمدًا لصفحة المعاينة والليبل يصرّح بحجم الكونتراكت الحقيقي (نفس
      نمط السطح 1: «Settings 1100×706»).
- G2. «Ctrl+A تحديد الكل» دخلت سطر كونتراكت لوحة المفاتيح §5-أ-8 — كانت مسجّلة في
      10-ب وفي (هـ)-3 من 9-GUI لكن غايبة عن سطر §5 الملزم (تعارض داخلي رفعه
      GUI-EXT-FINAL).
- G3. Fallback المُثبِّت المكتوب نزل بندًا رسميًا في §13 (install.ps1 / uninstall.ps1
      + تسجيل HKCU Uninstall بنفس مفاتيح Inno + نفس سؤال الاحتفاظ ببيانات التنزيل)
      ونصف سطر في ملحق EN ‏A9 — دي كانت الفجوة الوحيدة في مصفوفة التغطية (R8).
- G4. توضيح في ‏6-EXT ‏14.1: ‏C-04 qBittorrent بلا إكستنشن متصفح أصلًا — خارج مقارنة
      الإكستنشن بنيويًا؛ إدراجه للاكتمال فقط (المقارنة الفعلية: دليل v1 + C-01
      Ezoo + C-02 MDM + C-06 Prism).
- G5. تسوية عدّية موثقة (لا محتوى): «114 ملفًا» في سجل جولة 2 هي 114 مدخل zip =
      103 ملفًا + 11 مدخل مجلدات — بنفس منطق v1 ‏(102 مدخلًا = 94 ملفًا + 8 مدخلات
      مجلدات). السجلات اللاحقة تكتب «مدخلًا» للدقة.
- G6. ترقية الإصدار 2.2 → 2.3 (رأس 8-MASTER · رأس هذه الورقة · 0-START بند 10) +
      VERIFICATION ROUND 5: سكربت التحقق مُمدَّد بستة فحوص §G وفحصا رأسَي الإصدار
      اتحدّثا — النتيجة الخام appended في verification/VERIFY-LOG.txt داخل الحزمة.
=========================================================================================
H. v2.4 OWNER-DECISION ROUND — جولة قرارات المالك (2026-11-30: «اعمل دول»)
=========================================================================================
أساس الطلب: المالك ردّ بكلمة «اعمل دول» على لائحة القرارات المفتوحة (زوم 200% · الرخصة
D1 · التزويدات اللاحقة) — يعني: تبنّي ترشيحات التنسيق الثلاثة بالحرف. والطلب ذاته كرّر
«استخدم اكتر agent» و«مراجعه شامله في ملف» و«مقارنة تفصيلة تفصيلة».
- H1. **D1 محسومة = Apache-2.0**: grant براءات صريح (أقوى من MIT لمنتج تجاري محتمل)،
      متوافقة مع الستاك permissive المتحقق (librqbit Apache-2.0 · wreq Apache-2.0 ·
      yt-dlp Unlicense...)؛ qBT-derived يظل spec-not-code فلا تلويث GPL. MIT رُفضت
      كبديل أبسط. تنفيذ فعلي: ملف LICENSE (النص الأصلي 202 سطرًا من apache.org) دخل
      الحزمة + يُسجَّل license في Cargo.toml وTHIRD-PARTY.md من أول release.
- H2. **D17 سياسة الزوم**: 175% كونتراكت Tier 1 ملزم؛ الـ200% مؤجل — نقطة إعادة
      القرار الوحيدة = بعد ما Phase 1 يثبت استراتيجية rem (المقياس الشائع Win10/11
      هو 125–150%؛ canvas بـdevicePixelRatio — §10-ب). لا تنفيذ ذاتي للـ200%.
- H3. **D18 مراسى التزويدات اللاحقة** (الفتح بأمر المالك فقط): (أ) قياس السرعة:
      `https://speed.cloudflare.com/__down` متتحقق HEAD 200 يوم 2026-11-30 من بيئة
      التنسيق + `speed.hetzner.de` testfiles anchor بانتظار تحقق لايف (ما ردّش من
      بيئة التنسيق)؛ (ب) التوزيع: winget + GitHub Releases أولًا ثم Microsoft
      Store/MSIX؛ (ج) Authenticode: OV أولًا، EV لاحقًا (SmartScreen أسرع، أغلى).
      §1 وA10 اتحدثوا بالحالة الجديدة.
- H4. **المقارنة التفصيلية نزلت ملفًا**: `11-COMPARISON-DETAILED.md` (274 سطرًا وقت
      v2.4 — صارت 282 بعد بلوك التحقق الخارجي في §I؛ 8 أقسام) — بطاقات هوية الخمسة +
      مصفوفة §3 بـ34 صف بيانات × 5 منتجات (التصريح «28 بعدًا» كان من صياغة v2.4
      ومصحح في §J/J9) + ملفات لكل منافس +
      الأعمدة الثلاثة بالاستشهادات + صدق الفجوات (13 فجوة بقراراتها) + سجل
      تبني/رفض/إرجاء (20 صفًا) + حكم نهائي. بوكيل COMPARE-DEPTH من المصادر المحلية
      فقط، كل ادعاء منافس باستشهاد وتصنيف دليل (VERIFIED/CORROBORATED/
      UNVERIFIED-marketing كما في research-notes). تصحيح صدق مهم سجّله الوكيل:
      qBittorrent يملك فعليًا sequential/أولوية-ملف على libtorrent — ركيزتنا الثانية
      مبنية على افتقار منافسي الـHTTP الثلاثة (Ezoo/MDM/Prism) للطبقات دي فوق محركنا
      الأَوّني (صياغة §1.5 متسقة مع ده)، وqBT نفسه لا HTTP-DM ولا إكستنشن (G4).
- H5. **§12 المراجعة الشاملة** دخلت 8-MASTER (كل حاجة في المكان الواحد: الحالة +
      القرارات + سجل الجولات + الركائز + اقتراحات جديدة للمالك + المفتوح الباقي).
- H6. **تحديثات الاتساق**: رأس 8-MASTER والورقة دي = 2.4 · 0-START بند 11 · سطر
      «اقتراحاتي المتبقية» في §1.5 اتقلب من [مفتوح] إلى [مُحسوم D17/D1] · §11 زوم
      اتوسم بمحسوم D17 · A10 (EN) اتحدث.
- H7. VERIFICATION ROUND 6: السكربت مُمدَّد بفحوص §H (الإصدار 2.4 · D17/D18 markers ·
      LICENSE الأصلي · 11-COMPARISON بأقسامه · §12) — النتيجة الخام appended في
      verification/VERIFY-LOG.txt داخل الحزمة.
=========================================================================================
I. v2.5 ROUND SEVEN — تنفيذ (5) الأعمدة الثلاثة + دوسيه التورنت (2026-11-30)
=========================================================================================
أساس الطلب: المالك أمر بتنفيذ بند (5) «الأعمدة الثلاثة — إثبات يقف مكانًا لا يشغله
أحد (8-MASTER §1.5)» + «ركز علي التورينت وازاي اتبنى ومبني علي ايه ولو في حاجه
بيشتغل بيها يننزل librqbit وyt-dlp وffmpeg» + مراجعة gui&ui إضافية + اكتر agent.
- I1. تحقق خارجي مستقل من 27 ادعاء منافس في 11-COMPARISON ضد research-notes +
      HANDOFF حرفيًا بوكيل CLAIM-VERIFY: 25 SUPPORTED · 2 PARTIAL · صفر تناقض.
      PARTIAL 1: خلية alt-speed عند MDM كانت واسعة — صُححت لحدود-فقط (F-004:
      الجدولة الزمنية عند qBT وحده). PARTIAL 2: «بروكسي أقران per-torrent» عند qBT
      غياب نص لا تأكيد — الخلية تبقى «جزئي (بروكسي عميل)». خمس صياغات دقيقة اتسجلت
      في §1 من 11-COMPARISON (torrent-first حرفيًا · 10/11 controllers · HND §7.1
      L218 لغياب إكستنشن qBT · غيرها).
- I2. §9.6 دوسيه بناء التورنت نزل في 8-MASTER: تجميع موحّد — القرار D6/D13 ·
      الأساس الأخضر المقيس (wire handshake + 16KiB SHA-1 + ut_metadata + DHT BEP-5 +
      magnet e2e — كومِت 8662962c) · ترتيب البناء الثماني تحت engine_gate (live
      manager → reannounce → sequential → أولوية → hashing threads → fast-resume →
      share-limits عند F-040 → tokio-socks) · الكريتات والرخص (sha1/tokio/rayon/
      tokio-socks — librqbit fallback D6 غير مفعّل؛ فورك MDM GPL ممنوع) · سياسة
      yt-dlp/FFmpeg on-demand+SHA-256 (D4: مقيس 12.5s/72.8s؛ صفر التزامات توزيع على
      Apache-2.0؛ أي bundling مستقبلي = قرار مالك + build LGPL/GPL موثق) · حدود
      الصدق (live manager المفتوح المسمى؛ tr= verbatim).
- I3. صفّان ناقصان في §9.5-أ اتضافا (اكتشاف تدقيق اكتمال): FTP/FTPS (الأساس المقيس
      bb532389 — اختباران أخضران) + alt-speed scheduler/كوتات الطوابير (±5% وCPU <1%
      — أرقام قبول غير مقيسة لحد Phase 3).
- I4. ستة بنود gui&ui جديدة (§10 «إضافات الجولة السابعة» + 9-GUI (و)): aria-live +
      :focus-visible · بوابة تباين WCAG AA 14×10 · مد LTR للأسطح الجديدة · مصفوفة
      تتبع اللقطات (سطح ↔ شاشة ↔ data-shot ↔ كومِت) · مصفوفة عينات زوم 100–175% ×
      فاتح/داكن × RTL · ثلاثية حالة الأسطح الجديدة (+P3 High Contrast/PerMonitorV2).
- I5. تنفيذ الأعمدة على سطر التنفيذ (بلا تعارض مع المراحل): الركيزة 1 (التنظيمي)
      فوق محرك HTTP — تشحن أولًا ضمن D14 (§6 بنود 1/2/3)؛ الركيزة 2 (المحرك) تسير
      §7-4.4 بالترتيب الثماني تحت engine_gate — أول بند live torrent manager؛
      الركيزة 3 (الثقة) Phase 4 (Ed25519 + supply-chain). صفر تنفيذ ذاتي للبنود
      المؤجلة (D16/الرباعي/المنصات/D18).
- I6. VERIFICATION ROUND 7: السكربت مُمدَّد بفحوص §I (الإصدار 2.5 في الرأسين · §9.6
      وصفوفه · صفّا §9.5-أ الجدد · §10 إضافات · 9-GUI (و) · §1 وخلية الجدولة وخلية
      WebUI وtorrent-first في 11-COMPARISON) — النتيجة الخام appended في
      verification/VERIFY-LOG.txt داخل الحزمة.
=========================================================================================
J. v2.6 EXTERNAL-AUDIT ROUND — إصلاحات تدقيق المالك M1–M6 (2026-11-30)
=========================================================================================
أساس الجولة: ملف تدقيق المالك الخارجي (afraim72-v2-5-ai.md — ستة مواضع قاتلة M1–M6)
+ تقرير جلسة القراءة السابقة (New Text Document.txt — ملاحظات إضافية) + قراءة كاملة
للحزمة بستة وكلاء مستندات وأربعة وكلاء صور (47 صورة + 3 SVG). كل بند اتصلح قبل اللي بعده.
- J1 (M1). مانيفست 2-AI اتصلح من جذوره: الاسم `AFRAIM72-ALL-IN-ONE-V2.rar` · 112
      ملفًا (+10 مجلدات = 123 مدخلًا) · عمود الأحجام اتشطب كله (اتغير مع كل جولة
      وما بيضيف قيمة) · جملة «STOP and ask me» على العد اتشالت واستبدلت بـ«الملفات
      على القرص هي المرجع» · أعداد أسطر src اتصححت في الموضعين (3,721 إجمالًا ·
      283/730/583/1,124/294) · ملفات v2 والمجلدات D–F اتسجلت في المانيفست ·
      «AFRAIM72-ALL-IN-ONE.zip» القديم اتنضف (سطرا 11 و106) · الملفان الفارغان
      0-بايت (`_extract_AFRAIM72-Animations-Catalog.pdf.txt` و
      `_extract_AFRAIM72-Visual-Guide.pdf.txt` — محاولات استخراج فاشلة قديمة)
      اتحذفا والمتبقي ثلاثة مستخرجات ناجحة + السكربت.
- J2 (M2). استثناءات اللقطات المجمّدة اتسجلت رسميًا في ثلاثة أماكن (0-START-HERE-V2
      الجدول · هذا البند · بند شوتات 00-READ-ME-FIRST): 05/08/20/22 تحمل 32 اتصالًا
      والصحيح 64 (src 510/p3 134-135/p2 725) · 11-blink preview تحمل 8/32 · 03 تحمل
      «MonoTorrent» في العنوان الفرعي · 12/25 تحملان «Connector 2.4.1» · 18 تحمل
      رقاقة «MonoTorrent». اللقطات نفسها ما اتمسش — النصوص المتجاوزة دي بس.
- J3 (M3). «MonoTorrent» اتشال من نصوص الشحن: `src/p2_dialogs.html:105` العنوان
      الفرعي لحوار Add torrent بقى «BitTorrent engine · AFRAIM72 BT engine · DHT» ·
      نفس السطر في `prototype/:1407` · ورقائق About (`src:620` + `prototype:1922`)
      بقت «AFRAIM72 BT engine» وفق قاعدة 01-MASTER §6 — الاستثناء الوحيد الباقي
      هو اللقطة المجمّدة 18-about.png. أما 11-COMPARISON وimportant do والـ[INFO]
      في اللوج فذكرها تاريخي/قراري (محرك C# القديم MonoTorrent 2.0.7) ويبقى كما هو.
- J4 (M4). تعارض إصدار الـConnector اتحسم لصالح 2.5 (المعتمد بجولة v2.2 §F4): كل
      ادعاء حالة-حالية بقى 2.5 — `6-EXT:39` (M5 milestone) · `6-EXT:115` (نص
      popup الشارح) · `6-EXT §6:323/341` (وصف الصفحة والكروت) · `2-AI:366/389/531`
      (عنوان STAGE 6 + explainer card + M5) · `4-AI:62` · `1-START:25` ·
      `00-READ-ME-FIRST:60` · `01-MASTER:43/66/107/134` · نصوص الواجهة `src`
      (p3:211/214/219/499 + app.js:396) و`prototype` (2244/2247/2252/2532/3014).
      مراجع تاريخية بقيت كما هي (6-EXT:3-4/590/627 · 7-DELTA §F4 · important do).
      إعادة تصوير اللقطات 12/18/25 مؤجلة لجلسة البناء (بنمط B9) — الاستثناء
      مسجل في 0-START.
- J5 (M5). ادعاء «byte-identical» لـ5-LIVE اتصحح في الموضعين (`2-AI` مانيفست ·
      `1-START:24`) للصياغة الصحيحة: 5-LIVE مرآة v1 معلنة وتختلف عن نسخة الكِت في
      الأسطر الثمانية المعلنة فقط (C9 أعلاه — اتوسعت من سطر واحد لثمانية بعد تعديلات
      M3/M4 على النسختين معًا). المرجع الملزم = نسخة الكِت prototype/.
- J6 (M6). `verification/verify_v2kit.py` اتكتب من جديد standalone: ROOT من مكان
      السكربت (`dirname(dirname(abspath(__file__)))`) · `--root/--orig` اختيارية ·
      الفحوص المعتمدة على نسخة v1 الأصلية بتطبع `[SKIP]` بدل ما تقع (كانت
      FileNotFoundError عند السطر 37) · فحص مرآة 5-LIVE بقى يقارن 5-LIVE ضد
      prototype داخل الحزمة (الفرق = الأسطر الثمانية المعلنة بالضبط) فبقى شغال
      بدون ORIG · فحوص توازن div بتعمل توازن ذاتي بدون ORIG · فحوص الإصدار رُقّت
      2.5→2.6 · بلوك فحوص §J اتضاف · سطر التشغيل اتسجل في هذا البند:
      `python3 verification/verify_v2kit.py` (ومع نسخة v1: `--orig <v1-folder>`).
- J7. تناقض C7 اتصحح: C7 بقى يسرد 77 ملفًا محميًا (بدون 6-EXT المعدَّل منذ §F4)
      ويشير للتعديل صراحة · نفس التصحيح نزل 9-GUI (أ)10 (كانت «78 ملفًا» مع
      ذكر 6-EXT محميًا).
- J8. أرقام 8-MASTER المتناقضة اتسوت: الـspikes (46 high · 14 medium · 3 في جدول
      التدقيق + 3 إضافية في §9.5-ج = 6 إجمالًا — الصياغة موحدة في 27/542/935) ·
      «مجموعها متطابق مع 527» اتشالت وصياغة صادقة مكانها · 16-vs-10 حلقات
      reduced-motion اتوضحت (16 لانهائية منها 10 زخرفية) · تعداد §4.1 اكتمل
      للـ26 قيمة · أعداد أسطر src في §14 اتصححت للأرقام الفعلية · مؤشر «§13» في
      §0 اتصلح · D2 خرجت من قائمة «المفتوح» · موضع live torrent manager اتوحّد
      (Phase 3 للمحرك) · اسم ملف المقارنة اتوحّد (11-COMPARISON-DETAILED.md) ·
      ملحق EN A5 اتضاف له بنود P1.
- J9. أرقام 11-COMPARISON والمراجع: §3 مصفوفة 34 صف بيانات (التصريح 28 من v2.4
      مصحح هنا وفي important do) · استشهادات الرأس رقّت لـv2.5 · عدد أسطر
      research-notes 350 · HANDOFF: صف «Package version r1» اتصح لـr2 · المرجع
      الميت «§A2 rule 1» اتصل لقواعد §0.
- J10. 3-AI/4-AI: توقيتات قديمة (dlg-pop 260/bar-in 420/dot-pulse 2s) اتصححت في
      3-AI مباشرة (4-AI مغطاة بملاحظته) · سلسلة M0→M5 اتبقت M0→M6 في النصوص ·
      أسبقية المرجعية القديمة (src→prototype→shots) اتسوت لسلسلة v2 في 2-AI/3-AI/
      4-AI/6-EXT §رأس · «Add URL dialog 640» اتبقت 780 · DPAPI vault اتوضح
      (SecretStore v2) · قائمة رفع v1 في 4-AI اتغطت بملاحظة الحزمة الواحدة.
- J11. important do.txt: الترويسة تضمنت جولتي v2.5/v2.6 · اسم الملف القديم
      (AFRAIM72-ALL-IN-ONE-V2.md) اتصح للأسماء الحالية في موضعيه · توتر MV2-vs-MV3
      اتوضح (قاعدة MV2 لشجرة firefox-extension القديمة في 123456، وConnector 2.5
      حزمة MV3 جديدة) · «زوم 200%» في §8.4 اتوسم مؤجل D17 · ترتيب بناء المحرك
      السبعي اتوسم superseded لصالح الثماني §9.6 · الإصدار 2.11.0 → 2.12.0 +
      قسم جولة v2.6.
- J12. VERIFICATION ROUND 8: السكربت standalone الجديد بفحوص §J (112 ملفًا ·
      مانيفست بلا 94/STOP · استثناءات اللقطات في الملفات الثلاثة · صفر
      «MonoTorrent» في نصوص الشحن · صفر «2.4.1» حالي خارج التاريخية والرقاقة
      «Bridge 2.4.1» · مرآة 5-LIVE بفارق 8 أسطر معلنة · إصدار 2.6 في الرأسين ·
      standalone script بلا مسارات مطلقة) — النتيجة الخام appended في
      verification/VERIFY-LOG.txt.
End of delta sheet.

## §K — دلتا جولة v2.10 (2026-12-04 — التنفيذ الحي)
- **K1**: `RUST/` أُضيفت للحزمة (الشجرة الكاملة: 60+ ملف rs، workspace 2.12.0، Apache-2.0) — تحقق: cargo test 281/281.
- **K2**: `webui-test/` أُضيفت (bridge-real.js + index.html مربوط + BUTTON-AUDIT.md) — الواجهة صفر-وهمي.
- **K3**: `7-EXTENSIONS-PACKAGE/` أُعيد بناؤها كاملة 2.5 (chrome MV3/firefox MV2/BRIDGE-API/READMEs/icons) بمتطلبات المالك الأربعة.
- **K4**: ملفات المالك الأربعة الجديدة: PROGRESS_LOG.md · TEST-MATRIX.md (30 صفًا) · AGENT-ROSTER.md · INSPECTION-LEDGER.md (222 صفًا) + COMPARISON-FOR-OWNER.md · SUGGESTIONS-FOR-OWNER.md (للمالك).
- **K5**: `AFRAIM72-V2.10-ROUND-REPORT.md` (تقرير الجولة) + `AFRAIM72-Unified-Project-and-Instructions.md` (الملف الموحد — خريطة خطوة→ملف).
- **K6**: تصحيح صدق: آلية الجسر = توكن مقترن + nonce/replay (401/409) — مصطلح «HMAC» في نصوص v2.6 يصف الاشتقاق لا توقيع الطلبات؛ الترقية مقترحة S-07.
- **K7**: تصحيح رخصة libtorrent إلى BSD-3-Clause (تحقق من COPYING الأصلي) — تصحيح مسح v2.6؛ لا يغير قرارات clean-room.
- **K8**: إصلاحات المحرك من التشغيل الحي (اختبارات حارسة): تقطيع 200-بدون-Range، النطاق المفتوح bytes=N-، الإكمال من العامل لا من سقف العداد، ربط pipeline/FTP/MCP/native-host.

## §L — دلتا جولة v2.10-R2 (2026-12-04 — ختم الجولة؛ تفاصيل كاملة في WORK/ لا تُكرر هنا)
- **L1**: الإصدارات: workspace 2.12.0 → **2.13.0**؛ سطر الحزمة v2.10 → **v2.11** — السويت النهائي **306 passed / 0 failed / 3 ignored** (كان 281/0 ببداية v2.10).
- **L2**: أُغلق FTP P0 (RC-2/RC-1 + إصلاح SIZE صادق/8 جلسات/offset-aware/tick يستهلك ويزيل) — الحي: sha256 CLI = curl (`b004de45…797f4`) مرتين؛ الملف المرجعي: `RUST/.../ftp_client.rs` + مقاطع R2 في WORK.
- **L3**: أُغلق live torrent manager (R2-01a/b): torrent_manager.rs + 7 RPCs + جلسة حية 2/2 قطع؛ إصلاح BLOCKER («torrent has no files») وMAJOR (`body.len()==9+want`) — التراضي: X-TOR ثم X-TOR-2.
- **L4**: المثبت (R2-04): installer/ (iss + BUILD-ON-WINDOWS.md + أصول) + portable zip + SHA256SUMS — ترجمة الـiss بـiscc على Windows فقط؛ انحراف installer/bin/web سيُصحَّح في التغليف (R2-PKG).
- **L5**: الواجهة (R2-03/R2-06): 14 RPC + settingsWrite + المؤجل بصدق 79→35 (−55.7%) — BUTTON-AUDIT مقاطع R2؛ THIRD-PARTY.md (R2-02): صفر ملفات مجهولة؛ APPROVAL-RECORD-R2.md (R2-05): 18 قرارًا (AR-9..AR-26).
- **L6**: ملفات المالك المحدّثة بالكامل (R2-07): ROUND-REPORT «## R2» · PROGRESS_LOG (الختم) · REQUIREMENTS_CHECKLIST (47-52 + الفجوات) · COMPARISON-FOR-OWNER · SUGGESTIONS-FOR-OWNER · Unified (§6-ب) · 0-START · هذا الملف · AGENT-ROSTER (العد 26) · TEST-MATRIX (T-042).

## §M — دلتا جولة v2.10-R3 (2026-12-05 — ختم الجولة؛ التفاصيل الكاملة في WORK/ لا تُكرر هنا)
- **M1**: الإصدارات (أرقام ختم توثيقية): workspace **2.14.0** / سطر الحزمة **v2.12** — وكيل التغليف يثبتهما في Cargo.toml ويضيف أرقام الحزمة النهائية إلى VERIFY-LOG فقط. السويت النهائي **343 passed / 0 failed / 3 ignored** على 2026-12-05 (كان 306/0/3 → **+37 red/green**).
- **M2**: النقل P0 من خط R7–R10: **22 بندًا من مصفوفة الـ42 منقولًا فعليًا** بأدلة file (مقطع «R3 transfer tests» في download_engine.rs:1977 بـ14 اختبارًا + r3_rpc بعشرة أسطح في browser_api.rs مشترك بين الجسر والمرآة والكِت + digest.rs/disk_guard.rs جديدان + هجرة settings v1→v2) — العد بعد النقل: منقولة 22 / جزئية 13 / غائبة 7 (القديم 0/25/17 سجل تاريخي) — المرجع: `WORK/RECONCILIATION-MATRIX.md` «بعد نقل R3». البنود المؤجلة الـ20 مسمّاة بأسمائها وبديلها المسمى.
- **M3**: عيب حي أُصلح red/green: peer_id كان 64-hex فرفضه tracker.ubuntu.com («not authorized») → torrent_wire.rs يرمّز info_hash وpeer_id بايت-ببايت (:231 «R3 fix (live-discovered 2026-12-05)») والمدير يمرر الـ20 بايت الخام. اختبار الانحدار المسمى `a_bencode_valid_torrent_without_file_entries_is_refused_not_panic` (torrent_meta.rs:479) — الحارس من R2 والاختبار المسمى من R3 (بصدق).
- **M4**: جلستان حيتان موثقتان: تورنت الإنترنت (evidence-r3/torrent-live-session.txt — الخلية النهائية الصادقة: «محلي + محاولة إنترنت حية موثقة (2026-12-05)… صفر قطع — أقران حقيقيون لم يتاحوا») والاستيقاظ الكامل (WAKE-LIVE-R3 + wake-01..08 — spawned pid 32546/32581 · 401/409 · لقطة wake-08) — «إطلاق التطبيق وهو مغلق» متحقق حيًا كاملًا.
- **M5**: الرخص: 21/21 محسومة ثلاثي الأدلة + بصمات sha256 مطابقة لـCargo.lock (THIRD-PARTY §4.3/§4.4) · جدار 410 Apache-2.0 / 5 MPL-2.0 / صفر copyleft قوي — LICENSE-WALL-R3.md مستقل.
- **M6**: الدورات: دورة «كل-مع-كل» على مخرجات R2/R3 نُفذت الآن (WORK/ROUND-CYCLES-R3.md — 12 مخرجًا مطابق/مطابق مع نقص موثق) — وعيوبها الثلاثة أصلحها الختم: تكرار T-032/T-039 → T-044/T-045 في TEST-MATRIX · «601» → **600** في PROGRESS_LOG · أرقام BUILD-ON-WINDOWS.ps1 → **343/0/3** (في السكربت نفسه، BOM+CRLF محفوظ).
- **M7**: سكربت البناء على ويندوز R3-WIN: `RUST/installer/BUILD-ON-WINDOWS.ps1` (49KB، UTF-8 BOM+CRLF، 25 دالة — بوابات Rust ≥1.100.1 · VS Build Tools 2022 C++ · Inno 6.7.3 · WebView2 pv≥90) يبني ويختبر ويحزم على ويندوز.
- **M8**: الأسطول: بنية العد المحسوبة **9 ثلاثيات × 3 أدوار = 27 مسارًا** + «استمراريات R3» + صفوف R3 (29–35) — WORK/AGENT-ROSTER.md.
- **M9**: ملفات المالك المحدّثة بالكامل (R3-DOCS): ROUND-REPORT «## R3» · PROGRESS_LOG (مقطع R3 + تصحيح 600) · TEST-MATRIX (T-044..T-052) · REQUIREMENTS_CHECKLIST (53-61 + الفجوات) · COMPARISON/SUGGESTIONS · APPROVAL-RECORD-R2 (إعادة ختم AR-12/13/14/24/25 بتاريخ 2026-12-05) · INSPECTION-LEDGER (ملحق R3) · Unified (§6-ج + §9) · 0-START · هذا الملف · AGENT-ROSTER.


## §R5 — دلتا جولة v2.10-R5 (2026-12-05 — الإغلاق الواسع)

- **R5-1**: الإصدار 2.15.0 → **2.16.0** + الحزمة v2.13 → **v2.14** + السويت 517/0/2 → **707/0/2** (729 أثناء الموجة ثم تقاعد 22 سطرًا مكررًا بإزالة shims الـ#[path] — XR-C-1/XR-D-1).
- **R5-2**: `crates/afraim72-core/src/torrent_files.rs` جديد (875 سطرًا): التنزيل متعدد الملفات — safe_join يرفض traversal/symlink/ازدواج/تصادم قبل أي كتابة · flush يكتب layout كاملًا · read_piece يمتد عبر ملفين (piece1 = alpha 3616 + beta 12768) · سرب libtorrent 2.1.3 حي متعدد الملفات: infohash 139c408b… وملفان SHA-256 MATCH (evidence/libtorrent-multifile-loopback.log) — فجوة Sintel أُغلقت.
- **R5-3**: أسرار حقيقية عند الراحة: **a72enc:v1** = base64(IV‖AES-256-CBC‖HMAC) بنطاقي a72enc-v1-enc/mac + مفتاح 32B وضع 0600 (tmp→rename + رفض الأوسع) مربوط بmachine-id — النطاق: كلمات السر + الكوكيز (downloads.json) + site_logins + proxy.password (settings.json) — legacy a72plain يرقى تلقائيًا.
- **R5-4**: بنود المصفوفة الـ18 هبطت (2 canonicalize · 6 trash/undo · 7 watched · 11 host-limits متعلم · 13 loss_report · 18 تعلم 403 · 21 add-batch مرقّم · 23 pending_name · 28 سجلات+GET /log · 29 AuthGuard 600s+ترويسات · 30 cookie_jar · 32 /sync · 33 /inspect · 37 /app/exit حقيقي · 39 install-native-host · 40 install-protocol · 41 serve pidfile/hidden/tray صادق · 42 إكستنشن 2.6.0) + 43-46 (/add srt · /add queue:true · /ping hidden · hideToTray delivered) + متابِعات ختم «و» الخمس.
- **R5-5**: `installer/extension/2.6.0/{chrome,firefox}` جديد (MV3+MV2): btnWake/btnExitApp + a72_overlay (shadow مغلق + isTrusted ×3) — 76 فحصًا ساكنًا PASS + 4 اختبارات + مجلد تسليمي `14-EXTENSION-2.6.0/`.
- **R5-6**: المقارنة أعيد بناؤها **115 صفًا × 8 أعمدة** (AB Download Manager من كود v1.11.4 الحقيقي + IDM من وثائقه) + تصحيحات qBT-FTP/التراي/الأزرار/جدار الخروج.
- **R5-7**: TEST-MATRIX T-001..T-105 كامل (استعادة R1-R3 + إعادة ترقيم R4) + الروستر بأعداد حقيقية (62 R4 + 25 R5) + فهرس AR-1..AR-26.
- **R5-8**: BUILD-ON-WINDOWS.ps1 v3 (fmt/clippy/portable-zip/SHA256SUMS ذاتي-التحقق) — sha256 e9b72c7e…594b0b6.


--------------------------------------------------------------------------------------
K. R6 AMENDMENTS — جولة v2.10-R6 (2026-12-05 · workspace 2.17.0 · الحزمة v2.15)
--------------------------------------------------------------------------------------
K1. التراي الحقيقي (أمر المالك R6-1): serve --tray على ويندوز يرفع الآن أيقونة Shell_NotifyIconW
    حقيقية بقائمة إظهار/إخفاء/خروج (خلف cfg(windows) في crates/afraim72-webui/src/tray_win.rs —
    منقولة من أرشيف 13-RUST-LIVE-EXPERIMENT)؛ على غير ويندوز يبقى السلوك الصادق السابق
    (hidden + serve.pid + سطر صادق) بلا أي أيقونة مُختلقة. خلية المقارنة 73 حُدثت.
K2. nativehost.rs الأرشيفي لا يُدمج: الشجرة الحية (native_launch_host.rs) أحدث وتغطي عقود
    الأرشيف زائد AppEvent::ShowRequested + host_main — الفروق في سطر واحد داخل المقارنة.
K3. GATE-R10.log: غياب نهائي مسجل (لا ملف في البيئة، لا مجلد verification/ في الأرشيف) — مغلق.
K4. المقارنة والثوابت: خلاصة الفجوات متداخلة-صفر (85/7/13/3/7 = 115)، الأروطية: 14-EXTENSION-2.6.0
    شجرة الشحن و12-EXTENSION-MV3 أرشيف تاريخي لا يُشحن، provenance AB-DM في رأس المقارنة.


---

## مقطع R7 — الجولة على v2.15.2 (2026-12-07)
A9. HLS عبر add(): طبقة add() تكشف scheme m3u8/m3u8+key (http/https حصرًا — ftp يبقى لعميل FTP) وتنشط مسار
    hls_job الإنتاجي (T-109..T-112) — الجولة القادمة الموصوفة في AR-22 نفذت كما هي، زائد حصر الجذر عند البدء (D1).
A10. yt-dlp/FFmpeg يظلان «managed on demand + SHA-256» (D4) — والجولة R7 سلّمت السطحين الإنتاجيين: قياس البيئة
    (ytDlpStatus) والتثبيت المتحقق من المجاميع المنشورة (ytDlpInstall) وترجمات الصفحة عبر sidecar T-100 (videoSubtitles).
A11. ListQuery استُعاد من العقد التاريخي `{}` — sort/dir/limit/offset/ids إضافة اختيارية بأخطاء مسماة (S-19/T-120..T-122).
A12. history سطح مستقل سقف 500 + clearCompleted للحية فقط (S-20) — غياب إدخال التورنت موثق بصدق في تقرير الجولة.
A13. settings backup/restore بظرف deny_unknown_fields وبصمة سلامة sha256 (كشف تلف لا توقيع) واستعادة عبر مسار
    settingsWrite حصرًا (S-22) — لا سر يركب التصدير بنيويًا.
A14. PeX (BEP-11) موصول إنتاجيًا في حلقتي التنزيل مع pool سقف 100 وdedupe وعدّ مقاس (R7-5).
A15. sequential + أولويات ملفات حية على محرك AFRAIM72 الأول-الطرف (D13/B7) — set_files_priority على السطحين.
A16. linkFilter (S-21/D12-B5): وحدة نقية opt-in انضمام-لكل-موقع + downloads.onCreated بنفس عقد wake/capture —
    صلاحية downloads للقراءة، صفر `<all_urls>` جديد، سلوك عدم تشغيل serve صادق بالاسم.
A17. thumbnails (S-23): ffmpeg-on-demand + ffprobe metadata من الملف الفعلي + سقفا قرص — غياب الثنائي رفض مسمى.
A18. البوابة الجديدة الأربع أرجل (الملحق 1) حكمت كل commit في هذه الجولة: fmt · clippy -D warnings (صفر بعد W0) ·
    test · windows-gnullvm check — وتوسعت عمليًا بتشغيل حزمة الاختبارات كثنائيات ويندوز تحت wine (685/0/2).
