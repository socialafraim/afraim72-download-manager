# AFRAIM72 BRIDGE — WIRE CONTRACT (Connector 2.4.1 · current **2.6.0** — R10 additions appended below)

This is the exact protocol the **AFRAIM72 Connector** browser extension speaks. The desktop app
must implement THIS side of it. Everything is local-only. Precedence rule of the project applies:
on any conflict, the working kit code (`src/app.js` bridge state machine) and this document win
over older descriptions.

---

## 1. Transport

| Item | Value |
|---|---|
| Listener | `http://127.0.0.1:<port>` — bound to **loopback only**, never `0.0.0.0` |
| Default port | **7272** |
| Fallback | when 7272 is occupied, pick the **lowest free port in 7273..7290** and keep it for the session. Do NOT use ephemeral high ports (e.g. 26472) — the extension only scans **7272..7290** |
| Single instance | only one app instance ever listens (kit rule) |
| Protocol version | `proto: 1` (returned by `/ping` and `/pair`) |

## 2. Authentication — HMAC-SHA256

Every endpoint **except `GET /pair`** requires three headers:

| Header | Value |
|---|---|
| `X-A72-Time` | Unix **seconds** (UTC). Requests older than **±120 s** are rejected (401) |
| `X-A72-Nonce` | random hex ≥ 16 chars. Keep a 5-minute replay cache; duplicates → 401 |
| `X-A72-Sign` | hex HMAC-SHA256 over the string <code>METHOD "\n" PATH "\n" TIME "\n" NONCE</code>, keyed with the bridge **token** (UTF-8) |

Example string-to-sign for the ping:

```
GET
/ping
1763100000
9f2c1b6d4ae85703
```

Token: 32 random bytes, hex-encoded (64 chars). The **Regenerate** button (Settings ▸ Browser
integration ▸ Security) rotates it; browsers re-pair automatically (see §3).

Origin check (all requests): accept only
`Origin: chrome-extension://…`, `moz-extension://…`, `safari-web-extension://…` (and a missing
header only for `curl`-style local tools when the app is in pairing mode). Any web-page origin
(`http://…`, `https://…`) → **403**. Local-only binding already blocks remote hosts; this is the
second lock.

## 3. Pairing — `GET /pair` (the ONLY unsigned endpoint)

```
GET http://127.0.0.1:7272/pair
→ 200 {"ok":true,"proto":1,"token":"<64 hex>","app":"AFRAIM72","version":"2.x"}
→ 403 {"ok":false,"error":"pairing-closed"}
```

Answer 200 **only** when one of these is true (owner law: pairing must be frictionless AND honest):

1. **Auto-pair is ON** (default): any local loopback request from a browser-extension origin
   receives the token. This is what makes *“pairing is re-established automatically every time the
   app opens — downloads start without any manual Connect step”* true.
2. **Auto-pair is OFF**: the request is served only while the pairing window is open — i.e. the
   Settings ▸ Browser integration page is open, or *Pair a browser / Regenerate* was pressed less
   than 10 minutes ago.

The extension calls `/pair` when it has no token, when a signed call returns 401/403, and during
port discovery. Wrong-path or wrong-origin requests never leak the token.

## 4. Endpoints

| Method + path | Purpose | Request | Response |
|---|---|---|---|
| `GET /ping` | verify bridge | — | `{"ok":true,"proto":1,"app":"AFRAIM72","version":"…"}` |
| `GET /pair` | bootstrap token (unsigned) | — | see §3 |
| `GET /queue` | live downloads for the popup + badge | — | `{"ok":true,"items":[…]}` |
| `POST /add` | enqueue a capture | body §5 | `{"ok":true,"id":"…","position":2}` or `{"ok":false,"error":"…"}` |
| `POST /pause-all` | pause everything | `{}` | `{"ok":true}` |
| `POST /resume-all` | resume everything | `{}` | `{"ok":true}` |
| `POST /adopt` | hand a finished browser download to the app | `{"path":"C:\\Users\\…\\file.zip","sourceUrl":"https://…"}` | `{"ok":true}` |
| `POST /app/exit` | graceful exit (v2.10-R10, signed) | `{}` | `{"exiting":true}` — full contract in §R10 below |

`/queue` item shape (all fields optional, engine sends what it has — the popup renders honestly
whatever arrives):

```json
{
  "id": "d-1042",
  "name": "Lecture_Series_Ep12.mp4",
  "percent": 67.0,            // 0..100 (0..1 also accepted)
  "kbps": 18600,              // kilobits/s; 2560 kbps must display as 2.5 MB/s
  "state": "active",          // "active" | "paused" | "done"
  "seg": {"done": 5, "active": 1, "total": 8}   // optional; popup maps it onto the 8-segment bar
}
```

## 5. `POST /add` body

```json
{
  "url": "https://cdn.example.com/f/lecture-ep12-1080p.mp4",
  "kind": "video",              // "link" | "video" | "torrent" | "magnet" | "page"
  "name": "lecture-ep12-1080p.mp4",     // optional, page-provided
  "referer": "https://courses.example.com/lesson-12",   // the tab that produced the link
  "part": {"from": 12.0, "to": 220.5},  // optional, seconds — Full/Part capture (roadmap #6)
  "ext": "connector-2.4.1"      // reporting only
}
```

Errors worth returning deliberately: `409 {"error":"already-in-queue"}` (same URL active) ·
`{"error":"unsupported-kind"}` · `{"error":"no-space"}` (16-nospace dialog owns it).

## 6. `afraim72://` protocol (hand-off when the app is closed)

The extension opens a hidden tab (it closes itself after ~4 s — the OS handler must take over):

```
afraim72://download?url=<enc>&name=<enc>&referer=<enc>&kind=<kind>&from=<s>&to=<s>
afraim72://open
```

Owner law (roadmap #1): if the app cannot open, **the browser continues the download itself** —
the extension re-checks the bridge ~6 s later and, for `http(s)` items, calls
`chrome.downloads.download()`. Nothing is ever lost, no empty tabs are left behind.

## 7. Test pairing wizard data (Help ▸ “add AFRAIM72 to my browser”)

Steps the desktop wizard reports — the extension can answer all of them:

`extension version` → `2.4.1` · `port` → discovered port (7272 first) · `token` → `/pair` result ·
`handshake` → signed `/ping` round-trip in ms.

---

### V2 hardening additions (v2.10-R4 — RH-ج R-3/R-4; binding contract for the Rust host build)
- **Signing v2 (migration-safe):** hosts accept v1 and advertise v2; v2 signs
  `method\npath\ntime\nonce\nsha256(body-or-url)` — the body/URL digest joins the HMAC
  input so a captured signature cannot be replayed against different content.
- **Client verifies server first:** before sending any URL/cookies the extension issues a
  signed challenge and proceeds only when the host proves possession of the token
  (protects auto-pair from handing the token to a spoofed listener).
- **Named decline reasons:** clock skew outside ±60s declines with reason `clock-skew`;
  wrong token → `bad-token`; duplicate nonce → `replay`.
- **Per-Windows-user binding:** token + port live under HKCU (per user); other sessions
  never reuse them.
- **Pinned extension IDs:** the native-host allowlist pins the Connector IDs
  (`allowed_extensions`); the handshake carries `ext_id` + `version`; unknown origins are
  refused even on loopback (verify final IDs at store publish — Research-v4 §18.2 caveat).
- **Squatter test (R13):** a release test asserts a second listener on 7272 is detected
  and the hop is DECLARED to the user (D19 law: never silent).

*Compatibility: bridge protocol v1 is backward-compatible with Connector 2.4.x; a 2.5 bump (guide
§13) keeps every path and header above unchanged.*

---

### R8 additions (v2.10-R8 — competitor-harvest surfaces, all inside the SAME HMAC gate)

| Route | Body / query | Reply | Notes |
|---|---|---|---|
| `POST /add` | + optional `policy`: `"ask"|"numbered"|"resume"|"allow"` (overrides `settings.duplicate_policy`) · optional `"stop_keep": true` | success unchanged `{ok,id,position}` · duplicate ask → **409** `{ok:false,code:"duplicate",existing_id,policy}` · unknown policy → 400 named | an ACTIVE twin is always 409 `already-in-queue` (pre-R8 wire law, unchanged). `stop_keep` wires the engine's OnStop::FinalizePartial — meaningful only for unknown-length single streams |
| `POST /add-batch` | `{url_template, placeholder:"*"|"n"|"a", from, to, step?, pad_width?}` | `{ok,ids[],count}` | numbered batch downloads (classic-download-manager behavior); cap **500** → 400 naming both numbers; unknown placeholder → 400 |
| `GET /stats` | — | `{session:{started_unix,completed,failed,bytes}, list:{total,by_state{...},bytes_total_sum,bytes_done_sum}}` | real terminal-outcome counters + list-derived distribution |
| `POST /items/url` | `{id,url}` | `{ok,id}` / 404 unknown id / 400 bad scheme | mid-flight URL change (change_url behavior): active items get it via the worker mailbox (consumed before the next chunk; journal keeps the current URL so resume stays consistent); idle items update in place |
| `POST /items/name` | `{id,name}` | `{ok,id}` / 400 empty/201+ / 404 | display-name rename (files untouched) |
| `GET /a72list?format=ef2` | — | `{ok,format:"ef2",count,document}` | IDM .ef2 export — url-only blocks (we carry no referer/cookie/UA) |
| `POST /a72list/import-ef2` | `{text}` | `{ok,added[],count,headers_dropped,note}` / 400 with line number | imports via the settings duplicate policy; entries carrying referer/cookie/user-agent are imported URL-ONLY and counted in `headers_dropped` with the explicit disclosure note (truth law: no silent drops) |
| `POST /settings/duplicate-policy` | `{policy}` | `{ok,duplicate_policy}` / 400 named | validated by the SAME store law as on load |
| `POST /settings/on-complete` | `{command}` — string ≤1000 chars or `null` (OFF) | `{ok,command}` | shell-less spawn after each completed item with `{path} {name} {url} {sha256} {category}` placeholders; result goes to the event log only |

*Wire-law note: GET signatures sign the bare path (query rides unsigned, unchanged); all
replies keep the `{ok:false,error}` shape for named errors; the 409 duplicate body uses the
engine refusal's own Serialize shape plus the bridge's `ok:false` marker.*

---

### R9 additions (v2.10-R9 — second competitor-harvest round, all inside the SAME HMAC gate)

| Route | Body / query | Reply | Notes |
|---|---|---|---|
| `GET /log` | `?since=<seq>&level=debug\|info\|warning\|critical&limit=<n>` — all optional (`since` default 0, `limit` default 200) | `{ok:true,events:[{seq,ts,level,topic,download_id,…}]}` | structured log pipeline over the engine's event ring (cap 2000); events are additive to the legacy `kind` log entries; named 400s `bad-since` / `bad-level` / `bad-limit`; values never include secrets (no-echo law); auth failures emit `Warning`/`Auth`-topic events |
| `GET /sync` | `?rid=<n>` (default 0) | `{rid,full,items[],removed[],server_state:{active_count,speed_total_bps,disk_free_bytes?}}` | incremental state: the engine's revision (AtomicU64) is bumped on EVERY mutation; `delta` lists the changed ITEMS as full rows (recorded amendment: changed items, not fields); `removed` log ring capped at 500; stale/absent/0 `rid` → `full:true` snapshot; `disk_free_bytes` is ABSENT (not null) when unmeasurable; unknown `rid` shape → 400 `bad-rid` |
| `POST /inspect` | `{url}` — required non-empty | 200: `{ok,final_url,status,size_bytes,accept_ranges,resumable,content_type,etag_present,last_modified_present,suggested_name,mirrors_tried,free_space_bytes}` / 400 `missing-url` / 400 with the honest probe-ladder error | read-only probe reuse: NEVER writes files/staging/journals, never spawns workers, never bumps the sync revision (`mirrors_tried` is honest — 0 when no mirrors); **documented gap: `inspect` itself is NOT proxied — the download-path probe IS**; empty `url` is a named 400, never a guess |
| `GET /cookies` | — | per-domain jar listing — cookie values masked as `***` | the engine masks every value (no-echo law); persistence lives in the SecretStore under the `cookie_jar` key |
| `POST /cookies/add` | `{cookies:[{name,value,domain,path,expires_unix?,frozen?},…]}` — array required, non-empty | `{ok,…}` / 400 `missing-cookies` / 400 `bad-cookie-entry` | jar honors suffix-domain + path matching, RFC `Expires`/`Max-Age`, frozen entries, and the cross-domain absorb guard; anything malformed is a named 400 — never a silent partial add |
| `POST /cookies/remove` | `{name,domain}` — both required | `{ok,…}` / 400 `missing-name` / 400 `missing-domain` | removes every `(name, domain)` entry; values never echo |
| `POST /settings/proxy` | `{proxy_url}` — `http(s)://[user:pass@]host[:port]` string, or explicit `null` to clear | `{ok,proxy_url}` — MASKED (`user:***@host`) | absent key → 400 `missing-proxy-url` (never a silent clear); invalid type → 400 `bad-proxy-url (expected a string or null)`; validation refuses `socks` BY NAME and empty hosts, and nothing is persisted on refusal; the value survives restart via the one-way settings migration **v5→v6** (the only schema bump of the round) |
| `GET /settings/proxy` | — | `{ok,proxy_url}` — masked, `null` when off | the raw URL and any userinfo never cross the wire or a log line (no-echo law) |
| `POST /add` — new optional keys | `allow_html:true` (deliberately save a web page — overrides the content-type guard) · `headers:{name:value,…}` (per-download headers; an explicit `Cookie` header wins over the jar) · `cookies:[…]` (same entry shape as `/cookies/add`) · `proxy_url` (per-add override — validated before add and STICKS to the item across resumes) | success unchanged `{ok,id,position}` | content-type guard: a web page (html/xhtml + confident markup sniff) is refused with a named error and **zero bytes on disk** (checksum verification is bypassed on refusal); unknown/malformed extras are named 400s |
| `GET /queue` — new params | `?sort=name\|state\|size\|progress\|speed\|position&dir=asc\|desc&limit=<n>&offset=<n>&ids=<id,id,…>` — all optional | legacy envelope unchanged + additive item fields `bytes_done` / `bytes_total` / `error` / `dest` / `resumable` / `url` | named 400s `bad-sort` / `bad-dir` / `bad-limit` / `bad-offset`; `ids` (pipe-multi supported) selects exact items; the pre-R8 item shape is unchanged — everything new is additive (the popup renders honestly whatever arrives) |
| Security headers | — | `X-Frame-Options: DENY` · `X-Content-Type-Options: nosniff` · `Referrer-Policy: no-referrer` on EVERY response (200s and errors alike) | verified live (L54): present on `/ping` and on error bodies |
| Auth ban behavior | — | after **5 auth failures within 300s** the peer key is banned for **600s**: `403 {"ok":false,"error":"banned","retry_after_secs":N}` | in-memory; `/ping` and `/pair` are EXEMPT; a successful signed call resets the counter; the ban keys on the real socket peer — a spoofed `X-Forwarded-For` does not escape it (pinned live, L54) |

*Wire-law note (R9): signing is unchanged — v1 still signs the bare path only (query rides
unsigned); secrets (cookie values, proxy userinfo, tokens) are never echoed back or logged;
`GET /sync` and `GET /log` are additive surfaces — nothing in the legacy envelope changed.*

---

### R10 additions (v2.10-R10 — «دور المنفذ الحي»: wake / hidden-tray / EXIT / overlay — all inside the SAME HMAC gate)

| Route | Body / query | Reply | Notes |
|---|---|---|---|
| `POST /app/exit` | `{}` — HMAC-gated like every signed route | `{"exiting":true}` | graceful order is FIXED: `pause_all` runs FIRST (workers land Paused with journals intact) → the exit switch flips → the CLI main loop owns the process exit. Verified live (L65): signed `/app/exit` → `{"exiting":true}` → process gone ≤6s · pidfile removed · port freed |
| `GET /ping` — new field | — | legacy envelope + additive `"hidden":bool` | `true` when the daemon runs hidden (started by `wake` / `serve --hidden\|--tray` — no visible window). The popup and diagnostics stay honest about the invisible instance (L62: `/ping hidden:true` right after wake) |

`/add` — new optional keys (same HMAC gate; success shape unchanged `{ok,id,position}`):

```json
// "queue": true — land the item PAUSED (the popup's «Add to queue» button)
{"url":"https://cdn.example.com/f/lecture-ep12-1080p.mp4","kind":"video","name":"lecture-ep12-1080p.mp4","queue":true}
→ 200 {"ok":true,"id":"…","position":2,"paused":true}   // paused:true echoed; /queue shows state:"paused" (L63)

// "srt": {name, content} — subtitle sidecar, written BEFORE the response
{"url":"https://cdn.example.com/f/lecture-ep12-1080p.mp4","kind":"video","srt":{"name":"lecture-ep12.srt","content":"1\n00:00:01,000 --> 00:00:04,000\n…"}}
→ 200 …   // sidecar on disk first (sanitize_file_name + .srt append, 2 MiB cap, downloads root auto-created); failure = 400 {"error":"bad-srt"} — never a fake ok (L64; D-L2: a sidecar-only add is a valid first add)
```

R10 CLI verbs — the desktop side of the contract (`afraim72 <verb>`):

| Verb | Contract |
|---|---|
| `wake` | probes 7272..7290 (300 ms each; **200/401/403 = alive** — the bridge's rejection shape IS its signature, probe law D-L1). Running → «already running port N», same pid, nothing spawned (L68). Otherwise spawns `serve` detached (unix `setsid` pre_exec · Windows `DETACHED_PROCESS\|CREATE_NEW_PROCESS_GROUP`) and polls 15 s. **Exit codes: 0 = running or started · 1 = spawn/poll failed («bridge did not answer») · 2 = bad usage** |
| `--native-host` | the stdio loop Chrome/Firefox spawn through the registered manifest: native-messaging framing = **4-byte LE length + JSON, 1 MiB cap**; handles `wake` / `status` / `unknown-cmd` / `missing-cmd` — one frame in, one frame out; bogus cmd → `unknown-cmd`; EOF → clean **exit 0** (L66) |
| `install-native-host [--browser chrome\|edge\|firefox\|all] [--ext-id id1,id2]` | writes the REAL registration — Linux: well-known NativeMessagingHosts dirs + executable launcher sh; Windows: HKCU registry via reg.exe (no unsafe). `allowed_origins`/`allowed_extensions` pinned to the Connector IDs — **empty allowed_origins → honest warning + re-run instruction** (L67) |
| `install-protocol` | Windows: `HKCU\Software\Classes\afraim72` + `shell\open\command` → `<exe> wake "%1"`; Linux: `afraim72-wake.desktop` (`wake %u` + `x-scheme-handler/afraim72`) via xdg-mime (L67) |
| `serve --tray\|--hidden` | Windows: REAL tray icon (Shell_NotifyIconW, embedded `assets/afraim72.ico`, menu «Open downloads folder» / «Exit AFRAIM72», hidden window, TaskbarCreated re-add); non-Windows: detached headless + `serve.pid`. Graceful exit order: pause_all (already done by the routes) → bridge stop + wake-connection → pidfile removed → **exit 0** (L62/L65) |

*Wire-law note (R10): signing unchanged — `/ping "hidden"` and the `/add` `queue`/`srt` keys are additive; `/app/exit` is HMAC-gated like every signed route; nothing in the legacy envelope changed.*
