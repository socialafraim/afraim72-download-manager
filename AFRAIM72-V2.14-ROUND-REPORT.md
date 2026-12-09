# AFRAIM72-V2.14-ROUND-REPORT — تقرير جولة v2.10-R5 (2026-12-05 · workspace 2.16.0)

> السويت النهائي: **707 passed / 0 failed / 2 ignored** (أساس R1: 281 · R2: 306 · R3: 343 · R4: 517 · R5: 729 أثناء الموجة ثم 707 بعد تقاعد 22 سطر اختبار مكرر بإزالة shims مزدوجة — التفصيل الصادق في TEST-MATRIX ملاحظة الترقيم). الأسطول: **25 وكيلًا فريدًا موثقًا** (AGENT-ROSTER.md). الدورات الثلاث: ROUND-CYCLES-R5.md.

## ما هبط في R5 (بنود المالك 1-16 — كل بند بحالته النهائية)

| # | البند | الحالة | الدليل |
|---|---|---|---|
| 1 | تورنت متعدد الملفات (فجوة Sintel) | **✓ منفذ** | torrent_files.rs (safe_join يرفض traversal/symlink/ازدواج/تصادم قبل أي كتابة · flush layout كامل · read_piece يمتد عبر ملفين: piece1 = alpha 3616 + beta 12768) + set_files_priority + سرب libtorrent 2.1.3 متعدد الملفات: infohash 139c408b… وملفان SHA-256 MATCH وskip/unskip محترم + صف المقارنة 101 + S-15 — T-075 |
| 2 | أسرار عند الراحة | **✓ منفذ بالحرفية المطلوبة** | سجل «قبل» حرفيًا («علامة/تشويش — ليس تشفيرًا على Linux») في المقارنة:33/:49 + **بعدها**: a72enc:v1 = AES-256-CBC + HMAC-SHA256 encrypt-then-MAC + مفتاح 32B OS-RNG **0600 مربوط بالجهاز** (machine-id مقصوص باختبار مثبت) + اختبار أن المخزن لا يحوي كلمة السر نصًا + نسخة بايثون مستقلة فكّت عينة حقيقية 4/4 — DPAPI ويندوز فعلي بالكود (compile-only اختبارًا مؤجلًا بقرارك) — T-076 |
| 3 | بنود المصفوفة الـ18 + المتابِعات + 43-46 + قرار md5 | **✓ كلها منقولة** | جدول RECONCILIATION قسم R5 — كل صف حُدث بعد هبوطه — T-077..T-105 |
| 4 | حزمة R10 لم تصل → بنود 37-42 + إكستنشن 2.6.0 | **✓ منفذ** | 37/39/40/41/42 كاملة + manifest 2.6.0 للمتصفحين + 76 فحصًا ساكنًا PASS + smoke حي — T-089..T-093 |
| 5 | AR-16/17 e2e فعلي لا «متحقق بالقراءة» | **✓ منفذ** | `e2e_on_complete_pipeline_extracts_a_real_zip_after_download` + tar_gz + النفي — استخراج حقيقي على القرص بايت-بماطق — T-104 |
| 6 | INSPECTION-LEDGER من الحزمة النهائية + حالة قراءة + فجوة 49-vs-62 | **✓ منفذ** | INSPECTION-LEDGER.md (ختم R5 — من حزمة v2.14 الفعلية بقراءة zipfile + حالة قراءة لكل صف بعدادات حقيقية + سطر فجوة العد) |
| 7 | تصحيحات التدقيق (روستر/إكستنشن/تراي/أزرار/S-01) | **✓ منفذ** | ROSTER: 19 ثلاثية/17 كاملة/55 توقيعًا/62 وكيلًا + لماذا-47 · خلية الإكستنشن → 2.6.0 هبطت · خلية التراي → stub صادق · الأزرار → 229/94/0 من 323 · سطر S-01 → v3 (sha e9b72c7e…594b0b6) |
| 8 | جدول الـ22 المنقولة في R3 | **✓ منفذ** | TEST-MATRIX «جدول تتبع الـ22 المنقولة في R3» (الميزة → اسم الاختبار → صف T) |
| 9 | qBittorrent-FTP | **✓ صُحح إلى «لا»** | الحكم بالمصادر: features.html صفر FTP + القضية #12160 (الصيانة ترفض حسمًا) — qbt-ftp-verdict.md — صف مقارنة 3 |
| 10 | تجربة ضبط جدار الخروج | **✓ منفذة — الجدار مُدحض** | **6/6 OPEN** TCP صادر لمنافذ غير قياسية (455/448/203/8/206/732ms) — الأقران كانوا ميتين لا جدارًا — evidence/egress-control-experiment.log — صف 100 صُحح |
| 11 | الأدلة داخل الحزمة + سجل الحذف | **✓ منفذ** | evidence/ داخل v2.14 (سجلات libtorrent multifile + egress + اللقطات الثلاث + أدلة TR-B) + R5-DELETIONS.md (7 حذفًا كلها قابلة لإعادة البناء) |
| 12 | MAIN/WORK تعريف + إثبات | **✓ منفذ** | MAIN-WORK-DEFINITION.md + diff الحزمة ضد الشجرة الحية فارغ (إثبات §2) |
| 13 | ثوابت: ثلاثيات + 3 دورات + مقارنة/اقتراحات كاملة في الرد + بصمة خارجها | **✓ منفذ** | 25 وكيلًا موثقًا · ROUND-CYCLES-R5 (3 تقارير) · المقارنة والاقتراحات كاملتان في الرد النهائي · البصمة خارج الحزمة |
| 14 | المقارنة = القائمة المرجعية صفًا صفًا 115×8 | **✓ منفذ** | COMPARISON-FOR-OWNER.md — كل صف من القائمة المرجعية بترقيمها، كل خلية بدليل (اختبار/ملف:سطر/رابط) أو «؟» بصدق + خلاصة ADD/IMPROVE بأعداد موثقة |
| 15 | سجلات الملفات (TEST-MATRIX كامل + S-15..18 + فهرس AR) | **✓ منفذ** | TEST-MATRIX T-001..T-105 (استعادة T-001..T-052 حرفيًا من حزمة v2.12 + إعادة ترقيم R4 → T-053..T-074 بخريطة موثقة) + S-15..S-23 + APPROVAL فهرس AR-1..AR-26 |
| 16 | ثوابت: لقطات + كل الملفات + بصمة | **✓ منفذ** | 3 لقطات حية (النافذة · البلاي-ليست · الخطأ الصادق) · 0-START/7-DELTA/Unified/PROGRESS_LOG محدثة R5/2.16.0 · البصمة خارجها |

## الاختبارات الجديدة في R5 (أسماء من السويت الأخضر — كاملة في TEST-MATRIX T-075..T-105)

torrent_files 10 (flush_writes_every_file_and_bytes_match_layout · multi_file_piece_one_spans_both_files · safe_join_refuses_traversal_vectors · a_planted_symlink_escape_is_refused_not_written · duplicate_file_paths_are_refused_before_any_write · a_file_and_directory_collision_is_refused_before_any_write · a_short_last_piece_and_a_zero_size_file_are_handled_honestly · arabic_component_is_accepted · nested_parents_are_created_under_the_root · piece_ranges_map_to_files_and_back) + manager multifile 4 (multi_file_full_download_matches_payload_sha256 · multi_file_loopback_swarm_downloads_only_selected_files · multi_file_recheck_across_file_boundaries · multi_file_recheck_after_file_deletion_names_the_missing_file_and_recovers_on_restore) + secret_store at-rest 6 + trash 11 + watched 11 + host_limits 17 + cookie_jar 9 + structured_log 3 + srt 4 + sync 4 + inspect 1 + app_exit 2 + hide_to_tray 2 + ping_hidden 1 + auth_guard 3 + security_headers 1 + install_native_host 3 + install_protocol 4 + serve/pidfile 6+2 + extension 4 + pending_name 4 + e2e_on_complete 3 + expand_batch 11 + resolved_batch_step 1 + playlist_skips 1 + loss_report 1 + 403-learn 2 + quarantine 2 + canonicalize 3 + auto-resume 2 + pump-cap 1 + recheck-deletion 1 + addBatch-echo (ضمن اختبار add_batch المحدث)…

## الحزمة النهائية (البصمة خارجها — انظر v2.14-SHA256.txt)

- الاسم: `AFRAIM72-ALL-IN-ONE-V2-v2.14.zip` · الأدلة الخام داخلها في `evidence/` · شجرة RUST مطابقة للشجرة الحية بdiff فارغ (إثبات MAIN-WORK-DEFINITION §2) · الأرقام النهائية في ملف البصمة وVERIFY-LOG.txt داخل الحزمة.

## المعلق الصادق المتبقي (بالأسماء)

لديك: تشغيل BUILD-ON-WINDOWS.ps1 v3 + wake من متصفحك الحقيقي + حزمة R10 النهائية إن وُجدت + حسابات المتاجر + Authenticode. عندنا بالاسم: AR-14 (ثنائيتا yt-dlp/FFmpeg) · AR-22 (HLS حي) · sequential D13 · S-19..S-23 (sort/ترقيم · history · linkFilter · إشعارات المتصفح · صوت فقط · thumbnails · اختصارات · إتاحة · إشعارات سطح المكتب · نسخ احتياطي) · PeX الدمج الإنتاجي (وحدة كاملة بصدق بلا مستدعٍ بعد).
