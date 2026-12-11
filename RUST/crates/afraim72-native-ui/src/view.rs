//! The native interface, ported from the app's own design source.
//!
//! Design source: `crates/afraim72-web-assets/files/web/index.html` (all styling inline in
//! four `<style>` blocks) plus the reference screenshots (e48 series, 1440 wide, LTR/RTL
//! twins). Values copied from the source, not chosen:
//!
//!   --bg #EDEFF7 · --card #FFFFFF · --navy #0A1E41 · --line #E5E9F2 · --txt #17233B
//!   --acc #1B70DB · --good #189A54 · --bad #D64545 · --warn #D9820B · --track #E8EBF4
//!   radii 9/12/16/20, window 18 · titlebar 54 · hero grid 1.35fr 1.02fr .82fr
//!   app body padding 18 20 92 · chip 28 high radius 999 · pbar 10 high radius 99
//!   bottombar navy, radius 14, 18 from the bottom, centred
//!
//! Composition rule for this file, learned the hard way: `container`, `row` and `column`
//! carry free Theme and Renderer parameters in iced 0.14, so a widget nested inside a `Vec`
//! has nothing to pin them and `.into()` into `Element` is ambiguous. Every child is
//! therefore built as `Element<'static, Msg>` first, and the rows/columns are constructed
//! with `with_children` from a `Vec<Element>`. No inline `vec![row(..)]` anywhere.

use std::sync::Mutex;

use iced::widget::text::Shaping;
use iced::widget::{
    button, canvas, checkbox, container, mouse_area, progress_bar, scrollable, text, text_input,
    Column, Container, Row, Stack,
};
use iced::{Alignment, Color, Element, Length, Subscription, Task, Theme};

use crate::i18n::Catalog;

// ---------------------------------------------------------------------------
// Tokens, copied from index.html
// ---------------------------------------------------------------------------

/// The page's own family: Segoe UI Variable Text with Noto Sans behind it. The file is loaded
/// at startup when it is present, and every widget asks for this family by name, so bold and
/// regular share metrics instead of drifting apart.
/// The one documentation surface this build has: the project's own GitHub page, the same
/// destination the About dialog's "Official download page" opens. Named once so the two
/// cannot drift apart, and never guessed from a path.
const DOCS_URL: &str = "https://github.com/Afraim72";
const UI_FAMILY: &str = "Noto Sans";

/// The Arabic and Hebrew faces are not borrowed from the machine: they are compiled into the
/// binary (`afraim72-fonts`) and registered at startup under the names their own name tables
/// carry. A machine with no Arabic face therefore still draws Arabic, and the face is the same
/// one everywhere instead of whichever fallback the system happens to hold.
const ARABIC_FAMILY: &str = afraim72_fonts::ARABIC_FAMILY;
const HEBREW_FAMILY: &str = afraim72_fonts::HEBREW_FAMILY;

fn ui_font() -> iced::Font {
    iced::Font {
        family: iced::font::Family::Name(UI_FAMILY),
        ..Default::default()
    }
}

/// Arabic block, its supplements and its presentation forms.
fn is_arabic(c: char) -> bool {
    matches!(
        c as u32,
        0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF
    )
}

/// Hebrew block and its presentation forms.
fn is_hebrew(c: char) -> bool {
    matches!(c as u32, 0x0590..=0x05FF | 0xFB1D..=0xFB4F)
}

/// The family a string is set in. The script decides, so Arabic is drawn by the face the
/// binary carries on every machine, Hebrew by its own, and a Latin string keeps the family the
/// page asks for. A string with Arabic in it goes to the Arabic face even when it also carries
/// Latin or digits: those characters are not in the Arabic face, and the renderer takes them
/// from the family above, so a product name inside an Arabic label keeps its Latin look.
fn family_for(s: &str) -> &'static str {
    if s.chars().any(is_arabic) {
        ARABIC_FAMILY
    } else if s.chars().any(is_hebrew) {
        HEBREW_FAMILY
    } else {
        UI_FAMILY
    }
}

fn font_for(s: &str) -> iced::Font {
    iced::Font {
        family: iced::font::Family::Name(family_for(s)),
        ..Default::default()
    }
}

fn font_for_bold(s: &str) -> iced::Font {
    iced::Font {
        weight: iced::font::Weight::Bold,
        ..font_for(s)
    }
}

/// Loads the first font file that exists. On Windows that is Segoe UI Variable Text; in the
/// sandbox it is Noto Sans, which is the page's own fallback. This is the Latin face only: the
/// two script faces come from the binary, not from here.
fn load_ui_font() -> Option<Vec<u8>> {
    let candidates = [
        "C:\\Windows\\Fonts\\SegUIVar.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ];
    candidates.iter().find_map(|p| std::fs::read(p).ok())
}

const fn c(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}

/// The live colour set. Every colour the interface paints is read from here rather than from
/// a compile-time constant, because in the reference the theme chip repaints the window:
/// `applyTheme` (index.html:3665-3684) swaps the accent family as a set - brand, button fill,
/// the label on it, the accent as text, the soft fill and its ink - and a dark theme also
/// flips every surface token (`#app.dark`, index.html:667-680).
///
/// The names below keep the old constants' spelling in lower case, so a call site that still
/// says `pal().acc` instead of `acc()` does not compile. A theme that only repaints the sites someone
/// remembered is the failure this shape is meant to make impossible: the tree either builds
/// with every site reading the palette, or it does not build at all.
#[derive(Debug, Clone, Copy)]
struct Palette {
    bg: Color,
    card: Color,
    navy: Color,
    /// The title bar's surface: the window card's own colour, which carbon moves to #151B26
    /// (index.html:666).
    title_bg: Color,
    /// The title bar's ink. A deliberate deviation from the reference: it paints AFRAIM72 at
    /// `--txt` over a bar the look has darkened, so on carbon the product's own name is dark
    /// on dark. We keep it readable instead (main's call, 2026-12-11).
    title_ink: Color,
    bar_ink: Color,
    line: Color,
    txt: Color,
    txt2: Color,
    txt3: Color,
    acc: Color,
    /// `--accBtn`: the fill of a primary button. Amber's is darker than its accent.
    acc_btn: Color,
    acc_soft: Color,
    on_acc: Color,
    good: Color,
    good_ink: Color,
    good_soft: Color,
    bad: Color,
    bad_soft: Color,
    bad_ink: Color,
    warn: Color,
    warn_soft: Color,
    warn_ink: Color,
    acc_ink: Color,
    track: Color,
    chip_bg: Color,
    surface3: Color,
    pills_bg: Color,
    set_bg: Color,
    nav_bg: Color,
    seg_a: Color,
    seg_b: Color,
}

impl Palette {
    /// The `:root` values (index.html:27-49), token for token.
    const LIGHT: Palette = Palette {
        bg: c(0xED, 0xEF, 0xF7),
        card: Color::WHITE,
        navy: c(0x0A, 0x1E, 0x41),
        title_bg: Color::WHITE,
        title_ink: c(0x17, 0x23, 0x3B),
        bar_ink: c(0xC9, 0xD9, 0xF2),
        line: c(0xE5, 0xE9, 0xF2),
        txt: c(0x17, 0x23, 0x3B),
        txt2: c(0x4A, 0x57, 0x70),
        txt3: c(0x77, 0x84, 0x9B),
        acc: c(0x1B, 0x70, 0xDB),
        acc_btn: c(0x1B, 0x70, 0xDB),
        acc_soft: c(0xE8, 0xF0, 0xFD),
        on_acc: Color::WHITE,
        good: c(0x18, 0x9A, 0x54),
        good_ink: c(0x12, 0x70, 0x3D),
        good_soft: c(0xE3, 0xF5, 0xEB),
        bad: c(0xD6, 0x45, 0x45),
        bad_soft: c(0xFC, 0xEB, 0xEB),
        bad_ink: c(0xA8, 0x2A, 0x2A),
        warn: c(0xD9, 0x82, 0x0B),
        warn_soft: c(0xFB, 0xF0, 0xDE),
        warn_ink: c(0x8A, 0x52, 0x06),
        acc_ink: c(0x0B, 0x3E, 0x8F),
        track: c(0xE8, 0xEB, 0xF4),
        chip_bg: c(0xF1, 0xF4, 0xFA),
        surface3: c(0xFB, 0xFC, 0xFE),
        pills_bg: c(0xEE, 0xF1, 0xF7),
        set_bg: c(0xFB, 0xFC, 0xFE),
        nav_bg: c(0xFA, 0xFB, 0xFE),
        seg_a: c(0x4E, 0x96, 0xEE),
        seg_b: c(0xA9, 0xCB, 0xF4),
    };

    /// `#app.dark` (index.html:667-680): the surface tokens, the soft fills that have to go
    /// dark on a dark card, and the inks that have to go light on it. The accent family is
    /// set per theme after this base, exactly as `applyTheme` does.
    const DARK: Palette = Palette {
        bg: c(0x10, 0x14, 0x1D),
        card: c(0x18, 0x1E, 0x2A),
        navy: c(0x15, 0x1B, 0x26),
        title_bg: c(0x15, 0x1B, 0x26),
        title_ink: c(0xE8, 0xED, 0xF6),
        bar_ink: c(0xC9, 0xD9, 0xF2),
        line: c(0x26, 0x2E, 0x3F),
        txt: c(0xE8, 0xED, 0xF6),
        txt2: c(0xA8, 0xB4, 0xC8),
        txt3: c(0x8A, 0x97, 0xAF),
        acc: c(0x4E, 0x96, 0xEE),
        acc_btn: c(0x4E, 0x96, 0xEE),
        acc_soft: c(0x14, 0x26, 0x3F),
        on_acc: c(0x0B, 0x12, 0x20),
        good: c(0x6B, 0xD7, 0x9B),
        good_ink: c(0x6B, 0xD7, 0x9B),
        good_soft: c(0x12, 0x30, 0x1F),
        bad: c(0xF1, 0x95, 0x95),
        bad_soft: c(0x3A, 0x1A, 0x1A),
        bad_ink: c(0xF1, 0x95, 0x95),
        warn: c(0xF2, 0xBC, 0x6E),
        warn_soft: c(0x3A, 0x2A, 0x12),
        warn_ink: c(0xF2, 0xBC, 0x6E),
        acc_ink: c(0xA9, 0xCB, 0xF4),
        track: c(0x23, 0x2B, 0x3B),
        chip_bg: c(0x1F, 0x26, 0x33),
        surface3: c(0x15, 0x1B, 0x26),
        pills_bg: c(0x1F, 0x26, 0x33),
        set_bg: c(0x15, 0x1B, 0x26),
        nav_bg: c(0x15, 0x1B, 0x26),
        seg_a: c(0x6F, 0xB4, 0xF5),
        seg_b: c(0xA9, 0xCB, 0xF4),
    };
}

/// The theme the window is painting with. One process, one window: the palette is read while
/// the view is built and written when the theme chip is pressed.
static PALETTE: std::sync::RwLock<Option<Palette>> = std::sync::RwLock::new(None);

fn palette() -> Palette {
    match PALETTE.read() {
        Ok(g) => g.unwrap_or(Palette::LIGHT),
        Err(_) => Palette::LIGHT,
    }
}

fn set_palette(p: Palette) {
    if let Ok(mut w) = PALETTE.write() {
        *w = Some(p);
    }
}

/// The theme currently painted. Kept beside the palette so a frame can tell whether the
/// engine's setting has moved since the last one.
static THEME_NOW: std::sync::RwLock<Option<String>> = std::sync::RwLock::new(None);

/// One theme, as `THEMES` in the reference holds it (index.html:3626-3641): the accent family
/// `applyTheme` writes, and whether the surfaces flip dark.
struct ThemeDef {
    id: &'static str,
    /// The catalogue key for the tile's own name.
    label: &'static str,
    acc: Color,
    /// `--accBtn`: the primary button's fill. Amber's is darker than its accent.
    btn: Color,
    on: Color,
    dark: bool,
}

const THEMES: [ThemeDef; 14] = [
    ThemeDef {
        id: "ocean",
        label: "t.ocean",
        acc: c(0x1B, 0x70, 0xDB),
        btn: c(0x1B, 0x70, 0xDB),
        on: c(0xFF, 0xFF, 0xFF),
        dark: false,
    },
    ThemeDef {
        id: "emerald",
        label: "t.emerald",
        acc: c(0x18, 0x9A, 0x54),
        btn: c(0x14, 0x85, 0x49),
        on: c(0xFF, 0xFF, 0xFF),
        dark: false,
    },
    ThemeDef {
        id: "teal",
        label: "t.teal",
        acc: c(0x14, 0x91, 0x9B),
        btn: c(0x11, 0x81, 0x89),
        on: c(0xFF, 0xFF, 0xFF),
        dark: false,
    },
    ThemeDef {
        id: "violet",
        label: "t.violet",
        acc: c(0x7C, 0x3A, 0xED),
        btn: c(0x7C, 0x3A, 0xED),
        on: c(0xFF, 0xFF, 0xFF),
        dark: false,
    },
    ThemeDef {
        id: "amber",
        label: "t.amber",
        acc: c(0xD9, 0x82, 0x0B),
        btn: c(0xA9, 0x65, 0x08),
        on: c(0xFF, 0xFF, 0xFF),
        dark: false,
    },
    ThemeDef {
        id: "indigo",
        label: "t.indigo",
        acc: c(0x4F, 0x46, 0xE5),
        btn: c(0x4F, 0x46, 0xE5),
        on: c(0xFF, 0xFF, 0xFF),
        dark: false,
    },
    ThemeDef {
        id: "graphite",
        label: "t.graphite",
        acc: c(0x64, 0x74, 0x8B),
        btn: c(0x64, 0x74, 0x8B),
        on: c(0xFF, 0xFF, 0xFF),
        dark: false,
    },
    ThemeDef {
        id: "l-sky",
        label: "t.navy-dark",
        acc: c(0x4E, 0x96, 0xEE),
        btn: c(0x4E, 0x96, 0xEE),
        on: c(0x0B, 0x12, 0x20),
        dark: true,
    },
    ThemeDef {
        id: "l-teal",
        label: "t.teal-dark",
        acc: c(0x2D, 0xD4, 0xBF),
        btn: c(0x2D, 0xD4, 0xBF),
        on: c(0x0B, 0x12, 0x20),
        dark: true,
    },
    ThemeDef {
        id: "l-violet",
        label: "t.violet-dark",
        acc: c(0xA7, 0x8B, 0xFA),
        btn: c(0xA7, 0x8B, 0xFA),
        on: c(0x0B, 0x12, 0x20),
        dark: true,
    },
    ThemeDef {
        id: "l-cyan",
        label: "t.cyan-dark",
        acc: c(0x22, 0xD3, 0xEE),
        btn: c(0x22, 0xD3, 0xEE),
        on: c(0x0B, 0x12, 0x20),
        dark: true,
    },
    ThemeDef {
        id: "l-amber",
        label: "t.amber-dark",
        acc: c(0xF5, 0x9E, 0x0B),
        btn: c(0xF5, 0x9E, 0x0B),
        on: c(0x0B, 0x12, 0x20),
        dark: true,
    },
    ThemeDef {
        id: "l-indigo",
        label: "t.indigo-dark",
        acc: c(0x81, 0x8C, 0xF8),
        btn: c(0x81, 0x8C, 0xF8),
        on: c(0x0B, 0x12, 0x20),
        dark: true,
    },
    ThemeDef {
        id: "l-slate",
        label: "t.slate-dark",
        acc: c(0x94, 0xA3, 0xB8),
        btn: c(0x94, 0xA3, 0xB8),
        on: c(0x0B, 0x12, 0x20),
        dark: true,
    },
];

/// One appearance mode, as `.lk-*` and the `#app.look-*` rules draw it (index.html:645-654,
/// 655-665). A theme moves the accent and the surfaces; a look moves the surfaces' own
/// colour, their corner radius and their shadow. `None` means the palette's own value.
struct LookDef {
    id: &'static str,
    bg: Option<Color>,
    card: Option<Color>,
    /// `.look-clay`'s card is `linear-gradient(145deg,#FFFFFF,#F0F3F9)`, not a fill.
    card_grad: Option<(Color, Color)>,
    /// The second shadow: `.look-d3`'s hard `0 3px 0 #D7DDEA` edge and `.look-clay`'s white
    /// counter-shadow. iced gives a container one shadow, so the card is drawn inside a
    /// second container that carries this one.
    shadow2: Option<iced::Shadow>,
    line: Option<Color>,
    /// The title bar's own surface. Carbon is the one mode that moves it.
    navy: Option<Color>,
    /// The corner radius `.panelcard` takes in this mode.
    radius: f32,
    shadow: iced::Shadow,
}

const fn sh(r: u8, g: u8, b: u8, a: f32, dx: f32, dy: f32, blur: f32) -> iced::Shadow {
    iced::Shadow {
        color: Color::from_rgba(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a),
        offset: iced::Vector::new(dx, dy),
        blur_radius: blur,
    }
}

const LOOKS: [LookDef; 10] = [
    // flat is the page's own card: no rule of its own (index.html:655 has no look-flat block).
    LookDef {
        id: "flat",
        card_grad: None,
        bg: None,
        card: None,
        line: None,
        navy: None,
        radius: 12.0,
        shadow: sh(23, 35, 64, 0.06, 0.0, 8.0, 24.0),
        shadow2: None,
    },
    LookDef {
        id: "soft",
        card_grad: None,
        bg: None,
        card: None,
        line: None,
        navy: None,
        radius: 18.0,
        shadow: sh(23, 35, 59, 0.07, 0.0, 6.0, 22.0),
        shadow2: None,
    },
    LookDef {
        id: "paper",
        card_grad: None,
        bg: Some(c(0xFA, 0xF6, 0xEE)),
        card: Some(c(0xFF, 0xFD, 0xF6)),
        line: Some(c(0xE7, 0xDF, 0xC9)),
        navy: None,
        radius: 12.0,
        shadow: sh(23, 35, 64, 0.06, 0.0, 8.0, 24.0),
        shadow2: None,
    },
    LookDef {
        id: "ivory",
        card_grad: None,
        bg: Some(c(0xFA, 0xF6, 0xEE)),
        card: Some(c(0xFF, 0xFD, 0xF6)),
        line: Some(c(0xE7, 0xDF, 0xC9)),
        navy: None,
        radius: 12.0,
        shadow: sh(23, 35, 64, 0.06, 0.0, 8.0, 24.0),
        shadow2: None,
    },
    LookDef {
        id: "slate",
        card_grad: None,
        bg: Some(c(0xEE, 0xF1, 0xF6)),
        card: None,
        line: None,
        navy: None,
        radius: 12.0,
        shadow: sh(23, 35, 64, 0.06, 0.0, 8.0, 24.0),
        shadow2: None,
    },
    // rgba(255,255,255,.62) over rgba(255,255,255,.8). The reference also blurs what is behind
    // the card (`backdrop-filter:blur(10px)`), which iced has no way to paint.
    LookDef {
        id: "glass",
        card_grad: None,
        bg: None,
        card: Some(Color {
            a: 0.62,
            ..Color::WHITE
        }),
        line: Some(Color {
            a: 0.8,
            ..Color::WHITE
        }),
        navy: None,
        radius: 12.0,
        shadow: sh(23, 35, 59, 0.10, 0.0, 8.0, 26.0),
        shadow2: None,
    },
    LookDef {
        id: "d3",
        card_grad: None,
        bg: None,
        card: None,
        line: None,
        navy: None,
        radius: 10.0,
        shadow: sh(10, 30, 65, 0.16, 0.0, 14.0, 30.0),
        shadow2: Some(sh(0xD7, 0xDD, 0xEA, 1.0, 0.0, 3.0, 0.0)),
    },
    LookDef {
        id: "clay",
        card_grad: Some((c(0xFF, 0xFF, 0xFF), c(0xF0, 0xF3, 0xF9))),
        bg: None,
        card: Some(c(0xF6, 0xF8, 0xFB)),
        line: None,
        navy: None,
        radius: 20.0,
        shadow: sh(23, 35, 59, 0.10, 9.0, 9.0, 20.0),
        shadow2: Some(sh(0xFF, 0xFF, 0xFF, 0.95, -7.0, -7.0, 16.0)),
    },
    // `.look-neon .panelcard` is `box-shadow:0 0 0 1px rgba(95,185,245,.35), 0 0 22px
    // rgba(95,185,245,.22)`. The 22px glow is here; the 1px spread ring is not, because a
    // spread is a shadow parameter iced does not have. Known difference, recorded once.
    LookDef {
        id: "neon",
        card_grad: None,
        bg: None,
        card: None,
        line: None,
        navy: None,
        radius: 12.0,
        shadow: sh(95, 185, 245, 0.22, 0.0, 0.0, 22.0),
        shadow2: None,
    },
    LookDef {
        id: "carbon",
        card_grad: None,
        bg: Some(c(0x1B, 0x22, 0x30)),
        card: None,
        line: Some(c(0x3A, 0x45, 0x57)),
        navy: Some(c(0x15, 0x1B, 0x26)),
        radius: 12.0,
        shadow: sh(0, 0, 0, 0.35, 0.0, 10.0, 24.0),
        shadow2: None,
    },
];

fn look_def() -> &'static LookDef {
    let want = look_applied().unwrap_or_else(|| "flat".to_string());
    LOOKS.iter().find(|l| l.id == want).unwrap_or(&LOOKS[0])
}

/// The surfaces a look owns, laid over the theme's palette: the theme picks the accent family
/// and whether the surfaces are dark, the look picks the surfaces' own colour and edges.
fn apply_look(p: &mut Palette) {
    let l = look_def();
    if let Some(bg) = l.bg {
        p.bg = bg;
    }
    if let Some(card) = l.card {
        p.card = card;
    }
    if let Some(line) = l.line {
        p.line = line;
    }
    if let Some(navy) = l.navy {
        p.navy = navy;
        p.title_bg = navy;
        // The deviation: a bar the look darkened takes the dark theme's ink, not `--txt`.
        p.title_ink = c(0xE8, 0xED, 0xF6);
    }
}

fn theme_def(id: &str) -> &'static ThemeDef {
    THEMES.iter().find(|t| t.id == id).unwrap_or(&THEMES[0])
}

/// `applyTheme` (index.html:3665-3684): the accent family moves as a set over the light or
/// dark base, and a dark theme also swaps `--accSoft`, `--accInk` and `--acc2`.
fn palette_for(id: &str) -> Palette {
    let def = theme_def(id);
    let mut p = if def.dark {
        Palette::DARK
    } else {
        Palette::LIGHT
    };
    p.acc = def.acc;
    p.acc_btn = def.btn;
    p.on_acc = def.on;
    p.acc_soft = if def.dark {
        c(0x14, 0x26, 0x3F)
    } else {
        c(0xE9, 0xF1, 0xFE)
    };
    p.acc_ink = if def.dark {
        c(0xA9, 0xCB, 0xF4)
    } else {
        c(0x0B, 0x3E, 0x8F)
    };
    p.seg_a = if def.dark {
        c(0x6F, 0xB4, 0xF5)
    } else {
        c(0x4E, 0x96, 0xEE)
    };
    p
}

/// The theme the engine has saved. `restorePrefs` (index.html:3693-3697) reads the stored
/// theme on load; here the store is the engine's own settings, which `settingsWrite` persists.
fn saved_theme(app: &App) -> String {
    // The harness hook, like the dialog and layout hooks: a render has to be able to ask for
    // a theme the demo's own settings never carry. Nothing but a proof run sets it.
    if let Ok(v) = std::env::var("AFRAIM72_THEME") {
        if !v.is_empty() {
            return v;
        }
    }
    app.settings_json
        .as_ref()
        .and_then(|j| j.get("theme"))
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .unwrap_or_else(|| "ocean".to_string())
}

fn theme_applied() -> Option<String> {
    THEME_NOW.read().ok().and_then(|g| g.clone())
}

/// The look the engine has saved, and the one being painted.
static LOOK_NOW: std::sync::RwLock<Option<String>> = std::sync::RwLock::new(None);

fn look_applied() -> Option<String> {
    LOOK_NOW.read().ok().and_then(|g| g.clone())
}

/// Called once per frame: if the saved theme is not the one on screen, paint with it. That is
/// both the restore at start and the apply on click, in one place, so the two can never drift.
fn sync_theme(app: &App) {
    let want = saved_theme(app);
    // The same harness hook the theme has: a render has to be able to ask for a look the
    // demo's settings never carry.
    let look = match std::env::var("AFRAIM72_LOOK") {
        Ok(v) if !v.is_empty() => v,
        _ => app
            .settings_json
            .as_ref()
            .and_then(|j| j.get("look"))
            .and_then(|v| v.as_str())
            .unwrap_or("flat")
            .to_string(),
    };
    // Both have to be checked, not just the theme: a look that changed while the theme stood
    // still would otherwise be skipped for the rest of the session.
    if theme_applied().as_deref() == Some(want.as_str())
        && look_applied().as_deref() == Some(look.as_str())
    {
        return;
    }
    // The look is stored before the palette is built, because the palette reads it.
    if let Ok(mut w) = LOOK_NOW.write() {
        *w = Some(look);
    }
    let mut p = palette_for(&want);
    apply_look(&mut p);
    set_palette(p);
    if let Ok(mut w) = THEME_NOW.write() {
        *w = Some(want);
    }
}

/// One read for every call site: `pal().acc` and so on. The call sites keep the old
/// constants' words, so a site left on a literal is visible in a diff and a site left on a
/// removed constant does not compile.
fn pal() -> Palette {
    palette()
}

const R_SM: f32 = 9.0;
/// `.panelcard`'s corner. It is the look's own number (`.look-soft` 18, `.look-d3` 10,
/// `.look-clay` 20, the rest 12), so it reads the look rather than a constant.
fn r_md() -> f32 {
    look_def().radius
}
const R_LG: f32 = 16.0;
const R_WIN: f32 = 18.0;

/// The product name. Brand, so the same in every locale.
const BRAND: &str = "AFRAIM72";

// ---------------------------------------------------------------------------
// What the view needs from the engine
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub host: String,
    /// The item's own source URL as the engine has it. The reference paints the whole URL in
    /// the progress dialog's URL row (as text, not an anchor); the host alone is a summary of
    /// this, not a substitute for it.
    pub url: String,
    /// The folder the engine reports this download into (`DownloadItem.folder`). The row
    /// menu's Open folder opens it; empty means the engine has not said where it goes.
    pub folder: String,
    pub size: i64,
    pub state: String,
    pub progress: f32,
    pub speed_bps: u64,
    pub parts: u32,
    /// How far each part has got, 0..=1, in the engine's own order. The reference paints one
    /// bar per part from this (`seg8Html`, index.html:3073: `frac>=1` filled, `frac>0` active),
    /// and the engine has the figure in `DownloadItem.seg`. Without it every bar on a
    /// multi-part row is grey at any progress, which reads as a stalled item.
    pub seg_frac: Vec<f32>,
    /// Each segment's own byte span and how much of it has arrived, in the engine's order:
    /// (received, span). The progress dialog's connections table prints the received bytes
    /// per connection, and the reference gets them from the same place (parts[].frac*size).
    pub seg_bytes: Vec<(i64, i64)>,
    pub resumable: bool,
    /// The item's own byte cap from the engine; 0 means no per-item cap.
    pub limit_bps: i64,
    /// The queue the engine has the item in.
    pub queue: String,
}

#[derive(Debug, Clone)]
pub struct SettingsView {
    pub folder: String,
    pub start_with_windows: bool,
    pub clipboard_monitor: bool,
    /// The capture list as the Options field shows it: the engine's list, joined with ", ".
    /// Empty means the watcher offers no copied link at all, which is what the field then
    /// shows - the honest reading of an unset list.
    pub capture_extensions: String,
    pub max_segments: u32,
    pub max_per_host: u32,
    pub user_agent: String,
    pub mark_web_files: bool,
    pub auto_virus_scan: bool,
    #[allow(dead_code)]
    pub virus_cmd: String,
    #[allow(dead_code)]
    pub min_free_mb: u64,
    /// name, folder, and the extensions joined with spaces, as the engine has them.
    pub categories: Vec<(String, String, String)>,
    /// name, concurrency, and the queue's own finish action.
    pub queues: Vec<(String, u32, String)>,
    pub ytdlp_enabled: bool,
    pub ytdlp_path: String,
    pub theme: String,
}

/// One row of the torrent content picker. The size is the engine's own figure as the
/// source prints it: the picker shows what the engine said, never a number computed here.
#[derive(Debug, Clone)]
pub struct TorrentFile {
    /// 0 for the torrent itself, 1 for a file inside it.
    pub depth: u8,
    pub selected: bool,
    pub name: String,
    pub size: String,
}

/// The open torrent as the content picker shows it: its name, its size, and its files.
/// Empty when nothing is open, and then the picker draws no rows rather than a sample.
#[derive(Debug, Clone, Default)]
pub struct TorrentContent {
    pub name: String,
    pub size: String,
    pub files: Vec<TorrentFile>,
}

pub trait Source: Send {
    fn version(&self) -> String;
    fn items(&self) -> Vec<Item>;
    fn speed_bps(&self) -> u64;
    fn torrents(&self) -> Vec<String>;
    /// Read a .torrent document and answer the content picker it describes, without adding
    /// anything to the engine. The adapter owns the file and the wire format; the interface
    /// hands over the path the person chose. `Err` carries the engine's own words.
    fn probe_torrent_file(&self, _path: &str) -> Result<TorrentContent, String>;
    fn settings(&self) -> SettingsView;
    fn rpc(&self, method: &str, params: serde_json::Value) -> Result<serde_json::Value, String>;
    fn set_paused(&self, id: &str, paused: bool) -> Result<(), String>;
    /// Remove one download. A torrent is two records in the engine - the torrent job and the
    /// download that mirrors it - and only `torrentRemove` clears both, so the source decides
    /// which call a removal takes. The interface never learns which items are torrents.
    fn remove_download(&self, id: &str) -> Result<(), String> {
        self.rpc(
            "remove",
            serde_json::json!({ "id": id, "withFiles": false }),
        )
        .map(|_| ())
    }

    fn open_item(&self, _id: &str) -> Result<(), String> {
        Ok(())
    }
    /// Open a folder on the machine. The engine's own opener takes a path, so the default
    /// hands it to the same call open_url uses; a source that cannot open one says so.
    fn open_folder(&self, path: &str) -> Result<(), String> {
        self.open_url(path)
    }
    /// Open a web address in the platform's browser. The interface never guesses where a
    /// link goes: every caller passes a URL the screen itself names.
    fn open_url(&self, _url: &str) -> Result<(), String> {
        Err("this source cannot open a web address".into())
    }
    fn engine_online(&self) -> bool {
        true
    }
    fn disk_free(&self) -> Option<i64> {
        None
    }
    /// Stable category ids with their counts. The interface maps an id to a
    /// display name; it never receives a name it should print.
    fn categories(&self) -> Vec<(String, u64)> {
        Vec::new()
    }
}

/// Which family an engine id belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameSpace {
    Category,
}

/// The single place an engine id becomes a catalog key. Anything that is not a
/// built-in id is a name the user typed, and is shown exactly as typed.
pub fn builtin_key(space: NameSpace, id: &str) -> Option<&'static str> {
    let lower = id.to_ascii_lowercase();
    Some(match (space, lower.as_str()) {
        (NameSpace::Category, "video") => "category.builtin.video",
        (NameSpace::Category, "music") => "category.builtin.music",
        (NameSpace::Category, "documents") => "category.builtin.documents",
        (NameSpace::Category, "archives") => "category.builtin.archives",
        (NameSpace::Category, "programs") => "category.builtin.programs",
        (NameSpace::Category, "images") => "category.builtin.images",
        // not an engine id: the label for an item that carries no category
        (NameSpace::Category, "unspecified") => "category.builtin.unspecified",
        _ => return None,
    })
}

pub fn name_for(app: &App, space: NameSpace, id: &str) -> String {
    match builtin_key(space, id) {
        Some(key) => app.tr(key),
        None => id.to_string(),
    }
}

#[cfg(test)]
mod name_tests {
    use super::{builtin_key, NameSpace};

    #[test]
    fn a_builtin_id_translates() {
        assert_eq!(
            builtin_key(NameSpace::Category, "documents"),
            Some("category.builtin.documents")
        );
        assert_eq!(
            builtin_key(NameSpace::Category, "Video"),
            Some("category.builtin.video")
        );
    }

    #[test]
    fn a_name_the_user_typed_does_not() {
        assert_eq!(builtin_key(NameSpace::Category, "My Folder"), None);
        assert_eq!(builtin_key(NameSpace::Category, ""), None);
        // the prototype's demo categories are not engine ids
        assert_eq!(builtin_key(NameSpace::Category, "games"), None);
    }

    #[test]
    fn the_six_engine_categories_translate() {
        for id in [
            "video",
            "music",
            "documents",
            "archives",
            "programs",
            "images",
        ] {
            assert!(builtin_key(NameSpace::Category, id).is_some(), "{id}");
        }
    }
}

// ---------------------------------------------------------------------------
// Messages and state
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Downloads,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueFilter {
    Queued,
    Paused,
    Failed,
    Complete,
    All,
}

/// The Add URL dialog, ported from the old app's "Download File Info" card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialog {
    Url,
    Torrent,
    Content,
    VideoInfo,
    Grabber,
    /// Raised from the engine's own refusal: `disk_guard::check_room` in `afraim72-core` refuses
    /// a start that would cross the free-space floor, and the add paths read its sentence.
    NoSpace,
    /// Raised when the engine refuses a resume because the range no longer fits: the file on
    /// the server changed under the partial download.
    Changed,
    Cli,
    About,
    Upd,
    Delete,
    Progress,
    Settings,
    Scheduler,
    Stats,
    Picker,
    MoveRename,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Tick,
    /// Where the pointer is, so a menu opened by a right-click can be placed at the click.
    /// iced's mouse_area reports the press but not its position.
    Cursor(f32, f32),
    /// Open the row's context menu (index.html #ctxmenu) at the pointer.
    CtxOpen(String),
    /// Any press anywhere else closes it.
    CtxClose,
    /// Remove, from the row's own menu. A running item asks first; anything else goes.
    CtxRemove(String),
    /// The confirm card's own button: the item is being removed from the list.
    CtxRemoveGo,
    /// Open the item's own folder in the platform's file manager.
    CtxOpenFolder(String),
    /// Open the downloaded file itself, through the engine's `openFile` (browser_api.rs:1160),
    /// which opens the item's own full_path - nothing here builds a path of its own.
    CtxOpenFile(String),
    /// Open the Move / Rename dialog on an item, from the row menu.
    CtxMoveRename(String),
    /// The Move / Rename dialog's two fields and its OK.
    MrName(String),
    MrFolder(String),
    MrGo,
    /// Move to queue: the menu turns into the engine's own queue list.
    CtxQueue,
    /// Put the item in that queue (`queueMove`, browser_api.rs:2395).
    CtxQueueTo(String),
    Screen(Screen),
    Lang(String),
    TogglePause(String, bool),
    OpenItem(String),
    PasteLink,
    AddVideo,
    AddTorrent,
    PauseAll,
    ResumeAll,
    Scheduler,
    AddUrl,
    /// The add-url dialog's two buttons: the engine's `add`, started now or queued.
    StartUrl,
    AddLater,
    /// The torrent dialog's Add button: `torrentAdd` with the magnet it holds.
    TorrentGo,
    /// The torrent dialog's "Choose files…": the content picker for the same torrent.
    OpenContent,
    /// The torrent dialog's "Choose .torrent file…": a real file picker, so the document on
    /// disk is what the content picker describes.
    TorrentPick,
    /// The add-url and video dialogs' Save As browse box: the reference's own answer.
    SaveAsBrowse,
    CloseDialog,
    /// The Options dialog's Cancel: put back every key the dialog wrote, then close.
    SettingsCancel,
    UrlChanged(String),
    SaveAsChanged(String),
    NoteChanged(String),
    PathChanged(String),
    ToggleRemember(bool),
    ToggleTrim(bool),
    TrimFromChanged(String),
    PickFormat(usize),
    ShowItem(String),
    PdTab(u8),
    /// The progress dialog's Hide details / Show details.
    PdMore(bool),
    PdLimitOn(bool),
    PdLimitSlide(u32),
    PdLimitApply,
    Analyze,
    StartVideo,
    /// Open the save dialog the video flow goes through before anything is downloaded: the
    /// reference's "Video info" window, reached from the grabber's Download button.
    OpenVideoInfo,
    /// The dialog's Category row: one press moves to the next category the engine has.
    CycleVideoCategory,
    GrabTab(u8),
    TrimToChanged(String),
    MagnetChanged(String),
    Filter(QueueFilter),
    SetPage(u8),
    /// A theme tile was pressed. `applyTheme` (index.html:3665) applies it live and saves it;
    /// this carries the theme's id.
    SetTheme(String),
    /// A look tile was pressed. `applyLook` (index.html:3685) applies it live and saves it;
    /// this carries the look's id.
    SetLook(String),
    /// The Settings pill in the header opens the Options dialog (index.html:1371 opens
    /// #dlg-settings); it is a dialog, not a screen, so this is not a screen switch.
    OpenSettings,
    BridgeRegen,
    /// The window's logical width, so the layout can answer the screen it is on.
    WinSize(f32, f32),
    /// The monitor the window sits on, asked once at startup so the first frame fits it.
    MonitorSize(Option<iced::Size>),
    BridgeProbe,
    SetToggle(&'static str, bool),
    /// Submit the field's own buffer (`app.edits[key]`) - the per-field counterpart of
    /// `SetText`, which sends the one shared `set_text` buffer.
    SetEdit(&'static str),
    SetText(&'static str),
    SetNum(&'static str),
    Edit(&'static str, String),
    /// index.html #btnSearch: opens and closes the header's search field.
    SearchToggle,
    CatDelete(usize),
    CatDeleteAsk(usize),
    CatDeleteCancel,
    CatAdd,
    CatEditOpen(usize),
    CatField(u8, String),
    CatSave,
    CatCancel,
    SetLanguage(String),
    QueueFinishAll,
    TextChanged(String),
    RssUrl(String),
    RssAdd,
    RssRefresh,
    DrainShell,
    CloseRequested(iced::window::Id),
    SchedField(usize, u8, String),
    SchedDay(usize, u8),
    SchedAdd,
    SchedDel(usize),
    SchedApply,
    SchedTab(u8),
    Menu(bool),
    MiniMon(bool),
    MenuPick(u8),
    OpenStats,
    OpenCli,
    OpenAbout,
    OpenUrl(String),
    SelectItem(String),
    DeleteScope(u8),
    DeleteGo,
    Key(iced::keyboard::Event),
    LangSub(bool),
    ClearDone,
    RetryFailed,
    CheckUpdates,
    PickOpen(u8),
    PickInto(String),
    PickName(String),
    PickUp,
    PickGo,
    ToggleLayout,
    ClearNotice,
}

/// What the Windows shell asks the window to do. Defined here rather than in lib.rs
/// because the demo compiles this file by path; lib.rs re-exports them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellEvent {
    Show,
    Hide,
    Quit,
    ClipboardUrl(String),
}

/// How the shell wants the window to behave at startup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShellPrefs {
    pub close_to_tray: bool,
    pub notify_on_complete: bool,
    pub start_hidden: bool,
}

impl Default for ShellPrefs {
    fn default() -> Self {
        Self {
            close_to_tray: true,
            notify_on_complete: true,
            start_hidden: false,
        }
    }
}

/// The shell's channel, drained by a 200 ms timer: a tray click that takes a fifth of a
/// second is invisible, and this needs no stream machinery the demo could not compile.
static SHELL_EVENTS: Mutex<Option<std::sync::mpsc::Receiver<ShellEvent>>> = Mutex::new(None);

impl ShellEvent {
    /// A name for logs, and the reason the four variants are referenced by the code that
    /// consumes them even in a build that has no shell to send any.
    fn name(&self) -> &'static str {
        match self {
            ShellEvent::Show => "show",
            ShellEvent::Hide => "hide",
            ShellEvent::Quit => "quit",
            ShellEvent::ClipboardUrl(_) => "clipboard-url",
        }
    }
}

pub struct App {
    src: Box<dyn Source>,
    catalog: Catalog,
    lang: String,
    prefs: ShellPrefs,
    screen: Screen,
    items: Vec<Item>,
    speed_bps: u64,
    /// The ids the engine has as torrent jobs. Nothing lists them any more: the page
    /// that did is gone, and the details dialog has no route. This is what the render
    /// harness selects from to paint that dialog, and what a future route would list.
    torrents: Vec<String>,
    /// What the engine said about the last bridge-token regeneration, in its own words.
    bridge_note: Option<String>,
    /// The window's logical width. Every breakpoint reads this instead of assuming 1440.
    win_w: f32,
    win_h: f32,
    /// Whether the Del key should act on the selection: true only while the selection is the
    /// most recent thing the user touched. The reference asks whether a field has focus
    /// (app.js:1020); this build cannot see focus, so it tracks the equivalent fact - any
    /// keystroke into a field clears the flag, and selecting a card sets it.
    sel_fresh: bool,
    /// The download the Del key acts on. The reference tracks one selected download (app.js
    /// `selId`) and paints nothing for it, so neither does this build.
    dl_sel: Option<String>,
    /// The scope chosen in the remove dialog: 0 list only, 1 files only (not supported by the
    /// engine), 2 both.
    del_scope: u8,
    del_id: Option<String>,
    /// The Move / Rename dialog: the item it was opened on, the two fields as the person has
    /// them now, and what stopped the last attempt - this build's own check, or the engine's
    /// refusal in the engine's own words.
    mr_id: Option<String>,
    mr_name: String,
    mr_folder: String,
    mr_err: Option<String>,
    notice: Option<(bool, String)>,
    /// The last update check: (failed, current-or-error, latest, release page). Kept so the
    /// dialog can be reopened without asking the engine again.
    upd: Option<(bool, String, String, Option<String>)>,
    filter: QueueFilter,
    dialog: Option<Dialog>,
    url: String,
    save_as: String,
    note: String,
    path: String,
    remember: bool,
    trim: bool,
    trim_from: String,
    trim_to: String,
    scene: bool,
    alert: Vec<String>,
    pd_item: Option<String>,
    /// The progress dialog's details block (connections table + speed graph). The footer's
    /// Hide details button flips it, the way index.html:2087 does.
    pd_more: bool,
    /// The row context menu: the item it belongs to and where it was opened, in window
    /// coordinates. None means no menu (index.html:559 #ctxmenu).
    ctx: Option<(String, f32, f32)>,
    /// The menu's Remove on a running item asks before it removes; this is that ask.
    ctx_confirm: bool,
    /// The menu is showing the queue list instead of its own lines.
    ctx_queue: bool,
    /// The pointer, kept from the last cursor event so CtxOpen knows where it happened.
    cursor: (f32, f32),
    pd_tab: u8,
    pd_limit_mb: u32,
    set_page: u8,
    /// What 127.0.0.1:7272 answered and when it last answered. The Browser integration
    /// page reports this instead of a promise, and refreshes it when the page opens.
    bridge: Option<(std::time::Instant, bool)>,
    set_text: String,
    edits: std::collections::HashMap<&'static str, String>,
    settings_json: Option<serde_json::Value>,
    /// The engine's settings as they stood when the Options dialog opened, and the keys the
    /// dialog has written since. Cancel puts those keys back to these values, so the button
    /// does what its word says instead of closing over changes that are already saved.
    settings_snapshot: Option<serde_json::Value>,
    settings_touched: Vec<String>,
    cat_edit: Option<usize>,
    cat_confirm: Option<usize>,
    cat_buf: [String; 3],
    video_formats: Vec<(String, String, String)>,
    video_picked: usize,
    video_title: String,
    /// The probed length in seconds; 0.0 means the probe did not publish one, and then the
    /// trim is not checked against it (an unknown length is not a bound of zero).
    video_duration: f64,
    /// The engine's own category NAME (not the translated label), which is what a
    /// settings write resolves. Empty means the dialog has not picked one.
    video_category: String,
    video_status: String,
    grab_tab: u8,
    magnet: String,
    rss_url: String,
    rss_feeds: Vec<(String, String, bool)>,
    rss_note: String,
    /// The engine's scheduler windows: (start "HH:MM", end "HH:MM", days, kbps).
    sched: Vec<(String, String, Vec<u8>, i32)>,
    sched_note: String,
    sched_tab: u8,
    /// The Mini Monitor panel, and the app menu it is opened from (index.html #minimon).
    minimon: bool,
    menu: bool,
    /// The app menu's Language submenu, expanded in place (index.html .langroot.open).
    langsub: bool,
    /// index.html body.compact-layout: cards by default, one tighter row per download when
    /// the View menu's Layout item is switched off.
    layout_cards: bool,
    /// The file picker behind the menu's list export and import: 0 import .a72list,
    /// 1 import .ef2, 2 export .a72list, 3 export .ef2.
    /// The document the content picker is showing, as the source described it. Filled by the
    /// picker's probe before the dialog opens; empty until something was read.
    torrent_content: TorrentContent,
    pick_mode: u8,
    pick_dir: String,
    pick_entries: Vec<(String, bool)>,
    pick_name: String,
    pick_err: String,
    /// The engine's answer to statsGet, kept while the Statistics dialog is open.
    stats: Option<serde_json::Value>,
    /// The rates this app itself sampled, oldest first: the panel's graph plots these and
    /// nothing else, so the curve is measured instead of drawn to look right.
    spd_hist: Vec<u64>,
    /// The header's search field (index.html #tbSearch): the button opens it, and what is
    /// typed filters the download lists. The reference keeps the query in `searchQ`.
    search_open: bool,
}

/// What the binary hands the view before the window opens: the engine adapter, the
/// catalogue, the interface language and the theme name.
type Boot = (Box<dyn Source>, Catalog, String, String, ShellPrefs);

static BOOT: Mutex<Option<Boot>> = Mutex::new(None);

/// `boot()` reads the boot cell, so two tests must not run it at once. Module level rather
/// than inside one test module: the settings tests below boot a real engine through it too.
#[cfg(test)]
static BOOT_LOCK: Mutex<()> = Mutex::new(());

// ---------------------------------------------------------------------------
// Pinned constructors: every child is an Element before it enters a Vec
// ---------------------------------------------------------------------------

/// A row reads right to left in Arabic; a column never reverses, because its first child is
/// the top one in every direction.
fn order<T>(rtl: bool, mut v: Vec<T>) -> Vec<T> {
    if rtl {
        v.reverse();
    }
    v
}

fn row_of(children: Vec<Element<'static, Msg>>, gap: f32) -> Element<'static, Msg> {
    Element::from(
        Row::with_children(children)
            .spacing(gap)
            .align_y(Alignment::Center),
    )
}

fn row_top(children: Vec<Element<'static, Msg>>, gap: f32) -> Element<'static, Msg> {
    Element::from(
        Row::with_children(children)
            .spacing(gap)
            .align_y(Alignment::Start),
    )
}

fn col_of(children: Vec<Element<'static, Msg>>, gap: f32) -> Element<'static, Msg> {
    Element::from(Column::with_children(children).spacing(gap))
}

/// A row that takes the height it is given instead of the height of its children. A Fill child
/// inside a row that shrinks to its content resolves to zero, which is how a scrollable ends up
/// with no height and paints nothing.
fn row_top_fill(children: Vec<Element<'static, Msg>>, gap: f32) -> Element<'static, Msg> {
    Element::from(
        Row::with_children(children)
            .spacing(gap)
            .align_y(Alignment::Start)
            .height(Length::Fill),
    )
}

/// The same for a column: Fill children only get space when the column itself is Fill.
fn col_fill(children: Vec<Element<'static, Msg>>, gap: f32) -> Element<'static, Msg> {
    Element::from(
        Column::with_children(children)
            .spacing(gap)
            .height(Length::Fill),
    )
}

fn scroll_fill(inner: Element<'static, Msg>) -> Element<'static, Msg> {
    Element::from(
        scrollable(Element::from(Container::new(inner).width(Length::Fill)))
            .height(Length::Fill)
            .direction(scrollable::Direction::Vertical(
                scrollable::Scrollbar::new()
                    .width(6)
                    .margin(0)
                    .scroller_width(6),
            )),
    )
}

/// A column whose children start from the leading edge, so an Arabic window stacks them on the
/// right instead of the left. `col_of` leaves the cross axis at its default, which is the left
/// edge in both directions.
fn col_dir(app: &App, children: Vec<Element<'static, Msg>>, gap: f32) -> Element<'static, Msg> {
    Element::from(
        Column::with_children(children)
            .spacing(gap)
            .align_x(if app.rtl() {
                Alignment::End
            } else {
                Alignment::Start
            }),
    )
}

fn wide(child: Element<'static, Msg>) -> Element<'static, Msg> {
    Element::from(Container::new(child).width(Length::Fill))
}

fn fixed(child: Element<'static, Msg>, w: f32) -> Element<'static, Msg> {
    Element::from(Container::new(child).width(Length::Fixed(w)))
}

fn part(child: Element<'static, Msg>, portion: u16) -> Element<'static, Msg> {
    Element::from(Container::new(child).width(Length::FillPortion(portion)))
}

/// A hero panel: same widths as `part`, but the three panels share the band height.
fn hero_part(child: Element<'static, Msg>, portion: u16) -> Element<'static, Msg> {
    Element::from(
        Container::new(child)
            .width(Length::FillPortion(portion))
            .height(Length::Fill),
    )
}

fn gap(w: f32) -> Element<'static, Msg> {
    Element::from(text(" ").width(Length::Fixed(w)))
}

fn filler() -> Element<'static, Msg> {
    Element::from(text(" ").width(Length::Fill))
}

/// Every run of Latin letters, digits and the punctuation that lives inside them is wrapped
/// in a first-strong isolate (U+2068) and popped (U+2069) before the string reaches a text
/// widget. This is the single place the direction of a mixed string is settled: an Arabic
/// sentence keeps its words where the pack put them, and a Latin word or number inside it
/// keeps its own order instead of dragging its neighbours. In a left-to-right string the
/// isolate changes nothing visible, so one rule serves both directions and nothing else in
/// the file has to know which way the window reads.
fn isolated_runs(s: &str) -> String {
    let latin = |c: char| {
        c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '/' | ':' | '+' | '%' | '\\')
    };
    // A separator between two Latin characters belongs to the run: `1.77 GiB`, `AFRAIM72 BT`
    // and `AFRAIM72 BT · DHT` are one thing on the page and must travel as one, or an
    // Arabic sentence reorders their pieces around each other.
    let glue = |c: char| c == ' ' || c == '\u{00B7}';
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len() + 8);
    let mut run = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if latin(c) {
            run.push(c);
            i += 1;
            continue;
        }
        if glue(c) && run.chars().last().is_some_and(latin) {
            let mut j = i;
            while j < chars.len() && glue(chars[j]) {
                j += 1;
            }
            if chars.get(j).copied().is_some_and(latin) {
                run.extend(chars[i..j].iter());
                i = j;
                continue;
            }
        }
        if !run.is_empty() {
            out.push('\u{2068}');
            out.push_str(&run);
            out.push('\u{2069}');
            run.clear();
        }
        out.push(c);
        i += 1;
    }
    if !run.is_empty() {
        out.push('\u{2068}');
        out.push_str(&run);
        out.push('\u{2069}');
    }
    out
}

fn micro(s: impl Into<String>) -> Element<'static, Msg> {
    micro_c(s, pal().txt3)
}

/// The same micro label in a colour the surface asks for. `.hero-speed .micro` sets
/// `#7E9CCB` on the navy band (index.html:176) while the card labels stay `--txt3`, and the
/// capitals and letter-spacing are the label's own, not the surface's.
fn micro_c(s: impl Into<String>, color: Color) -> Element<'static, Msg> {
    // `.micro{letter-spacing:.14em;text-transform:uppercase}` (index.html:86): the page
    // sets every micro label in capitals, so the native one is capitalised here rather
    // than at each of its call sites.
    let s = isolated_runs(&s.into().to_uppercase());
    Element::from(
        text(s.clone())
            .size(10.5)
            .font(font_for_bold(&s))
            .color(color)
            .shaping(Shaping::Advanced),
    )
}

fn txt_c(s: impl Into<String>, size: f32, color: Color) -> Element<'static, Msg> {
    let s = isolated_runs(&s.into());
    Element::from(
        text(s.clone())
            .size(size)
            .font(font_for(&s))
            .color(color)
            .shaping(Shaping::Advanced),
    )
}

fn bold(s: impl Into<String>, size: f32, color: Color) -> Element<'static, Msg> {
    let s = isolated_runs(&s.into());
    Element::from(
        text(s.clone())
            .size(size)
            .color(color)
            .font(font_for_bold(&s))
            .shaping(Shaping::Advanced),
    )
}

fn card_shadow() -> iced::Shadow {
    look_def().shadow
}

/// `.acard` / `.panelcard`
fn card(child: Element<'static, Msg>) -> Element<'static, Msg> {
    let inner = Element::from(Container::new(child).padding(14).width(Length::Fill).style(
        |_t: &Theme| container::Style {
            background: Some(card_fill()),
            border: iced::border::rounded(R_LG).width(1.0).color(pal().line),
            shadow: card_shadow(),
            ..Default::default()
        },
    ));
    match look_def().shadow2 {
        // The look's second shadow is painted by a container behind the card, so both land.
        Some(sh2) => Element::from(Container::new(inner).width(Length::Fill).style(
            move |_t: &Theme| container::Style {
                background: Some(pal().card.into()),
                border: iced::border::rounded(R_LG),
                shadow: sh2,
                ..Default::default()
            },
        )),
        None => inner,
    }
}

/// The card's fill: a colour, or the gradient `.look-clay` gives it.
fn card_fill() -> iced::Background {
    match look_def().card_grad {
        Some((from, to)) => iced::Background::Gradient(
            iced::gradient::Linear::new(145.0_f32.to_radians())
                .add_stop(0.0, from)
                .add_stop(1.0, to)
                .into(),
        ),
        None => pal().card.into(),
    }
}

/// `.chip`
fn chip(label: impl Into<String>, tone: Option<Color>) -> Element<'static, Msg> {
    let label = label.into();
    let (bg, fg) = match tone {
        Some(x) if x == pal().good => (pal().good_soft, pal().good),
        Some(x) if x == pal().bad => (pal().bad_soft, pal().bad),
        Some(x) if x == pal().acc => (pal().acc_soft, pal().acc),
        Some(x) if x == pal().warn => (pal().warn_soft, pal().warn_ink),
        _ => (pal().chip_bg, pal().txt2),
    };
    Element::from(
        Container::new(txt_c(label, 11.5, fg))
            .height(Length::Fixed(28.0))
            .padding([0, 12])
            .align_y(Alignment::Center)
            .style(move |_t: &Theme| container::Style {
                background: Some(bg.into()),
                border: iced::border::rounded(999),
                ..Default::default()
            }),
    )
}

/// A checkbox row at the reading edge. iced's own checkbox keeps the box on the physical left
/// of its text, and a plain row lays out from the physical left whatever the language, so
/// Arabic would leave the box - and the whole row - on the wrong side. The box goes to the
/// reading edge with its label, and the label still toggles when the row carries an action.
/// A dialog that only paints the reference's controls passes `None` and keeps the box inert.
fn check_row(
    app: &App,
    label: String,
    on: bool,
    make: Option<fn(bool) -> Msg>,
) -> Element<'static, Msg> {
    let al = if app.rtl() {
        Alignment::End
    } else {
        Alignment::Start
    };
    let mark = match make {
        Some(f) => Element::from(checkbox(on).size(14).on_toggle(f)),
        None => Element::from(checkbox(on).size(14)),
    };
    let words = match make {
        Some(f) => Element::from(mouse_area(txt_c(label, 11.5, pal().txt)).on_press(f(!on))),
        None => txt_c(label, 11.5, pal().txt),
    };
    Element::from(
        Container::new(row_of(order(app.rtl(), vec![mark, words]), 8.0))
            .width(Length::Fill)
            .align_x(al),
    )
}

/// How one part's bar is painted, from the reference's own three states (index.html:3073).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SegFill {
    /// `frac>=1`: the part is done.
    Full,
    /// `frac>0`: the part is transferring.
    Active,
    /// `frac==0`: nothing yet.
    Off,
}

fn seg_fill(frac: f32) -> SegFill {
    if frac >= 1.0 {
        SegFill::Full
    } else if frac > 0.0 {
        SegFill::Active
    } else {
        SegFill::Off
    }
}

/// The row of part bars. One bar per part, painted from that part's own fraction; a single
/// part IS the whole item, so its bar is the item's progress. The reference draws a
/// transferring part as diagonal stripes (`i.on.act`, index.html:447); a static render has no
/// animation, so the stripes are drawn as fixed alternating blocks in the same two blues.
fn parts_bar(seg_frac: &[f32], parts: u32, progress: f32) -> Element<'static, Msg> {
    // A single-part download is one cell like any other, not a proportional bar. The
    // reference never paints a width from the figure: `.seg8 i` is `flex:1` whatever its
    // fraction, and the fraction only picks the cell's colour (index.html:444-447). So a
    // one-part item at 10% is one full-width cell in the striped "transferring" tone, and a
    // measured 1128px cell carrying a striped 1128px is what the old page draws.
    let fracs: Vec<f32> = if seg_frac.is_empty() {
        // No per-part figures from the source: one cell for a single part, painted from the
        // item's own progress, and empty cells for a multi-part item rather than spreading
        // one figure across them.
        if parts <= 1 {
            vec![progress.clamp(0.0, 1.0)]
        } else {
            vec![0.0; parts as usize]
        }
    } else {
        seg_frac.to_vec()
    };
    let mut cells: Vec<Element<'static, Msg>> = Vec::new();
    for frac in &fracs {
        let cell: Element<'static, Msg> = match seg_fill(*frac) {
            SegFill::Off => part(
                Element::from(
                    Container::new(text(" "))
                        .width(Length::Fill)
                        .height(Length::Fixed(8.0))
                        .style(|_t: &Theme| container::Style {
                            background: Some(pal().track.into()),
                            border: iced::border::rounded(99),
                            ..Default::default()
                        }),
                ),
                1,
            ),
            SegFill::Full => part(
                Element::from(
                    Container::new(text(" "))
                        .width(Length::Fill)
                        .height(Length::Fixed(8.0))
                        .style(|_t: &Theme| container::Style {
                            background: Some(pal().acc.into()),
                            border: iced::border::rounded(99),
                            ..Default::default()
                        }),
                ),
                1,
            ),
            SegFill::Active => {
                // Six alternating blocks: the reference's 45-degree stripes, held still.
                let mut blocks: Vec<Element<'static, Msg>> = Vec::new();
                for i in 0..6 {
                    let c = if i % 2 == 0 { pal().seg_a } else { pal().seg_b };
                    blocks.push(Element::from(
                        Container::new(text(" "))
                            .width(Length::FillPortion(1))
                            .height(Length::Fixed(8.0))
                            .style(move |_t: &Theme| container::Style {
                                background: Some(c.into()),
                                ..Default::default()
                            }),
                    ));
                }
                part(
                    Element::from(
                        Container::new(row_of(blocks, 0.0))
                            .width(Length::Fill)
                            .height(Length::Fixed(8.0))
                            .style(|_t: &Theme| container::Style {
                                border: iced::border::rounded(99),
                                ..Default::default()
                            }),
                    ),
                    1,
                )
            }
        };
        cells.push(cell);
    }
    row_of(cells, 4.0)
}

fn pbar(value: f32) -> Element<'static, Msg> {
    Element::from(
        progress_bar(0.0..=1.0, value.clamp(0.0, 1.0))
            .girth(10.0)
            .style(|_t: &Theme| progress_bar::Style {
                background: pal().track.into(),
                bar: pal().acc.into(),
                border: iced::border::rounded(99),
            }),
    )
}

/// A button in the page's idiom.
fn btn(label: impl Into<String>, primary: bool, msg: Msg) -> Element<'static, Msg> {
    let label = label.into();
    Element::from(
        button(Element::from(
            text(label.clone())
                .size(12.5)
                .font(font_for(&label))
                .color(if primary { Color::WHITE } else { pal().txt2 })
                .shaping(Shaping::Advanced)
                .wrapping(text::Wrapping::None),
        ))
        .padding([8, 16])
        .on_press(msg)
        .style(move |_t: &Theme, _s| button::Style {
            background: Some(
                if primary {
                    pal().acc_btn
                } else {
                    pal().chip_bg
                }
                .into(),
            ),
            text_color: if primary { Color::WHITE } else { pal().txt2 },
            border: iced::border::rounded(R_SM),
            ..Default::default()
        }),
    )
}

/// A primary button with a leading mark. The reference's Start download carries
/// `#i-download` beside its label (index.html:1999).
fn btn_pri_icon(rtl: bool, icon: u8, label: impl Into<String>, msg: Msg) -> Element<'static, Msg> {
    let label = label.into();
    Element::from(
        button(Element::from(row_of(
            order(
                rtl,
                vec![
                    bar_glyph(icon, Color::WHITE),
                    Element::from(
                        text(label.clone())
                            .size(12.5)
                            .font(font_for(&label))
                            .color(Color::WHITE)
                            .shaping(Shaping::Advanced)
                            .wrapping(text::Wrapping::None),
                    ),
                ],
            ),
            7.0,
        )))
        .padding([8, 16])
        .on_press(msg)
        .style(|_t: &Theme, _s| button::Style {
            background: Some(pal().acc.into()),
            text_color: Color::WHITE,
            border: iced::border::rounded(R_SM),
            ..Default::default()
        }),
    )
}

/// A button the engine cannot back yet: shown, dimmed, with no action. The reason is
/// printed next to it by the caller; hiding it would hide the gap.
fn btn_off(label: impl Into<String>) -> Element<'static, Msg> {
    let label = label.into();
    Element::from(
        Container::new(
            text(label.clone())
                .size(12.5)
                .font(font_for(&label))
                .color(pal().txt3)
                .shaping(Shaping::Advanced)
                .wrapping(text::Wrapping::None),
        )
        .padding([8, 16])
        .style(|_t: &Theme| container::Style {
            background: Some(pal().chip_bg.into()),
            border: iced::border::rounded(R_SM),
            ..Default::default()
        }),
    )
}

/// The reference's own disabled state for a card's action button:
/// `.bcard .acts button:disabled{opacity:.55;pointer-events:none}` (index.html:834).
/// A button painted with it does not accept a press either, because it is a Container,
/// not a Button - there is nothing to press.
fn btn_off_dim(label: impl Into<String>) -> Element<'static, Msg> {
    let label = label.into();
    let dim = |c: Color| Color { a: 0.55, ..c };
    Element::from(
        Container::new(
            text(label.clone())
                .size(12.5)
                .font(font_for(&label))
                .color(dim(pal().txt3))
                .shaping(Shaping::Advanced)
                .wrapping(text::Wrapping::None),
        )
        .padding([8, 16])
        .style(move |_t: &Theme| container::Style {
            background: Some(dim(pal().chip_bg).into()),
            border: iced::border::rounded(R_SM),
            ..Default::default()
        }),
    )
}

/// One place a value enters a catalogue sentence. `slots` are the placeholders exactly as the
/// pack writes them - `{0}` in a numbered sentence, `{name}` in a named one - so no caller
/// formats braces and no caller decides how a value is joined to the words around it. Nothing
/// here isolates or reorders: every string this returns is painted through micro(), txt_c() or
/// bold(), and the paint boundary settles direction once for all of them.
fn fill(template: &str, slots: &[(&str, &str)]) -> String {
    let mut out = String::from(template);
    for (slot, value) in slots {
        // A pack writes a numbered slot as `{0}` and a named one as `{name}`. A caller that
        // hands over the bare name is asking for that same placeholder, so the braces are put
        // on here rather than at every call site: replacing a bare "0" in a template that
        // carries `{0}` leaves the braces behind and paints "{00:00}", which is exactly the
        // shape this helper exists to make impossible.
        if slot.starts_with('{') {
            out = out.replace(slot, value);
        } else {
            out = out.replace(&format!("{{{slot}}}"), value);
        }
    }
    out
}

fn tf(app: &App, key: &str, vars: &[(&str, &str)]) -> String {
    fill(&app.tr(key), vars).trim().to_string()
}

/// A status chip sitting on the navy band: translucent, not the light card chip.
fn hero_chip(child: Element<'static, Msg>) -> Element<'static, Msg> {
    Element::from(Container::new(child).padding([4, 10]).style(|_t: &Theme| {
        container::Style {
            background: Some(c(0x16, 0x30, 0x58).into()),
            border: iced::border::rounded(99)
                .width(1.0)
                .color(c(0x2A, 0x44, 0x6E)),
            ..Default::default()
        }
    }))
}

/// `.bigic.info` (index.html:469-472): a 46px tile, `--accSoft` fill, radius 13, carrying a
/// 22px sprite mark in `--accText`. The reference's dialog heads lead with one.
fn bigic(kind: u8) -> Element<'static, Msg> {
    Element::from(
        Container::new(Element::from(
            canvas::Canvas::new(Glyph { kind })
                .width(Length::Fixed(22.0))
                .height(Length::Fixed(22.0)),
        ))
        .width(Length::Fixed(46.0))
        .height(Length::Fixed(46.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(|_t: &Theme| container::Style {
            background: Some(c(0xE9, 0xF1, 0xFE).into()),
            border: iced::border::rounded(13),
            ..Default::default()
        }),
    )
}

/// The head's close tile, `.dlg-head .x` (index.html:460-462): a 30x30 tile carrying the
/// sprite's mark in `--txt3`. The reference gives every dialog one, and two of this build's
/// three help screens could only be left with the keyboard.
fn dlg_x() -> Element<'static, Msg> {
    Element::from(
        button(txt_c("\u{2715}", 13.0, pal().txt3))
            .padding([5, 9])
            .on_press(Msg::CloseDialog)
            .style(|_t: &Theme, _s| button::Style {
                background: None,
                text_color: pal().txt3,
                ..Default::default()
            }),
    )
}

fn hline() -> Element<'static, Msg> {
    Element::from(
        Container::new(text(" "))
            .width(Length::Fill)
            .height(Length::Fixed(1.0))
            .style(|_t: &Theme| container::Style {
                background: Some(pal().line.into()),
                ..Default::default()
            }),
    )
}

fn dot() -> Element<'static, Msg> {
    Element::from(
        Container::new(text(" "))
            .width(Length::Fixed(6.0))
            .height(Length::Fixed(6.0))
            .style(|_t: &Theme| container::Style {
                background: Some(c(0x22, 0xC5, 0x5E).into()),
                border: iced::border::rounded(99),
                ..Default::default()
            }),
    )
}

fn fmt_size(b: u64) -> String {
    // One rule for every size in the interface, the same one human_bytes applies: binary
    // units, no fraction below a KiB, two decimals at GiB and TiB, one below that.
    human_bytes(b.min(i64::MAX as u64) as i64)
}

/// A size in bytes as the reference prints it, and a dash when the engine has not said what
/// the size is yet.
///
/// The engine reports an unknown total as -1, and casting that to u64 wraps to u64::MAX:
/// divided by 1024^3 that is 17179869184.00, which is exactly what a downloading row printed
/// beside a GB label. The sign is checked before the cast, so a negative can never reach
/// `fmt_size`, and a total nobody knows paints the same dash the disk card paints.
fn fmt_size_known(size: i64) -> String {
    if size <= 0 {
        return "—".to_string();
    }
    fmt_size(size as u64)
}

/// The reference's fmtEta: what is left at the current rate, as mm:ss, and 00:00 when there
/// is no rate to divide by. The card prints it either way (index.html's card template).
fn fmt_eta(size: i64, progress: f32, speed_bps: u64) -> String {
    if speed_bps == 0 {
        return "00:00".to_string();
    }
    let left = (size as f64 * (1.0 - progress as f64)).max(0.0);
    let secs = (left / speed_bps as f64).round() as u64;
    if secs >= 3600 {
        format!(
            "{:02}:{:02}:{:02}",
            secs / 3600,
            (secs % 3600) / 60,
            secs % 60
        )
    } else {
        format!("{:02}:{:02}", secs / 60, secs % 60)
    }
}

fn fmt_speed(bps: u64) -> String {
    // The reference prints the rate it was given, and an idle item's rate is zero: the card
    // reads "0 KB/s" there, so it reads "0 KB/s" here instead of going blank.
    if bps == 0 {
        return "0 KB/s".to_string();
    }
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    if bps >= MB {
        format!("{:.1} MB/s", bps as f64 / MB as f64)
    } else {
        format!("{:.0} KB/s", bps as f64 / KB as f64)
    }
}

pub(crate) fn human_bytes(n: i64) -> String {
    if n <= 0 {
        return "0 B".to_string();
    }
    let n = n as f64;
    // Binary units, because the count is binary: the divisor is 1024 and the reference prints
    // KiB/MiB/GiB. "GB" over a 1024 divisor was wrong in every panel that showed a size.
    const U: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut v = n;
    let mut i = 0;
    while v >= 1024.0 && i + 1 < U.len() {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        // Nothing below a KiB carries a fraction.
        return format!("{} B", v as i64);
    }
    // The reference's own column: two decimals at GiB and TiB, one below that. That is what
    // makes 1.77 GiB, 6.2 MiB, 101.4 KiB and 927.0 MiB come out as the reference shows them.
    if i >= 3 {
        format!("{v:.2} {}", U[i])
    } else {
        format!("{v:.1} {}", U[i])
    }
}

/// A file name is a left-to-right run even inside an Arabic paragraph: without isolation the
/// extension detaches and lands at the wrong edge. U+2066 LRI ... U+2069 PDI.
pub fn ltr_run(s: &str) -> String {
    format!("\u{2066}{s}\u{2069}")
}

/// State to action. Total on purpose: a completed download never offers Resume.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Pause,
    Resume,
    Open,
}

pub fn action_for(state: &str) -> Option<Act> {
    match state {
        "Downloading" | "Probing" | "Assembling" | "Seeding" | "Queued" | "Connecting"
        | "Starting" => Some(Act::Pause),
        "Paused" | "Stopped" => Some(Act::Resume),
        "Completed" | "Done" => Some(Act::Open),
        "Missing" | "Failed" | "Error" => Some(Act::Resume),
        _ => None,
    }
}

/// The card's one control carries the action it performs, so a paused item never shows a
/// pause mark on the button that resumes it: bars for a running item, the transport's play
/// triangle for a paused one, an arrow for a finished one, and a dash where the engine
/// offers no action at all.
fn act_icon(action: Option<Act>) -> Element<'static, Msg> {
    let bar = || -> Element<'static, Msg> {
        Element::from(
            Container::new(text(" "))
                .width(Length::Fixed(3.0))
                .height(Length::Fixed(11.0))
                .style(|_t: &Theme| container::Style {
                    background: Some(pal().txt3.into()),
                    border: iced::border::rounded(1),
                    ..Default::default()
                }),
        )
    };
    match action {
        Some(Act::Pause) => row_of(vec![bar(), bar()], 3.0),
        Some(Act::Resume) => txt_c("\u{25B6}", 10.0, pal().txt3),
        Some(Act::Open) => txt_c("\u{2197}", 12.0, pal().txt3),
        None => Element::from(
            Container::new(text(" "))
                .width(Length::Fixed(9.0))
                .height(Length::Fixed(2.0))
                .style(|_t: &Theme| container::Style {
                    background: Some(pal().txt3.into()),
                    border: iced::border::rounded(1),
                    ..Default::default()
                }),
        ),
    }
}

/// Engine enum name -> `state.<name>`, `state.unknown` as the fallback, never a blank cell.
pub fn state_label(tr: impl Fn(&str) -> String, state: &str) -> String {
    let key = format!("state.{}", state.to_ascii_lowercase());
    let word = tr(&key);
    if word != key {
        return word;
    }
    let unknown = tr("state.unknown");
    if unknown != "state.unknown" {
        return unknown;
    }
    "Unknown".to_string()
}

// ---------------------------------------------------------------------------
// The ring (the page draws an SVG circle with a stroked arc)
// ---------------------------------------------------------------------------

/// The collapsible rows' leading marks, drawn as paths for the same reason the
/// header icon is: a typed glyph is a tofu box wherever the font lacks it.
struct Glyph {
    kind: u8,
}

// ---------------------------------------------------------------------------
// The speed-limit slider. iced's own slider always fills from the left, so the
// RTL page gets one that fills from the right and puts the minimum there.
// ---------------------------------------------------------------------------

struct LimitSlider {
    value: u32,
    rtl: bool,
    /// Empty on the progress dialog; a settings key elsewhere, so a drag writes
    /// that key through the same `settingsWrite` path as the text fields.
    key: &'static str,
    /// False while the per-item cap is off, so the track reads as inert.
    live: bool,
}

impl LimitSlider {
    fn slide(&self, v: u32) -> Msg {
        if self.key.is_empty() {
            Msg::PdLimitSlide(v)
        } else {
            Msg::Edit(self.key, v.to_string())
        }
    }

    fn release(&self) -> Msg {
        if self.key.is_empty() {
            Msg::PdLimitApply
        } else {
            Msg::SetNum(self.key)
        }
    }

    const MIN: u32 = 1;
    const MAX: u32 = 64;
    /// Half the thumb, so the thumb never hangs over the edge of its track.
    const PAD: f32 = 9.0;

    fn value_at(&self, x: f32, w: f32) -> u32 {
        slider_value(self.rtl, x, w, Self::MIN, Self::MAX, self.value)
    }
}

/// The value under a pointer at `x` on a track `w` wide: the one piece of the
/// slider that can be checked without a window, in either direction.
fn slider_value(rtl: bool, x: f32, w: f32, min: u32, max: u32, fallback: u32) -> u32 {
    let (x0, x1) = (LimitSlider::PAD, w - LimitSlider::PAD);
    if x1 <= x0 || max <= min {
        return fallback;
    }
    let f = if rtl {
        (x1 - x) / (x1 - x0)
    } else {
        (x - x0) / (x1 - x0)
    };
    let f = f.clamp(0.0, 1.0);
    min + (f * (max - min) as f32).round() as u32
}

impl canvas::Program<Msg> for LimitSlider {
    /// Whether a press is being dragged, so a move keeps updating the value.
    type State = bool;

    fn update(
        &self,
        dragging: &mut bool,
        event: &canvas::Event,
        bounds: iced::Rectangle,
        cursor: iced::mouse::Cursor,
    ) -> Option<canvas::Action<Msg>> {
        use iced::mouse;
        match event {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let at = cursor.position_over(bounds)?;
                *dragging = true;
                let v = self.value_at(at.x, bounds.width);
                Some(canvas::Action::publish(self.slide(v)).and_capture())
            }
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) if *dragging => {
                let at = cursor.position()?;
                let v = self.value_at(at.x, bounds.width);
                Some(canvas::Action::publish(self.slide(v)).and_capture())
            }
            canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                if *dragging =>
            {
                *dragging = false;
                Some(canvas::Action::publish(self.release()).and_capture())
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        _dragging: &bool,
        renderer: &iced::Renderer,
        _theme: &Theme,
        bounds: iced::Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let y = bounds.height / 2.0;
        let (x0, x1) = (Self::PAD, w - Self::PAD);
        let f = (self.value.saturating_sub(Self::MIN)) as f32 / (Self::MAX - Self::MIN) as f32;
        let tx = if self.rtl {
            x1 - f * (x1 - x0)
        } else {
            x0 + f * (x1 - x0)
        };
        let track = |a: f32, b: f32| {
            canvas::Path::rectangle(
                iced::Point::new(a, y - 3.0),
                iced::Size::new((b - a).max(0.0), 6.0),
            )
        };
        frame.fill(&track(x0, x1), pal().track);
        if self.live {
            if self.rtl {
                frame.fill(&track(tx, x1), pal().acc);
            } else {
                frame.fill(&track(x0, tx), pal().acc);
            }
        }
        let thumb = canvas::Path::circle(iced::Point::new(tx, y), 8.5);
        frame.fill(&thumb, pal().card);
        frame.stroke(
            &thumb,
            canvas::Stroke::default()
                .with_color(if self.live { pal().acc } else { pal().txt3 })
                .with_width(if self.live { 2.0 } else { 1.5 }),
        );
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        _dragging: &bool,
        bounds: iced::Rectangle,
        cursor: iced::mouse::Cursor,
    ) -> iced::mouse::Interaction {
        if cursor.is_over(bounds) {
            iced::mouse::Interaction::Pointer
        } else {
            iced::mouse::Interaction::default()
        }
    }
}

impl canvas::Program<Msg> for Glyph {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &iced::Renderer,
        _theme: &Theme,
        bounds: iced::Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;
        let p = |x: f32, y: f32| iced::Point::new(w * x, h * y);
        match self.kind {
            // bolt
            0 => {
                let pts = [
                    p(0.58, 0.02),
                    p(0.20, 0.56),
                    p(0.46, 0.56),
                    p(0.40, 0.98),
                    p(0.80, 0.42),
                    p(0.54, 0.42),
                ];
                frame.fill(
                    &canvas::Path::new(|b| {
                        b.move_to(pts[0]);
                        for q in &pts[1..] {
                            b.line_to(*q);
                        }
                        b.close();
                    }),
                    pal().txt3,
                );
            }
            // pen
            1 => {
                let pts = [
                    p(0.70, 0.06),
                    p(0.94, 0.30),
                    p(0.34, 0.90),
                    p(0.08, 0.94),
                    p(0.14, 0.66),
                ];
                frame.fill(
                    &canvas::Path::new(|b| {
                        b.move_to(pts[0]);
                        for q in &pts[1..] {
                            b.line_to(*q);
                        }
                        b.close();
                    }),
                    pal().txt3,
                );
            }
            // moon: a disc with the card's own colour laid over it
            2 => {
                frame.fill(&canvas::Path::circle(p(0.46, 0.52), w * 0.36), pal().txt3);
                frame.fill(&canvas::Path::circle(p(0.64, 0.40), w * 0.34), pal().card);
            }
            // film: a frame with sprocket holes and a play mark, for the video screens
            5 => {
                let rect = |x0: f32, y0: f32, x1: f32, y1: f32| {
                    canvas::Path::rectangle(
                        p(x0, y0),
                        iced::Size::new(w * (x1 - x0), h * (y1 - y0)),
                    )
                };
                let tint = c(0xE9, 0xF1, 0xFE);
                frame.fill(&rect(0.06, 0.16, 0.94, 0.84), pal().acc);
                frame.fill(&rect(0.16, 0.26, 0.84, 0.74), tint);
                for i in 0..3 {
                    let y = 0.22 + i as f32 * 0.20;
                    frame.fill(&rect(0.09, y, 0.13, y + 0.08), tint);
                    frame.fill(&rect(0.87, y, 0.91, y + 0.08), tint);
                }
                let tri = [p(0.44, 0.40), p(0.62, 0.50), p(0.44, 0.60)];
                frame.fill(
                    &canvas::Path::new(|b| {
                        b.move_to(tri[0]);
                        b.line_to(tri[1]);
                        b.line_to(tri[2]);
                        b.close();
                    }),
                    pal().acc,
                );
            }
            // zap, accent: the same bolt on the soft-blue card
            6 => {
                let pts = [
                    p(0.58, 0.02),
                    p(0.20, 0.56),
                    p(0.46, 0.56),
                    p(0.40, 0.98),
                    p(0.80, 0.42),
                    p(0.54, 0.42),
                ];
                frame.fill(
                    &canvas::Path::new(|b| {
                        b.move_to(pts[0]);
                        for q in &pts[1..] {
                            b.line_to(*q);
                        }
                        b.close();
                    }),
                    pal().acc,
                );
            }
            // check: a tick, in the accent
            8 => {
                frame.fill(&canvas::Path::circle(p(0.5, 0.5), w * 0.5), pal().acc);
                frame.stroke(
                    &canvas::Path::new(|b| {
                        b.move_to(p(0.27, 0.52));
                        b.line_to(p(0.44, 0.68));
                        b.line_to(p(0.74, 0.34));
                    }),
                    canvas::Stroke::default()
                        .with_color(Color::WHITE)
                        .with_width(1.6),
                );
            }
            // empty radio ring
            9 => {
                frame.stroke(
                    &canvas::Path::circle(p(0.5, 0.5), w * 0.45),
                    canvas::Stroke::default()
                        .with_color(pal().line)
                        .with_width(1.2),
                );
            }
            // shield outline for the address bar
            10 => {
                frame.stroke(
                    &canvas::Path::new(|b| {
                        b.move_to(p(0.5, 0.05));
                        b.line_to(p(0.9, 0.2));
                        b.line_to(p(0.9, 0.55));
                        b.line_to(p(0.5, 0.95));
                        b.line_to(p(0.1, 0.55));
                        b.line_to(p(0.1, 0.2));
                        b.close();
                    }),
                    canvas::Stroke::default()
                        .with_color(pal().good)
                        .with_width(1.3),
                );
            }
            // play triangle
            11 => {
                frame.fill(
                    &canvas::Path::new(|b| {
                        b.move_to(p(0.15, 0.05));
                        b.line_to(p(0.9, 0.5));
                        b.line_to(p(0.15, 0.95));
                        b.close();
                    }),
                    Color::WHITE,
                );
            }
            // the player's night scene: two ridges on the dark field
            7 => {
                frame.fill(
                    &canvas::Path::new(|b| {
                        b.move_to(p(0.0, 1.0));
                        b.line_to(p(0.0, 0.78));
                        b.line_to(p(0.22, 0.58));
                        b.line_to(p(0.45, 0.80));
                        b.line_to(p(0.6, 0.66));
                        b.line_to(p(1.0, 0.95));
                        b.line_to(p(1.0, 1.0));
                        b.close();
                    }),
                    c(0x16, 0x2B, 0x4D),
                );
            }
            // alert: a triangle with a bar and a dot
            12 => {
                frame.fill(
                    &canvas::Path::new(|b| {
                        b.move_to(p(0.5, 0.05));
                        b.line_to(p(0.97, 0.92));
                        b.line_to(p(0.03, 0.92));
                        b.close();
                    }),
                    c(0xC7, 0x77, 0x00),
                );
                frame.fill(
                    &canvas::Path::rectangle(p(0.46, 0.34), iced::Size::new(w * 0.08, h * 0.32)),
                    Color::WHITE,
                );
                frame.fill(&canvas::Path::circle(p(0.5, 0.78), w * 0.05), Color::WHITE);
            }
            // refresh: an open ring and an arrowhead
            13 => {
                let n = 22;
                frame.stroke(
                    &canvas::Path::new(|b| {
                        for i in 0..=n {
                            let a = 0.6 + (i as f32 / n as f32) * 4.9;
                            let q = p(0.5 + 0.36 * a.cos(), 0.5 + 0.36 * a.sin());
                            if i == 0 {
                                b.move_to(q)
                            } else {
                                b.line_to(q)
                            }
                        }
                    }),
                    canvas::Stroke::default()
                        .with_color(pal().acc)
                        .with_width(2.0),
                );
                frame.fill(
                    &canvas::Path::new(|b| {
                        b.move_to(p(0.88, 0.12));
                        b.line_to(p(0.88, 0.5));
                        b.line_to(p(0.52, 0.34));
                        b.close();
                    }),
                    pal().acc,
                );
            }
            // folder: a tab and a body
            4 => {
                frame.fill(
                    &canvas::Path::rectangle(p(0.06, 0.24), iced::Size::new(w * 0.34, h * 0.16)),
                    pal().txt3,
                );
                frame.fill(
                    &canvas::Path::rectangle(p(0.06, 0.34), iced::Size::new(w * 0.88, h * 0.52)),
                    pal().txt3,
                );
            }
            // terminal: the sprite's #i-terminal (index.html:1280) - a chevron and a rule.
            // The CLI reference's head tile is the only place the page uses it.
            15 => {
                let ink = c(0x1B, 0x70, 0xDB);
                frame.stroke(
                    &canvas::Path::new(|b| {
                        b.move_to(p(0.1667, 0.7083));
                        b.line_to(p(0.4167, 0.5));
                        b.line_to(p(0.1667, 0.2917));
                        b.move_to(p(0.5, 0.7917));
                        b.line_to(p(0.8333, 0.7917));
                    }),
                    canvas::Stroke::default().with_color(ink).with_width(1.9),
                );
            }
            // video: the sprite's #i-video (index.html:1270) - a camera body and the lens
            // wedge beside it. Drawn from the reference's path data, not found in the set.
            16 => {
                let ink = c(0x1B, 0x70, 0xDB);
                frame.stroke(
                    &canvas::Path::rectangle(p(0.0833, 0.25), iced::Size::new(w * 0.5833, h * 0.5)),
                    canvas::Stroke::default().with_color(ink).with_width(1.7),
                );
                frame.stroke(
                    &canvas::Path::new(|b| {
                        b.move_to(p(0.6667, 0.4167));
                        b.line_to(p(0.9167, 0.2917));
                        b.line_to(p(0.9167, 0.7083));
                        b.line_to(p(0.6667, 0.5833));
                        b.close();
                    }),
                    canvas::Stroke::default().with_color(ink).with_width(1.7),
                );
            }
            // package: the sprite's #i-package (index.html:1275) - the box, its lid crease and
            // the spine down the front. Drawn from the reference's path data, not found.
            17 => {
                let ink = c(0x1B, 0x70, 0xDB);
                frame.stroke(
                    &canvas::Path::new(|b| {
                        b.move_to(p(0.875, 0.3333));
                        b.line_to(p(0.5, 0.125));
                        b.line_to(p(0.125, 0.3333));
                        b.line_to(p(0.125, 0.6667));
                        b.line_to(p(0.5, 0.875));
                        b.line_to(p(0.875, 0.6667));
                        b.close();
                    }),
                    canvas::Stroke::default().with_color(ink).with_width(1.7),
                );
                frame.stroke(
                    &canvas::Path::new(|b| {
                        b.move_to(p(0.125, 0.3333));
                        b.line_to(p(0.5, 0.5417));
                        b.line_to(p(0.875, 0.3333));
                    }),
                    canvas::Stroke::default().with_color(ink).with_width(1.7),
                );
                frame.stroke(
                    &canvas::Path::new(|b| {
                        b.move_to(p(0.5, 0.5417));
                        b.line_to(p(0.5, 0.875));
                    }),
                    canvas::Stroke::default().with_color(ink).with_width(1.7),
                );
            }
            // magnet: a solid horseshoe with pale tips, so it reads as a magnet
            _ => {
                let tile_bg = c(0xE8, 0xF0, 0xFD);
                frame.fill(
                    &canvas::Path::rectangle(p(0.14, 0.10), iced::Size::new(w * 0.22, h * 0.66)),
                    pal().acc,
                );
                frame.fill(
                    &canvas::Path::rectangle(p(0.64, 0.10), iced::Size::new(w * 0.22, h * 0.66)),
                    pal().acc,
                );
                frame.fill(
                    &canvas::Path::rectangle(p(0.14, 0.48), iced::Size::new(w * 0.72, h * 0.28)),
                    pal().acc,
                );
                frame.fill(
                    &canvas::Path::rectangle(p(0.14, 0.10), iced::Size::new(w * 0.22, h * 0.18)),
                    tile_bg,
                );
                frame.fill(
                    &canvas::Path::rectangle(p(0.64, 0.10), iced::Size::new(w * 0.22, h * 0.18)),
                    tile_bg,
                );
            }
        }
        vec![frame.into_geometry()]
    }
}

fn glyph(kind: u8) -> Element<'static, Msg> {
    Element::from(
        canvas::Canvas::new(Glyph { kind })
            .width(Length::Fixed(11.0))
            .height(Length::Fixed(12.0)),
    )
}

struct Ring {
    value: f32,
}

impl canvas::Program<Msg> for Ring {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &iced::Renderer,
        _theme: &Theme,
        bounds: iced::Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let ctr = iced::Point::new(bounds.width / 2.0, bounds.height / 2.0);
        let r = bounds.width.min(bounds.height) / 2.0 - 3.0;
        frame.stroke(
            &canvas::Path::circle(ctr, r),
            canvas::Stroke::default()
                .with_width(4.0)
                .with_color(pal().track),
        );
        let steps = (self.value.clamp(0.0, 1.0) * 120.0).round() as i32;
        for i in 0..steps {
            let a = -std::f32::consts::FRAC_PI_2 + (i as f32 / 120.0) * std::f32::consts::TAU;
            let p = iced::Point::new(ctr.x + r * a.cos(), ctr.y + r * a.sin());
            frame.fill(&canvas::Path::circle(p, 2.2), pal().acc);
        }
        vec![frame.into_geometry()]
    }
}

fn ring(value: f32) -> Element<'static, Msg> {
    ring_or(value, format!("{:.0}%", value * 100.0))
}

/// The disk panel's ring has nothing to report until the engine answers, so it shows the
/// page's dash rather than a confident 0%.
fn ring_or(value: f32, label: String) -> Element<'static, Msg> {
    let pct = label;
    let disc = Element::from(
        canvas::Canvas::new(Ring { value })
            .width(Length::Fixed(44.0))
            .height(Length::Fixed(44.0)),
    );
    let label = Element::from(
        Container::new(txt_c(pct, 12.5, pal().txt))
            .width(Length::Fixed(44.0))
            .height(Length::Fixed(44.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center),
    );
    Element::from(iced::widget::stack(vec![disc, label]))
}

// ---------------------------------------------------------------------------
// Shell
// ---------------------------------------------------------------------------

fn brand_mark() -> Element<'static, Msg> {
    brand_mark_sized(26.0, 15.0)
}

/// The app's logo, one element at any size: the title bar draws it at 26, the Mini Monitor
/// at the 18 the page gives `.mh .m`. Two copies of a logo drift apart; one does not.
fn brand_mark_sized(size: f32, _glyph: f32) -> Element<'static, Msg> {
    // index.html #i-logo: a thick accent chevron with the small up arrow inside it, drawn on
    // the card, not a filled tile. `.brand .mark` is 26px (index.html:153).
    Element::from(
        canvas::Canvas::new(NavIcon {
            kind: 14,
            color: pal().acc,
        })
        .width(Length::Fixed(size))
        .height(Length::Fixed(size)),
    )
}

fn menu_block() -> Element<'static, Msg> {
    // index.html #btnMenu: a navy button carrying the sprite's #i-burger in #C9D6EA. The
    // square alone was a button with no mark on it.
    Element::from(
        Container::new(nav_icon(13, c(0xC9, 0xD6, 0xEA)))
            .width(Length::Fixed(34.0))
            .height(Length::Fixed(30.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().navy.into()),
                border: iced::border::rounded(8),
                ..Default::default()
            }),
    )
}

fn tab_pill(label: impl Into<String>, on: bool, pad_x: f32) -> Element<'static, Msg> {
    Element::from(
        Container::new(txt_c(
            label.into(),
            12.5,
            if on { pal().txt } else { pal().txt2 },
        ))
        .padding([7u16, pad_x as u16])
        .style(move |_t: &Theme| container::Style {
            background: Some(if on { pal().card } else { Color::TRANSPARENT }.into()),
            border: if on {
                iced::border::rounded(999).width(1.0).color(pal().line)
            } else {
                iced::border::rounded(999)
            },
            ..Default::default()
        }),
    )
}

/// The header's pills navigate; a dialog's own tab strip keeps the plain `tab_pill`. With the
/// left column gone these are the only way to reach Queues and Settings, so they are buttons.
fn tab_pill_link(
    label: impl Into<String>,
    on: bool,
    pad_x: f32,
    msg: Msg,
) -> Element<'static, Msg> {
    // `.navpills button.on` is a white pill with a hairline and a small shadow inside the
    // track; an inactive pill is transparent, so the track's own colour shows through.
    Element::from(
        button(txt_c(
            label.into(),
            12.5,
            if on { pal().txt } else { pal().txt2 },
        ))
        .padding([7u16, pad_x as u16])
        .on_press(msg)
        .style(move |_t: &Theme, _s| button::Style {
            background: Some(if on { pal().card } else { Color::TRANSPARENT }.into()),
            text_color: if on { pal().txt } else { pal().txt2 },
            border: if on {
                iced::border::rounded(999).width(1.0).color(pal().line)
            } else {
                iced::border::rounded(999)
            },
            shadow: if on {
                iced::Shadow {
                    color: Color::from_rgba(23.0 / 255.0, 35.0 / 255.0, 64.0 / 255.0, 0.10),
                    offset: iced::Vector::new(0.0, 1.0),
                    blur_radius: 2.0,
                }
            } else {
                iced::Shadow::default()
            },
            ..Default::default()
        }),
    )
}

/// index.html #tbSearch: a magnifier button that opens the field, and the field itself, whose
/// text filters the download lists the way the reference's `searchQ` does.
fn search_box(app: &App) -> Element<'static, Msg> {
    let query = app.edits.get("shell.search").cloned().unwrap_or_default();
    let btn = Element::from(
        button(nav_icon(12, pal().txt3))
            .padding([7, 10])
            .on_press(Msg::SearchToggle)
            .style(|_t: &Theme, _s| button::Style {
                background: Some(Color::TRANSPARENT.into()),
                border: iced::border::rounded(8),
                text_color: pal().txt3,
                ..Default::default()
            }),
    );
    if app.search_open {
        row_of(
            vec![
                Element::from(
                    Container::new(input(app, "t.search-downloads-ctrl-f", &query, |v| {
                        Msg::Edit("shell.search", v)
                    }))
                    .width(Length::Fixed(168.0)),
                ),
                btn,
            ],
            4.0,
        )
    } else {
        btn
    }
}

fn engine_pill(app: &App) -> Element<'static, Msg> {
    let online = app.src.engine_online();
    let dot = Element::from(
        Container::new(text(" "))
            .width(Length::Fixed(7.0))
            .height(Length::Fixed(7.0))
            .style(move |_t: &Theme| container::Style {
                background: Some(if online { pal().good } else { pal().acc }.into()),
                border: iced::border::rounded(99),
                ..Default::default()
            }),
    );
    // The catalogue already says this sentence, translated in every pack (t.engine-rpc).
    // The chip wears that shape rather than a second wording written here.
    let label = if online {
        let v = app.src.version();
        tf(app, "t.engine-rpc", &[("{0}", v.as_str())])
    } else {
        app.tr("t.engine-offline-retrying")
    };
    Element::from(
        Container::new(row_of(vec![dot, txt_c(label, 11.5, pal().acc)], 6.0))
            .padding([6, 12])
            .style(|_t: &Theme| container::Style {
                background: Some(pal().acc_soft.into()),
                border: iced::border::rounded(999),
                ..Default::default()
            }),
    )
}

fn titlebar(app: &App) -> Element<'static, Msg> {
    // The caption buttons are OS chrome, not page content: they stay physically top right in
    // both directions, so the hand goes to the same place whatever the language. A dialog's X
    // does mirror, because a dialog head is page content and the reference mirrors it.
    let controls = row_of(
        vec![
            // The magnifier is not here: search_box paints the one search affordance,
            // and a second glyph beside the window controls told the window there were
            // two places to type.
            txt_c("–", 14.0, pal().txt3),
            gap(10.0),
            txt_c("▢", 13.0, pal().txt3),
            gap(10.0),
            txt_c("✕", 13.0, pal().txt3),
        ],
        4.0,
    );
    // The reference's pills are 18px of padding each side; a narrow bar tightens them to 10.
    let pad_x = if app.win_w < NARROW_W { 10.0 } else { 18.0 };
    let pills = || -> Element<'static, Msg> {
        Element::from(
            Container::new(row_of(
                vec![
                    tab_pill_link(
                        app.tr("nav.downloads"),
                        app.screen == Screen::Downloads,
                        pad_x,
                        Msg::Screen(Screen::Downloads),
                    ),
                    // The reference's Queues pill is data-open="scheduler" (index.html:1153):
                    // it opens the Scheduler, and there is no queues page in the old interface
                    // to match. The pill stays lit never, like the grabber's, because it opens
                    // a dialog rather than switching a screen.
                    tab_pill_link(app.tr("t.queues"), false, pad_x, Msg::Scheduler),
                    tab_pill_link(app.tr("t.video-grabber"), false, pad_x, Msg::AddVideo),
                    tab_pill_link(app.tr("nav.settings"), false, pad_x, Msg::OpenSettings),
                ],
                2.0,
            ))
            .padding(4)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().pills_bg.into()),
                border: iced::border::rounded(999),
                ..Default::default()
            }),
        )
    };
    // A narrow window cannot hold five pills beside the brand, the search and the window
    // controls, so the pills take a line of their own underneath, and inside that line they
    // still scroll if the window is narrower than the five of them together. Every tab stays
    // whole and reachable; none is cut.
    let narrow = app.win_w < NARROW_W;
    let mut bar_items: Vec<Element<'static, Msg>> = vec![
        Element::from(mouse_area(menu_block()).on_press(Msg::Menu(!app.menu))),
        gap(10.0),
        brand_mark(),
        gap(9.0),
        bold(BRAND, 14.5, pal().title_ink),
        gap(10.0),
    ];
    if !narrow {
        bar_items.push(filler());
        bar_items.push(pills());
    }
    bar_items.push(filler());
    bar_items.extend(vec![engine_pill(app), gap(8.0), search_box(app), gap(10.0)]);
    // Everything else mirrors; the caption cluster is appended after the mirror so it stays
    // at the physical right edge in an Arabic window too.
    let mut first_items = order(app.rtl(), bar_items);
    first_items.push(controls);
    let first_row = row_of(first_items, 4.0);
    let bar: Element<'static, Msg> = if narrow {
        Element::from(
            Column::with_children(vec![
                Element::from(Container::new(first_row).height(Length::Fixed(50.0))),
                Element::from(
                    Container::new(Element::from(
                        scrollable(pills())
                            .direction(scrollable::Direction::Horizontal(
                                scrollable::Scrollbar::new(),
                            ))
                            .width(Length::Fill),
                    ))
                    .height(Length::Fixed(44.0))
                    .width(Length::Fill),
                ),
            ])
            .spacing(0.0),
        )
    } else {
        first_row
    };
    Element::from(
        Container::new(bar)
            .height(Length::Fixed(if narrow { 94.0 } else { 54.0 }))
            .padding([0, 14])
            .width(Length::Fill)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().title_bg.into()),
                ..Default::default()
            }),
    )
}

/// The bottom bar's own marks, drawn as paths: the reference paints 14x14 SVG symbols
/// there (`#i-pause`, `#i-play`, `#i-calendar`, `#i-plus`, index.html:1251-1258) and a
/// typed character is a different glyph in every font and a tofu box in the packs that
/// lack it.
struct BarIcon {
    kind: u8,
    color: Color,
}

impl canvas::Program<Msg> for BarIcon {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &iced::Renderer,
        _theme: &Theme,
        bounds: iced::Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;
        // The reference's symbols are drawn on a 24-unit grid; this keeps their proportions
        // at whatever size the bar asks for.
        let p = |x: f32, y: f32| iced::Point::new(w * x / 24.0, h * y / 24.0);
        let stroke = canvas::Stroke::default()
            .with_width((2.0 * w / 24.0).max(1.0))
            .with_color(self.color);
        let rect = |x0: f32, y0: f32, x1: f32, y1: f32| {
            canvas::Path::rectangle(
                p(x0, y0),
                iced::Size::new(w * (x1 - x0) / 24.0, h * (y1 - y0) / 24.0),
            )
        };
        match self.kind {
            // pause: two bars
            0 => {
                frame.fill(&rect(6.0, 5.0, 10.0, 19.0), self.color);
                frame.fill(&rect(14.0, 5.0, 18.0, 19.0), self.color);
            }
            // play: a solid triangle, pointing the way the language reads
            1 | 2 => {
                let (a, b, c) = if self.kind == 1 {
                    (p(7.0, 4.5), p(19.0, 12.0), p(7.0, 19.5))
                } else {
                    (p(17.0, 4.5), p(5.0, 12.0), p(17.0, 19.5))
                };
                frame.fill(
                    &canvas::Path::new(|bld| {
                        bld.move_to(a);
                        bld.line_to(b);
                        bld.line_to(c);
                        bld.close();
                    }),
                    self.color,
                );
            }
            // calendar: a body, two hanging ticks and the rule under the head
            3 => {
                frame.stroke(&rect(3.0, 5.0, 21.0, 21.0), stroke);
                frame.stroke(&canvas::Path::line(p(8.0, 3.0), p(8.0, 7.0)), stroke);
                frame.stroke(&canvas::Path::line(p(16.0, 3.0), p(16.0, 7.0)), stroke);
                frame.stroke(&canvas::Path::line(p(3.0, 11.0), p(21.0, 11.0)), stroke);
            }
            // plus: two strokes
            4 => {
                frame.stroke(&canvas::Path::line(p(12.0, 5.0), p(12.0, 19.0)), stroke);
                frame.stroke(&canvas::Path::line(p(5.0, 12.0), p(19.0, 12.0)), stroke);
            }
            // download: an arrow into a tray
            _ => {
                frame.stroke(&canvas::Path::line(p(12.0, 3.0), p(12.0, 15.0)), stroke);
                frame.stroke(
                    &canvas::Path::new(|bld| {
                        bld.move_to(p(7.0, 10.0));
                        bld.line_to(p(12.0, 15.0));
                        bld.line_to(p(17.0, 10.0));
                    }),
                    stroke,
                );
                frame.stroke(&canvas::Path::line(p(4.0, 20.0), p(20.0, 20.0)), stroke);
            }
        }
        vec![frame.into_geometry()]
    }
}

/// One 14x14 mark for the bar, the size `.bottombar .b svg` gives the reference's symbols.
fn bar_glyph(kind: u8, color: Color) -> Element<'static, Msg> {
    Element::from(
        canvas::Canvas::new(BarIcon { kind, color })
            .width(Length::Fixed(14.0))
            .height(Length::Fixed(14.0)),
    )
}

/// `.bottombar .b`: a plain item on the dark bar - the label and its icon, no chip behind
/// them, which is what the reference draws for Pause all, Resume all and Scheduler.
fn bar_item(rtl: bool, icon: u8, label: impl Into<String>, msg: Msg) -> Element<'static, Msg> {
    let label = label.into();
    Element::from(
        button(Element::from(row_of(
            order(
                rtl,
                vec![
                    bar_glyph(icon, pal().bar_ink),
                    Element::from(
                        text(label.clone())
                            .size(12.5)
                            .font(font_for(&label))
                            .color(pal().bar_ink)
                            .shaping(Shaping::Advanced)
                            .wrapping(text::Wrapping::None),
                    ),
                ],
            ),
            7.0,
        )))
        .padding([8, 13])
        .on_press(msg)
        .style(|_t: &Theme, status| button::Style {
            background: Some(
                match status {
                    button::Status::Hovered | button::Status::Pressed => {
                        Color::from_rgba(120.0 / 255.0, 175.0 / 255.0, 245.0 / 255.0, 0.14)
                    }
                    _ => Color::TRANSPARENT,
                }
                .into(),
            ),
            text_color: if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                Color::WHITE
            } else {
                pal().bar_ink
            },
            border: iced::border::rounded(9),
            ..Default::default()
        }),
    )
}

/// `.bottombar .b.pri`: the accent item that opens Add URL - a filled button, not a chip.
fn bar_item_pri(rtl: bool, icon: u8, label: impl Into<String>, msg: Msg) -> Element<'static, Msg> {
    let label = label.into();
    Element::from(
        button(Element::from(row_of(
            order(
                rtl,
                vec![
                    bar_glyph(icon, Color::WHITE),
                    Element::from(
                        text(label.clone())
                            .size(12.5)
                            .font(font_for(&label))
                            .color(Color::WHITE)
                            .shaping(Shaping::Advanced)
                            .wrapping(text::Wrapping::None),
                    ),
                ],
            ),
            7.0,
        )))
        .padding([8, 16])
        .on_press(msg)
        .style(|_t: &Theme, status| button::Style {
            background: Some(
                match status {
                    button::Status::Hovered | button::Status::Pressed => c(0x3B, 0x84, 0xE8),
                    _ => pal().acc,
                }
                .into(),
            ),
            text_color: Color::WHITE,
            border: iced::border::rounded(9),
            ..Default::default()
        }),
    )
}

/// `.bottombar .sep`: the hairline the reference puts between Resume all and Scheduler.
fn bar_sep() -> Element<'static, Msg> {
    Element::from(
        Container::new(Element::from(
            Container::new(text(" "))
                .width(Length::Fixed(1.0))
                .height(Length::Fixed(20.0))
                .style(|_t: &Theme| container::Style {
                    background: Some(
                        Color::from_rgba(148.0 / 255.0, 180.0 / 255.0, 230.0 / 255.0, 0.18).into(),
                    ),
                    ..Default::default()
                }),
        ))
        .padding([0, 4]),
    )
}

fn bottombar(app: &App) -> Element<'static, Msg> {
    // The answer to the last action lands here instead of the command bar: the reference
    // announces the same things in a toast, and a notice nobody can see is no notice at all.
    if let Some((err, text)) = &app.notice {
        return Element::from(
            iced::widget::mouse_area(Element::from(
                Container::new(txt_c(
                    text.clone(),
                    11.5,
                    if *err {
                        c(0xFF, 0xD5, 0xD5)
                    } else {
                        Color::WHITE
                    },
                ))
                .padding([8, 14])
                .style(|_t: &Theme| container::Style {
                    background: Some(pal().navy.into()),
                    border: iced::border::rounded(14),
                    ..Default::default()
                }),
            ))
            .on_press(Msg::ClearNotice),
        );
    }
    // The reference's bar is Pause all, Resume all, a hairline, Scheduler (a calendar, not a
    // gear) and Add URL, each label beside a 14px symbol (index.html:1518-1523). The play
    // triangle is the one mark that follows the reading direction: the page swaps it for
    // #i-play-rtl under RTL (index.html:3201).
    let items = order(
        app.rtl(),
        vec![
            bar_item(app.rtl(), 0, app.tr("t.pause-all"), Msg::PauseAll),
            bar_item(
                app.rtl(),
                if app.rtl() { 2 } else { 1 },
                app.tr("t.resume-all"),
                Msg::ResumeAll,
            ),
            bar_sep(),
            bar_item(app.rtl(), 3, app.tr("t.scheduler"), Msg::Scheduler),
            bar_item_pri(app.rtl(), 4, app.tr("t.add-url"), Msg::AddUrl),
        ],
    );
    Element::from(
        Container::new(row_of(items, 4.0))
            .padding(8)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().navy.into()),
                border: iced::border::rounded(14),
                shadow: iced::Shadow {
                    color: Color::from_rgba(10.0 / 255.0, 30.0 / 255.0, 65.0 / 255.0, 0.28),
                    offset: iced::Vector::new(0.0, 16.0),
                    blur_radius: 36.0,
                },
                ..Default::default()
            }),
    )
}

// ---------------------------------------------------------------------------
// Dashboard
// ---------------------------------------------------------------------------

fn hero_speed(app: &App) -> Element<'static, Msg> {
    // A speed figure is the last thing that may be invented: with no engine it reads 0.0.
    let bps = if app.src.engine_online() {
        app.speed_bps
    } else {
        0
    };
    let speed = format!("{:.1}", bps as f64 / 1_048_576.0);
    let mut segs: Vec<Element<'static, Msg>> = Vec::new();
    let lit = ((bps as f32 / 12_582_912.0).min(1.0) * 24.0).round() as usize;
    for i in 0..24 {
        let on = i < lit;
        segs.push(Element::from(
            Container::new(text(" "))
                .width(Length::Fill)
                .height(Length::Fixed(8.0))
                .style(move |_t: &Theme| container::Style {
                    background: Some(
                        if on {
                            c(0x4E, 0x96, 0xEE)
                        } else {
                            c(0x2A, 0x43, 0x6B)
                        }
                        .into(),
                    ),
                    border: iced::border::rounded(3),
                    ..Default::default()
                }),
        ));
    }
    let active = app
        .items
        .iter()
        .filter(|i| matches!(action_for(&i.state), Some(Act::Pause)))
        .count();
    let queued = app.items.iter().filter(|i| i.state == "Queued").count();

    let body = col_of(
        vec![
            micro_c(app.tr("t.live-speed"), c(0x7E, 0x9C, 0xCB)),
            row_of(
                vec![
                    bold(speed, 38.0, Color::WHITE),
                    txt_c(app.tr("unit.mbps"), 13.0, c(0x8F, 0xB4, 0xE4)),
                ],
                2.0,
            ),
            filler(),
            row_of(segs, 4.0),
            row_of(
                order(
                    app.rtl(),
                    vec![
                        hero_chip(row_of(
                            order(
                                app.rtl(),
                                vec![
                                    dot(),
                                    txt_c(
                                        if app.rtl() {
                                            format!("{} {active}", app.tr("stat.active"))
                                        } else {
                                            format!("{active} {}", app.tr("stat.active"))
                                        },
                                        11.0,
                                        c(0xC6, 0xD4, 0xEA),
                                    ),
                                ],
                            ),
                            5.0,
                        )),
                        hero_chip(txt_c(
                            format!("{queued} {}", app.tr("stat.queued")),
                            11.0,
                            c(0xC6, 0xD4, 0xEA),
                        )),
                        hero_chip(txt_c(
                            tf(app, "stat.today", &[("{n}", &fmt_size(bps))]),
                            11.0,
                            c(0xC6, 0xD4, 0xEA),
                        )),
                        filler(),
                    ],
                ),
                6.0,
            ),
        ],
        8.0,
    );
    Element::from(
        Container::new(body)
            .padding(14)
            .width(Length::Fill)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().navy.into()),
                border: iced::border::rounded(R_LG),
                shadow: iced::Shadow {
                    color: Color::from_rgba(10.0 / 255.0, 30.0 / 255.0, 65.0 / 255.0, 0.28),
                    offset: iced::Vector::new(0.0, 16.0),
                    blur_radius: 36.0,
                },
                ..Default::default()
            }),
    )
}

/// `.drop2{border:1.5px dashed #C7D0E2}` (index.html:189). iced's `Border` has no dash
/// style, so the outline is drawn: the rounded rectangle is walked as a polyline and the
/// stroke is laid down in dashes along its length. A solid 1.5px line was the nearest a
/// container could paint, and it read as a text field rather than as a place to drop.
struct DashOutline {
    color: Color,
    radius: f32,
    width: f32,
}

impl canvas::Program<Msg> for DashOutline {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &iced::Renderer,
        _theme: &Theme,
        bounds: iced::Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let inset = self.width / 2.0;
        let (x0, y0) = (inset, inset);
        let (x1, y1) = (bounds.width - inset, bounds.height - inset);
        let r = self
            .radius
            .min((x1 - x0) / 2.0)
            .min((y1 - y0) / 2.0)
            .max(0.0);
        // The outline, clockwise from the top-left corner's end: straight edge, corner arc,
        // repeated. The arcs are walked in small steps so the dashes bend with them.
        let mut pts: Vec<iced::Point> = Vec::new();
        let arc = |pts: &mut Vec<iced::Point>, cx: f32, cy: f32, from: f32, to: f32| {
            for i in 0..=12 {
                let a = from + (to - from) * (i as f32 / 12.0);
                pts.push(iced::Point::new(cx + r * a.cos(), cy + r * a.sin()));
            }
        };
        use std::f32::consts::{FRAC_PI_2, PI};
        pts.push(iced::Point::new(x0 + r, y0));
        pts.push(iced::Point::new(x1 - r, y0));
        arc(&mut pts, x1 - r, y0 + r, -FRAC_PI_2, 0.0);
        pts.push(iced::Point::new(x1, y1 - r));
        arc(&mut pts, x1 - r, y1 - r, 0.0, FRAC_PI_2);
        pts.push(iced::Point::new(x0 + r, y1));
        arc(&mut pts, x0 + r, y1 - r, FRAC_PI_2, PI);
        pts.push(iced::Point::new(x0, y0 + r));
        arc(&mut pts, x0 + r, y0 + r, PI, PI + FRAC_PI_2);
        pts.push(iced::Point::new(x0 + r, y0));
        // Measured off the reference render rather than derived from `1.5px dashed`: walking
        // the top edge of `.drop2` at 1:1 gives 65 dashes across its width, 3 pixels on and 2
        // off. Chrome's dash rhythm is not a spec constant, so the two numbers are the
        // measurement and not a guess.
        const DASH: f32 = 3.0;
        const GAP: f32 = 2.0;
        let mut left = DASH;
        let mut on = true;
        for w in pts.windows(2) {
            let (a, b) = (w[0], w[1]);
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let seg = (dx * dx + dy * dy).sqrt();
            if seg <= 0.0001 {
                continue;
            }
            let mut t = 0.0;
            while t < seg {
                let step = left.min(seg - t);
                if on {
                    let p = |d: f32| a + (b - a) * (d / seg);
                    frame.stroke(
                        &canvas::Path::line(p(t), p(t + step)),
                        canvas::Stroke::default()
                            .with_color(self.color)
                            .with_width(self.width),
                    );
                }
                t += step;
                left -= step;
                if left <= 0.0001 {
                    on = !on;
                    left = if on { DASH } else { GAP };
                }
            }
        }
        vec![frame.into_geometry()]
    }
}

fn hero_add(app: &App) -> Element<'static, Msg> {
    let drop = Element::from(iced::widget::stack(vec![
        Element::from(
            Container::new(Element::from(text("")))
                .width(Length::Fill)
                .height(Length::Fixed(96.0))
                .style(|_t: &Theme| container::Style {
                    background: Some(pal().surface3.into()),
                    border: iced::border::rounded(r_md()),
                    ..Default::default()
                }),
        ),
        Element::from(
            canvas::Canvas::new(DashOutline {
                color: c(0xC7, 0xD0, 0xE2),
                radius: r_md(),
                width: 1.5,
            })
            .width(Length::Fill)
            .height(Length::Fixed(96.0)),
        ),
        Element::from(
            Container::new(col_of(
                vec![
                    bold(app.tr("t.drop-a-link-magnet-or-torrent"), 12.5, pal().txt),
                    txt_c(app.tr("t.or-paste-with-ctrl-v"), 11.0, pal().txt3),
                ],
                3.0,
            ))
            .width(Length::Fill)
            .height(Length::Fixed(96.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center),
        ),
    ]));
    card(col_of(
        vec![
            micro(app.tr("t.add-a-download")),
            drop,
            row_of(
                vec![
                    btn(app.tr("t.paste-link"), true, Msg::PasteLink),
                    btn(app.tr("t.video"), false, Msg::AddVideo),
                    btn(app.tr("t.torrent"), false, Msg::AddTorrent),
                ],
                8.0,
            ),
        ],
        10.0,
    ))
}

fn toggle(on: bool) -> Element<'static, Msg> {
    let knob = Element::from(
        Container::new(text(" "))
            .width(Length::Fixed(18.0))
            .height(Length::Fixed(18.0))
            .style(|_t: &Theme| container::Style {
                background: Some(pal().card.into()),
                border: iced::border::rounded(99),
                ..Default::default()
            }),
    );
    Element::from(
        Container::new(knob)
            .width(Length::Fixed(40.0))
            .height(Length::Fixed(22.0))
            .padding(2)
            .align_x(if on { Alignment::End } else { Alignment::Start })
            .style(move |_t: &Theme| container::Style {
                background: Some(if on { pal().acc } else { pal().track }.into()),
                border: iced::border::rounded(99),
                ..Default::default()
            }),
    )
}

/// A catalogue sentence with its slots filled. Each value is wrapped in a first-strong
/// isolate (U+2068 .. U+2069) so a Latin size or number keeps its own order inside an
/// Arabic sentence instead of being reordered around the Arabic word between two of them.
fn filled(app: &App, key: &str, pairs: &[(&str, &str)]) -> String {
    fill(&app.tr(key), pairs)
}

/// The engine's free-space reading in the catalogue's own sentence. The pack carries the
/// words and the placeholder; the number is the engine's, so no sentence is minted here.
fn free_disk_note(app: &App) -> String {
    match app.src.disk_free() {
        Some(bytes) => {
            let size = human_bytes(bytes);
            filled(app, "torrent.content.free_disk", &[("{size}", &size)])
        }
        None => String::new(),
    }
}

fn hero_disk(app: &App) -> Element<'static, Msg> {
    let reading = app.src.disk_free();
    let free = reading.map(human_bytes).unwrap_or_else(|| "—".to_string());
    let caption = if reading.is_some() {
        app.tr("stat.free_real")
    } else {
        "—".to_string()
    };
    card(col_of(
        vec![
            micro(app.tr("t.disk-limits")),
            filler(),
            row_of(
                order(
                    app.rtl(),
                    vec![
                        ring_or(0.0, "—".to_string()),
                        col_of(
                            vec![
                                bold(free, 15.0, pal().txt),
                                // with no reading the reference prints a dash, not the caption
                                txt_c(caption, 10.5, pal().txt3),
                            ],
                            2.0,
                        ),
                    ],
                ),
                10.0,
            ),
            row_of(
                order(
                    app.rtl(),
                    vec![
                        txt_c(app.tr("t.speed-limit"), 12.0, pal().txt2),
                        filler(),
                        toggle(false),
                    ],
                ),
                0.0,
            ),
            hline(),
            row_of(
                order(
                    app.rtl(),
                    vec![
                        txt_c(app.tr("t.clipboard-monitor"), 12.0, pal().txt2),
                        filler(),
                        toggle(false),
                    ],
                ),
                0.0,
            ),
        ],
        8.0,
    ))
}

fn active_card(app: &App, item: &Item) -> Element<'static, Msg> {
    let ext = item
        .name
        .rsplit_once('.')
        .map(|(_, e)| e.to_uppercase())
        .unwrap_or_else(|| "FILE".to_string());
    let badge = Element::from(
        Container::new(txt_c(ext, 10.0, Color::WHITE))
            .width(Length::Fixed(42.0))
            .height(Length::Fixed(42.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().acc.into()),
                border: iced::border::rounded(r_md()),
                ..Default::default()
            }),
    );
    let action = action_for(&item.state);
    let mut control = button(act_icon(action))
        .padding(0)
        .style(|_t: &Theme, _s| button::Style {
            background: Some(pal().chip_bg.into()),
            text_color: pal().txt3,
            border: iced::border::rounded(99),
            ..Default::default()
        });
    control = match action {
        Some(Act::Pause) => control.on_press(Msg::TogglePause(item.id.clone(), true)),
        Some(Act::Resume) => control.on_press(Msg::TogglePause(item.id.clone(), false)),
        Some(Act::Open) => control.on_press(Msg::OpenItem(item.id.clone())),
        None => control,
    };

    let mut chips: Vec<Element<'static, Msg>> = Vec::new();
    if item.resumable {
        // The card's chip is the lower-case word the reference's card template writes
        // (`<span class="achip acc">resumable</span>`), which is `t.resumable-2`; `t.resumable`
        // is the capitalised label other rows in the reference use.
        chips.push(chip(app.tr("t.resumable-2"), Some(pal().acc)));
    }
    chips.push(chip(app.tr_n("unit.parts", item.parts as u64), None));

    let head = row_of(
        order(
            app.rtl(),
            vec![
                badge,
                col_of(
                    vec![
                        bold(
                            ltr_run(&ellipsis(&item.name, card_chars(app, 7.0, 120.0))),
                            13.0,
                            pal().txt,
                        ),
                        txt_c(
                            ellipsis(&item.host, card_chars(app, 5.6, 120.0)),
                            11.0,
                            pal().txt3,
                        ),
                    ],
                    1.0,
                ),
                filler(),
                Element::from(control),
            ],
        ),
        11.0,
    );
    let mid = row_of(
        order(
            app.rtl(),
            vec![
                ring(item.progress),
                col_of(
                    vec![
                        bold(fmt_speed(item.speed_bps), 15.0, pal().txt),
                        txt_c(
                            tf(
                                app,
                                "t.of-eta",
                                &[
                                    ("0", &fmt_size_known(item.size)),
                                    ("1", &fmt_eta(item.size, item.progress, item.speed_bps)),
                                ],
                            ),
                            11.0,
                            pal().txt3,
                        ),
                    ],
                    1.0,
                ),
                filler(),
            ],
        ),
        11.0,
    );
    chips.push(filler());
    Element::from(
        mouse_area(card(col_of(
            vec![
                head,
                mid,
                row_of(order(app.rtl(), chips), 6.0),
                parts_bar(&item.seg_frac, item.parts, item.progress),
            ],
            14.0,
        )))
        .on_press(Msg::SelectItem(item.id.clone())),
    )
}

/// One download as a compact row (index.html body.compact-layout .acard): the badge, the
/// name and host, the speed, the control and the bar, all on one line under the head.
fn active_row(app: &App, item: &Item) -> Element<'static, Msg> {
    let ext = item
        .name
        .rsplit_once('.')
        .map(|(_, e)| e.to_uppercase())
        .unwrap_or_else(|| "FILE".to_string());
    let badge = Element::from(
        Container::new(txt_c(ext, 9.0, Color::WHITE))
            .width(Length::Fixed(30.0))
            .height(Length::Fixed(30.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().acc.into()),
                border: iced::border::rounded(9),
                ..Default::default()
            }),
    );
    let action = action_for(&item.state);
    let mut control = button(act_icon(action))
        .padding(0)
        .style(|_t: &Theme, _s| button::Style {
            background: Some(pal().chip_bg.into()),
            text_color: pal().txt3,
            border: iced::border::rounded(99),
            ..Default::default()
        });
    control = match action {
        Some(Act::Pause) => control.on_press(Msg::TogglePause(item.id.clone(), true)),
        Some(Act::Resume) => control.on_press(Msg::TogglePause(item.id.clone(), false)),
        Some(Act::Open) => control.on_press(Msg::OpenItem(item.id.clone())),
        None => control,
    };
    let mut sub_parts: Vec<String> = Vec::new();
    if !item.host.is_empty() {
        sub_parts.push(item.host.clone());
    }
    sub_parts.push(format!("{:.0}%", item.progress * 100.0));
    if item.size > 0 {
        sub_parts.push(fmt_size_known(item.size));
    }
    let sub = sub_parts.join(" \u{00b7} ");
    let head = row_of(
        order(
            app.rtl(),
            vec![
                badge,
                col_of(
                    vec![
                        bold(ltr_run(&item.name), 12.0, pal().txt),
                        // The card's own facts, on the line under the name so the row stays one
                        // line wide: host, how far along, and the size the bar is measuring.
                        txt_c(sub, 10.5, pal().txt3),
                    ],
                    0.0,
                ),
                filler(),
                if item.resumable {
                    chip(app.tr("t.resumable"), Some(pal().acc))
                } else {
                    Element::from(text(" "))
                },
                chip(app.tr_n("unit.parts", item.parts as u64), None),
                txt_c(fmt_speed(item.speed_bps), 11.5, pal().txt2),
                Element::from(control),
            ],
        ),
        10.0,
    );
    Element::from(
        Container::new(col_of(
            vec![head, parts_bar(&item.seg_frac, item.parts, item.progress)],
            7.0,
        ))
        .padding(10)
        .width(Length::Fill)
        .style(|_t: &Theme| container::Style {
            background: Some(pal().card.into()),
            border: iced::border::rounded(R_LG).width(1.0).color(pal().line),
            shadow: card_shadow(),
            ..Default::default()
        }),
    )
}

fn queue_panel(app: &App) -> Element<'static, Msg> {
    let count = |f: QueueFilter| -> u64 {
        app.items
            .iter()
            .filter(|i| match f {
                QueueFilter::Queued => i.state == "Queued",
                QueueFilter::Paused => i.state == "Paused",
                QueueFilter::Failed => matches!(i.state.as_str(), "Failed" | "Missing" | "Error"),
                QueueFilter::Complete => i.state == "Completed",
                QueueFilter::All => true,
            })
            .count() as u64
    };
    let filters = [
        // index.html's chip reads "Queued 0"; t.queued is the lower-case word the status
        // column uses, so the chip takes the capitalised one.
        (QueueFilter::Queued, app.tr("t.queued-2")),
        (QueueFilter::Paused, app.tr("t.paused")),
        (QueueFilter::Failed, app.tr("t.state-failed")),
        (QueueFilter::Complete, app.tr("t.complete")),
        (QueueFilter::All, app.tr("t.all")),
    ];
    let mut chips: Vec<Element<'static, Msg>> = Vec::new();
    for (f, label) in filters {
        let on = app.filter == f;
        let text_label = format!("{label} {}", count(f));
        chips.push(Element::from(
            button(txt_c(
                text_label,
                11.5,
                if on { Color::WHITE } else { pal().txt2 },
            ))
            .padding([6, 12])
            .on_press(Msg::Filter(f))
            .style(move |_t: &Theme, _s| button::Style {
                background: Some(if on { pal().navy } else { pal().chip_bg }.into()),
                text_color: if on { Color::WHITE } else { pal().txt2 },
                border: iced::border::rounded(999),
                ..Default::default()
            }),
        ));
    }
    card(col_of(
        vec![
            micro(app.tr("t.queue-recent")),
            // One logical order for both languages: Queued first, All last. The direction
            // mirrors the row, so English reads Queued at the left and Arabic at the right.
            // English is the unmirrored case; do not "fix" the English row.
            row_of(order(app.rtl(), chips), 6.0),
            txt_c(app.tr("empty.filter"), 12.0, pal().txt3),
        ],
        10.0,
    ))
}

fn category_panel(app: &App) -> Element<'static, Msg> {
    let cats = app.src.categories();
    let total: u64 = cats.iter().map(|(_, n)| *n).sum::<u64>().max(1);
    let mut rows: Vec<Element<'static, Msg>> = Vec::new();
    if cats.is_empty() {
        rows.push(txt_c(app.tr("t.empty-cats"), 12.0, pal().txt3));
    }
    for (name, n) in cats {
        rows.push(row_of(
            vec![
                fixed(
                    txt_c(name_for(app, NameSpace::Category, &name), 11.5, pal().txt2),
                    90.0,
                ),
                wide(pbar(n as f32 / total as f32)),
                txt_c(n.to_string(), 11.5, pal().txt3),
            ],
            6.0,
        ));
    }
    card(col_of(
        vec![micro(app.tr("t.by-category")), col_of(rows, 6.0)],
        8.0,
    ))
}

fn dashboard(app: &App) -> Element<'static, Msg> {
    let mut body: Column<'static, Msg> = Column::new().spacing(14.0).width(Length::Fill);

    if !app.src.engine_online() {
        body = body.push(Element::from(
            Container::new(txt_c(
                format!("⚠  {}", app.tr("t.eng-err-offline")),
                12.0,
                pal().bad,
            ))
            .padding([9, 14])
            .width(Length::Fill)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().bad_soft.into()),
                border: iced::border::rounded(r_md())
                    .width(1.0)
                    .color(c(0xF3, 0xC9, 0xC9)),
                ..Default::default()
            }),
        ));
    }

    // Above the breakpoint the three hero cards sit side by side at the reference's portions;
    // below it they stack, because three columns of that width are three columns of clipped text.
    let narrow = app.win_w < NARROW_W;
    let hero: Element<'static, Msg> = if narrow {
        let mut col = Column::new().spacing(12.0).width(Length::Fill);
        for card in [hero_speed(app), hero_add(app), hero_disk(app)] {
            // Shrink, not a fixed height: the three cards carry different amounts of content and
            // a fixed box squeezed the add card's buttons into a sliver.
            col = col.push(Element::from(
                Container::new(card)
                    .width(Length::Fill)
                    .height(Length::Shrink),
            ));
        }
        Element::from(col)
    } else {
        Element::from(
            Container::new(row_of(
                order(
                    app.rtl(),
                    vec![
                        hero_part(hero_speed(app), 135),
                        hero_part(hero_add(app), 102),
                        hero_part(hero_disk(app), 82),
                    ],
                ),
                14.0,
            ))
            .width(Length::Fill)
            .height(Length::Fixed(198.0)),
        )
    };
    body = body.push(hero);

    body = body.push(row_of(
        order(
            app.rtl(),
            vec![bold(app.tr("t.active-now"), 13.5, pal().txt)],
        ),
        0.0,
    ));

    let query = app
        .edits
        .get("shell.search")
        .map(|q| q.trim().to_lowercase())
        .unwrap_or_default();
    let shown: Vec<&Item> = app
        .items
        .iter()
        .filter(|i| {
            query.is_empty()
                || i.name.to_lowercase().contains(&query)
                || i.host.to_lowercase().contains(&query)
        })
        .collect();

    if shown.is_empty() {
        body = body.push(card(txt_c(app.tr("empty.downloads"), 12.0, pal().txt3)));
    } else if !app.layout_cards {
        // body.compact-layout: one column, and each card's middle row laid flat, so the rows
        // are tighter without dropping anything the card shows.
        for item in &shown {
            body = body.push(Element::from(
                iced::widget::mouse_area(active_row(app, item))
                    .on_press(Msg::ShowItem(item.id.clone())),
            ));
        }
    } else {
        // Three columns at the reference's width, two when the window is narrow, one when it is
        // tiny: a card never gets narrower than its own name and controls can survive.
        let cols: usize = if app.win_w < TINY_W {
            1
        } else if narrow {
            2
        } else {
            3
        };
        for chunk in shown.chunks(cols) {
            let mut line: Vec<Element<'static, Msg>> = Vec::new();
            // The reference reverses the items inside a row in RTL but still
            // fills the row from the left, so the empty slot stays on the right.
            let mut order_items: Vec<&Item> = chunk.to_vec();
            if app.rtl() {
                order_items.reverse();
            }
            for item in order_items {
                line.push(part(
                    Element::from(
                        iced::widget::mouse_area(active_card(app, item))
                            .on_press(Msg::ShowItem(item.id.clone()))
                            // index.html: the row's own menu is a right-click; the left
                            // click still opens the item, as it did before.
                            .on_right_press(Msg::CtxOpen(item.id.clone())),
                    ),
                    1,
                ));
            }
            for _ in chunk.len()..cols {
                line.push(part(Element::from(text(" ")), 1));
            }
            body = body.push(row_top(line, 14.0));
        }
    }

    // The queue panel and the category panel share a row above the breakpoint and stack below
    // it, where two columns would leave the category bars unreadable.
    if narrow {
        body = body.push(queue_panel(app));
        body = body.push(Element::from(Container::new(category_panel(app)).padding(
            iced::Padding {
                top: 12.0,
                right: 0.0,
                bottom: 0.0,
                left: 0.0,
            },
        )));
    } else {
        body = body.push(row_top(
            order(
                app.rtl(),
                vec![part(queue_panel(app), 2), part(category_panel(app), 1)],
            ),
            14.0,
        ));
    }

    Element::from(
        scrollable(Element::from(
            Container::new(body).padding([18, 20]).width(Length::Fill),
        ))
        .height(Length::Fill),
    )
}

// ---------------------------------------------------------------------------
// The remaining screens, same idiom (ported one at a time against their shots)
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// The application
// ---------------------------------------------------------------------------

impl App {
    fn tr(&self, key: &str) -> String {
        self.catalog.t(&self.lang, key)
    }

    /// A count with the noun form the language asks for. The catalogue carries one form per
    /// CLDR category as `<base>.zero`, `.one`, `.two`, `.few`, `.many`, `.other`; the base key
    /// itself is the flat word this build painted before it could count.
    ///
    /// The order is fixed here, not in the packs: this language's form for the category, then
    /// this language's `other`, then this language's flat word as "{n} {flat}", then English's
    /// form for the category, then English's `other`, then English's flat word. A pack carries
    /// only the categories its language uses, so no step may assume a form exists, and the
    /// count alone is painted only if nothing at all is found.
    fn tr_n(&self, base: &str, n: u64) -> String {
        counted(&self.catalog, &self.lang, base, n)
    }

    fn rtl(&self) -> bool {
        self.catalog.is_rtl(&self.lang)
    }

    fn window_title(&self) -> String {
        format!("{BRAND} {}", self.src.version())
    }

    fn refresh(&mut self) {
        self.settings_json = self.src.rpc("settings", serde_json::json!({})).ok();
        self.items = self.src.items();
        self.speed_bps = self.src.speed_bps();
        self.spd_hist.push(self.speed_bps);
        if self.spd_hist.len() > 40 {
            self.spd_hist.remove(0);
        }
        self.torrents = self.src.torrents();
    }

    /// Whether a proof hook should fire. Every hook is a debug-build-only read of one
    /// environment variable, and the default — nothing set — has to leave the window exactly as
    /// it was before the hook existed. Kept in one function so that default is provable by a
    /// test instead of being inferred from six inline `if`s.
    #[cfg(debug_assertions)]
    fn proof_hook_enabled(value: Option<&str>) -> bool {
        value.is_some()
    }

    /// The value of a proof-hook variable, or `None`. Every window hook reads its variable here,
    /// so a release build reads no environment at all and an unset one leaves the window on the
    /// path it took before the hook existed.
    #[cfg(debug_assertions)]
    fn proof_hook_var(name: &str) -> Option<String> {
        std::env::var(name)
            .ok()
            .filter(|v| Self::proof_hook_enabled(Some(v.as_str())))
    }

    fn boot() -> (Self, Task<Msg>) {
        // The monitor is only knowable once the window exists, so the first frame asks and the
        // answer arrives as a message.
        let ask_monitor = iced::window::latest()
            .and_then(iced::window::monitor_size)
            .map(Msg::MonitorSize);
        let (src, catalog, lang, _theme_name, prefs) = BOOT
            .lock()
            .ok()
            .and_then(|mut c| c.take())
            .expect("run() installs the source before the application starts");
        let mut app = App {
            src,
            catalog,
            lang,
            prefs,
            screen: Screen::Downloads,
            items: Vec::new(),
            speed_bps: 0,
            torrents: Vec::new(),
            dl_sel: None,
            bridge_note: None,
            win_w: window_size()[0],
            win_h: window_size()[1],
            sel_fresh: false,
            del_scope: 0,
            del_id: None,
            mr_id: None,
            mr_name: String::new(),
            mr_folder: String::new(),
            mr_err: None,
            notice: None,
            upd: None,
            filter: QueueFilter::Queued,
            dialog: None,
            url: String::new(),
            save_as: String::new(),
            note: String::new(),
            // Empty, not a path: this build must not carry a personal folder, and a folder
            // built from a user name is a guess. An empty field sends no folder at all and the
            // engine names the file from the URL.
            path: String::new(),
            remember: true,
            trim: false,
            trim_from: String::new(),
            trim_to: String::new(),
            // Debug builds only: a release build must not open a fixture scene from an
            // environment variable. Every other harness hook in this file is guarded the same
            // way, so a shipped binary reads no AFRAIM72_* at all.
            scene: scene_fixture(),
            alert: Vec::new(),
            pd_item: None,
            pd_more: true,
            ctx: None,
            ctx_confirm: false,
            ctx_queue: false,
            cursor: (0.0, 0.0),
            pd_tab: 0,
            pd_limit_mb: 10,
            set_page: 0,
            bridge: Some((std::time::Instant::now(), bridge_live_now())),
            set_text: String::new(),
            edits: std::collections::HashMap::new(),
            settings_json: None,
            settings_snapshot: None,
            settings_touched: Vec::new(),
            cat_edit: None,
            cat_confirm: None,
            cat_buf: [String::new(), String::new(), String::new()],
            video_formats: Vec::new(),
            video_picked: 0,
            video_title: String::new(),
            video_duration: 0.0,
            video_category: String::new(),
            video_status: String::new(),
            grab_tab: 0,
            magnet: String::new(),
            rss_url: String::new(),
            rss_feeds: Vec::new(),
            rss_note: String::new(),
            sched: Vec::new(),
            sched_note: String::new(),
            sched_tab: 0,
            minimon: false,
            menu: false,
            langsub: false,
            layout_cards: true,
            torrent_content: TorrentContent::default(),
            pick_mode: 0,
            pick_dir: String::new(),
            pick_entries: Vec::new(),
            pick_name: String::new(),
            pick_err: String::new(),
            stats: None,
            spd_hist: Vec::new(),
            search_open: false,
        };
        // The offline fixture reports no rate, so the panel's graph would only ever show its
        // baseline. AFRAIM72_MINI hands the harness the reference markup's own figures
        // (18.2 MB/s, 67%, ETA 01:42) with a 40-sample ramp so the line itself can be seen
        // and paired. Nothing here is reached unless the flag is set.
        #[cfg(debug_assertions)]
        if std::env::var("AFRAIM72_MINI").is_ok() {
            let peak = 19_084_083f64;
            app.spd_hist = (0..40)
                .map(|i| (peak * (0.42 + 0.58 * (i as f64 / 39.0))).round() as u64)
                .collect();
        }
        if app.scene {
            // The harness scene: the reference dialog's own sample values, so the pair can
            // be compared 1:1. Nothing here is reached unless AFRAIM72_SCENE is set.
            app.url = "https://video-site.example/watch?v=ep12".into();
            app.save_as = "D:\\Videos\\Lecture Series Ep12.mp4".into();
            app.trim = true;
            app.trim_from = "00:00:30".into();
            app.trim_to = "00:02:10".into();
            app.video_title = "Lecture Series, Episode 12".into();
            app.video_picked = 1;
            app.video_formats = [
                ("4K", "14 GB"),
                ("1080p", "128 MB"),
                ("720p", "74 MB"),
                ("480p", "41 MB"),
                ("240p", "12 MB"),
            ]
            .iter()
            .map(|(a, b)| (a.to_string(), b.to_string(), String::new()))
            .collect();
        }
        app.refresh();
        // The harness's context-menu scene: gotoShot('ctxmenu') in the page opens the
        // progress dialog and puts the menu at the app's left plus 66.5% of its width, 64
        // down (index.html:3390). Same place here, so the two halves are one picture.
        #[cfg(debug_assertions)]
        if let Ok(at) = std::env::var("AFRAIM72_CTX") {
            if let Some(first) = app.items.first() {
                let id = first.id.clone();
                // "x,y" in the frame's own pixels: the page places its menu from the app
                // rect, which the crop does not start at, so the harness owns the numbers
                // and the two halves sit in the same place.
                let mut parts = at.split(',');
                let x = parts
                    .next()
                    .and_then(|v| v.trim().parse().ok())
                    .unwrap_or(0.0);
                let y = parts
                    .next()
                    .and_then(|v| v.trim().parse().ok())
                    .unwrap_or(0.0);
                // A third field picks the card: "confirm" opens the Remove ask, "queue" the
                // queue list, and nothing opens the menu itself.
                let third = parts
                    .next()
                    .map(|v| v.trim().to_string())
                    .unwrap_or_default();
                app.ctx_confirm = third == "confirm";
                app.ctx_queue = third == "queue";
                app.ctx = Some((id, x, y));
            }
        }
        // A screenshot harness needs the dialog on screen without a click. Debug builds only.
        #[cfg(debug_assertions)]
        match std::env::var("AFRAIM72_DIALOG")
            .unwrap_or_default()
            .as_str()
        {
            "1" => app.dialog = Some(Dialog::Url),
            "2" => app.dialog = Some(Dialog::Torrent),
            "3" => {
                // The picker's rows come from the source's probe. The harness has no file to
                // choose, so it asks the same call the picker makes.
                if let Ok(c) = app.src.probe_torrent_file("") {
                    app.torrent_content = c;
                }
                app.dialog = Some(Dialog::Content);
            }
            "5" => app.dialog = Some(Dialog::VideoInfo),
            "6" => app.dialog = Some(Dialog::Grabber),
            "11" => {
                app.dialog = Some(Dialog::Scheduler);
                sched_load(&mut app);
            }
            // The .torrent file picker, on a folder the harness names: the screen a person
            // reaches from the torrent dialog's Choose .torrent file… 12 is the minimon's.
            "25" => {
                app.pick_mode = 6;
                app.pick_dir =
                    std::env::var("AFRAIM72_PICK_DIR").unwrap_or_else(|_| ".".to_string());
                app.pick_name.clear();
                pick_read(&mut app);
                app.dialog = Some(Dialog::Picker);
            }
            "9" => {
                app.pd_item = app.items.first().map(|i| i.id.clone());
                app.dialog = Some(Dialog::Progress);
                app.pd_tab = std::env::var("AFRAIM72_PD_TAB")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0);
            }
            "24" => {
                // The Move / Rename dialog, opened on the first row the way the menu opens it.
                if let Some(id) = app.items.first().map(|i| i.id.clone()) {
                    let _ = update(&mut app, Msg::CtxMoveRename(id));
                }
            }
            "10" => {
                open_settings(&mut app);
                app.set_page = std::env::var("AFRAIM72_SET_PAGE")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0);
            }
            "7" => {
                app.dialog = Some(Dialog::NoSpace);
                if app.scene {
                    app.alert = ["os-img-amd64.iso", "4.70 GB", "1.20 GB", "Downloads (D:)"]
                        .iter()
                        .map(|x| x.to_string())
                        .collect();
                }
            }
            "8" => {
                app.dialog = Some(Dialog::Changed);
                if app.scene {
                    app.alert = [
                        "\"a72f9c8e…\"",
                        "\"b41d02aa…\"",
                        "02 Nov 2026",
                        "06 Nov 2026",
                        "1.23 GB",
                    ]
                    .iter()
                    .map(|x| x.to_string())
                    .collect();
                }
            }
            "15" => {
                // The picker's own action, run without a click so the write can be checked:
                // the engine exports the document and the picker puts it where it points.
                app.pick_mode = 2;
                app.pick_name = "afraim72.a72list".to_string();
                app.pick_dir =
                    std::env::var("AFRAIM72_PICK_DIR").unwrap_or_else(|_| ".".to_string());
                pick_read(&mut app);
                app.dialog = Some(Dialog::Picker);
                pick_go(&mut app);
            }
            "14" => {
                // The file picker, on the directory the harness names (or home).
                app.pick_mode = 2;
                app.pick_name = "afraim72.a72list".to_string();
                app.pick_dir = std::env::var("AFRAIM72_PICK_DIR")
                    .or_else(|_| std::env::var("HOME"))
                    .unwrap_or_else(|_| ".".to_string());
                pick_read(&mut app);
                app.dialog = Some(Dialog::Picker);
            }
            "22" => {
                // The picker in import mode, so the button's word can be rendered.
                app.pick_mode = 0;
                app.pick_name = "afraim72.a72list".to_string();
                app.pick_dir = std::env::var("AFRAIM72_PICK_DIR")
                    .or_else(|_| std::env::var("HOME"))
                    .unwrap_or_else(|_| ".".to_string());
                pick_read(&mut app);
                app.dialog = Some(Dialog::Picker);
            }
            "23" => {
                // The import's success branch, run without a click: the picker reads the file
                // the harness leaves in the directory it names, the engine answers with a
                // count, and the sentence that reports it lands in the bottom bar.
                app.pick_mode = 0;
                app.pick_name = "afraim72.a72list".to_string();
                app.pick_dir =
                    std::env::var("AFRAIM72_PICK_DIR").unwrap_or_else(|_| ".".to_string());
                pick_read(&mut app);
                app.dialog = Some(Dialog::Picker);
                pick_go(&mut app);
            }
            "16" => {
                // The picker in folder mode, the one Browse opens from the Downloads page.
                app.pick_mode = 4;
                app.pick_name = String::new();
                app.pick_dir = std::env::var("AFRAIM72_PICK_DIR")
                    .unwrap_or_else(|_| app.src.settings().folder);
                pick_read(&mut app);
                app.dialog = Some(Dialog::Picker);
            }
            "12" => app.minimon = true,
            "17" => app.dialog = Some(Dialog::Cli),
            "18" => app.dialog = Some(Dialog::About),
            // The success branch of the update dialog, with the reference's own sample answer
            // so the layout can be compared. Reached only with AFRAIM72_DIALOG=20.
            // The remove dialog on the first download, so the scope chooser can be compared.
            "21" => {
                app.del_id = app.items.first().map(|i| i.id.clone());
                app.del_scope = 0;
                app.dialog = Some(Dialog::Delete);
            }
            "20" => {
                app.upd = Some((
                    false,
                    "0.1.0".to_string(),
                    "0.2.0".to_string(),
                    Some(DOCS_URL.to_string()),
                ));
                app.dialog = Some(Dialog::Upd);
            }
            "19" => {
                let v = app.src.rpc("updateCheck", serde_json::json!({}));
                match v {
                    Ok(v) => {
                        let f = |k: &str| {
                            v.get(k)
                                .and_then(|x| x.as_str())
                                .unwrap_or("\u{2014}")
                                .to_string()
                        };
                        let url = v
                            .get("url")
                            .or_else(|| v.get("htmlUrl"))
                            .or_else(|| v.get("releaseUrl"))
                            .and_then(|x| x.as_str())
                            .map(str::to_string);
                        app.upd = Some((false, f("current"), f("latest"), url));
                    }
                    Err(e) => app.upd = Some((true, e, String::new(), None)),
                }
                app.dialog = Some(Dialog::Upd);
            }
            "13" => {
                app.stats = app.src.rpc("statsGet", serde_json::json!({})).ok();
                app.dialog = Some(Dialog::Stats);
            }
            _ => {}
        }
        // A proof hook for Cancel: open the dialog, change a setting the way its own control
        // does, then press Cancel - all through the same `update` the controls reach. Debug
        // builds only. The RPC log then shows what was written and what was put back.
        #[cfg(debug_assertions)]
        if Self::proof_hook_var("AFRAIM72_SETTINGS_TEST").is_some() {
            open_settings(&mut app);
            let _ = update(&mut app, Msg::SetLanguage("fr".to_string()));
            let _ = update(&mut app, Msg::SettingsCancel);
        }
        // A proof hook for the contents dialog's footer: the same message its OK, its Cancel
        // and its close box send, dispatched through the same `update`. Debug builds only.
        #[cfg(debug_assertions)]
        if Self::proof_hook_var("AFRAIM72_CONTENT_CLOSE").is_some() {
            let _ = update(&mut app, Msg::OpenContent);
            let opened = app.dialog.as_ref().map(|d| format!("{d:?}"));
            let _ = update(&mut app, Msg::CloseDialog);
            eprintln!(
                "CONTENT opened={:?} closed={:?}",
                opened,
                app.dialog.as_ref().map(|d| format!("{d:?}"))
            );
        }
        // A proof hook for the torrent dialog's folder button: the same messages the button
        // and the picker's own confirm send, dispatched through the same `update`. It shows
        // the picker lands the chosen folder in the dialog's field and comes back to the
        // dialog. Debug builds only.
        #[cfg(debug_assertions)]
        if let Some(dir) = Self::proof_hook_var("AFRAIM72_PICK_TEST") {
            let _ = update(&mut app, Msg::OpenContent);
            let _ = update(&mut app, Msg::PickOpen(5));
            app.pick_dir = dir;
            let _ = update(&mut app, Msg::PickGo);
            eprintln!(
                "PICK path={} dialog={:?}",
                app.path,
                app.dialog.as_ref().map(|d| format!("{d:?}"))
            );
        }
        // A proof hook, not a screenshot hook: the URL is set and the message the Add URL
        // dialog's Start download button sends is dispatched through the same `update` the
        // button reaches, so a headless run can show what the window asks the engine for.
        // It proves the message path, not the click. Debug builds only.
        #[cfg(debug_assertions)]
        if let Some(url) = Self::proof_hook_var("AFRAIM72_ADD_URL") {
            app.url = url;
            app.dialog = Some(Dialog::Url);
            let _ = update(&mut app, Msg::StartUrl);
        }
        // A screenshot harness needs the app menu open without a click, and its Language
        // submenu expanded when the capture is of that state.
        #[cfg(debug_assertions)]
        if std::env::var("AFRAIM72_LAYOUT")
            .map(|v| v == "compact")
            .unwrap_or(false)
        {
            app.layout_cards = false;
        }
        #[cfg(debug_assertions)]
        if std::env::var("AFRAIM72_MENU").is_ok() {
            app.menu = true;
            app.langsub = std::env::var("AFRAIM72_LANGSUB").is_ok();
        }
        // The header's search field, open and holding a query, for the capture of that state.
        #[cfg(debug_assertions)]
        if std::env::var("AFRAIM72_SEARCH").is_ok() {
            app.search_open = true;
            if let Ok(q) = std::env::var("AFRAIM72_SEARCH") {
                if !q.is_empty() {
                    app.edits.insert("shell.search", q);
                }
            }
        }
        (app, ask_monitor)
    }
}

/// Writes the open item's own cap through `itemMeta` {id, limitBps}; 0 clears it.
fn update_pd_limit(app: &mut App, bps: i64) {
    let Some(id) = app.pd_item.clone() else {
        return;
    };
    match app
        .src
        .rpc("itemMeta", serde_json::json!({ "id": id, "limitBps": bps }))
    {
        Ok(_) => app.refresh(),
        Err(e) => app.notice = Some((true, e)),
    }
}

fn update(app: &mut App, message: Msg) -> Task<Msg> {
    // A keystroke into any field means the user is typing, not aiming at a selected download,
    // so Del stops acting on the selection until a card is picked again.
    if matches!(
        message,
        Msg::Edit(..)
            | Msg::TextChanged(..)
            | Msg::MagnetChanged(..)
            | Msg::RssUrl(..)
            | Msg::CatField(..)
            | Msg::SchedField(..)
            | Msg::SetText(..)
            | Msg::SetEdit(..)
            | Msg::SetNum(..)
            | Msg::UrlChanged(..)
            | Msg::NoteChanged(..)
            | Msg::PathChanged(..)
            | Msg::PickName(..)
            | Msg::CatSave
            | Msg::RssAdd
    ) {
        app.sel_fresh = false;
    }
    match message {
        Msg::Tick => app.refresh(),
        Msg::Screen(s) => app.screen = s,
        Msg::Lang(l) => app.lang = l,
        Msg::Filter(f) => app.filter = f,
        Msg::TogglePause(id, paused) => {
            if let Err(e) = app.src.set_paused(&id, paused) {
                let size = app
                    .items
                    .iter()
                    .find(|i| i.id == id)
                    .map(|i| human_bytes(i.size))
                    .unwrap_or_default();
                if !changed_from_range(app, &e, &size) {
                    app.notice = Some((true, e));
                }
            }
            app.refresh();
        }
        Msg::OpenItem(id) => {
            if let Err(e) = app.src.open_item(&id) {
                app.notice = Some((true, e));
            }
        }
        Msg::PdMore(on) => app.pd_more = on,
        Msg::CloseDialog => {
            // OK closes the Options dialog, and that dialog's footer tells the person every
            // change is written to the engine as they make it. A value typed into a field and
            // then confirmed with OK is one of those changes, so it is written here through
            // the same per-key path the field's own Enter uses. A refused write leaves the
            // dialog open with the engine's own words instead of closing over a change that
            // never reached the engine.
            if !options_ok(app) {
                return Task::none();
            }
            app.dialog = if app.dialog == Some(Dialog::Picker) {
                after_picker_closes(app.pick_mode)
            // The torrent dialog opens its own contents, so closing them goes back to it
            // rather than dropping the window behind the page the person was working on.
            } else if app.dialog == Some(Dialog::Content) {
                Some(Dialog::Torrent)
            } else {
                None
            }
        }
        Msg::Menu(on) => app.menu = on,
        Msg::MiniMon(on) => {
            app.minimon = on;
            app.menu = false;
        }
        Msg::OpenCli => {
            app.menu = false;
            app.dialog = Some(Dialog::Cli);
        }
        // index.html app.js:1020 - Del on the selected download opens the remove dialog, and
        // nothing is removed until a scope is chosen.
        Msg::SelectItem(id) => {
            app.dl_sel = Some(id);
            app.sel_fresh = true;
        }
        Msg::Key(iced::keyboard::Event::KeyPressed { key, .. }) => {
            // index.html:4168: Escape closes everything that is open - the row menu, the app
            // menu, the mini monitor and the dialog. It is the default answer to anything
            // that is asking something.
            if matches!(
                key,
                iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape)
            ) {
                if app.ctx.is_some() {
                    app.ctx = None;
                    app.ctx_confirm = false;
                    app.ctx_queue = false;
                } else if app.menu {
                    app.menu = false;
                    app.langsub = false;
                } else if app.dialog.is_some() {
                    return update(app, Msg::CloseDialog);
                }
                return Task::none();
            }
            if matches!(
                key,
                iced::keyboard::Key::Named(iced::keyboard::key::Named::Delete)
            ) && app.dialog.is_none()
                && app.ctx.is_some()
            {
                // Del over an open row menu is the shortcut that menu prints.
                if let Some((id, _, _)) = app.ctx.clone() {
                    return update(app, Msg::CtxRemove(id));
                }
            }
            if matches!(
                key,
                iced::keyboard::Key::Named(iced::keyboard::key::Named::Delete)
            ) && app.dialog.is_none()
                && app.sel_fresh
            {
                if let Some(id) = app.dl_sel.clone() {
                    app.del_id = Some(id);
                    app.del_scope = 0;
                    app.dialog = Some(Dialog::Delete);
                }
            }
        }
        Msg::Key(_) => {}
        Msg::DeleteScope(n) => app.del_scope = n,
        Msg::DeleteGo => {
            if let Some(id) = app.del_id.take() {
                // The engine's remove takes the entry and, with withFiles, the files too. The
                // middle option of the reference's three is not offered because there is no
                // call that deletes the files and keeps the entry.
                let with_files = app.del_scope == 2;
                if let Err(e) = app.src.rpc(
                    "remove",
                    serde_json::json!({ "id": id, "withFiles": with_files }),
                ) {
                    app.notice = Some((true, e));
                }
                app.dl_sel = None;
                app.refresh();
            }
            app.dialog = None;
        }
        Msg::OpenAbout => {
            app.menu = false;
            app.dialog = Some(Dialog::About);
        }
        Msg::OpenUrl(url) => {
            if let Err(e) = app.src.open_url(&url) {
                app.notice = Some((true, e));
            }
        }
        Msg::OpenStats => {
            app.stats = app.src.rpc("statsGet", serde_json::json!({})).ok();
            app.dialog = Some(Dialog::Stats);
            app.menu = false;
        }
        Msg::MenuPick(page) => {
            // The app menu's settings entries open the Options dialog on that section, the
            // same dialog the header's Settings pill opens.
            open_settings(app);
            app.set_page = page;
            app.menu = false;
        }
        Msg::LangSub(on) => app.langsub = on,
        Msg::PickOpen(mode) => {
            app.menu = false;
            app.pick_mode = mode;
            app.pick_err.clear();
            app.pick_dir = std::env::var("USERPROFILE")
                .or_else(|_| std::env::var("HOME"))
                .unwrap_or_else(|_| ".".to_string());
            app.pick_name = match mode {
                1 | 3 => "afraim72.ef2".to_string(),
                // Folder mode picks a directory, so it starts in the one the engine holds
                // now and carries no file name.
                4 => {
                    let current = app.src.settings().folder;
                    if !current.trim().is_empty() {
                        app.pick_dir = current;
                    }
                    String::new()
                }
                // The torrent dialog's save-at folder: starts where that field already points,
                // so choosing a folder is one step down from what the person is looking at.
                5 => {
                    if !app.path.trim().is_empty() {
                        app.pick_dir = app.path.clone();
                    }
                    String::new()
                }
                _ => "afraim72.a72list".to_string(),
            };
            pick_read(app);
            app.dialog = Some(Dialog::Picker);
        }
        Msg::PickInto(name) => {
            let p = std::path::Path::new(&app.pick_dir).join(&name);
            app.pick_dir = p.display().to_string();
            pick_read(app);
        }
        Msg::PickName(name) => app.pick_name = name,
        Msg::PickUp => {
            if let Some(parent) = std::path::Path::new(&app.pick_dir).parent() {
                app.pick_dir = parent.display().to_string();
                pick_read(app);
            }
        }
        Msg::PickGo => pick_go(app),
        Msg::ToggleLayout => {
            app.layout_cards = !app.layout_cards;
            app.notice = Some((
                false,
                app.tr(if app.layout_cards {
                    "t.layout-cards-full-previews-back"
                } else {
                    "t.layout-compact-list-single-column-tighter-rows"
                })
                .to_string(),
            ));
            app.menu = false;
        }
        Msg::ClearNotice => app.notice = None,
        Msg::ClearDone => {
            // The engine's own remove, one item at a time, and never with its files: the
            // reference's Clear completed takes the finished rows out of the list.
            let ids: Vec<String> = app
                .items
                .iter()
                .filter(|i| i.state.eq_ignore_ascii_case("completed"))
                .map(|i| i.id.clone())
                .collect();
            for id in ids {
                let _ = app.src.rpc(
                    "remove",
                    serde_json::json!({ "id": id, "withFiles": false }),
                );
            }
            app.refresh();
            app.menu = false;
        }
        Msg::RetryFailed => {
            let ids: Vec<String> = app
                .items
                .iter()
                .filter(|i| {
                    let st = i.state.to_ascii_lowercase();
                    st.contains("fail") || st.contains("error")
                })
                .map(|i| i.id.clone())
                .collect();
            for id in ids {
                let _ = app.src.rpc("retry", serde_json::json!({ "id": id }));
            }
            app.refresh();
            app.menu = false;
        }
        Msg::CheckUpdates => {
            app.menu = false;
            // updateCheck is the application's own update path (browser_api.rs:2614): the
            // versions below are the engine's answer, printed as it sends them.
            // The answer goes into the reference's own dialog (index.html:2123) rather than a
            // notice: the check is the engine's, and the dialog is where the page shows it.
            match app.src.rpc("updateCheck", serde_json::json!({})) {
                Ok(v) => {
                    let field = |k: &str| {
                        v.get(k)
                            .and_then(|x| x.as_str())
                            .unwrap_or("\u{2014}")
                            .to_string()
                    };
                    let url = v
                        .get("url")
                        .or_else(|| v.get("htmlUrl"))
                        .or_else(|| v.get("releaseUrl"))
                        .and_then(|x| x.as_str())
                        .map(str::to_string);
                    app.upd = Some((false, field("current"), field("latest"), url));
                }
                Err(e) => app.upd = Some((true, e, String::new(), None)),
            }
            app.dialog = Some(Dialog::Upd);
        }
        Msg::MagnetChanged(v) => app.magnet = v,
        Msg::UrlChanged(v) => app.url = v,
        Msg::SaveAsChanged(v) => app.save_as = v,
        Msg::NoteChanged(v) => app.note = v,
        Msg::PathChanged(v) => app.path = v,
        Msg::ToggleRemember(v) => app.remember = v,
        Msg::ToggleTrim(v) => app.trim = v,
        Msg::TrimFromChanged(v) => app.trim_from = v,
        Msg::PickFormat(i) => app.video_picked = i,
        Msg::GrabTab(t) => app.grab_tab = t,
        Msg::BridgeRegen => match app.src.rpc("bridgeRegenerate", serde_json::json!({})) {
            Ok(v) => {
                // The engine's note says whether the running bridge still serves the old token;
                // read it rather than write our own, and show nothing once it stops saying it.
                app.bridge_note = v
                    .get("note")
                    .and_then(|x| x.as_str())
                    .map(|x| x.trim().to_string())
                    .filter(|x| !x.is_empty());
            }
            Err(e) => app.notice = Some((true, e)),
        },
        Msg::WinSize(w, h) => {
            app.win_w = w;
            app.win_h = h;
        }
        Msg::MonitorSize(size) => {
            // A window bigger than the screen is a window with its right edge off the desk, so
            // the first frame is sized to the monitor it opens on, less a margin for the taskbar
            // and the window frame. A bigger monitor still gets the reference's 1440x900.
            if let Some(m) = size {
                let [want_w, want_h] = window_size();
                let fit_w = want_w.min((m.width - 80.0).max(MIN_SIZE.0));
                let fit_h = want_h.min((m.height - 80.0).max(MIN_SIZE.1));
                if fit_w < want_w || fit_h < want_h {
                    app.win_w = fit_w;
                    app.win_h = fit_h;
                    return iced::window::latest().and_then(move |id| {
                        iced::window::resize(id, iced::Size::new(fit_w, fit_h))
                    });
                }
            }
        }
        Msg::OpenSettings => open_settings(app),
        Msg::SetTheme(id) => {
            // Written straight through settingsWrite rather than through `write_patch`: the
            // reference saves a theme the moment it is pressed (`persist("theme", name)`), so
            // Cancel must not take it back the way it takes a dialog field back.
            match app.src.rpc(
                "settingsWrite",
                serde_json::json!({ "patch": { "theme": id } }),
            ) {
                Ok(_) => {
                    app.refresh();
                    let label = app.tr(theme_def(&id).label);
                    app.notice = Some((false, tf(app, "t.theme-applied-live", &[("{0}", &label)])));
                }
                Err(e) => app.notice = Some((true, e)),
            }
        }
        Msg::SetLook(id) => {
            // `applyLook` saves the look on press (`persist("look", name)`), so this writes
            // straight through settingsWrite for the same reason the theme does.
            match app.src.rpc(
                "settingsWrite",
                serde_json::json!({ "patch": { "look": id } }),
            ) {
                Ok(_) => {
                    app.refresh();
                    // `toast(... [name.charAt(0).toUpperCase(), name.slice(1),
                    // (name==="d3"?" (3D)":"")])` — the sentence splits the name across
                    // {0}{1} and d3 carries the reference's own "(3D)" after it.
                    let mut cs = id.chars();
                    let first = cs
                        .next()
                        .map(|c| c.to_uppercase().collect::<String>())
                        .unwrap_or_default();
                    let rest: String = cs.collect();
                    let suffix = if id == "d3" { " (3D)" } else { "" };
                    app.notice = Some((
                        false,
                        tf(
                            app,
                            "t.look-applied-live-preference-saved",
                            &[("{0}", &first), ("{1}", &rest), ("{2}", suffix)],
                        ),
                    ));
                }
                Err(e) => app.notice = Some((true, e)),
            }
        }
        Msg::SetPage(p) => {
            app.set_page = p;
            app.set_text = String::new();
            if p == 5 {
                bridge_probe(app);
            }
            if p == 9 {
                rss_reload(app);
            }
        }
        Msg::BridgeProbe => bridge_probe(app),
        Msg::RssUrl(v) => app.rss_url = v,
        Msg::RssRefresh => match app.src.rpc("rssRefresh", serde_json::json!({})) {
            Ok(_) => rss_reload(app),
            Err(e) => app.rss_note = e,
        },
        Msg::RssAdd => {
            let url = app.rss_url.trim().to_string();
            if url.is_empty() {
                app.rss_note = app.tr("set.rss-need-url").to_string();
            } else {
                match app.src.rpc("rssAdd", serde_json::json!({ "url": url })) {
                    Ok(_) => {
                        app.rss_url = String::new();
                        app.rss_note = String::new();
                        rss_reload(app);
                    }
                    Err(e) => app.rss_note = e,
                }
            }
        }
        Msg::TextChanged(v) => app.set_text = v,
        Msg::CatDelete(i) => {
            if let Some(mut arr) = settings_array(app, "categories") {
                if i < arr.len() {
                    arr.remove(i);
                }
                write_patch(app, serde_json::json!({ "categories": arr }));
            }
            app.cat_confirm = None;
            app.cat_edit = None;
        }
        Msg::CatDeleteAsk(i) => app.cat_confirm = Some(i),
        Msg::CatDeleteCancel => app.cat_confirm = None,
        Msg::CatEditOpen(i) => {
            app.cat_edit = Some(i);
            app.cat_confirm = None;
            app.cat_buf = [String::new(), String::new(), String::new()];
            if let Some(arr) = settings_array(app, "categories") {
                if let Some(c) = arr.get(i) {
                    app.cat_buf[0] = c.get("name").and_then(|v| v.as_str()).unwrap_or("").into();
                    app.cat_buf[1] = c
                        .get("folder")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .into();
                    app.cat_buf[2] = c
                        .get("extensions")
                        .and_then(|v| v.as_array())
                        .map(|a| {
                            a.iter()
                                .filter_map(|x| x.as_str())
                                .collect::<Vec<_>>()
                                .join(" ")
                        })
                        .unwrap_or_default();
                }
            }
        }
        Msg::CatField(n, v) => {
            if let Some(slot) = app.cat_buf.get_mut(n as usize) {
                *slot = v;
            }
        }
        Msg::CatCancel => {
            app.cat_edit = None;
            app.cat_confirm = None;
        }
        Msg::SetLanguage(code) => {
            app.lang = code.clone();
            write_patch(app, serde_json::json!({ "language": code }));
        }
        Msg::CatSave => {
            if let Some(mut arr) = settings_array(app, "categories") {
                let base = app.cat_edit.and_then(|i| arr.get(i)).cloned();
                let merged = cat_merge(base.as_ref(), &app.cat_buf);
                match app.cat_edit {
                    Some(i) if i < arr.len() => arr[i] = merged,
                    Some(_) => arr.push(merged),
                    None => {}
                }
                app.cat_edit = None;
                write_patch(app, serde_json::json!({ "categories": arr }));
            }
        }
        Msg::CatAdd => {
            let n = settings_array(app, "categories")
                .map(|a| a.len())
                .unwrap_or(0);
            app.cat_edit = Some(n);
            app.cat_buf = [String::new(), app.src.settings().folder, String::new()];
        }
        Msg::QueueFinishAll => {
            if let Some(mut arr) = settings_array(app, "queues") {
                // The reference puts this control in one place for the whole page, and the
                // page is the defaults for all queues, so the value is written to every queue
                // rather than to one row's copy of it.
                let now = arr
                    .first()
                    .and_then(|q| q.get("on_finish"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("Nothing");
                let next = match now {
                    "Nothing" => "ExitApp",
                    "ExitApp" => "ShutdownPc",
                    "ShutdownPc" => "Hibernate",
                    _ => "Nothing",
                };
                for q in arr.iter_mut() {
                    q["on_finish"] = serde_json::json!(next);
                }
                write_patch(app, serde_json::json!({ "queues": arr }));
            }
        }
        Msg::Edit(key, v) => {
            app.edits.insert(key, v);
        }
        Msg::SearchToggle => {
            app.search_open = !app.search_open;
        }
        Msg::SetNum(key) => {
            let raw = app.edits.get(key).cloned().unwrap_or_default();
            match raw.trim().parse::<i64>() {
                Ok(n) => write_patch(app, serde_json::json!({ key: n })),
                Err(_) => app.notice = Some((true, app.tr("set.not-a-number"))),
            }
        }
        Msg::SetText(key) => {
            write_patch(app, serde_json::json!({ key: app.set_text.clone() }));
        }
        Msg::SetEdit(key) => {
            let v = app.edits.get(key).cloned().unwrap_or_default();
            write_patch(app, serde_json::json!({ key: v }));
        }
        Msg::SetToggle(key, on) => {
            // The engine's own answer decides: an unlisted key comes back as its
            // "unknown settings keys" error and that is what the footer shows.
            write_patch(app, serde_json::json!({ key: on }));
        }
        Msg::PdTab(t) => app.pd_tab = t,
        Msg::PdLimitSlide(v) => app.pd_limit_mb = v,
        Msg::PdLimitOn(on) => {
            let bps = if on {
                app.pd_limit_mb as i64 * 1_048_576
            } else {
                0
            };
            update_pd_limit(app, bps);
        }
        Msg::PdLimitApply => {
            let on = app
                .pd_item
                .as_ref()
                .and_then(|id| app.items.iter().find(|i| &i.id == id))
                .is_some_and(|i| i.limit_bps > 0);
            if on {
                update_pd_limit(app, app.pd_limit_mb as i64 * 1_048_576);
            }
        }
        Msg::Cursor(x, y) => app.cursor = (x, y),
        Msg::CtxMoveRename(id) => {
            let item = app.items.iter().find(|i| i.id == id);
            app.mr_name = item.map(|i| i.name.clone()).unwrap_or_default();
            app.mr_folder = item.map(|i| i.folder.clone()).unwrap_or_default();
            app.mr_id = Some(id);
            app.mr_err = None;
            app.dialog = Some(Dialog::MoveRename);
            app.ctx = None;
            app.ctx_confirm = false;
            app.ctx_queue = false;
        }
        Msg::MrName(v) => {
            app.mr_name = v;
            app.mr_err = None;
        }
        Msg::MrFolder(v) => {
            app.mr_folder = v;
            app.mr_err = None;
        }
        Msg::MrGo => mr_go(app),
        Msg::CtxOpenFile(id) => {
            if let Err(e) = app.src.rpc("openFile", serde_json::json!({ "id": id })) {
                app.notice = Some((true, e));
            }
            app.ctx = None;
            app.ctx_confirm = false;
            app.ctx_queue = false;
        }
        Msg::CtxOpen(id) => {
            app.ctx = Some((id, app.cursor.0, app.cursor.1));
            app.ctx_confirm = false;
            app.ctx_queue = false;
        }
        Msg::CtxQueue => app.ctx_queue = true,
        Msg::CtxQueueTo(queue) => {
            if let Some((id, _, _)) = app.ctx.clone() {
                if let Err(e) = app
                    .src
                    .rpc("queueMove", serde_json::json!({ "id": id, "queue": queue }))
                {
                    app.notice = Some((true, e));
                }
                app.refresh();
            }
            app.ctx = None;
            app.ctx_confirm = false;
            app.ctx_queue = false;
        }
        Msg::CtxClose => {
            app.ctx = None;
            app.ctx_confirm = false;
            app.ctx_queue = false;
        }
        Msg::CtxRemove(id) => {
            let running = app
                .items
                .iter()
                .find(|i| i.id == id)
                .map(|i| i.state == "Downloading")
                .unwrap_or(false);
            if running {
                app.ctx_confirm = true;
            } else {
                remove_item(app, &id);
            }
        }
        Msg::CtxOpenFolder(id) => {
            let folder = app
                .items
                .iter()
                .find(|i| i.id == id)
                .map(|i| i.folder.clone())
                .unwrap_or_default();
            if !folder.is_empty() {
                if let Err(e) = app.src.open_folder(&folder) {
                    app.notice = Some((true, e));
                }
            }
            app.ctx = None;
            app.ctx_confirm = false;
            app.ctx_queue = false;
        }
        Msg::CtxRemoveGo => {
            if let Some((id, _, _)) = app.ctx.clone() {
                remove_item(app, &id);
            }
        }
        Msg::ShowItem(id) => {
            app.ctx = None;
            app.pd_item = Some(id);
            app.pd_tab = 0;
            app.dialog = Some(Dialog::Progress);
        }
        // Blocking by design for now: the engine probe is one call that returns when
        // yt-dlp does (the core caps it at 20 s).
        Msg::Analyze => {
            let url = app.url.trim().to_string();
            if url.is_empty() {
                app.video_status = app.tr("vi.need_url");
            } else {
                match app.src.rpc("videoProbe", serde_json::json!({ "url": url })) {
                    Ok(v) => {
                        app.video_title = v["title"].as_str().unwrap_or_default().to_string();
                        app.video_duration = v["duration"].as_f64().unwrap_or(0.0);
                        app.video_formats = v["formats"]
                            .as_array()
                            .map(|fs| {
                                fs.iter()
                                    .map(|f| {
                                        let id = f["id"].as_str().unwrap_or_default().to_string();
                                        let h = f["height"].as_u64();
                                        let ext = f["ext"].as_str().unwrap_or_default();
                                        let label = match h {
                                            Some(h) => format!("{h}p"),
                                            None => ext.to_uppercase(),
                                        };
                                        let sub = match f["filesize"].as_i64() {
                                            Some(b) if b > 0 => {
                                                format!("{ext} · {} MB", b / 1_048_576)
                                            }
                                            _ => ext.to_string(),
                                        };
                                        (label, sub, id)
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        app.video_picked = 0;
                        app.video_status = format!(
                            "{} · {}",
                            app.video_formats.len(),
                            v["extractor"].as_str().unwrap_or_default()
                        );
                    }
                    Err(e) => {
                        app.video_formats.clear();
                        app.video_status = e;
                    }
                }
            }
        }
        Msg::StartVideo => {
            let url = app.url.trim().to_string();
            if url.is_empty() {
                app.video_status = app.tr("vi.need_url");
            } else {
                let format = app
                    .video_formats
                    .get(app.video_picked)
                    .map(|f| f.2.clone())
                    .unwrap_or_default();
                // What the dialog answered, and nothing it did not: a Save As the user
                // typed, the category the row names, and the trim when its box is on.
                let mut patch = serde_json::json!({ "url": url, "format": format });
                if !app.save_as.trim().is_empty() {
                    patch["path"] = serde_json::json!(app.save_as.trim());
                }
                if !app.video_category.trim().is_empty() {
                    patch["category"] = serde_json::json!(app.video_category.trim());
                }
                if app.trim {
                    if let (Some(from), Some(to)) =
                        (hms_secs(&app.trim_from), hms_secs(&app.trim_to))
                    {
                        patch["trim"] = serde_json::json!({
                            "from": from,
                            "to": to,
                            "duration": app.video_duration,
                        });
                    }
                }
                match app.src.rpc("videoDownload", patch) {
                    Ok(_) => app.dialog = None,
                    Err(e) => app.video_status = e,
                }
            }
        }
        Msg::OpenVideoInfo => {
            // The row starts on the category the reference's window shows (Video), resolved to
            // the engine's own name rather than the translated label; a build without that
            // category starts on its first one instead of inventing a name.
            if app.video_category.trim().is_empty() {
                let cats = app.src.settings().categories;
                app.video_category = cats
                    .iter()
                    .map(|c| c.0.clone())
                    .find(|n| n.eq_ignore_ascii_case("video"))
                    .or_else(|| cats.first().map(|c| c.0.clone()))
                    .unwrap_or_default();
            }
            app.dialog = Some(Dialog::VideoInfo);
        }
        Msg::CycleVideoCategory => {
            let cats: Vec<String> = app
                .src
                .settings()
                .categories
                .iter()
                .map(|c| c.0.clone())
                .collect();
            if !cats.is_empty() {
                let at = cats
                    .iter()
                    .position(|n| n == &app.video_category)
                    .map(|i| (i + 1) % cats.len())
                    .unwrap_or(0);
                app.video_category = cats[at].clone();
            }
        }
        Msg::TrimToChanged(v) => app.trim_to = v,
        Msg::AddUrl | Msg::PasteLink => {
            app.dialog = Some(Dialog::Url);
            app.menu = false;
        }
        Msg::AddVideo => {
            app.menu = false;
            app.dialog = Some(Dialog::Grabber);
        }
        Msg::AddTorrent => {
            app.menu = false;
            app.dialog = Some(Dialog::Torrent);
        }
        Msg::OpenContent => {
            // Where a harness asks for the picker directly, it is the same probe the file
            // picker makes: the dialog shows what the source says, never a sample.
            if let Ok(c) = app.src.probe_torrent_file("") {
                app.torrent_content = c;
            }
            app.dialog = Some(Dialog::Content);
        }
        Msg::TorrentPick => {
            app.menu = false;
            app.pick_mode = 6;
            app.pick_err.clear();
            app.pick_dir = std::env::var("USERPROFILE")
                .or_else(|_| std::env::var("HOME"))
                .unwrap_or_else(|_| ".".to_string());
            app.pick_name.clear();
            pick_read(app);
            app.dialog = Some(Dialog::Picker);
        }
        Msg::SaveAsBrowse => {
            app.notice = Some((false, app.tr("t.save-as-file-dialog-prototype")));
        }
        Msg::SettingsCancel => settings_cancel(app),
        Msg::StartUrl => add_from_dialog(app, true),
        Msg::AddLater => add_from_dialog(app, false),
        Msg::TorrentGo => torrent_add(app),
        Msg::PauseAll => {
            app.menu = false;
            for i in &app.items {
                let _ = app.src.set_paused(&i.id, true);
            }
            app.refresh();
        }
        Msg::ResumeAll => {
            app.menu = false;
            for i in &app.items {
                let _ = app.src.set_paused(&i.id, false);
            }
            app.refresh();
        }
        Msg::CloseRequested(id) => {
            if app.prefs.close_to_tray {
                return iced::window::set_mode::<Msg>(id, iced::window::Mode::Hidden);
            }
            return iced::exit();
        }
        Msg::DrainShell => {
            let mut pending: Vec<ShellEvent> = Vec::new();
            if let Ok(guard) = SHELL_EVENTS.lock() {
                if let Some(rx) = guard.as_ref() {
                    while let Ok(ev) = rx.try_recv() {
                        pending.push(ev);
                    }
                }
            }
            for ev in pending {
                let _ = ev.name();
                match ev {
                    ShellEvent::Show => {
                        return iced::window::latest().then(|id| match id {
                            Some(id) => {
                                iced::window::set_mode::<Msg>(id, iced::window::Mode::Windowed)
                                    .then(move |_| iced::window::gain_focus::<Msg>(id))
                            }
                            None => Task::none(),
                        })
                    }
                    ShellEvent::Hide => {
                        return iced::window::latest().then(|id| match id {
                            Some(id) => {
                                iced::window::set_mode::<Msg>(id, iced::window::Mode::Hidden)
                            }
                            None => Task::none(),
                        })
                    }
                    ShellEvent::Quit => return iced::exit(),
                    ShellEvent::ClipboardUrl(u) => {
                        app.url = u;
                        app.dialog = Some(Dialog::Url);
                    }
                }
            }
        }
        Msg::Scheduler => {
            app.menu = false;
            app.dialog = Some(Dialog::Scheduler);
            sched_load(app);
        }
        Msg::SchedField(i, k, v) => {
            if let Some(w) = app.sched.get_mut(i) {
                match k {
                    0 => w.0 = v,
                    1 => w.1 = v,
                    _ => w.3 = v.trim().parse().unwrap_or(0),
                }
            }
        }
        Msg::SchedDay(i, d) => {
            if let Some(w) = app.sched.get_mut(i) {
                if let Some(pos) = w.2.iter().position(|x| *x == d) {
                    w.2.remove(pos);
                } else {
                    w.2.push(d);
                    w.2.sort_unstable();
                }
            }
        }
        Msg::SchedTab(t) => app.sched_tab = t.min(2),
        Msg::SchedAdd => app.sched.push((
            "00:00".to_string(),
            "06:00".to_string(),
            vec![0, 1, 2, 3, 4, 5, 6],
            0,
        )),
        Msg::SchedDel(i) => {
            if i < app.sched.len() {
                app.sched.remove(i);
            }
        }
        Msg::SchedApply => {
            if app.sched.iter().any(|(_, _, d, _)| d.is_empty()) {
                app.sched_note = app.tr("set.sched-nodays").to_string();
                return Task::none();
            }
            let windows: Vec<serde_json::Value> = app
                .sched
                .iter()
                .map(|(a, b, d, k)| {
                    serde_json::json!({
                        "start_hm": a.trim(),
                        "end_hm": b.trim(),
                        "days": d,
                        "speed_limit_kbps": k,
                    })
                })
                .collect();
            let cfg = serde_json::json!({ "windows": windows });
            match app
                .src
                .rpc("schedulerSet", serde_json::json!({ "config": cfg }))
            {
                Ok(_) => {
                    app.sched_note = String::new();
                    sched_load(app);
                }
                Err(e) => app.sched_note = e,
            }
        }
    }
    Task::none()
}

fn view(app: &App) -> Element<'_, Msg> {
    sync_theme(app);
    let body: Element<'static, Msg> = match app.screen {
        Screen::Downloads => dashboard(app),
    };

    // The command bar is the content column's own last row, not a layer over it: the
    // screens scroll in the space above it, so no card is ever cut and no line of text
    // hides behind it, at any window height.
    let bar = Element::from(
        Container::new(bottombar(app))
            .width(Length::Fill)
            // 46 for the bar and 18 of air under it: the reference's .bottombar is
            // bottom:18px inside the app, so it never touches the window's edge.
            .height(Length::Fixed(64.0))
            .align_x(Alignment::Center)
            .padding(iced::Padding {
                top: 0.0,
                right: 0.0,
                bottom: 18.0,
                left: 0.0,
            }),
    );
    let column = Element::from(
        Container::new(
            Column::with_children(vec![
                Element::from(
                    Container::new(body)
                        .width(Length::Fill)
                        // The window is a fixed size, so the band the screens may paint in
                        // is arithmetic, not a Fill that a nested scrollable can talk out
                        // of: window minus the page padding, the title bar and the bar - and
                        // the extra line the narrow bar takes.
                        .height(Length::Fixed(content_height(app)))
                        // The screens paint nothing past their own viewport, so no card
                        // edge and no line of text can reach the bar's row.
                        .clip(true),
                ),
                bar,
            ])
            .spacing(0.0)
            .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        // `.appbody`'s colour, on the whole column: the page and the bar's own row are one
        // surface in the reference, and the window card behind them is white.
        .style(|_t: &Theme| container::Style {
            background: Some(pal().bg.into()),
            ..Default::default()
        }),
    );

    // Every level here states its height: the window row, the content column and the
    // body all take the space that is left, so the bar keeps its own row at the bottom
    // instead of floating over whatever the screen last drew.
    let content_row = Element::from(
        Row::with_children(order(app.rtl(), vec![column]))
            .spacing(0.0)
            .align_y(Alignment::Start)
            .height(Length::Fill),
    );
    let inner = Element::from(
        Column::with_children(vec![titlebar(app), content_row])
            .spacing(0.0)
            .height(Length::Fill),
    );

    let window = Element::from(
        Container::new(inner)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().title_bg.into()),
                border: iced::border::rounded(R_WIN).width(1.0).color(pal().line),
                shadow: iced::Shadow {
                    color: Color::from_rgba(15.0 / 255.0, 30.0 / 255.0, 65.0 / 255.0, 0.16),
                    offset: iced::Vector::new(0.0, 14.0),
                    blur_radius: 40.0,
                },
                ..Default::default()
            }),
    );

    let mut layers = vec![window];
    if app.minimon && app.dialog.is_none() {
        layers.push(minimon_layer(app));
    }
    if app.menu {
        layers.push(menu_layer(app));
    }
    if app.dialog.is_some() {
        layers.push(dim_layer());
        layers.push(dialog_layer(app));
    }
    // #ctxmenu sits at z-index 90, above the dialog's overlay, so the menu is drawn last.
    if app.ctx.is_some() {
        layers.push(ctx_layer(app));
    }

    Element::from(
        Container::new(Element::from(iced::widget::stack(layers)))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().bg.into()),
                ..Default::default()
            }),
    )
}

// ---------------------------------------------------------------------------
// Add URL: the old app's "Download File Info" card
// ---------------------------------------------------------------------------

fn dim_layer() -> Element<'static, Msg> {
    Element::from(
        Container::new(text(" "))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_t: &Theme| container::Style {
                background: Some(
                    Color::from_rgba(12.0 / 255.0, 22.0 / 255.0, 44.0 / 255.0, 0.38).into(),
                ),
                ..Default::default()
            }),
    )
}

/// Reads the picker's current directory: folders first, then the files the mode can take.
fn pick_read(app: &mut App) {
    app.pick_entries.clear();
    match std::fs::read_dir(&app.pick_dir) {
        Ok(rd) => {
            let want = match app.pick_mode {
                1 | 3 => ".ef2",
                6 => ".torrent",
                _ => ".a72list",
            };
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    continue;
                }
                let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
                if !is_dir {
                    // Folder mode picks a directory and never lists a file. The two export
                    // modes do list the documents they would write, so a name already on disk
                    // can be clicked and overwritten instead of being invisible in the save
                    // dialog; the two import modes list only the type they can read.
                    if app.pick_mode == 4 || app.pick_mode == 5 {
                        continue;
                    }
                    if !name.to_ascii_lowercase().ends_with(want) {
                        continue;
                    }
                }
                app.pick_entries.push((name, is_dir));
            }
            app.pick_entries.sort_by(|a, b| {
                b.1.cmp(&a.1)
                    .then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
            });
            app.pick_err.clear();
        }
        Err(e) => app.pick_err = e.to_string(),
    }
}

/// What the picker leaves open when it closes. Folder mode (4) is opened from the settings
/// screen's own Browse button, so it closes to nothing and that screen stays where it was;
/// the torrent dialog's save-at picker (5) goes back to the dialog that opened it. Nothing
/// here brings a dialog back that the person was not already looking at.
fn after_picker_closes(mode: u8) -> Option<Dialog> {
    match mode {
        5 => Some(Dialog::Content),
        _ => None,
    }
}

/// Runs the picker: the engine writes the document and this writes it to disk, or this reads
/// the file and the engine queues what it holds. Nothing is invented when either side fails.
fn pick_go(app: &mut App) {
    let mut path = std::path::Path::new(&app.pick_dir).join(&app.pick_name);
    // Folder mode: no document and no RPC of its own. `downloads_dir` is one of the
    // engine's whitelisted settings, so the chosen folder goes through settingsWrite like
    // any other field on the page and the row shows whatever the engine answers.
    if app.pick_mode == 4 {
        let dir = app.pick_dir.clone();
        if dir.trim().is_empty() {
            app.pick_err = app.tr("t.choose-folder");
            return;
        }
        write_patch(app, serde_json::json!({ "downloads_dir": dir }));
        app.dialog = None;
        return;
    }
    // The torrent dialog's save-at folder is that dialog's own field, not a setting: the
    // engine takes the folder with the torrent when the dialog is confirmed.
    if app.pick_mode == 5 {
        let dir = app.pick_dir.clone();
        if dir.trim().is_empty() {
            app.pick_err = app.tr("t.choose-folder");
            return;
        }
        app.path = dir;
        app.dialog = Some(Dialog::Content);
        return;
    }
    // The torrent dialog's "Choose .torrent file…": the document is read through the source
    // and the picker shows what the engine says is inside it. Nothing is added here.
    if app.pick_mode == 6 {
        let path = path.display().to_string();
        match app.src.probe_torrent_file(&path) {
            Ok(content) => {
                app.torrent_content = content;
                app.dialog = Some(Dialog::Content);
            }
            Err(e) => app.pick_err = e,
        }
        return;
    }
    if app.pick_mode >= 2 {
        let (method, ext) = if app.pick_mode == 3 {
            ("ef2Export", ".ef2")
        } else {
            ("a72listExport", ".a72list")
        };
        match app.src.rpc(method, serde_json::json!({})) {
            Ok(v) => {
                let text = v
                    .get("text")
                    .and_then(|x| x.as_str())
                    .unwrap_or_default()
                    .to_string();
                if !path.to_string_lossy().to_ascii_lowercase().ends_with(ext) {
                    path = std::path::PathBuf::from(format!("{}{}", path.display(), ext));
                }
                match std::fs::write(&path, text) {
                    Ok(_) => {
                        // The catalogue's sentence for a write that landed, with the path the
                        // picker wrote to. It arrived as t.exported-to after this dialog was
                        // built; until it did, the notice was the bare path.
                        let said = fill(
                            &app.tr("t.exported-to"),
                            &[("{0}", &path.display().to_string())],
                        );
                        app.notice = Some((false, said));
                        app.dialog = None;
                    }
                    Err(e) => app.pick_err = e.to_string(),
                }
            }
            Err(e) => app.pick_err = e,
        }
    } else {
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                let method = if app.pick_mode == 1 {
                    "ef2Import"
                } else {
                    "a72listImport"
                };
                match app.src.rpc(method, serde_json::json!({ "text": text })) {
                    Ok(v) => {
                        let added = v.get("added").and_then(|x| x.as_u64()).unwrap_or(0);
                        // The catalogue's own sentence, with its two slots filled: {0} the count
                        // the engine answered and {1} the file it came from. Nothing here
                        // assembles words - the translator keeps the order and the plural, and
                        // the sentence says where the entries went. Filled after refresh(),
                        // which can set a notice of its own.
                        let said = fill(
                            &app.tr_n("t.imported-downloads-from-they-are-in-the-queue-no", added),
                            &[("{1}", &app.pick_name)],
                        );
                        app.dialog = None;
                        app.refresh();
                        app.notice = Some((false, said));
                    }
                    Err(e) => app.pick_err = e,
                }
            }
            Err(e) => app.pick_err = e.to_string(),
        }
    }
}

fn picker_dialog(app: &App) -> Element<'static, Msg> {
    let title = match app.pick_mode {
        0 | 1 => "t.import-list",
        3 => "t.export-ef2",
        4 | 5 => "t.choose-folder",
        6 => "t.choose-torrent-file",
        _ => "t.export-list-a72list",
    };
    let confirm_key = match app.pick_mode {
        4..=6 => "t.ok",
        0 | 1 => "t.import",
        _ => "t.export",
    };
    let mut body: Vec<Element<'static, Msg>> = vec![
        bold(app.tr(title), 15.5, pal().txt),
        row_of(
            order(
                app.rtl(),
                vec![
                    // The up button sits at the reading edge and the folder fills towards it:
                    // in an Arabic window the path belongs on the right, with the button at the
                    // same edge the list starts from.
                    btn("\u{2191}", false, Msg::PickUp),
                    Element::from(
                        Container::new(txt_c(ltr_run(&app.pick_dir), 11.0, pal().txt2))
                            .width(Length::Fill)
                            .align_x(if app.rtl() {
                                Alignment::End
                            } else {
                                Alignment::Start
                            }),
                    ),
                ],
            ),
            8.0,
        ),
    ];
    let mut rows: Vec<Element<'static, Msg>> = Vec::new();
    for (name, is_dir) in &app.pick_entries {
        // A folder pick cannot land on a file, so the list carries folders only.
        if (app.pick_mode == 4 || app.pick_mode == 5) && !*is_dir {
            continue;
        }
        // The row reads in the interface's own direction: the disclosure mark sits on the side
        // the row starts from, a file is indented under the folders on that same side, and in
        // an Arabic window the whole list hugs the right edge instead of the left.
        let indent = if *is_dir { [0, 0] } else { [0, 16] };
        let content: Element<'static, Msg> = if *is_dir {
            row_of(
                order(
                    app.rtl(),
                    vec![
                        txt_c("\u{25b8}", 11.0, pal().txt3),
                        txt_c(name.clone(), 12.0, pal().txt),
                    ],
                ),
                8.0,
            )
        } else {
            Element::from(txt_c(name.clone(), 12.0, pal().txt2))
        };
        let msg = if *is_dir {
            Msg::PickInto(name.clone())
        } else {
            Msg::PickName(name.clone())
        };
        rows.push(Element::from(
            button(
                Container::new(content)
                    .width(Length::Fill)
                    .align_x(if app.rtl() {
                        Alignment::End
                    } else {
                        Alignment::Start
                    })
                    .padding(indent),
            )
            .padding([6, 10])
            .width(Length::Fill)
            .on_press(msg)
            .style(|_t: &Theme, _s| button::Style {
                background: Some(pal().card.into()),
                text_color: pal().txt,
                border: iced::border::rounded(8),
                ..Default::default()
            }),
        ));
    }
    body.push(Element::from(
        Container::new(Element::from(
            scrollable(Element::from(col_of(rows, 2.0))).height(Length::Fill),
        ))
        .height(Length::Fixed(240.0))
        .width(Length::Fill)
        .padding(6)
        .style(|_t: &Theme| container::Style {
            border: iced::border::rounded(10).width(1.0).color(pal().line),
            ..Default::default()
        }),
    ));
    if app.pick_mode != 4 {
        body.push(input(app, "t.name", &app.pick_name, Msg::PickName));
    }
    if !app.pick_err.is_empty() {
        body.push(txt_c(app.pick_err.clone(), 11.5, c(0xB3, 0x2D, 0x2D)));
    }
    confirm_shell(
        app,
        560.0,
        // A folder, not the refresh ring: the tile is decoration, and a ring on a picker
        // reads as "reload this listing" - a verb someone will click and get nothing from.
        4,
        c(0xE9, 0xF1, 0xFE),
        body,
        vec![
            // The button names the action, not the heading: the heading already carries the
            // file type, so repeating it here said "Export list... (.a72list)" twice. Folder
            // mode keeps the reference's OK, because a folder has no document to name.
            btn(app.tr(confirm_key), true, Msg::PickGo),
            btn(app.tr("t.cancel"), false, Msg::CloseDialog),
        ],
    )
}

fn dialog_layer(app: &App) -> Element<'static, Msg> {
    Element::from(
        Container::new(match app.dialog {
            Some(Dialog::Torrent) => add_torrent_dialog(app),
            Some(Dialog::Content) => add_torrent_content_dialog(app),
            Some(Dialog::VideoInfo) => video_info_dialog(app),
            Some(Dialog::Grabber) => video_grabber_dialog(app),
            Some(Dialog::NoSpace) => no_space_dialog(app),
            Some(Dialog::Progress) => progress_dialog(app),
            Some(Dialog::Settings) => settings_dialog(app),
            Some(Dialog::Scheduler) => scheduler_dialog(app),
            Some(Dialog::Stats) => stats_dialog(app),
            Some(Dialog::Changed) => changed_dialog(app),
            Some(Dialog::Cli) => cli_dialog(app),
            Some(Dialog::About) => about_dialog(app),
            Some(Dialog::Upd) => upd_dialog(app),
            Some(Dialog::Delete) => delete_dialog(app),
            Some(Dialog::Picker) => picker_dialog(app),
            Some(Dialog::MoveRename) => move_rename_dialog(app),
            _ => add_url_dialog(app),
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill),
    )
}

fn field(app: &App, key: &str) -> Element<'static, Msg> {
    Element::from(
        Container::new(bold(app.tr(key), 11.0, pal().txt2))
            .width(Length::Fill)
            .align_x(if app.rtl() {
                Alignment::End
            } else {
                Alignment::Start
            }),
    )
}

fn input(app: &App, ph_key: &str, value: &str, on: fn(String) -> Msg) -> Element<'static, Msg> {
    input_enter(app, ph_key, value, on, None)
}

/// The same field with Enter wired to an action. A dialog whose primary button is the thing
/// Enter means sends the same message from the keyboard and from the button.
fn input_enter(
    app: &App,
    ph_key: &str,
    value: &str,
    on: fn(String) -> Msg,
    submit: Option<Msg>,
) -> Element<'static, Msg> {
    let ph = if ph_key.is_empty() {
        String::new()
    } else {
        app.tr(ph_key)
    };
    let mut field = text_input(&ph, value).on_input(on);
    if let Some(m) = submit {
        field = field.on_submit(m);
    }
    Element::from(
        field
            .padding(12)
            .size(12)
            // iced lays a field's text out from the left whatever the language, so an Arabic
            // placeholder - and the Arabic a person types into it - sat against the wrong edge.
            // The value and the placeholder follow the reading edge together.
            .align_x(if app.rtl() {
                Alignment::End
            } else {
                Alignment::Start
            })
            .width(Length::Fill)
            .style(|_t: &Theme, status| {
                let focused = matches!(status, text_input::Status::Focused { .. });
                text_input::Style {
                    background: pal().card.into(),
                    border: iced::border::rounded(R_SM).width(1.0).color(if focused {
                        pal().acc
                    } else {
                        pal().line
                    }),
                    icon: pal().txt3,
                    placeholder: pal().txt3,
                    value: pal().txt,
                    selection: c(0xBF, 0xD4, 0xF7),
                }
            }),
    )
}

/// A closed select: it shows the current value and a chevron, and opens nothing yet.
fn select_row(app: &App, value: String) -> Element<'static, Msg> {
    let inner = row_of(
        order(
            app.rtl(),
            vec![
                txt_c(value, 12.0, pal().txt),
                filler(),
                txt_c("⌄", 12.0, pal().txt3),
            ],
        ),
        6.0,
    );
    Element::from(
        Container::new(inner)
            .padding([8, 10])
            .width(Length::Fill)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().card.into()),
                border: iced::border::rounded(r_md()).width(1.0).color(pal().line),
                ..Default::default()
            }),
    )
}

/// The tree rows use a shorter select than a form field: the reference pitches those
/// rows at 39 CSS px against the 43 a form-height select gives them.
/// .prio is a chip, not a form control: index.html:1096 gives it height 26, no border,
/// surface2 fill, 11px, weight 600, colour txt2. A bordered select in that cell reads as a
/// different control from the one the reference draws.
fn prio_chip(app: &App, value: String) -> Element<'static, Msg> {
    Element::from(
        Container::new(row_of(
            order(
                app.rtl(),
                vec![
                    bold(value, 11.0, pal().txt2),
                    filler(),
                    txt_c("\u{2304}", 9.0, pal().txt3),
                ],
            ),
            6.0,
        ))
        .height(Length::Fixed(26.0))
        .width(Length::Fill)
        .padding([2, 8])
        .style(|_t: &Theme| container::Style {
            background: Some(pal().chip_bg.into()),
            border: iced::border::rounded(R_SM),
            ..Default::default()
        }),
    )
}

/// A row that shows one value and offers nothing. The category and queue the add dialog sends
/// are fixed until the engine can list them, so a chevron there would promise a choice the
/// window cannot offer.
fn fixed_row(app: &App, value: String) -> Element<'static, Msg> {
    Element::from(
        Container::new(txt_c(value, 12.0, pal().txt))
            .padding([8, 10])
            .width(Length::Fill)
            .align_x(if app.rtl() {
                Alignment::End
            } else {
                Alignment::Start
            })
            .style(|_t: &Theme| container::Style {
                background: Some(pal().card.into()),
                border: iced::border::rounded(r_md()).width(1.0).color(pal().line),
                ..Default::default()
            }),
    )
}

/// The same square as `square_affordance`, pressable: a box that looks like a control and
/// answers nothing is worse than one that says what it is.
fn square_button(glyph: &str, msg: Msg) -> Element<'static, Msg> {
    Element::from(
        button(txt_c(glyph.to_string(), 13.0, pal().txt2))
            .padding([6, 12])
            .on_press(msg)
            .style(|_t: &Theme, _s| button::Style {
                background: Some(pal().card.into()),
                text_color: pal().txt2,
                border: iced::border::rounded(r_md()).width(1.0).color(pal().line),
                ..Default::default()
            }),
    )
}

fn collapse_row(app: &App, mark: u8, key: &str) -> Element<'static, Msg> {
    let inner = row_of(
        order(
            app.rtl(),
            vec![
                glyph(mark),
                txt_c(app.tr(key), 12.5, pal().txt),
                filler(),
                txt_c("⌄", 12.0, pal().txt3),
            ],
        ),
        7.0,
    );
    Element::from(
        Container::new(inner)
            .padding([12, 14])
            .width(Length::Fill)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().card.into()),
                border: iced::border::rounded(r_md()).width(1.0).color(pal().line),
                ..Default::default()
            }),
    )
}

/// The file-type tile and what the probe knows so far. Nothing here is invented:
/// with no probe result the tile carries the extension and the figure is a dash.
/// The header's link icon, drawn from shapes. A typed glyph renders as a
/// tofu box wherever the font lacks it, so nothing on a shipped dialog is a
/// character standing in for a picture.
fn chain_icon() -> Element<'static, Msg> {
    // Two rings end to end read as "OO" at 22px. The reference's #i-link glyph is two
    // interlocking loops, so the second ring sits lower and overlaps the first: the overlap
    // is what makes it read as a chain rather than as two circles.
    let ring = || {
        Element::from(
            Container::new(txt_c("", 1.0, pal().acc))
                .width(Length::Fixed(13.0))
                .height(Length::Fixed(17.0))
                .style(|_t: &Theme| container::Style {
                    background: None,
                    border: iced::border::rounded(6.5).width(2.0).color(pal().acc),
                    ..Default::default()
                }),
        )
    };
    let bar = Element::from(
        Container::new(txt_c("", 1.0, pal().acc))
            .width(Length::Fixed(5.0))
            .height(Length::Fixed(2.0))
            .style(|_t: &Theme| container::Style {
                background: Some(pal().acc.into()),
                ..Default::default()
            }),
    );
    // The second loop sits lower: a column with a spacer above it moves the ring itself,
    // where padding inside the ring's container only moved its invisible content.
    let lower = Element::from(col_of(vec![gap(5.0), ring()], 0.0));
    row_of(vec![ring(), bar, lower], 0.0)
}

/// The type a link names, from its own path: `video.mp4` is MP4, `a.tar.gz` is GZ, and a URL
/// with no extension names nothing. No network and no probe: this is what the address says.
fn ext_of(url: &str) -> Option<String> {
    let path = url.split(['?', '#']).next().unwrap_or("");
    let last = path.rsplit('/').next().unwrap_or("");
    let (_, ext) = last.rsplit_once('.')?;
    let ext = ext.trim();
    if ext.is_empty() || ext.len() > 5 || !ext.chars().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    Some(ext.to_ascii_uppercase())
}

fn probe_panel(app: &App) -> Element<'static, Msg> {
    // The type comes from the address being typed, which needs no network: the reference
    // derives the same badge from the URL. This used to take the extension of
    // app.items.first(), the first row of the list, which is not the address being typed.
    let ext = ext_of(&app.url).unwrap_or_else(|| "—".to_string());
    let tile = Element::from(
        Container::new(txt_c(ext, 13.0, Color::WHITE))
            .width(Length::Fixed(64.0))
            .height(Length::Fixed(64.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().acc.into()),
                border: iced::border::rounded(r_md()),
                ..Default::default()
            }),
    );
    Element::from(
        Container::new(col_of(
            vec![
                tile,
                txt_c("—", 13.0, pal().txt3),
                txt_c(app.tr("t.not-probed-yet"), 10.5, pal().txt3),
            ],
            10.0,
        ))
        .width(Length::Fixed(170.0))
        .padding(14)
        .align_x(Alignment::Center)
        .style(|_t: &Theme| container::Style {
            background: Some(pal().card.into()),
            border: iced::border::rounded(r_md()).width(1.0).color(pal().line),
            ..Default::default()
        }),
    )
}

/// The Add torrent / magnet card: one field, the file picker beside it, two buttons.
/// Compact on purpose; the reference draws no status card or file panel before a
/// torrent is loaded, so neither is drawn here.
fn add_torrent_dialog(app: &App) -> Element<'static, Msg> {
    let mark = Element::from(
        canvas::Canvas::new(Glyph { kind: 3 })
            .width(Length::Fixed(22.0))
            .height(Length::Fixed(22.0)),
    );
    let tile = Element::from(
        Container::new(mark)
            .width(Length::Fixed(46.0))
            .height(Length::Fixed(46.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(|_t: &Theme| container::Style {
                background: Some(c(0xE9, 0xF1, 0xFE).into()),
                border: iced::border::rounded(13),
                ..Default::default()
            }),
    );

    let header = row_of(
        order(
            app.rtl(),
            vec![
                tile,
                col_of(
                    vec![
                        bold(app.tr("t.add-torrent-magnet-2"), 14.0, pal().txt),
                        txt_c(
                            app.tr("t.bittorrent-engine-a-magnet-link-or-a-torrent-fil"),
                            11.0,
                            pal().txt3,
                        ),
                    ],
                    2.0,
                ),
                filler(),
                Element::from(
                    button(txt_c("\u{2715}", 13.0, pal().txt3))
                        .padding([4, 7])
                        .on_press(Msg::CloseDialog)
                        .style(|_t: &Theme, _s| button::Style {
                            background: None,
                            text_color: pal().txt3,
                            ..Default::default()
                        }),
                ),
            ],
        ),
        10.0,
    );

    let hint = app.tr("t.magnet-xt-urn-btih-or-choose-a-torrent-file-belo");
    let area = Element::from(
        Container::new(
            text_input(&hint, &app.magnet)
                .on_input(Msg::MagnetChanged)
                .on_submit(Msg::TorrentGo)
                .padding(10)
                .size(11.5)
                .width(Length::Fill)
                .style(|_t: &Theme, status| {
                    let focused = matches!(status, text_input::Status::Focused { .. });
                    text_input::Style {
                        background: pal().card.into(),
                        border: iced::border::rounded(R_SM).width(1.0).color(if focused {
                            pal().acc
                        } else {
                            pal().line
                        }),
                        icon: pal().txt3,
                        placeholder: pal().txt3,
                        value: pal().txt,
                        selection: c(0xBF, 0xD4, 0xF7),
                    }
                }),
        )
        .height(Length::Fixed(46.0))
        .width(Length::Fill),
    );

    let choose = Element::from(
        button(txt_c(app.tr("t.choose-torrent-file"), 11.5, pal().txt2))
            .padding([7, 12])
            .on_press(Msg::TorrentPick)
            .style(|_t: &Theme, _s| button::Style {
                background: Some(pal().chip_bg.into()),
                text_color: pal().txt2,
                border: iced::border::rounded(R_SM),
                ..Default::default()
            }),
    );
    let body = col_of(
        vec![
            bold(app.tr("t.magnet-link-or-torrent-file"), 11.0, pal().txt2),
            area,
            row_of(
                order(
                    app.rtl(),
                    vec![
                        choose,
                        // `.micro` is uppercase in the reference (index.html:1681); the
                        // catalogue string is sentence case, so the case is applied here.
                        txt_c(
                            app.tr("t.the-engine-reads-the-file-a-magnet-is-passed-as")
                                .to_uppercase(),
                            9.5,
                            pal().txt3,
                        ),
                    ],
                ),
                12.0,
            ),
        ],
        9.0,
    );

    let rule = || {
        Element::from(
            Container::new(text(" "))
                .width(Length::Fill)
                .height(Length::Fixed(1.0))
                .style(|_t: &Theme| container::Style {
                    background: Some(pal().line.into()),
                    ..Default::default()
                }),
        )
    };

    // The old page's footer carries "Choose files…" beside Add, and it opens the content
    // picker for the document this dialog holds. Until a .torrent file has been read there is
    // nothing to show, so the control is grey rather than live and opening an empty dialog.
    let choose_files = if app.torrent_content.files.is_empty() {
        btn_off(app.tr("torrent.add.choose_files"))
    } else {
        btn(app.tr("torrent.add.choose_files"), false, Msg::OpenContent)
    };
    let footer = row_of(
        order(
            app.rtl(),
            vec![
                choose_files,
                filler(),
                btn("+  ".to_string() + &app.tr("t.add"), true, Msg::TorrentGo),
                btn(app.tr("t.cancel"), false, Msg::CloseDialog),
            ],
        ),
        8.0,
    );

    Element::from(
        Container::new(col_of(vec![header, rule(), body, rule(), footer], 14.0))
            .width(Length::Fixed(660.0))
            .padding(18)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().card.into()),
                border: iced::border::rounded(r_md()).width(1.0).color(pal().line),
                ..Default::default()
            }),
    )
}

/// The Add torrent content picker: the old app's widest dialog. Two columns, three
/// panels on the left and the file tree on the right. The tree rows come from the
/// fixture, exactly the rows the design source draws, so a pair compares like for like;
/// at runtime the same rows arrive from torrentDetails and no sample row is drawn.
fn add_torrent_content_dialog(app: &App) -> Element<'static, Msg> {
    let panel =
        |inner: Element<'static, Msg>| {
            Element::from(Container::new(inner).width(Length::Fill).padding(10).style(
                |_t: &Theme| container::Style {
                    background: Some(pal().card.into()),
                    border: iced::border::rounded(r_md()).width(1.0).color(pal().line),
                    ..Default::default()
                },
            ))
        };
    let head = |title: String, cap: String| {
        row_of(
            order(
                app.rtl(),
                vec![
                    bold(title, 12.5, pal().txt),
                    filler(),
                    txt_c(cap, 10.5, pal().txt3),
                ],
            ),
            8.0,
        )
    };
    let boxed = |inner: Element<'static, Msg>, w: f32| {
        Element::from(Container::new(inner).width(Length::Fixed(w)))
    };
    let kv = |k: String, v: Element<'static, Msg>| {
        row_of(
            order(app.rtl(), vec![txt_c(k, 11.0, pal().txt3), boxed(v, 210.0)]),
            8.0,
        )
    };

    // --- save location
    let save = panel(col_of(
        vec![
            // index.html:1702 paints t.77-55-gib-free-on-c verbatim; the live reading with
            // our own wording was a different number and a different sentence.
            head(app.tr("t.save-location"), app.tr("t.77-55-gib-free-on-c")),
            row_of(
                order(
                    app.rtl(),
                    vec![
                        txt_c(app.tr("t.torrent-management-mode"), 11.0, pal().txt2),
                        filler(),
                        boxed(select_row(app, app.tr("t.manual")), 130.0),
                    ],
                ),
                8.0,
            ),
            txt_c(app.tr("t.save-at"), 11.0, pal().txt2),
            row_of(
                order(
                    app.rtl(),
                    vec![
                        Element::from(
                            Container::new(input(app, "", &app.path, Msg::PathChanged))
                                .width(Length::Fill),
                        ),
                        square_button("📁", Msg::PickOpen(5)),
                    ],
                ),
                8.0,
            ),
            check_row(
                app,
                app.tr("t.use-another-path-for-incomplete-torrent"),
                false,
                None,
            ),
            check_row(app, app.tr("t.remember-last-used-save-path"), true, None),
        ],
        8.0,
    ));

    // --- torrent options
    let options = panel(col_of(
        vec![
            head(
                app.tr("t.torrent-options"),
                app.tr("t.category-sequencing-layout"),
            ),
            row_of(
                order(
                    app.rtl(),
                    vec![
                        Element::from(
                            Container::new(col_of(
                                vec![
                                    txt_c(app.tr("t.category"), 11.0, pal().txt2),
                                    // The reference picks t.games as its selected option.
                                    select_row(app, app.tr("t.games")),
                                ],
                                6.0,
                            ))
                            .width(Length::Fixed(150.0)),
                        ),
                        col_of(
                            vec![
                                txt_c(app.tr("t.tags"), 11.0, pal().txt2),
                                row_of(
                                    order(
                                        app.rtl(),
                                        vec![
                                            Element::from(
                                                Container::new(input(
                                                    app,
                                                    "",
                                                    "",
                                                    Msg::NoteChanged,
                                                ))
                                                .width(Length::Fill),
                                            ),
                                            square_button("…", Msg::SaveAsBrowse),
                                        ],
                                    ),
                                    8.0,
                                ),
                            ],
                            6.0,
                        ),
                    ],
                ),
                10.0,
            ),
            check_row(app, app.tr("t.set-as-default-category"), false, None),
            // The reference's grid runs row-major through the markup
            // (p2_dialogs.html: the six checks with the stop-condition select second, then
            // content layout across both columns at the end).
            row_of(
                order(
                    app.rtl(),
                    vec![
                        boxed(check_row(app, app.tr("t.start-torrent"), true, None), 200.0),
                        boxed(
                            row_of(
                                order(
                                    app.rtl(),
                                    vec![
                                        txt_c(app.tr("t.stop-condition"), 11.0, pal().txt2),
                                        boxed(select_row(app, app.tr("t.none")), 110.0),
                                    ],
                                ),
                                8.0,
                            ),
                            200.0,
                        ),
                    ],
                ),
                14.0,
            ),
            row_of(
                order(
                    app.rtl(),
                    vec![
                        boxed(
                            check_row(app, app.tr("t.add-to-top-of-queue"), false, None),
                            200.0,
                        ),
                        boxed(check_row(app, app.tr("t.seed-mode"), false, None), 200.0),
                    ],
                ),
                14.0,
            ),
            row_of(
                order(
                    app.rtl(),
                    vec![
                        boxed(
                            check_row(app, app.tr("t.download-in-sequential-order"), false, None),
                            200.0,
                        ),
                        boxed(
                            check_row(
                                app,
                                app.tr("t.download-first-and-last-pieces-first"),
                                false,
                                None,
                            ),
                            200.0,
                        ),
                    ],
                ),
                14.0,
            ),
            row_of(
                order(
                    app.rtl(),
                    vec![
                        txt_c(app.tr("t.content-layout"), 11.0, pal().txt2),
                        boxed(select_row(app, app.tr("t.original")), 150.0),
                        filler(),
                    ],
                ),
                8.0,
            ),
        ],
        8.0,
    ));

    // The open torrent, as the engine reports it: the information panel's size and the
    // content picker's rows and counters all read from this one answer.
    let content_src = app.torrent_content.clone();

    // --- torrent information
    let info = panel(col_of(
        vec![
            head(app.tr("t.torrent-information"), app.tr("t.read-only")),
            kv(app.tr("t.size"), {
                // The size is the fixture's; the free-space words are the pack's own
                // sentence (torrent.content.free_disk, "Free on disk: {size}"). The reference
                // runs the two together in parentheses, but in this 210-wide column the pair
                // broke inside "1.77 GiB" and the parentheses mirrored around the two
                // directions. The sentence takes its own line, as the key is written, so
                // neither the number nor the drive letter can split.
                let note = free_disk_note(app);
                if note.is_empty() {
                    txt_c(content_src.size.clone(), 11.0, pal().txt)
                } else {
                    // The key is a label, a colon and a value: "Free on disk: {size}". iced
                    // shapes a Text as one left-to-right paragraph, so the colon - a neutral
                    // between the Arabic label and the Latin figure - resolved to the left of
                    // the number and dangled at the end of the line. The same characters are
                    // painted as two runs here, the label keeping its colon, in the order the
                    // language reads them; not a word and not a mark is changed.
                    let (label, value) = match note.split_once(':') {
                        Some((l, v)) => (format!("{l}:"), v.trim().to_string()),
                        None => (String::new(), note.clone()),
                    };
                    let line = if label.is_empty() {
                        txt_c(note, 10.5, pal().txt3)
                    } else {
                        row_of(
                            order(
                                app.rtl(),
                                vec![
                                    txt_c(label, 10.5, pal().txt3),
                                    txt_c(value, 10.5, pal().txt3),
                                ],
                            ),
                            4.0,
                        )
                    };
                    Element::from(
                        Container::new(col_dir(
                            app,
                            vec![txt_c(content_src.size.clone(), 11.0, pal().txt), line],
                            2.0,
                        ))
                        .width(Length::Fill)
                        .align_x(if app.rtl() {
                            Alignment::End
                        } else {
                            Alignment::Start
                        }),
                    )
                }
            }),
            kv(
                app.tr("t.date"),
                txt_c(app.tr("t.not-available"), 11.0, pal().txt),
            ),
            kv(app.tr("t.info-hash-v1"), {
                // Forty hex characters are wider than this value column at 10.5px and carry no
                // space to break on, so the hash ran under its own label. The same characters
                // are painted as two lines of twenty, in order: nothing is dropped and neither
                // the font nor the column changes.
                let hash = "1f7727ee711516d27a79abe35af71c668c8272c0";
                let (head, tail) = hash.split_at(hash.len() / 2);
                Element::from(
                    Container::new(col_dir(
                        app,
                        vec![
                            txt_c(head.to_string(), 10.5, pal().txt),
                            txt_c(tail.to_string(), 10.5, pal().txt),
                        ],
                        1.0,
                    ))
                    .width(Length::Fill)
                    .align_x(if app.rtl() {
                        Alignment::End
                    } else {
                        Alignment::Start
                    }),
                )
            }),
            kv(
                app.tr("t.info-hash-v2"),
                txt_c(app.tr("t.n-a"), 11.0, pal().txt),
            ),
            kv(app.tr("t.comment"), txt_c("—", 11.0, pal().txt)),
        ],
        3.0,
    ));

    let left =
        // .ta-col scrolls its own stack of panels (index.html:1052).
        Element::from(
            Container::new(scroll_fill(col_of(vec![save, options, info], 6.0)))
                .height(Length::Fill),
        );

    // --- content tree
    // Every row here comes from the source: the engine's own file list, not a fixture
    // written into this file.
    // The pack counts every row it lists, the torrent's own root included: the reference's
    // own counter reads 8 of 8 for this fixture, and the root is one of the rows on screen.
    let total_files = content_src.files.len();
    let selected_files = content_src.files.iter().filter(|f| f.selected).count();
    let mut tree: Vec<Element<'static, Msg>> = Vec::new();
    for f in &content_src.files {
        let depth = f.depth;
        let on = f.selected;
        let name = f.name.clone();
        let size = f.size.clone();
        let lead = if depth == 0 {
            vec![txt_c("⌄", 11.0, pal().txt3), glyph(4)]
        } else {
            vec![txt_c(" ", 11.0, pal().txt3), txt_c(" ", 11.0, pal().txt3)]
        };
        let mut cells = vec![Element::from(checkbox(on).size(14))];
        cells.extend(lead);
        // The name keeps its natural width and the row's spare space goes to a filler
        // after it: a Fill text inside a shrinking row collapses to an ellipsis.
        cells.push(txt_c(name.to_string(), 11.5, pal().txt));
        cells.push(filler());
        let inner = row_of(order(app.rtl(), cells), 7.0);
        let label = if depth == 0 {
            Element::from(Container::new(inner).width(Length::Fill))
        } else {
            Element::from(
                Container::new(inner)
                    .width(Length::Fill)
                    .padding(iced::Padding {
                        top: 0.0,
                        right: 0.0,
                        bottom: 0.0,
                        left: 18.0,
                    }),
            )
        };
        // .tf-row is a padded row (index.html:1081: padding 4.5px 8px 4.5px 10px) and the
        // list between rows is 2px (.tf-scroll, 1080). Without the padding our rows came out
        // 29-30px apart against the reference's 36.
        tree.push(Element::from(
            Container::new(row_of(
                order(
                    app.rtl(),
                    vec![
                        label,
                        Element::from(
                            Container::new(txt_c(size.to_string(), 10.5, pal().txt2))
                                .width(Length::Fixed(84.0))
                                .align_x(Alignment::End),
                        ),
                        boxed(prio_chip(app, app.tr("t.normal")), 130.0),
                    ],
                ),
                8.0,
            ))
            .width(Length::Fill)
            .padding(iced::Padding {
                top: 4.5,
                right: 8.0,
                bottom: 4.5,
                left: 10.0,
            }),
        ));
    }

    let seg: Vec<Element<'static, Msg>> = (0..14)
        .map(|_| {
            Element::from(
                Container::new(text(" "))
                    .width(Length::FillPortion(1))
                    .height(Length::Fixed(7.0))
                    .style(|_t: &Theme| container::Style {
                        background: Some(pal().acc.into()),
                        border: iced::border::rounded(2),
                        ..Default::default()
                    }),
            )
        })
        .collect();

    let content = Element::from(
        Container::new(col_of(
            vec![
                // The pack's own counters, with the fixture's numbers filled in: no English
                // sentence is assembled here, so the Arabic window reads Arabic.
                head(
                    filled(
                        app,
                        "torrent.content.items",
                        &[("{n}", &format!("{}", total_files))],
                    ),
                    filled(
                        app,
                        "torrent.content.selected_summary",
                        &[
                            ("{selected}", &selected_files.to_string()),
                            ("{total}", &total_files.to_string()),
                            ("{size}", &content_src.size),
                        ],
                    ),
                ),
                row_of(
                    order(
                        app.rtl(),
                        vec![
                            btn(app.tr("t.select-all"), false, Msg::CloseDialog),
                            btn(app.tr("t.select-none"), false, Msg::CloseDialog),
                            Element::from(
                                Container::new(input(app, "t.filter-files", "", Msg::NoteChanged))
                                    .width(Length::Fill),
                            ),
                        ],
                    ),
                    8.0,
                ),
                row_of(
                    order(
                        app.rtl(),
                        vec![
                            Element::from(
                                Container::new(txt_c(" ", 10.0, pal().txt3))
                                    .width(Length::Fixed(28.0)),
                            ),
                            txt_c(app.tr("t.name"), 10.0, pal().txt3),
                            filler(),
                            Element::from(
                                Container::new(txt_c(app.tr("t.total-size"), 10.0, pal().txt3))
                                    .width(Length::Fixed(84.0))
                                    .align_x(Alignment::End),
                            ),
                            Element::from(
                                Container::new(txt_c(
                                    app.tr("t.download-priority"),
                                    10.0,
                                    pal().txt3,
                                ))
                                .width(Length::Fixed(104.0))
                                .align_x(Alignment::End),
                            ),
                        ],
                    ),
                    8.0,
                ),
                // #taTree is the scroller in the reference (index.html:1080:
                // flex:1;min-height:0;overflow-y:auto), not the dialog body. It is bounded by
                // the panel column, which fills the body row.
                scroll_fill(col_of(tree, 2.0)),
                row_of(order(app.rtl(), seg), 3.0),
                row_of(
                    order(
                        app.rtl(),
                        vec![
                            filler(),
                            col_of(
                                vec![
                                    txt_c(
                                        filled(
                                            app,
                                            "torrent.content.files_selected",
                                            &[
                                                ("{done}", &selected_files.to_string()),
                                                ("{total}", &total_files.to_string()),
                                            ],
                                        ),
                                        10.5,
                                        pal().txt2,
                                    ),
                                    txt_c(
                                        filled(
                                            app,
                                            "torrent.content.size_of_total",
                                            &[
                                                ("{size}", &content_src.size),
                                                ("{total_size}", &content_src.size),
                                            ],
                                        ),
                                        10.0,
                                        pal().txt3,
                                    ),
                                ],
                                2.0,
                            ),
                        ],
                    ),
                    8.0,
                ),
            ],
            10.0,
        ))
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(10)
        .style(|_t: &Theme| container::Style {
            background: Some(pal().card.into()),
            border: iced::border::rounded(r_md()).width(1.0).color(pal().line),
            ..Default::default()
        }),
    );

    // The reference's body does not scroll: .ta-body is overflow:hidden (index.html:1051) and
    // the two columns inside it are the scrollers (.ta-col:1052 and .tf-scroll:1080, both
    // flex:1;min-height:0;overflow-y:auto). So the row takes the height it is given and each
    // column scrolls inside it.
    // The left column is 446px: .ta-body{grid-template-columns:446px minmax(0,1fr)} at
    // index.html:1051. At 380 the tree got 66px the reference does not give it and every name
    // that the reference ellipsises fitted.
    let body = row_top_fill(order(app.rtl(), vec![boxed(left, 446.0), content]), 12.0);
    // The body scrolls: index.html:377 is `.dlg-body{overflow-y:auto;flex:1;min-height:0}`,
    // a flex child that scrolls inside the dialog's capped height. A scrollable at Fill is
    // bounded here because the card's height is fixed and the header, rules and footer are
    // natural height; the collapse this used to guard against is a scrollable that is the
    // Fill child of a column sized by its own content, which is not this arrangement.
    let header = row_of(
        order(
            app.rtl(),
            vec![
                Element::from(
                    Container::new(Element::from(
                        canvas::Canvas::new(Glyph { kind: 3 })
                            .width(Length::Fixed(22.0))
                            .height(Length::Fixed(22.0)),
                    ))
                    .width(Length::Fixed(40.0))
                    .height(Length::Fixed(40.0))
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center)
                    .style(|_t: &Theme| container::Style {
                        background: Some(c(0xE9, 0xF1, 0xFE).into()),
                        border: iced::border::rounded(13),
                        ..Default::default()
                    }),
                ),
                // The head names the torrent the engine handed us, not the dialog: the
                // reference reads "From Space [FitGirl Repack]" over the metadata line.
                col_of(
                    vec![
                        bold(content_src.name.clone(), 14.0, pal().txt),
                        // torrent.add.subtitle carries the size as {0} and the interface
                        // fills it with our own formatter, so the unit and the decimals stay
                        // ours. Depends on the i18n patch that adds the key; the old baked
                        // key is still in the catalogue until then.
                        txt_c(
                            app.tr("torrent.add.subtitle")
                                .replace("{0}", &content_src.size),
                            10.5,
                            pal().txt3,
                        ),
                    ],
                    2.0,
                ),
                filler(),
                Element::from(
                    Container::new(txt_c(app.tr("torrent.add.dht"), 10.5, pal().txt2))
                        .padding([4, 9])
                        .style(|_t: &Theme| container::Style {
                            background: Some(pal().chip_bg.into()),
                            border: iced::border::rounded(99).width(1.0).color(pal().line),
                            ..Default::default()
                        }),
                ),
                Element::from(
                    button(txt_c("\u{2715}", 13.0, pal().txt3))
                        .padding([4, 7])
                        .on_press(Msg::CloseDialog)
                        .style(|_t: &Theme, _s| button::Style {
                            background: None,
                            text_color: pal().txt3,
                            ..Default::default()
                        }),
                ),
            ],
        ),
        10.0,
    );

    let rule = || {
        Element::from(
            Container::new(text(" "))
                .width(Length::Fill)
                .height(Length::Fixed(1.0))
                .style(|_t: &Theme| container::Style {
                    background: Some(pal().line.into()),
                    ..Default::default()
                }),
        )
    };

    let footer = row_of(
        order(
            app.rtl(),
            // Both of these belong: the reference page strips them at load because its
            // prototype cannot demo them, but the shipped WebView2 dialog carries them
            // (installer/portable/AFRAIM72-portable-v2.19.0-win64/web/p2_dialogs.html:141).
            // A control missing from the loaded DOM is evidence about the demo, not the
            // product. The checkbox has no handler in the shipped app either; wiring it to a
            // real preference is a settings-schema decision, not a view one.
            // "Never show again" is in the shipped dialog (p2_dialogs.html:141) but its
            // behaviour needs a settings key the engine does not have yet: settingsWrite
            // refuses any key outside SETTINGS_WHITELIST. A checkbox that does nothing is
            // worse than none, so it stays out until the key and the skip-the-dialog path
            // land together.
            vec![
                txt_c(app.tr("t.metadata-retrieval-complete"), 10.5, pal().txt3),
                btn(app.tr("t.save-as-torrent-file"), false, Msg::CloseDialog),
                filler(),
                btn(app.tr("t.ok"), true, Msg::CloseDialog),
                btn(app.tr("t.cancel"), false, Msg::CloseDialog),
            ],
        ),
        8.0,
    );

    Element::from(
        Container::new(col_fill(vec![header, rule(), body, rule(), footer], 10.0))
            // the old app's rule is min(1180px, 96vw); at the 1200 render window that is 1152
            .width(Length::Fixed(1152.0))
            .height(Length::Fixed(820.0))
            .padding(14)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().card.into()),
                border: iced::border::rounded(R_LG).width(1.0).color(pal().line),
                ..Default::default()
            }),
    )
}

/// The grabber's stream card: the quality grid the engine actually reported, or the
/// sentence that says what to do first. No format, no number.
fn stream_card(app: &App) -> Element<'static, Msg> {
    let tabs = row_of(
        order(
            app.rtl(),
            vec![
                tab_pill(app.tr("t.video"), true, 18.0),
                tab_pill(app.tr("t.audio"), false, 18.0),
                tab_pill(app.tr("t.subtitles"), false, 18.0),
                tab_pill(app.tr("t.clip"), false, 18.0),
            ],
        ),
        4.0,
    );
    let grid: Vec<Element<'static, Msg>> = if app.video_formats.is_empty() {
        vec![txt_c(app.tr("vg.analyze_first"), 11.0, pal().txt3)]
    } else {
        app.video_formats
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let on = i == app.video_picked;
                Element::from(
                    button(col_of(
                        vec![
                            bold(f.0.clone(), 12.0, pal().txt),
                            txt_c(f.1.clone(), 10.5, pal().txt3),
                        ],
                        1.0,
                    ))
                    .padding([7, 9])
                    .on_press(Msg::PickFormat(i))
                    .style(move |_t: &Theme, _s| button::Style {
                        background: Some(if on { pal().acc_soft } else { pal().card }.into()),
                        border: iced::border::rounded(R_SM).width(1.0).color(if on {
                            pal().acc
                        } else {
                            pal().line
                        }),
                        text_color: pal().txt,
                        ..Default::default()
                    }),
                )
            })
            .collect()
    };
    let footer = row_of(
        order(
            app.rtl(),
            vec![
                Element::from(
                    Container::new(txt_c(app.video_status.clone(), 10.5, pal().txt3))
                        .width(Length::Fill),
                ),
                btn(app.tr("t.add-to-queue"), false, Msg::CloseDialog),
            ],
        ),
        8.0,
    );
    Element::from(
        Container::new(col_of(vec![tabs, row_of(grid, 8.0), footer], 9.0))
            .width(Length::Fixed(338.0))
            .padding(12)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().card.into()),
                border: iced::border::rounded(r_md()),
                shadow: iced::Shadow {
                    color: Color {
                        a: 0.28,
                        ..c(0x0F, 0x1B, 0x2E)
                    },
                    offset: iced::Vector::new(0.0, 8.0),
                    blur_radius: 24.0,
                },
                ..Default::default()
            }),
    )
}

/// One format card in the extension panel: what the probe reported, nothing else.
fn fmt_card(app: &App, i: usize) -> Element<'static, Msg> {
    let (label, sub, _) = app.video_formats[i].clone();
    let on = i == app.video_picked;
    Element::from(
        button(row_of(
            order(
                app.rtl(),
                vec![
                    col_of(
                        vec![bold(label, 12.5, pal().txt), txt_c(sub, 11.0, pal().txt3)],
                        2.0,
                    ),
                    filler(),
                    Element::from(
                        Container::new(Element::from(
                            canvas::Canvas::new(Glyph {
                                kind: if on { 8 } else { 9 },
                            })
                            .width(Length::Fixed(13.0))
                            .height(Length::Fixed(13.0)),
                        ))
                        .width(Length::Fixed(16.0))
                        .height(Length::Fixed(16.0))
                        .align_x(Alignment::Center)
                        .align_y(Alignment::Center),
                    ),
                ],
            ),
            8.0,
        ))
        .padding([9, 11])
        .width(Length::Fill)
        .on_press(Msg::PickFormat(i))
        .style(move |_t: &Theme, _s| button::Style {
            background: Some(if on { pal().acc_soft } else { pal().card }.into()),
            border: iced::border::rounded(R_SM).width(1.0).color(if on {
                pal().acc
            } else {
                pal().line
            }),
            text_color: pal().txt,
            ..Default::default()
        }),
    )
}

/// The Video grabber: the browser side of the app, and the AFRAIM72 panel beside it.
/// Everything it shows comes from the engine's own probe; the reference scene is reached
/// only with AFRAIM72_SCENE, for the side-by-side pair.
fn video_grabber_dialog(app: &App) -> Element<'static, Msg> {
    let dots = row_of(
        (0..3)
            .map(|_| {
                Element::from(
                    Container::new(txt_c("", 1.0, pal().txt3))
                        .width(Length::Fixed(9.0))
                        .height(Length::Fixed(9.0))
                        .style(|_t: &Theme| container::Style {
                            background: Some(pal().chip_bg.into()),
                            border: iced::border::rounded(999),
                            ..Default::default()
                        }),
                )
            })
            .collect(),
        6.0,
    );
    let chrome = Element::from(
        Container::new(row_of(
            order(
                app.rtl(),
                vec![
                    dots,
                    Element::from(
                        Container::new(row_of(
                            order(
                                app.rtl(),
                                vec![
                                    Element::from(
                                        Container::new(Element::from(
                                            canvas::Canvas::new(Glyph { kind: 10 })
                                                .width(Length::Fixed(12.0))
                                                .height(Length::Fixed(12.0)),
                                        ))
                                        .width(Length::Fixed(12.0))
                                        .height(Length::Fixed(12.0)),
                                    ),
                                    // The address is where a typed video starts, so the
                                    // chrome's bar is the field and not a label: the empty
                                    // state is a hint in it, which is the state a person
                                    // who clicked Video grabber to paste a link lands in.
                                    Element::from(
                                        text_input(
                                            &app.tr("vi.url_hint"),
                                            &if app.scene {
                                                "video-site.example/watch".to_string()
                                            } else {
                                                app.url.clone()
                                            },
                                        )
                                        .on_input(Msg::UrlChanged)
                                        // The caption names Analyze, so the field presses
                                        // it: a sentence that tells the reader to press
                                        // something must have the thing to press.
                                        .on_submit(Msg::Analyze)
                                        .padding([7, 15])
                                        .size(11.5)
                                        .width(Length::Fill)
                                        .style(
                                            |_t: &Theme, status| {
                                                let focused = matches!(
                                                    status,
                                                    text_input::Status::Focused { .. }
                                                );
                                                text_input::Style {
                                                    background: pal().chip_bg.into(),
                                                    border: iced::border::rounded(999)
                                                        .width(if focused { 1.0 } else { 0.0 }),
                                                    icon: pal().txt3,
                                                    placeholder: pal().txt3,
                                                    value: pal().txt2,
                                                    selection: pal().acc,
                                                }
                                            },
                                        ),
                                    ),
                                ],
                            ),
                            7.0,
                        ))
                        .width(Length::Fill)
                        .padding([7, 10])
                        .style(|_t: &Theme| container::Style {
                            background: Some(pal().chip_bg.into()),
                            border: iced::border::rounded(999),
                            ..Default::default()
                        }),
                    ),
                    Element::from(
                        Container::new(Element::from(
                            canvas::Canvas::new(Glyph { kind: 5 })
                                .width(Length::Fixed(14.0))
                                .height(Length::Fixed(14.0)),
                        ))
                        .width(Length::Fixed(26.0))
                        .height(Length::Fixed(26.0))
                        .align_x(Alignment::Center)
                        .align_y(Alignment::Center),
                    ),
                ],
            ),
            10.0,
        ))
        .width(Length::Fill)
        .padding([10, 14]),
    );

    // The chrome sits inside the card, so its edge is a rule and not a panel: a grey band
    // with rounded top corners is the second card this shell is supposed to have.
    let chrome_rule = Element::from(
        Container::new(txt_c("", 1.0, pal().txt3))
            .width(Length::Fill)
            .height(Length::Fixed(1.0))
            .style(|_t: &Theme| container::Style {
                background: Some(pal().line.into()),
                ..Default::default()
            }),
    );

    let player_body = col_of(
        vec![
            Element::from(
                Container::new(Element::from(
                    canvas::Canvas::new(Glyph { kind: 7 })
                        .width(Length::Fill)
                        .height(Length::Fill),
                ))
                .width(Length::Fill)
                .height(Length::Fill),
            ),
            Element::from(
                Container::new(stream_card(app))
                    .width(Length::Fill)
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center),
            ),
            // .vctrl: an 11x14 triangle, a 3px track at 25% white with a 58% white fill and
            // a 10px knob at its end, and the time at 10.5 mono. The bar was one flat
            // 0x334666 strip, which is neither the track nor the fill.
            Element::from(
                Container::new(row_of(
                    order(
                        app.rtl(),
                        vec![
                            Element::from(
                                Container::new(Element::from(
                                    canvas::Canvas::new(Glyph { kind: 11 })
                                        .width(Length::Fixed(14.0))
                                        .height(Length::Fixed(14.0)),
                                ))
                                .width(Length::Fixed(14.0))
                                .height(Length::Fixed(14.0)),
                            ),
                            Element::from(
                                Container::new(row_of(
                                    order(
                                        app.rtl(),
                                        vec![
                                            Element::from(
                                                Container::new(txt_c("", 1.0, pal().txt3))
                                                    .width(Length::FillPortion(58))
                                                    .height(Length::Fixed(3.0))
                                                    .style(|_t: &Theme| container::Style {
                                                        background: Some(
                                                            Color::from_rgba(1.0, 1.0, 1.0, 1.0)
                                                                .into(),
                                                        ),
                                                        border: iced::border::rounded(99),
                                                        ..Default::default()
                                                    }),
                                            ),
                                            Element::from(
                                                Container::new(txt_c("", 1.0, pal().txt3))
                                                    .width(Length::Fixed(10.0))
                                                    .height(Length::Fixed(10.0))
                                                    .style(|_t: &Theme| container::Style {
                                                        background: Some(
                                                            Color::from_rgba(1.0, 1.0, 1.0, 1.0)
                                                                .into(),
                                                        ),
                                                        border: iced::border::rounded(99),
                                                        ..Default::default()
                                                    }),
                                            ),
                                            Element::from(
                                                Container::new(txt_c("", 1.0, pal().txt3))
                                                    .width(Length::FillPortion(42))
                                                    .height(Length::Fixed(3.0))
                                                    .style(|_t: &Theme| container::Style {
                                                        background: Some(
                                                            Color::from_rgba(1.0, 1.0, 1.0, 0.25)
                                                                .into(),
                                                        ),
                                                        border: iced::border::rounded(99),
                                                        ..Default::default()
                                                    }),
                                            ),
                                        ],
                                    ),
                                    0.0,
                                ))
                                .width(Length::Fill)
                                .height(Length::Fixed(10.0))
                                .align_y(Alignment::Center),
                            ),
                            txt_c(
                                if app.scene {
                                    "04:12 / 7:30"
                                } else {
                                    "— / —"
                                },
                                10.5,
                                Color::from_rgba(1.0, 1.0, 1.0, 0.75),
                            ),
                        ],
                    ),
                    12.0,
                ))
                .width(Length::Fill)
                .padding([0, 18]),
            ),
        ],
        0.0,
    );

    let player = Element::from(
        Container::new(player_body)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding([14, 0])
            .style(|_t: &Theme| container::Style {
                background: Some(c(0x0E, 0x1C, 0x33).into()),
                ..Default::default()
            }),
    );

    let meta = Element::from(
        Container::new(col_of(
            vec![
                bold(
                    if app.scene {
                        "Lecture Series, Episode 12".to_string()
                    } else if app.video_title.is_empty() {
                        app.tr("vg.no_video")
                    } else {
                        app.video_title.clone()
                    },
                    12.5,
                    pal().txt,
                ),
                txt_c(
                    if app.video_formats.is_empty() && !app.scene {
                        app.tr("vg.empty_hint")
                    } else {
                        app.tr("t.the-stream-card-appears-on-the-video-open-it-for")
                    },
                    11.0,
                    pal().txt3,
                ),
            ],
            3.0,
        ))
        .width(Length::Fill)
        .padding([12, 16])
        .style(|_t: &Theme| container::Style {
            background: Some(pal().card.into()),
            ..Default::default()
        }),
    );

    let left =
        Element::from(
            Container::new(col_of(
                vec![
                    Element::from(Container::new(chrome).width(Length::Fill).style(
                        |_t: &Theme| container::Style {
                            background: Some(pal().card.into()),
                            ..Default::default()
                        },
                    )),
                    chrome_rule,
                    player,
                    meta,
                ],
                0.0,
            ))
            .width(Length::Fixed(670.0))
            .height(Length::Fill)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().card.into()),
                border: iced::border::rounded(16),
                shadow: iced::Shadow {
                    color: Color {
                        a: 0.22,
                        ..c(0x0F, 0x1B, 0x2E)
                    },
                    offset: iced::Vector::new(0.0, 10.0),
                    blur_radius: 30.0,
                },
                ..Default::default()
            }),
        );

    let panel_head = row_of(
        order(
            app.rtl(),
            vec![
                Element::from(
                    Container::new(Element::from(
                        canvas::Canvas::new(Glyph { kind: 5 })
                            .width(Length::Fixed(18.0))
                            .height(Length::Fixed(18.0)),
                    ))
                    .width(Length::Fixed(28.0))
                    .height(Length::Fixed(28.0))
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center),
                ),
                bold("AFRAIM72", 13.0, pal().title_ink),
                filler(),
                Element::from(
                    Container::new(txt_c("", 1.0, pal().txt3))
                        .width(Length::Fixed(34.0))
                        .height(Length::Fixed(18.0))
                        .style(|_t: &Theme| container::Style {
                            background: Some(pal().acc.into()),
                            border: iced::border::rounded(999),
                            ..Default::default()
                        }),
                ),
                Element::from(
                    button(txt_c("✕", 12.0, pal().txt3))
                        .padding([3, 6])
                        .on_press(Msg::CloseDialog)
                        .style(|_t: &Theme, _s| button::Style {
                            background: None,
                            text_color: pal().txt3,
                            ..Default::default()
                        }),
                ),
            ],
        ),
        8.0,
    );

    let panel_tabs = row_of(
        order(
            app.rtl(),
            vec![
                Element::from(
                    button(tab_pill(app.tr("t.video"), app.grab_tab == 0, 18.0))
                        .padding(0)
                        .on_press(Msg::GrabTab(0))
                        .style(|_t: &Theme, _s| button::Style::default()),
                ),
                Element::from(
                    button(tab_pill(app.tr("t.page-links"), app.grab_tab == 1, 18.0))
                        .padding(0)
                        .on_press(Msg::GrabTab(1))
                        .style(|_t: &Theme, _s| button::Style::default()),
                ),
                Element::from(
                    button(tab_pill(app.tr("t.downloads"), app.grab_tab == 2, 18.0))
                        .padding(0)
                        .on_press(Msg::GrabTab(2))
                        .style(|_t: &Theme, _s| button::Style::default()),
                ),
            ],
        ),
        2.0,
    );

    let body: Element<'static, Msg> = match app.grab_tab {
        1 => col_of(
            vec![
                input(app, "t.filter-links", "", Msg::UrlChanged),
                txt_c(app.tr("vg.links_empty"), 11.0, pal().txt3),
            ],
            8.0,
        ),
        2 => col_of(
            vec![
                txt_c(app.tr("vg.downloads_empty"), 11.0, pal().txt3),
                row_of(
                    order(
                        app.rtl(),
                        vec![
                            btn(app.tr("t.pause-all"), false, Msg::PauseAll),
                            btn(app.tr("t.resume-all"), false, Msg::ResumeAll),
                        ],
                    ),
                    8.0,
                ),
            ],
            8.0,
        ),
        _ => {
            let mut rows: Vec<Element<'static, Msg>> = vec![
                bold(
                    if app.scene {
                        "Lecture Series, Episode 12".to_string()
                    } else if app.video_title.is_empty() {
                        app.tr("vg.no_video")
                    } else {
                        app.video_title.clone()
                    },
                    13.5,
                    pal().txt,
                ),
                txt_c(
                    if !app.video_status.is_empty() {
                        app.video_status.clone()
                    } else if app.scene {
                        app.tr("t.real-formats-from-the-page-11-33")
                    } else {
                        app.tr("vg.formats_from_engine")
                    },
                    11.0,
                    pal().txt3,
                ),
            ];
            for i in 0..app.video_formats.len() {
                rows.push(fmt_card(app, i));
            }
            rows.push(txt_c(app.tr("vg.subtitles_none"), 11.0, pal().txt3));
            rows.push(row_of(
                order(
                    app.rtl(),
                    vec![
                        bold(app.tr("t.trim-clip"), 12.5, pal().txt),
                        filler(),
                        Element::from(
                            Container::new(input(
                                app,
                                "vi.trim_from_hint",
                                &app.trim_from,
                                Msg::TrimFromChanged,
                            ))
                            .width(Length::Fixed(84.0)),
                        ),
                        txt_c(if app.rtl() { "←" } else { "→" }, 12.0, pal().txt3),
                        Element::from(
                            Container::new(input(
                                app,
                                "vi.trim_to_hint",
                                &app.trim_to,
                                Msg::TrimToChanged,
                            ))
                            .width(Length::Fixed(84.0)),
                        ),
                    ],
                ),
                8.0,
            ));
            rows.push(filler());
            rows.push(btn(app.tr("t.download-video"), true, Msg::OpenVideoInfo));
            rows.push(btn(app.tr("t.add-to-queue"), false, Msg::CloseDialog));
            col_of(rows, 9.0)
        }
    };

    let right = Element::from(
        Container::new(col_of(
            vec![
                panel_head,
                panel_tabs,
                Element::from(
                    Container::new(body)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .padding([2, 0]),
                ),
            ],
            10.0,
        ))
        .width(Length::Fixed(352.0))
        .height(Length::Fill)
        .padding(14)
        .style(|_t: &Theme| container::Style {
            background: Some(pal().card.into()),
            border: iced::border::rounded(r_md()),
            shadow: iced::Shadow {
                color: Color {
                    a: 0.22,
                    ..c(0x0F, 0x1B, 0x2E)
                },
                offset: iced::Vector::new(0.0, 10.0),
                blur_radius: 30.0,
            },
            ..Default::default()
        }),
    );

    // .dialog.video is transparent and borderless: the two columns are the cards, and a card
    // around them paints a white frame the reference does not have.
    Element::from(
        Container::new(row_of(order(app.rtl(), vec![left, right]), 18.0))
            .width(Length::Fixed(1080.0))
            .height(Length::Fixed(660.0)),
    )
}

/// The clip length the engine would cut, from the two times the user typed. Nothing is
/// shown until both parse: a made-up length would be a number the engine never agreed to.
/// `MM:SS` or `HH:MM:SS` as seconds. The trim fields take either, and so does the length
/// beside them; one parser means the number shown and the number sent cannot disagree.
fn hms_secs(t: &str) -> Option<f64> {
    let mut total = 0i64;
    let mut parts = 0;
    for piece in t.trim().split(':') {
        let n: i64 = piece.trim().parse().ok()?;
        if n < 0 {
            return None;
        }
        total = total * 60 + n;
        parts += 1;
    }
    if (2..=3).contains(&parts) {
        Some(total as f64)
    } else {
        None
    }
}

fn trim_len(from: &str, to: &str) -> String {
    let secs = |t: &str| -> Option<i64> { hms_secs(t).map(|s| s as i64) };
    match (secs(from), secs(to)) {
        (Some(a), Some(b)) if b > a => format!(
            "{:02}:{:02}:{:02}",
            (b - a) / 3600,
            ((b - a) % 3600) / 60,
            (b - a) % 60
        ),
        _ => String::new(),
    }
}

fn video_info_dialog(app: &App) -> Element<'static, Msg> {
    // A label line, a checkbox row and the chip row sit at the reading edge. iced aligns text
    // and lays a plain row out from the physical left whatever the language, so Arabic would
    // leave them at the left; these three helpers move them to the right, the way pd_check
    // already does for the properties dialog.
    let al = if app.rtl() {
        Alignment::End
    } else {
        Alignment::Start
    };
    let fill = move |e: Element<'static, Msg>| -> Element<'static, Msg> {
        Element::from(Container::new(e).width(Length::Fill).align_x(al))
    };
    // The checkbox rows here are check_row, the shared helper above: the same box-at-the-
    // reading-edge row the add-url and torrent dialogs paint.
    let tile = Element::from(
        Container::new(Element::from(
            canvas::Canvas::new(Glyph { kind: 5 })
                .width(Length::Fixed(20.0))
                .height(Length::Fixed(20.0)),
        ))
        .width(Length::Fixed(40.0))
        .height(Length::Fixed(40.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(|_t: &Theme| container::Style {
            background: Some(c(0xE9, 0xF1, 0xFE).into()),
            border: iced::border::rounded(11),
            ..Default::default()
        }),
    );

    let header = row_of(
        order(
            app.rtl(),
            vec![
                tile,
                col_of(
                    vec![
                        bold(
                            if app.scene || !app.video_title.is_empty() {
                                app.video_title.clone()
                            } else {
                                app.tr("vi.title")
                            },
                            14.0,
                            pal().txt,
                        ),
                        txt_c(
                            app.tr("t.save-as-quality-destination-and-engine-details"),
                            11.0,
                            pal().txt3,
                        ),
                    ],
                    2.0,
                ),
                filler(),
                Element::from(
                    button(txt_c("✕", 13.0, pal().txt3))
                        .padding([4, 7])
                        .on_press(Msg::CloseDialog)
                        .style(|_t: &Theme, _s| button::Style {
                            background: None,
                            text_color: pal().txt3,
                            ..Default::default()
                        }),
                ),
            ],
        ),
        10.0,
    );

    let analyze = row_of(
        order(
            app.rtl(),
            vec![
                Element::from(
                    Container::new(input(app, "vi.url_hint", &app.url, Msg::UrlChanged))
                        .width(Length::Fill),
                ),
                btn(app.tr("t.analyze"), false, Msg::Analyze),
            ],
        ),
        8.0,
    );

    let status = Element::from(
        Container::new(row_of(
            order(
                app.rtl(),
                vec![
                    Element::from(
                        Container::new(Element::from(
                            canvas::Canvas::new(Glyph { kind: 6 })
                                .width(Length::Fixed(18.0))
                                .height(Length::Fixed(18.0)),
                        ))
                        .width(Length::Fixed(34.0))
                        .height(Length::Fixed(34.0))
                        .align_x(Alignment::Center)
                        .align_y(Alignment::Center)
                        .style(|_t: &Theme| container::Style {
                            background: Some(c(0xE9, 0xF1, 0xFE).into()),
                            border: iced::border::rounded(10),
                            ..Default::default()
                        }),
                    ),
                    col_of(
                        vec![
                            // The reference paints nothing here until an analysis answers:
                            // its markup leaves the title empty (index.html:1967), the only
                            // write is t.analyzing-page on the Analyze button, and its real
                            // bridge hides the whole card because no analysis ran
                            // (bridge-real.js:135). A "Video found" sentence here would be
                            // copy this product never says, in whichever language.
                            bold(app.tr("vi.status_empty"), 12.5, pal().txt),
                            txt_c(app.tr("vi.status_note"), 11.0, pal().txt3),
                        ],
                        2.0,
                    ),
                ],
            ),
            9.0,
        ))
        .width(Length::Fill)
        .padding(10)
        .style(|_t: &Theme| container::Style {
            background: Some(pal().chip_bg.into()),
            border: iced::border::rounded(r_md()),
            ..Default::default()
        }),
    );

    // The ladder's four steps are the reference's own catalogue strings, tick and dash
    // included (index.html:1969-1972: t.anonymous, t.tv-embedded, t.android-vr,
    // t.cookies-age-gate), so Arabic reads its own word for the anonymous client instead of
    // carrying the engine's id across.
    let client = |key: &str, ok: bool| -> Element<'static, Msg> {
        chip(app.tr(key), if ok { Some(pal().good) } else { None })
    };
    let ladder = col_of(
        vec![
            fill(micro(app.tr("t.attempt-ladder-player-clients"))),
            row_of(
                order(
                    app.rtl(),
                    if app.scene {
                        vec![
                            client("t.anonymous", true),
                            client("t.tv-embedded", true),
                            client("t.android-vr", false),
                            chip(app.tr("t.cookies-age-gate"), Some(pal().acc)),
                        ]
                    } else {
                        vec![chip(app.tr("vi.ladder_none"), None)]
                    },
                ),
                6.0,
            ),
            fill(txt_c(
                if app.scene {
                    app.tr("t.the-winning-context-cookies-travels-with-the-dow")
                } else {
                    app.tr("vi.ladder_note")
                },
                10.5,
                pal().txt3,
            )),
        ],
        7.0,
    );

    let url_field = col_of(
        vec![
            fill(row_of(
                order(
                    app.rtl(),
                    vec![
                        bold(app.tr("t.url"), 11.0, pal().txt2),
                        txt_c(app.tr("t.fixed-from-page"), 10.0, pal().txt3),
                    ],
                ),
                5.0,
            )),
            Element::from(
                Container::new(txt_c(ltr_run(&app.url), 11.5, pal().txt2))
                    .width(Length::Fill)
                    .padding([9, 11])
                    .style(|_t: &Theme| container::Style {
                        background: Some(pal().chip_bg.into()),
                        border: iced::border::rounded(R_SM),
                        ..Default::default()
                    }),
            ),
        ],
        6.0,
    );

    let category_row = row_of(
        order(
            app.rtl(),
            vec![
                Element::from(
                    Container::new(col_of(
                        vec![
                            txt_c(app.tr("t.category"), 11.0, pal().txt2),
                            // A select that moves: the value shown is the engine's own
                            // category name, and it is the one the download is sent with.
                            Element::from(
                                mouse_area(select_row(
                                    app,
                                    if app.video_category.trim().is_empty() {
                                        app.tr("category.builtin.video")
                                    } else {
                                        app.video_category.clone()
                                    },
                                ))
                                .on_press(Msg::CycleVideoCategory),
                            ),
                        ],
                        6.0,
                    ))
                    .width(Length::Fixed(170.0)),
                ),
                Element::from(
                    Container::new(col_of(
                        vec![
                            txt_c(app.tr("t.save-as-2"), 11.0, pal().txt2),
                            row_of(
                                order(
                                    app.rtl(),
                                    vec![
                                        Element::from(
                                            Container::new(input(
                                                app,
                                                "t.save-as-2",
                                                &app.save_as,
                                                Msg::SaveAsChanged,
                                            ))
                                            .width(Length::Fill),
                                        ),
                                        btn_off(app.tr("t.browse")),
                                    ],
                                ),
                                8.0,
                            ),
                        ],
                        6.0,
                    ))
                    .width(Length::Fill),
                ),
            ],
        ),
        10.0,
    );

    let remember = check_row(
        app,
        app.tr("t.remember-this-path-for-category-video"),
        app.remember,
        Some(Msg::ToggleRemember),
    );

    let description = col_of(
        vec![
            fill(txt_c(app.tr("t.description"), 11.0, pal().txt2)),
            Element::from(
                Container::new(input(
                    app,
                    "t.optional-note-shown-in-properties",
                    &app.note,
                    Msg::NoteChanged,
                ))
                .width(Length::Fill),
            ),
        ],
        6.0,
    );

    let trim = Element::from(
        Container::new(col_of(
            vec![
                check_row(app, app.tr("t.trim-clip"), app.trim, Some(Msg::ToggleTrim)),
                row_of(
                    order(
                        app.rtl(),
                        vec![
                            Element::from(
                                Container::new(input(
                                    app,
                                    "vi.trim_from_hint",
                                    &app.trim_from,
                                    Msg::TrimFromChanged,
                                ))
                                .width(Length::Fixed(96.0)),
                            ),
                            txt_c(if app.rtl() { "←" } else { "→" }, 12.0, pal().txt3),
                            Element::from(
                                Container::new(input(
                                    app,
                                    "vi.trim_to_hint",
                                    &app.trim_to,
                                    Msg::TrimToChanged,
                                ))
                                .width(Length::Fixed(96.0)),
                            ),
                            filler(),
                            txt_c(
                                {
                                    let l = trim_len(&app.trim_from, &app.trim_to);
                                    if l.is_empty() {
                                        l
                                    } else {
                                        format!("{l} {}", app.tr("vi.clip_suffix"))
                                    }
                                },
                                10.5,
                                pal().txt3,
                            ),
                        ],
                    ),
                    8.0,
                ),
                fill(txt_c(app.tr("vi.trim_hint"), 10.5, pal().txt3)),
            ],
            7.0,
        ))
        .width(Length::Fill)
        .padding(10)
        .style(|_t: &Theme| container::Style {
            background: Some(pal().chip_bg.into()),
            border: iced::border::rounded(r_md()),
            ..Default::default()
        }),
    );

    let formats = fill(row_of(
        order(
            app.rtl(),
            if app.scene {
                vec![
                    chip("MP4", None),
                    chip("1080p", Some(pal().acc)),
                    chip("128 MB", None),
                    chip(app.tr("t.resumable"), None),
                    chip("8 parts", None),
                ]
            } else {
                // Only what the probe reported for the picked format; nothing before it.
                match app.video_formats.get(app.video_picked) {
                    Some(f) => vec![chip(f.0.clone(), Some(pal().acc)), chip(f.1.clone(), None)],
                    None => Vec::new(),
                }
            },
        ),
        6.0,
    ));

    let body = col_of(
        vec![
            analyze,
            status,
            if app.scene {
                ladder
            } else {
                col_of(Vec::new(), 0.0)
            },
            url_field,
            category_row,
            remember,
            description,
            trim,
            formats,
        ],
        11.0,
    );

    let footer = row_of(
        order(
            app.rtl(),
            vec![
                txt_c(
                    app.tr("t.arabic-utf-8-filenames-supported-end-to-end"),
                    11.0,
                    pal().txt3,
                ),
                filler(),
                btn_off(app.tr("t.download-later")),
                btn_pri_icon(app.rtl(), 5, app.tr("t.start-download"), Msg::StartVideo),
                btn(app.tr("t.cancel"), false, Msg::CloseDialog),
            ],
        ),
        8.0,
    );

    Element::from(
        Container::new(col_of(
            vec![
                header, body,
                // The line that stood here said the engine has no folder picker and no
                // scheduling. Both were true when it was written and neither is now: the
                // folder box opens the in-app picker, and the engine answers schedulerGet
                // and schedulerSet. Narrowing the sentence would mean editing the packs,
                // so the line comes out and the key stays in them for the i18n side.
                footer,
            ],
            14.0,
        ))
        .width(Length::Fixed(680.0))
        .padding(18)
        .style(|_t: &Theme| container::Style {
            background: Some(pal().card.into()),
            border: iced::border::rounded(r_md()).width(1.0).color(pal().line),
            ..Default::default()
        }),
    )
}

/// The shared body of the two confirm dialogs: a tile, then a column of text, then
/// the footer buttons.
fn confirm_shell(
    app: &App,
    width: f32,
    glyph_kind: u8,
    tint: Color,
    text: Vec<Element<'static, Msg>>,
    buttons: Vec<Element<'static, Msg>>,
) -> Element<'static, Msg> {
    let tile = Element::from(
        Container::new(Element::from(
            canvas::Canvas::new(Glyph { kind: glyph_kind })
                .width(Length::Fixed(22.0))
                .height(Length::Fixed(22.0)),
        ))
        .width(Length::Fixed(46.0))
        .height(Length::Fixed(46.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(move |_t: &Theme| container::Style {
            background: Some(tint.into()),
            border: iced::border::rounded(13),
            ..Default::default()
        }),
    );
    let body = row_of(
        order(
            app.rtl(),
            vec![
                tile,
                Element::from(
                    Container::new(col_of(
                        text.into_iter()
                            .map(|e| {
                                Element::from(Container::new(e).width(Length::Fill).align_x(
                                    if app.rtl() {
                                        Alignment::End
                                    } else {
                                        Alignment::Start
                                    },
                                ))
                            })
                            .collect(),
                        8.0,
                    ))
                    .width(Length::Fill),
                ),
            ],
        ),
        14.0,
    );
    let mut foot = vec![filler()];
    foot.extend(buttons);
    Element::from(
        Container::new(col_of(
            vec![body, row_of(order(app.rtl(), foot), 8.0)],
            18.0,
        ))
        .width(Length::Fixed(width))
        .padding(20)
        .style(|_t: &Theme| container::Style {
            background: Some(pal().card.into()),
            border: iced::border::rounded(r_md()).width(1.0).color(pal().line),
            ..Default::default()
        }),
    )
}

struct BigRing {
    value: f32,
}

impl canvas::Program<Msg> for BigRing {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &iced::Renderer,
        _theme: &Theme,
        bounds: iced::Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let ctr = iced::Point::new(bounds.width / 2.0, bounds.height / 2.0);
        let r = bounds.width.min(bounds.height) / 2.0 - 6.0;
        frame.stroke(
            &canvas::Path::circle(ctr, r),
            canvas::Stroke::default()
                .with_width(11.0)
                .with_color(pal().track),
        );
        let steps = (self.value.clamp(0.0, 1.0) * 240.0).round() as i32;
        for i in 0..steps {
            let a = -std::f32::consts::FRAC_PI_2 + (i as f32 / 240.0) * std::f32::consts::TAU;
            let p = iced::Point::new(ctr.x + r * a.cos(), ctr.y + r * a.sin());
            frame.fill(&canvas::Path::circle(p, 5.5), pal().acc);
        }
        vec![frame.into_geometry()]
    }
}

fn pd_stat(app: &App, key: &str, value: String) -> Element<'static, Msg> {
    let al = if app.rtl() {
        Alignment::End
    } else {
        Alignment::Start
    };
    Element::from(
        Container::new(col_of(
            vec![
                Element::from(
                    Container::new(txt_c(app.tr(key), 10.5, pal().txt3))
                        .width(Length::Fill)
                        .align_x(al),
                ),
                Element::from(
                    Container::new(bold(ltr_run(&value), 13.5, pal().txt))
                        .width(Length::Fill)
                        .align_x(al),
                ),
            ],
            2.0,
        ))
        .width(Length::Fill),
    )
}

fn pd_check(app: &App, key: &str, on: bool) -> Element<'static, Msg> {
    // No on_toggle: the engine has no per-item completion policy to write to, so the
    // box is shown and inert, and the dialog says so once, under the tabs.
    let boxed = Element::from(checkbox(on).size(14));
    Element::from(
        Container::new(row_of(
            order(app.rtl(), vec![boxed, txt_c(app.tr(key), 11.5, pal().txt3)]),
            8.0,
        ))
        .width(Length::Fill)
        .align_x(if app.rtl() {
            Alignment::End
        } else {
            Alignment::Start
        }),
    )
}

/// A one-pixel rule. iced's containers take a border on all four sides or none, and the
/// reference's dialog head, table head and footer each carry a single line
/// (index.html:464 .dlg-foot, :724 .ct-head).
fn rule(color: Color) -> Element<'static, Msg> {
    Element::from(
        Container::new(text(" "))
            .width(Length::Fill)
            .height(Length::Fixed(1.0))
            .style(move |_t: &Theme| container::Style {
                background: Some(color.into()),
                ..Default::default()
            }),
    )
}

/// The page's monospace face. The page asks for "Cascadia Mono" first, and the face is
/// bundled with the Arabic and Hebrew ones (afraim72-fonts) so it is there on a machine that
/// has never had it. A run set in the body face is not a substitute: it is what the
/// interface looked like before this was bundled.
fn mono_face() -> iced::Font {
    iced::Font::with_name(afraim72_fonts::MONO_FAMILY)
}

/// A run in the page's monospace face: `.pdurl` (index.html:707) and `.ct-row .kb` (:728).
fn mono(s: String, size: f32, color: Color) -> Element<'static, Msg> {
    Element::from(
        text(s)
            .size(size)
            .font(mono_face())
            .color(color)
            .shaping(Shaping::Advanced),
    )
}

fn pd_dot(size: f32, color: Color) -> Element<'static, Msg> {
    Element::from(
        Container::new(text(" "))
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .style(move |_t: &Theme| container::Style {
                background: Some(color.into()),
                border: iced::border::rounded(99),
                ..Default::default()
            }),
    )
}

/// What one connection is doing, from its own fraction: the state word and the colour the
/// reference gives it (index.html:3296 connState, :730 .ct-row.done).
#[derive(Clone, Copy, PartialEq, Debug)]
enum Conn {
    Done,
    Active,
    Waiting,
}

/// One row per segment the engine reports, in its own order: the number, the bytes that
/// segment has received, and the state word the reference prints for that fraction.
fn conn_rows(tr: &dyn Fn(&str) -> String, item: &Item) -> Vec<(String, String, String, Conn)> {
    item.seg_bytes
        .iter()
        .enumerate()
        .map(|(i, (received, span))| {
            let frac = if *span > 0 {
                *received as f32 / *span as f32
            } else {
                0.0
            };
            let (info, state) = if frac >= 1.0 {
                (tr("t.status-completed"), Conn::Done)
            } else if frac > 0.0 {
                (tr("t.status-receiving-data"), Conn::Active)
            } else {
                (tr("t.status-send-get"), Conn::Waiting)
            };
            ((i + 1).to_string(), human_bytes(*received), info, state)
        })
        .collect()
}

/// `.pdline` (index.html:711): a 16px --track pill, the accent fill under it, and the page's
/// eight white separators laid over both at 55% opacity.
struct PdLine {
    value: f32,
}

impl canvas::Program<Msg> for PdLine {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &iced::Renderer,
        _theme: &Theme,
        bounds: iced::Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;
        let pill = |x: f32, width: f32| {
            canvas::Path::rounded_rectangle(
                iced::Point::new(x, 0.0),
                iced::Size::new(width, h),
                iced::border::radius(99.0),
            )
        };
        frame.fill(&pill(0.0, w), pal().track);
        let v = self.value.clamp(0.0, 1.0);
        if v > 0.0 {
            frame.fill(&pill(0.0, (w * v).max(h)), pal().acc);
        }
        for k in 1..8 {
            let x = w * k as f32 / 8.0;
            frame.fill_rectangle(
                iced::Point::new(x - 1.0, 0.0),
                iced::Size::new(2.0, h),
                Color::from_rgba(1.0, 1.0, 1.0, 0.55),
            );
        }
        vec![frame.into_geometry()]
    }
}

/// `.startbar` (index.html:714): one cell per connection, the finished ones in the accent,
/// the one inside the download in the light half of the page's hatch pair, the rest on
/// --track. 3px apart, 16px tall, 2px of margin above and 10 below.
fn start_bar(segs: &[(i64, i64)], rtl: bool) -> Element<'static, Msg> {
    let mut cells: Vec<Element<'static, Msg>> = Vec::with_capacity(segs.len());
    for (received, span) in segs {
        let frac = if *span > 0 {
            *received as f32 / *span as f32
        } else {
            0.0
        };
        let color = if frac >= 1.0 {
            pal().acc
        } else if frac > 0.0 {
            c(0xA9, 0xCB, 0xF4)
        } else {
            pal().track
        };
        cells.push(Element::from(
            Container::new(text(" "))
                .width(Length::Fill)
                .height(Length::Fixed(16.0))
                .style(move |_t: &Theme| container::Style {
                    background: Some(color.into()),
                    border: iced::border::rounded(4),
                    ..Default::default()
                }),
        ));
    }
    Element::from(
        Container::new(row_of(order(rtl, cells), 3.0))
            .width(Length::Fill)
            .padding(iced::Padding {
                top: 2.0,
                right: 0.0,
                bottom: 10.0,
                left: 0.0,
            }),
    )
}

/// `.pdmeta` (index.html:704): the URL and status rows in one recessed card, their labels in
/// a 64px column, upper-cased and tracked, the URL in the monospace accent and the status as
/// the pulsing dot plus its word.
fn pd_meta(app: &App, item: &Item) -> Element<'static, Msg> {
    let label = |k: &str| -> Element<'static, Msg> { fixed(micro(app.tr(k)), 64.0) };
    let url = mono(
        ltr_run(if item.url.is_empty() {
            &item.host
        } else {
            &item.url
        }),
        11.5,
        pal().acc,
    );
    let status = row_of(
        order(
            app.rtl(),
            vec![
                pd_dot(7.0, pal().acc),
                bold(app.tr("t.status-receiving-data"), 12.5, pal().acc_ink),
            ],
        ),
        8.0,
    );
    let rows = vec![
        row_of(
            order(
                app.rtl(),
                vec![
                    label("t.url"),
                    Element::from(Container::new(url).width(Length::Fill)),
                ],
            ),
            12.0,
        ),
        row_of(order(app.rtl(), vec![label("t.status"), status]), 12.0),
    ];
    Element::from(
        Container::new(col_of(rows, 7.0))
            .width(Length::Fill)
            .padding([11, 13])
            .style(|_t: &Theme| container::Style {
                background: Some(pal().surface3.into()),
                border: iced::border::rounded(r_md()).width(1.0).color(pal().line),
                ..Default::default()
            }),
    )
}

/// The details block the progress dialog's Hide details button folds away
/// (index.html:2045 #pdMore): the connections card and the speed card, in that order.
fn pd_details(app: &App, item: &Item) -> Element<'static, Msg> {
    if !app.pd_more {
        return Element::from(Container::new(text(" ")).height(Length::Fixed(0.0)));
    }
    let rows = conn_rows(&|k| app.tr(k), item);
    let mut table: Vec<Element<'static, Msg>> = vec![
        Element::from(
            Container::new(row_of(
                order(
                    app.rtl(),
                    vec![
                        fixed(bold(app.tr("t.n"), 10.5, pal().txt3), 44.0),
                        Element::from(
                            Container::new(bold(app.tr("t.downloaded"), 10.5, pal().txt3))
                                .width(Length::Fill),
                        ),
                        fixed(bold(app.tr("t.info"), 10.5, pal().txt3), 150.0),
                    ],
                ),
                10.0,
            ))
            .width(Length::Fill)
            .height(Length::Fixed(32.0))
            .padding([0, 12])
            .align_y(Alignment::Center)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().surface3.into()),
                ..Default::default()
            }),
        ),
        rule(pal().line),
    ];
    if rows.is_empty() {
        table.push(Element::from(
            Container::new(txt_c(
                app.tr("t.no-connections-reported-by-the-engine-yet"),
                11.5,
                pal().txt3,
            ))
            .padding([10, 12]),
        ));
    } else {
        let total = rows.len();
        for (i, (num, got, info, state)) in rows.into_iter().enumerate() {
            let ink = match state {
                Conn::Done => pal().good_ink,
                Conn::Active | Conn::Waiting => pal().txt2,
            };
            let mini = match state {
                Conn::Done => pal().good,
                Conn::Active => pal().acc,
                Conn::Waiting => pal().txt3,
            };
            table.push(Element::from(
                Container::new(row_of(
                    order(
                        app.rtl(),
                        vec![
                            fixed(bold(num, 11.0, pal().txt3), 44.0),
                            fixed(mono(ltr_run(&got), 11.5, ink), 150.0),
                            Element::from(
                                Container::new(row_of(
                                    order(
                                        app.rtl(),
                                        vec![pd_dot(6.0, mini), txt_c(info, 11.5, ink)],
                                    ),
                                    7.0,
                                ))
                                .width(Length::Fill),
                            ),
                        ],
                    ),
                    10.0,
                ))
                .width(Length::Fill)
                .height(Length::Fixed(31.0))
                .padding([0, 12])
                .align_y(Alignment::Center),
            ));
            if i + 1 < total {
                table.push(rule(pal().line));
            }
        }
    }
    // The count is a counted string, not a sentence with a number glued on: tr_n picks the
    // language's own form for this count from `torrent.connections.<category>` and fills
    // {0} with it. Arabic's one and two carry the number inside the word and have no {0} at
    // all, so nothing here may prepend the count, and the size is {1} because tr_n leaves it
    // alone - reordering the slots to match how the sentence reads would break the call.
    let count = if item.seg_bytes.is_empty() {
        String::new()
    } else {
        app.tr_n("torrent.connections", item.seg_bytes.len() as u64)
            .replace("{1}", &human_bytes(item.size))
    };
    let conn_card = panel_card(col_of(
        vec![
            row_of(
                order(
                    app.rtl(),
                    vec![
                        micro(app.tr("t.start-positions-download-progress-by-connections")),
                        filler(),
                        micro(count),
                    ],
                ),
                8.0,
            ),
            start_bar(&item.seg_bytes, app.rtl()),
            Element::from(
                Container::new(col_of(table, 0.0))
                    .width(Length::Fill)
                    .style(|_t: &Theme| container::Style {
                        background: Some(pal().card.into()),
                        border: iced::border::rounded(10).width(1.0).color(pal().line),
                        ..Default::default()
                    }),
            ),
        ],
        0.0,
    ));
    let speed_card = panel_card(col_of(
        vec![
            row_of(
                order(
                    app.rtl(),
                    vec![
                        micro(app.tr("t.speed-last-60-s")),
                        filler(),
                        bold(fmt_speed(item.speed_bps), 12.0, pal().acc_ink),
                    ],
                ),
                8.0,
            ),
            Element::from(
                canvas::Canvas::new(Spark {
                    samples: app.spd_hist.clone(),
                })
                .width(Length::Fill)
                .height(Length::Fixed(70.0)),
            ),
        ],
        6.0,
    ));
    Element::from(
        Container::new(col_of(vec![conn_card, speed_card], 10.0))
            .width(Length::Fill)
            .padding(iced::Padding {
                top: 12.0,
                right: 0.0,
                bottom: 0.0,
                left: 0.0,
            }),
    )
}

/// `.canvas-card` (index.html:549): the recessed panel the details block's two cards sit in.
fn panel_card(inner: Element<'static, Msg>) -> Element<'static, Msg> {
    Element::from(
        Container::new(inner)
            .width(Length::Fill)
            .padding([10, 12])
            .style(|_t: &Theme| container::Style {
                background: Some(pal().surface3.into()),
                border: iced::border::rounded(r_md()).width(1.0).color(pal().line),
                ..Default::default()
            }),
    )
}

fn progress_dialog(app: &App) -> Element<'static, Msg> {
    let item = app
        .pd_item
        .as_ref()
        .and_then(|id| app.items.iter().find(|i| &i.id == id));
    let Some(item) = item else {
        return confirm_shell(
            app,
            480.0,
            13,
            c(0xE9, 0xF1, 0xFE),
            vec![txt_c(app.tr("pd.none"), 12.5, pal().txt2)],
            vec![btn(app.tr("t.close"), true, Msg::CloseDialog)],
        );
    };
    let ext = item
        .name
        .rsplit_once('.')
        .map(|(_, e)| e.to_uppercase())
        .unwrap_or_default();
    // .fbadge (index.html:437) in the dialog head (:320): a blue gradient tile with the
    // ink set to #0B1220, so the extension reads dark on the accent, not white.
    let badge_bg = iced::gradient::Linear::new(150.0_f32.to_radians())
        .add_stop(0.0, c(0x4D, 0x9B, 0xF0))
        .add_stop(1.0, c(0x12, 0x59, 0xBE));
    let badge = Element::from(
        Container::new(bold(ext, 9.0, c(0x0B, 0x12, 0x20)))
            .width(Length::Fixed(40.0))
            .height(Length::Fixed(40.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(move |_t: &Theme| container::Style {
                background: Some(badge_bg.into()),
                border: iced::border::rounded(11),
                ..Default::default()
            }),
    );
    let header = row_of(
        order(
            app.rtl(),
            vec![
                badge,
                col_of(
                    vec![
                        bold(ltr_run(&item.name), 14.0, pal().txt),
                        txt_c(ltr_run(&item.host), 11.0, pal().txt3),
                    ],
                    2.0,
                ),
                filler(),
                // The head's chip is the state's own word ("Downloading"), while the Status
                // row below says "Receiving data...". Two strings for two jobs.
                chip(state_label(|k| app.tr(k), &item.state), None),
                // #pdMin (index.html:2011): the reference's own minimize, ahead of the close.
                // Minimizing closes the dialog and the download keeps running in the list,
                // which is what the button's title says it does, so it is backed rather than
                // shipped inert.
                Element::from(
                    button(txt_c("–", 13.0, pal().txt3))
                        .padding([4, 7])
                        .on_press(Msg::CloseDialog)
                        .style(|_t: &Theme, _s| button::Style {
                            background: None,
                            text_color: pal().txt3,
                            ..Default::default()
                        }),
                ),
                Element::from(
                    button(txt_c("✕", 13.0, pal().txt3))
                        .padding([4, 7])
                        .on_press(Msg::CloseDialog)
                        .style(|_t: &Theme, _s| button::Style {
                            background: None,
                            text_color: pal().txt3,
                            ..Default::default()
                        }),
                ),
            ],
        ),
        10.0,
    );
    let tabs =
        Element::from(
            Container::new(row_of(
                order(
                    app.rtl(),
                    [("t.status", 0u8), ("t.speed-limit", 1), ("t.when-done", 2)]
                        .iter()
                        .map(|(k, i)| {
                            let on = app.pd_tab == *i;
                            Element::from(
                                button(
                                    Container::new(txt_c(
                                        app.tr(k),
                                        12.5,
                                        if on { pal().txt } else { pal().txt2 },
                                    ))
                                    .width(Length::Fill)
                                    .align_x(Alignment::Center),
                                )
                                .width(Length::Fill)
                                .padding([8, 10])
                                .on_press(Msg::PdTab(*i))
                                .style(move |_t: &Theme, _s| button::Style {
                                    background: Some(
                                        if on { pal().card } else { pal().pills_bg }.into(),
                                    ),
                                    border: iced::border::rounded(9),
                                    text_color: pal().txt,
                                    ..Default::default()
                                }),
                            )
                        })
                        .collect(),
                ),
                4.0,
            ))
            .width(Length::Fill)
            .padding(4)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().pills_bg.into()),
                border: iced::border::rounded(r_md()),
                ..Default::default()
            }),
        );
    let dash = "—".to_string();
    let done = if item.size > 0 {
        human_bytes((item.size as f64 * item.progress as f64) as i64)
    } else {
        dash.clone()
    };
    let body: Element<'static, Msg> = match app.pd_tab {
        1 => {
            let capped = item.limit_bps > 0;
            let shown = if capped {
                (item.limit_bps / 1_048_576).max(1) as u32
            } else {
                app.pd_limit_mb
            };
            col_of(
                vec![
                    Element::from(
                        Container::new(row_of(
                            order(
                                app.rtl(),
                                vec![
                                    Element::from(
                                        checkbox(capped).size(14).on_toggle(Msg::PdLimitOn),
                                    ),
                                    bold(
                                        app.tr("t.enable-speed-limit-for-this-download"),
                                        11.5,
                                        pal().txt,
                                    ),
                                ],
                            ),
                            8.0,
                        ))
                        .width(Length::Fill)
                        .align_x(if app.rtl() {
                            Alignment::End
                        } else {
                            Alignment::Start
                        }),
                    ),
                    row_of(
                        order(
                            app.rtl(),
                            vec![
                                Element::from(
                                    canvas::Canvas::new(LimitSlider {
                                        value: shown,
                                        rtl: app.rtl(),
                                        live: capped,
                                        key: "",
                                    })
                                    .width(Length::Fill)
                                    .height(Length::Fixed(22.0)),
                                ),
                                bold(
                                    ltr_run(&format!("{shown} MB/s")),
                                    12.0,
                                    if capped { pal().txt } else { pal().txt3 },
                                ),
                            ],
                        ),
                        12.0,
                    ),
                    txt_c(
                        app.tr("t.opt-in-only-afraim72-never-throttles-silently-di"),
                        10.5,
                        pal().txt3,
                    ),
                ],
                10.0,
            )
        }
        2 => col_of(
            vec![
                pd_check(app, "t.verify-sha-256-after-assembly", false),
                pd_check(app, "t.scan-with-antivirus", false),
                pd_check(app, "t.mark-file-with-zone-identifier-motw", false),
                pd_check(app, "t.open-file-when-done", false),
                pd_check(app, "t.open-folder-when-done", false),
                txt_c(app.tr("pd.done_note"), 10.5, pal().txt3),
            ],
            10.0,
        ),
        _ => {
            let ring = Element::from(iced::widget::stack(vec![
                Element::from(
                    canvas::Canvas::new(BigRing {
                        value: item.progress,
                    })
                    .width(Length::Fixed(138.0))
                    .height(Length::Fixed(138.0)),
                ),
                Element::from(
                    Container::new(bold(
                        format!("{:.0}%", item.progress * 100.0),
                        22.0,
                        pal().txt,
                    ))
                    .width(Length::Fixed(138.0))
                    .height(Length::Fixed(138.0))
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center),
                ),
            ]));
            let rate = if item.speed_bps > 0 {
                format!("{}/s", human_bytes(item.speed_bps as i64))
            } else {
                dash.clone()
            };
            let stats = col_of(
                vec![
                    row_of(
                        order(
                            app.rtl(),
                            vec![
                                pd_stat(
                                    app,
                                    "t.file-size",
                                    if item.size > 0 {
                                        human_bytes(item.size)
                                    } else {
                                        dash.clone()
                                    },
                                ),
                                pd_stat(app, "t.downloaded", done),
                            ],
                        ),
                        18.0,
                    ),
                    row_of(
                        order(
                            app.rtl(),
                            vec![
                                pd_stat(app, "t.transfer-rate", rate),
                                pd_stat(app, "t.time-left", dash.clone()),
                            ],
                        ),
                        18.0,
                    ),
                    row_of(
                        order(
                            app.rtl(),
                            vec![
                                pd_stat(
                                    app,
                                    "t.resume-capability",
                                    app.tr(if item.resumable { "pd.yes" } else { "pd.no" }),
                                ),
                                pd_stat(app, "t.connections", item.parts.to_string()),
                            ],
                        ),
                        18.0,
                    ),
                ],
                13.0,
            );
            col_of(
                vec![
                    pd_meta(app, item),
                    Element::from(
                        Container::new(row_of(
                            order(
                                app.rtl(),
                                vec![
                                    ring,
                                    Element::from(Container::new(stats).width(Length::Fill)),
                                ],
                            ),
                            22.0,
                        ))
                        .width(Length::Fill)
                        .padding([4, 2]),
                    ),
                    Element::from(
                        canvas::Canvas::new(PdLine {
                            value: item.progress,
                        })
                        .width(Length::Fill)
                        .height(Length::Fixed(16.0)),
                    ),
                    pd_details(app, item),
                ],
                12.0,
            )
        }
    };
    let paused = item.state == "Paused";
    let footer = row_of(
        order(
            app.rtl(),
            vec![
                // The reference puts Hide details on the footer's leading edge
                // (index.html:2087) and its label flips between hide and show.
                btn(
                    app.tr(if app.pd_more {
                        "t.hide-details"
                    } else {
                        "t.show-details"
                    }),
                    false,
                    Msg::PdMore(!app.pd_more),
                ),
                filler(),
                btn(
                    app.tr(if paused { "t.resume" } else { "t.pause" }),
                    true,
                    Msg::TogglePause(item.id.clone(), !paused),
                ),
                btn(app.tr("t.cancel"), false, Msg::CloseDialog),
            ],
        ),
        8.0,
    );
    // The reference's box model (:524 .dialog.pd, :.dlg-head, .dlg-body, :464 .dlg-foot):
    // the card itself has no padding, each band carries its own, and a hairline separates
    // head from body and body from foot.
    let band = |inner: Element<'static, Msg>, pad: [f32; 4]| -> Element<'static, Msg> {
        Element::from(
            Container::new(inner)
                .width(Length::Fill)
                .padding(iced::Padding {
                    top: pad[0],
                    right: pad[1],
                    bottom: pad[2],
                    left: pad[3],
                }),
        )
    };
    Element::from(
        Container::new(col_of(
            vec![
                band(header, [15.0, 18.0, 13.0, 18.0]),
                rule(pal().line),
                band(col_of(vec![tabs, body], 12.0), [16.0, 18.0, 16.0, 18.0]),
                rule(pal().line),
                band(footer, [13.0, 18.0, 13.0, 18.0]),
            ],
            0.0,
        ))
        .width(Length::Fixed(640.0))
        .padding(0)
        .style(|_t: &Theme| container::Style {
            background: Some(pal().card.into()),
            border: iced::border::rounded(16).width(1.0).color(pal().line),
            ..Default::default()
        }),
    )
}

fn alert_at(app: &App, i: usize) -> String {
    app.alert.get(i).cloned().unwrap_or_else(|| "—".to_string())
}

/// The engine's disk guard refused a start. `afraim72-core`'s `disk_guard::check_room` answers
/// `disk guard: {need} needed (download {n} + floor {f}) but only {free} bytes free on {path}`,
/// and every figure the chooser prints comes out of that sentence: nothing here guesses a size
/// or a folder. A message that does not parse raises nothing, because a dialog with a made-up
/// number is worse than the notice that says what happened.
fn no_space_from_guard(app: &mut App, message: &str, name: &str) -> bool {
    let Some(rest) = message.strip_prefix("disk guard: ") else {
        return false;
    };
    let Some((head, tail)) = rest.split_once(" but only ") else {
        return false;
    };
    let need = head.split_whitespace().next().unwrap_or("").to_string();
    let Some((free, path)) = tail.split_once(" bytes free on ") else {
        return false;
    };
    let (Ok(need), Ok(free)) = (need.parse::<u64>(), free.parse::<u64>()) else {
        return false;
    };
    app.alert = vec![
        name.to_string(),
        human_bytes(need as i64),
        human_bytes(free as i64),
        path.to_string(),
    ];
    app.dialog = Some(Dialog::NoSpace);
    true
}

fn no_space_dialog(app: &App) -> Element<'static, Msg> {
    let sentence = tf(
        app,
        "nd.sentence",
        &[
            ("name", &ltr_run(&alert_at(app, 0))),
            ("need", &ltr_run(&alert_at(app, 1))),
            ("folder", &ltr_run(&alert_at(app, 3))),
            ("free", &ltr_run(&alert_at(app, 2))),
        ],
    );
    confirm_shell(
        app,
        480.0,
        12,
        c(0xFF, 0xF3, 0xDC),
        vec![
            bold(app.tr("t.not-enough-disk-space"), 15.5, pal().txt),
            txt_c(sentence, 12.5, pal().txt2),
            txt_c(
                app.tr("t.checked-before-start-choose-another-folder-or-fr"),
                10.5,
                pal().txt3,
            ),
        ],
        vec![
            // The folder picker writes `downloads_dir`, which is where the refused start was
            // pointed; the dialog closes with it.
            btn(app.tr("t.choose-folder"), true, Msg::PickOpen(4)),
            // No engine surface opens Windows Disk Cleanup - nothing in afraim72-core launches
            // it and no RPC reports it - so the control is painted grey rather than pretending.
            btn_off(app.tr("t.disk-cleanup")),
            btn(app.tr("t.cancel"), false, Msg::CloseDialog),
        ],
    )
}

/// The About dialog — index.html:2053-2145, `.dialog.about` at 440px wide.
///
/// Two things are deliberately not the reference's. The hero's version is the program's own
/// (`Source::version`, which the engine answers with `env!("CARGO_PKG_VERSION")`), and the
/// three tool chips carry a dash instead of the reference's "Bridge 2.4.1", "yt-dlp
/// 2026.10.30" and "FFmpeg 7.1": no RPC reports a tool version, so those three numbers would
/// be invented, and the reference's FFmpeg 7.1 already contradicts the 9.1 this build
/// installs. The sentence under the chips says so in the catalogue's own words.
fn about_dialog(app: &App) -> Element<'static, Msg> {
    let centered = |e: Element<'static, Msg>| -> Element<'static, Msg> {
        Element::from(Container::new(e).width(Length::Fill).center_x(Length::Fill))
    };
    let hero = col_dir(
        app,
        vec![
            // `.about-hero .mark` is 72px (index.html:588). The logo is the same canvas the
            // title bar draws at 26, so the two can never drift apart.
            centered(brand_mark_sized(72.0, 15.0)),
            centered(bold("AFRAIM72", 19.0, pal().txt)),
            centered(txt_c(app.tr("t.download-manager"), 9.5, pal().txt3)),
            centered(txt_c(
                tf(app, "t.version-3", &[("{0}", &app.src.version())]),
                12.0,
                pal().txt2,
            )),
            centered(txt_c(app.tr("t.coded-by-afraim72"), 10.5, pal().txt3)),
        ],
        6.0,
    );
    let chip = |label: String| -> Element<'static, Msg> {
        Element::from(
            Container::new(txt_c(label, 10.5, pal().txt2))
                .padding([3, 10])
                .style(|_t: &Theme| container::Style {
                    background: Some(pal().chip_bg.into()),
                    border: iced::border::rounded(999).width(1.0).color(pal().line),
                    ..Default::default()
                }),
        )
    };
    let chips = row_of(
        order(
            app.rtl(),
            vec![
                chip(format!("{} —", app.tr("t.yt-dlp"))),
                chip(format!("{} —", app.tr("t.ffmpeg"))),
                chip(app.tr("t.afraim72-bt-engine")),
            ],
        ),
        6.0,
    );
    // One update row per tool, with the reference's own button. Check for updates is wired to
    // the engine's update check, so the button is live and not a placeholder. The mark is an
    // element rather than a kind because the app's own row carries the logo (index.html:2155),
    // which is not in the glyph set.
    let mark = |kind: u8| -> Element<'static, Msg> {
        Element::from(
            canvas::Canvas::new(Glyph { kind })
                .width(Length::Fixed(14.0))
                .height(Length::Fixed(14.0)),
        )
    };
    let upd_row = |name: String, icon: Element<'static, Msg>| -> Element<'static, Msg> {
        row_of(
            order(
                app.rtl(),
                vec![
                    fixed(
                        Element::from(
                            Container::new(icon)
                                .width(Length::Fixed(26.0))
                                .height(Length::Fixed(26.0))
                                .align_x(Alignment::Center)
                                .align_y(Alignment::Center)
                                .style(|_t: &Theme| container::Style {
                                    background: Some(c(0xE9, 0xF1, 0xFE).into()),
                                    border: iced::border::rounded(8),
                                    ..Default::default()
                                }),
                        ),
                        26.0,
                    ),
                    wide(col_of(
                        vec![bold(name, 12.0, pal().txt), txt_c("—", 10.5, pal().txt3)],
                        2.0,
                    )),
                    btn(app.tr("t.check-for-updates"), false, Msg::CheckUpdates),
                ],
            ),
            8.0,
        )
    };
    let link = |label: String, url: &str| -> Element<'static, Msg> {
        btn(label, false, Msg::OpenUrl(url.to_string()))
    };
    let micro = |key: &str| -> Element<'static, Msg> { txt_c(app.tr(key), 10.0, pal().txt3) };
    let updates = col_dir(
        app,
        vec![
            micro("t.updates-checked-live-against-github-releases"),
            upd_row(app.tr("t.afraim72"), brand_mark_sized(14.0, 15.0)),
            upd_row(app.tr("t.video-downloader-yt-dlp"), mark(16)),
            upd_row(app.tr("t.ffmpeg"), mark(17)),
            txt_c(
                app.tr("t.live-github-releases-checks-results-are-never-ca"),
                10.0,
                pal().txt3,
            ),
        ],
        8.0,
    );
    let links = row_of(
        order(
            app.rtl(),
            vec![
                link(app.tr("t.youtube"), "https://www.youtube.com/@afraim72"),
                link(app.tr("t.facebook"), "https://www.facebook.com/afraim72"),
                link(app.tr("t.official-download-page"), DOCS_URL),
            ],
        ),
        8.0,
    );
    let warn = row_of(
        order(
            app.rtl(),
            vec![txt_c(
                app.tr("t.download-afraim72-only-from-its-official-page"),
                10.5,
                pal().txt2,
            )],
        ),
        0.0,
    );
    let support = col_dir(
        app,
        vec![
            micro("t.support-the-development"),
            txt_c(
                app.tr("t.like-afraim72-you-can-support-its-development"),
                11.0,
                pal().txt2,
            ),
            row_of(
                order(
                    app.rtl(),
                    vec![
                        btn(
                            app.tr("t.support-with-instapay"),
                            true,
                            Msg::OpenUrl("https://ipn.eg/S/afraim70/instapay/2v4YXN".to_string()),
                        ),
                        txt_c(
                            plain(&app.tr("t.instapay-afraim70-instapay-ipn-eg-s-afraim70")),
                            10.5,
                            pal().txt3,
                        ),
                    ],
                ),
                8.0,
            ),
        ],
        6.0,
    );
    // The reference's feedback box posts to a service the engine does not have. It is shown
    // with its own sentence rather than hidden, and both of its buttons are inert.
    let feedback = col_dir(
        app,
        vec![
            micro("t.feedback"),
            btn_off(app.tr("t.attach-log")),
            btn_off(app.tr("t.send-feedback")),
            txt_c(app.tr("t.eng-err-feedback"), 10.0, pal().txt3),
        ],
        6.0,
    );
    // `.dlg-head` (index.html:456-462): a centered title with the close X on the trailing
    // edge, over a rule, above the body. The About card is the reference's widest help
    // screen and it was the one with no head at all.
    let head = Element::from(
        Container::new(row_of(
            order(
                app.rtl(),
                vec![
                    wide(centered(bold(app.tr("t.about"), 14.0, pal().txt))),
                    dlg_x(),
                ],
            ),
            12.0,
        ))
        .width(Length::Fill)
        .padding([15, 18]),
    );
    Element::from(
        Container::new(col_dir(
            app,
            vec![
                head,
                hline(),
                Element::from(
                    Container::new(col_dir(
                        app,
                        vec![
                            hero,
                            txt_c(app.tr("about.engine_version"), 10.0, pal().txt3),
                            chips,
                            txt_c(app.tr("set.ffmpeg-gap"), 10.0, pal().txt3),
                            hline(),
                            updates,
                            hline(),
                            links,
                            warn,
                            hline(),
                            support,
                            hline(),
                            feedback,
                            centered(txt_c(
                                app.tr("t.2026-afraim72-all-rights-reserved"),
                                10.0,
                                pal().txt3,
                            )),
                        ],
                        12.0,
                    ))
                    .width(Length::Fill)
                    .padding(18),
                ),
            ],
            0.0,
        ))
        .width(Length::Fixed(440.0))
        .style(|_t: &Theme| container::Style {
            background: Some(pal().card.into()),
            border: iced::border::rounded(r_md()).width(1.0).color(pal().line),
            shadow: card_shadow(),
            ..Default::default()
        }),
    )
}

/// The remove dialog — index.html:2142-2158, `.dialog.delete` at 520px. Three scopes, as the
/// reference draws them, but only two of them can be honoured: the engine's remove takes the
/// entry and, with withFiles, the files too, so "files deleted, entry stays Missing" has no
/// call behind it. It is shown disabled with the catalogue's own sentence rather than hidden.
fn delete_dialog(app: &App) -> Element<'static, Msg> {
    let name = app
        .del_id
        .as_ref()
        .and_then(|id| app.items.iter().find(|i| &i.id == id))
        .map(|i| i.name.clone())
        .unwrap_or_default();
    // A disabled option carries the engine's reason inside its own card, as part of the
    // option's subtitle, so the group still reads as three scopes instead of two scopes, a
    // paragraph and a third.
    let opt = |n: u8,
               title: &str,
               sub: &str,
               reason: Option<&str>,
               live: bool|
     -> Element<'static, Msg> {
        let on = app.del_scope == n;
        let mut lines = vec![
            bold(
                app.tr(title),
                12.5,
                if live { pal().txt } else { pal().txt3 },
            ),
            txt_c(app.tr(sub), 11.0, pal().txt3),
        ];
        if let Some(r) = reason {
            lines.push(txt_c(app.tr(r), 10.0, pal().txt3));
        }
        let body = col_of(lines, 2.0);
        let row = row_of(
            order(
                app.rtl(),
                vec![
                    Element::from(
                        Container::new(text(" "))
                            .width(Length::Fixed(13.0))
                            .height(Length::Fixed(13.0))
                            .style(move |_t: &Theme| container::Style {
                                background: Some(if on && live {
                                    pal().acc.into()
                                } else {
                                    pal().card.into()
                                }),
                                border: iced::border::Border {
                                    color: if on && live {
                                        pal().acc
                                    } else {
                                        c(0xC7, 0xD0, 0xE2)
                                    },
                                    width: 1.0,
                                    radius: 99.0.into(),
                                },
                                ..Default::default()
                            }),
                    ),
                    wide(body),
                ],
            ),
            10.0,
        );
        let boxed_row = Element::from(
            Container::new(row)
                .width(Length::Fill)
                .padding([10, 12])
                .style(move |_t: &Theme| container::Style {
                    background: Some(
                        if on && live {
                            c(0xEF, 0xF5, 0xFE)
                        } else {
                            pal().card
                        }
                        .into(),
                    ),
                    border: iced::border::rounded(12).width(1.0).color(if on && live {
                        pal().acc
                    } else {
                        pal().line
                    }),
                    ..Default::default()
                }),
        );
        if live {
            Element::from(mouse_area(boxed_row).on_press(Msg::DeleteScope(n)))
        } else {
            boxed_row
        }
    };
    let head = row_of(
        order(
            app.rtl(),
            vec![
                fixed(
                    Element::from(
                        Container::new(Element::from(
                            canvas::Canvas::new(Glyph { kind: 11 })
                                .width(Length::Fixed(20.0))
                                .height(Length::Fixed(20.0)),
                        ))
                        .width(Length::Fixed(40.0))
                        .height(Length::Fixed(40.0))
                        .align_x(Alignment::Center)
                        .align_y(Alignment::Center)
                        .style(|_t: &Theme| container::Style {
                            background: Some(c(0xFE, 0xEC, 0xEC).into()),
                            border: iced::border::rounded(12),
                            ..Default::default()
                        }),
                    ),
                    40.0,
                ),
                wide(col_of(
                    vec![
                        bold(app.tr("t.remove-download"), 15.0, pal().txt),
                        txt_c(ltr_run(&name), 11.0, pal().txt3),
                    ],
                    3.0,
                )),
            ],
        ),
        12.0,
    );
    let body = col_of(
        vec![
            head,
            opt(
                0,
                "t.from-the-list-only",
                "t.afraim72-forgets-the-download-files-stay-on-disk",
                None,
                true,
            ),
            opt(
                1,
                "t.from-the-downloads-folder",
                "t.files-are-deleted-from-disk-the-entry-stays-mark",
                Some("t.files-only-is-not-supported-by-the-engine-yet-re"),
                false,
            ),
            opt(
                2,
                "t.both-list-and-files",
                "t.removed-from-afraim72-and-deleted-from-the-downl",
                None,
                true,
            ),
            row_of(
                order(
                    app.rtl(),
                    vec![
                        filler(),
                        btn(app.tr("t.remove"), true, Msg::DeleteGo),
                        btn(app.tr("t.cancel"), false, Msg::CloseDialog),
                    ],
                ),
                8.0,
            ),
        ],
        10.0,
    );
    Element::from(
        Container::new(body)
            .width(Length::Fixed(520.0))
            .padding(20)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().card.into()),
                border: iced::border::rounded(r_md()).width(1.0).color(pal().line),
                shadow: card_shadow(),
                ..Default::default()
            }),
    )
}

/// The update-check result — index.html:2123-2140, `.dialog.updresult`. The engine answers
/// `updateCheck` with `current` and `latest`; nothing here is typed in by the interface, and a
/// failure is shown in the same dialog as the reference does rather than as a toast.
fn upd_dialog(app: &App) -> Element<'static, Msg> {
    let (failed, first, second, url) = match &app.upd {
        Some((f, a, b, u)) => (*f, a.clone(), b.clone(), u.clone()),
        None => (true, String::new(), String::new(), None),
    };
    let msg = if failed {
        format!("{} — {}", app.tr("t.update-check-failed"), first)
    } else {
        format!("{} {}", app.tr("t.update-available"), second)
    };
    let raw = if failed {
        first.clone()
    } else {
        format!("{} \u{2192} {}", first, second)
    };
    let mut foot = vec![filler()];
    if let Some(u) = url {
        foot.push(btn(app.tr("t.download-update"), true, Msg::OpenUrl(u)));
    }
    foot.push(btn(app.tr("t.ok"), false, Msg::CloseDialog));
    // `.dialog.updresult`'s head (index.html:2204-2209): the refresh tile, the title with
    // the program's name under it, and the close X. The two lines used to sit in the body,
    // which left the card with no head and no X.
    let head = Element::from(
        Container::new(row_of(
            order(
                app.rtl(),
                vec![
                    bigic(13),
                    wide(col_dir(
                        app,
                        vec![
                            bold(app.tr("t.update-check"), 15.0, pal().txt),
                            txt_c(app.tr("t.afraim72"), 11.0, pal().txt3),
                        ],
                        3.0,
                    )),
                    dlg_x(),
                ],
            ),
            12.0,
        ))
        .width(Length::Fill)
        .padding([15, 18]),
    );
    let body = col_of(
        vec![
            txt_c(
                msg.clone(),
                12.0,
                if failed { pal().bad } else { pal().txt2 },
            ),
            // The raw answer gets its own element only when it carries something the
            // sentence above does not - two versions, a status, a structured reply. When the
            // engine answers with nothing but a message, that message IS the raw answer and
            // the box would print the same sentence twice, which is exactly the state a
            // failing check puts the reader in.
            if failed || raw.trim() == msg.trim() || raw.trim().is_empty() {
                Element::from(Container::new(txt_c(" ", 1.0, pal().txt3)))
            } else {
                Element::from(
                    Container::new(txt_c(raw, 11.5, pal().txt2))
                        .width(Length::Fill)
                        .padding(10)
                        .style(|_t: &Theme| container::Style {
                            background: Some(pal().surface3.into()),
                            border: iced::border::rounded(10).width(1.0).color(pal().line),
                            ..Default::default()
                        }),
                )
            },
            txt_c(
                app.tr("t.updates-checked-live-against-github-releases"),
                10.0,
                pal().txt3,
            ),
            row_of(order(app.rtl(), foot), 8.0),
        ],
        10.0,
    );
    Element::from(
        Container::new(col_dir(
            app,
            vec![
                head,
                hline(),
                Element::from(Container::new(body).width(Length::Fill).padding(20)),
            ],
            0.0,
        ))
        .width(Length::Fixed(470.0))
        .style(|_t: &Theme| container::Style {
            background: Some(pal().card.into()),
            border: iced::border::rounded(r_md()).width(1.0).color(pal().line),
            shadow: card_shadow(),
            ..Default::default()
        }),
    )
}

/// The CLI reference — index.html:2161-2178. The reference draws it as a dark card (800px,
/// background #0A1E41, border #12305F) holding a head and a transcript.
///
/// The head's two lines are catalogue keys. The transcript is not catalogue text: it is
/// terminal output and the catalogue carries no key for any of its nine lines, so each is
/// painted verbatim from the reference rather than reworded into something the pack could
/// hold. The last line is the reference's own warning that the transcript is a mock and not
/// a live log, and it is kept because it is true of this screen as well.
///
/// The transcript is painted left to right in both languages: it is command output, and the
/// reference does not mirror it either. The head carries what the reference's head carries —
/// the terminal tile and the close X — because a dialog dismissed only by the keyboard is a
/// dialog with a missing control.
fn cli_dialog(app: &App) -> Element<'static, Msg> {
    let base = c(0xB9, 0xCF, 0xF0);
    let prm = c(0x7E, 0xE2, 0xA8);
    let dim = c(0x5E, 0x7B, 0xA8);
    let mono = |s: String, size: f32, color: Color| -> Element<'static, Msg> {
        Element::from(
            text(s)
                .size(size)
                .font(mono_face())
                .color(color)
                .shaping(Shaping::Advanced),
        )
    };
    let line = |segs: Vec<(&'static str, Color)>| -> Element<'static, Msg> {
        row_of(
            segs.into_iter()
                .map(|(s, col)| mono(s.to_string(), 12.5, col))
                .collect(),
            4.0,
        )
    };
    // The reference's CLI panel is a terminal with one command in it and a line saying it
    // has no session output (index.html:2363-2369). This build showed a nine-line session
    // instead - probes, headers, a ladder, throughput - and none of it ever ran, so it goes:
    // a console that invents a run is worse than an empty one.
    //
    // What stays is the command our own CLI accepts, read from its USAGE
    // (crates/afraim72-core/src/cli.rs): -o <dir>, -q <quality>, one url. The reference's
    // command carries --headless, which this binary's parser ignores because it is headless
    // already, so it is not printed here.
    let term = col_of(
        vec![
            line(vec![
                ("PS D:\\>", prm),
                (
                    " afraim72-cli -o D:\\Videos -q best \"https://video-site.example/watch?v=ep12\"",
                    base,
                ),
            ]),
            Element::from(
                Container::new(mono(
                    app.tr("t.no-session-output-this-console-fills-from-a-real"),
                    12.0,
                    dim,
                ))
                .padding([3, 0]),
            ),
            line(vec![("PS D:\\>", prm), (" \u{258c}", base)]),
        ],
        0.0,
    );
    // The header lines belong to the panel's leading edge, so the column has to fill it:
    // a shrink-to-content row would leave the block hanging at the trailing edge.
    let head = Element::from(
        Container::new(col_dir(
            app,
            vec![
                // The reference's title names its own binary (Afraim72.exe) while the
                // command under it is this tree's afraim72-cli. One dialog must not name
                // two programs: the title names the one that ships, and the phrase beside
                // it stays the catalogue's.
                bold(
                    format!("afraim72-cli — {}", app.tr("t.headless-cli")),
                    14.0,
                    c(0xEA, 0xF2, 0xFF),
                ),
                // The reference's subtitle names `Afraim72.exe --headless`. This binary has
                // no --headless (it is headless) and is called afraim72-cli, so the line is
                // this CLI's own usage form, taken from cli.rs. A command is not translated.
                mono(
                    "afraim72-cli [options] <url>".to_string(),
                    10.5,
                    c(0x7E, 0x9C, 0xCB),
                ),
            ],
            3.0,
        ))
        .width(Length::Fill)
        .align_x(if app.rtl() {
            Alignment::End
        } else {
            Alignment::Start
        }),
    );
    Element::from(
        Container::new(col_dir(
            app,
            vec![
                Element::from(
                    Container::new(row_of(
                        order(app.rtl(), vec![bigic(15), wide(head), dlg_x()]),
                        12.0,
                    ))
                    .width(Length::Fill)
                    .padding([14, 20])
                    .style(|_t: &Theme| container::Style {
                        border: iced::border::Border {
                            color: c(0x12, 0x30, 0x5F),
                            width: 0.0,
                            radius: iced::border::Radius::default(),
                        },
                        ..Default::default()
                    }),
                ),
                Element::from(Container::new(term).width(Length::Fill).padding([16, 20])),
            ],
            0.0,
        ))
        .width(Length::Fixed(800.0))
        .style(|_t: &Theme| container::Style {
            background: Some(c(0x0A, 0x1E, 0x41).into()),
            border: iced::border::rounded(r_md())
                .width(1.0)
                .color(c(0x12, 0x30, 0x5F)),
            ..Default::default()
        }),
    )
}

/// The engine refused a resume: the transport answers 416 as "Range Not Satisfiable", which is
/// what a server says when the bytes the partial download holds are no longer the bytes it has.
/// No ETag and no date reaches this window - `afraim72-core` sends no conditional request and
/// reports neither - so those rows carry the catalogue's dash and the dialog says only what is
/// known: the partial, its size, and the choice between restarting and keeping it.
fn changed_from_range(app: &mut App, message: &str, size: &str) -> bool {
    if !message.contains("Range Not Satisfiable") {
        return false;
    }
    app.alert = vec![
        "\u{2014}".to_string(),
        "\u{2014}".to_string(),
        "\u{2014}".to_string(),
        "\u{2014}".to_string(),
        size.to_string(),
    ];
    app.dialog = Some(Dialog::Changed);
    true
}

fn changed_dialog(app: &App) -> Element<'static, Msg> {
    let kv = |k: String, v: String, new: bool| {
        row_of(
            order(
                app.rtl(),
                vec![
                    Element::from(
                        Container::new(txt_c(k, 11.5, pal().txt3))
                            .width(Length::Fixed(70.0))
                            .align_x(if app.rtl() {
                                Alignment::End
                            } else {
                                Alignment::Start
                            }),
                    ),
                    Element::from(
                        Container::new(txt_c(
                            ltr_run(&v),
                            11.5,
                            if new { pal().acc } else { pal().txt },
                        ))
                        .width(Length::Fill)
                        .align_x(if app.rtl() {
                            Alignment::End
                        } else {
                            Alignment::Start
                        }),
                    ),
                ],
            ),
            8.0,
        )
    };
    let sentence = tf(
        app,
        "fc.partial",
        &[("{size}", &ltr_run(&alert_at(app, 4)))],
    );
    confirm_shell(
        app,
        520.0,
        13,
        c(0xE9, 0xF1, 0xFE),
        vec![
            bold(app.tr("t.the-file-changed-on-server"), 15.5, pal().txt),
            kv(app.tr("t.etag"), format!("{} →", alert_at(app, 0)), false),
            kv(app.tr("t.new"), alert_at(app, 1), true),
            kv(
                app.tr("t.modified"),
                format!("{} → {}", alert_at(app, 2), alert_at(app, 3)),
                false,
            ),
            txt_c(sentence, 12.0, pal().txt2),
        ],
        vec![
            btn(app.tr("t.restart"), true, Msg::CloseDialog),
            btn(app.tr("t.keep-partial"), false, Msg::CloseDialog),
            btn(app.tr("t.cancel"), false, Msg::CloseDialog),
        ],
    )
}

// ---------------------------------------------------------------------------
// The two adds the window can start: the engine's `add` for a link and its `torrentAdd`
// for a magnet. Each dialog collects its own fields; these send exactly those.
// ---------------------------------------------------------------------------

/// The `add` request behind the add-url dialog's two buttons. The save-as field holds a full
/// path and `add` takes a folder and a bare file name, so the path is split here: a name with
/// no directory falls back to the dialog's folder field, and an empty save-as lets the engine
/// name the file from the URL. The category row the dialog paints is one fixed row, so the id
/// sent is the one that row names; `Source::categories()` is what would make it a real choice.
fn add_params(app: &App, auto_start: bool) -> serde_json::Value {
    let save_as = app.save_as.trim();
    let (folder, file_name) = match save_as.rsplit_once(['\\', '/']) {
        Some((dir, name)) if !name.trim().is_empty() && !dir.trim().is_empty() => {
            (dir.trim().to_string(), name.trim().to_string())
        }
        _ => (app.path.trim().to_string(), save_as.to_string()),
    };
    let mut body = serde_json::json!({
        "url": app.url.trim(),
        "fileName": file_name,
        "category": "builtin:video",
        "queue": "Main",
        "autoStart": auto_start,
    });
    // No folder at all when the field is empty: the engine names the file from the URL, which
    // is what it already does for the other add dialog. Sending a path the user never chose is
    // how a personal folder got into the source and then rejected as path-escape.
    if !folder.is_empty() {
        body["folder"] = serde_json::Value::String(folder);
    }
    body
}

fn add_from_dialog(app: &mut App, auto_start: bool) {
    if app.url.trim().is_empty() {
        app.notice = Some((
            true,
            app.tr("t.paste-a-link-first-afraim72-has-nothing-to-downl"),
        ));
        return;
    }
    let body = add_params(app, auto_start);
    let name = body
        .get("fileName")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    match app.src.rpc("add", body) {
        Ok(_) => {
            app.dialog = None;
            app.refresh();
        }
        Err(e) => {
            if !no_space_from_guard(app, &e, &name) {
                app.notice = Some((true, e));
            }
        }
    }
}

fn torrent_add(app: &mut App) {
    let uri = app.magnet.trim().to_string();
    if uri.is_empty() {
        app.notice = Some((
            true,
            app.tr("t.paste-a-magnet-link-or-choose-a-torrent-file-fir"),
        ));
        return;
    }
    match app.src.rpc("torrentAdd", serde_json::json!({ "uri": uri })) {
        Ok(_) => {
            app.dialog = None;
            app.refresh();
        }
        Err(e) => {
            if !no_space_from_guard(app, &e, &app.torrent_content.name.clone()) {
                app.notice = Some((true, e));
            }
        }
    }
}

fn add_url_dialog(app: &App) -> Element<'static, Msg> {
    let header = row_of(
        order(
            app.rtl(),
            vec![
                Element::from(
                    Container::new(chain_icon())
                        .width(Length::Fixed(46.0))
                        .height(Length::Fixed(46.0))
                        .align_x(Alignment::Center)
                        .align_y(Alignment::Center)
                        .style(|_t: &Theme| container::Style {
                            background: Some(c(0xE9, 0xF1, 0xFE).into()),
                            border: iced::border::rounded(13),
                            ..Default::default()
                        }),
                ),
                col_of(
                    vec![
                        bold(app.tr("t.download-file-info"), 14.0, pal().txt),
                        txt_c(
                            app.tr("t.probed-link-destination-category-engine"),
                            11.0,
                            pal().txt3,
                        ),
                    ],
                    2.0,
                ),
                filler(),
                Element::from(
                    button(txt_c("✕", 13.0, pal().txt3))
                        .padding([4, 7])
                        .on_press(Msg::CloseDialog)
                        .style(|_t: &Theme, _s| button::Style {
                            background: None,
                            text_color: pal().txt3,
                            ..Default::default()
                        }),
                ),
            ],
        ),
        10.0,
    );

    // The reference's #probe block (index.html:1569-1571): a bordered panel under the URL
    // that holds the idle line until a link is pasted. It carries no text here, because the
    // reference's own idle line promises a probe on every paste and this window does not
    // probe (0048 removed that promise). The panel is the reference's box; the sentence is
    // waiting on a key that says what the build does instead.
    let probe_block = Element::from(
        Container::new(text(" "))
            .width(Length::Fill)
            .height(Length::Fixed(38.0))
            .style(|_t: &Theme| container::Style {
                background: Some(pal().card.into()),
                border: iced::border::rounded(R_SM).width(1.0).color(pal().line),
                ..Default::default()
            }),
    );

    // The folder the build will actually use, from the engine's own settings. Empty when the
    // engine has not reported one, and then the box says so instead of standing blank.
    let folder = app
        .settings_json
        .as_ref()
        .and_then(|v| v.get("downloads_dir"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let remember = Element::from(
        Container::new(col_of(
            vec![
                check_row(
                    app,
                    tf(
                        app,
                        "add.remember_path",
                        &[("category", &app.tr("category.builtin.video"))],
                    ),
                    app.remember,
                    Some(Msg::ToggleRemember),
                ),
                // Read-only, as the reference's is (index.html:1594, `readonly tabindex=-1`):
                // it shows where the engine will put the file rather than taking a second path.
                Element::from(
                    Container::new(txt_c(
                        if folder.is_empty() {
                            "—".to_string()
                        } else {
                            folder.clone()
                        },
                        11.0,
                        pal().txt3,
                    ))
                    .width(Length::Fill)
                    .align_x(if app.rtl() {
                        Alignment::End
                    } else {
                        Alignment::Start
                    }),
                ),
            ],
            8.0,
        ))
        .padding(10)
        .width(Length::Fill)
        .style(|_t: &Theme| container::Style {
            background: Some(pal().nav_bg.into()),
            border: iced::border::rounded(r_md()).width(1.0).color(pal().line),
            ..Default::default()
        }),
    );

    let fields = col_of(
        vec![
            field(app, "t.url"),
            input_enter(
                app,
                "t.paste-a-link-http-s-ftp-magnet-or-torrent",
                &app.url,
                Msg::UrlChanged,
                Some(Msg::StartUrl),
            ),
            probe_block,
            // The sentence that stood here promised a probe on every keystroke: nothing fires
            // on input or Enter, so it was a promise the window does not keep. The probe is
            // engine work and sits on the ledger with the other gaps; until it lands the dialog
            // says nothing about it.
            row_of(
                order(
                    app.rtl(),
                    vec![
                        col_of(
                            vec![
                                field(app, "t.category"),
                                fixed_row(app, app.tr("category.builtin.video")),
                            ],
                            6.0,
                        ),
                        col_of(
                            vec![
                                field(app, "t.queue"),
                                fixed_row(app, app.tr("queue.builtin.main")),
                            ],
                            6.0,
                        ),
                    ],
                ),
                10.0,
            ),
            field(app, "t.save-as"),
            row_of(
                order(
                    app.rtl(),
                    vec![
                        input(
                            app,
                            "t.completed-automatically-from-the-probe-or-browse",
                            &app.save_as,
                            Msg::SaveAsChanged,
                        ),
                        square_button("…", Msg::SaveAsBrowse),
                    ],
                ),
                8.0,
            ),
            remember,
            field(app, "t.description"),
            // No placeholder: the reference's Description field is empty until typed into
            // (index.html:1600), and the hint it used to carry was our own sentence.
            input(app, "", &app.note, Msg::NoteChanged),
            collapse_row(app, 0, "t.connections-speed"),
            collapse_row(app, 1, "t.login"),
            collapse_row(app, 2, "t.cookies-referrer"),
        ],
        12.0,
    );

    let body =
        row_top(
            order(
                app.rtl(),
                vec![
                    Element::from(Container::new(fields).width(Length::Fill).padding(
                        iced::Padding {
                            top: 0.0,
                            right: 0.0,
                            bottom: 0.0,
                            left: 0.0,
                        },
                    )),
                    probe_panel(app),
                ],
            ),
            12.0,
        );

    let footer = row_of(
        order(
            app.rtl(),
            vec![
                filler(),
                btn(app.tr("t.download-later"), false, Msg::AddLater),
                btn(app.tr("t.start-download"), true, Msg::StartUrl),
                btn(app.tr("t.cancel"), false, Msg::CloseDialog),
            ],
        ),
        8.0,
    );

    Element::from(
        Container::new(col_of(vec![header, body, footer], 16.0))
            .width(Length::Fixed(780.0))
            .padding(20)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().card.into()),
                border: iced::border::rounded(R_LG).width(1.0).color(pal().line),
                shadow: iced::Shadow {
                    color: Color::from_rgba(15.0 / 255.0, 30.0 / 255.0, 65.0 / 255.0, 0.24),
                    offset: iced::Vector::new(0.0, 18.0),
                    blur_radius: 44.0,
                },
                ..Default::default()
            }),
    )
}

// ---------------------------------------------------------------------------
// Mini Monitor: the floating panel the app menu opens (index.html #minimon)
// ---------------------------------------------------------------------------

/// The rates the app has sampled, oldest first. The baseline is drawn whether or not there
/// is anything to plot, so the axis is visible instead of the panel looking broken.
struct Spark {
    samples: Vec<u64>,
}

impl canvas::Program<Msg> for Spark {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &iced::Renderer,
        _theme: &Theme,
        bounds: iced::Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;
        // drawGraph (index.html:3163): three hairlines at a quarter, a half and three
        // quarters of the height in rgba(23,35,64,.08), and nothing else when there are
        // fewer than two samples. No bottom axis - the reference draws none.
        let grid = Color::from_rgba(23.0 / 255.0, 35.0 / 255.0, 64.0 / 255.0, 0.08);
        for i in 1..4 {
            let y = h * i as f32 / 4.0;
            frame.fill_rectangle(iced::Point::new(0.0, y), iced::Size::new(w, 1.0), grid);
        }
        let max = self.samples.iter().copied().max().unwrap_or(0);
        if max > 0 && self.samples.len() > 1 {
            // The series is anchored to the right edge and one step is a 1/119th of the
            // width (HIST_MAX 120, index.html:3162), so a short history draws in the last
            // few pixels of the plot rather than stretching to fill it.
            const HIST_MAX: usize = 120;
            let pad = 6.0;
            let step = w / (HIST_MAX - 1) as f32;
            let maxf = (max as f32) * 1.15;
            let n = self.samples.len();
            let px = |i: usize| w - (n - 1 - i) as f32 * step;
            let py = |v: u64| h - pad - (v as f32 / maxf) * (h - pad * 2.0);
            let pts: Vec<iced::Point> = self
                .samples
                .iter()
                .enumerate()
                .map(|(i, s)| iced::Point::new(px(i), py(*s)))
                .collect();
            // The area under the curve, the reference's gradient from 27% to 0% of the
            // accent; a flat 13% is the closest a solid fill gets to it.
            let area = canvas::Path::new(|b| {
                b.move_to(pts[0]);
                for q in &pts[1..] {
                    b.line_to(*q);
                }
                b.line_to(iced::Point::new(pts[n - 1].x, h));
                b.line_to(iced::Point::new(pts[0].x, h));
                b.close();
            });
            frame.fill(
                &area,
                Color::from_rgba(pal().acc.r, pal().acc.g, pal().acc.b, 0.13),
            );
            stroke(
                &mut frame,
                canvas::Path::new(|b| {
                    b.move_to(pts[0]);
                    for q in &pts[1..] {
                        b.line_to(*q);
                    }
                }),
                pal().acc,
                2.4,
            );
            // The dot on the newest sample.
            let last = pts[n - 1];
            frame.fill(&canvas::Path::circle(last, 3.4), pal().acc);
        }
        vec![frame.into_geometry()]
    }
}

/// The page's `.seg8`: eight pills, the ones the download has passed in the accent, the one
/// it is inside in the lighter half of the page's own hatch colours.
fn seg_bar(progress: f32, rtl: bool) -> Element<'static, Msg> {
    let filled = (progress.clamp(0.0, 1.0) * 8.0).round() as usize;
    let mut cells: Vec<Element<'static, Msg>> = Vec::with_capacity(8);
    for i in 0..8 {
        let color = if i < filled {
            if i + 1 == filled {
                c(0x4E, 0x96, 0xEE)
            } else {
                pal().acc
            }
        } else {
            pal().track
        };
        cells.push(Element::from(
            Container::new(text(" "))
                .width(Length::Fill)
                .height(Length::Fixed(8.0))
                .style(move |_t: &Theme| container::Style {
                    background: Some(color.into()),
                    border: iced::border::rounded(99),
                    ..Default::default()
                }),
        ));
    }
    wide(row_of(order(rtl, cells), 4.0))
}

fn minimon_panel(app: &App) -> Element<'static, Msg> {
    // The panel monitors one download: the first one the engine says is transferring.
    let active = app.items.iter().find(|i| i.state == "Downloading");
    let name = active
        .map(|i| i.name.clone())
        .unwrap_or_else(|| "—".to_string());
    let progress = active.map(|i| i.progress).unwrap_or(0.0);
    // The same figure the hero shows, from the same rule: MB/s to one decimal, 0.0 when
    // nothing is transferring. A dash would be a second way of saying the same thing.
    let bps = active.map(|i| i.speed_bps).unwrap_or(0);
    let num = format!("{:.1}", bps as f64 / 1_048_576.0);
    let unit = "MB/s";
    let pct = format!("{:.0}%", progress * 100.0);
    let eta = match active {
        Some(i) if i.speed_bps > 0 => {
            let left = (i.size as f64 * (1.0 - i.progress as f64)).max(0.0) as u64;
            let secs = left / i.speed_bps.max(1);
            format!("{:02}:{:02}", secs / 60, secs % 60)
        }
        _ => "—".to_string(),
    };
    // `t.eta` is a template in the shipped catalogue ("ETA {0}"), so the value goes in
    // through the same helper every other template in this file uses.
    // The template carries its own separator; the separator is rebuilt here so the two
    // halves keep a space on both sides whichever language fills the slot.
    let tail = format!(
        " · {}",
        tf(app, "t.eta", &[("{0}", &eta)]).trim_start_matches(['·', ' '])
    );
    // `t.eta` already carries its own leading separator (" · ETA {0}"), so it follows the
    // percentage directly instead of picking up a second dot.
    let small_txt = format!("{unit} · {pct} ");

    let head = row_of(
        order(
            app.rtl(),
            vec![
                fixed(brand_mark_sized(18.0, 11.0), 18.0),
                gap(8.0),
                wide(Element::from(
                    Container::new(bold(name, 11.5, pal().txt))
                        .width(Length::Fill)
                        .clip(true),
                )),
                gap(8.0),
                Element::from(
                    mouse_area(Element::from(
                        Container::new(txt_c("✕", 12.0, pal().txt3))
                            .width(Length::Fixed(24.0))
                            .height(Length::Fixed(24.0))
                            .align_x(Alignment::Center)
                            .align_y(Alignment::Center),
                    ))
                    .on_press(Msg::MiniMon(false)),
                ),
            ],
        ),
        0.0,
    );

    // The page puts the unit line on the number's own baseline, so the two sit at the
    // bottom of the row instead of both hanging from its top edge.
    let spd = Element::from(
        Row::with_children(order(
            app.rtl(),
            vec![
                bold(num, 24.0, pal().txt),
                gap(6.0),
                txt_c(ltr_run(&small_txt), 11.0, pal().txt3),
                txt_c(tail, 11.0, pal().txt3),
            ],
        ))
        .spacing(0.0)
        .align_y(Alignment::End),
    );

    let body = col_of(
        vec![
            spd,
            gap(9.0),
            seg_bar(progress, app.rtl()),
            gap(8.0),
            Element::from(
                canvas::Canvas::new(Spark {
                    samples: app.spd_hist.clone(),
                })
                .width(Length::Fill)
                .height(Length::Fixed(44.0)),
            ),
        ],
        0.0,
    );

    Element::from(
        Container::new(
            Column::with_children(vec![
                Element::from(Container::new(head).width(Length::Fill).padding([10, 12])),
                hline(),
                Element::from(Container::new(body).width(Length::Fill).padding(12)),
            ])
            .spacing(0.0),
        )
        .width(Length::Fixed(284.0))
        .style(|_t: &Theme| container::Style {
            background: Some(pal().card.into()),
            border: iced::border::rounded(16).width(1.0).color(pal().line),
            shadow: card_shadow(),
            ..Default::default()
        }),
    )
}

/// `#minimon` sits 34 from the window's trailing edge and 110 from its top in the page; the
/// same distance is used here, mirrored for Arabic because the whole window mirrors.
fn minimon_layer(app: &App) -> Element<'static, Msg> {
    let mut pad = iced::Padding::ZERO;
    pad.top = 110.0;
    if app.rtl() {
        pad.left = 34.0;
    } else {
        pad.right = 34.0;
    }
    Element::from(
        Container::new(minimon_panel(app))
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(pad)
            .align_x(if app.rtl() {
                Alignment::Start
            } else {
                Alignment::End
            })
            .align_y(Alignment::Start),
    )
}

// ---------------------------------------------------------------------------
// The app menu the title bar's square opens (index.html:1387 #appMenu)
// ---------------------------------------------------------------------------

/// One line of the app menu (index.html .appmenu .di): the label at 12.5px, the shortcut
/// pushed to the far end at 10.5px in the muted ink, radius 8, padding 7px 10px. A line with
/// no action is painted in the muted ink and does nothing.
fn menu_text(
    app: &App,
    label: String,
    shortcut: Option<String>,
    msg: Option<Msg>,
) -> Element<'static, Msg> {
    let live = msg.is_some();
    let mut parts: Vec<Element<'static, Msg>> = vec![wide(txt_c(
        label,
        12.5,
        if live { pal().txt } else { pal().txt3 },
    ))];
    if let Some(s) = shortcut {
        parts.push(txt_c(s, 10.5, pal().txt3));
    }
    let row = row_of(order(app.rtl(), parts), 8.0);
    let card = Container::new(row)
        .width(Length::Fill)
        .padding([7, 10])
        .style(|_t: &Theme| container::Style {
            background: Some(pal().card.into()),
            border: iced::border::rounded(8),
            ..Default::default()
        });
    match msg {
        Some(m) => Element::from(mouse_area(Element::from(card)).on_press(m)),
        None => Element::from(card),
    }
}

fn menu_line(
    app: &App,
    key: &str,
    shortcut: Option<&str>,
    msg: Option<Msg>,
) -> Element<'static, Msg> {
    menu_text(
        app,
        app.tr(key).to_string(),
        shortcut.map(|s| app.tr(s).to_string()),
        msg,
    )
}

/// index.html carries a menu item's shortcut inside its own label as
/// `<span class="sc">Ctrl+M</span>`. The catalogue string is split at that span so the label
/// keeps the reference's words and the shortcut can sit at the far end, as .sc does.
fn menu_rich(app: &App, key: &str, msg: Option<Msg>) -> Element<'static, Msg> {
    const OPEN: &str = "<span class=\"sc\">";
    let raw = app.tr(key).to_string();
    let (label, sc) = match raw.find(OPEN) {
        Some(i) => {
            let rest = &raw[i + OPEN.len()..];
            let end = rest.find("</span>").unwrap_or(rest.len());
            (
                raw[..i].trim_end().to_string(),
                Some(rest[..end].to_string()),
            )
        }
        None => (raw, None),
    };
    menu_text(app, label, sc, msg)
}

/// A group header (index.html .appmenu .grp): micro caps, 7px above and 3px below.
fn menu_group(app: &App, key: &str) -> Element<'static, Msg> {
    Element::from(
        Container::new(micro(app.tr(key)))
            .width(Length::Fill)
            .padding(iced::Padding {
                top: 7.0,
                right: 10.0,
                bottom: 3.0,
                left: 10.0,
            }),
    )
}

/// The separator between groups (index.html .appmenu .sep).
fn menu_rule() -> Element<'static, Msg> {
    Element::from(Container::new(hline()).padding(iced::Padding {
        top: 6.0,
        right: 4.0,
        bottom: 6.0,
        left: 4.0,
    }))
}

/// Removes one download from the list, the same engine call the Delete dialog makes
/// (`remove` with `withFiles: false`, which forgets the entry and leaves the file on disk -
/// the scope the menu's own Remove states, since a menu line is not the place to choose
/// between three scopes). The menu closes and the list is re-read.
fn remove_item(app: &mut App, id: &str) {
    // The source owns which engine call a removal takes, because only it can see that a
    // torrent is two records (`Source::remove_download`).
    if let Err(e) = app.src.remove_download(id) {
        app.notice = Some((true, e));
    }
    if app.dl_sel.as_deref() == Some(id) {
        app.dl_sel = None;
    }
    app.ctx = None;
    app.ctx_confirm = false;
    app.ctx_queue = false;
    app.refresh();
}

/// One line of the row context menu. `#ctxmenu .ci` (index.html:562): 8/12 padding, 8px
/// radius, 12.5px, with the shortcut pushed to the far edge; `.dis` is #BCC4D4 and takes no
/// clicks, `.hl` is the accent tint, `.danger` the bad ink.
/// One line of a menu: what it says, whether the engine can back it, and how it looks.
struct CtxLine {
    label: String,
    live: bool,
    hl: bool,
    danger: bool,
    shortcut: Option<String>,
    chevron: bool,
    msg: Option<Msg>,
}

fn ctx_item(app: &App, line: CtxLine) -> Element<'static, Msg> {
    let CtxLine {
        label,
        live,
        hl,
        danger,
        shortcut,
        chevron,
        msg,
    } = line;
    let ink = if !live {
        c(0xBC, 0xC4, 0xD4)
    } else if danger {
        pal().bad_ink
    } else if hl {
        pal().acc_ink
    } else {
        pal().txt
    };
    let tint = if live && hl {
        pal().acc_soft
    } else {
        Color::TRANSPARENT
    };
    let mut cells: Vec<Element<'static, Msg>> = vec![txt_c(label, 12.5, ink)];
    if let Some(sc) = shortcut {
        cells.push(filler());
        cells.push(txt_c(sc, 10.5, pal().txt3));
    }
    if chevron {
        cells.push(filler());
        cells.push(txt_c(if app.rtl() { "‹" } else { "›" }, 12.5, pal().txt3));
    }
    // A row whose only cell is the label would sit at the row's left edge in either
    // direction. The page right-aligns its menu lines under `[dir=rtl]` (index.html:333), so
    // a filler takes the left side and the label lands on the start edge.
    if app.rtl() && cells.len() == 1 {
        cells.push(filler());
    }
    let body = Element::from(
        Container::new(row_of(order(app.rtl(), cells), 9.0))
            .width(Length::Fill)
            .padding([8, 12]),
    );
    match (live, msg) {
        (true, Some(m)) => Element::from(
            button(body)
                .width(Length::Fill)
                .padding(0)
                .on_press(m)
                .style(move |_t: &Theme, status| button::Style {
                    background: Some(match status {
                        button::Status::Hovered | button::Status::Pressed => {
                            c(0xF3, 0xF6, 0xFC).into()
                        }
                        _ => tint.into(),
                    }),
                    border: iced::border::rounded(8),
                    text_color: ink,
                    ..Default::default()
                }),
        ),
        _ => body,
    }
}

/// The row's context menu (index.html:559 #ctxmenu): 252px wide, radius 13, 7px of padding,
/// opened where the pointer was and kept inside the window.
///
/// What is live is what the engine can back: Remove, Open folder, Resume when the item is
/// paused, Move to queue (whose lines send `queueMove`) and Properties. The rest are painted
/// in the reference's own disabled ink - Open, Redownload and Stop are `.dis` in the reference
/// too, and Move / Rename and Refresh address only raise a "prototype" toast there, so none of
/// them is shipped as a control that pretends to work. Open waits on the engine's `open_item`.
fn ctx_layer(app: &App) -> Element<'static, Msg> {
    let Some((id, x, y)) = app.ctx.clone() else {
        return Element::from(text(" "));
    };
    let item = app.items.iter().find(|i| i.id == id);
    let paused = item.map(|i| i.state == "Paused").unwrap_or(false);
    let rule = || Element::from(Container::new(hline()).padding([6, 4]));

    if app.ctx_confirm {
        // A menu line is not a place to choose between the Delete dialog's three scopes, so
        // the menu's Remove states its one scope here and asks only when the download is
        // still running - where removing it loses work in progress.
        let name = item.map(|i| i.name.clone()).unwrap_or_default();
        let card = Element::from(
            Container::new(col_of(
                vec![
                    bold(app.tr("t.remove-download"), 12.5, pal().txt),
                    txt_c(ltr_run(&name), 11.0, pal().txt3),
                    txt_c(
                        app.tr("t.afraim72-forgets-the-download-files-stay-on-disk"),
                        10.5,
                        pal().txt3,
                    ),
                    row_of(
                        order(
                            app.rtl(),
                            vec![
                                filler(),
                                btn(app.tr("t.remove"), true, Msg::CtxRemoveGo),
                                btn(app.tr("t.cancel"), false, Msg::CtxClose),
                            ],
                        ),
                        8.0,
                    ),
                ],
                8.0,
            ))
            .width(Length::Fixed(300.0))
            .padding(12)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().card.into()),
                border: iced::border::rounded(13).width(1.0).color(pal().line),
                shadow: iced::Shadow {
                    color: Color::from_rgba(15.0 / 255.0, 30.0 / 255.0, 65.0 / 255.0, 0.20),
                    offset: iced::Vector::new(0.0, 20.0),
                    blur_radius: 50.0,
                },
                ..Default::default()
            }),
        );
        // Kept inside the window: the card is 300 wide and about 120 tall, so the furthest
        // it may start is the window less its own size and the same 8px margin the menu uses.
        let max_x = (app.win_w - 300.0 - 8.0).max(8.0);
        let max_y = (app.win_h - 120.0 - 8.0).max(8.0);
        return Element::from(
            Container::new(
                Container::new(card)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(Alignment::Start)
                    .align_y(Alignment::Start)
                    .padding(iced::Padding {
                        top: y.min(max_y).max(8.0),
                        right: 0.0,
                        bottom: 0.0,
                        left: x.min(max_x).max(8.0),
                    }),
            )
            .width(Length::Fill)
            .height(Length::Fill),
        );
    }
    // Move to queue: the reference's submenu (`#ctxmenu .sub`, index.html:573) as a card of
    // its own - 190 wide at least, 6 of padding, 11 radius. Its lines are the page's own:
    // the four queue keys in the page's order (index.html:2950-2954), each sending `queueMove`
    // with the engine queue in that position, and DeQueue, which the page only toasted and
    // the engine has no call for, so it stays grey.
    if app.ctx_queue {
        let (_, x, y) = app.ctx.clone().unwrap_or((String::new(), 0.0, 0.0));
        let queues: Vec<String> = app
            .src
            .settings()
            .queues
            .into_iter()
            .map(|(name, _, _)| name)
            .collect();
        let keys = [
            "t.main-download-queue",
            "t.synchronization-queue",
            "t.video-queue",
            "t.nightly-backups",
        ];
        let mut rows: Vec<Element<'static, Msg>> = Vec::new();
        for (i, key) in keys.iter().enumerate() {
            let to = queues.get(i).cloned();
            rows.push(ctx_item(
                app,
                CtxLine {
                    label: app.tr(key),
                    live: to.is_some(),
                    hl: false,
                    danger: false,
                    shortcut: None,
                    chevron: false,
                    msg: to.map(Msg::CtxQueueTo),
                },
            ));
        }
        rows.push(rule());
        rows.push(ctx_item(
            app,
            CtxLine {
                label: app.tr("t.dequeue"),
                live: false,
                hl: false,
                danger: false,
                shortcut: None,
                chevron: false,
                msg: None,
            },
        ));
        let card = Container::new(Column::with_children(rows).spacing(2).width(Length::Fill))
            .padding(6)
            .width(Length::Fixed(190.0))
            .style(|_t: &Theme| container::Style {
                background: Some(pal().card.into()),
                border: iced::border::rounded(11).width(1.0).color(pal().line),
                shadow: iced::Shadow {
                    color: Color::from_rgba(15.0 / 255.0, 30.0 / 255.0, 65.0 / 255.0, 0.18),
                    offset: iced::Vector::new(0.0, 18.0),
                    blur_radius: 44.0,
                },
                ..Default::default()
            });
        let max_x = (app.win_w - 190.0 - 8.0).max(8.0);
        let max_y = (app.win_h - 210.0 - 8.0).max(8.0);
        return Element::from(
            Container::new(
                Container::new(card)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(Alignment::Start)
                    .align_y(Alignment::Start)
                    .padding(iced::Padding {
                        top: y.min(max_y).max(8.0),
                        right: 0.0,
                        bottom: 0.0,
                        left: x.min(max_x).max(8.0),
                    }),
            )
            .width(Length::Fill)
            .height(Length::Fill),
        );
    }
    let mut items: Vec<Element<'static, Msg>> = vec![
        // Open goes through the engine: `openFile` opens the item's full_path, so a folder
        // the engine has not reported leaves the line grey.
        ctx_item(
            app,
            CtxLine {
                label: app.tr("t.open"),
                live: item
                    .map(|i| !i.folder.is_empty() && !i.name.is_empty())
                    .unwrap_or(false),
                hl: false,
                danger: false,
                shortcut: None,
                chevron: false,
                msg: Some(Msg::CtxOpenFile(id.clone())),
            },
        ),
        ctx_item(
            app,
            CtxLine {
                label: app.tr("t.open-folder-2"),
                live: item.map(|i| !i.folder.is_empty()).unwrap_or(false),
                hl: false,
                danger: false,
                shortcut: None,
                chevron: false,
                msg: Some(Msg::CtxOpenFolder(id.clone())),
            },
        ),
        rule(),
        ctx_item(
            app,
            CtxLine {
                label: app.tr("t.move-rename"),
                // The dialog is this build's own, so the line is live whenever the engine has
                // an item to act on - the same condition the menu itself is drawn under.
                live: item.is_some(),
                hl: false,
                danger: false,
                shortcut: None,
                chevron: false,
                msg: item.map(|_| Msg::CtxMoveRename(id.clone())),
            },
        ),
        rule(),
        ctx_item(
            app,
            CtxLine {
                label: app.tr("t.redownload"),
                live: false,
                hl: false,
                danger: false,
                shortcut: None,
                chevron: false,
                msg: None,
            },
        ),
        ctx_item(
            app,
            CtxLine {
                label: app.tr("t.resume"),
                live: paused,
                hl: true,
                danger: false,
                shortcut: None,
                chevron: false,
                msg: Some(Msg::TogglePause(id.clone(), false)),
            },
        ),
        ctx_item(
            app,
            CtxLine {
                label: app.tr("t.stop"),
                live: false,
                hl: false,
                danger: false,
                shortcut: None,
                chevron: false,
                msg: None,
            },
        ),
        rule(),
        ctx_item(
            app,
            CtxLine {
                label: app.tr("t.refresh-download-address"),
                live: false,
                hl: false,
                danger: false,
                shortcut: None,
                chevron: false,
                msg: None,
            },
        ),
        ctx_item(
            app,
            CtxLine {
                label: app.tr("t.remove"),
                live: true,
                hl: false,
                danger: true,
                shortcut: Some(app.tr("t.del")),
                chevron: false,
                msg: Some(Msg::CtxRemove(id.clone())),
            },
        ),
        ctx_item(
            app,
            CtxLine {
                label: app.tr("t.move-to-queue"),
                live: !app.src.settings().queues.is_empty(),
                hl: false,
                danger: false,
                shortcut: None,
                chevron: true,
                msg: Some(Msg::CtxQueue),
            },
        ),
        rule(),
        ctx_item(
            app,
            CtxLine {
                label: app.tr("t.properties"),
                live: true,
                hl: false,
                danger: false,
                shortcut: None,
                chevron: false,
                msg: Some(Msg::ShowItem(id.clone())),
            },
        ),
    ];
    items.shrink_to_fit();
    let card = Element::from(
        Container::new(col_of(items, 0.0))
            .width(Length::Fixed(252.0))
            .padding(7)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().card.into()),
                border: iced::border::rounded(13).width(1.0).color(pal().line),
                shadow: iced::Shadow {
                    color: Color::from_rgba(15.0 / 255.0, 30.0 / 255.0, 65.0 / 255.0, 0.20),
                    offset: iced::Vector::new(0.0, 20.0),
                    blur_radius: 50.0,
                },
                ..Default::default()
            }),
    );
    // Clamped to the window: a menu opened at the last row would otherwise hang off the edge.
    let max_x = (app.win_w - 252.0 - 8.0).max(8.0);
    let max_y = (app.win_h - 420.0).max(8.0);
    let px = x.min(max_x).max(8.0);
    let py = y.min(max_y).max(8.0);
    Element::from(
        Container::new(
            Container::new(card)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::Start)
                .align_y(Alignment::Start)
                .padding(iced::Padding {
                    top: py,
                    right: 0.0,
                    bottom: 0.0,
                    left: px,
                }),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        // A press anywhere on the page closes the menu, the way a menu anywhere does.
        .style(|_t: &Theme| container::Style {
            background: Some(Color::TRANSPARENT.into()),
            ..Default::default()
        }),
    )
}

fn menu_layer(app: &App) -> Element<'static, Msg> {
    let mut items: Vec<Element<'static, Msg>> = vec![
        menu_group(app, "t.tasks"),
        menu_rich(app, "t.add-url-ctrl-m", Some(Msg::AddUrl)),
        menu_line(app, "t.add-torrent-magnet", None, Some(Msg::AddTorrent)),
        menu_line(app, "t.grab-video-from-page", None, Some(Msg::AddVideo)),
        menu_rich(app, "t.scheduler-ctrl-q", Some(Msg::Scheduler)),
        menu_rule(),
        menu_group(app, "t.file"),
        menu_line(app, "t.export-list-a72list", None, Some(Msg::PickOpen(2))),
        menu_line(app, "t.export-ef2", None, Some(Msg::PickOpen(3))),
        menu_line(app, "t.import-list", None, Some(Msg::PickOpen(0))),
        menu_rule(),
        menu_group(app, "t.downloads"),
        menu_line(app, "t.resume-all", None, Some(Msg::ResumeAll)),
        menu_line(app, "t.pause-all", None, Some(Msg::PauseAll)),
        menu_line(app, "t.clear-completed", None, Some(Msg::ClearDone)),
        menu_line(app, "t.retry-failed", None, Some(Msg::RetryFailed)),
        menu_rule(),
        menu_group(app, "t.view"),
        menu_line(app, "t.layout-cards", None, Some(Msg::ToggleLayout)),
        menu_line(
            app,
            "t.mini-monitor",
            None,
            Some(Msg::MiniMon(!app.minimon)),
        ),
        menu_line(app, "t.statistics", None, Some(Msg::OpenStats)),
        menu_line(app, "t.themes", None, Some(Msg::MenuPick(7))),
        menu_rich(app, "t.looks-10-modes", Some(Msg::MenuPick(7))),
        menu_line(app, "t.language-2", None, Some(Msg::LangSub(!app.langsub))),
    ];
    if app.langsub {
        // index.html .langsub: the same list the Language page offers, indented under the
        // Language line, with the pack in use marked and the page itself at the foot.
        let mut sub: Vec<Element<'static, Msg>> = vec![menu_group(app, "t.language")];
        for l in app.catalog.menu() {
            // The name only: a coverage figure after an Arabic name reorders under bidi, and
            // the Language page is where coverage is read.
            let on = l.code == app.lang;
            let label = if on {
                format!("\u{2713}  {}", l.native)
            } else {
                l.native.clone()
            };
            sub.push(menu_text(app, label, None, Some(Msg::Lang(l.code.clone()))));
        }
        sub.push(menu_rule());
        sub.push(menu_line(
            app,
            "t.all-languages-packs",
            None,
            Some(Msg::MenuPick(6)),
        ));
        items.push(Element::from(Container::new(col_of(sub, 2.0)).padding(
            iced::Padding {
                top: 0.0,
                right: 4.0,
                bottom: 4.0,
                left: 12.0,
            },
        )));
    }
    items.push(menu_rule());

    items.push(menu_group(app, "t.help"));
    items.push(menu_line(
        app,
        "t.check-for-updates",
        None,
        Some(Msg::CheckUpdates),
    ));
    // The reference's Help group carries the CLI reference above About (index.html:1216-1217).
    items.push(menu_line(
        app,
        "t.headless-cli-reference",
        None,
        Some(Msg::OpenCli),
    ));
    items.push(menu_line(
        app,
        "t.about-afraim72",
        None,
        Some(Msg::OpenAbout),
    ));

    // index.html .appmenu: 264px wide, radius 14, padding 8, top 58, and the menu sits on the
    // side the reading direction starts from.
    let mut pad = iced::Padding::ZERO;
    pad.top = 56.0;
    if app.rtl() {
        pad.right = 14.0;
    } else {
        pad.left = 14.0;
    }
    Element::from(
        Container::new(
            Container::new(Element::from(
                // index.html .appmenu: overflow-y auto under max-height calc(100vh - 130px).
                scrollable(Element::from(col_of(items, 0.0))).height(Length::Fill),
            ))
            .width(Length::Fixed(264.0))
            .max_height(620.0)
            .padding(8)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().card.into()),
                border: iced::border::rounded(14).width(1.0).color(pal().line),
                shadow: card_shadow(),
                ..Default::default()
            }),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(pad)
        .align_x(if app.rtl() {
            Alignment::End
        } else {
            Alignment::Start
        })
        .align_y(Alignment::Start),
    )
}

// ---------------------------------------------------------------------------
// Statistics (index.html #dlg-stats): the engine's five counters, and a dash
// wherever the engine carries nothing
// ---------------------------------------------------------------------------

/// Seconds since `bootAt` (RFC 3339, e.g. "2026-12-09T11:05:12+00:00"), or None when the
/// engine sent something this does not understand: an unreadable stamp is a dash, never a
/// guess at the uptime.
fn uptime_secs(boot_at: &str) -> Option<u64> {
    if boot_at.len() < 19 {
        return None;
    }
    let n = |a: usize, z: usize| boot_at.get(a..z)?.parse::<i64>().ok();
    let (y, mo, d) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    let (h, mi, s) = (n(11, 13)?, n(14, 16)?, n(17, 19)?);
    // days from the civil epoch, so the arithmetic needs no calendar library.
    let yy = if mo <= 2 { y - 1 } else { y };
    let era = if yy >= 0 { yy } else { yy - 399 } / 400;
    let yoe = yy - era * 400;
    let mp = (mo + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let mut stamp = days * 86_400 + h * 3600 + mi * 60 + s;
    let tail = &boot_at[19..];
    if let Some(idx) = tail.find(['+', '-']) {
        let sign = if tail.as_bytes()[idx] == b'-' { -1 } else { 1 };
        let oh = tail.get(idx + 1..idx + 3)?.parse::<i64>().ok()?;
        let om = tail.get(idx + 4..idx + 6)?.parse::<i64>().ok()?;
        stamp -= sign * (oh * 3600 + om * 60);
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs() as i64;
    Some((now - stamp).max(0) as u64)
}

/// Catalogue values sometimes carry the page's own markup (`<span class="dot">`,
/// `<div class="ct-row">`). The native view draws those elements itself, so it reads the same
/// words with the tags dropped and the basic entities decoded: the text is the catalogue's,
/// only the page's markup is not carried across.
fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut inside = false;
    for ch in s.chars() {
        match ch {
            '<' => inside = true,
            '>' => inside = false,
            _ if !inside => out.push(ch),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
}

/// Days since 1970-01-01 to a civil date (Howard Hinnant's `civil_from_days`).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// A civil date to days since 1970-01-01 (Hinnant's `days_from_civil`).
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The month `#stCal` draws, read off the engine's own clock: `bootAt` is an RFC 3339 stamp,
/// so it carries the machine's UTC offset and the local date follows from it plus the session
/// uptime. No time-zone table is guessed and nothing is read from the host's locale.
struct Cal {
    year: i64,
    month: u32,
    today: u32,
    /// Weekday of the 1st, Sunday = 0, exactly as `new Date(y, m, 1).getDay()` reads it.
    first_wd: u32,
    days: u32,
}

fn month_calendar(boot_at: &str, uptime: u64) -> Option<Cal> {
    let (date, rest) = boot_at.split_once('T')?;
    let mut dparts = date.split('-');
    let y: i64 = dparts.next()?.parse().ok()?;
    let m: u32 = dparts.next()?.parse().ok()?;
    let d: u32 = dparts.next()?.parse().ok()?;
    let mut tparts = rest.split(':');
    let h: i64 = tparts.next()?.parse().ok()?;
    let mi: i64 = tparts.next()?.parse().ok()?;
    let sec_field = tparts.next()?;
    let sec_str: String = sec_field
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    let s: i64 = sec_str.parse().ok()?;
    let tail = &sec_field[sec_str.len()..];
    let offset: i64 = if let Some(z) = tail.strip_prefix('Z') {
        let _ = z;
        0
    } else {
        let sign = if tail.starts_with('-') { -1 } else { 1 };
        let body = tail.trim_start_matches(['+', '-']);
        let (oh, om) = body.split_once(':').unwrap_or((body, "0"));
        sign * (oh.parse::<i64>().ok()? * 3600 + om.parse::<i64>().ok()? * 60)
    };
    let local = days_from_civil(y, m, d) * 86_400 + h * 3600 + mi * 60 + s - offset + uptime as i64;
    let day = local.div_euclid(86_400);
    let (cy, cm, cd) = civil_from_days(day);
    let first = days_from_civil(cy, cm, 1);
    let next = if cm == 12 {
        days_from_civil(cy + 1, 1, 1)
    } else {
        days_from_civil(cy, cm + 1, 1)
    };
    Some(Cal {
        year: cy,
        month: cm,
        today: cd,
        first_wd: (first + 4).rem_euclid(7) as u32,
        days: (next - first) as u32,
    })
}

/// A cell's figure sits at the line's start, which is the right edge inside RTL.
fn lead(app: &App, child: Element<'static, Msg>) -> Element<'static, Msg> {
    Element::from(
        Container::new(child)
            .width(Length::Fill)
            .align_x(if app.rtl() {
                Alignment::End
            } else {
                Alignment::Start
            }),
    )
}

/// `.sess` — one cell of the session bar: the figure over its label.
fn sess_cell(app: &App, value: String, key: &str) -> Element<'static, Msg> {
    Element::from(
        Container::new(col_of(
            vec![
                lead(app, bold(value, 14.0, pal().acc_ink)),
                lead(app, micro(app.tr(key))),
            ],
            2.0,
        ))
        .width(Length::Fill)
        .padding([8, 10])
        .style(|_t: &Theme| container::Style {
            background: Some(pal().acc_soft.into()),
            border: iced::border::rounded(r_md()).width(1.0).color(pal().line),
            ..Default::default()
        }),
    )
}

/// One `#stCats` row: the category's name, its bar, its count.
fn cat_row(app: &App, name: &str, n: u64, max: u64) -> Element<'static, Msg> {
    row_of(
        order(
            app.rtl(),
            vec![
                fixed(
                    txt_c(name_for(app, NameSpace::Category, name), 11.5, pal().txt2),
                    88.0,
                ),
                wide(pbar(n as f32 / max as f32)),
                fixed(txt_c(n.to_string(), 11.5, pal().acc_ink), 28.0),
            ],
        ),
        8.0,
    )
}

/// `.statcard` — a value over its label, with the chip that says where the value would come
/// from. The value is passed in so the dash is the caller's, never a number this view made up.
fn stat_card(app: &App, value: String, label_key: &str, chip_key: &str) -> Element<'static, Msg> {
    let label = row_of(
        order(
            app.rtl(),
            vec![
                micro(app.tr(label_key)),
                chip_xs(app.tr(chip_key), 18.0, 9.5, app.rtl()),
            ],
        ),
        6.0,
    );
    Element::from(
        Container::new(col_of(
            vec![
                lead(app, bold(value, 18.0, pal().acc_ink)),
                lead(app, label),
            ],
            2.0,
        ))
        .width(Length::Fill)
        .padding([10, 12])
        .style(|_t: &Theme| container::Style {
            background: Some(pal().card.into()),
            border: iced::border::rounded(r_md()).width(1.0).color(pal().line),
            ..Default::default()
        }),
    )
}

/// A chip at the size the cards and the mini rows use (`.chip` with its inline override).
fn chip_xs(label: String, height: f32, size: f32, rtl: bool) -> Element<'static, Msg> {
    // Inside RTL the cards and the mini rows keep their chips LTR-isolated (index.html:351-352).
    let label = if rtl { ltr_run(&label) } else { label };
    Element::from(
        Container::new(txt_c(label, size, pal().txt2))
            .height(Length::Fixed(height))
            .padding([0, 8])
            .align_y(Alignment::Center)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().chip_bg.into()),
                border: iced::border::rounded(999),
                ..Default::default()
            }),
    )
}

/// `.minirow` — a 92px label, the track, the value and its chip. The bar is at zero because
/// the engine sends neither the disk nor the quota figure, which is why the value is a dash.
fn mini_row(app: &App, label_key: &str, chip_key: &str, top: f32) -> Element<'static, Msg> {
    let bar = Element::from(progress_bar(0.0..=1.0, 0.0).girth(8.0).style(|_t: &Theme| {
        progress_bar::Style {
            background: pal().track.into(),
            bar: pal().acc.into(),
            border: iced::border::rounded(99),
        }
    }));
    Element::from(
        Container::new(row_of(
            order(
                app.rtl(),
                vec![
                    // 92px is the markup width, but at the page's .14em tracking the
                    // label needs a little more room to stay on one line.
                    fixed(micro(app.tr(label_key)), 112.0),
                    wide(bar),
                    bold("—".to_string(), 12.0, pal().txt),
                    chip_xs(app.tr(chip_key), 16.0, 9.0, app.rtl()),
                ],
            ),
            10.0,
        ))
        .padding([top, 0.0]),
    )
}

fn stats_panel(
    app: &App,
    head_key: &str,
    right: Element<'static, Msg>,
    body: Vec<Element<'static, Msg>>,
) -> Element<'static, Msg> {
    let head = row_of(
        order(
            app.rtl(),
            vec![bold(app.tr(head_key), 12.5, pal().txt), filler(), right],
        ),
        6.0,
    );
    let mut kids = vec![head];
    kids.extend(body);
    Element::from(
        Container::new(col_of(kids, 7.0))
            .width(Length::Fill)
            .padding([8, 10])
            .style(|_t: &Theme| container::Style {
                background: Some(pal().card.into()),
                border: iced::border::rounded(r_md()).width(1.0).color(pal().line),
                ..Default::default()
            }),
    )
}

/// `#stCal` (index.html:4291 renderStCal): the shipped calendar is the current month, seven
/// columns, the weekday initials from the catalogue, a blank cell per leading day, a dash for
/// every day the engine has no figure for, and today's cell carrying the session's own figure.
/// The month name is the one piece the catalogue has no key for, so the head shows the month
/// as the number it is rather than an English word in an Arabic dialog.
fn month_panel(
    app: &App,
    stats: Option<&serde_json::Value>,
    bytes: Option<u64>,
    dash: &str,
) -> Element<'static, Msg> {
    let cal = stats
        .and_then(|v| v.get("bootAt"))
        .and_then(|v| v.as_str())
        .and_then(|b| month_calendar(b, uptime_secs(b).unwrap_or(0)));
    let Some(cal) = cal else {
        return stats_panel(
            app,
            "t.this-month-volume",
            txt_c(dash.to_string(), 11.0, pal().txt3),
            Vec::new(),
        );
    };
    let head_right = ltr_run(&format!("{}-{:02}", cal.year, cal.month));
    let names = [
        "t.cal-su", "t.cal-mo", "t.cal-tu", "t.cal-we", "t.cal-th", "t.cal-fr", "t.cal-sa",
    ];
    let mut grid: Vec<Element<'static, Msg>> = Vec::new();
    let mut heads: Vec<Element<'static, Msg>> = names.iter().map(|k| cal_head(app.tr(k))).collect();
    if app.rtl() {
        heads.reverse();
    }
    grid.push(row_of(heads, 3.0));
    let today_figure = if stats.is_some() {
        bytes.map(fmt_size).unwrap_or_else(|| dash.to_string())
    } else {
        dash.to_string()
    };
    let mut weeks: Vec<Vec<Element<'static, Msg>>> = Vec::new();
    let mut week: Vec<Element<'static, Msg>> = Vec::new();
    for _ in 0..cal.first_wd {
        push_cell(&mut week, &mut weeks, cal_cell(None, None, false));
    }
    for d in 1..=cal.days {
        let cell = if d == cal.today {
            cal_cell(Some(d), Some(today_figure.clone()), true)
        } else {
            cal_cell(Some(d), Some(dash.to_string()), false)
        };
        push_cell(&mut week, &mut weeks, cell);
    }
    while !week.is_empty() {
        push_cell(&mut week, &mut weeks, cal_cell(None, None, false));
    }
    for mut row in weeks {
        if app.rtl() {
            row.reverse();
        }
        grid.push(row_of(row, 3.0));
    }
    stats_panel(
        app,
        "t.this-month-volume",
        txt_c(head_right, 11.0, pal().txt3),
        vec![col_of(grid, 3.0)],
    )
}

/// One cell into the current week, flushing a full seven into the month grid.
fn push_cell(
    week: &mut Vec<Element<'static, Msg>>,
    weeks: &mut Vec<Vec<Element<'static, Msg>>>,
    cell: Element<'static, Msg>,
) {
    week.push(cell);
    if week.len() == 7 {
        weeks.push(std::mem::take(week));
    }
}

/// `.cal .ch` — one weekday initial.
fn cal_head(label: String) -> Element<'static, Msg> {
    Element::from(
        Container::new(txt_c(label.to_uppercase(), 9.0, pal().txt3))
            .width(Length::FillPortion(1))
            .height(Length::Fixed(14.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center),
    )
}

/// `.cal .cd` — a day cell: the number, then the figure or the dash that says there is none.
fn cal_cell(day: Option<u32>, figure: Option<String>, today: bool) -> Element<'static, Msg> {
    let (bg, border, ink) = if day.is_none() {
        (None, Color::TRANSPARENT, pal().txt3)
    } else if today {
        (
            Some(pal().acc_soft),
            Color::from_rgba(0.72, 0.83, 0.97, 1.0),
            pal().acc_ink,
        )
    } else {
        (Some(pal().card), pal().line, pal().txt3)
    };
    let mut kids: Vec<Element<'static, Msg>> = Vec::new();
    if let Some(d) = day {
        kids.push(txt_c(d.to_string(), 9.5, ink));
    }
    if let Some(f) = figure {
        let fig_ink = if today {
            ink
        } else {
            Color::from_rgba(0.47, 0.52, 0.61, 0.55)
        };
        kids.push(txt_c(ltr_run(&f), 9.5, fig_ink));
    }
    Element::from(
        Container::new(row_of(kids, 3.0))
            .width(Length::FillPortion(1))
            .height(Length::Fixed(20.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .padding([1, 2])
            .style(move |_t: &Theme| container::Style {
                background: bg.map(Into::into),
                border: iced::border::rounded(6).width(1.0).color(border),
                ..Default::default()
            }),
    )
}

/// A filter chip at the run log's size: 20px tall, 10px type, navy when selected.
fn chip_sm(app: &App, key: &str, on: bool) -> Element<'static, Msg> {
    let (bg, fg) = if on {
        (pal().navy, Color::WHITE)
    } else {
        (pal().chip_bg, pal().txt2)
    };
    Element::from(
        Container::new(txt_c(app.tr(key), 10.0, fg))
            .height(Length::Fixed(20.0))
            .padding([0, 9])
            .align_y(Alignment::Center)
            .style(move |_t: &Theme| container::Style {
                background: Some(bg.into()),
                border: iced::border::rounded(999),
                ..Default::default()
            }),
    )
}

fn stats_dialog(app: &App) -> Element<'static, Msg> {
    let stats = app.stats.as_ref();
    let field = |k: &str| stats.and_then(|v| v.get(k).cloned());
    let bytes = field("sessionReceivedBytes").and_then(|v| v.as_u64());
    let rate = field("speedBps").and_then(|v| v.as_u64());
    let n_of = |k: &str| {
        field("itemsByState")
            .and_then(|v| v.get(k).and_then(|n| n.as_u64()))
            .unwrap_or(0)
    };
    // bridge-real.js:1739 — `#stActive` is "downloading / queued", those two counters and
    // nothing else.
    let active = n_of("downloading");
    let queued = n_of("queued");
    let live = stats.is_some();
    // bridge-real.js:1747 — h:mm:ss, the hours only when there are hours.
    let run = field("bootAt")
        .and_then(|v| v.as_str().map(str::to_string))
        .and_then(|s| uptime_secs(&s))
        .map(|s| {
            let (h, m, sec) = (s / 3600, (s % 3600) / 60, s % 60);
            if h > 0 {
                format!("{h}:{m:02}:{sec:02}")
            } else {
                format!("{m:02}:{sec:02}")
            }
        })
        .unwrap_or_else(|| "—".to_string());
    // The dash is the page's own convention: it prints one wherever the engine carries no
    // figure, and says so in the footnote rather than filling the gap.
    let dash = "—".to_string();

    let head = row_of(
        order(
            app.rtl(),
            vec![
                fixed(
                    Element::from(
                        Container::new(Element::from(
                            canvas::Canvas::new(NavIcon {
                                kind: 9,
                                color: pal().acc,
                            })
                            .width(Length::Fixed(20.0))
                            .height(Length::Fixed(20.0)),
                        ))
                        .width(Length::Fixed(46.0))
                        .height(Length::Fixed(46.0))
                        .align_x(Alignment::Center)
                        .align_y(Alignment::Center)
                        .style(|_t: &Theme| container::Style {
                            background: Some(c(0xE9, 0xF1, 0xFE).into()),
                            border: iced::border::rounded(12),
                            ..Default::default()
                        }),
                    ),
                    46.0,
                ),
                gap(12.0),
                wide(col_of(
                    vec![
                        bold(app.tr("t.statistics"), 15.0, pal().txt),
                        // The shipped markup's line, now a catalogue key in all fourteen
                        // languages (i18n-v2 f657d2d), so there is no English fallback left.
                        txt_c(
                            app.tr(
                                "t.engine-counters-all-time-totals-this-session-and-the-run-log",
                            ),
                            11.0,
                            pal().txt3,
                        ),
                    ],
                    2.0,
                )),
                Element::from(
                    mouse_area(Element::from(
                        Container::new(txt_c("✕", 13.0, pal().txt3))
                            .width(Length::Fixed(26.0))
                            .height(Length::Fixed(26.0))
                            .align_x(Alignment::Center)
                            .align_y(Alignment::Center),
                    ))
                    .on_press(Msg::CloseDialog),
                ),
            ],
        ),
        0.0,
    );

    // `.statgrid` — the three all-time cards (web-assets index.html:1457). statsGet carries
    // none of these fields, so the value is the page's dash and the card says where the
    // number would come from; the shipped app paints the same dash.
    let cards = row_of(
        order(
            app.rtl(),
            vec![
                wide(stat_card(
                    app,
                    dash.clone(),
                    "t.all-time-downloaded",
                    "t.from-the-engine",
                )),
                wide(stat_card(
                    app,
                    dash.clone(),
                    "t.all-time-uploaded",
                    "t.from-the-engine",
                )),
                wide(stat_card(
                    app,
                    dash.clone(),
                    "t.completed-items",
                    "t.from-the-engine",
                )),
            ],
        ),
        10.0,
    );

    let session = row_of(
        order(
            app.rtl(),
            vec![
                wide(sess_cell(
                    app,
                    bytes.map(fmt_size).unwrap_or_else(|| dash.clone()),
                    "t.session-down",
                )),
                // statsGet carries no upload counter and no ratio (download_engine.rs:2816),
                // so these two read the dash exactly as the page's own renderer does.
                wide(sess_cell(app, dash.clone(), "t.session-up")),
                wide(sess_cell(app, dash.clone(), "t.share-ratio")),
                wide(sess_cell(app, run, "t.running-time")),
                wide(sess_cell(
                    app,
                    if live {
                        format!("{active} / {queued}")
                    } else {
                        dash.clone()
                    },
                    "t.active-now",
                )),
            ],
        ),
        10.0,
    );

    let curve_head = row_of(
        order(
            app.rtl(),
            vec![
                micro(app.tr("t.throughput-last-60-s-live")),
                filler(),
                txt_c(
                    match rate {
                        Some(b) if b > 0 => format!("{:.1} MB/s", b as f64 / 1_048_576.0),
                        _ => dash.clone(),
                    },
                    11.0,
                    pal().txt3,
                ),
            ],
        ),
        6.0,
    );
    let curve = col_of(
        vec![
            curve_head,
            Element::from(
                canvas::Canvas::new(Spark {
                    samples: app.spd_hist.clone(),
                })
                .width(Length::Fill)
                .height(Length::Fixed(44.0)),
            ),
            mini_row(app, "t.disk-downloads", "t.from-the-engine", 7.0),
            mini_row(app, "t.queue-quota", "t.90-safe", 5.0),
        ],
        7.0,
    );
    let curve_card = Element::from(
        Container::new(curve)
            .width(Length::Fill)
            .padding([8, 10])
            .style(|_t: &Theme| container::Style {
                background: Some(pal().card.into()),
                border: iced::border::rounded(r_md()).width(1.0).color(pal().line),
                ..Default::default()
            }),
    );

    // `#stCats` under a "By category" head (web-assets index.html:1476), fed from the
    // categories the interface itself carries, each bar scaled to the largest count.
    let cats = app.src.categories();
    let total: u64 = cats.iter().map(|(_, n)| *n).sum();
    let max = cats.iter().map(|(_, n)| *n).max().unwrap_or(0).max(1);
    let mut rows: Vec<Element<'static, Msg>> = Vec::new();
    for (name, n) in &cats {
        rows.push(cat_row(app, name, *n, max));
    }
    if rows.is_empty() {
        rows.push(txt_c(plain(&app.tr("t.empty-cats")), 10.5, pal().txt3));
    }
    let by_cat = stats_panel(
        app,
        "t.by-category",
        txt_c(
            if cats.is_empty() {
                dash.clone()
            } else {
                total.to_string()
            },
            11.0,
            pal().txt3,
        ),
        rows,
    );

    let month = month_panel(app, stats, bytes, &dash);

    // The run log's filter chips: 20px tall at 10px, the selected one in navy
    // (web-assets index.html:1479 and .chip.on).
    let chips = row_of(
        order(
            app.rtl(),
            vec![
                chip_sm(app, "t.all", true),
                chip_sm(app, "t.downloads", false),
                chip_sm(app, "t.torrents", false),
                chip_sm(app, "t.system", false),
            ],
        ),
        5.0,
    );

    // `#stLogWrap .ct-head` — three columns, 62px / 1fr / 190px (index.html:1150).
    let log_head = row_of(
        order(
            app.rtl(),
            vec![
                fixed(txt_c(app.tr("t.time"), 10.5, pal().txt3), 62.0),
                wide(txt_c(app.tr("t.event"), 10.5, pal().txt3)),
                fixed(txt_c(app.tr("t.channel"), 10.5, pal().txt3), 190.0),
            ],
        ),
        10.0,
    );
    let log_head = Element::from(
        Container::new(log_head)
            .width(Length::Fill)
            .height(Length::Fixed(32.0))
            .padding([0, 12])
            .align_y(Alignment::Center)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().surface3.into()),
                border: iced::border::rounded(0).width(0.0),
                ..Default::default()
            }),
    );
    // `#stLog` is 96px of engine-written rows. The app keeps no run log of its own, so the
    // body carries the page's own empty row (`#stLog` innerHTML fallback) and nothing else.
    let empty_row = row_of(
        order(
            app.rtl(),
            vec![
                fixed(txt_c("—", 10.5, pal().txt3), 62.0),
                wide(txt_c(
                    plain(&app.tr("t.no-events-yet-they-log-as-they-really-happen"))
                        .trim_start_matches('—')
                        .trim()
                        .to_string(),
                    10.5,
                    pal().txt3,
                )),
                fixed(txt_c("", 10.5, pal().txt3), 190.0),
            ],
        ),
        10.0,
    );
    let log_body = Element::from(
        Container::new(empty_row)
            .width(Length::Fill)
            .height(Length::Fixed(96.0))
            .padding([6, 12]),
    );
    let runlog = stats_panel(
        app,
        "t.run-log-this-session",
        chips,
        vec![log_head, log_body],
    );

    let duo = |a: Element<'static, Msg>, b: Element<'static, Msg>| {
        row_of(order(app.rtl(), vec![wide(a), wide(b)]), 10.0)
    };

    let body = Element::from(
        Container::new(col_of(
            vec![
                cards,
                session,
                duo(curve_card, by_cat),
                duo(month, runlog),
                txt_c(
                    app.tr("t.every-number-on-this-screen-comes-from-the-engin"),
                    11.0,
                    pal().txt3,
                ),
            ],
            9.0,
        ))
        .width(Length::Fill),
    );

    let footer = row_of(
        order(
            app.rtl(),
            vec![
                dot(),
                gap(6.0),
                txt_c(
                    app.tr("t.counters-from-the-engine-empty-until-it-answers"),
                    10.5,
                    pal().txt3,
                ),
                filler(),
                btn_off(app.tr("t.reset-session")),
                btn(app.tr("t.ok"), true, Msg::CloseDialog),
            ],
        ),
        8.0,
    );

    // `.dialog.statsdlg{width:1000px;height:648px}` (index.html:1133)
    Element::from(
        Container::new(col_of(vec![head, hline(), body, hline(), footer], 12.0))
            .width(Length::Fixed(1000.0))
            .padding(16)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().card.into()),
                border: iced::border::rounded(R_LG).width(1.0).color(pal().line),
                shadow: iced::Shadow {
                    color: Color::from_rgba(15.0 / 255.0, 30.0 / 255.0, 65.0 / 255.0, 0.24),
                    offset: iced::Vector::new(0.0, 18.0),
                    blur_radius: 44.0,
                },
                ..Default::default()
            }),
    )
}

fn theme_of(_app: &App) -> Theme {
    Theme::Light
}

fn subscription(_app: &App) -> Subscription<Msg> {
    Subscription::batch(vec![
        iced::time::every(std::time::Duration::from_millis(1000)).map(|_| Msg::Tick),
        iced::time::every(std::time::Duration::from_millis(200)).map(|_| Msg::DrainShell),
        iced::window::close_requests().map(Msg::CloseRequested),
        // The layout answers the window it is given, so it has to hear the window change.
        iced::window::resize_events().map(|(_id, size)| Msg::WinSize(size.width, size.height)),
        // index.html app.js:1020: Del asks for the selected download's remove dialog. The
        // reference also refuses to fire while a field has focus; this build cannot see focus
        // here, so it fires whenever something is selected and no dialog is open - recorded in
        // KNOWN-DIFFERENCES.
        iced::keyboard::listen().map(Msg::Key),
        // The context menu opens where the pointer is, and mouse_area reports the press
        // without its position, so the position is kept from the cursor events.
        iced::event::listen_with(|event, _status, _id| match event {
            iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
                Some(Msg::Cursor(position.x, position.y))
            }
            _ => None,
        }),
    ])
}

/// A count with the noun form the language asks for, as tr_n resolves it. Free-standing so a
/// test can run the same chain against the built catalogue without an App.
///
/// The catalogue carries one form per CLDR category as `<base>.zero`, `.one`, `.two`, `.few`,
/// `.many`, `.other`; the base key itself is the flat word. The order is fixed here, not in
/// the packs: this language's form for the category, then this language's `other`, then this
/// language's flat word as "{n} {flat}", then English's form for the category, then English's
/// `other`, then English's flat word. A pack carries only the categories its language uses,
/// so no step may assume a form exists, and the count alone is painted only if nothing at all
/// is found - which is a bare number with no word beside it, the shape a missing key takes.
fn counted(cat: &Catalog, lang: &str, base: &str, n: u64) -> String {
    let category = plural_category(lang, n);
    let chain = [
        (lang, format!("{base}.{category}"), true),
        (lang, format!("{base}.other"), true),
        (lang, base.to_string(), false),
        ("en", format!("{base}.{category}"), true),
        ("en", format!("{base}.other"), true),
        ("en", base.to_string(), false),
    ];
    for (language, key, counted) in chain {
        let Some(s) = cat.exact(language, &key) else {
            continue;
        };
        if s.contains("{0}") {
            return fill(&s, &[("{0}", &n.to_string())]);
        }
        return if counted { s } else { format!("{n} {s}") };
    }
    n.to_string()
}

/// The window size, overridable so a screenshot can be rendered at the reference width.
/// The height a screen may paint in: the window, less the page padding (24 top and
/// bottom), the title bar (54) and the command bar row (46).
/// The CLDR plural category for a count, for the languages this build offers. Only integer
/// rules: every count in this interface is an integer, so the fraction cases CLDR also states
/// for these languages cannot arise and are not written here.
fn plural_category(lang: &str, n: u64) -> &'static str {
    let l = lang.split(['-', '_']).next().unwrap_or(lang);
    match l {
        // one: exactly 1.
        "en" | "de" | "nl" | "sv" | "tr" => {
            if n == 1 {
                "one"
            } else {
                "other"
            }
        }
        // Hindi puts 0 with 1 in the one category.
        "hi" => {
            if n <= 1 {
                "one"
            } else {
                "other"
            }
        }
        // Chinese has no one at all: other is the whole table.
        "zh" => "other",
        // Arabic: six categories, decided on the last two digits.
        "ar" => match n {
            0 => "zero",
            1 => "one",
            2 => "two",
            _ => match n % 100 {
                3..=10 => "few",
                11..=99 => "many",
                _ => "other",
            },
        },
        // Czech: one, few for 2-4, other for 0 and 5 and up.
        "cs" => match n {
            1 => "one",
            2..=4 => "few",
            _ => "other",
        },
        // Polish and Russian share a shape: one for 1, few for 2-4 but not 12-14, many for the
        // rest, 0 included. Neither reaches other for an integer.
        "pl" | "ru" => match n {
            1 => "one",
            _ => match n % 10 {
                2..=4 if !(12..=14).contains(&(n % 100)) => "few",
                _ => "many",
            },
        },
        // French puts 0 with 1; Spanish and Italian do not. All three declare many, but only
        // from a million up, which no count in this interface reaches.
        "fr" => {
            if n <= 1 {
                "one"
            } else if n >= 1_000_000 {
                "many"
            } else {
                "other"
            }
        }
        "es" | "it" => {
            if n == 1 {
                "one"
            } else if n >= 1_000_000 {
                "many"
            } else {
                "other"
            }
        }
        _ => "other",
    }
}

fn content_height(app: &App) -> f32 {
    // The harness can pin this to a small number: content must then stop exactly at that
    // line with the bar still at the bottom, which is how the clip is proved rather than
    // described. Debug builds only, so a shipped binary cannot take a height from the
    // environment.
    #[cfg(debug_assertions)]
    if let Some(v) = App::proof_hook_var("AFRAIM72_CLIP_TEST") {
        if let Ok(h) = v.parse::<f32>() {
            return h;
        }
    }
    // The band a screen may paint in is the window it was actually given, less the title bar
    // and the command bar. It is the live height, not the reference's 900: a window that opens
    // smaller than 900 must shrink the band, or the bar is pushed out of the window and the
    // last card is cut. The narrow title bar takes an extra line. No page padding comes off
    // here: the page fills the window, and its own 18px padding lives inside this band.
    let narrow = if app.win_w < NARROW_W { 40.0 } else { 0.0 };
    (app.win_h - 54.0 - 46.0 - 18.0 - narrow).max(0.0)
}

/// The smallest window the layout stays readable in: the tab row still fits its pills, the
/// three hero cards still sit side by side, and the command bar keeps its row. Below this the
/// window is refused rather than allowed to cut its own content.
const MIN_SIZE: (f32, f32) = (900.0, 600.0);

/// The width below which the shell switches to its narrow arrangement: the tab row scrolls, the
/// hero cards stack and the card grid drops to two columns.
const NARROW_W: f32 = 1120.0;

/// The width below which the card grid drops to a single column.
const TINY_W: f32 = 900.0;

/// A label that cannot fit its line is shortened with an ellipsis, never cut mid-glyph and
/// never dropped: a name the person cannot read is worse than a name that ends in a dot.
fn ellipsis(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('\u{2026}');
    out
}

/// How many characters a card can show in its name or host before it has to shorten them: the
/// card's own width, less what the badge, the control and the padding take, divided by the
/// average glyph. It is a budget, not a measurement, which is why the label also ends in an
/// ellipsis rather than being cut by the layout.
fn card_chars(app: &App, per_char: f32, reserved: f32) -> usize {
    let cols: f32 = if app.win_w < TINY_W {
        1.0
    } else if app.win_w < NARROW_W {
        2.0
    } else {
        3.0
    };
    let page = app.win_w - 48.0 - 46.0 - (cols - 1.0) * 12.0;
    let card_w = page / cols;
    (((card_w - reserved) / per_char).max(6.0)) as usize
}

/// The harness's fixture scene. Debug builds only: a release build has no fixture scene and
/// the environment cannot ask for one.
#[cfg(debug_assertions)]
fn scene_fixture() -> bool {
    std::env::var("AFRAIM72_SCENE").is_ok()
}

/// A release build never paints the fixture scene.
#[cfg(not(debug_assertions))]
fn scene_fixture() -> bool {
    false
}

fn window_size() -> [f32; 2] {
    let Ok(v) = window_size_override() else {
        return [1440.0, 900.0];
    };
    let mut it = v.split('x');
    match (
        it.next().and_then(|w| w.parse::<f32>().ok()),
        it.next().and_then(|h| h.parse::<f32>().ok()),
    ) {
        (Some(w), Some(h)) => [w, h],
        _ => [1440.0, 900.0],
    }
}

/// The harness's window size, so a render can be taken at a chosen breakpoint. Debug builds
/// only: a release build has no override and the environment cannot set one.
#[cfg(debug_assertions)]
fn window_size_override() -> Result<String, std::env::VarError> {
    std::env::var("AFRAIM72_WINDOW")
}

/// A release build reads no window size from the environment.
#[cfg(not(debug_assertions))]
fn window_size_override() -> Result<String, std::env::VarError> {
    Err(std::env::VarError::NotPresent)
}

pub fn run(
    src: Box<dyn Source>,
    catalog: Catalog,
    lang: String,
    theme: String,
    prefs: ShellPrefs,
    events: std::sync::mpsc::Receiver<ShellEvent>,
) -> iced::Result {
    if let Ok(mut cell) = BOOT.lock() {
        *cell = Some((src, catalog, lang, theme, prefs));
    }
    if let Ok(mut cell) = SHELL_EVENTS.lock() {
        *cell = Some(events);
    }
    let mut app = iced::application(App::boot, update, view)
        .title(|app: &App| app.window_title())
        .theme(theme_of)
        .subscription(subscription)
        .window(iced::window::Settings {
            size: iced::Size::new(window_size()[0], window_size()[1]),
            // Below this the tab row, the command bar and the cards stop being readable, so the
            // window refuses to go there instead of cutting its own content.
            min_size: Some(iced::Size::new(MIN_SIZE.0, MIN_SIZE.1)),
            visible: !prefs.start_hidden,
            ..Default::default()
        })
        .exit_on_close_request(!prefs.close_to_tray)
        .default_font(ui_font());
    // The Arabic and Hebrew faces travel in the binary, so they are registered before the
    // window opens and the first frame already draws them. The Latin face still comes from
    // the machine, which is the family the page asks for.
    for face in afraim72_fonts::ALL {
        app = app.font(face);
    }
    if let Some(bytes) = load_ui_font() {
        app = app.font(bytes);
    }
    app.run()
}

// ---------------------------------------------------------------------------
// Options (dlg-settings). Card 1100x706, rail 238px, main padding 18/20 and an
// 800px page measure, all from styles-screens.css:36-54.
// ---------------------------------------------------------------------------

/// The ten pages of the Options dialog, in the reference's order, with the
/// sub line the reference shows for each.
/// The page ids the dialog's own subtitle keys are built from (`t.set-sub-<id>`), in
/// SET_PAGES order. The reference keeps two different lines per page: the dialog header
/// names the screen (`#setSub`, index.html:2277), and the page body repeats the page's own
/// subtitle. They are not the same string and must not be painted from the same key.
const SET_PAGE_IDS: [&str; 10] = [
    "general",
    "connection",
    "downloads",
    "categories",
    "queues",
    "browser",
    "language",
    "appearance",
    "security",
    "rss",
];

const SET_PAGES: [(&str, &str); 10] = [
    ("t.general", "t.startup-tray-and-capture-behavior"),
    ("t.connection", "t.concurrency-protocol-behavior-and-proxy"),
    (
        "t.downloads",
        "t.safety-net-integrity-staging-and-disk-checks",
    ),
    (
        "t.categories",
        "t.each-category-has-its-own-folder-and-extensions",
    ),
    ("t.queues-scheduler", "t.defaults-for-all-queues"),
    (
        "t.browser-integration",
        "t.connector-2-5-chrome-edge-firefox",
    ),
    ("t.language", "set.language-sub"),
    (
        "t.appearance",
        "t.light-navy-themes-mini-monitor-rtl-mirror",
    ),
    (
        "t.security-tools",
        "t.dpapi-vault-video-engine-and-maintenance",
    ),
    (
        "t.rss",
        "t.smart-feeds-auto-downloader-rules-with-episode-f",
    ),
];

fn vline() -> Element<'static, Msg> {
    Element::from(
        Container::new(text(" "))
            .width(Length::Fixed(1.0))
            .height(Length::Fill)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().line.into()),
                ..Default::default()
            }),
    )
}

fn stroke(f: &mut canvas::Frame, path: canvas::Path, color: Color, w: f32) {
    f.stroke(
        &path,
        canvas::Stroke::default().with_color(color).with_width(w),
    );
}

/// The rail's marks, drawn as paths for the same reason the header icon is: a
/// typed glyph is a tofu box wherever the font lacks it.
struct NavIcon {
    kind: u8,
    color: Color,
}

impl canvas::Program<Msg> for NavIcon {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &iced::Renderer,
        _theme: &Theme,
        bounds: iced::Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut f = canvas::Frame::new(renderer, bounds.size());
        let (w, h) = (bounds.width, bounds.height);
        let mid = iced::Point::new(w / 2.0, h / 2.0);
        let col = self.color;
        let r = w.min(h) * 0.28;
        match self.kind {
            // gear: a hub with eight teeth, the reference's sprocket
            0 => {
                let ri = r * 1.05;
                let ro = r * 1.55;
                stroke(&mut f, canvas::Path::circle(mid, ri), col, 1.5);
                for i in 0..8 {
                    let a = i as f32 * std::f32::consts::FRAC_PI_4;
                    let (s, c) = a.sin_cos();
                    let p1 = iced::Point::new(mid.x + c * ri * 0.82, mid.y + s * ri * 0.82);
                    let p2 = iced::Point::new(mid.x + c * ro, mid.y + s * ro);
                    stroke(&mut f, canvas::Path::line(p1, p2), col, 1.6);
                }
            }
            // zap
            1 => {
                let p = canvas::Path::new(|b| {
                    b.move_to(iced::Point::new(w * 0.58, h * 0.06));
                    b.line_to(iced::Point::new(w * 0.24, h * 0.56));
                    b.line_to(iced::Point::new(w * 0.48, h * 0.56));
                    b.line_to(iced::Point::new(w * 0.40, h * 0.94));
                    b.line_to(iced::Point::new(w * 0.76, h * 0.44));
                    b.line_to(iced::Point::new(w * 0.52, h * 0.44));
                    b.close();
                });
                f.fill(&p, col);
            }
            // download: a shaft, a head and a tray
            2 => {
                stroke(
                    &mut f,
                    canvas::Path::line(
                        iced::Point::new(mid.x, h * 0.14),
                        iced::Point::new(mid.x, h * 0.60),
                    ),
                    col,
                    1.6,
                );
                let head = canvas::Path::new(|b| {
                    b.move_to(iced::Point::new(mid.x - w * 0.17, h * 0.42));
                    b.line_to(iced::Point::new(mid.x, h * 0.62));
                    b.line_to(iced::Point::new(mid.x + w * 0.17, h * 0.42));
                });
                stroke(&mut f, head, col, 1.6);
                stroke(
                    &mut f,
                    canvas::Path::new(|b| {
                        b.move_to(iced::Point::new(w * 0.18, h * 0.80));
                        b.line_to(iced::Point::new(w * 0.82, h * 0.80));
                    }),
                    col,
                    1.6,
                );
            }
            // grid: four cells
            3 => {
                for (dx, dy) in [(0.0f32, 0.0f32), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
                    f.fill_rectangle(
                        iced::Point::new(w * (0.14 + dx * 0.40), h * (0.14 + dy * 0.40)),
                        iced::Size::new(w * 0.30, h * 0.30),
                        col,
                    );
                }
            }
            // calendar: a frame, two hangers and a date line
            4 => {
                f.fill_rectangle(
                    iced::Point::new(w * 0.14, h * 0.24),
                    iced::Size::new(w * 0.72, h * 0.62),
                    col,
                );
                f.fill_rectangle(
                    iced::Point::new(w * 0.14, h * 0.42),
                    iced::Size::new(w * 0.72, h * 0.06),
                    pal().card,
                );
                for x in [0.34f32, 0.62] {
                    f.fill_rectangle(
                        iced::Point::new(w * x, h * 0.10),
                        iced::Size::new(w * 0.06, h * 0.22),
                        col,
                    );
                }
            }
            // globe: a disc with a meridian and a parallel
            5 => {
                stroke(&mut f, canvas::Path::circle(mid, r * 1.35), col, 1.5);
                stroke(
                    &mut f,
                    canvas::Path::line(
                        iced::Point::new(mid.x - r * 1.35, mid.y),
                        iced::Point::new(mid.x + r * 1.35, mid.y),
                    ),
                    col,
                    1.2,
                );
                stroke(&mut f, canvas::Path::circle(mid, r * 0.55), col, 1.2);
            }
            // language: two strokes and a bar, an A
            6 => {
                stroke(
                    &mut f,
                    canvas::Path::line(
                        iced::Point::new(w * 0.20, h * 0.84),
                        iced::Point::new(mid.x, h * 0.16),
                    ),
                    col,
                    1.7,
                );
                stroke(
                    &mut f,
                    canvas::Path::line(
                        iced::Point::new(mid.x, h * 0.16),
                        iced::Point::new(w * 0.80, h * 0.84),
                    ),
                    col,
                    1.7,
                );
                stroke(
                    &mut f,
                    canvas::Path::line(
                        iced::Point::new(w * 0.32, h * 0.60),
                        iced::Point::new(w * 0.68, h * 0.60),
                    ),
                    col,
                    1.5,
                );
            }
            // palette: a disc with three wells
            7 => {
                stroke(&mut f, canvas::Path::circle(mid, r * 1.4), col, 1.5);
                for (dx, dy) in [(-0.5f32, -0.35f32), (0.5, -0.35), (0.0, 0.45)] {
                    f.fill(
                        &canvas::Path::circle(
                            iced::Point::new(mid.x + dx * r, mid.y + dy * r),
                            r * 0.24,
                        ),
                        col,
                    );
                }
            }
            // shield
            8 => {
                let p = canvas::Path::new(|b| {
                    b.move_to(iced::Point::new(mid.x, h * 0.08));
                    b.line_to(iced::Point::new(w * 0.84, h * 0.26));
                    b.line_to(iced::Point::new(w * 0.80, h * 0.62));
                    b.line_to(iced::Point::new(mid.x, h * 0.94));
                    b.line_to(iced::Point::new(w * 0.20, h * 0.62));
                    b.line_to(iced::Point::new(w * 0.16, h * 0.26));
                    b.close();
                });
                stroke(&mut f, p, col, 1.5);
            }
            // rss: a dot and two arcs
            // 9: chart, three bars over a baseline (the reference's #i-chart)
            9 => {
                stroke(
                    &mut f,
                    canvas::Path::new(|b| {
                        b.move_to(iced::Point::new(w * 0.16, h * 0.86));
                        b.line_to(iced::Point::new(w * 0.84, h * 0.86));
                    }),
                    col,
                    1.5,
                );
                for (i, hh) in [0.32_f32, 0.50, 0.68].iter().enumerate() {
                    let x = w * (0.24 + i as f32 * 0.20);
                    f.fill(
                        &canvas::Path::rectangle(
                            iced::Point::new(x, h * (0.86 - hh)),
                            iced::Size::new(w * 0.12, h * hh),
                        ),
                        col,
                    );
                }
            }
            // magnet: the reference's #i-magnet, a U with two prongs
            10 => {
                let p = canvas::Path::new(|b| {
                    b.move_to(iced::Point::new(w * 0.24, h * 0.18));
                    b.line_to(iced::Point::new(w * 0.24, h * 0.52));
                    b.quadratic_curve_to(
                        iced::Point::new(w * 0.50, h * 0.80),
                        iced::Point::new(w * 0.76, h * 0.52),
                    );
                    b.line_to(iced::Point::new(w * 0.76, h * 0.18));
                });
                stroke(&mut f, p, col, 1.6);
                for x in [0.24_f32, 0.76] {
                    stroke(
                        &mut f,
                        canvas::Path::new(|b| {
                            b.move_to(iced::Point::new(w * x, h * 0.18));
                            b.line_to(iced::Point::new(w * x, h * 0.40));
                        }),
                        col,
                        3.0,
                    );
                }
            }
            // burger: the reference's #i-burger, three rules across the button
            13 => {
                for y in [0.26_f32, 0.5, 0.74] {
                    stroke(
                        &mut f,
                        canvas::Path::new(|b| {
                            b.move_to(iced::Point::new(w * 0.13, h * y));
                            b.line_to(iced::Point::new(w * 0.87, h * y));
                        }),
                        col,
                        1.7,
                    );
                }
            }
            // logo: the reference's #i-logo, a thick accent chevron with the up arrow inside
            14 => {
                stroke(
                    &mut f,
                    canvas::Path::new(|b| {
                        b.move_to(iced::Point::new(w * 0.08, h * 0.94));
                        b.line_to(iced::Point::new(w * 0.5, h * 0.08));
                        b.line_to(iced::Point::new(w * 0.92, h * 0.94));
                    }),
                    col,
                    w * 0.17,
                );
                f.fill(
                    &canvas::Path::rectangle(
                        iced::Point::new(w * 0.44, h * 0.40),
                        iced::Size::new(w * 0.12, h * 0.26),
                    ),
                    col,
                );
                f.fill(
                    &canvas::Path::new(|b| {
                        b.move_to(iced::Point::new(w * 0.5, h * 0.88));
                        b.line_to(iced::Point::new(w * 0.34, h * 0.63));
                        b.line_to(iced::Point::new(w * 0.66, h * 0.63));
                        b.close();
                    }),
                    col,
                );
            }
            // search: the reference's #i-search, a lens at 11,11 with its handle to 21,21
            12 => {
                let cx = w * 0.46;
                let cy = h * 0.46;
                stroke(
                    &mut f,
                    canvas::Path::circle(iced::Point::new(cx, cy), w * 0.29),
                    col,
                    1.6,
                );
                stroke(
                    &mut f,
                    canvas::Path::new(|b| {
                        b.move_to(iced::Point::new(cx + w * 0.21, cy + h * 0.21));
                        b.line_to(iced::Point::new(w * 0.92, h * 0.92));
                    }),
                    col,
                    1.6,
                );
            }
            // info: the reference's #i-info, a disc, a stem and a dot
            11 => {
                stroke(&mut f, canvas::Path::circle(mid, r * 1.55), col, 1.5);
                stroke(
                    &mut f,
                    canvas::Path::new(|b| {
                        b.move_to(iced::Point::new(mid.x, mid.y - r * 0.30));
                        b.line_to(iced::Point::new(mid.x, mid.y + r * 0.80));
                    }),
                    col,
                    1.6,
                );
                f.fill(
                    &canvas::Path::circle(iced::Point::new(mid.x, mid.y - r * 0.85), 1.1),
                    col,
                );
            }
            _ => {
                f.fill(
                    &canvas::Path::circle(iced::Point::new(w * 0.26, h * 0.76), w * 0.10),
                    col,
                );
                stroke(
                    &mut f,
                    canvas::Path::circle(iced::Point::new(w * 0.26, h * 0.76), w * 0.36),
                    col,
                    1.5,
                );
                stroke(
                    &mut f,
                    canvas::Path::circle(iced::Point::new(w * 0.26, h * 0.76), w * 0.62),
                    col,
                    1.5,
                );
            }
        }
        vec![f.into_geometry()]
    }
}

fn nav_icon(kind: u8, color: Color) -> Element<'static, Msg> {
    Element::from(
        canvas::Canvas::new(NavIcon { kind, color })
            .width(Length::Fixed(16.0))
            .height(Length::Fixed(16.0)),
    )
}

fn pill(on: bool, live: bool) -> Element<'static, Msg> {
    let knob = Element::from(
        Container::new(text(" "))
            .width(Length::Fixed(18.0))
            .height(Length::Fixed(18.0))
            .style(|_t: &Theme| container::Style {
                background: Some(pal().card.into()),
                border: iced::border::rounded(99),
                ..Default::default()
            }),
    );
    Element::from(
        Container::new(knob)
            .width(Length::Fixed(40.0))
            .height(Length::Fixed(22.0))
            .padding(2)
            .align_x(if on { Alignment::End } else { Alignment::Start })
            .style(move |_t: &Theme| container::Style {
                background: Some(
                    if on && live {
                        pal().acc
                    } else if on {
                        c(0xC3, 0xCC, 0xDE)
                    } else {
                        pal().track
                    }
                    .into(),
                ),
                border: iced::border::rounded(99),
                ..Default::default()
            }),
    )
}

fn set_tgl(on: bool, live: bool, msg: Msg) -> Element<'static, Msg> {
    let p = pill(on, live);
    if live {
        Element::from(mouse_area(p).on_press(msg))
    } else {
        p
    }
}

fn set_box(value: String, live: bool, mono: bool, w: f32) -> Element<'static, Msg> {
    let fg = if live { pal().txt } else { pal().txt3 };
    let body = if mono {
        txt_c(value, 11.0, fg)
    } else {
        // A select, so it carries the reference's chevron at the trailing edge.
        row_of(
            vec![
                wide(txt_c(value, 11.5, fg)),
                txt_c("\u{25be}", 9.0, pal().txt3),
            ],
            6.0,
        )
    };
    Element::from(
        Container::new(body)
            .width(Length::Fixed(w))
            .padding([6, 10])
            .style(move |_t: &Theme| container::Style {
                background: Some(if live { pal().card } else { pal().chip_bg }.into()),
                border: iced::border::Border {
                    color: pal().line,
                    width: 1.0,
                    radius: 9.0.into(),
                },
                ..Default::default()
            }),
    )
}

/// One `.srow`: the label and its sub line on one side, the control on the
/// other, with the panel's hairline under everything but the last row.
fn set_row(
    app: &App,
    title: &str,
    sub: &str,
    ctl: Element<'static, Msg>,
    note: Option<&str>,
    last: bool,
) -> Element<'static, Msg> {
    set_row_extra(app, title, (sub, false), ctl, note, None, last)
}

/// The same row with one extra line already resolved to text - the engine's own words about
/// what an action just did, which no catalogue key can hold.
fn set_row_extra(
    app: &App,
    title: &str,
    // The catalogue key of the sub line, and whether it is a configuration string.
    // The reference marks a few sub lines as such (`class="mono"`, the Signed bridge row
    // among them), so those are painted in the monospace face the page asks for. The flag
    // travels with the string it applies to rather than as an eighth parameter.
    sub: (&str, bool),
    ctl: Element<'static, Msg>,
    note: Option<&str>,
    extra: Option<String>,
    last: bool,
) -> Element<'static, Msg> {
    let (sub, sub_mono) = sub;
    let sub_el = if sub_mono {
        Element::from(
            text(app.tr(sub))
                .size(11.5)
                .font(mono_face())
                .color(pal().txt3)
                .shaping(Shaping::Advanced)
                .wrapping(text::Wrapping::None),
        )
    } else {
        txt_c(app.tr(sub), 11.5, pal().txt3)
    };
    let mut info: Vec<Element<'static, Msg>> = vec![bold(app.tr(title), 13.0, pal().txt), sub_el];
    if let Some(x) = extra.filter(|x| !x.trim().is_empty()) {
        info.push(txt_c(x, 10.5, pal().txt3));
    }
    let info_col = Element::from(
        Container::new(col_of(info, 1.0))
            .width(Length::Fill)
            .align_x(if app.rtl() {
                Alignment::End
            } else {
                Alignment::Start
            }),
    );
    // `.srow{padding:11px 0;border-bottom:1px solid var(--line)}` with a two-line body gives
    // the reference a uniform 70px pitch (its hairlines sit at 155, 227, 296, 366, 435). A
    // row here can carry a third line - the engine's own sentence about a setting it cannot
    // back - and sizing to content made the list change rhythm as it was read, 67 then 80
    // then 81 then 65. The height is the pitch instead: 69 plus the hairline, with the body
    // centred, so a two-line row breathes and a three-line row still fits.
    // A note is the build's own statement about the setting - "not in this version" - not
    // part of the description above it. It sits in the control column, where every other row
    // puts its control, so the description stays a description and the row keeps the pitch.
    let mut tail: Vec<Element<'static, Msg>> = Vec::new();
    if let Some(n) = note {
        // The chip takes the column instead of the control, not beside it: a switch that
        // cannot be thrown looks exactly like a working one that is off, and the sentence
        // already says why the row is empty. When the engine key lands, the control replaces
        // the chip and this branch stops firing.
        tail.push(Element::from(
            Container::new(txt_c(app.tr(n), 10.5, pal().txt3))
                .height(Length::Fixed(24.0))
                .padding([0, 9])
                .align_y(Alignment::Center)
                .style(|_t: &Theme| container::Style {
                    background: Some(pal().chip_bg.into()),
                    border: iced::border::rounded(999),
                    ..Default::default()
                }),
        ));
    } else {
        tail.push(ctl);
    }
    let row = Element::from(
        Container::new(row_of(
            order(app.rtl(), vec![info_col].into_iter().chain(tail).collect()),
            10.0,
        ))
        .height(Length::Fixed(69.0))
        .width(Length::Fill),
    );
    if last {
        row
    } else {
        col_of(vec![row, hline()], 0.0)
    }
}

/// A category's edited fields merged over whatever the row already held, so a
/// field this editor does not show (an `enabled` flag, say) survives a save.
fn cat_merge(base: Option<&serde_json::Value>, buf: &[String; 3]) -> serde_json::Value {
    let exts: Vec<String> = buf[2].split_whitespace().map(|s| s.to_string()).collect();
    let mut obj = base
        .and_then(|b| b.as_object().cloned())
        .unwrap_or_default();
    obj.insert("name".into(), serde_json::json!(buf[0].trim()));
    obj.insert("folder".into(), serde_json::json!(buf[1].trim()));
    obj.insert("extensions".into(), serde_json::json!(exts));
    // The engine's Category has five fields and the write replaces the whole
    // array, so a new row must carry an empty site_pattern and parent rather
    // than leave the engine to guess.
    obj.entry("site_pattern".to_string())
        .or_insert_with(|| serde_json::json!(""));
    obj.entry("parent".to_string())
        .or_insert_with(|| serde_json::json!(""));
    serde_json::Value::Object(obj)
}

/// The engine's rssList reply as (name, url, enabled) rows.
fn rss_rows(v: &serde_json::Value) -> Vec<(String, String, bool)> {
    let str_of = |f: &serde_json::Value, k: &str| -> String {
        f.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string()
    };
    v.get("feeds")
        .and_then(|f| f.as_array())
        .map(|a| {
            a.iter()
                .map(|f| {
                    (
                        str_of(f, "name"),
                        str_of(f, "url"),
                        f.get("enabled").and_then(|x| x.as_bool()).unwrap_or(false),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Ask the engine for its feed list. An unreachable engine empties the list and
/// keeps its own error text for the page to show.
fn rss_reload(app: &mut App) {
    match app.src.rpc("rssList", serde_json::json!({})) {
        Ok(v) => {
            app.rss_feeds = rss_rows(&v);
            app.rss_note = String::new();
        }
        Err(e) => {
            app.rss_feeds.clear();
            app.rss_note = e;
        }
    }
}

/// The catalogue's fixed order: English, then Arabic, then the rest by their
/// English name.
fn lang_rank(code: &str, name: &str) -> (u8, String) {
    match code {
        "en" => (0, String::new()),
        "ar" => (1, String::new()),
        _ => (2, name.to_lowercase()),
    }
}

/// A category's row turns into three fields while it is being edited; nothing
/// is written until Save, so a half-typed folder never reaches the engine.
fn cat_editor(app: &App, i: usize) -> Element<'static, Msg> {
    let f = |n: u8, w: f32| -> Element<'static, Msg> {
        Element::from(
            text_input("", &app.cat_buf[n as usize])
                .on_input(move |v| Msg::CatField(n, v))
                .on_submit(Msg::CatSave)
                .padding([5, 8])
                .size(11.0)
                .width(Length::Fixed(w)),
        )
    };
    let act = |key: &'static str, msg: Msg, bg: Color, fg: Color| -> Element<'static, Msg> {
        Element::from(
            button(txt_c(app.tr(key), 11.0, fg))
                .padding([5, 10])
                .on_press(msg)
                .style(move |_t: &Theme, _s| button::Style {
                    background: Some(bg.into()),
                    border: iced::border::rounded(9),
                    ..Default::default()
                }),
        )
    };
    // Deleting a category also drops its folder mapping, and there is no undo, so the
    // question is asked here, in the dialog, before anything is written.
    if app.cat_confirm == Some(i) {
        return Element::from(
            Container::new(col_of(
                vec![
                    txt_c(
                        app.tr("set.delete-this-category-and-its-folder-mapping"),
                        11.0,
                        pal().txt,
                    ),
                    row_of(
                        order(
                            app.rtl(),
                            vec![
                                act("t.delete", Msg::CatDelete(i), pal().bad_soft, pal().bad),
                                act("t.cancel", Msg::CatDeleteCancel, pal().chip_bg, pal().txt2),
                            ],
                        ),
                        6.0,
                    ),
                ],
                6.0,
            ))
            .width(Length::Fill)
            .align_x(if app.rtl() {
                Alignment::End
            } else {
                Alignment::Start
            }),
        );
    }
    row_of(
        order(
            app.rtl(),
            vec![
                f(0, 110.0),
                f(1, 150.0),
                f(2, 120.0),
                act("btn.save", Msg::CatSave, pal().acc_soft, pal().txt2),
                act("t.cancel", Msg::CatCancel, pal().chip_bg, pal().txt2),
                act(
                    "t.delete",
                    Msg::CatDeleteAsk(i),
                    pal().chip_bg,
                    c(0xB3, 0x2C, 0x2C),
                ),
            ],
        ),
        6.0,
    )
}

/// The engine's `on_finish` enum as the words the reference shows. A value this build does not
/// know is printed exactly as the engine sent it rather than guessed at, so a newer engine shows
/// its own word instead of a wrong one.
fn finish_word(app: &App, raw: &str) -> String {
    match raw {
        "Nothing" => app.tr("t.nothing"),
        "ExitApp" => app.tr("t.close-afraim72"),
        "ShutdownPc" => app.tr("t.shut-down"),
        "Hibernate" => app.tr("t.hibernate"),
        other => other.to_string(),
    }
}

/// The queue row's sentence, from the catalogue's one parameterised key. A part whose value is
/// missing is dropped together with its separator rather than printed as a zero or a dash, and
/// the word order stays the translator's: nothing here assembles words, it only fills slots.
fn queue_row_sentence(app: &App, count: usize, limit: u32, finish: String) -> String {
    let tpl = app.tr("set.queue-row");
    let limit_ok = limit > 0;
    let mut parts: Vec<String> = Vec::new();
    for seg in tpl.split('\u{00B7}') {
        let mut values: Vec<(&str, String)> = Vec::new();
        let mut keep = true;
        if seg.contains("{0}") {
            values.push(("{0}", count.to_string()));
        }
        if seg.contains("{1}") {
            if limit_ok {
                values.push(("{1}", limit.to_string()));
            } else {
                keep = false;
            }
        }
        if seg.contains("{2}") {
            if finish.is_empty() {
                keep = false;
            } else {
                values.push(("{2}", finish.clone()));
            }
        }
        let slots: Vec<(&str, &str)> = values.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let out = fill(seg, &slots);
        if keep && !out.trim().is_empty() {
            parts.push(out.trim().to_string());
        }
    }
    parts.join(" \u{00B7} ")
}

fn set_panel(children: Vec<Element<'static, Msg>>) -> Element<'static, Msg> {
    // No gap between rows: the reference's `.srow` carries its own `border-bottom`, so the
    // rows touch and the pitch is the row plus its hairline. The 10px that was here added to
    // every row and is why the list measured 80 where the reference measures 70.
    Element::from(
        Container::new(col_of(children, 0.0))
            .padding([12, 14])
            .width(Length::Fill)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().set_bg.into()),
                border: iced::border::Border {
                    color: pal().line,
                    width: 1.0,
                    radius: 13.0.into(),
                },
                ..Default::default()
            }),
    )
}

/// The engine's own array for a settings key, cloned so a row can change one
/// element and write the whole array back with every other field intact.
fn settings_array(app: &App, key: &str) -> Option<Vec<serde_json::Value>> {
    app.settings_json.as_ref()?.get(key)?.as_array().cloned()
}

fn write_patch(app: &mut App, patch: serde_json::Value) {
    // Remember the keys this dialog has written, so Cancel knows exactly what to put back.
    // Only keys that were accepted are recorded: a rejected write changed nothing.
    match app.src.rpc(
        "settingsWrite",
        serde_json::json!({ "patch": patch.clone() }),
    ) {
        Ok(_) => {
            if app.settings_snapshot.is_some() {
                if let Some(obj) = patch.as_object() {
                    for k in obj.keys() {
                        if !app.settings_touched.iter().any(|t| t == k) {
                            app.settings_touched.push(k.clone());
                        }
                    }
                }
            }
            app.refresh();
        }
        Err(e) => app.notice = Some((true, e)),
    }
}

/// What the engine holds for one of the Options dialog's fields, so a pending edit can be
/// told apart from the value the field was opened with. A key with no counterpart here is
/// written as typed: the engine refuses a key it does not carry, by name.
fn settings_field_value(app: &App, key: &str) -> Option<String> {
    let sv = app.src.settings();
    match key {
        "downloads_dir" => Some(sv.folder),
        "user_agent" => Some(sv.user_agent),
        "ytdlp_path" => Some(sv.ytdlp_path),
        "virus_cmd" => Some(sv.virus_cmd),
        "max_concurrent_per_host" => Some(sv.max_per_host.to_string()),
        _ => None,
    }
}

/// The dialog's fields the engine carries as a number. A number typed into one of these goes
/// through the same parse and the same refusal its own Enter uses.
fn settings_field_is_numeric(key: &str) -> bool {
    matches!(key, "max_concurrent_per_host")
}

/// The Options dialog's OK: it writes what is still in a field and says whether the dialog
/// may close. Any other dialog closes without asking this, so nothing here moves the window
/// between dialogs.
fn options_ok(app: &mut App) -> bool {
    if app.dialog != Some(Dialog::Settings) {
        return true;
    }
    settings_commit_pending(app)
}

/// Writes every pending field edit that differs from what the engine holds, and forgets it
/// once the engine has it. Returns false when one is refused, with the notice already set, so
/// the caller can keep the dialog open rather than close over a change that was not saved.
fn settings_commit_pending(app: &mut App) -> bool {
    let mut pending: Vec<(&'static str, String)> = Vec::new();
    for (key, value) in app.edits.iter() {
        let unchanged = settings_field_value(app, key).is_some_and(|current| &current == value);
        if !unchanged {
            pending.push((key, value.clone()));
        }
    }
    if pending.is_empty() {
        return true;
    }
    for (key, value) in pending {
        let patch = if settings_field_is_numeric(key) {
            match value.trim().parse::<i64>() {
                Ok(n) => serde_json::json!({ key: n }),
                Err(_) => {
                    app.notice = Some((true, app.tr("set.not-a-number")));
                    return false;
                }
            }
        } else {
            serde_json::json!({ key: value })
        };
        if let Err(e) = app
            .src
            .rpc("settingsWrite", serde_json::json!({ "patch": patch }))
        {
            app.notice = Some((true, e));
            return false;
        }
        // Remembered for Cancel, exactly as write_patch records a change the dialog made.
        if app.settings_snapshot.is_some() && !app.settings_touched.iter().any(|t| t == key) {
            app.settings_touched.push(key.to_string());
        }
        app.edits.remove(key);
    }
    app.refresh();
    true
}

/// The characters Windows cannot carry in a file name, and the device names it reserves. This
/// build refuses them before the call: the engine would only say no after touching the disk,
/// and a refusal that arrives after the attempt reads as a bug rather than a rule.
fn bad_file_name(name: &str) -> bool {
    const RESERVED: [&str; 22] = [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
        "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    let n = name.trim();
    if n.is_empty() || n.ends_with('.') || n.ends_with(' ') {
        return true;
    }
    if n.chars().any(|c| {
        matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || (c as u32) < 0x20
    }) {
        return true;
    }
    // A device name is reserved with or without an extension: CON.txt is the console too.
    let stem = n
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    RESERVED.contains(&stem.as_str())
}

/// The Move / Rename dialog's OK. Only the fields the person changed go to the engine - the two
/// are pre-filled from the item, and a field left alone is not a change. A name this build will
/// not send stops here with its own reason; anything else the engine refuses is shown in the
/// engine's own words, wrapped in the catalogue's "Engine refused" sentence so the lead-in is
/// in the interface's language.
fn mr_go(app: &mut App) {
    let Some(id) = app.mr_id.clone() else {
        app.dialog = None;
        return;
    };
    let item = app.items.iter().find(|i| i.id == id);
    let (old_name, old_folder) = match item {
        Some(i) => (i.name.clone(), i.folder.clone()),
        None => (String::new(), String::new()),
    };
    let name = app.mr_name.trim().to_string();
    let folder = app.mr_folder.trim().to_string();
    let mut patch = serde_json::Map::new();
    patch.insert("id".to_string(), serde_json::json!(id));
    if name != old_name {
        // The message is a catalogue key the i18n pass has not delivered yet, so `tr` paints
        // the key itself: the check is real and its sentence is the one thing still missing.
        if bad_file_name(&name) {
            app.mr_err = Some(app.tr("t.move-rename-bad-name"));
            return;
        }
        patch.insert("name".to_string(), serde_json::json!(name));
    }
    if folder != old_folder {
        if folder.is_empty() {
            app.mr_err = Some(app.tr("t.move-rename-bad-name"));
            return;
        }
        patch.insert("folder".to_string(), serde_json::json!(folder));
    }
    if patch.len() == 1 {
        // Nothing changed: there is no call to make.
        app.dialog = None;
        return;
    }
    match app.src.rpc("moveRename", serde_json::Value::Object(patch)) {
        Ok(_) => {
            app.dialog = None;
            app.refresh();
        }
        Err(e) => app.mr_err = Some(tf(app, "t.engine-refused-dash", &[("0", &e)])),
    }
}

/// The Move / Rename dialog. The old interface has no card for it - index.html:2941 raises a
/// "prototype" toast from the row menu and nothing else - so there is no reference layout to
/// copy and this is built in the window's own language: the item's name and folder, both
/// filled in, and OK / Cancel.
fn move_rename_dialog(app: &App) -> Element<'static, Msg> {
    let field = |label: String, value: &str, on: fn(String) -> Msg| -> Element<'static, Msg> {
        Element::from(col_of(
            vec![
                txt_c(label, 10.5, pal().txt3),
                Element::from(
                    text_input("", value)
                        .on_input(on)
                        .padding([6, 10])
                        .size(11.5)
                        .width(Length::Fill),
                ),
            ],
            5.0,
        ))
    };
    let mut body = vec![
        bold(app.tr("t.move-rename"), 15.5, pal().txt),
        field(app.tr("t.name"), &app.mr_name, Msg::MrName),
        field(app.tr("t.save-at"), &app.mr_folder, Msg::MrFolder),
    ];
    if let Some(err) = &app.mr_err {
        body.push(txt_c(err.clone(), 11.0, pal().bad));
    }
    body.push(row_of(
        order(
            app.rtl(),
            vec![
                filler(),
                btn(app.tr("t.cancel"), false, Msg::CloseDialog),
                btn(app.tr("t.ok"), true, Msg::MrGo),
            ],
        ),
        8.0,
    ));
    Element::from(
        Container::new(col_of(body, 10.0))
            .width(Length::Fixed(460.0))
            .padding(20)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().card.into()),
                border: iced::border::rounded(r_md()).width(1.0).color(pal().line),
                shadow: card_shadow(),
                ..Default::default()
            }),
    )
}

/// The Options dialog's own opening: the engine's settings are read again and kept, so Cancel
/// has something to go back to.
fn open_settings(app: &mut App) {
    app.settings_snapshot = app.settings_json.clone();
    app.settings_touched.clear();
    // The fields are opened from the engine's values. An edit left behind by an earlier visit
    // would otherwise paint a value the engine never took.
    app.edits.clear();
    app.dialog = Some(Dialog::Settings);
}

/// Cancel: write back every key this dialog changed, in one patch, and close only if the
/// engine took it. A failed revert keeps the dialog open with the engine's own error, because
/// closing over it would be the same lie in a different place.
fn settings_cancel(app: &mut App) {
    let Some(snapshot) = app.settings_snapshot.take() else {
        app.dialog = None;
        return;
    };
    let touched = std::mem::take(&mut app.settings_touched);
    let mut patch = serde_json::Map::new();
    for k in touched {
        if let Some(v) = snapshot.get(&k) {
            patch.insert(k, v.clone());
        }
    }
    if patch.is_empty() {
        app.dialog = None;
        return;
    }
    match app
        .src
        .rpc("settingsWrite", serde_json::json!({ "patch": patch }))
    {
        Ok(_) => {
            app.dialog = None;
            app.refresh();
        }
        Err(e) => app.notice = Some((true, e)),
    }
}

fn edit_field(
    app: &App,
    key: &'static str,
    current: String,
    w: f32,
    numeric: bool,
) -> Element<'static, Msg> {
    let v = app.edits.get(key).cloned().unwrap_or(current);
    Element::from(
        text_input("", &v)
            .on_input(move |s| Msg::Edit(key, s))
            .on_submit(if numeric {
                Msg::SetNum(key)
            } else {
                Msg::SetText(key)
            })
            .padding([6, 10])
            .size(11.5)
            .width(Length::Fixed(w)),
    )
}

fn set_nav(app: &App, i: u8, label: &'static str, live: bool) -> Element<'static, Msg> {
    let on = app.set_page == i;
    let fg = if on {
        pal().acc
    } else if live {
        pal().txt2
    } else {
        pal().txt3
    };
    let content = row_of(
        order(
            app.rtl(),
            vec![
                nav_icon(i, if on { pal().acc } else { pal().txt3 }),
                txt_c(app.tr(label), 13.0, fg),
            ],
        ),
        11.0,
    );
    let b = button(Container::new(content).width(Length::Fill).padding([9, 12]))
        .width(Length::Fill)
        .padding(0)
        .style(move |_t: &Theme, _s| button::Style {
            background: Some(
                if on {
                    pal().acc_soft
                } else {
                    Color::TRANSPARENT
                }
                .into(),
            ),
            border: iced::border::Border {
                color: if on {
                    c(0xD6, 0xE4, 0xFA)
                } else {
                    Color::TRANSPARENT
                },
                width: 1.0,
                radius: 10.0.into(),
            },
            ..Default::default()
        });
    if live {
        Element::from(b.on_press(Msg::SetPage(i)))
    } else {
        Element::from(b)
    }
}

fn set_head(app: &App, h2: &str, sub: &str) -> Element<'static, Msg> {
    col_of(
        vec![
            bold(app.tr(h2), 17.0, pal().txt),
            txt_c(app.tr(sub), 12.0, pal().txt3),
        ],
        6.0,
    )
}

/// The dashed pick-and-drop panel under the General fields (index.html:863, :2499). iced has
/// no dashed container border, so the box keeps the page's radius, fill, padding and type
/// with a solid hairline in the same colour.
fn set_dropzone(app: &App, key: &str) -> Element<'static, Msg> {
    Element::from(
        Container::new(txt_c(app.tr(key), 12.0, pal().txt2))
            .width(Length::Fill)
            .padding(14)
            .align_x(Alignment::Center)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().surface3.into()),
                border: iced::border::rounded(12)
                    .width(1.5)
                    .color(c(0xC7, 0xD0, 0xE2)),
                ..Default::default()
            }),
    )
}

/// Whether a bridge answers on the port the extension pairs with (index.html:7272). A
/// refused connection answers in microseconds, so this measures instead of waiting.
fn bridge_live_now() -> bool {
    use std::net::{TcpStream, ToSocketAddrs};
    match ("127.0.0.1", 7272u16).to_socket_addrs() {
        Ok(mut addrs) => match addrs.next() {
            Some(addr) => {
                TcpStream::connect_timeout(&addr, std::time::Duration::from_millis(250)).is_ok()
            }
            None => false,
        },
        Err(_) => false,
    }
}

fn bridge_probe(app: &mut App) {
    app.bridge = Some((std::time::Instant::now(), bridge_live_now()));
}

/// The catalogue carries the reference's status dot as markup; the view draws its own.
fn strip_dot(s: &str) -> String {
    let mut out = s.to_string();
    while let Some(a) = out.find("<span") {
        let Some(b) = out[a..].find("</span>") else {
            break;
        };
        out.replace_range(a..a + b + 7, "");
    }
    out.trim().to_string()
}

fn dot_c(color: Color) -> Element<'static, Msg> {
    Element::from(
        Container::new(text(" "))
            .width(Length::Fixed(7.0))
            .height(Length::Fixed(7.0))
            .style(move |_t: &Theme| container::Style {
                background: Some(color.into()),
                border: iced::border::rounded(99),
                ..Default::default()
            }),
    )
}

/// One `.bcard` (index.html:823-835): the icon tile, the browser name over the connector
/// line, the measured state, the two buttons, and the reason they are off when they are.
fn browser_card(
    app: &App,
    name: &str,
    state: &str,
    tone: Color,
    first: &str,
) -> Element<'static, Msg> {
    let icon = Element::from(
        Container::new(nav_icon(5, pal().acc))
            .width(Length::Fixed(34.0))
            .height(Length::Fixed(34.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().acc_soft.into()),
                border: iced::border::rounded(10),
                ..Default::default()
            }),
    );
    let head = row_of(
        order(
            app.rtl(),
            vec![
                icon,
                col_of(
                    vec![
                        bold(app.tr(name), 13.5, pal().txt),
                        txt_c(app.tr("t.connector-2-5"), 10.5, pal().txt3),
                    ],
                    1.0,
                ),
            ],
        ),
        10.0,
    );
    let line = row_of(
        order(
            app.rtl(),
            vec![dot_c(tone), wide(txt_c(state.to_string(), 11.5, tone))],
        ),
        7.0,
    );
    // A probe is most useful right after one failed, so the button that answers the
    // unreachable line stays live in both states instead of going off with the bridge.
    let first_btn = btn(app.tr(first), false, Msg::BridgeProbe);
    let acts = row_of(
        order(
            app.rtl(),
            vec![first_btn, btn_off_dim(app.tr("t.install-extension"))],
        ),
        7.0,
    );
    // The measured line above says why the bridge is not answering; this one says why the
    // install button beside it does nothing, and it sits at the button rather than under
    // the card's heading, where it would read as a note about the connector.
    let body = vec![
        head,
        line,
        acts,
        txt_c(app.tr("set.no-backing"), 10.5, pal().txt3),
    ];
    Element::from(
        Container::new(col_of(body, 10.0))
            .width(Length::Fill)
            .padding(14)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().surface3.into()),
                border: iced::border::Border {
                    color: pal().line,
                    width: 1.0,
                    radius: 14.0.into(),
                },
                ..Default::default()
            }),
    )
}

/// The two floating-button styles (index.html:836-843), drawn at their own sizes: the pill
/// is 34 high with a full radius, the tab 30 high pinned to a corner.
fn pill_style(app: &App) -> Element<'static, Msg> {
    let opt = |on: bool, demo: Element<'static, Msg>, cap: &str| -> Element<'static, Msg> {
        Element::from(
            Container::new(col_of(
                vec![demo, txt_c(app.tr(cap), 10.5, pal().txt3)],
                8.0,
            ))
            .width(Length::Fill)
            .padding(10)
            .align_x(Alignment::Center)
            .style(move |_t: &Theme| container::Style {
                background: Some(if on { pal().acc_soft } else { pal().card }.into()),
                border: iced::border::Border {
                    color: if on { pal().acc } else { c(0xC7, 0xD0, 0xE2) },
                    width: 1.0,
                    radius: 12.0.into(),
                },
                ..Default::default()
            }),
        )
    };
    let pill_demo = Element::from(
        Container::new(row_of(
            order(
                app.rtl(),
                vec![
                    nav_icon(6, Color::WHITE),
                    // The shipped page prints this sample size in the demo pill itself
                    // (web-assets index.html, the browser page's .pill-demo); it is the
                    // reference's own static text, not an engine figure.
                    txt_c("1080p · 128 MB".to_string(), 11.0, Color::WHITE),
                ],
            ),
            7.0,
        ))
        .width(Length::Shrink)
        .height(Length::Fixed(34.0))
        .padding([0, 13])
        .align_y(Alignment::Center)
        .style(|_t: &Theme| container::Style {
            background: Some(pal().acc.into()),
            border: iced::border::rounded(99),
            ..Default::default()
        }),
    );
    let tab_demo = Element::from(
        Container::new(row_of(
            order(
                app.rtl(),
                vec![
                    nav_icon(7, Color::WHITE),
                    txt_c(app.tr("t.download"), 11.0, Color::WHITE),
                ],
            ),
            7.0,
        ))
        .width(Length::Shrink)
        .height(Length::Fixed(30.0))
        .padding([0, 13])
        .align_y(Alignment::Center)
        .style(|_t: &Theme| container::Style {
            background: Some(pal().acc.into()),
            border: iced::border::rounded(10),
            ..Default::default()
        }),
    );
    row_of(
        order(
            app.rtl(),
            vec![
                opt(true, pill_demo, "t.pill-expands-on-hover"),
                opt(false, tab_demo, "t.tab-pinned-to-video-corner"),
            ],
        ),
        8.0,
    )
}

/// The same select as `set_box`, stretched to its column: the reference's three field
/// selects fill a third of the panel each (index.html:2620-2624).
fn set_box_fill(value: &str) -> Element<'static, Msg> {
    Element::from(
        Container::new(row_of(
            vec![
                wide(txt_c(value.to_string(), 11.5, pal().txt3)),
                txt_c("\u{25be}", 9.0, pal().txt3),
            ],
            6.0,
        ))
        .width(Length::Fill)
        .padding([6, 10])
        .style(|_t: &Theme| container::Style {
            background: Some(pal().chip_bg.into()),
            border: iced::border::Border {
                color: pal().line,
                width: 1.0,
                radius: 9.0.into(),
            },
            ..Default::default()
        }),
    )
}

/// The same live input as `edit_field_fill` at a measured width: the reference's `.srow`
/// controls are 230px fields, not stretched ones, and a row whose value the engine keeps has
/// to be editable rather than painted.
fn edit_field_w(app: &App, key: &'static str, current: String, w: f32) -> Element<'static, Msg> {
    let v = app.edits.get(key).cloned().unwrap_or(current);
    Element::from(
        text_input("", &v)
            .on_input(move |s| Msg::Edit(key, s))
            .on_submit(Msg::SetEdit(key))
            .padding([6, 10])
            .size(11.0)
            .width(Length::Fixed(w)),
    )
}

/// The same input as `edit_field`, stretched across its column so the three-field row and
/// the full-width fields fill the panel as the reference's inputs do.
fn edit_field_fill(
    app: &App,
    key: &'static str,
    current: String,
    numeric: bool,
) -> Element<'static, Msg> {
    let v = app.edits.get(key).cloned().unwrap_or(current);
    Element::from(
        text_input("", &v)
            .on_input(move |s| Msg::Edit(key, s))
            .on_submit(if numeric {
                Msg::SetNum(key)
            } else {
                Msg::SetText(key)
            })
            .padding([6, 10])
            .size(11.5)
            .width(Length::Fill),
    )
}

/// A labelled field that takes a third of its row (the reference's `.grid3`).
fn field_col(app: &App, label: &str, ctl: Element<'static, Msg>) -> Element<'static, Msg> {
    Element::from(
        Container::new(col_of(
            vec![txt_c(app.tr(label), 10.5, pal().txt3), ctl],
            5.0,
        ))
        .width(Length::Fill),
    )
}

/// A labelled field across the whole panel.
fn field_col_full(app: &App, label: &str, ctl: Element<'static, Msg>) -> Element<'static, Msg> {
    Element::from(
        Container::new(col_of(
            vec![txt_c(app.tr(label), 10.5, pal().txt3), wide(ctl)],
            5.0,
        ))
        .width(Length::Fill),
    )
}

/// A radio line. The settings RPC stores no proxy, so these show the choice the reference
/// shows and stay inert rather than pretending to be selectable.
fn radio_row(on: bool, label: String) -> Element<'static, Msg> {
    let mark = Element::from(
        Container::new(text(" "))
            .width(Length::Fixed(12.0))
            .height(Length::Fixed(12.0))
            .style(move |_t: &Theme| container::Style {
                background: Some(if on {
                    pal().acc.into()
                } else {
                    pal().card.into()
                }),
                border: iced::border::Border {
                    color: if on { pal().acc } else { c(0xC7, 0xD0, 0xE2) },
                    width: 1.0,
                    radius: 99.0.into(),
                },
                ..Default::default()
            }),
    );
    row_of(vec![mark, txt_c(label, 12.0, pal().txt2)], 7.0)
}

/// A catalogue line that carries `<b …>…</b>` in the reference (a staging path, a ladder of
/// numbers). The marked run is painted as an LTR isolate, so its digits keep the catalogue's
/// own Latin form inside an Arabic sentence instead of taking the font's Arabic-Indic
/// substitutes, and it wears the accent ink the reference gives it.
fn rich_line(app: &App, key: &str, size: f32) -> Element<'static, Msg> {
    let s = app.tr(key);
    let mut parts: Vec<Element<'static, Msg>> = Vec::new();
    let mut rest: &str = &s;
    loop {
        let Some(a) = rest.find("<b") else {
            if !rest.is_empty() {
                parts.push(txt_c(plain(rest), size, pal().txt3));
            }
            break;
        };
        let Some(gt) = rest[a..].find('>') else {
            parts.push(txt_c(plain(rest), size, pal().txt3));
            break;
        };
        if a > 0 {
            parts.push(txt_c(plain(&rest[..a]), size, pal().txt3));
        }
        let tail = &rest[a + gt + 1..];
        let Some(end) = tail.find("</b>") else {
            parts.push(txt_c(plain(tail), size, pal().txt3));
            break;
        };
        parts.push(txt_c(ltr_run(&plain(&tail[..end])), size, pal().acc_ink));
        rest = &tail[end + 4..];
    }
    row_of(order(app.rtl(), parts), 4.0)
}

/// One labelled select of the three-column field row (index.html:2620-2624).
fn select_col(app: &App, label: &str, value: &str) -> Element<'static, Msg> {
    Element::from(
        Container::new(col_of(
            vec![
                txt_c(app.tr(label), 10.5, pal().txt3),
                set_box_fill(&app.tr(value)),
            ],
            5.0,
        ))
        .width(Length::Fill),
    )
}

fn settings_page(app: &App) -> Element<'static, Msg> {
    let sv = app.src.settings();
    let (h2, sub) = SET_PAGES[(app.set_page as usize).min(9)];
    match app.set_page {
        0 => col_of(
            vec![
                set_head(app, h2, sub),
                set_panel(vec![
                    set_row(
                        app,
                        "t.start-with-windows",
                        "t.launch-minimized-in-the-system-tray",
                        set_tgl(
                            sv.start_with_windows,
                            true,
                            Msg::SetToggle("start_with_windows", !sv.start_with_windows),
                        ),
                        None,
                        false,
                    ),
                    set_row(
                        app,
                        "t.show-balloons",
                        "t.download-finished-queue-events-errors",
                        pill(true, false),
                        Some("set.notify-gap"),
                        false,
                    ),
                    set_row(
                        app,
                        "t.event-sounds",
                        "t.custom-sounds-per-event",
                        set_box(app.tr("t.default"), false, false, 130.0),
                        Some("set.no-backing"),
                        false,
                    ),
                    set_row(
                        app,
                        "t.clipboard-monitor",
                        "t.catch-copied-links-automatically",
                        set_tgl(
                            sv.clipboard_monitor,
                            true,
                            Msg::SetToggle("clipboard_monitor", !sv.clipboard_monitor),
                        ),
                        None,
                        false,
                    ),
                    set_row(
                        app,
                        "t.auto-capture-extensions",
                        "t.comma-separated",
                        edit_field_w(
                            app,
                            "capture_extensions",
                            sv.capture_extensions.clone(),
                            230.0,
                        ),
                        None,
                        true,
                    ),
                ]),
                set_dropzone(app, "t.drop-zone-drop-links-torrent-or-magnet-files-any"),
            ],
            14.0,
        ),
        1 => col_of(
            vec![
                set_head(app, h2, sub),
                set_panel(vec![
                    // The reference puts the name and its range on one line, the slider under
                    // it across the panel, and the number in a boxed chip.
                    row_of(
                        order(
                            app.rtl(),
                            vec![
                                bold(app.tr("set.max-conn"), 13.0, pal().txt),
                                txt_c(app.tr("t.1-64-dynamic-split"), 10.0, pal().txt3),
                                filler(),
                            ],
                        ),
                        8.0,
                    ),
                    row_of(
                        order(
                            app.rtl(),
                            vec![
                                Element::from(
                                    canvas::Canvas::new(LimitSlider {
                                        value: app
                                            .edits
                                            .get("max_segments")
                                            .and_then(|v| v.parse().ok())
                                            .unwrap_or(sv.max_segments.max(1)),
                                        rtl: app.rtl(),
                                        live: true,
                                        key: "max_segments",
                                    })
                                    .width(Length::Fill)
                                    .height(Length::Fixed(22.0)),
                                ),
                                Element::from(
                                    Container::new(bold(
                                        ltr_run(
                                            &app.edits
                                                .get("max_segments")
                                                .cloned()
                                                .unwrap_or_else(|| sv.max_segments.to_string()),
                                        ),
                                        12.0,
                                        pal().txt,
                                    ))
                                    .padding([4, 10])
                                    .style(|_t: &Theme| {
                                        container::Style {
                                            background: Some(pal().card.into()),
                                            border: iced::border::Border {
                                                color: pal().line,
                                                width: 1.0,
                                                radius: 9.0.into(),
                                            },
                                            ..Default::default()
                                        }
                                    }),
                                ),
                            ],
                        ),
                        12.0,
                    ),
                    row_of(
                        order(
                            app.rtl(),
                            vec![
                                field_col(
                                    app,
                                    "t.per-server-limit",
                                    edit_field_fill(
                                        app,
                                        "max_concurrent_per_host",
                                        sv.max_per_host.to_string(),
                                        true,
                                    ),
                                ),
                                field_col(app, "t.timeout-s", set_box_fill("—")),
                                field_col(app, "t.buffer-kb", set_box_fill("—")),
                            ],
                        ),
                        12.0,
                    ),
                    rich_line(app, "t.retry-backoff-ladder-1-2-4-8-16-30-s", 10.5),
                    // Timeout and Buffer are the two cells of that row the engine does not
                    // carry; the sentence names them so Per-server limit is not tarred with
                    // the same brush.
                    txt_c(
                        app.tr("set.timeout-and-buffer-are-not-settings-the-engine-carries"),
                        10.5,
                        pal().txt3,
                    ),
                ]),
                // The proxy panel at the reference's shape. Nothing in the settings RPC
                // carries a proxy, so its controls are shown off with the reason under them,
                // and no password field is built: nothing here could hold one.
                set_panel(vec![
                    // The reference's header note reads "Manual proxy supported", which is
                    // true of the engine and false of this page: settingsWrite has no proxy
                    // branch, so the row below it is inert. The note is not painted, because
                    // a card cannot claim support above a control that says it is not here.
                    bold(app.tr("t.proxy"), 12.5, pal().txt),
                    radio_row(true, app.tr("t.none-direct-connection")),
                    row_of(
                        order(
                            app.rtl(),
                            vec![
                                radio_row(false, app.tr("t.manual-2")),
                                set_box(app.tr("t.host"), false, false, 130.0),
                                set_box(app.tr("t.port"), false, false, 70.0),
                                set_box(app.tr("t.user"), false, false, 110.0),
                                filler(),
                            ],
                        ),
                        8.0,
                    ),
                    txt_c(app.tr("set.proxy-gap"), 10.5, pal().txt3),
                ]),
                set_panel(vec![
                    field_col_full(
                        app,
                        "t.custom-user-agent",
                        edit_field_fill(app, "user_agent", sv.user_agent.clone(), false),
                    ),
                    field_col_full(
                        app,
                        "t.default-referrer",
                        set_box_fill(&app.tr("t.none-per-download-override-available")),
                    ),
                ]),
            ],
            14.0,
        ),
        2 => col_of(
            vec![
                set_head(app, h2, sub),
                set_panel(vec![
                    set_row(
                        app,
                        "t.check-free-disk-space-before-start",
                        "t.shows-the-not-enough-space-chooser-when-tight",
                        pill(true, false),
                        Some("set.disk-gap"),
                        false,
                    ),
                    set_row(
                        app,
                        "t.detect-file-change-on-server",
                        "t.etag-last-modified-restart-or-keep-partial",
                        // A genuine gap: the engine keeps no ETag/Last-Modified record and
                        // never re-checks a file it already holds, so the switch reads off.
                        pill(false, false),
                        Some("set.no-backing"),
                        false,
                    ),
                    set_row(
                        app,
                        "t.verify-sha-256-after-assembly",
                        "t.assembled-size-check",
                        // Drawn as a dash until set.verify-always-on lands: an on switch
                        // under "Not in this version." would contradict itself in one row.
                        set_box("—".into(), false, true, 90.0),
                        Some("set.no-backing"),
                        false,
                    ),
                    set_row(
                        app,
                        "t.mark-zone-identifier-motw",
                        "t.windows-attachment-flag-for-safety",
                        set_tgl(
                            sv.mark_web_files,
                            true,
                            Msg::SetToggle("mark_web_files", !sv.mark_web_files),
                        ),
                        None,
                        false,
                    ),
                    set_row(
                        app,
                        "t.resume-support-check",
                        "t.accept-ranges-if-range-with-etag-last-modified",
                        // Same as the SHA-256 row: the dash holds until set.resume-always-on
                        // lands, then both take the switch in the commit that adds the sentence.
                        set_box("—".into(), false, true, 90.0),
                        Some("set.no-backing"),
                        true,
                    ),
                ]),
                set_panel(vec![
                    set_row(
                        app,
                        "t.default-folder",
                        "",
                        row_of(
                            order(
                                app.rtl(),
                                vec![
                                    edit_field(
                                        app,
                                        "downloads_dir",
                                        sv.folder.clone(),
                                        300.0,
                                        false,
                                    ),
                                    btn(app.tr("t.browse"), false, Msg::PickOpen(4)),
                                ],
                            ),
                            7.0,
                        ),
                        // Browse opens the picker in folder mode, so the row is a live field and a
                        // live button: no sentence stands in for either.
                        None,
                        true,
                    ),
                    // The staging line under the folder (index.html:2503): the path is the
                    // engine's own, so it is printed from the catalogue rather than typed.
                    rich_line(
                        app,
                        "t.staging-source-of-truth-appdata-afraim72-staging",
                        10.5,
                    ),
                ]),
            ],
            14.0,
        ),
        3 => {
            let mut rows: Vec<Element<'static, Msg>> = Vec::new();
            let n = sv.categories.len();
            for (i, (name, folder, ext)) in sv.categories.iter().enumerate() {
                rows.push(set_row(
                    app,
                    name,
                    &ltr_run(&format!("{folder} · {ext}")),
                    if app.cat_edit == Some(i) {
                        cat_editor(app, i)
                    } else {
                        row_of(
                            order(
                                app.rtl(),
                                vec![Element::from(
                                    button(txt_c(app.tr("t.edit"), 11.0, pal().txt2))
                                        .padding([5, 10])
                                        .on_press(Msg::CatEditOpen(i))
                                        .style(|_t: &Theme, _s| button::Style {
                                            background: Some(pal().chip_bg.into()),
                                            border: iced::border::rounded(9),
                                            ..Default::default()
                                        }),
                                )],
                            ),
                            6.0,
                        )
                    },
                    None,
                    i + 1 == n,
                ));
            }
            if n == 0 {
                rows.push(Element::from(
                    Container::new(txt_c(app.tr("settings.no_catalog"), 11.5, pal().txt3))
                        .padding([10, 0])
                        .width(Length::Fill),
                ));
            }
            col_of(
                vec![
                    set_head(app, h2, sub),
                    set_panel(rows),
                    Element::from(
                        Container::new(row_of(
                            vec![Element::from(
                                button(txt_c(app.tr("t.add-category"), 11.5, pal().txt2))
                                    .padding([6, 12])
                                    .on_press(Msg::CatAdd)
                                    .style(|_t: &Theme, _s| button::Style {
                                        background: Some(pal().chip_bg.into()),
                                        border: iced::border::rounded(9),
                                        ..Default::default()
                                    }),
                            )],
                            8.0,
                        ))
                        .width(Length::Fill)
                        .align_x(if app.rtl() {
                            Alignment::End
                        } else {
                            Alignment::Start
                        }),
                    ),
                    set_panel(vec![
                        set_row(
                            app,
                            "t.scan-completed-downloads-automatically",
                            "t.antivirus-runs-right-after-assembly",
                            set_tgl(
                                sv.auto_virus_scan,
                                true,
                                Msg::SetToggle("auto_virus_scan", !sv.auto_virus_scan),
                            ),
                            None,
                            false,
                        ),
                        set_row(
                            app,
                            "t.antivirus-command",
                            "t.executed-with-the-file-path",
                            Element::from(
                                text_input("", &app.set_text)
                                    .on_input(Msg::TextChanged)
                                    .on_submit(Msg::SetText("virus_cmd"))
                                    .padding([6, 10])
                                    .size(11.0)
                                    .width(Length::Fixed(230.0)),
                            ),
                            None,
                            true,
                        ),
                    ]),
                ],
                14.0,
            )
        }
        4 => {
            let mut rows: Vec<Element<'static, Msg>> = Vec::new();
            let n = sv.queues.len();
            for (i, (name, conc, fin)) in sv.queues.iter().enumerate() {
                let count = app.items.iter().filter(|it| &it.queue == name).count();
                let running = app
                    .items
                    .iter()
                    .any(|it| &it.queue == name && it.state == "downloading");
                let enabled = settings_array(app, "queues")
                    .and_then(|a| {
                        a.get(i)
                            .and_then(|q| q.get("enabled"))
                            .and_then(|v| v.as_bool())
                    })
                    .unwrap_or(true);
                rows.push(set_row(
                    app,
                    name,
                    &queue_row_sentence(app, count, *conc, finish_word(app, fin)),
                    // Running is derived from the engine's own items in this queue; Idle is
                    // the absence of one. Scheduled and Paused have no field in the settings
                    // reply, so they are not painted at all.
                    // enabled is the engine's own field, so a queue it has switched off is a
                    // real Paused rather than a guess. Nothing is running in a paused queue.
                    if !enabled {
                        chip(app.tr("t.paused"), Some(pal().warn))
                    } else if running {
                        chip(app.tr("t.running"), Some(pal().good))
                    } else {
                        chip(app.tr("t.idle"), None)
                    },
                    // The finish action now lives in the one control below, so the per-queue
                    // note that used to explain the row button is gone with it.
                    None,
                    i + 1 == n,
                ));
            }
            col_of(
                vec![
                    set_head(app, h2, sub),
                    set_panel(rows),
                    set_panel(vec![
                        set_row(
                            app,
                            "t.restart-failed-files",
                            "t.attempts-before-giving-up",
                            set_box("—".into(), false, true, 90.0),
                            Some("set.no-backing"),
                            false,
                        ),
                        set_row(
                            app,
                            "t.backoff-ladder",
                            "t.exponential-between-attempts",
                            set_box(
                                "1 \u{2192} 2 \u{2192} 4 \u{2192} 8 \u{2192} 16 \u{2192} 30 s"
                                    .into(),
                                false,
                                true,
                                200.0,
                            ),
                            Some("set.no-backing"),
                            false,
                        ),
                        set_row(
                            app,
                            "t.when-queue-completes",
                            "t.default-action",
                            Element::from(
                                button(row_of(
                                    order(
                                        app.rtl(),
                                        vec![
                                            txt_c(
                                                finish_word(
                                                    app,
                                                    &sv.queues
                                                        .first()
                                                        .map(|q| q.2.clone())
                                                        .unwrap_or_default(),
                                                ),
                                                11.5,
                                                pal().txt,
                                            ),
                                            filler(),
                                            txt_c("\u{2304}", 9.0, pal().txt3),
                                        ],
                                    ),
                                    6.0,
                                ))
                                .padding([5, 10])
                                .on_press(Msg::QueueFinishAll)
                                .style(|_t: &Theme, _s| {
                                    button::Style {
                                        background: Some(pal().card.into()),
                                        border: iced::border::rounded(9)
                                            .width(1.0)
                                            .color(pal().line),
                                        ..Default::default()
                                    }
                                }),
                            ),
                            // This control now writes on_finish for every queue, so the
                            // per-queue sentence that explained the row button would be false.
                            None,
                            true,
                        ),
                    ]),
                    // The reference's Open scheduler (index.html:2579, a .btn.gho with
                    // data-open="scheduler") opens the scheduler surface. The engine backs that
                    // surface - schedulerGet reads the windows, schedulerSet writes them - and
                    // the header's own button opens the same dialog, so this is a live control
                    // rather than an inert one, and no sentence stands in for it.
                    row_of(
                        order(
                            app.rtl(),
                            vec![
                                btn(app.tr("t.open-scheduler"), false, Msg::Scheduler),
                                filler(),
                            ],
                        ),
                        6.0,
                    ),
                ],
                14.0,
            )
        }
        6 => {
            let mut menu = app.catalog.menu();
            menu.sort_by_key(|l| lang_rank(&l.code, &l.name));
            let n = menu.len();
            let cell = |w: f32, e: Element<'static, Msg>| -> Element<'static, Msg> {
                Element::from(
                    Container::new(e)
                        .width(Length::Fixed(w))
                        .align_x(if app.rtl() {
                            Alignment::End
                        } else {
                            Alignment::Start
                        }),
                )
            };
            let mut rows: Vec<Element<'static, Msg>> = Vec::new();
            let head_row = row_of(
                order(
                    app.rtl(),
                    vec![
                        cell(300.0, txt_c(app.tr("settings.language"), 10.0, pal().txt3)),
                        cell(190.0, txt_c(app.tr("set.col-native"), 10.0, pal().txt3)),
                        cell(90.0, txt_c(app.tr("set.col-coverage"), 10.0, pal().txt3)),
                        cell(80.0, txt_c(app.tr("t.status"), 10.0, pal().txt3)),
                        filler(),
                    ],
                ),
                14.0,
            );
            rows.push(Element::from(
                Container::new(head_row).padding([6, 0]).width(Length::Fill),
            ));
            rows.push(hline());
            for (i, l) in menu.iter().enumerate() {
                let on = l.code == app.lang;
                let name = row_of(
                    order(
                        app.rtl(),
                        vec![
                            chip(l.code.to_uppercase(), None),
                            bold(l.name.clone(), 12.5, pal().txt),
                            filler(),
                        ],
                    ),
                    8.0,
                );
                let status: Element<'static, Msg> = if on {
                    chip(app.tr("set.in-use"), Some(pal().acc))
                } else {
                    Element::from(
                        button(txt_c(app.tr("set.use"), 11.0, pal().txt2))
                            .padding([5, 10])
                            .on_press(Msg::SetLanguage(l.code.clone()))
                            .style(|_t: &Theme, _s| button::Style {
                                background: Some(pal().chip_bg.into()),
                                border: iced::border::rounded(9),
                                ..Default::default()
                            }),
                    )
                };
                let line = row_of(
                    order(
                        app.rtl(),
                        vec![
                            cell(300.0, name),
                            cell(190.0, txt_c(l.native.clone(), 12.0, pal().txt2)),
                            cell(
                                90.0,
                                if l.coverage == 0 {
                                    txt_c("—", 12.0, pal().txt3)
                                } else {
                                    txt_c(ltr_run(&format!("{}%", l.coverage)), 12.0, pal().txt2)
                                },
                            ),
                            cell(80.0, status),
                            filler(),
                        ],
                    ),
                    14.0,
                );
                let line = Element::from(Container::new(line).padding([9, 0]).width(Length::Fill));
                rows.push(line);
                if i + 1 < n {
                    rows.push(hline());
                }
            }
            if n == 0 {
                rows.push(set_row(
                    app,
                    "t.language",
                    "settings.no_catalog",
                    set_box("—".into(), false, true, 90.0),
                    None,
                    true,
                ));
            }
            let sub6 = app.tr_n("set.packs", n as u64);
            col_of(
                vec![
                    set_head(app, h2, &sub6),
                    txt_c(app.tr("set.coverage-gap"), 10.5, pal().txt3),
                    set_panel(rows),
                    // The import drop zone and the sentence that says what dropping does
                    // (index.html:2646). iced has no toast, so that sentence is the note under
                    // the box rather than a popup.
                    set_dropzone(app, "t.import-community-language-pack-zip-drop-here-or"),
                    txt_c(
                        app.tr("t.community-packs-are-not-installed-by-this-build"),
                        10.5,
                        pal().txt3,
                    ),
                    // The Community packs panel (index.html:2647-2651): a head with the
                    // not-in-this-build chip and the body sentence. The kit's table of named
                    // translators is invented sample data and is deliberately not copied.
                    set_panel(vec![
                        row_of(
                            order(
                                app.rtl(),
                                vec![
                                    bold(app.tr("t.community-packs"), 12.5, pal().txt),
                                    filler(),
                                    chip_xs(app.tr("t.not-in-this-build"), 20.0, 10.0, app.rtl()),
                                ],
                            ),
                            6.0,
                        ),
                        txt_c(
                            app.tr("t.no-community-pack-is-downloaded-or-installed-by"),
                            11.0,
                            pal().txt3,
                        ),
                    ]),
                ],
                14.0,
            )
        }
        8 => {
            // The reference's three panels: site logins, video tools, maintenance. The logins
            // panel shows no rows because the engine stores logins but has no RPC that adds,
            // tests or removes one, and the kit's two rows are sample logins, not this user's.
            let ph = |title: &str, sub: Option<&str>| -> Element<'static, Msg> {
                let mut parts = vec![bold(app.tr(title), 12.5, pal().txt)];
                if let Some(s2) = sub {
                    parts.push(filler());
                    parts.push(txt_c(app.tr(s2), 10.5, pal().txt3));
                }
                row_of(order(app.rtl(), parts), 8.0)
            };
            col_of(
                vec![
                    set_head(app, h2, sub),
                    set_panel(vec![
                        ph("t.site-logins", Some("t.encrypted-with-windows-dpapi")),
                        txt_c(app.tr("set.site-logins-gap"), 10.5, pal().txt3),
                        hline(),
                        set_row(
                            app,
                            "t.per-download-overrides",
                            "t.headers-ua-referrer-editable-per-item-properties",
                            btn(app.tr("t.docs"), false, Msg::OpenUrl(DOCS_URL.to_string())),
                            Some("set.pd-overrides-gap"),
                            true,
                        ),
                    ]),
                    set_panel(vec![
                        ph("t.video-tools", None),
                        set_row(
                            app,
                            "t.yt-dlp",
                            "",
                            set_tgl(
                                sv.ytdlp_enabled,
                                true,
                                Msg::SetToggle("ytdlp_enabled", !sv.ytdlp_enabled),
                            ),
                            None,
                            false,
                        ),
                        set_row(
                            app,
                            "set.ytdlp-path",
                            "",
                            edit_field(app, "ytdlp_path", sv.ytdlp_path.clone(), 300.0, false),
                            Some("set.path-hint"),
                            false,
                        ),
                        set_row(
                            app,
                            "t.ffmpeg",
                            "",
                            set_box("—".into(), false, true, 90.0),
                            Some("set.ffmpeg-gap"),
                            true,
                        ),
                    ]),
                    set_panel(vec![
                        ph("t.maintenance", None),
                        row_of(
                            order(
                                app.rtl(),
                                vec![
                                    btn_off(app.tr("t.wipe-staging-files")),
                                    btn_off(app.tr("t.reset-settings")),
                                    btn(app.tr("t.open-cli-reference"), false, Msg::OpenCli),
                                    filler(),
                                ],
                            ),
                            8.0,
                        ),
                        txt_c(app.tr("set.maintenance-gap"), 10.5, pal().txt3),
                    ]),
                ],
                14.0,
            )
        }
        7 => {
            // The reference's swatches are the theme itself, not a label: a 30px surface in
            // the theme's own colour with "Aa" set in the theme's ink at the old CSS's
            // .sw-txt size (11px/800) at the tile's bottom-left, the accent dot (.sw::after,
            // 14px) in its top-right corner, and the name under the tile. Looks are the same
            // tile without the dot: the surface is the mode's own background and the Aa is
            // set in that mode's ink.
            // index.html .sw: a two-stop linear gradient at 135deg in the theme's own colours,
            // with "Aa" in the reference's ink at the tile's bottom-left and the accent dot
            // 12px at its top-right corner (index.html:856-860 and 2658-2672). A look is the
            // same tile without the dot, and ivory, slate, clay and carbon are gradients too
            // (index.html:645-654).
            // Both marks are absolute in the same 30px surface and overlap vertically, so
            // they are stacked layers here rather than a column: the dot at right:7 top:7
            // (12px, index.html:2658) and the "Aa" at left:7 bottom:4, 11px/800, line-height
            // 1 (index.html:860).
            let swatch = move |from: Color,
                               to: Color,
                               ink: Color,
                               dot: Option<Color>|
                  -> Element<'static, Msg> {
                let mut layers: Vec<Element<'static, Msg>> = Vec::new();
                if let Some(d) = dot {
                    layers.push(Element::from(
                        Container::new(
                            Container::new(text(" "))
                                .width(Length::Fixed(12.0))
                                .height(Length::Fixed(12.0))
                                .style(move |_t: &Theme| container::Style {
                                    background: Some(d.into()),
                                    border: iced::border::rounded(6),
                                    ..Default::default()
                                }),
                        )
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .padding([7, 7])
                        .align_x(Alignment::End)
                        .align_y(Alignment::Start),
                    ));
                }
                layers.push(Element::from(
                    Container::new(bold("Aa", 11.0, ink))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .padding(iced::Padding {
                            top: 0.0,
                            right: 0.0,
                            bottom: 2.0,
                            left: 7.0,
                        })
                        .align_x(Alignment::Start)
                        .align_y(Alignment::End),
                ));
                let bg = iced::gradient::Linear::new(135.0_f32.to_radians())
                    .add_stop(0.0, from)
                    .add_stop(1.0, to);
                Element::from(
                    Container::new(
                        Stack::with_children(layers)
                            .width(Length::Fill)
                            .height(Length::Fill),
                    )
                    .width(Length::Fill)
                    .height(Length::Fixed(30.0))
                    .style(move |_t: &Theme| container::Style {
                        background: Some(bg.into()),
                        border: iced::border::rounded(8),
                        ..Default::default()
                    }),
                )
            };
            let tile = move |label: String,
                             from: Color,
                             to: Color,
                             ink: Color,
                             dot: Option<Color>,
                             id: &'static str|
                  -> Element<'static, Msg> {
                // Which tile carries `.on`: the one the window is painting with, read from the
                // same place the palette is, so the ring and the colours cannot disagree.
                let on = match id.strip_prefix("look:") {
                    Some(l) => look_applied().as_deref() == Some(l),
                    None => theme_applied().as_deref() == Some(id),
                };
                // .thchip.on is border 1px accText plus box-shadow 0 0 0 3px accSoft
                // (index.html:855), and a shadow does not take layout space. iced paints
                // inside the layout box, so the ring is a 3px wrapper border and the grid
                // gaps drop from the reference's 9 to 3, keeping its 115px pitch (106
                // column + 9 gap) and its row pitch.
                let tile_box = Element::from(
                    Container::new(
                        Container::new(col_of(
                            vec![
                                swatch(from, to, ink, dot),
                                Element::from(
                                    Container::new(txt_c(label, 11.0, pal().txt2))
                                        .width(Length::Fill)
                                        .align_x(Alignment::Center),
                                ),
                            ],
                            7.0,
                        ))
                        .width(Length::Fill)
                        .padding(9)
                        .style(move |_t: &Theme| container::Style {
                            background: Some(pal().card.into()),
                            border: iced::border::Border {
                                color: if on { pal().acc } else { pal().line },
                                width: if on { 1.5 } else { 1.0 },
                                radius: 12.0.into(),
                            },
                            ..Default::default()
                        }),
                    )
                    .width(Length::Fixed(108.0))
                    .padding(3)
                    .style(move |_t: &Theme| container::Style {
                        border: iced::border::Border {
                            color: if on {
                                pal().acc_soft
                            } else {
                                Color::TRANSPARENT
                            },
                            width: 3.0,
                            radius: 15.0.into(),
                        },
                        ..Default::default()
                    }),
                );
                // `.thchip` is a button in the reference and every chip on this page applies
                // what it draws: a theme chip calls `applyTheme`, a look chip `applyLook`.
                match id.strip_prefix("look:") {
                    Some(l) => {
                        Element::from(mouse_area(tile_box).on_press(Msg::SetLook(l.to_string())))
                    }
                    None => {
                        Element::from(mouse_area(tile_box).on_press(Msg::SetTheme(id.to_string())))
                    }
                }
            };
            // The reference's grid mirrors with the page: in RTL the first tile sits at the
            // right edge, so each line is reversed before it is laid out. Without this the
            // rail, the headings and the notes mirror and the tile row alone stays LTR.
            let rtl = app.rtl();
            let grid = |tiles: Vec<Element<'static, Msg>>| -> Element<'static, Msg> {
                let mut lines: Vec<Element<'static, Msg>> = Vec::new();
                let mut line: Vec<Element<'static, Msg>> = Vec::new();
                for t in tiles {
                    line.push(t);
                    if line.len() == 7 {
                        if rtl {
                            line.reverse();
                        }
                        lines.push(row_of(std::mem::take(&mut line), 3.0));
                    }
                }
                if !line.is_empty() {
                    if rtl {
                        line.reverse();
                    }
                    lines.push(row_of(line, 3.0));
                }
                col_of(lines, 3.0)
            };
            // Theme swatches: (name, gradient start, gradient end, ink, accent dot).
            let themes: Vec<Element<'static, Msg>> = vec![
                tile(
                    app.tr("t.ocean"),
                    c(0xED, 0xEF, 0xF7),
                    c(0xDC, 0xE6, 0xF6),
                    c(0x1A, 0x25, 0x40),
                    Some(c(0x1B, 0x70, 0xDB)),
                    "ocean",
                ),
                tile(
                    app.tr("t.emerald"),
                    c(0xED, 0xF7, 0xF2),
                    c(0xD7, 0xEE, 0xE2),
                    c(0x1A, 0x25, 0x40),
                    Some(c(0x18, 0x9A, 0x54)),
                    "emerald",
                ),
                tile(
                    app.tr("t.teal"),
                    c(0xEC, 0xF6, 0xF6),
                    c(0xD8, 0xEC, 0xEC),
                    c(0x1A, 0x25, 0x40),
                    Some(c(0x14, 0x91, 0x9B)),
                    "teal",
                ),
                tile(
                    app.tr("t.violet"),
                    c(0xF2, 0xEF, 0xFB),
                    c(0xE4, 0xDD, 0xF7),
                    c(0x1A, 0x25, 0x40),
                    Some(c(0x7C, 0x3A, 0xED)),
                    "violet",
                ),
                tile(
                    app.tr("t.amber"),
                    c(0xFB, 0xF3, 0xE4),
                    c(0xF6, 0xE6, 0xC8),
                    c(0x1A, 0x25, 0x40),
                    Some(c(0xD9, 0x82, 0x0B)),
                    "amber",
                ),
                tile(
                    app.tr("t.indigo"),
                    c(0xEE, 0xEF, 0xFB),
                    c(0xDF, 0xE2, 0xF7),
                    c(0x1A, 0x25, 0x40),
                    Some(c(0x4F, 0x46, 0xE5)),
                    "indigo",
                ),
                tile(
                    app.tr("t.graphite"),
                    c(0xF0, 0xF2, 0xF5),
                    c(0xDF, 0xE3, 0xEA),
                    c(0x1A, 0x25, 0x40),
                    Some(c(0x64, 0x74, 0x8B)),
                    "graphite",
                ),
                tile(
                    app.tr("t.navy-dark"),
                    c(0x0A, 0x1E, 0x41),
                    c(0x0D, 0x25, 0x49),
                    c(0xE8, 0xED, 0xF6),
                    Some(c(0x4E, 0x96, 0xEE)),
                    "l-sky",
                ),
                tile(
                    app.tr("t.teal-dark"),
                    c(0x07, 0x21, 0x1D),
                    c(0x0A, 0x2E, 0x28),
                    c(0xE8, 0xED, 0xF6),
                    Some(c(0x2D, 0xD4, 0xBF)),
                    "l-teal",
                ),
                tile(
                    app.tr("t.violet-dark"),
                    c(0x1B, 0x16, 0x36),
                    c(0x24, 0x1D, 0x45),
                    c(0xE8, 0xED, 0xF6),
                    Some(c(0xA7, 0x8B, 0xFA)),
                    "l-violet",
                ),
                tile(
                    app.tr("t.cyan-dark"),
                    c(0x04, 0x20, 0x2B),
                    c(0x07, 0x30, 0x3F),
                    c(0xE8, 0xED, 0xF6),
                    Some(c(0x22, 0xD3, 0xEE)),
                    "l-cyan",
                ),
                tile(
                    app.tr("t.amber-dark"),
                    c(0x2A, 0x1E, 0x08),
                    c(0x3A, 0x2A, 0x0C),
                    c(0xE8, 0xED, 0xF6),
                    Some(c(0xF5, 0x9E, 0x0B)),
                    "l-amber",
                ),
                tile(
                    app.tr("t.indigo-dark"),
                    c(0x14, 0x1A, 0x3C),
                    c(0x1B, 0x22, 0x50),
                    c(0xE8, 0xED, 0xF6),
                    Some(c(0x81, 0x8C, 0xF8)),
                    "l-indigo",
                ),
                tile(
                    app.tr("t.slate-dark"),
                    c(0x1A, 0x22, 0x30),
                    c(0x23, 0x2D, 0x3F),
                    c(0xE8, 0xED, 0xF6),
                    Some(c(0x94, 0xA3, 0xB8)),
                    "l-slate",
                ),
            ];
            // Look tiles: (name, gradient start, gradient end, ink). No dot.
            let looks: Vec<Element<'static, Msg>> = vec![
                tile(
                    app.tr("t.flat"),
                    Color::WHITE,
                    Color::WHITE,
                    c(0x1A, 0x25, 0x40),
                    None,
                    "look:flat",
                ),
                tile(
                    app.tr("t.soft"),
                    Color::WHITE,
                    Color::WHITE,
                    c(0x1A, 0x25, 0x40),
                    None,
                    "look:soft",
                ),
                tile(
                    app.tr("t.paper"),
                    c(0xFA, 0xF6, 0xEE),
                    c(0xFA, 0xF6, 0xEE),
                    c(0x1A, 0x25, 0x40),
                    None,
                    "look:paper",
                ),
                tile(
                    app.tr("t.ivory"),
                    c(0xFD, 0xFB, 0xF4),
                    c(0xF4, 0xED, 0xDC),
                    c(0x1A, 0x25, 0x40),
                    None,
                    "look:ivory",
                ),
                tile(
                    app.tr("t.slate"),
                    c(0xF1, 0xF4, 0xF8),
                    c(0xD9, 0xE0, 0xEA),
                    c(0x1A, 0x25, 0x40),
                    None,
                    "look:slate",
                ),
                tile(
                    app.tr("t.glass"),
                    c(0xE7, 0xEE, 0xF8),
                    c(0xE7, 0xEE, 0xF8),
                    c(0x1A, 0x25, 0x40),
                    None,
                    "look:glass",
                ),
                tile(
                    app.tr("t.3d"),
                    Color::WHITE,
                    Color::WHITE,
                    c(0x1A, 0x25, 0x40),
                    None,
                    "look:d3",
                ),
                tile(
                    app.tr("t.clay"),
                    Color::WHITE,
                    c(0xE9, 0xED, 0xF5),
                    c(0x1A, 0x25, 0x40),
                    None,
                    "look:clay",
                ),
                tile(
                    app.tr("t.neon"),
                    c(0x0E, 0x18, 0x30),
                    c(0x0E, 0x18, 0x30),
                    c(0xE8, 0xED, 0xF6),
                    None,
                    "look:neon",
                ),
                tile(
                    app.tr("t.carbon"),
                    c(0x20, 0x29, 0x3A),
                    c(0x14, 0x1B, 0x28),
                    c(0xE8, 0xED, 0xF6),
                    None,
                    "look:carbon",
                ),
            ];
            let theme_rows = vec![
                row_of(
                    order(
                        app.rtl(),
                        vec![
                            bold(app.tr("t.themes-2"), 12.5, pal().txt),
                            filler(),
                            // The reference's own line beside the heading
                            // (index.html:2654). It used to say applying a theme was not in
                            // this release; the sentence that says what the chip does goes in
                            // the commit that makes the chip do it.
                            txt_c(
                                app.tr("t.click-to-apply-live-accent-changes-instantly"),
                                10.5,
                                pal().txt3,
                            ),
                        ],
                    ),
                    8.0,
                ),
                grid(themes),
                txt_c(
                    format!("{}: {}", app.tr("set.theme-now"), sv.theme),
                    10.5,
                    pal().txt3,
                ),
            ];
            let look_rows = vec![
                row_of(
                    order(
                        app.rtl(),
                        vec![
                            bold(app.tr("t.looks-10-appearance-modes"), 12.5, pal().txt),
                            filler(),
                            txt_c(
                                app.tr("t.preview-here-apply-live-saved-with-your-profile"),
                                10.5,
                                pal().txt3,
                            ),
                        ],
                    ),
                    8.0,
                ),
                grid(looks),
            ];
            // Mini Monitor: the engine carries no setting for the overlay, so the panel is
            // here in the reference's shape, off, with the engine's own reason under it.
            let mini_rows = vec![
                row_of(
                    order(
                        app.rtl(),
                        vec![
                            bold(app.tr("t.mini-monitor"), 12.5, pal().txt),
                            filler(),
                            txt_c(
                                app.tr("t.floating-speed-widget-idm-style"),
                                10.5,
                                pal().txt3,
                            ),
                        ],
                    ),
                    8.0,
                ),
                set_row(
                    app,
                    "t.show-mini-monitor",
                    "t.always-on-top-overlay",
                    pill(true, false),
                    Some("set.no-backing"),
                    true,
                ),
                row_of(
                    order(
                        app.rtl(),
                        vec![
                            select_col(app, "t.size", "t.normal"),
                            select_col(app, "t.position", "t.right-edge"),
                            select_col(app, "t.graph", "t.speed-60-s"),
                        ],
                    ),
                    12.0,
                ),
            ];
            // RTL: the reference's own demo box, mirrored with the window because the demo is
            // the mirror. There is no control in this panel for the engine to fail to back.
            let rtl_rows = vec![
                row_of(
                    order(
                        app.rtl(),
                        vec![
                            bold(app.tr("t.rtl-2"), 12.5, pal().txt),
                            filler(),
                            txt_c(
                                app.tr("t.full-mirror-for-arabic-community-packs"),
                                10.5,
                                pal().txt3,
                            ),
                        ],
                    ),
                    8.0,
                ),
                Element::from(
                    Container::new(col_of(
                        vec![
                            bold(app.tr("t.msg-6f7684"), 12.0, pal().txt),
                            txt_c(app.tr("t.msg-59d34d"), 11.0, pal().txt3),
                        ],
                        4.0,
                    ))
                    .width(Length::Fill)
                    .padding(12)
                    .align_x(Alignment::End)
                    .style(|_t: &Theme| container::Style {
                        background: Some(pal().chip_bg.into()),
                        border: iced::border::rounded(10),
                        ..Default::default()
                    }),
                ),
            ];
            col_of(
                vec![
                    set_head(app, h2, sub),
                    set_panel(theme_rows),
                    set_panel(look_rows),
                    set_panel(mini_rows),
                    set_panel(rtl_rows),
                ],
                14.0,
            )
        }
        9 => {
            let n = app.rss_feeds.len();
            // The reference puts Check now in the panel's heading, not on a row of its own.
            let mut rows: Vec<Element<'static, Msg>> = vec![row_of(
                order(
                    app.rtl(),
                    vec![
                        bold(app.tr("t.feeds"), 12.5, pal().txt),
                        filler(),
                        btn(app.tr("t.check-now"), false, Msg::RssRefresh),
                    ],
                ),
                8.0,
            )];
            for (i, (name, url, on)) in app.rss_feeds.iter().enumerate() {
                rows.push(set_row(
                    app,
                    name,
                    url,
                    if *on {
                        chip(app.tr("set.rss-on"), Some(pal().good))
                    } else {
                        chip(app.tr("set.rss-off"), None)
                    },
                    None,
                    i + 1 == n && app.rss_note.is_empty(),
                ));
            }
            if n == 0 {
                rows.push(Element::from(
                    Container::new(txt_c(app.tr("set.rss-none"), 11.5, pal().txt3))
                        .padding([10, 0])
                        .width(Length::Fill),
                ));
            }
            if !app.rss_note.is_empty() {
                rows.push(Element::from(
                    Container::new(txt_c(
                        format!("{} — {}", app.tr("set.rss-unreach"), app.rss_note),
                        11.5,
                        pal().txt3,
                    ))
                    .padding([10, 0])
                    .width(Length::Fill),
                ));
            }
            let add = col_of(
                vec![
                    txt_c(app.tr("t.feed-url-https-rss-xml"), 10.5, pal().txt3),
                    row_of(
                        order(
                            app.rtl(),
                            vec![
                                Element::from(
                                    text_input("", &app.rss_url)
                                        .on_input(Msg::RssUrl)
                                        .on_submit(Msg::RssAdd)
                                        .padding([5, 8])
                                        .size(11.0)
                                        .width(Length::Fixed(300.0)),
                                ),
                                btn(app.tr("set.rss-add"), false, Msg::RssAdd),
                                filler(),
                            ],
                        ),
                        8.0,
                    ),
                ],
                4.0,
            );
            rows.push(Element::from(
                Container::new(add).padding([9, 0]).width(Length::Fill),
            ));
            col_of(
                vec![
                    set_head(app, h2, sub),
                    set_panel(rows),
                    set_panel(vec![set_row(
                        app,
                        "t.auto-rules",
                        "",
                        btn_off(app.tr("set.rss-add-rule")),
                        Some("set.rss-rules-gap"),
                        true,
                    )]),
                    // The reference's third panel. The engine keeps the check interval on each
                    // feed, dedupes by guid unconditionally, and has no silent-capture setting,
                    // so the three switches are shown disabled with one sentence under them.
                    set_panel(vec![
                        Element::from(
                            checkbox(true)
                                .label(app.tr("t.check-feeds-every-15-minutes-rotates-with-the-al"))
                                .text_size(11.5)
                                .size(16.0),
                        ),
                        Element::from(
                            checkbox(true)
                                .label(app.tr("t.apply-the-episode-filter-after-both-rule-and-fee"))
                                .text_size(11.5)
                                .size(16.0),
                        ),
                        Element::from(
                            checkbox(false)
                                .label(app.tr("t.capture-silently-without-the-add-dialog-default"))
                                .text_size(11.5)
                                .size(16.0),
                        ),
                        txt_c(app.tr("set.rss-check-gap"), 10.5, pal().txt3),
                    ]),
                ],
                14.0,
            )
        }
        5 => {
            // The state is measured, never promised: a dead bridge shows the unreachable
            // line and both buttons stay off with the reason under them.
            let live = app.bridge.map(|(_, l)| l).unwrap_or(false);
            let state_key = if live {
                "t.connected-live-bridge-answered-on-7272"
            } else {
                "t.bridge-unreachable-no-answer-on-127-0-0-1-7272"
            };
            let tone = if live {
                pal().good
            } else {
                c(0xD9, 0x9B, 0x1C)
            };
            let state = strip_dot(&app.tr(state_key));
            let card = |name: &str, first: &str| browser_card(app, name, &state, tone, first);
            col_of(
                vec![
                    set_head(app, h2, sub),
                    row_of(
                        vec![
                            card("t.chrome", "t.reconnect"),
                            card("t.firefox", "t.connect"),
                        ],
                        12.0,
                    ),
                    row_of(vec![card("t.edge", "t.reconnect"), filler()], 12.0),
                    set_panel(vec![set_row(
                        app,
                        "t.extension-package",
                        "t.connector-2-6-0",
                        col_dir(
                            app,
                            vec![
                                row_of(
                                    order(
                                        app.rtl(),
                                        vec![
                                            btn_off_dim(app.tr("t.copy-extension")),
                                            btn_off_dim(app.tr("t.open-folder")),
                                        ],
                                    ),
                                    7.0,
                                ),
                                txt_c(app.tr("set.no-backing"), 10.5, pal().txt3),
                            ],
                            6.0,
                        ),
                        None,
                        true,
                    )]),
                    set_panel(vec![
                        // The wizard's sentence is long, so it sits under the title at the
                        // panel's own width instead of being squeezed into the trailing
                        // column, where it wrapped into a stack and ran into the row below.
                        col_of(
                            vec![
                                bold(app.tr("t.pairing-wizard"), 12.5, pal().txt),
                                txt_c(app.tr("t.13-8-help-afraim72"), 10.5, pal().txt3),
                            ],
                            2.0,
                        ),
                        set_row(
                            app,
                            "t.pair-a-browser-2",
                            "t.6-hkcu-7272-hmac",
                            col_dir(
                                app,
                                vec![
                                    btn_off_dim(app.tr("t.pair-a-browser-3")),
                                    txt_c(app.tr("set.no-backing"), 10.5, pal().txt3),
                                ],
                                6.0,
                            ),
                            None,
                            true,
                        ),
                    ]),
                    set_panel(vec![
                        row_of(
                            order(
                                app.rtl(),
                                vec![
                                    bold(app.tr("t.floating-button-on-videos"), 12.5, pal().txt),
                                    filler(),
                                    txt_c(
                                        app.tr("t.style-syncs-from-these-settings"),
                                        10.5,
                                        pal().txt3,
                                    ),
                                ],
                            ),
                            8.0,
                        ),
                        pill_style(app),
                        row_of(
                            order(
                                app.rtl(),
                                vec![
                                    select_col(app, "t.size", "t.medium"),
                                    select_col(app, "t.position", "t.bottom-right"),
                                    select_col(app, "t.per-site-override", "t.default"),
                                ],
                            ),
                            12.0,
                        ),
                        set_row(
                            app,
                            "t.hide-for-5-minutes",
                            "t.per-video-remembered-globally-per-site",
                            pill(true, false),
                            Some("set.no-backing"),
                            false,
                        ),
                        set_row(
                            app,
                            "t.adopt-completed-browser-downloads",
                            "t.take-over-downloads-started-in-the-browser",
                            pill(true, false),
                            Some("set.no-backing"),
                            true,
                        ),
                    ]),
                    set_panel(vec![
                        row_of(
                            order(
                                app.rtl(),
                                vec![
                                    bold(app.tr("t.security"), 12.5, pal().txt),
                                    filler(),
                                    txt_c(app.tr("t.local-http-bridge"), 10.5, pal().txt3),
                                ],
                            ),
                            8.0,
                        ),
                        set_row_extra(
                            app,
                            "t.signed-bridge",
                            ("t.port-7272-token-nonce-origin-check-local-only", true),
                            btn(app.tr("t.regenerate"), false, Msg::BridgeRegen),
                            None,
                            app.bridge_note.clone(),
                            false,
                        ),
                        set_row(
                            app,
                            "t.afraim72-protocol-launch",
                            "t.starts-the-app-if-closed-always-allow-once",
                            pill(true, false),
                            Some("set.no-backing"),
                            false,
                        ),
                        set_row(
                            app,
                            "t.capture-torrent-magnets",
                            "t.from-any-tab-including-open-shadow-roots",
                            pill(true, false),
                            Some("set.no-backing"),
                            true,
                        ),
                    ]),
                ],
                14.0,
            )
        }
        _ => col_of(vec![set_head(app, h2, sub)], 14.0),
    }
}

fn sched_load(app: &mut App) {
    match app.src.rpc("schedulerGet", serde_json::json!({})) {
        Ok(v) => {
            let list = v
                .get("scheduler")
                .and_then(|s| s.get("windows"))
                .and_then(|w| w.as_array())
                .cloned()
                .unwrap_or_default();
            app.sched = list
                .iter()
                .map(|w| {
                    let text =
                        |k: &str| w.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
                    let days = w
                        .get("days")
                        .and_then(|d| d.as_array())
                        .map(|a| {
                            a.iter()
                                .filter_map(|x| x.as_u64())
                                .map(|x| x as u8)
                                .collect()
                        })
                        .unwrap_or_default();
                    let kbps = w
                        .get("speed_limit_kbps")
                        .and_then(|x| x.as_i64())
                        .unwrap_or(0) as i32;
                    (text("start_hm"), text("end_hm"), days, kbps)
                })
                .collect();
            app.sched_note = String::new();
        }
        Err(e) => {
            app.sched.clear();
            app.sched_note = e;
        }
    }
}

fn scheduler_dialog(app: &App) -> Element<'static, Msg> {
    // .dialog.scheduler is 1000x648 with a 252-wide queue aside and a main column carrying
    // three tabs. The old build painted one column of labelled rows, which is why the pair
    // showed two different screens.
    let icon = Element::from(
        Container::new(Element::from(
            canvas::Canvas::new(Glyph { kind: 5 })
                .width(Length::Fixed(20.0))
                .height(Length::Fixed(20.0)),
        ))
        .width(Length::Fixed(40.0))
        .height(Length::Fixed(40.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(|_t: &Theme| container::Style {
            background: Some(pal().acc_soft.into()),
            border: iced::border::rounded(12),
            ..Default::default()
        }),
    );
    let head = Element::from(
        Container::new(row_of(
            order(
                app.rtl(),
                vec![
                    icon,
                    col_of(
                        vec![
                            bold(app.tr("t.scheduler"), 15.0, pal().txt),
                            txt_c(app.tr("dlg.scheduler-sub"), 11.5, pal().txt3),
                        ],
                        2.0,
                    ),
                    filler(),
                    Element::from(
                        button(txt_c("✕", 13.0, pal().txt3))
                            .padding([4, 7])
                            .on_press(Msg::CloseDialog)
                            .style(|_t: &Theme, _s| button::Style {
                                background: None,
                                text_color: pal().txt3,
                                ..Default::default()
                            }),
                    ),
                ],
            ),
            12.0,
        ))
        .padding([16, 20])
        .width(Length::Fill),
    );

    // The queues the engine actually has: every queue named by an item. A list painted from
    // nothing would be decoration.
    let mut queues: Vec<String> = Vec::new();
    for it in &app.items {
        if !it.queue.is_empty() && !queues.contains(&it.queue) {
            queues.push(it.queue.clone());
        }
    }
    if queues.is_empty() {
        queues.push("Main".to_string());
    }
    // The aside is a column of rows and the column's cross axis is the physical left, so every
    // row in it sat against the left edge of the sidebar. `al` is the reading edge.
    let al = if app.rtl() {
        Alignment::End
    } else {
        Alignment::Start
    };
    let mut qlist: Vec<Element<'static, Msg>> = vec![Element::from(
        Container::new(txt_c(app.tr("t.queues"), 10.5, pal().txt3))
            .padding([2, 8])
            .width(Length::Fill)
            .align_x(al),
    )];
    for (i, q) in queues.iter().enumerate() {
        let on = i == 0;
        let name = q.clone();
        let count = app.items.iter().filter(|it| &it.queue == q).count();
        qlist.push(Element::from(
            Container::new(col_dir(
                app,
                vec![
                    bold(name, 13.0, pal().txt),
                    // The count the engine reports, with the noun form this language asks
                    // for: t.items carries one form per CLDR category.
                    txt_c(app.tr_n("t.items", count as u64), 11.0, pal().txt3),
                ],
                2.0,
            ))
            .padding([10, 12])
            .width(Length::Fill)
            .align_x(al)
            .style(move |_t: &Theme| container::Style {
                background: Some(
                    if on {
                        pal().acc_soft
                    } else {
                        Color::TRANSPARENT
                    }
                    .into(),
                ),
                border: iced::border::rounded(11),
                ..Default::default()
            }),
        ));
    }
    qlist.push(Element::from(
        Container::new(txt_c("", 1.0, pal().txt3)).height(Length::Fill),
    ));
    qlist.push(Element::from(
        Container::new(row_of(
            order(
                app.rtl(),
                vec![
                    btn(app.tr("t.new"), false, Msg::SchedAdd),
                    btn(app.tr("t.delete"), false, Msg::SchedDel(0)),
                ],
            ),
            7.0,
        ))
        .width(Length::Fill)
        .align_x(al),
    ));
    let aside = Element::from(
        Container::new(col_of(qlist, 4.0))
            .width(Length::Fixed(252.0))
            .height(Length::Fill)
            .padding(12)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().nav_bg.into()),
                ..Default::default()
            }),
    );

    let mut tab_items: Vec<Element<'static, Msg>> = Vec::new();
    for t in 0..3u8 {
        let label = app.tr(["t.schedule", "t.files-in-the-queue", "t.data-quota"][t as usize]);
        let on = app.sched_tab == t;
        tab_items.push(Element::from(
            button(txt_c(label, 12.5, if on { pal().txt } else { pal().txt2 }))
                .padding([8, 18])
                .on_press(Msg::SchedTab(t))
                .style(move |_t: &Theme, _s| button::Style {
                    background: Some(if on { pal().card } else { Color::TRANSPARENT }.into()),
                    text_color: if on { pal().txt } else { pal().txt2 },
                    border: iced::border::rounded(9),
                    ..Default::default()
                }),
        ));
    }
    let tabs = Element::from(
        Container::new(row_of(order(app.rtl(), tab_items), 4.0))
            .padding(4)
            .width(Length::Fill)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().pills_bg.into()),
                border: iced::border::rounded(12),
                ..Default::default()
            }),
    );

    let panel = |rows: Vec<Element<'static, Msg>>| -> Element<'static, Msg> {
        Element::from(
            Container::new(col_of(rows, 10.0))
                .padding([12, 14])
                .width(Length::Fill)
                .style(|_t: &Theme| container::Style {
                    background: Some(pal().surface3.into()),
                    border: iced::border::rounded(13).width(1.0).color(pal().line),
                    ..Default::default()
                }),
        )
    };

    let page: Element<'static, Msg> = match app.sched_tab {
        1 => {
            let mut rows: Vec<Element<'static, Msg>> = Vec::new();
            for it in &app.items {
                rows.push(row_of(
                    order(
                        app.rtl(),
                        vec![
                            bold(it.name.clone(), 12.0, pal().txt),
                            filler(),
                            txt_c(human_bytes(it.size), 11.0, pal().txt3),
                        ],
                    ),
                    8.0,
                ));
            }
            if rows.is_empty() {
                rows.push(txt_c(app.tr("set.sched-empty"), 11.5, pal().txt3));
            }
            panel(rows)
        }
        2 => panel(vec![txt_c(app.tr("set.sched-quota-gap"), 11.5, pal().txt3)]),
        _ => {
            let (start_hm, end_hm, days, kbps) = app
                .sched
                .first()
                .cloned()
                .unwrap_or_else(|| (String::new(), String::new(), (0..7u8).collect(), 0));
            let fld = |k: u8, v: String| -> Element<'static, Msg> {
                Element::from(
                    text_input("", &v)
                        .on_input(move |s| Msg::SchedField(0, k, s))
                        .padding([6, 9])
                        .size(11.5)
                        .width(Length::Fixed(92.0)),
                )
            };
            let mut chips: Vec<Element<'static, Msg>> = Vec::new();
            for d in 0..7u8 {
                let on = days.contains(&d);
                let fg = if on { Color::WHITE } else { pal().txt3 };
                chips.push(Element::from(
                    button(col_of(
                        vec![
                            txt_c(app.tr(&format!("day.{d}")), 11.0, fg),
                            txt_c(app.tr(&format!("daylong.{d}")), 9.0, fg),
                        ],
                        0.0,
                    ))
                    .width(Length::Fixed(46.0))
                    .height(Length::Fixed(42.0))
                    .padding([4, 6])
                    .on_press(Msg::SchedDay(0, d))
                    .style(move |_t: &Theme, _s| button::Style {
                        background: Some(if on { pal().acc } else { pal().chip_bg }.into()),
                        border: iced::border::rounded(11),
                        ..Default::default()
                    }),
                ));
            }
            let p1 = panel(vec![row_of(
                order(
                    app.rtl(),
                    vec![
                        field(app, "t.start-at"),
                        fld(0, start_hm),
                        field(app, "t.stop-at"),
                        fld(1, end_hm),
                        filler(),
                    ],
                ),
                10.0,
            )]);
            let p2 = panel(vec![
                field(app, "t.active-days"),
                row_of(order(app.rtl(), chips), 7.0),
                row_of(
                    order(
                        app.rtl(),
                        vec![
                            field(app, "t.speed-limit"),
                            fld(2, kbps.to_string()),
                            txt_c(app.tr("unit.kbps"), 10.5, pal().txt3),
                            filler(),
                        ],
                    ),
                    6.0,
                ),
            ]);
            // The engine's ScheduleWindow carries start, end, days and a speed cap. It has no
            // one-time or periodic plan, no retry ladder and no data quota, so those are one
            // sentence rather than controls that cannot be operated.
            let p3 = panel(vec![txt_c(app.tr("set.sched-rail-gap"), 11.5, pal().txt3)]);
            col_of(vec![p1, p2, p3], 14.0)
        }
    };

    let main = Element::from(
        Container::new(col_of(
            vec![
                Element::from(Container::new(tabs).padding([12, 16]).width(Length::Fill)),
                Element::from(Container::new(page).padding([0, 16]).width(Length::Fill)),
            ],
            0.0,
        ))
        .width(Length::Fill)
        .height(Length::Fill),
    );

    let body = Element::from(
        Container::new(row_of(order(app.rtl(), vec![aside, main]), 0.0))
            .width(Length::Fill)
            .height(Length::Fill),
    );

    let mut foot_rows: Vec<Element<'static, Msg>> = Vec::new();
    if !app.sched_note.is_empty() {
        foot_rows.push(txt_c(
            format!("{} — {}", app.tr("set.sched-unreach"), app.sched_note),
            11.0,
            pal().txt3,
        ));
    }
    foot_rows.push(filler());
    foot_rows.push(btn(app.tr("t.apply"), true, Msg::SchedApply));
    foot_rows.push(btn(app.tr("t.close"), false, Msg::CloseDialog));
    let foot = Element::from(
        Container::new(row_of(order(app.rtl(), foot_rows), 8.0))
            .padding([12, 16])
            .width(Length::Fill),
    );

    Element::from(
        Container::new(col_of(vec![head, body, foot], 0.0))
            .width(Length::Fixed(1000.0))
            .height(Length::Fixed(648.0))
            .style(|_t: &Theme| container::Style {
                background: Some(Color::WHITE.into()),
                border: iced::border::rounded(16),
                ..Default::default()
            }),
    )
}

fn settings_dialog(app: &App) -> Element<'static, Msg> {
    let page = (app.set_page as usize).min(9);
    let sub = format!("t.set-sub-{}", SET_PAGE_IDS[page]);
    let gear = Element::from(
        Container::new(nav_icon(0, pal().acc))
            .width(Length::Fixed(46.0))
            .height(Length::Fixed(46.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().acc_soft.into()),
                border: iced::border::rounded(13),
                ..Default::default()
            }),
    );
    let head = Element::from(
        Container::new(row_of(
            order(
                app.rtl(),
                vec![
                    gear,
                    col_of(
                        vec![
                            bold(app.tr("t.options"), 15.0, pal().txt),
                            txt_c(app.tr(&sub), 11.5, pal().txt3),
                        ],
                        2.0,
                    ),
                    filler(),
                    Element::from(
                        button(txt_c("✕", 13.0, pal().txt3))
                            .padding([4, 7])
                            .on_press(Msg::CloseDialog)
                            .style(|_t: &Theme, _s| button::Style {
                                background: None,
                                text_color: pal().txt3,
                                ..Default::default()
                            }),
                    ),
                ],
            ),
            12.0,
        ))
        .padding([16, 20])
        .width(Length::Fill),
    );
    // Every page in the rail is built and pressable; `live` stays in the signature because
    // the colour of an inert entry is still what a page that loses its body would need.
    let mut nav_items: Vec<Element<'static, Msg>> = Vec::new();
    for (i, (label, _)) in SET_PAGES.iter().enumerate() {
        nav_items.push(set_nav(app, i as u8, label, true));
    }
    let nav = Element::from(
        Container::new(col_of(nav_items, 3.0))
            .width(Length::Fixed(238.0))
            .height(Length::Fill)
            .padding(12)
            .style(|_t: &Theme| container::Style {
                background: Some(pal().nav_bg.into()),
                ..Default::default()
            }),
    );
    let main = Element::from(
        Container::new(scrollable(settings_page(app)).height(Length::Fill))
            .width(Length::Fill)
            .padding([18, 20]),
    );
    let body = Element::from(
        Row::with_children(order(app.rtl(), vec![nav, vline(), main])).height(Length::Fill),
    );
    let foot = Element::from(
        Container::new(row_of(
            order(
                app.rtl(),
                vec![
                    wide(txt_c(app.tr("set.foot"), 10.5, pal().txt3)),
                    btn(app.tr("t.ok"), true, Msg::CloseDialog),
                    btn(app.tr("t.cancel"), false, Msg::SettingsCancel),
                ],
            ),
            8.0,
        ))
        .padding([12, 20])
        .width(Length::Fill),
    );
    Element::from(
        Container::new(Column::with_children(vec![head, body, foot]).height(Length::Fill))
            .width(Length::Fixed(1100.0))
            .height(Length::Fixed(706.0))
            .style(|_t: &Theme| container::Style {
                background: Some(pal().card.into()),
                border: iced::border::rounded(16),
                shadow: card_shadow(),
                ..Default::default()
            }),
    )
}

#[cfg(test)]
mod slider_tests {
    use super::slider_value;

    /// The track the RTL page actually draws: 218px of slider row minus the
    /// thumb padding at each end. LTR must read the minimum on the left, RTL on
    /// the right, and both must agree in the middle.
    #[test]
    fn the_minimum_sits_on_the_left_in_ltr_and_on_the_right_in_rtl() {
        let w = 218.0;
        let at = |rtl: bool, x: f32| slider_value(rtl, x, w, 1, 64, 0);
        assert_eq!(at(false, 9.0), 1);
        assert_eq!(at(false, w - 9.0), 64);
        assert_eq!(at(true, 9.0), 64);
        assert_eq!(at(true, w - 9.0), 1);
        assert_eq!(at(false, w / 2.0), at(true, w / 2.0));
        // past either end the value stops at the bound instead of wrapping
        assert_eq!(at(false, -40.0), 1);
        assert_eq!(at(true, w + 40.0), 1);
    }
}

#[cfg(test)]
mod shipped_catalog_tests {
    use super::*;

    /// The crate's fixture must never reach the binary: a key that lives only in
    /// assets/en.json has to come back as its own name from the shipped catalogue.
    #[test]
    fn the_shipped_catalog_does_not_embed_the_crate_fixture() {
        let c = Catalog::load(std::path::Path::new("/tmp/afraim72-no-such-lang-dir"));
        assert_eq!(c.t("en", "dev.fixture-only"), "dev.fixture-only");
    }
}

#[cfg(test)]
mod parity_tests {
    use super::*;

    #[test]
    fn cat_merge_keeps_fields_the_editor_does_not_show() {
        let base = serde_json::json!({ "name": "Video", "folder": "/v", "enabled": true });
        let buf = [
            "  Video  ".to_string(),
            " /movies ".to_string(),
            "mp4  mkv".to_string(),
        ];
        let out = cat_merge(Some(&base), &buf);
        assert_eq!(out["name"], "Video");
        assert_eq!(out["folder"], "/movies");
        assert_eq!(out["extensions"], serde_json::json!(["mp4", "mkv"]));
        assert_eq!(out["enabled"], true);
    }

    #[test]
    fn cat_merge_from_nothing_is_a_fresh_row() {
        let buf = ["Docs".to_string(), "/d".to_string(), "".to_string()];
        let out = cat_merge(None, &buf);
        assert_eq!(out["name"], "Docs");
        assert_eq!(out["extensions"], serde_json::json!([]));
        // All five of the engine's Category fields go out, empty rather than absent.
        assert_eq!(out["site_pattern"], "");
        assert_eq!(out["parent"], "");
    }

    #[test]
    fn language_order_is_english_then_arabic_then_alphabetical() {
        let mut v = [
            ("ar".to_string(), "Arabic".to_string()),
            ("fr".to_string(), "French".to_string()),
            ("zh".to_string(), "Chinese".to_string()),
            ("en".to_string(), "English".to_string()),
            ("de".to_string(), "German".to_string()),
        ];
        v.sort_by_key(|(c, n)| lang_rank(c, n));
        let codes: Vec<&str> = v.iter().map(|(c, _)| c.as_str()).collect();
        assert_eq!(codes, vec!["en", "ar", "zh", "fr", "de"]);
    }

    #[test]
    fn rss_rows_reads_the_engine_reply() {
        let v = serde_json::json!({ "feeds": [
            { "name": "Show", "url": "https://e.test/f.xml", "enabled": true },
            { "url": "https://e.test/g.xml" }
        ]});
        let rows = rss_rows(&v);
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows[0],
            ("Show".to_string(), "https://e.test/f.xml".to_string(), true)
        );
        assert_eq!(rows[1].0, "");
        assert!(!rows[1].2);
        assert!(rss_rows(&serde_json::json!({})).is_empty());
    }
}

#[cfg(all(test, debug_assertions))]
mod proof_hook_tests {
    use super::App;

    /// The five hooks the window carries, in one list so the test that proves their default
    /// cannot drift from the call sites. `AFRAIM72_RPC_LOG` is the seventh and it lives in the
    /// demo's own bridge, where its test proves it end to end: the log file is absent with the
    /// variable unset and written with it set.
    const WINDOW_HOOKS: [&str; 5] = [
        "AFRAIM72_ADD_URL",
        "AFRAIM72_SETTINGS_TEST",
        "AFRAIM72_PICK_TEST",
        "AFRAIM72_CONTENT_CLOSE",
        "AFRAIM72_CLIP_TEST",
    ];

    /// The promise of a guard is that nothing happens when it is unset, and an untested guard
    /// is how it stops guarding. `None` here is the variable being unset.
    #[test]
    fn a_proof_hook_is_off_unless_its_variable_is_set() {
        assert!(
            !App::proof_hook_enabled(None),
            "an unset hook must not fire, or a plain run does whatever the last proof did"
        );
        assert_eq!(
            App::proof_hook_enabled(Some("1")),
            cfg!(debug_assertions),
            "a set hook fires in a debug build and never in a release one"
        );
        for name in WINDOW_HOOKS {
            assert!(
                std::env::var(name).is_err(),
                "{name} is set in this environment; the unset default can only be shown with none of them set"
            );
            assert!(
                App::proof_hook_var(name).is_none(),
                "{name} unset must fire nothing, or a plain run does whatever the last proof did"
            );
        }
        println!(
            "PROOF HOOK GUARD: unset=false set={} (debug_assertions={}), {} window hooks unset -> none fires",
            App::proof_hook_enabled(Some("1")),
            cfg!(debug_assertions),
            WINDOW_HOOKS.len()
        );
    }

    /// Every window hook has to read its variable through `proof_hook_var`, and read it once.
    /// An eighth hook written the old way would leave the default unproven, so the file itself
    /// is the thing checked rather than a list someone has to remember to extend.
    #[test]
    fn every_window_hook_is_read_through_the_one_predicate() {
        let src = include_str!("view.rs");
        let body = src
            .split("mod proof_hook_tests")
            .next()
            .expect("view.rs has a body before its tests");
        for name in WINDOW_HOOKS {
            let needle = format!("proof_hook_var(\"{name}\")");
            let raw = format!("std::env::var(\"{name}\")");
            assert!(
                !body.lines().any(|l| l.contains(&raw)),
                "{name} is still read raw somewhere in view.rs"
            );
            let hits: Vec<&str> = body.lines().filter(|l| l.contains(&needle)).collect();
            assert_eq!(
                hits.len(),
                1,
                "{name} must be read in exactly one place, found {}",
                hits.len()
            );
            assert!(
                hits[0].contains("proof_hook_var("),
                "{name} is read outside proof_hook_var, so nothing proves it is inert when unset: {}",
                hits[0].trim()
            );
        }
        println!(
            "PROOF HOOK GUARD: {} window hooks, each read once through proof_hook_var",
            WINDOW_HOOKS.len()
        );
    }
}

#[cfg(test)]
mod count_tests {
    use super::counted;
    use crate::i18n::Catalog;
    use std::path::Path;

    fn catalog() -> Catalog {
        Catalog::load(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../afraim72-core/assets/lang")
                .as_path(),
        )
    }

    /// A counted string must come back as a word with the count in it, never as the count
    /// alone. counted()'s last resort is `n.to_string()`, so a key that is missing from a
    /// shipped pack paints a bare number with no noun beside it - the panel reads "1" and
    /// nothing says what one of. This walks the built catalogue for the languages this
    /// build ships and fails on that shape, for the counts the rules distinguish.
    #[test]
    fn the_connections_count_is_never_a_bare_number() {
        let cat = catalog();
        for lang in ["en", "ar"] {
            for n in [0u64, 1, 2, 3, 11] {
                let s = counted(&cat, lang, "torrent.connections", n);
                assert!(
                    !s.contains("torrent.connections"),
                    "{lang} n={n}: the raw key was painted: {s:?}"
                );
                assert_ne!(
                    s,
                    n.to_string(),
                    "{lang} n={n}: the count came back alone - torrent.connections has no \
                     form this catalogue can use"
                );
                assert!(
                    s.chars().any(|c| c.is_alphabetic()),
                    "{lang} n={n}: no word beside the count: {s:?}"
                );
            }
        }
    }

    /// Where the language's own form carries the count as {0}, the number is in the result.
    /// Arabic's one and two put the number inside the word, so the check is made on English,
    /// whose both forms carry the slot.
    #[test]
    fn the_english_count_carries_the_number() {
        let cat = catalog();
        for n in [0u64, 1, 2, 3, 11] {
            let s = counted(&cat, "en", "torrent.connections", n);
            assert!(s.contains(&n.to_string()), "en n={n}: {s:?}");
        }
    }
}

#[cfg(test)]
mod conn_tests {
    use super::{conn_rows, Item};

    fn item(segs: Vec<(i64, i64)>) -> Item {
        Item {
            id: "1".into(),
            name: "a.bin".into(),
            host: "cdn.example.com".into(),
            url: "https://cdn.example.com/a.bin".into(),
            folder: "D:\\Downloads".into(),
            size: 100,
            state: "Downloading".into(),
            progress: 0.5,
            speed_bps: 0,
            parts: segs.len() as u32,
            seg_frac: segs
                .iter()
                .map(|(r, s)| *r as f32 / (*s).max(1) as f32)
                .collect(),
            seg_bytes: segs,
            resumable: false,
            limit_bps: 0,
            queue: "Main".into(),
        }
    }

    /// One row per segment the engine reports, numbered from one, with the bytes that segment
    /// has received and the state word the reference prints for its fraction.
    #[test]
    fn the_connections_table_has_one_row_per_segment() {
        let tr = |k: &str| k.to_string();
        let it = item(vec![(10, 10), (5, 10), (0, 10)]);
        let rows = conn_rows(&tr, &it);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].0, "1");
        assert_eq!(rows[0].1, "10 B");
        assert_eq!(rows[2].2, "t.status-send-get");
        assert_eq!(rows[0].2, "t.status-completed");
        assert_eq!(rows[1].2, "t.status-receiving-data");
        assert_eq!(rows[0].3, super::Conn::Done);
        assert_eq!(rows[1].3, super::Conn::Active);
        assert_eq!(rows[2].3, super::Conn::Waiting);
    }

    /// A segment whose span is zero cannot divide: it reads as waiting rather than NaN.
    #[test]
    fn a_zero_span_segment_waits() {
        let tr = |k: &str| k.to_string();
        let rows = conn_rows(&tr, &item(vec![(0, 0)]));
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].2, "t.status-send-get");
    }
}

#[cfg(test)]
mod size_tests {
    use super::{fmt_size, fmt_size_known};

    /// One rule for every size: binary units (B, KiB, MiB, GiB, TiB), no fraction below a
    /// KiB, two decimals at GiB and TiB and one below that. These are the numbers the
    /// reference prints in its own size column - 1.77 GiB, 927.0 MiB, 101.4 KiB, 6.2 MiB,
    /// 69 B - and the units are binary because the divisor is 1024.
    #[test]
    fn a_size_picks_its_unit_from_the_magnitude() {
        assert_eq!(fmt_size(0), "0 B");
        assert_eq!(fmt_size(69), "69 B");
        assert_eq!(fmt_size(1023), "1023 B");
        assert_eq!(fmt_size(1024), "1.0 KiB");
        assert_eq!(fmt_size(1_048_576), "1.0 MiB");
        assert_eq!(fmt_size(1_572_864), "1.5 MiB");
        assert_eq!(fmt_size(104_857_600), "100.0 MiB");
        assert_eq!(fmt_size(927 * 1_048_576), "927.0 MiB");
        assert_eq!(fmt_size(1_073_741_824), "1.00 GiB");
        assert_eq!(fmt_size(16 * 1_073_741_824), "16.00 GiB");
        assert_eq!(fmt_size(1_099_511_627_776), "1.00 TiB");
    }

    /// A total the engine has not named yet is a dash, never a number.
    ///
    /// -1 is not a theoretical value: the engine reports it for a downloading item until the
    /// total is known, and it is why this case exists at all. Casting it to u64 wrapped to
    /// u64::MAX, which divided by 1024^3 is exactly 17179869184.00, and that is what a
    /// downloading row printed beside a GB label while the same row read "30 MB" once the
    /// item finished. Any fixture that carries only real sizes cannot show this case: keep
    /// one item with an unknown total in the render data, or the dash is never on screen.
    #[test]
    fn an_unknown_total_is_a_dash_and_never_a_byte_count() {
        assert_eq!(fmt_size_known(-1), "—");
        assert_eq!(fmt_size_known(0), "—");
        assert_eq!(fmt_size_known(30 * 1_048_576), "30.0 MiB");
        assert_eq!(fmt_size_known(16 * 1_073_741_824), "16.00 GiB");
        // The value the wrapped cast produced must not be reachable through this door.
        assert_ne!(fmt_size_known(-1), fmt_size(u64::MAX));
    }
}

#[cfg(test)]
mod ext_tests {
    use super::ext_of;

    /// The preview tile's type comes from the address and from nothing else: no probe, no
    /// network, and no borrowing the first row of the list.
    #[test]
    fn the_type_comes_from_the_address() {
        assert_eq!(
            ext_of("https://x.test/a/b/movie.mp4").as_deref(),
            Some("MP4")
        );
        assert_eq!(
            ext_of("https://x.test/a/b/movie.MKV?x=1"),
            Some("MKV".to_string())
        );
        assert_eq!(ext_of("https://x.test/a.tar.gz"), Some("GZ".to_string()));
        assert_eq!(ext_of("https://x.test/watch?v=ep12"), None);
        assert_eq!(ext_of("https://x.test/"), None);
        assert_eq!(ext_of(""), None);
        assert_eq!(ext_of("magnet:?xt=urn:btih:abc"), None);
        assert_eq!(ext_of("https://x.test/file."), None);
        assert_eq!(ext_of("https://x.test/a b.mp4"), Some("MP4".to_string()));
    }
}

#[cfg(test)]
mod seg_tests {
    use super::{seg_fill, SegFill};

    /// The reference paints one bar per part from that part's own fraction (index.html:3073),
    /// so the three states are read from the fraction and nothing else.
    #[test]
    fn a_part_bar_reads_its_own_fraction() {
        assert_eq!(seg_fill(0.0), SegFill::Off);
        assert_eq!(seg_fill(0.001), SegFill::Active);
        assert_eq!(seg_fill(0.5), SegFill::Active);
        assert_eq!(seg_fill(0.999), SegFill::Active);
        assert_eq!(seg_fill(1.0), SegFill::Full);
        assert_eq!(seg_fill(2.0), SegFill::Full);
    }
}

#[cfg(test)]
mod dialog_reachability_tests {
    //! Every dialog the window can open, and what opens it.
    //!
    //! A dialog that nothing opens is not a dialog, it is a picture of one: the render
    //! harness can paint it, so a screenshot proves it exists while no user can reach it.
    //! This module holds that fact down. Each variant of `Dialog` is classified below, and
    //! the match is exhaustive, so a new dialog does not compile until its route is stated.
    //!
    //! The classification is held to the source in three ways: a dialog with a route must
    //! actually open when its message is dispatched through `update`; that message must be
    //! constructed somewhere outside `boot()` (the harness builds messages without a
    //! cursor, so a message built there is not a control); and a dialog with no route must
    //! have exactly one construction site, the harness. Add a route to one of those and the
    //! test fails, which is the point: it fails before the deletion that removes the last
    //! real route, not after.
    use super::*;

    /// A source that answers nothing. The dialogs below open before anything is asked of the
    /// engine, so an empty answer is enough to drive them.
    struct NoEngine;

    impl Source for NoEngine {
        fn version(&self) -> String {
            "0.0.0".to_string()
        }
        fn items(&self) -> Vec<Item> {
            Vec::new()
        }
        fn speed_bps(&self) -> u64 {
            0
        }
        fn torrents(&self) -> Vec<String> {
            Vec::new()
        }
        fn settings(&self) -> SettingsView {
            SettingsView {
                folder: String::new(),
                start_with_windows: false,
                clipboard_monitor: false,
                capture_extensions: String::new(),
                max_segments: 0,
                max_per_host: 0,
                user_agent: String::new(),
                mark_web_files: false,
                auto_virus_scan: false,
                virus_cmd: String::new(),
                min_free_mb: 0,
                categories: Vec::new(),
                queues: Vec::new(),
                ytdlp_enabled: false,
                ytdlp_path: String::new(),
                theme: "light".to_string(),
            }
        }
        fn rpc(&self, _m: &str, _p: serde_json::Value) -> Result<serde_json::Value, String> {
            Ok(serde_json::Value::Null)
        }
        fn set_paused(&self, _id: &str, _p: bool) -> Result<(), String> {
            Ok(())
        }
        /// No engine behind this double: a document cannot be read, and the interface shows
        /// the source's words - of which there are none here.
        fn probe_torrent_file(&self, _path: &str) -> Result<TorrentContent, String> {
            Err(String::new())
        }
    }

    /// Where a dialog is opened from in the shipped window.
    enum Route {
        /// A control sends this message and `update` opens the dialog. The name is the
        /// message variant, so the source scan below can look for it.
        Message(&'static str, fn() -> Msg),
        /// A keystroke opens it. There is no control to press, and the handler is the route.
        Key,
        /// The engine refuses a start and the window raises it, quoting what the refusal said.
        /// The name is the prefix the refusal is recognised by; the numbers in the dialog are
        /// the engine's own, read out of that sentence.
        Refusal(&'static str),
    }

    fn route(d: Dialog) -> Route {
        match d {
            Dialog::Url => Route::Message("AddUrl", || Msg::AddUrl),
            Dialog::Torrent => Route::Message("AddTorrent", || Msg::AddTorrent),
            Dialog::Content => Route::Message("OpenContent", || Msg::OpenContent),
            Dialog::Grabber => Route::Message("AddVideo", || Msg::AddVideo),
            Dialog::Cli => Route::Message("OpenCli", || Msg::OpenCli),
            Dialog::About => Route::Message("OpenAbout", || Msg::OpenAbout),
            Dialog::Upd => Route::Message("CheckUpdates", || Msg::CheckUpdates),
            Dialog::Progress => Route::Message("ShowItem", || Msg::ShowItem("1".to_string())),
            Dialog::Scheduler => Route::Message("Scheduler", || Msg::Scheduler),
            Dialog::Stats => Route::Message("OpenStats", || Msg::OpenStats),
            Dialog::Picker => Route::Message("PickOpen", || Msg::PickOpen(0)),
            Dialog::Delete => Route::Key,
            // index.html:1371: the header's Settings pill is data-open="settings" and opens
            // #dlg-settings, so the Options dialog is a route, not a dialog with none.
            Dialog::Settings => Route::Message("OpenSettings", || Msg::OpenSettings),
            // index.html:2941: the row menu's Move / Rename raises a "prototype" toast in the
            // page and no dialog markup exists, so the route is this build's own line in the
            // menu - and that line is what the source scan finds.
            Dialog::MoveRename => {
                Route::Message("CtxMoveRename", || Msg::CtxMoveRename("1".to_string()))
            }
            // The reference opens its save window from the video flow's own Download: the
            // grabber's button opens this dialog, and the dialog's Start download is what
            // reaches the engine.
            Dialog::VideoInfo => Route::Message("OpenVideoInfo", || Msg::OpenVideoInfo),
            // The engine's disk guard refuses the start and says what it needed and what the
            // volume had; the window raises this dialog with those numbers.
            Dialog::NoSpace => Route::Refusal("disk guard: "),
            // A resume whose range no longer fits comes back from the transport as
            // "Range Not Satisfiable" (afraim72-core/src/http_transport.rs): the bytes the
            // partial was built from are not the bytes on the server any more.
            Dialog::Changed => Route::Refusal("Range Not Satisfiable"),
        }
    }

    fn every_dialog() -> Vec<Dialog> {
        vec![
            Dialog::Url,
            Dialog::Torrent,
            Dialog::Content,
            Dialog::VideoInfo,
            Dialog::Grabber,
            Dialog::NoSpace,
            Dialog::Changed,
            Dialog::Cli,
            Dialog::About,
            Dialog::Upd,
            Dialog::Delete,
            Dialog::Progress,
            Dialog::Settings,
            Dialog::Scheduler,
            Dialog::Stats,
            Dialog::Picker,
        ]
    }

    /// This file, at compile time. Relative to the file rather than the crate, because the
    /// demo build compiles this same source from its own manifest.
    const SOURCE: &str = include_str!("view.rs");

    /// The source with `boot()` cut out: what the harness does without a cursor is not a
    /// control, and a message built there must not count as a route.
    fn source_without_the_harness() -> String {
        let start = SOURCE
            .find("fn boot() -> (Self, Task<Msg>) {")
            .expect("boot() is the harness and this test is anchored to it");
        let mut depth = 0i32;
        let mut end = start;
        for (i, c) in SOURCE[start..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = start + i + 1;
                        break;
                    }
                }
                _ => {}
            }
        }
        let harness_cut = format!("{}{}", &SOURCE[..start], &SOURCE[end..]);
        // And this module is cut too: it names every message it looks for, so reading it
        // would count the test's own mention as a route.
        let tests_at = harness_cut
            .find("mod dialog_reachability_tests")
            .expect("this module is the last thing in the file");
        harness_cut[..tests_at].to_string()
    }

    fn count(hay: &str, needle: &str) -> usize {
        hay.matches(needle).count()
    }

    fn fresh_app() -> App {
        let _guard = BOOT_LOCK.lock().expect("the boot lock is not poisoned");
        let boot: Boot = (
            Box::new(NoEngine),
            Catalog::load(std::path::Path::new("/tmp/afraim72-no-such-lang-dir")),
            "en".to_string(),
            "light".to_string(),
            ShellPrefs::default(),
        );
        *BOOT.lock().expect("the boot cell is not poisoned") = Some(boot);
        let (app, _task) = App::boot();
        app
    }

    #[test]
    fn every_dialog_with_a_route_opens_from_its_message() {
        for d in every_dialog() {
            let Route::Message(_, make) = route(d) else {
                continue;
            };
            let mut app = fresh_app();
            assert!(
                app.dialog.is_none(),
                "{d:?}: the window opened a dialog by itself"
            );
            let _ = update(&mut app, make());
            assert_eq!(
                app.dialog,
                Some(d),
                "{d:?} did not open from its own message"
            );
        }
    }

    #[test]
    fn every_opening_message_is_sent_from_outside_the_render_harness() {
        let shipped = source_without_the_harness();
        for d in every_dialog() {
            let Route::Message(name, _) = route(d) else {
                continue;
            };
            let token = format!("Msg::{name}");
            // One mention is the handler arm that opens the dialog. A route needs a second
            // one: a control that sends it.
            assert!(
                count(&shipped, &token) >= 2,
                "{d:?}: nothing outside the harness sends {token}, so no user can open it"
            );
        }
    }

    #[test]
    fn a_refusal_dialog_is_raised_where_the_engine_refuses() {
        for d in every_dialog() {
            let Route::Refusal(prefix) = route(d) else {
                continue;
            };
            assert!(
                !prefix.is_empty(),
                "{d:?}: a refusal route needs the words it recognises"
            );
            let site = format!("app.dialog = Some(Dialog::{d:?})");
            assert_eq!(
                count(&source_without_the_harness(), &site),
                1,
                "{d:?}: a refusal route needs exactly one construction site outside the harness"
            );
        }
    }

    /// A 416 is the only thing this window is told when a resume no longer fits. The dialog
    /// carries the catalogue's dash for the two ETags and the two dates - core reports none -
    /// and the size of the item it is about.
    #[test]
    fn the_range_refusal_raises_the_changed_dialog_with_what_is_known() {
        let mut app = fresh_app();
        assert!(changed_from_range(
            &mut app,
            "Range Not Satisfiable (416)",
            "1.23 GB"
        ));
        assert_eq!(app.dialog, Some(Dialog::Changed));
        assert_eq!(app.alert[4], "1.23 GB");
        assert!(
            app.alert[..4].iter().all(|x| x == "\u{2014}"),
            "a tag or a date was invented: {:?}",
            app.alert
        );
        let mut app = fresh_app();
        assert!(!changed_from_range(&mut app, "connection reset", "1.23 GB"));
        assert!(
            app.dialog.is_none(),
            "an unrelated failure raised the dialog"
        );
    }

    /// The chooser prints the engine's own figures: the sentence `disk_guard::check_room`
    /// writes is the only place they come from, and a sentence this window cannot read raises
    /// no dialog at all.
    #[test]
    fn the_disk_guard_sentence_gives_the_chooser_its_figures() {
        let mut app = fresh_app();
        let said = "disk guard: 5637144576 needed (download 3489660928 + floor 2147483648) \
                    but only 1288490188 bytes free on D:\\Downloads";
        assert!(no_space_from_guard(&mut app, said, "os-img-amd64.iso"));
        assert_eq!(app.dialog, Some(Dialog::NoSpace));
        assert_eq!(
            app.alert,
            vec![
                "os-img-amd64.iso".to_string(),
                human_bytes(5637144576),
                human_bytes(1288490188),
                "D:\\Downloads".to_string(),
            ]
        );
        let mut app = fresh_app();
        assert!(!no_space_from_guard(&mut app, "some other refusal", "x"));
        assert!(
            app.dialog.is_none(),
            "an unreadable refusal raised a dialog"
        );
    }

    #[test]
    fn the_queues_page_is_gone_and_the_pill_opens_the_scheduler() {
        let shipped = source_without_the_harness();
        assert_eq!(
            count(&shipped, concat!("Screen::", "Torrents")),
            0,
            "the reference has no queues page (index.html:1153 is data-open=\"scheduler\")"
        );
        assert_eq!(count(&shipped, concat!("fn torrents_", "screen")), 0);
        // The pill that used to point at that screen opens the scheduler dialog now.
        assert!(
            shipped.contains("tab_pill_link(app.tr(\"t.queues\"), false, pad_x, Msg::Scheduler)")
        );
    }
}

#[cfg(test)]
mod picker_return_tests {
    use super::{after_picker_closes, Dialog};

    /// Browse on the settings screen opens folder mode, and the settings screen is the page
    /// the person was working on, so closing the picker must leave no dialog behind. Before
    /// this was fixed the picker sent folder mode back to a `Dialog::Settings` the window
    /// never opened, which put an Options dialog on top of the screen that asked for a folder.
    #[test]
    fn folder_mode_closes_to_nothing() {
        assert_eq!(after_picker_closes(4), None);
    }

    /// The torrent dialog's save-at picker is the one picker that does go back to a dialog.
    #[test]
    fn the_torrent_pickers_close_back_to_its_dialog() {
        assert_eq!(after_picker_closes(5), Some(Dialog::Content));
    }

    /// The two above only hold while no picker path sends the window at an Options dialog.
    /// This reads the two paths themselves - the CloseDialog arm and pick_go - because the
    /// dialog's own variant still exists until it is removed, and what matters here is that
    /// nothing returns to it. This is the test that was red before the fix.
    #[test]
    fn no_picker_path_returns_to_an_options_dialog() {
        let src = include_str!("view.rs");
        let body = src
            .split("mod picker_return_tests")
            .next()
            .expect("view.rs has a body before its tests");
        let close_arm = body
            .split("Msg::CloseDialog =>")
            .nth(1)
            .and_then(|rest| rest.split("Msg::Menu(").next())
            .expect("view.rs has a CloseDialog arm");
        let pick_go = body
            .split("fn pick_go(app: &mut App)")
            .nth(1)
            .and_then(|rest| rest.split("\nfn ").next())
            .expect("view.rs has pick_go");
        for (name, text) in [("Msg::CloseDialog", close_arm), ("pick_go", pick_go)] {
            assert!(
                !text.contains("Dialog::Settings"),
                "{name} still sends the window at an Options dialog"
            );
        }
    }
}

#[cfg(test)]
mod settings_write_tests {
    //! The Options dialog's footer tells the person every change is written to the engine as
    //! they make it. These tests hold the dialog to that sentence at the seam the shipped
    //! window uses: they watch the `settingsWrite` calls the dialog actually makes, including
    //! the one for a value that is still sitting in a field when OK is clicked.

    use super::*;

    /// A source that answers every call and keeps what it was asked, so a test reads the
    /// writes the dialog made instead of trusting that they happened.
    #[derive(Clone, Default)]
    pub(super) struct Recorder(std::sync::Arc<Mutex<Vec<(String, serde_json::Value)>>>);

    impl Recorder {
        /// Every call the interface made, in the order it made them.
        pub(super) fn calls(&self) -> Vec<(String, serde_json::Value)> {
            self.0.lock().expect("the log is not poisoned").clone()
        }

        /// The patch of every settingsWrite the dialog sent, in the order it sent them.
        pub(super) fn patches(&self) -> Vec<serde_json::Value> {
            self.0
                .lock()
                .expect("the log is not poisoned")
                .iter()
                .filter(|(m, _)| m == "settingsWrite")
                .map(|(_, p)| p["patch"].clone())
                .collect()
        }
    }

    impl Source for Recorder {
        fn version(&self) -> String {
            "0.0.0".to_string()
        }
        fn items(&self) -> Vec<Item> {
            // One finished row, so the context menu has an item to act on.
            vec![Item {
                id: "1".to_string(),
                name: "a.bin".to_string(),
                host: "cdn.example.com".to_string(),
                url: "https://cdn.example.com/a.bin".to_string(),
                size: 1024,
                state: "Completed".to_string(),
                progress: 1.0,
                speed_bps: 0,
                parts: 1,
                seg_frac: vec![1.0],
                seg_bytes: vec![(1024, 1024)],
                resumable: true,
                queue: "Main".to_string(),
                folder: "D:\\Downloads".to_string(),
                limit_bps: 0,
            }]
        }
        fn speed_bps(&self) -> u64 {
            0
        }
        fn torrents(&self) -> Vec<String> {
            Vec::new()
        }
        fn settings(&self) -> SettingsView {
            SettingsView {
                folder: "D:\\Downloads".to_string(),
                start_with_windows: false,
                clipboard_monitor: false,
                capture_extensions: String::new(),
                max_segments: 8,
                max_per_host: 4,
                user_agent: "afraim72".to_string(),
                mark_web_files: false,
                auto_virus_scan: false,
                virus_cmd: String::new(),
                min_free_mb: 0,
                categories: Vec::new(),
                queues: Vec::new(),
                ytdlp_enabled: false,
                ytdlp_path: String::new(),
                theme: "light".to_string(),
            }
        }
        fn rpc(&self, m: &str, p: serde_json::Value) -> Result<serde_json::Value, String> {
            self.0
                .lock()
                .expect("the log is not poisoned")
                .push((m.to_string(), p));
            Ok(serde_json::Value::Null)
        }
        fn probe_torrent_file(&self, _path: &str) -> Result<TorrentContent, String> {
            Err(String::new())
        }
        fn set_paused(&self, _id: &str, _p: bool) -> Result<(), String> {
            Ok(())
        }
    }

    pub(super) fn boot_with(src: Box<dyn Source>) -> App {
        let _guard = BOOT_LOCK.lock().expect("the boot lock is not poisoned");
        let boot: Boot = (
            src,
            Catalog::load(std::path::Path::new("/tmp/afraim72-no-such-lang-dir")),
            "en".to_string(),
            "light".to_string(),
            ShellPrefs::default(),
        );
        *BOOT.lock().expect("the boot cell is not poisoned") = Some(boot);
        let (app, _task) = App::boot();
        app
    }

    /// Removing a download asks the source and does not name the engine's method itself. A
    /// torrent is two records in the engine, and only `torrentRemove` clears both; while the
    /// interface called `remove` on its own the torrent came back on the next refresh after
    /// the interface had already said the removal worked.
    #[test]
    fn removing_a_download_goes_through_the_source() {
        let rec = Recorder::default();
        let mut app = boot_with(Box::new(rec.clone()));
        remove_item(&mut app, "7");
        // Boot and the refresh after the removal both read `settings`; the removal itself is
        // the one call that names an item.
        let removals: Vec<_> = rec
            .calls()
            .into_iter()
            .filter(|(m, _)| m.starts_with("remove") || m.starts_with("torrent"))
            .collect();
        assert_eq!(removals.len(), 1, "one removal, one call: {removals:?}");
        assert_eq!(
            removals[0].0, "remove",
            "the trait's default keeps the old call"
        );
        assert_eq!(
            removals[0].1,
            serde_json::json!({ "id": "7", "withFiles": false })
        );
    }

    /// A switch flipped in the dialog is a settingsWrite, which is what the engine saves.
    #[test]
    fn a_switch_in_the_dialog_is_written_to_the_engine() {
        let rec = Recorder::default();
        let mut app = boot_with(Box::new(rec.clone()));
        let _ = update(&mut app, Msg::OpenSettings);
        let _ = update(&mut app, Msg::SetToggle("mark_web_files", true));
        let patches = rec.patches();
        assert_eq!(patches.len(), 1, "one switch, one write: {patches:?}");
        assert_eq!(
            patches[0],
            serde_json::json!({ "mark_web_files": true }),
            "the write carries the value that was set"
        );
    }

    /// OK is the button the footer's promise rides on: a value typed into a field and then
    /// confirmed with OK must reach the engine, even when the field was never submitted with
    /// Enter. Before this was fixed, OK closed the dialog and the engine never saw the value.
    #[test]
    fn ok_writes_a_value_that_is_still_in_a_field() {
        let rec = Recorder::default();
        let mut app = boot_with(Box::new(rec.clone()));
        let _ = update(&mut app, Msg::OpenSettings);
        let _ = update(
            &mut app,
            Msg::Edit("downloads_dir", "D:\\typed".to_string()),
        );
        let _ = update(&mut app, Msg::CloseDialog);
        let patches = rec.patches();
        assert_eq!(
            patches,
            vec![serde_json::json!({ "downloads_dir": "D:\\typed" })],
            "OK closed over a value the person typed and the engine never got it"
        );
        assert_eq!(
            app.dialog, None,
            "the dialog closes once the value is written"
        );
    }

    /// OK on a dialog nobody typed into writes nothing: the footer promises the person's
    /// changes, not a rewrite of every field they opened.
    #[test]
    fn ok_with_nothing_typed_writes_nothing() {
        let rec = Recorder::default();
        let mut app = boot_with(Box::new(rec.clone()));
        let _ = update(&mut app, Msg::OpenSettings);
        let _ = update(&mut app, Msg::CloseDialog);
        assert!(
            rec.patches().is_empty(),
            "OK wrote settings nobody changed: {:?}",
            rec.patches()
        );
    }
}

#[cfg(test)]
mod ctx_open_tests {
    //! The row menu's Open line. The engine answers `openFile` with the item's own full_path,
    //! so the line is live exactly when the engine has reported that the item has a folder and
    //! a name - and pressing it asks the engine, rather than opening a path built here.

    use super::settings_write_tests::{boot_with, Recorder};
    use super::*;

    /// Pressing Open asks the engine and closes the menu behind it.
    #[test]
    fn open_asks_the_engine_and_closes_the_menu() {
        let rec = Recorder::default();
        let mut app = boot_with(Box::new(rec.clone()));
        let _ = update(&mut app, Msg::CtxOpen("1".to_string()));
        assert_eq!(
            app.ctx,
            Some(("1".to_string(), 0.0, 0.0)),
            "the menu opens on the row"
        );
        let _ = update(&mut app, Msg::CtxOpenFile("1".to_string()));
        let calls = rec.calls();
        assert!(
            calls.iter().any(|(m, p)| m == "openFile" && p["id"] == "1"),
            "Open did not ask the engine: {calls:?}"
        );
        assert_eq!(app.ctx, None, "the menu closes once the engine is asked");
    }

    /// The line is wired to that message and its liveness comes from the item the engine
    /// reported. Before this, Open was grey and sent nothing.
    #[test]
    fn the_menu_line_is_live_and_wired_to_the_engine() {
        let src = include_str!("view.rs");
        let body = src
            .split("mod ctx_open_tests")
            .next()
            .expect("view.rs has a body before its tests");
        let line = body
            .split("fn ctx_layer(app: &App)")
            .nth(1)
            .and_then(|rest| rest.split("Msg::CtxQueue =>").next())
            .expect("view.rs has a ctx_layer");
        assert!(
            line.contains("msg: Some(Msg::CtxOpenFile("),
            "the Open line is not wired to the engine"
        );
        assert!(
            line.contains("!i.folder.is_empty() && !i.name.is_empty()"),
            "the Open line's liveness is not the engine's own answer"
        );
    }
}

#[cfg(test)]
mod move_rename_tests {
    //! The Move / Rename dialog. Two things decide whether it is safe to press OK: the name
    //! this build refuses before the call, and the fact that only what the person changed is
    //! sent. Both are checked here against the calls the dialog actually makes.

    use super::settings_write_tests::{boot_with, Recorder};
    use super::*;

    /// The characters Windows cannot carry, and the device names it reserves - with or without
    /// an extension, and before any trailing space or dot is trimmed away by the filesystem.
    #[test]
    fn the_build_refuses_a_name_windows_cannot_carry() {
        for bad in [
            "a\\b", "a/b", "a:b", "a*b", "a?b", "a\"b", "a<b", "a>b", "a|b", "con", "CON.txt",
            "prn", "aux", "nul", "com1", "lpt9", "name.", "name..", "",
        ] {
            assert!(bad_file_name(bad), "{bad:?} must be refused");
        }
        for good in [
            "report.pdf",
            "تقرير.pdf",
            "a b.bin",
            "console.txt",
            "lpt",
            "COM10",
            // A trailing space is not a refusal: the name is trimmed before it is sent.
            "name ",
        ] {
            assert!(!bad_file_name(good), "{good:?} must be allowed");
        }
    }

    /// A name the build refuses never reaches the engine.
    #[test]
    fn a_bad_name_stops_before_the_call() {
        let rec = Recorder::default();
        let mut app = boot_with(Box::new(rec.clone()));
        let _ = update(&mut app, Msg::CtxMoveRename("1".to_string()));
        let _ = update(&mut app, Msg::MrName("bad:name.bin".to_string()));
        let _ = update(&mut app, Msg::MrGo);
        assert!(
            !rec.calls().iter().any(|(m, _)| m == "moveRename"),
            "a name the build refuses was sent to the engine: {:?}",
            rec.calls()
        );
        assert!(app.mr_err.is_some(), "the dialog says what is wrong");
        assert_eq!(
            app.dialog,
            Some(Dialog::MoveRename),
            "the dialog stays open on its own refusal"
        );
    }

    /// Only the field that changed is sent, and the item's id goes with it.
    #[test]
    fn only_the_changed_field_is_sent() {
        let rec = Recorder::default();
        let mut app = boot_with(Box::new(rec.clone()));
        let _ = update(&mut app, Msg::CtxMoveRename("1".to_string()));
        let _ = update(&mut app, Msg::MrName("renamed.bin".to_string()));
        let _ = update(&mut app, Msg::MrGo);
        let calls = rec.calls();
        let (_, params) = calls
            .iter()
            .find(|(m, _)| m == "moveRename")
            .expect("the dialog asks the engine");
        assert_eq!(params["id"], "1");
        assert_eq!(params["name"], "renamed.bin");
        assert!(
            params.get("folder").is_none(),
            "the folder was not touched and must not be sent: {params:?}"
        );
        assert_eq!(app.dialog, None, "the dialog closes once the engine has it");
    }

    /// Pressing OK with both fields as they were sends nothing at all.
    #[test]
    fn ok_without_a_change_calls_nothing() {
        let rec = Recorder::default();
        let mut app = boot_with(Box::new(rec.clone()));
        let _ = update(&mut app, Msg::CtxMoveRename("1".to_string()));
        let _ = update(&mut app, Msg::MrGo);
        assert!(
            !rec.calls().iter().any(|(m, _)| m == "moveRename"),
            "an unchanged dialog asked the engine: {:?}",
            rec.calls()
        );
    }
}
