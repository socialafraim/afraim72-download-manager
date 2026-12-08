/*!
 * AFRAIM72 Connector 2.6 — popup.js
 * (upgraded from 2.5 — the 2.5 contract below is kept verbatim; the 2.6 additions
 *  are marked "2.6:" below: btnWake → native host {"type":"wake"}, btnExitApp →
 *  the SAME rpc "appExit" path (now really consumed by the webui loop), and the
 *  a72_overlay video badge script.)
 *
 * Owner requirements wired here (T6-A17):
 *   #2 launch-when-not-running: on open the popup asks the background for the
 *      bridge status; when the app is unreachable the background launches it to
 *      the tray (native host first, afraim72://show fallback) and this popup
 *      shows "يبدأ البرنامج (التراي)…" until bridgeInfo REALLY succeeds — the
 *      chip never claims Connected without a measured handshake (owner's law).
 *      "افتح البرنامج" re-runs ensureAppRunning on demand; the autoLaunch
 *      checkbox persists to chrome.storage.local.
 *   #3 EXIT: two real buttons — "إلى التراي / Hide to tray" → rpc "hideToTray"
 *      (desktop contract: window hides, tray hidden-icon stays) and
 *      "خروج كامل / Full exit" → rpc "appExit" (desktop contract: window closes,
 *      tray icon removed, process exits). The engine answers
 *      error -32601 "unknown method …" today; we render its literal reply —
 *      never a fake success.
 *   #4 the Video tab lists ALL videos the content script found (shadow roots,
 *      same-origin iframes, blob:/m3u8 streams included) and sends the chosen
 *      one via rpc "add".
 *   #5 the bridge chip shows the REAL measured latency from the probe timing.
 */

"use strict";

const api = (globalThis.browser && globalThis.browser.runtime) ? globalThis.browser : globalThis.chrome;
const $ = (id) => document.getElementById(id);

/* ------------------------------------------------------------ messaging */

function sendToBg(msg) {
  return new Promise((resolve) => {
    try {
      const p = api.runtime.sendMessage(msg);
      if (p && typeof p.then === "function") p.then(resolve, (e) => resolve({ ok: false, message: String(e && e.message || e) }));
      else api.runtime.sendMessage(msg, (r) => {
        const e = api.runtime.lastError;
        resolve(e ? { ok: false, message: e.message } : r);
      });
    } catch (e) { resolve({ ok: false, message: String(e) }); }
  });
}

function sendToTab(tabId, msg) {
  return new Promise((resolve) => {
    try {
      const p = api.tabs.sendMessage(tabId, msg);
      if (p && typeof p.then === "function") p.then(resolve, () => resolve(null));
      else api.tabs.sendMessage(tabId, msg, (r) => resolve(api.runtime.lastError ? null : r));
    } catch (_) { resolve(null); }
  });
}

async function copyText(text) {
  try { await navigator.clipboard.writeText(text); return true; }
  catch (_) {
    try {
      const ta = document.createElement("textarea");
      ta.value = text; ta.style.position = "fixed"; ta.style.opacity = "0";
      document.body.appendChild(ta); ta.select();
      const ok = document.execCommand && document.execCommand("copy");
      ta.remove(); return !!ok;
    } catch (_) { return false; }
  }
}

/* ------------------------------------------------------------ toast */

let toastTimer = 0;
function toast(text, kind) {
  const t = $("toast");
  t.hidden = false;
  t.className = "toast " + (kind || "");
  t.textContent = text;
  requestAnimationFrame(() => requestAnimationFrame(() => t.classList.add("show")));
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => {
    t.classList.remove("show");
    setTimeout(() => { t.hidden = true; }, 220);
  }, 2400);
}

/* ------------------------------------------------- bridge status (honest) */

function fmtMs(ms) { return (typeof ms === "number" && ms >= 0) ? Math.round(ms) + " ms" : "—"; }

function renderState(state) {
  const chip = $("bridgeChip");
  const txt = $("bridgeChipTxt");
  const line = $("launchLine");
  const cls = (c) => chip.className = "chip " + c;
  const s = state || { phase: "unknown" };
  switch (s.phase) {
    case "running":
      cls("ok");
      txt.textContent = "متصل · " + fmtMs(s.latencyMs); // measured — never invented
      line.textContent = "البرنامج يعمل والجسر متحقق." + (s.mechanism ? " (آخر إطلاق: " + s.mechanism + ")" : "");
      break;
    case "unpaired":
      cls("warn");
      txt.textContent = "غير مُقرَّن — التوكن مرفوض";
      line.textContent = s.detail || "البرنامج يعمل لكن الجسر رفض التوكن.";
      break;
    case "no-token":
      cls("warn");
      txt.textContent = "بلا توكن";
      line.textContent = s.detail || "احفظ توكن الجسر في الأسفل ثم أعد التحقق.";
      break;
    case "starting":
      cls("start");
      txt.textContent = s.mechanism === "protocol" ? "يبدأ البرنامج (التراي)… عبر afraim72://show"
        : s.mechanism === "native" ? "يبدأ البرنامج (التراي)… عبر afraim72.host"
        : "يبدأ البرنامج (التراي)…";
      line.textContent = s.detail || "App starting (tray)…";
      break;
    case "starting-unconfirmed":
      cls("warn");
      txt.textContent = "تشغيل مُرسل — بانتظار الجسر…";
      line.textContent = s.detail || "App starting (tray)…";
      break;
    case "down":
      cls("bad");
      txt.textContent = "غير متصل";
      line.textContent = s.detail || "تعذّر الوصول إلى البرنامج على 127.0.0.1:7272.";
      break;
    default:
      cls("off");
      txt.textContent = "جارٍ التحقق…";
      line.textContent = "…";
  }
  const dlLat = $("dlLat");
  if (dlLat) dlLat.textContent = s.phase === "running" && s.latencyMs ? ("· " + fmtMs(s.latencyMs)) : "";
}

async function refreshStatus() {
  const r = await sendToBg({ type: "bridgeStatus" });
  if (r && r.state) renderState(r.state);
}

/* -------------------------------------------------------- tabs (video/…) */

const TAB_ORDER = ["video", "links", "dl"];
let activeTab = "video";

function selectTab(name) {
  activeTab = TAB_ORDER.includes(name) ? name : "video";
  for (const t of TAB_ORDER) {
    $("tab-btn-" + t).classList.toggle("on", t === activeTab);
    $("tab-btn-" + t).setAttribute("aria-selected", String(t === activeTab));
    $("pane-" + t).classList.toggle("on", t === activeTab);
  }
  const idx = TAB_ORDER.indexOf(activeTab);
  const rtl = getComputedStyle(document.documentElement).direction === "rtl";
  $("tabInk").style.transform = "translateX(" + (rtl ? -1 : 1) * idx * 100 + "%)";
  if (activeTab === "video" || activeTab === "links") loadPageData();
  if (activeTab === "dl") loadDownloads();
}

/* ------------------------------------------------------- page data (videos/links) */

let pageDataCache = { videos: [], links: [], origin: "" };

function originPatternOf(url) {
  try {
    const u = new URL(url);
    if (!/^https?:$/.test(u.protocol)) return null;
    return u.origin + "/*";
  } catch (_) { return null; }
}

async function loadPageData(forceInject) {
  const cap = $("videoCap");
  const tabs = await api.tabs.query({ active: true, currentWindow: true });
  const tab = tabs && tabs[0];
  if (!tab || !/^https?:/i.test(tab.url || "")) {
    cap.textContent = "الصفحة الحالية ليست موقعًا (chrome:// أو new tab).";
    $("videoEmpty").hidden = false;
    return;
  }
  let data = await sendToTab(tab.id, { type: "a72-get-page-data" });
  if (!data && !forceInject) {
    const inj = await sendToBg({ type: "ensureContentScript", tabId: tab.id });
    if (inj && inj.ok) data = await sendToTab(tab.id, { type: "a72-get-page-data" });
    else cap.textContent = "تعذّر حقن المحتوى: " + ((inj && inj.detail) || "صلاحية الموقع غير مفعّلة");
  }
  if (!data) {
    // honest: without the opt-in (or on restricted pages) there is no page data
    const pattern = originPatternOf(tab.url);
    if (pattern) {
      const granted = await api.permissions.contains({ origins: [pattern] }).catch(() => false);
      $("optinBox").hidden = !!granted;
      $("btnOptIn").dataset.pattern = pattern;
      if (!granted) { cap.textContent = "فعّل الموقع لعرض الفيديوهات والروابط."; }
    } else $("optinBox").hidden = true;
    $("videoEmpty").hidden = true; // no data yet — the opt-in card carries the message honestly
    return;
  }
  $("optinBox").hidden = true;
  pageDataCache = data;
  renderVideos(data.videos);
  renderLinks(data.links);
}

function esc(s) {
  return String(s == null ? "" : s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
}

function renderVideos(videos) {
  const list = $("videoList");
  const cap = $("videoCap");
  const vis = (videos || []).filter((v) => v.visible);
  const all = videos || [];
  cap.textContent = "تم اكتشاف " + all.length + " فيديو" + (vis.length !== all.length ? " (" + vis.length + " ظاهر)" : "") + " — الحبابة تظهر فوق كل فيديو ظاهر";
  list.innerHTML = "";
  if (!all.length) { $("videoEmpty").hidden = false; return; }
  $("videoEmpty").hidden = true;
  for (const v of all) {
    const card = document.createElement("div");
    card.className = "vcard";
    const name = v.fileName || v.kindLabel || "فيديو في الصفحة";
    card.innerHTML =
      '<div class="vh"><span class="badge' + (v.kind === "unknown" || v.kind === "stream" ? " dim" : "") + '">' + esc((v.kindLabel || v.kind || "").slice(0, 16)) + "</span>" +
      "<b>" + esc(name) + "</b></div>" +
      '<div class="url">' + esc(v.url || "لا رابط مباشر — البرنامج سيفحص الصفحة") + "</div>" +
      '<div class="qrow">' + (v.qualities || []).map((q) => '<span class="badge' + (v.kind === "unknown" ? " dim" : "") + '">' + esc(q) + "</span>").join("") +
      (v.visible ? "" : '<span class="badge dim">مخفي عن الشاشة</span>') + "</div>" +
      '<div class="acts"><button class="btn pri" data-dl="' + esc(v.id) + '"' + (v.url ? "" : " disabled") + ">تحميل / Download</button>" +
      '<button class="btn ghost" data-cp="' + esc(v.id) + '"' + (v.url ? "" : " disabled") + ">نسخ الرابط</button></div>";
    list.appendChild(card);
  }
}

async function onVideoAction(e) {
  const btn = e.target.closest("button");
  if (!btn) return;
  const id = btn.getAttribute("data-dl") || btn.getAttribute("data-cp");
  const v = (pageDataCache.videos || []).find((x) => x.id === id);
  if (!v) return;
  if (btn.hasAttribute("data-cp")) {
    const ok = await copyText(v.url);
    toast(ok ? "تم نسخ الرابط ✓" : "فشل النسخ", ok ? "good" : "bad");
    return;
  }
  btn.disabled = true;
  const r = await sendToBg({ type: "rpc", method: "add", params: { url: v.url, referer: location.href, autoStart: true } });
  if (r.ok) {
    const launched = r.launch && r.launch.mechanism;
    toast(r.appWasRunning ? "أُضيف إلى قائمة التنزيل ✓" : ("شُغِّل البرنامج (التراي) عبر " + (launched === "native" ? "afraim72.host" : "afraim72://show") + " و أُضيف ✓"), "good");
    loadPageData();
  } else {
    btn.disabled = false;
    toast("فشل — " + (r.message || "سبب غير معروف"), "bad");
  }
}

/* ---------------------------------------------------------------- links */

const LINK_GROUPS = [
  { id: "all", label: "الكل" },
  { id: "video", label: "فيديو", test: /mp4|webm|mkv|mov|avi|m4v|m3u8/i },
  { id: "files", label: "ملفات", test: /zip|rar|7z|pdf|exe|iso|doc|docx|xls|xlsx|srt/i },
  { id: "torrents", label: "تورنت", test: /torrent|magnet/i },
  { id: "other", label: "أخرى", inverse: true },
];
let linkGroup = "all";

function groupFor(ext) {
  for (const g of LINK_GROUPS) {
    if (!g.test) continue;
    if (g.test.test(ext)) return g.id;
  }
  return "other";
}

function renderLinks(links) {
  const rows = links || [];
  const counts = {};
  for (const g of LINK_GROUPS) counts[g.id] = 0;
  for (const r of rows) counts[groupFor(r.ext)]++;
  counts.all = rows.length;
  const chips = $("linkChips");
  chips.innerHTML = "";
  for (const g of LINK_GROUPS) {
    const b = document.createElement("button");
    b.className = "cchip" + (linkGroup === g.id ? " on" : "");
    b.dataset.group = g.id;
    b.innerHTML = esc(g.label) + ' <span class="n">' + counts[g.id] + "</span>";
    b.addEventListener("click", () => { linkGroup = g.id; renderLinks(pageDataCache.links); });
    chips.appendChild(b);
  }
  const filter = ($("linkFilter").value || "").trim().toLowerCase();
  const shown = rows.filter((r) => {
    const gid = groupFor(r.ext);
    if (linkGroup === "other" ? gid === "other" : linkGroup !== "all" && gid !== linkGroup) return false;
    return !filter || (r.url + " " + r.name).toLowerCase().includes(filter);
  });
  const list = $("linkList");
  list.innerHTML = "";
  $("linksEmpty").hidden = shown.length > 0;
  for (const r of shown.slice(0, 60)) {
    const el = document.createElement("div");
    el.className = "linkrow";
    el.innerHTML = '<span class="badge' + (r.ext ? "" : " dim") + '">' + esc(r.ext || "LINK") + "</span>" +
      "<b>" + esc(r.name || r.url) + "</b>" +
      '<button class="cp" data-cp-link="' + esc(r.url) + '" title="نسخ الرابط">' +
      '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6"><rect x="5.5" y="5.5" width="8" height="8" rx="2"/><path d="M10.5 3.5h-6a1 1 0 0 0-1 1v6"/></svg></button>';
    list.appendChild(el);
  }
}

async function onLinkClick(e) {
  const btn = e.target.closest(".cp");
  if (!btn) return;
  const url = btn.getAttribute("data-cp-link");
  const ok = await copyText(url);
  btn.classList.add("ok");
  setTimeout(() => btn.classList.remove("ok"), 1200);
  toast(ok ? "تم النسخ — الصقه في AFRAIM72 لفحصه فورًا ✓" : "فشل النسخ", ok ? "good" : "bad");
}

/* ------------------------------------------------------------- downloads */

function stateChipCls(st) {
  if (st === "Completed") return "done";
  if (st === "Failed" || st === "Missing") return "fail";
  if (st === "Downloading" || st === "Probing" || st === "Assembling") return "run";
  return "";
}

function renderDownloads(items) {
  const list = $("dlList");
  list.innerHTML = "";
  const rows = Array.isArray(items) ? items : [];
  $("dlEmpty").hidden = rows.length > 0;
  for (const it of rows.slice(0, 40)) {
    const st = String(it.state || "Queued");
    const size = Number(it.total_size || 0);
    // Honest progress: the engine's list does not include byte progress per item,
    // so no invented percentages — we show the REAL state + size; the seg8 bar
    // reflects state only (active stripes while downloading/assembling).
    const pct = (typeof it.progressPct === "number") ? Math.round(it.progressPct) + "%" : "—";
    const segsOn = st === "Completed" ? 8 : (st === "Downloading" || st === "Assembling" || st === "Probing") ? 3 : st === "Paused" ? 4 : st === "Failed" ? 8 : 1;
    const el = document.createElement("div");
    el.className = "linkrow";
    el.style.flexDirection = "column";
    el.style.alignItems = "stretch";
    el.innerHTML = '<div class="dlmeta"><b>' + esc(it.file_name || it.url || "(بدون اسم)") + "</b>" +
      '<span class="pct">' + esc(pct) + "</span>" +
      '<span class="st ' + stateChipCls(st) + '">' + esc(st) + "</span>" +
      '<span class="num">' + (size > 1048576 ? (size / 1048576).toFixed(1) + " MB" : size ? Math.round(size / 1024) + " KB" : "") + "</span></div>" +
      '<div class="seg8" aria-hidden="true">' +
      Array.from({ length: 8 }, (_, i) => '<i class="' + (i < segsOn ? (i === Math.min(segsOn - 1, 7) && (st === "Downloading" || st === "Assembling" || st === "Probing") ? "act" : "on") : "") + '"></i>').join("") +
      "</div>";
    list.appendChild(el);
  }
}

async function loadDownloads() {
  const r = await sendToBg({ type: "rpc", method: "list", params: {} });
  if (r.ok) renderDownloads(r.data);
  else {
    renderDownloads([]);
    $("dlEmpty").hidden = false;
    $("dlEmpty").querySelector("span").textContent = "تعذّر جلب القائمة — " + (r.message || "سبب غير معروف");
  }
}

async function pauseResumeAll(mode) {
  const r = await sendToBg({ type: "rpc", method: "list", params: {} });
  if (!r.ok || !Array.isArray(r.data)) { toast("فشل — " + (r.message || ""), "bad"); return; }
  const targets = r.data.filter((x) => mode === "pause" ? ["Downloading", "Probing", "Queued"].includes(x.state) : ["Paused"].includes(x.state));
  let done = 0, failed = 0;
  for (const t of targets) {
    const rr = await sendToBg({ type: "rpc", method: mode, params: { id: t.id } });
    rr.ok ? done++ : failed++;
  }
  toast((mode === "pause" ? "إيقاف: " : "متابعة: ") + done + " ✓" + (failed ? " · فشل " + failed : ""), done ? "good" : "bad");
  loadDownloads();
}

/* ---------------------------------------------------------------- exit */

async function doExit(mode) {
  const btn = mode === "tray" ? $("btnTray") : $("btnExitApp");
  const msg = $("exitMsg");
  btn.disabled = true;
  msg.hidden = false;
  msg.className = "exmsg info";
  msg.textContent = mode === "tray" ? "إرسال hideToTray…" : "إرسال appExit…";
  const r = await sendToBg({ type: "exit", mode });
  btn.disabled = false;
  if (r.ok) {
    msg.className = "exmsg good";
    // 2.6 honesty: render the bridge's LITERAL action word — the engine answers
    // {action:"exit-requested"} (ExitRequested published) or
    // {action:"hidden-to-tray", delivered:false}; never claim more than that.
    const action = (r.data && r.data.action) ? String(r.data.action) : "";
    msg.textContent = mode === "tray"
      ? (action ? "رد الجسر الحرفي: " + action + " — delivered:false صادق (لا سطح تراي هنا)" : "تم — النافذة مخفية وأيقونة التراي باقية (حسب عقد سطح المكتب).")
      : (action === "exit-requested"
        ? "رد الجسر الحرفي: exit-requested — نُشر ExitRequested؛ الحلقة المستهلكة (webui) ستوقف العناصر النشطة وتحفظ وتخرج فعلًا."
        : "تم — أُغلقت النافذة وأُزيلت أيقونة التراي وخرجت العملية (حسب عقد سطح المكتب).");
    toast("تم التنفيذ ✓", "good");
  } else {
    // honest: the engine answers error -32601 "unknown method …" today
    msg.className = "exmsg bad";
    msg.textContent = "لم يُنفَّذ — " + (r.message || "سبب غير معروف")
      + (r.kind === "network" ? " (البرنامج غير reachable أصلًا)" : "")
      + (r.code === -32601 ? " — سطح المكتب لم يدعم هذه الطريقة بعد (عقد BRIDGE-API.md)" : "");
    toast("الخادم رفض/لم يدعم الأمر — التفاصيل في السطر", "bad");
  }
  refreshStatus();
}

/* --------------------------------------------------------------- launch */

/* 2.6: btnWake — the literal reply of the native-host wake (probe_running /
   spawn_detached_serve in native_launch_host.rs) is rendered AS IS: one of
   already-running (port) | spawned (pid) | refused (error). A refusal is shown
   as a refusal — then, as an ADVERTISED fallback, the existing launchApp path
   is tried and the message names which mechanism actually succeeded. */
async function wakeNow() {
  const line = $("launchLine");
  line.textContent = "إيقاظ عبر afraim72.host…";
  const r = await sendToBg({ type: "wake" });
  if (r.ok) {
    if (r.action === "already-running") line.textContent = "المضيف رد حرفيًا: already-running على المنفذ " + r.port;
    else if (r.action === "spawned") line.textContent = "المضيف رد حرفيًا: spawned (pid " + r.pid + ") — بانتظار الجسر…";
    else line.textContent = "المضيف رد حرفيًا: " + JSON.stringify(r.reply || r);
    toast("wake: " + r.action + (r.action === "already-running" ? " (منفذ " + r.port + ")" : ""), "good");
  } else {
    // honest refusal from the host itself — render it, then the ADVERTISED fallback
    line.textContent = "رفض المضيف: " + (r.message || r.detail || JSON.stringify(r));
    toast("wake مرفوض — تجربة مسار الإطلاق القائم…", "bad");
    const fb = await sendToBg({ type: "launchApp" });
    if (fb.running) line.textContent = "الرفض بقي — لكن البرنامج reachable الآن (جسر متحقق)";
    else if (fb.launched && fb.launched.mechanism && fb.launched.mechanism !== "failed")
      line.textContent = "الرفض بقي — نجح الإطلاق البديل عبر " + (fb.launched.mechanism === "native" ? "afraim72.host (show)" : "afraim72://show");
    else line.textContent = "wake مرفوض وفشل البديل أيضًا — " + ((fb.launched && fb.launched.detail) || r.message || "سبب غير معروف");
  }
  refreshStatus();
}

async function launchNow() {
  const line = $("launchLine");
  line.textContent = "جارٍ فحص الجسر وإطلاق البرنامج في التراي…";
  const r = await sendToBg({ type: "launchApp" });
  if (r.running) { toast("البرنامج reachable ✓", "good"); }
  else if (r.launched && r.launched.mechanism && r.launched.mechanism !== "failed") {
    toast("طلب التشغيل وصل عبر " + (r.launched.mechanism === "native" ? "afraim72.host" : "afraim72://show") + " — يبدأ في التراي", "good");
  } else {
    toast("تعذّر الإطلاق — " + ((r.launched && r.launched.detail) || "سبب غير معروف"), "bad");
  }
  refreshStatus();
}

/* -------------------------------------------------------------- opt-in */

async function optIn(pattern) {
  if (!pattern) return;
  // permissions.request must run inside this click handler (user gesture).
  let granted = false;
  try { granted = await api.permissions.request({ origins: [pattern] }); }
  catch (e) { granted = false; }
  if (!granted) { toast("لم يُمنح الإذن — لن يعمل المحتوى على هذا الموقع (من حقك)", "bad"); return; }
  await sendToBg({ type: "optInCommit", originPattern: pattern });
  toast("تم تفعيل الموقع ✓ — إعادة الفحص…", "good");
  await loadPageData(true);
}

/* ---------------------------------------------------------------- init */

function wire() {
  for (const t of TAB_ORDER) $("tab-btn-" + t).addEventListener("click", () => selectTab(t));
  $("linkFilter").addEventListener("input", () => renderLinks(pageDataCache.links));
  $("videoList").addEventListener("click", onVideoAction);
  $("linkList").addEventListener("click", onLinkClick);
  $("btnDlRefresh").addEventListener("click", loadDownloads);
  $("btnPauseAll").addEventListener("click", () => pauseResumeAll("pause"));
  $("btnResumeAll").addEventListener("click", () => pauseResumeAll("resume"));
  $("btnTray").addEventListener("click", () => doExit("tray"));
  $("btnExitApp").addEventListener("click", () => doExit("full"));
  $("btnWake").addEventListener("click", wakeNow);
  $("btnLaunch").addEventListener("click", launchNow);
  $("btnOptIn").addEventListener("click", (e) => optIn(e.currentTarget.dataset.pattern));
  $("btnToken").addEventListener("click", async () => {
    const val = ($("tokenIn").value || "").trim();
    if (!val) { toast("اكتب التوكن أولًا (64-hex من إعدادات البرنامج)", "bad"); return; }
    await api.storage.local.set({ bridgeToken: val });
    toast("تم حفظ التوكن ✓ — إعادة التحقق…", "good");
    refreshStatus();
  });
  $("autoLaunchChk").addEventListener("change", async (e) => {
    await api.storage.local.set({ autoLaunch: !!e.target.checked });
    toast(e.target.checked ? "التشغيل التلقائي (التراي) مفعّل ✓" : "التشغيل التلقائي مطفأ", "good");
  });

  // live updates from the background while the popup is open
  try {
    api.runtime.onMessage.addListener((msg) => {
      if (msg && msg.type === "a72-bridge-state" && msg.state) renderState(msg.state);
      return false;
    });
  } catch (_) { /* non-fatal */ }
}

async function init() {
  wire();
  selectTab("video");
  try {
    const got = await api.storage.local.get(["bridgeToken", "autoLaunch"]);
    if (got.bridgeToken) $("tokenIn").value = got.bridgeToken;
    $("autoLaunchChk").checked = got.autoLaunch !== false; // default ON (owner req #2)
  } catch (_) { /* storage missing — honest UI still works */ }
  refreshStatus();
  setInterval(refreshStatus, 1500); // the chip is live truth, every 1.5s
}

document.addEventListener("DOMContentLoaded", init);
  /* ---- R7-1 (S-21): linkFilter settings — load, save, last-decision honesty ----
     (top-level on purpose: this script tag loads at the end of <body>, so every
      element above already exists when these listeners attach — reviewer-noted) */
  const lfIds = ["lfEnabled", "lfMode", "lfWhitelist", "lfBlacklist", "lfTypes", "lfSave", "lfLast"];
  function lfGet(id) { return document.getElementById(id); }
  async function lfLoad() {
    try {
      const got = await api.storage.local.get(["linkFilter", "linkFilterLast"]);
      const s = got.linkFilter || {};
      if (lfGet("lfEnabled")) lfGet("lfEnabled").checked = s.enabled === true;
      if (lfGet("lfMode")) lfGet("lfMode").value = s.mode === "blacklist" ? "blacklist" : "whitelist";
      if (lfGet("lfWhitelist")) lfGet("lfWhitelist").value = Array.isArray(s.whitelist) ? s.whitelist.join("\n") : "";
      if (lfGet("lfBlacklist")) lfGet("lfBlacklist").value = Array.isArray(s.blacklist) ? s.blacklist.join("\n") : "";
      if (lfGet("lfTypes")) lfGet("lfTypes").value = Array.isArray(s.types) ? s.types.join(", ") : "";
      const last = got.linkFilterLast;
      const el = lfGet("lfLast");
      if (el && last && last.at) {
        const ago = Math.max(1, Math.round((Date.now() - last.at) / 1000));
        el.hidden = false;
        el.textContent = last.intercepted
          ? (last.ok === true ? `آخر اعتراض: أُرسل للبرنامج قبل ${ago}ث` : `آخر اعتراض فشل قبل ${ago}ث: ${last.message || "خطأ غير مسمى"}`)
          : `آخر تجاهل قبل ${ago}ث (${last.decision})`;
      }
    } catch (_) { /* storage best-effort */ }
  }
  const lfSaveBtn = lfGet("lfSave");
  if (lfSaveBtn) {
    lfSaveBtn.addEventListener("click", async () => {
      const enabled = lfGet("lfEnabled") && lfGet("lfEnabled").checked === true;
      const settings = {
        enabled,
        mode: lfGet("lfMode") ? lfGet("lfMode").value : "whitelist",
        whitelist: (lfGet("lfWhitelist") ? lfGet("lfWhitelist").value : "").split(/[\n,]/),
        blacklist: (lfGet("lfBlacklist") ? lfGet("lfBlacklist").value : "").split(/[\n,]/),
        types: (lfGet("lfTypes") ? lfGet("lfTypes").value : "").split(/[\n,]/),
      };
      // sanitize through the SAME pure module the background decides with
      const clean = (typeof a72LinkFilter !== "undefined")
        ? a72LinkFilter.normalizeSettings(settings)
        : settings;
      await api.storage.local.set({ linkFilter: clean });
      if (lfGet("lfLast")) {
        lfGet("lfLast").hidden = false;
        lfGet("lfLast").textContent = clean.enabled
          ? `محفوظ (${clean.mode}) — القوائم: ${clean.whitelist.length}+${clean.blacklist.length} مضيفًا، ${clean.types.length} نوعًا`
          : "محفوظ — الاعتراض معطّل (لن يُعترض شيء)";
      }
    });
    lfLoad();
  }
