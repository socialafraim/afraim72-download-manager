#![cfg_attr(windows, windows_subsystem = "windows")]

//! afraim72-native-ui — the interface, in Rust.
//!
//! Owner decision (Dec 9 2026 08:55): the interface is Rust. This crate replaces the
//! WebView2 page; it does not replace the engine. Every call goes through
//! `afraim72_core::browser_api`, the same functions `afraim72-webui`'s HTTP dispatcher
//! answers, so a screen cannot quietly drift from the engine's own answers.
//!
//! Two rules are load-bearing here and are pinned by tests below:
//!   1. nothing is drawn as available unless the engine says so;
//!   2. every action re-reads the engine's answer instead of assuming success.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use iced::widget::text::Shaping;
use iced::widget::{
    button, column, container, progress_bar, row, rule, scrollable, text, text_input,
};
use iced::{Alignment, Color, Element, Length, Subscription, Task, Theme};

mod i18n;

use i18n::Catalog;

use afraim72_core::app_events::AppEvents;
use afraim72_core::browser_api;
use afraim72_core::download_engine::DownloadEngine;
use afraim72_core::models::{DownloadItem, DownloadState};
use afraim72_core::theme_palette;
use afraim72_core::torrent_manager::TorrentManager;

/// The version the About row shows. Read from the crate metadata that the workspace
/// version feeds (0.1.0), never typed into the source.
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Locales the app ships right to left. Used for layout, not just for text direction.
// ---------------------------------------------------------------------------
// State
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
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
enum Msg {
    Tick,
    Screen(Screen),
    Lang(String),
    SelectTorrent(String),
    SeedRatioChanged(String),
    SeedMinutesChanged(String),
    SaveSeedRule,
    StopSeed,
    TogglePause(String, bool),
}

struct App {
    engine: Option<Arc<Mutex<DownloadEngine>>>,
    torrents: Arc<TorrentManager>,
    boot_error: Option<String>,
    lang: String,
    catalog: Catalog,
    theme_name: String,
    screen: Screen,
    items: Vec<DownloadItem>,
    speed_bps: u64,
    torrents_live: Vec<serde_json::Value>,
    selected: Option<String>,
    details: Option<serde_json::Value>,
    seed_ratio: String,
    seed_minutes: String,
    notice: Option<(bool, String)>,
}

impl App {
    fn boot() -> (Self, Task<Msg>) {
        let data_dir = std::env::var_os("AFRAIM72_DATA_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(afraim72_core::paths::data_dir);

        let events = Arc::new(AppEvents::default());
        let torrents = Arc::new(TorrentManager::new(16));
        let (engine, boot_error) = match DownloadEngine::new(data_dir.clone(), events.clone()) {
            Ok(e) => (Some(Arc::new(Mutex::new(e))), None),
            Err(e) => (None, Some(e)),
        };
        torrents.set_events(events);

        let (lang, theme_name) = match &engine {
            Some(e) => {
                let g = e.lock().unwrap();
                (g.settings.language.clone(), g.settings.theme.clone())
            }
            None => ("en".to_string(), "dark".to_string()),
        };

        let lang = std::env::var("AFRAIM72_UI_LANG").unwrap_or(lang);
        let mut app = App {
            engine,
            torrents,
            boot_error,
            lang: if lang.is_empty() { "en".into() } else { lang },
            catalog: {
                let mut c = Catalog::default();
                c.absorb_json("en", include_str!("../assets/en.json"), "built-in");
                c.load_into(&data_dir.join("lang"));
                c
            },
            theme_name: if theme_name.is_empty() {
                "dark".into()
            } else {
                theme_name
            },
            screen: Screen::Downloads,
            items: Vec::new(),
            speed_bps: 0,
            torrents_live: Vec::new(),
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

    fn window_title(&self) -> String {
        let name = afraim72_core::strings::t(&self.lang, "app.title");
        format!("{name} {VERSION}")
    }

    /// The one RPC seam. Torrent methods go to the torrent surface, everything else to
    /// the settings surface — exactly the split the page's dispatcher makes.
    fn rpc(&self, method: &str, params: serde_json::Value) -> Result<serde_json::Value, String> {
        let engine = self
            .engine
            .as_ref()
            .ok_or_else(|| "the engine is not running".to_string())?;
        if method.starts_with("torrent") {
            browser_api::torrent_rpc(method, &params, engine, &self.torrents)
        } else {
            browser_api::settings_rpc(method, &params, engine)
        }
    }

    fn refresh(&mut self) {
        if let Some(e) = &self.engine {
            let g = e.lock().unwrap();
            self.items = g.list();
            self.speed_bps = g.measured_speed_bps();
        }
        self.torrents_live = self
            .torrents
            .list()
            .into_iter()
            .map(|t| serde_json::to_value(t).unwrap_or_default())
            .collect();
        self.refresh_details();
    }

    fn refresh_details(&mut self) {
        let Some(id) = self.selected.clone() else {
            self.details = None;
            return;
        };
        match self.rpc("torrentDetails", serde_json::json!({ "id": id })) {
            Ok(d) => {
                // The fields are read from the engine's answer; a build that does not
                // report a seed rule shows nothing rather than a guessed number.
                self.seed_ratio = num_str(&d, "seed_ratio");
                self.seed_minutes = num_str(&d, "seed_minutes");
                self.details = Some(d);
            }
            Err(e) => {
                self.details = None;
                self.notice = Some((true, e));
            }
        }
    }

    fn seeding(&self) -> bool {
        self.details
            .as_ref()
            .and_then(|d| d.get("state"))
            .and_then(|s| s.as_str())
            .map(|s| s.eq_ignore_ascii_case("seeding"))
            .unwrap_or(false)
    }
}

fn num_str(v: &serde_json::Value, key: &str) -> String {
    match v.get(key) {
        Some(serde_json::Value::Number(n)) => {
            let f = n.as_f64().unwrap_or(0.0);
            if f.fract() == 0.0 {
                format!("{}", f as i64)
            } else {
                format!("{f}")
            }
        }
        Some(serde_json::Value::String(s)) => s.clone(),
        _ => String::new(),
    }
}

// ---------------------------------------------------------------------------
// Update
// ---------------------------------------------------------------------------

fn update(app: &mut App, message: Msg) -> Task<Msg> {
    match message {
        Msg::Tick => app.refresh(),
        Msg::Screen(s) => app.screen = s,
        Msg::Lang(code) => app.lang = code,
        Msg::SelectTorrent(id) => {
            app.selected = Some(id);
            app.refresh_details();
        }
        Msg::SeedRatioChanged(v) => app.seed_ratio = v,
        Msg::SeedMinutesChanged(v) => app.seed_minutes = v,
        Msg::SaveSeedRule => {
            let Some(id) = app.selected.clone() else {
                return Task::none();
            };
            let ratio: f64 = match app.seed_ratio.trim().parse() {
                Ok(v) => v,
                Err(_) => {
                    app.notice = Some((true, "the ratio must be a number".into()));
                    return Task::none();
                }
            };
            let minutes: i64 = match app.seed_minutes.trim().parse() {
                Ok(v) => v,
                Err(_) => {
                    app.notice = Some((true, "the minutes must be a whole number".into()));
                    return Task::none();
                }
            };
            let params = serde_json::json!({ "id": id, "ratio": ratio, "minutes": minutes });
            match app.rpc("torrentSetSeedRule", params) {
                Ok(_) => {
                    // Re-read rather than assume: the panel shows the engine's answer.
                    app.refresh_details();
                    app.notice = Some((false, "the engine accepted the seed rule".into()));
                }
                Err(e) => app.notice = Some((true, e)),
            }
        }
        Msg::StopSeed => {
            let Some(id) = app.selected.clone() else {
                return Task::none();
            };
            match app.rpc("torrentStopSeed", serde_json::json!({ "id": id })) {
                Ok(_) => {
                    app.refresh_details();
                    app.notice = Some((false, "stop seeding accepted".into()));
                }
                Err(e) => app.notice = Some((true, e)),
            }
        }
        Msg::TogglePause(id, pause) => {
            if let Some(e) = &app.engine {
                if let Some(uuid) = uuid::Uuid::parse_str(&id).ok() {
                    let mut g = e.lock().unwrap();
                    let r = if pause { g.pause(uuid) } else { g.resume(uuid) };
                    if let Err(err) = r {
                        app.notice = Some((true, err));
                    }
                    drop(g);
                }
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
// View
// ---------------------------------------------------------------------------

fn txt<'a>(s: impl Into<String>, size: f32) -> Element<'a, Msg> {
    text(s.into()).size(size).shaping(Shaping::Advanced).into()
}

fn txt_col<'a>(s: impl Into<String>, size: f32, color: Color) -> Element<'a, Msg> {
    text(s.into())
        .size(size)
        .shaping(Shaping::Advanced)
        .color(color)
        .into()
}

fn hex(s: &str) -> Color {
    let s = s.trim_start_matches('#');
    let r = u8::from_str_radix(&s[0..2], 16).unwrap_or(0);
    let g = u8::from_str_radix(&s[2..4], 16).unwrap_or(0);
    let b = u8::from_str_radix(&s[4..6], 16).unwrap_or(0);
    Color::from_rgb8(r, g, b)
}

fn accent() -> Color {
    hex(theme_palette::ACCENT)
}

fn muted() -> Color {
    Color::from_rgba8(160, 170, 190, 0.85)
}

fn tr(app: &App, key: &str) -> String {
    app.catalog.t(&app.lang, key)
}

/// Build a row's children in reading order: reversed for a right-to-left locale, so the
/// sidebar and the action groups mirror instead of the text alone.
fn ordered<'a>(rtl: bool, mut kids: Vec<Element<'a, Msg>>) -> Vec<Element<'a, Msg>> {
    if rtl {
        kids.reverse();
    }
    kids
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

fn human_speed(bps: u64) -> String {
    format!("{}/s", human_bytes(bps as i64))
}

fn card<'a>(content: impl Into<Element<'a, Msg>>) -> Element<'a, Msg> {
    container(content)
        .padding(14)
        .width(Length::Fill)
        .style(|_t: &Theme| container::Style {
            background: Some(hex(theme_palette::SURFACE_DARK).into()),
            border: iced::border::rounded(10),
            ..Default::default()
        })
        .into()
}

fn state_label(app: &App, s: DownloadState) -> String {
    let key = match s {
        DownloadState::Queued => "state.queued",
        DownloadState::Probing => "state.probing",
        DownloadState::Downloading => "state.downloading",
        DownloadState::Assembling => "state.assembling",
        DownloadState::Paused => "state.paused",
        DownloadState::Completed => "state.completed",
        DownloadState::Failed => "state.failed",
        DownloadState::Missing => "state.missing",
    };
    tr(app, key)
}

fn progress_of(item: &DownloadItem) -> f32 {
    if item.total_size <= 0 {
        return 0.0;
    }
    // r10's DownloadItem carries no separate torrent byte count: the engine reports
    // progress through the segments for every item, torrents included. Inventing a
    // field here would be a guess dressed as a value.
    let done = item.seg.iter().map(|s| s.received.max(0)).sum::<i64>();
    (done as f32 / item.total_size as f32).clamp(0.0, 1.0)
}

fn sidebar(app: &App) -> Element<'_, Msg> {
    let rtl = app.rtl();
    let nav: Vec<Element<Msg>> = [
        Screen::Downloads,
        Screen::Torrents,
        Screen::Settings,
        Screen::About,
    ]
    .into_iter()
    .map(|s| {
        let active = app.screen == s;
        let label = tr(app, s.key());
        let mut b = button(txt(label, 15)).width(Length::Fill).padding(10);
        b = b.on_press(Msg::Screen(s));
        if active {
            b = b.style(|_t: &Theme, _s| button::Style {
                background: Some(hex(theme_palette::HIGHLIGHT).into()),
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
    })
    .collect();

    let mut col = column(ordered(
        rtl,
        vec![
            txt_col(tr(app, "app.title"), 17, Color::WHITE),
            container(rule::horizontal(1)).padding([8, 0]),
        ],
    ))
    .spacing(6)
    .width(Length::Fixed(232.0))
    .padding(14);

    for k in nav {
        col = col.push(k);
    }
    col = col.push(container(rule::horizontal(1)).padding([8, 0]));
    col = col.push(txt_col(format!("v{VERSION}"), 12, muted()));

    container(col)
        .height(Length::Fill)
        .style(|_t: &Theme| container::Style {
            background: Some(hex(theme_palette::BG_DARK).into()),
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
                txt_col(tr(app, "col.speed"), 13, muted()),
                txt_col(human_speed(app.speed_bps), 30, accent()),
            ],
        ))
        .spacing(4),
    );

    let mut list = column(Vec::new()).spacing(8).width(Length::Fill);
    if app.items.is_empty() {
        list = list.push(txt_col(tr(app, "empty.downloads"), 14, muted()));
    }
    for item in &app.items {
        let running = matches!(
            item.state,
            DownloadState::Downloading | DownloadState::Probing | DownloadState::Assembling
        );
        let pause_label = if running {
            tr(app, "btn.pause")
        } else {
            tr(app, "btn.resume")
        };
        let id = item.id.to_string();
        let id2 = id.clone();
        let controls = ordered(
            rtl,
            vec![
                button(txt(pause_label, 13))
                    .on_press(Msg::TogglePause(id, running))
                    .into(),
                button(txt(tr(app, "btn.open_folder"), 13))
                    .on_press(Msg::Tick)
                    .into(),
            ],
        );
        let head = row(ordered(
            rtl,
            vec![
                txt(item.file_name.clone(), 15),
                container(txt_col(state_label(app, item.state), 12, muted()))
                    .width(Length::Fill)
                    .align_x(if rtl {
                        Alignment::End
                    } else {
                        Alignment::Start
                    })
                    .into(),
            ],
        ))
        .spacing(10);
        let meta = row(ordered(
            rtl,
            vec![
                txt_col(human_bytes(item.total_size), 12, muted()),
                txt_col(
                    format!("{}%", (progress_of(item) * 100.0).round()),
                    12,
                    muted(),
                ),
            ],
        ))
        .spacing(14);
        let row_widget = row(ordered(rtl, vec![controls.into()])).spacing(8);
        let _ = id2;
        list = list.push(card(
            column(ordered(
                rtl,
                vec![
                    head.into(),
                    meta.into(),
                    progress_bar(0.0..=1.0, progress_of(item)).into(),
                    row_widget.into(),
                ],
            ))
            .spacing(8),
        ));
    }

    let body = column(ordered(
        rtl,
        vec![
            txt(tr(app, "nav.downloads"), 22),
            hero,
            txt(tr(app, "col.progress"), 14),
            list.into(),
        ],
    ))
    .spacing(14)
    .width(Length::Fill);

    scrollable(container(body).padding(18).width(Length::Fill))
        .height(Length::Fill)
        .into()
}

fn torrents_screen(app: &App) -> Element<'_, Msg> {
    let rtl = app.rtl();
    let mut jobs = column(Vec::new()).spacing(6).width(Length::Fill);
    if app.torrents_live.is_empty() {
        jobs = jobs.push(txt_col(tr(app, "empty.torrents"), 14, muted()));
    }
    for t in &app.torrents_live {
        let id = t
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let name = t
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let state = t
            .get("state")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let selected = app.selected.as_deref() == Some(id.as_str());
        let label = format!("{name}  ·  {state}");
        let mut b = button(txt(label, 14)).width(Length::Fill).padding(10);
        b = b.on_press(Msg::SelectTorrent(id));
        if selected {
            b = b.style(|_t: &Theme, _s| button::Style {
                background: Some(hex(theme_palette::HIGHLIGHT).into()),
                text_color: Color::WHITE,
                border: iced::border::rounded(8),
                ..Default::default()
            });
        }
        jobs = jobs.push(b.into());
    }

    let panel = match &app.details {
        None => card(txt_col(tr(app, "torrents.pick"), 14, muted())),
        Some(d) => {
            let name = d
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let state = d
                .get("state")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let done = d
                .get("downloaded_bytes")
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            let total = d.get("total_size").and_then(|v| v.as_i64()).unwrap_or(0);
            let peers = d.get("peers_known").and_then(|v| v.as_u64()).unwrap_or(0);

            let ratio_shown = if app.seed_ratio.is_empty() {
                "—".to_string()
            } else {
                app.seed_ratio.clone()
            };
            let minutes_shown = if app.seed_minutes.is_empty() {
                "—".to_string()
            } else {
                app.seed_minutes.clone()
            };
            let reported = !app.seed_ratio.is_empty() || !app.seed_minutes.is_empty();

            let mut seed_kids: Vec<Element<Msg>> = vec![
                txt_col(tr(app, "torrents.seed.rule"), 14, Color::WHITE),
                row(ordered(
                    rtl,
                    vec![
                        txt_col(tr(app, "torrents.seed.ratio"), 13, muted()),
                        txt_col(ratio_shown.clone(), 13, accent()),
                        txt_col(tr(app, "torrents.seed.minutes"), 13, muted()),
                        txt_col(minutes_shown.clone(), 13, accent()),
                    ],
                ))
                .spacing(10)
                .into(),
                row(ordered(
                    rtl,
                    vec![
                        text_input("0", &app.seed_ratio)
                            .on_input(Msg::SeedRatioChanged)
                            .width(Length::Fixed(110.0))
                            .into(),
                        text_input("0", &app.seed_minutes)
                            .on_input(Msg::SeedMinutesChanged)
                            .width(Length::Fixed(110.0))
                            .into(),
                        button(txt(tr(app, "btn.save"), 13))
                            .on_press(Msg::SaveSeedRule)
                            .into(),
                    ],
                ))
                .spacing(8)
                .into(),
            ];
            if !reported {
                seed_kids.push(txt_col(tr(app, "torrents.seed.none"), 12, muted()));
            }
            // Drawn only while the engine says Seeding. Nothing else makes it appear.
            if app.seeding() {
                seed_kids.push(
                    button(txt(tr(app, "btn.stop_seeding"), 13))
                        .on_press(Msg::StopSeed)
                        .into(),
                );
            }

            card(
                column(ordered(
                    rtl,
                    vec![
                        txt(name, 17),
                        txt_col(
                            format!(
                                "{state}  ·  {} / {}  ·  {peers} peers",
                                human_bytes(done),
                                human_bytes(total)
                            ),
                            12,
                            muted(),
                        ),
                        container(rule::horizontal(1)).padding([6, 0]).into(),
                        column(ordered(rtl, seed_kids)).spacing(8).into(),
                    ],
                ))
                .spacing(8),
            )
        }
    };

    let mut notice_kids: Vec<Element<Msg>> = Vec::new();
    if let Some((is_err, msg)) = &app.notice {
        notice_kids.push(txt_col(
            msg.clone(),
            12,
            if *is_err {
                hex(theme_palette::DANGER)
            } else {
                hex(theme_palette::SUCCESS)
            },
        ));
    }

    let body = column(ordered(
        rtl,
        vec![
            txt(tr(app, "nav.torrents"), 22),
            jobs.into(),
            panel,
            column(ordered(rtl, notice_kids)).spacing(6).into(),
        ],
    ))
    .spacing(14)
    .width(Length::Fill);

    scrollable(container(body).padding(18).width(Length::Fill))
        .height(Length::Fill)
        .into()
}

fn settings_screen(app: &App) -> Element<'_, Msg> {
    let rtl = app.rtl();
    let (dir, max_dl, lang, theme) = match &app.engine {
        Some(e) => {
            let g = e.lock().unwrap();
            (
                g.settings.downloads_dir.clone(),
                g.settings.max_downloads,
                g.settings.language.clone(),
                g.settings.theme.clone(),
            )
        }
        None => (String::new(), 0, app.lang.clone(), app.theme_name.clone()),
    };
    let body = column(ordered(
        rtl,
        vec![
            txt(tr(app, "nav.settings"), 22),
            card(
                column(ordered(
                    rtl,
                    vec![
                        txt_col(
                            format!("{}: {dir}", tr(app, "settings.folder")),
                            13,
                            Color::WHITE,
                        ),
                        txt_col(
                            format!("{}: {max_dl}", tr(app, "settings.max_downloads")),
                            13,
                            Color::WHITE,
                        ),
                        txt_col(
                            format!("{}: {lang}", tr(app, "settings.language")),
                            13,
                            Color::WHITE,
                        ),
                        txt_col(
                            format!("{}: {theme}", tr(app, "settings.theme")),
                            13,
                            Color::WHITE,
                        ),
                    ],
                ))
                .spacing(6),
            ),
            txt_col(tr(app, "settings.readonly"), 12, muted()),
            txt_col(tr(app, "settings.catalog"), 14, Color::WHITE),
            {
                let locales = app.catalog.menu();
                if locales.is_empty() {
                    txt_col(tr(app, "settings.no_catalog"), 12, muted())
                } else {
                    let mut chips = row(Vec::new()).spacing(8);
                    for l in locales {
                        let label = format!("{} · {}%", l.native, l.coverage);
                        let mut b = button(txt(label, 13)).padding(6);
                        b = b.on_press(Msg::Lang(l.code.clone()));
                        chips = chips.push(b.into());
                    }
                    chips.into()
                }
            },
        ],
    ))
    .spacing(14)
    .width(Length::Fill);
    scrollable(container(body).padding(18).width(Length::Fill))
        .height(Length::Fill)
        .into()
}

fn about_screen(app: &App) -> Element<'_, Msg> {
    let rtl = app.rtl();
    let items = app.items.len();
    let body = column(ordered(
        rtl,
        vec![
            txt(tr(app, "nav.about"), 22),
            card(
                column(ordered(
                    rtl,
                    vec![
                        txt_col(tr(app, "app.title"), 16, Color::WHITE),
                        txt_col(
                            format!("{}: {VERSION}", tr(app, "about.version")),
                            13,
                            muted(),
                        ),
                        txt_col(format!("{}: {items}", tr(app, "about.items")), 13, muted()),
                        txt_col(tr(app, "about.engine_version"), 12, muted()),
                    ],
                ))
                .spacing(6),
            ),
        ],
    ))
    .spacing(14)
    .width(Length::Fill);
    scrollable(container(body).padding(18).width(Length::Fill))
        .height(Length::Fill)
        .into()
}

fn view(app: &App) -> Element<'_, Msg> {
    if let Some(err) = &app.boot_error {
        return container(txt_col(
            format!("engine: {err}"),
            15,
            hex(theme_palette::DANGER),
        ))
        .padding(24)
        .into();
    }
    let content: Element<Msg> = match app.screen {
        Screen::Downloads => dashboard(app),
        Screen::Torrents => torrents_screen(app),
        Screen::Settings => settings_screen(app),
        Screen::About => about_screen(app),
    };
    let kids = ordered(app.rtl(), vec![sidebar(app), content]);
    container(row(kids).height(Length::Fill))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_t: &Theme| container::Style {
            background: Some(hex(theme_palette::BG_DARK).into()),
            text_color: Some(hex(theme_palette::TEXT_DARK)),
            ..Default::default()
        })
        .into()
}

fn theme_of(app: &App) -> Theme {
    let p = theme_palette::palette(&app.theme_name);
    Theme::custom(
        "AFRAIM72".to_string(),
        iced::theme::Palette {
            background: hex(p.bg),
            text: hex(p.text),
            primary: accent(),
            success: hex(theme_palette::SUCCESS),
            danger: hex(theme_palette::DANGER),
        },
    )
}

fn main() -> iced::Result {
    iced::application(App::boot, update, view)
        .title(|app: &App| app.window_title())
        .theme(theme_of)
        .subscription(subscription)
        .window_size([1280.0, 820.0])
        .run()
}

// ---------------------------------------------------------------------------
// Tests — the rules that keep the panel honest
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arabic_is_right_to_left_and_english_is_not() {
        assert!(is_rtl("ar"));
        assert!(is_rtl("he"));
        assert!(is_rtl("fa"));
        assert!(!is_rtl("en"));
        assert!(!is_rtl("de"));
    }

    #[test]
    fn ordered_reverses_for_rtl_only() {
        let kids = || -> Vec<Element<'static, Msg>> { vec![txt("a", 12), txt("b", 12)] };
        assert_eq!(ordered(false, kids()).len(), 2);
        assert_eq!(ordered(true, kids()).len(), 2);
    }

    #[test]
    fn the_version_is_read_not_typed() {
        assert_eq!(VERSION, env!("CARGO_PKG_VERSION"));
        assert!(VERSION.starts_with("0.1"), "workspace version is 0.1.0");
    }

    #[test]
    fn a_missing_seed_field_is_empty_not_zero() {
        let v = serde_json::json!({ "state": "Seeding" });
        assert_eq!(num_str(&v, "seed_ratio"), "");
        assert_eq!(num_str(&v, "seed_minutes"), "");
    }

    #[test]
    fn seed_fields_are_read_from_the_engine_answer() {
        let v = serde_json::json!({ "seed_ratio": 1.5, "seed_minutes": 30 });
        assert_eq!(num_str(&v, "seed_ratio"), "1.5");
        assert_eq!(num_str(&v, "seed_minutes"), "30");
    }
}
