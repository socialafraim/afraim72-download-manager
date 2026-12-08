# عمودا «AB Download Manager» و«IDM» لجدول المقارنة — R5-COMP-1 (AFRAIM72 v2.10-R5)

> **الهدف:** عمودان جديدان لملف المقارنة: **AB Download Manager (AB-DM)** مستخرج من **الكود الفعلي** للإصدار `v1.11.4`، و**IDM (Internet Download Manager)** من **التوثيق الرسمي فقط** (موقع tonec/internetdownloadmanager.com)، مع «؟» لكل ما هو غير مُوثّق، وبأقصى أمانة في نقل ما نُقل.

---

## 1) المنهجية وسجل الجلب (أمانة النقل)

- **لا يملك هذا الصندوق أدوات WebFetch/WebSearch؛** استُخدم `curl`. الإجمالي: **12 عملية جلب من أصل 30** (منها 4 محاولات فاشلة مُسجّلة أدناه).
- **تحديد المستودع:** بحث GitHub API أعاد `amir1376/ab-download-manager` (≈19,718 نجمة، الوصف: "A Download Manager that speeds up your downloads"). محاولات أولية باسم مالك خاطئ (`amirabdownload/...`) ردّت 404 — مُسجّلة للصراحة.
- **كود AB-DM:** نزّلت أرشيف الوسم **`v1.11.4`** كاملًا من `codeload.github.com/amir1376/ab-download-manager/tar.gz/refs/tags/v1.11.4` (HTTP 200، 3.5MB، 1768 ملفًا)، وكل الاستشهادات أدناه هي `ملف:سطر` **من ذلك الأرشيف الذي قُرئ فعليًا هذه الجلسة** (`CHANGELOG.md:17 = "## 1.11.4"` يؤكد النسخة). الامتداد المستخرج: `ab-download-manager-1.11.4` — أي مطابق لمجلد «SOURCE CODE» الذي بحوزة المالك.
- **IDM:** جُلبت صفحات الموقع الرسمي فعليًا: `features.html`، `download.html`، `news.html` (سجل التغييرات)، `support/privacy.html`. كل الروابط أدناه صۈر جلبتها.
- **قاعدة ذهبية:** لا استشهاد بـ README وحده؛ كل خلية AB-DM مقروءة من ملف كود. ما لم يوجد في الكود يُكتب «لا» مع دليل البحث (صفر نتائج بحث في الشجرة)، وما لا يمكن حسمه يُكتب «؟».
- **إخفاقات الجلب المسجّلة:** (1) `api.github.com/repos/amirabdownload/.../tags` → HTTP 403؛ (2–3) `codeload` + `releases` للمالك الخاطئ → 404؛ (4) DuckDuckGo HTML → مهلة اتصال (28)؛ (5) `internetdownloadmanager.com/whatsnew.html` → 404 (الصفحة الصحيحة `news.html`). **لا توجد خلية في الجدول بحالة «غير مُتحقق الآن (فشل جلب)» — كل الخلايا إما من كود مُقروء أو من صفحة رسمية مُجلبة أو «؟» لغياب التوثيق.**

---

## 2) جدول المقارنة (24 صفًا + صف تيليمتري)

| # | الخاصية | AB Download Manager 1.11.4 — من الكود | IDM — من التوثيق الرسمي |
|---|---------|----------------------------------------|--------------------------|
| 1 | تنزيل متعدد المقاطع/الاتصالات (HTTP) | **نعم** — تقسيم ديناميكي للمقاطع: `downloader/core/.../downloaditem/http/HttpDownloadJob.kt:45` (`parts: MutableList<RangedPart>`) و`:323-338` (`splitToRange`)، الافتراضي **8 خيوط** `DownloadSettings.kt:5,17` (`DEFAULT_THREAD_COUNT: Int = 8`)، عدد اتصالات مفضّل لكل عنصر `HttpDownloadItem.kt:33` (`preferredConnectionCount`)، وتقسيم المقاطع حيًّا أثناء التشغيل `HttpPartDownloader.kt:78-94` (`PartSplitSupport`, `canBeSplit()`) | **نعم** — «Dynamic Segmentation»: تقسيم الملف ديناميكيًا أثناء التنزيل وتسريع حتى 8× (`internetdownloadmanager.com/features.html`) |
| 2 | الاستئناف / Range | **نعم** — بناء ترويسة Range `OkHttpHttpDownloaderClient.kt:26-28` (`createRangeHeader`)، تحقق من دعم الخادم عبر 206/Content-Range `HttpResponseInfo.kt:48-55` (`resumeSupport`)، `HttpDownloadJob.kt:130` (`resume()`) وحفظ حالة المقاطع في قاعدة البيانات `:752` (`partListDb.setParts`) | **نعم** — «Download Resume … resume unfinished download from the place where they left off» (`features.html`) |
| 3 | FTP / FTPS | **لا** — محرك التنزيل يسجّل مُنزّلَي HTTP وHLS فقط (`HttpDownloader.kt:26-28` يقبل `HttpDownloadItem`؛ لا أي ملف FTP في شجرة المصدر)؛ يظهر `ftp://` فقط في regex استخراج الروابط النصية للاستيراد `shared/app/.../extractors/linkextractor/StringUrlExtractor.kt:7` | **نعم** — «IDM supports HTTP, FTP, HTTPS and MMS protocols» (`features.html`) |
| 4 | التورنت | **لا** — صفر نتائج لـ `torrent|bittorrent|magnet` في كامل شجرة v1.11.4 | **لا** — لا ذكر للتورنت في `features.html` ولا في سجل التغييرات `news.html` |
| 5 | استخراج الفيديو / yt-dlp | **لا yt-dlp ولا استخراج من مواقع** (صفر نتائج yt-dlp/youtube) — لكن يوجد **محرّك HLS** لتنزيل بث m3u8: `downloaditem/hls/HLSDownloadItem.kt:13` (`@SerialName("hls")`) مع `HLSDownloader.kt` و`HLSPartDownloader.kt` | **نعم** — «Downloading videos from web players» (التقاط الفيديو من مشغلات الويب، `features.html`) |
| 6 | RSS | **لا** — صفر نتائج لـ `rss|feed reader|podcast` | **؟** — غير موثّق في الصفحات الرسمية المجلبة |
| 7 | المجدول / نوافذ السرعة | **مجدول: نعم** لكل طابور — أيام الأسبوع + وقت بدء/إيقاف `downloader/core/.../queue/ScheduleTimes.kt:18-24` (`daysOfWeek, startTime, endTime`) وتنفيذ تلقائي بالتأجيل `DownloadQueue.kt:209-249` (`setUpAutoStartJob/setUpAutoStopJob`)، مع إيقاف النظام عند اكتمال الطابور (سلاسل `queue_shutdown_on_completion_description` في `en_US.properties:207`). **نوافذ سرعة زمنية: لا** — حد السرعة العام بأنماط `Disabled/Enabled/EnabledWhenBessy` (`shared/app/.../storage/SpeedLimitMode.kt:7-11`)، أي «عند الانشغال» وليس ساعات محددة | **نعم** — «Built-in Scheduler»: إنشاء وجدولة عدة طوابير تنزيل/مزامنة (`features.html`) |
| 8 | حد السرعة لكل عنصر | **نعم** — `HttpDownloadItem.kt:34` (`speedLimit: Long = 0 //0 is unlimited`) وتطبيقه فعليًا على الثروتلر `HttpDownloadJob.kt:299` (`jobThrottler.bytesPerSecond(downloadItem.speedLimit)`) مع دمجه مع المحدّد العام `:601-602` | **نعم** — «Speed Limiter» وسجل التغييرات يقول حرفيًا: «Added the feature to set an individual limit for every download» (`news.html`) |
| 9 | الكوكيز / الترويسات لكل عنصر | **ترويسات مخصصة: نعم** — `HttpDownloadItem.kt:16` (`headers: Map<String,String>?`)، تطبيقها على الطلب `OkHttpHttpDownloaderClient.kt:45-53`، وتحريرها من واجهة التعديل `HttpEditDownloadInputs.kt:180`. **حقل كوكيز مخصص: لا** — تُمرَّر كترويسة `Cookie` عادية داخل نفس الخريطة (جزئي/؟) | **تلقائي عبر الامتداد** — امتداد «IDM integration module» يجمع ما يحتاجه لبدء/استئناف التنزيل بما فيه URL وcookies وبيانات POST (`support/privacy.html`)؛ حقل يدوي لكل عنصر: **؟** |
| 10 | البروكسي (عام / لكل عنصر) | **عام: نعم** — أوضاع Direct / System / Manual / PAC `shared/app/.../util/proxy/ProxyMode.kt:29-40`، مع قواعد استثناء أنماط URLs `Proxy.kt:10-18` (`ProxyRules.excludeURLPatterns`)، ومصادقة بروكسي HTTP `OkHttpHttpDownloaderClient.kt:115-129` (`Proxy-Authorization`). **لكل عنصر: لا** (الاختيار عبر قواعد عامة لا حقل لكل عنصر) | **نعم** — «IDM supports many types of proxy servers … Microsoft ISA, and FTP proxy servers» مع login/password (`features.html`)، وsystem proxy وPAC وHTTPS-proxy وno-proxy لعناوين محددة (`news.html`) |
| 11 | مصادقة Basic / Digest | **Basic: نعم** — إرسال `Authorization: Basic` عند وجود مستخدم/كلمة مرور `OkHttpHttpDownloaderClient.kt:57-61` (`Credentials.basic(username, password)`)، واكتشاف 401 + WWW-Authenticate: Basic `HttpResponseInfo.kt:40-46` (`requireBasicAuth`). **Digest: لا** (لا كود Digest في المحرك) | **Digest/NTLM/Kerberos موثّقة للبروكسي والمواقع** في سجل التغييرات (`news.html`: «Added digest authentication for proxy authorization»، «Added Kerberos and Negotiate authorization for sites and proxy servers»، «Added NTLM authorization»)؛ حقل مصادقة يدوي لكل عنصر: **؟** |
| 12 | مرايا / failover | **لا** — حقل رابط واحد لكل عنصر (`HttpDownloadItem.kt:15` `link: String`)؛ صفر نتائج لـ `mirror|failover` في الكود (النتائج الوحيدة كانت «mirror» لعكس أيقونات الواجهة `AutoMirror.kt`) | **؟** — لا ذكر صريح في الصفحات المجلبة |
| 13 | التصنيفات / الوسوم | **تصنيفات: نعم** — نظام كامل `shared/app/.../util/category/` (`Category.kt`, `CategoryManager.kt`, `DefaultCategories.kt`, `CategoryFileStorage.kt`) مع إسناد تلقائي حسب الامتداد (`en_US.properties:107` «Automatically put these file types to this category…»). **وسوم (tags): لا** | **نعم** — «Download categories … organize downloads automatically using defined download categories» (`features.html`) |
| 14 | إضافة المتصفح + Native Host | **نعم** — التطبيق يعمل كمضيف Native Messaging ويسجّل بياناته لـ Firefox وChrome حتى في سجل ويندوز `desktop/app/.../nativemessaging/NativeMessagingManifestApplier.kt:54-73` (`HKCU\SOFTWARE\…\NativeMessagingHosts`) مع مضيف stdio `host/NativeMessagingHost.kt` + `stdio/StdioProtocol.kt`، وخادم Ktor محلي لنقاط `/add` و`/queues` و`/ping` و`/start-headless-download` `integration/server/.../Endpoints.kt:49-90`. **الإضافة نفسها في مستودع منفصل:** `amir1376/ab-download-manager-browser-integration` (ظهر في نتائج بحث GitHub) | **نعم** — «IDM integration module» لـ Edge/Chrome/Firefox/Opera/IE/Safari وغيرها (`features.html`) |
| 15 | مراقبة الحافظة | **جزئي (يدوي)** — إجراء «Import From Clipboard» (`en_US.properties:81`، التنفيذ `desktop/app/.../actions/main.kt:56` `newDownloadFromClipboardAction` عبر `createDownloadFromClipboardAction` + `ClipboardUtil.kt`). **لا مراقبة تلقائية مستمرة** (لا `monitorClipboard` في الكود) | **؟** — لا ذكر في الصفحات المجلبة |
| 16 | المجلدات المراقبة (Watched folders) | **لا** — صفر نتائج لـ `watched folder|watch folder|folder monitor` | **؟** — لا ذكر |
| 17 | استيراد / تصدير القوائم | **استيراد: نعم جزئي** — تنزيل دفعي (Batch) واستيراد روابط من نص/حافظة `shared/app/.../pages/batchdownload/BaseBatchDownloadComponent.kt:22` (`importLinks: (List<String>) -> Unit`) عبر `StringUrlExtractor.kt:6-16`. **تصدير قوائم: لا** — لا كود تصدير في الشجرة | **؟** — لا ذكر صريح لاستيراد/تصدير قوائم في الصفحات المجلبة |
| 18 | أولوية الطابور | **نعم (بترتيب يدوي)** — `DownloadQueue.kt:316-390` (`move/moveUp/moveDown/swapOrders`)، `getOrder():472`، سحب/إعادة ترتيب من الواجهة، وحد التزامن `maxConcurrent:41-42` مع تقليم/تمديد تلقائي `:393-418`. لا حقل «أولوية رقمية» منفصل | **طوابير مجدولة: نعم** (`features.html`)؛ أولوية رقمية صريحة لكل عنصر: **؟** |
| 19 | التحقق من checksum (SHA/MD5) | **نعم** — حقل checksum لكل عنصر `downloader/core/.../downloaditem/IDownloadItem.kt:19` (`fileChecksum: String?`) و`HttpDownloadItem.kt:35`؛ أداة تحقق تحسب وتقارن `shared/app/.../pages/checksum/BaseFileChecksumComponent.kt:86-100` (مقارنة `savedChecksum` مع المحسوب)؛ الخوارزميات **MD5 / SHA-1 / SHA-256 / SHA-512** `shared/app/.../util/HashUtil.kt:11-14` | **؟** — لا ذكر لتحقق checksum في الصفحات الرسمية المجلبة |
| 20 | أمان الجسر HMAC / Token | **Token (API Key) وليس HMAC** — `integration/server/.../IntegrationSettings.kt:4-8` (`apiKeyEnforced`, `apiKey`)، حماية نقاط Ktor بمصادقة apiKey (إلزامية أو اختيارية) `Endpoints.kt:30-48`، توليد مفتاح عشوائي 24 حرفًا `shared/app/.../util/ApiKeyUtil.kt:9-15`. **صفر نتائج لـ HMAC** في الشجرة | **؟** — بروتوكول الجسر مع الامتداد مغلق؛ سياسة الخصوصية تذكر أن البيانات تُرسل فقط لخادم الملف لا لخوادم Tonec (`support/privacy.html`) |
| 21 | إدارة عن بُعد WebUI | **لا** — خادم التكامل محلي فقط لخدمة امتداد المتصفح (`REST-API.yml` بالجذر: `servers: url: http://localhost:15151`)؛ صفر نتائج لـ `webui|remote management` | **؟ / لا** — لا WebUI موثّق؛ التسيير من تطبيق سطح المكتب فقط |
| 22 | تقارير الأعطال | **نعم (محلية، دون رفع)** — مسار `crash.log` `shared/app/.../util/DefinedPaths.kt:13-14` (`logDir`, `crashLogFile = crash.log`)، معالج استثناءات عام + نوافذ خطأ `desktop/app/.../utils/GlobalAppExceptionHandler.kt:128-160` (`Thread.setDefaultUncaughtExceptionHandler`)، وصفحة أعطال أندرويد `android/.../pages/crashreport/CrashReportActivity.kt` | **؟** — مغلق المصدر؛ لا صفحة تقارير أعطال؛ قنوات الدعم فقط |
| 23 | الوضع المحمول (Portable) | **نعم** — `desktop/app/.../utils/PortableUtil.kt:6-52`: مجلد بيانات بجانب مجلد التثبيت أو ملف `.portable` يحمل مسارًا مخصصًا (مطلق أو نسبي) | **لا** — الموقع يوفر مثبّت Windows فقط: «Run .exe file / Follow installation instructions» (`download.html`)؛ لا نسخة محمولة معروضة |
| 24 | اللغات | **نعم — 28 لغة** ملفات `shared/resources/src/commonMain/resources/com/abdownloadmanager/resources/locales/*.properties` (بينها `ar_SA`, `fa_IR`, `ckb_IR`, `bqi_IR`, `zh_CN/zh_TW`, `ru_RU`, `tr_TR`, `de_DE`, `es_ES`, `fr_FR`…) مع إدارة `LanguageManager.kt` والترجمة عبر Crowdin (`crowdin.yml` يشير لمشروع ab-download-manager) | **نعم** — «IDM is multilingual … Albanian, Arabic, Azerbaijan, Bosnian, … Spanish, etc.» (`features.html:304-308`) |
| 25* | التيليمتري/الخصوصية (صف إضافي) | **لا تيليمتري معروف** — الفحص الوحيد للشبكة خارج التنزيل هو **فحص التحديث عبر GitHub Releases API** `shared/updater/.../updatechecker/GithubUpdateChecker.kt:17-46` (`githubApi.getLatestReleases()`) | **ادعاء الشركة:** «IDM … WILL NOT COLLECT any information about you and HAS NO SPYWARE components inside of it» (`support/privacy.html`) — **غير قابل للتحقق من الكود لأنه مغلق المصدر ⇒ «؟» على أرض الواقع** |

\* الصف 25 أُضيف لأهميته في ملف المقارنة (طلب المالك ضمن بند IDM).

---

## 3) ملاحظات معمارية AB-DM (من الكود)

**AB-DM مونوريبو Kotlin Multiplatform** جلبته من وسم `v1.11.4`؛ البنية في `settings.gradle.kts:16-38` (الجذر `ABDownloadManager`): وحدات `downloader/core` و`downloader/monitor` (المحرك)، `desktop/app` و`desktop/app-utils` و`desktop/shared` و`desktop/mac_utils` (تطبيق سطح المكتب)، `android/app` (تطبيق أندرويد)، `integration/server` (خادم التكامل)، و`shared/app|config|resources|updater|auto-start|utils` (المنطق المشترك).

- **المحرك (`downloader/core`)** في حزمة `ir.amirab.downloader` (مساحة اسم المؤلف)، ويعتمد **OkHttp** (`downloader/core/build.gradle.kts:22-23` `api(libs.okhttp.okhttp)`) مع تنفيذ ملموس `OkHttpHttpDownloaderClient.kt`، ونماذج عناصر قابلة للتخزين عبر kotlinx-serialization (`HttpDownloadItem.kt:12-13` `@Serializable @SerialName("http")`)، وأنماط جلب متعددة: HTTP و**HLS** (`DownloaderRegistry.kt:7-33` يوظف أي `Downloader` يقبل العنصر).
- **سطح المكتب (`desktop/app`)** في حزمة `com.abdownloadmanager.desktop` مبنٍ بـ **Compose Desktop** (`desktop/app/build.gradle.kts:14` `id(MyPlugins.composeDesktop)`) مع **Decompose** للتنقل (`:25-26`) و**Koin** للحقن (`:28`) وخادم **Ktor CIO** مدمج (`:64`) وصينية نظام (`:76` composeNativeTray) — أي واجهة Kotlin/Compose واحدة تُشارك مع أندرويد عبر `shared/app` (صفحات `BaseHomeComponent`، `BaseAddSingleDownloadComponent`… مشتركة بين المنصتين).
- **جسر المتصفح (`integration/server`)** خادم Ktor محلي (افتراضيًا منفذ 15151 وفق `REST-API.yml`) بنقاط JSON محمية بمفتاح API (`Endpoints.kt`)، والتقاط الروابط من المتصفح يتم عبر **Native Messaging** (`desktop/app/.../nativemessaging/`) بينما كود الإضافة نفسها في مستودع جانبي.
- **الإعدادات** نموذج موحّد `IAppSettingsModel.kt:11-51` (خيوط، تزامن، حد سرعة، بروكسي، API، لغة…) مع تخزين لكل منصة (`IAppSettingsModel.desktop.kt/.android.kt`)، و**التحديث** عبر GitHub (`GithubUpdateChecker.kt`).

**الترخيص:** ملف `LICENSE` في جذر المستودع (جلبه الأرشيف) هو **Apache License 2.0** («Licensed under the Apache License, Version 2.0» — LICENSE، تذييل الملف). المشروع حر ومفتوح المصدر، والمستودع `https://github.com/amir1376/ab-download-manager`.

---

## 4) خلاصة IDM (الأحكام الموثّقة)

- **موثّق نعم:** تعدد المقاطع (Dynamic Segmentation، حتى 8×) · الاستئناف · FTP (+HTTP/HTTPS/MMS) · التقاط فيديو من مشغلات الويب · تكامل المتصفحات (IDM integration module) · المجدول للطوابير · حد السرعة العام **ولكل تنزيل** · التصنيفات · البروكسي (ISA/FTP/PAC/system/Digest/NTLM/Kerberos) · تعدد اللغات.
- **موثّق لا:** التورنت (غائب تمامًا عن features/news) · النسخة المحمولة (مثبّت .exe فقط).
- **«؟» غير موثّق رسميًا:** RSS · مراقبة الحافظة · المجلدات المراقبة · استيراد/تصدير القوائم · checksum · أولوية رقمية بالطابور · تفاصيل جسر الامتداد (مغلق) · WebUI · تقارير أعطال.
- **مغلق المصدر:** أي ادعاء داخلي (مثل «NO SPYWARE») يبقى غير قابل للتحقق من الكود — سُجّل كادعاء رسمي فقط.

---

## 5) سجل العمليات (الميزانية)

جلب ناجح (8): بحث GitHub API · أرشيف `v1.11.4` (codeload) · `features.html` · `download.html` · `news.html` · `support/privacy.html` · Bing (احتياطي) — إجمالي المحاولات **12/30**. فاشلة (5 مسجلة أعلاه): tags API 403، مستودع باسم مالك خاطئ ×2، DDG مهلة، whatsnew.html 404.

*أُعد هذا الملف آليًا من R5-COMP-1 — كل الاستشهادات `ملف:سطر` من أرشيف الوسم `v1.11.4` المقروء محليًا هذه الجلسة، وكل روابط IDM من صفحات رسمية مُجلبة.*
