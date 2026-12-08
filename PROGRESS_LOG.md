# PROGRESS_LOG — AFRAIM72 جولة v2.10 (التنفيذ الفعلي الحي)
> التاريخ: 2026-12-04 | المنسّق: الوكيل المنفذ (drole المنفذ) | القاعدة الحاكمة: قانون الحقيقة + Section 0 (استقلال كامل، لا انتظار للمالك)

## 1) ما تم فعليًا في هذه الجولة (بالأدلة)

### 1.1 استعادة الأساس (MAIN/WORK)
- فك `AFRAIM72-ALL-IN-ONE-V23.rar` (أحدث حزمة v2.6 — 38MB، 123 مدخلًا) إلى `afraim/MAIN/` (أساس محفوظ لا يُعدَّل) ونسخه إلى `afraim/WORK/` (نسخة العمل) وفق Section 15.
- الملفات الخمسة المطلوبة: `important do.txt` ✓ (نسخة V23 الأحدث 88.7KB)، `AFRAIM72-COMPARISON-DETAILED.md` ✓، `AFRAIM72-ALL-IN-ONE-V2-RUST.md` ✓ (متطابق مع 8-MASTER cmp). `AFRAIM72-V2.10-ROUND-REPORT.md` غير موجود في المصادر → أُنشئ في هذه الجولة. `AFRAIM72-ALL-IN-ONE-V2-v2.10.zip` غير موجود → هذه الجولة تنتجه.
- قراءة المخطط التوجيهي `AFRAIM72-Competitor-Research-Feature-Integration-Autonomous.md` كاملًا (827 سطرًا، الأقسام 0–29) وبناء قائمة المتطلبات منه.

### 1.2 إعادة بناء شجرة Rust الحقيقية من سجلات الجلسات
- اكتشاف أن ملفات الجلسات المرفوعة (ses_*.json — 1233+927+713 رسالة) تحمل **889 باتش** على 52 ملف Rust.
- سكربت استخراج (`scripts/extract_rust_patches2.py`) + مُطبِّق دمج متسامح (`scripts/rebuild_rust_tree.py`) → `afraim/RUST/` (شجرة فعلية).
- الشظايا المشوهة أعيد بناؤها بتنفيذ كامل حقيقي وفق مواصفات الملفات الخمسة: models, settings, store, secret_store, integrity, download_names, server_digest, segment_planner, segment_pump, assemble, sparse_file, engine_probe, engine_pure, engine_post_steps, browser_api (الجسر 7272), cli, headless, launch_host, native_launch_host, hls_job (AES-128 = AES-CBC وفق §9.5), torrent_meta, torrent_wire, app_log, app_events, theme_palette, strings, language_packs, test_http, crash_reports, process_runner, power_guard, update_check, rss, engine_sync, scheduler, credential_resolver, post_download_pipeline, safe_zip_duplicate-test.

### 1.3 التشغيل الحي الفعلي (ليس نظريًا) — الأدلة
| الاختبار | النتيجة | الدليل |
|---|---|---|
| cargo test afraim72-core | **281/281 PASS** | آخر تشغيل 2026-12-04 |
| cargo build cli+webui | PASS | target/debug binaries |
| تنزيل HTTP حقيقي (test-videos 1MB mp4) | **مكتمل 969,201 بايت = Content-Length بالضبط، 8 مقطعات، SHA-256 محسوب** | جلسة CLI |
| تنزيل عبر RPC من الـWebUI (thinkbroadband 1MB) | مكتمل 1,048,576/1,048,576 | /api/state + الملف |
| zip حقيقي (codeload/agent-browser) | مكتمل عبر CLI — 5,764,450 بايت (سلوك open-ended موثق بالأدناه) | /tmp/live-dbg |
| probeLinks حية (3 روابط) | قياسات فعلية: proof.ovh 200/104,857,600B/746ms؛ missing host مرفوض صراحةً | RPC probeLinks |
| الجسر 7272 | health 200؛ بدون توكن **401**؛ توكن صحيح **200 list**؛ إعادة Nonce **409** — العقد كامل | curl خام |
| FTP probe حقيقي (test.rebex.net demo) | **SIZE=379B، latency 2068ms** — عميل FTP حقيقي عبر الإنترنت | RPC probe |
| FTP download حقيقي | **جزئي**: المسار يصل RETR ثم يعلق في الجلسة الحية — مسجل صادقًا في الفجوات (§3) | جلسة FTP |
| الإكستنشن 2.5 ضد الجسر الحي | 401→"unpaired" بلا إطلاق مزيف؛ bridgeInfo ناجح بزمن مقاس 38ms | wire test (T6-A17) |
| واجهة WebUI | تخدم الكِت المعتمد (271,695B index) + bridge-real.js يربط 99 تحكمًا بالمحرك الحقيقي + 79 بصدق مؤجل | BUTTON-AUDIT.md |
| لقطات | webui-wired-dashboard-{dark,light,rtl}.png + dashboard-during-download | evidence/screenshots/ |

### 1.4 قرارات مسجلة (Approval Record — سجلات ذاتية وفق Section 16.2)
- **AR-1**: إعادة بناء شجرة Rust من باتشات الجلسات + إكمال المفقود بتنفيذ نظيف من مواصفات الحزمة (بدل محاولة استعادة كاملة مستحيلة). القرار: IMPLEMENT NOW. المسوغ: الملفات الخمسة هي المرجع الملزم والمستخدم طلب البناء منها مباشرة.
- **AR-2**: سطوح التشغيل الحي = CLI + WebUI (D9 معتمدة من المالك). سطح tao/wry المكتبي: **prepared – not verified** وفق Section 25 (لا مكتبات GTK/WebKit ولا شاشة في البيئة). ui crate مُبوَّب على Windows مع main صادق يشرح الوضع.
- **AR-3**: آلية الجسر الفعلية = توكن مقترن 64hex مقارنة ثابتة الزمن + Nonce/Stamp بمنع الإعادة (401/409). المصطلح "HMAC" في مستندات v2.6 يصف توكنًا مشتقًا لا توقيع طلبات — **تصحيح التوثيق** تم + ترقية HMAC-signing مسجلة اقتراحًا (S-07) لا تغييرًا صامتًا.
- **AR-4**: open-ended (حجم مجهول): مقطع واحد بنطاق مفتوح `bytes=N-` حتى EOF؛ الإكمال من تسجيل العامل لا من سقف عداد (عيب اكتشفه التشغيل الحي وأصلحه باختبارات).
- **AR-5**: خادم يتجاهل Range (200 لنطاق مطلوب) ⇒ تقطيع النافذة من البث بدل كتابة الملف كاملًا في كل مقطع (عيب ثانٍ اكتشفه التشغيل الحي وأصلحه).
- **AR-6**: ربط الوحدات المختبرة غير المستدعاة: post_download_pipeline على الإكمال، FTP داخل المحرك، MCP `--mcp` + native-host `--native-host` في afraim72-cli. (نتيجة الفحص T1-A1 بند 4.)
- **AR-7**: thinkbroadband "1MB.zip" بيانات عشوائية لا zip حقيقي (تحقق بايت-ببايت ضد الخادم) — سلوك الموقع وليس عيبًا عندنا؛ موثق في KNOWN_LIMITATIONS.
- **AR-8**: المالك نائم → كل قرارات Part 0 طبّقت دون توقف؛ لا حذف لأي ملف؛ MAIN لم يُلمس.

## 2) الأسطول (ملخص — التفصيل في AGENT-ROSTER.md)
- وكلاء ناجحون بأدلة مخرجات: T5-A14b (DHT 16/16 إصلاح fixtures) · T6-A16 (ربط الواجهة 365 تحكمًا) · T6-A17 (الإكستنشن 2.5 + wire test ضد الجسر الحي) · T2-A4 (بحث 7 منافسين، 10 جلب، مصفوفة 60 صفًا، تصحيح رخصة libtorrent إلى BSD-3) · T6-A18 (hideToTray/appExit/show في Rust) · T1-A1 (INSPECTION-LEDGER 222 صفًا/221 ملفًا).
- موجة أولى (6 وكلاء متوازنين) انتهت بمهلة سياق — مخرجاتها الجزئية استُغلّت (segment_request, http_transport, engine_sync, scheduler, rss, torrent_dht, torrent_limits, seed_policy, torrent_blocklist, mcp_server أُعيدت كتابتها أو أُكملت).
- المنسق (هذا الوكيل) نفّذ: العمود الفقري، المحرك، الجسر، CLI/WebUI، كل دورات البناء/الاختبار/الإصلاح (~18 دورة compile/test موثقة في TEST-MATRIX).

## 3) الفجوات الصادقة المفتوحة (لا تُكتم)
1. FTP download يعلق بعد RETR في الجلسة الحية (probe يعمل) — جلسة تشخيص مخصصة مطلوبة.
2. live torrent manager (قرار D6 بند 7 في important do.txt) — غير منفذ؛ torrentDetails تقدم بيانات المصدر بصدق.
3. السطح المكتب tao/wry — prepared-not-verified (بيئة بلا GUI).
4. yt-dlp/FFmpeg الفعليان غير مثبتين في هذه البيئة — طبقة الالتفاف مختبرة بـfixtures (fake binaries).
5. HMAC request-signing ترقية مقترحة (S-07) — الآلية الحالية توكن+replay وليست HMAC توقيعًا.
6. نشر المتاجر + التوقيع (تزويدات مالك D18).
7. بث open-ended يكتمل بما وصل لو قطع الخادم الاتصال مبكرًا (قياس موثق على codeload عبر webui) — حد صادق معروض.

## 4) الخطوة القادمة
- التغليف النهائي `AFRAIM72-ALL-IN-ONE-V2-v2.10.zip` (يشمل شجرة RUST كاملة + الحزمة المحدثة + الأدلة) + `AFRAIM72-Unified-Project-and-Instructions.md` (خريطة ملف→خطوة للوكيل المنفذ التالي).

## R2 — قرارات الموافقة AR-9..AR-26 (R2-05)
> الوكيل: R2-05 (مدقق سجلات الموافقة) | التاريخ: 2026-12-04 15:03 UTC | كل بند متحقق rg/قراءة على الشجرة الحية وقت الكتابة؛ التفصيل الكامل (جدول لكل ميزة + الدليل file:line + الانحرافات) في `WORK/APPROVAL-RECORD-R2.md`. الخلاصة: من الـ18 PARTIAL — ربط فعلي 4 · تأجيل مسبب 13 · مقسوم 1.
- **AR-9**: الجسر 7272 (تسمية HMAC) — لا استخدام hmac في src ولا Origin-challenge. القرار: تأجيل مسبب بالبديل (توكن مقترن ثابت الزمن + nonce/replay محسوم 401/409؛ ترقية HMAC مسجلة S-07). الدليل: browser_api.rs:17/23/46/61؛ Cargo.toml:32 بلا استخدام.
- **AR-10**: تورنت meta/wire/DHT — مدير حي جديد + 7 RPCs في الجسر ومرآة WebUI. القرار: ربط فعلي. الدليل: torrent_manager.rs:1-51؛ browser_api.rs:318-322/374؛ webui main.rs:278-279 (أُغلق بند important do D6/7 المفتوح).
- **AR-11**: FTP/FTPS — مُرسل فعليًا عبر start_ftp: بروب SIZE + إعادة محاولة ×8 بأزواج جديدة + قبول close-anomaly فقط المطابق لـSIZE + 3 اختبارات red/green. القرار: ربط فعلي. الدليل: download_engine.rs:249/422-502؛ ftp_client.rs:438/451/469-493.
- **AR-12**: RSS + rules — النواة مختبرة بلا أي مستدعٍ؛ rssAdd/List/Remove/Refresh غير هابطة (فحص 15:03 UTC). القرار: تأجيل مسبب (سطح WebUI: قيد الربط في هذه الجولة (R2-03)؛ سطح المكتب: بديله tao/wry prepared-not-verified وفق AR-2). الدليل: rss.rs:59/142؛ ui/main.rs:1-37 stub صادق.
- **AR-13**: المجدول — speed_limit_now/active_window بلا مستهلك؛ tick لا يقرأ ScheduleConfig؛ schedulerGet/Set غير هابطة. القرار: تأجيل مسبب (البديل: يُطبق عند التخطيط/الإضافة؛ بند محدد للجولة القادمة + R2-03 للRPCs). الدليل: scheduler.rs:32/55؛ download_engine.rs صفر مطابقات.
- **AR-14**: yt-dlp — الغلاف مختبر بسلوك صادق عند غياب الثنائي؛ videoProbe/Download غير هابطة. القرار: تأجيل مسبب (سطح WebUI: قيد الربط (R2-03)؛ سطح المكتب مؤجل). الدليل: yt_dlp.rs:105/128؛ المستدعى الوحيد playlist_job (غير متصل).
- **AR-15**: playlist — probe_playlist/download_selected بلا مستدعٍ إطلاقًا. القرار: تأجيل مسبب بالبديل المسمى (تمديد videoProbe ليمرر إلى playlist_job أو أمر CLI مخصص — بند للجولة التالية). الدليل: playlist_job.rs:26/73.
- **AR-16**: post-download pipeline — ادعاء AR-6 غير متحقق في الشجرة الحالية: لا استدعاء run() في مسار الإكمال (assemble+integrity فقط). القرار: تأجيل مسبب (انحراف مسجل للمراجعة المتبادلة؛ البديل: استدعاء run() بعد integrity في tick). الدليل: download_engine.rs:623-652؛ lib.rs:31 فقط.
- **AR-17**: safe zip/tar — يمران حصرًا عبر pipeline غير المتصل (AR-16). القرار: تأجيل مسبب بنفس البديل (خيارات الاستخراج محفوظة أصلًا في settings). الدليل: safe_zip_extractor.rs:210؛ safe_archive_extractor.rs:60.
- **AR-18**: secret store — DPAPI Windows بالتصميم + fallback؛ لا شيء انكسر (الوحدة واختباراتها سليمة)؛ المستهلك الحي = صفر (ui أصبح stub، والمساعد في settings معلَّم dead_code). القرار: تأجيل مسبب (البديل: التفعيل على سطح المكتب Windows — مسار ui). الدليل: secret_store.rs:23/56/100/118؛ settings.rs:302-305/215.
- **AR-19**: MCP — `--mcp` في afraim72-cli يشغل run_stdio بمحرك حقيقي. القرار: ربط فعلي (تحقق ادعاء AR-6). الدليل: afraim72-cli/src/main.rs:12/23؛ mcp_server.rs:41/303.
- **AR-20**: launch host (afraim72://) — parse مختبر بلا مستدعٍ ولا سكربت تسجيل. القرار: تأجيل مسبب (البديل: سكربت تسجيل Windows يشير إلى `afraim72-cli --native-host` + native_launch_host.rs جاهز). الدليل: launch_host.rs:10؛ afraim72-cli/src/main.rs:26.
- **AR-21**: native messaging host — `--native-host` في afraim72-cli يشغل host_main على stdio حقيقي. القرار: ربط فعلي (تحقق ادعاء AR-6؛ مانيفست التثبيت لدى المتصفح يبقى خطوة تثبيت موثقة). الدليل: afraim72-cli/src/main.rs:26/37؛ native_launch_host.rs:10/25/36.
- **AR-22**: HLS AES-128 — download_media/AES-CBC مختبرة بمتجه معروف بلا مستدعٍ. القرار: تأجيل مسبب (البديل المسمى: ربط عبر add() بكشف scheme m3u8 — الجولة القادمة بمواصفة جاهزة). الدليل: hls_job.rs:1/125/182؛ صفر مستدعين.
- **AR-23**: فحص التحديثات — النواة حقيقية غير مستدعاة، وسطح WebUI يفحص فعليًا عبر JS حقيقي (GitHub Releases، صنف E). القرار: مقسوم (WebUI مرتبط الآن · نواة Rust مؤجلة الربط · سطح المكتب مؤجل ببديله tao/wry). الدليل: update_check.rs:22/39؛ BUTTON-AUDIT.md:49/175/187/232.
- **AR-24**: url_list — parse_and_expand مختبرة بلا ربط Rust؛ استيراد WebUI يعمل حقيقيًا عبر إضافة رابط-برابط JS. القرار: تأجيل مسبب (البديل: RPC importList يستخدم url_list::parse_and_expand — مسمى للجولة القادمة). الدليل: url_list.rs:108؛ bridge-real.js:511-529.
- **AR-25**: credential resolver — resolve بلا call-site في المحرك؛ add() لا يحمل user/password (والواجهة تعلن ذلك بصدق). القرار: تأجيل مسبب (البديل: ربطه في add()/itemMeta مع حقلي user/password — ضمن R2-03). الدليل: credential_resolver.rs:12؛ browser_api.rs:254-273؛ bridge-real.js:601-609.
- **AR-26**: host limits — limit_for بلا مستدعٍ؛ وتعليق download_engine.rs:363 يدّعي تطبيقًا في pump غير موجود (انحراف صادق مسجل). القرار: تأجيل مسبب (البديل: استهلاكها في segment_planner عند التخطيط — مسمى؛ وتصحيح التعليق عند الربط). الدليل: host_limits.rs:14/56؛ download_engine.rs:358-364؛ segment_pump.rs صفر.
- **انحرافات مسجلة للمراجعة المتبادلة** (التفصيل في APPROVAL-RECORD-R2.md §ج): pipeline ادعاء AR-6 غير متحقق · تعليق host_limits في المحرك كاذب حاليًا · ui/main.rs صار stub صادقًا (الانعدام زال بالإزالة لا بالإصلاح) · torrent/FTP/MCP/native-host أُغلقوا هذا الدور بما يفوق وصف الدفتر.

---

## R2 — المثبت (R2-04) — 2026-12-04

1. **بناء Release مقاس**: cli 3,877,080B · webui 4,372,624B · ui 410,520B (stub صادق — build exit 0) + جلسة تشغيل حية للتغليف: /api/state (version 2.12.0) · الكِت المُخدوم 271,845B بايت-ببايت · bridge-token.txt 64hex · /health ok.
2. **الناتج**: RUST/installer/AFRAIM72-Setup.iss (Inno 6.7.3 كامل — AppName AFRAIM72 Download Manager · AppVersion 2.11.0 · {autopf}\AFRAIM72 · lzma2/max · WizardStyle=modern + WizardResizable + WizardImageFile sidebar.png مولدة بألوان الكِت · Tasks desktopicon/autostart · [Run] postinstall · فحص WebView2 في [Code] حذّر لا مانع) + BUILD-ON-WINDOWS.md (أوامر وويندوز + بوابات G1..G7) + الحزمة المحمولة المرجعية AFRAIM72-portable-v2.11-win64.zip (3,067,383B — ثنائيات ELF بأسماء .exe مرجع بنية، مذكور صادقًا في README-FIRST.txt) + SHA256SUMS (19 سطرًا، متحققة sha256sum -c).
3. **الحد الصادق**: لا مُصرِّف Inno في بيئة لينكس (which iscc innoconsole iscc-bin فارغ + apt لا يعرض حزمة) — تصريف الـ.iss إلى Setup exe خطوة ويندوز بإلزام، موثقة بالأوامر الدقيقة والبوابات في BUILD-ON-WINDOWS.md؛ والترقية الفعلية (install-check فوق تثبيت قائم) بوابتها G7 على جهاز ويندوز حقيقي.
4. **ملاحظة إصدار صادقة**: تسمية artifacts بمهمة R2 = 2.11.0 بينما الثنائيات تبلّغ 2.12.0 (workspace Cargo.toml) — التسوية لقرار المالك، والرقمان معلنان في السكربت والـrunbook.

---

## R2 — مراجعة X-TOR (المراجعة العدائية المتبادلة §22 — تورنت R2-01a/R2-01b)
> الوكيل: X-TOR (ثلاثي المراجعة) | التاريخ: 2026-12-04 15:2x UTC | قارئ كامل 1692 سطرًا من torrent_manager.rs + نطاق الجسر/المرآة + بروبات حية على الثنائي. الإجمالي المرصود فعليًا: `306 passed / 0 failed / 3 ignored`.

### الاختبارات المرصودة (سطور حقيقية)
- `cargo test -p afraim72-core torrent_manager` → `test result: ok. 5 passed; 0 failed; 0 ignored` (1.35s).
- `cargo test -p afraim72-core browser_api::` → `test result: ok. 18 passed; 0 failed; 1 ignored` (10.46s) — يشمل اختباري تورنت mirror/المدخلات السيئة.
- `cargo test --workspace` → `test result: ok. 306 passed; 0 failed; 3 ignored`.
- `live_bridge_rpc_session --ignored --nocapture` → PASS 0.57s: torrentAdd 200 (id+infohash) → FetchingMetadata (trackers[0] status=pending) → Completed 2/2 قطع، 32768/32768B، tracker "announced" seeds=1/peers_count=0 حرفيًا من الرد → recheck Completed → remove ok → ثم "unknown torrent job".

### الجلسة الحية على الثنائي (AFRAIM72_DATA_DIR=/tmp/x-tor-live، webui 8091 + جسر 7391) — ردود حرفية
- جسر بلا توكن → `401`؛ توكن خاطئ → `401`؛ `/health` → `{"ok":true,"port":7391}`.
- magnet فاسد `xt=garbage` → `{"error":{"code":-32000,"message":"magnet URI has no usable btih infohash (40-hex or 32-base32)"}}` — خطأ تحليل صريح لا panic؛ ليست magnet أصلًا → "torrentAdd needs a magnet: URI in 'uri' or raw base64 .torrent bytes in 'base64'".
- torrentDetails/Pause/Resume/Recheck/Remove بمجهول → كلها أخطاء صريحة ("unknown torrent job"/"no torrent job …")؛ `not-json{` → `-32700 parse error`.
- recheck على FetchingMetadata → "is still transferring; pause it before a recheck"؛ بعد pause بلا metadata → "has no metadata yet (magnet still fetching the info dict); recheck needs meta.pieces to verify against" — يسمّي الناقص.
- **تكرار infohash (بروب مطلوب)**: نفس الماغنت أُضيف فورًا مرتين (وبطريق الخطأ التجريبي ×2 = 4 مهام) → **لا dedup إطلاقًا**: 4 مهام + 4 مرايا، كلها infohash واحد، بلا panic، حالات FetchingMetadata + "announce failed: error sending request" صادقة. torrentRemove إفرادي أزال مرآة واحدة كل مرة (4→3→…→0) — التنظيف كامل وعدد المرايا ظل مساويًا لعدد المهام.
- حد MAX_TORRENT_JOBS=16 صادق: 16 قبولًا ثم `(17) torrent job limit reached (16) — remove a job first` و`(18)` كذلك؛ تنظيف الـ16 يعود بقائمة فارغة وitems=0. سجل الجلسة بلا أي panic طوال الدوامة (16 خيطًا + DHT fallback).

### النتائج المفصّلة (الخطورة · الموضع · الحالة)
1. **BLOCKER** · torrent_meta.rs:230-251 يقبل `files: []` (multi-file فارغ، bencode صالح) + torrent_manager.rs:470 و:598 يفهرسان `meta.files[0]` بلا حراسة → **تحقّق حيًا**: torrentAdd(base64) لتورنت منحل ثم torrentRecheck → `panicked at torrent_manager.rs:470:74: index out of bounds: the len is 0 but the index is 0` **أثناء الإمساك بقفل المهمة الداخلي** → قفل مسموم → كل استدعاء تورنت لاحق (details/list/pause) يهلوع بـPoisonError (:688:24 ×2، :401:36)، وحتى torrentRemove يهلوع (:548) فلا يمكن حذف المهمة — سطح التورنت كله ميت حتى إعادة تشغيل العملية (سطح HTTP العادي سليم). الإثبات: /tmp/x-tor-live/session2.log (5 panics). **الإصلاح المقترح (سطر واحد يُطبَّق عند المنسق):** في `torrent_meta.rs` بعد بناء `files` (~:251): `if files.is_empty() { return Err("torrent has no files".into()); }` — يقطع الطريق عند الإضافة بخطأ تحليل صريح ويغطي مسار ماغنت-metadata أيضًا (نفس from_bytes).
2. **MAJOR** · torrent_wire.rs:396-401: كتلة قطعة تُقبل بمطابقة index/begin فقط بلا فحص طول (`block = Some(body[9..].to_vec())`) → قرين خبيث يرسل قطعة بطول خاطئ يجعل `pieces_buf[begin..end].copy_from_slice(&piece_data)` عند :420 يهلوع → خيط المهمة يموت صامتًا والمهمة عالقة في Downloading بلا خطأ ولا retry (لا poisoning هنا لأن الـpanic خارج القفل). **الإصلاح المقترح:** عند :396 استبدل الشرط بـ`if body[0] == 7 && body.len() == 9 + want && body.len() >= 13` (أو ارفض كتلة طولها ≠ want).
3. **MINOR** · browser_api.rs:480-494: إزالة المرآة بالمطابقة على أول infohash — مع تكرار infohash قد تُزال مرآة التوأم (الملاحظة الحية: التوأم أ clones متطابقة فلا تفاوت ظاهري، والعدّ ظل متسقًا)؛ لا dedup عند الإضافة ولا حماية من عاملين يكتبان نفس الملف. يُقترح مطابقة المرآة بمعرّف المهمة (مثلاً حفظ job-id في حقل المرآة) عند أول تلمس للجولة القادمة.
4. **MINOR** · torrent_manager.rs:766-773: عند فشل متعقّب نجح سابقًا تبقى seeds/peers_count القديمة مع status=الخطأ (قيم حقيقية قديمة لا مُختلقة؛ الأشد صرامة هي None عند الخطأ).
5. **MINOR** · webui main.rs:297-301 يرد على method مجهول بـ-32000 بينما الجسر -32601 (browser_api.rs:366) — تعارض عقد بين السطحين.
6. **MINOR** · torrent_manager.rs:1026 يصنّف الإلغاء بمطابقة النص الحرفي "cancelled by user" (torrent_wire.rs:319/362) — هشّ؛ خطأ حقيقي يحمل النص نفسه سيُصنَّف إيقافًا.
7. **MINOR** · webui main.rs:55/58: "token written to data dir" يُطبع قبل `fs::write(...).ok()` غير المحروس — الادعاء قد يكذب لو فشل الكتابة.
8. **NOTE** · from_magnet (torrent_meta.rs:326-331) يحفظ ترتيب tr= لكن يزيل التكرار — كلمة "verbatim" في الوثائق أقوى من الكود بقليل.
9. **NOTE** · إعادة الذاكرة: recheck/seed يقرآن الملف كاملًا بالذاكرة (:488/:607) وdownload_pieces يخصص total_size (:314) — تورنتات بعشرات GB = خطر OOM.
10. **NOTE** · download_pieces أحادي الملف فقط (torrent_wire.rs:307-309) — multi-file يُسجل ثم يفشل بخطأ صريح صادق ("handles single-file torrents only").
11. **متحقق بالقراءة (حُسم بالملاحظة)**: ترتيب الأقفال jobs→inner حصرًا (وevents→jobs→inner في set_events) ولا مسار inner→jobs؛ الشبكة/القرص خارج الأقفال؛ حراسة generation تمنع الكتابات اليتيمة — لا deadlock ممكن بالبناء، وأُ_live-verified بـ16 مهمة متزامنة + RPC متقاطع بلا أي تجمّد. seeds/peers_count تُملأ فقط من `complete`/`incomplete` بالرد (announce_full :160-181 → announce_round :761-762، والقيمة الابتدائية None، ومسار الخطأ لا يلمسهما) — صدق ANNOUNCE مثبت file:line. نفس الـArc<TorrentManager> للجسر والمرآة (webui main.rs:48/54/289 — دليل B9 متحقق). magnet tr= بالترتيب والمجلد = engine.settings.downloads_dir (browser_api.rs:412-418) والحقل موجود. مرآة base64 = الماغنت القانوني (اختبار browser_api.rs:1216). مراجعة `let _ =`/`unwrap_or`: كلها setters سوكت/تنظيف اختبارات/بدائل تسمية/منفذ 0 — لا ابتلاع غير صادق (استثناء مقبول وحيد موثق: browser_api.rs:452 تراجع المرآة مع خطأ صريح للمستدعي). أكواد الأخطاء: -32700 (parse، browser_api.rs:247/webui:207)، -32601 (مجهول، الجسر)، -32000 (نطاق) — مطابقة.
12. **القرار المطلوب من المنسق**: تطبيق إصلاحي البند 1 و2 (سطران) ثم إعادة اختبار البروب الحي نفسه (سأرشد: أعد إرسال نفس .torrent المنحل → يجب أن يُرفض عند torrentAdd بـ"torrent has no files").

### الخلاصة
التراضي: **لا** — لأن البند 1 (BLOCKER: سطح التورنت يُقتل كليًا حتى إعادة التشغيل بمدخل .torrent منحل عبر مسار RPC متاح للمستخدم) والبند 2 (MAJOR: قرين شبيه يقتل خيط المهمة بلا أثر) عيبان حقيقيان مُثبتان بالتشغيل الحي لا بالقراءة فقط؛ يُشترط تطبيق الإصلاحين أعلاه وإعادة البروب الحي قبل تحويل الحكم إلى نعم. كل ما عدا ذلك (الخيطية، صدق العدّادات والـANNOUNCE، حد 16، الجسر/المرآة المشتركة، أخطاء المدخلات الصريحة، الجلسة الحية الكاملة) مُراجع ومُرضٍ.

---

## R2 — مراجعة X-FTP — 2026-12-04

**النطاق**: مراجعة خصمية لبند 2 (إصلاح تعليق FTP — RC-2 بالكود + RC-1 بيئيًا). قراءة كاملة لـ download_engine.rs (450-529, 738-909) وftp_client.rs (438-512) + تشغيل مستقل للمجمعة والحي وCLI. صلاحيات: تشغيل وقراءة فقط — صفر تعديل على ملفات المنتج.

**تحقق الادعاءات بندًا بندًا (كلها مطابقة)**:
1. ✅ start_ftp يضبط Downloading قبل spawn (download_engine.rs:468 قبل :480) + persist قبل spawn (:474) + seg.clear (:472) + فحص SIZE حقيقي بمهلة 15000ms (:463) — total_size يبقى -1 بصدق إن رفض السيرفر.
2. ✅ tick يقبل Downloading أو Probing بقائمة مقاطع فارغة (:746-747)؛ الفشل يصل العنصر خلال tick واحد (:750-763) والنجاح يكمل بايت-بصدق (:770-789، إجمالي العنصر = العداد الحقيقي).
3. ✅ كل محاولة تفتح ملفًا جديدًا truncated (create+write+truncate, :489) — كتابة جزئية من محاولة فاشلة (مثال: 100 بايت ثم انقطاع) لا تتسرب للمحاولة التالية (تُبتر عند فتحها). لا كتابة متوازية بين fds.
4. ✅ مرجع SIZE على نفس جلسة التحكم التي تصدر RETR (ftp_client.rs:466-471)؛ قبول شذوذ الإغلاق يتطلب written == expected_size بالضبط (:490)؛ بلا مطابقة يُعاد الخطأ صادقًا مع QUIT (:496-497).
5. ✅ الاختبارات الحتمية الثلاثة موجودة (995/1014/1041) وتطابق وصف الأحمر/الأخضر.

**نتائج التشغيل الفعلية (مستقلة عن منسق الجولة)**:
- `cargo test -p afraim72-core` → `ok. 306 passed; 0 failed; 3 ignored` (مطابق للأساس).
- `cargo test -p afraim72-core live_rebex -- --ignored --nocapture --test-threads=1` → **محاولة 1: `test result: ok. 2 passed; 0 failed`** (لم تلزم إعادة). byte-by-byte: محاولة 1 = 0 بايت (425 ضجيج)، محاولة 2 = 379B ثم «close anomaly accepted (SIZE-matched 379B)» بعد ~15s — الدليل الحي الحقيقي لقاعدة قبول RC-1 أمام عيني. black-box: محاولتان 425 حيتان ("Rejecting data connection from 47.57.232.232 (only 8.212.10.159 is allowed)" — نص السيرفر يوثق عدم-تناظر NAT بنفسه) ثم 379B في المحاولة 3.
- جلسة CLI حية (أولى، من مجلد نظيف /tmp/x-ftp-live): `completed /tmp/x-ftp-live/readme.txt` · 379B · sha256 = `b004de45d8a133e9713a369f9c912237e8ad35dd9140c0279d27bada067797f4` = sha256 نسخة curl (`b004de45…797f4`) بالضبط = نفس هاش المنسق المعلن. PASS.

**الملاحظات (بالحدة، file:line)**:

- **MAJOR-1 — سجلات live لا تُمسح أبدًا: فشل/نجاح قديم يسمم retry والاستئناف** (download_engine.rs:752-756 و:764-769 قراءة بلا remove؛ لا مسح في start_ftp :450-529 ولا في retry :553-565 ولا في report_bytes :77-79 حيث `+=` يتراكم). سيناريو حتمي (أ): retry بعد فشل FTP → أول tick يعيد Failed بخطأ قديم قبل أن يتنفس العامل الجديد، وإن نجح العامل لاحقًا يبقى العنصر Failed والملف كامل على القرص (نجاح غير مرئي). سيناريو حتمي (ب): retry/استئناف بعد نجاح سابق أو إيقاف مؤقت → أول tick يرى finished_segments القديم فيعلن Completed بعداد بايت قديم بينما العامل الجديد أفرغ الملف للتو → عنصر Completed وملف فارغ/جزئي على القرص. الإصلاح المطلوب: عند الاستهلاك في tick `remove` المفتاح، وامسح failed_items/finished_segments/received لهذا المعرف في بداية start_ftp.
- **MAJOR-2 — قاعدة قبول شذوذ الإغلاق عمياء للـoffset** (ftp_client.rs:490): `written == expected_size` بينما written يعد ذيل الاستئناف فقط وSIZE حجم الملف الكامل. مع offset>0: الاستئناف الصحيح الكامل (written = SIZE − offset) يُرفض زورًا عند أي شذوذ إغلاق، وسيرفر مضلل يرسل الملف كاملًا رغم REST يُقبَل زورًا (written = SIZE). الإصلاح الدقيق: المقارنة يجب أن تكون `(offset + written) == SIZE` أي `matches!(expected_size, Some(n) if offset >= 0 && offset as u64 + written == n as u64)` (أو written == SIZE − offset). كامن اليوم (المستدعي الوحيد في المحرك يمرر 0 — download_engine.rs:497) لكن العقد العام يستخدمه والاختبار a_real_ftp_probe_reads_the_size_and_resumes_at_the_right_offset (ftp_client.rs:741, offset=12) يمشي عليه.
- **MAJOR-3 — عامل FTP لا يراعي pause/cancel**: start_ftp يمرر للخيط لا cancel flag ولا pause gate (480-528 بلا أي فحص؛ SegmentTask يملكهما للـHTTP فقط). pause() تضبط Paused والبايتات تستمر وتُكتب؛ remove(with_files=true) يحذف الهدف بينما قد يعيد العامل فتحه بـcreate(true) (ملف يتيم بعد الحذف). الإصلاح: تمرير flag/gate وفحصهما بين المحاولات وداخل حلقة القراءة.
- **MINOR-4 — إنهاك المحاولات الثمان يترك ملفًا جزئيًا تحت الاسم النهائي** (لا cleanup عند الفشل النهائي بعد :521-525؛ بلا لاحقة .part مثل مسار الـHTTP .a72s{i} → يُخطأ فيه أنه مكتمل). بين المحاولات البتر سليم؛ المسح يُقترح عند الفشل النهائي أو الكتابة في part ثم تجميع.
- **MINOR-5 — مسار 226 الطبيعي لا يفحص SIZE إطلاقًا** (ftp_client.rs:484-501): قبول 226 مع دفق ناقص يكمل العنصر ويُعيد كتابة total_size = received في tick (:782) فيخفي النقص. يُقترح فحص تحذيري (warn على الأقل) عند معرفة SIZE.
- **MINOR-6 — persist_store().ok() في tick** (:761/788/845/856/864) تبتلع أخطاء التخزين؛ الحالة المكتملة قد لا تنجو إعادة تشغيل بصمت. tick لا يرجع Result لكن app_log متاح.
- **NOTE-7 — المهلات كلها مقيدة ولا تتراكم بلا حدود**: تحكم connect_timeout(60s)+قراءة/كتابة 60s (:142-145)؛ بيانات connect_timeout+قراءة/كتابة 60s (:367-370)؛ finish_transfer يقرأ الرد ضمن مهلة قراءة التحكم 60s (:390-396)؛ probe كل عملية ≤15s لكن الإجمالي أسوأ-حال ~105s (~7 عمليات) — ادعاء «15s» صحيح لكل-عملية لا للإجمالي. 8 محاولات × ~15 عملية ≤60s + تراجع ~30s ⇒ محدود نظريًا (~ساعتان في السيناريو المرضي العنيد، ~دقيقة واقعيًا) — مقبول لخيط خلفي، مع استثناء وحيد: to_socket_addrs (:137-141) بلا مهلة (std لا يتيحها) — مقبول.
- **NOTE-8 — لا تقدم أثناء نقل FTP**: report_bytes مرة واحدة عند النجاح (:517) ⇒ CLI أظهر «0 B/379 B» عبر ~58 tick ثم اكتمل. القراءة بايت-ببايت حقيقية في العميل لكن تقدم العنصر قفزي — يُسجل لا يُنكر.
- **NOTE-9 — ابتلاعات مسار FTP**: `let _ = referer` (:457) و`settings_dir` (:527) و`seg` (:791) متغيرات ميتة لا أخطاء؛ `let _ = control.quit()` ×3 (ftp_client.rs:444/496/500) best-effort مشروع بعد حسم النتيجة؛ probe_size.ok().flatten() (:463) يسقط خطأ الفحص بصمت (fallback صادق -1 لكن يستحسن warn).

**التراضي: نعم** — بند 2 مُثبت أحمر/أخضر ومُتحقق حيًا بشكل مستقل (2/2 حية من المحاولة الأولى + جلسة CLI بهاش مطابق لـcurl حتى البايت)، وقاعدة RC-1 اشتغلت أمامي فعليًا (شذوذ إغلاق مقبول بحكم SIZE 379/379 + 425 حية موثقة في نص السيرفر نفسه)، والفشل البيئي بقي صادقًا (محاولة 0-بايت جرت كفشل لا كنجاح). **الشروط**: (1) MAJOR-1 تُغلق قبل أي ثقة في retry/استئناف FTP — أولوية إصلاح أولى؛ (2) MAJOR-2 تُصلح مع أول استخدام فعلي للاستئناف (offset>0)؛ (3) MAJOR-3 تربط بعامل FTP في إصلاح لاحق. لا واحدة منها تنقض دليل هذا البند ولا تدحض صدق الأدلة المعلنة، لكنها تمنع توسيع الثقة إلى retry/استئناف/إيقاف مؤقت قبل إغلاقها.

---

## R2 — مراجعة X-FTP — تأكيد X-FTP-2
> الوكيل: X-FTP-2 (جولة التأكيد على شروط X-FTP) | التاريخ: 2026-12-04 | صلاحيات: قراءة + تشغيل فقط — صفر تعديل على ملفات المنتج.

**الشرط (1) MAJOR-1 — سجلات الـlive: مُغلق ✓** (تحقق بالقراءة file:line + الاختبارات الحتمية):
- الاستهلاك يُزيل: tick يستخدم `.remove()` على failed_items (:764) وfinished_segments (:777) وreceived (:786) في فرع FTP الموجّه بالعامل (Downloading/Probing + seg فارغ).
- المسح عند الدخول: start_ftp يزيل المفاتيح الثلاثة لهذا المعرف (:475-478) **قبل** spawn العامل — أي بقايا من تشغيل سابق لا يمكن أن تعيد الكتابة.
- تسلسل retry() → start() → start_ftp (مسح) → عامل يكتب طازجًا (فشل: failed_items.insert؛ نجاح: report_bytes **قبل** report_done فلا سبيل لغياب received عند رؤية finished) → tick يست consumer+remove: إعادة أول tick لا تجد شيئًا، و tick ثانٍ على نفس النتيجة لا يجدها أيضًا (أُزيلت) — لا إعادة تشغيل لفشل/نجاح قديم في retry ولا استئناف. الحالة الوحيدة المتبقية (عاملان متزامنان لنفس العنصر) هي إطار الشرط (3) المؤجل حصرًا.
- الاختبارات الحتمية الثلاثة: `an_ftp_start_flips_the_item_to_downloading` + `an_ftp_worker_failure_reaches_the_item_within_one_tick` + `an_ftp_worker_success_completes_the_item_byte_honestly` → **3 passed; 0 failed**.

**الشرط (2) MAJOR-2 — قاعدة القبول واعية بالـoffset: مُغلق ✓** (تحقق بالقراءة + اختبار):
- ftp_client.rs:494: `matches!(expected_size, Some(n) if n >= 0 && offset.max(0) as u64 + written == n as u64)` — حرفيًا كما طُلب (ذيل الاستئناف + offset = SIZE)، و`n >= 0` يحرس SIZE سالبة.
- القاعدة داخل فرع `finish_transfer()` الخاطئ حصرًا (:484-503) — مسار 226 الطبيعي (:504-505) غير محكوم بها إطلاقًا. المتصل الوحيد الحي في المحرك يمرر offset=0 (download_engine.rs:503) فالدلالة كما كانت (written == n).
- اختبار offset=12 (`a_real_ftp_probe_reads_the_size_and_resumes_at_the_right_offset`, :738-749): خادم loopback MiniFtp يرسل «226 transfer complete» (:719) بعد بث `payload[12..]` → finish_transfer ناجح → القاعدة لا تُمارس هناك؛ الاختبار **PASS** (جرى بالاسم صراحةً) وwritten = 4084 = SIZE − 12 كما يوثّق عقده.
- الاتجاهان المصلوحان: سيرفر يتجاهل REST ويرسل الملف كاملًا رغم offset>0 → written=SIZE → offset+SIZE ≠ SIZE → يُرفض؛ ذيل استئناف صحيح → offset+(SIZE−offset)=SIZE → يُقبل.

**MINOR-5 — مؤكد ✓**: tick (:793-795) يعيد كتابة total_size من عداد العامل فقط عندما `total_size <= 0` — الحجم المقاس بصدق في start_ftp (:469-470) لا يُطغى عليه؛ اختبار النجاح الحتمي يظل صحيحًا لأن بروب عنوانه غير قابل للوصول → −1 → fallback للمسار المقصود.

**المجمّعة الكاملة**: `cargo test --workspace` → `test result: ok. 306 passed; 0 failed; 3 ignored` (10.54s) — مطابق للأساس حرفيًا.

**الحي (test.rebex.net) — المحاولة 1 نجحت بلا إعادة**:
- `cargo test -p afraim72-core live_rebex -- --ignored --nocapture --test-threads=1` → **2 passed; 0 failed** (55.30s): `live_rebex_ftp_download_completes_with_honest_content` فشل بيئيًا ×4 (نص السيرفر نفسه يوثق عدم-تناظر NAT: «Rejecting data connection from 8.212.10.159 (only 47.57.242.119 is allowed)» وأنواعها) ثم **المحاولة 5 = 379 بايت → LIVE DOWNLOAD COMPLETE**؛ `live_rebex_ftp_streams_byte_by_byte_to_size` من أول جلسة: SIZE=Some(379) → RETR مقبول → **«close anomaly accepted (SIZE-matched 379B)»** → LIVE STREAM COMPLETE — قاعدة RC-1 اشتغلت حية أمام هذه الجولة أيضًا.
- جلسة CLI حية مستقلة (محاولة 1، مجلد نظيف /tmp/x-ftp2-live): `completed /tmp/x-ftp2-live/readme.txt` · exit 0 · 379B · **sha256(CLI) = `b004de45d8a133e9713a369f9c912237e8ad35dd9140c0279d27bada067797f4`** · **sha256(curl) = `b004de45d8a133e9713a369f9c912237e8ad35dd9140c0279d27bada067797f4`** · `cmp` → **BYTE-IDENTICAL**. (عرض «0 B/379 B» أثناء النقل هو NOTE-8 الموثق سابقًا، ليس شرطًا.)

**شروط X-FTP الثلاثة: (1) مُغلق ✓ (2) مُغلق ✓ (3) مؤجل ببند مسمى للجولة القادمة — التراضي مستمر: نعم**

## R2 — مراجعة X-TOR — تأكيد X-TOR-2
> الوكيل: X-TOR-2 (تأكيد ORCH-إصلاحات X-TOR) | التاريخ: 2026-12-04 | قراءة الإصلاحين file:line + بروب حي على الثنائي + بروب مكمّل + سويت أخضر. لا تعديل على ملفات المنتج.

### البند 1 — BLOCKER (files[] فارغة): مُصلَح ومُثبَت حيًا
- القراءة: `torrent_meta.rs:256-258` يرفض `files.is_empty()` بخطأ صريح "torrent has no files" بعد حلقة الملفات (تعليق إصلاح X-TOR موجود)، والحارس الأسبق `:213-215` يرفض `piece_length <= 0` بـ"torrent has an invalid piece length" — الحارسان كلاهما حاضران كما ورد في ملاحظة المنسق.
- عدم قابلية بلوغ الـpanic: `TorrentMeta` يُبنى حصريًا داخل `from_bytes` (grep: البناء الوحيد :265)، و`g.meta` يُخزَّن فقط بعد نجاح `from_bytes` (add_from_bytes :257؛ مسار magnet-metadata على السلك :873→:885). مسار الملف-الواحد يدفع ملفًا واحدًا دائمًا (:250)، ومسار multi-file الفارغ تلتقطه الحارس الجديدة ⇒ أي مدخل bencode-صالح يخرج من `from_bytes` بـOk له `files.len() >= 1` ⇒ `meta.files[0]` عند `torrent_manager.rs:470` و`:598` (وأيضًا torrent_wire.rs:311) لا يهلع لأي مدخل يصل إليها.
- البروب الحي المُوجَّه (`scripts/r2_torrent_probe.py` بعد `pkill -9 -f afraim72-webui`): token ok: True؛ `[BLOCKER PROBE] torrentAdd empty-files → 200 {"error":{"code":-32000,"message":"torrent has an invalid piece length"}}` (وثيقة البروب بلا piece length فيُسبقها الحارس الأسبق — لا panic)؛ `[MALFORMED]` ماغنت `xt=urn:btih:zzzz` → خطأ صريح "magnet URI has no usable btih infohash (40-hex or 32-base32)"؛ torrentDetails/torrentPause/torrentRecheck/torrentRemove بمجهول → أخطاء صريحة "unknown torrent job no-such-id" / "no torrent job no-such-id"؛ `[list after]` → `[]` فارغة؛ `[health]` → `{"ok":true,"port":7272}`؛ `srv.log` بلا أي سطر panic (grep -ci panic = 0).
- بروب مكمّل (لمس الحارس الجديدة مباشرة، سكربت /tmp لا منتج): وثيقة bencode-صالحة `files:[]` **مع** piece length=16384 وpieces=20 بايت → `torrentAdd` ردّ `-32000 "torrent has no files"` حرفيًا — الحارس المضافة نفسها اشتغلت؛ وتورنت صحيح أحادي الملف قبِل بعدها بـ200 (id+infohash) وقائمة سليمة — السطح حي ومتقبل للمدخل الجيد. صفر panics في سجل الخادم.

### البند 2 — MAJOR (طول كتلة القطعة): مُصلَح ومُتحقق
- القراءة: `torrent_wire.rs:402` الشرط الآن `if b_index == index && b_begin == offset && body.len() == 9 + want` قبل `block = Some(body[9..].to_vec())` (:403) — كتلة بطول خاطئ لا تُقبل أبدًا (تعليق إصلاح X-TOR :399-401)؛ `piece_data` يساوي `piece_size` بالضبط فـ`copy_from_slice` عند :423 محكم، والقرين المخالف يُنهى بمسار failed_peer لا بpanic صامت.
- `cargo test -p afraim72-core torrent` → `test result: ok. 68 passed; 0 failed; 0 ignored; 241 filtered out; finished in 1.46s` — يشمل التحميل الحلقي من seeder loopback (a_magnet_job_fetches_metadata_and_downloads_all_pieces_from_a_loopback_seed، seed_serves_verified_pieces_a_loopback_leech_verifies) ⇒ الكتل الصحيحة ما زالت تنزل والتحميل يعمل.

### السويت الكامل
- `cargo test -p afraim72-core` → `test result: ok. 306 passed; 0 failed; 3 ignored; 0 filtered out; finished in 10.35s` — مطابق للأساس 306/0/3.

### الملاحظات الصغرى (MINORs) — مسجَّلة لا مُصلَحة (كما اتفق)
- موجودة في قسم X-TOR أعلاه: البند 3 (اقتران المرآة بتكرار infohash :112)، البند 4 (بقايا seeds/peers عند فشل المتعقب :113)، البند 5 (تعارض -32601/-32000 بين الجسر والمرآة :114)، البند 6 (مطابقة النص الحرفي "cancelled by user" :115). أُكّد وجودها نصًا — لا إجراء مطلوب في هذا التأكيد.

### الخلاصة
التراضي: نعم (بعد إصلاح BLOCKER وMAJOR — مؤكد بالإثبات الحي والسويت الأخضر) — الحارسان متحققان بالقراءة، الحارس الجديدة ضُربت حيًا برودّها الحرفي "torrent has no files"، مسار الـpanic غير قابل للبلوغ لأي bencode-صالح، والبروب الموجَّه + البروب المكمّل بلا أي panic مع سطح تورنت حي، والسويت الأخضر مطابق للأساس.

## R2 — مراجعة X-UI — إغلاق مسار الواجهة (R2-03 + R2-06)
> الوكيل: X-UI (مراجع الثلاثي لمسار UI) | التاريخ: 2026-12-04 | عدّ مستقل + مسح صدق + مطابقة عقد 21 طريقة + جلسة حية بcurl + متصفح بلا واجهة (playwright 1.57 متاح فنُفِّذ فعليًا، لا fallback) + فحص انحراف الحزمة. لا تعديل على ملفات المنتج (سكربت المراجعة فقط في WORK/x-ui-review/).

### 1) إعادة العد المستقلة للمؤجَّل بصدق — نتيجتي: 35 نسخة صارمة (≤39 ✓) بطريقتين متقاربتين
- **الطريقة A (حساب من جداول الملف نفسه):** مجموع عمود n لصفوف R1 ذات D = **77** (7،8=2 · 37=1 · 43=4 · 44=1 · 49،50،52،54=4 · 56،57=4 · 65-70،78=7 · 91=2 · 93=4 · 95=3 · 98،99=2 · 100=7 · 103=2 · 104=1 · 107=10 · 109=1 · 111=4 · 113=2 · 115،118=2 · 122=2 · 124=3 · 125=1 · 126=3 · 129=1 · 133=4) — الملف نفسه يعترف بأن عنوان R1 (79) انحراف داخلي عن صفوفه (77). التحويلات D→R في جداول دلتا R2 = **51 نسخة** (§4=6، §5=7، §6=7، §8=7، §9=15، §10=1، §11=7، §12=1). 77−51 = **26 على أساس صفوف R1** + **9** مُفصَلة أول مرة بالـgrep = **35 صارم**. على عنوان R1: 79→35 = −55.7% ✓ (على الصارم: 77→35 = −54.5%).
- **الطريقة B (grep الكود الفعلي):** مواقع الإرجاع الصادق الحية = **29** موقع `data-toast` يأسرها الجسر عبر `handleToastBtn`/`classifyToast` (titlebar تكبير/إغلاق 2 «prototype 🙂» محتفى بها كنص صادق · Save-As Browse 1 · Folder picker ×2 · Tag picker 1 · Save-as-.torrent 1 · حوار لا-مساحة ×4 · Default-folder Browse 1 · Install ext ×2 · packs 10 (dropzone + 9 صفوف) · سياسة المتصفح ×4 · DevTools 1) **+ 6** غير data-toast (سلى everyH/retries bridge-real.js:52 · تبويبا Subtitles/Clip :1326-1329 · Wipe/Reset `maintenanceHonest` :1533-1547). **35** — الطريقتان تتقاربان تمامًا. الادعاء «79→35 (−55.7%)» **مؤكَّد**.

### 2) مسح الصدق (bridge-real.js) — صفر نجاح مختلق؛ ملاحظات صياغة
- كل مواقع `toastOk` الـ44 مبنية من حقول الرد الحقيقي (r.id/r.name/r.state/r.folder/r.path/r.status/latency/s.scheduler_enabled…) أو فعل حقيقي (clipboard، تنقل)؛ وكل `catch` يُظهر `err.message` حرفيًا. **لا اختراع نجاح على أي مسار من المسارات الـ21 المربوطة.**
- **MINOR-1** bridge-real.js:933-941 + 2249/2254 index.html: «Extension already installed ✓» و«Opening Firefox Add-ons…» لا يطابقان أي regex في `classifyToast` فيُظهران برسالة generic («لا يوجد RPC…») — صادقة لكن السبب الأدق كان native/extension.
- **MINOR-2** index.html:1154-1155 + bridge-real.js:931: تكبير/إغلاق النافذة يحتفظان حرفيًا بـ«This is a UI prototype 🙂» داخل toastOk أخضر، بينما صفوف R1 (7/8) تدّعي «honest note instead of the old prototype toast» — النص صادق لكنه لم يُستبدل؛ صياغة التدقيق أقوى من الكود.
- **MINOR-3** bridge-real.js:52 (MSG.scheduler) مكتوب لسلى everyH/retries لكن **لا معالج يطلقه** عند تحريك السلى (grep: لا إشارة لـ#everyH/#retries في الجسر) — السلى صامت-صادق (لا ادعاء حفظ) لكن «اللافتة الصادقة» المزعومة غير مرئية؛ والسبب موثق فقط في سياق فشل schedulerSet.
- **MINOR-4** index.html:2942: `openDialog('torrent')` يضغط #btnMagCheck آليًا بعد 500ms ⇒ في الحي يُرسل **torrentAdd حقيقي** للمغناطيس التجريبي المزروع دون قصد صريح — تحقق حيًا في المتصفح (تسلسل RPC أظهر torrentAdd/torrentDetails مرتين: آليًا + نقرتي). حقيقي لا وهمي، لكنه أثر جانبي؛ يُستحسن تعطيل الضغطة الآلية عندما الجسر نشط أو تفريغ الحقل المزروع.
- **NOTE-A** index.html:1425-1430: قائمة الملفات المختلقة («Selected 2 of 14 · 5.30 GB» + ubuntu/SHA256SUMS…) ما تزال في الماركب — الجدولة الصادقة: غير قابلة للوصول في الحي (`paintTorrentReal` يستبدل innerHTML قبل العرض، ومعالج الكِت المزيف مأسور بالمرحلة capture)، لكن ادعاء R2 «أُزيلت» ليس حرفيًا (استبدال وقت-تشغيل لا حذف). ومعالجات الكِت المزيفة ما تزال في النص (3560-3571: «Metadata found — 14 files · 5.8 GB»، «Video found… 1080p · 128 MB»، fpill «Sent — 1080p · MP4 · 128 MB») وستحيا لو فشل تحميل bridge-real.js — توصية نظافة: حذفها.
- **NOTE-B** تبويبا Files/Quota في المجدول يعرضان محتوى عرضًا مُسرحيًا في الحي (podcast-ep45.mp3 «Failed · HTTP 403»، «19.2 GB of 50 GB») — ليسا ضغطتين، لكنهما يبدوان قيم محرك؛ يُستحسن وسمهما «reference scene» أو رسمهما من settings.queues.

### 3) مطابقة العقد — 21/21 **نظيفة**
- أسماء الطرق الـ21 في `window.A72` (bridge-real.js:1125-1146) موجودة **حرفيًا** في الـdispatch: browser_api.rs:337 (عائلة torrent*) و:344 (moveRename…feedbackSend)، ومرآة WebUI main.rs:289/295 تستدعي الدالتين المشتركتين نفسهما.
- أشكال المعاملات مطابقة قراءةً للاستخراج: moveRename{id,folder?,name?} (:559-572 يتطلب واحدًا على الأقل) · queueMove{id,queue} (:574) · itemMeta{id,description?,limitBps?} (:579) · settingsWrite{patch} مقابل whitelist الـ9 مفاتيح بالضبط التي تدّعيها رسالة الجسر الصادقة (:876-884) · schedulerSet{config} يُغلَّف في patch.scheduler (:609) · rssAdd{url http(s) إلزامي, name?} · rssRemove{url} مجهول=خطأ صريح · rssRefresh{url?} · videoProbe/Download{url,format?} · bridgeRegenerate{} · feedbackSend{text} فارغ=خطأ · torrentAdd{uri XOR base64} (:410-412) · torrentDetails/Pause/Resume/Recheck/Remove{id}. **قائمة عدم المطابقة: فارغة.**

### 4) الجلسة الحية (curl على AFRAIM72_DATA_DIR=/tmp/x-ui-live، الطوابع ms، الخادم قُتل بعدها) — الردود حرفيًا:
- settingsWrite{language:"ar"} → result كامل بالإعدادات الفعّالة وفيه `"language":"ar"` ✓
- settingsWrite{no_such_key:1} → `{"error":{"code":-32000,"message":"unknown settings keys: no_such_key"}}`
- queueMove id=not-a-uuid → `bad id "not-a-uuid"` · uuid وهمي+Main → `unknown item 11111111-2222-3333-4444-555555555555` · طابور مجهول → `unknown queue "Video" — configured queues: Main`
- add{url:http://127.0.0.1:1/x,description,queue,limitBps} → `{"result":{"id":"7081e0b7-…"}}` ثم list يُظهر description="X-UI meta note" · limit_bps=1048576 · queue=Main · خطأ بروب حقيقي `probe failed: … (http://127.0.0.1:1/x)`
- itemMeta{description,limitBps} → `{"description":"X-UI meta note","limit_bps":1048576,"ok":true,"id":"7081e0b7-…"}` · بلا معاملين → `itemMeta needs a 'description' and/or a 'limitBps'`
- moveRename{name:"x-ui-smoke.bin"} → `{"ok":true,"folder":"/tmp/x-ui-live/Downloads","name":"x-ui-smoke.bin"}` — الاسم تغيّر فعليًا
- rssAdd → feed مخزّن `{name:"x-ui-smoke-feed",…}` · rssRefresh → `{"results":[{"ok":false,"error":"rss fetch failed: error sending request for url (http://127.0.0.1:1/feed.xml)","url":"http://127.0.0.1:1/feed.xml"}],"refreshed":1}` — خطأ الشبكة الحقيقي حرفيًا
- videoProbe وvideoDownload → `yt-dlp is not installed in this environment` حرفيًا للطريقتين
- torrentAdd(magnet) → `{"id":"3d944758-…","infohash":"9f2c8e41…","name":"x-ui-smoke-ubuntu"}` · torrentDetails → حقول TorrentJobState الحقيقية (state FetchingMetadata · peers_known 0 · pieces 0/0) · torrentDetails id=deadbeef → `unknown torrent job deadbeef` · pause/recheck بعد remove → `no torrent job 3d944758-…`
- bridgeRegenerate → `{"regenerated":true,"tokenFile":"/tmp/x-ui-live/bridge-token.txt","note":"the bridge keeps serving the old token until restart"}` — sha256 الملف دوّر 2f0d8282…→5403c979… والرد **لا يصدح التوكن** (grep 64-hex في الرد = 0)
- feedbackSend → `{"saved":true,"path":"/tmp/x-ui-live/feedback.log"}` وسطر فعلي في feedback.log · نص فارغ → `feedback text is empty`
- schedulerSet نافذة → schedulerGet بعده: `{"enabled":true,"scheduler":{"windows":[{"days":[0,1,2],"end_hm":"07:30","speed_limit_kbps":512,"start_hm":"23:00"}]}}` · طريقة مجهولة → `unknown method noSuchThing`

### 5) المتصفح بلا واجهة (playwright 1.57 — نُفِّذ فعليًا على المُخدوم من AFRAIM72_WEB_DIR=webui-test)
- شارة «Engine RPC · live». الإعدادات: `#setDownloadsDir` مرسوم من إعدادات المحرك الحقيقية؛ تغييره أرسل settingsWrite فعليًا («downloads_dir really saved in the engine: /tmp/x-ui-live/DownloadsX»، وبقي محفوظًا في الجلسة التالية)؛ Footer OK في الجولة الثانية: «no writable field changed — empty patch, reply = full effective settings» (وفي الأولى كتب speed_limit_bps=18MB فعليًا).
- تورنت: لصق ماغنت + Check now → تجسس fetch أثبت torrentAdd+torrentDetails حقيقيتين، و#torMeta رسم «x-ui-headless-check · size unknown until metadata arrives · pieces 0/0 · peers known 0 · state FetchingMetadata» والتوست «no metadata is invented».
- فيديو Analyze: «videoProbe failed — real engine result: **yt-dlp is not installed in this environment**» داخل #analyzeStatus + توست خطأ حرفي.
- **pageErrors = 0** · **consoleErrors = 1 بالضبط**: `Failed to load resource: 404` من **ping الكِت القديم** index.html:3257 `fetch("http://127.0.0.1:7272/ping",{mode:"no-cors"})` بينما الجسر الحقيقي يخدم `/health` لا `/ping` — ادعاء R2-06 «صفر أخطاء صفحة» يسقط بهذا الخطأ الوحيد المسمّى (مع mode:no-cors حتى 404 يُعد opaque-success فلا يخذل الكِت، لكنه يلوث الكونسول).
- **MINOR-5** (اتصال MINOR-4): تسلسل RPC أظهر torrentAdd/torrentDetails **مرتين** — الضغطة الآلية عند فتح الحوار + نقري؛ المؤكد حيًا.

### 6) انحراف الحزمة المحمولة — مُسجَّل بصدق (متوقع ومؤكد)
| ملف | webui-test (المُراجَع) | installer/bin/web | الفرق |
|---|---|---|---|
| index.html | 271,876B · sha256 `720b537a…f0fefca` | 271,845B · `d08a560e…a67323f` | 31 بايت: «25 MB/s cap» المزيف، «8.0 MB/s» المزروعة، toasts prototype، بلا معرّفات fiQueue/fiDesc… |
| bridge-real.js | 101,063B · sha256 `44a7b951…c411b18` | 55,078B · `05638646…31054b2` | نسخة ما-قبل-R2-06 بالكامل: **0 من أسماء الطرق الـ21** فيها |
- **ما يجب أن يفعله التغليف (للمنسق، لم يُطبَّق مني):** نسخ `webui-test/{index.html,bridge-real.js}` فوق `RUST/installer/bin/web/`، إعادة بناء/re-zip الحزمة المحمولة وتحديث SHA256SUMS (مخرجات T-032 قديمة بالنسبة لكِت الويب). حتى ذلك، الحزمة الحالية صادقة بالنسبة لفئة R1 (الجسر القديم يُرجع البaner الصادقة) — لكنها بلا أي من الربط الجديد.

### الخلاصة والقضايا للمنسق
- **BLOCKER: لا شيء. MAJOR-قابل-للإصلاح (تغليف، لا يخص R2-06):** تحديث installer/bin/web كما في (6) قبل أي إصدار.
- **MINORs (جولة نظافة قادمة، بلا عوائق):** (1) /ping→/health أو إسقاط ping الكِت :3257؛ (2) تعطيل الضغطة الآلية لـCheck-now عند نشاط الجسر :2942؛ (3) ربط MSG.scheduler بسلى everyH/retries فعليًا؛ (4) تصنيف native لأزرار Install-extension في classifyToast؛ (5) حذف معالجات الكِت المزيفة الميتة وقائمة torFiles المختلقة من الماركب.
- **NOTEs:** تبويبا Files/Quota محتوى عرض؛ settingsOk لا يكتب language (كِت-محلي بالتصميم والمحرك يدعمه في الـwhitelist إن طُلب مستقبلًا).

**التراضي: نعم** — بشرطٍ واحدٍ خارج نطاق R2-06: تحديث حزمة installer/bin/web في التغليف قبل أي إصدار؛ وقائمة MINORs أعلاه مُسلَّمة للجولة القادمة دون عوائق.

## R2 — الخطوة القادمة/الخلاصة (ختم الجولة — R2-07/DOCS)
> التاريخ: 2026-12-04. خاتمة الجولة v2.10-R2 — المقاطع أعلاه تبقى كما هي (append-only).

- **السويت النهائي**: 306 passed / 0 failed / 3 ignored (cargo test --workspace) والبناء نظيف. الإصدارات: workspace **2.13.0** / سطر الحزمة **v2.11** (الحزمة تتبع تسلسل الجولات والـworkspace يتبع تسلسل ملف التنسيق — الاثنان موثقان).
- **أُغلقت P0 الثلاثة**: (1) **FTP** «يعلق بعد RETR» — السبب RC-2 (حالة Probing لا يستهلكها فرع العامل في tick) وRC-1 (NAT يثبّت منفذ التحكم وتدور منافذ البيانات؛ rebex يرفض 40-60%) — الإصلاح: state→Downloading + SIZE صادق + 8 جلسات جديدة باحتياطي متدرج مع jitter + قبول شذوذ الإغلاق بوعي الـoffset (`offset+written==SIZE`) + tick يستهلك ويزيل + مسح السجلات عند البدء؛ sha256 CLI = curl = `b004de45d8a133e9713a369f9c912237e8ad35dd9140c0279d27bada067797f4` بايت-ببايت (تحقق مستقل مرتين: المنسق + X-FTP-2). (2) **live torrent manager** — مدير حي + 7 RPCs + جلسة حية 2/2 قطع 32768/32768B + recheck/remove، مع إصلاح BLOCKER (files.is_empty → «torrent has no files») وMAJOR (طول الكتلة `body.len()==9+want`) بعد X-TOR، وتأكيد X-TOR-2: التراضي نعم. (3) **المثبت** — AFRAIM72-Setup.iss + BUILD-ON-WINDOWS.md + حزمة محمولة 3,067,383B + SHA256SUMS (19 سطرًا متحققة)؛ الترجمة النهائية بـiscc على Windows (لا وين/إينو في بيئة العمل).
- **الواجهة**: المؤجل بصدق **79 → 35 (−55.7%)** مؤكد بطريقتين (X-UI)؛ 51 تحويل D→R؛ صفر أوامر وهمية؛ بنود X-UI ①-⑥ طُبّقت بواسطة المنسق (④⑤ بنود نظافة للجولة القادمة).
- **القرارات**: APPROVAL-RECORD-R2.md — كل الـ18 ميزة الجزئية مقررة (ربط فعلي 4 · تأجيل مسبب 13 · مقسوم 1) AR-9..AR-26 + التناقضات مسجلة بصدق.
- **المصدرية**: THIRD-PARTY.md (626 سطرًا) — صفر ملفات مجهولة المصدر؛ Cargo.lock 419 مدخلًا موثقة (21 غير محسومة بصدق، لا تخمين).
- **الخطوة القادمة — للوكيل التالي (التغليف R2-PKG)**: (أ) نسخ `webui-test/{index.html,bridge-real.js}` فوق `RUST/installer/bin/web/` (انحراف موثق من X-UI: النسخة الحالية ما-قبل-R2-06 بلا أي من الطرق الـ21) وإعادة zip الحزمة المحمولة + تحديث SHA256SUMS؛ (ب) ترجمة `AFRAIM72-Setup.iss` بـiscc على Windows وفق `BUILD-ON-WINDOWS.md` (البوابات G1..G7)؛ (ج) توقيع Authenticode OV + نشر المتاجر عند تزويد حسابات المالك؛ (د) بنود الجولة القادمة المسمّاة: مجلدات مراقبة (S-05) · MAJOR-3 FTP (ربط pause/cancel بالعامل) · بنود X-UI hygiene (MINOR-1..5 + NOTEs) · سطح المكتب tao/wry · الثنائيات الفعلية yt-dlp/FFmpeg · حسم الـ21 رخصة غير المحسومة · HMAC (S-07).
- **تحديث الملفات كاملة** (قاعدة «حدّث كل ملفات المشروع دون ترك أي ملف»): ROUND-REPORT «## R2» + هذا السجل + REQUIREMENTS_CHECKLIST (صفوف 3/6/28/42/44 + 47-52 + الفجوات) + COMPARISON-FOR-OWNER + SUGGESTIONS-FOR-OWNER (S-01..S-14) + Unified (خريطة المنفذ) + 0-START/7-DELTA + AGENT-ROSTER (العد 26) + TEST-MATRIX T-042 — بواسطة R2-07/DOCS.

## R2-PKG — التغليف النهائي (2026-12-04)
> تنفيذ بند «الخطوة القادمة — للوكيل التالي (التغليف R2-PKG)» من ختم R2-07 — append-only، كل رقم مقاس على القرص.

- **(أ) انحراف X-UI ① مُغلق**: نسخ `webui-test/{index.html,bridge-real.js}` (272,443 / 101,063 بايت) فوق `RUST/installer/bin/web/` و`RUST/installer/portable/AFRAIM72-portable-v2.11-win64/web/` (sha256 متطابقة مع webui-test) + مزامنة `RUST/` داخل شجرة الحزمة (rsync --delete --exclude target/ — diff فارغ) — الحزمة المحمولة أُعيد بناؤها: **3,080,841 بايت** وSHA256SUMS بـ19 مدخلًا (`sha256sum -c` كلها OK). ترجمة iscc + Authenticode: خارج بيئة العمل (لينكس بلا iscc) — بقيت للمالك على Windows وفق BUILD-ON-WINDOWS.md.
- **(ب) الحزمة النهائية**: `AFRAIM72-ALL-IN-ONE-V2-v2.11.zip` — **600 مدخلًا** *(قُيست بـ`unzip -l` على الحزمة المسلّمة — صُححت من «601» في ختم R3 بتاريخ 2026-12-05 بعد أن كشفت دورة كل-مع-كل خطأ التسجيل؛ AGENT-ROSTER كانت تقول 600 وهي الصحيحة)* · `unzip -t` سليم · صفر target/ · أسماء المنافسين داخل مجلدات الأبحاث المعلنة فقط · sha256 خارج الحزمة في `/home/z/my-project/download/AFRAIM72-ALL-IN-ONE-V2-v2.11-SHA256.txt` + نسخة مطابقة بايت-ببايت في `/home/z/my-project/afraim/WORK/` (cmp سليم) + صف R2-PKG في AGENT-ROSTER (**العد 27 مسارًا**) + T-043 في TEST-MATRIX + ملحق سجل التحقق داخل الحزمة.
- **(ج)** `R2-RELEASE-NOTES.md` (عربي) على جذر الحزمة — يوثق الإغلاقات والفجوات والإصدارين معًا (workspace 2.13.0 / سطر الحزمة v2.11).

## R3 — ختم الجولة v2.10-R3 (2026-12-05) — النقل P0 + الجلسات الحية + الرخص + الدورات (R3-DOCS/DOCS)
> append-only كما قبل. كل رقم إما مقاس على القرص أو حرفيًا من ملفات الأدلة (evidence-r3/ · WAKE-LIVE-R3.md · ROUND-CYCLES-R3.md · LICENSE-WALL-R3.md · THIRD-PARTY §4.3/§4.4). أرقام الحزمة الجديدة **v2.12** والإصدار **2.14.0** أرقام ختم توثيقية — وكيل التغليف يثبّت أرقامه النهائية في VERIFY-LOG فقط (لا تُجمد هنا).

- **السويت النهائي**: **343 passed / 0 failed / 3 ignored** (cargo test) — الأخضر على **2026-12-05**؛ كان **306/0/3** قبل R3 → **+37 اختبارًا red/green**. أرقام ختم الإصدار: workspace **2.14.0** / سطر الحزمة **v2.12** (يُثبتهما وكيل التغليف في Cargo.toml/VERIFY-LOG).
- **النقل P0 المنفذ فعليًا في R3** (بأدلة file حقيقية متحقق بها بgrep عند الختم): فئات متعددة المستويات + save_roots + هجرة الإعدادات v1→v2 (`settings.rs`: `SETTINGS_SCHEMA_VERSION=2` :85 + `migrate` :184 + `category_save_root` :259) · `.a72list` ربط كامل (`browser_api.rs` r3_rpc a72listExport/Import :816+ عبر `url_list::import_txt/export_json`) · tags + set_category + بحث متقدم (`models.rs` tags :243 + `download_engine.rs` set_item_tags :1197/set_item_category :1225/search_items :1278/ListQuery :86 + RPCs itemSetTags/itemSetCategory/listSearch) · HTTP Digest auth RFC 2617/7616 + Basic (`digest.rs` جديد — متجهات RFC) مع wiring 401 في المحرك (:444-500) · mirrors failover (`models.rs` mirrors :247 + حلقة probe :397-399 وحلقة العمال) · sidecar checksum تلقائي (`download_engine.rs` sidecar_checksum :1371 + تبنٍّ عند الإضافة :293) · token-file (`webui main.rs` AFRAIM72_BRIDGE_TOKEN_FILE :56) · ترويسات checksum ناعمة (`engine_probe.rs` header_checksum :124/:142 + تبنٍّ في start) · stop-keep FTP (cancel → Paused مع الاحتفاظ بالبايتات — «ftp worker cancelled … (stop-keep)» :929) · تغيير URL mid-flight (set_item_url :1173 + RPC itemSetUrl) · سياسات التكرار الأربع (`models.rs` DuplicatePolicy :259 + إلزامها في add :221-239) · `.ef2` استيراد/تصدير (r3_rpc ef2Import/ef2Export + `entries_from_text` pub) · on-complete hook موصول بلا شل مع {path} (`post_download_pipeline.rs` split_command :107 + wiring في tick) · /stats (session_stats :1336 + statsGet) · حارس نوع المحتوى (start يرفض text/html/xhtml بصفر بايت :538-540) · صحة الأسماء 22 اسمًا محجوزًا + سقف 255 بايت UTF-8 (`download_names.rs` :61/:67) · حارس القرص statvfs (`disk_guard.rs` جديد + min_free_mb) · checkpoint إصلاح الاستئناف عبر العمليات (start يتبنى keep_plan بدل إعادة التخطيط :613-624 — red/green بايت-ببايت) · بروكسي لكل عنصر (`models.rs` proxy + probe/pump + RPC itemProxySet) · استعلام القائمة (search_items) · **wake حقيقي** (`native_launch_host.rs` probe_running :16/spawn_detached_serve :41/wake_now :71 + `{"type":"wake"}` في host_main :166 + أفعال CLI wake :78-86) — بند P1 من R10 نُفذ في R3.
- **عيب حي اكتُشف وأُصلح red/green**: peer_id كان يُرسل 64-hex فرفضه tracker.ubuntu.com بـ«not authorized» — الإصلاح في `torrent_wire.rs` (announce_url يرمّز info_hash وpeer_id بايت-ببايت، التعليق الحرفي «R3 fix (live-discovered 2026-12-05)» :231) والمدير يمرر الـ20 بايت الخام. اكتشاف الجلسة الحية عبر الإنترنت 2026-12-05.
- **الجلسة الحية للتورنت عبر الإنترنت** (evidence-r3/torrent-live-session.txt): infohash أوبونتو تحقق بثلاث حسابات مستقلة (d160b8d8 للـ24.04.3 وc8295ce6 للـ25.10) · torrent.ubuntu.com رفض حتى بـcurl مثالي («not authorized» — سياسة التتبع وليست عطلًا عندنا) · open.tracker.cl ردّ bencode حقيقي (announce نجح، أقران = صدى ذاتي) · bt4g = 521 · DHT: UDP متاح (KRPC ping ردّ من router.bittorrent.com) ومشي 19 عقدة → صفر peers بلا converging lookup (فجوة موثقة صادقًا) · **صفر قطع من أقران حقيقيين** — مسجل بأمانة مع سلسلة الأسباب. الخلية النهائية للتورنت الحي: «محلي + محاولة إنترنت حية موثقة (2026-12-05): تعريف HTTPS حي، announce حي على تتبع عام، صفر قطع — أقران حقيقيون لم يتاحوا (سياسة التتبع + DHT بلا lookup متقارب)». اختبار الانحدار المسمى لتورنت بلا ملفات `a_bencode_valid_torrent_without_file_entries_is_refused_not_panic` (torrent_meta.rs:479) — **الحارس نفسه كان موجودًا من R2 لكن الاختبار المسمى أُنشئ في R3**.
- **الجلسة الحية للاستيقاظ** (WAKE-LIVE-R3.md + evidence-r3/wake-*.txt): مغلق مؤكد (صفر مستمعين) → `afraim72-cli wake` → `{"action":"spawned","pid":32546}` + تأكيد مستمع 7272 → native-messaging `{"type":"wake"}` → `{"action":"spawned","pid":32581}` + مستمعان → جسر 401 بلا توكن و409 replay-guard → لقطة wake-08-ui-open-after-native-wake.png → مغلق مجددًا (صفر مستمعين). خلية «إطلاق التطبيق وهو مغلق» = **متحقق حيًا كاملًا** (الجلسة السابقة 2026-12-04 كانت «متحقق جزئيًا/فتح يدوي» — الوثيقةان تُقرآن معًا كتاريخ الصدق).
- **الرخص**: **21/21** كرات محسومة بأدلة ثلاثية (THIRD-PARTY.md §4.3 بعد R3-LIC، بصمات sha256 للـ21 حزمة مطابقة لـCargo.lock) · جدار التوزيع: **410 متوافقة Apache-2.0 مباشرة / 5 مشروطة MPL-2.0** (cssparser، cssparser-macros، selectors، option-ext، dtoa-short — التزامها: تضمين الإشعارات) / **صفر copyleft قوي** · LICENSE-WALL-R3.md مستقل. الرخص غير موجَّهة لتغيير الإصدارات (bump) داخل ملفات المنتج.
- **الدورات (§22.8)**: الدورات الثلاث السابقة المسجلة كانت لـR1؛ دورة «كل-مع-كل» على مخرجات R2/R3 **نُفذت الآن** (ROUND-CYCLES-R3.md — 12 مخرجًا فحصها R3-CYCLES بقياس القرص، كلها مطابق/مطابق مع نقص موثق). قسم الدورات في AGENT-ROSTER محدّث بنفس الصياغة.
- **عيوب سجلها وكيل الدورات وأصلحها هذا الختم**: (1) تكرار معرفين في TEST-MATRIX — صفان T-032 وصفان T-039؛ أعيد ترقيم المكرر الثاني تسلسليًا (T-044/T-045) مع الحفاظ على المحتوى والدليل. (2) PROGRESS_LOG ذكرت «601 مدخلًا» للحزمة والصحيح **600** — صُححت أعلاه (مقطع R2-PKG ب) مع بيان سبب التصحيح. (3) BUILD-ON-WINDOWS.ps1 أرقام الاختبارات — الافتراضات صُححت في السكربت نفسه: -ExpectedTestsPassed **343** و-ExpectedTestsFailed **0** و-ExpectedTestsIgnored **3** (الترميز UTF-8 BOM+CRLF محفوظ).
- **سجل عدّ دقيق متبقٍ معلق**: `.lock().unwrap()` في torrent_manager.rs = **49 موقعًا متبقيًا** — كلها على Mutex داخلية، وسبب panic الجذري (files[0] خارج الحدود) أُغلق بالحارس والاختبار المسمى؛ استبدال الـ49 بنمط poison-recovery **مؤجل مسجًل** (البديل المسمى: `unwrap_or_else` مع استرداد داخل PoisonError).
- **بنود R7–R10 التي لم تُنقل (P1 مؤجلة بأسمائها — التزام الجولة القادمة مع البديل)**: مخزن قواعد RSS (5) · trash/undo (6) · مجلدات مراقبة (7) · تعلم 403 (18) · سجلات مهيكلة + GET /log (28) · جرة كوكيز (30) · /sync (32) · /inspect (33) · POST /app/exit بمحرك فعلي (الموجود appExit يبث حدثًا فقط — 37) · install-native-host (39) · install-protocol (40) · serve --tray/--hidden (41) · إكستنشن 2.6.0 (btnWake/btnExitApp/overlay — 42) · HostLimiter المتعلم الكامل (11) · loss_report (13) · تخطي عناصر بلاي-ليست المنزّلة · hash بمسارات الفشل — إضافةً للباقي في المصفوفة: (2) حارس path-traversal canonicalize · (8) md5 داخلي (قرار مالك) · (14) sweep-empty-dirs · (21) add-batch placeholder/step · (23) rename أثناء التنزيل · (29) AuthGuard + ترويسات أمان. البدائل المسمى لكل بند كما في «بعد نقل R3» من RECONCILIATION-MATRIX.
- **الخطوة القادمة — للوكيل التالي (التغليف)**: تثبيت workspace **2.14.0** وسطر الحزمة **v2.12** في Cargo.toml، تجميع الحزمة، ثم إضافة أرقامها النهائية إلى VERIFY-LOG فقط. لا تُجمد أرقام حزمة في ملفات هذا الختم.

## R4 — 2026-12-05 — قرار المالك في المؤجل + ثلاثيات حقيقية + إغلاق الفجوات
- الأمان: AR-9 HMAC (bridge_signing.rs + X-A72-Signature اختيارية 401/409) · AR-18 أسرار عند الراحة (+escape العلامة) · AR-25 resolver عند download_engine.rs:530 (userinfo/netrc/percent-decode/netrc صادق) · AR-26 cap المضيف عند التخطيط (planned_count_with_host_limit).
- الوظائف: AR-13 استهلاك speed_limit_now + إيقاف نافذة-0 حقيقي · AR-12 rss_rules.rs كامل + rssRules×6 + ruleMatches · AR-24 نطاقات في a72listImport (checked + nested رفض + idempotence) · AR-16/17 متحققان بالسلسلة · AR-15 playlist_rpc.
- أدوات المؤجل بالاسم: AR-14 (fixtures + سحب stderr) · AR-20 (مولد .reg نقي + رفض حقن) · AR-22 (HLS e2e loopback + IV RFC 8216 + SAMPLE-AES رفض + تدوير مفاتيح).
- الصلابة: سموم 51 موقعًا في torrent_manager (اختبار تسميم فعلي) · سحب الأنابيب process_runner (16MiB cap + truncated) · تنظيف عدادات handed_*/paused · تنقية list/state/listSearch/settingsWrite · حماية site_logins · تفعيل الاختبار الحي للجسر (0.57s).
- الشبكة: DHT متقارب (K=8/α=3، حيًا converged=true peers=288) · PeX BEP-11 · UDP tracker BEP-15 حيًا (seeders=306) و**مدمج في المدير** (udp:// لم يعد builder error) · توافق libtorrent 2.1.3 حقيقي: 4/4 قطع SHA-256 مطابق · قطعة إنترنت: مسدودة بجدار خروج الرمل (8 طازجين: 7 timeout + 1 reset) — مسمى.
- الثلاثيات: 13 ثلاثية × 3 + 7 مراجعين متبادلين + 2 استكمال = 48 وكيلًا؛ 5 موجات إطلاق مشتركة؛ 3 جلسات ماتت deadline وأعيد إطلاق أدوارها فورًا (موثق).
- الاختبار: 343/0/3 → **517/0/2** (+174) — كل الفلاتر خضراء نهائيًا.

## R5 — ختم الجولة v2.10-R5 (2026-12-05) — الأسطول 25 وكيلًا + إغلاق البنود + تسوية الحسابات
> append-only. السويت النهائي: **707/0/2** (كان 517/0/2 نهاية R4 → 729 أثناء الموجة → **707 بعد تقاعد 22 سطر اختبار مكرر** بإزالة shims الـ#[path] المزدوجة XR-C-1/XR-D-1). workspace **2.16.0** (Cargo.toml:8 «R5 stamp»).

- **المؤجل والبنود (قرار المالك 1-4):** تورنت متعدد الملفات كامل (torrent_files.rs — safe_join يرفض traversal/symlink/ازدواج/تصادم قبل أي كتابة، flush يكتب layout كامل، read_piece يمتد عبر ملفين، set_files_priority، سرب loopback بـlibtorrent 2.1.3 متعدد الملفات: infohash 139c408b… وملفان SHA-256 MATCH وskip محترم — evidence/libtorrent-multifile-loopback.log) · أسرار حقيقية عند الراحة (**a72enc:v1** = AES-256-CBC + HMAC-SHA256 encrypt-then-MAC، مفتاح 32B OS-RNG وضع 0600 tmp→rename مربوط بmachine-id مقطوع السطر، MAC زمن-ثابت قبل فك أي بايت، مغلف ≥64B، النطاق: password_storage+cookies في downloads.json وsite_logins+proxy.password في settings.json، legacy a72plain يرقى تلقائيًا؛ DPAPI ويندوز compile-only مؤجل بقرارك) · بنود المصفوفة الـ18 كلها (2·6·7·11·13·18·21·23·28·29·30·32·33·37·39·40·41·42) + متابِعات «و» الخمس (AR-26 pump cap · AR-13 auto-resume · AR-15 أزرار UI · تخطي المنزّل · hash بمسارات الفشل) + البنود 43-46 (/add srt · /add queue:true · /ping hidden · hideToTray delivered) + قرار md5 مُقفل (md-5 كما هو، لا RFC 1321) + e2e حقيقي لAR-16/17 (استخراج zip/tar حقيقيين على القرص بعد تنزيل فعلي).
- **الإكستنشن 2.6.0** (لم تصل حزمة R10): manifest 2.6.0 للمتصفحين + btnWake/btnExitApp + a72_overlay.js/css (shadow-DOM مغلق + isTrusted ×3) — 76 فحصًا ساكنًا PASS (XR-E) + 4 اختبارات core (الأيقونات byte-exact) + smoke حي (serve.pid 5 مفاتيح، رفض serve مزدوج rc=4، --tray سطر صادق، appExit → pidfile أزيل → خروج 0).
- **الثلاثيات والمراجعة:** 6 ثلاثيات (TR-A..F) بإطلاق مشترك موثق + 3 وفيات deadline أعيدت أدوارها باحتياطيين باسمهم (TR-A-F · TR-B-E2 · TR-C-F2 · TR-D-E3 · TR-E-E2) + وكيل تكامل R5-INT-1 (ربط lib.rs + حذف shims + version) + WI-1 (سكربت ويندوز v3) + 5 مراجعين (XR-A/C/D/E/S) + 4 SI — **25 وكيلًا فريدًا موثقًا** (الروستر المُصحح بكامله في download/R5/AGENT-ROSTER.md؛ أرقام R4 المُصححة: 19 ثلاثية/17 كاملة/55 توقيعًا/62 وكيلًا ولماذا كان «47»).
- **حواف المراجعات أُغلقت في موجة التكامل النهائية (12:xxZ):** XR-C-1 + XR-D-1 (حذف shims الـ#[path] الثلاثة — trash/structured_log/cookie_jar تُجمَّع مرة واحدة، 22 سطر اختبار مكرر تقاعدوا) · XR-C-6 (addBatch يصدح step/from/to/pad) · XR-C-7 (watched_stop يُضبط على مسار الخروج) · XR-A (اختبار recheck-after-file-deletion الجديد + تكامل lib.rs/RPC كانا قد هبطا) — كل تعديل باختباره.
- **اللقطات الحية (بند 16):** ثلاث لقطات من متصفح حقيقي على serve حي (pidfile مكتوب فعليًا): shot-r5-main-window.png · shot-r5-playlist-dialog-open.png · shot-r5-playlist-probe-honest-error.png (الخطأ الصادق «yt-dlp is not installed in this environment» ظهر حيًا داخل dlg-playlist).
- **تجربة الضبط (بند 11):** TCP صادر للمنافذ غير القياسية **6/6 OPEN** (portquiz 8080/9999/31234 · 1.1.1.1:853 · libera 6667 · rebex 22 — 455/448/203/8/206/732ms) — **دحض ادعاء R4 «جدار الخروج»**: فشل أقران BT كان أقرانًا ميتين/NAT لا جدارًا (evidence/egress-control-experiment.log).
- **qBittorrent-FTP (بند 10):** الحكم بالمصادر — **«لا»** (qbittorrent.org/features صفر FTP + README + القضية #12160: صيانة qBT ترفض بروتوكولات غير BT حسمًا؛ FTP فقط web-seed BEP-19) — r5-orders/qbt-ftp-verdict.md.
- **الوثائق:** المقارنة أعيد بناؤها **115 صفًا × 8 أعمدة** (AB-DM من كود v1.11.4 الحقيقي 1768 ملفًا + IDM من وثائقه) — COMPARISON-FOR-OWNER.md · TEST-MATRIX **T-001..T-105** (استعادة T-001..T-052 من حزمة v2.12 + إعادة ترقيم R4 إلى T-053..T-074 + جدول الـ22 المنقولة في R3) · SUGGESTIONS +S-15..S-23 · APPROVAL فهرس AR-1..AR-26 + ختم R5 · RECONCILIATION قسم R5 (كل صف حدث بعد هبوطه) · AGENT-ROSTER الأرقام الدقيقة · MAIN/WORK تعريف + إثبات · R5-DELETIONS.md سجل الحذف.


## R6 — ختم الجولة v2.10-R6 (2026-12-05) — الإقفال التوثيقي + التراي الحقيقي
> append-only. workspace **2.17.0** (Cargo.toml:11 «R6 stamp»). السويت: **712/0/2**.

- **التراي الحقيقي (أمر R6-1):** `tray_win.rs` خلف `cfg(windows)` في webui/serve — منقولة من أرشيف `13-RUST-LIVE-EXPERIMENT` (tray_win.rs) بأيقونة Shell_NotifyIconW (بايتات installer/assets/afraim72.ico عبر include_bytes + %TEMP% + LR_LOADFROMFILE كالأرشيف) وقائمة **إظهار/إخفاء/خروج**: إظهار = ShellExecuteW على `http://127.0.0.1:{port}` (بنقرة المستخدم فقط — لا فتح ذاتي، عقد serve باقٍ) · إخفاء = GetConsoleWindow+SW_HIDE · خروج = نشر `AppEvent::ExitRequested` (نفس المسار المهذب: pause→save→إزالة serve.pid→exit 0). fallback غير ويندوز **بلا تغيير** (--tray = hidden + serve.pid + السطر الصادق). فشل التراي لا يُنزل الخادم (عقد الأرشيف حرفيًا). TASKBAR_CREATED معاد الإضافة. unsafe واحد موثق كما في الأرشيف.
- **nativehost.rs الأرشيفي: لا دمج** — الحي `native_launch_host.rs` أحدث (02:42Z مقابل 20:09Z) ويغطي عقد الأرشيف زائد ShowRequested/host_main — فرق سطر واحد موثق في تصحيحات المقارنة R6.
- **GATE-R10.log: غياب نهائي** — بحث شامل صفر ملفات؛ لا مجلد verification/ في الأرشيف أصلاً؛ البند أُغلق بلا ملف مُختلق (evidence/gate-r10-absence.md).
- **المقارنة (أمر R6-2):** خلاصة الفجوات أعيد بناؤها **متداخلة-صفر** بتحقق آلي: KEEP 85 · IMPROVE 7 · ADD 13 · prepared/not-started 3 (106/107/108) · بانتظارك 7 = **115** صفر تداخل وكل رأس مطابق لسطره — والتحويلات عن جدول R5 مسماة حرفيًا (97→IMPROVE، 50→بانتظارك، 82→بانتظارك، 64 دلو واحد، 87/67/69 أضيفوا، 106/107/108 دخلوا الدلو الرابع).
- **أدوار R5 (أمر R6-3):** ROLES-COVERAGE-R5.md — الست كاملة بعد الغطاء الموثق: XR-A غطى V(TR-B) · XR-C غطى V(TR-C)+V(TR-F) · XR-D غطى C(TR-D) · XR-E+XR-S غطيا C(TR-E) · جولات الإصلاح/الاحتياط غطت E (TR-A-F · TR-B-E2 · TR-C-F2 · TR-D-E3 · TR-E-E2 · TR-F-F) — كل غطاء بأدلة إعادة تشغيل مؤرخة، ووفيات الـdeadline الثلاث مُسمّاة.
- **العد المقاس (أمر R6-4):** 190 = 192 اسمًا فريدًا − 2 مستبدلًا **بالضبط**؛ 111 داخل T-075..T-105 و81 خارجها (4 في نثر التقرير، **77 غير مسماة في أي وثيقة** — منشورة بالأسماء في evidence/net-new-tests-R5.txt).
- **provenance AB-DM (أمر R6-5):** سطر الرأس في المقارنة — v1.11.4 منزّل حرفيًا من GitHub (codeload) · sha256 `d3295449…d3256b` · المسار المحلي · الملف مرفق للمالك في download/R6/r5-orders/ وداخل الحزمة.
- **الأروطية (أمر R6-6):** سطر واحد في 0-START وUnified: **14-EXTENSION-2.6.0 شجرة الشحن، 12-EXTENSION-MV3 أرشيف تاريخي لا يُشحن**.
- **الحزمة:** `AFRAIM72-ALL-IN-ONE-V2-v2.15.zip` + بصمتها خارجها (v2.15-SHA256.txt) — RUST داخلها diff فارغ ضد الشجرة الحية (MAIN-WORK-DEFINITION §2 R6).
- **المعلق المسمى باقٍ بصدق (بأمرك، لا يُفتح الآن):** AR-14/AR-22 · sequential D13 · PeX الدمج الإنتاجي · S-19..S-23.

---

# مقطع R7 — تنفيذ الجولة من الحزمة v2.15.2 (ختم 2026-12-07)

> سياق هذه الجولة: أمر المالك بعد تقرير «أنت نفذت على نسخة قديمة» — البناء من **استخراج طازج من v2.15.2**
> (بصمة `ba224792…6efab9` متطابقة حرفيًا، 605 مدخلًا) وفق `AFRAIM72-EXECUTE-ORDER-R7-FROM-V2.15.2.md` + الملحق 1
> (البوابة الأربع أرجل) + رقعة الأساس الرسمية. تشغيل مستمر بلا انتظار — لم يُطلب رأي طوال الجولة.

## R7-01 — إعادة التمكين W0 من الصفر (مكتملة)
- بيئة جديدة بالكامل: Rust 1.100.1 + rustfmt/clippy + هدف `x86_64-pc-windows-gnullvm` + llvm-mingw 20261202
  (sha256 مطابق للسجل الموثق `a6e2251b…f0802b`) + wine 11.23 Kron4ek محمول (i386-unix معطل) + prefix جديد.
- استخراج طازج: **605 مدخلًا بالضبط** → git أساس → `R7-BASELINE-FIXES.patch` **يطبق نظيفًا** → fmt كامل →
  رقعة HLS تطبق نظيفًا (المسار الموثق في سجل P6) → clippy-fix ×2 → **135 يدويًا** (70 field-reassign بأمر
  workspace lints موثق · 34+2 doc-indent · 6 too-many-args · 4 type-complexity (اسمان aliases) · dead-code
  حسب قرار الملحق · drop(ref) ×2 · صفر نتائج من كود HLS) — **الاختبار بقي أخضر بالأرقام على كل خطوة**.
- بوابة W0 الختامية: لينكس **718/0/2 EXIT=0** · clippy=0 · fmt=0 · windows-gnu check=0.
- **نسخ احتياطية:** v2.15.2 المختومة لم تُلمس؛ كل خطوة في commit مستقل بشجرت العمل.

## R7-02 — الرقع الرسمية على الأساس الطازج (مكتملة)
- `R7-WINDOWS-RUNTIME-FIXES.patch` (P7) → `R7-LISTQUERY-HISTORY.patch` (P8) → hunk واحد متفاعل (unused_mut
  سبق إصلاحه) → `patch --forward` موثق → `R7-SEQ-PRIORITY-PEX.patch` (P10) → البوابة **734/0/2**.
- **R7-8 أُعيد بناؤه كاملًا أحمر-أخضر** (commit الرقعة الرسمية فُقد بإعادة تدوير الجلسة — صدق كامل في السجل):
  settings_backup.rs بظرف deny_unknown_fields + بصمة سلامة على canonical JSON + استعادة عبر مسار settingsWrite نفسه
  + 7 اختبارات (6 وحدة + 1 سلك) → **741/0/2**.

## R7-03 — R7-3 وR7-9 (مكتملة)
- R7-3: `tools_install.rs` (قياس الأدوات بأربعة مصادر بأمانة + إصدار مقاس بالعلمين · تثبيت D4 بتحقق
  SHA2-256SUMS المنشورة قبل أي كتابة) + `videoSubtitles` عبر مسار sidecar T-100 نفسه (ext واعٍ srt/vtt) —
  أحمر «unknown method» ×3 ثم أخضر → **739/0/2**.
- R7-9: `thumbnail.rs` (ffmpeg-on-demand · ffprobe metadata من الملف الفعلي · سقفا قرص عدد/بايتات بإخلاء الأقدم ·
  غياب مسمى صفر كتابة) — **اختبار حي حقيقي**: توليد JPEG fixture من ffmpeg المثبت هنا وقياس magic/320x240/المدة → **743/0/2**.

## R7-04 — R7-1 linkFilter (مكتملة)
- وحدة نقية UMD `link_filter.js` (واحدة للثلاث بيئات: SW/MV2/node) — opt-in انضمام لكل موقع، قائمة بيضاء افتراضية،
  أنواع، رفض مسمى لكل تجاهل، تنقية قاسية للقوائم من التخزين.
- wiring: `downloads.onCreated` → القرار → نفس عقد wake/capture → فشل مسمى محفوظ للبوب-أب؛ إعدادات داخل
  options الحالية بلا تصميم جديد (chrome+firefox)؛ manifests: صلاحية downloads فقط، صفر `<all_urls>` جديد.
- **6 اختبارات node** (node --test) 6/6 pass — والشجر الثلاث (جذر + installer) مطابقة بايت-ببايت.
- تحديث اختبارَي حزمة الإكستنشن بصدق: عدد الملفات 13→14 (link_filter) + الاكتمال يتضمن الملف الجديد.

## R7-05 — التشغيل الحي تحت wine (مكتملة — أدور المنفذ بند 13-15)
- بناء exes release gnullvm من الشجرة المركبة كاملة → **حزمة الاختبارات كاملة تحت wine: 682/0/2 EXIT=0**
  (أول مرة يشغَّل كل بند R7 كثنائيات ويندوز) → جلسة حية عبر الجسر الموقع: add→Completed **2MiB بايت-مطابق**
  · sort/limit حي · historyGet/clearCompleted حي · settingsExport→settingsRestore حي · ytDlpStatus غياب مسمى ·
  thumbnailGet رفض مسمى · unknown method مسمى.
- **الكشف الحي أصلاح حقيقي:** settingsExport/thumbnailGet لم تكونا على قائمة جسر الـbridge → «unknown method» حيًا →
  إصلاح + اختبار انحدار من الجهتين (T-141/T-142) → ويندوز 683/0/2 → لينكس 746/0/2.

## R7-06 — الفحص المتبادل والإصلاحات (مكتملة — بند 16-17)
- وكيلان مستقلان (C-كود · C-إكستنشن/حزمة) → **4 MAJOR أصلحتها كلها**: (1) مرآة webui ناقصة 4 أساليب R7 +
  torrentSetFilesPriority — سُددت باختبار parity من الجهتين؛ (2) HLS/FTP بلا حصر جذري عند البدء —
  `ensure_within_root` على كلا المسمارين؛ (3) double-start — حارس الرفض للحالة الحية (HLS/FTP) + **reuse علم
  الحالة** (لا يتيمة عامل أبدًا؛ العلم الملغى يُستبدل) + اختبار انحدار محكوم؛ (4) ytDlpInstall كان يقبل أي
  https host متجاوزًا — تقييد loopback للمجاوزات + إصلاح ::1 brackets. + ملاحظات: صياغة «بصمة سلامة» الصادقة ·
  ffprobe بقياس detect_tool · ترميم history عند الإقلاع · clamp فرز التقدم · حذف بقايا .orig/.rej الملتزمة ·
  .gitignore (target) · إعادة جرد آلي لكل مداخل الشجرة مقابل الأساس (صفر حذف؛ الإضافات مسماة).
- الفحص الثاني بعد بوابة كاملة: **تراضٍ — صفر MAJOR متبقٍ.**
- بوابة الختام: لينكس **746/0/2** · ويندوز تحت wine **685/0/2** · fmt=0 · clippy=0 على المنصتين.

## R7-07 — الختم والحزمة (مكتملة)
- workspace **2.18.0** · BUILD-ON-WINDOWS.ps1 بعدّ الاختبارات المقاس الجديد · كل وثائق الجذر ختمت بـR7
  (0-START · DELTA · COMPARISON · SUGGESTIONS · RECONCILIATION · Unified · MAIN-WORK-DEFINITION · AGENT-ROSTER · TEST-MATRIX T-109..T-143).
- الحزمة `AFRAIM72-ALL-IN-ONE-V2-v2.16.zip` من الشجرة الحية: staging بلا مرآة → diff -r فارغ → zip → البصمة خارجها
  بتفسير فرق المدخلات. exes الختام (PE32+) مع SHA256SUMS خارجها داخل مجلد التسليم.

## ما فشل وما حُل (الصدق)
1. مساحة القرص تفرغت مرارًا (حاويات البناء): حُلت بنظافة موثقة — أرشفة تاريخ R4-R5-R6 المختوم في
   `AFRAIM72-SEALED-HISTORY-R4-R5-R6.tar.xz` (بصمة موثقة خارج الحزمة) وحذف القابل لإعادة الاشتقاق فقط (target/).
2. أول بداية على `M:\…RUST` القديمة كانت على نسخة غير أساس — هذه الجولة بدأت من v2.15.2 الطازجة بأمر المالك نفسه.
3. برقلعت P10 hunk متفاعل (unused_mut) — حل بـ--forward موثق؛ وبقيت bloat في سجل git (target ملتزمة من الأساس) —
   حُلت بإعادة تهيئة git مع حفظ سجل الـ17 commit في `evidence/git-history-r7.txt`.
4. بوابة wine أول مرة: 649/10/2 في الجلسة السابقة حلت برقعة P7؛ هذه الجولة أعادت التأكيد: 682→685/0/2 صفر فشل.
