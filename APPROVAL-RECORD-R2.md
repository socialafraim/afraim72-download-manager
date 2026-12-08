# APPROVAL-RECORD-R2 — سجل قرارات الموافقة للجولة R2 (الميزات PARTIAL الـ18)

- **التاريخ:** 2026-12-04 (آخر تحقق وقت الكتابة: **15:03 UTC**)
- **الوكيل:** R2-05 — مدقق سجلات الموافقة (Approval-Record Auditor)
- **النطاق:** قرارة موثقة لكل ميزة من الـ18 PARTIAL في INSPECTION-LEDGER.md §SECTION D: «ربط فعلي» (المسلك الحي مثبت بالكود الآن) أو «تأجيل مسبب بالبديل» (البديل مسمى ومحدد).
- **المنهج:** قراءة فقط لملفات المنتج؛ كل بند مُتحقق به `rg`/قراءة مباشرة على الشجرة الحية `/home/z/my-project/afraim/RUST/` **في وقت الكتابة نفسه** — الشجرة تغيّرت اليوم (torrent_manager جديد، FTP مُرسل فعليًا، MCP/native-host في cli)، وأعيد فحص حضور RPCs الوكيل R2-03 لحظة الكتابة: **صفر مطابقات** لـ(moveRename/queueMove/itemMeta/settingsWrite/schedulerGet/Set/rssAdd/List/Remove/Refresh/videoProbe/Download/bridgeRegenerate/feedbackSend/reset_settings/importList) في browser_api.rs و webui/main.rs و cli — لذا كلها مسجلة بدقة «قيد الربط في هذه الجولة (R2-03)».
- **قاعدة التصنيف:** «مقسوم» لا يُستخدم إلا إذا كان **جزء مرتبط فعليًا الآن** + جزء مؤجل بسطح بديل. الميزات التي وحداتها جاهزة لكن لا يوجد أي ربط حالي (وحتى جزء الويب «قيد الربط R2-03») تُصنّف **تأجيل مسبب** مع تدوين البند المتزامن بدقة.

---

## أ) قرارات الميزات الـ18 (جدول لكل ميزة)

### AR-9 — الجسر 7272 (تسمية HMAC)

| الميزة | الحالة الفعلية الآن (بالتحقق rg/كود + التاريخ) | القرار (ربط فعلي / تأجيل مسبب) | التنفيذ أو البديل | الدليل (ملف:سطر أو اختبار) | الوكيل/المسؤول |
|---|---|---|---|---|---|
| الجسر 7272 (Bridge) — gap: لا توقيع HMAC-SHA256 للطلبات ولا Origin-challenge | 2026-12-04 15:03 UTC: الآلية الحالية = توكن مقترن 64hex (`generate_token`) مقارنة ثابتة الزمن (`ct_eq`) + Nonce/Stamp بمنع الإعادة (±120 ث → 409) + local-peers؛ **لا استخدام لـhmac في أي ملف src** (التابع معلن في workspace وغير مستدعى)، ولا فحص Origin (الأصل الوحيد لكلمة Origin هو ترويسات CORS) | **تأجيل مسبب بالبديل** | البديل الفعلي: توكن مقترن ثابت الزمن + nonce/replay محسوم (عقد مختبر 401/409) — يغطي الإقران ومنع الإعادة اليوم؛ ترقية HMAC-SHA256 + Origin-challenge مسجلة اقتراحًا **S-07** لا تغييرًا صامتًا (تصحيح تسمية «HMAC» في وثائق v2.6 موثق AR-3) | browser_api.rs:17 (`generate_token`) · :23 (`ct_eq`) · :37/:46 (`NonceCache::remember`) · :61 (`start`) · :154/:192 (CORS فقط)؛ Cargo.toml (workspace):32 `hmac = "0.12"` بلا أي استخدام في src؛ 6 اختبارات عقد الجسر؛ PROGRESS_LOG AR-3 | R2-05 + المنسق (المالك يعتمد S-07) |

### AR-10 — تورنت meta / wire / DHT (المدير الحي)

| الميزة | الحالة الفعلية الآن (بالتحقق rg/كود + التاريخ) | القرار (ربط فعلي / تأجيل مسبب) | التنفيذ أو البديل | الدليل (ملف:سطر أو اختبار) | الوكيل/المسؤول |
|---|---|---|---|---|---|
| تورنت meta/wire/DHT — gap قديم: لا RPC ولا مدير حي | 2026-12-04: `torrent_manager.rs` جديد (1,692 سطرًا، R2-01a): خيط عامل حقيقي لكل مهمة — announce بالمستويات → اختيار أقران → `torrent_wire::download_pieces` بتحقق SHA-1 لكل قطعة؛ magnet يجلب الميتاداتا من الأقران (`fetch_metadata_from_peer`) مع fallback إلى **DHT حقيقي** (`torrent_dht::DhtClient`) ويثق بالميتاداتا فقط عند تطابق SHA-1 مع xt؛ **7 RPCs مسجلة في الجسر** (torrentAdd/List/Details/Pause/Resume/Recheck/Remove) + **مرآة WebUI** | **ربط فعلي** | التنفيذ: dispatch في الجسر + مرآة webui على نفس التنفيذ المشترك (`torrent_rpc`)؛ اختبارات عقد داخلية (torrentAdd بثلاث صيغ، torrentDetails، Pause/Resume/Recheck/Remove، List) | torrent_manager.rs:1–51 (قواعد الصدق)؛ browser_api.rs:318–322 (dispatch) · :374 (`torrent_rpc`) · :382–456 (التنفيذ) · اختبارات :610–782؛ afraim72-webui/src/main.rs:278–279 (المرآة)؛ سياق القرار: important do.txt:124 (D6) + 480–489 (البند المفتوح المسمى) — أُغلق هذا الدور | R2-01a/R2-01b (التنفيذ) · R2-05 (الاعتماد) |

### AR-11 — FTP/FTPS

| الميزة | الحالة الفعلية الآن (بالتحقق rg/كود + التاريخ) | القرار (ربط فعلي / تأجيل مسبب) | التنفيذ أو البديل | الدليل (ملف:سطر أو اختبار) | الوكيل/المسؤول |
|---|---|---|---|---|---|
| FTP/FTPS — gap قديم: المحرك لا يرسل إلى ftp_client | 2026-12-04: `start()` يرسل ftp/ftps صراحة إلى `start_ftp`؛ بروب SIZE صادق على جلسة تحكم حقيقية؛ سياسة إعادة محاولة **8 محاولات** بأزواج control+data جديدة كاملة + backoff متذبذب (تخفيف 425 خلف egress NAT — مقاس حي على test.rebex.net)؛ **قبول close-anomaly فقط عند تطابق SIZE** (`written == expected_size` من نفس الجلسة) وإلا يبقى الخطأ صادقًا؛ حالة المهمة Downloading وليست Probing (إصلاح تعليق v2.10 الحي) | **ربط فعلي** | التنفيذ: مسار كامل add→start_ftp→probe_size→RETR مع إعادة محاولة، وtick يستهلك نتائج العامل (فشل/نجاح بالبايت) | download_engine.rs:249–250 (الإرسال) · :422–502 (`start_ftp`) · :435 (بروب SIZE) · :453–486 (إعادة المحاولة)؛ ftp_client.rs:438 (`probe_size`) · :451 (`download`) · :469–493 (قبول close-anomaly المطابق لـSIZE) · :851–857 (نفس القاعدة في البروب)؛ اختبارات red/green: download_engine.rs:802 · :821 · :848 | المنسق (إصلاح v2.10-R2) · R2-05 (الاعتماد) |

### AR-12 — RSS + القواعد

| الميزة | الحالة الفعلية الآن (بالتحقق rg/كود + التاريخ) | القرار (ربط فعلي / تأجيل مسبب) | التنفيذ أو البديل | الدليل (ملف:سطر أو اختبار) | الوكيل/المسؤول |
|---|---|---|---|---|---|
| RSS + rules — gap: لا سطح RPC ولا مستدعٍ | 2026-12-04 15:03 UTC: `parse_feed` (RSS+Atom) و`FeedStore::check_feed` (dedupe بالguid) منفذة ومختبرة؛ **صفر مستدعين** في الشجرة كلها؛ RPCs المطلوبة (rssAdd/List/Remove/Refresh) **غير موجودة** في الجسر ولا webui (فحص أخير وقت الكتابة) → «قيد الربط في هذه الجولة (R2-03)»؛ ui/main.rs أصبح stub صادقًا (37 سطرًا) بلا أي رموز rss — أي أن انعدام التوافق القديم زال بإزالة جسم سطح المكتب نفسه | **تأجيل مسبب** (مقسوم زمنيًا: سطح WebUI/الجسر = قيد الربط (R2-03) — سطح المكتب = مؤجل) | البديل: 1) سطح الويب: RPCs rss* تصل مع R2-03 (متزامن مسجل بدقة)؛ 2) سطح المكتب: tao/wry **prepared-not-verified** وفق AR-2/Section 25 (لا GTK/WebKit ولا شاشة في البيئة) — يُفعّل عند بناء الغلاف على Windows | rss.rs:59 (`parse_feed`) · :142 (`check_feed`)؛ صفر مستدعين (rg على crates كلها)؛ ui/main.rs:1–37 (stub صادق)؛ فحص R2-03 السلبي 15:03 UTC | R2-03 (سطح الويب) · R2-05 (التسجيل) |

### AR-13 — المُجدوِل (نوافذ السرعة البديلة)

| الميزة | الحالة الفعلية الآن (بالتحقق rg/كود + التاريخ) | القرار (ربط فعلي / تأجيل مسبب) | التنفيذ أو البديل | الدليل (ملف:سطر أو اختبار) | الوكيل/المسؤول |
|---|---|---|---|---|---|
| Scheduler — gap: لا أحد يقرأ scheduler:: | 2026-12-04: `ScheduleConfig::active_window` و`speed_limit_now` (إزاحة توقيت + عبور منتصف الليل) منفذة ومختبرة؛ **صفر مستدعين**؛ rg `speed_limit_now\|ScheduleConfig` في download_engine.rs → **لا تطابق** (tick لا يستهلكها)؛ settings يحمل `scheduler_enabled` فقط بلا تخزين نوافذ؛ schedulerGet/Set غير موجودين في الجسر (فحص 15:03 UTC) → «قيد الربط (R2-03)» | **تأجيل مسبب** | البديل الحالي: الحد العام `speed_limit_kbps` يُطبق عند الإرسال (لا نوافذ زمنية)؛ البديل المسمى: استهلاك `speed_limit_now` داخل tick عند التخطيط/الإضافة — **بند محدد للجولة القادمة** مع schedulerGet/Set (R2-03) | scheduler.rs:32 (`active_window`) · :55 (`speed_limit_now`)؛ download_engine.rs (صفر مطابقات speed_limit_now/ScheduleConfig)؛ settings.rs:54؛ run-data/settings.json (`scheduler_enabled: true` مُحفَّظ) | R2-03 (RPCs) · جولة قادمة (استهلاك المحرك) |

### AR-14 — غلاف yt-dlp

| الميزة | الحالة الفعلية الآن (بالتحقق rg/كود + التاريخ) | القرار (ربط فعلي / تأجيل مسبب) | التنفيذ أو البديل | الدليل (ملف:سطر أو اختبار) | الوكيل/المسؤول |
|---|---|---|---|---|---|
| yt-dlp wrapper — gap: لا RPC؛ ui desync قديم | 2026-12-04: `YtDlp::{probe,download}` عبر `process_runner` منفذ ومختبر (بما فيه رفض JSON الفارغ/قائمة التشغيل صراحةً)؛ عند غياب الثنائي ينتشر خطأ الإطلاق **الصادق** (لا اختراع بيانات)؛ مستدعوه الوحيد `playlist_job.rs` (وهو نفسه غير متصل)؛ videoProbe/Download غير موجودين في الجسر (فحص 15:03 UTC) → «قيد الربط (R2-03)»؛ الثنائيان الفعليان غير مثبتين في هذه البيئة (فجوة §3.4 معروفة) | **تأجيل مسبب** (سطح WebUI = قيد الربط (R2-03)؛ سطح المكتب = مؤجل) | البديل: 1) WebUI عبر videoProbe/Download عند هبوط R2-03 بسلوك صادق عند غياب الثنائي؛ 2) سطح المكتب tao/wry prepared-not-verified (AR-2)؛ طبقة الالتفاف مختبرة بـfixtures (fake binaries) موثق | yt_dlp.rs:105 (`probe`) · :128 (`download`) · :206 (رفض صادق)؛ playlist_job.rs:26 (المستدعى الوحيد — غير متصل)؛ فحص R2-03 السلبي 15:03 UTC | R2-03 (سطح الويب) · R2-05 (التسجيل) |

### AR-15 — قوائم التشغيل (Playlist)

| الميزة | الحالة الفعلية الآن (بالتحقق rg/كود + التاريخ) | القرار (ربط فعلي / تأجيل مسبب) | التنفيذ أو البديل | الدليل (ملف:سطر أو اختبار) | الوكيل/المسؤول |
|---|---|---|---|---|---|
| Playlist — gap: غير متصل إطلاقًا | 2026-12-04: `probe_playlist` و`PlaylistJob::download_selected` منفذة ومختبرة (بـfake ytdlp)؛ **صفر مستدعين خارج الوحدة**؛ لا RPC ولا أمر CLI | **تأجيل مسبب بالبديل** | البديل المسمى (محدد لا عام): تمديد **videoProbe** القادم مع R2-03 بحيث يمرر قائمة تشغيل إلى `playlist_job::probe_playlist` (يتطلب YtDlp موجودًا فعلًا)، أو أمر CLI مخصص `--playlist` يستدعي `download_selected` — أحدهما يُسجل بندًا للجولة التالية | playlist_job.rs:26 (`probe_playlist`) · :73 (`download_selected`)؛ صفر مستدعين (rg) | جولة R2 التالية |

### AR-16 — خط المعالجة بعد التنزيل (post-download pipeline)

| الميزة | الحالة الفعلية الآن (بالتحقق rg/كود + التاريخ) | القرار (ربط فعلي / تأجيل مسبب) | التنفيذ أو البديل | الدليل (ملف:سطر أو اختبار) | الوكيل/المسؤول |
|---|---|---|---|---|---|
| Post-download pipeline — gap: غير مستدعى من مسار الإكمال | 2026-12-04: **مطالبة AR-6 غير موجودة في الشجرة الحالية** — rg على كل الشجرة: `post_download_pipeline` يظهر فقط في تعريف الوحدة lib.rs:31؛ مسار الإكمال الفعلي في tick (all_done) يفعل assemble + تحقق hash + نشر ItemFinished **فقط بلا استدعاء pipeline**؛ ملاحظة: `engine_post_steps::open_file/open_in_explorer` متصلان فعليًا عبر RPCs openFile/openFolder في الجسر (وليست الpipeline نفسها) | **تأجيل مسبب** (انحراف عن AR-6 مسجل للمراجعة المتبادلة) | البديل المسمى: استدعاء `post_download_pipeline::run(&item, &settings)` مباشرة بعد نجاح integrity في فرع الإكمال (download_engine.rs:623–652) — سطر واحد محدد؛ يُسجل بندًا للجولة القادمة ولا يُكتم | post_download_pipeline.rs:20 (`run`)؛ download_engine.rs:623–652 (الإكمال = assemble+integrity فقط)؛ lib.rs:31 (التعريف الوحيد)؛ browser_api.rs:292/294 (engine_post_steps عبر openFile/openFolder — جزئي فقط) | جولة R2 التالية |

### AR-17 — zip/tar الآمنان

| الميزة | الحالة الفعلية الآن (بالتحقق rg/كود + التاريخ) | القرار (ربط فعلي / تأجيل مسبب) | التنفيذ أو البديل | الدليل (ملف:سطر أو اختبار) | الوكيل/المسؤول |
|---|---|---|---|---|---|
| Safe zip/tar — gap: لا يصل إليه إلا pipeline غير المتصل | 2026-12-04: `extract_zip` (حدود zip-slip/روابط رمزية/عدد/حجم/عمق + كشف الترويسة الكاذبة) و`extract` (tar/tar.gz/tgz) منفذة ومختبرة بثقل (22 اختبارًا)؛ المستدعى الوحيد هو post_download_pipeline (غير المتصل نفسه — AR-16) | **تأجيل مسبب** (حكم pipeline نفسه يجرّهما) | البديل المسمى: نفس بند AR-16 — عند استدعاء pipeline في مسار الإكمال يصبحا قابلَي الوصول فورًا (settings يتضمن خيارات الاستخراج المحفوظة أصلًا: auto_extract_archives/max_extract_* في run-data/settings.json) | safe_zip_extractor.rs:210 (`extract_zip`)؛ safe_archive_extractor.rs:60 (`extract`)؛ post_download_pipeline.rs (المستدعى الوحيد)؛ run-data/settings.json (خيارات الاستخراج محفوظة) | جولة R2 التالية (مع AR-16) |

### AR-18 — مخزن الأسرار (DPAPI)

| الميزة | الحالة الفعلية الآن (بالتحقق rg/كود + التاريخ) | القرار (ربط فعلي / تأجيل مسبب) | التنفيذ أو البديل | الدليل (ملف:سطر أو اختبار) | الوكيل/المسؤول |
|---|---|---|---|---|---|
| Secret store — gap: المستهلك الحي الوحيد كان ملف ui المعطوب | 2026-12-04: DPAPI `protect/unprotect` (Windows بالتصميم) + fallback غير-Windows منفذة ومختبرة (roundtrip)؛ **لا شيء انكسر**: الوحدة سليمة واختباراتها قائمة؛ المستهلكون الحاليون: credential_resolver (غير متصل بدوره) + `unused_secret_helper` في settings معلّمة `#[allow(dead_code)]` صراحةً — أي **صفر مستهلك حي**، وهذا متسق: سطح WebUI لا يحتاج DPAPI أصلاً (يعمل بلا مخزن أسرار) | **تأجيل مسبب** | البديل المسمى: تفعيله على سطح المكتب Windows (مسار ui — حفظ كلمات المواقع عبر settings-save) عند بناء غلاف tao/wry الحقيقي (AR-2)؛ على Linux يعمل fallback النص الواضح المحلي للجلسة | secret_store.rs:23 (`protect` DPAPI) · :56 (`unprotect`) · :100/:118 (fallback)؛ اختبار roundtrip: settings.rs:302–305؛ settings.rs:215 (`unused_secret_helper` — dead_code معلن)؛ ui/main.rs:1–37 (stub) | سطح المكتب Windows (جولة قادمة) |

### AR-19 — خادم MCP

| الميزة | الحالة الفعلية الآن (بالتحقق rg/كود + التاريخ) | القرار (ربط فعلي / تأجيل مسبب) | التنفيذ أو البديل | الدليل (ملف:سطر أو اختبار) | الوكيل/المسؤول |
|---|---|---|---|---|---|
| MCP server — gap قديم: لا ثنائي يشغّل run_stdio | 2026-12-04: `afraim72-cli` يفحص `--mcp` قبل مسار الـCLI العادي ويشغّل `mcp_server::run_stdio(engine)` على محرك حقيقي (مع AFRAIM72_DATA_DIR) — الثنائي التنفيذي موجود | **ربط فعلي** | التنفيذ: `afraim72-cli --mcp` → JSON-RPC عبر stdio (6 أدوات في tool_list) | afraim72-cli/src/main.rs:12 (`--mcp`) · :15–23 (محرك حقيقي + `run_stdio`)؛ mcp_server.rs:41 (`tool_list`) · :303 (`run_stdio`)؛ تعليق الوثيقة في main.rs:10–11 | المنسق (AR-6) · R2-05 (التحقق والاعتماد) |

### AR-20 — مضيف الإطلاق afraim72://

| الميزة | الحالة الفعلية الآن (بالتحقق rg/كود + التاريخ) | القرار (ربط فعلي / تأجيل مسبب) | التنفيذ أو البديل | الدليل (ملف:سطر أو اختبار) | الوكيل/المسؤول |
|---|---|---|---|---|---|
| Launch host — gap: لا تسجيل بروتوكول/سجل | 2026-12-04: `launch_host::parse` (add/magnet/show مع فك percent ورفوض صريحة) منفذ ومختبر؛ **صفر مستدعين** للوحدة؛ لا يوجد أي سكربت تسجيل registry في الشجرة (rg على registry/manifest/reg في native_launch_host.rs → صفر)؛ قرار DIFFERENCES: تسجيل السجل يبقى في سطحي التثبيت | **تأجيل مسبب** | البديل المسمى: على Windows — سكربت تسجيل afraim72:// يشير إلى `afraim72-cli --native-host` (نقطة الدخول التنفيذية موجودة فعلًا منذ AR-21) + native_launch_host.rs هو مضيف البروتوكول الجاهز؛ parse جاهز ومختبر ويستعمل من المضيف عند التسجيل | launch_host.rs:10 (`parse`)؛ صفر مستدعين (rg)؛ native_launch_host.rs:1–4 (دور المضيف)؛ afraim72-cli/src/main.rs:26 (نقطة الدخول)؛ DIFFERENCES.md (قسم launch_host) | Windows-desktop (جولة قادمة) |

### AR-21 — مضيف المراسلة الأصلية (Native messaging host)

| الميزة | الحالة الفعلية الآن (بالتحقق rg/كود + التاريخ) | القرار (ربط فعلي / تأجيل مسبب) | التنفيذ أو البديل | الدليل (ملف:سطر أو اختبار) | الوكيل/المسؤول |
|---|---|---|---|---|---|
| Native messaging host — gap قديم: لا [[bin]] يشغل المضيف | 2026-12-04: ادعاء v2.10 (AR-6) **متحقق**: `afraim72-cli` يفحص `--native-host` ويشغل `native_launch_host::host_main` على stdin/stdout حقيقيين بمحرك حقيقي؛ البروتوكول (تأطير 4 بايت LE + `{"type":"show"}` → ShowRequested) منفذ ومختبر؛ ملاحظة صادقة: توليد مانيفست التثبيت لدى المتصفح (NativeMessagingHosts) يبقى خطوة تثبيت على السطح المستهدف | **ربط فعلي** | التنفيذ: `afraim72-cli --native-host` = المضيف التنفيذي الذي تتصل به الإكستنشن؛ ما تبقى (مانيفست التثبيت) وثّق بندًا تثبيتيًا لا فجوة كود | afraim72-cli/src/main.rs:26 (`--native-host`) · :37 (`host_main`)؛ native_launch_host.rs:10 (`read_message`) · :25 (`write_message`) · :36 (`host_main`) | المنسق (AR-6) · R2-05 (التحقق والاعتماد) |

### AR-22 — HLS AES-128

| الميزة | الحالة الفعلية الآن (بالتحقق rg/كود + التاريخ) | القرار (ربط فعلي / تأجيل مسبب) | التنفيذ أو البديل | الدليل (ملف:سطر أو اختبار) | الوكيل/المسؤول |
|---|---|---|---|---|---|
| HLS AES-128 — gap: غير متصل بالمحرك | 2026-12-04: `parse_master`/`parse_media`/`download_media` + فك تشفير AES-128-**CBC** (تصحيح RFC 8216) مع اختبار متجه معروف — منفذ ومختبر؛ **صفر مستدعين خارج الاختبارات** (rg `hls_job::` على الشجرة) | **تأجيل مسبب** | البديل المسمى: الربط عبر `add()` بكشف scheme — عند `*.m3u8` يُنشأ مهمة HLS تستدعي `hls_job::download_media` بدل المسار HTTP المقسم؛ المواصفة جاهزة في الوحدة نفسها — بند مسمى للجولة القادمة | hls_job.rs:1 (مواصفة AES-CBC) · :70 · :97 · :125 (`download_media`) · :182 (المتجه المعروف)؛ صفر مستدعين (rg) | جولة R2 التالية |

### AR-23 — فحص التحديثات

| الميزة | الحالة الفعلية الآن (بالتحقق rg/كود + التاريخ) | القرار (ربط فعلي / تأجيل مسبب) | التنفيذ أو البديل | الدليل (ملف:سطر أو اختبار) | الوكيل/المسؤول |
|---|---|---|---|---|---|
| Update check — gap: ui desync قديم | 2026-12-04: النواة حقيقية (`is_newer` + `check` استعلام GitHub Releases فعلي مع خطأ offline صادق) لكن **صفر مستدعين Rust**؛ **سطح WebUI يقوم بالفحص فعلًا الآن عبر JS حقيقي** — صنف E (REAL-EXTERNAL) في BUTTON-AUDIT: «Check for updates ×3» و«yt-dlp / FFmpeg Check GitHub» استعلامات GitHub Releases حقيقية والفشل يُعرض ولا يُزيَّف | **مقسوم**: سطح WebUI = مرتبط (JS حقيقي صنف E) · نواة Rust = تأجيل ربطها · سطح المكتب = مؤجل | البديل: سطح المكتب (صفوف فحص داخل tao/wry) يُفعّل مع بناء الغلاف — بديله prepared-not-verified (AR-2)؛ عند الحاجة يمكن لاحقًا ربط `update_check::check` في RPC واحد (بند مسمى) | update_check.rs:22 (`is_newer`) · :39 (`check`)؛ webui-test/BUTTON-AUDIT.md:9 (تعريف صنف E) · :49 (صف 21) · :175 (صف 112) · :187 (صف 119) · :232 (إجمالي E=23)؛ ui/main.rs:1–37 (stub) | WebUI (منجز صنف E) · سطح المكتب (جولة قادمة) |

### AR-24 — url_list (استيراد القوائم)

| الميزة | الحالة الفعلية الآن (بالتحقق rg/كود + التاريخ) | القرار (ربط فعلي / تأجيل مسبب) | التنفيذ أو البديل | الدليل (ملف:سطر أو اختبار) | الوكيل/المسؤول |
|---|---|---|---|---|---|
| url_list — gap: غير متصل بثنائي Rust | 2026-12-04: `parse_and_expand` (توسيع نطاقات ×2، سقوف، أخطاء لكل سطر، ترميزات UTF-8/UTF-16) منفذة ومختبرة بثقل (19 اختبارًا)؛ **صفر مستدعين Rust**؛ استيراد WebUI يعمل **حقيقيًا** لكن من JS: يقرأ الملف ويضيف كل رابط بـ`add` فعلي (autoStart:false) بلا توسيع نطاقات ولا استخدام url_list:: | **تأجيل مسبب بالبديل** | البديل المسمى: RPC `importList` يستخدم `url_list::parse_and_expand` (توسيع النطاقات + أخطاء لكل سطر + UTF-16) — بند مسمى للجولة القادمة؛ البديل المؤقت الحقيقي (JS per-link add) يعمل اليوم ولا يُزيَّف | url_list.rs:102 (`parse`) · :108 (`parse_and_expand`)؛ webui-test/bridge-real.js:511–529 (importList = إضافة رابط-برابط حقيقية إلى المحرك) | جولة R2 التالية |

### AR-25 — حلال بيانات الاعتماد (credential resolver)

| الميزة | الحالة الفعلية الآن (بالتحقق rg/كود + التاريخ) | القرار (ربط فعلي / تأجيل مسبب) | التنفيذ أو البديل | الدليل (ملف:سطر أو اختبار) | الوكيل/المسؤول |
|---|---|---|---|---|---|
| Credential resolver — gap: لا call-site في المحرك | 2026-12-04: `resolve` (وسائط صريحة → userinfo في الرابط → netrc → لا شيء) منفذ ومختبر؛ rg في download_engine.rs وhttp_transport.rs → **صفر**؛ `add` في الجسر لا يقبل user/password أصلاً (browser_api.rs:254–273)، والواجهة تعلن ذلك بصدق (ملاحظة «حقول لا يحملها add()») | **تأجيل مسبب** | البديل المسمى: ربطه في `add()` مع حقلي user/password (تخزين عبر password_storage الموجود في النموذج) — جزء من توسعة itemMeta/add في **R2-03**؛ حتى ذلك الحين لا يدّعي أي طرف وجود دخول مواقع | credential_resolver.rs:12 (`resolve`) · :21/:34 (شراكة secret_store)؛ browser_api.rs:254–273 (add بلا user/password)؛ webui-test/bridge-real.js:601–609 (ملاحظة التأجيل الصادقة) | R2-03 |

### AR-26 — حدود المضيف (host limits)

| الميزة | الحالة الفعلية الآن (بالتحقق rg/كود + التاريخ) | القرار (ربط فعلي / تأجيل مسبب) | التنفيذ أو البديل | الدليل (ملف:سطر أو اختبار) | الوكيل/المسؤول |
|---|---|---|---|---|---|
| Host limits — gap: start() لا يستشير limit_for | 2026-12-04: `host_of` و`limit_for` منفذة ومختبرة (9 اختبارات)؛ التخزين موجود (settings.host_limits + run-data/settings.json `host_limits: []`)؛ rg المستدعين → **صفر**؛ **انحراف صادق مسجل**: تعليق download_engine.rs:358–364 يدّعي «الحد الحقيقي مطبق عبر settings.host_limits في pump» بينما segment_pump.rs **لا يحتوي** أي استخدام لـhost_limits — التعليق طموح لا تنفيذ | **تأجيل مسبب** | البديل المسمى: استهلاك `HostLimits::from_settings(...).limit_for(host)` في **segment_planner** عند التخطيط (تحديد عدد المقاطع الفعلي للمضيف) — بند مسمى للجولة القادمة؛ ويُصحح التعليق الكاذب عند الربط (قانون الحقيقة) | host_limits.rs:14 (`host_of`) · :56 (`limit_for`)؛ settings.rs:31 (التخزين)؛ download_engine.rs:358–364 (تعليق no-op + الادعاء غير المتحقق)؛ segment_pump.rs (صفر مطابقات) | جولة R2 التالية |

---

## ب) الخلاصة (Roll-up)

> **من الـ18 PARTIAL: ربط فعلي 4 · تأجيل مسبب 13 · مقسوم 1** (4+13+1 = 18 ✓ — صفر ميزات غائبة، صفر قرارات بلا بديل مسمى)

| القرار | العدد | AR |
|---|---|---|
| **ربط فعلي** (المسلك الحي مثبت بالكود والاختبار في الشجرة الآن) | **4** | AR-10 (تورنت + مدير حي + 7 RPCs)، AR-11 (FTP/FTPS)، AR-19 (MCP)، AR-21 (native host) |
| **تأجيل مسبب** (بديل مسمى محدد لكل واحدة؛ منها 4 بنود متزامنة «قيد الربط (R2-03)» مسجلة بدقة) | **13** | AR-9 (الجسر/HMAC→S-07)، AR-12 (RSS)، AR-13 (المجدول)، AR-14 (yt-dlp)، AR-15 (playlist)، AR-16 (pipeline)، AR-17 (zip/tar)، AR-18 (secret store)، AR-20 (launch host)، AR-22 (HLS)، AR-24 (url_list)، AR-25 (credentials)، AR-26 (host limits) |
| **مقسوم** (ربط جزئي حي الآن + تأجيل سطح) | **1** | AR-23 (فحص التحديثات: WebUI فحص JS حقيقي صنف E الآن؛ نواة Rust غير مستدعاة؛ سطح المكتب مؤجل) |

نمط التسويغ الموحد لكل تأجيل: *«الوحدة منفذة ومختبرة في النواة؛ لا مستدعٍ في الشجرة الحية (rg: صفر)؛ البديل = X المسمى بالملف:السطر؛ البند Y مسجل للجولة القادمة/للسطح المكتبي»* — لا تأجيل عام بلا وجهة، ولا ادعاء ربط بلا دليل.

---

## ج) انحرافات اكتشفها هذا التحقق (حالات الكود خلاف ما ادعاه الدفتر/السجل — مهمة للمراجعة المتبادلة)

1. **post-download pipeline (AR-16):** ادعاء AR-6 «ربطها على الإكمال» **غير متحقق في الشجرة الحالية** — لا استدعاء لـ`post_download_pipeline::run` في أي مكان (فقط تعريف الوحدة lib.rs:31)؛ مسار الإكمال في tick يفعل assemble+integrity فقط (download_engine.rs:623–652). إما أن الربط فُقد في تعديلات متزامنة أو لم يهب أصلاً — مسجل تأجيلًا مع البند المسمى.
2. **host_limits (AR-26):** تعليق download_engine.rs:363 («الحد الحقيقي مطبق في pump») **كاذب حاليًا** — segment_pump.rs بلا أي استخدام لـhost_limits؛ انحراف صادق مقابل قانون الحقيقة، يُصحح عند الربط.
3. **ui/main.rs:** الدفتر وصفه ملفًا معطوبًا (1000+ سطر، ≥10 رموز غائبة، تكرارات)؛ الملف **أصبح الآن stub صادقًا من 37 سطرًا** (PREPARED–NOT-VERIFIED وفق AR-2/Section 25) — انعدام التوافق زال بإزالة الجسم، وهذا يغير صياغة قرارات RSS/yt-dlp/update-check (desync لم يعد قائمًا؛ السطح المكبي نفسه هو المؤجل).
4. **torrent (AR-10):** الدفتر قال «لا RPC ولا مدير حي»؛ الآن مدير حي كامل + 7 RPCs + مرآة WebUI — أُغلق البند المفتوح المسمى (important do D6/بند 7) هذا الدور.
5. **FTP (AR-11):** الدفتر قال «لا إرسال من المحرك»؛ الآن إرسال + بروب SIZE + إعادة محاولة ×8 + قبول close-anomaly المطابق لـSIZE + 3 اختبارات red/green — تجاوز ما وصفه الدفتر.
6. **MCP + native host (AR-19/21):** الدفتر قال «لا أسلاك تنفيذية»؛ الآن `--mcp`/`--native-host` في afraim72-cli متحققان — جزءا AR-6 متحققان، وجزء الpipeline منه هو الانحراف (1 أعلاه).
7. **secret store (AR-18):** الدفتر قال «المستهلك الحي = ملف ui المعطوب»؛ الآن **صفر مستهلك حي** (الملف stub، والمساعد في settings معلَّم dead_code صراحة) — متسق مع تأجيل DPAPI للسطح المكتبي.
8. **فحص التحديثات (AR-23):** الدفتر نسب الفحص الحقيقي للإكستنشن؛ المصدر الموثق أيضًا **كِت WebUI نفسه** (BUTTON-AUDIT صنف E صفوف 21/112/119) — يدعم قرار «مقسوم».

---

## د) سجل التحقق (الأوامر/الأدلة المستخدمة — زمن القراءة 2026-12-04 15:03 UTC)

- rg على browser_api.rs: حزمة RPCs الجسر الحالية = list/state/add/pause/resume/retry/remove/openFile/openFolder/probe/probeLinks/bridgeInfo/torrent*(7)/hideToTray/appExit (قراءة dispatch كاملة :233–342) — **لا وجود** لـrss*/scheduler*/video*/moveRename/queueMove/itemMeta/settingsWrite/bridgeRegenerate/feedbackSend/reset_settings/importList.
- rg `hmac|Hmac|HMAC|origin` في browser_api.rs → ترويسات CORS فقط؛ hmac تابع workspace (Cargo.toml:32) بلا استخدام.
- rg على download_engine.rs: `start_ftp` (:250/:422) موجود؛ `post_download_pipeline|speed_limit_now|ScheduleConfig|credential_resolver|host_limits(enforcement فعلية)|hls_job|playlist_job|url_list|yt_dlp` → لا استدعاءات (تعليقات فقط).
- rg على crates كلها لـ`update_check::|rss::|scheduler::|yt_dlp::|hls_job::|url_list::|launch_host::|secret_store::|host_limits::|credential_resolver::` → المستدعون كما موثق في الجداول أعلاه.
- قراءة webui/main.rs dispatch (:199–289): مرآة torrent عبر `browser_api::torrent_rpc` (:278–279).
- قراءة afraim72-cli/src/main.rs كاملًا: `--mcp` (:12) و`--native-host` (:26).
- قراءة ftp_client.rs: probe_size (:438)، download (:451)، قبول close-anomaly المطابق لـSIZE (:469–493، :851–857).
- قراءة ui/main.rs كاملًا: stub صادق (37 سطرًا).
- قراءة run-data/settings.json (حية): host_limits/scheduler_enabled/خيارات الاستخراج محفوظة — لا شيء انكسر.
- فحص أخير وقت الكتابة (15:03 UTC): صفر مطابقات لكل RPCs منسوبية لـR2-03 في browser_api.rs وwebui/main.rs وcli.

> الوكيل R2-05 — لا ملفات منتج عدلت؛ المخرجات: هذا الملف + ملحق PROGRESS_LOG (AR-9..AR-26).

---

## هـ) إعادة ختم «الحالة الآن» — ختم R3 (2026-12-05) للبنود التي تحققت لاحقًا: AR-12/13/14/24/25

> طلب ختم الجولة R3: البنود التي كانت «قيد الربط (R2-03)» عند كتابة هذا السجل (15:03 UTC 2026-12-04) هبطت فعلًا لاحقًا — تُعاد ختمتها هنا **بتاريخ 2026-12-05** كختم إضافي صريح لا تعديل خفي على الجداول الأصلية أعلاه (القسم أ يبقى كما كُتب لحظة 15:03 سجلًا تاريخيًا). كل بند أدناه متحقق به grep/قراءة على الشجرة الحية عند الختم، ومعه ما هبط ومنه ما بقي مؤجلًا بصدق.

| AR | البند | الحالة الفعلية الآن (ختم R3 — 2026-12-05) | ما هبط فعلًا | الدليل (ملف:سطر) | ما بقي مؤجلًا (بالبديل المسمى) |
|---|---|---|---|---|---|
| AR-12 | RSS + القواعد | **السطح الويب هبط — «ربط فعلي» من حيث السطح المعلن** | rssAdd/rssList/rssRemove/rssRefresh موصولة بجسر ومرآة webui بجلب شبكة حقيقي على rss::FeedStore→feedstore.json + dedupe بالـguid (اختبار loopback T-034) | browser_api.rs:357-358 (الdispatch) · :550 (doc) · :637+ (rssAdd) · مرآة webui/main.rs:322 | إدارة **القواعد** (rssRulesAdd/Export/Import/Clone) لم تهبط — بند 5 من مصفوفة R7 باقٍ جزئيًا (التزام الجولة القادمة) · سطح المكتب tao/wry كما هو (AR-2/Section 25) |
| AR-13 | المجدول (نوافذ السرعة البديلة) | **سطح RPC هبط — الاستهلاك المحركي للنوافذ ما يزال مؤجلًا** | schedulerGet/schedulerSet هبطا بالتحقق والحفظ (T-033: "bad start time" ولا كتابة عند الفشل) + استهلاك الحد العام وper-item limit_bps في start() | browser_api.rs:623-635 (schedulerGet/schedulerSet) · download_engine.rs:706-714 (الحد العام + limit_bps لكل عنصر) | استهلاك `ScheduleConfig::speed_limit_now` داخل tick لم يهبط (grep في download_engine.rs: صفر مطابقات) — البند المسمى الأصلي (استهلاك المحرك) يظل التزامًا للجولة القادمة |
| AR-14 | غلاف yt-dlp | **السطح هبط بسلوك صادق — الثنائيان الفعليان ما يزالان خارج البيئة** | videoProbe/videoDownload موصولان بالثنائي الفعلي وخطأ صادق عند غيابه («yt-dlp is not installed in this environment» — T-035) | browser_api.rs:358 (الdispatch) · :555-558 (doc الصادق) · yt_dlp.rs:105/:128 | HLS: fixtures فقط — جلسة حية بـyt-dlp/FFmpeg لم تُنفذ (فجوة §3.4 قائمة) · سطح المكتب كما هو |
| AR-24 | url_list (استيراد القوائم) | **الوحدة موصولة الآن بسلك R3 — بمسار مختلف عن البديل المسمى أصلًا** | a72listImport/a72listExport في r3_rpc: الاستيراد عبر `url_list::import_txt` (url+category+referer + أخطاء لكل سطر في "skipped") والتصدير عبر `export_json` — url_list لم يعد بلا مستدعٍ | browser_api.rs:880-898 (a72listExport/a72listImport) · url_list.rs::import_txt/export_json | التوسيع بالنطاقات `parse_and_expand` لا يزال بلا مستدعٍ في مسار RPC (الاستيراد الحالي سطر-بسطر) — بند مسمى للجولة القادمة · حقلَي schema/version لمخطط .a72list باقيان كما في المصفوفة |
| AR-25 | حلال بيانات الاعتماد (credential resolver) | **تحقق لاحقًا بمسار آخر — لكن وحدة credential_resolver نفسها ما تزال بلا مستدعٍ** | add() الآن يحمل user/password فعليًا (`get("user")`/`get("password")` → user/password_storage في NewDownload) والمحرك يجيب تحديات المصادقة ببيانات العنصر: Basic (RFC 7617) وDigest (RFC 2617/7616 — digest.rs الجديد في R3) | browser_api.rs (add: user/password) · http_transport.rs:149-198 (basic_user/basic_password + b64_basic) · download_engine.rs:444-500 (401 → Digest/Basic ببيانات العنصر) | `credential_resolver::resolve` نفسه بلا call-site (grep على crates: lib.rs:11 فقط) — الدخول عبر netrc/userinfo لم يُربط؛ البديل المسجل يظل مسمى للجولة القادمة إن طُلب |
| — | AR-16 (خط المعالجة بعد التنزيل) — **تحديث موثق خارج نطاق إعادة الختم المطلوبة** | هبط في R3: on-complete موصول بمسار الإكمال بspawn بلا شل مع {path} | post_download_pipeline.rs:79-107 (split_command) + wiring في tick | download_engine.rs (مسار الإكمال يستدعي الpipeline) | — |

- **الخلاصة بعد إعادة الختم**: البنود الخمسة المطلوبة (AR-12/13/14/24/25) كلها تحركت من «قيد الربط» إلى «هبوط فعلي موثق» أو «هبوط جزئي ببند مؤجل مسمى» — لا بند واحد بقي كما كان ولا بند أُغلق بلا دليل file:line؛ الأقسام أ–د أعلاه تبقى سجل لحظة 2026-12-04 15:03 UTC كما كتبت (append-only).
> الوكيل الختامي: R3-DOCS (ختم 2026-12-05) — قراءة/تحقق فقط على الشجرة + هذا الملحق؛ لا تعديل على كود المنتج.

---

## و) ختم R4 (2026-12-05) — قرار المالك في المؤجل الـ13: هبطت كلها بالترتيب المطلوب

> أمر المالك (جولة R4، البند 1): نفّذ المؤجل الـ13 بالترتيب — الأمان أولًا (AR-9 · AR-18 · AR-25 · AR-26) ثم الوظائف (AR-13 · AR-12 · AR-24 · AR-16 · AR-17 · AR-15) — ويبقى المؤجل بالاسم فقط: AR-14 · AR-20 · AR-22، وكل واحدة تُبنى أدواتها وتُختبر بـfixtures الآن. كل بند أدناه متحقق به اختبار وحدة حقيقي (صف TEST-MATRIX المقابل) + مراجعة ثلاثية + متحد. الأسماء التفصيلية في ROUND-CYCLES-R4 وTEST-MATRIX (T-041..T-062).

| AR | قرار المالك | ما هبط فعليًا في R4 | الدليل (اختبار) | ما بقي مؤجلًا (بالبديل المسمى) |
|---|---|---|---|---|
| AR-9 | توقيع HMAC-SHA256 للجسر (S-07، متوافق مع التوكن) | `bridge_signing.rs` كامل + ترويسة X-A72-Signature اختيارية في handle_conn (401/409، فشل التوقيع لا يحرق nonce، التوكن وحده يعمل كما هو) | bridge_signing 16 + hmac_* 3 اختبارات جسر + متجه RFC-4231 مُعاد مستقلًا | — (منفذ) |
| AR-18 | مخزن الأسرار | protect/unprotect على حدود التخزين (store save/load) + escape العلامة (a72plain:b64:) + idempotence + site_logins محمية | `persist_protects_password_storage_at_rest…` · `protect_is_idempotent…` · secret_store 5 | تنفيذ DPAPI نفسه على ويندوز (compile-only هنا — مسمى) |
| AR-25 | resolver بcredentials بموقع استدعاء فعلي | resolve() wired في download_engine.rs:530 (item>userinfo>SiteLogin>netrc) + percent-decode + netrc صادق (macdef/default/مسافات) | `url_userinfo_credentials_are_resolved_by_the_engine_at_the_401_seam` · `netrc_in_the_data_dir_supplies_credentials_at_the_401_seam` · `item_credentials_win_over_url_userinfo_at_the_resolver_seam` | — (منفذ) |
| AR-26 | host limits | planned_count_with_host_limit مستهلك من seam التخطيط (لنقطة التعليق الكاذب صارت صادقة) | segment_planner 11 · download_engine seam tests | cap سرعة المضيف في الpump — مسجل متابعة (مسمى) |
| AR-13 | استهلاك speed_limit_now | effective_speed_kbps (min-of-caps) في tick + نافذة 0-kbps = إيقاف حقيقي (لا عمال جدد) + إفصاحا zombie-state/FTP | `a_scheduled_pause_keeps_the_item_in_downloading_state_and_flows_nothing_until_manual_resume` + wiring tests | auto-resume حلقة زمنية — مسجل متابعة (مسمى) |
| AR-12 | مخزن قواعد RSS | rss_rules.rs كامل (CRUD+clone+export/import+مطابقة regex/حجم/SxxEyy) + RPCs rssRules×6 + ربط ruleMatches بrssRefresh + حماية .corrupt (prune 5) | rss_rules 16 | سطح المكتب tao/wry كما هو |
| AR-24 | نطاقات url_list بمستدعٍ RPC | التوسيع في مسار a72listImport فعليًا (نفس الدالة المربوطة) + span checked + رفض nested + idempotence + ظرف schema/version | url_list 35 (incl. `export_then_import_roundtrip_is_idempotent_twice`) | — (منفذ) |
| AR-16 | pipeline | متحقق من الربط الفعلي (R3) بالسلسلة كاملة مع أدلة file:line + marker test | post_download 4/4 | — (متحقق) |
| AR-17 | zip/tar الآمنان | قابلية الوصول عبر الpipeline مُثبتة (settings→pipeline→extractors) | safe_zip 12 · safe_archive 10 | — (متحقق) |
| AR-15 | playlist | playlist_rpc (playlistProbe/playlistDownload) + فجوات الفهارس + رفض non-array + سحب stderr في process_runner وyt_dlp | playlist 24 · process_runner 5 | واجهة UI للأزرار — مسجل متابعة |
| AR-14 | yt-dlp/FFmpeg (بالأسماء فقط) | أدوات + fixtures: سحب الأنابيب، probe/download بثنائيات وهمية، خطأ صادق عند الغياب | yt_dlp 10 | الثنائيات الحقيقية — بيئي مسمى |
| AR-20 | تسجيل afraim72:// على ويندوز (بالأسماء فقط) | مولد .reg نقي + README + رفض الحقن (تحكم/طول) | launch_host 15 | الاستيراد الفعلي regedit على ويندوز — لدى المالك |
| AR-22 | HLS حي (بالأسماء فقط) | loopback e2e كامل + IV وفق RFC 8216 + رفض SAMPLE-AES + تدوير مفاتيح لكل مقطع | hls_job 11 | الجلسة بثنائيتي yt-dlp/FFmpeg — بيئي مسمى |

> **إضافات R4 خارج قائمة الـ13 (أوامر 7–9):** سموم الـ51 موقعًا في torrent_manager (اختبار تسميم فعلي) · DHT متقارب (BEP 5 تكراري K=8/α=3) + PeX (BEP 11) + UDP tracker (BEP 15) — كلها مدمجة في حلقة المدير (إصلاح «builder error» لروابط udp:// الذي كشفته الجلسة الحية) · تنقية تسريبات الجسر (list/state/listSearch/settingsWrite) · حماية كلمات السر من فساد علامة البادئة · سحب الأنابيب >64KB. **الاختبار النهائي: 517/0/2** (أساس 343 — +174).
> الختامي: المنسق + الثلاثيات (توقيعاتها في r4-trios/*/SIGN.md) — قراءة/تحقق فقط على الأقسام أ–د أعلاه (تبقى سجلًا تاريخيًا append-only).

## ز) ختم R5 (2026-12-05) — فهرس قرارات AR من AR-1 إلى AR-26 بنظرة واحدة (أمر المالك 15-و)

> **الفهرس الموحد:** القرارات AR-1..AR-8 (جولة v2.10-R1، قرارات ذاتية مسجلة) **مسجلة كاملة النص في `PROGRESS_LOG.md` قسم الجولة الأولى** — هذا الفهرس يشير إليها ولا يكررها؛ القرارات AR-9..AR-22 (جولة R4، المؤجل الـ13) في قسم «و» أعلاه؛ التزامات متابعة ختم «و» + البنود 43-46 هبطت في R5 (قسم R5 أدناه).

| AR | الجولة | الموضوع | أين النص الكامل | الحالة |
|---|---|---|---|---|
| AR-1..AR-8 | R1 | إعادة بناء الشجرة · WebUI سطح حي (D9) · تصحيح توثيق الجسر · open-ended/negative fixes · ربط pipeline/FTP/MCP/native-host · بوابة ui صادقة · الإكستنشن 2.5 · ربط الواجهة 99 تحكمًا | **PROGRESS_LOG.md — قسم الجولة الأولى** | منفذة جميعًا (متحقق عبر الجولات) |
| AR-9 | R4 | HMAC-SHA256 للجسر (S-07) متوافقًا مع التوكن | قسم «و» أعلاه | ✓ T-053 (ترقيم R5) |
| AR-10 | R4 | (المؤجل 13 — حجوزات العرض) | قسم «و» | — |
| AR-11 | R4 | (ضمن المؤجل 13) | قسم «و» | — |
| AR-12 | R4 | مخزن قواعد RSS | قسم «و» | ✓ T-054 |
| AR-13 | R4 | استهلاك speed_limit_now + إيقاف نافذة-0 | قسم «و» | ✓ T-055 + متابعة auto-resume (R5: T-096) |
| AR-14 | R4 | yt-dlp/FFmpeg مؤجل بالاسم + أدوات/fixtures | قسم «و» | أدوات متحققة T-062؛ الثنائيات لدى المالك |
| AR-15 | R4 | playlist RPC | قسم «و» | ✓ T-056 + أزرار UI (R5: T-097) |
| AR-16/17 | R4→R5 | pipeline + zip/tar — e2e حقيقي على القرص | قسم «و» ثم R5 | ✓ T-104 (e2e حقيقي بدل «متحقق بالقراءة») |
| AR-18 | R4 | أسرار عند الراحة | قسم «و» | ✓ R5: تشفير حقيقي a72enc:v1 (T-076) |
| AR-19 | R4 | (ضمن المؤجل 13) | قسم «و» | — |
| AR-20 | R4 | afraim72:// مؤجل بالاسم + مولد .reg نقي | قسم «و» | ✓ أداة T-063؛ الاستيراد على ويندوز لدى المالك |
| AR-21 | R4 | (ضمن المؤجل 13) | قسم «و» | — |
| AR-22 | R4 | HLS حي مؤجل بالاسم + fixtures/e2e loopback | قسم «و» | ✓ T-064 (الطبقة)؛ الحي بثنائيات لدى المالك |
| AR-23 | — | updater مقسوم: JS حقيقي؛ Ed25519 مخطط D14 | RECONCILIATION-MATRIX صف 86 | جزئية |
| AR-24 | R4 | نطاقات url_list بمستدعي RPC | قسم «و» | ✓ T-059 |
| AR-25 | R4 | resolver بcredentials في موقع استدعاء فعلي | قسم «و» | ✓ T-060 |
| AR-26 | R4 | حدود المضيف عند التخطيط | قسم «و» | ✓ T-061 + pump cap (R5: T-095) |

## ح) ختم R5 — البنود 43-46 والمتابِعات وقرار md5 (هبطت كلها)

| البند | ما هبط | الدليل |
|---|---|---|
| 43: /add srt | سبتايتل sidecar قبل الجواب + رفض الحقن + cap | 4 اختبارات add_srt_* — T-100 |
| 44: /add queue:true | يهبط Paused + journal | `add_queue_true_lands_the_item_paused_with_a_journal_line` — T-101 |
| 45: /ping hidden | يعلن hidden بصدق بلا version/pid | `ping_route_announces_hidden_honestly…` — T-102 |
| 46: hideToTray حقيقية | delivered فقط لمستهلك مسمى (subscribe_named) | اختباران hide_to_tray_* — T-103 |
| متابِعات ختم «و» الخمس | AR-26 pump cap · AR-13 auto-resume · AR-15 أزرار UI · تخطي المنزّل · hash بمسارات الفشل | T-095..T-099 |
| قرار md5 (بند 8) | **يبقى crate md-5 كما هو — لا كتابة RFC 1321** | إعادة نطاق موثقة: Cargo.toml:31 + digest.rs:8 + grep 1321 = صفر — T-105 |
| اختبار السويت النهائي R5 | 707/0/2 (بعد تقاعد 22 سطرًا مكررًا من shims مزدوجة — XR-C-1/XR-D-1) | cargo test --workspace 2026-12-05 |
