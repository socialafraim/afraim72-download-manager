//! Generated language packs (gen_strings.py output shape) — EN base + AR overlay.
pub const PACKS: &[&str] = &["en", "ar"];

pub fn has(lang: &str) -> bool {
    PACKS.contains(&lang)
}

pub fn overlay(lang: &str) -> Vec<(&'static str, &'static str)> {
    match lang {
        "ar" => crate::strings::STRINGS_AR.to_vec(),
        _ => crate::strings::STRINGS_EN.to_vec(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn both_packs_exist() {
        assert!(super::has("en") && super::has("ar"));
    }
}
