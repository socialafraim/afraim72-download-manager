# AFRAIM72 CONNECTOR 2.5 — Browser Extension Complete Guide (Chrome + Edge + Firefox, MV3)

> **v2 AMENDMENT (2026-11-30 — binding, owner policy B5/D12):** this guide was upgraded from
> Connector 2.4.1 to **Connector 2.5** by the v2 extension review (§14 at the end of this file):
> **least-privilege permission model (§0 below) + Rust native-messaging host bridge (§2)
> + store-only distribution (§13-9 amended) + Edge added as a Tier-1 browser.**
> `<all_urls>` is REJECTED FOREVER (F-044). Everything not amended here keeps its v1 binding force.

> **What this file is:** the single reference for the browser extension — how it works, how it links to the
> program, every surface it paints (popup, floating pill, native right-click, settings page), the logo,
> and every dimension, border, color and animation measured from the real code.
> **Sources (precedence on any conflict):** STAGE 10 + 7-V2-DELTA-SHEET.md override everything →
> `prototype/AFRAIM72-UI.html` (markup) → `src/` (behavior) → `shots/*.png` → this document.
> The literal CSS below is copied from `AFRAIM72-AI-Build-Kit/src/styles-screens.css`, `styles-ui.css`, `styles-core.css`
> and the markup from `src/p2_dialogs.html`, `src/p3_panels.html`, `src/app.js`. Nothing here is invented.

---

## 0. Permission Model (v2 BINDING — least-privilege)

| Item | Value |
|---|---|
| Manifest | **V3** — one Chromium package (Chrome + Edge) + a WebExtensions port for Firefox (per-browser manifest). No MV2. Safari deferred. |
| Static permissions | `activeTab` + `storage` + `contextMenus` + `nativeMessaging` — nothing else by default |
| Host access | **`optional_host_permissions` only** — no host permission granted at install |
| Site opt-in | **per-site opt-in** persisted in a SitePermissionStore (survives browser restarts); capture/deep-scan/shadow-roots content scripts run ONLY on opted-in sites |
| Cookies / referrer | forwarded ONLY for allowed sites, and ONLY to the loopback API via the native host |
| `<all_urls>` | **REJECTED FOREVER** (F-044 / AP-3). Also rejected: remote code, eval, in-tree signed artifacts |
| Gate | red/green review on the permissions manifest **before any store submission** — its own Phase-4 closure point, never blocked on a store-publication decision |

---

## 1. Overview — What the Connector Is

| Item | Value |
|---|---|
| Product name | **AFRAIM72 Connector 2.5** |
| Browsers | Chrome + **Edge** + Firefox (Tier 1) |
| Platform | Manifest V3 |
| Milestone | **M5** — Bridge + Connector 2.5 (floating pill, 3-tab popup, shadow-roots scan, adopt downloads) |
| Surfaces | 1) popup window 352px (3 tabs) · 2) floating button on videos (Pill / Tab) · 3) native right-click item "Download with AFRAIM72" · 4) in-app settings page "Browser integration" (`shots/12-set-browser.png`) |
| What it sends | links, pages, videos, `.torrent`, `magnet:` — from any **site the user allowed** (per-site opt-in, §0), **including open shadow roots on allowed sites** (x.com / facebook / instagram…) |
| Extra behaviors | clipboard auto-capture, adopt completed browser downloads, app auto-launch via `afraim72://` |

The three live scenes in the prototype: `data-shot="video"` (`04-video.png` — popup as right panel),
`data-shot="browser"` (`21-browser-scene.png` — pill + popup), `data-shot="browserctx"` (`25-browser-ctx.png` —
native menu + explainer card).

---

## 2. How the Extension Links With the Program — the Bridge

**Native-messaging host (v2 primary path), then the signed local HTTP bridge:**

```
Browser extension ⇄  afraim72-host  (native messaging — stdio length-prefixed JSON,
                                      written in-house per 8-MASTER §7-4.9, registered
                                      per-user under HKCU per browser, no admin needed)
                            ⇅ signed envelopes, bounded buffers, can auto-start the app
                       127.0.0.1:7272  (loopback API owned by the AFRAIM72 engine)
```

- The **host is the primary launcher** of the app; the `afraim72://` protocol handler +
  the tiny OS helper (IDM-style) become the **fallback** when the host is missing — the
  browser-continues-the-download guarantee in §13-1 is kept verbatim.
- The **loopback API stays on port 7272** as the second leg: every request is
  **HMAC-signed**: port + token + nonce + origin check + local-only (end-to-end, now
  through the host). The bridge **rejects unsigned / foreign-origin requests**
  (acceptance gate #7 in `01-MASTER-PROMPT.md`). The port auto-fallback (if 7272 is busy)
  remains an app-side API behavior; the extension path no longer depends on it.
- Installer registers the host manifests; uninstaller removes them. Pairing survives updates.
- **Regenerate** button (Settings → Browser integration → Security): rebuilds the token;
  toast: *"Bridge token regenerated — browsers re-pair automatically"*.
- **Connect / Reconnect is a REAL verification, never a fake success (owner's law):** clicking runs an
  actual handshake against the port-7272 bridge (token + nonce + origin challenge). The card shows
  **"Verifying bridge… HMAC handshake"** while in flight (blue pulsing dot, buttons disabled), then flips to
  **"Connected · HMAC bridge verified"** only on true success, with the **really measured latency** in the
  toast ("Chrome bridge verified in 0.4s — token + nonce + origin OK"). Showing Connected without a verified
  handshake is forbidden; a failure shows **Disconnected + the real reason**. The prototype implements this
  state machine in `src/app.js` (the `[data-bridge]` handler) — port it and wire it to the real bridge.
- **App auto-launch when closed:** the extension opens `afraim72://…`; the OS handler starts the app.
  The browser shows "Always allow" once; the settings toggle is *afraim72:// protocol launch —
  "Starts the app if closed — 'Always allow' once"*.
- **Adopt completed browser downloads:** toggle *on* — the app "takes over downloads started in the browser".
- **Capture `.torrent` & magnets:** from any tab, including open shadow roots (toggle in Security panel).
- **Clipboard monitor** (app side, General settings): default auto-capture extensions
  `.mp4, .zip, .iso, .pdf, .exe` — comma-separated, editable.
- **Extension ↔ popup live link:** the popup **Downloads** tab mirrors the engine live (rows, %, speed,
  `.seg8` bars). The title-bar chip `Bridge connected` (accent-soft background + `dot-pulse` dot) reflects
  bridge state inside the app.

**Connection status per browser** (settings cards):
- Chrome: `Connected · HMAC bridge verified` (green dot) → buttons **Reconnect** (*"Reconnecting bridge… OK in 0.4s"*) + **Install extension** (*"Extension already installed ✓"*).
- Firefox: `Disconnected` (amber dot) → buttons **Connect** (*"Firefox bridge listening…"*) + **Install extension** (*"Opening Firefox Add-ons…"*).
- Edge: added by the v2 STAGE 6 amendment (§14.4) as a third Tier-1 card with the same card layout — the frozen `12-set-browser.png` predates it and shows two cards only (declared capture exception, 0-START-HERE-V2).

---

## 3. The Popup Window — 352px, 3 Tabs

### 3.1 Shell (the container itself)

```css
.extpop{width:352px;flex:0 0 auto;background:#fff;border-radius:16px;display:flex;
        flex-direction:column;overflow:hidden;box-shadow:var(--shadow-win)}
```

| Part | Literal values |
|---|---|
| Width | **352px** (also recorded in `02-DESIGN-TOKENS.md`: "Browser extension window — width 352") |
| Background / radius | white · **16px** radius · window shadow `--shadow-win` |
| Header `.eh` | flex · gap **10px** · padding **13px 14px** · border-bottom `1px solid var(--line)` · logo mark **24×24** · title **13.5px / 800** (flex:1) · on/off toggle `.tgl` on the right |
| Tabs `.etabs` | flex · border-bottom `1px solid var(--line)` · each button `flex:1; padding:11px 4px; font-size:12px; font-weight:600; color:var(--txt3); border-bottom:2px solid transparent` · **active = `var(--acc)` text + 2px blue underline** |
| Body `.ebody` | `flex:1; overflow-y:auto; padding:13px 14px; display:flex; flex-direction:column; gap:11px` (hidden tabs `display:none`) |

Two header title variants exist on purpose: the video-scene popup reads **AFRAIM72**, the browserctx
explainer popup reads **Connector 2.5** — same markup, both with the 24px logo mark + `.tgl`
(the frozen `25-browser-ctx.png` shows the old «Connector 2.4.1» header — declared capture exception).

**The toggle** (shared component, `styles-ui.css`):

```css
.tgl{width:38px;height:22px;border-radius:999px;background:#D5DBE8;position:relative;
     cursor:pointer;flex:0 0 auto;transition:background var(--t2) var(--ease)}
.tgl::after{content:"";position:absolute;top:2px;left:2px;width:18px;height:18px;border-radius:50%;
     background:#fff;box-shadow:0 1px 3px rgba(23,35,64,.25);transition:transform var(--t2) var(--ease)}
.tgl.on{background:var(--acc)}
.tgl.on::after{transform:translateX(16px)}
.tgl:hover{filter:brightness(.97)}
```

### 3.2 Tab 1 — "Video"

Content (exact strings from the prototype): title **"Lecture Series, Episode 12"** (13.5px bold) ·
subline *"Real formats from the page · 11:33"* (11px, `--txt3`) · format cards · spacer · two wide buttons.

Format rows `.fmt` — the selectable quality cards:

```css
.fmt-cards{display:flex;flex-direction:column;gap:8px}
.fmt{display:flex;align-items:center;gap:11px;border:1px solid var(--line2);background:#fff;
     border-radius:12px;padding:10px 13px;cursor:pointer;transition:all var(--t1)}
.fmt.on{border-color:var(--acc);background:var(--accSoft)}
.fmt b{font-size:13px;color:var(--txt)}
.fmt span{font-size:11px;color:var(--txt3);display:block;margin-top:1px}
.fmt .ck{width:20px;height:20px;border-radius:50%;border:1.5px solid var(--line2);display:grid;
     place-items:center;color:transparent;transition:all var(--t1);flex:0 0 auto}
.fmt.on .ck{background:var(--acc);border-color:var(--acc);color:#fff}
.fmt .ck svg{width:10px;height:10px}
```

Rows exactly as shipped: **1080p · MP4 / 1080p · 128 MB** (selected `on`) · **720p · MP4 / 720p · 74 MB** ·
**Audio · MP3 / 128k · MP3**. (The reference shot `04-video.png` shows the same control with
4K 14GB / 1080p 128MB selected / 720p / 480p / 240p — the stream card in the scene.)

Buttons: **Download video** — primary wide (`btn pri wide`, download icon) · **Add to queue** —
ghost wide, toast *"Sent to queue — position 2"*.

### 3.3 Tab 2 — "Page links"

1. Filter input — placeholder **"Filter links…"** (`#linkFilter2`).
2. Counter chips `.countchips` (flex, gap 6, wrap) — **All `24`** (on) · **Video `3`** · **Files `12`** ·
   **Torrents `2`** · **Other `7`** — each chip carries a `.cn num` counter.
3. Link rows `.linkrow`:

```css
.linkrow{display:flex;align-items:center;gap:9px;background:#FBFCFE;border:1px solid var(--line);
     border-radius:10px;padding:8px 10px;font-size:11.5px}
.linkrow .ext-badge{font-family:var(--mono);font-size:9px;font-weight:800;background:var(--accSoft);
     color:var(--accInk);border-radius:5px;padding:2px 5px;flex:0 0 auto}
.linkrow b{flex:1;min-width:0;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;font-weight:600}
.linkrow span{color:var(--txt3);font-size:10px}
```

   The 7 shipped rows (badge / name / size): `MP4 lecture-ep12-1080p.mp4 128 MB` · `MP4 teaser-720p.mp4 41 MB` ·
   `MP3 ost-theme.mp3 8 MB` · `PDF lecture-slides.pdf 4.2 MB` · `ZIP exercise-assets.zip 22 MB` ·
   `TOR course-pack.torrent 18 KB` · `SRT subs-en.srt 96 KB`.
4. **Select all (24)** checkbox row at the bottom.

**Copy button on every row (owner's law — functional reality):** each `.linkrow` ends with a working
`.cp` button that writes the row's REAL URL to the clipboard, turns green for 1.2s and toasts
*"Link copied — AFRAIM72 probes it the moment you paste it"* — and pasting it in the app must actually
trigger the probe (see §2 and the FUNCTIONAL REALITY LAWS in `2-AI-REBUILD-PROMPT.txt`).

```css
.linkrow .cp{width:22px;height:22px;border:1px solid var(--line2);background:#fff;border-radius:7px;
  color:var(--txt3);display:grid;place-items:center;cursor:pointer;transition:all var(--t1);flex:0 0 auto}
.linkrow .cp:hover{border-color:var(--acc);color:var(--acc);background:var(--accSoft)}
.linkrow .cp svg{width:12px;height:12px}
.linkrow .cp.ok{border-color:var(--good);background:var(--goodSoft);color:var(--good)}
```

```html
<div class="linkrow"><span class="ext-badge">MP4</span><b>lecture-ep12-1080p.mp4</b>
  <span class="num">128 MB</span>
  <button class="cp" data-copy="https://cdn.video-site.example/f/lecture-ep12-1080p.mp4" title="Copy link">
    <svg class="icon"><use href="#i-copy"/></svg></button></div>
```

JS reference (`src/app.js`, the `[data-copy]` handler): `navigator.clipboard.writeText(url)` →
`.ok` class for 1200ms → toast. The `#i-copy` symbol is already defined in `src/p1_shell.html`.

### 3.4 Tab 3 — "Downloads" (live from the engine)

- Caption *"Live from the AFRAIM72 engine"* (11px, `--txt3`).
- A `.panel` (gap 10, padding 12) with live rows, each: filename + `67% · 18.2 MB/s` (percent in
  `--accInk`, 11.5px) over a **`.seg8`** bar —
  `Lecture_Series_Ep12.mp4` (5 of 8 segments on, 5th is the active striped one) and
  `os-img-amd64.iso` (3 of 8 on, 3rd active).
- Actions: **Pause all** + **Resume all** (ghost sm, flex:1) and **Open AFRAIM72** (ghost wide,
  toast *"Opening AFRAIM72 main window…"*).

The signature bar itself (from `02-DESIGN-TOKENS.md` — do not alter):

```css
/* .seg8 — height 8 · gap 4 · caps 99 · completed --acc ·
   active segment: animated 45° stripes + seg-slide 1.6s linear infinite */
```

### 3.5 Explainer popup variant (browserctx scene)

The right column of `25-browser-ctx.png` reuses `.extpop` with a single open body:
- Title **"One click in the native menu"** + paragraph *"Right-click **any link, page, video or .torrent**
  in Chrome or Firefox — the Connector adds **"Download with AFRAIM72"** straight into the browser's own menu."*
- Steps card (`.steps` gap 9; each `.step` bg `#FBFCFE`, border `--line`, radius **11**, padding **10px 12px**;
  number circle `.n` **22×22**, radius 50%, bg `--accSoft`, color `--accInk`, 11px/800):
  **1 Aim** — Hover the download link · **2 Right-click** — The browser menu appears ·
  **3 Send** — "Download with AFRAIM72" — the file lands in the queue instantly.
- Auto-capture rules panel: header *"Auto-capture rules / no right-click needed"* + micro text
  *".exe · .zip · .mp4 · .iso · .torrent · magnet: — caught by the extension and offered to AFRAIM72 automatically."*
- Footer button **Replay the right-click** (ghost wide, `#btnCtxReplay`).

---

## 4. The Floating Button on Video Pages (Pill / Tab)

### 4.1 Pill style (default)

```css
.bwin .player .pill{position:absolute;right:22px;bottom:56px;display:flex;align-items:center;gap:8px;
  background:linear-gradient(135deg,var(--acc2),var(--acc));border-radius:999px;padding:9px 14px;
  color:#fff;font-size:11.5px;font-weight:700;cursor:pointer;
  box-shadow:0 10px 30px rgba(27,112,219,.45);transition:all var(--t3) var(--ease);
  white-space:nowrap;overflow:hidden;z-index:4}
.bwin .player .pill::before{content:"";position:absolute;inset:0;border-radius:999px;
  border:1.5px solid rgba(255,255,255,.55);animation:pill-pulse 2.2s var(--ease) infinite}
@keyframes pill-pulse{0%{opacity:.8;transform:scale(1)}
  70%,100%{opacity:0;transform:scale(1.18)}}
.bwin .player .pill svg{width:14px;height:14px;flex:0 0 auto}
.bwin .player .pill .txt{max-width:0;opacity:0;transition:max-width var(--t3) var(--ease),opacity var(--t3)}
.bwin .player .pill:hover .txt{max-width:150px;opacity:1}
```

| Property | Value |
|---|---|
| Position on the player | **right 22 / bottom 56** (absolute, inside the video corner) |
| Capsule | gradient **135° `--acc2 #4E96EE → --acc #1B70DB`** · radius **999** · padding **9px 14px** · text white **11.5px / 700** |
| Icon | download SVG **14×14** |
| Hover expand | label grows `max-width 0 → 150px` + fades in, over `--t3` (420ms) — label: *"1080p · MP4 · 128 MB"* |
| Pulse ring | `::before` 1.5px translucent white ring, `pill-pulse` **2.2s loop** (scale 1 → 1.18, fade out at 70%) |
| Shadow | `0 10px 30px rgba(27,112,219,.45)` |
| Click | toast *"Sent to AFRAIM72 — 1080p · MP4 · 128 MB"* (green) |

### 4.2 Behavior contract (from `01-MASTER-PROMPT.md` §4 — law)

- Styles: **Pill** (expands on hover) or **Tab** (pinned to the video corner, squared top
  `border-radius:10px 10px 0 0`).
- Sizes **S / M / L** · position selectable (global + **per-site override**) · **drag to move**.
- `✕` hides it for **5 minutes** (per video, remembered globally + per site).
- State machine: **detect → pulse → downloading → ✓**.
- Style **syncs from the app settings** (Settings → Browser integration → "Floating button on videos").

### 4.3 Tab style preview (settings demo)

```css
.pill-demo{height:34px;border-radius:999px;background:linear-gradient(135deg,var(--acc2),var(--acc));
  display:flex;align-items:center;gap:7px;padding:0 13px;color:#fff;font-size:11px;font-weight:700;
  box-shadow:0 4px 12px rgba(27,112,219,.3)}
.pill-demo.tab{border-radius:10px 10px 0 0;height:30px;align-self:flex-start}
.pill-demo svg{width:13px;height:13px}
```

---

## 5. Native Right-Click Integration — "Download with AFRAIM72"

The Connector registers one item in the **browser's own context menu** (Chrome + Edge + Firefox — Edge added by the v2 §14.4 amendment). The reference
implementation of the menu itself (as drawn in `21/25` scenes):

```css
.cctx{position:absolute;z-index:30;width:292px;background:#fff;border:1px solid #E2E6EE;border-radius:10px;
  box-shadow:0 18px 44px rgba(15,30,65,.22),0 3px 10px rgba(15,30,65,.10);padding:6px;display:flex;
  flex-direction:column;animation:ctx-in .16s var(--ease) both}
.cctx-i{display:flex;align-items:center;gap:9px;padding:7.5px 12px;border-radius:7px;font-size:12.5px;
  color:#202940;cursor:pointer;white-space:nowrap;transition:background var(--t1)}
.cctx-i:hover{background:#F1F4FA}
.cctx-i .sc{margin-left:auto;font-size:10.5px;color:var(--txt3);padding-left:26px}
.cctx-i.a72 svg{width:15px;height:15px;flex:0 0 auto}
.cctx-i.a72.hl{background:var(--accSoft);color:var(--accInk);font-weight:700;animation:hl-pulse 2.2s var(--ease) infinite}
.cctx-i.a72.hl:hover{background:var(--accSoft2)}
.cctx-sep{height:1px;background:var(--line);margin:5px 8px}
```

Menu order exactly as shipped: *Open link in new tab · Open link in new window · Open link in incognito
window · ─ · Save link as… · Copy link address · ─ · **Download with AFRAIM72** (logo 15px + `hl-pulse`) ·
─ · Inspect `Ctrl+Shift+I`*.

| Part | Value |
|---|---|
| Menu | width **292px** · white · radius **10** · border `#E2E6EE` · shadow `0 18px 44px rgba(15,30,65,.22)` · entrance **`ctx-in` 160ms** |
| Our item `.a72.hl` | `--accSoft` background · `--accInk` text · weight 700 · logo mark **15×15** · **`hl-pulse` 2.2s loop** |
| Status bar `.bstatus` | border-top `--line` · bg `#F6F7FB` · padding **7px 14px** · mono **10.5px** · shows the target URL (e.g. `https://mirror.example-soft.com/get/swiftvideo-converter-setup.exe?b=1&filename=…`) · on send: `.flash` = `--accInk` text on `--accSoft`, 2200ms |
| Sent toast `.sent-toast` | absolute **top 14 / right 14** · white · radius **11** · padding **8px 12px** · shadow `0 12px 30px rgba(4,12,30,.45)` · entrance `toast-in .5s` · green check 18px · title "Sent to AFRAIM72" (10.5px) + file line (9.5px) |

Flow (also rendered as the 1-2-3 steps card): **Aim → Right-click → Send** — the file lands in the queue
instantly (JS: `#cctxA72` click → `#ctxSent` shown + `#bstatus.flash`; `#ctxTarget` click re-opens the menu;
`#btnCtxReplay` replays the demo).

Note: the **in-app** right-click menu (shot `22-ctxmenu.png`) is a different surface — width **252px**,
radius 13 — do not confuse it with the browser menu (292px).

---

## 6. In-App Settings Page "Browser integration" (`shots/12-set-browser.png`)

Page header: **Browser integration** · sub *"Connector 2.5 — Chrome + Edge + Firefox"*
(the frozen `12-set-browser.png` shows the old «2.4.1 — Chrome + Firefox» header — declared capture exception, 0-START-HERE-V2).

### 6.1 Browser cards `.bcard` (grid 2 × 1fr, gap 12)

```css
.bcard{background:#FBFCFE;border:1px solid var(--line);border-radius:14px;padding:14px;
  display:flex;flex-direction:column;gap:10px;transition:border-color var(--t1)}
.bcard:hover{border-color:var(--line2)}
.bcard .bh .bicon{width:34px;height:34px;border-radius:10px;display:grid;place-items:center;
  background:var(--accSoft);color:var(--acc)}
.bcard .bh b{font-size:13.5px;display:block}
.bcard .bh span{font-size:10.5px;color:var(--txt3)}
.bcard .st{display:flex;align-items:center;gap:7px;font-size:11.5px;font-weight:600}
.bcard .st.ok{color:var(--good)}   /* green dot */
.bcard .st.no{color:var(--warn)}   /* amber dot */
.bcard .acts{display:flex;gap:7px}
```

Chrome card: icon globe in 34×34 accent-soft tile · title **Chrome** + sub **Connector 2.5** ·
status `Connected · HMAC bridge verified` · actions `Reconnect` + `Install extension`.
Firefox card: same anatomy · sub **Connector 2.5** · status `Disconnected` · actions `Connect` + `Install extension`.

### 6.2 Panel "Floating button on videos" (*"style syncs from these settings"*)

- Style picker `.pill-style` (flex, gap 8) with two `.pill-opt` cards (border `--line2`, white, radius **12**,
  padding **10px**; `:hover` border `--acc`; selected `.on` = border `--acc` + bg `--accSoft` +
  halo `0 0 0 3px var(--accSoft)`):
  - **Pill — expands on hover** (live mini pill demo, label "1080p · 128 MB")
  - **Tab — pinned to video corner** (mini demo `border-radius:10px 10px 0 0`, height 30)
- `grid3` fields: **Size** = Small / **Medium** (selected) / Large · **Position** = **Bottom right**
  (selected) / Top right / Bottom left / Top left · **Per-site override** = Default / *youtube.com — Pill* / *x.com — Tab*.
- Toggles: **Hide ✕ for 5 minutes** (*"Per video · remembered globally + per site"*) — on ·
  **Adopt completed browser downloads** (*"Take over downloads started in the browser"*) — on.

### 6.3 Panel "Security" (*"Local HTTP bridge"*)

| Row | Detail | Control |
|---|---|---|
| Native host (v2) | `afraim72-host registered (HKCU) · stdio framed · auto-start` (mono) | status + **Re-register** button |
| Signed bridge | `port 7272 · token •••• · nonce · origin check · local-only` (mono) | **Regenerate** button |
| Permissions (v2) | `activeTab · optional host · per-site opt-in` — **no `<all_urls>` ever** (mono) | per-site manager |
| afraim72:// protocol launch | *"Starts the app if closed — 'Always allow' once"* (fallback when host is missing) | toggle on |
| Capture .torrent & magnets | *"From allowed sites only — including open shadow roots on allowed sites"* | toggle on + per-site list |

---

## 7. Toolbar Button + Badge (in the browser chrome)

The extension's toolbar/page icon as drawn in both scenes (`.bext` inside `.browser-chrome`, next to the URL bar):

```css
.bext{width:26px;height:26px;border-radius:8px;display:grid;place-items:center;position:relative;flex:0 0 auto}
.bext svg{width:17px;height:17px}
.bext .badge{position:absolute;top:-5px;right:-6px;background:var(--acc);color:#fff;font-size:8.5px;
  font-weight:800;border-radius:9px;padding:0 4.5px;line-height:1.55;box-shadow:0 1px 4px rgba(27,112,219,.4)}
```

- Icon **26×26**, radius **8**, logo **17×17**.
- Count badge: accent blue pill, white **8.5px / 800**, radius 9, padding `0 4.5px`, offset **top −5 / right −6**.
  Shipped values: **"3"** in the video scene, **"1"** in the browserctx scene.
- Browser chrome context around it: `.browser-chrome` = white bar, padding **10px 14px**, border-bottom
  `--line`; `.bdots` three **10px** dots gap 6 (`#E3E7F0`); `.urlbar` = `#F1F4FA` capsule, padding **7px 15px**,
  font 11.5px, green shield icon 11px.

---

## 8. The Logo — Assets, Gradients, Dimensions, Usage Rules

Three official SVGs live in `AFRAIM72-AI-Build-Kit/assets/`. **Never recolor, never redraw, never
substitute another "A" icon** — use these exact files (or the inline `#i-logo` symbol, viewBox 48, which is
the same mark).

### 8.1 Mark — `afraim72-logo.svg` (48×48)

- Letter **A** (one path) + **download arrow** (stem 4.4×10.2 at x21.8 y20 + triangle head), viewBox `0 0 48 48`.
- A gradient (vertical): **#5FB9F5 → #155FC9**. Arrow gradient: **#B7E0FC → #4E96EE**.
- The arrow carries its own idle animation **af-bob 2.6s** (`translateY 0 → 1.6px → 0`,
  `cubic-bezier(.22,.75,.25,1)`) with `prefers-reduced-motion: reduce` disabling it.

```css
/* the same motion in app CSS (#brand .mark .arrow) */
@keyframes arrow-bob{0%,100%{transform:translateY(0)}50%{transform:translateY(1.6px)}}
.brand .mark .arrow{animation:arrow-bob 2.6s var(--ease) infinite}
```

### 8.2 Lockup for light backgrounds — `afraim72-logo-lockup.svg` (300×64)

- Mark at `translate(8 8)` + wordmark **AFRAIM72** (Segoe UI, **24px / 800**, letter-spacing **1**,
  fill **#17233B**) over subline **DOWNLOAD MANAGER** (**10.5px / 700**, letter-spacing **3.4**,
  fill **#5C6A84**).

### 8.3 Lockup for dark/navy backgrounds — `afraim72-logo-lockup-white.svg` (300×64)

- Brighter gradients for navy: A **#7CC4F8 → #2E7BE4** · arrow **#D6EBFD → #7FB6F3** ·
  wordmark **#FFFFFF** · subline **#B9CBE8**. (Official usage: Setup wizard sidebar + About on navy.)

### 8.4 Where the logo appears in the extension

| Surface | Size | Asset |
|---|---|---|
| Popup header `.eh .m` | **24×24** | inline `#i-logo` |
| Context-menu item `.cctx-i.a72 svg` | **15×15** | inline `#i-logo` |
| Toolbar button `.bext svg` | **17×17** | inline `#i-logo` |
| Explainer popup header | **24×24** | inline `#i-logo` |
| Store listing / docs | 48×48 mark, 300×64 lockups | the three SVG files |

---

## 9. Tokens the Extension Uses (subset of `02-DESIGN-TOKENS.md` — law, never change)

```css
--bg:#EDEFF7;        --card:#FFFFFF;      --line:#E5E9F2;     --line2:#D7DDEA;
--txt:#17233B;       --txt2:#5C6A84;      --txt3:#97A1B8;
--acc:#1B70DB;       --accDeep:#1259BE;   --acc2:#4E96EE;     --accInk:#0B3E8F;
--accSoft:#E9F1FE;   --accSoft2:#DBE9FC;
--good:#189A54;      --warn:#D9820B;      --bad:#D64545;
--shadow-win:0 40px 110px rgba(15,30,65,.30), 0 14px 40px rgba(15,30,65,.16);
--shadow-card:0 1px 2px rgba(23,35,64,.05), 0 8px 24px rgba(23,35,64,.06);
--ease:cubic-bezier(.22,.75,.25,1);  --t1:160ms; --t2:260ms; --t3:420ms;
--font:"Segoe UI Variable Text","Segoe UI",Selawik,"Noto Sans",system-ui,sans-serif;
--mono:"Cascadia Mono","Consolas","JetBrains Mono","Noto Sans Mono",monospace;
```

Golden rule reminder: **one royal blue** + neutrals + 3 status colors. Navy `#0A1E41` is forbidden in the
extension (it is allowed only on the LIVE SPEED card, floating bottom bar, Setup sidebar, dark themes).

---

## 10. Animations Used by the Extension (exact names + durations — from `03-ANIMATIONS.md`)

| # | Name | Type | Duration | Where |
|---|---|---|---|---|
| 02 | `arrow-bob` | CSS loop | 2.6s | logo arrow (popup header mark, toolbar icon) |
| 06 | `seg-slide` | CSS loop | 1.6s linear | Downloads tab `.seg8` active segment stripes |
| 09 | `ctx-in` | CSS one-shot | 160ms | the right-click menu entrance |
| 10 | `toast-in` | CSS one-shot | 350–500ms | "Sent to AFRAIM72" toast |
| 15 | `pill-pulse` | CSS loop | 2.2s | floating pill white ring (also site-btn at 2.4s) |
| 17 | `hl-pulse` | CSS loop | 2.2s | highlighted "Download with AFRAIM72" menu row |

Literal codes for the two extension-exclusive loops are in §4.1 (`pill-pulse`) and §5 (`hl-pulse`):

```css
@keyframes hl-pulse{0%,100%{box-shadow:0 0 0 0 rgba(27,112,219,.28)}
  55%{box-shadow:0 0 0 5px rgba(27,112,219,0)}}
```

All honor `prefers-reduced-motion`.

---

## 11. Implementation Map (where every piece lives in the kit)

| Piece | src file | Where |
|---|---|---|
| Popup shell + tabs + bodies (video scene) | `src/p2_dialogs.html` | "Video grabber — browser + extension popup" block |
| Popup + pill (browser scene) | `src/p3_panels.html` | `#dlg-browser` — `.bscene > .bwin` + `.extpop` |
| Context menu + explainer popup | `src/p3_panels.html` | `#dlg-browserctx` — `.btabstrip/.bpage/.cctx` + `aside.extpop` |
| Settings page | `src/p3_panels.html` | `data-setpage="browser"` |
| All extension CSS | `src/styles-screens.css` | Extension-popup block (line 164) + browser-scene block (line 200) + `.bcard` block (line 56) — re-measured v2.10 |
| Toggle `.tgl` | `src/styles-ui.css` | line ~40 |
| Behavior (tabs, pill click, ctx menu, replay, pill-opt) | `src/app.js` | `#exTabs*`, `#fpill`, `#cctx/#cctxA72/#ctxTarget/#ctxSent/#bstatus`, `.pill-opt` handlers |
| Reference shots | `shots/` | `04-video.png` · `21-browser-scene.png` · `25-browser-ctx.png` · `22-ctxmenu.png` (in-app menu) · `12-set-browser.png` (settings) |
| Logo assets | `assets/` | `afraim72-logo.svg` · `afraim72-logo-lockup.svg` · `afraim72-logo-lockup-white.svg` |

---

## 12. Acceptance Checklist — the Extension Is Done Only When ALL of This Is True

1. Popup is **exactly 352px** with the 3 tabs, active blue 2px underline, header logo 24px + toggle.
2. Video tab: format cards with `--accSoft` selection + filled check circle; wide primary "Download video" + ghost "Add to queue".
3. Page links tab: filter + the 5 counter chips + per-extension badges (mono 9px) + Select all.
4. Downloads tab mirrors the engine **live** (`.seg8` 8px/gap 4, animated stripes on the active segment).
5. Floating pill: gradient capsule at right 22 / bottom 56, hover-expand 150px, `pill-pulse` 2.2s ring; Tab variant available; S/M/L + 4 positions + per-site override + drag + hide-for-5-minutes.
6. State machine detect → pulse → downloading → ✓ implemented; pill style syncs from app settings.
7. Native right-click shows "Download with AFRAIM72" (logo 15px, `hl-pulse`); status bar flashes the target URL; sent toast appears.
8. Bridge: native host registered (HKCU) + port 7272 HMAC-signed end-to-end (token + nonce + origin + local-only), Regenerate works, unsigned/foreign-origin requests are **rejected**.
9. `afraim72://` launches the app when closed (fallback; host is primary); `.torrent` + magnet captured from **allowed sites** including shadow roots there; completed browser downloads adopted.
10. Settings page matches `12-set-browser.png`: three browser cards — Chrome + Edge + Firefox (the Edge card is built in `src/p3_panels.html` + the live prototype since v2.10 §15.11 with the real `data-bridge="edge"` handler; the frozen 12-set-browser.png predates the card — declared capture exception in 0-START-HERE-V2), pill-style picker, security panel.
11. Logo: the three official SVGs only — correct gradients, correct sizes per surface (24/17/15px), arrow bob 2.6s.
12. All 6 animations present with their exact names/durations; `prefers-reduced-motion` honored.
13. Copy button on every Page links row — real clipboard write, `.ok` green feedback, and
    copy→paste→probe chain actually works in the app.
14. Connect/Reconnect performs the real HMAC handshake: "Verifying bridge…" in flight (buttons disabled),
    "Connected · HMAC bridge verified" only on true success with measured latency; failure = Disconnected + reason.


---

## 13. Connector roadmap — owner requirements (BINDING)

These behaviors extend sections 1–12. The rebuilt app and both
extension targets (Chrome MV3 + Firefox) must implement them; where a
behavior needs a new extension version, bump Connector to **2.5** and
keep the bridge protocol backward-compatible.

1. **App launcher** — when AFRAIM72 is closed, clicking a capture
   (button, pill, context menu) starts it through the **native host**
   (primary, §2); if the host is missing, the fallback is `afraim72://`
   + a tiny OS helper (IDM-style), which hands the URL to the app; if the app
   cannot open, the BROWSER continues the download itself so nothing
   is ever lost. The empty hand-off tab closes itself.
2. **Auto re-pair** — pairing is re-established automatically every
   time the app opens; the popup shows live availability; downloads
   start without any manual "Connect" step. Updates keep the pairing
   and the user's settings.
3. **Pill transparency** — the floating pill dims to semi-transparent
   while not hovered (the page under it stays readable).
4. **Private windows** — capture works in private/incognito tabs
   (with the browser permission) and uses their cookies.
5. **Video button hardening** — only the user can press it (pages
   cannot), keyboard accessible, movable to any edge, remembers its
   position per site, never overlaps page buttons, per-site
   hide/restore from the popup, works in players that swallow clicks;
   never re-grabs a video that already finished in the same player;
   players that change source keep their quality list.
6. **Two capture tabs** — FULL video vs PART (from … to …) rendered
   with a different accent color + quality choice.
7. **Deep capture** — "Download all links" also reads file titles
   stored inside page buttons; Site Grabber resolves real names for
   links like `download.php?id=5`, asks about deeper download-like
   links, checks browser links in the background (real sizes, ✗ +
   reason), and uses site cookies for login-walled files.
8. **Test pairing wizard** — Help ▸ "add AFRAIM72 to my browser" runs
   a step-by-step bridge check (**host registered (HKCU)** first, then
   extension version, port, token,
   handshake) and reports exactly which step fails.
9. **Store-signed updates only** — both extensions are installed and
   updated from their official stores (Chrome Web Store · Edge Add-ons ·
   AMO); **no extension self-update channel exists**. If missing, the app
   opens the official store page. Dev/enterprise sideload uses a properly
   AMO-signed XPI only — never an in-tree signed artifact (AP-8 lesson).
10. **Played-media hand-off** — links the browser already PLAYED
    (YouTube) are passed with their media streams when possible, so
    the page is not re-extracted (requires Connector 2.5; sticky
    links without a browser session may be refused by YouTube on VPS
    IPs — show an honest message).
11. **Google Drive private exports** — recognized and LEFT to the
    browser to preserve the login session; the bridge hands the
    request back to the browser even from older extensions; a
    "complete download in browser" button appears when these links
    fail.
12. **GoFile sessions** — the observed download session moves locally
    into the app, stored ENCRYPTED with limited use; without a
    session the browser downloads it; an HTML or API response is
    NEVER saved as a video.
13. **Store policy (admin)** — the Setup can enable auto-install and
    auto-update of both extensions from the official stores with a
    management policy and a disable switch; existing policies are
    preserved; the latest approved store version is fetched once
    published; the browser must be restarted to apply.
14. **Repair-window i18n** — the "repair browser integration" window
    is correctly translated in ALL pack languages (English and
    Persian fixes included).

*End of section 13 — the acceptance checklist in section 12 stays
authoritative; add one checkbox per roadmap item above.*

---

15. **بدء صامت من الإضافة (O-4)** — تنزيل عبر الإضافة والبرنامج مغلق: يُشغَّل بلا نافذة
    ولا سرقة تركيز (تراي + إشعار عناوين فقط) — كونتراكت سلوك ملزم على §13-1 والشارة §15.4.
16. **إعادة تحميل الصفحات عند تفعيل/تحديث الإضافة (O-5 — بانتظار كلمة مالك)** — تتطلب
    `tabs` (مرفوضة F-044/§0) أو opt-in اختياري بنمط الملحق A-2؛ لا تنفيذ ذاتي قبل كلمة
    مالك تحسم الآلية.

## 14. مراجعة الإكستنشن — الإكستنشن العايمة من باقي المشاريع وتطبيق الأفضل (v2 — جولة EXT-REVIEW، ملزم)

> **الخلاصة الملزِمة (B5 / قرار المالك D12):** الإكستنشن في v2 = **Connector 2.5** ب design واحد
> موحَّد: **MV3 · least-privilege · native-messaging host بلغة Rust مسجَّل per-user (HKCU)**.
> مرجع الصلاحيات: ‏7-V2-DELTA B5 + ‏8-MASTER §7-4.5 + §0 أعلى هذا الملف + بطاقة F-008/F-007 في الـHandoff.
> ‏F-044 ‏(<all_urls> الافتراضية) **مرفوض نهائيًا** — مش قابل للنقاش.

### 14.1 جرد الأفكار العايمة (منين جينا)
- **دليل v1 ‏(هذا الملف قبل التعديل، 2.4.1):** جسر HTTP مباشر على ‏`127.0.0.1:7272` ‏(HMAC token+nonce+origin) ·
  popup ‏352px بـ3 تابات · الحبابة العائمة Pill/Tab · قائمة كليك-يمين أصلية · capture ‏"من أي تاب حتى
  داخل shadow roots" · إطلاق التطبيق بـ`afraim72://` · **بلا أي manifest ولا نموذج صلاحيات محدَّد** —
  الميزات نفسها بتوحي بأوسع وصول ممكن.
- **C-01 Ezoo:** ‏`ezoo-host` ‏native-messaging يتشغَّل من المتصفح (يمنع تعارض البورتات ويقدر يبدّي التطبيق)
  + API محلي ‏HMAC · تحديثات ‏Ed25519 · درس سالب: بوابة XPI موقَّعة من الشجرة سبّبت تعثر إصدار (AP-8).
- **C-02 MDM:** طلب ‏`<all_urls>` — ‏anti-pattern مسجَّل ‏(AP-3)؛ استخدمناه كنموذج **مرفوض**، مش مثال.
- **C-06 Prism:** ‏`prism-native-host` → ‏loopback HTTP ‏bearer token · متجر Chrome فقط.
- **C-04 qBittorrent:** بلا إكستنشن متصفح أصلًا — خارج مقارنة الإكستنشن بنيويًا (الثقة عنده في النواة والتراخيص مش في طبقة المتصفح)؛ إدراجه هنا للاكتمال فقط — المقارنة الفعلية: دليل v1 + C-01 + C-02 + C-06.
- **النمط السوقي المتحقق:** التلاتة الحديثة اتفقوا على ‏Rust engine + GUI + **‏MV3 extension + native host +
  loopback API مؤمَّن** — وكلهم مصابون بنفس نقطة الصلاحيات الواسعة إلا C-01، ونحن نأخذ نموذج C-01 الأمني
  + نموذج الصلاحيات **الأضيق مقصودًا**.

### 14.2 أحكام المقارنة (لِمَ هذا الفوز)
- ‏least-privilege بيحسّن فرص قبول المتاجر (مراجعة MV3 + ‏native-messaging صارمة) وهو ‏differentiator ضد C-02.
- الـnative host بيحل مشكلة البورت نهائيًا (لا تعارض ولا auto-move للإكستنشن) وبيبدّي التطبيق لو مقفول.
- توزيع المتاجر فقط = تحديث موقَّع من المتجر نفسه، بلا قناة self-update للإكستنشن وبلا توقيع داخل الشجرة.

### 14.3 المواصفة النهائية الملزِمة
- **Manifest V3** على ‏Chrome + Edge + Firefox ‏(manifest لكل عيلة؛ ‏Safari مؤجَّل).
- **الصلاحيات:** الثابتة الأربعة ‏`activeTab + storage + contextMenus + nativeMessaging` + ‏`optional_host_permissions` + **‏per-site opt-in** مخزَّن ‏(SitePermissionStore
  بيثبت بعد إعادة تشغيل المتصفح) · الكوكيز/الـreferrer تُمرَّر **فقط لموقع مسموح** وفقط إلى الـAPI المحلي عبر
  الـhost · ‏`<all_urls>` ممنوعة للأبد · النوافذ الخاصة (§13-4) خلف ‏optional permission صريحة + مفتاح إعدادات.
- «من أي تاب» في دليل v1 تُقرأ من اليوم: **«من أي موقع سمح به المستخدم»** — الالتقاط العميق وshadow roots
  يعملان كـcontent script لكل موقع بعد الموافقة فقط.
- **الجسر:** ‏`afraim72-host` ‏(ثنائي Rust) ‏stdio length-prefixed JSON مكتوب داخليًا (8-MASTER §7-4.9) · تسجيل
  **per-user ‏HKCU** لكل متصفح (بلا admin) · buffers محدودة · يتحقق من الح-envelope ويبدّي التطبيق ·
  يمرّر طلبات موقَّعة HMAC إلى ‏F-006 ‏(loopback 7272 يبقى كطابق ثانٍ — HMAC+nonce+origin يبقى قانونًا) ·
  الـSetup يسجِّل والـuninstall يمسح · ‏`afraim72://` + helper بنمط IDM يبقى **fallback فقط** لو الـhost مش موجود،
  و«المتصفح يكمل التنزيل بنفسه» يبقى مضمونًا كما هو (§13-1).
- **التوزيع والتحديث:** متاجر رسمية فقط (CWS ‏·‏ Edge Add-ons ‏·‏ AMO) · **لا self-update للإكستنشن** (§13-9
  المعدَّل) — التطبيق يفتح صفحة المتجر · لا بوابة توقيع داخل الشجرة (درس AP-8) · sideload للتطوير/المؤسسات بـXPI
  موقَّعة من AMO فقط · سياسة المتجر الإدارية (§13-13) تبقى اختيارية بمفتاح إيقاف · التحديثات تحافظ على الإقران والإعدادات (§13-2).
- **قفل الاستحقاق:** مراجعة least-privilege نقطة قفل بذاتها في ‏Phase 4 ‏(red/green على manifest الصلاحيات)
  — **مش** معلَّقة على قرار نشر المتاجر.

### 14.4 التعديلات المنفَّذة فعليًا على هذا الملف (دفعة v2 المعلَنة — سُجِّلت في 7-DELTA §F)
1. العنوان + §1: ترقية 2.4.1 → **Connector 2.5** وإضافة **Edge** كهدف Tier 1.
2. **§0 جديد**: نموذج الصلاحيات الملزم (MV3 · الصلاحيات الثابتة الأربع فقط · optional host · per-site opt-in · ‏F-044).
3. §1 سطر «What it sends»: «من أي تاب» → «من أي موقع سمح به المستخدم».
4. §2: الجسر أصبح extension ⇄ ‏afraim72-host ⇄ loopback API؛ قانون ‏HMAC/nonce/origin ورفض الطلبات غير الموقَّعة
   يبقى **كما هو حرفيًا**؛ الـhost مصدر الإطلاق الأول و`afraim72://` fallback.
5. §6.3: إضافة صفّي «Native host (HKCU)» و«Permissions» + تصويب صف الالتقاط لـper-site.
6. checklist بند 8 (نفس القانون عبر مسار الـhost) وبند 9 («allowed sites»).
7. §13-1: الـhost أولًا و`afraim72://` fallback؛ ضمانة «المتصفح يكمل» حرفيًا.
8. §13-8 معالج الـpairing: خطوة أولى «الـhost مسجَّل (HKCU)».
9. §13-9: إلغاء «Firefox self-update» → توقيع المتجر فقط + التطبيق يفتح صفحة المتجر + sideload بـAMO-signed XPI فقط.

> كل UI law ‏(§3–§12: الـ352px، الحبابة، القائمة الأصلية، اللوجو، الأنيميشن، قانون
> «Connected بلا handshake حقيقي ممنوع») يبقى ساريًا كما هو — اللي اتغير هو الجسر والصلاحيات والتوزيع فقط.
> متبقى على المنفِّذ: التحقق وقت البناء (مش وقت التصميم) من دعم Firefox MV3 لـoptional host permissions
> وأسماء مفاتيح manifest الـnative-messaging لكل متصفح من الوثائق الرسمية الحالية، وتسجيل النتيجة في لوج التحقق.


---

## 15. شكل UI الكونيكتور 2.5 — الحالات، الخيارات، الشارة، المعالج (جولة v2.10)

> **حالة القسم:** مواصفة الشكل الكاملة التي أجابت عن سؤال المالك في جولة v2.10 («شوف الحزمة لو
> محتاجة إضافة زي شكل الاكستنشن و أي حاجة مكتوبة ملهاش شكل في GUI/UI»). الأسطح المقترنة كان
> لها شكل في §3–§9 ولقطات 04/12/21/22/25 — أما **طبقة الحالة** (غير مقترن/تحقق/تحذير/فارغ/
> التقاط) وصفحة خيارات الإضافة وشاشات المعالج وحالات شارة الأدوات فكانت **نصًا بلا شكل**.
> المرسل الوحيد الذي حمل شكلًا حقيقيًا لها هو حزمة v1 — أعيد إدخالها كمرجع معلن:
> `7-EXTENSIONS-PACKAGE/` (27 ملفًا + `README-V2-NOTE.md` — يُقرأ ولا يُبنى منه: يخالف §0 عمدًا).
> **النمط:** معاينة ← إشارة المالك ← بناء حقيقي (نمط v2.8). **كلمة المалка «اعملهم» وصلت
(2026-12-01) فبُني كل الشكل حقيقيًا MV3 في `12-EXTENSION-MV3/` (§15.11-ب) + شاشة المعالج 1
داخل التطبيق `#dlg-pairwizard` في src+prototype — واللقطات الحية 33..37 من الملفات الحقيقية
نفسها.** الشكل المعتمد كله مرسوم في
> `snapshots/extension-ui-preview.html` ومصوَّر في `shots/30-extension-popup.png` ·
> `31-extension-states.png` · `32-extension-wizard-options.png` (كلها 1680×1000).

### 15.0 مصادر الشكل (لا اختراع)
- توكنات حرفية من `02-DESIGN-TOKENS.md` — والكحلي `#0A1E41` **محظور** داخل الإضافة (§9).
- قوانين §3–§9 ثابتة كما هي: العرض 352، الحبوبة، القائمة الأصلية، اللوجو، الحركات، و«Connected بلا handshake حقيقي ممنوع».
- السلوك الصادق (نصوص الحالات الخمس، الحالات الفارغة، منطق الشارة، بطاقة كامل/جزئي، شفافية الحبوبة 0.5) مستعاد من مرجع v1 المعلَن — مع إعادة ترخيص كاملة إلى نموذج §0 الأقل صلاحية.

### 15.1 الأبعاد
العرض **352px** (قانون §3.1 و02 §2 — غير قابل للتفاوض). الارتفاع **520px** (كود v1 الحقيقي شحن
`height:500px`؛ سقف Chromium لنوافذ action popup هو 800×600) — الجسم `.ebody` يتمرر فوق ذلك.

### 15.2 تشريح المنبثقة (من الأعلى للأسفل)
1. **الرأس `.eh`:** حشو 13×14 · لوجو 24×24 (arrow-bob) · عنوان 13.5/800 «AFRAIM72 Connector» ·
   **شريحة الاقتران** (10px/700، خلفية `--accSoft`/حبر `--accInk`، نقطة 7×7) · المفتاح `.tgl` 38×22
   بـ`role="switch"` + `aria-checked` + tabindex.
2. **شريط الجسر `.estrip`** (الصدق أولًا — الحالات الخمس بنصوصها الحرفية، AR أولاً وزوج EN):

   | الحالة | الخلفية / النقطة | النص |
   |---|---|---|
   | متصل | `--accSoft` / أزرق `dot-pulse` | متصل · تم التحقق من جسر HMAC — :7272 / Connected · HMAC bridge verified |
   | تحقق | `--accSoft2` / أزرق `spin 0.8s` | جارٍ التحقق من الجسر… مصافحة HMAC / Verifying bridge… HMAC handshake — الأزرار معطلة |
   | تحذير | `--warnSoft` / برتقالي | تم العثور على جسر · تم رفض الرمز — أعد اقتران المتصفح / Bridge found · token rejected — re-pair |
   | مغلق | رمادي `#C3CBDC` | جسر · غير متصل / Bridge · not connected |
| غير مقترن — قبل أول اقتران (v2.10-R3: الصف الخامس المعلن) | `--accSoft` / زر CTA | كونكتور AFRAIM72 غير مقترن — ابدأ الاقتران للربط بالمدير + زر «اقتران Pair» — يبدأ معالج §15.6 |

   **سبب الرفض سطر mono LTR دائمًا:** `pairing-closed · bad-signature · origin-denied · no-bridge-on-7272..7290`
   — ولا «متصل» بلا إجابة حقيقية (نفس قانون §K4 داخل التطبيق).
3. **التبويبات `.etabs`** — 3، عربي أولاً: «الفيديو Video» · «روابط الصفحة Page links» · «التنزيلات Downloads».
4. **جسم التبويب (مقترن):** فيديو = عنوان 13.5/800 + «تنسيقات حقيقية من الصفحة» + **شريحة الالتقاط
   كامل/جزئي** (شريحة مقسمة r12: «كامل Full» حبر `--accInk` / «جزئي Part» حبر `--accDeep` + صف
   from—to بمدخلي وقت 76px mono + تلميح FFmpeg — يحقق §13-6) + بطاقات `.fmt` + الترجمة SRT + التقطيع
   + زرّان wide. روابط = فلتر + chips عدّاد (الكل/فيديو/ملفات/تورنت/أخرى) + `.linkrow` + «تحديد الكل (n)»
   + أساسي «إرسال المحدد (n)». تنزيلات = صفوف `.seg8` (اسم + نسبة · سرعة tabular-nums) + إيقاف-الكل/
   استئناف-الكل + «فتح AFRAIM72».
5. **قانون صدق تبويب التنزيلات:** التسمية «مباشر من محرك AFRAIM72 **بعد البناء** — الصفوف عينات كِت
   (معلَّمة `sample` chips)». في v2.10 وُسمت الصفوف الثابتة في p2/p3 والنموذج الحي نفسه (كانت تُعرض
   بلا وسم — إصلاح صدق مسجَّل في 7-DELTA §N).
6. **الحالات الفارغة الصادقة** (نصوص v1 حرفيًا): «لا توجد مقاطع فيديو تم اكتشافها على هذه الصفحة» ·
   «AFRAIM72 ليس قيد التشغيل — ابدأ التطبيق، يقوم Connector بالاقتران تلقائيًا وتصبح هذه القائمة مباشرة» ·
   «لا توجد تنزيلات نشطة».
7. **التذييل:** «إيقاف الكل / استئناف الكل» + «فتح AFRAIM72» + صف أيقونات ⚙ (الخيارات) و↻ (إعادة
   اقتران — يظهر عند عدم الاقتران فقط).
8. **التوست** أعلى-النهاية (RTL): «أُرسل إلى AFRAIM72 Sent to AFRAIM72» · «أُرسل إلى قائمة الانتظار —
   الموضع 2» · «تم نسخ الرابط — يتحقق منه AFRAIM72 بمجرد لصقه».

### 15.3 حالات المنبثقة (الطبقة التي كانت بلا شكل)
غير مقترن (CTA معالج الاقتران) · تحقق (أزرار معطلة حتى انتهاء المصافحة) · تحذير رمز (سبب mono + زر
«فتح صفحة المتجر» — §13-9 توقيع المتجر فقط) · فارغ صادق لكل تبويب · التقاط (شريحة الرأس →
«جارٍ الالتقاط… Capturing…» بـpill-pulse) · بدء تنزيل (توست + صف جديد أعلى القائمة بـfade-up).

### 15.4 شارة شريط الأدوات — جدول الحالات (يغلق فجوة §7)

| الحالة | نص الشارة | اللون | تلميح AR / EN |
|---|---|---|---|
| خامل — غير مقترن | — | رمادي `#97A1B8` | كونكتور AFRAIM72 — غير مقترن / AFRAIM72 Connector — unpaired |
| خامل — مقترن | — | الأيقونة العادية | كونكتور AFRAIM72 — متصل / connected |
| التقاط / نشط | عدد التنزيلات (سقف «99+») | أزرق `#1B70DB` | جارٍ الالتقاط — n تنزيلات نشطة / Capturing — n active downloads |
| خطأ (المضيف مفقود) | «!» | أحمر `#D64545` | الجسر غير متاح — انقر للإصلاح / Bridge unavailable — click to repair |
| موقوف مؤقتًا | «❚❚» | برتقالي `#D9820B` | كل التنزيلات متوقفة مؤقتًا / All downloads paused |
| الإيقاف الرئيسي | — | رمادي | الالتقاط متوقف / Capture is off |

### 15.5 قائمة السياق
القانون §5 ثابت حرفيًا: عنصر أعلى-مستوى **واحد** — «تنزيل باستخدام AFRAIM72 Download with
AFRAIM72» (hl-pulse، سياقات link/page/video/torrent). **معتمدة ومبنية بكلمة المالك «اعملهم» (2026-12-01)** — كانت «مقترحة لا تُبنى إلا بكلمة
مالك» لأن §5 يقول عنصرًا واحدًا؛ فجاءت الكلمة وبُنيت حرفيًا في `12-EXTENSION-MV3/chrome/background.js`
(ensureMenu): فرع «AFRAIM72 ▸» في سياق الصفحة فقط: «تنزيل جميع الروابط في الصفحة» (§13-7) ·
«التقاط هذا الرابط» · «نسخ رابط afraim72://» (§13-1) · ─ · «فتح AFRAIM72». العنصر الواحد
أعلى-المستوى (§5) بقي كما هو — القائمتان معًا، ولا ازدواج.
  ملاحظة تنفيذية (§R4): سياقات §5 الحرفية link/page/video/**torrent** — «torrent» ليست نوع
  سياق حقيقيًا في chrome.contextMenus؛ البناء يشحن البدائل الصادقة
  link/page/video/audio/frame (background.js ensureMenu).

### 15.6 معالج الاقتران — 3 شاشات (§13-8)
- **الشاشة 1 — داخل التطبيق** (مدخلها: Help ▸ «أضف AFRAIM72 إلى متصفحي» أو الإعدادات ▸ تكامل
  المتصفح ▸ «اقتران متصفح»): modal 660 r14 (dlg-pop) + **رمز اقتران 6 أرقام** 28px/800 mono +
  قائمة الفحص الحرفية: (1) المضيف مسجَّل (HKCU) — afraim72-host (2) إصدار الإضافة — Connector 2.5
  (3) المنفذ — 7272 (نطاق 7272..7290) (4) الرمز — token المتصفح (5) المصافحة — HMAC/nonce/origin —
  كل خطوة ✓/•/✗ والحالية step-pulse. **الفشل يسمّي الخطوة بالضبط — قانون §13-8.**
- **الشاشة 2 — داخل الإضافة** (تُفتح من CTA غير المقترن): «أدخل الرمز من التطبيق» + 6 خانات
  (46×54، r9، حلقة تركيز accSoft) + «اقتران Pair» (دوران أثناء المصافحة — لا نجاح بلا إجابة حقيقية)
  + «إعادة المحاولة لاحقًا».
- **الشاشة 3 — النجاح:** دائرة ✓ خضراء 48 على `--goodSoft` + «تم الاقتران — إعادة الاقتران تلقائيًا من
  الآن» (§13-2) + سطر الوكيل المقاس «تم التحقق من جسر Chrome خلال 0.4 ثانية — الرمز + nonce +
  الأصل OK» — إغلاق تلقائي للطرفين خلال ~2.5 ثانية.

### 15.7 صفحة خيارات الإكستنشن (`options_ui` — جديدة كلية، تُفتح من ⚙)
نفس هيكل صفحات الإعدادات داخل التطبيق (عنوان 13.5 + سطر فرعي 10.5 `--txt3`) — الأقسام:
1. **الاقتران:** بطاقة الحالة + «إعادة اقتران» + «نسخ رابط afraim72://» (احتياط §13-1) + «إزالة الاقتران».
2. **قواعد الالتقاط:** قائمة امتدادات قابلة للتعديل (.exe/.zip/.mp4/.iso/.torrent/magnet: + إضافة) ·
   حد أدنى للحجم · جدول مواقع per-site (نمط SitePermissionStore: مجال / التقاط عميق switch / إزالة) ·
   «بدء التنزيلات تلقائيًا» · «اعتماد تنزيلات المتصفح المكتملة» (§6) · «النوافذ الخاصة» خلف إذن اختياري (§13-4).
3. **المظهر:** متابعة النظام (افتراضي) / فاتح / داكن — توكن التطبيق فقط، لا لوحة جديدة.
4. **الإشعارات:** عند البدء / عند الاكتمال — محلية للمتصفح فقط.
5. **متقدم:** عرض منفذ الجسر + فحص (المنفذ يملكه التطبيق؛ الإضافة تمسح 7272..7290) · سلوك رابط
   afraim72:// (host أولًا ← afraim72:// احتياطًا ← المتصفح يكمل — النص الحرفي لضمان §13-1).

### 15.8 الحركات — أسماء حقيقية من كتالوج 03
07 dlg-pop (فتح المنبثقة/المعالج) · 05 fade-up (الصفوف/البطاقات) · 03 dot-pulse (نقطة الشريط) ·
06 seg-slide (قطاعات seg8) · 08 spin (التحقق) · 10 toast-in · 15 pill-pulse (شريحة الالتقاط +
الحبوبة) · 09 ctx-in (القائمة) · 17 hl-pulse (الصف المميز) · 02 arrow-bob (اللوجو) · 16 step-pulse
(خطوة المعالج) — كلها تحت `prefers-reduced-motion` (§10).

### 15.9 A11y + RTL
خصائص منطقية (الحبوبة `inset-inline-end:22px; bottom:56px`، التوست `inset-inline-end:14px`،
`padding-inline`، تسطير التبويب `border-block-end` يقلب مع `:dir(rtl)`) · عزل LTR على الروابط
والمنافذ والرموز والأحادي `.num` · `:focus-visible` حلقة `0 0 0 3px var(--accSoft)` · `.tgl` =
switch حقيقي · صفوف الالتقاط أزرار aria-label عربية · التوست/بدء التنزيل `aria-live="polite"` ·
كل الأرقام الحية tabular-nums · تباين AA (accInk على accSoft · warn/bad/good على softs).

### 15.10 الأذونات — انعكاس §0 حرفيًا
«الثابتة: `activeTab` + `storage` + `contextMenus` + `nativeMessaging` — لا شيء آخر افتراضيًا» ·
«وصول المضيف: `optional_host_permissions` فقط — لا يُمنح إذن مضيف عند التثبيت» ·
«`<all_urls>`: **مرفوض إلى الأبد** (F-044/AP-3)». خريطة سطح→إذن: المنبثقة + الشارة → action/activeTab ·
الخيارات + شريط الحالة → storage · القائمة → contextMenus · الاقتران → nativeMessaging · التقاط
عميق/جذور ظل → حقن لكل موقع مسموح فقط بعد موافقة optional_host_permissions. **لا tabs، لا
downloads، لا alarms، لا مضيفون ثابتون** — كود v1 يتقلص ليناسب هذا. والمراجعة least-privilege تبقى
نقطة قفل مستقلة في Phase 4 (§12 هنا و8-MASTER §12-Phase4).
**ملحقتا البناء A-1/A-2 (موثقتان في `12-EXTENSION-MV3/README-V2.md` §1):** `scripting` = بوابة
الـAPI لحقن `activeTab` فقط (بلاها يتعذر تبويب روابط الصفحة/§13-7 ضمن activeTab؛ لا تمنح وصولًا
بذاتها) · `optional_permissions: downloads + notifications` = صفر افتراضيًا، تُطلب من مفتاح
المستخدم وتُزال عند الإطفاء. لا `tabs` ولا `alarms` ولا `<all_urls>` ولا content script — حرفيًا.

### 15.11 المخرجات والمراجع (المنفَّذ فعليًا في v2.10)
- `snapshots/extension-ui-preview.html` — الشكل الكامل المرسوم (منبثقة مقترنة ×2 · حالات ×4 ·
  شارات ×6 · قائمة سياق · معالج ×3 · صفحة خيارات) بتوكنات 02 الحرفية وتوسيم عينات صادق.
- اللقطات: `shots/30-extension-popup.png` · `31-extension-states.png` ·
  `32-extension-wizard-options.png` (1680×1000 — تصوير ملف المعاينة، لا النموذج الحي).
- `7-EXTENSIONS-PACKAGE/` — مرجع v1 المستعاد (27 ملفًا + V2-NOTE) — مرجع قراءة فقط.
- **بطاقة Edge الثالثة بُنيت فعليًا** في `src/p3_panels.html` + النموذج الحي (`data-bridge="edge"`
  — نفس معالج التحقق الحقيقي) — تُغلق تعارض §1/§2/§12-10 مع الماركب؛ لقطة 12 المجمّدة تسبق
  البطاقة (استثناء معلَن في 0-START-HERE-V2).
- **بناء «اعملهم» (§15.11-ب):** `14-EXTENSION-2.6.0/` — البناء الحقيقي اليوم؛ و`12-EXTENSION-MV3/`
  نسخة أقدم برقم الإصدار نفسه محفوظة في `archive/` ولا تُبنى (manifest §0 +
  background MV3 بعميل الجسر الموقع وآلة الحالة والشارة §15.4 والقوائم §5+§15.5 وسلسلة §13-1
  + popup ‏352×520 بطبقة الحالات الخمس والمعالج شاشتا 2/3 + options §15.7 بخمسة أقسام حقيقية
  + README-V2 بالقانون والملحقات) — واللقطات الحية من الملفات الحقيقية نفسها:
  `33-pairwizard` (شاشة 1 داخل التطبيق — فحص منفذ حقيقي) · `34-extension-popup-real`
  (جسر مغلق — حالات صادقة) · `35-extension-popup-connected` (متصل **مُكتسب بمصافحة HMAC
  حقيقية** مقابل جسر اختبار يلتزم BRIDGE-API — الطابور فارغ صادقًا) · `36-extension-options`
  (فحص منفذ حقيقي) · `37-extension-pairing` (نجاح بعد رفض رمز خاطئ 403 حقيقي ثم الاقتران).
  **إفصاح عدّة التصوير:** chrome.* shim معلن (اختبار فقط، ليس داخل الحزمة) يمرر عبر بروتوكول
  السلك نفسه — والخام في VERIFY-LOG (الجولة 14).
- إصلاحات صدق مرفقة في الجولة نفسها: **Add URL يبدأ فارغًا في src** (مطابقة النموذج الحي وقانون
  «starts EMPTY» — والتعبئة في وضع اللقطات تبقى من demoPrefill في app.js) · وسم `sample` على صفوف
  تبويب «التنزيلات» في المنبثقتين · حاشية عينات المجدول · إلغاء ازدواج **Ctrl+M** من قائمة السياق
  (العقد: Ctrl+M = Add URL — 8-MASTER §5-أ-8).

### 15.12 بنود قبول تُضاف إلى قائمة §12 (15–17)
15. شريط الجسر داخل المنبثقة لا يعرض «متصل» إلا بعد إجابة حقيقية على المنفذ.
16. كل رقم في تبويب «التنزيلات» معلَّم `sample` حتى يعمل المحرك — ولا رقم مُلفَّق بلا وسم.
17. فرعية قائمة السياق كانت «لا تُبنى إلا بكلمة مالك صريحة» — **الكلمة جاءت («اعملهم»،
    2026-12-01) فبُنيت** في background.js ensureMenu حرفيًا بنصوص §15.5؛ والعنصر الواحد §5
    باقٍ فوقها — البند أُقفل CLOSED.

---

## 16. قدرات R10 — المنفذ الحي (v2.10-R10 — Connector 2.6.0)

> ما الذي أضافته جولة R10 للمستخدم — مبني فعليًا في `12-EXTENSION-MV3/chrome` (ملحق R10 في
> README-V2)، وعقد السلك المقابل في `7-EXTENSIONS-PACKAGE/BRIDGE-API.md` §R10.

- **«Wake hidden» — إيقاظ مخفي:** والجسر مغلق، زر «Wake hidden» في المنبثقة يبدّئ التطبيق
  **مخفيًا**: أولًا عبر المضيف الأصلي `afraim72_wake` بأمر `{"cmd":"wake"}`، وإن لم يوجد المضيف
  احتياطيًا تبويب `afraim72://wake` يفتح ويغلق نفسه (~4ث). الـdaemon يعمل بلا نافذة ويجيب على
  `/ping` بـ`"hidden":true` — والاقتران التلقائي يعمل كما هو بعد الإيقاظ.
- **«Exit AFRAIM72» — زر الخروج:** يظهر عند الاتصال؛ يرسل `POST /app/exit` موقَّعًا (HMAC)،
  فيوقف كل التنزيلات مهذّبًا (pause_all أولًا) ثم يخرج التطبيق. الشريط يعود «جسر · غير متصل»
  بصدق — لا حالة زائفة ولا تنزيل يُترك معلقًا.
- **شارات الفيديو (overlay):** شارة صغيرة **فوق كل فيديو ظاهر** في الصفحة — فوق حافته العليا
  بفجوة 6px و`position:fixed` بلا أي إزاحة للتخطيط. النقر **بيدي حقيقية فقط** (`isTrusted` —
  النقرات البرمجية تُرفض) يلتقط أفضل مصدر متاح (currentSrc ← src ← `<source>`، و`blob:`
  آخر الاحتمالات بصدق) ويظهر ✓ أخضر أو ✗ حمراء ~1.2ث.
- **بوابة التعطيل (capture-disabled):** إطفاء الالتقاط يصمت كل الأسطح دفعة واحدة: الالتقاط من
  الخلفية يرد `{ok:false,reason:"capture-disabled"}`، الشارات تخفي نفسها (بوابة `cfg.enabled`
  + `a72hide` لكل موقع)، والمنبثقة تعرض توستًا صادقًا — لا سطح واحد يواصل العمل بصمت.
