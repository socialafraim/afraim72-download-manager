print(f"en={len(en)} ar={len(ar)}", file=sys.stderr)


def rust_str(s):
    out = json.dumps(s, ensure_ascii=False)
    # RTL bidi controls are intentional in the C# strings; make them visible to rustc's
    # text_direction_codepoint_in_literal lint so parity is preserved without a denied lint.
    for cp in (0x200E, 0x200F, 0x2066, 0x2067, 0x2068, 0x2069, 0x202A, 0x202B, 0x202C, 0x202D, 0x202E):
        out = out.replace(chr(cp), "\\u{" + format(cp, "x") + "}")
    return out


lines = ["//! Generated from src/Afraim72.Core/Strings.cs by tools/gen_strings.py.", ""]
lines.append("pub static EN: &[(&str, &str)] = &[")