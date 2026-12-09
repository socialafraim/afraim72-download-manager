//! The interface itself, written once against [`Source`] so the same view code compiles
//! with the engine behind it and with a fixture in front of it.
//!
//! Every signature here was read from the pinned iced 0.14 sources, not recalled; the
//! file and line for each is in VERIFIED-API.md.

use std::sync::Mutex;
use std::time::Duration;

use iced::widget::text::Shaping;
use iced::widget::{
    button, column, container, progress_bar, row, scrollable, text, text_input, Column, Row,
};
use iced::{Alignment, Color, Element, Length, Subscription, Task, Theme};

use crate::i18n::{style_map, Catalog};

// ---------------------------------------------------------------------------
// What the view needs from the engine, and nothing else
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub size: i64,
    pub state: String,
    pub progress: f32,
}

#[derive(Debug, Clone, Default)]
pub struct TorrentRow {
    pub id: String,
    pub name: String,
    pub state: String,
}

#[derive(Debug, Clone, Default)]
pub struct Details {
    pub name: String,
    pub state: String,
    pub downloaded: i64,
    pub total: i64,
    pub peers: usize,
    /// `None` when the engine did not report a seed rule. Never zero-filled.
    pub seed_ratio: Option<f64>,
    pub seed_minutes: Option<i64>,
}

impl Details {
    pub fn seeding(&self) -> bool {
        self.state.eq_ignore_ascii_case("seeding")
    }
}

#[derive(Debug, Clone, Default)]
pub struct SettingsView {
    pub folder: String,
    pub max_downloads: i32,
    pub language: String,
    pub theme: String,
}

/// The engine, as the interface sees it. Implemented by the real engine in `source.rs` and
/// by a fixture in the demo build, so a screen cannot depend on anything the trait does not
/// name.
pub trait Source: Send + Sync {
    fn version(&self) -> String;
    fn items(&self) -> Vec<Item>;
    fn speed_bps(&self) -> u64;
    fn torrents(&self) -> Vec<TorrentRow>;
    /// One torrent's details. Called once per tick for the selected row, never per frame.
    fn details(&self, id: &str) -> Option<Details>;
    fn settings(&self) -> SettingsView;
    fn rpc(&self, method: &str, params: serde_json::Value) -> Result<serde_json::Value, String>;
    fn set_paused(&self, id: &str, paused: bool) -> Result<(), String>;
}

// ---------------------------------------------------------------------------
// State
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Downloads,
    Torrents,
    Settings,
    About,
}

impl Screen {
    fn key(self) -> &'static str {
        match self {
            Screen::Downloads => "nav.downloads",
            Screen::Torrents => "nav.torrents",
            Screen::Settings => "nav.settings",
            Screen::About => "nav.about",
        }
    }
}

#[derive(Debug, Clone)]
pub enum Msg {
    Tick,
    Screen(Screen),
    Lang(String),
    SelectTorrent(String),
    SeedRatio(String),
    SeedMinutes(String),
    SaveSeedRule,
    StopSeed,
    TogglePause(String, bool),
}

pub struct App {
    src: Box<dyn Source>,
    catalog: Catalog,
    lang: String,
    theme_name: String,
    screen: Screen,
    items: Vec<Item>,
    speed_bps: u64,
    torrents: Vec<TorrentRow>,
    selected: Option<String>,
    details: Option<Details>,
    seed_ratio: String,
    seed_minutes: String,
    notice: Option<(bool, String)>,
}

/// The application factory hands iced a boot function, so the boxed source and the catalog
/// travel through this cell instead of being captured by a closure iced cannot name.
static BOOT: Mutex<Option<(Box<dyn Source>, Catalog, String, String)>> = Mutex::new(None);

pub fn run(
    src: Box<dyn Source>,
    catalog: Catalog,
    lang: String,
    theme: String,
) -> iced::Result {
    if let Ok(mut cell) = BOOT.lock() {
        *cell = Some((src, catalog, lang, theme));
    }
    iced::application(App::boot, update, view)
        .title(|app: &App| app.window_title())
        .theme(theme_of)
        .subscription(subscription)
        .window_size([1280.0, 820.0])
        .run()
}

impl App {
    fn boot() -> (Self, Task<Msg>) {
        let (src, catalog, lang, theme_name) = BOOT
            .lock()
            .ok()
            .and_then(|mut c| c.take())
            .expect("run() installs the source before the application starts");
        let mut app = App {
            src,
            catalog,
            lang,
            theme_name,
            screen: Screen::Downloads,
            items: Vec::new(),
            speed_bps: 0,
            torrents: Vec::new(),
            selected: None,
            details: None,
            seed_ratio: String::new(),
            seed_minutes: String::new(),
            notice: None,
        };
        app.refresh();
        (app, Task::none())
    }

    fn rtl(&self) -> bool {
        self.catalog.is_rtl(&self.lang)
    }

    fn tr(&self, key: &str) -> String {
        self.catalog.t(&self.lang, key)
    }

    fn window_title(&self) -> String {
        format!("{} {}", BRAND.to_string(), self.src.version())
    }

    fn refresh(&mut self) {
        self.items = self.src.items();
        self.speed_bps = self.src.speed_bps();
        self.torrents = self.src.torrents();
        self.refresh_details();
    }

    fn refresh_details(&mut self) {
        let Some(id) = self.selected.clone() else {
            self.details = None;
            return;
        };
        match self.src.details(&id) {
            Some(d) => {
                self.seed_ratio = d.seed_ratio.map(fmt_num).unwrap_or_default();
                self.seed_minutes = d.seed_minutes.map(|m| m.to_string()).unwrap_or_default();
                self.details = Some(d);
            }
            None => {
                self.details = None;
                self.notice = Some((true, self.tr("torrents.gone")));
            }
        }
    }
}

fn fmt_num(v: f64) -> String {
    if (v.fract()).abs() < f64::EPSILON {
        format!("{}", v as i64)
    } else {
        format!("{v:.2}")
    }
}

fn update(app: &mut App, message: Msg) -> Task<Msg> {
    match message {
        Msg::Tick => app.refresh(),
        Msg::Screen(s) => app.screen = s,
        Msg::Lang(code) => app.lang = code,
        Msg::SelectTorrent(id) => {
            app.selected = Some(id);
            app.refresh_details();
        }
        Msg::SeedRatio(v) => app.seed_ratio = v,
        Msg::SeedMinutes(v) => app.seed_minutes = v,
        Msg::SaveSeedRule => {
            let Some(id) = app.selected.clone() else {
                return Task::none();
            };
            let ratio: f64 = match app.seed_ratio.trim().parse() {
                Ok(v) => v,
                Err(_) => {
                    app.notice = Some((true, app.tr("torrents.seed.bad_ratio")));
                    return Task::none();
                }
            };
            let minutes: i64 = match app.seed_minutes.trim().parse() {
                Ok(v) => v,
                Err(_) => {
                    app.notice = Some((true, app.tr("torrents.seed.bad_minutes")));
                    return Task::none();
                }
            };
            let params = serde_json::json!({ "id": id, "ratio": ratio, "minutes": minutes });
            match app.src.rpc("torrentSetSeedRule", params) {
                Ok(_) => {
                    app.refresh_details();
                    app.notice = Some((false, app.tr("torrents.seed.saved")));
                }
                Err(e) => app.notice = Some((true, e)),
            }
        }
        Msg::StopSeed => {
            let Some(id) = app.selected.clone() else {
                return Task::none();
            };
            match app.src.rpc("torrentStopSeed", serde_json::json!({ "id": id })) {
                Ok(_) => {
                    app.refresh_details();
                    app.notice = Some((false, app.tr("torrents.seed.stopped")));
                }
                Err(e) => app.notice = Some((true, e)),
            }
        }
        Msg::TogglePause(id, paused) => {
            if let Err(e) = app.src.set_paused(&id, paused) {
                app.notice = Some((true, e));
            }
            app.refresh();
        }
    }
    Task::none()
}

fn subscription(_app: &App) -> Subscription<Msg> {
    iced::time::every(Duration::from_secs(1)).map(|_| Msg::Tick)
}

// ---------------------------------------------------------------------------
// Painting
// ---------------------------------------------------------------------------

fn accent() -> Color {
    Color::from_rgb8(0x2F, 0xA8, 0xF5)
}

fn muted() -> Color {
    Color::from_rgb8(0x9A, 0xA4, 0xB8)
}

fn txt<'a>(s: impl Into<String>, size: f32) -> Element<'a, Msg> {
    text(s.into()).size(size).shaping(Shaping::Advanced).into()
}

fn txt_c<'a>(s: impl Into<String>, size: f32, color: Color) -> Element<'a, Msg> {
    text(s.into())
        .size(size)
        .shaping(Shaping::Advanced)
        .color(color)
        .into()
}

/// A styled run from the catalog: the style comes from `style_map`, so no widget ever sees
/// a class name.
fn run_el<'a>(t: &crate::i18n::text::Template, lang_rtl: bool) -> Element<'a, Msg> {
    let mut col = column(Vec::new()).spacing(2.0);
    let mut line = row(Vec::new()).spacing(4.0);
    for (style, run) in &t.runs {
        match run {
            crate::i18n::text::Run::Text(s) => {
                let st = *style;
                let w = text(s.to_string()).size(14.0).shaping(Shaping::Advanced);
                // The catalog's style flags are the whole vocabulary: a run is bold, dim,
                // accented or plain, and nothing here ever sees a class name.
                let w: Element<'a, Msg> = if st.accent {
                    w.color(accent()).into()
                } else if st.dim {
                    w.color(muted()).into()
                } else if st.warn {
                    w.color(Color::from_rgb8(0xD9, 0x82, 0x0B)).into()
                } else {
                    w.into()
                };
                line = line.push(w);
            }
            crate::i18n::text::Run::Break => {
                col = col.push(line);
                line = row(Vec::new()).spacing(4.0);
            }
            crate::i18n::text::Run::Arg(_) => {}
        }
    }
    col = col.push(line);
    if lang_rtl {
        col = col.align_x(Alignment::End);
    }
    col.into()
}

fn role_color(role: style_map::Role) -> Color {
    match role {
        style_map::Role::Muted => muted(),
        style_map::Role::Accent => accent(),
        style_map::Role::Warn => Color::from_rgb8(0xD9, 0x82, 0x0B),
        style_map::Role::Danger => Color::from_rgb8(0xD6, 0x45, 0x45),
        style_map::Role::Success => Color::from_rgb8(0x18, 0x9A, 0x54),
        style_map::Role::Plain => Color::WHITE,
    }
}

fn human_bytes(n: i64) -> String {
    let n = n.max(0) as f64;
    const KB: f64 = 1024.0;
    if n < KB {
        format!("{n:.0} B")
    } else if n < KB * KB {
        format!("{:.1} KB", n / KB)
    } else if n < KB * KB * KB {
        format!("{:.1} MB", n / (KB * KB))
    } else {
        format!("{:.2} GB", n / (KB * KB * KB))
    }
}

fn card<'a>(content: Element<'a, Msg>) -> Element<'a, Msg> {
    container(content)
        .padding(14.0)
        .width(Length::Fill)
        .style(|_t: &Theme| container::Style {
            background: Some(Color::from_rgb8(0x12, 0x16, 0x1D).into()),
            border: iced::border::rounded(10),
            ..Default::default()
        })
        .into()
}

/// Children in reading order: reversed for a right-to-left locale, so the sidebar and the
/// action groups mirror instead of the text alone.
/// A row reads right to left in Arabic, so its children mirror. A column does not: the
/// first child is the top one in every direction, and reversing it would put the heading at
/// the bottom of the screen.
fn mirrored<'a>(rtl: bool, mut kids: Vec<Element<'a, Msg>>) -> Vec<Element<'a, Msg>> {
    if rtl {
        kids.reverse();
    }
    kids
}

fn ordered<'a>(_rtl: bool, kids: Vec<Element<'a, Msg>>) -> Vec<Element<'a, Msg>> {
    kids
}

/// The product name. Brand, so it is the same in every locale.
const BRAND: &str = "AFRAIM72";

fn nav_button<'a>(app: &App, s: Screen) -> Element<'a, Msg> {
    let active = app.screen == s;
    let label = app.tr(s.key());
    let mut b = button(txt(label, 15.0)).width(Length::Fill).padding(10.0);
    b = b.on_press(Msg::Screen(s));
    if active {
        b = b.style(|_t: &Theme, _s| button::Style {
            background: Some(Color::from_rgb8(0x1B, 0x70, 0xDB).into()),
            text_color: Color::WHITE,
            border: iced::border::rounded(8),
            ..Default::default()
        });
    } else {
        b = b.style(|_t: &Theme, _s| button::Style {
            background: None,
            text_color: muted(),
            border: iced::border::rounded(8),
            ..Default::default()
        });
    }
    b.into()
}

fn sidebar(app: &App) -> Element<'_, Msg> {
    let rtl = app.rtl();
    let mut col = column(ordered(
        rtl,
        vec![txt_c(BRAND.to_string(), 17.0, Color::WHITE)],
    ))
    .spacing(8.0)
    .width(Length::Fixed(236.0))
    .padding(14.0);

    for s in [
        Screen::Downloads,
        Screen::Torrents,
        Screen::Settings,
        Screen::About,
    ] {
        col = col.push(nav_button(app, s));
    }
    col = col.push(txt_c(format!("v{}", app.src.version()), 12.0, muted()));

    container(col)
        .height(Length::Fill)
        .style(|_t: &Theme| container::Style {
            background: Some(Color::from_rgb8(0x0A, 0x0E, 0x14).into()),
            ..Default::default()
        })
        .into()
}

fn dashboard(app: &App) -> Element<'_, Msg> {
    let rtl = app.rtl();
    let hero = card(
        column(ordered(
            rtl,
            vec![
                txt_c(app.tr("col.speed"), 13.0, muted()),
                txt_c(format!("{}/s", human_bytes(app.speed_bps as i64)), 30.0, accent()),
            ],
        ))
        .spacing(4.0)
        .into(),
    );

    let mut list: Column<'_, Msg> = column(Vec::new()).spacing(8.0).width(Length::Fill);
    if app.items.is_empty() {
        list = list.push(txt_c(app.tr("empty.downloads"), 14.0, muted()));
    }
    for item in &app.items {
        let running = matches!(item.state.as_str(), "Downloading" | "Probing" | "Assembling");
        let label = if running {
            app.tr("t.pause")
        } else {
            app.tr("t.resume")
        };
        let head = row(mirrored(
            rtl,
            vec![
                txt(item.name.clone(), 15.0),
                txt_c(item.state.clone(), 12.0, muted()),
            ],
        ))
        .spacing(12.0);
        let meta = row(mirrored(
            rtl,
            vec![
                txt_c(human_bytes(item.size), 12.0, muted()),
                txt_c(format!("{:.0}%", item.progress * 100.0), 12.0, muted()),
                button(txt(label, 13.0))
                    .on_press(Msg::TogglePause(item.id.clone(), running))
                    .into(),
            ],
        ))
        .spacing(12.0);
        list = list.push(card(
            column(ordered(
                rtl,
                vec![
                    head.into(),
                    meta.into(),
                    progress_bar(0.0..=1.0, item.progress).into(),
                ],
            ))
            .spacing(8.0)
            .into(),
        ));
    }

    let body = column(ordered(
        rtl,
        vec![
            txt(app.tr("nav.downloads"), 22.0),
            hero,
            list.into(),
        ],
    ))
    .spacing(14.0)
    .width(Length::Fill);

    scrollable(container(body).padding(18.0).width(Length::Fill)).height(Length::Fill).into()
}

fn torrents_screen(app: &App) -> Element<'_, Msg> {
    let rtl = app.rtl();
    let mut jobs: Column<'_, Msg> = column(Vec::new()).spacing(6.0).width(Length::Fill);
    if app.torrents.is_empty() {
        jobs = jobs.push(txt_c(app.tr("empty.torrents"), 14.0, muted()));
    }
    for t in &app.torrents {
        let selected = app.selected.as_deref() == Some(t.id.as_str());
        let mut b = button(txt(format!("{}  ·  {}", t.name, t.state), 14.0))
            .width(Length::Fill)
            .padding(10.0);
        b = b.on_press(Msg::SelectTorrent(t.id.clone()));
        if selected {
            b = b.style(|_t: &Theme, _s| button::Style {
                background: Some(Color::from_rgb8(0x1B, 0x70, 0xDB).into()),
                text_color: Color::WHITE,
                border: iced::border::rounded(8),
                ..Default::default()
            });
        }
        let el: Element<'_, Msg> = b.into();
        jobs = jobs.push(el);
    }

    let panel: Element<Msg> = match &app.details {
        None => card(txt_c(app.tr("torrents.pick"), 14.0, muted())),
        Some(d) => {
            let ratio = if app.seed_ratio.is_empty() {
                app.tr("torrents.seed.none")
            } else {
                app.seed_ratio.clone()
            };
            let minutes = if app.seed_minutes.is_empty() {
                app.tr("torrents.seed.none")
            } else {
                app.seed_minutes.clone()
            };
            let mut seed: Vec<Element<Msg>> = vec![
                txt_c(app.tr("torrents.seed.rule"), 14.0, Color::WHITE),
                row(mirrored(
                    rtl,
                    vec![
                        txt_c(app.tr("torrents.seed.ratio"), 13.0, muted()),
                        txt_c(ratio, 13.0, accent()),
                        txt_c(app.tr("torrents.seed.minutes"), 13.0, muted()),
                        txt_c(minutes, 13.0, accent()),
                    ],
                ))
                .spacing(10.0)
                .into(),
                row(mirrored(
                    rtl,
                    vec![
                        text_input("0", &app.seed_ratio)
                            .on_input(Msg::SeedRatio)
                            .width(Length::Fixed(110.0))
                            .into(),
                        text_input("0", &app.seed_minutes)
                            .on_input(Msg::SeedMinutes)
                            .width(Length::Fixed(110.0))
                            .into(),
                        button(txt(app.tr("btn.save"), 13.0))
                            .on_press(Msg::SaveSeedRule)
                            .into(),
                    ],
                ))
                .spacing(8.0)
                .into(),
            ];
            // Drawn only while the engine reports Seeding. Nothing else makes it appear.
            if d.seeding() {
                seed.push(
                    button(txt(app.tr("btn.stop_seeding"), 13.0))
                        .on_press(Msg::StopSeed)
                        .into(),
                );
            }
            card(
                column(ordered(
                    rtl,
                    vec![
                        txt(d.name.clone(), 17.0),
                        txt_c(
                            format!(
                                "{}  ·  {} / {}  ·  {} peers",
                                d.state,
                                human_bytes(d.downloaded),
                                human_bytes(d.total),
                                d.peers
                            ),
                            12.0,
                            muted(),
                        ),
                        column(ordered(rtl, seed)).spacing(8.0).into(),
                    ],
                ))
                .spacing(8.0)
                .into(),
            )
        }
    };

    let mut notice: Vec<Element<Msg>> = Vec::new();
    if let Some((is_err, msg)) = &app.notice {
        notice.push(txt_c(
            msg.clone(),
            12.0,
            if *is_err {
                role_color(style_map::Role::Danger)
            } else {
                role_color(style_map::Role::Success)
            },
        ));
    }

    let body = column(ordered(
        rtl,
        vec![
            txt(app.tr("nav.torrents"), 22.0),
            jobs.into(),
            panel,
            column(ordered(rtl, notice)).spacing(6.0).into(),
        ],
    ))
    .spacing(14.0)
    .width(Length::Fill);

    scrollable(container(body).padding(18.0).width(Length::Fill)).height(Length::Fill).into()
}

fn settings_screen(app: &App) -> Element<'_, Msg> {
    let rtl = app.rtl();
    let s = app.src.settings();
    let mut rows: Vec<Element<Msg>> = vec![
        txt_c(format!("{}: {}", app.tr("settings.folder"), s.folder), 13.0, Color::WHITE),
        txt_c(
            format!("{}: {}", app.tr("settings.max_downloads"), s.max_downloads),
            13.0,
            Color::WHITE,
        ),
        txt_c(
            format!("{}: {}", app.tr("settings.language"), s.language),
            13.0,
            Color::WHITE,
        ),
        txt_c(format!("{}: {}", app.tr("settings.theme"), s.theme), 13.0, Color::WHITE),
        txt_c(app.tr("settings.catalog"), 14.0, Color::WHITE),
    ];
    let menu = app.catalog.menu();
    if menu.is_empty() {
        rows.push(txt_c(app.tr("settings.no_catalog"), 12.0, muted()));
    } else {
        let mut chips: Row<'_, Msg> = row(Vec::new()).spacing(8.0);
        for l in menu {
            let label = format!("{} · {}%", l.native, l.coverage);
            let chip: Element<'_, Msg> = button(txt(label, 13.0))
                .padding(6.0)
                .on_press(Msg::Lang(l.code))
                .into();
            chips = chips.push(chip);
        }
        rows.push(chips.into());
    }
    rows.push(txt_c(app.tr("settings.readonly"), 12.0, muted()));

    let body = column(ordered(
        rtl,
        vec![
            txt(app.tr("nav.settings"), 22.0),
            card(column(ordered(rtl, rows)).spacing(8.0).into()),
        ],
    ))
    .spacing(14.0)
    .width(Length::Fill);

    scrollable(container(body).padding(18.0).width(Length::Fill)).height(Length::Fill).into()
}

fn about_screen(app: &App) -> Element<'_, Msg> {
    let rtl = app.rtl();
    let body = column(ordered(
        rtl,
        vec![
            txt(app.tr("nav.about"), 22.0),
            card(
                column(ordered(
                    rtl,
                    vec![
                        txt_c(BRAND.to_string(), 16.0, Color::WHITE),
                        txt_c(
                            format!("{}: {}", app.tr("about.version"), app.src.version()),
                            13.0,
                            muted(),
                        ),
                        txt_c(
                            format!("{}: {}", app.tr("about.items"), app.items.len()),
                            13.0,
                            muted(),
                        ),
                    ],
                ))
                .spacing(6.0)
                .into(),
            ),
        ],
    ))
    .spacing(14.0)
    .width(Length::Fill);

    scrollable(container(body).padding(18.0).width(Length::Fill)).height(Length::Fill).into()
}

fn view(app: &App) -> Element<'_, Msg> {
    let content: Element<Msg> = match app.screen {
        Screen::Downloads => dashboard(app),
        Screen::Torrents => torrents_screen(app),
        Screen::Settings => settings_screen(app),
        Screen::About => about_screen(app),
    };
    let kids = mirrored(app.rtl(), vec![sidebar(app), content]);
    container(row(kids).height(Length::Fill))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_t: &Theme| container::Style {
            background: Some(Color::from_rgb8(0x0A, 0x0E, 0x14).into()),
            text_color: Some(Color::from_rgb8(0xED, 0xEF, 0xF7)),
            ..Default::default()
        })
        .into()
}

fn theme_of(app: &App) -> Theme {
    let light = app.theme_name.eq_ignore_ascii_case("light");
    Theme::custom(
        "AFRAIM72",
        iced::theme::Palette {
            background: if light {
                Color::from_rgb8(0xF4, 0xF6, 0xF9)
            } else {
                Color::from_rgb8(0x0A, 0x0E, 0x14)
            },
            text: if light {
                Color::from_rgb8(0x0A, 0x1E, 0x41)
            } else {
                Color::from_rgb8(0xED, 0xEF, 0xF7)
            },
            primary: accent(),
            success: role_color(style_map::Role::Success),
            warning: role_color(style_map::Role::Warn),
            danger: role_color(style_map::Role::Danger),
        },
    )
}
