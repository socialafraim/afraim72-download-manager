//! The Arabic and Hebrew faces, compiled into the binary.
//!
//! The interface is Arabic first, and the machine it runs on cannot be relied on to carry an
//! Arabic face: a clean Windows has none, and system fallback is a hope, not a promise. These
//! four files are the promise. They are `include_bytes!`, not files beside the executable,
//! because the application is one file that people move between machines.
//!
//! Latin is deliberately not here: it keeps the system face the old page asked for, so the
//! Latin text looks the way it looked before.
//!
//! Both families are Noto under the SIL Open Font License 1.1. The licence of each one sits
//! beside the file it covers, in `fonts/`, and travels with this crate.

/// `Noto Naskh Arabic`, the Arabic face. The reference page's own Arabic is set in the
/// reader's system face; this is the one the application ships so it cannot be missing.
pub const NASKH_ARABIC_REGULAR: &[u8] = include_bytes!("../fonts/NotoNaskhArabic-Regular.ttf");
pub const NASKH_ARABIC_BOLD: &[u8] = include_bytes!("../fonts/NotoNaskhArabic-Bold.ttf");

/// `Noto Sans Hebrew`, the Hebrew face, in the same sans family as the Latin text.
pub const SANS_HEBREW_REGULAR: &[u8] = include_bytes!("../fonts/NotoSansHebrew-Regular.ttf");
pub const SANS_HEBREW_BOLD: &[u8] = include_bytes!("../fonts/NotoSansHebrew-Bold.ttf");

/// Every face this crate carries, in the order they are registered. Both weights are here
/// because the interface sets headings in bold, and a bold run must not fall back to the
/// regular face's shapes.
pub const ALL: [&[u8]; 4] = [
    NASKH_ARABIC_REGULAR,
    NASKH_ARABIC_BOLD,
    SANS_HEBREW_REGULAR,
    SANS_HEBREW_BOLD,
];

/// The family name the Arabic faces register under, for anything that has to name it.
pub const ARABIC_FAMILY: &str = "Noto Naskh Arabic";
/// The family name the Hebrew faces register under.
pub const HEBREW_FAMILY: &str = "Noto Sans Hebrew";

#[cfg(test)]
mod tests {
    use super::*;

    /// A face is a real font, not an empty or truncated file: the sfnt version comes first and
    /// the table count that follows is small but never zero.
    fn looks_like_a_font(bytes: &[u8]) -> bool {
        if bytes.len() < 12 {
            return false;
        }
        let version = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let tables = u16::from_be_bytes([bytes[4], bytes[5]]);
        let known = matches!(version, 0x0001_0000 | 0x4F54_544F | 0x7472_7565);
        known && tables > 0 && bytes.len() > 20_000
    }

    #[test]
    fn every_embedded_face_is_a_font() {
        for (name, face) in [
            ("NotoNaskhArabic-Regular", NASKH_ARABIC_REGULAR),
            ("NotoNaskhArabic-Bold", NASKH_ARABIC_BOLD),
            ("NotoSansHebrew-Regular", SANS_HEBREW_REGULAR),
            ("NotoSansHebrew-Bold", SANS_HEBREW_BOLD),
        ] {
            assert!(looks_like_a_font(face), "{name} is not a usable font");
        }
    }

    /// The two weights of one family must differ, or bold text would silently be regular.
    #[test]
    fn bold_is_a_different_file_from_regular() {
        assert_ne!(NASKH_ARABIC_REGULAR, NASKH_ARABIC_BOLD);
        assert_ne!(SANS_HEBREW_REGULAR, SANS_HEBREW_BOLD);
    }

    /// The family names are what the renderer resolves; a typo here is a font that loads and
    /// is never used. A name table stores family names as UTF-16BE, so the needle is encoded
    /// the same way.
    #[test]
    fn the_family_names_are_the_ones_the_faces_carry() {
        fn holds(face: &[u8], family: &str) -> bool {
            let needle: Vec<u8> = family.encode_utf16().flat_map(u16::to_be_bytes).collect();
            face.windows(needle.len()).any(|w| w == needle)
        }
        for (name, face, family) in [
            ("Arabic", NASKH_ARABIC_REGULAR, ARABIC_FAMILY),
            ("Arabic bold", NASKH_ARABIC_BOLD, ARABIC_FAMILY),
            ("Hebrew", SANS_HEBREW_REGULAR, HEBREW_FAMILY),
            ("Hebrew bold", SANS_HEBREW_BOLD, HEBREW_FAMILY),
        ] {
            assert!(
                holds(face, family),
                "{name} face does not name the family {family}"
            );
        }
    }
}
