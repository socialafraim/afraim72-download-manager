# 03 — ANIMATIONS — The Complete Technical Catalog (21 Animations)

> Official file in **AFRAIM72-AI-Build-Kit** · complements `02-DESIGN-TOKENS.md` §3 · every value copied verbatim from the approved source. Selector+line anchors re-measured on disk at v2.10-R4 — re-grep the selector names after any src/prototype edit (v2.7 stamp superseded) against the current files in v2.7 (§K3 — they had drifted since the v1 capture).
> Reference precedence on any conflict (the v2 chain, 0-START-HERE-V2): STAGE 10 + 7-V2-DELTA-SHEET → `prototype/AFRAIM72-UI.html` (markup) → `src/` (behavior) → `shots/` → documentation.
> Per-animation images (static preview + live GIF): `assets/animations/NN-name.png` and `.gif` — the program captures (38 files): `shots/`.

## 0) Motion System — Mandatory Rules

1. **The unified curve:** `cubic-bezier(.22,.75,.25,1)` = `--ease` — for everything except spins and endless cycles (`linear`) and the caret blink (`steps(1)`).
2. **The three timings only:** `--t1: 160ms` (hover / instant interaction) · `--t2: 260ms` (state / tab switches) · `--t3: 420ms` (dialog appearances) — non-catalog durations are the documented exceptions in §1 (win-in/bar-in 500ms · ctx-in 180/160 · toast-in 500/350 · fade-up 0.3–0.4s · spin 0.8s · blink 1s steps(1) · long floats 4.5–5s).
3. **Animatable properties:** transform / opacity / box-shadow / background-position only (documented exception: `eq` and `pdline` on height/width with a transition).
4. **prefers-reduced-motion:** decorative animations (floats / blinks / pulses) are disabled; short state transitions remain.
5. **Live numbers:** `font-variant-numeric: tabular-nums` on every value that updates live — no exceptions.
6. **Colors:** all halos and pulses use `rgba(27,112,219,…)` exclusively — no new colors allowed.

## 1) Quick Map

| # | Name in code | Kind | Duration | Screen / location |
|---|---|---|---|---|
| 01 | `win-in` | CSS — entrance (one-shot) | 500ms · one-shot | The window — all screens |
| 02 | `arrow-bob` | CSS — loop | 2.6s · loop | Title bar |
| 03 | `dot-pulse` | CSS — loop | 2.2s · loop | Title bar + menus |
| 04 | `bar-in` | CSS — entrance (one-shot) | 500ms · one-shot | Dashboard |
| 05 | `fade-up` | CSS — staggered entrance | 0.3–0.4s + stagger | Dashboard + dialogs |
| 06 | `seg-slide` | CSS — loop | 1.6s · loop | Progress + seg8 |
| 07 | `dlg-pop` | CSS — entrance (one-shot) | 420ms · one-shot | All dialogs |
| 08 | `spin` | CSS — loop | 0.8s · loop | Add URL |
| 09 | `ctx-in` | CSS — entrance (one-shot) | 160–180ms · one-shot | Right-click |
| 10 | `toast-in` | CSS — entrance (one-shot) | 350–500ms · one-shot | Video + toast |
| 11 | `blink` | CSS — loop | 1s · loop | CLI |
| 12 | `tile-float` | CSS — loop | 4.5s · loop | Add URL |
| 13 | `twinkle` | CSS — loop | 3s · loop | Video scene |
| 14 | `card-float` | CSS — loop | 5s · loop | Video scene |
| 15 | `pill-pulse` | CSS — loop | 2.2s · loop | Browser |
| 16 | `step-pulse` | CSS — loop | 1.8s · loop | Video info |
| 17 | `hl-pulse` | CSS — loop | 2.2s · loop | browserctx |
| 18 | `eq-live` | JS + CSS transition | live · 0.8s tick | Dashboard |
| 19 | `ring-live` | JS + CSS transition | live · 0.8s tick | Active/Progress |
| 20 | `pdline-live` | JS + CSS transition | live · 0.8s tick | Progress |
| 21 | `minimon-graph` | JS Canvas | live · 0.8s tick | Mini Monitor |

## 2) Literal Detail — Animation by Animation

### 01 · `win-in` — Main window entrance

- **What it does:** Main window entrance (CSS — entrance (one-shot)) — duration: 500ms · one-shot.
- **Where it appears:** Every window screen — runs on app load and when the prototype opens. The animated element is the #app window frame itself.
- **Definition in code (literal line):** prototype/AFRAIM72-UI.html: keyframes line 112 · usage line 110 (#app) — source src/styles-core.css lines 104 & 102
- **Element dimensions:** Window 1500×942 · corners 18px · hairline border #E5E9F2 · double window shadow
- **Full parameters:** 500ms · one-shot (both) · curve cubic-bezier(.22,.75,.25,1) · from opacity 0 + 14px lift + 0.985 scale
- **Literal code:**

```css
#app{animation:win-in .5s var(--ease) both}
@keyframes win-in{from{opacity:0;transform:translateY(14px) scale(.985)}
  to{opacity:1;transform:none}}
```

- **Images:** `assets/animations/01-win-in.png` (static preview) · `assets/animations/01-win-in.gif` (live, natural speed)

### 02 · `arrow-bob` — Logo arrow bob

- **What it does:** Logo arrow bob (CSS — loop) — duration: 2.6s · loop.
- **Where it appears:** Title bar — the 26×26 logo mark next to the hamburger button (also the About logo and the extension popup). The light-blue arrow inside the A.
- **Definition in code (literal line):** prototype: keyframes line 139 · usage line 138 (.brand .mark .arrow) — styles-core.css line 130
- **Element dimensions:** Mark 26×26 (blue drop-shadow) — download arrow gradient #B7E0FC to #4E96EE
- **Full parameters:** 2.6s · infinite loop · --ease curve · 1.6px up/down
- **Literal code:**

```css
.brand .mark .arrow{animation:arrow-bob 2.6s var(--ease) infinite}
@keyframes arrow-bob{0%,100%{transform:translateY(0)}
  50%{transform:translateY(1.6px)}}
```

- **Images:** `assets/animations/02-arrow-bob.png` (static preview) · `assets/animations/02-arrow-bob.gif` (live, natural speed)

### 03 · `dot-pulse` — Bridge connected dot pulse

- **What it does:** Bridge connected dot pulse (CSS — loop) — duration: 2.2s · loop.
- **Where it appears:** Title bar right — the Bridge connected chip (7×7 dot before the text). The same dot (6×6) inside the Downloading badge in list rows, and in the Info column of the connections table in the Progress dialog.
- **Definition in code (literal line):** prototype: keyframes line 148 · usage lines 147 (.bridge .dot), 353 (.dot.pulse), 645 (.ct-row .inf .mini) — styles-core.css line 139
- **Element dimensions:** Round 7×7 dot in --acc (#1B70DB) — the pulse is a box-shadow halo expanding 4px
- **Full parameters:** 2.2s (small dot 2s) · loop · ease-in-out · shadow from 0 0 0 0 to 0 0 0 4px fading out
- **Literal code:**

```css
.bridge .dot{width:7px;height:7px;border-radius:50%;background:var(--acc);
  animation:dot-pulse 2.2s ease-in-out infinite}
@keyframes dot-pulse{0%,100%{box-shadow:0 0 0 0 rgba(27,112,219,.35)}
  50%{box-shadow:0 0 0 4px rgba(27,112,219,0)}}
```

- **Images:** `assets/animations/03-dot-pulse.png` (static preview) · `assets/animations/03-dot-pulse.gif` (live, natural speed)

### 04 · `bar-in` — Floating bottom bar entrance

- **What it does:** Floating bottom bar entrance (CSS — entrance (one-shot)) — duration: 500ms · one-shot.
- **Where it appears:** Bottom center of the window, 18px up — the navy capsule: Pause all · Resume all · Scheduler · + Add URL.
- **Definition in code (literal line):** prototype: keyframes line 275 · usage line 274 (.bottombar) — styles-core.css line 266
- **Element dimensions:** Capsule radius 14 · 150° gradient from #0D2549 to #071631 · shadow --shadow-navy
- **Full parameters:** 500ms · one-shot (both) · from opacity 0 + 10px lift (with the -50% horizontal offset)
- **Literal code:**

```css
.bottombar{position:absolute;left:50%;bottom:18px;transform:translateX(-50%);
  background:linear-gradient(150deg,#0D2549,var(--navy) 60%,var(--navy2));
  border-radius:14px;padding:8px;box-shadow:var(--shadow-navy);animation:bar-in .5s var(--ease) both}
@keyframes bar-in{from{opacity:0;transform:translate(-50%,10px)}
  to{opacity:1;transform:translate(-50%,0)}}
```

- **Images:** `assets/animations/04-bar-in.png` (static preview) · `assets/animations/04-bar-in.gif` (live, natural speed)

### 05 · `fade-up` — Staggered rows and pages reveal

- **What it does:** Staggered rows and pages reveal (CSS — staggered entrance) — duration: 0.3–0.4s + stagger.
- **Where it appears:** QUEUE & RECENT rows on the dashboard (40ms stagger, capped at 260ms) and Active now cards (60ms stagger), Progress dialog tabs (0.3s), Scheduler and Settings pages (260ms), empty state (0.4s).
- **Definition in code (literal line):** prototype: keyframes line 291 · usage 250 (.qrow) · 284 (.empty) · 454 (.dtab) · 640 (.ct-row) · 703 (.spage) · 728 (.setpage) · 970 (.ta-stage) · 995 (.tf-row) — styles-screens.css lines 20 & 45 (+ per-page rows; v2.7: the old styles-core.css:257 pointer had drifted)
- **Element dimensions:** List row: grid 36/1fr/76/108/88 · row height ~44px
- **Full parameters:** 300–400ms · one-shot · from opacity 0 + 8px lift · stagger via animation-delay
- **Literal code:**

```css
.qrow{animation:fade-up .4s var(--ease) both}
/* stagger */ style="animation-delay:${Math.min(ix*40,260)}ms"
@keyframes fade-up{from{opacity:0;transform:translateY(8px)}
  to{opacity:1;transform:none}}
```

- **Images:** `assets/animations/05-fade-up.png` (static preview) · `assets/animations/05-fade-up.gif` (live, natural speed)

### 06 · `seg-slide` — Active segment stripes slide — the signature component

- **What it does:** Active segment stripes slide — the signature component (CSS — loop) — duration: 1.6s · loop.
- **Where it appears:** The Start positions & download progress by connections strip in the Progress dialog (21-seg), the seg8 bars in Active now cards, Mini Monitor, the extension popup and the torrent file-selection tree, plus the linear pbar.
- **Definition in code (literal line):** prototype: keyframes line 374 · usage 373 (.seg8) · 472 (.pbar) · 635 (.startbar) — styles-ui.css line 59 (+ the .pbar/.startbar rules on the same family)
- **Element dimensions:** startbar: height 16px · segments radius 4 · gap 3 | seg8: height 8px · gap 4 · 45° stripes 5–6px wide
- **Full parameters:** 1.6s · loop · linear · background-position 0 to 28px (exactly one pattern cycle, so it loops seamlessly)
- **Literal code:**

```css
.startbar i.act{background:repeating-linear-gradient(45deg,#4E96EE 0 6px,#A9CBF4 6px 12px);
  background-size:200% 100%;animation:seg-slide 1.6s linear infinite}
@keyframes seg-slide{from{background-position:0 0}to{background-position:28px 0}}
```

- **Images:** `assets/animations/06-seg-slide.png` (static preview) · `assets/animations/06-seg-slide.gif` (live, natural speed)

### 07 · `dlg-pop` — Dialog pop

- **What it does:** Dialog pop (CSS — entrance (one-shot)) — duration: 420ms · one-shot.
- **Where it appears:** All dialogs: Add URL (780px), Torrent (660px), Progress (640px), Scheduler (1000×648), Settings (1100×706), Not-enough-space, File-changed, About, CLI — plus the floating Mini Monitor window.
- **Definition in code (literal line):** prototype: keyframes line 381 · usage line 379 (.dialog) and line 896 (#minimon.on) — styles-ui.css line 66
- **Element dimensions:** Dialog: white · radius 16 · shadow --shadow-pop · over a dark overlay
- **Full parameters:** 420ms (the --t3 variable) · one-shot (both) · from opacity 0 + 12px lift + 0.98 scale
- **Literal code:**

```css
.dialog{animation:dlg-pop var(--t3) var(--ease) both}
@keyframes dlg-pop{from{opacity:0;transform:translateY(12px) scale(.98)}
  to{opacity:1;transform:none}}
```

- **Images:** `assets/animations/07-dlg-pop.png` (static preview) · `assets/animations/07-dlg-pop.gif` (live, natural speed)

### 08 · `spin` — Probe spinner

- **What it does:** Probe spinner (CSS — loop) — duration: 0.8s · loop.
- **Where it appears:** Add URL dialog — the probe chip: it spins while scanning the server (HEAD probe) before turning into a check with Accept-Ranges and ETag.
- **Definition in code (literal line):** prototype: keyframes line 431 · usage line 426 (.probe .scan) · line 544 (.spin) · line 3435 (JS injection — the magnet-check spinner) — styles-ui.css lines 111 & 229
- **Element dimensions:** 14×14 circle · 2px border in --accSoft2 with a top arc in --acc
- **Full parameters:** 0.8s · loop · linear · full 360° rotation
- **Literal code:**

```css
.probe .scan{width:14px;height:14px;border:2px solid var(--accSoft2);
  border-top-color:var(--acc);border-radius:50%;animation:spin .8s linear infinite}
@keyframes spin{to{transform:rotate(360deg)}}
```

- **Images:** `assets/animations/08-spin.png` (static preview) · `assets/animations/08-spin.gif` (live, natural speed)

### 09 · `ctx-in` — Context menu entrance

- **What it does:** Context menu entrance (CSS — entrance (one-shot)) — duration: 160–180ms · one-shot.
- **Where it appears:** The item menu #ctxmenu (252px · r13) in the main window — and the native Chrome menu .cctx (292px · r10) in the browserctx scene.
- **Definition in code (literal line):** prototype: keyframes line 487 · usage line 485 (#ctxmenu) and line 944 (.cctx) — styles-ui.css line 172
- **Element dimensions:** White menu · double shadow 0 20px 50px · padding 7px · rows ~30px tall
- **Full parameters:** 180ms (Chrome 160ms) · one-shot · from opacity 0 + 0.97 scale + -3px lift
- **Literal code:**

```css
#ctxmenu{width:252px;background:#fff;border-radius:13px;animation:ctx-in .18s var(--ease) both}
.cctx{width:292px;animation:ctx-in .16s var(--ease) both}
@keyframes ctx-in{from{opacity:0;transform:scale(.97) translateY(-3px)}
  to{opacity:1;transform:none}}
```

- **Images:** `assets/animations/09-ctx-in.png` (static preview) · `assets/animations/09-ctx-in.gif` (live, natural speed)

### 10 · `toast-in` — Toast entrance

- **What it does:** Toast entrance (CSS — entrance (one-shot)) — duration: 350–500ms · one-shot.
- **Where it appears:** Video scene — the Sent to AFRAIM72 · 8 parts · resumable card at the player's top-right (top/right 14). The general #toasts stack at the bottom of the window (max width 420px).
- **Definition in code (literal line):** prototype: keyframes line 509 · usage line 504 (.toast) and line 806 (.sent-toast) — styles-ui.css line 194
- **Element dimensions:** White card radius 11 · 22px logo + two lines · shadow 0 12px 30px
- **Full parameters:** 500ms for the sent-toast (general toast 350ms) · one-shot · from opacity 0 + 10px lift + 0.97 scale
- **Literal code:**

```css
.sent-toast{position:absolute;top:14px;right:14px;animation:toast-in .5s var(--ease) both}
.toast{max-width:420px;animation:toast-in .35s var(--ease) both}
@keyframes toast-in{from{opacity:0;transform:translateY(10px) scale(.97)}
  to{opacity:1;transform:none}}
```

- **Images:** `assets/animations/10-toast-in.png` (static preview) · `assets/animations/10-toast-in.gif` (live, natural speed)

### 11 · `blink` — Terminal caret blink

- **What it does:** Terminal caret blink (CSS — loop) — duration: 1s · loop.
- **Where it appears:** Headless CLI dialog — at the end of the command line inside the dark terminal, after the Afraim72.exe --headless command.
- **Definition in code (literal line):** prototype: keyframes line 615 · usage line 614 (.term .cursor) — styles-ui.css line 300
- **Element dimensions:** 8×15 rectangle in #6FB4F5 · aligned to the text baseline
- **Full parameters:** 1s · loop · steps(1) — hard cut (on/off with no fade) at the midpoint
- **Literal code:**

```css
.term .cursor{width:8px;height:15px;background:#6FB4F5;
  vertical-align:text-bottom;animation:blink 1s steps(1) infinite}
@keyframes blink{50%{opacity:0}}
```

- **Images:** `assets/animations/11-blink.png` (static preview) · `assets/animations/11-blink.gif` (live, natural speed)

### 12 · `tile-float` — MP4 file tile float

- **What it does:** MP4 file tile float (CSS — loop) — duration: 4.5s · loop.
- **Where it appears:** Add URL dialog — the fi-file sidebar: the floating blue MP4 tile (next to the URL and save fields).
- **Definition in code (literal line):** prototype: keyframes line 658 · usage line 656 (.filetile) — styles-ui.css line 343
- **Element dimensions:** 92×92 · radius 20 · 150° gradient from #4D9BF0 to --accDeep · blue shadow 0 10px 26px
- **Full parameters:** 4.5s · loop · ease-in-out · 4px rise then return
- **Literal code:**

```css
.filetile{width:92px;height:92px;border-radius:20px;
  background:linear-gradient(150deg,#4D9BF0,var(--accDeep));
  animation:tile-float 4.5s ease-in-out infinite}
@keyframes tile-float{0%,100%{transform:translateY(0)}50%{transform:translateY(-4px)}}
```

- **Images:** `assets/animations/12-tile-float.png` (static preview) · `assets/animations/12-tile-float.gif` (live, natural speed)

### 13 · `twinkle` — Video scene stars twinkle

- **What it does:** Video scene stars twinkle (CSS — loop) — duration: 3s · loop.
- **Where it appears:** Video scene — the player's dark sky: 12 stars (positions as % values in code) above the mountains, around the floating quality card.
- **Definition in code (literal line):** prototype: keyframes line 798 · usage line 796 (.stars i) — styles-screens.css line 115
- **Element dimensions:** 2×2 dots in #CBEBFF · base opacity 0.7
- **Full parameters:** 3s · loop · ease-in-out · opacity oscillation 0.25 to 0.95
- **Literal code:**

```css
.stars i{position:absolute;width:2px;height:2px;border-radius:50%;background:#CBEBFF;
  opacity:.7;animation:twinkle 3s ease-in-out infinite}
@keyframes twinkle{0%,100%{opacity:.25}50%{opacity:.95}}
```

- **Images:** `assets/animations/13-twinkle.png` (static preview) · `assets/animations/13-twinkle.gif` (live, natural speed)

### 14 · `card-float` — White quality card float

- **What it does:** White quality card float (CSS — loop) — duration: 5s · loop.
- **Where it appears:** Video scene — the 342px white card (Video/Audio/Subtitles/Clip tabs + quality chips) centered at 50%/44% over the player.
- **Definition in code (literal line):** prototype: keyframes line 811 · usage line 810 (.streamcard) — styles-screens.css line 128
- **Element dimensions:** 342px card · radius 16 · shadow 0 24px 60px (floats over a dark background)
- **Full parameters:** 5s · loop · ease-in-out · translate from -50%,-50% to -53.5% (about 6px rise)
- **Literal code:**

```css
.streamcard{position:absolute;left:50%;top:44%;transform:translate(-50%,-50%);
  width:342px;animation:card-float 5s ease-in-out infinite}
@keyframes card-float{0%,100%{transform:translate(-50%,-50%)}
  50%{transform:translate(-50%,-53.5%)}}
```

- **Images:** `assets/animations/14-card-float.png` (static preview) · `assets/animations/14-card-float.gif` (live, natural speed)

### 15 · `pill-pulse` — Floating video pill ring pulse

- **What it does:** Floating video pill ring pulse (CSS — loop) — duration: 2.2s · loop.
- **Where it appears:** Browser scene — the floating pill #fpill (blue gradient capsule, player bottom-right right 22 / bottom 56) via its white ::before ring. Also used by the green site-btn badge (at 2.4s).
- **Definition in code (literal line):** prototype: keyframes line 889 · usage lines 888 (.pill::before) and 938 (.site-btn::after) — styles-screens.css line 205
- **Element dimensions:** 1.5px translucent white ring around the capsule · expands to 118%
- **Full parameters:** 2.2s · loop · from scale 1 at opacity 0.8 to scale 1.18 fully faded at 70%
- **Literal code:**

```css
.bwin .player .pill::before{content:"";position:absolute;inset:0;border-radius:999px;
  border:1.5px solid rgba(255,255,255,.55);animation:pill-pulse 2.2s var(--ease) infinite}
@keyframes pill-pulse{0%{opacity:.8;transform:scale(1)}
  70%,100%{opacity:0;transform:scale(1.18)}}
```

- **Images:** `assets/animations/15-pill-pulse.png` (static preview) · `assets/animations/15-pill-pulse.gif` (live, natural speed)

### 16 · `step-pulse` — Retry ladder current step pulse

- **What it does:** Retry ladder current step pulse (CSS — loop) — duration: 1.8s · loop.
- **Where it appears:** Video info dialog — the smart retry ladder row: anonymous, then tv_embedded, then android_vr, then cookies; the current .cur chip pulses to draw attention (the winner travels with the download).
- **Definition in code (literal line):** prototype: keyframes line 911 · usage line 910 (.lstep.cur) — styles-screens.css line 228
- **Element dimensions:** Prominent chip in --accSoft with --acc border and --accInk text
- **Full parameters:** 1.8s · loop · box-shadow halo 0 to 5px fading rgba(27,112,219,.3)
- **Literal code:**

```css
.lstep.cur{border-color:var(--acc);color:var(--accInk);background:var(--accSoft);
  animation:step-pulse 1.8s var(--ease) infinite}
@keyframes step-pulse{0%,100%{box-shadow:0 0 0 0 rgba(27,112,219,.3)}
  50%{box-shadow:0 0 0 5px rgba(27,112,219,0)}}
```

- **Images:** `assets/animations/16-step-pulse.png` (static preview) · `assets/animations/16-step-pulse.gif` (live, natural speed)

### 17 · `hl-pulse` — Download with AFRAIM72 highlight pulse

- **What it does:** Download with AFRAIM72 highlight pulse (CSS — loop) — duration: 2.2s · loop.
- **Where it appears:** Chrome browserctx scene — the browser's native right-click menu: the highlighted .a72.hl item (our option among Chrome's) below the green download button.
- **Definition in code (literal line):** prototype: keyframes line 951 · usage line 949 (.cctx-i.a72.hl) — styles-screens.css line 268
- **Element dimensions:** 292px menu row · --accSoft background and --accInk text · 700 weight
- **Full parameters:** 2.2s · loop · box-shadow halo 0 to 5px (fade peak at 55%)
- **Literal code:**

```css
.cctx-i.a72.hl{background:var(--accSoft);color:var(--accInk);font-weight:700;
  animation:hl-pulse 2.2s var(--ease) infinite}
@keyframes hl-pulse{0%,100%{box-shadow:0 0 0 0 rgba(27,112,219,.28)}
  55%{box-shadow:0 0 0 5px rgba(27,112,219,0)}}
```

- **Images:** `assets/animations/17-hl-pulse.png` (static preview) · `assets/animations/17-hl-pulse.gif` (live, natural speed)

### 18 · `eq-live` — Live equalizer columns — LIVE SPEED card

- **What it does:** Live equalizer columns — LIVE SPEED card (JS + CSS transition) — duration: live · 0.8s tick.
- **Where it appears:** Dashboard — the navy LIVE SPEED card (hero of the first row): 26 columns breathing with the displayed live speed (18.2 MB/s).
- **Definition in code (literal line):** prototype: line 184 (.eq i — height transition) — src/styles-core.css line 176 · src/app.js: line 198 (eqBars), line 248 (setting heights), line 1281 (800ms tick)
- **Element dimensions:** 26 columns · gap 5 · radius 99 · heights 12–98% inside a min-height 52 area · colors #4FA3E8 / #2E7FD0 / #63B4EF alternating
- **Full parameters:** 800ms tick sets a random height based on speed · CSS height transition 0.5s with --ease
- **Literal code:**

```css
.eq i{flex:1;border-radius:99px;background:#4FA3E8;height:30%;transition:height .5s var(--ease)}
/* app.js — every tick */
eqBars.forEach(b=>{ const h = 12 + Math.random()*Math.min(1,disp/60)*86;
  b.style.height = h+"%"; });
```

- **Images:** `assets/animations/18-eq-live.png` (static preview) · `assets/animations/18-eq-live.gif` (live, natural speed)

### 19 · `ring-live` — Live circular progress rings

- **What it does:** Live circular progress rings (JS + CSS transition) — duration: live · 0.8s tick.
- **Where it appears:** Active now cards (64px ring), the DISK & LIMITS card (62px for disk state), and the big 138px Progress dialog ring (r59 · stroke 11 · gradient #4E96EE to #1259BE).
- **Definition in code (literal line):** prototype: line 238 (.ring .val — stroke-dashoffset transition) — src/styles-core.css line 230 · src/app.js: line 17 (RING_C — card rings) and line 18 (PD_C — big Progress ring)
- **Element dimensions:** Small: r=26 · stroke 7 — Large: r=59 · stroke 11 · round line caps
- **Full parameters:** stroke-dashoffset updated every 800ms · 0.6s transition with --ease · inline percentage 12.5px/800
- **Literal code:**

```css
.ring .val{stroke:var(--acc);stroke-linecap:round;transition:stroke-dashoffset .6s var(--ease)}
/* app.js */ const RING_C = 2*Math.PI*26, PD_C = 2*Math.PI*59;
ring.style.strokeDashoffset = (PD_C*(1-pct1)).toFixed(1);
```

- **Images:** `assets/animations/19-ring-live.png` (static preview) · `assets/animations/19-ring-live.gif` (live, natural speed)

### 20 · `pdline-live` — Progress dialog global linear bar

- **What it does:** Progress dialog global linear bar (JS + CSS transition) — duration: live · 0.8s tick.
- **Where it appears:** Progress dialog — directly under the 2×3 stats grid: a thin bar showing the whole-file percentage with white dividers splitting it into 8 parts (12.5%).
- **Definition in code (literal line):** prototype: line 630 (.pdline) — src/styles-ui.css line 315 · src/app.js: width update inside the tick (line 253) — width transition 0.5s
- **Element dimensions:** Height 16px · radius 99 · fill gradient horizontally --acc2 to --acc · top sheen ::after
- **Full parameters:** width % updated every 800ms · width transition 0.5s · white dividers at 0.55 opacity via ::after
- **Literal code:**

```css
.pdline{height:16px;border-radius:99px;background:var(--track);overflow:hidden}
.pdline i{width:0;background:linear-gradient(90deg,var(--acc2),var(--acc));transition:width .5s var(--ease)}
/* app.js */ lb.style.width = (pct1*100).toFixed(1)+"%";
```

- **Images:** `assets/animations/20-pdline-live.png` (static preview) · `assets/animations/20-pdline-live.gif` (live, natural speed)

### 21 · `minimon-graph` — Mini Monitor live speed graph

- **What it does:** Mini Monitor live speed graph (JS Canvas) — duration: live · 0.8s tick.
- **Where it appears:** The draggable floating Mini Monitor (284px) — a canvas draws the last 60 seconds of total speed (same data source as the Progress dialog graph).
- **Definition in code (literal line):** src/app.js: line 168 (drawGraph function) · line 245 (hist + draw) · line 1280 (data seed) · line 1281 (tick)
- **Element dimensions:** 496×88 canvas (displayed at half scale) · 4 horizontal grid lines · blue gradient fill
- **Full parameters:** Redraw every 800ms · line #1B70DB with 44/00 fill · dynamic vertical scale (max × 1.15)
- **Literal code:**

```css
/* app.js */ hist.push(total); if(hist.length>HIST_MAX) hist.shift();
drawGraph($("#miniGraph"), hist.slice(-60), "#1B70DB");
const grad = ctx.createLinearGradient(0,0,0,H);
grad.addColorStop(0, color+"44"); grad.addColorStop(1, color+"00");
```

- **Images:** `assets/animations/21-minimon-graph.png` (static preview) · `assets/animations/21-minimon-graph.gif` (live, natural speed)

## 3) Transitions — Not Keyframes, But Mandatory

- Every button / row / chip switches its background in `160ms` with the `--ease` curve.
- Input fields: a `0 0 0 3px` focus halo in `--accSoft` + blue border over the same duration.
- Click-exporting buttons (`qbtn` / `apause`): shrink slightly on press.
- The floating `fpill`: shows an icon only and extends its `1080p · MP4 · 128 MB` label via max-width+opacity in `420ms`.
- List rows: hover `#F4F7FC` · selected `--accSoft` with a 3px blue left border.

### v2.7 catalog notes (§K3)
- `bridge-pulse` (1s ∞ on `.bridge.verifying .dot`) — the 22nd loop: a state variant of dot-pulse used while the bridge handshake is in flight (prototype CSS; not a separate catalog card).
- Documented micro-variants: `#dlmin` toast-in at 260ms · fade-up micro-variants .28s/.32s · the picker summary `.ta-sum .seg8` stripes at 9px (scale variant of the 8px law).
- Image-audit observation (v2.7): `assets/animations/08-spin.png` exports the post-probe frame — the spinner arc is visible in the GIF twin, not in the static PNG.

## 4) Full Program Gallery

The approved captures — 38 png files / 30 data-shot surfaces, all 1680×1000 (the §K2 exceptions closed in v2.8 §L; the four real-build captures 34..37 shot from the actual MV3 files) — live in `shots/` (01-dashboard … 37-extension-pairing) — they are the final visual reference: any screen you build must match its capture pixel by pixel. The screen corresponding to each animation is listed on its card above.
