# AFRAIM72-V2.15-ROUND-REPORT — تقرير جولة v2.10-R6 (2026-12-05 · workspace 2.17.0)

> السويت النهائي: **712 passed / 0 failed / 2 ignored** (أساس R5: 707/0/2 — الفرق +5 اختبارات التراي النقية؛ اختبارات tray_win الستة compile-gated على ويندوز كما سلفًا). التشكيل: جلسة موثقة واحدة بموجات W0..W3 (START-WAVES-R6.md) — بلا تواقيع مُختلقة. الدورات الثلاث: ROUND-CYCLES-R6.md. أدوار R5 الست: ROLES-COVERAGE-R5.md (6/6 كاملة بالغطاء المسمى).

## بنود المالك الثمانية — كل بند بحالته النهائية

| # | البند | الحالة | الدليل |
|---|---|---|---|
| 1 | **دمج موجه من أرشيف 13-RUST-LIVE-EXPERIMENT** | **✓ منفذ بالحرفية المطلوبة** | **لا دمج wholesale** — nativehost.rs الأرشيفي: الحي `native_launch_host.rs` أحدث (2026-12-05T02:42Z مقابل 20:09Z) ويغطي عقود الأرشيف زائد ShowRequested/host_main — **سطر فروق واحد** في تصحيحات المقارنة R6 · **فجوة التراي نقلت فقط**: `tray_win.rs` (من الأرشيف) خلف `cfg(windows)` في serve — أيقونة Shell_NotifyIconW (installer/assets/afraim72.ico) + قائمة **إظهار/إخفاء/خروج** بأفعال حقيقية (إظهار = واجهة UI المحلية بنقرة المستخدم فقط · إخفاء = إخفاء كونسول serve · خروج = ExitRequested نفس مسار /app/exit) + fallback `--tray` الصادق **بلا تغيير** على غير ويندوز + **اختبارات وحدة للقائمة والأفعال**: 5 نقية (لينكس أخضر) + 6 compile-gated ويندوز خلف `#[cfg(all(test, windows))]` كما سلفًا — T-106 · **GATE-R10.log غير موجود → الغياب مسجل نهائيًا والبند مغلق** (evidence/gate-r10-absence.md؛ بحث شامل صفر ملفات + لا مجلد verification/ في الأرشيف أصلاً؛ لا ملف مُختلق) |
| 2 | إصلاح خلاصة الفجوات (تقسيم متداخلة-صفر) | **✓ أعيد البناء بالتحقق الآلي** | جدول جديد: KEEP **85** · IMPROVE **7** · ADD **13** · **prepared/not-started 3 (106/107/108 — الدلو الرابع بأمرك)** · بانتظارك **7** — **المجموع 115، صفر تداخل، صفر صف بلا حالة، كل رأس مطابق لسطره** (التحقق آلي داخل سكربت البناء) — والتحويلات عن R5 مسماة حرفيًا (97→IMPROVE · 50·82→بانتظارك · 64 دلو واحد · 87·67·69 أضيفوا) مع إثبات تداخلات الجدول القديم وإسقاطاته |
| 3 | جدول تغطية أدوار R5 | **✓ منشور** | ROLES-COVERAGE-R5.md — لكل ثلاثية من الست: من وقّع E/V/C بالاسم والتاريخ، **ومن غطى الدور الناقص بالاسم والدليل** (XR-A→V(TR-B) · XR-C→V(TR-C)+V(TR-F) · XR-D→C(TR-D) · XR-E+XR-S→C(TR-E) · الإصلاح/الاحتياط→E) — القاعدة مطبقة: **6/6 كاملة، صفر دور يافع بلا غطاء موثق** |
| 4 | تطابق أعداد الاختبارات | **✓ العدد الدقيق منشور** | **707−517 = 190 بالضبط** (قابل للتشغيل) = **192 اسمًا فريدًا جديدًا − 2 retired/renamed** (app_exit_publishes_event_and_answers_honestly · hide_to_tray_publishes_event_and_answers_honestly — استُبدلا بنسخ محدثة بأسماء جديدة) · **التوزيع: 111 داخل صفوف T-075..T-105 · 81 خارجها** (منها 4 في نثر تقرير R5 فقط و**77 غير مسماة في أي وثيقة R5** — فجوة توثيق معلنة بصدق والقائمة الكاملة بالأسماء: evidence/net-new-tests-R5.txt داخل الحزمة) — «~140» لم تكن مقاسة؛ القياس قابل لإعادة التشغيل (scripts/r6_test_count.py) |
| 5 | provenance كود AB-DM | **✓ سطر في رأس المقارنة + المرفق** | «منزّل حرفيًا من GitHub»: `codeload.github.com/amir1376/ab-download-manager/tar.gz/refs/tags/v1.11.4` · **sha256** `d3295449aea970f9851b8b48cf2d32f05418cb697dbc3fb438f907e91bd3256b` · **المسار في بيئتي** `/home/z/my-project/afraim/WORK/r5-orders/_fetch_cache/abdm-v1.11.4.tar.gz` — والملف **مرفق للمالك**: `download/R6/r5-orders/ab-dm-idm-columns.md` وداخل الحزمة `r5-orders/` |
| 6 | الكانونية | **✓ سطر واحد في 0-START وUnified** | «**14-EXTENSION-2.6.0 هي شجرة الشحن** (manifest 2.6.0)؛ **12-EXTENSION-MV3 أرشيف تاريخي لا يُشحن**» — في رأس 0-START-HERE-V2.md ورأس Unified (§9) وبصيغة DELTA K4 |
| 7 | النشر الدوري | **✓ نُفذ كما في R5** | تقارير موجية بعد كل موجة (W0..W3 — START-WAVES-R6.md) بلا انتظار، والرد النهائي = «ماذا فعلت» كاملًا |
| 8 | ثوابت | **✓ كل الملفات + البصمة خارجها** | 0-START · Unified · DELTA K1-K4 · TEST-MATRIX (T-106..T-108) · RECONCILIATION · AGENT-ROSTER §4 · PROGRESS_LOG · SUGGESTIONS · MAIN-WORK — كلها ختم R6/2.17.0 · **الحزمة v2.15 والبصمة خارجها** (v2.15-SHA256.txt) · **المعلق المسمى باقٍ بصدق بلا فتح:** AR-14/AR-22 · sequential D13 · PeX الدمج الإنتاجي · S-19..S-23 |

## تغييرات الكود في R6 (القائمة الكاملة — الشجرة الحية)

1. `crates/afraim72-webui/src/tray_win.rs` — **جديد**: الوحدة الموجهة لويندوز (Shell_NotifyIconW + القائمة + الأفعال + 6 اختبارات compile-gated).
2. `crates/afraim72-webui/src/main.rs` — `mod tray` النقي + نقطة `tray_win::spawn_tray` بعد بناء ناقل الأحداث + تحديث تعليقات الصدق (R5→R6) + تحديث اختبار العقد `hidden_mode_does_not_attempt_to_open_a_browser` لعقد R6 + 5 اختبارات نقية جديدة.
3. `crates/afraim72-webui/Cargo.toml` — `[target.'cfg(windows)'.dependencies] windows-sys 0.61` (موجود في Cargo.lock 0.61.2 أصلاً — لا crate جديد).
4. `Cargo.toml` — workspace **2.17.0** (R6 stamp).
5. `installer/BUILD-ON-WINDOWS.ps1` — الثوابت: 712 tests · workspace 2.17.0 · portable **v2.15** (والنسخة في جذر الحزمة مطابقة بايت-ببايت).

## الاختبارات الجديدة في R6 (بأسمائها — من البوابة الخضراء 712/0/2)

لينكس (5): `tray_menu_items_are_exactly_the_owner_named_three_commands` · `tray_actions_map_from_the_three_menu_ids_and_refuse_unknowns` · `tray_show_action_builds_the_local_ui_url_and_nothing_else` · `tray_tip_fits_the_notifyicondata_128_char_buffer` · `tray_wide_vec_is_nul_terminated_utf16_that_round_trips` — ويندوز compile-gated (6): `tray_menu_is_exactly_the_owner_named_three_commands` · `tray_menu_labels_encode_as_nul_terminated_utf16_for_appendmenuw` · `tray_icon_bytes_carry_the_ico_signature_of_the_shipped_asset` · `tray_exit_action_publishes_the_same_exit_event_as_the_bridge_rpc` · `tray_show_action_carries_the_local_ui_url_only` · `tray_hide_action_targets_nothing_when_there_is_no_console` + عقد الصدق المحدّث `hidden_mode_does_not_attempt_to_open_a_browser`.

## الحزمة النهائية

- الاسم: `AFRAIM72-ALL-IN-ONE-V2-v2.15.zip` — RUST داخلها مطابق للشجرة الحية (diff فارغ + شهادات sha256 — MAIN-WORK-DEFINITION §2 R6) · أرقامها النهائية في `v2.15-SHA256.txt` **خارج الحزمة** وفي VERIFY-LOG.txt داخلها.
