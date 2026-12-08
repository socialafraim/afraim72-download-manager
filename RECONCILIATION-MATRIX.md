# RECONCILIATION-MATRIX — مصفوفة مصالحة خطي AFRAIM72 (جولة R3-REC)

> التاريخ: 2026-12-04 · الجولة: R3-REC · المُعد: مهندس المصالحة.
> **الهدف:** مصالحة قائمة المالك (42 ميزة من جولات R7/R8/R9/R10 للخط الموازي
> `WORK/pkg-v2.11-staging/13-RUST-LIVE-EXPERIMENT/`) ضد **الشجرة الحية**
> `/home/z/my-project/afraim/RUST/` (workspace 2.13.0 — crates: afraim72-core, afraim72-cli, afraim72-webui, afraim72-ui).
> **المنهج:** كل بند افتُح ملفه فعليًا بأدوات Grep/Read على الشجرة الحية — لا تخمين.
> «موجودة» = الميزة تعمل في المنتج موصولة بسطح حي. «جزئية» = سطح قائم لكنه ناقص أو غير موصول.
> «غائبة» = لا دليل كودي؛ يُشار لأقرب سطح قائم إن وجد.
> ملاحظة معمارية عامة: الشجرة الحية تجسر عبر **JSON-RPC على /rpc** (browser_api.rs) لا REST مسمّى،
> ومحركها reqwest عبر `segment_pump.rs` لا `httpdl.rs` — لذلك تُقاس «الوجود» بالقدرة والسلك لا باسم المسار.

المسارات المختصرة أسفله:
- `core/` = `/home/z/my-project/afraim/RUST/crates/afraim72-core/src/`
- `webui/` = `/home/z/my-project/afraim/RUST/crates/afraim72-webui/src/`
- `cli/` = `/home/z/my-project/afraim/RUST/crates/afraim72-cli/src/`
- `ui/` = `/home/z/my-project/afraim/RUST/crates/afraim72-ui/`
- `web/` = `/home/z/my-project/afraim/RUST/installer/bin/web/index.html`

## الجدول الكبير (42 ميزة)

| # | الميزة (حرفيًا من قائمة المالك + تفصيل PROGRESS-R7/8/9/10) | الحالة في الشجرة الحية | الدليل (file:line من /home/z/my-project/afraim/RUST/) | أولوية النقل | ملاحظة النقل (أين يُبنى لو غائبة/جزئية) |
|---|---|---|---|---|---|
| 1 | **تصنيفات متعددة المستويات + save_roots لكل فئة + هجرات الإعدادات settings migration** (R7: settings v3 — CategoryCfg/parent/save_path/auto_tmm + save_roots + هجرة v2→v3 أحادية الاتجاه) | **جزئية** | فئات مسطّحة بمجلد لكل فئة: `core/models.rs:142-151` (`Category { name, folder, extensions, site_pattern }` — بلا حقل parent) · تطبيق مجلد الفئة عند الإضافة: `core/download_engine.rs:171-177` · مطابقة بالامتداد/الموقع: `core/settings.rs:185-207` (`category_for_file`/`category_for_url`) · **لا هجرة**: التحميل يفشل-إلى-افتراضيات بلا نسخ مخطط: `core/settings.rs:136-151` — grep `schema_version/migration` = صفر نتائج في crates | **P0** | إضافة `parent: Option<String>` + `save_root` إلى `Category` في `core/models.rs`، تحقق شجرة الفئات في `core/settings.rs`/وحدة جديدة `organize.rs`، وإطار `schema_version` مع هجرة أحادية بقيمة أولًا في `AppSettings::load` (`core/settings.rs:136`) — الاستئناف بمجرى serde(default) الحالي يجعل الهجرة آمنة الردم |
| 2 | **حارس path-traversal** (R7: fail-closed بcanonicalize + رفض lexical لـ".." في الطبقة التنظيمية) | **جزئية** | حارس رفض ".." في استخراج الأرشيف: `core/safe_zip_extractor.rs:55-66` · حارس ملفات الويب: `webui/main.rs:174-178` · تنقية أسماء تقصّ خدع المسار: `core/download_names.rs:57-77` — **لا حارس canonicalize** لمسارات حفظ الفئات/العناصر (grep `canonicalize` = النتائج أعلاه فقط) | **P1** | وحدة `core/organize.rs` جديدة تُستدعى من `DownloadEngine::add` (`download_engine.rs:171`) و`move_rename` (`:578`) قبل أي join مسار |
| 3 | **ملف .a72list (تصدير/استيراد قائمة)** (R7: listio.rs — schema+version+ids فريدة — 11 حقلًا معلنة) | **جزئية** | `core/url_list.rs:80-87` (`export_txt`) · `:90-98` (`export_json`/`import_json` — url+category+referer+skip reasons) · `:15` سقف `MAX_LINKS=1000` — **لكن**: بلا حقلَي schema/version ولا ids، والوحدة **غير موصولة بأي سطح** (لا نداء خارج `core/lib.rs:57`) | **P0** | رفع سطح url_list إلى مخطط `.a72list` (schema+version+ids) داخل `core/url_list.rs` ثم ربطه بمسار RPC في `core/browser_api.rs` (`dispatch_rpc` :252) ومسار `webui/main.rs:140` |
| 4 | **tags متعددة + set_category + بحث متقدم في القائمة (نص/فئة/وسم/نطاق حجم/حالة)** (R7: engine.rs tags + set_category بسياسة ask-move + بحث AND) | **غائبة** | — — grep `tag/tags` في crates = صفر نتائج معنوية · لا set_category (الفئة تُحدد عند add فقط وتُشتق من الرابط: `core/download_engine.rs:163-170`) · البحث نص-عميل فقط: `web/index.html:1149` (`#search`) و`:3635` (فلترة searchQ في العميل) · أقرب سطح: `list()` بلا معاملات `core/download_engine.rs:738-740` | **P0** | إضافة `tags: Vec<String>` إلى `DownloadItem` (`core/models.rs:177-236`) + `set_item_tags`/`set_item_category` في `core/download_engine.rs` على غرار `set_item_meta` (`:681`)، وفلتر AND (نص/فئة/وسم/حجم/حالة) في طبقة القائمة + مسار RPC جديد في `core/browser_api.rs` |
| 5 | **مخزن قواعد RSS (auto-rules + استيراد/تصدير/استنساخ)** (R7: rssrules.rs — مخزن ذري + matching يونيكود + clone/export/import) | **جزئية** | `core/rss.rs:30-36` (`RssRule { feed_name, pattern, category, auto_start, episode_filter }`) · `:180-198` (`matching_items` مطابقة regex+فلتر حلقات) · `:204-224` (`FeedStore` دوام rss.json/feedstore.json ذري) — **لكن**: لا سطح RPC لإدارة القواعد (grep `rules` في `browser_api.rs` = صفر؛ السطح `:342-345` يعرض feeds فقط) ولا استيراد/تصدير/استنساخ | **P1** | تمديد `core/rss.rs` بدوال export/import/clone على مستوى القواعد + أسلقة `rssRulesAdd/Export/Import/Clone` في `core/browser_api.rs` (`settings_rpc` :545) مع دوام عبر `FeedStore::save` الحالي |
| 6 | **trash/undo بعد الحذف (نافذة ~5ث)** (R7: engine trash — retention 5ث + restore) | **غائبة** | — — `remove` يحذف من الstore وبالملفات مباشرة بلا سلة: `core/download_engine.rs:538-557` · grep `trash/undo` في crates = صفر نتائج | **P1** | سلة في الذاكرة داخل `DownloadEngine` (Vec بretention 5ث تُصرف في `tick` :744) + `restore` يعيد العنصر والأجزاء قبل مسح الملفات + أسلقة RPC `trashList/restore` في `core/browser_api.rs` |
| 7 | **مجلدات مراقبة watched folders** (R7: watched.rs — .a72list/.txt → استيراد ثم إعادة تسمية .imported) | **غائبة** | — — grep `watched/watch_folder` في crates = صفر نتائج · أقرب سطح: قارئ القوائم `core/url_list.rs:58-75` (استيراد نصي جاهز للاستخدام) | **P1** | وحدة `core/watched.rs` (ماسح دوري بinterval يُخزن في settings — كالنمط في `core/scheduler.rs`) تُشغَّل من حلقة `webui/main.rs:39-45` وتستدعي `url_list::import_bytes` ثم `engine.add` |
| 8 | **md5 داخلي (RFC 1321 بلا تبعية)** (R7: md5.rs clean-room — 7 ناقلات RFC + 16/16 مطابقة md5sum) | **غائبة** | — — MD5 عبر تبعية خارجية: `core/integrity.rs:4` (`use md5::Md5`) · `Cargo.toml:31` (`md-5 = "0.10"`) و`crates/afraim72-core/Cargo.toml:22` (`md-5.workspace = true`) — لا تنفيذ داخلي RFC 1321 في الشجرة | **P0** | قرار مطلوب من المالك: إما (أ) وحدة `core/md5_internal.rs` clean-room بناقلات RFC 1321 مع إبقاء crate للحساب العام، أو (ب) إعادة نطاق البند إلى «MD5 متاح عبر RustCrypto» — التوافق مع قانون «صفر تبعيات جديدة» في الخط الموازي لا يساوي قانون الشجرة الحية التي تعتمد crates أصلًا |
| 9 | **HTTP Digest auth (MD5/SHA-256 RFC 2617/7616)** (R7: إعادة محاولة واحدة + أسماء أخطاء مسمّاة) | **جزئية** | المحلل والجواب مكتملان: `core/server_digest.rs:14-55` (`parse_challenge` — realm/nonce/qop/algorithm/opaque) · `:76-115` (`respond` — MD5+SHA-256، qop=auth مع nc/cnonce، القديم no-qop) · re-export: `core/http_transport.rs:136-138` — **لكن غير موصول**: لا مستدعٍ إنتاجي لـ`respond` (لا يظهر إلا في اختبارات `server_digest.rs:140,149`)، و401 يعاد بـ**Basic فقط**: `core/http_transport.rs:195-199` | **P0** | توصيل في `core/http_transport.rs`: عند 401 بتحدٍّ Digest استدعِ `normalize_server_digest` ثم `respond` وأعد الطلب مرة واحدة (موضع `apply_item_headers` :188 و`send_get` :224)، مع تمديد `ItemRequest` (:141) بحقلَي user/password موجودة أصلًا |
| 10 | **mirrors failover للتنزيل الواحد** (R7: عند الprobe — الشبكي/5xx/408/429 فقط، 404 جواب حقيقي + DownloadReport{final_url, attempts}) | **غائبة** | — — `add` يقبل URL واحدًا بلا قائمة مرايا: `core/download_engine.rs:147-230` · `start` يجري على URL واحد: `:256-424` · grep `mirror` في crates = نتائج تورنت-mirror فقط (`browser_api.rs:434-453`) لا مرايا تنزيل | **P0** | إضافة `mirrors: Vec<String>` إلى `DownloadItem`/`NewDownload` (`core/models.rs:177`, `download_engine.rs:25`)، ولو간ك تجربة في `DownloadEngine::start` (`:256`) على مستوى الprobe و`segment_pump::pump_segment` (`segment_pump.rs:52`) مع عدّاد attempts وتسجيل final_url في العنصر |
| 11 | **HostLimiter (حدود مضيف متعلمة 429/503 → backoff لكل مضيف)** (R7/R8: saw_success + record_forbidden + record_soft_limit — نصف السقف) | **جزئية** | جدول حدود لكل مضيف **ثابت من الإعدادات**: `core/host_limits.rs:56-63` (`limit_for` — مطابقة case-insensitive + أرضية الأدنى) · `:67-117` (add/set/remove) · استهلاك محتمل في المحرك: `core/download_engine.rs:359` (`max_concurrent_per_host`) — **لا تعلم**: grep `429/503/backoff` = صفر في مسار التنزيل (backoff الوحيد jitter لـFTP: `download_engine.rs:512-517`) | **P1** | إضافة حالة تعلّم (HashMap host→{until, cap}) داخل `core/host_limits.rs` تُغذّى من أخطاء `segment_pump.rs:77-81` (429/503/403) وتُستشار في `DownloadEngine::start` قبل spawn العمال + حارس backoff في حلقة القراءة `segment_pump.rs:108-165` |
| 12 | **sidecar checksum تلقائي (.sha256/SHA256SUMS بجوار الرابط)** (R7: U.sha256 ثم SHA256SUMS بقاعدة الفراغين + هاش المستخدم يسبق) | **غائبة** | — — التحقق فقط لقيمة `expected_hash` اليدوية: `core/download_engine.rs:839-856` (mismatch → Failed) عبر `core/integrity.rs:35-58` (`verify_file`) · grep `SHA256SUMS/.sha256/sidecar` في crates = صفر نتائج | **P0** | تمديد `core/integrity.rs` بدوال sidecar (بناء `<file>.sha256` و`SHA256SUMS` بقاعدة الفراغين + قراءة هاش المستخدم أولًا) واستدعاؤها من مسار الاكتمال في `tick` (`download_engine.rs:829-859`) وقبل بدء التنزيل في `start` (`:256`) — probe مرايا الsidecar يمكن قصه من نمط `engine_probe.rs:17` |
| 13 | **loss_report (تفاصيل الفقد الجزئي: عدد/أسماء النواقص)** (R7: أرقام من الjournal + /items/loss) | **غائبة** | — — لا تقرير فقد؛ الفشل يجمل في `item.error` نصيًا (`core/download_engine.rs:860-870`) · grep `loss_report/missing-count` = صفر | **P1** | حساب من `item.seg` الحي (seg.received مقابل span لكل قطعة — البنية موجودة `core/models.rs:39-46`) دالة `loss_report(item)` في `core/engine_pure.rs` + أسلقة RPC `itemsLoss` في `core/browser_api.rs` |
| 14 | **sweep-empty-dirs (حذف المجلدات الفارغة بعد Remove files)** (R7: تصاعدية بلا جذر + confirm مطلوبة) | **غائبة** | — — grep `sweep/empty dirs` في crates = صفر نتائج · أقرب سطح: مسح الملفات عند الإزالة `core/download_engine.rs:550-555` | **P1** | دالة `sweep_empty_dirs(root)` في `core/engine_post_steps.rs` (تصاعدية بلا حذف الجذر) + أسلقة RPC `maintenanceSweep` بconfirm في `core/browser_api.rs` |
| 15 | **token-file (توكن CLI من ملف لا من تاريخ الشل)** (R7: read_token_file ب64-hex مفروضة + مصفوفة أخطاء 65/0-byte) | **جزئية** | توكن الجسر يُكتب ويُدار **في ملف**: `webui/main.rs:52-58` (`BRIDGE_TOKEN_FILE`) · `core/browser_api.rs:20-22` (ثابت الملف) · `:741-751` (`bridgeRegenerate` — كتابة 64-hex بلا صدى) — **لكن**: لا `--token-file` في CLI (لا أمر serve أصلًا: `core/cli.rs:20-26` — grep `token_file` خارج الجسر = صفر) ولا قارئ بتحقق 64-hex | **P0** | `core/cli.rs` يحتاج أمر `serve` أولًا (شوف #41) ثم `--token-file` بقارئ يفرض 64-hex ويرفض 0/65-byte بأخطاء مسمّاة؛ إعادة استخدام ثابت `BRIDGE_TOKEN_FILE` من `core/browser_api.rs:22` |
| 16 | **ترويسات checksum ناعمة (soft header-checksum)** (R8: Content-MD5 · x-goog-hash · Digest/Repr-Digest → تحذير ناعم لا فشل) | **غائبة** | — — الprobe يقرأ ترويسات الطول/النوع/المدى فقط: `core/engine_probe.rs:53-76` · grep `Content-MD5/x-goog/checksum_warning` في crates = صفر نتائج | **P1** | تمديد `ProbeResult` (`core/engine_probe.rs:6-15`) بحقول ترويسات الهاش + فحص ناعم بعد التجميع في `tick` (`download_engine.rs:829-859`) يحوّل mismatch إلى حقل warning على العنصر لا Failed |
| 17 | **stop-keep (إيقاف التيارات بلا طول مع الاحتفاظ بالبايتات)** (R8: OnStop::FinalizePartial — مسار single-stream فقط) | **جزئية** | التيار بلا طول يُبث لEOF بلا حجم مُخترع: `core/download_engine.rs:288` (`open_ended`) و`:307-309` (قطعة واحدة (0,0)) و`core/segment_pump.rs:27-28, 67-71, 94-103` (قراءة إلى u64::MAX) · الإيقاف يحفظ الأجزاء: `download_engine.rs:872-877` (`cancelled && any_failed → Paused، الأجزاء باقية`) — **لكن** لا تسمية «إنهاء-ك-مكتمل» ولا خيار صريح FinalizePartial، ولا اختبار مخصص للاحتفاظ | **P1** | إضافة `on_stop: enum {ResumeDefault, FinalizePartial}` إلى `SegmentTask` (`core/segment_pump.rs:13`) وربطها بمعامل في `add` عبر `browser_api.rs:261-290`؛ عند FinalizePartial علّم القطعة done واجمع فورًا في `tick` |
| 18 | **تعلم 403 (host learning من 403 أيضًا)** (R8: نصف السقف فقط بعد نجاح سابق saw_success) | **غائبة** | — — grep `403` في crates = معالجات الجسر (`browser_api.rs:167,183`) فقط، لا تعلم من 403 للتنزيل · أقرب سطح: الجدول الثابت `core/host_limits.rs:56-63` | **P1** | نفس موضع #11 — أضف `record_forbidden(host, saw_success)` إلى حالة التعلم الجديدة في `core/host_limits.rs` وتغذيتها من أخطاء الpump |
| 19 | **تغيير URL أثناء التنزيل mid-flight** (R8: قناة url_update تُقرأ قبل كل chunk + تحديث سجل url + /items/url بتحقق probe) | **غائبة** | — — `item.url` يُكتب عند add ولا يُغيَّر لاحقًا (grep `set_url/change_url/url_update` في crates = صفر) · أقرب سطح: `move_rename` يغيّر الاسم/المجلد فقط `core/download_engine.rs:578-647` | **P0** | صندوق بريد url داخل `LiveCounters` (`download_engine.rs:104-114`) تقرؤه `pump_segment` قبل كل قراءة (`segment_pump.rs:108`) + `request_url_change(id,new_url)` بتحقق probe (نفس الحجم أو بلا حجم) في `download_engine.rs` + أسلقة RPC `itemsUrl` |
| 20 | **سياسات التكرار (ask/resume/numbered/allow)** (R8: add_checked + AddRefusal::Duplicate + settings v5 duplicate_policy) | **غائبة** | — — `add` لا يفحص التكرار إطلاقًا (نفس URL يُقبل مرتين): `core/download_engine.rs:147-230` · أقرب سطح: dedupe داخل الاستيراد فقط `core/url_list.rs:145-147` · grep `duplicate_policy` = صفر | **P0** | `add_checked` في `core/download_engine.rs` يرفض ask ب409 مسمًى، numbered عبر لاحقة `(n)` على غرار أجزاء `.a72s{i}` (`:924-928`)، resume يعيد id الموجود؛ الإعداد في `core/settings.rs` (+ أسلقة RPC في `browser_api.rs:261`) |
| 21 | **add-batch مرقّم بسقف** (R8: batch.rs — template + from/to/step/pad + حروف + سقف 500 eager) | **جزئية** | توسيع نطاقات `[lo-hi]` بترقيم وzero-pad وتعدد نطاقات: `core/url_list.rs:168-229` (`expand_line`) · سقف 1000 مع رسالة مسمّاة: `:15` و`:198-203` — **لكن** بلا placeholder `*`/`{n}`/`{a}` ولا step صريح، والوحدة غير موصولة (لا /add-batch في `browser_api.rs`) | **P1** | جوّه توسيع في `core/url_list.rs` (إضافة placeholder+step) وربطه بأسلقة RPC `addBatch` في `core/browser_api.rs` تمر عبر `add_checked` (#20) بمعاينة count |
| 22 | **.ef2 استيراد/تصدير بإفصاح** (R8: ef2.rs — blocks بreferer/cookie/UA/filename + headers_dropped صريح + رفض برقم سطر) | **جزئية** | استيراد XML `.ef2` (url/category/referer): `core/ef2_import.rs:18-118` · النصي القديم URL=/FILE=/FOLDER= مع سلوك UTF-16 الموثق: `:1-11` — **لكن**: لا تصدير إطلاقًا (grep `export` في الملف = صفر)، لا cookie/UA/filename، لا إفصاح headers_dropped، والوحدة غير موصولة (لا نداء خارج `core/lib.rs:14`) | **P1** | إضافة `export_ef2` في `core/ef2_import.rs` (بالحقول المدعومة فقط + إفصاح ما يُسقط) وربط import/export بأسلقة RPC في `core/browser_api.rs` عبر `add_checked` مع إفصاح صريح |
| 23 | **rename أثناء/بعد التنزيل** (R8: set_name display + مسار للعرض — ولا تحريك ملفات صامت) | **جزئية** | `move_rename` كامل الوظائف (تحريك الملف النهائي والأجزاء `.a72s{i}` + تحديث store + حدث ItemMoved + أخطاء صادقة): `core/download_engine.rs:578-647` واختبار `:1080-1132` — **لكن يرفض أثناء النشاط**: `:588-590` (`pause the download before moving or renaming it`) — «أثناء التنزيل» غير مدعوم | **P0** | لتمكين «أثناء»: خزّن الاسم الجديد كـ`pending_name` على العنصر ويُطبق بعد اكتمال `assemble` (`download_engine.rs:836`) — أو حصر البند على بعد التنزيل كما هو وتوثيق ذلك |
| 24 | **on-complete hook (spawn بلا شل، متغير {path})** (R8: fire_on_complete — spawn مباشر بلا شل + placeholders {path}{name}{url}{sha256}{category} + افتراضي OFF) | **جزئية** | الإعداد موجود: `core/settings.rs:43-44` (`post_download_script` + `post_download_script_enabled`) · خط أنابيب كامل: `core/post_download_pipeline.rs:78-98` (خطوة السكربت مع `{file}`/`{folder}`) عبر `core/process_runner.rs:12-61` — **لكن**: الخط أنابيب **غير موصول** (لا مستدعٍ لـ`run` بعد الاكتمال — مسار الاكتمال يكتفي بنشر `ItemFinished`: `download_engine.rs:848-851`)، والتنفيذ عبر **`/bin/sh -c`**: `post_download_pipeline.rs:87` — عكس «بلا شل» | **P0** | استدعاء `post_download_pipeline::run` من مسار الاكتمال في `tick` (`download_engine.rs:838-859`)، واستبدال شل `/bin/sh -c` (:87) بspawn مباشر بتجزئة اقتباس عبر `process_runner::run`، وإضافة placeholders `{path}{name}{url}{sha256}{category}` |
| 25 | **/stats** (R8: عدادات session صادقة — started_unix/completed/failed/bytes + توزيع الحالات) | **غائبة** | — — لا مسار /stats ولا عدادات جلسة؛ أقرب سطح: أسلقة `state`/`list` يعيدان العناصر والسرعة اللحظية فقط: `core/browser_api.rs:253-260` | **P0** | عدادات AtomicU64 (completed/failed/bytes/started_unix) في `DownloadEngine` تُحدَّث في مسارَي الاكتمال والفشل في `tick` (`download_engine.rs:829-880`) + أسلقة RPC `stats` في `core/browser_api.rs` |
| 26 | **حارس نوع المحتوى (لا حفظ صفحة ويب — رفض بصفر بايت)** (R9: PayloadClass/classify_payload + allow_html override + صفر بايت على القرص) | **غائبة** | — — `content_type` يُقرأ للعرض فقط ولا يُحكم عليه: `core/engine_probe.rs:64-67` · مسار التنزيل يكتب أي جسم: `core/segment_pump.rs:83-152` (لا فحص نوع) · grep `WebPage/PayloadClass/allow_html` = صفر | **P0** | تصنيف payload في `core/engine_probe.rs` (html/xhtml → رفض) يُطبق في `start` قبل إنشاء أجزاء (`download_engine.rs:289-336`) بمعامل allow_html يمر عبر `NewDownload` و`browser_api.rs:266` — الرفض قبل أي كتابة يضمن «صفر بايت» |
| 27 | **صحة أسماء الملفات (22 اسم جهاز محجوز + سقف 255 بايت UTF-8)** (R9: sanitize_file_name شامل صيغة stem) | **جزئية** | `core/download_names.rs:57-78` (`sanitize` — محارف تحكم + خدع مسار + نقاط ختامية) — لكن **4 أسماء محجوزة فقط**: `:68-72` (`CON, PRN, AUX, NUL` من 22، وبلا صيغة stem مثل `CON.txt`) · **سقف 180 حرفًا** لا 255 بايت UTF-8: `:76` (`take(180)`) | **P0** | تمديد قائمة المحجوزات الـ22 مع فحص stem في `download_names.rs:68` وقياس بالبايتات UTF-8 مع حفظ الامتداد (قص الجسم لا الامتداد) في `:76` — ثم ينتفع كل السطوح (add :190-193، move_rename :594) تلقائيًا |
| 28 | **سجلات مهيكلة seq/level/topic + GET /log** (R9: Event بseq/ts/level/topic/download_id + حلقة 2000 + log_since + 400 مسمّاة) | **جزئية** | `core/app_log.rs:27-40` (`line` — seq `#00000` + stamp + level + **حلقة 2000** `:33` + دوام قرص) و`recent` `:46-49` — **لكن**: بلا حقل topic ولا download_id، ولا مسار GET /log (الجسر يخدم /rpc فقط: `browser_api.rs:176-179`؛ grep `"/log"` = صفر) | **P1** | إضافة topic/download_id اختياريين إلى `app_log::line` + دالة `log_since(since, level_min, limit)` في `core/app_log.rs` + أسلقة RPC `log` (بأخطاء bad-since/bad-level/bad-limit) في `core/browser_api.rs` |
| 29 | **حظر المصادقة (5/300→600s) + ترويسات أمان** (R9: AuthGuard + 403 banned retry_after_secs + SECURITY_HEADERS على كل جواب) | **جزئية** | المصادقة صلبة عدا الحظر: local-only `core/browser_api.rs:164-170` · token بمقارنة زمن-ثابت `:30-42, 180-185` · nonce/stamp ضد الإعادة `:44-61, 186-192` — **لكن**: لا عداد فشل/حظر 600s (الفشل يعيد 401 فقط)، ولا ترويسات أمان (الجواب يبعث CORS+Content-Type فقط: `:198-200, 215-238`) | **P1** | AuthGuard (HashMap by-peer) في `core/browser_api.rs` عند `:182` + ترويسات X-Frame-Options/X-Content-Type-Options/Referrer-Policy في `respond` (`:215`) — ملاحظة: المحرك هنا X-A72-Token لا HMAC، فالعداد يُبنى على peer+الرمز الخاطئ |
| 30 | **ترويسات لكل تنزيل + جرة كوكيز (cookie jar)** (R9: CookieJar suffix-domain+path+RFC Expires/Max-Age + دوام SecretStore + ترويسة Cookie تعلو) | **جزئية** | ترويسات لكل عنصر موجودة: referer+cookies+Basic — `core/http_transport.rs:141-150` (`ItemRequest`) و`:188-202` (`apply_item_headers`)، وتصل من add: `core/download_engine.rs:33-34, 212-213` — **لكن**: لا قائمة ترويسات مخصصة (اسم/قيمة)، ولا CookieJar إطلاقًا (grep `CookieJar/Set-Cookie/cookie_jar` في crates = صفر) | **P1** | إضافة `headers: Vec<(String,String)>` إلى `ItemRequest`/`NewDownload` مع تحقق CR/LF في `core/http_transport.rs:188`؛ جرة كوكيز وحدة جديدة `core/cookie_jar.rs` بدوام عبر `core/secret_store.rs` (موجود: DPAPI-نمط) وتُطبق في `apply_item_headers` |
| 31 | **استعلام القائمة (list query/filter)** (R9: sort/dir/limit/offset/ids بأخطاء 400 مسمّاة) | **جزئية** | المحرك/الجسر بلا معاملات: `core/download_engine.rs:738-740` (`list()` يرجع الكل) و`browser_api.rs:253` — الفلترة **عميلة فقط**: نص `web/index.html:1149` و`:3635`، ورقائق حالة `:1267-1268` | **P1** | `SearchQuery {text, category, tag, size_min/max, state, sort, dir, limit, offset, ids}` + `queue_json_filtered` في `core/download_engine.rs`/وحدة `engine_pure.rs` + أسلقة RPC `queue` بمعاملات وأخطاء bad-* في `core/browser_api.rs` — تخدم أيضًا #4 |
| 32 | **/sync (حالة تزايدية: revision + دلتا عناصر كاملة + حلقة removed بسقف 500)** (R9) | **غائبة** | — — لا revision ولا دلتا؛ أقرب سطح: `core/engine_sync.rs:8-16` (`SyncJob` — مهام إعادة تنزيل دورية لا مزامنة حالة تزايدية) · grep `sync_snapshot/sync_delta/revision` = صفر | **P1** | `revision: AtomicU64` يُbump في كل `find_mut/add/remove` (`core/store.rs:33-60`) + `item.rev` في `core/models.rs` + دلتا (عناصر متغيرة كاملة + removed بسقف 500) + أسلقة RPC `sync?rid` في `core/browser_api.rs` |
| 33 | **/inspect (بيانات ما-قبل-التنزيل بprobe reuse — قراءة-فقط)** (R9: {ok, final_url, status, size, accept_ranges, resumable, content_type, suggested_name, mirrors_tried, free_space_bytes}) | **جزئية** | أسلقة `probe` بذاكرة إعادة الاستخدام: `core/browser_api.rs:321-325` (`engine.probe` مع probe_cache `download_engine.rs:241-253`) تعيد status/length/content_type/accept_ranges/final_url/content_disposition: `core/engine_probe.rs:6-15, 77-86` — **لكن**: ليس REST /inspect، وبلا suggested_name صريح ولا free_space_bytes ولا mirrors_tried (لا مرايا أصلًا #10) | **P1** | أزلقة RPC `inspect` فوق `probe` تُكمل الحقول من `download_names::decide` (`core/download_names.rs:82`) وfree_space من #34 — والحقلان المفقودان يظهران «غائبين» بصدق حتى نقل #10/#34 |
| 34 | **حارس القرص (disk guard مساحة)** (R9: statvfs FFI مسند + فحوص mid-flight 256MB/10s → DiskFull → Paused لا Failed + hysteresis + tick خمول) | **غائبة** | — — grep `statvfs/free_space/disk_full/available_space` في crates = صفر نتائج · أقرب سطح: فشل كتابة الpump يُسجل خطأ عامًا `core/segment_pump.rs:152` | **P0** | `core/disk_guard.rs` جديد: مزود مساحة (statvfs خلف cfg(linux,pointer64) على غرار قرار الخط الموازي — أول FFI مسند في الشجرة) + فحص قبل البدء وmid-flight في `segment_pump.rs:108` حلقة القراءة + تحويل الخطأ إلى Paused بمجال "disk-full" في `tick` (`download_engine.rs:872-877`) |
| 35 | **checkpoint (استئناف عبر عمليات)** (R9: journal sync غير مشروط + tmp→sync_all→rename + قص الذيل) | **جزئية** | دوام العناصر والقطع بfsync+rename ذري وتحميل عند الإقلاع: `core/store.rs:20-27, 66-103` · تقدّم القطع يُدوَّم أثناء التنزيل (`tick` يدمج `received` في seg: `download_engine.rs:879-918`) — **لكن الاستئناف لا يتبنى البايتات**: `start` يعيد تخطيط القطع من الصفر: `download_engine.rs:314-318` بينما `SegmentState::new` يبدأ `received: 0`: `core/models.rs:44-45` → إعادة تشغيل/استئناف يبدأ من بايت 0 (الأجزاء على القرص تُعاد كتابتها `segment_pump.rs:83-90`) | **P1** | في `DownloadEngine::start` (`:301-318`): إن وجدت seg محفوظة بنفس total/ranges فلا تعِد التخطيط — استخدم `already_received = s.received` كما صُمم في `seg_plan` (`:343-352`)، وأضف اختبار SIGKILL-نمط (كعب رحلة 45%) يثبت التبنّي عبر عملية |
| 36 | **بروكسي HTTP/HTTPS لكل عنصر** (R9: settings v6 proxy_url + validate + override لكل add يلازم العنصر عبر الاستئنافات + قناع userinfo) | **جزئية** | بروكسي عام يعمل: `core/models.rs:57-70` (`ProxySettings`) · `core/http_transport.rs:95-122` (`with_settings` — التحقق والإسقاط المسمّى) و`:128-132` (`proxy_from_settings`) واختبارات `:260-309` — **لكن لا override لكل عنصر**: `DownloadItem`/`NewDownload` بلا حقل proxy (`core/models.rs:177-236`, `download_engine.rs:25-44`) والtransport يُبنى من الإعدادات فقط | **P0** | إضافة `proxy_url: Option<String>` إلى `DownloadItem`/`NewDownload` + بناء transport لكل عنصر في `start` (`download_engine.rs:272`) مع validate (رفض socks مسمًى إن أردت مطابقة القرار الموازي — reqwest الحي يدعم socks: `crates/afraim72-core/Cargo.toml:23`) + قناع user:***@host عند العرض في `browser_api.rs` |
| 37 | **POST /app/exit (خروج مهذّ: pause_all ثم خروج)** (R10: pause_all أولًا ثم مفتاح الخروج؛ حلقة main تملقح الخروج) | **جزئية** | أسلقة RPC `appExit` تنشر الحدث فقط: `core/browser_api.rs:360-363` + `core/app_events.rs:26` (`ExitRequested`) — **لكن**: لا pause_all قبل الخروج، ولا مستهلك للحدث يخرج العملية (webui يشترك شكليًا: `webui/main.rs:69`؛ grep مستهلك ExitRequested في webui/cli = صفر)، ولا مسار REST /app/exit | **P1** | في `webui/main.rs` حلقة الأحداث: عند `ExitRequested` → `pause` لكل العناصر النشطة ثم `store.save()` ثم `process::exit(0)` + أزلقة RPC تُعيد `{exiting:true}` بعد تنفيذ الإيقاف — واختياريًا REST POST مسمّى |
| 38 | **native host + wake (native-messaging 4-byte LE + JSON، probe_running منافذ 7272..=7290)** (R10: wake() — spawn منفصل + مراقبة 15s) | **جزئية** | المضيف موجود وموصول: تأطير 4-byte LE + JSON بسقف 10MiB `core/native_launch_host.rs:10-23` · حلقة المضيف (state/add/show/exit) `:36-78` · **CLI --native-host حقيقي**: `cli/main.rs:26-39` — **لكن**: لا `wake` ولا `probe_running` (فحص منافذ حية) ولا spawn-detached-serve · أقرب سطح للقفز: الربط يجرب port..port+20 عند الربط فقط: `core/browser_api.rs:77-88` | **P1** | إضافة `wake()`/`probe_running(7272..=7290, 300ms)` إلى `core/native_launch_host.rs` (TCP connect؛ 200/401/403 = حي — شكل الرفض توقيع) + spawn-detached عبر std CommandExt + أمر CLI `wake` في `core/cli.rs` |
| 39 | **install-native-host [--browser ...] (HKCU على ويندوز + NativeMessagingHosts على لينكس)** (R10: manifests + لانشر sh + allowed_origins فارغة → تحذير صادق) | **جزئية** | كاتب manifest للمتصفحات في مجلد بيانات التطبيق: `core/browser_integration.rs:14-32` (`write_host_manifest` — name/path/type stdio/allowed_origins) · جدول المتصفحات ومسارات السجل **كنصائح فقط**: `:43-50` (HKCU\...\NativeMessagingHosts، detected:false) — **لكن**: لا أمر تثبيت يكتب في السجل/مجلدات المتصفح الفعلية (grep `reg.exe/NativeMessagingHosts` كتابة = صفر) | **P1** | أمر CLI `install-native-host [--browser]` في `core/cli.rs`: لينكس يكتب manifests في مجلدات NativeMessagingHosts المعروفة + لانشر sh؛ ويندوز reg.exe عبر std::process::Command (بلا unsafe) — أعِد استخدام `write_host_manifest` و`known_browsers` |
| 40 | **install-protocol (afraim72:// protocol handler)** (R10: HKCU\Software\Classes\afraim72 + shell\open\command / .desktop + xdg-mime) | **جزئية** | محلّل البروتوكول كامل: `core/launch_host.rs:10-47` (`parse` — add?url / magnet?uri / show بأخطاء مسمّاة) واختبارات `:49-75` — **لكن**: الوحدة غير موصولة (لا نداء خارج `core/lib.rs:26`) ولا يوجد مسجِّل نظام (لا .desktop ولا reg) | **P1** | أمر CLI `install-protocol` في `core/cli.rs` (لينكس: afraim72-wake.desktop + xdg-mime default x-scheme-handler/afraim72) + نقطة إدخال تستدعي `launch_host::parse` من `cli/main.rs` (إلى جانب --mcp و--native-host الموجودين `:12, :26`) |
| 41 | **serve --tray/--hidden (tray Win32 حقيقي / headless+pidfile)** (R10: Shell_NotifyIconW + قائمة + ico مضمّنة / غير ويندوز: headless + serve.pid) | **جزئية** | أعلام إعدادات التراي: `core/settings.rs:37-38` (`minimize_to_tray/close_to_tray`) · نصوص تراي EN/AR: `core/strings.rs:26-27, 52-53` · أسلقة `hideToTray` صادقة (delivered:false): `core/browser_api.rs:350-358` · حافظة واجهة سطح بتربية tray-icon = "0.20": `ui/Cargo.toml:20` لكن **stub صادق**: `ui/src/main.rs:1-36` — **لكن**: لا أمر `serve` في CLI (`core/cli.rs:20-26` — runner تنزيل فقط)، لا tray حقيقي، لا pidfile | **P1** | أمر `serve` في `core/cli.rs` يحمّل المحرك + bridge كما في `webui/main.rs:29-59` ثم: ويندوز surface tray في `ui/` (الجسم الحقيقي يُستعاد من شجرة المالك وفق `installer/BUILD-ON-WINDOWS.md:44`)؛ غير ويندوز: headless + serve.pid + `--hidden` |
| 42 | **إكستنشن 2.6.0 (btnWake/btnExitApp/overlay فيديو a72_overlay.js)** (R10: Connector 2.6.0 — popup wake/exit + overlay شارات فوق الفيديو + isTrusted) | **غائبة** | — — grep `a72_overlay/btnWake/btnExitApp` في الشجرة كلها = صفر نتائج · أقرب سطح: Connector **2.5** موثق في واجهة الويب: `web/index.html:3019` + manifests المضيف: `core/browser_integration.rs:14-32` | **P1** | مجلد MV3 جديد (على غرار 12-EXTENSION-MV3 الموازي): `background.js` بNATIVE_HOST wake + `Bridge.exitApp` (POST/أسلقة appExit) + `a72_overlay.js/.css` content_scripts — تُربط بمضيف #38 وأسلقة appExit #37 |

## خلاصة العدّ (من الـ42)

| الحالة | العدد | البنود |
|---|---|---|
| **موجودة (كاملة)** | **0** | — |
| **جزئية** | **25** | 1، 2، 3، 5، 9، 11، 15، 17، 21، 22، 23، 24، 27، 28، 29، 30، 31، 33، 35، 36، 37، 38، 39، 40، 41 |
| **غائبة** | **17** | 4، 6، 7، 8، 10، 12، 13، 14، 16، 18، 19، 20، 25، 26، 32، 34، 42 |

- تفصيل حسب الجولة: R7 (1-15): جزئية 7 · غائبة 8 — R8 (16-25): جزئية 5 · غائبة 5 — R9 (26-36): جزئية 8 · غائبة 3 — R10 (37-42): جزئية 5 · غائبة 1.
- قانون «لا يلزم»: لا ينطبق على أي بند — لا ميزة واحدة من الـ42 موجودة كاملةً في الشجرة الحية، فالكل يحمل P0 أو P1.
- ملاحظة صدق: كثير من «الجزئية» هي **قدرات مكتملة الكود لكن غير موصولة** بأي سطح حي (url_list، ef2_import، launch_host، post_download_pipeline، server_digest::respond) — نقلك لها أرخص من نقلها من الصفر، لكنها لا تُعد «موجودة» قبل سلكها.

## قائمة الغائبة P0 تحديدًا (تُنفَّذ لاحقًا بقرار المالك)

| # | الميزة الغائبة | ملاحظة |
|---|---|---|
| 4 | tags متعددة + set_category + بحث متقدم | البنية `DownloadItem` جاهزة لإضافة tags؛ البحث يخدم أيضًا البند 31 |
| 8 | md5 داخلي (RFC 1321 بلا تبعية) | يحتاج قرارًا أولًا: الشجرة الحية تعتمد crate `md-5` (قانون تبعيات مختلف عن الخط الموازي) |
| 10 | mirrors failover للتنزيل الواحد | يحتاج حقل mirrors + لوغانك في start/pump |
| 12 | sidecar checksum تلقائي (.sha256/SHA256SUMS) | يُبنى فوق integrity.rs ويوصل بمسار الاكتمال |
| 19 | تغيير URL أثناء التنزيل mid-flight | صندوق بريد url داخل LiveCounters + probe تحقق |
| 20 | سياسات التكرار (ask/resume/numbered/allow) | add_checked + AddRefusal فوق add الحالي |
| 25 | /stats | عدادات session في المحرك + أسلقة RPC |
| 26 | حارس نوع المحتوى (رفض صفحة الويب بصفر بايت) | التصنيف من probe قبل إنشاء الأجزاء |
| 34 | حارس القرص (disk guard) | statvfs خلف cfg + Paused "disk-full" لا Failed |

والجزئية P0 (تحتاج توصيلًا/إكمالًا لا بناءً من الصفر): 1 (فئات هرمية+هجرة)، 3 (.a72list schema+سلك)، 9 (توصيل Digest على 401)، 15 (token-file في CLI serve)، 23 (rename أثناء التنزيل)، 24 (توصيل on-complete بلا شل)، 27 (22 محجوزة + 255 بايت)، 36 (بروكسي لكل عنصر).

## خطة النقل (P0 ثم P1 — بثلاثيات تنفيذ)

> قاعدة الترتيب: ثلاثية = وحدة قلب + سطح جسر + اختبار سلك. كل ثلاثية تُغلق ببوابة fmt/clippy/test قبل التالية.
> البنود «غير الموصولة الجاهزة» تُنفَّذ قبل البناء الجديد (أرخص وأسرع أثرًا).

**P0 — ثلاثيات (الترتيب المقترح):**
1. **T1 نزاهة وتوقيع الهاش:** (8) md5 داخلي/قرار التبعية → (9) توصيل Digest auth على 401 في http_transport → (12) sidecar checksum تلقائي + وصل مسار الاكتمال.
2. **T2 الطبقة التنظيمية:** (1) فئات هرمية + save_roots + إطار هجرة settings → (27) صحة الأسماء 22 محجوزة + 255 بايت UTF-8 → (23) rename أثناء التنزيل (pending_name بعد الassemble).
3. **T3 طبقة القائمة:** (4) tags + set_category + بحث متقدم → (3) .a72list schema/version + ربط السطح → (20) سياسات التكرار add_checked/409.
4. **T4 طبقة الشبكة لكل عنصر:** (10) mirrors failover في start/pump → (19) تغيير URL mid-flight (قناة + probe تحقق) → (36) بروكسي لكل عنصر (validate + قناع).
5. **T5 حماية وما بعد التنزيل:** (26) حارس نوع المحتوى بصفر بايت → (34) حارس القرص statvfs → (24) توصيل on-complete بspawn بلا شل + placeholders.
6. **T6 سطح الجسر والأمان:** (15) CLI serve + --token-file 64-hex → (25) /stats عدادات صادقة → (30) ترويسات مخصصة لكل تنزيل + جرة كوكيز بدوام SecretStore *(P1 مكمّلة للثلاثية)*.

**P1 — ثلاثيات:**
7. **T7:** (28) سجلات topic + log_since + GET /log → (29) AuthGuard 5/300→600 + ترويسات أمان → (37) /app/exit مهذّ (pause_all ثم خروج حقيقي في webui).
8. **T8:** (31) استعلام قائمة محركي sort/dir/limit/offset/ids → (33) /inspect مكتمل الحقول الصادقة → (32) /sync تزايدي بrevision ودلتا.
9. **T9:** (35) checkpoint تبنّي received عبر العمليات + اختبار SIGKILL → (11) HostLimiter تعلم 429/503 + backoff → (18) تعلم 403 بعد نجاح سابق.
10. **T10:** (17) stop-keep صريح OnStop::FinalizePartial → (16) ترويسات checksum ناعمة (Content-MD5/x-goog) → (22) .ef2 تصدير + إفصاح headers_dropped.
11. **T11:** (21) توصيل add-batch بسقف وplaceholder → (5) مخزن قواعد RSS كامل (سطح + استيراد/تصدير/استنساخ) → (2) حارس path-traversal fail-closed لمسارات الحفظ.
12. **T12:** (6) trash/undo بنافذة 5ث → (13) loss_report من item.seg → (14) sweep-empty-dirs بconfirm.
13. **T13:** (7) watched folders ماسح دوري → (38) wake + probe_running + spawn-detached → (39) install-native-host حقيقي (سجل/مجلدات).
14. **T14:** (40) install-protocol تسجيل النظام → (41) serve --tray/--hidden + pidfile → (42) إكستنشن 2.6.0 (btnWake/btnExitApp/a72_overlay).

## ملاحظات معمارية للنقل (اختلاف الخطّين — تُقرأ قبل أي ثلاثية)

1. **سطح الجسر مختلف:** الخط الموازي REST مسمّى بتوقيع HMAC v1/v2 (nonce + clock-skew)؛ الشجرة الحية **JSON-RPC واحد على /rpc** بـX-A72-Token + nonce + stamp + مقارنة زمن-ثابت + local-only (`core/browser_api.rs:160-196`). البنود المسماة /stats و/sync و/inspect و/log و/app/exit تُبنى **أسلقة RPC** أو طبقة REST جديدة — لا تخلط بين النمطين.
2. **المحرك مختلف بنيويًا:** الموازي httpdl.rs (staging journal واحد، checkpoint ثابت sync→persist، حارس Content-Range)؛ الحي reqwest + عمال قطع (`segment_pump.rs`) + تجميع (`assemble.rs`) + دوام عنصر (`store.rs`). ميزات المحرك (10، 19، 34، 35، 11) تُنقل **منطقًا لا حرفيًا** إلى مواضع الحي: start/pump/tick.
3. **الاستئناف نصف متصل في الحي:** seg.received يُدوَّم فعليًا لكن start يعيد التخطيط بreceived:0 (#35) — نقل checkpoint الموازي هنا يعني **إصلاح إعادة التخطيط** لا إضافة journal جديد.
4. **الإعدادات بلا مخطط في الحي:** لا SCHEMA_VERSION ولا هجرات (serde defaults فقط) — بند 1 يتطلب إدخال إطار الهجرة أولًا، وإلا ف كل بند يضيف حقلًا سيكرر القرار لاحقًا.
5. **قانون التبعيات مختلف:** الموازي «صفر تبعيات» (md5/statvfs/socks يدويًا أو مرفوضًا)؛ الحي يعتمد RustCrypto وreqwest-with-socks بفخر (`Cargo.toml:19-31`). بنود 8 و36 و34 تحتاج **قرار مالك** عن أي قانون يُعتمد في الشجرة الحية قبل التنفيذ.
6. **وحدات الحي الجاهزة-غير-الموصولة فرصة:** url_list.rs، ef2_import.rs، launch_host.rs، post_download_pipeline.rs، server_digest.rs — أكوادها مختبرة لكنها لا تصل أي مستخدم؛ توصيلها (3، 22، 40، 24، 9) أرخص من أي بناء جديد ويُفضَّل دمجها في الثلاثيات أعلاه مبكرًا.
7. **الحتة الحية التي لا مقابل لها في الموازي — انتبه للتصادم:** ftp_client.rs، حزمة التورنت (torrent_*: 5 ملفات)، hls_job.rs، safe_zip/safe_archive extractors، mcp_server.rs، language_packs.rs، power_guard.rs، crash_reports.rs — أي نقل يجب ألا يمس عقودها.
8. **الإكستنشن:** الموازي شحن 12-EXTENSION-MV3 2.6.0 جاهزًا؛ الحي يخدم UI-كيت ويب (Connector 2.5 في `web/index.html:3019`) وmanifests مضيف فقط — بند 42 يعني إدخال شجرة MV3 كاملة إلى هذا الخط، وهو أكبر بند سطحًا في P1.

---

## بعد نقل R3 (ختم 2026-12-05 — يحدّث حالات الجدول الكبير أعلاه؛ الحالة القديمة تبقى سجلًا تاريخيًا لا يُحذف)

> أُضيف بواسطة ختم R3-DOCS بعد أن تحقق R3-CYCLES (ROUND-CYCLES-R3 صف 8/10) أن النقل بنّأ بنودًا ظلّت مصنفة «غائبة/جزئية» أعلاه — هذه القسمة تُحدّث الحالة **بدليل file حقيقي متحقق بgrep عند الختم**، والجدول الأصلي يبقى كما هو كتاريخ قبل النقل. الحالة بعد R3 = «منقولة» = وحدة قلب + سطح جسر + اختبار سلك (كل الثلاثي موجود واخضر بالسويت 343/0/3 على 2026-12-05).

### البنود المنقولة فعليًا في R3 (22 بندًا — كل بند بدليل متحقق)

| # | الميزة | الحالة قبل R3 (الجدول الأصلي — سجل تاريخي) | الحالة بعد نقل R3 | الدليل (file:line من /home/z/my-project/afraim/RUST/) |
|---|---|---|---|---|
| 1 | تصنيفات متعددة المستويات + save_roots + هجرة الإعدادات | جزئية | **منقولة** (هجرة v1→v2 أحادية) | `settings.rs:85` (SETTINGS_SCHEMA_VERSION=2) · `:184` (migrate) · `:259` (category_save_root) · سلسلة الهجرة v1→v2 موثقة في الوحدة · اختبارات :415/:429 |
| 3 | ملف .a72list (تصدير/استيراد) | جزئية | **منقولة** (ربط كامل بالسلك) | `browser_api.rs:364-366` (r3_rpc dispatch) · `:880-898` (a72listExport عبر url_list::export_json / a72listImport عبر url_list::import_txt) — مرآة webui :322-330 |
| 4 | tags متعددة + set_category + بحث متقدم | غائبة | **منقولة** | `models.rs:243` (tags) · `download_engine.rs:1197` (set_item_tags) · `:1225` (set_item_category) · `:1278` (search_items) · `:86` (ListQuery) · RPCs itemSetTags/itemSetCategory/listSearch (`browser_api.rs:833-849`) |
| 9 | HTTP Digest auth (MD5/SHA-256 RFC 2617/7616) + Basic | جزئية | **منقولة** (موصلة على 401) | `digest.rs` جديد (:1 — RFC 2617/7616، متجهات RFC :182/:199) · wiring في المحرك `download_engine.rs:444-500` (challenge → respond مرة واحدة + Basic fallback :469 + رفض صادق بلا بيانات اعتماد :452) · pre-built header في `segment_pump.rs` (R7 line: Digest auth) |
| 10 | mirrors failover للتنزيل الواحد | غائبة | **منقولة** | `models.rs:247` (mirrors) · `download_engine.rs:397-399` (الprobe يجرب الأساسي ثم المرايا بالترتيب) · حلقة العمال (R7 line: mirrors failover — the worker tries the primary URL…) · معامل mirrors في add (`browser_api.rs:289-293`) |
| 12 | sidecar checksum تلقائي (.sha256/SHA256SUMS) | غائبة | **منقولة** | `download_engine.rs:1371` (sidecar_checksum) · التبنّي عند الإضافة :293 · اختبار :2327 (`a_sidecar_checksum_next_to_the_link_is_adopted_automatically`) |
| 14 | sweep-empty-dirs (حذف المجلدات الفارغة بعد Remove files) | غائبة | **منقولة** | `download_engine.rs:967` (R7 line: sweep-empty-dirs — walk up from the item folder…) · اختبار :2583 (`removing_with_files_sweeps_the_empty_folders_it_left_behind`) |
| 15 | token-file | جزئية | **منقولة** (على سطح webui الحي) | `afraim72-webui/src/main.rs:56` (AFRAIM72_BRIDGE_TOKEN_FILE — توكن مثبت من ملف بدل السجل) — ملاحظة صادقة: أمر `serve` في CLI لم يُنقل (بند 41 باقٍ) |
| 16 | ترويسات checksum ناعمة | غائبة | **منقولة** | `engine_probe.rs:124/:142` (header_checksum — RFC 3230 Digest/x-goog/x-checksum) · تبنٍّ في start (`download_engine.rs` — R8 line: soft header checksum: adopt the server's advertised…) · اختبار engine_probe.rs:282 |
| 17 | stop-keep (إيقاف بلا طول مع الاحتفاظ بالبايتات) — أُغلق معه MAJOR-3 من X-FTP (عامل FTP يراعي pause/cancel) | جزئية | **منقولة** | `download_engine.rs:929` («ftp worker cancelled … (stop-keep)» — cancel → Paused مع الاحتفاظ بالبايتات) |
| 19 | تغيير URL أثناء التنزيل mid-flight | غائبة | **منقولة** | `download_engine.rs:1173` (set_item_url) · RPC itemSetUrl (`browser_api.rs:833+`) · تعليق الوحدة: R8 line: URL change mid-flight |
| 20 | سياسات التكرار (ask/resume/numbered/allow) | غائبة | **منقولة** (إلزام في add) | `models.rs:259` (DuplicatePolicy) · `download_engine.rs:221-239` (ask يرفض برسالة مسمّاة + resume يعيد الموجود + numbered عبر لاحقة (n)) · الإعداد في settings (R8 line: duplicate policies) · معامل dupPolicy في add |
| 22 | .ef2 استيراد/تصدير | جزئية | **منقولة** | r3_rpc ef2Export/ef2Import (`browser_api.rs:899+`) · `ef2_import::entries_from_text` صارت pub · التصدير بالشكل القديم URL=/FILE=/FOLDER= |
| 24 | on-complete hook (spawn بلا شل + {path}) | جزئية | **منقولة** | `post_download_pipeline.rs:79-107` (split_command — تجزئة اقتباس بلا /bin/sh -c) · استبدال {file}/{path} :87 · wiring في مسار الإكمال (tick) · اختبار :188 (`split_command_keeps_quoted_arguments_together`) |
| 25 | /stats | غائبة | **منقولة** | `download_engine.rs:1336` (session_stats — عدادات جلسة صادقة) · RPC statsGet (`browser_api.rs:823`) |
| 26 | حارس نوع المحتوى (رفض صفحة ويب بصفر بايت) | غائبة | **منقولة** | `download_engine.rs:538-540` (رفض text/html + application/xhtml قبل أي كتابة) · اختبار :2127 (`the_content_type_guard_refuses_to_save_a_web_page_with_zero_bytes`) |
| 27 | صحة الأسماء (22 محجوزة + سقف 255 بايت UTF-8) | جزئية | **منقولة** | `download_names.rs:61` (القائمة الـ22) · `:67` (MAX_NAME_BYTES=255 بالبايتات) · اختبارات :151/:158 (`all_22_reserved_device_names_are_refused_with_or_without_extension`) /:174 (`the_name_cap_is_255_utf8_bytes_not_chars`) |
| 31 | استعلام القائمة (list query/filter) | جزئية | **منقولة** (محركيًا) | `download_engine.rs:1278` (search_items) + `:86` (ListQuery — text/category/tag/state/minSize/maxSize) · RPC listSearch (`browser_api.rs:827-831`) |
| 34 | حارس القرص (statvfs) | غائبة | **منقولة** | `disk_guard.rs` جديد (:1 — أول FFI مسند statvfs + min_free_mb؛ min_free_mb==0 يعطّله) · فحص قبل البدء (`download_engine.rs` — R9 line: disk guard: planned bytes plus the configured floor) |
| 35 | checkpoint (استئناف عبر العمليات) | جزئية | **منقولة** | `download_engine.rs:613-624` (keep_plan — خط مخطط محفوظ ببايتات محمولة بدل إعادة التخطيط من الصفر) — red/green بايت-ببايت |
| 36 | بروكسي لكل عنصر | جزئية | **منقولة** | `models.rs` proxy (:489 R9 line: per-item proxy) · `segment_pump.rs` (R9 line: per-item proxy: overrides the engine's global proxy) · probe/pump يمررانه · RPC itemProxySet (`browser_api.rs:833+`) |
| 38 | native host + wake (probe_running/spawn-detached) | جزئية | **منقولة** (بند P1 من R10 نُفذ في R3) | `native_launch_host.rs:16` (probe_running) · `:41` (spawn_detached_serve) · `:71` (wake_now) · `:166` ({"type":"wake"} في host_main) · `cli.rs:78-86` (أفعال CLI wake) — الجلسة الحية: WAKE-LIVE-R3 + evidence-r3/wake-01..08 (spawned pid 32546/32581) |

### خلاصة العدّ بعد نقل R3 (من الـ42)

| الحالة | العدد | البنود |
|---|---|---|
| **منقولة في R3** (مكتملة بالسلك والاختبار) | **22** | 1، 3، 4، 9، 10، 12، 14، 15، 16، 17، 19، 20، 22، 24، 25، 26، 27، 31، 34، 35، 36، 38 |
| **جزئية (بقيت)** | **13** | 2، 5، 11، 21، 23، 28، 29، 30، 33، 37، 39، 40، 41 |
| **غائبة (بقيت)** | **7** | 6، 7، 8، 13، 18، 32، 42 |

- التحقق الحسابي: 22 + 13 + 7 = **42** ✓ — والحالة قبل R3 (0/25/17) تبقى أعلاه سجلًا تاريخيًا حرفيًا.
- **ملاحظة صدق على بند 38**: منقول في R3 رغم أولويته P1 — لأن الجلسة الحية أثبتت أنه أكبر ثغرة سلوكية للمالك («إطلاق التطبيق وهو مغلق»)، فنُفذ واستُوفى حيًا كاملًا (2026-12-05).

### البنود التي لم تُنقل (التزام الجولة القادمة — بأسمائها وبديلها المسمى كما في الجدول الأصلي أعلاه)

مخزن قواعد RSS (5 — أسلقة rssRulesAdd/Export/Import/Clone في settings_rpc) · trash/undo (6 — سلة 5ث داخل DownloadEngine + restore) · مجلدات مراقبة (7 — وحدة watched.rs ماسح دوري) · تعلم 403 (18 — record_forbidden في حالة التعلم الجديدة) · HostLimiter المتعلم الكامل (11 — حالة تعلم host→{until,cap} تُغذى من أخطاء pump) · loss_report (13 — من item.seg في engine_pure) · add-batch placeholder/step (21) · md5 داخلي (8 — يحتاج قرار مالك عن قانون التبعيات) · حارس path-traversal canonicalize (2 — وحدة organize.rs) · rename أثناء التنزيل (23 — pending_name بعد assemble) · سجلات مهيكلة + GET /log (28) · AuthGuard + ترويسات أمان (29) · جرة كوكيز (30 — cookie_jar.rs بدوام SecretStore) · /sync (32) · /inspect مكتمل الحقول (33) · POST /app/exit بمحرك فعلي (37 — الموجود appExit يبث حدثًا فقط؛ البديل: pause_all ثم خروج حقيقي في حلقة webui) · install-native-host (39) · install-protocol (40) · serve --tray/--hidden (41) · إكستنشن 2.6.0 (42 — btnWake/btnExitApp/a72_overlay). ومن خارج المصفوفة (بنود خط الموازي المسجلة): تخطي عناصر بلاي-ليست المنزّلة · hash بمسارات الفشل.

---

## «بعد نقل R4» — صفوف الجولة (2026-12-05): المؤجل الـ13 + الشبكة + الصلابة (أمر المالك: البند 2 — صف لكل ميزة)

> المسارات: `core/` = RUST/crates/afraim72-core/src · `mgr/` = RUST/crates/afraim72-core/src/torrent_manager.rs. كل صف متحقق به اختبار حقيقي (اسمه في TEST-MATRIX T-041..T-062) ومراجعة ثلاثية. **إقرار صريح بأمر المالك:** ملفات خط R10 — `nativehost.rs` و`tray_win.rs` و`GATE-R10.log` — **غير موجودة في شجرتي** (نسختي من خط R7–R10 تتوقف عند بوابة 355/R9)؛ حزمة R10 النهائية (sha256 0ff666d0…) هي مرجع المالك ولن تُدمج حتى ترفعها (بلا تزوير مسارات).

| # | الميزة (R7–R10 / قرار AR) | الحالة بعد R4 | الدليل (ملف:سطر أو اختبار) |
|---|---|---|---|
| 1 | توقيع HMAC-SHA256 للجسر (S-07) | **موجودة (اختيارية متوافقة)** | core/bridge_signing.rs:36-187 (sign/verify/compat/NonceCache) · browser_api.rs:194-227 (الفرع) · :166 (CORS) · hmac_signed_request_is_accepted_by_the_bridge |
| 2 | مخزن أسرار فعلي (DPAPI/fallback) | **موجودة** | core/store.rs:23-53 (protect_items/unprotect_items عند الحفظ/التحميل) · core/secret_store.rs:148-176 (escape العلامة) · settings.rs:168-198 (site_logins) |
| 3 | resolver بموقع استدعاء فعلي | **موجودة** | core/download_engine.rs:530 (resolve في start) · core/credential_resolver.rs:37-47 (percent-decode) · :167-290 (netrc صادق) |
| 4 | host limits (cap المضيف) | **موجودة (عند التخطيط)** | core/segment_planner.rs:37-48 (planned_count_with_host_limit) · download_engine.rs:648-657 (الاستهلاك) · :789-801 (التعليق الصادق) |
| 5 | استهلاك speed_limit_now + إيقاف نافذة-0 | **موجودة** | download_engine.rs:156-175 (effective_speed_kbps) · :210-227 (scheduler_pause_active) · :843-877 (gate على السلك) |
| 6 | مخزن قواعد RSS كامل + RPCs | **موجودة** | core/rss_rules.rs (store+match+rpc) · browser_api.rs:403-408 (rssRules×6) · rss_refresh ruleMatches :1039-1095 |
| 7 | نطاقات url_list بمستدعٍ RPC | **موجودة** | core/url_list.rs:83-106 (import عبر expand) · :283-288 (checked span) · :328-336 (رفض nested) |
| 8 | playlist RPC | **موجودة** | core/playlist_job.rs:246-426 (playlist_rpc) · browser_api.rs:409-417 (الأسلحة) + webui mirror main.rs:338-342 |
| 9 | pipeline + zip/tar قابلان للوصول | **موجودة (متحقق)** | post_download_pipeline.rs:28-39 (is_archive→extractors) · download_engine.rs:1760/1834 (الاستدعاء) |
| 10 | سموم mutex في التورنت (49→51) | **موجودة** | mgr/torrent_manager.rs:198-203 (lock_ok) · 51 موقعًا · poisoned_mutex_still_operational_after_panic (:1710+) |
| 11 | DHT lookup متقارب (BEP 5 تكراري) | **موجودة + حية** | core/torrent_dht.rs:782+ (lookup_peers_iterative K=8/α=3) · حيًا: converged=true peers=288 nodes=21 rounds=7 |
| 12 | PeX (BEP 11) | **موجودة (وحدة كاملة)** | core/torrent_pex.rs (parse/encode/collector+cap 5000) · torrent_wire.rs:24-172 (الترويسة الممتدة والنافذة) — دمجها في مدير الجوادات: ملاحظة دمج موثقة (لا مستدعٍ إنتاجي بعد — بصدق) |
| 13 | UDP tracker (BEP 15) | **موجودة + حية + مدمجة في المدير** | core/torrent_udp_tracker.rs (connect/announce/backoff) · mgr: announce_full_udp :198-249 (udp:// لم يعد builder error) · حيًا: seeders=306 peers=200 · status=announced |
| 14 | توافق عميل حقيقي (سلك الأقران) | **مثبتة** | سرب loopback مع libtorrent 2.1.3 حقيقي: Completed 4/4 قطع 65536B — SHA-256 للحِمولة مطابق |
| 15 | تنقية تسريبات الجسر | **موجودة** | browser_api.rs:283-299 (sanitized_items) · list/state :316/:320 · listSearch :912 · settingsWrite :1369 (sanitized_settings) + 3 اختبارات |
| 16 | سحب الأنابيب (>64KB) في yt-dlp/process_runner | **موجودة** | core/process_runner.rs:110-125 (قارئات متزامنة + cap 16MiB + truncated) · yt_dlp.rs:154-264 (stderr drain) |
| 17 | nativehost.rs / tray_win.rs / GATE-R10.log | **غير موجودة في شجرتي — إقرار صريح** | خطي يتوقف عند بوابة 355/R9؛ الحزمة النهائية R10 لدى المالك هي المرجع |
| 18 | wake من متصفح حقيقي / ويندوز | **غير مُتحقق (بصدق وفق أمر المالك)** | متحقق على مستوى المضيف Linux فقط — خلية المقارنة صُححت نصيًا |

---

# قسم R5 (2026-12-05) — البنود الـ18 + 43-46 + المتابِعات: كلها «منقولة» الآن — تحديث لكل صف بعد هبوطه (أمر المالك 4)

> كل صف أدناه حدث حالته من «مؤجلة بالاسم» أو «جزئية» إلى **«منقولة (R5)»** بدليل اختبار مسمى من السويت الأخضر 707/0/2. خريطة الترقيم الجديدة في TEST-MATRIX: صفوف R4 = T-053..T-074 (كانت T-041..T-062)، صفوف R5 = T-075..T-105.

| # المصفوفة | البند | الحالة الجديدة | الدليل (اختبار / ملف:سطر) |
|---|---|---|---|
| 2 | حارس path-traversal canonicalize fail-closed | **منقولة (R5)** | `a_crafted_item_folder_outside_the_root_is_refused_not_written` (D1 حرس tick بجذر المحرك download_engine.rs:2404-2418) + safe_join في torrent_files — T-094 |
| 6 | trash/undo | **منقولة (R5)** | trash.rs كامل + 11 اختبارًا + RPCs trashList/Undo/Purge — T-077 |
| 7 | مجلدات مراقبة | **منقولة (R5)** | watched.rs 11 اختبارًا + ماسح حي في serve (بعد ربط الجسر، يقرأ watched.json كل دورة، إيقاف ب250ms slices — سجل الإطلاق الحي) — T-078 |
| 8 | md5 داخلي | **مُقفلة بقرار المالك** | يبقى crate md-5 كما هو؛ لا كتابة RFC 1321 (grep = صفر) — T-105 |
| 11 | HostLimiter المتعلم (429/503/backoff) | **منقولة (R5)** | host_limits.rs 17 اختبارًا + pump cap — T-079/T-095 |
| 13 | loss_report | **منقولة (R5)** | `a_loss_report_names_the_exact_missing_byte_windows…` + lossReport RPC — T-080 |
| 18 | تعلم 403 | **منقولة (R5)** | `a_403_host_is_learned_and_the_block_names_learned_403` — T-081 |
| 21 | add-batch placeholder */{n}/{a} + step | **منقولة (R5)** | expand_batch (11) + صدى step/from/to/pad في الرد — T-082 |
| 23 | rename أثناء التنزيل (pending_name) | **منقولة (R5)** | 4 اختبارات pending_name_* — T-083 |
| 28 | سجلات topic + GET /log | **منقولة (R5)** | structured_log.rs (seq/level/topic + ring 2000 + تنقية أسرار) + GET /log محمي — T-084 |
| 29 | AuthGuard (5/300→600s) + ترويسات أمان | **منقولة (R5)** | `auth_guard_locks_out_after_five_failures_for_six_hundred_seconds` + ترويسات على كل رد — T-085 |
| 30 | جرة كوكيز | **منقولة (R5)** | cookie_jar.rs (RFC 6265 + إخلاد + persistence مشفرة عبر SecretStore) — T-086 |
| 32 | /sync تزايدي | **منقولة (R5)** | revision + دلتا + removed ring 500 — T-087 |
| 33 | /inspect مكتمل الحقول | **منقولة (R5)** | كل الحقول بأصفار صادقة — T-088 |
| 37 | /app/exit بمحرك فعلي | **منقولة (R5)** | pause_all → حفظ → إزالة pidfile → خروج 0 (اختباران + حي) — T-089 |
| 39 | install-native-host | **منقولة (R5)** | manifests + launcher Linux + تقرير JSON — T-090 |
| 40 | install-protocol | **منقولة (R5)** | .desktop + xdg-mime + regfile يرفض التحكم — T-091 |
| 41 | serve --tray/--hidden + pidfile | **منقولة (R5)** | pidfile بعد الربط + رفض serve مزدوج + استبدال stale + --tray صادق (بلا Shell_NotifyIconW مُختلق) — T-092 |
| 42 | إكستنشن 2.6.0 كاملة | **منقولة (R5)** | manifest 2.6.0 للمتصفحين + btnWake/btnExitApp + a72_overlay (shadow مغلق + isTrusted ×3) — 76 فحصًا ساكنًا PASS + 4 اختبارات — T-093 |
| 43 | /add srt (سبتايتل sidecar قبل الجواب) | **منقولة (R5 — بند جديد)** | 4 اختبارات add_srt_* — T-100 |
| 44 | /add queue:true (هبط paused) | **منقولة (R5 — بند جديد)** | `add_queue_true_lands_the_item_paused_with_a_journal_line` — T-101 |
| 45 | /ping حقل hidden | **منقولة (R5 — بند جديد)** | `ping_route_announces_hidden_honestly…` — T-102 |
| 46 | hideToTray حقيقية | **منقولة (R5 — بند جديد؛ كانت delivered:false = جزئية)** | subscribe_named + delivered لمستهلك مسمى فقط — T-103 |
| تورنت | **تنزيل متعدد الملفات (فجوة Sintel من R4)** | **منقولة (R5)** | torrent_files.rs (safe_join/flush/read_piece + قطع ممتدة) + set_files_priority + سرب libtorrent متعدد الملفات (SHA-256 MATCH ×2) + recheck بعد الحذف — T-075 |
| أسرار | AR-18 الحقيقي (ليس علامة) | **منقولة (R5)** | a72enc:v1 = AES-256-CBC + HMAC encrypt-then-MAC + مفتاح 0600 machine-bound + رفض نقل المتجر لجهاز آخر — T-076 |
| متابِعات «و» الخمس | AR-26 pump cap · AR-13 auto-resume · AR-15 أزرار UI · تخطي المنزّل · hash بمسارات الفشل | **منقولة (R5)** | T-095..T-099 |
| e2e | AR-16/17 «متحقق بالقراءة» → اختبار e2e فعلي | **منقولة (R5)** | `e2e_on_complete_pipeline_extracts_a_real_zip_after_download` + tar + النفي — T-104 |

**البنود المؤجلة المتبقية بالاسم (بعد R5):** AR-14 (ثنائيتا yt-dlp/FFmpeg — الأدوات/fixtures متحققة) · AR-20 (استيراد .reg على ويندوز — المولد متحقق) · AR-22 (HLS حي — الطبقة/e2e متحققة) · sequential D13 · md5-لا-إعادة-كتابة مُقفل بقرارك. الجديد المؤجل بصدق من تدقيق المقارنة: sort/ترقيم الاستعلام (29) · history (33) · linkFilter (48) · إشعارات المتصفح (53) · صوت فقط (63) · thumbnails (68) · اختصارات (76) · إتاحة (77) · إشعارات سطح المكتب (80) · نسخ احتياطي (85) — كلها مقترحات مسماة S-19..S-23.


---

## R6 — تحديث الصفوف بعد جولة الإقفال التوثيقي (2026-12-05 · workspace 2.17.0)

| الصف/البند | التحديث | الدليل |
|---|---|---|
| 73 (تراي مكتبي) | «stub صادق» → **تراي حقيقي**: Shell_NotifyIconW + قائمة إظهار/إخفاء/خروج خلف `cfg(windows)` في serve؛ fallback غير ويندوز بقي صادقًا بلا تغيير | `tray_win.rs` + T-106 + خلية المقارنة 73 |
| GATE-R10.log (بند مالك R6-1) | **أُغلق بالغياب المسجل نهائيًا** — صفر ملفات في البيئة كاملة، لا مجلد verification/ في الأرشيف، لا ملف مُختلق | evidence/gate-r10-absence.md |
| خلاصة الفجوات (أمر R6-2) | أعيد بناؤها **متداخلة-صفر**: KEEP 85 · IMPROVE 7 · ADD 13 · prepared/not-started 3 (106/107/108) · بانتظارك 7 — المجموع 115 مقاسًا بصفر تداخل | COMPARISON-FOR-OWNER.md R6 + التحقق الآلي في سكربت البناء |
| عدّ الاختبارات (أمر R6-4) | **190 = 192 اسمًا جديدًا − 2 مستبدلًا بالضبط**؛ 111 داخل T-075..T-105 · 81 خارجها (4 في نثر التقرير، 77 غير مسماة — منشورة بالأسماء) | evidence/net-new-tests-R5.txt |
| nativehost.rs الأرشيفي (أمر R6-1) | **لا دمج** — الحي أحدث ويغطي عقود الأرشيف زائد ShowRequested/host_main | سطر الفروق في تصحيحات المقارنة R6 |
| المعلق المسمى (بأمرك: لا يُفتح الآن) | AR-14/AR-22 · sequential D13 · PeX الدمج الإنتاجي · S-19..S-23 — **يبقى بصدق كما هو** وتُبنى في الجولة القادمة بأمرك | SUGGESTIONS S-19..S-23 + المقارنة ADD/IMPROVE |


---

## مقطع R7 — الصفوف المنقولة الجديدة (تحقق آلي: متداخل-صفر، 2026-12-07)
| المرجع | ما نُقل فعليًا في R7 | الدليل |
|---|---|---|
| AR-22 (HLS) | طبقة add() كشفت scheme m3u8 وفعّلت مسار hls_job بمستدعٍ إنتاجي حقيقي + بوابة المخطط + حصر الجذر | T-109..T-112 |
| AR-14 (الأدوات) | المستدعي الإنتاجي: قياس البيئة + تثبيت D4 متحقق من المجاميع + ترجمات الصفحة عبر sidecar | T-132..T-136 + T-133 |
| D13/B7 (sequential/priorities) | sequential flag + أولويات ملفات حية بلا إعادة تشغيل + السطحان | T-113..T-116 |
| BEP-11 (PeX) | ut_pex موصول في الحلقتين + pool + عدّ مقاس | T-117..T-119 |
| S-19 (صف 29) | sort/dir/limit/offset/ids بأخطاء مسماة | T-120..T-122 |
| S-20 (صف 33) | history + clearCompleted على السطحين | T-123..T-125 |
| S-22 (صف 85) | backup/restore مظرف مغلق الباب وبصمة سلامة | T-126..T-131 |
| S-21 (صف 48) | linkFilter opt-in عبر downloads.onCreated بنفس عقد wake/capture | اختبارات node + تقرير الجولة |
| S-23 (صف 68) | thumbnails + ffprobe metadata + سقفا قرص | T-137..T-140 |
| جديد R7 (أبواب) | parity الجسر/المرآة لكل أساليب R7 + حارس double-start | T-141/T-142/T-143 |
