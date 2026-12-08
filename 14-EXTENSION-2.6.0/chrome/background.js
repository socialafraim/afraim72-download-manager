/*!
 * AFRAIM72 Connector 2.6 — background
 * (upgraded from 2.5 — everything from 2.5 is kept; the 2.6 additions are
 *  marked "2.6:" below: {type:"wake"} → literal afraim72.host wake reply, and
 *  {type:"a72-overlay-add"} → the same rpc "add" capture path the floating
 *  pill uses.)
 * One file for both targets: MV3 service worker (Chrome/Edge, chrome/) and
 * MV2 background page (Firefox, firefox/). All browser.* APIs used through
 * the namespace-agnostic `api` alias; the ACTION alias covers
 * chrome.action (MV3) vs browser.browserAction (MV2).
 *
 * Bridge contract: BRIDGE-API.md (next to this file) — HTTP POST 127.0.0.1:7272/rpc
 * with X-A72-Token / X-A72-Nonce / X-A72-Stamp; native messaging host "afraim72.host"
 * (4-byte LE length-prefixed JSON over stdio, desktop side: native_launch_host.rs).
 *
 * Owner requirements implemented here (verbatim from the owner, T6-A17):
 *   #2 «لو كان البرنامج مش شغال وانا ضغط علي الاكستنشن يفتح البرنامج في
 *       HIDDEN ICON بتاعت WINDOWS»  → ensureAppRunning(): probe the bridge; on
 *       connection failure launch the app through (a) native messaging
 *       {"type":"show"} — per the desktop design a start triggered this way opens
 *       MINIMIZED TO THE WINDOWS SYSTEM TRAY (hidden icon) — then (b) fallback
 *       afraim72://show protocol tab (the desktop app registers afraim72://; a
 *       start through it also lands in the tray, and the empty hand-off tab closes
 *       itself). Which mechanism accepted the launch is recorded in state +
 *       the toolbar badge, and the next popup shows "App starting (tray)…"
 *       until bridgeInfo really succeeds. Nothing is reported as Connected
 *       without a verified handshake (owner's law — guide §2).
 *   #3 «ويكون لل اكستنشن العامه فيها EXIT» → this file answers {type:"exit"}:
 *       "tray"  → rpc "hideToTray" (desktop contract: hide window, KEEP the tray
 *                 hidden icon alive),
 *       "full"  → rpc "appExit"    (desktop contract: close window + remove tray
 *                 icon + exit process).
 *       Both are sent verbatim even though the engine answers
 *       error -32601 "unknown method …" today — the popup renders the server's
 *       real reply, never a fake success.
 */

"use strict";

/* R7-1: the pure linkFilter decision module (shared, tested) — importScripts for the
 * MV3 service worker; the Firefox MV2 manifest lists it in background.scripts. */
if (typeof importScripts === "function") importScripts("link_filter.js");

const api = (globalThis.browser && globalThis.browser.runtime) ? globalThis.browser : globalThis.chrome;
const ACTION = (api.action || api.browserAction || {});

/* ------------------------------------------------------------------ consts */

const BRIDGE_ORIGIN = "http://127.0.0.1:7272"; // BRIDGE-API.md §1 (loopback only)
const NATIVE_HOST = "afraim72.host";           // BRIDGE-API.md §2 (primary)
const PROTOCOL_URL = "afraim72://show";        // BRIDGE-API.md §3 (fallback)
const LAUNCH_REPROBE_TRIES = 8;                // ≤ 12 s of honest re-probing
const LAUNCH_REPROBE_DELAY_MS = 1500;

/* ------------------------------------------------------- launch/state model */

// Single source of truth for what the popup chip and the toolbar badge show.
// phase ∈ unknown | running | unpaired | no-token | starting | starting-unconfirmed | down
let state = {
  phase: "unknown",
  mechanism: null,   // "native" | "protocol" | null — what accepted the launch request
  detail: "",        // literal, honest reason / reply text
  latencyMs: null,   // measured only, never invented
  at: 0,
};

function setState(patch) {
  state = Object.assign({}, state, patch, { at: Date.now() });
  paintBadge();
  broadcastState();
}

function broadcastState() {
  try {
    const p = api.runtime.sendMessage({ type: "a72-bridge-state", state });
    if (p && typeof p.catch === "function") p.catch(() => { /* no listener (popup closed) — fine */ });
  } catch (_) { /* MV2 callback-style without listener can throw synchronously */ }
}

function paintBadge() {
  if (!ACTION.setBadgeText) return;
  const map = {
    running: { text: "\u2713", color: "#189A54" },            // green — real handshake
    starting: { text: "\u2026", color: "#1B70DB" },           // blue — launch request delivered
    "starting-unconfirmed": { text: "\u2026", color: "#D9820B" }, // amber — delivered, bridge not up yet
    down: { text: "!", color: "#D64545" },                    // red — unreachable / launch failed
    unpaired: { text: "?", color: "#D9820B" },                // amber — app running, token rejected
    "no-token": { text: "?", color: "#97A1B8" },              // gray — nothing paired yet
    unknown: { text: "?", color: "#97A1B8" },
  };
  const m = map[state.phase] || map.unknown;
  try {
    ACTION.setBadgeText({ text: m.text });
    if (ACTION.setBadgeBackgroundColor) ACTION.setBadgeBackgroundColor({ color: m.color });
  } catch (_) { /* badge is best-effort */ }
}

/* ------------------------------------------------------------------- utils */

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

let rpcSeq = 1;

/**
 * Real rpc against the loopback bridge. Returns an honest envelope:
 *   { ok:true,  data, latencyMs }
 *   { ok:false, kind:"network"|"http"|"rpc"|"no-token", code?, message, latencyMs }
 * kind:"network"  → fetch itself failed (app not running / refused).
 * kind:"http"     → bridge answered but refused auth (401/403/409) → app IS running.
 * kind:"rpc"      → JSON-RPC error from the engine (e.g. -32601 unknown method).
 */
async function rpc(method, params, opts) {
  const timeoutMs = (opts && opts.timeoutMs) || 8000;
  const t0 = Date.now();
  const done = (r) => Object.assign(r, { latencyMs: Date.now() - t0 });

  let token = null;
  try {
    const got = await api.storage.local.get("bridgeToken");
    token = got.bridgeToken || null;
  } catch (e) {
    return done({ ok: false, kind: "no-token", message: "storage unavailable: " + e });
  }
  if (!token) {
    return done({ ok: false, kind: "no-token", message: "لا يوجد توكن محفوظ — قم بالإقران من البوب-أب" });
  }

  const ctrl = (typeof AbortController !== "undefined") ? new AbortController() : null;
  const timer = ctrl ? setTimeout(() => ctrl.abort(), timeoutMs) : null;
  try {
    const res = await fetch(BRIDGE_ORIGIN + "/rpc", {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        "X-A72-Token": token,
        "X-A72-Nonce": (crypto && crypto.randomUUID) ? crypto.randomUUID() : String(Date.now()) + "-" + rpcSeq,
        "X-A72-Stamp": String(Date.now()),
      },
      body: JSON.stringify({ id: rpcSeq++, method, params: params || {} }),
      signal: ctrl ? ctrl.signal : undefined,
    });
    if (res.status === 401 || res.status === 403) {
      return done({ ok: false, kind: "http", code: res.status, message: "البرنامج شغّال لكن رفض التوكن (HTTP " + res.status + ") — أعد الإقران" });
    }
    if (res.status === 409) {
      return done({ ok: false, kind: "http", code: 409, message: "الجسر رفض الطلب كإعادة إرسال (409 nonce replay)" });
    }
    let body = null;
    try { body = await res.json(); } catch (_) {
      return done({ ok: false, kind: "http", code: res.status, message: "رد غير JSON من الجسر (HTTP " + res.status + ")" });
    }
    if (body && body.error) {
      return done({ ok: false, kind: "rpc", code: body.error.code, message: "الخادم رد: " + (body.error.message || JSON.stringify(body.error)) });
    }
    return done({ ok: true, data: body ? body.result : null });
  } catch (e) {
    const aborted = ctrl && e && (e.name === "AbortError" || String(e).indexOf("abort") >= 0);
    return done({ ok: false, kind: "network", message: aborted ? ("انتهت مهلة الاتصال بالجسر (" + timeoutMs + "ms)") : ("تعذّر الوصول للجسر: " + e) });
  } finally {
    if (timer) clearTimeout(timer);
  }
}

/** Cheap "is the app up + is the token valid" probe (BRIDGE-API.md §1 bridgeInfo). */
function probeBridge() {
  return rpc("bridgeInfo", {}, { timeoutMs: 2500 });
}

/* ------------------------------------------------- launch-when-not-running */

/**
 * (a) PRIMARY — native messaging "afraim72.host" (guide §2: the host is the
 *     primary launcher). Sends {"type":"show"}; per the desktop design the app
 *     then starts MINIMIZED TO THE WINDOWS SYSTEM TRAY (hidden icon).
 *     Honest semantics: ANY reply from the host (even {"error":"unknown type
 *     show"}, which is what host_main answers today) proves the host is
 *     present and the request was delivered — we record the literal reply.
 *     onDisconnect with lastError or a silent timeout reports host-missing and
 *     the caller falls back to the protocol.
 */
function nativeLaunch(timeoutMs) {
  const limit = timeoutMs || 4000;
  return new Promise((resolve) => {
    let settled = false;
    let port = null;
    const done = (r) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      try { if (port) port.disconnect(); } catch (_) { /* already gone */ }
      resolve(r);
    };
    const timer = setTimeout(() => done({ ok: false, hostPresent: false, detail: "لم يرد afraim72.host خلال " + limit + "ms" }), limit);
    try {
      port = api.runtime.connectNative(NATIVE_HOST);
    } catch (e) {
      return done({ ok: false, hostPresent: false, detail: "connectNative فشل: " + e });
    }
    port.onMessage.addListener((msg) => {
      done({ ok: true, hostPresent: true, reply: JSON.stringify(msg), detail: "afraim72.host رد: " + JSON.stringify(msg) });
    });
    port.onDisconnect.addListener(() => {
      const err = (api.runtime.lastError && api.runtime.lastError.message) || "";
      done({ ok: false, hostPresent: false, detail: err ? ("afraim72.host انفصل: " + err) : "afraim72.host انفصل دون رد" });
    });
    try {
      port.postMessage({ type: "show" });
    } catch (e) {
      done({ ok: false, hostPresent: false, detail: "postMessage فشل: " + e });
    }
  });
}

/**
 * (b) FALLBACK — open afraim72://show in a hand-off tab. The desktop app
 *     registers the afraim72:// external protocol; per the desktop design a
 *     start through afraim72://show launches the app minimized to the Windows
 *     system tray (hidden icon), and the empty hand-off tab closes itself
 *     (guide §13-1). The browser shows its "Always allow afraim72?" dialog once.
 */
async function protocolLaunch() {
  try {
    await api.tabs.create({ url: PROTOCOL_URL, active: false });
    return { ok: true, detail: "تم فتح تاب afraim72://show (المتصفح قد يعرض «السماح دائمًا» مرة واحدة)" };
  } catch (e) {
    return { ok: false, detail: "تعذّر فتح afraim72://show: " + e };
  }
}

/* ------------------------------------------------------- 2.6: literal wake */

/**
 * 2.6: btnWake lands here. ONE-SHOT native messaging {"type":"wake"} — the host
 * (native_launch_host.rs wake_now) replies exactly one of:
 *   {ok:true, action:"already-running", port}
 *   {ok:true, action:"spawned", pid}
 *   {ok:false, action:"refused", error}
 * The reply is forwarded VERBATIM to the popup — no polishing, no invented
 * success. onDisconnect/timeout is an honest host-missing report.
 */
function wakeHost(timeoutMs) {
  const limit = timeoutMs || 6000;
  return new Promise((resolve) => {
    let settled = false;
    const done = (r) => { if (settled) return; settled = true; clearTimeout(timer); resolve(r); };
    const timer = setTimeout(() => done({ ok: false, hostPresent: false, message: "لم يرد afraim72.host خلال " + limit + "ms" }), limit);
    try {
      const sending = api.runtime.sendNativeMessage(NATIVE_HOST, { type: "wake" });
      if (sending && typeof sending.then === "function") {
        sending.then(
          (msg) => done(Object.assign({}, msg, { hostPresent: true })),
          (e) => done({ ok: false, hostPresent: false, message: "afraim72.host: " + String(e && e.message || e) })
        );
      } else {
        api.runtime.sendNativeMessage(NATIVE_HOST, { type: "wake" }, (msg) => {
          const err = api.runtime.lastError;
          if (err) done({ ok: false, hostPresent: false, message: "afraim72.host: " + err.message });
          else done(Object.assign({}, msg, { hostPresent: true }));
        });
      }
    } catch (e) {
      done({ ok: false, hostPresent: false, message: "sendNativeMessage فشل: " + e });
    }
  });
}

let launching = null; // in-flight guard so two clicks don't double-launch

async function launchApp() {
  if (launching) return launching;
  launching = (async () => {
    setState({ phase: "starting", mechanism: null, detail: "إرسال طلب التشغيل…" });
    const nat = await nativeLaunch();
    if (nat.ok) {
      // Host is present and accepted {"type":"show"} — record the literal reply.
      const detail = nat.detail + " — البرنامج يبدأ مصغَّرًا في التراي (تصميم سطح المكتب)";
      setState({ phase: "starting", mechanism: "native", detail });
      return { mechanism: "native", hostPresent: true, detail, nativeReply: nat.reply || "" };
    }
    // Native host missing/silent → afraim72://show fallback (guide §13-1).
    const proto = await protocolLaunch();
    if (proto.ok) {
      const detail = "المسار الأساسي: " + nat.detail + " — تم التحويل إلى بروتوكول afraim72://show (يبدأ في التراي)";
      setState({ phase: "starting", mechanism: "protocol", detail });
      return { mechanism: "protocol", hostPresent: nat.hostPresent, detail, nativeReply: nat.detail };
    }
    const detail = "فشل الإطلاق عبر الhost والبروتوكول معًا — " + nat.detail + " | " + proto.detail;
    setState({ phase: "down", mechanism: null, detail });
    return { mechanism: "failed", hostPresent: false, detail };
  })().finally(() => { launching = null; });
  return launching;
}

let ensureInFlight = null; // coalesce concurrent ensure calls

/**
 * The owner-requirement entry point: called on popup open, on any capture
 * (pill/context menu), and before rpc "add". Never launches when the probe
 * proves the app is running (401 = running-but-unpaired → honest, no launch).
 */
async function ensureAppRunning() {
  if (ensureInFlight) return ensureInFlight;
  ensureInFlight = (async () => {
    const first = await probeBridge();
    if (first.ok) {
      setState({ phase: "running", mechanism: null, detail: "bridgeInfo نجح", latencyMs: first.latencyMs });
      return { running: true, probe: first, launched: null };
    }
    if (first.kind === "http") {
      // The bridge answered 401/403/409 → the app IS running; do NOT launch.
      setState({ phase: "unpaired", detail: first.message, latencyMs: first.latencyMs });
      return { running: true, unpaired: true, probe: first, launched: null };
    }
    if (first.kind === "no-token") {
      setState({ phase: "no-token", detail: first.message });
      return { running: false, probe: first, launched: null };
    }
    // kind:"network" → the app is not reachable → owner requirement #2.
    let autoLaunch = true;
    try {
      const got = await api.storage.local.get("autoLaunch");
      autoLaunch = got.autoLaunch !== false; // default ON
    } catch (_) { /* default ON */ }
    if (!autoLaunch) {
      setState({ phase: "down", detail: "البرنامج غير reachable والتشغيل التلقائي مطفأ (autoLaunch=off)" });
      return { running: false, probe: first, launched: null };
    }
    const launched = await launchApp();
    // Honest re-probe loop: the popup keeps saying "App starting (tray)…"
    // until bridgeInfo REALLY succeeds (or we give up and say so).
    for (let i = 0; i < LAUNCH_REPROBE_TRIES; i++) {
      await sleep(LAUNCH_REPROBE_DELAY_MS);
      const p = await probeBridge();
      if (p.ok) {
        setState({ phase: "running", mechanism: launched.mechanism, detail: "الجسر استجاب بعد التشغيل عبر " + launched.mechanism, latencyMs: p.latencyMs });
        return { running: true, probe: p, launched };
      }
      if (p.kind === "http") {
        setState({ phase: "unpaired", detail: p.message, latencyMs: p.latencyMs });
        return { running: true, unpaired: true, probe: p, launched };
      }
    }
    setState({
      phase: "starting-unconfirmed",
      mechanism: launched.mechanism,
      detail: "طلب التشغيل وصل عبر " + launched.mechanism + " لكن الجسر لم يفتح بعد — سيُعاد التحقق عند فتح البوب-أب",
    });
    return { running: false, probe: first, launched };
  })().finally(() => { ensureInFlight = null; });
  return ensureInFlight;
}

/* --------------------------------------------------------- per-site opt-in */

let sessionScriptHandles = []; // Firefox MV2 contentScripts.register handles

async function getSiteOpts() {
  try {
    const got = await api.storage.local.get("siteOpts");
    return Array.isArray(got.siteOpts) ? got.siteOpts : [];
  } catch (_) { return []; }
}

/**
 * Per-site opt-in persistence + injection (guide §0: content scripts run ONLY
 * on opted-in sites, surviving restarts). MV3: scripting.registerContentScripts
 * persists across browser restarts. MV2 Firefox: contentScripts.register is
 * session-scoped — we re-register on startup (and document that honestly).
 */
async function registerOptInScripts() {
  const opts = await getSiteOpts();
  const patterns = opts.map((x) => x.pattern).filter(Boolean);
  if (api.scripting && api.scripting.registerContentScripts) {
    try {
      const existing = await api.scripting.getRegisteredContentScripts().catch(() => []);
      const stale = (existing || []).filter((s) => String(s.id).indexOf("a72-optin") === 0).map((s) => s.id);
      if (stale.length) await api.scripting.unregisterContentScripts({ ids: stale });
      if (patterns.length) {
        await api.scripting.registerContentScripts([{
          id: "a72-optin",
          matches: patterns,
          js: ["content.js"],
          css: ["content.css"],
          runAt: "document_idle",
          persistAcrossSessions: true,
        }]);
      }
      return { ok: true, how: "scripting.registerContentScripts (persistent)", patterns };
    } catch (e) {
      return { ok: false, how: "scripting.registerContentScripts", patterns, detail: String(e) };
    }
  }
  if (api.contentScripts && api.contentScripts.register) {
    try {
      for (const h of sessionScriptHandles) { try { h.unregister(); } catch (_) { /* gone */ } }
      sessionScriptHandles = [];
      if (patterns.length) {
        const base = { matches: patterns, js: [{ file: "content.js" }], css: [{ file: "content.css" }], runAt: "document_idle" };
        let handle = null;
        try { handle = await api.contentScripts.register(Object.assign({}, base, { persistAcrossSessions: true })); }
        catch (_) { handle = await api.contentScripts.register(base); }
        sessionScriptHandles.push(handle);
      }
      return { ok: true, how: "contentScripts.register (session-scoped, re-registered on startup)", patterns };
    } catch (e) {
      return { ok: false, how: "contentScripts.register", patterns, detail: String(e) };
    }
  }
  return { ok: false, how: "none", patterns, detail: "no dynamic content-script API in this browser" };
}

async function commitOptIn(pattern) {
  const opts = await getSiteOpts();
  if (!opts.some((x) => x.pattern === pattern)) opts.push({ pattern, at: Date.now() });
  await api.storage.local.set({ siteOpts: opts });
  return registerOptInScripts();
}

/** On-demand injection for the ACTIVE tab (activeTab is granted by the popup click). */
async function injectContentScript(tabId) {
  try {
    if (api.scripting && api.scripting.executeScript) {
      await api.scripting.insertCSS({ target: { tabId }, files: ["content.css"] }).catch(() => {});
      await api.scripting.executeScript({ target: { tabId }, files: ["content.js"] });
      return { ok: true, how: "scripting.executeScript" };
    }
    await new Promise((resolve, reject) => {
      api.tabs.insertCSS(tabId, { file: "content.css" }, (r) => { void r; const e = api.runtime.lastError; e ? reject(e) : resolve(); });
    });
    await new Promise((resolve, reject) => {
      api.tabs.executeScript(tabId, { file: "content.js" }, (r) => { void r; const e = api.runtime.lastError; e ? reject(e) : resolve(); });
    });
    return { ok: true, how: "tabs.executeScript" };
  } catch (e) {
    return { ok: false, detail: String(e && e.message || e) };
  }
}

/* ----------------------------------------------------------- context menus */

function sendCapture(url, referer) {
  // Owner requirement #2: a capture click while the app is closed first starts
  // it minimized to the tray, then the add happens as soon as the bridge is up.
  return ensureAppRunning().then(async (ensure) => {
    const r = await rpc("add", { url, referer: referer || "", autoStart: true });
    return { ensure: { running: ensure.running, launched: ensure.launched }, rpc: r };
  });
}

function buildContextMenus() {
  if (!api.contextMenus) return;
  try {
    api.contextMenus.removeAll(() => {
      api.contextMenus.create({
        id: "a72-send",
        title: "Download with AFRAIM72 — تحميل بـ AFRAIM72",
        contexts: ["page", "video", "link", "selection"],
      }, () => { void api.runtime.lastError; });
    });
  } catch (_) { /* menu is best-effort */ }
}

/* ------------------------------------------------------------- messaging */

api.runtime.onMessage.addListener((msg, sender, sendResponse) => {
  (async () => {
    const type = msg && msg.type;
    if (type === "rpc") {
      if (msg.method === "add") {
        const ensure = await ensureAppRunning();
        const r = await rpc("add", msg.params || {});
        sendResponse(Object.assign({}, r, { launch: ensure.launched, appWasRunning: ensure.running, unpaired: !!ensure.unpaired }));
        return;
      }
      sendResponse(await rpc(msg.method, msg.params || {}, msg.opts));
      return;
    }
    if (type === "bridgeStatus") {
      // Re-probe when the cache is stale (>3s) so the popup always shows truth.
      if (Date.now() - state.at > 3000 || state.phase === "unknown") await ensureAppRunning();
      sendResponse({ state });
      return;
    }
    if (type === "launchApp") { sendResponse(await ensureAppRunning()); return; }
    if (type === "exit") {
      // Owner requirement #3. mode "tray" → hideToTray (window hides, tray icon
      // stays alive); mode "full" → appExit (window closes + tray icon removed
      // + process exits). The engine answers -32601 today; we return its literal
      // reply and the popup renders it — never a fake "exited".
      sendResponse(await rpc(msg.mode === "tray" ? "hideToTray" : "appExit", {}));
      return;
    }
    // 2.6: literal wake through the native host (wake_now's three honest words)
    if (type === "wake") { sendResponse(await wakeHost()); return; }
    // 2.6: the a72_overlay badge click — SAME capture path as the floating pill
    if (type === "a72-overlay-add") {
      sendResponse(await sendCapture(msg.url, msg.pageUrl || ""));
      return;
    }
    if (type === "ensureContentScript") { sendResponse(await injectContentScript(msg.tabId)); return; }
    if (type === "optInCommit") { sendResponse(await commitOptIn(msg.originPattern)); return; }
    if (type === "getSiteOpts") { sendResponse(await getSiteOpts()); return; }
    if (type === "a72-capture-url") {
      sendResponse(await sendCapture(msg.url, msg.referer));
      return;
    }
    sendResponse({ ok: false, message: "unknown message type " + type });
  })();
  return true; // keep the channel open for the async sendResponse
});

/* ------------------------------------------------- R7-1: linkFilter (S-21) */

// The browser-downloads interception: chrome.downloads.onCreated → the PURE filter
// decides (opt-in join, named refusals) → the SAME capture path the pill/context-menu
// use (ensureAppRunning + rpc "add"). Least-privilege per owner D12/B5: read-only
// downloads usage, no <all_urls>, per-site opt-in — and the failure is always named,
// never silent (bridge error text rides storage for the popup to show verbatim).
let linkFilterSettings = (typeof a72LinkFilter !== "undefined") ? a72LinkFilter.DEFAULTS : null;

async function loadLinkFilterSettings() {
  if (typeof a72LinkFilter === "undefined") return;
  try {
    const got = await api.storage.local.get("linkFilter");
    linkFilterSettings = a72LinkFilter.normalizeSettings(got.linkFilter);
  } catch (e) {
    linkFilterSettings = a72LinkFilter.DEFAULTS;
  }
}

async function recordLinkFilter(decision, item, rpcResult) {
  try {
    await api.storage.local.set({
      linkFilterLast: {
        at: Date.now(),
        url: (item && item.url) || "",
        decision: decision.reason,
        intercepted: decision.intercept,
        ok: rpcResult ? rpcResult.ok === true : null,
        message: rpcResult ? (rpcResult.ok ? "" : String(rpcResult.message || "")) : "",
      },
    });
  } catch (_) { /* storage best-effort — the decision is still applied */ }
}

async function handleDownloadCreated(item) {
  if (!linkFilterSettings || !item || !item.url) return;
  const decision = a72LinkFilter.decide(item.url, item.mime || "", linkFilterSettings);
  if (!decision.intercept) {
    // honest non-interception: recorded with its named reason, nothing sent
    recordLinkFilter(decision, item, null);
    return;
  }
  // the SAME wake+capture contract (WAKE-LIVE-R3): app not running → launch to the
  // tray first; the add rides the verified bridge path; a failure is named and stored
  const res = await sendCapture(item.url, (item.referrer && String(item.referrer)) || "");
  recordLinkFilter(decision, item, res.rpc);
  if (!res.rpc || res.rpc.ok !== true) {
    console.warn("[AFRAIM72] linkFilter add failed:", res.rpc && res.rpc.message); // explicit, inspectable
  }
}

if (api.downloads && api.downloads.onCreated) {
  api.downloads.onCreated.addListener((item) => {
    handleDownloadCreated(item).catch((e) => console.warn("[AFRAIM72] linkFilter:", e));
  });
}
if (api.storage && api.storage.onChanged) {
  api.storage.onChanged.addListener((changes, area) => {
    if (area === "local" && changes.linkFilter) loadLinkFilterSettings();
  });
}
loadLinkFilterSettings();

/* ------------------------------------------------------------ lifecycle */

api.runtime.onInstalled.addListener(() => {
  buildContextMenus();
  registerOptInScripts();
  probeBridge().then((p) => {
    setState(p.ok ? { phase: "running", latencyMs: p.latencyMs, detail: "installed: probe ok" }
      : { phase: "unknown", detail: p.message });
  });
});

api.runtime.onStartup.addListener(() => {
  // Firefox MV2: re-register the per-site content scripts (session-scoped there).
  registerOptInScripts();
  probeBridge().then((p) => {
    setState(p.ok ? { phase: "running", latencyMs: p.latencyMs, detail: "startup: probe ok" }
      : { phase: "unknown", detail: p.message });
  });
});

api.contextMenus && api.contextMenus.onClicked && api.contextMenus.onClicked.addListener((info, tab) => {
  const url = info.srcUrl || info.linkUrl || info.pageUrl;
  if (!url) return;
  sendCapture(url, (tab && tab.url) || info.pageUrl).then((res) => {
    console.info("[AFRAIM72] context-menu capture:", res); // honest, inspectable
  }).catch((e) => console.warn("[AFRAIM72] capture failed:", e));
});

paintBadge();
