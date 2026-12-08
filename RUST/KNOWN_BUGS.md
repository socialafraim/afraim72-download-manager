# KNOWN_BUGS.md

Bugs found in the original (C#) code, reproduced as-is in Rust.

1. `Ef2Import.Parse` (src/Afraim72.Core/Ef2Import.cs): the file is always first read with
   `Encoding.Unicode` (UTF-16 LE). A UTF-8 `.ef2` **without** a BOM decodes to mojibake without
   throwing, so the `catch` fallback to UTF-8 is never reached and no entries are imported.
   Reproduced in Rust: `ef2_import::tests::utf8_without_bom_yields_no_entries_like_csharp`.
   Suspected bug, kept for parity. Owner decision needed before fixing.

2. `AppLog.Redact` (src/Afraim72.Core/AppLog.cs): a sensitive `key: value` pair with a
   two-token value (e.g. `Authorization: Bearer <token>`) only redacts the first token, so a
   credential is written to the log. Security bug — deliberately NOT kept as parity; Rust
   redacts both tokens. See DIFFERENCES.md #1.