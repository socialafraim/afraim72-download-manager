# AFRAIM72 — Official Design Tokens Sheet (measured from the actual code `src/styles-core.css`)

> These are the official numbers the AI **has no right to change**. On any conflict between a description and the code → the code wins.

---

## 1) Official CSS Variables — Copy Them As They Are

```css
:root{
  --bg:#EDEFF7;             /* app background */
  --bg-deep:#E4E7F0;        /* stage background behind the window */
  --card:#FFFFFF;           /* cards */
  --navy:#0A1E41;           /* navy surfaces: hero + bottom bar + setup sidebar + dark/scene contexts + micro-accents (§1 rule) */
  --navy2:#071631;          /* end of the navy gradient */
  --line:#E5E9F2;           /* hairlines */
  --line2:#D7DDEA;          /* stronger lines */
  --txt:#17233B;            /* primary ink */
  --txt2:#5C6A84;           /* secondary */
  --txt3:#97A1B8;           /* muted */
  --acc:#1B70DB;            /* the royal blue — buttons, rings, bars */
  --accDeep:#1259BE;
  --acc2:#4E96EE;           /* lighter blue for text/icons */
  --accInk:#0B3E8F;         /* text over light fills */
  --accSoft:#E9F1FE;        /* light blue fill (selection/highlight) */
  --accSoft2:#DBE9FC;
  --good:#189A54; --goodSoft:#E3F5EB;
  --bad:#D64545;  --badSoft:#FCEBEB;
  --warn:#D9820B; --warnSoft:#FBF0DE;
  --track:#E8EBF4;          /* progress bar background */
  --r-sm:9px; --r-md:12px; --r-lg:16px; --r-xl:20px; --r-win:18px;
  --shadow-win:0 40px 110px rgba(15,30,65,.30), 0 14px 40px rgba(15,30,65,.16);
  --shadow-card:0 1px 2px rgba(23,35,64,.05), 0 8px 24px rgba(23,35,64,.06);
  --shadow-pop:0 24px 60px rgba(15,30,65,.22), 0 4px 14px rgba(15,30,65,.10);
  --shadow-navy:0 16px 36px rgba(10,30,65,.28);
  --ease:cubic-bezier(.22,.75,.25,1);
  --t1:160ms; --t2:260ms; --t3:420ms;
  --font:"Segoe UI Variable Text","Segoe UI",Selawik,"Noto Sans","Noto Sans SC",system-ui,-apple-system,"Helvetica Neue",Arial,sans-serif;
  --mono:"Cascadia Mono","Consolas","JetBrains Mono","Noto Sans Mono",monospace;
}
```

**Golden color rule:** one royal blue + neutrals + 3 status colors only. Navy `#0A1E41` is forbidden anywhere except: the LIVE SPEED card, the floating bottom bar, the Setup sidebar, and the dark themes — plus the dark scene contexts (CLI terminal, video player sky, Navy·dark theme chip) and small navy micro-accents (menu button, active chips, #dlmin tag), per the prototype census declared in 7-DELTA §K5.

## 2) System Measurements (px)

| Element | Value |
|---|---|
| App window (design) | 1500×942 · radius 18 (`--r-win`) · border `--line` · shadow `--shadow-win` |
| Title bar | height **54** · logo mark **26×26** (shadow `drop-shadow(0 2px 6px rgba(27,112,219,.30))`) · app name 14.5/800 |
| Nav pills in the bar | tabs centered in the bar · active = white capsule + shadow · inactive `--txt2` |
| Bridge connected chip | background `--accSoft` · pulsing dot (`dot-pulse` 2.2s — the small-dot variant runs 2s) |
| Window body padding | **20** · background `--bg` |
| Floating bottom bar | navy capsule (150° gradient `#0D2549→#0A1E41→#071631`) · centered · **18px** from the bottom · shadow `--shadow-navy` · entrance `bar-in` |
| Hero row (Dashboard) | grid **1.35 / 1.02 / 0.82** · gap **14** · min-height **178** |
| LIVE SPEED value | 38px / 800 + 26 animated eq columns |
| Disk ring | 62px · 62% |
| Active now card | badge 42 + pause circle 30 + progress ring **64** + speed 17px/800 |
| Download list rows | grid **36 / 1fr / 76 / 108 / 88** |
| Progress ring (Progress dialog) | **138px** · stroke **11** · gradient `#4E96EE→#1259BE` · round caps |
| Signature segmented bar `.seg8` | height **8** · gap **4** · caps 99 · completed `--acc` · **active segment: animated 45° stripes** `repeating-linear-gradient(45deg,#4E96EE 0 5px,#A9CBF4 5px 10px)` + `seg-slide 1.6s linear infinite` |
| Micro labels `.micro` | 10.5px · letter-spacing **.14em** · UPPERCASE · 700 · `--txt3` |
| Input fields | padding 8×11 · font 12.5 · radius 9 · focus: border `--acc` + halo `0 0 0 3px var(--accSoft)` |
| Add URL dialog | 780 wide (v2: aligned to src — the earlier 640 row value was stale) · Progress 640 · Scheduler 1000×648 · Settings 1100×706 (left nav 238 · active page `#E9F1FE` + text `#0B3E8F`) · **Torrent picker 1180×820** (grid 446px+1fr · gap 13) |
| Right-click menu | width **252** · white r13 · shadow `--shadow-pop` · active item `--accSoft` (#E9F1FE) + `--accInk` (#0B3E8F) — v2.7: the earlier literal `#ECF2FF` was stale · shortcut keys right-aligned `--txt3` |
| Browser extension window | width **352** |
| Floating video card | 342 · white download bar 408 |
| Mini Monitor | 284×~150 · draggable (v2.7: 280 was stale) |

## 3) Animation Catalog (all with the `--ease` curve)

> v2: values aligned to 03-ANIMATIONS.md — which is the single timing authority (matches literal src code).

| Animation | Duration | Usage |
|---|---|---|
| `win-in` | 500ms | window entrance (14px lift + scale .985) |
| `dlg-pop` | 420ms (`--t3`) | dialog appearance (12px lift + scale .98) |
| `seg-slide` | 1.6s linear ∞ | active segment stripes slide (28px) |
| `dot-pulse` | 2.2s ∞ (small dot 2s) | Bridge Connected dot pulse |
| `arrow-bob` | 2.6s ∞ | logo arrow float (1.6px) |
| `ctx-in` | 180ms one-shot (Chrome `.cctx` 160ms) | context menu entrance |
| `toast-in` | 500ms one-shot (sent-toast) · 350ms (general toast) | toast / sent-card entrance |
| `fade-up` | 0.3–0.4s one-shot + stagger | rows and elements appearance |
| `bar-in` | 500ms | floating bottom bar appearance |
| `tile-float` | 4.5s ∞ | MP4 tile float (-4px) |
| `card-float` | 5s ∞ | card float above the player |
| `twinkle` | 3s ∞ | video scene stars |
| `pill-pulse` | 2.2s ∞ | floating pill ring pulse |
| `step-pulse` | 1.8s ∞ | ladder current step pulse |
| `hl-pulse` | 2.2s ∞ | menu highlight pulse |
| `spin` | 0.8s linear ∞ | loading spinner |
| `blink` | 1s steps(1) ∞ | terminal caret |

**Rules:** durations exactly as the table above (= 03-ANIMATIONS.md §1, the single authority); 160/260/420ms are the `--t1/--t2/--t3` variables only — every non-catalog duration (win-in/bar-in 500ms · ctx-in 180/160 · toast-in 500/350 · fade-up 0.3–0.4s · spin 0.8s · blink 1s steps(1) · long floats 4.5–5s) is a documented exception · the `--ease` curve always · respect `prefers-reduced-motion` by stopping non-essential motion (the block lives in src/styles-core.css and — since v2.7 — in prototype/ too).

## 4) Signature Components (What Defines the Identity)

1. **The 8-segment bar** — present in: list rows, Active now cards, Progress dialog, extension popup (Downloads tab), Torrent picker (selection ratio), Mini Monitor.
2. **Circular rings** with round caps and a blue gradient — disk 62px, Active now 64px, Progress 138px.
3. **UPPERCASE micro labels** — all card/column titles are `.micro`.
4. **White active capsules** — top-bar tabs + segmented tabs inside dialogs (track `#EEF1F7` + white capsule + shadow).
5. **Dashed drop zones** — Add a Download and language pack import.
6. **Numbers always `tabular-nums`** — any moving number is wrapped in `.num` (anti-jitter).
7. **The logo** — gradient letter A `#5FB9F5→#155FC9` and a download arrow `#B7E0FC→#4E96EE` with a `arrow-bob` pulsing arrow (origin: `assets/afraim72-logo.svg`).

## 5) System Icons

All icons are an internal SVG sprite (`<symbol id="i-…">`) with stroke 1.7 — copy the symbol set from the live prototype as-is (magnet, video, calendar, gear, globe, shield, palette, lang, monitor, terminal, key, cookie, sliders, drive, user, copy, open, zap, layers, grid, bell…). Replacing them with an external icon library is forbidden.
