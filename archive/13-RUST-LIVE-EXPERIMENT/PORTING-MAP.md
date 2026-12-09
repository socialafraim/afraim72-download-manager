# PORTING-MAP — ماذا بُني في التجربة الحية مقابل ما لم يُبنَ (v2.10-R5 ثم R6 ثم R7 ثم R8 ثم R9)

> **تحديث R7 (2026-12-03):** دورات الأربعة أضافت 5 وحدات + 6 أطقم اختبار + أداة جسر

> **تحديث R8 (2026-12-03):** الحصاد الحي من الروابط السبعة (qBittorrent · MisterDM ·
> Ezoo · Ghost-Downloader-3 · Prism) بوكيلين بحث + أزواج تنفيذ ودورة (سجّل/بلّغ/طبّق):
> 10 مميزات جديدة (§9 أدناه) + settings v5 + عيبان حيان مصلحان red/green (D1 صمت
> التيار يعلق pause · D2 sidecar بلا EOF) — البوابة 198→**261 PASS** — حي L42..L50
> (الخام في LIVE-RUN-LOG — برهان stop-keep: live.bin 348,160 بايت نهائي على القرص).
> موسعة — البوابة **198 اختبارًا** (من 66) والتفاصيل في §1-مكرر أدناه وPROGRESS-R7.md.

> **تحديث R9 (2026-12-03):** الحصاد الثاني من الروابط السبعة نفسها — 3 أزواج بحث
> → **96 مرشحًا** → P4 تحقق كود لكل مرشح → **11 ميزة معتمدة** نفّذتها الأزواج A/B/C
> في ثلاث دورات بمراجعة متبادلة (P5 CONSENSUS) + **13 عيب مراجعة (D1..D13) أصلحها
> المنسق** + قانون disk_name من اكتشاف L51 — البوابة 261→**355 PASS** — settings
> v5→v6 — موقع FFI خارجي واحد مسند (statvfs) — حي L51..L61 (الخام في LIVE-RUN-LOG —
> برهان checkpoint: SIGKILL عند 45% ثم تبنّي الjournal وSHA MATCH على 64MiB) —
> التفاصيل §11-§12 أدناه وPROGRESS-R9.md.
> موسعة — البوابة **198 اختبارًا** (من 66) والتفاصيل في §1-مكرر أدناه وPROGRESS-R7.md.

المرجع الحاكم: 0-FULL-BUILD-RUST-ZERO-TO-END §5/§7 · 8-MASTER §9.5/§9.6/§12 · STAGE 10.
القاعدة: كل صف إما «مبني ومقيس هنا» بدليله في LIVE-RUN-LOG، أو «غير مبني» بسببه المسمّى —
لا صف صامت (قانون 10-UI-TRACEABILITY نفسه مطبقًا على هذه التجربة).

## 1) المحرك — afraim72-core (11 ملفًا)

| الوحدة | الحالة | الدليل / السبب |
|---|---|---|
| `httpdl.rs` — HTTP core (64 اتصال، Range+If-Range/ETag/LM بتغطية مباشرة، staging journal يُحفظ بعد الكتابة، سلم 1/2/4/8/16/30s بتصعيد إعادة-الصف، SHA-256+حجم، لا-overwrite، disk_gate مفصولة ومختبَرة، سرعة نافذة 2s ÷2 كإيقاع كتابة/لوج، خيط الطول المجهول المنفصل، الإيقاف لا يُمرِّر جزئيًا كنجاح، **تحصينات R6: قائمة redo لكل قطاع (claim لا يتراجع — لا إعادة جلب لنطاقات مكتملة) + pos متصل لا يقفز ثغرات + التقدم من watermark الفريدة — لا تضخم فوق الإجمالي ولا فساد استئناف؛ وبلمسة الإقفال: حارس journal الإرث version<2 يُرفض مسمًى)** | **مبني ومقيس حيًا** | L2/L3/L4/L5/L13/L15 + L20..L25 (R6) + 13 اختبار engine_http |
| `bridge.rs` — BRIDGE-API كاملًا (7272→7290، HMAC v1+v2، nonce 5 دقائق، ±120s/v2 ±60s clock-skew مُسمّى، bad-token مُسمّى، origin + ext_allow بتثبيت المعرفات + قاعدة فارغ-الأصل لنافذة الاقتران فقط، /pair بنافذة 10 دقائق + **رمز مخزّن** يطبع مع --pair، /ping /queue /add /pause-all **حقيقي** /resume-all /adopt **يسجل عنصرًا فعلًا** /rss/check صادق، 401/403/409 موسومة، **قفل المثيل الواحد** بملف PID) | **مبني ومقيس حيًا** | L11/L12/L14/L16/L17/L18 + 20 اختبار bridge_gate |
| `bencode.rs` — bencode + .torrent + magnet (infohash SHA-1 على بايتات info الخام، tr= verbatim، معاينة الاسم/الحجم/القطع/الملفات) | **مبني ومقيس حيًا** | L6/L7/L8 — infohash سينتل طابق المنشور عالميًا |
| `settings.rs` — مخزن Rust بمخطط schema_version (هجرة v1→v2 أحادية الاتجاه، حفظ ذري fsync+rename، لا مسح العلامة قبل الدوام) | **مبني ومختبَر** | 3 اختبارات (roundtrip/hجرة/فشل الحفظ) |
| `secret.rs` — SecretStore (AES-256-GCM + ملف مفتاح 0600، عبث = رفض صارم، هجرة v1 نصية أحادية) | **مبني ومختبَر** (مسار DPAPI-الويندوز موثق لا مُقاس) | 4 اختبارات — H-11/R-11 محترمان |
| `hls.rs` — m3u8 (master/media، AES-128 = AES-CBC توثيق RFC 8216، رفض DRM صريح قبل أي segment — F-043، حل روابط نسبية بعد redirect) | **مبني ومختبَر** (تنزيل HLS الفعلي Phase 1) | 4 اختبارات |
| `rss.rs` — RSS 2.0/Atom + فلتر حلقات SxxEyy/1x02 | **مبني ومختبَر** (مخزن الخلاصات Phase 3) | 3 اختبارات + جلب حي L10 |
| `sched.rs` — نوافذ alt-speed (عبور منتصف الليل، أيام، H-5 by-construction) + كوتا GB للطوابير | **مبني ومختبَر** (الربط بالمجدول Phase 2/3) | 4 اختبارات |
| `engine.rs` — منسق العناصر والحالات (Active/Paused/Done/Failed/Missing) + حلقة أحداث 200 + إزالة بالنطاقات الثلاثة (#dlg-delete) | **مبني ومختبَر** | عبر الجسر الحي L11 + الاختبارات |
| `video.rs` — جسر yt-dlp (سلّم anonymous→tv_embedded→android_vr→cookies، -q best/720p/audio، null-JSON defect) | **مبني — الغياب صادق** (yt-dlp ليس مثبتًا هنا؛ التنزيل-عند-الطلب غير موصول بهذه القاعدة) | L9/L13 رسالة صادقة تسمي D4 |
| `loc.rs` — أزواج EN/AR لكل نص (analogue لar_audit) | **مبني ومختبَر** | اختبار every_key_has_en_and_ar |

## 2) CLI — afraim72-cli (عقد 01-MASTER §3)

| الأمر | الحالة | ملاحظة |
|---|---|---|
| `probe <url>` / `get <url>` (`-o -c --sha256 --on-changed`) | **مبني ومقيس حيًا** | الأسطر حرفيًا: [probe]/[get]/[done] والهاش آخر سطر |
| `--headless -o -q <video-url>` | **مبني ومقيس حيًا** (مسار الملف المباشر) | سلم yt-dlp يُسمّي غيابه — لا تزييف |
| `torrent probe <file\|magnet>` | **مبني ومقيس حيًا** | معاينة كاملة + trackers verbatim + حدود §9.6 مسمّاة |
| `serve --dl-dir [--pair]` | **مبني ومقيس حيًا** | الجسر + الإعلان عن قفزة المنفذ |
| `tools` / `version` | **مبني** | ffmpeg 7.1.5 · yt-dlp غائب صادقًا |

## 3) غير المبني هنا — بسببه المسمّى (كل صف بحالة صريحة)

| البند | السبب | هبوطه |
|---|---|---|
| واجهة tao+wry + الـ30 شاشة + pixel-compare | لا عرض رسومي في ساندبوكس لينكس | Phase 1 على ويندوز (حلقة §6 في 0-FULL) |
| التراي + MotW Zone.Identifier + DPAPI حقيقي + installer Inno/install.ps1 | مسارات ويندوز حصرًا | Phase 0/4 على ويندوز (الموثق: zip 4,972,583 B مُقاس سلفًا) |
| محرك التورنت السلكي (handshake/قرناء/قطع 16KiB SHA-1) + DHT + live torrent manager | لم يُبنَ في هذه القاعدة — إعادة بناء منفصلة عن سلسلة 123456 المتراكمة (كومتات 25) | §9.6 الترتيب الثماني تحت engine_gate — البند المفتوح المسمّى |
| parity.sh | شجرة C# غير موجودة في الساندبوكس | يظل ملزمًا على 123456/RUST |
| تنزيل yt-dlp/FFmpeg عند الطلب + تحقق SHA-256 ضد منشور (D4 فعليًا) | يتطلب مراسى توزيع مثبتة (GitHub releases sums) — قناة الشحن موثقة لا منفذة هنا | Phase 1 (contract §3) |
| الالتقاط من إكستنشن داخل متصفح حقيقي | لا متصفح في الساندبوكس — حُاكي بعميل موقّع | 12-EXTENSION-MV3 هو المرجع المنفذ؛ التثبيت الفعلي Load unpacked على ويندوز |
| تبديل الاسم على القرص لاسم العنصر من /add | تبسيط مسجل: الملف يُسمّى من URL النهائي والاسم المخصص يظهر في /queue | توحيد عند بناء طبقة العناصر الكاملة (Phase 1) |
| «دفعات ≤25ms» | الثابت BATCH_FLUSH_MS=25ms يقود إيقاع حلقة التقدم/journal كما نُفِّذ؛ دمج كتابات الشبكة المؤجل واجهة المحرك الكاملة | توضيح مراجعة X — الصياغة الحرفية في STAGE 10 تبقى كونتراكت البناء الكامل |

## 4) الاختبارات (66) — خريطة أسماء الحارس

- engine_http (13): probe_sizes · head_blocked_falls_back · sha_across_8_conns ·
  **resume_after_interrupt** (علامة مائية > 0 لا بدء من الصفر) · **changed_file**
  (If-Range → ChangedOnServer → KeepPartial يرفض اللصق / Restart يعيد نظيفًا) ·
  no_ranges_single_stream · 429_ladder · sha_mismatch · never_overwrite (1)..(999) ·
  disk_space · speed_zero_on_stall · **progress_never_exceeds_total_when_chunks_are_requeued** (R6: العد المزدوج ممنوع) · **resume_after_intra_segment_hole_never_skips_bytes** (R6: pos لا يقفز ثغرات) · **legacy_v1_journal_is_refused_named_not_resumed** (إغلاق R6: journal الإرث version<2 يُرفض مسمًى).
- bridge_gate (20): 401 بلا توقيع · v1 200 · replay 401 · stale-time 401 ·
  wrong-token 401 · web-origin 403 · pair+wrong-code 403 · pair-web 403 ·
  duplicate 409 · unsupported-kind 409 · queue صادقة فارغة · pause/resume ·
  **port_hop_announced** (D19/R13).
- misc_gate (6): EN/AR زوج لكل مفتاح · ثوابت ملزمة (64/3/exts/opt-in) ·
  SecretStore عبث+هجرة · torrent+magnet verbatim · HLS-CBC+DRM-رفض · RSS+فلتر.
- core lib (26): bencode/settings/secret/hls/rss/sched/video/loc الداخلية.

## 5) الأدوات

- `source/tools/gate.sh` — البوابة (fmt + clippy -D warnings + cargo test) بلوج خام.
- `source/tools/bridge_client_live.py` — محاكي الإكستنشن الموقّع (BRIDGE-API §2 حرفيًا):
  pair → ping v1+v2 → queue → add حقيقي → مراقبة → pause/resume → rss/check →
  قوانين العبث الأربعة. يعمل ضد `afraim72 serve` على أي منفذ.
- `source/tools/bridge_client_live_r7.py` — (R7) الجلسة الموسعة: categories/tags/
  search/a72list/trash+restore/speed-windows/watched-drop/rss-rules+check/sweep —
  الخام في LIVE-RUN-LOG L39.

## 6) أُبني في R7 — الوحدات الخمس الجديدة (كلها مبني ومختبَر هنا)

| الوحدة | الحالة | الدليل |
|---|---|---|
| `organize.rs` — الطبقة التنظيمية (D14-1/2/3 + H-6): تحقق شجرة الفئات/الأسماء + حارس path-traversal fail-closed (canonicalize + رفض lexical لـ"..") + تطبيع الوسوم | مبني ومختبَر | 7 اختبارات + هجمات المراجع X (12 شكل هجوم مسار incl. symlinks حقيقية — كل الهروبات مرفوضة) |
| `listio.rs` — .a72list تصدير/استيراد (O-3): schema+version رفض الأحدث + ids فريدة | مبني ومختبَر | 6 اختبارات + roundtrip سلكي L39 |
| `rssrules.rs` — قواعد RSS (H-8): مخزن ذري بtemp فريد (pid+counter — MAJOR من مراجعة M) · matching يونيكود · dedupe داخل الخلاصة · SEEN_CAP 500 بحدود مقاسة · clone/export/import | مبني ومختبَر | 20 اختبار rssrules_gate |
| `watched.rs` — مجلدات مراقبة (D14/O-3): .a72list/.txt → استيراد حقيقي ثم إعادة تسمية .imported بترقيم لا-كتابة-فوق | مبني ومختبَر | L39 حيًا (إسقاط حقيقي استورد وعنصر دخل الطابور) + وحدات |
| `md5.rs` — MD5 داخلي (RFC 1321) لDigest auth | مبني ومختبَر | 7 ناقلات RFC + تزايدي=لمرة-واحدة + 16/16 مطابقة md5sum (مراجع P) |

## 7) أُبني في R7 — امتدادات الوحدات القائمة

| السطح | الحالة | الدليل |
|---|---|---|
| settings **v4** (watched_folders + alt_speed_windows + watch_interval_secs + هجرة) | مبني ومختبَر | auto/settings tests |
| sched::civil_from_unix (H-5 — Hinnant) | مبني ومختبَر | 7 حقب مقابل GNU date مستقلًا |
| httpdl: Pacer throttle (sleep-only, stop-aware) + mirrors failover عند الprobe + Digest auth (7616/2069 شامل القديم no-qop) + HostLimiter (429/503 backoff متعلَّم) + sidecar تلقائي (H-4) + حارس range-lying | مبني ومقيس حيًا | gate2 21 + engine_http 14 + L34-L38 حيًا |
| engine: trash/undo (H-1) + effective_limit + loss_report (O-10) + sweep_empty_dirs (O-9) + provenance (final_url/attempts عند failover فقط) | مبني ومقيس حيًا | honesty 11 + L38/L40 حيًا |
| video::plan_playlist (O-6) نقي | مبني ومختبَر | وحدات بمعدّد استدعاءات exists |
| bridge: /categories×3 + /items/{category,tags,remove} + /queue?query + /a72list + /trash×2 + /watched×4 + /speed×3 + /rss/rules×7 + /items/loss + /maintenance/sweep + /add بمفاتيح mirrors/credentials (لا صدى للسر) | مبني ومقيس حيًا | bridge 20 + org 13 + commit 3 + auto 18 + honesty 11 + L39/L40 حيًا |
| cli: serve --token-file (H-19) + --utc-offset-min + get --mirrors/--auth/--limit-kbps/--playlist | مبني ومقيس حيًا | cli 10 + L36/L37/L41 حيًا |

## 8) غير مبني في R7 — بسببه المسمّى (لا صف صامت)

| البند | السبب |
|---|---|
| O-1 ضغط/تقسيم · O-2 أرشفة تلقائية | يتطلبان تبعيات أرشيف جديد (zip/tar) — قرار تبعيات موثق مطلوب (سجل R7 §1-د) |
| O-4 بدء صامت واجهة · O-5 إعادة تحميل الصفحات (خلف F-044) · O-7 بث يوتيوب المباشر · O-11 مصالحة الفيديو · O-12 لغة المثبّت · O-13 تصغير نافذة التقدم | مسارات واجهة/ويندوز/yt-dlp-قناة-توزيع — خارج نطاق قلب الساندبوكس (§3 أعلاه) |
| persistence لعناصر القائمة | موثق من دورة 1 (السجل في الذاكرة) — طبقة العناصر الكاملة Phase 1 |
| تعلّم الخنق منتصف-النقل | SCOPE note في httpdl (التعلم عند الprobe) — backlog مسمّى |
| مطابق SHA256SUMS للأسطر الفرعية (تخطيط ubuntu ./netboot/x) | يطلب اسم مسار كامل — مسجل بL34 دليلًا حيًا |
| NTLM (spike sspi ويندوز) · تبعيات أرشيف | §1-د في PROGRESS-R7 (خلف قرار) |

## 9) أُبني في R8 — الحصاد الحي من الروابط السبعة (2026-12-03 — PROGRESS-R8)

| السطح | الحالة | الدليل |
|---|---|---|
| `batch.rs` جديد — تنزيلات دفعية مرقّمة (MDM/Ghost/Prism clean-room): placeholder `*`/`{n}`/`{a}` · from/to/step/pad · سقف 500 · guards checked_add | مبني ومختبَر | 11 اختبارًا وحدات + /add-batch حيًا (count 3 · سقف 501/400 · placeholder 400) |
| `ef2.rs` جديد — توافق IDM .ef2: import/export blocks (referer/cookie/UA/filename) · رفض مسمى برقم سطر | مبني ومختبَر | 9 اختبارات وحدات + حي: تصدير format=ef2 · استيراد headers_dropped=1 بإفصاح صريح · خطأ برقم سطر |
| settings **v5** — duplicate_policy (ask/numbered/resume/allow، default allow) + on_complete_command (None) + هجرة v4→v5 بقيمة أولًا | مبني ومختبَر | settings tests (v4→v5 + validate مسمى) + حي: runtime routes |
| engine: add_checked/AddRefusal{Duplicate} (القديم add = Allow) · numbered_name · set_name display-only · stats session حقيقية عند كل Done/Failed + stats_json · fire_on_complete spawn بلا شِل ({path}{name}{url}{sha256}{category}) · url_updates mailboxes + request_url_change | مبني ومقيس حيًا | r8_engine_gate 11 + حي L42 (ask 409/resume reuse/numbered rename) + L44 (hook أطلق فعلًا بمسار {path}) + L47 (تغيير URL mid-flight اكتمل 6.9s) |
| httpdl: OnStop{ResumeDefault,FinalizePartial} + DownloadOptions.url_update قناة (قراءة قبل كل chunk + تحديث current_url في الjournal) + ChecksumNotice من هيدرات Content-MD5/x-goog-hash/Digest/Repr-Digest (تحذير ناعم لا فشل) + b64_decode داخلي + HostLimiter saw_success/record_forbidden/record_soft_limit + file_name_from_url نُشرت pub | مبني ومقيس حيًا | engine_http 21 + حي L49 (live.bin 348,160 بايت نهائي على القرص) + L50 (bad.bin اكتمل ناعمًا) |
| **إصلاحان حيان red/green** — D1: صمت التيار كان يعلّق pause حتى 300s → timeout_read(1s) + فحص stop عند كل timeout + progress tick على الصمت (0 B/s صادق) · D2: sidecar بلا EOF كان يعطل البدء حتى 10s → timeout_read(1s) وكل ما وصل يُفحص. **قانون ureq المدون:** Request-level .timeout() يستبدل socket read timeout عند كل قراءة (DeadlineStream) — أزيلا من الموقعين | مصلح ومثبت red→green | engine_http::single_stream_pause_reaches_worker_while_server_is_silent (فشل قبل الإصلاح، green بعده) |
| bridge: /add duplicate_policy (settings + باراميتر policy يعلوها · 409 refusal) · /add-batch · /stats · /items/url · /items/name · /a72list?format=ef2 · /a72list/import-ef2 (إفصاح headers_dropped) · /settings/duplicate-policy · /settings/on-complete (null=OFF) · stop_keep:true يوصل OnStop::FinalizePartial | مبني ومقيس حيًا | bridge_gate 38 + حي L42..L48 |
| tests: r8_engine_gate.rs جديد (11) · bridge_gate 20→38 · engine_http 14→21 | مبني | **البوابة النهائية R8: 261 PASS / 0 FAIL · fmt 0 · clippy -D warnings 0 · صفر تبعيات جديدة · صفر unsafe** (كانت 198) — GATE-R8.log |

## 10) غير مبني في R8 — بسببه المسمّى (لا صف صامت)

| البند | السبب |
|---|---|
| checksum_warning per-item عرضًا في /queue | الحقل يصل في نهاية التنزيل داخل worker والengine لا يخزنه per-item بعد — يتطلب حقل Item جديد (مؤجل مسمى في 7-DELTA §V) |
| aria2-RPC محدود (addUri/getVersion) · API keys + incremental sync rid (qBT) | قيمة حقيقية لكن نطاق جولة جديد — مسجلة في ROADMAP (§1-د PROGRESS-R8) |
| overwrite-on-complete staging (MDM) | أكثر تعقيدًا من بقية السياسات — مؤجل مسمى |
| native messaging host · HLS/m3u8 · TLS fingerprint · site grabber · ZIP remote preview · per-site rules/proxy | خارج نطاق HTTP-core لهذه الجولة — موثقة كمراجع في PROGRESS-R8 §1-د |

## 11) أُبني في R9 — الحصاد الثاني من الروابط السبعة (2026-12-03 — PROGRESS-R9)

> ملاحظة ترقيم: §10 محجوز تاريخيًا لجولة R8 (غير مبني في R8) — أقسام R9 تكمل من §11.

| السطح | الحالة | الدليل |
|---|---|---|
| `httpdl.rs` (الزوج A): **R9-2** حارس نوع المحتوى — PayloadClass/classify_payload · allow_html override · DlError::WebPageInsteadOfFile · **صفر بايت على القرص عند الرفض** · bypass تحقق الchecksum · **R9-10** sanitize_file_name — 22 اسم جهاز Windows محجوز شامل صيغة stem · محارف تحكم · نقاط/مسافات ختامية · سقف 255 بايت آمن UTF-8 يحفظ الامتداد (موصولة في file_name_from_url) · **R9-1** أنواع/تطبيق — CookieEntry/CookieJar (suffix-domain + path match · RFC Expires/Max-Age · مدخلات مجمّدة · حارس امتصاص عبر-النطاقات) + DownloadOptions.headers/cookies/cookie_jar · **R9-3** provider seam + فحوص mid-flight 256MB/10s → DlError::DiskFull · **R9-11** ثابت checkpoint — sync_data **غير مشروط** قبل كل journal persist (مراجعة D6) + save_journal tmp→sync_all→rename ذريًا + قص الذيل "journal-tail-beyond-data" · validate_custom_headers (يرفض CR/LF/فارغ/أسماء مديرة) · **DownloadOptions.disk_name** (قانون L51) | مبني ومقيس حيًا | engine_http **21→40** (+19) + inline · حي L51 (رفض zero-bytes ثم override 43 بايت) · L52 (file_CON + ≤255) · L61 (SIGKILL → تبنّي الjournal) |
| `engine.rs` (الزوج B): **R9-4** خط السجلات — Event بseq/ts/level/topic/download_id + حلقة 2000 + log_since(since, level_min, limit) + legacy log() wrapper · **R9-1** مخزن الكوكيز الدائم (SecretStore بمفتاح "cookie_jar" · cookies_list/add/remove بقيم مقنعة) · **R9-6** SearchQuery sort(SortKey)/dir/limit/offset/ids + queue_json_filtered + الحقول السلكية الإضافية · **R9-5** revision AtomicU64 + item.rev + حلقة removed 500 + sync_snapshot/sync_delta {rid,full,items,removed,server_state} · **R9-9** inspect hooks (probe reuse قراءة-فقط — لا كتابة ولا bump · mirrors_tried صادق) · **R9-3** disk watchdog — DiskFull → Paused "disk-full" لا Failed أبدًا + hysteresis + tick خمول 30s (D1) + استئناف بهامش 16MB + disk_free غائب عند التعذر (D2) · **R9-7** set_proxy_url/get + قانون commit + item_proxy يلازم العنصر عبر الاستئنافات + add_checked_with_proxy · disk_name في add/resume (قانون L51 — loss-report باسم العنصر) | مبني ومقيس حيًا | r9_gate **38** + r8_engine 11 + honesty 11 · حي L55 (امتصاص مقنع + عزل) · L57 (دلتا = العنصر المتوقف بالضبط) · L58 (inspect لستة []) · L59 (disk_free مطابق مع df) · L60 (بروكسي + proxy-unreachable) |
| `settings.rs`: **SCHEMA 5→6** — proxy_url + هجرة أحادية الاتجاه بقيمة أولًا + validate (http/https · مضيف غير فارغ · socks مرفوض بالاسم) — **الهجرة الوحيدة في الجولة** | مبني ومختبَر | lib **89→106** (+17) + حي L60 (set/clear/null) |
| `bridge.rs` (الزوج C): GET /log بأخطاء 400 مسمّاة bad-since/bad-level/bad-limit · AuthGuard — 5 فشل/300s → **403 {"error":"banned","retry_after_secs":N}** + /ping و/pair معفيتان + النجاح يصفّر + **SECURITY_HEADERS على كل جواب** · /cookies + /cookies/add + /cookies/remove (القيم مقنعة *** · missing-cookies/bad-cookie-entry/missing-name/missing-domain) · /add المفاتيح الجديدة allow_html/headers/cookies/proxy_url · /queue باراميترات sort/dir/limit/offset/ids بأخطاء bad-sort/bad-dir/bad-limit/bad-offset + الظرف الإرثي سليم · GET /sync?rid= (bad-rid) · POST /inspect (missing-url) · /stats disk_free_bytes · POST/GET /settings/proxy (missing-proxy-url/bad-proxy-url · قناع user:***@host) · فشل المصادقة يبعث Warning/Auth (D10) | مبني ومقيس حيًا | bridge_gate **38→58** (+20) · حي L51..L60 |
| `tests/r9_gate.rs` جديد — **38 اختبارًا** (ترتيب seq · ring مقيد · log_since · AuthGuard · jar · query · sync · inspect · disk provider seam محقون · checkpoint ordering) + أدوات الحي source/tools/live_servers_r9.py + bridge_client_live_r9.py | مبني | البوابة النهائية R9: **355 PASS / 0 FAIL · fmt 0 · clippy -D warnings 0 · صفر تبعيات جديدة · موقع FFI خارجي واحد مسند (statvfs)** (كانت 261) — GATE-R9.log · THIRD_PARTY_NOTICES **114 crate** (0 بلا رخصة) |
| **13 عيب مراجعة (D1..D13) أصلحها المنسق** — أبرزها: D1 tick خمول 30s للاستئناف · D2 قانون المفتاح الغائب · D4 تنظيف item_proxy عند الإزالة · D5/D7 تعديل FFI المسند + cfg pointer64 · D6 sync غير مشروط · D8 تسمية اختبار · D10 أحداث Auth · D11 بانر serve · **قانون disk_name من اكتشاف حي L51** (الاسم الصريح هو اسم القرص · الاستئناف يعيد الختم · honesty_gate يثبت الjournal بالاسم المقرر) · **flake ال429 حتمي** بنوافذ محقونة عبر واجهة الlimiter | مصلح ومثبت red→green | GATE-R9-FIXES.log (أحمر — failureان قبل الإصلاحين) → GATE-R9.log (أخضر) |

## 12) غير مبني في R9 — مؤجل بقرار مسجل (لا صف صامت — التفصيل الكامل في Research/R9/R9-DECISIONS.json — 82 مرشحًا)

| البند | السبب المسمّى |
|---|---|
| SOCKS/PAC + كومة البروكسي الكاملة (system/SOCKS4/5) | SOCKS يحتاج ميزة socks-proxy → crate جديد (قانون صفر تبعيات)؛ PAC/النظام لاحقًا — HTTP/HTTPS اليدوي نُفذ في R9-7 |
| TLS-fingerprint | تبعية ثقيلة — خارج قانون التبعيات لهذه الجولة |
| aria2-RPC (addUri/getVersion) · MCP | سطح كبير — جولة جديدة مسمّاة |
| ZIP remote preview | يحتاج inflate (flate2-class) — لا crate مسموح؛ variant STORED منخفض القيمة |
| data-cap N MB / H hours | QueueState.quota_gb + apply_quota موجودان لكنهما **سلك ميت** (لا منادين خارج اختبارات sched.rs) — موثق؛ الربط + النافذة المتدحرجة لاحقًا |
| per-site rules table (جدول مرتب لكل موقع) | R9-1 وضعت الأساس (ترويسات/كوكيز لكل تنزيل) — الجدول المرتب جولة قادمة |
| أسطح desktop GUI/notify | محدودة الساندبوكس (لا عرض رسومي) — مسارات ويندوز Phase 1 |
| تغليف المنصات (installer / update channel) | معدة-غير-متحقق هنا (الساندبوكس لا يشغّل مسارات ويندوز) |
| منتجو Topic::Server/Scheduler/Rss | المفردات مجمّدة بالعقد — لا منتجين بعد (مراجعة D13 — مؤجل مسمّى) |
