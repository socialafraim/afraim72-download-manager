# AFRAIM72 Download Manager — Windows build

## ما في هذا الإصدار

- `AFRAIM72-Setup-<version>-win64.exe` — المثبّت الرسمي (Inno Setup، تثبيت للمستخدم الحالي بدون UAC).
- `AFRAIM72-portable-<version>-win64.zip` — نسخة محمولة (نفس الملفات بدون تثبيت).
- `SHA256SUMS.txt` — بصمة SHA-256 لكل ملف.

## التثبيت

1. نزّل `AFRAIM72-Setup-<version>-win64.exe`.
2. تحقق من البصمة: `Get-FileHash .\AFRAIM72-Setup-<version>-win64.exe -Algorithm SHA256`
3. شغّل المثبّت. التثبيت في `%LOCALAPPDATA%\Programs\AFRAIM72`.

## ملاحظات

- البيانات (التنزيلات والإعدادات) في `.afraim72-data` ولا تُحذف عند إزالة التثبيت.
- الواجهة تعمل على `127.0.0.1` فقط (محلية بالكامل، لا اتصال خارجي).
- الثنائيات غير موقّعة بشهادة توقيع كود؛ سيتوقف SmartScreen عند أول تشغيل.
