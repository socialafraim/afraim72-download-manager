//! Templates: the shape a translated string takes once it stops being HTML.
//!
//! The catalog carries 81 HTML fragments and 93 sentences with markup, written for a page
//! (`<b>{1}</b>`, `<span class="dim">→</span>`, `<br>`). A native interface cannot paint
//! HTML, and it must not hand translator-authored markup to a widget. So a string is
//! parsed once into style runs plus numbered arguments:
//!
//! * `<b>`, `<i>`, `<code>`, `<span class="dim|new|ok|warn|accent">` and `<br>` become
//!   style flags on the text that follows;
//! * any other tag is dropped and its text kept, so an unexpected tag costs the styling,
//!   never the words and never a broken layout;
//! * `{0}`, `{1}`, `{2}` become arguments, not substitutions by position. A translator may
//!   move `{2}` before `{1}` — that is the whole reason the indices are numbered — but the
//!   set of indices is the source's, and `Template::index_multiset` is what a gate compares.

// The template parser turns the catalog's HTML fragments into runs plus arguments. It is
// wired when the view starts painting styled runs instead of plain strings, which is the
// same step as `runs.json` in VERIFIED-API.md. Dead until then by design.
#![allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Style {
    pub bold: bool,
    pub dim: bool,
    pub accent: bool,
    pub warn: bool,
    pub mono: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Run {
    Text(String),
    Arg(u16),
    Break,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Template {
    pub runs: Vec<(Style, Run)>,
}

impl Template {
    /// Parses one catalog string. Never fails: unrecognised input is text.
    pub fn parse(src: &str) -> Template {
        let mut runs: Vec<(Style, Run)> = Vec::new();
        let mut stack: Vec<Style> = vec![Style::default()];
        let mut text = String::new();
        let mut chars = src.char_indices().peekable();

        let flush = |text: &mut String, runs: &mut Vec<(Style, Run)>, style: Style| {
            if !text.is_empty() {
                runs.push((style, Run::Text(std::mem::take(text))));
            }
        };

        while let Some((i, c)) = chars.next() {
            let style = *stack.last().unwrap_or(&Style::default());
            match c {
                '<' => {
                    if let Some(end) = src[i..].find('>') {
                        let tag = &src[i + 1..i + end];
                        for _ in 0..end {
                            chars.next();
                        }
                        flush(&mut text, &mut runs, style);
                        let closing = tag.starts_with('/');
                        let body = tag.trim_start_matches('/').trim();
                        let name = body
                            .split_whitespace()
                            .next()
                            .unwrap_or("")
                            .trim_end_matches('/')
                            .to_ascii_lowercase();
                        if name == "br" {
                            runs.push((style, Run::Break));
                            continue;
                        }
                        let mut next = style;
                        match name.as_str() {
                            "b" | "strong" => next.bold = !closing,
                            "i" | "em" => next.bold = next.bold && !closing,
                            "code" | "kbd" => next.mono = !closing,
                            "span" => {
                                let class = body
                                    .split_once("class=")
                                    .map(|(_, v)| v.trim_matches(|c| c == '"' || c == '\''))
                                    .unwrap_or("");
                                if !closing {
                                    if class.contains("dim") {
                                        next.dim = true;
                                    }
                                    if class.contains("new") || class.contains("accent") {
                                        next.accent = true;
                                    }
                                    if class.contains("warn") || class.contains("err") {
                                        next.warn = true;
                                    }
                                }
                            }
                            _ => {}
                        }
                        if closing {
                            stack.pop();
                            if stack.is_empty() {
                                stack.push(Style::default());
                            }
                        } else {
                            stack.push(next);
                        }
                    } else {
                        text.push(c);
                    }
                }
                '{' => {
                    let rest = &src[i + 1..];
                    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
                    if !digits.is_empty() && rest[digits.len()..].starts_with('}') {
                        for _ in 0..digits.len() + 1 {
                            chars.next();
                        }
                        flush(&mut text, &mut runs, style);
                        if let Ok(n) = digits.parse::<u16>() {
                            runs.push((style, Run::Arg(n)));
                        }
                    } else {
                        text.push(c);
                    }
                }
                _ => text.push(c),
            }
        }
        let style = *stack.last().unwrap_or(&Style::default());
        flush(&mut text, &mut runs, style);
        Template { runs }
    }

    /// The sorted argument indices this template uses, with repeats kept. A translation is
    /// correct only when this equals the English template's.
    pub fn index_multiset(&self) -> Vec<u16> {
        let mut out: Vec<u16> = self
            .runs
            .iter()
            .filter_map(|(_, r)| match r {
                Run::Arg(n) => Some(*n),
                _ => None,
            })
            .collect();
        out.sort_unstable();
        out
    }

    pub fn args_used(&self) -> usize {
        self.index_multiset()
            .into_iter()
            .max()
            .map(|m| m as usize + 1)
            .unwrap_or(0)
    }

    /// Plain-text rendering, for tooltips, logs and anywhere a styled run is not available.
    /// A missing argument renders as the literal `{n}` rather than vanishing, so a missing
    /// value is visible instead of silently blank.
    pub fn render_plain(&self, args: &[String]) -> String {
        let mut out = String::new();
        for (_, run) in &self.runs {
            match run {
                Run::Text(t) => out.push_str(t),
                Run::Break => out.push('\n'),
                Run::Arg(n) => match args.get(*n as usize) {
                    Some(v) => out.push_str(v),
                    None => out.push_str(&format!("{{{n}}}")),
                },
            }
        }
        out
    }

    pub fn is_plain(&self) -> bool {
        self.runs
            .iter()
            .all(|(s, r)| *s == Style::default() && matches!(r, Run::Text(_)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markup_becomes_style_runs() {
        let t = Template::parse("A newer {0} is on GitHub — <b>{1}</b> (installed: {2}).");
        assert_eq!(t.index_multiset(), vec![0, 1, 2]);
        let bold_args: Vec<u16> = t
            .runs
            .iter()
            .filter(|(s, _)| s.bold)
            .filter_map(|(_, r)| match r {
                Run::Arg(n) => Some(*n),
                _ => None,
            })
            .collect();
        assert_eq!(bold_args, vec![1], "only {{1}} is bold");
        assert_eq!(
            t.render_plain(&["v0.1.0".into(), "0.1.1".into(), "0.0.9".into()]),
            "A newer v0.1.0 is on GitHub — 0.1.1 (installed: 0.0.9)."
        );
    }

    #[test]
    fn no_angle_brackets_survive_any_tag() {
        let t = Template::parse(r#"<div class="x">a</div><span class="dim">b</span>"#);
        let plain = t.render_plain(&[]);
        assert!(!plain.contains('<') && !plain.contains('>'), "{plain}");
        assert_eq!(plain, "ab");
    }

    #[test]
    fn an_unknown_tag_keeps_its_words() {
        let t = Template::parse("<marquee>hello</marquee>");
        assert_eq!(t.render_plain(&[]), "hello");
    }

    #[test]
    fn a_break_is_a_break_not_text() {
        let t = Template::parse("one<br>two");
        assert_eq!(t.render_plain(&[]), "one\ntwo");
        assert!(t.runs.iter().any(|(_, r)| *r == Run::Break));
    }

    #[test]
    fn a_missing_argument_stays_visible() {
        let t = Template::parse("{0} and {1}");
        assert_eq!(t.render_plain(&["only".into()]), "only and {1}");
    }

    #[test]
    fn plain_text_is_plain() {
        assert!(Template::parse("Downloads").is_plain());
        assert!(!Template::parse("{0}").is_plain());
    }

    #[test]
    fn a_brace_that_is_not_a_placeholder_stays_text() {
        assert_eq!(
            Template::parse("{not an arg}").render_plain(&[]),
            "{not an arg}"
        );
    }
}
