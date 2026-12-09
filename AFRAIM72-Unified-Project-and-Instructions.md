# AFRAIM72-Unified-Project-and-Instructions — الملف الموحد للوكيل المنفذ (v2.10 / تحديث R3 2026-12-05)
> ملخص عربي للمالك: هذا هو «الملف الواحد» — حالة المشروع كاملة + تعليمات مرقمة للوكيل المنفذ التالي، وفيه خريطة صريحة: أي ملف من ملفات `AFRAIM72-ALL-IN-ONE-V2-v2.10.zip` يُستخدم في كل خطوة. النسخة الإنجليزية للتنفيذ، والعربية للمراجعة.
> English: This file is the single handoff for the executor AI. Follow §6 step by step; every step names the exact package file(s) it must read.
> **ملاحظة (2026-12-09):** كل مسار `webui-test/...` في هذا الملف تاريخي — كِت الواجهة الحيّ الآن في `RUST/web/` (`index.html`, `bridge-real.js`, `desktop.js`, `wiring.js`).
> **تحديث (2026-12-09):** workspace **0.1.0** (خط Rust الأصلي) · آخر سويت خضراء مقروءة **790/0/2** كانت عند `2415a47` (workspace 2.19.0، run 48210703353) · الـcommits بعده (`8fdf090` … `8d024db`) لم تُقرأ نتائجها بعد، والعدد المتوقع أعلى باختبارين لم يشهدهما أي لوج حتى الآن.
> **الأروطية (أمر المالك R6-6):** **14-EXTENSION-2.6.0 هي شجرة الشحن** (manifest 2.6.0)؛ **12-EXTENSION-MV3 أرشيف تاريخي لا يُشحن** (سجل قراءته في INSPECTION-LEDGER فقط).

## 1) Project overview
- Identity: AFRAIM72 Download Manager — Midnight Blue، accent `#2FA8F5`، dark/light، RTL+LTR، عربي/إنجليزي.
- Version: **2.13.0 (workspace — يتبع تسلسل ملف التنسيق)** / **جولة الحزمة: v2.11 (تتبع تسلسل الجولات)**. License: Apache-2.0 (D1) — ملف LICENSE بالنص الأصلي.
- Architecture: Rust workspace — afraim72-core (المحرك) · afraim72-cli (headless/MCP/native-host) · afraim72-webui (السطح الحي المُثبت) · afraim72-ui (سطح مكتبي tao+wry — prepared-not-verified خارج Windows).
- Release scope (v0.1.0-Rust): HTTP engine + dashboard UI + add + progress/management + settings + browser bridge + extension + updater. التورنت المتقدم وyt-dlp الكامل لاحقًا (قرارات D5–D18 في `important do.txt` §1.4 — القائمة المرجعية للقرارات).

## 2) Project state (item by item — verified 2026-12-04)
| الوحدة | الملف | الحالة | الاختبار | الربط |
|---|---|---|---|---|
| نماذج/إعدادات/مخزن | models.rs / settings.rs / store.rs | كامل | 20+ اختبار | كل شيء |
| محرك HTTP مقطع | download_engine.rs + segment_planner/pump/request + assemble + sparse_file | كامل ومُثبت حيًا (بايت-ببايت ×2) + أسلوب move_rename/set_item_queue/set_item_meta/set_speed_limit/reset_settings | 306 السويت (was 281) + 2 pump | cli/webui |
| الجسر 7272 | browser_api.rs | كامل (توكن+nonce/replay، 401/409) + 14 RPC إدارة + 7 RPC تورنت + bridgeRegenerate | 6 اختبارات + حي | webui/extension |
| FTP/FTPS | ftp_client.rs | **كامل ومُثبت حيًا (sha256 مطابق لـcurl — أُغلق P0 في R2)**؛ probe + 8 جلسات جديدة باحتياطي متدرج | live_rebex_* + اختبارات حمراء حاكمة | engine (start_ftp) |
| تورنت meta/wire/DHT | torrent_meta.rs / torrent_wire.rs / torrent_dht.rs | كامل نظيف (رفض files.is_empty «torrent has no files»؛ طول الكتلة body.len()==9+want) | 20 DHT + meta/wire | مربوط بالمدير الحي |
| live torrent manager | torrent_manager.rs | **كامل — مدير حي + 7 RPCs + مرايا محرك + فِكسترات loopback (أُغلق P0 في R2)** | جلسة جسر حية 2/2 قطع + T-031/T-039 | browser_api torrent_rpc |
| seed/limits/blocklist | seed_policy.rs / torrent_limits.rs / torrent_blocklist.rs | كامل | 20+ | مربوط بالمدير الحي |
| RSS | rss.rs + FeedStore | parser+rules+dedupe كامل + RPCs rssAdd/List/Remove/Refresh بجلب حقيقي (feedstore.json) | 4 + loopback live | مربوط (settings_rpc) |
| جدولة | scheduler.rs + engine_sync.rs | نوافذ زمنية + sync jobs + schedulerGet/schedulerSet | 5 + validate() | مربوط |
| yt-dlp/playlist/HLS | yt_dlp.rs / playlist_job.rs / hls_job.rs | wrappers كاملة (fixtures) | 8 | probe RPC |
| post pipeline | post_download_pipeline.rs + engine_post_steps.rs + safe_zip/safe_archive | كامل ومربوط على الإكمال | 10+ | engine tick |
| MCP | mcp_server.rs | JSON-RPC stdio | 6 | cli --mcp |
| native host | native_launch_host.rs | framing + show published | 3 | cli --native-host |
| launch host | launch_host.rs | afraim72:// parse | 3 | بروتوكول OS |
| WebUI | crates/afraim72-webui | يخدم الكِت + /rpc + bridge 7272 | حي | المتصفح |
| الإكستنشن | 7-EXTENSIONS-PACKAGE/{chrome,firefox} | 2.5: سلاسة/Tray/EXIT/فيديو overlay | wire test حي | المتصفح |
| UI kit bridge | webui-test/bridge-real.js (+ src/app-bridge.js) | **156 real / 35 صادق-مؤجل (كان 99/79 — R2)** | BUTTON-AUDIT (مقاطع R2) | المتصفح |
| المثبت | RUST/installer/ (AFRAIM72-Setup.iss + BUILD-ON-WINDOWS.md + assets + license) + WORK/installer-artifacts/ (portable zip + SHA256SUMS) | artifacts كاملة — الترجمة النهائية بـiscc على Windows؛ كِت bin/web سيُحدَّث في التغليف النهائي | T-032 + smoke حي | Windows |
| المصدرية | THIRD-PARTY.md + APPROVAL-RECORD-R2.md | صفر ملفات مجهولة؛ 419 مدخل Cargo.lock موثقة؛ 18 قرارًا مقررًا | R2-02/R2-05 | — |
| السطح المكتبي | crates/afraim72-ui | stub صادق — prepared-not-verified (Section 25) | build only | Windows |

## 3) What changed in this round (v2.10)
انظر `AFRAIM72-V2.10-ROUND-REPORT.md` (قسم «## R2» للختام) + `PROGRESS_LOG.md` §1.2–1.4 (القرارات AR-1..AR-8) + مقاطع R2 في PROGRESS_LOG (AR-9..AR-26، مراجعات X-TOR/X-FTP/X-UI) + `7-V2-DELTA-SHEET.md` §K + §L + `0-START-HERE-V2.md` بندا v2.10 وv2.10-R2 + `THIRD-PARTY.md` + `APPROVAL-RECORD-R2.md`.

## 4) Problems & open gaps
PROGRESS_LOG.md §3 (فجوات صادقة) + REQUIREMENTS_CHECKLIST «فجوات معلنة» (محدّثة بعد R2) + INSPECTION-LEDGER.md §E — البنود المفتوحة المسمّاة بعد R2: Authenticode + المتاجر + tao/wry + yt-dlp/FFmpeg الثنائيات + 21 رخصة غير محسومة + MAJOR-3 FTP (pause/cancel) + X-UI hygiene + انحراف installer/bin/web (للتغليف R2-PKG).

## 5) Setup / build / run / test (per platform)
- Prereq: Rust stable ≥1.85 (استُخدم 1.100.1). Windows 10/11 أساس (D11).
- Build: `cargo build -p afraim72-core -p afraim72-cli -p afraim72-webui`
- Test: `cargo test --workspace` → المتوقع **306 passed; 0 failed; 3 ignored**
- Live FTP (حارس الختام): `cargo test -p afraim72-core live_rebex -- --ignored --nocapture --test-threads=1` + CLI مقابل curl (sha256 مطابق — معيار الإغلاق).
- Live torrent: `cargo test -p afraim72-core live_bridge_rpc_session -- --ignored --nocapture`.
- Run live (browser surface): `AFRAIM72_DATA_DIR=<dir> AFRAIM72_WEB_DIR=<kit dir> AFRAIM72_WEBUI_PORT=8080 ./target/debug/afraim72-webui` ثم افتح `http://127.0.0.1:8080` — الجسر 7272 يبدأ تلقائيًا والتوكن في `<dir>/bridge-token.txt`.
- Headless: `AFRAIM72_DATA_DIR=<dir> ./target/debug/afraim72-cli -o <out> <url>` (HTTP/FTP/ماغنت تورنت).
- MCP: `... afraim72-cli --mcp` | Native host: `... afraim72-cli --native-host`
- المثبت: على Windows فقط — اتبع `RUST/installer/BUILD-ON-WINDOWS.md` (iscc + البوابات G1..G7) وتحقق بـ`sha256sum -c` على WORK/installer-artifacts/SHA256SUMS.
- Extension: حمّل `7-EXTENSIONS-PACKAGE/chrome` (Load unpacked) / firefox (about:debugging) — Pair بالتوكن من إعدادات البرنامج.
- Linux/macOS/Android: prepared-not-verified — لا تُعلن دعمًا بلا قياس (Section 25).

## 6) ORDERED EXECUTOR INSTRUCTIONS (each step → its package file)
1. **اقرأ أمر العمل الرسمي أولًا**: `important do.txt` (القواعد §0، الحالة §1، القرارات D1–D18 §1.4، معيار «خلصت» §7). ممنوع التنفيذ قبل قراءته.
2. **قرارات المالك وحالة الحزمة**: `0-START-HERE-V2.md` ثم `7-V2-DELTA-SHEET.md` (§K الجديد = جولة v2.10).
3. **مصفوفة المقارنة والفجوات**: `AFRAIM72-COMPARISON-DETAILED.md` + `Research/research-internal/COMPARISON-UPDATE.md` (ADD24/IMPROVE22/…). نفّذ بترتيب P0 ثم P1.
4. **عقد البناء Rust الكامل** (توكنز/شاشات/حركات/كونتراكت/§9.5/§9.6): `AFRAIM72-ALL-IN-ONE-V2-RUST.md` (مرآة 8-MASTER-BUILD-PLAN-RUST.md). أي ميزة جديدة تبدأ من §9.5 بند المقابل.
5. **الكود الحي**: `RUST/` داخل الحزمة (شجرة كاملة قابلة للبناء). ابدأ بـ`cargo test -p afraim72-core` — إن لم يكن 281/281 فأصلح قبل أي شيء (قانون الحقيقة §0 من important do.txt).
6. **التشغيل الحي**: الخطوة 5 من §5 أعلاه، ثم اختبر على روابط §5 من `important do.txt` وسجل الأرقام الخام في PROJECT_PROGRESS.
7. **الإكستنشن**: `7-EXTENSIONS-PACKAGE/` (chrome MV3 / firefox MV2) + عقد `BRIDGE-API.md`. المتطلبات الأربعة للمالك منفذة — لا تنقضها.
8. **الواجهة الوظيفية**: `AFRAIM72-AI-Build-Kit/` + `webui-test/bridge-real.js` + `webui-test/BUTTON-AUDIT.md` — أي عنصر جديد يدخل الجدول (لا أمر وهمي).
9. **سجلات الجولة**: `PROGRESS_LOG.md` / `TEST-MATRIX.md` / `AGENT-ROSTER.md` / `INSPECTION-LEDGER.md` — حدّثها بعد كل مرحلة (Section 0.3).
10. **للمالك**: `COMPARISON-FOR-OWNER.md` + `SUGGESTIONS-FOR-OWNER.md` (حدثهما بعد كل جولة) + `AFRAIM72-V2.10-ROUND-REPORT.md` (قسم R2) + `APPROVAL-RECORD-R2.md` (قرارات الـ18 ميزة).
11. **ما لا يُفعَل**: لا تعديل MAIN، لا نسخ كود منافس (clean-room §12.1)، لا ترقية سكوب v0.1.0 بلا قرار (Section 11)، لا ادعاء «يعمل» بلا قياس، لا حذف ملفات شخصية، إلغاء Telegram مؤجل نهائيًا (D16).
12. **لو فشلت خطوة**: أصلح كاملًا قبل التالية + سجل في PROGRESS_LOG + أعد اختبار التأثير (TEST-MATRIX صف جديد).

### 6-ب) خريطة R2: كل خطوة → الملف المرجعي (2026-12-04)
- **FTP (الإصلاح والاختبار)**: `RUST/crates/afraim72-core/src/ftp_client.rs` — الاختبارات الحمراء الحاكمة (an_ftp_start_flips_the_item_to_downloading · an_ftp_worker_failure_reaches_the_item_within_one_tick · an_ftp_worker_success_completes_the_item_byte_honestly) + الحية `live_rebex_*` (--ignored). معيار القبول: sha256 CLI = curl (b004de45…797f4). لو فشل: راجع «R2 — مراجعة X-FTP» في PROGRESS_LOG.
- **التورنت الحي**: `RUST/crates/afraim72-core/src/torrent_manager.rs` + `browser_api.rs` (torrent_rpc: torrentAdd/List/Details/Pause/Resume/Recheck/Remove) + حراس torrent_meta (رفض files.is_empty) وtorrent_wire (`body.len()==9+want`). معيار القبول: live_bridge_rpc_session 2/2 قطع + recheck/remove.
- **RPCs الإدارة**: `browser_api.rs` — settings_rpc (moveRename/queueMove/itemMeta/settingsWrite whitelist-9/schedulerGet-Set/rss×4/videoProbe-Download/bridgeRegenerate/feedbackSend) + add الموسّع. معيار القبول: جلسة حية تعبر الـ14 RPC + «unknown settings keys» بالاسم.
- **الواجهة**: `webui-test/BUTTON-AUDIT.md` — مقاطع R2 (إعادة الجرد) + `bridge-real.js`/`index.html`. معيار القبول: صفر أوامر وهمية، المؤجل الصارم ≤35، عقود الـ21 طريقة مطابقة.
- **المثبت**: `RUST/installer/BUILD-ON-WINDOWS.md` + `AFRAIM72-Setup.iss` + `WORK/installer-artifacts/SHA256SUMS`. معيار القبول: iscc exit 0 + sha256sum -c OK (على Windows فقط).
- **المصدرية**: `THIRD-PARTY.md` (626 سطرًا — كل إضافة ملف/تبعية تدخل الجرد قبل الشحن). معيار القبول: صفر ملفات مجهولة المصدر.
- **القرارات**: `APPROVAL-RECORD-R2.md` (18 ميزة: 4 ربط فعلي · 13 تأجيل مسبب · 1 مقسوم) — أي ميزة جزئية جديدة تدخل هنا لا في الشفرة مباشرة.
- **التغليف التالي (R2-PKG)**: نسخ `webui-test/{index.html,bridge-real.js}` فوق `RUST/installer/bin/web/` ثم re-zip + تحديث SHA256SUMS (انحراف موثق من X-UI)، ثم ترجمة الـiss بـiscc على Windows.

### 6-ج) خريطة R3: كل خطوة → الملف المرجعي (2026-12-05 — ختم R3-DOCS)
- **النقل P0 (مصفوفة R7–R10)**: `RUST/crates/afraim72-core/src/download_engine.rs` (علامة «R3 transfer tests» :1977 — 14 اختبارًا) + `browser_api.rs` (r3_rpc بعشرة أسطح :364-366/:803-816+) + `settings.rs` (SETTINGS_SCHEMA_VERSION=2 :85 · migrate :184 · category_save_root :259) + `digest.rs`/`disk_guard.rs` الجديدان. معيار القبول: السويت أخضر 343/0/3 (تحقق في T-046) + كل بند منقول بدليل file في RECONCILIATION-MATRIX «بعد نقل R3» (22 من الـ42). لو فشل: راجع قائمة البنود المؤجلة الـ20 المسمّاة في القسم نفسه.
- **التورنت — peer_id**: `RUST/crates/afraim72-core/src/torrent_wire.rs` (:231 — «R3 fix (live-discovered 2026-12-05)» — announce_url يرمّز info_hash وpeer_id بايت-ببايت) + `torrent_meta.rs:479` (الاختبار المسمى). معيار القبول: announce يقبل على تتبع عام (open.tracker.cl ردّ bencode حقيقي في evidence-r3/torrent-live-session.txt).
- **الاستيقاظ (wake)**: `native_launch_host.rs` (probe_running :16 · spawn_detached_serve :41 · wake_now :71 · {"type":"wake"} :166) + `cli.rs:78-86`. معيار القبول: مغلق → `afraim72-cli wake` → {"action":"spawned"} + مستمع (دليل: evidence-r3/wake-01..08 + WAKE-LIVE-R3.md).
- **الرخص**: `WORK/THIRD-PARTY.md` (§4.3 — 21/21 محسومة) + `WORK/LICENSE-WALL-R3.md` (410/5/0). معيار القبول: صفر «غير محسوم» وبصمات sha256 مطابقة لـCargo.lock.
- **الدورات**: `WORK/ROUND-CYCLES-R3.md` (دورة كل-مع-كل على مخرجات R2/R3). معيار القبول: كل مخرج «مطابق/مطابق مع نقص موثق» + إصلاح العيوب الشكلية المسجلة (تكرار T-032/T-039 · 601→600 · أرقام ps1).
- **البناء على ويندوز**: `RUST/installer/BUILD-ON-WINDOWS.ps1` (49KB — بوابات Rust ≥1.100.1 · VS Build Tools 2022 C++ · Inno 6.7.3 · WebView2 pv≥90؛ الأرقام الافتراضية 343/0/3 بعد ختم R3). معيار القبول: تشغيل السكربت على Windows exit 0 + sha256sum النواتج.
- **التغليف التالي**: تثبيت workspace **2.14.0** / الحزمة **v2.12** في Cargo.toml ثم الحزمة النهائية — أرقامها النهائية تُضاف إلى VERIFY-LOG فقط (لا تُجمد في ملفات الختم).

## 7) Next steps / roadmap (P0→P2 — محدّث بعد R2)
> أُغلقت P0 الثلاثة في v2.10-R2: FTP ✓ (sha256 مطابق) · live torrent manager ✓ (7 RPCs) · المثبت ✓ بحسب الحدود البيئية (artifacts كاملة).
1. **تغليف R2-PKG (التالي فورًا)**: تحديث installer/bin/web من webui-test (انحراف X-UI) + re-zip + SHA256SUMS + ترجمة الـiss بـiscc على Windows وفق BUILD-ON-WINDOWS.md.
2. P1: توقيع Authenticode OV + نشر المتاجر (تزويد حسابات المالك — D18).
3. P1: مجلدات مراقبة (S-05 — نقطة تفوق نظيفة) + MAJOR-3 FTP (ربط pause/cancel بالعامل) + بنود X-UI hygiene (MINOR-1..5 + NOTEs).
4. P1: HMAC request-signing ترقية الجسر (S-07) — backwards-compatible handshake.
5. P2: سطح المكتب tao/wry على Windows + الثنائيات الفعلية yt-dlp/FFmpeg + حسم الـ21 رخصة غير المحسومة.
6. P2: منصات إضافية (Linux AppImage ثم macOS ثم Android) وفق Section 25 بالترتيب.

## 8) Pointers
- الداخلية (لا تُنشر): PROGRESS_LOG.md · REQUIREMENTS_CHECKLIST.md · INSPECTION-LEDGER.md · TEST-MATRIX.md · AGENT-ROSTER.md · APPROVAL-RECORD-R2.md · research-internal/ (منافسون/رخص/مواصفات نظيفة).
- جزء من المنتج: HANDOFF.md · README/RUST/README.md · KNOWN_BUGS.md · DECISIONS.md · DIFFERENCES.md · MAPPING.md · PORTING_STATUS.md · LICENSE · THIRD-PARTY.md · installer/BUILD-ON-WINDOWS.md.
- الأدلة: evidence/screenshots/*.png (live) + VERIFY-LOG.txt (سجل السكربت الخام) + WORK/installer-artifacts/ (portable zip + SHA256SUMS + release-build.log).

## 9) r11 directive records (آخر الإجماليات — محدّث بعد R3)
- AGENT-ROSTER: **26 مسارًا حقيقيًا** (14 في R1 + مسارات R2: المنسق ORCH، R2-01a/b، R2-02، R2-03، R2-04، R2-05، R2-06، X-TOR، X-FTP، X-TOR-2، X-FTP-2، X-UI، R2-07/DOCS) + **27 مسارًا مع التغليف R2-PKG** + صفوف R3 (29–35: R3-REC · R3-transfer · R3-LIC · R3-WIN · R3-WAKE · R3-CYCLES · R3-DOCS) — وبنية العد المحسوبة **9 ثلاثيات × 3 أدوار = 27 مسارًا محسوبًا** (خارج العد: ORCH ومسارا WAVE-1 الميتان).
- INSPECTION-LEDGER: 222 صفًا / 221 ملفًا — 118 OK / 23 notes / 81 binary (أُغلقت كلها في THIRD-PARTY.md) — الأرقام كما هي في ختم R3 (ملحق R3 يوثق نمو الشجرة: 59 ملف .rs في النواة بعد digest.rs/disk_guard.rs).
- TEST-MATRIX: صفوف T-001..T-052 (T-032/T-039 المكرران أُعيد ترقيمهما إلى T-044/T-045 في ختم R3) — السويت النهائي **343 passed / 0 failed / 3 ignored** على 2026-12-05 (كان 306/0/3)؛ الجلسات الحية: FTP sha256 مطابق مرتين + تورنت 2/2 قطع + UI smoke + تورنت إنترنت (صفر قطع بسلسلة أسباب صادقة) + استيقاظ كامل (spawned pid 32546/32581).
- RECONCILIATION-MATRIX: 42 بندًا من خط R7–R10 — قبل R3: 0 كاملة/25 جزئية/17 غائبة → **بعد نقل R3: 22 منقولة/13 جزئية/7 غائبة** بأدلة file (قسم «بعد نقل R3»)؛ الـ20 الباقية مسمّاة ببديلها.
- COMPARISON-UPDATE: 60 صفًا — ADD 24 / IMPROVE 22 / CHANGE 1 / KEEP 11 / SKIP 2 (خلايا المصفوفة للمالك محدّثة بعد R2 ثم R3: wake حقيقي حيًا كاملًا · بروكسي لكل عنصر · Digest auth · HLS «fixtures فقط» · Windows «غير مُتحقق — سكربت البناء جاهز»).
- THIRD-PARTY.md: صفر ملفات مجهولة المصدر — **الرخص 21/21 محسومة بعد R3-LIC** (بصمات sha256 مطابقة لـCargo.lock) وجدار التوزيع **410 Apache-2.0 مباشرة / 5 MPL-2.0 / صفر copyleft قوي** (LICENSE-WALL-R3.md مستقل).
- APPROVAL-RECORD-R2.md: 18 قرارًا (ربط فعلي 4 · تأجيل مسبب 13 · مقسوم 1) AR-9..AR-26 — **أعيد ختم «الحالة الآن» في R3 (2026-12-05) للبنود AR-12/13/14/24/25** التي هبطت لاحقًا (قسم هـ).
- الجولات: الدورات الثلاث المسجلة كانت لـR1 (بصدق)؛ **دورة «كل-مع-كل» على مخرجات R2/R3 نُفذت الآن** (ROUND-CYCLES-R3.md — 12 مخرجًا مطابق/مطابق مع نقص موثق) وعيوبها الشكلية الثلاثة أصلحها ختم R3؛ إجماع مع فجوات معلنة محدّثة (صفوف 53–61 في REQUIREMENTS_CHECKLIST).


---

## §9) تحديث جولة v2.10-R6 (2026-12-05) — الإقفال التوثيقي + التراي الحقيقي

- **بناء واحد (R6-1):** التراي الحقيقي في serve خلف `cfg(windows)` — `tray_win.rs` (Shell_NotifyIconW + قائمة إظهار/إخفاء/خروج؛ إظهار = واجهة UI المحلية بنقرة المستخدم فقط، إخفاء = إخفاء كونسول serve، خروج = ExitRequested نفس مسار /app/exit) + 5 اختبارات نقية + 6 مُقفلة-تجميعًا على ويندوز + fallback صادق بلا تغيير على غير ويندوز. **nativehost.rs الأرشيفي لا يُدمج** (الحي أحدث ويغطي عقوده زائد ShowRequested/host_main — سطر الفروق في المقارنة). **GATE-R10.log غيابٌ نهائي مسجل** والبند مغلق.
- **إقفال (R6-2..R6-6):** المقارنة متداخلة-صفر (85/7/13/3/7=115 + الدلو الرابع 106/107/108) · جدول أدوار R5 (ROLES-COVERAGE-R5: 6/6 كاملة بالغطاء المسمى) · العد المقاس 190 = 111 (داخل T-075..T-105) + 81 (خارجها، منها 77 غير مسماة — منشورة بالأسماء) − 2 مستبدلًا · provenance AB-DM (v1.11.4 من GitHub حرفيًا + sha256 + مسار محلي + الملف مرفق) · الأروطية أعلاه.
- **الثوابت:** كل ملفات الحزمة ختمت R6/2.17.0 والبصمة خارجها (v2.15-SHA256.txt). **المعلق المسمى باقٍ بصدق:** AR-14/AR-22 · sequential D13 · PeX الدمج الإنتاجي · S-19..S-23 — الجولة القادمة بأمرك.


---

## سطر الجولة R7 (ختم 2026-12-07)
R7 نُفذت كاملة من v2.15.2 الطازجة وفق أمر التنفيذ + الملحق 1: البنود التسعة أحمر-أخضر (T-109..T-143) ·
الأبواب الأربع خضراء على المنصتين (746/0/2 لينكس · 685/0/2 ويندوز تحت wine) · تشغيل حي كشف وأصلح عيب routing ·
فحص متبادل بوكيلين حتى التراضي · ختم 2.18.0 وحزمة v2.16 وبصمتها خارجها. خريطة المنفذ: أمر التنفيذ §2 هو المرجع،
وPROGRESS_LOG مقطع R7 هو السجل اللحظي، وAFRAIM72-V2.16-ROUND-REPORT.md هو التقرير الجامع.
