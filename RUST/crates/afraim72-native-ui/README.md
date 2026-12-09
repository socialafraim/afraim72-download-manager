# afraim72-native-ui

The interface, in Rust. Owner decision Dec 9 2026 08:55: the interface is built in Rust
and the WebView2 page (`RUST/web/index.html` + `bridge-real.js`) is retired.

## Where this sits

- It replaces the page, not the engine. Every call goes through
  `afraim72_core::browser_api` — the same functions `afraim72-webui`'s HTTP dispatcher
  calls (`torrent_rpc`, `settings_rpc`, `r3_rpc`, `trash_rpc`) — so a screen cannot drift
  from the engine's own answers.
- The window is `iced` 0.14 (MIT). Chosen on measured rendering: with
  `Shaping::Advanced` (cosmic-text) Arabic joins and reads right to left, Hebrew and
  mixed bidi are correct. egui renders Arabic unjoined and in visual order; Slint is
  GPLv3-or-commercial.
- RTL is layout, not just text: `dir()` decides, and every row is built through
  `ordered()` so the sidebar and the action groups mirror.

## Status

Honest coverage, not aspiration: the shell, the downloads dashboard and the torrent
details panel (including the seed-rules section) are built. The remaining screens of the
old page are not ported yet and are not drawn as empty shells — the nav lists what exists.

## Rules this crate obeys

1. Nothing is drawn as available unless the engine says so (Stop seeding appears only
   while `torrentDetails` reports Seeding).
2. Every action re-reads the engine's answer instead of assuming success.
3. The version shown is read from the crate/engine metadata, never typed.

## Running it

    cargo run -p afraim72-native-ui

Set `AFRAIM72_DATA_DIR` to point at a data folder other than the resolved default.
