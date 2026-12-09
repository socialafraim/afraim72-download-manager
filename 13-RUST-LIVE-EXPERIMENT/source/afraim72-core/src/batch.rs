//! batch — numbered batch-download expansion, clean-room from the public
//! behavior of classic download managers: one URL
//! template plus a numeric or alphabetic range yields many URLs. Pure string
//! work — no I/O, no network; the engine/bridge own what to do with the
//! results. Refusals are named, never silent (truth law).

/// The placeholder token recognized inside `BatchSpec::template`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placeholder {
    /// Literal `*` (classic numeric placeholder; renders like `NumBraces`).
    Asterisk,
    /// Literal `{n}` (braced numeric placeholder).
    NumBraces,
    /// Literal `{a}` (braced alphabetic placeholder).
    AlphaBraces,
}

impl Placeholder {
    /// The exact token text matched inside the template.
    pub fn token(self) -> &'static str {
        match self {
            Placeholder::Asterisk => "*",
            Placeholder::NumBraces => "{n}",
            Placeholder::AlphaBraces => "{a}",
        }
    }
}

/// One batch expansion request. All fields are set directly by the caller
/// (`step` defaults to 1 by convention — plain pub field, no Default magic
/// that could hide a step of 0).
#[derive(Debug, Clone)]
pub struct BatchSpec {
    /// Template holding zero or more occurrences of the placeholder.
    /// Repeated placeholders are allowed and documented: every occurrence
    /// is replaced with the same rendered value.
    pub template: String,
    pub placeholder: Placeholder,
    /// Range start (inclusive). Alphabetic: 0 → 'a', 1..=26 → 'a'+v-1.
    pub from: u64,
    /// Range end (inclusive). Alphabetic: must be <= 26.
    pub to: u64,
    /// Step between consecutive items (default usage: 1; 0 is refused).
    pub step: u64,
    /// Zero-pad width for the numeric rendering (0 = no padding). Ignored
    /// (documented) for `AlphaBraces`, which never carries padding.
    pub pad_width: usize,
}

/// Safety cap on the number of produced items. A larger request is refused
/// with an error naming both the requested count and this cap.
pub const BATCH_MAX: usize = 500;

/// Upper bound on zero-padding so a stray `usize::MAX` cannot ask the
/// formatter for an unbounded string (extra named guard, in project style).
const PAD_WIDTH_MAX: usize = 32;

/// Expand `spec.template` by replacing every occurrence of the placeholder
/// token with each value in `from..=to` inclusive, stepping by `spec.step`.
///
/// Rendering: numeric placeholders (`*`, `{n}`) render the value zero-padded
/// on the left to `pad_width` (0 → the plain number). The alphabetic
/// placeholder (`{a}`) renders lowercase latin letters: 0 aliases 1 → 'a',
/// 1..=26 → 'a'+v-1, anything above 26 is a named refusal (checked eagerly
/// against `to`, so the whole range is validated up front).
///
/// Named refusals: `step == 0`; inverted range (`from > to`); alpha `to`
/// above 26; item count above [`BATCH_MAX`] (error names both numbers);
/// `pad_width` above [`PAD_WIDTH_MAX`]; template without the placeholder
/// (`"template has no placeholder"`).
pub fn expand(spec: &BatchSpec) -> Result<Vec<String>, String> {
    if spec.step == 0 {
        return Err("batch step must not be 0".to_string());
    }
    if spec.from > spec.to {
        return Err(format!(
            "batch range inverted: from {} > to {}",
            spec.from, spec.to
        ));
    }
    if spec.placeholder == Placeholder::AlphaBraces && spec.to > 26 {
        return Err(format!(
            "batch alpha range out of letters: to {} exceeds 26",
            spec.to
        ));
    }
    if spec.pad_width > PAD_WIDTH_MAX {
        return Err(format!(
            "batch pad_width {} exceeds {PAD_WIDTH_MAX}",
            spec.pad_width
        ));
    }
    // (to - from) cannot overflow after the inversion check; only the +1 can.
    let span = (spec.to - spec.from) / spec.step;
    let count = span.checked_add(1).ok_or_else(|| {
        format!("batch expansion too large: range spans past the safety cap {BATCH_MAX}")
    })?;
    if count > BATCH_MAX as u64 {
        return Err(format!(
            "batch expansion too large: {count} items exceed the safety cap {BATCH_MAX}"
        ));
    }
    let token = spec.placeholder.token();
    if !spec.template.contains(token) {
        return Err("template has no placeholder".to_string());
    }
    let mut out = Vec::with_capacity(count as usize);
    let mut v = spec.from;
    while v <= spec.to {
        let rendered = match spec.placeholder {
            Placeholder::Asterisk | Placeholder::NumBraces => {
                if spec.pad_width == 0 {
                    v.to_string()
                } else {
                    format!("{:0width$}", v, width = spec.pad_width)
                }
            }
            Placeholder::AlphaBraces => {
                // 0 aliases 1 (both 'a'); the eager `to <= 26` check above
                // already keeps every value in range legal, so the u8
                // conversion below cannot fail — kept fallible anyway so a
                // future edit fails loudly instead of wrapping silently.
                let idx = u8::try_from(v.max(1) - 1)
                    .map_err(|_| "batch alpha value out of range 0..=26".to_string())?;
                char::from(b'a' + idx).to_string()
            }
        };
        // `replace` swaps in every occurrence — repeated placeholders are
        // allowed by contract and all of them are substituted.
        out.push(spec.template.replace(token, &rendered));
        // step >= 1 here; an overflow would mean the next value already
        // passed `to` on a full u64 range, so stopping is semantically exact.
        match v.checked_add(spec.step) {
            Some(n) => v = n,
            None => break,
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(
        template: &str,
        placeholder: Placeholder,
        from: u64,
        to: u64,
        step: u64,
        pad_width: usize,
    ) -> BatchSpec {
        BatchSpec {
            template: template.to_string(),
            placeholder,
            from,
            to,
            step,
            pad_width,
        }
    }

    #[test]
    fn basic_numeric_expansion() {
        let out = expand(&spec(
            "https://x/file{n}.zip",
            Placeholder::NumBraces,
            1,
            3,
            1,
            0,
        ))
        .unwrap();
        assert_eq!(
            out,
            vec![
                "https://x/file1.zip",
                "https://x/file2.zip",
                "https://x/file3.zip",
            ]
        );
    }

    #[test]
    fn pad_width_zero_pads_left() {
        let out = expand(&spec("img*.jpg", Placeholder::Asterisk, 1, 3, 1, 3)).unwrap();
        assert_eq!(out, vec!["img001.jpg", "img002.jpg", "img003.jpg"]);
    }

    #[test]
    fn step_two_skips_values() {
        let out = expand(&spec(
            "http://h/{n}.bin",
            Placeholder::NumBraces,
            1,
            7,
            2,
            0,
        ))
        .unwrap();
        assert_eq!(
            out,
            vec![
                "http://h/1.bin",
                "http://h/3.bin",
                "http://h/5.bin",
                "http://h/7.bin"
            ]
        );
    }

    #[test]
    fn asterisk_and_braces_are_distinct_tokens() {
        // '*' does not touch '{n}' and vice versa — each placeholder only
        // consumes its own token.
        let out = expand(&spec("a{n}/b*", Placeholder::Asterisk, 1, 2, 1, 0)).unwrap();
        assert_eq!(out, vec!["a{n}/b1", "a{n}/b2"]);
        let out = expand(&spec("a{n}/b*", Placeholder::NumBraces, 1, 2, 1, 0)).unwrap();
        assert_eq!(out, vec!["a1/b*", "a2/b*"]);
    }

    #[test]
    fn alpha_letters_a_to_f() {
        let out = expand(&spec("doc{a}.txt", Placeholder::AlphaBraces, 1, 6, 1, 0)).unwrap();
        assert_eq!(
            out,
            vec!["doca.txt", "docb.txt", "docc.txt", "docd.txt", "doce.txt", "docf.txt"]
        );
    }

    #[test]
    fn alpha_zero_aliases_one_and_over_26_refused() {
        let out = expand(&spec("{a}", Placeholder::AlphaBraces, 0, 0, 1, 0)).unwrap();
        assert_eq!(out, vec!["a"]);
        let e = expand(&spec("{a}", Placeholder::AlphaBraces, 1, 27, 1, 0)).unwrap_err();
        assert!(e.contains("26"), "{e}");
    }

    #[test]
    fn inverted_range_refused() {
        let e = expand(&spec("{n}", Placeholder::NumBraces, 5, 2, 1, 0)).unwrap_err();
        assert!(e.contains("inverted"), "{e}");
    }

    #[test]
    fn zero_step_refused() {
        let e = expand(&spec("{n}", Placeholder::NumBraces, 1, 3, 0, 0)).unwrap_err();
        assert!(e.contains("step"), "{e}");
    }

    #[test]
    fn over_cap_refused_with_cap_numbers() {
        // 0..=500 step 1 → 501 items > BATCH_MAX (500); the refusal names both.
        let e = expand(&spec(
            "{n}",
            Placeholder::NumBraces,
            0,
            BATCH_MAX as u64,
            1,
            0,
        ))
        .unwrap_err();
        assert!(e.contains("501") && e.contains("500"), "{e}");
        // Exactly at the cap is fine.
        let out = expand(&spec(
            "{n}",
            Placeholder::NumBraces,
            1,
            BATCH_MAX as u64,
            1,
            0,
        ))
        .unwrap();
        assert_eq!(out.len(), BATCH_MAX);
    }

    #[test]
    fn template_without_placeholder_refused() {
        let e = expand(&spec(
            "https://x/file.zip",
            Placeholder::NumBraces,
            1,
            2,
            1,
            0,
        ))
        .unwrap_err();
        assert_eq!(e, "template has no placeholder");
    }

    #[test]
    fn repeated_placeholder_replaces_every_occurrence() {
        let out = expand(&spec("{n}-{n}", Placeholder::NumBraces, 2, 2, 1, 0)).unwrap();
        assert_eq!(out, vec!["2-2"]);
    }
}
