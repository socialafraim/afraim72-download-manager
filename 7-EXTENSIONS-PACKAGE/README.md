# AFRAIM72 Connector 2.4.1 — Browser Extension Package

A real, loadable browser extension that connects Chrome, Edge, Brave, Opera, Vivaldi and Firefox
to the **AFRAIM72 Download Manager** through its signed local bridge. Every pixel follows the
AFRAIM72 design system (tokens, sizes and animations are copied 1:1 from `AFRAIM72-AI-Build-Kit`),
and every number it shows is real — empty states stay empty (owner reality laws).

```
AFRAIM72-Extensions-Package/
├── chrome/      MV3 build — Chrome · Edge · Brave · Opera · Vivaldi   (load unpacked)
├── firefox/     MV2 build — Firefox                                   (about:debugging)
├── AFRAIM72-Connector-chrome-2.4.1.zip     ready zip (unzip → Load unpacked)
├── AFRAIM72-Connector-firefox-2.4.1.zip    ready zip (unzip → Load Temporary Add-on)
├── BRIDGE-API.md    the exact wire contract for the desktop app (port 7272, HMAC, endpoints)
├── README-AR.md     Arabic install guide (owner language)
└── README.md        this file
```

---

## 1. Install

### Chrome / Edge / Brave / Opera / Vivaldi
1. Unzip `AFRAIM72-Connector-chrome-2.4.1.zip` (or use the `chrome/` folder as-is).
2. Open `chrome://extensions` (Edge: `edge://extensions`).
3. Enable **Developer mode** → **Load unpacked** → select the unzipped folder.
4. Pin **AFRAIM72 Connector** to the toolbar.

### Firefox
1. Unzip `AFRAIM72-Connector-firefox-2.4.1.zip`.
2. Open `about:debugging#/runtime/this-firefox` → **Load Temporary Add-on…** → select
   `manifest.json` inside the folder.
3. Temporary add-ons are removed when Firefox closes — for a permanent install the build must be
   signed on addons.mozilla.org (the desktop app can fetch the signed store build automatically —
   Extensions Guide §13 item 9).

### Pairing (both browsers — takes one step)
1. Start **AFRAIM72** (the desktop app).
2. The Connector pairs **automatically** — no Connect button needed. The popup strip turns
   **“Bridge connected”** with the pulsing dot only after a **real HMAC handshake** on
   `127.0.0.1:7272` (fallback 7273–7290). It never pretends to be connected.
3. If the bridge answers but refuses the token: open AFRAIM72 ▸ Settings ▸ **Browser integration** ▸
   **Pair a browser** (or press **Regenerate**), then press the popup's ↻ retry.

---

## 2. What you get (all surfaces from the Extensions Guide)

| Surface | Spec | Where |
|---|---|---|
| Popup — 352 px, 3 tabs | Video / Page links / Downloads, blue 2 px active underline, logo 24 px + toggle | popup.html/css/js |
| Floating pill on videos | gradient capsule `#4E96EE→#1B70DB`, `pill-pulse` 2.2 s ring, hover expands to 150 px, **fades to 50 % opacity when untouched** — the page behind stays visible, drag-to-move + per-site memory, ✕ hides 5 min, `isTrusted`-guarded (pages cannot press it) | content.css/js |
| Pill style/size/position sync | Pill or Tab shape · **S / M / L** · **4 corners** — read from `cfg.pill` in storage (written by the desktop app's Browser-integration settings, applied live via `storage.onChanged`) | content.js |
| Capture card | Full video / **Part (from → to)** with the darker accent, real quality list from the page, honest “no direct source” note | content.js |
| Native right-click | **“Download with AFRAIM72”** in the browser's own menu (link / page / video / audio / frame) + in-page “Sent to AFRAIM72” toast | background.js |
| Page links tab | real scan incl. **open shadow roots** (x.com / facebook / instagram), filter, counter chips (All/Video/Files/Torrents/Other — real counts, zero chips hidden), per-row **Copy link** (real clipboard → paste in AFRAIM72 probes it), Send selected | popup.js |
| Downloads tab | live mirror of the engine: rows, %, speed, the signature **8-segment bar** with animated stripes on the active segment; Pause all / Resume all / Open AFRAIM72 | popup.js |
| Toolbar badge | real count of active downloads (hidden at 0 — never a fake number) | background.js |
| Adopt downloads | finished browser downloads can be handed to the app (Settings ▸ Browser integration toggle) | background.js |
| App auto-launch | app closed → `afraim72://download?…` hand-off tab (closes itself); if the app still cannot open, **the browser finishes the download** so nothing is ever lost | background.js |

Honesty laws baked in: no fake rows, no invented formats/sizes/speeds, connected state only after a
verified handshake, and a failure always names the real reason.

---

## 3. Desktop integration (for the AFRAIM72 build)

* **“Copy extension” buttons** (Settings ▸ Browser integration, both browser cards): embed the two
  zips in the app resources and write them out as
  `AFRAIM72-Connector-<browser>-2.4.1.zip` — exactly the filenames from the Extensions Guide §6.1.
* **Bridge side**: implement `BRIDGE-API.md` (port **7272**, fallback **7273–7290** only, HMAC
  headers `X-A72-Time / X-A72-Nonce / X-A72-Sign`, unsigned `GET /pair` with auto-pair default ON).
* Version note: this package is **2.4.1** to match the whole ecosystem. Guide §13 behaviors that
  need version negotiation (played-media hand-off) bump it to **2.5** with the same wire protocol.

---

## 4. Troubleshooting

| Symptom | Cause / fix |
|---|---|
| “Bridge · not connected” | AFRAIM72 not running. Start it; the popup connects within ~1 min or press ↻ |
| “Bridge found · pairing closed” | auto-pair off and no pairing window — press **Pair a browser** in the app |
| “Bridge found · token rejected” | token was regenerated — press ↻ (the extension re-pairs automatically) |
| Downloads tab empty but app shows downloads | another app instance took port 7272 — the app must keep its fallback inside 7273–7290 (see BRIDGE-API §1) |
| Pill not appearing on a site | the player may use a closed shadow root or DRM stream — press the toolbar button and check the Video tab; corporate sites blocking extension stylesheets are rare but possible |
| Firefox lost the extension after restart | temporary add-on was unloaded — see Install ▸ Firefox (signing note) |

**Privacy:** everything stays on `127.0.0.1`. The Connector has no servers, no telemetry and no
analytics; it only talks to the local AFRAIM72 bridge and to the pages you browse (for scanning).
