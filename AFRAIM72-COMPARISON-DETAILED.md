# 11-COMPARISON-DETAILED — المقارنة التفصيلية الكاملة: AFRAIM72 مقابل المشاريع الأربعة المرسلة

> التاريخ: 2026-11-30 · الحالة: وثيقة تحليل مقارنة (قراءة فقط — لا تعدّل أي كونتراكت)
> المصادر (كلها محلية، صفر وصول شبكي أثناء كتابة هذا الملف):
> `Research/research-notes.md` (350 سطرًا — سجل البحث التراكمي بتصنيفات الدليل) ·
> `Research/DOWNLOAD-MANAGER-MASTER-HANDOFF.md` (r2 — ملفات المنافسين §4، مضادات النمط §5، المصفوفة §7، التراخيص §9، البطاقات §14) ·
> `8-MASTER-BUILD-PLAN-RUST.md` (v2.5+ — الخلاصة المقارنة §1.5، فحص Rust §9.5، الفجوات §11، المراجعة الشاملة §12) ·
> `7-V2-DELTA-SHEET.md` (v2.5+ — ومنه البند G4: qBittorrent بلا إكستنشن) ·
> `6-EXTENSIONS-GUIDE.md` (§14 — جرد الإكستنشن العايمة) ·
> `important do.txt` (2.17.0 — قرارات المالك §1.4 وجولات الحزمة v2.1–v2.10-إكمال).
> **قانون الحقيقة:** كل ادعاء عن منافس له استشهاد وتصنيف دليل (`VERIFIED` / `VERIFIED (visual)` / `CORROBORATED` / `INFERRED` / `UNVERIFIED (marketing)` كما ورد في خريطة الأدلة research-notes §7.5 + HANDOFF §9.4). ما لم تغطِّه المصادر يُكتب حرفيًا «غير مغطى في المصادر» — لا تخمين.

---

## 1) المنهجية والمصادر

- **النطاق:** أربعة منتجات منافسة مرسلة للبحث — C-01 Ezoo Download · C-02/C-03 Mister Download Manager «MDM» (repo + site = منتج واحد متحقق الاتساق) · C-04/C-05 qBittorrent (repo + site = منتج واحد) · C-06 Prism (research-notes §1). IDM (Internet Download Manager) يظهر في المصادر **كنقطة مرجعية تجارية فقط** (MDM يقيس نفسه ضده بادعاء «5.4× faster» — `UNVERIFIED (marketing)`؛ HANDOFF §9.1 يعامله كمنتج مغلق لا يُلمس ثنائياته ولا علامته) — **ليس** واحدًا من الأربعة المُقارَنة.
- **جودة الدليل:** البحث جُمع بمستوى المصدر (git clone + المواقع الرسمية + GitHub API + متتبعات الإصدارات) — research-notes §0؛ كل الأرقام في هذا الملف منقولة من ذلك السجل بتصنيفاته.
- **طرفنا (AFRAIM72 V2):** الأرقام الداخلية مأخوذة حصريًا من `8-MASTER-BUILD-PLAN-RUST.md` و`7-V2-DELTA-SHEET.md` و`important do.txt` (بوابة مقيسة: **527 core + 4 UI اختبارًا، parity 7/7** — 8-MASTER §9 / DELTA §D). أي قدرة غير مُشحَنة تُوصف بمرحلتها ورقم قرارها — الصدق عن فجواتنا إلزامي (§6 هنا).
- **الغرض من الملف:** هذه هي «التفصيلة تفصيلة» التي طلبها صاحب المشروع: مصفوفة دقيقة + ملفات عميقة لكل منافس + إثبات موضع الأعمدة الثلاثة + سجل صريح للتبني/الرفض/الإرجاء — ليكون أي قرار تبني أو رفض لاحقًا مستندًا إلى سطر مُستشهد لا إلى انطباع.
- **حدود الدليل المعلنة (known gaps من المصادر نفسها — تُذكر للشفافية):** تعدين نقاط ألم qBittorrent تم على نافذة إصدارات حديثة فقط (Q3) · «5.4× faster than IDM» غير مستقل التحقق (Q4) · تفاصيل آخر release لـPrism تأكدت عبر tags لا عبر release API بسبب rate-limit (Q5) · Rust toolchain لم يتوفر في بيئة البحث فلم تُعَد تشغيل اختبارات Rust الخاصة بـEzoo (اختبارات الإكستنشن Node شُغلت ونجحت) (research-notes §C-01/§6؛ HANDOFF §1).
- **ملاحظة ترقيم:** أرقام F في مسودة research-notes §4 (مثل F-033 = signed update) **ألغتها** السجلة النهائية في HANDOFF §6 التي تتبناها خطة 8-MASTER (F-033 = Debrid، F-039 = search plugins، F-040 = BT power، F-041 = IP filters، F-042..F-045 = رفض نهائي). هذا الملف يتبع الترقيم النهائي.
- **قاعدة provenance (ملزمة):** كل ما نُقتبس من منافس يُبنى **spec-لا-كود** (السلوك الموثق + المعايير العامة فقط). كود qBittorrent وMDM (GPL) ونصوص WebAPI والترجمات ممنوعة نسخًا نهائيًا (HANDOFF §9.1 متحقق r2؛ 8-MASTER §0)، وكود Ezoo مملوك (LICENSE مقروء — research-notes §C-01)، وحتى Prism (MIT) ننفّذ مستقلين بسياسة المشروع (8-MASTER §0: «اي ميزه مش قابله للنسخ نقدير نعيد كتابتها عندنا»).
- **تحقق خارجي — الجولة السابعة (2026-11-30):** 27 ادعاءً عن المنافسين أُعيد فحصها
  بوكيل مستقل ضد المصدرين حرفيًا (research-notes + HANDOFF): **25 SUPPORTED ·
  2 PARTIAL · صفر تناقض**. التحسينات الدقيقة المطبّقة بعد الفحص: (1) توصيف
  qBittorrent = «torrent-first» حرفيًا (research-notes §3 L166) لا «torrent-only»؛
  (2) صف الجدولة: alt-speed بالساعة عند qBittorrent وحده — MDM حدود سرعة فقط
  (F-004) — خلية MDM صُحّحت تحت؛ (3) «بروكسي أقران per-torrent» عند qBT غياب نص
  في المصادر لا تأكيد — خلية qBT تبقى «جزئي (بروكسي عميل SOCKS4/5/HTTP+auth)»؛
  (4) WebAPI: «133 إجراء/11 controller» والمرجع يسرد 10 بالاسم (مجموع الإجراءات
  133 متسق)؛ (5) غياب إكستنشن qBT موثّق HND §7.1 سطر 218 (وكوسم داخلي DELTA G4).

---

## 2) هوية المشاريع — بطاقات تعريف مُكثفة

| الحقل | C-01 Ezoo Download | C-02/C-03 MDM | C-04/C-05 qBittorrent | C-06 Prism | AFRAIM72 V2 (نحن) |
|---|---|---|---|---|---|
| اللغة/الحجم | Rust — 3 كراتين ~67k LOC | Rust — workspace ~303k LOC (app 166k + engine 39k + torrent 13k + …) | C++/Qt — ~137k LOC | Rust — 52.8k LOC عبر 6 كراتين | Rust صافي (D5 — صفر .NET/C#؛ شجرة C# مجمدة مرجع قراءة فقط) |
| المحرك | `swiftget-engine` (HTTP مقسم حتى 32 اتصالًا) + تورنت librqbit | engine بواجهة TLS شبيهة بالمتصفح (`wreq`+BoringSSL) + تورنت fork لِlibrqbit بترقيعات MDM | libtorrent-rasterbar (الأعمق BT) | `prism-engine` (probe `GET Range: 0-` + work-stealing) + `prism-torrent` librqbit | محرك HTTP كونتراكت **64 اتصالًا** + **محرك تورنت أول-party** (D6) — الأساس المقيس: handshake + قطع 16KiB SHA-1 + DHT BEP-5 + magnet e2e أخضر؛ librqbit Apache-2.0 fallback مسجّل |
| الواجهة | Slint + تراي | egui 0.37 فوق forks مرقّعة (egui/winit/wgpu) | Qt ≥6.6 + WebUI كاملة | Tauri 2.12 + React 19 «liquid-glass» | `afraim72-ui` (tao + wry/WebView2) — كِت v2 بـ14 ثيم/10 looks + RTL أساسي بعزل LTR |
| الرخصة | proprietary «Ezoo Tech» + metadata خاطئة `MIT` في Cargo.toml (AP-1) | GPL-3.0-or-later | GPL مزدوج: المصدر GPLv2+ والتوزيع الثنائي GPLv3+ + استثناء OpenSSL (متحقق r2) | MIT (كودها) + `THIRD_PARTY.md` | **Apache-2.0 للستاك الأول-party كله** (D1 — كلمة المالك 2026-11-30؛ grant براءات صريح؛ متسقة مع ستاك permissive متحقق) |
| المنصات | Windows + **Win7/8.1 32-bit legacy** (`i686-win7-windows-gnu`) | Windows/Linux مستقرة · macOS تجريبية · Android port في الrepo | Windows 10+/macOS 13+/Linux | Windows/macOS/Linux | **Windows 10 & 11 Tier 1** (D11) — Win7/8.1 مؤجل «آخر حاجة» (D8، WebView2 متجمد عند Runtime 109 هناك) |
| الإكستنشن | MV3 Chrome/Edge + Firefox add-on + `ezoo-host` native messaging | Chrome/Firefox/**Safari** + `nmhost` — بصلاحيات `<all_urls>` | **لا إكستنشن متصفح أصلًا** (DELTA G4 — خارج مقارنة الإكستنشن بنيويًا) | MV3 على Chrome Web Store عبر `prism-native-host` → loopback bearer | «AFRAIM72 Connector 2.5» — MV3 (activeTab+storage+contextMenus+nativeMessaging فقط + optional_host_permissions + per-site opt-in) + `afraim72-host` Rust + جسر loopback 7272 HMAC (6-EXT §0/§2) |
| النسخة المفحوصة | `main` @ `351889d` — v1.0.13 | v0.5.2 — 849 commits | @ `9e9bb585c` — v5.3.1 (2026-11-24) | @ `698b47d` — v1.2.11 | أساس rust-port حتى `68e8ce26` (gate 527+4 · parity 7/7 — DELTA §D) |
| جودة الدليل | VERIFIED من الكود (research-notes §C-01) | VERIFIED من الكود + الموقع؛ ادعاءات التسويق موسومة منفصلة (§C-02/03) | VERIFIED من الكود + CORROBORATED مع الموقع (§C-04/05) | VERIFIED من الكود بعد إعادة فحص صحيحة (§C-06) | مخرجات خام موثقة (gate/parity/test lines) + قرارات مالك نصية (important do §1.4) |

---

## 3) المصفوفة التفصيلية (القدرة × المنتج)

مفتاح الخلايا: `✓` = متحقق في المصدر أو مقيس في أساسنا · `معتمد (Phase n)` = قرار مالك معتمد ومجدول في خطة 8-MASTER ولم يُشحن بعد · `مؤجل (D..)` = لا يُنفَّذ إلا بقرار مالك · `جزئي` · `✗` · «غير مغطى في المصادر». الأعمدة بالترتيب: **Ezoo / MDM / qBittorrent / Prism / AFRAIM72-V2**. المصفوفة = **34 صف بيانات** (صفوف أبعاد رئيسية + صفوف فرعية للطبقات — التصريح «28 بعدًا» في سجلات v2.4 صححته جولة §J/J9).

| البعد | Ezoo | MDM | qBittorrent | Prism | AFRAIM72 V2 |
|---|---|---|---|---|---|
| محرك HTTP متعدد الاتصالات + استكمال | ✓ (32، work-stealing) | ✓ (engine 39k) | ✗ (لا بؤرة HTTP) | ✓ (32، probe+end-shrink، min 512KiB) | كونتراكت **64** (DELTA A2) — المسار مُسوَّط high في §9.5 [1] |
| تورنت — المحرك | librqbit | fork librqbit (ترقيعات MDM — GPL) | libtorrent — الأعمق | librqbit | أول-party (D6) + fallback librqbit مسجّل؛ الأساس wire+DHT أخضر [2] |
| — sequential download | غير مغطى في المصادر | غير مغطى في المصادر | ✓ | غير مغطى في المصادر | معتمد (D13 — Phase 3، أول بند برمجة على المحرك live manager ثم sequential) [3] |
| — أولوية ملف أثناء التشغيل | غير مغطى في المصادر | غير مغطى في المصادر | ✓ (per-file priorities) | غير مغطى في المصادر | معتمد (D13 — Phase 3) [3] |
| — بروكسي أقران | غير مغطى في المصادر | غير مغطى في المصادر | جزئي (بروكسي عميل SOCKS4/5/HTTP بمصادقة) | غير مغطى في المصادر | معتمد (D13 — Phase 3، `tokio-socks` §9.5-أ) [4] |
| — DHT | غير مغطى صراحةً (عبر librqbit) | غير مغطى صراحةً | ✓ DHT/PeX/LSD | غير مغطى صراحةً (عبر librqbit) | ✓ مقيس — DHT BEP-5 (ping/find_node/get_peers) + سلسلة magnet e2e أخضر (8-MASTER §9) |
| فيديو — yt-dlp | ✓ (اكتشاف روابط فقط) | ✓ (+gallery-dl) | ✗ | ✓ (quality plans + mux) | ✓ وحدة YtDli منقولة + سياسة on-demand + SHA-256 (D4، مقيس 12.5s) |
| — HLS + AES-128 | ✓ native (DRM مرفوض) | غير مغطى في المصادر | ✗ | ✓ (عبر ffmpeg) | معتمد — تصحيح مواصفة مقفول: **AES-CBC وليس CTR** (RFC 8216) + engine_gate test (§9.5-ب-6) |
| — DASH merge | ✓ native | غير مغطى في المصادر | ✗ | ✓ (ffmpeg remux) | غير مغطى في الكونتراكت المعلن [5] |
| — DRM | رفض صريح بالتصميم | غير مغطى في المصادر | غير مغطى في المصادر | غير مغطى في المصادر | رفض نهائي F-043 |
| FTP/FTPS | ✓ | ✓ | ✗ | ✗ | ✓ FTPS على TLS حقيقي (fixture openssl + اختباران أخضران — 8-MASTER §9) |
| جدولة وطوابير وحدود سرعة وكوتات | ✓ (queue/scheduler + rate limiting) | ✓ (حدود سرعة فقط — الجدولة الزمنية alt-speed عند qBT وحده، F-004) | ✓ (queueing + alt-speed بالساعة) | ✓ (token bucket هرمي) | ✓ scheduler منقول + كوتات الطوابير كونتراكت (D14) + alt-speed scheduler معتمد (Phase 3، ±5% وCPU <1%) [6] |
| التنظيم: tags/categories/save-paths | ✗ | جزئي (طوابير فقط) | ✓ الأعمق (تصنيفات فرعية + Auto-TMM + save-path لكل تصنيف) | جزئي (طوابير فقط) | معتمد — الرابح الاستراتيجي (D14 بنود 1: tags حرة + smart lists + save-path لكل تصنيف) |
| RSS auto-rules + episode filter | ✗ | ✗ | ✓ وحيد بين الأربعة (Smart Episode Filter) | ✗ | معتمد (D14 بنود 2) — والchecker/runner أخضران أصلًا بـ10 اختبارات retry-hardened (§9.5-أ) |
| watched folders | ✗ | ✗ | ✓ (بـsave-path وcategory) | ✗ | معتمد (D14 بنود 3 — `notify`، قواعد preset للـ.txt/.m3u8/.torrent) |
| mirrors + Digest/NTLM | ✗ | ✗ | ✗ | ✓ وحيد (differentiated عند C-06 فقط) | معتمد (D14 بنود 5 — `digest_auth` high؛ NTLM عبر `sspi` spike) [7] |
| إكستنشن — الوجود | ✓ Chrome/Edge + Firefox | ✓ Chrome/Firefox/Safari | **✗ — بلا إكستنشن أصلًا** (DELTA G4) | ✓ Chrome Web Store | ✓ Connector 2.5 — Chrome + Edge (Tier 1) + Firefox MV3 (Safari مؤجَّل — 6-EXT §14.3) |
| — نموذج الصلاحيات | غير مفصَّل في المصادر (الوحيد الذي لم يُوسم واسعًا — 6-EXT §14.1) | `<all_urls>` `VERIFIED` (AP-3) | — (لا إكستنشن) | غير مفصَّل في المصادر | MV3: activeTab+storage+contextMenus+nativeMessaging فقط + optional_host_permissions + per-site opt-in (`SitePermissionStore`) — `<all_urls>` مرفوضة للأبد (F-044) |
| — native messaging مقابل HTTP bridge | native host (`ezoo-host`) | native host (`nmhost`) | — | native host → loopback HTTP bearer token | native host Rust (`afraim72-host`, HKCU per-user) ⇄ loopback 7272 HMAC كطابق ثانٍ (6-EXT §14.3) |
| — الزر العائم (Pill/Tab) | غير مغطى في المصادر | غير مغطى في المصادر | — | غير مغطى في المصادر | ✓ كونتراكت بصري من دليل v1 (6-EXT §14.1) |
| — توزيع الإكستنشن | XPI موقّعة داخل الشجرة — احتكاك إصدار (AP-8) | غير مغطى في المصادر (Safari إضافة مميزة له) | — | Chrome Web Store `VERIFIED` | متاجر موقّعة فقط (CWS/Edge Add-ons/AMO + XPI موقّعة AMO للsideload) — لا self-update للإكستنشن (6-EXT §14.3) |
| WebUI / تحكم عن بعد / MCP | WebUI ✗ | WebUI جزئي (remote-control crate) + MCP ✓ + `/agents.html` | ✓ WebUI كاملة + WebAPI v2 (**133 إجراء/11 controller** — المرجع يسرد 10 بالاسم والمجموع 133) | WebUI ✗ | WebUI معتمدة D9 (sync-ordering + حالات استرجاع + contract tests، Phase 5) + McpServer موجودة (stdio JSON-RPC) + مواءمة مواصفة MCP + حوار #dlg-docs (Phase 4) |
| الثقة — توقيع تحديث ذاتي | ✓ Ed25519 `version.json` | جزئي (SHA-pinned CI، بلا قناة موقعة موثقة) | ✓ PGP-signed releases | جزئي (SHA-pinned CI) | معتمد Ed25519 (D12/B1: manifest مخطط + dual-key grace + توقيع من CI secrets — Phase 4) |
| — supply-chain | جزئي (SHA-pinned + cargo-audit + 127 engine tests) | ✓ الأقوى برنامجًا (OSS-Fuzz/CodeQL/Scorecard/unsafe-deny) | جزئي (CI suite) | ✓ Kani أسبوعي + cargo-fuzz + 3-OS CI | معتمد التوليفة الكاملة: SHA-pinned + audit/deny + unsafe-deny مع ledger FFI + fuzz + SBOM + THIRD-PARTY.md (D14 بنود 7) [8] |
| — telemetry | غير مغطى في المصادر | Statcounter بالموقع فقط (وليس التطبيق) | غير مغطى في المصادر | غير مغطى في المصادر | صفر إرسال افتراضيًا — F-045 (crash reports محلية بالموافقة) |
| الواجهة — RTL | ✓ (README عربي أولًا + عربية بين الـ8) | ✓ (كتالوجات) | ✓ (ترجمات) | ✓ (12 لغة) | ✓ أساسي بالتصميم + عزل LTR للروابط/الأرقام + Loc 1,830 EN/1,831 AR مقيسة (8-MASTER §9) |
| — عدد اللغات | 8 | ~90 | 63 | 12 | 8 (+86 لغة وحزم مجتمع مؤجلة — §11، خلف قرار مالك) |
| — ثيمات | غير مغطى في المصادر | ✓ | ✓ (dark mode + ألوان progress مخصصة) | ✓ liquid-glass داكن/فاتح | ✓ **14 ثيم / 10 looks** (D14 — تعارض «9 ثيمات» حُسم لصالح 14) |
| — وصولية | غير مغطى في المصادر | غير مغطى في المصادر | غير مغطى في المصادر | غير مغطى في المصادر | Narrator/NVDA فعلي لكل حوار كبوابة P0 (§10-ب) — أفضل موثقًا بين الخمسة وإن كان غير مختبر بعد |
| — HiDPI/زوم | غير مغطى في المصادر | غير مغطى في المصادر | غير مغطى في المصادر | غير مغطى في المصادر | **175% كونتراكت Tier 1 ملزم**؛ 200% مؤجل (D17) حتى إثبات استراتيجية rem في Phase 1 |
| التوزيع — مثبت/portable | Inno Setup + Python 3.13 مضمّن | مصفوفة installer/portable/DMG/AppImage/deb/rpm | مثبتات لكل نظام + source tarball (+ متغير lt12) | غير مفصَّل في المصادر (موقع + demo) | Setup.exe Inno + **fallback مكتوب install.ps1/uninstall.ps1** بمفاتيح HKCU Uninstall (DELTA G3) + Portable.zip + SHA256SUMS (§13) |
| — تحديث ذاتي | ✓ موقّع | غير مغطى في المصادر | عبر الإصدارات الموقعة (ومؤشر SourceForge stale — #25417) | غير مغطى في المصادر | معتمد — قناة Ed25519 (Phase 4) |
| — متاجر/winget | GitHub Releases | الموقع الرسمي + GitHub (+ ~15 repo تابعًا) | الموقع + SourceForge | الموقع prismdl.site + CWS للإكستنشن | **winget + GitHub Releases أولًا، ثم Microsoft Store/MSIX** — تزويدات لاحقة تبدأ فقط بأمر مالك صريح (D18) |
| الرخصة | proprietary + metadata bug (AP-1) | GPL-3.0+ | GPL مزدوج (r2 متحقق) | MIT + THIRD_PARTY.md | **Apache-2.0** (D1) — grant براءات صريح، متسقة مع الستاك المتحقق؛ مشتقات qBittorrent مواصفة-لا-كود |

### حواشي المصفوفة

[1] أرقام 32 للمنافسين من HANDOFF §7.1 (`VERIFIED`)؛ رقمنا 64 ثابت كونتراكت (DELTA A2 يصفّي كل 32 قديمة) — ومحرك HTTP الكامل من البنود المُسوَّطة في §9.5-أ (tokio + reqwest + rustls + SparseFile) وليس وحدة أساس مقيسة بعد؛ الصدق إلزام.
[2] librqbit Apache-2.0 متحقق من ملف LICENSE مباشرة (research-notes §5/§7.1)؛ ترقيعات fork بتاع MDM ترث GPL — ممنوع أخذ الفورك (§7.1). قرارنا D6/D13 يجعل الطبقات المتقدمة تبني على محركنا مباشرة.
[3] sequential/per-file priority عند qBittorrent من research-notes §C-04 (`VERIFIED`) — لذلك العمودان ليسا «فريدين» عالميًا؛ فرقنا (§1.5) أنهما + بروكسي الأقران يبنون فوق محرك أول-party ببوابة engine_gate، بينما Ezoo/MDM على محركات جاهزة بلا هذه الطبقات موثقة، وqBittorrent بلا بؤرة HTTP أصلًا.
[4] بروكسي qBittorrent الموثق هو بروكسي العميل (SOCKS4/5/HTTP بمصادقة — research-notes §C-04)، وليس «بروكسي أقران» بمفهوم D13 حرفيًا — لذلك «جزئي».
[5] DASH غير وارد في البنود الـ15 المعتمدة (8-MASTER §6) ولا في كونتراكت D14 الموثق في important do §1.4 — لا نملأ الفجوة بادعاء.
[6] كوتات الطوابير («كوتات الطوابير» في كونتراكت D14 — important do §1.4) و«quota-bar» المواصفة البصرية (DELTA E2) ليست موثقة عند أي منافس في المصادر.
[7] mirrors + Digest/NTLM موسومان «differentiated» عند C-06 فقط (research-notes §C-06) — دليل غيابهما عن البقية ضمن نطاق البحث.
[8] حكم §1.5: «توليفة ما جمعهاش منها أي منافس» — MDM عنده supply-chain CI بس، وPrism عنده Kani بس، ولا أحد جمّع الاتنين + least-privilege في افتراضيات المنتج. Kani وcargo-fuzz عندنا أدوات dev على Linux CI/WSL2 وليستا dependency منتج (§9.5 / §7-4.9).
[9] G4 نصًا: «C-04 qBittorrent بلا إكستنشن متصفح أصلًا — خارج مقارنة الإكستنشن بنيويًا؛ إدراجه للاكتمال فقط؛ المقارنة الفعلية: C-01 Ezoo + C-02 MDM + C-06 Prism» (DELTA §G4 / 6-EXT §14.1).
[10] الزر العائم Pill/Tab من دليل v1 لدينا (6-EXT §14.1)؛ المصادر لا توثق مكافئًا عند المنافسين الأربعة.
[11] 30 قيمة data-shot في 31 ملف png (بعد #dlg-pairwizard — إكمال v2.10 §O؛ وكانت 29 بعد أسطح v2.8 §L) و64 اتصالًا و14 ثيم/10 looks و8 لغات: ثوابت الكِت المعتمدة (DELTA A2/E3؛ 8-MASTER §0) — وأرقام البحث (32/ثيمات المنافسين) تصف منتجاتهم لا كونتراكتنا.

---

## 4) ملفات تفصيلية لكل منافس

### 4-أ) C-01 — Ezoo Download

**ما يُعتمد منه كمواصفة clean-room (سلوك لا كود — الكود proprietary بكامله: research-notes §7.2):**
1. **نموذج الأمن المحلي الأعمق المُلاحظ** (HANDOFF §4): Ed25519 لتحديثات `version.json` بمفتاح عام داخل الثنائي + SHA-256 · توقيع HMAC-SHA256 بتحقق constant-time للAPI المحلي على `127.0.0.1:9614` · DPAPI للأسرار · رفض DNS-rebinding عبر فحص Host · حماية nonce-replay — كلها تعيد كتابتها بمخططنا وأسماء headers ومفاتيحنا (HANDOFF §7.2/F-017) — وهذا فعلًا ما اعتمدناه: قناة Ed25519 (D12/B1) وجسر 7272 HMAC/replay/CORS موجود مقيسًا في الأساس (DELTA §D).
2. **HLS+AES-128 native مع رفض DRM صريح قبل أي segment** (research-notes §C-01) — نموذج مواصفة بند HLS لدينا، مع تصحيح AES-CBC (§9.5-ب-6).
3. **127 اختبار محرك + suites إكستنشن Node** (research-notes §C-01) — مرجع طموح لثقافة اختبار المحرك عندنا (engine_gate).
4. **نيتش Win7/8.1 32-bit** بتقنية موثقة عموميًا (`i686-win7-windows-gnu` + build-std — HANDOFF F-037 بمصادر rustc book متحققة r2) — معتمد عندنا كآخر بند (D8) خارج Tier 1.

**ما هو فريد فيه وحده بين الأربعة (research-notes §3):** Ed25519-signed self-update · DPAPI secret storage · HMAC+nonce-replay local API · Windows 7/8.1 32-bit legacy · clip cutting (`clipserve`) · Arabic-first README.

**ضعف موثق (باستشهاد):**
- **تعارض رخصة:** Cargo.toml يقول `MIT` وملف LICENSE proprietary all-rights-reserved — `VERIFIED` (research-notes §C-01؛ AP-1). درسنا: مصدر واحد لحقيقة الرخصة — وقد حُسم عندنا بD1 Apache-2.0.
- **توثيق ينحرف عن الكود:** README يدّعي حفظ بيانات الاعتماد نصًا مجردًا بينما الكود يشفّر DPAPI (`config.rs` 222/393/437) — `VERIFIED` (AP-2).
- **دين تسمية:** كراتين `swiftget` داخليًا مقابل علامة «Ezoo Download» — `VERIFIED` (AP-9).
- **احتكاك إصدار:** بوابة إصدار تشترط XPI موقعة من داخل الشجرة (v1.0.4 قديمة مقابل manifest 1.0.13) — `VERIFIED` (AP-8)؛ درسنا: التوقيع من CI secrets فقط.
- خصوصية Rust toolchain حالت دون إعادة تشغيل اختبارات Rust في بيئة البحث (§C-01 — قيد منهجية، يُذكر للشفافية).

**ما رفضناه المتعلق به:** لا بند رفض مباشر مستمد من Ezoo؛ لكن قرار D4 عندنا ينتهج «تنزيل المساعدات عند الطلب + SHA-256» بدل التضمين المسبق (Ezoo يضمّن Python 3.13 وffmpeg مخصصًا — research-notes §C-01)؛ صيغة «bundled» عندنا بند اختياري غير افتراض يتطلب قرار مالك جديد (important do §1.4-D4).

### 4-ب) C-02/C-03 — Mister Download Manager «MDM»

**ما يُعتمد منه كمواصفة clean-room (GPL-3.0+ — ممنوع كوده وفورك librqbit بتاعه ونصوص موقعه: research-notes §7.2/HANDOFF §9.1):**
1. **خزانة AI-era:** خادم MCP لمساعدي الذكاء + صفحة `/agents.html` للمواد الوكيلة (research-notes §C-02؛ F-026) — ننفذها عبر مواصفة MCP المفتوحة (spec/SDKs MIT) بسطح أدوات بأسمائنا وحوار #dlg-docs (8-MASTER §6 بنود 10) — والMcpServer لدينا موجودة أصلًا منقولة على stdio (§9).
2. **برنامج supply-chain** (OSS-Fuzz/CodeQL/Scorecard/`unsafe_code = deny`) — كأداة يتجاوزها نطاقنا: اعتمدنا التوليفة الأشمل (fuzz + audit/deny + SBOM) وليس نسخ برنامجهم (D14 بنود 7).
3. **قدرات فريدة نُسجّل وجودها دون تبني فوري:** debrid services (F-033 مؤجل)، استخراج أرشيفات بعد التنزيل (عندنا وحدة ArchiveExtraction منقولة 7/9 — §9)، remote control (فجوة §11)، gallery-dl helper (فجوة §11)، Safari extension (مؤجل — 6-EXT §14.3)، TLS fingerprint شبيه بالمتصفح عبر `wreq`+BoringSSL (غير وارد في كونتراكتنا — غير مغطى في مصادرنا كقرار)، DNS مخصص hickory وNIC binding (فجوات §11: NIC/VPN binding + Kill Switch + GeoIP).
4. **الاستثمار اللغوي الأضخم** (~90 كتالوج UI + موقع بـ21 لغة — `VERIFIED` §C-02) — مؤشر سوقي نُسجّله؛ قرارنا الحالي 8 لغات (§6 هنا).

**ما هو فريد فيه وحده بين الأربعة (research-notes §3):** Debrid services · archive extraction بعد التنزيل · MCP server + `/agents.html` · Safari extension · Android port · custom DNS/NIC binding · TLS fingerprint شبيه بالمتصفح (`wreq`+BoringSSL) · ~90 كتالوج لغة · برنامج OSS-Fuzz/Scorecard.

**ضعف موثق (باستشهاد):**
- **صلاحيات إكستنشن قصوى:** `<all_urls>` — `VERIFIED` (research-notes §C-02؛ AP-3)؛ هذه هي المضادة التي بُني رفضنا F-044 عليها.
- **ادعاء أداء غير متحقق:** «5.4× faster than IDM» على صفحة البطل — `UNVERIFIED (marketing)` (research-notes §C-03/Q4؛ AP-4)؛ جوابنا benchmark harness مُعاد إنتاجه بمنهجية منشورة (D14 بنود 8) — وبعد D18 أُضيفت مراسٍ سرعة محددة (Cloudflare speed + Hetzner testfiles) تبدأ فقط بأمر مالك.
- **bus factor = 1:** maintainer وحيد حسب `GOVERNANCE.md` — `INFERRED` (research-notes §C-02).
- ملاحظة نطاق: قوة MDM الحقيقية عرض القدرات؛ لكن ما وثّقناه عنه هنا هو وحده ما وثّقه البحث.

**ما رفضناه المتعلق به:** F-044 (صلاحيات `<all_urls>`) — نموذج مرفوض لا مثال؛ F-045 (telemetry افتراضي) — Statcounter عنده نمط موقع فقط، ورفضنا الافتراضي أصرم ويشمل التطبيق.

### 4-ج) C-04/C-05 — qBittorrent

**ما يُعتمد منه كمواصفة clean-room (GPL: كود C++ وJS الخاص بWebUI ونصوص WebAPI والترجمات وSmart Episode Filter implementation وLua namespace — كلها LOCKED: research-notes §7.2؛ HANDOFF §9.1 متحقق r2):**
1. **الطبقة التنظيمية كاملة كـrequirement spec** (HANDOFF §7.2): تصنيفات بتصنيفات فرعية + save-path لكل تصنيف وقواعد Auto-TMM · tags · RSS auto-downloader بقواعد regex وSmart Episode Filter · watched folders بمسار وتصنيف — صممناها بمخطط بياناتنا وتسميتنا وخوارزمية episode filter من السلوك الموثق لا من الكود (8-MASTER §1.5 «أخذناها كـSPEC مش كود»). هذا هو **الرابح الاستراتيجي** D14.
2. **سياسات طوابير وحزم:** queueing (حدود active) + alternative-speed clock scheduler — مواصفة بند alt-speed لدينا (D14 بنود 6).
3. **قدرات BT_POWER نُسجّلها مؤجلة لا مرفوضة:** torrent creation + super seeding + share limits (ratio/seed-time) + per-file priority — كلها F-040 المؤجلة، وتُبنى على محركنا مباشرة عند الاعتماد (8-MASTER §6).
4. **WebUI + WebAPI v2 (133 إجراء)** — نموذج «سطح تحكم آلي» يُقرأ كمقارنة حجم فقط؛ قرارنا D9 يعتمد WebUI بتصميم sync-ordering وحالات استرجاع وcontract tests تحديدًا لأن أخطاء WebUI عندهم موثقة (أدناه). وضع «توافق qBittorrent-API» رُفض نهائيًا (F-042/D2).
5. **مشغّل بحث ببلجنات** (nova3 Python → Lua vendored) — مؤجل عندنا كـF-039 بعقد بلجن مننا (manifest + sandbox + grants — §6).

**ما هو فريد فيه وحده بين الأربعة (research-notes §3):** RSS auto-download rules + Smart Episode Filter · categories/tags/watched folders · search plugins (Python→Lua) · WebUI + WebAPI بـ133 إجراء · I2P/WebTorrent/anonymous mode · IP blocklists/range banning · torrent creation · statistics/speed graphs · 63 لغة · queueing policies + per-category share limits.

**ضعف موثق (باستشهاد — من متتبع الإصدارات، نافذة حديثة `VERIFIED`، research-notes §C-04):**
- عنقود انهيارات حول rename/batch-rename في حوار Add-torrent (#25425/#25421/#25389).
- هشاشة WebUI: سباق first-load يترك القائمة فارغة (#25428) وطلب properties بـ`hash=undefined` → «client is not reachable» (#25406) — AP-5.
- تسريب ذاكرة مُبلَّغ (#25397) · احتكاك ترقية «Stuck on Loading Torrents» (#25385) وعاصفة recheck تتجاهل الحدود (#25383) — AP-6.
- **بقايا خصوصية:** بيانات resume لتورنت محذوف قابلة للاسترجاع في SQLite (#25424) — AP-7؛ جوابنا: مخزن بهجرات schema_version + حذف آمن scrub/vacuum (D12/4.3).
- احتكاك منظومة libtorrent (< 2.1 EOL — #24689) ومؤشر SourceForge stale (#25417) ونطاق apex خلف Cloudflare challenge يمنع البوتات (AP-10).
- **بؤرة المنتج:** لا محرك HTTP مقسم ولا grabber — «torrent-first، HTTP-download-poor» (HANDOFF §2/§7.1) — وهذا بالضبط الموضع الذي نبني فيه.
- **بلا إكستنشن متصفح أصلًا** (DELTA G4) — غياب بنيوي في طبقة المتصفح كلها.

**ما رفضناه المتعلق به:** F-042 توافق qBittorrent-API — الـAPI تصميمنا ملكنا من أول يوم (8-MASTER §8؛ HANDOFF F-042)؛ وحُسم بD2 دون حاجة قرار جديد.

### 4-د) C-06 — Prism

**ما يُعتمد منه كمواصفة clean-room (MIT — يُعاد تنفيذه مستقلين بسياسة المشروع رغم إمكان النسخ القانوني مع الإشعار: research-notes §7.2؛ 8-MASTER §0):**
1. **تأديب المحرك كمواصفة سلوك نظيفة** (D12/4.1): probe `GET Range: 0-` كأول stream · `If-Range` مع تخزين ETag/Last-Modified وحالة «Validating / Restarted (file changed)» مرئية · journal `snapshot → fsync → persist` · per-worker clients · ذاكرة per-host connection limits · preallocation sparse NTFS — **والثوابت كلها منا** (min-split و64 اتصالًا) (8-MASTER §7-4.1؛ research-notes §C-06).
2. **سيرفر اختبار معادي داخل الrepo** (throttle/drops/no-range/416/auth) + فلسفة «أحمر أولًا» — تبنّيناها كبوابة engine_gate إلزامية لكل إصلاح محرك (D12/4.2).
3. **التحقق الشكلي:** Kani أسبوعي يثبت فك تشفير segment-table وvideo-index + cargo-fuzz + 341 اختبارًا + CI ثلاثي الأنظمة — أداة معتمدة لدينا كأدوات dev (Kani/cargo-fuzz على Linux CI/WSL2 — §7-4.9)، مع كتابة harnesses إثبات لكودنا نحن.
4. **HF downloader** (GGUF + SHA-256 + gated) — معتمد عندنا أصلًا D7 (بند 11، #dlg-hf، Phase 5) — التقاطع الكامل الوحيد بين ميزة فريدة له وقرار اعتماد مسجل لدينا.
5. **mirrors + Digest/NTLM** — معتمدة لدينا (D14 بنود 5).
6. **AV hook عند الإكمال** — موجود في كونتراكت D14 («When done SHA-256/MotW/أنتي-فايرس» — important do §1.4) بمسار `MpCmdRun.exe` (§9.5-أ).

**ما هو فريد فيه وحده بين الأربعة (research-notes §3):** Hugging Face AI-model downloader · Kani formal verification + fuzzing · `If-Range` validator-aware resume · mirrors + Digest/NTLM · antivirus hook · سيرفر اختبار معادي داخل الrepo · واجهة liquid-glass.

**ضعف موثق (باستشهاد):**
- bus factor 1 (مؤلف وحيد Jan Sechovec) — `INFERRED` من تاريخ الcommits (research-notes §C-06).
- شاذة YAML في `ci.yml` (قيمة `ain]` في أول branches) — تجميلية لكنها حقيقية `VERIFIED` (§C-06).
- تعذر تأكيد آخر release عبر API (rate-limit) — تم التأكيد عبر tags فقط — `VERIFIED` (limitation) (§C-06).
- 23 issue مفتوحة فقط مقابل 2.6k نجوم — مؤشر رؤية لا جودة (§C-06، بتحفظ الوكيل نفسه).

**ما رفضناه المتعلق به:** لا رفض مباشر؛ التصعيد الوحيد أن هوية liquid-glass البصرية trade-dress — نأخذ «قوة البصريات» كمقياس لا كلون (HANDOFF §7.2: visual benchmark؛ وكونتراكتنا البصري توكنز الكِت).

---

## 5) الأعمدة الثلاثة — إثبات «يقف مكانًا لا يشغله أحد» (8-MASTER §1.5)

**الركيزة 1 — الثلاثي التنظيمي فوق محرك HTTP.**
ماذا نفعل: tags حرة + smart lists + save-path لكل تصنيف + RSS auto-rules بepisode filter SxxEyy + watched folders (D14 بنود 1/2/3؛ RSS checker/runner أخضر بـ10 اختبارات — §9.5-أ) — كلها فوق مدير تنزيل HTTP أولًا.
ماذا ينقص كل منافس: Ezoo ✗ وPrism جزئي (طوابير فقط) وMDM جزئي (طوابير فقط) في صف «Categories/tags/save-paths» وصفّي RSS وwatched folders (HANDOFF §7.1)؛ وqBittorrent يملك الطبقة ✓✓✓ **لكنه بلا بؤرة HTTP أصلًا** (HANDOFF §2: «no HTTP-download focus»؛ §7.1 صف Segmented engine = ✗). حكم البحث نفسه: «none of the three modern DMs has RSS automation or category/tag organization; qBittorrent has them but no HTTP-download focus» (research-notes §3). فالتركيبة «تنظيم qBT-grade + محرك HTTP حديث» غير مملوكة لأي من الأربعة — مستندة لا مدَّعاة.

**الركيزة 2 — المحرك الأول-party يفتح طبقات مغلقة.**
ماذا نفعل: قرار D6 (محركنا هو الرسمي؛ librqbit fallback مسجّل) + D13 فتحت ثلاث بنود كانت معلقة على MonoTorrent: **sequential download + أولوية ملف أثناء التشغيل + بروكسي أقران** — تبنى مباشرة على محركنا، وكل إصلاح تحته يمر engine_gate أحمر أولًا (§1.5/§7-4.4/§12 Phase 3 بترتيب مسجّل). الأساس المقيس للجدية: handshake + قطع 16KiB بتحقق SHA-1 + ut_metadata + DHT BEP-5 + سلسلة magnet e2e خضراء (§9).
ماذا ينقص المنافسين: Ezoo وMDM «ماشيين على محركات تورنت جاهزة (librqbit/fork/libtorrent) من غير الطبقات دي» (§1.5) — وفورك MDM ممنوع أصلًا (GPL). **التصريح الصادق:** qBittorrent يشغّل sequential وper-file priorities فعلًا (research-notes §C-04) — فالفرق معه ليس «هو لا يملكها» بل: هو يملكها فوق libtorrent في منتج torrent-first بلا بؤرة HTTP (صياغة المصدر حرفيًا — research-notes §3)، بينما نحن نملكها فوق محرك نملك مصيره بالكامل + بروكسي أقران + في منتج يجمع الجهتين. الركيزة موثقة كما كتبها §1.5 حرفيًا ضد Ezoo/MDM، ولا نبالغ فيها ضد qBittorrent.

**الركيزة 3 — posture الثقة الأعلى بين الأربعة.**
ماذا نفعل: تحديث ذاتي موقّع Ed25519 (مفتاحنا، dual-key grace، توقيع من CI secrets — B1/D12) + إكستنشن least-privilege (activeTab + optional_host_permissions + per-site opt-in) مقابل `<all_urls>` بتاع MDM + supply-chain كامل (SHA-pinned CI + cargo-audit/deny + unsafe-deny مع ledger FFI + fuzz + SBOM + THIRD-PARTY.md) + صفر-telemetry افتراضي (F-045) + جسر loopback HMAC/replay/CORS/local-only مقيس في الأساس (DELTA §D).
ماذا ينقص المنافسين: التوقيع الذاتي الموقّع Ed25519 عند Ezoo فقط، والبقية SHA-pinned CI أو PGP لإصدارات (HANDOFF §7.1 صف Signed self-update)؛ الصلاحيات الأضيق لا يملكها أحد — MDM `<all_urls>` موثقة، وEzoo/Prism غير مفصَّلين في المصادر، وqBittorrent بلا إكستنشن أصلًا؛ supply-chain: MDM برنامج CI بس، Prism Kani بس — «توليفة ما جمعهاش منها أي منافس» (§1.5). حكم البحث العام يتسق: «Trust posture: least-privilege + signed updates + reproducible benchmarks + verified helpers + formal verification → security-as-marketing» (research-notes §3).

---

## 6) صدق الفجوات — ما يشحنه المنافسون اليوم ونحن نؤجله أو ننقصه

هذا القسم إلزامي بأمانة؛ كل فجوة برقم قرارها أو موضعها في الخطة:

1. **المنصات:** MDM (Windows/Linux مستقرة + macOS تجريبية + Android) وqBittorrent وPrism (الثلاثة ثلاثي الأنظمة) مقابل وحدنا Windows 10&11 — Linux/macOS/Android مسجلة فجوات §11 بانتظار قرار مالك (8-MASTER §11/§1.5).
2. **عدد اللغات:** MDM ~90 وqBittorrent 63 وPrism 12 وEzoo 8 — عندنا 8 (+86 لغة وحزم مجتمع .zip مؤجلة، §11/Phase 6 خلف قرار مالك).
3. **نضج وعمر المنتج:** qBittorrent بـ14,062 commits و520 مساهمًا و63 لغة وسجل إصلاحات ميداني (research-notes §C-04) — هذا عمق لا يُختصر بسطر؛ النضج يُبنى بسنوات وindicators gate لدينا (527+4 اختبارًا، parity 7/7) بداية طريق لا خاتمة.
4. **Win7/8.1 32-bit legacy:** Ezoo يشحنها اليوم (`i686-win7-windows-gnu`) — عندنا D8 «آخر حاجة» خارج Tier 1، وقيد WebView2 المتجمد عند Runtime 109 موثق (important do §1.4-D8).
5. **الحضور في المتاجر والتوزيع الواسع:** MDM بمصفوفة installer/portable/DMG/AppImage/deb/rpm وPrism على Chrome Web Store وMDM بإكستنشن Safari — عندنا النشر (winget + GitHub Releases أولًا ثم Microsoft Store/MSIX) وAuthenticode OV أولًا تزويدات لاحقة تبدأ فقط بأمر مالك صريح (D18)؛ الواقع الحالي: zip مُرحّل + مثبت Inno ضمن الخطة (§13 — «installer فعلي» بند مفتوح مسمى §9).
6. **زوم 200%:** 175% كونتراكت Tier 1 ملزم؛ 200% مؤجل حتى إثبات استراتيجية rem في Phase 1 (D17 — كان مسجلًا مفتوحًا في §1.5/§11 قبل التثبيت).
7. **Telegram tool:** مؤجل بالكامل بقرار D16 («سيبك من telegram مش مهم دلوقتي») — سكوب D10 مرجع محفوظ فقط؛ (قنوات إشعارات خارجية بديلة مثل Discord اقتراح P1 مسجل، §10-ب).
8. **الرباعي البحثي المؤجل (لا يُنفَّذ ذاتيًا — 8-MASTER §6/§12 Phase 5):**
   - **F-033 Debrid** — resolve روابط premium مخزنة (AllDebrid/Real-Debrid/Premiumize/TorBox) إلى تنزيلات مباشرة؛ موجودة اليوم عند MDM وحده (HANDOFF F-033؛ research-notes §C-02).
   - **F-039 Search plugins** — بحث داخل التطبيق عبر بلجنات جهة ثالثة (nova3 Python → Lua عند qBittorrent)؛ يتطلب عقد بلجن مننا (manifest + sandbox + grants) — NEEDS_RESEARCH (§6).
   - **F-040 BT power** — torrent creation + super-seeding + share-limits ratio/seed-time (+ sequential/أولوية ضمن البطاقة الأصلية) — قوة مستخدمي BT عند qBittorrent؛ تُبنى على محركنا مباشرة لما يُعتمد (§6).
   - **F-041 IP filters/anonymous** — blocklists DAT/P2P + range banning + anonymous mode + I2P عند qBittorrent — P4 (§6؛ HANDOFF F-041).
9. **قدرات MDM غير المجدولة عندنا:** debrid أعلاه، remote control companion (فجوة §11)، gallery-dl، Safari، TLS-fingerprint عبر wreq+BoringSSL، DNS مخصص/NIC binding (NIC/VPN binding + Kill Switch + GeoIP مسجلة §11) — كلها «غير مجدولة دون قرار» وليست مرفوضة.
10. **التحقق الشكلي:** Prism يشغّل Kani أسبوعيًا على كوده اليوم (research-notes §C-06)؛ عندنا Kani أداة dev متاحة على Linux CI/WSL2 دون التزام harnesses منشور بعد (§7-4.9) — فجوة أداء-هندسي معلنة.
11. **WebUI الواقعية:** qBittorrent يشحن WebUI كاملة + 133 إجراء WebAPI اليوم؛ WebUI لدينا معتمدة D9 ومصممة ضد أخطائهم الموثقة، لكنها لم تُشحن (Phase 5، بشرط 4.10).
12. **live torrent manager:** بند مفتوح مسمى في أساسنا (§9 «المفتوح المسمى») — حالة الجوادات الحية وتفاصيل التورنت التفاعلية تعمل حاليًا من torrent_meta/magnet tr= بصدق صريح (بلا حقول مزيفة) حتى يُبنى الmanager — في حين أن محركي المنافسين الجاهزين يمنحون هذه الحالة مجانًا؛ ثمن الاختيار D6/D13 مقبول وموثق.
13. **بنود كونتراكت داخلية لم تُشحن بعد** (صراحة): محرك HTTP الكامل 64-اتصال (مُسوَّط §9.5)، تبويب RSS العاشر و#dlg-hf و#dlg-stats وتبويب Torrent الرابع (سطوح جديدة بانتظار لقطات معتمدة — DELTA B9)، توقيع Ed25519 الفعلي (Phase 4)، supply-chain الفعلي (Phase 4)، benchmark harness (Phase 4، وبمراسٍ D18 عند تفعيلها).

---

## 7) سجل التبني والرفض والإرجاء (Ledger)

| # | البند | المصدر المنافس | الحكم | القرار/المرحلة | السبب الموثق |
|---|---|---|---|---|---|
| 1 | الطبقة التنظيمية (categories/tags/save-paths/RSS rules/episode filter/watched folders) | C-04 qBittorrent | **تبني — كـSPEC** | D14 بنود 1/2/3 — Phase 3 | «qBittorrent-grade organization that no modern HTTP DM has» — وكوده GPL: سلوك لا كود (§1.5؛ HANDOFF §7.2) |
| 2 | تأديب المحرك (probe Range 0- / If-Range / journal / per-worker / per-host) | C-06 Prism | **تبني — مواصفة سلوك نظيفة** | D12/4.1 — Phase 2 | أفضل انضباط موثق؛ الثوابت منا (64/min-split) (§7-4.1) |
| 3 | سيرفر اختبار معادي + engine_gate أحمر أولًا | C-06 Prism (نمط) | **تبني** | D12/4.2 — Phase 2 | إجابة مباشرة على فلسفة C-06 (§7-4.2) |
| 4 | مخزن بهجرات schema_version + حذف آمن | مضاد-نمط C-04 (#25383/#25385/#25424) | **تبني (علاج)** | D12/4.3 | إجابة AP-6/AP-7 (§7-4.3) |
| 5 | نموذج الأمن المحلي (Ed25519/HMAC/DPAPI/anti-rebinding/nonce) | C-01 Ezoo | **تبني — بمخططنا ومفاتيحنا** | D12/B1 — جسر 7272 مقيس؛ Ed25519 Phase 4 | الأقوى موثقًا (HANDOFF §9.5) — إعادة تنفيذ لا نسخ (§7.2) |
| 6 | إكستنشن least-privilege (activeTab + optional_host + per-site opt-in) | مضاد-نمط C-02 | **تبني (بديل مقصود)** | D12/4.5 — Phase 4 نقطة قفل مستقلة | عكس AP-3؛ يحسّن فرص المتاجر (6-EXT §14.2) |
| 7 | MCP عبر المواصفة المفتوحة + صفحة agents docs | C-02 MDM | **تبني — عبر spec MIT** | D12/4.6 + بند 10 — Phase 4 | McpServer موجودة؛ surface بأسمائنا (§6 بنود 10) |
| 8 | supply-chain كامل (SHA-pinned/audit/deny/fuzz/SBOM/THIRD-PARTY) | توليفتي C-02 + C-06 | **تبني — التوليفة الأشمل** | D14 بنود 7 — Phase 4 | «ما جمعهاش منها أي منافس» (§1.5) |
| 9 | benchmark harness بمنهجية منشورة | جواب C-03 «5.4×» | **تبني** | D14 بنود 8 — Phase 4؛ مراسٍ D18 لاحقًا بأمر مالك | anti-AP-4: الأداء بالقياس لا التسويق |
| 10 | mirrors + Digest/NTLM · alt-speed scheduler · HF downloader · WebUI · full proxy · إحصاءات من المحرك · HLS AES-128 (CBC) · picker · كوتات · 14/10 ثيمات | متعدد (C-06/C-04/C-03-need) | **تبني** | D14 (البنود 5/6/11/9/15/14 + كونتراكت D14) | معتمدة صراحة «اعمل كل اللي اقترحته» (important do §1.4-D14) |
| 11 | تقنية Win7/8.1 من المصادر العمومية (rustc book/build-std) | C-01 Ezoo (تقنية منشورة) | **تبني — مؤجل آخرًا** | D8/F-037 — Phase 5 ثم خارج Tier 1 | نيتش حقيقي بتكلفة صيانة عالية — «keep strictly optional and last» (HANDOFF F-037) |
| 12 | توافق qBittorrent-API (surface كامل) | C-04 | **رفض نهائي F-042** | D2 محسومة | «mirroring another product's API surface wholesale is legally gray (their docs/design text is GPL) and locks our API to their evolution» (HANDOFF F-042) + «الـAPI تصميمنا ملكنا من أول يوم» (8-MASTER §8) |
| 13 | فك تشفير DRM (Widevine/PlayReady/FairPlay) | — (سياسة؛ C-01 ترفض) | **رفض نهائي F-043** | ثابت | «rejected on legal grounds (DMCA §1201-style anti-circumvention)… Clear-key AES-128 HLS remains supported» (HANDOFF F-043) + «رفض صارم بلا استثناء؛ clear-key متاح لأنه معيار عام» (8-MASTER §8) |
| 14 | صلاحيات `<all_urls>` افتراضيًا | C-02 MDM | **رفض نهائي F-044** | ثابت | «maximal permission surface erodes user trust and raises store-review friction… per-site opt-in instead» (HANDOFF F-044) + «least-privilege بدلها» (8-MASTER §8) |
| 15 | telemetry افتراضي | نمط C-03 (Statcounter بالموقع) | **رفض نهائي F-045** | ثابت | «zero telemetry by default is part of the trust posture… crash reports (local-first, consent-gated) only» (HANDOFF F-045) + «صفر إرسال بيانات؛ crash reports محلية بالموافقة» (8-MASTER §8) |
| 16 | Telegram tool | سكوب داخلي D10 | **إرجاء كامل D16** | خارج كل المراحل | نص المالك: «سيبك من telegram مش مهم دلوقتي» — لا يُنفَّذ إلا بقرار مالك مكتوب جديد (important do §1.4-D16) |
| 17 | F-033 Debrid / F-039 Search plugins / F-040 BT power / F-041 IP filters/anonymous | C-02 / C-04 / C-04 / C-04 | **إرجاء** | فقط بقرار مالك صريح (§12 Phase 5) | «لا تُنفَّذ من تلقاء نفسها» (8-MASTER §1/§6) |
| 18 | زوم 200% | — (طلب مالك داخلي) | **إرجاء D17** | بعد إثبات rem في Phase 1 | 175% هو كونتراكت Tier 1 (§11) |
| 19 | Linux/macOS/Android + 86 لغة | سوق C-02/C-04/C-06 | **إرجاء** | خلف قرار مالك (§11) | الخطة حاليًا Windows فقط — Win10/11 أساس (§11) |
| 20 | نشر المتاجر (MS Store/MSIX) + Authenticode OV أولًا (EV لاحقًا) | سوق | **إرجاء — تزويدات D18** | تبدأ فقط بأمر مالك صريح | تزويدات مالك لاحقة (important do جولة v2.3) |

---

## 8) الحكم النهائي

| المنتج | أفضل ما فيه (موثق) | أين يفوقنا اليوم بصدق | أين نقف نحن فوقه |
|---|---|---|---|
| C-01 Ezoo | أعمق نموذج أمن محلي + HLS native + 127 اختبار محرك + نيتش Win7/8.1 | يشحن Win7/8.1 32-bit اليوم؛ رخصته (رغم الثرثرة) منتج مغلق متجانس داخليًا | posture ثقة أشمل (least-privilege + supply-chain + صفر-telemetry)، ثوابت كونتراكت أعلى (64)، طبقة تنظيمية كاملة غير موجودة عنده، خطة موثقة بقرارات مسجلة |
| C-02/C-03 MDM | أعرض سطح قدرات + أقوى برنامج supply-chain CI + ~90 لغة + MCP + تعدد منصات | منصات 3+Android، ~90 لغة، debrid/Safari/remote، عمر ونجوم أكبر | صلاحيات `<all_urls>` ضده، ادعاء 5.4× غير متحقق، طوابير فقط في التنظيم، bus factor 1 — ونحن نجمع supply-chain + least-privilege + توقيع Ed25519 في موقف واحد |
| C-04/C-05 qBittorrent | أعمق طبقة تنظيمية وأتمتة BT + WebUI/WebAPI 133 إجراء + عقدين من النضج (14k commits) | النضج والمجتمع والمنصات واللغات الـ63 وحضور سوق راسخ | الطبقة التنظيمية عندنا فوق HTTP-DM أول (عنده لا بؤرة HTTP)، إكستنشن متصفح كاملة least-privilege (عنده لا إكستنشن أصلًا)، ومخزن بهجرات وحذف آمن يعالج AP-6/AP-7 الموثقة عنده |
| C-06 Prism | أفضل تأديب محرك موثق (If-Range/journal/Kani/fuzz) + HF downloader + بصريات حديثة | Kani أسبوعي فعلي مشغّل اليوم؛ 3 أنظمة؛ CWS حضور | تأديبه عندنا مواصفة معتمدة مع ثوابتنا وبوابة engine_gate إلزامية، + ثلاثي تنظيمي لا يملكه، + توقيع Ed25519 + supply-chain أشمل + RTL عربي أساسي بالتصميم |

**الخلاصة الصادقة (14 سطرًا):**

1. السوق المتحقق شكلان: ثلاثة «بدائل IDM» حديثة بRust اتفقت على معمار واحدة (محرك + GUI + إكستنشن MV3 + native host + loopback API + yt-dlp + librqbit)، وqBittorrent الوحيد torrent-first الغني تنظيميًا وفقير HTTP (research-notes §3؛ HANDOFF §2).
2. لا أحد من الأربعة يجمع: طبقة تنظيمية كاملة + محرك HTTP حديث + إكستنشن least-privilege + توقيع تحديث Ed25519 + supply-chain كامل + صفر-telemetry. هذه التركيبة هي موضع AFRAIM72 V2 — وهو مستند سطرًا بسطر في §5 أعلاه، لا شعار.
3. الفوز الأول: الثلاثي التنظيمي (tags/categories/save-paths + RSS rules بepisode filter + watched folders) — عند qBittorrent وحده بين الأربعة، وهو بلا بؤرة HTTP؛ وقد اعتمدناه D14 كمواصفة clean-room لأن كوده GPL.
4. الفوز الثاني: المحرك الأول-party (D6/D13) — sequential وأولوية التشغيل وبروكسي الأقران يبنون فوق محرك نملكه، تحت بوابة engine_gate؛ ضد Ezoo/MDM الفارق موثق، وضد qBittorrent صراحتنا: هو يملك اثنتين من الثلاث فوق libtorrent في منتج torrent-first بلا بؤرة HTTP (صياغة research-notes §3 حرفيًا).
5. الفوز الثالث: posture الثقة — Ed25519 + least-privilege ضد `<all_urls>` + توليفة supply-chain «ما جمعهاش منها أي منافس» + صفر-telemetry افتراضي.
6. الرفوض الأربع (F-042..F-045) ليست نقصًا: كل واحدة إزالة مخاطرة موثقة (تجميد API علينا، DMCA، سطح هجوم وثقة المتاجر، خصوصية افتراضية).
7. بكل صدق: نحن اليوم لا نشحن ما يشحنونه — لا منصات متعددة، ولا 90 لغة، ولا Win7 مشحون، ولا WebUI كاملة، ولا Kani أسبوعي، ولا سنوات qBittorrent؛ قائمة الفجوات §6 أعلاه مقروءة بأرقام قراراتها.
8. حسم D1 (Apache-2.0) يزيل آخر مفتوح بنيوي في الرخصة ويمنح grant براءات صريحًا — متسقًا مع ستاك permissive متحقق بالكامل (librqbit Apache-2.0 وغيره — research-notes §5).
9. أقرب منافس في «الفلسفة» هو Prism (تأديب وتحقق)؛ أقربها في «الطموح» هو MDM (اتساع)؛ أقربها في «الأمن» هو Ezoo؛ وqBittorrent هو «المنحدر» الذي نأخذ منه التنظيم فقط.
10. المؤجلون (Telegram D16 + الرباعي F-033/F-039/F-040/F-041 + المنصات/اللغات + 200% D17 + المتاجر/Authenticode D18) كلها مسجلة بأرقامها ولا تُنفَّذ ذاتيًا — هذا هو الفرق الصناعي بيننا وبين «ادعاء بلا قياس».
11. قياس أداء أي «أسرع من» مستقبلًا يكون حصرًا عبر benchmark harness بمنهجية منشورة (وبمراسٍ D18: Cloudflare speed + Hetzner testfiles عند أمر المالك) — لا «5.4×» ثانية في هذا المشروع.
12. الحكم العملي: في النطاق المُعلَن (Windows 10&11، عربي/RTL أولًا، تنظيم qBT-grade فوق HTTP، تورنت أول-party، ثقة قصوى) — V2 يقف مكانًا لا يشغله أحد من الأربعة؛ وفي كل ما خارج النطاق المعلن، المصادر أعلاه هي المرآة الصادقة.

— نهاية الملف —


==========================================================================================
§V2.8 — المقارنة الشاملة مع كل مشاريع المالك المرسلة (2026-12-01 — وكيلان مستقلان:
مخزن الأرشيف 2-a + مخزن المراجع 2-b؛ كل الأرقام مقيسة بالاستخراج والفحص لا بالذاكرة)
==========================================================================================
المصفوفة الرئيسية — ثمانية مرسَلات مقابل الحزمة الحالية v2.8 زمن قياسها (التصحيح N-1 في §V2.10: المرسلات ثمانية) (115 ملفًا · important do
2.14.0 · 7-DELTA Rev 2.8 · 29 قيمة data-shot في 30 لقطة · 203/206 فحص أخضر):

| # | المشروع المرسل | الحالة المقيسة | مكانه من v2.8 |
|---|---|---|---|
| 1 | `AFRAIM72-ALL-IN-ONE.zip` (v1) | 124 ملفًا + 13 مجلدًا · 27 لقطة · كِت 85 ملفًا · لا يوجد 0-START-V2 ولا important do | الأساس الذي رحّلت منه v2 بالكامل. مرآتُه المجمدة حية داخل v2.8: `5-LIVE-PROTOTYPE` (271,555 بايت) — والفرق المعلن عنها 421 سطرًا مضافًا (49 ‏§K-C9 + 372 ‏§L الأسطح الثلاثة) |
| 2 | `AFRAIM72-ALL-IN-ONE-V2.rar` | 114 ملفًا · important do **2.11.0** · Delta Rev **2.5** · فيها ملفا 0-بايت الفارغان الذي حذفتهم v2.6 | لقطة تاريخية لمنتصف جولات v2 — أرشيف فقط، خارج خط التحديث (موثق كذلك في تقرير v2.7 §1) |
| 3 | `AFRAIM72-ALL-IN-ONE-V23.rar` | 112 ملفًا · important do **2.12.0** · Delta Rev **2.6** | أساس جولة v2.7. الفرق عن v2.8 مقيس حرفيًا: **+3 ملفات** (اللقطات 27/28/29) · **33 ملفًا محدثًا** (الوثائق + src + prototype + اللقطات المعاد تصويرها) · **79 ملفًا متطابقًا تمامًا** |
| 4 | `D.rar` (وثائق المالك الخام) | 16 ملفًا في 4 مجلدات: **39 مشكلة/عيب** (11 بكلام المالك + 4 من الطلبات + 24 من التقارير) · **39 ميزة مرقمة + قائمة 32 ميزة** · **83 مقولة تعديل حرفية** (56 جلسة + 27 إعادة بناء GUI) · **51 بند** (22 غير منفذ + 21 جزئي + 8 غير متحقق) | امتصاص كامل موثق: المشاكل → سلاسل إصلاح §K؛ المميزات/التعديلات → الكونتراكت §5 + STAGE 10 + 10-ب؛ غير المنفذ (FTP/RSS/تورنت/بروكسي/إحصاءات) → كل بند له صف: FTPS منقول ومتحقق §9 · RSS محقق في المحرك + سطحه مبني v2.8 · التورنت محرك أول-طبع + سطحه مبني · الإحصاءات مبنية v2.8 |
| 5 | `DOWNLOAD-MANAGER-MASTER-HANDOFF (1).md` | 1,401 سطرًا · r2 2026-11-30 · 4 منتجات C-01..C-06 · F-001..F-045 · AP-1..AP-10 · D1–D4 | **منقول حرفيًا** داخل `Research/` (المرفوع r1 والنسخة الداخلية r2 — الفرق سطران مقيسان: 45 و1386؛ التصحيح N-2 في §V2.10) — والسجلات مستوعبة: 256 موضع F-xx في 13 ملفًا · 103 موضع AP-xx في 9 ملفات · D1 Apache-2.0 بملف LICENSE · D2 مرفوضة F-042 · D4 على الطلب |
| 6 | `AFRAIM72-Research-MASTER-Consolidated-EN-v4.md` | 976 سطرًا · 18 قسمًا · مخططات BP-1..BP-61 · حزمة قرار 60 خانة | **غير منقول كمستند** (عمدًا — قدراتها أُعيد التعبير عنها بأرقام F/D). فجوات حقيقية معلنة — **معتمدة كلها من المالك (2026-12-01 «موافق علي كل اللي انت اقترحته») ومسجلة بمراحلها في 8-MASTER §1 والخارطة §11:** **BP-1** learned host limits (تعلم حدود المضيف من 429/403) · **BP-60** جمع العربية CLDR · **BP-58** تنقيح السجلات (redaction) · **BP-20** delta-sync · **تعارض موثق واحد:** BP-52 «never hop silently» ضد قرار الكِت «الجسر ينتقل تلقائيًا لو 7272 مشغول» (8-MASTER §5-أ-9) — مرشح D19 |
| 7 | `AFRAIM72-Unified-AI-Execution-Reference-v4-EN.pdf` | 80 صفحة · 5,630 سطرًا مستخرجًا · بطاقات U01–U22 · إضافات إلزامية A–E | بنية U غير منقولة (الخليفة: كِت M0–M6 + خريطة §12). **إضافة A: معتمدة ومنفَّذة في v2.9 (§V2.9/M4 — Backup MAIN في 8-MASTER §12 + الخارطة §4 + important do §1.4) — سابقه النصي:** نسخ احتياطي MAIN قبل المخاطر (git tag + git bundle + BACKUP_LOG.md) — **اقتراح تبني فوري في جلسة الشغل قبل Phase 1** (أرخص تأمين ممكن) · إضافة B ‏(PROJECT_SNAPSHOT) خليفتها المفاهيمية §9 «الموجود فعليًا» |
| 8 | `thread-Afraim72 GUI Rebuild` (16,245 سطرًا) | مطالب الهدم المعمّر وإعادة البناء 1:1 | هو نفسه موجود محدثًا داخل الحزمة كـ`2-AI-REBUILD-PROMPT.txt` برأس V2 NOTE |

الخلاصة التنفيذية:
1) لا يوجد مشروع مرسل «يتعامل معه» الحزمة إلا بصريًا — كلها إما أساس مُرحّل (1/3)،
   أو أرشيف تاريخي (2)، أو مصدر امتص محرفًا محرفًا (4/5/8)، أو مرجع خارجي ببنية
   غير معتمدة (6/7) — والفجوات الوحيدة الحقيقية المرفوعة من 6/7 مذكورة أعلاه
   كمرشحات قرار مالك (لأن إدخالها بغير كلمة مالك يخالف قانون «لا تصميم جديد»).
2) القاعدة: أي رقم في المصفوفة أعلاه خرج من قياس فعلي (استخراج + عدّ + grep) —
   الوكيلان سجلا القياسات الخام في تقاريرهما، واللوج الخام للجولة في VERIFY-LOG.


==========================================================================================
§V2.9 — تحديث الجولة الحادية عشرة (2026-12-01)
==========================================================================================
الحزمة الحالية **v2.9** (116 ملفًا · important do **2.15.0** · Delta Rev **2.9**): الفرق
عن v2.8 مقيس حرفيًا: **+1 ملف** · **10 ملفات محدثة** · **105 متطابقة تمامًا** (`0-FULL-BUILD-RUST-ZERO-TO-END.md` — خارطة البناء من
الصفر بإسناد كل خطوة بملفها، بطلب صريح من المالك · واللدجر · الدلتا §M · 0-START ·
8-MASTER + مرآته · المرايا · 2-AI المانيفست · سكربت التحقق بفحوص §M · VERIFY-LOG). اعتماد المالك الموسع (2026-12-01 «موافق علي كل اللي انت اقترحته»)
أُضيف للسجل: البند 0 ‏Backup MAIN قبل المخاطر بند إلزامي في Phase 0 (8-MASTER §12).
قياسات المصفوفة أعلاه سارية كتاريخ — كل الأرقام منها مخرجة قياس فعلي موثق في VERIFY-LOG.


--------------------------------------------------------------------------------------------
تصحيحات قياس الوكلاء المستقلين على §V2.8 (2026-12-01 — كل رقم أُعيد قياسه من الأرشيف نفسه):
- (أ) صف HANDOFF: «256 موضع F-xx في 13 ملفًا» — القياس المُعاد: **1,260 موضعًا في 13 ملفًا**
  (و376 موضعًا زمن v2.8 — على الحزمة الحالية 383 موضعًا في 840 سطرًا بعد استبعاد Research — تحديث N-3 في §V2.10). و«103 موضع AP-xx
  في 9 ملفات» — القياس المُعاد: **118 موضعًا في 9 ملفات (105 سطرًا)**. عدد الملفات صحيح
  في الحالتين؛ أعدادُ المواضع القديمة كانت من حالة جولة لم تعد على القرص — عُدّلت هنا.
- (ب) صف v1/‏5-LIVE — توضيح الإطار (عُدّل نصّه في 7-DELTA §K-C9): ‏5-LIVE ‏(271,555 بايت ·
  3,736 سطرًا) هي المرآة المجمدة لنهاية عصر v1 **بمجموعات التعديلات المعلنة**، وليست مطابقة
  بايت-ببايت لنسخة الprototype داخل أرشيف v1 المرفوع (292,803 بايت · 4,016 سطرًا — فرق
  189 مضافًا/469 محذوفًا). والرقمان الملزمان في المصفوفة مقيسان بالحرف وبقيان: **271,555
  بايت** و**435 سطرًا مضافًا** (49 §K-C9 + 372 §L + 14 §N — قياس جولة v2.10؛ صار **513** بعد §O12 ثم **546** بعد §Q ثم **547/−48** بعد §R4) بين 5-LIVE والprototype الحي.
- (ج) صف Research-v4 — إضافة توضيحية: مدى BP-1..BP-61 هو تسمية قسم الملف نفسه؛ **53 معرفًا**
  منها موجود فعليًا (BP-19/24/35/38/42/43/44/50 لا تظهر في الملف).
- (د) «203/206 فحص أخضر» في رأس §V2.8 — أُعيد قياسها من ملخص الجولة العاشرة في اللوج:
  **صحيحة بالحرف** (203 PASS · 3 SKIP · 0 FAIL).
- (هـ) الأرقام الباقية أُكدت كلها بالقياس المباشر: 39=11+4+24 · 39 ميزة+قائمة 32 · 83=56+27 ·
  51=22+21+8 · 421 · 5,630 سطرًا من الـPDF · 16,245 سطرًا · فرق Research ‏8 أسطر ·
  ‎+3/33/79 للv23 · 1,401 · 976 · 80 صفحة · 350 سطرًا لأبحاث.


==========================================================================================
§V2.10 — تحديث الجولة الثالثة عشرة (2026-12-01) — المقارنة أعيد قياسها بأربعة وكلاء
==========================================================================================
الحزمة الحالية **v2.10** (150 ملفًا · important do **2.16.0** · Delta Rev **2.10**).
الفرق المقيس عن v2.9 بالبطاقات (sha256 ملف-ملف): **+34 ملفات** (27+1 مرجع
الإكستنشن المستعاد `7-EXTENSIONS-PACKAGE/` · `snapshots/extension-ui-preview.html` ·
`10-UI-TRACEABILITY.md` · `00-READ-ME-FIRST-AR.md` · اللقطات 30/31/32) ·
**21 ملفات محدثة** (الوثائق + src/prototype بإصلاحات الصدق وبطاقة Edge +
السكربت بفحوص N) · **95 متطابقة تمامًا**.

ما أضافته هذه الجولة على المقارنة (من تقارير الوكلاء الخام):
1) فجوة G-1 أُغلق فعلًا: مرسل v1 كان الوحيد الذي يحمل **شكل الإكستنشن الحقيقي** — أُعيد
   إدخاله مرجعًا معلنًا (يقرأ ولا يُبنى منه) وبُني بديله المعتمد: §15 + المعاينة + اللقطات.
2) فجوات G-2/G-3/G-4/G-5 أُغلقت بالتدوين: H1–H6 · 00-AR · 10-ج (UI-placement) · R1–R4.
3) سؤال المالك «أي حاجة مكتوبة ملهاش شكل في GUI/UI» أصبح له سجل دائم:
   `10-UI-TRACEABILITY.md` — كل صف بحالة صريحة (مبني+لقطة / مبني-تدفق / شكل-جديد /
   مخطط بمرحلة / مؤجل / مرفوض / بانتظار-المالك) — لا سطح صامت بعد اليوم.
4) أرقام §V2.8 صُححت في مواضعها (N-1..N-4 أعلاه في نص المصفوفة نفسها).
5) المرسلات الثمانية كلها أعيد قياسها من الأراشيف — لا رقم من الذاكرة.

قياسات المصفوفة أعلاه سارية كتاريخ — كل الأرقام مخرجة قياس فعلي موثق في VERIFY-LOG
(الجولة 13) وتقارير الوكلاء الأربعة.

### §V2.10-إكمال — تنفيذ «اعملهم» (2026-12-01)
كلمة المالك جاءت بعد هذا القسم فبُني ما كان بانتظارها: **أسطح الإكستنشن كلها حقيقية MV3**
(`12-EXTENSION-MV3/` — البناء المطابق لـ§0 لا نسخة مرجع MV2) + **القائمة الفرعية المعتمدة**
(§15.5 بنصوصها الحرفية) + شاشة المعالج 1 داخل التطبيق (#dlg-pairwizard) + **5 لقطات حية من
الملفات الحقيقية** (33..37) حالتها «المتصلة» مُكتسبة بمصافحة HMAC حقيقية مقابل جسر اختبار
يلتزم عقد BRIDGE-API — والفجوة G-1 (شكل الإكستنشن) صارت مقفولة **بالبناء** لا بالنقل:
مرجع v1 يبقى قراءة فقط، والبناء الفعلي هو الكود الجديد الأقل صلاحية. التفصيل: 7-DELTA §O
و6-EXT §15.11-ب و10-UI §3 (صفر صفوف شكل-جديد).


==========================================================================================
§RH — المقارنة الموحّدة مع محفظة أبحاث المنافسين (2026-12-01 — تحديث v2.10-R2)
==========================================================================================
كلمة المالك: «طبّق اقتراحاتك … وبعدها قارن مشروعنا بالمشاريع الموجودة في research-notes.md
و DOWNLOAD-MANAGER-MASTER-HANDOFF (1).md … ولو لقيت مشاكل ليها حل في المشاريع التانية أو
إضافات أو مميزات أو تحسينات أو تعديلات اعملها على مشروعنا — ومتنساش تطبقهم كلهم في
AFRAIM72-ALL-IN-ONE-V2-v2.10 لأنه اللي هيتسلم للـAI المنفذ».
الملفان يوثّقان أربعة منتجات (C-01 Ezoo · C-02/03 MDM · C-04/05 qBittorrent · C-06 Prism)
+ سجل F-001..F-045 + أنماط AP-1..AP-10 + قرارات D1–D4 + رخص الاعتماديات (§9.2) + طبقات
واجهات GUI (§9.7) + خريطة clean-room (§7.3/§7.5). هذا القسم = المقارنة القابلة للتدقيق
بين حزمتنا وكل ذلك — بترقيم السجل النهائي HANDOFF §6 (مسودة research-notes §4 أُلغيت —
ملاحظة ترقيم §2 أعلاه).

(0) حالة النسخ — قياس بايت-ببايت (لا رقم من الذاكرة):
- HANDOFF: المرفوع «(1)» = 1,401 سطرًا == الداخلي `Research/DOWNLOAD-MANAGER-MASTER-HANDOFF.md`
  = 1,401 سطرًا. الفرق كله **موضعان**: سطر 45 (وسم الإصدار r1 → r2) وسطر 1386 (إحالة
  «§A2 rule 1» → «§0 rule 4»). **النسخة الداخلية r2 هي الكانونية**: المرفوع يتناقض مع
  نفسه (الرأس يقول r2 وجدول البيانات يقول r1) — والداخلية حسمت التناقض بسجل مراجعات §15.
- research-notes: المرفوع = 350 سطرًا == الداخلي = 350 سطرًا. الفرق **أربعة مواضع**: ثلاثة إحالات مرجعية (5 → HANDOFF §0-4 · 274 → §9.4 ·
  332 → §9.4) + موضع ترقية حالة تحقق (248: رخصة C-04 من «confirm exact text» إلى
  «VERIFIED r2» — عملية التحويل r2 المعلنة في HANDOFF §15).
- **صفر انحراف محتوى** بعد إدخال r2 — المضمون مطابق حرفيًا بين المرفوع والداخلي
  خارج مواضع التحويل المعلنة نفسها — وكل نتائج هذا القسم صالحة للنسختين بدرجة واحدة.

(0-ب) تعريف درجات التغطية (v2.10-R3 — يقرأ قبل المصفوفة): «مبني داخل الحزمة» = كود حي في ملفات الحزمة هذه · «منفَّذ في الأساس» = موثق في أساس Rust الخارج بمخرجات خام (§9) · «مغطى» = كونتراكت/موضع خطة معتمد هبوطه ملزم — التفصيل العددي في الخلاصة تحت المصفوفة.

(1) مصفوفة السجل F-001..F-045 × حزمة AFRAIM72 (45/45 صفًا — كل صف بموضع ملزم):
| F | الميزة | الحالة في حزمتنا | الموضع الملزم |
|---|---|---|---|
| F-001 | محرك HTTP مجزأ متعدد الاتصالات | مغطى | 8-MASTER §9.5-أ (HTTP downloader ‏64 اتصالًا) + §5 |
| F-002 | استكمال آمن بعد الانهيار + If-Range | مغطى | §9.5-أ + Phase 2 (§12: If-Range + journal + adversarial) |
| F-003 | طابور/جدولة/تزامن | مغطى | وحدات منقولة (Scheduler — 8-MASTER §9 «31 وحدة») + §5 |
| F-004 | حدود سرعة + جدولة alt-speed | مغطى | §9.5-أ (alt-speed ±5% / CPU<1%) + §5-7/§6-6 |
| F-005 | هيكل GUI + نظام تصميم | مغطى | tao+wry (§9.5-أ UI row) + كِت التصميم (00–03 + shots) |
| F-006 | API محلي مؤمّن | مغطى — منفّذ في الأساس الموثق | Bridge 7272 HMAC/replay/CORS/local-only (§9.5-أ — متحققة) |
| F-007 | native-messaging host | مغطى | §7-4.9 length-prefixed JSON + 6-EXT §13-1 |
| F-008 | إكستنشن MV3 أقل صلاحية | مغطى — **مبني** | `12-EXTENSION-MV3/` + §15 (نموذج §0 حرفيًا) |
| F-009 | تشفير الأسرار | مغطى — منفّذ في الأساس الموثق | SecretStore DPAPI (§9.5-أ — متحققة) |
| F-010 | مخزن حالة بهجرات آمنة + حذف آمن | مغطى | §9.5-أ (rusqlite user_version + VACUUM) |
| F-011 | i18n + RTL عربي أولًا | مغطى | 8 لغات + ar_audit (§7-4.8) + §10 (8 لغات) + RTL منطقي box-model (§K) |
| F-012 | grabber + التقاط فيديو من الإكستنشن | مغطى | §5 grabber (تشبع النطاق/الأسماء الحقيقية) + 6-EXT §13-5 (زر الفيديو — الجانب غير المبني بعد) + §15 (شكل UI) |
| F-013 | مساعدون yt-dlp/ffmpeg مُدارون | مغطى — مقيس | D4 on-demand + SHA-256 (§9.6-هـ: 12.5s/72.8s) |
| F-014 | HLS + AES-128 (وDASH) | مغطى (HLS) | §9.5-أ (m3u8-rs + AES-CBC — RFC 8216)؛ DASH = مرشح Phase 6 خلف قرار مالك (§12) |
| F-015 | تحقق checksum بعد التنزيل | مغطى | §9.5-أ post-download SHA-256 |
| F-016 | مراقبة الحافظة | مغطى | arboard (§9.5-أ UI row) |
| F-017 | تحديث ذاتي موقّع | مغطى | §9.5-أ (minisign-verify/ed25519-dalek) + §13 |
| F-018 | تصنيفات/وسوم/مسارات حفظ | مغطى | §9.5-أ + Phase 3(1) + لقطة 10-set-categories |
| F-019 | تحصين سلسلة التوريد | مغطى — **مُحصَّن v2.10-R2** | §9.5-أ (cargo-audit/deny/fuzz/cyclonedx) + RH-A2 (AP-1) |
| F-020 | مصفوفة تغليف | مغطى | §9.5-أ (Inno+Portable+SHA256SUMS+SBOM) + §13/D18 |
| F-021 | صينية نظام + خلفية | مغطى | tray-icon (§9.5-أ) |
| F-022 | RSS + قواعد تلقائية + SxxEyy | مغطى — **مبني (تبويب)** | §9.5-أ (feed-rs) + تبويب الإعدادات العاشر (v2.8) |
| F-023 | محرك تورنت | مغطى — أخضر جزئيًا | محرك أولي D6/D13 (§9.6: magnet e2e أخضر) + librqbit fallback |
| F-024 | بروكسي/DNS/واجهات | مغطى | §9.5-أ (SOCKS4/5 + PAC spike + hickory) + §6 صف 15 + Phase 3(15) |
| F-025 | WebUI + REST | مغطى (P2) | §6 صف 9 (كارت WebUI) + D9 (sync-ordering — إجابة AP-5) |
| F-026 | خادم MCP للوكلاء | مغطى | McpServer JSON-RPC منقولة (8-MASTER §9) + §9.5-أ |
| F-027 | منزّل نماذج Hugging Face | مغطى | §9.5-أ (axum/reqwest/serde_json row) |
| F-028 | إحصاءات ورسوم | مغطى — **مبني (حوار)** | #dlg-stats كونتراكت 9-GUI-9 الكامل (v2.8) |
| F-029 | مرايا + Digest/NTLM | مغطى | §9.5-أ (digest_auth + sspi spike) + Phase 3(5) |
| F-030 | FTP/FTPS | مغطى — أساس مقيس | §9.5-أ FTP row + §9 (كومِت bb532389) |
| F-031 | مجلدات مراقبة | مغطى | notify (§9.5-أ) + Phase 3(3) |
| F-032 | واجهة CLI | مغطى | HeadlessRunner/CLI منقولة (8-MASTER §9) + سطح cli (لقطة 20) |
| F-033 | خدمات Debrid | **مؤجل بقرار مالك** | الرباعي البحثي (8-MASTER §1/§6) |
| F-034 | فك أرشيفات | مغطى | §9.5-أ (ZIP/7z/TAR pure-Rust + RAR unrar FFI spike) |
| F-035 | خطاف مضاد فيروسات | مغطى | §9.5-أ (MpCmdRun.exe spawn) |
| F-036 | تحكم عن بعد | **§11 — بانتظار قرار مالك** | 8-MASTER §11 (LAN remote) |
| F-037 | Win7/8.1 ‏32-bit | مغطى (spike أخير) | §9.5-ج ج-6 — قبل Phase 5 فقط (D8/D11) |
| F-038 | حِزام قياس أداء | مغطى | criterion + السيرفر المعادي loopback (§9.5-أ) |
| F-039 | نظام بلجنات بحث | **مؤجل بقرار مالك** | الرباعي البحثي — NEEDS_RESEARCH (11-COMP §4-ج) |
| F-040 | مزايا تورنت متقدمة | **مؤجل بقرار مالك** | الرباعي — share-limits gated («عند اعتماد F-040») |
| F-041 | فلاتر IP/anonymous | **مؤجل بقرار مالك** | الرباعي (8-MASTER §1) |
| F-042 | وضع توافق qBT API | **مرفوض** | D2 مقفول (8-MASTER §1 + سجل 11-COMP) |
| F-043 | فك تشفير DRM | **مرفوض** | رفض DRM تصميميًا (§9.5-أ HLS + §8) |
| F-044 | صلاحيات `<all_urls>` | **مرفوض** | §15 أقل صلاحية — **مثبت بالبناء MV3** (O1 في اللوج) |
| F-045 | تتبع افتراضي | **مرفوض** | صفر-telemetry؛ تعارض «إحصاءات اختيارية» معلق على مالك (§11) |

الخلاصة العددية: **36 مغطاة** — مبني داخل الحزمة: F-008/F-022/F-028؛ منفَّذ ومتحقق
في أساس Rust الموثق (خارج الحزمة — §9.5-أ): F-006/F-009؛ أساس التورنت F-023 أخضر جزئيًا
(§9.6) · **1 في §11** (F-036) · **4 مؤجلة بقرار** (الرباعي) ·
**4 مرفوضة** (F-042..F-045) = 45/45 كلها بحالة صريحة وموضع — لا صف صامت.

(2) أنماط AP-1..AP-10 × دفاعات حزمتنا (كل نمط موثق لدى منافس — ودفعه عندنا):
| AP | النمط المرفوض | دفاعنا | الموضع |
|---|---|---|---|
| AP-1 | انحراف بيانات الرخصة | D1 = Apache-2.0 + ملف LICENSE + SBOM؛ **v2.10-R2: cargo-deny يفرض وحدانية الرخصة المعلنة** | 8-MASTER §9.5-أ (RH-A2) |
| AP-2 | وثائق تخلّف الكود | سكربت التحقق يقيس كل رقم معلن؛ **v2.10-R2: بوابة «وثائق ضد كود» صراحة قبل أي إصدار** | الخارطة §10 (RH-A1) + verify_v2kit |
| AP-3 | صلاحيات إكستنشن عريضة | نموذج §0 + ملحقتا البناء المعلنتان: A-1 (scripting — ثابتة، بوابة حقن activeTab) وA-2 (اختيارية صفر افتراضيًا)؛ لا tabs/alarms/`<all_urls>`/content_scripts | 12-EXTENSION-MV3 manifest + §15.10 |
| AP-4 | تسويق أداء غير مُتحقق | قانون الحقيقة (§12-2) + H1–H6 | 8-MASTER §12 + 01 §0-أ |
| AP-5 | سباقات first-load في WebUI | D9: sync-ordering صريح + حالات استرجاع + contract tests | §6 صف 9 + D9 (§1) |
| AP-6 | احتكاك الترقيات | هجرات versioned (PRAGMA user_version) بحدود تزامن | §9.5-أ + Phase 2 |
| AP-7 | بقايا خصوصية بعد الحذف | safe-delete + VACUUM | §9.5-أ (tags/…/safe-delete row) |
| AP-8 | توقيع داخل الشجرة | التوقيع خارج المستودع + SHA-pinning (D4/AP-8) | §9.5-ب-7 + §13 |
| AP-9 | دَين أسماء قديمة | afraim72-core/afraim72-ui من اليوم الأول | 0-START header + §9.5 |
| AP-10 | توزيع معادٍ للبوتات | SHA256SUMS مباشرة + مراسى متحققة | D18 + §13 |

(3) قرارات D1–D4 + رخص §9.2 + واجهات §9.7 + clean-room §7.5 × سجلاتنا:
- **D1 الرخصة**: سؤال مفتوح عندهم — **محسوم عندنا**: Apache-2.0 + LICENSE (v2.4). كل رخص
  §9.2 متوافقة: librqbit Apache-2.0 (fallback D6 — متحقق من research-notes §5) · yt-dlp
  Unlicense (D4) · wreq/BoringSSL/libtorrent غير مستخدمة في مسار الشحن (محركنا الأولي +
  reqwest/rustls)؛ أي دخول مستقبلي يمر على cargo-deny.
- **D2 توافق qBT API**: توصيتهم الرفض (F-042) = مطابق لقرارنا D2 مقفول.
- **D3 فحص العلامات**: مسجل 8-MASTER §1 — «فحص علامة تجارية اختياري قبل أي نشر عام» (الوضع صادق: مفتوح كخيار، لا ادعاء إنجاز).
- **D4 سياسة المساعدين**: على-الطلب + تحقق SHA-256 (مقيس) = نفس الخيار الذي توصي به
  الأبحاث — مسجل D4 مقيس §9.6-هـ.
- **§9.7 طبقات الواجهات**: قرارنا tao (Apache-2.0) + wry (MIT-OR-Apache) — صفر احتكاك مع
  D1؛ Slint/Qt غير مستخدمة فلا tiers مدفوعة.
- **§7.5 clean-room**: قاعدة §12-1 (8-MASTER) + قوانين الكِت §0 + `7-EXTENSIONS-PACKAGE/`
  بـREADME-V2-NOTE «يقرأ ولا يُبنى منه» — نفس الانضباط حرفيًا.

(4) ما نُفِّذ فعليًا في v2.10-R2 بصلاحية المالك («اعملها على مشروعنا»):
- **RH-A1** بوابة «وثائق ضد كود» (إجابة AP-2) سطرًا ملزمًا في الخارطة §10 بعد اختبارات
  R1–R4: لا إصدار قبل مرور سكربت التحقق كاملًا (هو نفسه مدقق الوثائق-ضد-القرص).
- **RH-A2** فرض cargo-deny لوحدة الرخصة المعلنة وقائمة الرخص المسموحة (إجابة AP-1) في
  صف supply-chain بـ§9.5-أ.
- **RH-A3** هذا القسم نفسه + فحوص P1..P12 في سكربت التحقق (يحمي وجود §RH وأرقامه وإغلاقات المراجعة).
  توضيح الصنف: فحوص «حارس وجود» — سكربت الحزمة standalone لا يرى الملفات المرفوعة؛
  القياس الخام معروض في (0) أعلاه وأعاد قياسه وكيلان مستقلان (B وC).
- **RH-A4** إجابة R4/§9.3-2 (ToS): بند مسؤولية المستخدم قبل أول استخدام للمساعدين —
  مسجل §9.6 (ز).
- **RH-A5** إجابة R6: طوارئ vendoring/fork لـlibrqbit مسجلة §9.6 (ز).
- **RH-A6** إجابة R3: سياسة الكودك وOpenH264 مسجلة §9.6 (ز).

(5) خلاصة الحسم:
مخاطر الأبحاث R3/R4/R6 أُغلقت بتسجيل §9.6-ز وRH-A4/A5/A6 — **صفر فجوات مفتوحة من
محفظة الأبحاث بعد هذه الجولة.** كل ما تبقى ليس فجوة بل قرار نطاق (scope) خلف كلمة مالك:
الرباعي المؤجل (F-033/F-039/F-040/F-041) + فجوات §11 (NIC/GeoIP · gallery-dl · منصات ·
86 لغة · Docker/headless · Authenticode EV · تعارض الإحصاءات-الاختيارية مع F-045) — كلها
بانتظار كلمة مالك صريحة ومسجلة (10-UI يمنع الصمت). الأبحاث نفسها تُوصي بما نحن عليه:
«cross-species synthesis» = محرك حديث + تنظيم qBT-grade (عندنا: §9.5 + Phase 3) ·
least-privilege (مبني) · trust posture (توقيع + fuzz + قياس) · عربية أولًا (8 لغات + RTL).


(ب) سجل الحصاد RH-ب — تفاصيل بطاقات غير مرمّزة كصفوف F (أُضيف في v2.10-R3، تحقق الوكيل C — قراءتان كاملتان للملفين):
المصفوفة أعلاه صادقة على مستوى صفوف F؛ هذا السجل يرمّز **تفاصيل البطاقات** التي لم تنزل بنودًا — كل بند
بموضعه في المصدر وهبوطه الملزم (النص الكامل للكونتراكت: 8-MASTER §16 · بنود الإكستنشن: ملحق R3 في README-V2):
| H | المصدر | البند | الهبوط الملزم | الحالة |
|---|---|---|---|---|
| H-1 | HANDOFF:631 | تراجع Undo بعد الحذف | 8-MASTER §16 → §5-أ + Phase 1 | مُسجَّل كونتراكت |
| H-2 | HANDOFF:839,856 | pseudo-localization بوابة i18n | 8-MASTER §16 → §7-4.8 | مُسجَّل كونتراكت |
| H-3 | research-notes:293 · HANDOFF:521 | اسم امتداد الجزئي ملكنا (clean-room) | 8-MASTER §16 → §9.5-أ | مُسجَّل — الاسم بقرار مالك |
| H-4 | HANDOFF:981 | اكتشاف checksum جانبي تلقائي | 8-MASTER §16 → §5-أ-2 | مُسجَّل كونتراكت |
| H-5 | HANDOFF:573,608 | نافذة زمنية صامدة ضد DST/NTP | 8-MASTER §16 → §6-6 | مُسجَّل كونتراكت |
| H-6 | HANDOFF:1084-1096 · research-notes:114 | تحصين كونتراكت التنظيم (تصنيفات/Auto-TMM/حذف/paths) | 8-MASTER §16 → §6-1 | مُسجَّل كونتراكت |
| H-7 | research-notes:118 · HANDOFF:1236 | حزمة أمان WebUI (HTTPS/keys/allowlist/CSP) | 8-MASTER §16 → §6-9 | مُسجَّل كونتراكت |
| H-8 | research-notes:117 · HANDOFF:1214 | مجلدات خلاصات + استيراد/تصدير قواعد + بروكسي | 8-MASTER §16 → §6-2 | مُسجَّل كونتراكت |
| H-9 | HANDOFF:1015,1029 | تحصين مراقب الحافظة (self-write/تجاهل/مؤشر) | 8-MASTER §16 → §5-أ-8 | مُسجَّل كونتراكت |
| H-10 | HANDOFF:1201 | إشعارات = عناوين فقط افتراضيًا | 8-MASTER §16 → §10-ب | مُسجَّل كونتراكت |
| H-11 | HANDOFF:1307 | AV heuristic لا يحذف تلقائيًا | 8-MASTER §16 → §9.5-أ | مُسجَّل كونتراكت |
| H-12 | HANDOFF:1251 | حوار HF يعرض رخصة الموديل | 8-MASTER §16 → §6-11 | مُسجَّل كونتراكت |
| H-13 | HANDOFF:889 | سجل الاكتشاف مغلق افتراضيًا | 8-MASTER §16 → §5-أ-4 | مُسجَّل كونتراكت |
| H-14 | HANDOFF:1156 · research-notes:187 | مواصفة صفحة التنزيل (SHA256SUMS/جدول/روابط) | 8-MASTER §16 → §13 + D18 | مُسجَّل كونتراكت |
| H-15 | research-notes:75 · HANDOFF:1165 | بروفايل إصدار fat LTO + opt-level=s + strip | 8-MASTER §16 → §13 | مُسجَّل كونتراكت |
| H-16 | research-notes:328 · HANDOFF:751 | checklist ما قبل مراجعة المتاجر | README-V2 ملحق R3 + Phase 4 | مُسجَّل كونتراكت |
| H-17 | research-notes:48 · HANDOFF:750 | منطق الإكستنشن قابل لاختبار Node | README-V2 ملحق R3 + Phase 4 | مُسجَّل — قرار بناء معلن |
| H-18 | HANDOFF:909 · research-notes:73 | manifests موقّعة minisign للمساعدات | 8-MASTER §16 → §9.6-هـ | مُسجَّل كونتراكت |
| H-19 | HANDOFF:1286 | توكن CLI بلا نص في تاريخ الشِل | 8-MASTER §16 → §5-أ-8 | مُسجَّل كونتراكت |
| H-20 | HANDOFF:675,678 | سطرا `[::1]` + ميزانية أداء الجسر | README-V2 ملحق R3 (مرآة 6-EXT §13) | مُسجَّل كونتراكت |
| H-21 | HANDOFF:956-959 | نطاق قبول HLS fixtures + لا تسجيل مفاتيح | 8-MASTER §16 → §9.5-أ | مُسجَّل كونتراكت |
| H-22 | research-notes:112-113 (uTP/UPnP/تشفير/magnet-so·xl عند السطرين؛ MSE قدرة عامة بلا سطر مسمى) | حزمة BT المتقدمة (MSE/uTP/UPnP/magnet-so/xl/web-seeds/…) | 8-MASTER §16 (قائمة المؤجل) | بانتظار كلمة المالك |
| H-23 | research-notes:113,116 | قناة SMTP عند الإكمال | 8-MASTER §16 (قائمة المؤجل) | بانتظار كلمة المالك |
| H-24 | HANDOFF:570,640 · research-notes:138 | قائمة مكبَّرة virtualization لـ10k عنصر | 8-MASTER §16 (قائمة المؤجل) | بانتظار كلمة المالك |
| H-25 | HANDOFF:643 · research-notes:127 | تبعية الثيم لتغيّر OS فورًا | 8-MASTER §16 (قائمة المؤجل) | بانتظار كلمة المالك |

(ج) سجل حصاد Research-v4 ‏RH-ج — الملف غير المُعدَّن سابقًا (أُضيف v2.10-R4؛ Research-v4 ‏977
سطرًا بتوليدها BP-1..61 وADD-1..24 وR-gates وDecision Pack هي المنجم الحقيقي المتبقي؛
research-notes+HANDOFF مُغطيان §RH(1)/(ب) بالكامل — تحقق الوكيل D بطلاقة كاملة للملفين):

| # | المصدر (Research-v4) | البند | الهبوط | الحالة |
|---|---|---|---|---|
| R-1 | §5.2/§8-C4/ADD-7 | حدود المضيف المتعلمة كاملة: 403-مؤكد يمنح الآخرين ≥1MB/2s · persistence ‏24h/site · climb-back بعد 60s · جدول per-host مشترك · تجاوز يدوي | 8-MASTER §5-أ-1 + §9.5-أ | كونتراكت (امتداد BP-1) |
| R-2 | §5.1/D1/ADD-5 | race-mode + جبّتان مزدوجتان + ramp/preempt planner + proptest byte-identity | 8-MASTER §7-4.1 + §9.5-أ | كونتراكت (Phase 2) |
| R-3 | BP-52 residual | تحصين الجسر: توقيع body/URL digest · client-verifies-server قبل إرسال URL/cookies · clock-skew سبب مسمى · per-user token/port · R13 السباح | ملحق BRIDGE-API V2 + 6-EXT §2 | كونتراكت (مكمّل D19) |
| R-4 | ADD-2/§16.1 | Pinned extension IDs في allowlist المضيف + المصافحة تحمل هوية/إصدار (تحقق الإعلان من المستودع قبل اقتباس الـID — §18.2) | ملحق BRIDGE-API V2 + Phase 4 | كونتراكت |
| R-5 | ADD-1/§16.1 | لا credential يتبع redirect عابر للأصل (F-001 AC-5) | 8-MASTER §5-أ-2 + §7-4.1 | كونتراكت |
| R-6 | BP-53/ADD-18 | أنبوب تعقيم أسماء موحد (أسماء محجوزة · ADS · نقاط/فراغات لاصقة · .. · مسارات طويلة · تصادم case) + FAT32/exFAT مسماة + corpus معادي R14 | 8-MASTER §5-أ-2 + §7 + engine_gate | كونتراكت |
| R-7 | BP-54/ADD-19 | دلالات HTTP: N workers = N اتصالات TCP · Content-Encoding×Range identity · HEAD-blocked → GET-minimal-range · تحقق Length/Range · IDN · hop-limit | 8-MASTER §7-4.1 + §11 + R15 | كونتراكت |
| R-8 | BP-39/C6 | Refresh download address: إيقاف رابط ميت · إعادة جلب الصفحة · If-Range استكمال · توكنات الاستعلام الموقعة كأسرار (BP-58) | 8-MASTER §5-أ-2 + 0-FULL §10 | كونتراكت |
| R-9 | BP-2/E1/ADD-3/8 | متانة المخزن: نسخ 3 أجيال (متبدلة فقط) · حجر .corrupt-* · ملف مقفول لا يُكتب | 8-MASTER §7-4.3 + Phase 2 | كونتراكت |
| R-10 | BP-10/§5.7 | DND popup-holding: Busy رباعي · self-initiated لا تُمسك · SETTLE pacing | 8-MASTER §10-ب P1 | بانتظار كلمة المالك |
| R-11 | §5.5/§16.1-5 | فشل تشفير الأسرار يرفض الحفظ بخطأ صادق — لا plaintext صامت | 8-MASTER §9.5-أ SecretStore | كونتراكت |
| R-12 | ADD-11/E2 | سلسلة QA عربية: 5 فحوص لغوية + لا تشكيل/لا محارف bidi + حارس CI للصفوف المراجعة | 8-MASTER §7-4.8 + Phase 1 | كونتراكت |
| R-13 | BP-48/ADD-16/D7 | Playwright E2E بمتصفح حقيقي بوابة إصدار | 6-EXT §12 + 0-FULL §10 + Phase 4 | كونتراكت |
| R-14 | BP-56/ADD-9 | provenance attestation لكل إصدار + سجل clean-room + CI term-scan (فشل على أسماء منافسين) | 8-MASTER §6-7 + 0-FULL §3 | كونتراكت |
| R-15 | BP-14/§5.8 | Held state وسط الطابور + صحو بمسح دعم per-OS + أسباب رفض معلنة + why_awake | 8-MASTER §5-أ-6/§5-ج + §10-ب | بانتظار كلمة المالك |
| R-16 | BP-3/§6 | شريط مراحل ما بعد المعالجة + صف Server (علم/RTT) + خريطة اتصالات | 8-MASTER §10-ب P1 + 9-GUI | بانتظار كلمة المالك (شكل UI) |
| R-17 | BP-49/D8/ADD-13 | شبكة When-finished ‏8 بطاقات + عدّاد 30s قابل للإلغاء | 8-MASTER §10-ب P1 | بانتظار كلمة المالك (شكل UI) |
| R-18 | BP-5/ADD-4 | سطح قواعد الالتقاط + Alt-bypass + تشخيص لكل قرار + cooldown | 6-EXT §15.7 + §13 + Phase 4 | بانتظار كلمة المالك (شكل UI — النصف fail-open قائم §13-1) |
| R-19 | §5.9/ADD-15 | طبقة اقتراح HF الذكية — gated بعد التوازي في v4 نفسه | §6-11 ملاحظة | بانتظار كلمة المالك (مثل الرباعية) |
| R-20 | BP-28 | سجل تنفيذ: ring ‏20k + ملف rotation | 8-MASTER §6-14/#dlg-stats | كونتراكت |
| R-21 | BP-51/22 | storage-behind-trait + تصنيفات هرمية + moves آمنة | جوهره قائم §7-4.3 + H-6 | مغطى |
| R-22 | §16.8 | بوابات R5–R16 (نافذة كهرباء · 403-self-limit · pairing-cooldown · updater-swap · origin-redirect · لقطات RTL · 10k-rows · سباح · أسماء معادية · دلالات HTTP · redaction) | 0-FULL §10 | كونتراكت (R16/R7 جزئيًا بالأساس + BP-58) |
| R-23 | §16.7 | ثوابت المنافسين مرجع فقط + أدوات العملية (provenance · مبررات معاملات · term-scan) | قانون §12-1 قائم + R-14 | مغطى/كونتراكت |
| R-24 | §16.10 | سTrail الحذف (UI_PLACEMENT + تقرير المرحلة) · حافة الوصولية (لا تحذف مكررات a11y مقصودة) · عائلة الأيقونات (لا أيقونتان لفعل واحد) | 8-MASTER §10-ج-4 | كونتراكت |
| R-25 | §5.12 | أنماط دائمة: UX يفشل مفتوحًا/الأمن لا · migration-respect · شرح كل تعطيل · golden-vector crypto (توقيع JS + تحقق Rust) | قانون 8-MASTER §16 + bridge suite | كونتراكت |
| R-26 | BP-30/Q6 | «حقبة التورنت عبر libtorrent» | — | **CONFLICTS-WITH-DECISION D6/D13** — لا يُستورد |
| R-27 | Q1/§5.3 | «منفذ ثابت 26472» | — | **CONFLICTS-WITH-PACKAGE-LAW** — BRIDGE-API §1 يثبت 7272 وD19 حسم التعارض |
| R-28 | §17.4/BP-61 | منافسو أساس 6-B (IDM/XDM/Gopeed…) — خيار بحثي | اقتراحات المالك 12.5 | لا يدخل خطة البناء |
| R-29 | §17.3 | pass تشكيل عربي/IME/قارئ شاشة ضمن بوابة Narrator للمرحلة 1 | 8-MASTER Phase 1 gate | كونتراكت |
| R-30 | C5 | ملف الجزء بـshare-mode lock (حماية من منظفات/AV) | 8-MASTER §5-أ-1 staging | كونتراكت |
| R-31 | BP-55/ADD-6 | حد سرعة على مستوى الطابور (مستوى ثالث) | 8-MASTER §9.5-أ token-bucket | كونتراكت |
| R-32 | C21 | أيقونة تراي أحادية تتبع وضع ألوان النظام | 8-MASTER §10-ب tray | كونتراكت |

(ج-2) بقايا AC من HANDOFF (أسطر كونتراكت صغيرة — أُضيفت v2.10-R4، تحقق الوكيل D بأسطر المصدر):

| # | المصدر (HANDOFF) | البند | الهبوط |
|---|---|---|---|
| AC-1 | F-001 AC-5 :501 | أوراق الاعتماد لنفس الأصل فقط على Range/redirects | = R-5 |
| AC-2 | F-002 AC-4 :535 | فحص بدء التشغيل محدود: metadata validator فقط — لا hash كامل عند الإقلاع | §7-4.1 + engine_gate AC |
| AC-3 | F-002 AC-7 :538 | preallocation بالكشف + رسائل أنظمة ملفات مسماة (FAT32/exFAT vs NTFS) | §5-أ staging/nospace |
| AC-4 | F-002 AC-9 :540 | suite حقن الانهيار (قتل خلال نوافذ write/fsync — كل ثانية عبر 30s) = R5 | 0-FULL §10 |
| AC-5 | F-003 AC-3 :569 | سياسة حد النافذة صريحة: pause-new-only أم pause-all | §5-ج |
| AC-6 | F-009 AC-3 :779 | لا plaintext-at-rest صامت + رفض حقول legacy وهجرة باتجاه واحد | §9.5-أ (= R-11) |
| AC-7 | F-010 AC-2 | تصدير/استعادة المخزن كاملًا (backup/restore) | §6-1/Phase 3 |
| AC-8 | F-013 AC-3 :919 | helper مبهم التوقيع = حجر لا تنفيذ أبدًا | §9.6-هـ D4 |
| AC-9 | F-015 AC-1 :987 | mismatch ⇒ خيار keep/quarantine | §5-ج When-done SHA-256 |
| AC-10 | F-019 AC-9 | CI pipeline self-test workflow | §6-7 supply-chain |
| AC-11 | F-030 note | FTP النصي غير مشفر — سطر توثيق صريح | §9.5-أ FTP |
المستبعد تكرارًا (مغطى أصلًا في §RH/الخارطة): DASH merge · gallery-dl/NIC/KillSwitch/GeoIP/IDM-import/DLC/
JDownloader · debrid/search-plugins/BT-power/IP-filters · Safari · TLS-fingerprint wreq · subtitles/MP3/trim/merge ·
auto-shutdown + run command · تفريغ المساحة · منع النوم · Win7 · 86 لغة — كلها بمواضعها في §11/§12/D8/D18.

---

## §R10 — مقارنة جولة دور المنفذ الحي (v2.10-R10 — 2026-12-03/04)

**أساس القسم:** أنماط متحقق منها في أبحاثنا (Research/R8 · Research/R9 — كل مصدر
فُتح فعليًا) + المواصفات الرسمية المفتوحة (بروتوكول Chrome Native Messaging
الموثق — 4-byte LE + JSON بسقف 1MiB — وShell_NotifyIconW توثيق Win32). ما لم
يُوثق لدى منافس لا يُنسب إليه هنا (قانون الصدق نفسه).

| # | النمط | عند المنافسين | عندنا بعد R10 | المرجع الداخلي |
|---|---|---|---|---|
| C-R10-1 | إيقاف التطبيق من الواجهة البعيدة | qBittorrent WebUI يحمل زر shutdown للمثيل الحي | `POST /app/exit` موقّع HMAC يهبط به العاملون Paused بالjournal ثم exit 0 خلال ≤6s مقيسة — لا قتل أبدًا | BRIDGE-API §R10 · L65 |
| C-R10-2 | بدء مخفي/تراي على سطح المكتب | qBittorrent يوثق start minimized إلى التراي (سلوك سطح مكتب كلاسيكي) | `serve --tray`: تراي Windows حقيقي (أيقونة مضمّنة + قائمة افتح مجلد التنزيلات/Exit + إعادة الإضافة على TaskbarCreated) · وغير Windows daemon setsid بpidfile — معلن بصدق في /ping كhidden | tray_win.rs · L62 |
| C-R10-3 | إيقاظ التطبيق من الإكستنشن | أنماط NMH القياسية عند إضافات التنزيل (الاستيقاظ عبر native host مسجل) | مضيف كامل: install-native-host يكتب manifests حقيقية (chrome/edge/firefox) + launchers · الإكستنشن ترسل {"cmd":"wake"} وترصد started/running مقاسًا · fallback ‏afraim72://wake عبر install-protocol (registry/.desktop) | nativehost.rs · L66/L67 |
| C-R10-4 | شارة فوق كل فيديو | نمط إضافات التقاط الفيديو (شارة لكل مشغل) — غير موثق في المشاريع الخمسة نفسها كسطح دائم | a72_overlay: شارة فوق كل فيديو مرئي (≤8 · shadow roots · ثابتة بلا إزاحة تخطيط · isTrusted فقط · blob آخر حل بصدق) — مثبتة حيًا في كروم بفجوة 6px مقيسة | a72_overlay.js · إثبات L-UI |
| C-R10-5 | إضافة للطابور بلا تشغيل | زر «Add paused» قياسي في عملاء التورنت | /add ‏queue:true يهبط Paused بالjournal والجواب يحمل paused:true | r10_gate G3 · L63 |
| C-R10-6 | ترجمة ملاصقة للتنزيل | سطح مفقود في المشاريع الخمسة الموثقة | /add srt بالمحتوى يكتب sidecar حقيقيًا قبل الجواب (فشل = 400 مسمى) — سلوك صادق لا وعد | r10_gate G4 · L64 |

**الخلاصة:** R10 يغلق فجوة «سطح المكتب الحي» (تراي/إيقاظ/خروج) التي كانت غائبة
كليًا عن قلب Rust، ويجعل كل عنصر UI جديد مربوطًا بسلك مقيس — لا زر واحد بلا
وظيفة فعلية (تدقيق D1/D2 + إغلاق E/K موثق في 9-GUI-12).
