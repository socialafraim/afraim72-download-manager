# LICENSE-WALL-R3 — جدار توزيع الرخص (ملخص مستقل)

- **الجولة:** AFRAIM72 v2.10-R3 — **الوكيل:** R3-LIC (مدقق الرخص والمصدرية) — **التاريخ:** 2026-12-04
- **النطاق:** كل اعتماديات `RUST/Cargo.lock` = **415 crate طرفًا ثالثًا** (القفل يحوي 419 = 415 + 4 كراتين المشروع: afraim72-cli/core/ui/webui @2.13.0).
- **المرجع الأم:** `WORK/THIRD-PARTY.md` (§4.1 طبقة A = 171 · §4.2 طبقة B = 223 · §4.3 طبقة C = 21 مُحسَمة في هذه الجولة).
- **القاعدة:** §12.2 — كل crate تُحسم رخصتها بأدلة من السجل/الحزمة لا تخمينًا.

---

## 1) نتيجة الجولة في سطر واحد

**حُسمت الرخص الـ 21 «غير المحسومة» كلها — الجرد الآن 415/415 محسومًا بدليل، وصفر copyleft قوي.**

| الحالة | قبل R3-LIC | بعد R3-LIC |
|---|---|---|
| محسومة بدليل (A + B) | 394 | 394 (دون تغيير) |
| محسومة بحزم المنشور + API (كانت C) | 0 | **21** |
| غير محسومة | 21 | **0** |

**تحقق سلامة الأدلة (طبقة C):** نُزّلت حزم المنشور `.crate` من `static.crates.io` للكراتين الـ 21، و**sha256 لكل حزمة يطابق حرفيًا حقل `checksum` في `Cargo.lock` للمشروع (21/21)** — أي أن ما فُحص هو بالضبط ما يبني به المشروع. لكل كرينة فُحص: حقل `license` في manifest الحزمة المنشورة + ملفات الرخصة الفعلية داخلها + استجابة `crates.io/api/v1/crates/<name>/<ver>` (الأدلة الثلاثة متطابقة في الـ 21 كلها). البصمات والتوثيق الكامل: `THIRD-PARTY.md` §4.3 والمرفق أ.

**تحقق تطابق الجرد:** صفوف THIRD-PARTY.md الـ 415 ⟷ مدخلات Cargo.lock الـ 415 مطابقة اسمًا وإصدارًا 1:1 (بعد استثناء كراتين المشروع الأربع) — لا انحراف بين الوثيقة والقفل.

---

## 2) جدار التوزيع — العائلة · العدد · أمثلة · الحكم داخل منتج Apache-2.0

| # | العائلة (SPDX الموحّد) | العدد | أمثلة | حكم التوزيع داخل منتج Apache-2.0 |
|---|---|---|---|---|
| 1 | MIT OR Apache-2.0 | **329** | tokio 1.54.1، serde 1.0.229، wry 0.54.4 (+ R3: android_system_properties، web_atoms، jni-sys-macros)؛ يشمل 11 بصيغة `MIT/Apache-2.0` و11 بصيغة `Apache-2.0 OR MIT` | ✅ مباشر — خيار Apache-2.0 متاح في كل صف |
| 2 | MIT فقط | **33** | openssl-sys 0.9.118، redox_users 0.5.3، zip 2.6.1 (+ R3: dom_query، fax، libredox، libxdo، libxdo-sys) | ✅ مباشر |
| 3 | Unicode-3.0 | **18** | عائلة ICU4X كاملة: icu_* (8) + zerovec/zerofrom/yoke/zerotrie/litemap/tinystr/writeable/potential_utf ومشتقاتها | ✅ مباشر — رخصة Unicode مسامحة ومصمّمة متوافقة مع Apache-2.0 |
| 4 | MPL-2.0 | **5** | cssparser 0.36.0، cssparser-macros 0.6.1، selectors 0.36.1، option-ext 0.2.0، dtoa-short 0.3.5 (R3) | ⚠️ مشروط — copyleft ضعيف file-level (انظر §3) |
| 5 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | **4** | rustix 1.1.6، linux-raw-sys 0.12.1، wasip2 1.0.4+wasi-0.2.12 (R3)، wit-bindgen 0.57.1 (R3) | ✅ مباشر — خيار Apache-2.0 الصافي متاح دون الحاجة إلى الاستثناء |
| 6 | Apache-2.0 فقط | **4** | openssl 0.10.82، zopfli 0.8.4، sync_wrapper 1.0.2، gethostname 1.1.0 (R3) | ✅ مباشر |
| 7 | Unlicense OR MIT | **3** | aho-corasick 1.1.5، byteorder 1.5.1، memchr 2.8.3 | ✅ مباشر (Unlicense = ملكية عامة) |
| 8 | MIT OR Apache-2.0 OR Zlib | **3** | miniz_oxide 0.9.1، zune-core 0.5.4 (R3)، zune-jpeg 0.5.15 (R3) | ✅ مباشر |
| 9 | BSD-3-Clause فقط | **3** | zstd 0.13.6، zstd-safe 7.4.2، subtle 2.6.1 | ✅ مباشر |
| 10 | BSD-3-Clause OR Apache-2.0 | **2** | moxcms 0.8.1 (R3)، pxfm 0.1.30 (R3) | ✅ مباشر |
| 11 | Zlib فقط | **2** | zlib-rs 0.6.9، foldhash 0.2.0 (R3) | ✅ مباشر |
| 12 | BSL-1.0 (Boost) فقط | **2** | clipboard-win 5.4.3 (R3)، error-code 3.4.0 (R3) | ✅ مباشر — رخصة Boost مسامحة تمامًا |
| 13 | مفردات مسامحة (7 كراتين) | **7** | adler2 (0BSD OR MIT OR Apache-2.0) · constant_time_eq (CC0-1.0 OR MIT-0 OR Apache-2.0) · ryu (Apache-2.0 OR BSL-1.0) · unicode-ident ((MIT OR Apache-2.0) AND Unicode-3.0) · zerocopy (BSD-2-Clause OR Apache-2.0 OR MIT) · zstd-sys (BSD-3-Clause AND BSD-2-Clause) · libloading (ISC) | ✅ مباشر — كل فروعها مسامحة (حتى تركيبات AND كلها بين رخص مسامحة) |
| **المجموع** | | **415** | | **أ = 410 · ب = 5 · ج = 0** |

> ملاحظة أمانة: بعض الرخص تُعرض في هذا الجدول بصيغتها الموحّدة (مثلاً `Apache-2.0 OR MIT` تُحتوى تحت صف `MIT OR Apache-2.0`)؛ القيم الأصلية SPDX لكل كرينة مسجّلة حرفيًا في THIRD-PARTY.md §4.

---

## 3) الكوبايلفت — قائمة صريحة

### (ج) copyleft قوي (GPL / AGPL / LGPL بلا استثناء) — **لا يوجد (0)**

لا GPL ولا AGPL ولا LGPL ولا EUPL/SSPL ولا أي رخصة copyleft قوية في الجرد كله. **لا crate غير متوافق مع Apache-2.0 للتوزيع الثنائي، فلا بدائل مطلوبة ولا إزالات.**

### (ب) copyleft ضعيف / مشروط — **5 كراتين، كلها MPL-2.0**

| الكرينة | الإصدار | مصدر الرخصة | الالتزام الفعلي |
|---|---|---|---|
| `cssparser` | 0.36.0 | طبقة B (crates.io) | لا التزام يتفعّل عند الربط كما هي؛ يكفي تضمين نص MPL-2.0 في إشعارات التوزيع |
| `cssparser-macros` | 0.6.1 | طبقة B (crates.io) | كما فوق |
| `selectors` | 0.36.1 | طبقة B (crates.io) | كما فوق |
| `option-ext` | 0.2.0 | طبقة B (crates.io) | كما فوق |
| `dtoa-short` | 0.3.5 | **حُسمت R3-LIC**: manifest الحزمة (`license="MPL-2.0"`) + ملف `LICENSE` («Mozilla Public License Version 2.0») + API | كما فوق |

**حكم MPL-2.0:** copyleft محصور بنطاق الملف — يُلزم فقط بإتاحة مصدر الملفات المعدّلة من كود MPL نفسه، ولا يلوث باقي المشروع ولا يغيّر رخصة AFRAIM72 (Apache-2.0). الاستخدام كاعتمادية غير معدّلة عبر Cargo مستوفٍ للالتزام.

---

## 4) الـ 21 المحسومة في هذه الجولة (جدول الحسم)

| الكرينة | الإصدار | الرخصة المحسومة | الدليل (R3-LIC) | الثقة |
|---|---|---|---|---|
| `android_system_properties` | 0.1.7 | MIT OR Apache-2.0 | manifest + LICENSE-APACHE + LICENSE-MIT + API | عالية |
| `clipboard-win` | 5.4.3 | BSL-1.0 | manifest + API (لا ملف LICENSE داخل الحزمة — مسجَّل كأمانة) | عالية |
| `dom_query` | 0.27.0 | MIT | manifest + LICENSE («MIT License, © 2023 Mykola Humanov») + API | عالية |
| `dtoa-short` | 0.3.5 | MPL-2.0 | manifest + LICENSE («Mozilla Public License Version 2.0») + API | عالية |
| `error-code` | 3.4.0 | BSL-1.0 | manifest + LICENSE («Boost Software License – Version 1.0») + API | عالية |
| `fax` | 0.2.7 | MIT | manifest + LICENSE (نص MIT، © 2021 The pdf-rs contributers) + API | عالية |
| `foldhash` | 0.2.0 | Zlib | manifest + LICENSE (نص zlib، © 2024 Orson Peters) + API | عالية |
| `gethostname` | 1.1.0 | Apache-2.0 | manifest + LICENSE (نص Apache-2.0 كامل) + API | عالية |
| `jni-sys-macros` | 0.4.1 | MIT OR Apache-2.0 | manifest (jni-rs/jni-sys) + API (لا ملف LICENSE داخل الحزمة — مسجَّل كأمانة) | عالية |
| `libappindicator` | 0.9.0 | Apache-2.0 OR MIT | manifest + LICENSE-APACHE + LICENSE-MIT + API | عالية |
| `libappindicator-sys` | 0.9.0 | Apache-2.0 OR MIT | manifest + API (لا ملف LICENSE داخل الحزمة — مسجَّل كأمانة) | عالية |
| `libredox` | 0.1.25 | MIT | manifest + LICENSE («MIT License, © 2023 4lDO2») + API | عالية |
| `libxdo` | 0.6.0 | MIT | manifest + LICENSE («The MIT License (MIT)») + API | عالية |
| `libxdo-sys` | 0.11.0 | MIT | manifest + LICENSE («The MIT License (MIT)») + API | عالية |
| `moxcms` | 0.8.1 | BSD-3-Clause OR Apache-2.0 | manifest + LICENSE.md (BSD-3-Clause، © Radzivon Bartoshyk) + LICENSE-APACHE.md + API | عالية |
| `pxfm` | 0.1.30 | BSD-3-Clause OR Apache-2.0 | manifest + LICENSE.md (BSD-3-Clause، © Radzivon Bartoshyk) + LICENSE-APACHE.md + API | عالية |
| `wasip2` | 1.0.4+wasi-0.2.12 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | manifest + LICENSE-APACHE + LICENSE-Apache-2.0_WITH_LLVM-exception + LICENSE-MIT + API | عالية |
| `web_atoms` | 0.2.6 | MIT OR Apache-2.0 | manifest + LICENSE-APACHE + LICENSE-MIT + API | عالية |
| `wit-bindgen` | 0.57.1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | manifest + LICENSE-APACHE + LICENSE-Apache-2.0_WITH_LLVM-exception + LICENSE-MIT + API | عالية |
| `zune-core` | 0.5.4 | MIT OR Apache-2.0 OR Zlib | manifest + LICENSE-APACHE + LICENSE-MIT + LICENSE-ZLIB + API | عالية |
| `zune-jpeg` | 0.5.15 | MIT OR Apache-2.0 OR Zlib | manifest + LICENSE-APACHE + LICENSE-MIT + LICENSE-ZLIB + API | عالية |

لا تخمين في أي صف أعلاه: كل الأدلة الثلاثة (manifest منشور، ملفات الرخصة داخل الحزمة، استجابة API) متطابقة، والحزم نفسها مطابقة بايتيًا لقفل المشروع (sha256 ⟷ `Cargo.lock` checksums، 21/21).

---

## 5) الخلاصة

1. **415/415** كرينة محسومة الرخصة بدليل — صفر «غير محسوم».
2. جدار التوزيع أمام منتج Apache-2.0: **410 متوافقة مباشرة (أ) · 5 مشروطة MPL-2.0 (ب) · 0 copyleft قوي (ج)**.
3. الالتزامات التوزيعية الوحيدة: تضمين إشعارات MPL-2.0 للكراتين الخمس (§3) + الحفاظ على وثيقة THIRD-PARTY محدّثة مع أي تعديل مستقبلي على `Cargo.lock`.
4. التوثيق الأم لكل صف (بما فيه بصمات sha256 الـ 21): `WORK/THIRD-PARTY.md` §4.3 (الحسم + المرفق أ) و§4.4 (جدار التوزيع).
