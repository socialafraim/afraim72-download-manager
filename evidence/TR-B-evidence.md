# وثيقة الأدلة TR-B — الأسرار عند الراحة بمفتاح الجهاز (جولة v2.10-R5)

- **المنفّذ:** R5-TR-B-E2 (**الاحتياط/RESERVE**) — أكمل بعد وفاة المنفّذ الأول R5-TR-B-E عند سقف السياق (موثق في `WORK/r5-trios/TR-B/START.log`: `executor died deadline -> reserve deployed : 2026-12-05T02:37:19Z`).
- **الوقت:** 2026-12-05T02:37Z → 03:0xZ (UTC).
- **الشجرة:** `/home/z/my-project/afraim/RUST` · الصندوق `afraim72-core` · الانطلاقة المقيَّدة 517/0/2 (قبل الموجة، بأمر TR-B §1).
- **ملاحظة أرضية صادقة:** عند نشر الاحتياط (02:37Z) كانت **الأغلبية البرمجية لأمر TR-B (B2–B5) قد هبطت فعلًا** بأيدي المنفّذ الأول قبل وفاته: `secret_store.rs` (AtRestKeys كاملًا + 11 اختبارًا) و`store.rs` (حد المفاتيح لـpassword_storage + اختباراته المحدثة) و`Cargo.toml` (ميزة cbc). لم يهبط: **D2 (cookies)**، **D3 (proxy.password + ربط settings.rs بالمفاتيح)**، الاشتقاق **كان منحرفًا حرفيًا** عن صيغة الأمر §B2-2، وثيقة الأدلة، والمقارنة، والاختبار المشترك D2/D3. هذا التقرير يوثّق ما أكمله الاحتياط بالحرف.

---

## 1) بنود القبول — file:line بعد التنفيذ (الحالة النهائية)

### 1-أ) بنية التشفير في `secret_store.rs`
| البند | file:line | الاختبار الدال |
|---|---|---|
| العلامة `a72enc:v1:` | `secret_store.rs:329` (`MARKER`) | `roundtrip_through_cbc_hmac_envelope` |
| رسالة الـMAC الحرفية | `secret_store.rs:330` (`MAC_FAIL = "at-rest record failed MAC verification"`) | `tampered_ciphertext_fails_mac_not_silent_corruption` |
| الحد الأدنى 64 (D7) | `secret_store.rs:333-334` (`MIN_ENVELOPE = IV_LEN + 16 + TAG_LEN` = 64) | `tampered_…` (القصّ الشكلي ⇒ MAC) + `protect_is_idempotent…` (تحت الحد ⇒ نص حرفي) |
| الاشتقاق بصيغة الأمر §B2-2 الحرفية (إعادة معايرة E2) | `secret_store.rs:363-375` (`derive_at_rest_keys`): `enc = HMAC(keyfile, b"a72enc-v1-enc"‖mid)` · `mac = HMAC(keyfile, b"a72enc-v1-mac"‖mid)` | `machine_id_bytes_is_trimmed_and_stable` + فك مستقل بايثون 4/4 |
| قصّ machine-id مثبّت (D6) | `secret_store.rs:384-394` (`machine_id_from` — `text.trim()` مرة واحدة، doc-comment «PINNED») | `machine_id_bytes_is_trimmed_and_stable` (حقن مسار مرشّح، لا تحريف نظام الملفات) |
| حقن مرشحات machine-id للاختبار | `secret_store.rs:411-418` (`at_rest_keys_from_parts`) | `at_rest_keys_refuse_missing_machine_id` (`:773`) |
| ملف المفتاح: تحميل/إنشاء أول استخدام | `secret_store.rs:420-437` (`load_or_create_key_file`) | `at_rest_key_file_is_created_with_0600` (`:713`) |
| رفض الطول غير 32 حرفيًا | `secret_store.rs:432-455` (`checked_existing` — `"at-rest key file has wrong length: got N bytes, want 32 — refusing…"`) | `at_rest_keys_refuse_a_wrong_length_key_file` (`:737`) |
| رفض الصلاحيات الأفسع من 0600 عند التحميل | `secret_store.rs:439-455` (`checked_existing` — `"at-rest key file permissions are too loose…"`) | `at_rest_keys_refuse_a_loose_permission_key_file` (`:754`) |
| الإنشاء الذري tmp→rename (D4) | `secret_store.rs:460-486` (`create_key_file`: `create_new(true)` + `sync_all` + `rename`؛ سباق كاتب آخر ⇒ تحميل المفتاح الموجود، لا إعادة توليد) | `at_rest_key_file_is_created_with_0600` (إعادة تحميل = نفس البايتات) |
| 0600 من الولادة + chmod صريح PermissionsExt (D5) | `secret_store.rs:488-507` (`write_key_tmp` بـ`OpenOptionsExt::mode(0o600)` + `enforce_0600` بـ`fs::set_permissions(Permissions::from_mode(0o600))` بعد rename) | `at_rest_key_file_is_created_with_0600` + `stat` يدوي أدناه |
| الحماية بالمفتاح (حد الحفظ) | `secret_store.rs:534-561` (`protect_with`: IV عشوائي OS-RNG لكل سجل، `Aes256CbcEnc::encrypt_padded_vec_mut::<Pkcs7>`، MAC فوق `iv‖ct`) | `a72enc_records_use_fresh_ivs_so_two_records_differ` (`:819`) |
| الفك بترتيب MAC-أولاً زمن-ثابت | `secret_store.rs:563-605` (`unprotect_with`: `verify_slice` قبل فك أي بايت؛ فشل الحشوة بعد MAC ⇒ رفض نصي `"at-rest record failed PKCS7 unpadding after MAC verification"`) | `tampered_ciphertext_fails_mac_not_silent_corruption` (`:834`) |
| حارس المغلف الصالح (64+، b64 صالح، ct كتل كاملة) | `secret_store.rs:607-613` (`valid_envelope`) | `protect_is_idempotent_for_already_encrypted_values` (`:913`) |
| الأعلام القديمة تُحمَّل كما هي | `secret_store.rs:617-619` (`unprotect_with` يسلم `a72plain:b64:`/`a72plain:`/الخام إلى `imp::unprotect` حرفيًا) | `legacy_a72plain_values_still_load_through_unprotect_with` (`:939`) |
| Idempotency: `a72enc:v1:` يُمرَّر كما هو | `secret_store.rs:537-539` | `protect_is_idempotent_for_already_encrypted_values` |
| الفئة المتبقية الموثقة (كلمة سر حقيقية تبدأ بالعلامة) | `secret_store.rs:275-283` (doc-comment عام) + السلوك في `:551-559` | نفس الاختبار: `a72enc:v1:this-is-not-an-envelope!!` يدور حرفيًا |

### 1-ب) حد المتجر `store.rs` (downloads.json) — **مع إغلاق D2**
| البند | file:line |
|---|---|
| مفاتيح الحد من `data_dir` + سقوط صادق بـwarn | `store.rs:119-133` (`Store::new`) |
| حد الحفظ يمرر المفاتيح قبل الكتابة الذرية | `store.rs:210-215` (`write_atomic` → `protect_items(&self.items, self.keys.as_ref())`) |
| **D2: cookies داخل الحد** | حفظ: `store.rs:68-79` · تحميل: `store.rs:95-104` · doc-comment: `store.rs:14-22` |
| doc-comment الحد الموسّع (كل فئات الأسرار) | `store.rs:14-38` |
| اختباراته | `persist_protects_password_storage_at_rest_and_load_unprotects_it` (`store.rs:282`) · `stored_file_bytes_do_not_contain_the_password_plaintext` (`store.rs:423`) · **`cookies_and_proxy_password_are_protected_at_persist_boundary` (`store.rs:511`)** · `legacy_a72plain_values_load_and_upgrade_on_save` (`store.rs:587`) · `corrupted_record_fails_mac_at_load_kept_as_stored_and_preserved_on_next_save` (`store.rs:657`) |

### 1-ج) حد الإعدادات `settings.rs` (settings.json) — **ربط بالمفاتيح + إغلاق D3**
| البند | file:line |
|---|---|
| بناء المفاتيح من data_dir + سقوط صادق | `settings.rs:156-171` (`at_rest_keys_for`) |
| مساعدو الحد (مفتاح/بلا مفتاح) | `settings.rs:173-187` (`protect_value`/`unprotect_value`) |
| حد site_logins بالمفاتيح | `settings.rs:189-229` |
| **D3: proxy.password داخل الحد** | حفظ: `settings.rs:231-250` (`protect_proxy_password`) · تحميل: `settings.rs:252-265` (`unprotect_proxy_password`) |
| حد التحميل (load) | `settings.rs:280-284` |
| حد الحفظ (save) | `settings.rs:323-331` |
| اختباراته | `site_login_passwords_are_protected_at_rest_and_roundtrip` (`settings.rs:533` — محدَّث) · `legacy_raw_site_logins_load_unchanged_and_are_marked_on_next_save` (`settings.rs:589` — محدَّث) · المشترك D2/D3 في store.rs:511 |

### 1-د) Cargo.toml
- `Cargo.toml:28`: `cbc = { workspace = true, features = ["alloc"] }` — هبطت بأيدي المنفّذ الأول.
- **تحقيق تنبؤ المتحقق C7 (block-padding):** الحقيقة الأرضية المقاسة — `cbc` 0.1.2 بـdefault features يفعّل `block-padding` أصلًا (`cargo tree -e features -i cipher:0.4.4` يُظهر `cipher feature "block-padding" ← cbc feature "block-padding" ← cbc feature "default"`). وحدة `cbc::cipher::block_padding::Pkcs7` متاحة والترجمة تمرّ بلا أي إضافة — لا تعديل إضافي مطلوب، والتنبؤ وُثّق بأنه لم يتحقق حرفيًا (الميزة جاءت عبر default features لا عبر إضافة صريحة).

---

## 2) الإغلاق الموسّع المطلوب من الاحتياط (D2/D3) — الاختبار المشترك

`store.rs:511` — `cookies_and_proxy_password_are_protected_at_persist_boundary`:
- downloads.json: كوكي `SID=COOKIE-SECRET-a72; Theme=dark` + كلمة سر `p@ss` ⇒ غياب في **utf8/b64/hex صغير/كبير**، حضور `a72enc:v1:`، غياب `a72plain:`، إعادة تحميل byte-exact للقيمتين.
- settings.json: `PROXY-SECRET-b72` (بروكسي) + `sitepw` (موقع) ⇒ نفس المسح بالكامل + byte-exact.

عينة حفظ **حقيقية** أُسقِطت للمتحقق (المصدر ب من بروتوكول التحقق §1-ب):
`WORK/r5-trios/TR-B/scratch/sample-post-wave/` — فيها `downloads.json` + `settings.json` + `keys/at-rest.key` (من مولّد خارجي `/tmp/a72-sample-gen` يستهلك الصندوق بpath-dependency — صفر لمس لملفات المنتج).

فك مستقل بنسخة المتحقق البايثون (`probe_a72enc.py --verify-file`) على العينة الحقيقية:
```
PASS  verify: a72enc:v1: count in downloads.json = 2
PASS  verify: no a72plain: marker (upgraded)
PASS  verify: 2/2 records independently decrypted (python replica + real key file + real machine-id)
exit=0
PASS  verify: a72enc:v1: count in settings.json = 2
PASS  verify: no a72plain: marker (upgraded)
PASS  verify: 2/2 records independently decrypted (python replica + real key file + real machine-id)
exit=0
```
⇒ **مطابقة rust↔python مؤكدة على أثر حقيقي** (بعد إعادة معايرة الاشتقاق — انظر §4).

---

## 3) الأذونات والحجم (برمجيًا في الاختبار + يدويًا)
```
$ stat -c '%a %s' WORK/r5-trios/TR-B/scratch/sample-post-wave/keys/at-rest.key
600 32
```
داخل الاختبار: `at_rest_key_file_is_created_with_0600` يفحص `mode == 0o600` و`len == 32` برمجيًا (`PermissionsExt`)، و`stored_file_bytes_do_not_contain_the_password_plaintext` يعيد الفحص في نهايته.

## 4) انحراف موثَّق: إعادة معايرة الاشتقاق (انضباطًا لأمر §B2-2 والنموذج المرجعي)
- ما هبط من المنفّذ الأول كان يستخدم: `mixed = HMAC(mid, kf)` ثم `HMAC(mixed, "afraim72-at-rest-aes"/"afraim72-at-rest-mac")` — **انحراف عن صيغة الأمر الحرفية** (§B2-2) وعن نموذج المتحقق (`probe_a72enc.py: derive_keys` يطبّق الأمر حرفيًا)، رغم أن doc-commentه كان يدّعي «owner directive, exactly» — مخالفة قانون الصدق صُحّحت.
- الاحتياط أعاد المعايرة إلى الحرف: `enc_key = HMAC(keyfile, b"a72enc-v1-enc" ‖ machine_id_trimmed)` و`mac_key = HMAC(keyfile, b"a72enc-v1-mac" ‖ machine_id_trimmed)` (`secret_store.rs:363-375`) — فصل النطاقين بقاء، وربط الجهاز بقاء، والمطابقة مع النسخة المرجعية أصبحت كاملة (دليل §2 أعلاه 4/4).
- لا بيانات قائمة تتأثر: المتاجر المشفرة بهذه الصيغة كلها اختبارات temp-dir إقليمية؛ أي ملف مخزّن بشكل المنفّذ الأول لن يُفك بعد المعايرة — مقبول هنا لأن الصيغة لم تُنشر خارج الاختبارات إطلاقًا (وثّق كقرار، ليس إخفاءً).

## 5) مقتطف خام من `cargo test -p afraim72-core --lib` (بوابات المتحقق §1-أ)
```
$ cargo test -p afraim72-core --lib -- at_rest a72enc tampered wrong_machine legacy_a72plain machine_id_bytes cookies_and_proxy roundtrip_through
test secret_store::tests::at_rest_key_file_is_created_with_0600 ... ok
test secret_store::tests::at_rest_keys_refuse_a_loose_permission_key_file ... ok
test secret_store::tests::at_rest_keys_refuse_a_wrong_length_key_file ... ok
test secret_store::tests::at_rest_keys_refuse_missing_machine_id ... ok
test secret_store::tests::legacy_a72plain_values_still_load_through_unprotect_with ... ok
test secret_store::tests::machine_id_bytes_is_trimmed_and_stable ... ok
test secret_store::tests::roundtrip_through_cbc_hmac_envelope ... ok
test secret_store::tests::tampered_ciphertext_fails_mac_not_silent_corruption ... ok
test secret_store::tests::wrong_machine_key_fails_the_mac_honestly ... ok
test settings::tests::site_login_passwords_are_protected_at_rest_and_roundtrip ... ok
test store::tests::cookies_and_proxy_password_are_protected_at_persist_boundary ... ok
test store::tests::legacy_a72plain_values_load_and_upgrade_on_save ... ok
test store::tests::persist_protects_password_storage_at_rest_and_load_unprotects_it ... ok

test result: ok. 20 passed; 0 failed; ... finished in 0.15s

$ cargo test -p afraim72-core --lib -- protect_is_idempotent stored_file_bytes machine_binding a72enc_records fresh_ivs marker_prefixed
test secret_store::tests::a72enc_records_use_fresh_ivs_so_two_records_differ ... ok
test secret_store::tests::machine_binding_refuses_a_store_moved_to_another_machine_key ... ok
test secret_store::tests::protect_is_idempotent_for_already_encrypted_values ... ok
test store::tests::a_marker_prefixed_password_roundtrips_exactly_through_the_store ... ok
test store::tests::stored_file_bytes_do_not_contain_the_password_plaintext ... ok
test result: ok. 6 passed; 0 failed; ... finished in 0.00s
```
الوحدات الثلاث المملوكة: `secret_store` 17/17 · `store::tests` 27/27 · `settings::tests` 11/11.

## 6) `cargo test --workspace` — العدّاد النهائي + صدق الحالة
```
test result: FAILED. 607 passed; 5 failed; 2 ignored; 0 measured; finished in 16.26s
failures:
    download_engine::tests::two_items_on_a_capped_host_never_exceed_the_pump_cap_concurrently
    download_names::tests::an_absolute_local_folder_still_passes_and_stores_its_canonical_form
    host_limits::tests::cap_for_expires_honestly_after_until
    host_limits::tests::pump_cap_for_takes_the_min_of_row_and_settings_and_zero_is_unlimited
    torrent_manager::torrent_files::tests::a_planted_symlink_escape_is_refused_not_written
```
- **الخمس الفاشلة كلها خارج ملكية TR-B حصريًا** (`download_engine.rs` 02:36Z، `download_names.rs` 02:19Z، `host_limits.rs` 02:26Z، `torrent_manager` — ملفات ثلاثيات أخرى يعدّلها منفّذوها في نفس اللحظة؛ الموجة حية). TR-B لا يملك إصلاحها والأمر §3 يمنع لمسها.
- نطاق TR-B (الملفات الخمسة المملوكة): **صفر فشل** — secret_store/store/settings الأخضر الكامل أعلاه.
- العدّاد على الانطلاقة 517 (pre-wave) ⇒ الآن 607 + 2 ignored، والزيادة تشمل اختبارات الثلاثيات الأخرى الهابطة بالتوازي + اختبارات TR-B (12 حديثًا في نطاقه: 11 من المنفّذ الأول + trim-pin، والمشترك D2/D3).

## 7) لقطة بايتات خام بعد الحفظ (العينة المسقطة)
```
downloads.json (مقطع):
  "password_storage": "a72enc:v1:rHxCumbGm8ZvzmOVJJawDwjRkp6BV/CMK5PdrU+aJx/RKB70q2bEv8NW6r14bux…",
  "cookies":          "a72enc:v1:HNGLAWFgkBuBAL4NKBEh7lYM7Q98Wh1SdwNvid9h1CfFXP9G+5OpNbEUqT1yQt…",
settings.json (مقطع):
  "password": "a72enc:v1:WJfHNhq/VBBM36f6td8q…"
غياب: "p@ss" / "COOKIE-SECRET-a72" / "PROXY-SECRET-b72" / "sitepw" / "a72plain:" — حضور: "a72enc:v1:" ×4
```

## 8) سجلات المقارنة (صف الأمان) — نصان حرفيان
- **قبل (R4، كما كانت الخلية):** «… + كلمات السر محمية عند الراحة (a72plain/at-rest، منقذة من الفساد والفساد المزدوج)» — والمطلوب الحرفي من المالك الذي غاب: «علامة/تشويش — ليس تشفيرًا على Linux» (موثق الآن في سجل «قبل» بند R5 أدناه).
- **بعد (الخلية :33 الجديدة):** «… + R5: أسرار حقيقية عند الراحة على Linux — كل قيم كلمات السر + الكوكيز (downloads.json) وكلمات المواقع + كلمة سر البروكسي (settings.json) تمر بحد مشفّر بمفتاح الجهاز (`a72enc:v1:` = AES-256-CBC + HMAC-SHA256 بنمط encrypt-then-MAC، IV جديد لكل سجل، MAC زمن-ثابت قبل فك أي بايت، ملف مفتاح 0600 من 32 بايت OS-RNG تحت `data_dir/keys/at-rest.key` مربوط بـmachine-id المقطوع — نقل المتجر لجهاز آخر يُرفض بالـMAC لا بالفساد الصامت؛ الأعلام القديمة `a72plain:`/الخام تُحمَّل كما هي وترقى تلقائيًا عند أول حفظ)».
- بند الحالة النهائية: سطر **«محدث بعد R5 (2026-12-05) — أسرار عند الراحة (TR-B)»** أُضيف بعد سطر R4 (`COMPARISON-FOR-OWNER.md:49`) حاملًا سجل «قبل» بالجملة الحرفية + سجل «بعد» الكامل. صفوف التورنت/غيرها لم تُمس.

## 9) تحديثات doc-comment (جزء من الدليل)
- `secret_store.rs:349-362` — سلسلة الاشتقاق بصيغة الأمر الحرفية + إعلان إعادة معايرة E2 + سياسة القص المثبتة.
- `secret_store.rs:384-390` — PINNED trim policy (D6).
- `store.rs:14-38` — الحد يغطي password_storage + cookies (D2) مع الحرفية العربية للمالك.
- `settings.rs:156-171,189-198,231-236` — ربط settings.rs بالمفاتيح + proxy.password (D3).
- تحديثات الاختبارات المثبتة (مخطط لها حاجب 1 من الأمر §10): `store.rs:282/423/587` كانت الأسماء نفسها والمراقبات انتقلت لعالم `a72enc:v1:` (منفّذ أول) · `settings.rs:533/589` حدثهما الاحتياط بنفس الاسمين — المتحقق كان يثبت `a72plain:p@ss`/`a72plain:old-plain` وأصبح: غياب النص/b64، حضور `a72enc:v1:`، غياب `a72plain:`، إعادة تحميل byte-exact. لا اختبار حُذف ولا `#[ignore]` أُضيف.
- الانحراف الموثق سلفًا (منفّذ أول، §9-5 من الأمر): `corrupted_record_fails_mac_at_load_kept_as_stored_and_preserved_on_next_save` (store.rs:657) يحفظ سجل الـMAC-الفاشل **كما هو** عند الحفظ التالي بدل إعادة كتابته — إعادة التشفير كانت ستدمر النسخة الوحيدة من البايتات (الاسترجاع على الجهاز الأصلي يبقى ممكنًا)؛ الاسم الأصلي بالأمر `corrupted_…_next_save_rewrites_encrypted` موثق في doc-comment الاختبار.

## 10) ويندوز
DPAPI (`CryptProtectData`/`CryptUnprotectData`، `secret_store.rs:47-149`) لم يُمس. لا بوابة `x86_64-pc-windows-msvc` في هذه الحاوية ⇒ حرفيًا: **«compile-only مؤجل بقرار المالك»** (الأمر §B6-2/حاجب 6) — لا اختبار DPAPI مقلَّد على Linux.

— R5-TR-B-E2، 2026-12-05T03:05Z
