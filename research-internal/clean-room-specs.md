# Clean-Room Functional Specifications — Phase-3 candidates (T2-A4)

Specifications below are written from scratch in our own words from observed *behavioral* evidence
in the research package (`competitor-profiles.md`). **No competitor is named here and no code was
transcribed.** Each spec defines target behavior for AFRAIM72; where AFRAIM72 already has a partial
mechanism, the spec says so and describes the end state.

Common vocabulary:
- **Item** — a transferable unit the engine tracks (HTTP/FTP download, stream job, or torrent).
- **Store** — AFRAIM72's existing persistence layer.
- **Bridge** — the local HTTP bridge on 127.0.0.1:7272 (HMAC token + nonce + stamp).
- **UI** — the desktop shell (Win10/11 primary per D11).

---

## S1 — Per-tracker live state panel

AFRAIM72 gap: honest gap in the current context ("no live torrent manager state / announce counters").

**Purpose.** Give the user a per-torrent view of every tracker the swarm uses, what the tracker
currently thinks of us, and whether announces are succeeding — the difference between "downloading
slowly" and "nobody can reach the tracker".

**Inputs.** Per torrent: the tracker list (tiered), announce URL + configured proxy, current event
state (`started` / periodic / `stopped` / `completed`), the wire layer's announce results, error
text and status codes, next-announce countdown, per-tracker peer counts as reported by the tracker
response (leechers/seeders where the scrape/announce reply includes them).

**Outputs.** A tab in the item details view, one row per tracker, with live-updating columns:
tracker URL (host-level display), tier, status badge (working / updating / not working / not
contacted), last-seen result (peers received, seeders/leechers snapshot), last error message and
code, time of last successful announce, time of next announce, and per-tracker enable/disable
switch. Global counters on the item header: total peers connected, seeds/peers, downloaded/uploaded
against the *current session* and lifetime.

**Behavior.**
1. The torrent manager keeps a per-tracker state record updated from every announce round; the UI
   subscribes to deltas (same event pipeline as the rest of the app; no polling storms — target
   refresh ≤1 s after an announce completes, countdowns tick locally).
2. Announce failures are never silent: the row turns to "not working" with the last error string
   (e.g., unreachable host, HTTP error class, tracker-side warning text passed through verbatim).
3. Pause/resume of the torrent resets the event sequence (`started` on resume); the panel reflects
   the event actually queued, not the intended one.
4. Editing: user may add a tracker to a torrent, remove one, or re-announce now (rate-limited to
   one in-flight announce per tracker; button disabled otherwise).
5. DHT-only torrents (no trackers) show a single "DHT (BEP-5)" pseudo-row with node count and
   last bootstrap result, so the panel is never empty.

**Edge cases.** Redirecting trackers (follow to final host for display, keep original for announce);
 trackers shared across many torrents (state kept per torrent-tracker pair, not per URL); tracker
 that responds but returns zero peers (status "working (0 peers)"); system clock jumps (countdown
 clamped, never negative); private torrents (no DHT row; panel notes DHT/PEX disabled by policy);
 IPv6-only tracker unreachable while IPv4 works (status per URL, not per torrent).

**Acceptance criteria.** (a) Every announce attempt mutates exactly one row's state machine;
(b) `stopped` event after removal does not resurrect rows; (c) counters reconcile with the item
summary within one refresh tick; (d) unit tests cover the state machine transitions with a fake
announce clock.

---

## S2 — RSS rules: auto-download with episode filters (end-state for the existing RSS engine)

AFRAIM72 today: RSS engine with episode-filter rules exists (context-verified). This spec defines
the mature end state — what a rule is, and the guardrails that prevent duplicates and surprises.

**Purpose.** A rule watches one or more feeds and turns matching *new* episodes into downloads
automatically, reproducibly, and exactly once.

**Inputs.** Per rule: feed URL(s) to watch, a **must-match** expression and a **must-not-match**
expression (plain-text token match and regular expression both supported), optional episode-number
range/mode, target category (S3), target save path, add-paused vs start-immediately, and a
per-rule backoff/poll override. Feed items carry title, link, description, published date, GUID.

**Outputs.** New items matched by a rule become engine items with the rule's category/path stamped
at creation time; the rule view shows: last poll time, next poll time, matched count, last error,
and a preview list of "would match now" items without creating anything.

**Behavior.**
1. **History guard:** every (feed GUID, rule) pair ever acted on is recorded, capped (rolling
   window of the last N≈100 per feed), and consulted before acting; a republished item with the
   same GUID is ignored; the same title with a different GUID is *not* auto-ignored unless the
   episode filter also matches — dedupe stays deterministic, never fuzzy.
2. **Matching order:** must-not wins over must-match; a regular expression that fails to compile
   disables the rule with a visible error instead of matching everything.
3. **Episode logic:** when the user enables episode tracking, the rule learns the highest
   episode number it has acted on and acts only on higher ones; "season S / episode E" patterns
   from titles are parsed leniently (S01E01, 1x01, plain increasing numbers).
4. **Polling:** feed fetch interval is per-feed with global default; polls are jittered; failures
   back off exponentially and surface in the rule view; a feed that moves its URL (different
   content for same GUID set) is flagged rather than silently re-creating items.
5. **Manual path:** the feed list view always allows one-click "download this item" on any entry,
   and "match preview" dry-runs the rules against the current feed content.

**Edge cases.** Feed offline >1 poll cycle (rule keeps history, no state reset); GUID-less feeds
(hash of link+title as synthetic GUID, marked lossy); huge feeds (truncate parse with an explicit
"truncated" flag); clock skew between server and client (ordering by feed position first, date
second); enclosure vs page link (prefer enclosure; fall back to the item link through the normal
add pipeline); rules editing mid-flight (re-evaluation applies only to *future* items; history is
never re-litigated).

**Acceptance criteria.** (a) A replayed feed produces zero new items; (b) a rule with a broken
regex never matches-all; (c) episode mode never downloads a lower episode than the recorded
high-water mark; (d) all decision logic is pure and covered by unit tests (feeds as fixtures).

---

## S3 — Categories and tags with save paths (end-state for host/extension auto-categorization)

AFRAIM72 today: categories are assigned automatically by host/extension (context-verified).
This spec keeps auto-categorization as an *input* and adds the user-facing model around it.

**Purpose.** Let the user organize items with two orthogonal tools: a **category** (one per item;
determines where the file lands) and **tags** (many per item; purely organizational).

**Inputs.** Category: name, color/icon, save path (absolute or relative to default library root),
optional per-category speed cap and post-download action; assignment rules (extension wildcard
list, host list) that auto-assign at add time. Tags: free-form names, create-on-use; assignment
manual, via rules, or via RSS rule.

**Outputs.** Every item carries `category?` and `tag[]`; the main list offers filter-by-tag,
filter-by-category and smart filters (e.g., `tag:linux AND state:done`); category is resolved to
an on-disk path at start-of-download, not at add-time.

**Behavior.**
1. Precedence for save path: item's explicit path > item's category path > global default.
   Moving an item's category after completion offers "move file to new folder" (with collision
   handling: skip/rename/cancel), but never moves silently.
2. Auto-categorization (host/extension) proposes a category; the proposal is visible at add-time
   and changeable; it never overwrites a user choice on the same item.
3. Renaming a category rewrites references (store-level), renaming a tag likewise; deleting a
   category asks whether to move its items to the default category.
4. Tags are filterable in the list, combinable in saved searches, and usable by RSS rules (S2)
   and watched folders (S6) as destination metadata.

**Edge cases.** Path no longer exists on disk (create-or-flag at download start, never at
configuration time); same-name categories with different case (disallowed with hint); tag typo
cleanup (merge tool); per-category cap interacting with the global scheduler (min of both wins);
path with reserved Windows characters from the rule source (sanitized, logged).

**Acceptance criteria.** (a) Path resolution is a pure function `(item, categories) → path` with
table-driven tests; (b) re-categorizing a completed item never deletes data; (c) filters compose.

---

## S4 — Sequential download toggle (torrents)

**Purpose.** For torrents, deliver pieces in playback order so preview works and the user can
start watching early.

**Inputs.** Per-torrent boolean `sequential` (default off), plus optional "first/last piece
priority" for media containers (fetch the head and tail ranges early so players can open the file).

**Outputs.** The piece picker orders requests by file-offset proximity to the read head instead of
rarest-first when the toggle is on; the item's progress window shows a sequential-fill indicator.

**Behavior.**
1. Toggle is changeable mid-download; switching back to rarest-first keeps all completed pieces.
2. Sequential mode still respects the availability map: pieces with exactly one source may be
   pulled out of order rather than stalled forever; a configurable threshold (e.g., availability
   ≥2 required to stay strict) prevents head-of-line blocking.
3. First/last-piece priority applies to the *first* and *last* ~2 MiB of each selected file.
4. Preview integration (existing post-download/preview pipeline) reads only contiguous ranges and
   reports "playable from X%" instead of pretending.

**Edge cases.** Single-peer swarm (strict sequential would stall — threshold logic engages);
non-monotonic piece maps (multi-file torrents: sequential applies within each selected file in
selection order, not across the whole payload); piece hash failure right behind the read head
(re-fetch out of band, keep the head moving); user seeks ahead (read-head jumps to the new offset).

**Acceptance criteria.** (a) Picker unit tests prove order-in-region and out-of-order escape
hatch; (b) toggling does not reset completed pieces; (c) preview reports honest playability.

---

## S5 — Per-item and per-site proxy rules

**Purpose.** Route some traffic through a proxy and the rest directly — with a rule model simple
enough to explain in one sentence: "the most specific matching rule wins".

**Inputs.** Proxy profiles: name, scheme (HTTP(S)/SOCKS5), host, port, credentials (into the
existing secret store), optional "for tracker announces only" flag. Rules: scope = whole app /
per-site (`*.example.com` style) / per-item; a proxy choice or "direct"; an optional connection
count override and extra headers for site rules.

**Outputs.** At connection time the engine resolves `(item, url) → route` and applies it;
item details shows which route was used and the exit country when known; test button per profile
("check this proxy now") with measured latency and error.

**Behavior.**
1. Precedence: per-item rule > per-site rule > profile default (e.g., "only these sites use the
   proxy") > global default ("all traffic" vs "direct").
2. Torrent layer: proxy applies to tracker announces and peer connections according to the
   profile's flag; the per-tracker panel (S1) shows announce errors with the route name.
3. Changing a rule or profile takes effect for new connections and after resume; in-flight
   connections are not re-routed (documented, not silent).
4. Credentials never log; the bridge/ext path is unaffected (browser→app stays loopback).

**Edge cases.** Proxy offline (clear error, item state stays "queued (proxy unreachable)", retry
with backoff — no silent fallback to direct); wildcard inversion (`.example.com` matches apex?
define: yes for apex + subdomains, document it); mixed http/https on one site; PAC-style
complexity explicitly out of scope for v1.

**Acceptance criteria.** (a) Route resolution is a pure, table-tested function; (b) no credential
ever appears in logs or crash reports; (c) a dead proxy never degrades to direct traffic without
an explicit user setting.

---

## S6 — Watched folders

**Purpose.** Drop a `.torrent`/`.magnet`/URL/list file into a folder; AFRAIM72 does the rest.

**Inputs.** Per watch: folder path, file kinds to act on (`.torrent`, `.magnet` text, `.txt/.lst`
link lists, `.nfo`-style text with a single URL), target category (S3), add-paused flag,
"delete source file after import" flag, poll interval (or native FS events where available).

**Outputs.** Imported items appear in the list with a "watched folder" origin tag; the watch view
shows last scan, items imported, and per-file errors.

**Behavior.**
1. Import is idempotent: content hash (infohash for torrents, normalized URL for links) of an
   already-known item is skipped with a "duplicate" record, not re-added.
2. Partial files (still being copied by the OS) are detected by stable-size check or exclusive
   open before import; unstable files are retried next scan.
3. Errors (corrupt .torrent, unparseable list) move the file to a `failed/` subfolder next to the
   watch folder with a sibling `.error` text file — never a silent disappearance.
4. Scans are debounced and coalesced; a storm of files imports with one list refresh.

**Edge cases.** Folder on a removable drive that vanished (watch flagged "missing", no error
spam); same file edited between scans (re-import only if content hash changed); watch folder ==
destination folder (loop guard: imported item's own output never re-imported); network shares with
slow enumeration (scan budget per tick).

**Acceptance criteria.** (a) Duplicate import produces no second item; (b) a corrupt file never
blocks scanning of the rest; (c) loop guard proven by test where output path == watch path.

---

## S7 — Stream (DASH/HLS) download as a first-class item type

AFRAIM72 today: yt-dlp/FFmpeg integration is context-verified; HLS/playlist job modules exist in
the tree (file listing seen, behavior unverified). This spec defines the end state independent of
which tool fetches the segments.

**Purpose.** Treat an adaptive-stream URL like any other item: queue, resume, speed limit, and a
quality dialog — instead of an opaque "yt-dlp is running" box.

**Inputs.** Stream URL (manifest URL or page URL resolved by the existing yt-dlp pipeline);
user-chosen variant (video quality/audio track/subtitle set) from the probe result; output
container preference; headers/cookies from the browser hand-off path.

**Outputs.** An item with per-stream-segment progress (downloaded/total segments, ETA), a mux
step at the end (FFmpeg), and a final file placed per category (S3). Failure states distinguish
"manifest unreachable" / "segment k unreachable" / "mux failed".

**Behavior.**
1. Probe-then-confirm: add flow first *lists* variants (no download), user picks, then the item is
   created; re-probe on resume if the manifest changed, keeping segment ledger only for segments
   whose URLs and media time are unchanged.
2. Segment fetches go through the same per-item rate limiter and proxy rules (S5) as plain
   downloads; concurrency is capped per item (e.g., 4–8) and per host (reuse existing host limits).
3. Live streams: "record from now" mode appends segments until the user stops or the stream ends;
   progress shows recorded duration, not percentage.
4. Resume uses the segment ledger (segment index + URL + bytes), not a byte offset; the mux step
   is retryable without re-fetching segments; segment files are pruned after successful mux.
5. Encrypted streams (common in HLS) require the key from the manifest; key fetch failures are
   surfaced as a first-class error, not a generic 404 flood.

**Edge cases.** Manifest URL that is itself a redirect (resolve once, pin host limits);
 mid-stream discontinuities (segment numbering resets — ledger keyed by media time, not index);
 subtitles as separate sidecar files (downloaded alongside, muxed or saved per setting); audio-only
 selection (no video fetch); extremely long streams (disk-space pre-check with real estimated
 size, warn at 90% disk).

**Acceptance criteria.** (a) Kill mid-mux → re-run mux only; (b) kill mid-segments → resume with
zero re-downloaded segments for unchanged manifest; (c) no segment fetch bypasses the rate limiter.

---

## S8 — Mirror / failover URL lists

**Purpose.** One logical item, several source URLs; if one host dies or is slow, finish from
another without restarting the file.

**Inputs.** At add time (paste N URLs together, or "add mirror" later on an existing item); mirror
equivalence is user-confirmed or auto-detected only when both URLs expose the same size **and** a
strong identity signal (same content-length and either identical ETag digest style or a
user-confirmed match). Per-mirror headers/cookies allowed.

**Outputs.** The item shows aggregate progress plus a per-mirror line (alive/slow/dead, share of
bytes fetched); completion uses the union of segments; the file's provenance (which mirror gave
which range) is kept in the store for diagnostics.

**Behavior.**
1. A mirror joins the item's segment pool: idle segments are reassigned from slow or failed
   mirrors to healthy ones using the same rebalancing idea as the local segment planner.
2. Health tracking per mirror: consecutive failures or throughput below a threshold demote it to
   "standby"; it is retried with backoff; a mirror that never yields a single byte in M minutes is
   marked "dead" (kept for manual retry).
3. Resume validation runs per mirror (size/identity check, same policy as single-URL resume); a
   mirror whose file changed mid-flight is quarantined for that item.
4. Identity uncertainty is surfaced: if the identity signal is weak, mirrors are used
   sequentially (failover only), never interleaved.

**Edge cases.** Mirrors with different byte-for-byte content (quarantine + user warning);
per-mirror auth cookies expiring mid-download (re-prompt for that mirror only); FTP mirror
combined with HTTP mirrors (allowed; byte mapping identical); all mirrors dead (item pauses with
an actionable state, retry button re-probes all).

**Acceptance criteria.** (a) A dead primary never restarts a >50% item from zero when a healthy
mirror exists; (b) mixed-identity mirrors never interleave without confirmation; (c) provenance
list reconstructs "which URL wrote which range".

---

## S9 — Checksum verification UI

AFRAIM72 today: an integrity module exists in the tree (file listing seen; behavior unverified in
context). Spec defines the end state.

**Purpose.** Close the loop after download: user pastes (or auto-detects) a published digest; the
app verifies the finished file and says so on the record.

**Inputs.** Digest strings in any common notation (bare hex, `sha256=<hex>`, `filename: hex` with
the algorithm inferred from length), from: paste, sidecar files fetched alongside (`.sha256`,
`.md5`, `.sha1`), or manifests listing many files (model/release listings where each file has a
digest). Algorithm set: SHA-256/1/512, MD5 (read-only), BLAKE3 where available.

**Outputs.** Per item: verification state (unverified / passed / failed / algorithm unsupported)
with the matched digest, computed digest, and time taken; list column "verified" with icon; a
bulk-verify action for a completed batch; export of a checksums sidecar for finished folders.

**Behavior.**
1. Auto-verify when a digest was known at add time (large files verify with a progress bar that
   competes fairly with active downloads — background I/O priority).
2. Mismatch is explicit and calm: red state + both digests shown + "download again from mirror X"
   shortcut (S8) — never auto-delete.
3. Digests are resolved to *one* target file; sidecars covering many files verify each mapping and
   report per-file results; unparsed lines are listed, not swallowed.
4. For torrents, piece-hash results remain the primary integrity signal; checksum UI adds external
   digests on top (both shown, no contradiction hiding).

**Edge cases.** Wrong algorithm guess (hex length ≠ known → "unrecognized digest", user picks);
uppercase/0x prefixes/whitespace tolerated; file moved/renamed after completion (hash follows the
store record; missing file → "file not found" state, not "failed"); hash of a partially-assembled
item refused with a clear reason.

**Acceptance criteria.** (a) A tampered byte fails loudly and identifiably; (b) sidecar parsing is
table-tested against the common notation zoo; (c) verification never blocks the queue for >1s
ticks (chunked hashing with yields).

---

## S10 — Browser overlay positioning rules (floating pill / video button)

AFRAIM72 today: floating pill + video detection + overlay exist (context-verified). This spec
tightens the *placement contract* that makes such an overlay feel native instead of intrusive.

**Purpose.** The overlay must never hide the media it refers to, must respect page language/theme,
and must remember where the user put it.

**Inputs.** From the content script: the media element's bounding box, its scroll state, player
chrome (controls height), page theme (light/dark estimate), page direction (LTR/RTL), and the
user's last saved anchor point (per site origin).

**Outputs.** A placement transform for the pill: coordinates, mirrored side for RTL pages, theme
variant, and a "docked" mode where the pill sits at a viewport edge instead of on the video.

**Behavior.**
1. Default anchor: top-right corner *outside* the media box when the box is large enough
   (≥320×180), else top-center above the box; never overlapping the bottom control strip of a
   player; never covering captions/subtitle lines.
2. User drag: free placement with snapping to corners/edges; the position persists **per site
   origin** (not globally), with a "reset placement" action in the extension popup.
3. RTL pages mirror the default anchor; the pill inherits the page's theme estimate (dark-on-dark
   protection via outline, both variants shipped).
4. Collision rules: when two detected media elements exist, one pill per element; the pill of a
   *picture-in-picture* or minimized player collapses to a dot. When an overlay would scroll off
   with the media, it floats pinned to the viewport (visible while media is in view only).
5. Suppression: fullscreen playback hides the pill except in a corner hotspot; text-input focus
   and `contenteditable` elements suppress the pill entirely; sites the user marks "never" get a
   persistent per-origin opt-out (and a one-time "don't ask again" from the pill's menu).

**Edge cases.** Media in an iframe (anchor computed in the iframe's coordinate space, overlay
injected at the same level); zoom/scale changes (recompute on resize via rAF-throttled observer);
pages that repaint constantly (placement cached per element identity, not recomputed per frame);
overlay blocked by site CSP (content-script DOM injection with inline styles only; no external
fetches — consistent with MV3 constraints); keyboard users: pill reachable via Tab, Esc dismisses.

**Acceptance criteria.** (a) Golden-case tests (YouTube-like layout, RTL page, small inline video)
assert anchor math; (b) position persistence keyed by origin survives browser restart; (c) no
placement ever covers the bottom 48px of a player or the captions box.

---

## S11 — Speed-limit scheduler windows

AFRAIM72 today: scheduler exists (context-verified) for timed actions; speed-window shaping is
the end state here.

**Purpose.** Make bandwidth polite automatically: full speed at night, throttled during work
hours, paused during meetings — without per-day micromanagement.

**Inputs.** Window list: name, days-of-week, start/end time (local time), and a limit profile
(global down/up caps in KiB/s or "unlimited"/"paused"); optional "only when I'm at the computer"
flag (idle detection) for the throttle, mirroring the idea that presence-aware limiting is
friendlier than clock-only. Slot for per-category overrides in v2 — v1 applies globally.

**Outputs.** The engine's rate limiter receives a currently-effective limit each tick; the tray
icon and main header show the active window's name; the list of windows is visible and editable
from settings; next-window preview ("throttle at 18:00 today").

**Behavior.**
1. Windows are evaluated continuously; the *most restrictive applicable window wins*; outside any
   window, the user's manual global limit applies.
2. Manual override: a "boost now" toggle (tray + header) bypasses windows until the next window
   boundary or for a chosen duration, then reverts — never silently permanent.
3. Boundary crossing reshapes in-flight items smoothly (limiter ramps over ~2 s to avoid TCP
   sawtooth); paused windows pause *starting new segments* and let in-flight segments finish
   (cleaner than killing sockets mid-body).
4. DST/timezone changes and system sleep: windows recompute from wall clock on wake; a window
   entered while asleep applies retroactively for the limiter (state is time-derived, not
   transition-derived — no missed events).

**Edge cases.** Overlapping windows (most restrictive wins, UI shows both); window of zero length
(ignored with validation warning); cross-midnight windows (wrap handling); per-item speed caps
(S5/S3 interplay) always take precedence over global shaping (min applies); clock set backwards
(countdowns clamp, no double-fire).

**Acceptance criteria.** (a) Limiter effective-limit is a pure function `(now, windows, manual) → limit`
covered by table tests incl. DST and wrap; (b) "boost now" never outlives its declared duration;
(c) paused window never orphans an item (in-flight segments finish, item returns to queued).
