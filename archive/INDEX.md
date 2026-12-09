# archive/INDEX.md

هذا المجلد يحفظ ما سبق من عمل المشروع: نسخ قديمة، نماذج أولية، وتجارب. **لا شيء هنا يُبنى، ولا يُشحن، ولا يُعتبر مصدراً للحقيقة.** المرجع الوحيد لكل سطح هو ما تشير إليه خانة "المرجع اليوم".

القاعدة عند أي شك: إن كان الملف داخل `archive/` فلا تقرأه إلا لتعرف تاريخ القرار، واذهب دائماً إلى المسار المرجعي المذكور بجانبه.

| # | ما في الأرشيف | ما هو | من أي جولة | المرجع اليوم |
|---|---|---|---|---|
| 1 | `7-EXTENSIONS-PACKAGE/` | إضافة المتصفح v**2.4.1** (chrome + firefox، 27 ملفاً + `README-V2-NOTE.md`) — النسخة المستعادة من v1، وهي تخالف نموذج §0 عمداً. | v1 المستعادة (قبل v2.6.0) | `14-EXTENSION-2.6.0/` — والتسليم الفعلي `RUST/installer/extension/2.6.0/` |
| 2 | `12-EXTENSION-MV3/` | بناء MV3 كامل، لكنه **بناء مختلف برقم الإصدار نفسه**: `manifest_version: 3` و`version: 2.6.0`، والاسم "AFRAIM72 Connector" (لا "AFRAIM72 Connector 2.6")، وفيه `options.html` وليس فيه `content.js` ولا `link_filter.js`. | v2.10 completion + إضافات R10 | `14-EXTENSION-2.6.0/` — والتسليم الفعلي `RUST/installer/extension/2.6.0/` |
| 3 | `5-LIVE-PROTOTYPE-AFRAIM72-UI.html` | النموذج الحيّ الأول: ملف واحد 276 KB، مُعلَن كمرآة v1 لنموذج الطقم، ويختلف عن نسخة الطقم في سطور التحرير المعلنة فقط (7-DELTA §C9/§K-C9 · §J · §L · §N · §O). | v1 | `RUST/web/` |
| 4 | `13-RUST-LIVE-EXPERIMENT/` | أول منفذ Rust حيّ: 59 ملفاً منها 35 ملف `.rs`، بـ`Cargo.toml` و`Cargo.lock` خاصين، وكرَيتان باسمَي `afraim72-core` و`afraim72-cli`، ومجموعة وحدات قديمة تماماً (`batch.rs`, `engine.rs`, `httpdl.rs`, `hls.rs` …) لا تشبه وحدات اليوم (`download_engine.rs`, `segment_pump.rs`, `torrent_manager.rs` …). | v2.10-R5 → R6 → R7 → R8 → R9 | `RUST/crates/afraim72-core` و`RUST/crates/afraim72-cli` |
| 5 | `webui-test/` | بناء أقدم وأكبر من طقم الويب: `index.html` + `app.js` (1124 سطراً) + `bridge-real.js` (**1741** سطراً، مقابل 1515 في الحقيقي) + `BUTTON-AUDIT.md` الذي يسمّي `webui-test/index.html` "the merged kit build". | قبل v2.18.x (طقم الواجهة الأصلي) | `RUST/web/` — ملفاته الأربعة: `index.html`, `bridge-real.js`, `desktop.js`, `wiring.js` |

---

## قواعد دخول الأرشيف

1. **`13-RUST-LIVE-EXPERIMENT/source/` يدخل بلا `Cargo.toml` وبلا `Cargo.lock`.** يُقرأ ولا يُبنى. السبب في القسم التالي.
2. **`webui-test/` يدخل باسم لا يحلّ إلى شيء**: لا `index.html` ولا `bridge-real.js` في جذره، بل مثلاً `webui-test/app.js` و`webui-test/kit-index.html.orig`. الملفان الحاليان بنفس اسمَي الملفين المشحونين.
3. **`12-EXTENSION-MV3/` يبقى كما هو للقراءة**، لكن لا يُعاد توليده ولا يُنسخ إلى `RUST/installer/extension/` أبداً. النسخة المشحونة تُولَّد من `14-EXTENSION-2.6.0/` فقط.
4. **`RUST/installer/extension/2.6.0/` يبقى في الشجرة لأنه مسار المحرك عند التشغيل من المصدر، لكنه ليس مصدراً.** يجب أن يطابق `14-EXTENSION-2.6.0/` حرفياً ما عدا `tests`، ويفرض ذلك اختبار `the_installer_extension_copy_matches_its_single_source` في `RUST/crates/afraim72-core/tests/repo_hygiene.rs` الذي يعمل في CI — أي انحراف يُفشل البناء بدل أن يُشحن صامتاً.

## ما يجب أن يُصلَح في نفس الـcommit الذي ينقل هذه الملفات

| الموضع | النص الحالي | الصواب |
|---|---|---|
| `README.md:61` | «`webui-test/` كِت الواجهة الأصلي + تدقيق الأزرار (**المصدر الذي نُسخ منه `RUST/web`**)» | عكس الاتجاه: `RUST/web/` هو المشحون، و`webui-test/` سلفه الأقدم. بعد الأرشفة: «نسخة أقدم من الطقم، محفوظة في `archive/`» |
| `6-EXTENSIONS-GUIDE.md:800` | «بناء «اعملهم» (§15.11-ب): `12-EXTENSION-MV3/` — البناء الحقيقي كاملًا» | البناء الحقيقي اليوم `14-EXTENSION-2.6.0/`؛ 12 نسخة أقدم برقم الإصدار نفسه |
| `RUST/PORTING_STATUS.md:154` | يذكر `afraim72-ui.exe` كثنائي مشحون | الاسم لم يعد موجوداً: الثنائي `afraim72.exe` (v2.18.1)، والـCI يفشل إن غاب |
| `README.md:13` | «~409 اختبار Rust» | المجموعة الآن ~710 |

## تعارض الأسماء — ما يجعل المستودع يكذب على من يقرأه

هذه مسارات في الشجرة الحالية تعيد استخدام اسم تستخدمه البناءات الحقيقية. كل واحد منها قادر على أن يُبنى أو يُنسخ أو يُقرأ بالخطأ:

| النوع | الاسم | أين يتكرر | الأثر |
|---|---|---|---|
| **اسم حزمة** | `afraim72-core` | `RUST/crates/afraim72-core` · `13-RUST-LIVE-EXPERIMENT/source/afraim72-core` | كرَيتان بنفس الاسم، مجموعة وحدات مختلفة، ونسخة قديمة بثماني جولات |
| **اسم حزمة** | `afraim72-cli` | `RUST/crates/afraim72-cli` · `13-RUST-LIVE-EXPERIMENT/source/afraim72-cli` | كذلك |
| **اسم ثنائي** | `afraim72` | `RUST/crates/afraim72-ui/Cargo.toml` (القشرة المكتبية، المشحونة) · `13-RUST-LIVE-EXPERIMENT/source/afraim72-cli/Cargo.toml` (أداة سطر أوامر قديمة) | **الأخطر**: بناء الشجرة القديمة يُنتج `afraim72.exe` — نفس اسم الثنائي الرئيسي في المثبت — وهو برنامج مختلف تماماً |
| **اسم ملف** | `index.html` | `RUST/web/index.html` · `webui-test/index.html` | فتح الخطأ يعني تعديل طقم غير مشحون |
| **اسم ملف** | `bridge-real.js` | `RUST/web/bridge-real.js` (1515 سطراً) · `webui-test/bridge-real.js` (1741 سطراً) | الأكبر هو الأقدم |
| **اسم ملف** | `manifest.json` | `14-EXTENSION-2.6.0/{chrome,firefox}` · `7-EXTENSIONS-PACKAGE/{chrome,firefox}` · `12-EXTENSION-MV3/chrome` · `RUST/installer/extension/2.6.0/{chrome,firefox}` | سبعة ملفات، ثلاثة منها بإصدار 2.6.0 |
| **اسم ملف** | `Cargo.lock` | `RUST/Cargo.lock` · `13-RUST-LIVE-EXPERIMENT/source/Cargo.lock` | قفلان لشجرتين مختلفتين |

**حاجز مقترح في CI** يمنع تكرار هذا الصنف مستقبلاً:

1. `cargo metadata --no-deps` على `RUST/` يجب أن يُرجع أربعة أسماء حزم فقط: `afraim72-core`, `afraim72-cli`, `afraim72-ui`, `afraim72-webui`.
2. خطوة `grep` تفشل إن وُجد أي `Cargo.toml` خارج `RUST/` يحتوي `name = "afraim72-` .
3. خطوة تفشل إن وُجد أكثر من `bridge-real.js` واحد أو أكثر من `index.html` واحد خارج `archive/`.

هذه ثلاث خطوات رخيصة تمنع أن يعود المستودع إلى الحالة التي أوصلته إليها.

## تاريخ الملف

كُتب عند تجهيز رفع المشروع إلى GitHub، بعد مراجعة الشجرة عند `e46eab8`. يُحدَّث إن أُضيف عنصر جديد إلى `archive/`، ويُذكر معه من أي جولة ومرجعه اليوم.
