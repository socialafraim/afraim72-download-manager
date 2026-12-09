/* ================= AFRAIM72 — bridge-real.js (T6-A16) =================
   Real engine adapter: every visible control either
     A) calls the REAL engine over POST /rpc (methods: list/state/add/pause/
        resume/retry/remove/probe/probeLinks/settings/openFile/openFolder),
     B) keeps working as REAL kit-local UI state (theme/language/search/filter/
        layout/clipboard/minimize), or
     C) reports honestly that the engine/desktop function is not available in
        this session. NOTHING is faked: no invented sizes, no fake toasts.

   Polls GET /rpc "state" (fallback GET /api/state) every 800 ms, maps the real
   engine item {id,file_name,folder,category,state,total_size,seg[],in_flight,
   url,error,...} into the kit's item shape and paints through the kit's own
   renderer (renderDashboard / renderCatBars / statChip / drawGraph ...).
   ===================================================================== */
(function(){
"use strict";
if (window.__A72_BRIDGE__) return;           /* idempotent — safe to inline twice */
window.__A72_BRIDGE__ = true;

/* ---------- tiny utils ---------- */
var GEV = (0, eval);                          /* indirect eval -> global scope (kit's top-level let/const live there) */
function G(expr){ try { return GEV(expr); } catch(e){ return undefined; } }
function Gset(expr){ try { GEV(expr); return true; } catch(e){ return false; } }
function q(s, r){ try { return (r||document).querySelector(s); } catch(e){ return null; } }
function qa(s, r){ try { return Array.prototype.slice.call((r||document).querySelectorAll(s)); } catch(e){ return []; } }
function esc(t){ return String(t).replace(/&/g,"&amp;").replace(/</g,"&lt;"); }
var KB=1024, MB=1024*KB, GB=1024*MB;
function fmtSize(b){
  b = +b||0;
  if (b >= GB) return (b/GB).toFixed(2)+" GB";
  if (b >= MB) return ((b/MB)>=100||Number.isInteger(b/MB)? (b/MB).toFixed(0) : (b/MB).toFixed(1))+" MB";
  return Math.round(b/KB)+" KB";
}
function isAr(){
  var app = q("#app");
  if (app && app.getAttribute("dir")==="rtl") return true;
  return ((document.documentElement.getAttribute("lang")||"").toLowerCase().indexOf("ar")===0);
}
var shotMode = false;
try { shotMode = new URLSearchParams(location.search).get("shot")==="1"; } catch(e){}

/* ---------- v2.18.3: no screen may show a staged value ----------
 * The kit's markup ships with reference data (48.6 MB/s, cdn.example.com, queue rows,
 * category counts) because it is also the design preview. In the real app that data is
 * a lie until the engine answers, so it is cleared once at boot — before any paint — and
 * replaced with an explicit "no data from the engine yet" state. Every renderer paints
 * real values over this afterwards; anything the engine never reports stays empty.
 * Shot mode (?shot=1) is the only place the staged data survives, and the release build
 * is never opened that way. */
var EMPTY_AR = {
  active: "لا توجد تنزيلات نشطة من المحرك بعد.",
  queue: "لا توجد عناصر في القائمة من المحرك بعد.",
  cats: "لا توجد فئات من المحرك بعد.",
  chart: "لا توجد قياسات سرعة من المحرك بعد.",
  feeds: "لا توجد خلاصات RSS من المحرك بعد.",
  rules: "لا توجد قواعد RSS من المحرك بعد.",
  conns: "لا توجد اتصالات من المحرك بعد."
};
var EMPTY_EN = {
  active: "No active downloads from the engine yet.",
  queue: "No queue items from the engine yet.",
  cats: "No categories from the engine yet.",
  chart: "No speed measurements from the engine yet.",
  feeds: "No RSS feeds from the engine yet.",
  rules: "No RSS auto-rules from the engine yet.",
  conns: "No connections reported by the engine yet."
};
function a72Empty(host, key) {
  var h = document.getElementById(host);
  if (!h) return;
  var d = document.createElement("div");
  d.className = "a72-empty";
  d.setAttribute("data-empty", key);
  d.style.cssText = "padding:14px 4px;font-size:12px;color:var(--txt2);text-align:center";
  /* v2.18.4: an English empty-state sentence in an RTL page put its full stop at the
     start of the line; the sentence keeps its own direction now. */
  d.setAttribute("dir", "auto");
  d.style.unicodeBidi = "plaintext";
  d.textContent = (isAr() ? EMPTY_AR : EMPTY_EN)[key] || "";
  h.innerHTML = "";
  h.appendChild(d);
}
function deSeed() {
  ["liveSpeed", "hcActive", "hcQueued"].forEach(function (id) {
    var n = document.getElementById(id);
    if (n) n.textContent = "—";
  });
  /* disk + limit figures are staged too: the engine reports them, so until it does
   * the cells say "—" instead of a plausible number nobody measured. */
  [".hero-disk .pct", ".hero-disk .free b", ".hero-disk .free span"].forEach(function (sel) {
    var n = document.querySelector(sel);
    if (n) n.textContent = "—";
  });
  /* v2.18.4: #limBadge carries class "num", so a dash kept the grey pill visible next to
     the Speed limit row forever. It is EMPTIED instead: the `:empty` rule hides it until
     the engine reports a real cap (wiring.js writes the real value when it does). */
  var limBadge = document.getElementById("limBadge");
  if (limBadge) limBadge.textContent = "";
  a72Empty("activeCards", "active");
  a72Empty("queueRows", "queue");
  a72Empty("catBars", "cats");
  a72Empty("rssFeeds", "feeds");
  a72Empty("rssRules", "rules");
  a72Empty("pdConnRows", "conns");
  ["pdUrl", "pdStatus", "pdEta", "pdRate", "pdPct", "pdDone", "pdSpeedNow", "pdConnCount"].forEach(function (id) {
    var n = document.getElementById(id);
    if (n) n.textContent = "—";
  });
  /* Torrent and Save-as carry whole staged stories, not just numbers: a magnet link
   * nobody pasted, "DHT · 347 nodes", "VERIFIED LOCALLY (TRACKER + SEEDER SIMULATOR)",
   * a "Video found" card and a destination path. None of it happened, so it goes. */
  var td = document.getElementById("dlg-torrent");
  if (td) {
    Array.prototype.forEach.call(td.querySelectorAll("textarea,input"), function (n) {
      if (n.type !== "checkbox" && n.type !== "button") n.value = "";
    });
    Array.prototype.forEach.call(td.querySelectorAll("*"), function (n) {
      if (n.children.length) return;
      var t = n.textContent || "";
      if (/SIMULATOR/i.test(t)) n.textContent = isAr() ? "لم يُنفَّذ أي فحص محلي" : "No local lookup was run";
      else if (/347\s*nodes/i.test(t)) n.textContent = "DHT —";
    });
  }
  var vi = document.getElementById("dlg-videoinfo");
  if (vi) {
    Array.prototype.forEach.call(vi.querySelectorAll("input,textarea"), function (n) {
      if (n.type !== "checkbox" && n.type !== "button") n.value = "";
    });
    Array.prototype.forEach.call(vi.querySelectorAll(".chip"), function (c) {
      if (/✓/.test(c.textContent)) c.textContent = c.textContent.replace(/\s*✓/, " —");
    });
    /* the "Video found — …" summary, the attempt-ladder ticks and the clip length are
     * all results of an analysis that never ran */
    Array.prototype.forEach.call(vi.querySelectorAll("*"), function (n) {
      if (n.children.length) return;
      var t = n.textContent || "";
      if (/✓/.test(t)) n.textContent = t.replace(/\s*✓/, " —");
      else if (/^\d\d:\d\d:\d\d clip$/i.test(t.replace(/\s+/g, " ").trim())) n.textContent = "—";
    });
    /* hide the WHOLE wrapper row: hiding only the text wrapper left its empty blue
     * strip on screen, which reads as a result box with no result in it. */
    var foundNode = null;
    Array.prototype.forEach.call(vi.querySelectorAll("div"), function (n) {
      if (!foundNode && /^Video found/i.test((n.textContent || "").trim())) foundNode = n;
    });
    if (foundNode) {
      var outer = foundNode;
      while (
        outer.parentElement && outer.parentElement !== vi &&
        (outer.parentElement.textContent || "").trim() === (outer.textContent || "").trim()
      ) outer = outer.parentElement;
      outer.style.display = "none";
    }
    /* the clip length is a result of the analysis too (it can sit inside a wrapper) */
    Array.prototype.forEach.call(vi.querySelectorAll("*"), function (n) {
      if (n.children.length > 1) return;
      var t = (n.textContent || "").replace(/\s+/g, " ").trim();
      if (/^\d\d:\d\d:\d\d clip$/i.test(t)) n.textContent = "—";
    });
    /* the trim inputs and the format chips are the analysis result too */
    Array.prototype.forEach.call(vi.querySelectorAll(".trim-row input"), function (i) { i.value = ""; });
    Array.prototype.forEach.call(vi.querySelectorAll(".vchips"), function (c) { c.style.display = "none"; });
  }
  /* Progress · Save as · Torrent details · Statistics · Scheduler: every staged number
   * and the staged file name go, so an empty screen reads as "no data yet" instead of
   * borrowing the design preview's numbers. Renderers paint over this. */
  /* dlg-changed is on the list for the same reason: its ETags, dates and partial size are
   * a documentation scene until the engine reports a real change. */
  ["dlg-progress", "dlg-videoinfo", "dlg-torrent", "dlg-torrentdetails", "dlg-stats", "dlg-scheduler", "dlg-changed", "dlg-torrentfiles"].forEach(function (id) {
    var d = document.getElementById(id);
    if (!d) return;
    Array.prototype.forEach.call(d.querySelectorAll(".num, .pct, .v"), function (n) { n.textContent = "—"; });
    /* v2.18.4: Statistics and Scheduler have no selected item, so "No item selected"
       was simply wrong in their header. They get their own titles back. Add-torrent is an
       input dialog: its header names the dialog, never a selection. */
    if (id === "dlg-stats" || id === "dlg-scheduler" || id === "dlg-torrent") return;
    var b = d.querySelector(".dlg-head .t b");
    var sp = d.querySelector(".dlg-head .t span");
    if (b) b.textContent = isAr() ? "لا يوجد عنصر محدد" : "No item selected";
    if (sp) sp.textContent = "—";
    var chip = d.querySelector(".dlg-head .chip");
    if (chip) { chip.className = "chip static"; chip.textContent = "—"; }
    var url = d.querySelector("input#pageUrl");
    if (url) { url.value = ""; url.placeholder = isAr() ? "الصق رابط الصفحة" : "Paste the page link"; }
  });
  /* Torrent details carried a staged scene: another product's file tree, three tracker URLs
     and a repack name. None of that is read from this engine, and a details screen that
     shows a torrent the user never opened is a fabricated result. The tabs keep their
     shape and say what is missing instead. */
  var td = document.getElementById("dlg-torrentdetails");
  if (td) {
    Array.prototype.forEach.call(td.querySelectorAll(".dtab .check"), function (n) { n.remove(); });
    Array.prototype.forEach.call(td.querySelectorAll(".dtab table.tk tr"), function (tr) {
      if (tr.querySelector("td")) tr.remove();   /* the header row stays */
    });
    var fh = td.querySelector('[data-tdtab="files"] .ph b');
    if (fh) fh.textContent = isAr() ? "المحتوى" : "Content";
    var fn = td.querySelector('[data-tdtab="files"] .footnote');
    if (fn) fn.textContent = isAr()
      ? "قائمة الملفات تأتي من torrentDetails — لا يُعرض شيء حتى تصل"
      : "The file list comes from torrentDetails — nothing is shown until it answers";
    var tn = td.querySelector('[data-tdtab="trackers"] .footnote');
    if (tn) tn.textContent = isAr()
      ? "لا صفوف trackers حتى يصل مصدر حقيقي"
      : "No tracker rows until a real source answers";
  }
  /* a staged 40-hex string is a fabricated torrent identity, and the content picker shows
     it in a .mono span the number scrubber never touched. Nothing is shown until the
     engine hands over a real infohash. */
  Array.prototype.forEach.call(document.querySelectorAll(".ta-info .mono"), function (n) {
    if (/^[0-9a-f]{40}$/i.test((n.textContent || "").trim())) n.textContent = "—";
  });
  /* the content picker carried the same staged tree: a list of files from a torrent the
     user never opened. The picker keeps its shape and starts with no rows. */
  var tfl = document.getElementById("dlg-torrentfiles");
  if (tfl) {
    Array.prototype.forEach.call(tfl.querySelectorAll(".check"), function (n) { n.remove(); });
    Array.prototype.forEach.call(tfl.querySelectorAll("table tr"), function (tr) {
      if (tr.querySelector("td")) tr.remove();
    });
    /* the staged file tree itself: one .tf-row per fake file */
    Array.prototype.forEach.call(tfl.querySelectorAll(".tf-row"), function (n) { n.remove(); });
    var sum = tfl.querySelector("#taSumN");
    if (sum) sum.textContent = isAr() ? "لا ملفات" : "No files";
    var th = tfl.querySelector(".ph b");
    if (th) th.textContent = isAr() ? "المحتوى" : "Content";
    var th2 = tfl.querySelector(".dlg-head .t b");
    if (th2) th2.textContent = isAr() ? "محتوى التورنت" : "Torrent content";
    var ths = tfl.querySelector(".dlg-head .t span");
    if (ths) ths.textContent = isAr() ? "يأتي من torrentDetails — لا يُعرض شيء حتى يصل" : "Comes from torrentDetails — nothing is shown until it arrives";
    var tchip = tfl.querySelector(".dlg-head .chip");
    if (tchip) { tchip.className = "chip static"; tchip.textContent = "—"; }
    var tfoot = tfl.querySelector(".dlg-foot .note") || tfl.querySelector(".dlg-foot span");
    if (tfoot) tfoot.textContent = isAr() ? "لا تورنت محمّل" : "No torrent loaded";
    /* the save path is the engine's, not a staged C:\Users\ name; the two picks below were
       staged values (Games / Original), so they start unset instead of pretending a choice */
    var saveAt = tfl.querySelector('.ibrowse input:not([readonly])');
    if (saveAt) { saveAt.value = ""; saveAt.placeholder = isAr() ? "من إعدادات المحرك" : "from the engine's settings"; }
    var stageIn = tfl.querySelector("#taStage input[readonly]");
    if (stageIn) stageIn.value = "%APPDATA%\\Afraim72\\staging\\";
    function clearPick(labelText) {
      var rows = tfl.querySelectorAll(".field, .ta-stop");
      for (var i = 0; i < rows.length; i++) {
        var lab = rows[i].querySelector("label, span");
        if (!lab || lab.textContent.trim().toLowerCase() !== labelText.toLowerCase()) continue;
        var sel = rows[i].querySelector("select");
        if (sel) {
          var o = document.createElement("option");
          o.textContent = "—"; o.value = "";
          sel.insertBefore(o, sel.firstChild);
          sel.selectedIndex = 0;
        }
        return;
      }
    }
    clearPick("Category");
    clearPick("Content layout");
  }
}
if (!shotMode) { try { deSeed(); } catch (e) { console.log("[A72] deSeed", e && e.message); } }

/* ---------- honest message catalog (AR/EN twins) ---------- */
var MSG = {
  torrent:      { ar:"هذه الوظيفة تحتاج محرك التورنت — غير متاحة في هذه الجلسة", en:"This feature needs the torrent engine — not available in this session." },
  ytdlp:        { ar:"هذه الوظيفة تحتاج أداة yt-dlp — غير متاحة في هذه الجلسة", en:"This feature needs yt-dlp — not available in this session." },
  scheduler:    { ar:"تعديل المجدول يحتاج دعم كتابة في المحرك — غير متاح في هذه الجلسة", en:"Scheduler editing needs engine write support — not available in this session." },
  settings:     { ar:"تعذّر قراءة الإعدادات من المحرك", en:"Could not read the settings from the engine" },
  feedback:     { ar:"إرسال الملاحظات يحتاج خدمة خلفية — غير متاحة في هذه الجلسة", en:"Sending feedback needs a backend service — not available in this session." },
  native:       { ar:"هذه الوظيفة تحتاج تطبيق سطح المكتب (حوارات النظام الأصلية) — غير متاحة في هذه الجلسة", en:"This needs the desktop app (native OS dialogs) — not available in this session." },
  packs:        { ar:"تثبيت حزم اللغات يحتاج تطبيق سطح المكتب. اللغات المدمجة تغيّر اتجاه الواجهة وتخطيطها فقط — نصوص الواجهة نفسها إنجليزية حتى الآن", en:"Language-pack install needs the desktop app. The built-in languages change the interface direction and layout only — the interface text itself is still English." },
  "engine-write":{ ar:"المحرك لا يوفر RPC لهذه الوظيفة بعد — لن تُزيَّف النتيجة", en:"The engine has no RPC for this yet — the result will not be faked." },
  bridge:       { ar:"جسر المتصفح يحتاج التطبيق الأصلي — هذه الجلسة تعمل عبر RPC فقط؛ صفحة العرض لا تحمل رابطًا حقيقيًا", en:"The browser bridge needs the native app — this session works via engine RPC only; the demo page carries no real link." },
  generic:      { ar:"لا يوجد RPC للمحرك لهذه الوظيفة — لن تُزيَّف النتيجة", en:"No engine RPC exists for this — the result will not be faked." },
  offline:      { ar:"المحرك غير متصل — الأزرار ستبلغ بالخطأ بدل تزييف النجاح", en:"Engine offline — buttons will report errors instead of pretending success." }
};
function msg(key){ var m = MSG[key]||MSG.generic; return m[isAr()?"ar":"en"]; }

/* ---------- toasts (kit's #toasts) + error/warn kinds ---------- */
function a72Toast(text, kind, mark){
  var box = q("#toasts");
  if (!box){ console.log("[A72]", text); return; }
  var d = document.createElement("div");
  d.className = "toast"+(kind?" "+kind:"");
  d.innerHTML = '<span class="tick">'+(mark||"✓")+'</span><span>'+esc(text)+'</span>';
  box.appendChild(d);
  setTimeout(function(){ d.classList.add("out"); setTimeout(function(){ if(d.parentNode) d.parentNode.removeChild(d); }, 300); }, 4200);
}
function toastOk(text){ if (window.toast) window.toast(text,"g"); else a72Toast(text,"","✓"); }
function toastErr(text){ a72Toast(text,"err","✗"); }
function toastWarn(text){ a72Toast(text,"warn","⚠"); }

/* inject tiny honest-state CSS once */
(function(){
  var s = document.createElement("style"); s.id = "a72b-style";
  s.textContent =
    ".toast.err{border-color:#E24C4C;color:#E24C4C}" +
    ".toast.warn{border-color:#D9820B;color:#D9820B}" +
    ".a72-honest{display:flex;gap:8px;align-items:flex-start;background:rgba(217,130,11,.12);" +
    "border:1px solid rgba(217,130,11,.5);color:#B45309;border-radius:10px;padding:8px 10px;" +
    "font-size:11.5px;line-height:1.45;margin:0 0 10px}" +
    "#app.dark .a72-honest{color:#F5B04C}" +
    ".a72-offlinebar{display:flex;gap:8px;align-items:center;background:rgba(226,76,76,.12);" +
    "border:1px solid rgba(226,76,76,.45);color:var(--badInk,#A82A2A);border-radius:10px;padding:7px 10px;" +
    "font-size:11.5px;margin:0 0 10px}" +
    ".bridge.a72-live .dot{background:var(--good,#2E9E5B)!important}";
  document.head.appendChild(s);
})();

/* ---------- honest banner inside a dialog (idempotent per dialog+reason) ----------
   target: element (the dialog the user clicked in) or a dialog-id string fallback */
function honestBannerIn(target, reason){
  var d = (typeof target === "string") ? q("#"+target) : (target && target.nodeType === 1 ? target : null);
  if (!d){ toastErr(msg(reason)); return; }
  var body = q(".dlg-body", d) || d;
  var key = "data-a72-reason";
  var b = body.querySelector(".a72-honest["+key+"='"+reason+"']");
  if (!b){
    b = document.createElement("div");
    b.className = "a72-honest"; b.setAttribute(key, reason);
    body.insertBefore(b, body.firstChild);
  }
  b.textContent = "⚠ " + msg(reason);
}
function honestToast(reason){ toastErr(msg(reason)); }

/* ================= RPC ================= */
var rpcSeq = 0;
function rpc(method, params){
  params = params || {};
  return fetch("/rpc", {
    method:"POST",
    headers:{ "Content-Type":"application/json" },
    body: JSON.stringify({ id: ++rpcSeq, method: method, params: params })
  }).then(function(r){
    if (!r.ok) throw new Error("HTTP "+r.status+" from /rpc");
    return r.json();
  }).then(function(j){
    if (j && j.error){ var e = new Error(j.error.message || ("rpc error "+j.error.code)); e.code = j.error.code; throw e; }
    return j ? j.result : null;
  });
}

/* ================= engine state + adapter ================= */
var POLL_MS = 800, HIST_MAX = 120;
var connected=false, lastError=null, version="", speedBps=0, latencyMs=0, lastLatencyEngine=null;
var rawItems=[], lastAdapted=[], byId=new Map(), prevRecv=new Map(), prevT=0;
var lastSettings=null, pageLinksProbed=false, clearedDemo=false, bridgeSel=null;
var live = { connected:false, speedBps:0, version:"", lastError:null, latencyMs:0 };
var hooks = [];

function fmtAdded(iso){
  if (!iso) return "—";
  var d = new Date(iso);
  if (isNaN(d.getTime())) return "—";
  var now = new Date(); var one = new Date(now.getTime()-864e5);
  var hm = ("0"+d.getHours()).slice(-2)+":"+("0"+d.getMinutes()).slice(-2);
  var same = function(a,b){ return a.toDateString()===b.toDateString(); };
  if (same(d, now)) return "Today "+hm;
  if (same(d, one)) return "Yesterday";
  return d.toLocaleDateString();
}
/* map real engine item -> kit item shape (received = sum(seg[].received)) */
var probeCache = {};        /* id -> true/false: a REAL inspectItem answer, never a guess */
var probePending = {};
function probeResumable(id){
  probePending[id] = true;
  rpc("inspectItem", { id: id }).then(function(r){
    probeCache[id] = !!(r && r.resumable === true);
  }, function(){ probeCache[id] = false; }).then(function(){
    delete probePending[id];
    paintActiveInPlace();   /* draw the chip the moment the engine answers */
  });
}
function adapt(raw){
  var segs = Array.isArray(raw.seg) ? raw.seg : (Array.isArray(raw.segments) ? raw.segments : []);
  var recv = 0, parts = [];
  for (var i=0;i<segs.length;i++){
    var s = segs[i];
    var r = +s.received||0; recv += r;
    var span = Math.max(0, (+s.end||0)-(+s.start||0)+1);
    parts.push({ size: span, frac: span>0 ? Math.min(1, r/span) : 0 });
  }
  /* a torrent mirror row carries no bytes at all: the swarm's numbers live in the torrent
     manager and mergeTorrentProgress() puts them on the raw row before this runs */
  if (raw.is_torrent && typeof raw.downloaded === "number") recv = +raw.downloaded || 0;
  /* the kit draws one segment per split connection and counts them as "parts"; a torrent
     has pieces, not splits, so the same bar carries the manager's piece count and the chip
     says how many pieces are done instead of "0 parts" */
  if (raw.is_torrent && (+raw.pieces_total||0) > 0) {
    parts = [];
    for (var pcs = 0; pcs < (+raw.pieces_total); pcs++) parts.push({ size: 0, frac: pcs < (+raw.pieces_done||0) ? 1 : 0 });
  }
  var stRaw = String(raw.state==null?"":raw.state);
  var st = stRaw.toLowerCase();
  var status = ({ queued:"queued", probing:"downloading", downloading:"downloading",
                  assembling:"downloading", paused:"paused", completed:"complete",
                  failed:"failed", missing:"missing" })[st] || "queued";
  var total = +raw.total_size||0; if (total<0) total = 0;      /* engine uses -1 for unknown */
  /* v2.18.4: the state payload carries no probe (DownloadItem has no accept-ranges), so
     "resumable" comes from one real inspectItem per item, cached. Until it answers the
     chip is absent; a failed call leaves it absent, never assumed. */
  var idKey = String(raw.id);
  /* a torrent is not an HTTP transfer: there is no Range to ask about, so no probe */
  if (status==="downloading" && !raw.is_torrent && !(idKey in probeCache) && !probePending[idKey]) probeResumable(idKey);
  var speed = 0;
  if (status==="downloading" && prevT){
    var pr = prevRecv.get(String(raw.id));
    var dt = (Date.now()-prevT)/1000;
    if (pr!==undefined && dt>0.25){ speed = Math.max(0, recv-pr)/dt; if (speed<1) speed=0; }
  }
  prevRecv.set(String(raw.id), recv);
  var url = String(raw.url||"");
  var fname = String(raw.file_name||"") || (url ? url.split("?")[0].split("/").pop() : "") || "download.bin";
  var host = ""; try { host = url ? new URL(url).host : ""; } catch(e){ host=""; }
  if (!host) host = String(raw.folder||"") || "—";
  var ext = (fname.split(".").pop()||"").toUpperCase().slice(0,4);
  var cls = ({ ISO:"iso", HLS:"hls", TAR:"tar", MP3:"mp3", PDF:"pdf", EXE:"exe" })[ext] || "";
  var activeConns = 0; for (var j=0;j<parts.length;j++){ if (parts[j].frac>0 && parts[j].frac<1) activeConns++; }
  return {
    id: String(raw.id), name: fname, host: host,
    cat: String(raw.category||"Unspecified"), kind: ext || String(raw.kind||"FILE").toUpperCase(), cls: cls,
    size: total>0 ? total : (recv>0 ? recv : 0), done: recv, speed: speed,
    conns: +raw.in_flight || activeConns, status: status, added: fmtAdded(raw.created_at),
    err: String(raw.error||""), url: url, folder: String(raw.folder||""), queue: String(raw.queue||"Main"),
    engineState: stRaw || status, isTorrent: !!raw.is_torrent, parts: parts, base: speed,
    resumable: probeCache[String(raw.id)] === true,
    hashPresent: !!raw.expectedHashPresent,
    /* torrent rows only: the manager's own snapshot, absent when it did not answer */
    peersKnown: raw.is_torrent ? (+raw.peers_known||0) : 0,
    piecesTotal: raw.is_torrent ? (+raw.pieces_total||0) : 0,
    piecesDone: raw.is_torrent ? (+raw.pieces_done||0) : 0,
    sequential: raw.is_torrent ? !!raw.sequential : false,
    torrentState: raw.is_torrent ? String(raw.torrentState||"") : ""
  };
}

function kitItems(){ var a = G("items"); return (a && a.length!==undefined) ? a : null; }

function ingestState(d){
  /* v2.18.4: the shell only shows live-looking motion when a real read succeeded */
  if (document.getElementById("app")) document.getElementById("app").classList.add("a72-live");
  connected = true; lastError = null;
  version = String(d.version||version||"");
  paintVersion();
  speedBps = +d.speedBps||0;
  rawItems = Array.isArray(d.items) ? d.items : [];
  /* audit item 8: the engine reports a corrupt downloads.json in `state` — say it once
   * instead of letting an empty list look like a fresh install that lost the downloads */
  if (d.storeLoadError && !window.__a72StoreErrShown) {
    window.__a72StoreErrShown = true;
    try {
      toastWarn((isAr() ? "تعذّرت قراءة قائمة التنزيلات — " : "Could not read the download list — ") + d.storeLoadError);
    } catch (e) {}
  }
  live.connected=true; live.speedBps=speedBps; live.version=version; live.lastError=null;
  paint(rawItems);
  fireHooks();
}
function offline(errMsg){
  /* v2.18.4: offline means offline — the live class comes off again, so the
     waveform flattens and the gated demo paths stay silent. */
  if (document.getElementById("app")) document.getElementById("app").classList.remove("a72-live");
  connected = false; lastError = String(errMsg||"unreachable");
  live.connected=false; live.lastError=lastError;
  if (!clearedDemo){                     /* wipe the kit's demo seed exactly once */
    clearedDemo = true;
    var arr = kitItems();
    if (arr){ arr.length = 0; if (window.renderDashboard) window.renderDashboard(); }
  }
  offlineBar(true);
  engineChipCheck();
  paintNeutral();
  fireHooks();
}
function paint(rawList){
  var now = Date.now();
  lastAdapted = rawList.map(adapt);
  prevT = now;
  byId.clear();
  lastAdapted.forEach(function(it){ byId.set(it.id, it); });

  /* mutate the kit's `items` array IN PLACE (it is a top-level const) */
  var arr = kitItems();
  if (arr){
    arr.length = 0;
    lastAdapted.forEach(function(it){ arr.push(it); });
  }
  /* real category counts into the kit's CATS */
  var cats = G("CATS");
  if (cats && cats.length!==undefined){
    var counts = {};
    lastAdapted.forEach(function(it){ counts[it.cat] = (counts[it.cat]||0)+1; });
    cats.length = 0;
    Object.keys(counts).sort(function(a,b){ return counts[b]-counts[a]; }).forEach(function(n){ cats.push({ name:n, n:counts[n] }); });
    if (window.renderCatBars) window.renderCatBars();
  }

  /* structural change -> full kit re-render; otherwise update in place */
  var sig = lastAdapted.map(function(it){ return it.id+":"+it.status+":"+it.parts.length; }).join("|");
  if (sig !== paint._sig){
    paint._sig = sig;
    if (window.renderDashboard) window.renderDashboard();
    if (!bridgeSel && lastAdapted.length) bridgeSel = lastAdapted[0].id;
  } else {
    paintActiveInPlace();
    paintQueueChipsInPlace();
  }
  paintLive();
  paintCounts();
  paintProgressNow();
  paintMiniNow();
  offlineBar(false);
  engineChipCheck();
  if (!pageLinksProbed){ pageLinksProbed = true; probePageLinks(); }
}
function paintNeutral(){                    /* honest empty values while offline */
  var ls = q("#liveSpeed"); if (ls) ls.textContent = "—";
  var hist = G("hist");
  if (hist && hist.length!==undefined){ hist.length=0; hist.push(0,0); if (window.drawGraph){ window.drawGraph(q("#graph"), hist, "#1B70DB"); window.drawGraph(q("#miniGraph"), hist, "#1B70DB"); } }
  paintCounts();
  paintProgressNow();
}
function fireHooks(){
  var payload = { connected:connected, items:rawItems.slice(), adapted:lastAdapted.slice(),
                  speedBps:speedBps, version:version, latencyMs:latencyMs, ts:Date.now() };
  hooks.forEach(function(fn){ try { fn(payload); } catch(e){ console.error("[A72] onState handler failed", e); } });
}

/* ---------- poller: rpc("state") with GET /api/state fallback ---------- */
/* A torrent shows in `state` as the engine's mirror row, and that row has no size, no byte
 * count and no peer count — the bytes belong to the torrent manager. torrentList is the
 * manager's own snapshot, so every torrent row is filled from the job with the same
 * infohash. A job the manager does not list leaves the row exactly as it was: an unknown
 * size stays unknown, and the screen says so instead of drawing a made-up one. */
function mergeTorrentProgress(d){
  var items = (d && Array.isArray(d.items)) ? d.items : [];
  var hasTorrent = items.some(function(i){ return i && i.is_torrent; });
  if (!hasTorrent) return Promise.resolve(d);
  return rpc("torrentList").then(function(list){
    var byHash = {};
    (Array.isArray(list) ? list : []).forEach(function(j){
      if (j && j.infohash) byHash[String(j.infohash).toLowerCase()] = j;
    });
    items.forEach(function(i){
      if (!i || !i.is_torrent) return;
      var j = byHash[String(i.infohash||"").toLowerCase()];
      if (!j) return;
      i.torrentState = j.state;
      i.total_size = +j.total_size || 0;
      i.downloaded = +j.downloaded_bytes || 0;
      i.peers_known = +j.peers_known || 0;
      i.pieces_total = +j.pieces_total || 0;
      i.pieces_done = +j.pieces_done || 0;
      i.sequential = !!j.sequential;
    });
    return d;
  }, function(){ return d; });   /* the manager did not answer: the rows keep their own facts */
}

function pollOnce(){
  if (shotMode) return Promise.resolve();
  var t0 = performance.now();
  return rpc("state").then(function(d){
    latencyMs = performance.now()-t0; live.latencyMs = latencyMs;
    return mergeTorrentProgress(d).then(ingestState);
  }, function(err){
    return fetch("/api/state", { cache:"no-store" }).then(function(r){
      if (!r.ok) throw new Error("HTTP "+r.status+" from /api/state");
      return r.json();
    }).then(function(d){
      latencyMs = performance.now()-t0; live.latencyMs = latencyMs;
      return mergeTorrentProgress(d).then(ingestState);
    }).catch(function(){ offline(err && err.message ? err.message : err); });
  });
}

/* ================= painters (real data through the kit's own visuals) ================= */
function ringPct(it){
  if (!it || it.size<=0) return 0;
  return Math.min(1, Math.max(0, it.done/it.size));
}
function paintActiveInPlace(){              /* mirrors the kit's tick() visuals, real numbers only */
  qa("#activeCards .acard").forEach(function(card){
    var it = byId.get(card.dataset.id); if (!it) return;
    var pct = ringPct(it);
    var val = q(".ring .val", card); if (val) val.style.strokeDashoffset = (2*Math.PI*26*(1-pct)).toFixed(1);
    var p = q(".ring .pct", card); if (p) p.textContent = Math.round(pct*100)+"%";
    var sb = q(".spd b", card); if (sb) sb.textContent = fmtSpeed(it.speed);
    var ss = q(".spd span", card);
    if (ss) ss.textContent = (it.size>0 ? "of "+fmtSize(it.size) : "size unknown") + (it.speed>0 ? " · ETA "+fmtEta((it.size-it.done)/it.speed) : "");
    qa(".seg8 i", card).forEach(function(el, ix){
      var pt = it.parts[ix]; if (pt) el.className = pt.frac>=1 ? "on" : (pt.frac>0 ? "on act" : "");
    });
    /* v2.18.4: the chip follows the real inspectItem answer, so a genuinely resumable
       item shows it on the poll after the engine replies instead of never. */
    var chips = q(".achips", card);
    if (chips){
      var have = q(".achip.acc", chips);
      if (it.resumable && !have){
        var acc = document.createElement("span");
        acc.className = "achip acc"; acc.textContent = "resumable";
        chips.insertBefore(acc, chips.firstChild);
      } else if (!it.resumable && have){
        have.parentNode.removeChild(have);
      }
    }
  });
}
function fmtEta(s){ if (!isFinite(s)||s<=0) return "00:00"; s=Math.round(s); var h=Math.floor(s/3600),m=Math.floor(s%3600/60),x=s%60; var mm=(m<10?"0":"")+m, ss2=(x<10?"0":"")+x; return h? h+":"+mm+":"+ss2 : mm+":"+ss2; }
function fmtSpeed(b){ b=+b||0; return b >= MB ? (b/MB).toFixed(1)+" MB/s" : (b/KB).toFixed(0)+" KB/s"; }
function paintQueueChipsInPlace(){
  qa("#queueRows .qrow").forEach(function(row){
    var it = byId.get(row.dataset.id); if (!it) return;
    if (it.status==="paused"){
      var chip = q(".qstat", row);
      var want = it.size>0 ? ("Paused "+Math.round(it.done/it.size*100)+"%") : "Paused — size unknown";
      if (chip && chip.textContent!==want) chip.textContent = want;
    }
  });
}
function paintLive(){                       /* hero speed + eq + graph from REAL speedBps */
  var disp = speedBps/MB;
  var ls = q("#liveSpeed"); if (ls) ls.textContent = disp.toFixed(1);
  var hist = G("hist");
  if (hist && hist.length!==undefined){
    if (!paintLive._reset){ hist.length = 0; paintLive._reset = true; }
    hist.push(speedBps); if (hist.length>HIST_MAX) hist.shift();
    if (window.drawGraph){
      window.drawGraph(q("#graph"), hist.slice(-60), "#1B70DB");
      window.drawGraph(q("#miniGraph"), hist.slice(-60), "#1B70DB");
    }
  }
  var eqWrap = q("#eq");
  if (eqWrap) qa("i", eqWrap).forEach(function(b){ b.style.height = (12 + Math.random()*Math.min(1,disp/60)*86)+"%"; });
}
function paintCounts(){                     /* honest counts — no kit "+3" */
  var active = lastAdapted.filter(function(i){ return i.status==="downloading"; }).length;
  var queued = lastAdapted.filter(function(i){ return i.status==="queued"||i.status==="paused"; }).length;
  var a = q("#hcActive"); if (a) a.textContent = String(active);
  var chips = qa(".hero-foot .hchip b");
  var today = 0; var todayStr = new Date().toDateString();
  rawItems.forEach(function(r){ if (r.created_at && new Date(r.created_at).toDateString()===todayStr) today += segRecv(r); });
  if (chips[1]) chips[1].textContent = String(queued);
  if (chips[2]) chips[2].textContent = connected ? fmtSize(today) : "—";
  var see = q(".seeall"); if (see) see.textContent = "See all "+active;
  /* filter chip counts — real */
  qa("#filterChips .qchip").forEach(function(c){
    var f = c.dataset.filter, cn = q(".cn", c), n = 0;
    if (f==="paused") n = lastAdapted.filter(function(i){ return i.status==="paused"; }).length;
    else if (f==="failed") n = lastAdapted.filter(function(i){ return i.status==="failed"; }).length;
    else if (f==="complete") n = lastAdapted.filter(function(i){ return i.status==="complete"; }).length;
    else if (f==="all") n = lastAdapted.length;
    else n = queued;
    if (cn) cn.textContent = String(n);
  });
  var cnt = window.updateCounts; if (cnt && cnt!==paintCounts) cnt();
}
function segRecv(r){ var s = Array.isArray(r.seg)?r.seg:(Array.isArray(r.segments)?r.segments:[]); var t=0; for(var i=0;i<s.length;i++) t+= +s[i].received||0; return t; }
function selItem(){ return bridgeSel ? byId.get(bridgeSel) : (lastAdapted[0]||null); }

/* progress dialog + minimized pill + mini monitor — painted for the SELECTED real item */
var PD_C = 2*Math.PI*59;
function paintProgressNow(){
  var it = selItem(); if (!it) return;
  var pct = ringPct(it);
  function set(id, fn){ var el = q(id); if (el) fn(el); }
  set("#pdRing", function(el){ el.style.strokeDashoffset = (PD_C*(1-pct)).toFixed(1); });
  set("#pdPct", function(el){ el.textContent = Math.round(pct*100)+"%"; });
  set("#pdDone", function(el){ el.innerHTML = fmtSize(it.done)+' <em>( '+(pct*100).toFixed(2)+' % )</em>'; });
  set("#pdRate", function(el){ el.textContent = fmtSpeed(it.speed); });
  set("#pdEta", function(el){ el.textContent = it.speed>0 ? fmtEta((it.size-it.done)/it.speed) : "—"; });
  set("#pdConns", function(el){ el.textContent = it.conns+" of 64"; });
  set("#pdLineBar", function(el){ el.style.width = (pct*100).toFixed(1)+"%"; });
  set("#pdStatus", function(el){
    var map = { downloading:"Receiving data…", paused:"Paused — resume to continue",
                complete: it.hashPresent ? "Completed — verified ✓" : "Completed — the engine held no hash to verify against",
                queued:"Waiting in queue…", failed:"Connection failed — see the engine error", missing:"Files deleted from disk" };
    var want = (map[it.status]||it.status) + (it.engineState && it.engineState.toLowerCase()!==it.status ? " · engine: "+it.engineState : "");
    if (el.dataset.cur!==want){
      el.dataset.cur = want;
      el.innerHTML = '<span class="dot '+(it.status==="downloading"?"pulse":"g")+'"></span>'+esc(want);
      el.style.color = it.status==="downloading"?"var(--accInk)":(it.status==="complete"?"var(--good)":(it.status==="failed"||it.status==="missing"?"var(--bad)":"var(--warn)"));
    }
  });
  /* engine error shown honestly inside the dialog */
  set("#pdMore", function(el){
    var b = el.querySelector(".a72-honest");
    if (it.err){
      if (!b){ b=document.createElement("div"); b.className="a72-honest"; el.insertBefore(b, el.firstChild); }
      b.textContent = "⚠ Engine: "+it.err;
    } else if (b){ b.parentNode.removeChild(b); }
  });
  /* connection map — real segments */
  var bar = q("#pdStartBar"), rows = q("#pdConnRows");
  if (bar && rows){
    var tot = it.parts.reduce(function(a,p){ return a+p.size; },0);
    var acc = 0;
    bar.innerHTML = it.parts.map(function(p){
      var s = acc; acc += tot>0 ? p.size/tot*100 : 0;
      return '<i style="flex:'+p.size.toFixed(0)+'" title="starts at '+s.toFixed(1)+'% · '+fmtSize(p.size)+'"></i>';
    }).join("");
    rows.innerHTML = it.parts.map(function(p,i){
      var st = p.frac>=1 ? "done" : (p.frac>0 ? "act" : "wait");
      var inf = p.frac>=1 ? "Completed" : (p.frac>0 ? "Receiving data…" : "Send GET…");
      return '<div class="ct-row '+st+'" style="animation-delay:'+(i*45)+'ms"><span class="n num">'+(i+1)+
             '</span><span class="kb num">'+fmtSize(p.frac*p.size)+'</span><span class="inf"><span class="mini"></span>'+inf+'</span></div>';
    }).join("");
    var cnt = q("#pdConnCount"); if (cnt) cnt.textContent = it.parts.length+" connections"+(it.size>0 ? " · "+fmtSize(it.size) : "");
  }
}
function paintMiniNow(){
  var it = selItem(); if (!it) return;
  var mh = q("#minimon .mh b"); if (mh) mh.textContent = it.name;
  var ms = q("#miniSpeed"); if (ms) ms.textContent = fmtSpeed(connected?speedBps:0).replace(" MB/s","");
  qa("#minimon .seg8 i").forEach(function(el, ix){
    var pt = it.parts[ix]; if (pt) el.className = pt.frac>=1?"on":(pt.frac>0?"on act":"");
  });
  var pill = q("#dlmin");
  if (pill && pill.classList.contains("on")){
    var pct = ringPct(it);
    var rv = q("#dlmRingVal"); if (rv) rv.style.strokeDashoffset = (81.7*(1-pct)).toFixed(1);
    var dp = q("#dlmPct"); if (dp) dp.textContent = Math.round(pct*100)+"%";
    var ds = q("#dlmSpeed"); if (ds) ds.textContent = fmtSpeed(it.speed);
    var dst = q("#dlmState"); if (dst) dst.textContent = it.status==="complete" ? "completed" : (it.status==="downloading" ? "downloading in background" : it.status);
    var nm = q("#dlmin b"); if (nm) nm.textContent = it.name;
  }
}

/* offline bar (honest) */
function offlineBar(on){
  var main = q("#main"); if (!main) return;
  var b = q("#a72-offline");
  if (on && !b){
    b = document.createElement("div"); b.id = "a72-offline"; b.className = "a72-offlinebar";
    b.textContent = "⚠ " + msg("offline");
    /* v2.18.4: the sentence keeps its own direction, so the full stop stays at its end
       instead of jumping to the start of an RTL banner. */
    b.setAttribute("dir", "auto");
    b.style.unicodeBidi = "plaintext";
    main.insertBefore(b, main.firstChild);
  } else if (!on && b && b.parentNode){ b.parentNode.removeChild(b); }
}

/* engine chip (replaces the fake "bridge verified" text with REAL rpc status) */
function engineChipCheck(){
  var chip = q("#bridgeChip"), txt = q("#bridgeTxt");
  if (!chip || !txt) return;
  if (connected){
    txt.textContent = "Engine RPC · live" + (version ? " · v"+version : "");
    chip.title = "POST /rpc + GET /api/state answered in "+Math.round(latencyMs)+" ms — real engine state, no simulation";
    chip.classList.add("a72-live");
  } else {
    txt.textContent = "Engine offline — retrying…";
    chip.title = "Engine unreachable: "+(lastError||"…")+" — the UI reports errors instead of pretending";
    chip.classList.remove("a72-live");
  }
}

/* real probe of every [data-copy] link on the page (page-links surfaces) */
function probePageLinks(){
  var urls = [];
  qa("[data-copy]").forEach(function(b){
    var u = b.getAttribute("data-copy");
    if (/^https?:/i.test(u||"") && urls.indexOf(u)<0) urls.push(u);
  });
  if (!urls.length) return;
  rpc("probeLinks", { urls: urls }).then(function(res){
    var map = {};
    (Array.isArray(res)?res:[]).forEach(function(r){ if (r && r.url) map[r.url]=r; });
    qa("[data-copy]").forEach(function(b){
      var u = b.getAttribute("data-copy");
      if (!/^https?:/i.test(u||"")) return;
      var row = b.closest(".linkrow"); if (!row) return;
      var num = q(".num", row); if (!num) return;
      var r = map[u];
      if (r){
        num.textContent = (r.length!=null ? fmtSize(+r.length) : "size ?") + " · HTTP " + r.status + " · " + r.latency_ms + " ms";
        row.title = "measured by engine probeLinks — "+(r.accept_ranges?"resumable":"no range support")+" · "+(r.content_type||"type ?");
      } else {
        num.textContent = "— unmeasured";
        row.title = "the engine got no answer for this URL — value not invented";
      }
    });
    toastOk("Page links measured by the engine: "+Object.keys(map).length+"/"+urls.length+" — sizes are real values now");
  }).catch(function(err){
    qa(".linkrow .num").forEach(function(num){ num.textContent = "— unmeasured"; });
    toastErr("probeLinks failed — "+err.message+" (static sizes replaced with an honest dash)");
  });
}

/* ================= kit function overrides (real versions) ================= */
/* statChip — NaN-safe + honest engine error text */
window.statChip = function(it){
  if (!it) return "";
  if (it.status==="downloading") return '<span class="chip static s-acc qstat"><span class="dot pulse" style="width:6px;height:6px"></span>Downloading</span>';
  if (it.status==="paused"){ var pct = it.size>0 ? Math.round(it.done/it.size*100)+"%" : ""; return '<span class="chip static s-warn qstat">Paused'+(pct?" "+pct:" — size unknown")+'</span>'; }
  if (it.status==="queued") return '<span class="chip static qstat">Queued</span>';
  /* the engine says the file is not on disk; it does not say who removed it, so the badge
     names the state and not a cause. The missing file names (up to six plus the real count)
     are a separate item: the engine does not report them yet. */
  if (it.status==="missing") return '<span class="chip static s-bad qstat">Missing — file not on disk</span>';
  if (it.status==="failed") return '<span class="chip static s-bad qstat">'+esc(it.err||"Failed")+'</span>';
  if (it.status==="complete") return '<span class="chip static s-good qstat">Complete</span>';
  return '<span class="chip static qstat">'+esc(String(it.engineState||it.status))+'</span>';
};
/* updateCounts — honest counts only */
window.updateCounts = function(){
  var arr = kitItems()||[];
  var a = q("#hcActive"); if (a) a.textContent = String(arr.filter(function(i){ return i.status==="downloading"; }).length);
};
/* exportList — real items with REAL urls (kit built fake https://host/name urls) */
window.exportList = function(kind){
  var arr = kitItems()||[];
  if (!arr.length){ toastErr(isAr()?"لا يوجد تحميلات لتصديرها":"There are no downloads to export"); return; }
  var rows = arr.map(function(it){ return { name:it.name, url:it.url||("unknown-host/"+it.name), size:it.size, done:it.done, status:it.status, category:it.cat, added:it.added }; });
  var blob, fname;
  if (kind==="ef2"){
    var txt = rows.map(function(r){
      var ref = ""; try { var u=new URL(r.url); ref = u.protocol+"//"+u.host+"/"; } catch(e){}
      return r.url+"\r\nReferer: "+ref+"\r\nFilename: "+r.name+"\r\n";
    }).join("\r\n");
    blob = new Blob([txt],{type:"text/plain"}); fname="afraim72-downloads.ef2";
  } else {
    blob = new Blob([JSON.stringify({app:"AFRAIM72",version:version,exported:new Date().toISOString(),items:rows},null,2)],{type:"application/json"});
    fname="afraim72-downloads.a72list";
  }
  var link=document.createElement("a");
  link.href=URL.createObjectURL(blob); link.download=fname; document.body.appendChild(link); link.click(); link.remove();
  toastOk("Exported "+rows.length+" real downloads → "+fname+" — check your browser downloads");
};
/* importList — every parsed link is REALLY added to the engine (autoStart:false) */
window.importList = function(file){
  var rd=new FileReader();
  rd.onload=function(){
    var rows=[];
    try{
      var txt=String(rd.result||"");
      if (/\.a72list$/i.test(file.name||"")){
        var j=JSON.parse(txt);
        rows=(j.items||[]).map(function(x){ return typeof x==="string" ? x : (x&&x.url); }).filter(function(u){ return /^https?:/i.test(String(u||"")); });
      } else {
        txt.split(/\r?\n/).forEach(function(l){ var u=l.trim(); if (/^https?:\/\//i.test(u)) rows.push(u); });
      }
      if (!rows.length) throw new Error(isAr()?"لا توجد روابط http(s) صالحة في الملف":"no valid http(s) links in the file");
      var okN=0, firstErr=null, chain=Promise.resolve();
      rows.forEach(function(u){
        chain = chain.then(function(){
          return rpc("add",{ url:u, autoStart:false }).then(function(){ okN++; }, function(e){ if(!firstErr) firstErr=e.message; });
        });
      });
      chain.then(function(){
        if (window.closeAllDialogs) window.closeAllDialogs();
        refresh();
        if (okN===rows.length) toastOk((isAr()?"تم استيراد ":"Imported ")+okN+(isAr()?" رابطًا — المحرك قبلها في قائمة الانتظار":" link(s) — the engine accepted them into the queue"));
        else toastErr("Imported "+okN+"/"+rows.length+" — engine error: "+(firstErr||"unknown"));
      });
    }catch(e){ toastErr((isAr()?"فشل الاستيراد — ":"Import failed — ")+e.message+" (real error, nothing faked)"); }
  };
  rd.readAsText(file);
};
/* runProbe — REAL engine probe (status, length, type, latency, accept-ranges) */
function realProbe(){
  var p = q("#probe"); if (!p) return;
  var urlEl = q("#addurlUrl");
  var url = (urlEl && urlEl.value || "").trim();
  if (!url){ if (window.resetProbe) window.resetProbe(); return; }
  p.className="probe";
  p.innerHTML = '<span class="scan"></span><span>Probing <b style="font-family:var(--mono);font-size:10px">'+esc(url.slice(0,42))+'…</b></span>';
  paintProbeAsidePending();
  rpc("probe", { url:url }).then(function(r){
    var eng = r && r.latency_ms!=null ? r.latency_ms+" ms" : "—";
    var len = r && r.length!=null ? fmtSize(+r.length) : (isAr()?"الحجم غير معلوم":"size unknown");
    p.className="probe done";
    p.innerHTML = '<b>✓ HTTP '+(r&&r.status!=null?r.status:"?")+'</b>'
      + '<code>final: '+esc(String((r&&r.final_url)||url).slice(0,48))+'</code>'
      + '<code>type: '+esc((r&&r.content_type)||"—")+'</code>'
      + '<span>'+len+' · '+eng+' · <b>'+(r&&r.accept_ranges?"resumable":"no range support")+'</b></span>';
    paintProbeAside(r);
    /* suggest a real filename from the probe (never invented — only when the engine measured one) */
    if (r && r.content_disposition){
      var m = /filename\*?=(?:UTF-8''|")?([^\";]+)/i.exec(r.content_disposition);
      if (m && m[1]){
        var sv = q("#fiSaveAs");
        if (sv && !sv.value){
          try { sv.value = decodeURIComponent(m[1].replace(/\"/g,"")); } catch(e){ sv.value = m[1]; }
        }
      }
    }
  }).catch(function(err){
    p.className="probe";
    p.innerHTML = '<b style="color:var(--bad)">✗ '+(isAr()?"فشل الفحص":"Probe failed")+' — '+esc(err.message)+'</b><span>'+(isAr()?"لا شيء مُختلق — المحرك لم يستطع قياس هذا الرابط":"nothing invented — the engine could not measure this URL")+'</span>';
    paintProbeAside(null);
  });
}
function paintProbeAside(r){
  var tile = q("#dlg-addurl .fi-file"); if (!tile) return;
  var b = q("b.num", tile), sp = q("span", tile), vc = q(".vchips", tile);
  if (r){
    if (b) b.textContent = r.length!=null ? fmtSize(+r.length) : (isAr()?"الحجم غير معلوم":"size unknown");
    if (sp) sp.textContent = (r.content_type||"—").split(";")[0];
    if (vc){
      /* a missing field is "—", not a ✗ that claims the server refused ranges */
      var arMark = r.accept_ranges===true ? "✓" : (r.accept_ranges===false ? "✗" : "—");
      var chips = ['<span class="vchip">Accept-Ranges '+arMark+'</span>'];
      if (r.content_disposition) chips.push('<span class="vchip">'+esc(String(r.content_disposition).slice(0,34))+'</span>');
      try { chips.push('<span class="vchip">'+esc(new URL(r.final_url||"").host)+'</span>'); } catch(e){}
      vc.innerHTML = chips.join("");
    }
  } else {
    if (b) b.textContent = "—";
    if (vc) vc.innerHTML = '<span class="vchip">'+(isAr()?"لا قياسات — فشل الفحص":"no measurements — probe failed")+'</span>';
  }
}
window.runProbe = realProbe;
/* input/paste on the URL field must reach the REAL probe only (kit bound the old fn directly) */
document.addEventListener("input", function(e){
  if (shotMode) return;
  if (e.target && e.target.id==="addurlUrl"){ e.stopPropagation(); realProbe(); }
}, true);
document.addEventListener("paste", function(e){
  if (shotMode) return;
  if (e.target && e.target.id==="addurlUrl"){ e.stopPropagation(); setTimeout(realProbe,0); }
}, true);
/* add-dialog fields the engine's add() cannot carry yet — honest note instead of silent ignore */
var deferredNotes = {};
function noteDeferredOnce(key){ if (deferredNotes[key]) return; deferredNotes[key]=true; toastWarn(msg(key)); }
document.addEventListener("change", function(e){
  if (shotMode) return;
  var el = e.target;
  if (!el || !el.closest || !el.closest("#dlg-addurl")) return;
  if ((el.tagName==="SELECT" && !el.id) || el.name==="sl" || (el.type==="password") || (el.type==="text" && el.placeholder && el.placeholder.indexOf("Optional note")===0)){
    noteDeferredOnce("engine-write");   /* queue select / speed-limit radio / login / description: no add() param */
  }
}, true);
/* verifyBridge — REAL rpc status (kit's version claimed success even when the ping failed) */
window.verifyBridge = engineChipCheck;
/* openDialog wrapper — repaint real values when dialogs open */
var origOpenDialog = window.openDialog;
window.openDialog = function(name){
  var r = origOpenDialog ? origOpenDialog.apply(this, arguments) : undefined;
  try {
    if (name==="progress") paintProgressNow();
    if (name==="settings"){ setTimeout(paintSettings, 350); honestSettingsNote(); }
    if (name==="addurl"){
      honestDiskNote();
      var u0 = q("#addurlUrl");
      if (!u0 || !String(u0.value||"").trim()) paintProbeAsideIdle();
    }
    if (name==="about") paintAboutEngine();
  } catch(e){}
  return r;
};
/* performRemove — REAL rpc remove (scope "files" alone is not supported by the engine: said honestly) */
window.performRemove = function(){
  var tgt = G("delTarget");
  if (!tgt || !tgt.id){ toastErr(isAr()?"لا يوجد عنصر محدد للحذف":"No item is selected for removal"); return; }
  var pick = q('#dlg-delete input[name=delScope]:checked');
  var scope = pick ? pick.value : "list";
  if (scope==="files"){
    toastWarn(isAr()?"الخيار «حذف الملفات فقط» غير مدعوم من المحرك حاليًا (remove يحذف السجل أيضًا) — اختر «من القائمة فقط» أو «كلاهما»"
                     :"\"Files only\" is not supported by the engine yet (remove() deletes the entry too) — choose \"list only\" or \"both\"");
    return; /* dialog stays open — nothing faked */
  }
  rpc("remove", { id:tgt.id, withFiles: scope==="both" }).then(function(){
    var nm = tgt.name;
    Gset("delTarget = null");
    if (window.closeAllDialogs) window.closeAllDialogs();
    refresh();
    toastOk(scope==="both" ? nm+" — removed from the list and the files were deleted by the engine"
                           : nm+" — removed from the list (files kept on disk)");
  }).catch(function(err){ toastErr(isAr()?"خطأ من المحرك — ":"Engine error — "+err.message); });
};

/* ================= actions wired to REAL rpc ================= */
function refresh(){ return pollOnce(); }
function needSel(){
  var it = selItem();
  if (!it) toastErr(isAr()?"حدد عنصرًا أولًا (انقر على صف)":"Select an item first (click a row)");
  return it;
}
function itemAction(op, id, label){
  var map = { pause:"pause", resume:"resume", retry:"retry", open:"openFile", openFolder:"openFolder" };
  var method = map[op] || op;
  return rpc(method, { id:String(id) }).then(function(){
    toastOk((label||"item")+" — "+method+" acknowledged by the engine");
    refresh();
  }).catch(function(err){ toastErr(isAr()?"خطأ من المحرك — ":"Engine error — "+err.message); });
}
function opAll(method, filterFn, verb, extra){
  var list = lastAdapted.filter(filterFn);
  if (!list.length){ toastOk(verb+" — "+(isAr()?"لا يوجد عنصر مطابق؛ لم يُرسل شيء إلى المحرك":"no matching items; nothing was sent to the engine")); return; }
  var errs = [];
  Promise.all(list.map(function(it){
    var params = { id: it.id }; if (extra) Object.keys(extra).forEach(function(k){ params[k]=extra[k]; });
    return rpc(method, params).catch(function(e){ errs.push(it.name+": "+e.message); });
  })).then(function(){
    if (errs.length) toastErr(verb+" — "+(list.length-errs.length)+"/"+list.length+" ok · first error: "+errs[0]);
    else toastOk(verb+" — "+list.length+" sent to the engine");
    refresh();
  });
}
function torrentAddFromDialog(dlg){
  var box = q("#magnetInput");
  var v = box ? String(box.value||"").trim() : "";
  if (!v){
    toastErr(isAr()? "الصق رابط magnet أو اختر ملف .torrent أولًا" : "Paste a magnet link or choose a .torrent file first");
    if (box) box.focus();
    return;
  }
  var params = /^magnet:\?/i.test(v) ? { uri: v } : { path: v };
  rpc("torrentAdd", params).then(function(r){
    var nm = (r && r.name) || v.slice(0,42);
    toastOk((isAr()?"أُضيف التورنت إلى المحرك: ":"Torrent added to the engine: ")+nm);
    if (box) box.value = "";
    if (window.closeAllDialogs) window.closeAllDialogs();
    refresh();
  }).catch(function(e){
    /* the dialog stays open and the engine's own reason is shown, never a silent no-op */
    toastErr((isAr()?"رفض المحرك التورنت — ":"The engine refused the torrent — ")+(e && e.message ? e.message : e));
  });
}

function addFlow(autoStart){
  var uEl = q("#addurlUrl");
  var url = (uEl && uEl.value || "").trim();
  if (!url){ toastErr(isAr()?"ألصق رابطًا أولًا — لا يوجد شيء لإضافته":"Paste a link first — there is nothing to add"); if (uEl) uEl.focus(); return; }
  /* a magnet is a torrent, not an HTTP download: the engine's add() refuses it unless
     is_torrent is set, so it goes to torrentAdd instead of failing with a bare error */
  if (/^magnet:\?/i.test(url)){
    rpc("torrentAdd", { uri: url }).then(function(r){
      toastOk((isAr()?"أُضيف التورنت: ":"Torrent added: ")+((r&&r.name)||url.slice(0,42)));
      if (window.closeAllDialogs) window.closeAllDialogs();
      refresh();
    }).catch(function(e){ toastErr((isAr()?"رفض المحرك التورنت — ":"The engine refused the torrent — ")+(e && e.message ? e.message : e)); });
    return;
  }
  var p = { url: url, autoStart: !!autoStart };
  var cat = q("#fiCat"); if (cat && cat.value) p.category = cat.value;
  var sv = q("#fiSaveAs"); var v = sv && sv.value ? sv.value.trim().replace(/[\\/]+$/,"") : "";
  if (v){
    var segs = v.split(/[\\/]/); var fn = segs.pop();
    if (fn) p.fileName = fn;
    if (segs.length) p.folder = segs.join("\\");
  }
  var seg = q("#connSlider"); if (seg && +seg.value>0) p.segments = +seg.value;
  var ck = q("#dlg-addurl .sg-body textarea"); if (ck && ck.value.trim()) p.cookies = ck.value.trim();
  var rf = ck && ck.parentElement ? q("input", ck.parentElement) : null;
  if (rf && rf.value.trim() && rf.value.indexOf("video-site.example")<0) p.referer = rf.value.trim(); /* skip the seeded demo value */
  rpc("add", p).then(function(res){
    var nm = p.fileName || url.split("?")[0].split("/").pop() || "download";
    toastOk((isAr()?"أُضيف إلى المحرك":"Added to the engine")+": "+nm+((res&&res.id)?(" · id "+res.id):"")+(autoStart?" · downloading":" · queued"));
    if (window.closeAllDialogs) window.closeAllDialogs();
    refresh();
  }).catch(function(err){ toastErr((isAr()?"رفض المحرك الطلب — ":"Engine refused the download — ")+err.message); /* dialog stays open */ });
}

/* settings: the engine answers `settings` for a read and `settingsWrite` for a change,
 * so the page is NOT read-only. The old banner claimed read-only on every open, which was
 * a false statement about the engine rather than an honest fallback (v2.18.3). A warning
 * now appears only when a real read fails, and it carries the engine's own message. */
function honestSettingsNote(){
  var d = q("#dlg-settings"); if (!d) return;
  var body = q(".dlg-body", d) || d;
  function warn(text){
    var b = body.querySelector(".a72-honest[data-a72-reason='settings']");
    if (!b){ b = document.createElement("div"); b.className="a72-honest"; b.setAttribute("data-a72-reason","settings"); body.insertBefore(b, body.firstChild); }
    b.textContent = "⚠ " + text;
  }
  if (!q("#a72EngSet")){
    rpc("settings").then(function(s){ lastSettings = s; paintSettings(s); }).catch(function(e){ warn(msg("settings") + " — " + (e && e.message ? e.message : e)); });
  } else if (lastSettings) paintSettings(lastSettings);
  /* the desktop shell owns autostart + balloon prefs; read them so the two rows show
   * the shell's real state instead of a markup default */
  if (window.a72ShellConfig && !a72ShellCfg){
    try { Promise.resolve(window.a72ShellConfig()).then(function(c){ a72ShellCfg = c; if (lastSettings) paintSettingsControls(lastSettings, c); }); } catch (e) {}
  } else if (a72ShellCfg && lastSettings) paintSettingsControls(lastSettings, a72ShellCfg);
}
function paintSettings(s){
  if (!s) return; lastSettings = s;
  function setSlider(id, valId, v, fmt){
    var r = q(id), el = q(valId);
    if (!r || !el || typeof +v !== "number" || isNaN(+v)) return;
    var x = +v; if (x < +r.min || x > +r.max) return;
    r.value = x;
    var p2 = (x - +r.min) / (+r.max - +r.min) * 100;
    r.style.setProperty("--fill", p2+"%");
    el.textContent = fmt ? fmt(x) : String(x);
  }
  setSlider("#maxConn", "#maxConnVal", s.max_segments);
  if (+s.speed_limit_kbps > 0) setSlider("#limSlider", "#limVal", Math.round(+s.speed_limit_kbps/1024), function(x){ return x+" MB/s"; });
  var dir = s.downloads_dir;
  if (dir){
    qa("#dlg-settings input").forEach(function(inp){ if (inp.value==="D:\\Downloads") inp.value = dir; });
    var pp = q("#pathPrev"); if (pp && !pp.dataset.a72real){ pp.value = dir; pp.dataset.a72real="1"; }
  }
  var clip = q("#tglClip");
  if (clip && typeof s.clipboard_monitor === "boolean") clip.classList.toggle("on", s.clipboard_monitor);
  qa("#dlg-settings .srow").forEach(function(row){
    var b = q(".info b", row); if (!b) return;
    var t = b.textContent.trim();
    if (t==="yt-dlp" && s.ytdlp_path!==undefined){
      var sp = q(".info span", row);
      if (sp) sp.textContent = "engine: "+(s.ytdlp_enabled?"enabled":"disabled")+(s.ytdlp_path?(" · "+s.ytdlp_path):" · no path set");
    }
    if (t==="FFmpeg" && s.ffmpeg_path!==undefined){
      var sp2 = q(".info span", row);
      if (sp2) sp2.textContent = "engine: "+(s.ffmpeg_enabled?"enabled":"disabled")+(s.ffmpeg_path?(" · "+s.ffmpeg_path):" · no path set");
    }
  });
  /* real engine settings JSON — live read */
  var d = q("#dlg-settings");
  var host = d && (q(".set-main", d)||q(".dlg-body", d)||d);
  if (host && !q("#a72EngSet", host)){
    var det = document.createElement("details"); det.id="a72EngSet"; det.className="seg-group";
    det.innerHTML = '<summary>Engine settings — live read</summary><div class="sg-body"><pre class="mono" style="font-size:10.5px;max-height:180px;overflow:auto;margin:0">'+
      esc(JSON.stringify(s, null, 2))+'</pre></div>';
    host.appendChild(det);
  }
  paintSettingsControls(s, a72ShellCfg);
}

/* ================= settings persistence (v2.18.3) =================
 * The settings screen used to flip a toggle and print "Changes apply live — no restart
 * needed" while nothing was written anywhere. Every control below now has a real
 * backing key: engine keys go through `settingsWrite` (validated, persisted to
 * settings.json, applied to the live engine), desktop-shell keys go through the
 * shell's own config, and each row is repainted from the REPLY — never from the click.
 * The footer turns green only after such a reply arrives. A control with no backing
 * implementation is disabled and says so instead of pretending to save.
 */
var A72_ENGINE_BOOL_ROWS = {
  "Clipboard monitor": "clipboard_monitor",
  "Mark Zone.Identifier (MotW)": "mark_web_files",
  "Scan completed downloads automatically": "auto_virus_scan"
};
var A72_SHELL_BOOL_ROWS = {
  "Start with Windows": "autostart",
  "Show balloons": "notify_on_complete"
};
var A72_ENGINE_TEXT_ROWS = { "Antivirus command": "virus_cmd" };
var A72_NO_BACKING = [
  "Event sounds", "Auto-capture extensions", "Check free disk space before start",
  "Detect file change on server", "Verify SHA-256 after assembly", "Resume support check",
  "Restart failed files", "When queue completes", "Hide ✕ for 5 minutes",
  "Adopt completed browser downloads", "afraim72:// protocol launch", "Capture .torrent & magnets"
];
var A72_QUEUE_ROWS = ["Main download queue", "Synchronization queue", "Video queue", "Nightly backups"];
var a72ShellCfg = null, a72ShellCfgLoading = false;

function a72Clock(){
  var d = new Date();
  function p2(n){ return (n < 10 ? "0" : "") + n; }
  return p2(d.getHours()) + ":" + p2(d.getMinutes()) + ":" + p2(d.getSeconds());
}
function a72Row(label){
  var rows = qa("#dlg-settings .srow"), i, b;
  for (i = 0; i < rows.length; i++){
    b = q(".info b", rows[i]);
    if (b && b.textContent.trim() === label) return rows[i];
  }
  return null;
}
function a72SetSaved(state, ar, en){
  var n = q("#setSaved"); if (!n) return;
  var colour = state === "saved" ? "var(--goodInk,#0F7B4F)" : state === "failed" ? "var(--badInk,#A82A2A)" : "var(--txt3)";
  var dot = n.querySelector(".dot");
  if (!dot){ dot = document.createElement("span"); dot.className = "dot"; dot.style.width = "6px"; dot.style.height = "6px"; n.insertBefore(dot, n.firstChild); }
  dot.style.background = colour;
  var keep = dot.outerHTML;
  n.innerHTML = keep;
  n.appendChild(document.createTextNode(isAr() ? ar : en));
  n.dataset.state = state;
}
function a72EngineWrite(patch, ar, en){
  a72SetSaved("saving", "…جاري الحفظ في المحرك", "Saving to the engine…");
  return rpc("settingsWrite", { patch: patch }).then(function(s){
    lastSettings = s;
    paintSettings(s);
    a72SetSaved("saved", "✓ حُفظت في المحرك " + a72Clock() + " — " + ar, "✓ Saved to the engine at " + a72Clock() + " — " + en);
    return s;
  }).catch(function(e){
    var m = e && e.message ? e.message : String(e);
    a72SetSaved("failed", "⚠ رفض المحرك الحفظ — " + m, "⚠ The engine refused the write — " + m);
    throw e;
  });
}
function a72ShellWrite(patch, ar, en){
  var set = window.a72ShellSet, cfg = window.a72ShellConfig;
  if (!set || !cfg){
    var no = isAr() ? "طبقة سطح المكتب غير محمّلة في هذه النافذة" : "the desktop layer is not loaded in this window";
    a72SetSaved("failed", "⚠ " + no, "⚠ " + no);
    return Promise.reject(new Error(no));
  }
  a72SetSaved("saving", "…جاري الحفظ في تطبيق سطح المكتب", "Saving in the desktop app…");
  var call = (patch && patch.autostart !== undefined) ? window.a72Autostart(patch.autostart) : set(patch);
  return Promise.resolve(call).then(function(res){
    if (res && res.ok === false) throw new Error(res.error || "the desktop shell refused the change");
    return cfg();
  }).then(function(c){
    a72ShellCfg = c;
    paintSettingsControls(lastSettings, c);
    a72SetSaved("saved", "✓ حُفظت في تطبيق سطح المكتب " + a72Clock() + " — " + ar, "✓ Saved in the desktop app at " + a72Clock() + " — " + en);
    return c;
  }).catch(function(e){
    var m = e && e.message ? e.message : String(e);
    a72SetSaved("failed", "⚠ " + m, "⚠ " + m);
    throw e;
  });
}
function a72MarkNoBacking(row, why, text){
  if (!row || row.dataset.a72nobacking) return;
  row.dataset.a72nobacking = "1";
  var ctl = q(".ctl", row);
  if (ctl){
    qa("span, select, input, button", ctl).forEach(function(el){
      el.style.pointerEvents = "none";
      el.style.opacity = ".55";
      el.setAttribute("aria-disabled", "true");
      el.removeAttribute("data-toast");
      if (el.tagName === "BUTTON") el.disabled = true;
      if (el.tagName === "INPUT") el.disabled = true;
      if (el.tagName === "SELECT") el.disabled = true;
    });
  }
  var sp = q(".info span", row);
  if (sp){
    if (sp.dataset.a72orig === undefined) sp.dataset.a72orig = sp.textContent;
    sp.textContent = text || ((isAr() ? "غير متاح في هذه النسخة — لا يوجد مفتاح في المحرك يخزّنه" : "Not available in this build — the engine has no key behind it") + (why ? (" · " + why) : ""));
  }
}
function a72Unmark(row){
  if (!row || !row.dataset.a72nobacking) return;
  delete row.dataset.a72nobacking;
  var ctl = q(".ctl", row);
  if (ctl){
    qa("span, select, input, button", ctl).forEach(function(el){
      el.style.pointerEvents = "";
      el.style.opacity = "";
      el.removeAttribute("aria-disabled");
      if (el.tagName === "BUTTON") el.disabled = false;
      if (el.tagName === "INPUT") el.disabled = false;
      if (el.tagName === "SELECT") el.disabled = false;
    });
  }
  var sp = q(".info span", row);
  if (sp && sp.dataset.a72orig !== undefined) sp.textContent = sp.dataset.a72orig;
}
function paintSettingsControls(s, cfg){
  if (!s) return;
  /* engine-backed booleans */
  Object.keys(A72_ENGINE_BOOL_ROWS).forEach(function(label){
    var row = a72Row(label), tgl = row && q(".tgl", row);
    if (tgl) tgl.classList.toggle("on", !!s[A72_ENGINE_BOOL_ROWS[label]]);
  });
  Object.keys(A72_SHELL_BOOL_ROWS).forEach(function(label){
    var row = a72Row(label), tgl = row && q(".tgl", row);
    if (!tgl) return;
    var key = A72_SHELL_BOOL_ROWS[label];
    if (!cfg){
      tgl.classList.remove("on");
      a72MarkNoBacking(row, "", isAr() ? "افتح تطبيق سطح المكتب على Windows لتغيير هذا الخيار" : "Open the Windows app to change this");
      return;
    }
    a72Unmark(row);
    tgl.classList.toggle("on", !!cfg[key]);
  });
  /* engine-backed text */
  Object.keys(A72_ENGINE_TEXT_ROWS).forEach(function(label){
    var row = a72Row(label), inp = row && q("input", row);
    if (inp && document.activeElement !== inp) inp.value = s[A72_ENGINE_TEXT_ROWS[label]] || "";
  });
  /* max connections per download = max_segments (the engine's own field) */
  var mc = q("#maxConn");
  if (mc && typeof s.max_segments === "number" && document.activeElement !== mc){
    mc.value = s.max_segments;
    var mcv = q("#maxConnVal"); if (mcv) mcv.textContent = String(s.max_segments);
    var pct = (s.max_segments - +mc.min) / (+mc.max - +mc.min) * 100;
    mc.style.setProperty("--fill", pct + "%");
  }
  /* header speed-limit toggle + clipboard toggle */
  var ts = q("#tglSpeed");
  if (ts) ts.classList.toggle("on", !!s.speed_limit_enabled);
  var lb = q("#limBadge");
  if (lb) lb.textContent = s.speed_limit_enabled ? (Math.round((+s.speed_limit_kbps || 0) / 1024 * 10) / 10) + " MB/s cap" : "uncapped";
  var tc = q("#tglClip");
  if (tc) tc.classList.toggle("on", !!s.clipboard_monitor);
  /* categories: the real ones from the engine, nothing invented */
  var cats = Array.isArray(s.categories) ? s.categories : [];
  ["Video", "Music", "Programs", "Documents", "Compressed", "Games"].forEach(function(name, i){
    var row = a72Row(name); if (!row) return;
    var cat = cats[i];
    var sp = q(".info span", row);
    if (!cat){
      row.style.display = "none";
      return;
    }
    var b = q(".info b", row); if (b) b.textContent = cat.name || name;
    if (sp) sp.textContent = (cat.folder || "—") + (cat.extensions && cat.extensions.length ? (" · " + cat.extensions.join(" ")) : "");
  });
  /* queues: the engine's real queue list */
  var qs = Array.isArray(s.queues) ? s.queues : [];
  A72_QUEUE_ROWS.forEach(function(name, i){
    var row = a72Row(name); if (!row) return;
    var qu = qs[i];
    var sp = q(".info span", row), chip = q(".chip", row);
    if (!qu){ row.style.display = "none"; return; }
    var b = q(".info b", row); if (b) b.textContent = qu.name || name;
    if (sp) sp.textContent = "max_concurrent: " + (qu.max_concurrent === undefined ? "—" : qu.max_concurrent);
    if (chip){
      var on = qu.enabled === undefined ? true : !!qu.enabled;
      chip.textContent = on ? (isAr() ? "مفعّلة" : "enabled") : (isAr() ? "موقوفة" : "disabled");
      chip.className = "chip static" + (on ? "" : " s-warn");
    }
  });
  /* no backing implementation → say so, never a dead toggle */
  A72_NO_BACKING.forEach(function(label){ a72MarkNoBacking(a72Row(label)); });
}

/* clicks on a toggle: capture before the kit's own handler so no class flips before
 * the engine answers. */
document.addEventListener("click", function(ev){
  var t = ev.target; if (!t || !t.closest) return;
  var tgl = t.closest("[data-tgl]"); if (!tgl) return;
  var row = tgl.closest(".srow");
  var label = row ? ((q(".info b", row) || {}).textContent || "").trim() : "";
  var kind = null, key = null;
  if (tgl.id === "tglSpeed") kind = "speed";
  else if (tgl.id === "tglClip") kind = "clip";
  else if (A72_ENGINE_BOOL_ROWS[label]){ kind = "engine"; key = A72_ENGINE_BOOL_ROWS[label]; }
  else if (A72_SHELL_BOOL_ROWS[label]){ kind = "shell"; key = A72_SHELL_BOOL_ROWS[label]; }
  if (!kind) return;
  ev.preventDefault();
  ev.stopPropagation();
  if (tgl.getAttribute("aria-busy") === "1") return;
  tgl.setAttribute("aria-busy", "1");
  function done(){ tgl.removeAttribute("aria-busy"); }
  if (kind === "speed"){
    var on = !(lastSettings && lastSettings.speed_limit_enabled);
    var slider = q("#limSlider");
    var mbps = slider ? +slider.value : 25;
    var bps = on ? Math.round(mbps * 1024 * 1024) : 0;
    a72EngineWrite({ speed_limit_enabled: on, speed_limit_bps: bps },
      (on ? "حدّ السرعة مفعّل عند " : "حدّ السرعة موقوف ") + mbps + " MB/s",
      (on ? "speed limit on at " : "speed limit off ") + mbps + " MB/s").then(done, done);
    return;
  }
  if (kind === "clip"){
    var con = !(lastSettings && lastSettings.clipboard_monitor);
    a72EngineWrite({ clipboard_monitor: con },
      con ? "مراقبة الحافظة مفعّلة" : "مراقبة الحافظة موقوفة",
      con ? "clipboard monitor on" : "clipboard monitor off").then(done, done);
    return;
  }
  if (kind === "engine"){
    var v = !!(lastSettings && lastSettings[key]);
    var patch = {}; patch[key] = !v;
    a72EngineWrite(patch, key + " = " + String(!v), key + " = " + String(!v)).then(done, done);
    return;
  }
  /* shell rows */
  var onS = !(a72ShellCfg && a72ShellCfg[key]);
  var p2 = {}; p2[key] = onS;
  a72ShellWrite(p2, key + " = " + String(onS), key + " = " + String(onS)).then(done, done);
}, true);

/* sliders and text fields write through the same path on change */
document.addEventListener("change", function(ev){
  var t = ev.target; if (!t || !t.closest) return;
  if (t.id === "maxConn"){
    var v = Math.round(+t.value);
    a72EngineWrite({ max_segments: v }, "عدد الاتصالات لكل تنزيل = " + v, "max connections per download = " + v).catch(function(){});
    return;
  }
  if (t.id === "limSlider"){
    var mbps = Math.round(+t.value);
    var bps = Math.round(mbps * 1024 * 1024);
    a72EngineWrite({ speed_limit_enabled: true, speed_limit_bps: bps }, "حدّ السرعة = " + mbps + " MB/s", "speed limit = " + mbps + " MB/s").catch(function(){});
    return;
  }
  var row = t.closest(".srow");
  var label = row ? ((q(".info b", row) || {}).textContent || "").trim() : "";
  if (A72_ENGINE_TEXT_ROWS[label] && t.tagName === "INPUT"){
    var patch = {}; patch[A72_ENGINE_TEXT_ROWS[label]] = t.value;
    a72EngineWrite(patch, A72_ENGINE_TEXT_ROWS[label] + " حُفظ", A72_ENGINE_TEXT_ROWS[label] + " saved").catch(function(){});
  }
}, true);

function honestDiskNote(){
  /* v2.18.4: the footer used to read "Disk space: 412 GB free — enough for 19.79 MB",
     a number no engine call ever produced. There is no free-space RPC yet, so the line
     says what actually happens (the engine checks before it starts) and carries no value. */
  var n = q("#dlg-addurl .dlg-foot .note"); if (!n) return;
  n.className = "note";
  n.textContent = "⚠ " + (isAr()?"التحقق من مساحة القرص يجري داخل المحرك قبل بدء التحميل":"Disk space is verified by the engine before the download starts.");
}
/* the aside before any probe: no size, no type, no chip that implies a measurement */
function paintProbeAsideIdle(){
  var tile = q("#dlg-addurl .fi-file"); if (!tile) return;
  var b = q("b.num", tile), sp = q("span", tile), vc = q(".vchips", tile);
  if (b) b.textContent = "—";
  if (sp) sp.textContent = "—";
  if (vc) vc.innerHTML = '<span class="vchip">' + (isAr() ? "لم يُفحص بعد" : "Not probed yet") + "</span>";
}
/* the aside starts with no measurements — the kit's staged 19.79 MB / ETag chips are gone */
function paintProbeAsidePending(){
  var tile = q("#dlg-addurl .fi-file"); if (!tile) return;
  var b = q("b.num", tile), sp = q("span", tile), vc = q(".vchips", tile);
  if (b) b.textContent = "—";
  if (sp) sp.textContent = isAr() ? "جارٍ الفحص" : "probing…";
  if (vc) vc.innerHTML = '<span class="vchip">' + (isAr() ? "لا قياسات بعد" : "no measurements yet") + "</span>";
}
function paintAboutEngine(){
  var d = q("#dlg-about"); if (!d) return;
  var el = q("#a72AboutEngine");
  if (!el){
    var body = q(".dlg-body", d) || d;
    el = document.createElement("div"); el.id="a72AboutEngine"; el.className="micro"; el.style.marginTop="8px";
    body.appendChild(el);
  }
  el.textContent = "Engine RPC: "+(connected ? ("live · v"+(version||"?")+" · "+Math.round(latencyMs)+" ms") : "offline — "+(lastError||"…"));
  /* audit item 11: a real update path the owner can reach — the engine queries the
   * release, and a download is refused unless it matches the published SHA256SUMS.txt */
  if (!q("#a72UpdateBtn")){
    var btn = document.createElement("button");
    btn.id = "a72UpdateBtn"; btn.className = "btn gho sm"; btn.style.marginTop = "8px";
    btn.textContent = isAr() ? "التحقّق من التحديثات" : "Check for updates";
    btn.addEventListener("click", function(){ window.a72CheckUpdate(); });
    (q(".dlg-body", d) || d).appendChild(btn);
  }
}
window.a72CheckUpdate = function(){
  toastWarn(isAr() ? "أتحقّق من الإصدارات على GitHub…" : "Checking the GitHub releases…");
  rpc("updateCheck").then(function(r){
    if (!r) return;
    if (!r.newer){
      toastOk((isAr() ? "أنت على أحدث إصدار " : "You are on the latest release ") + (r.current || "?"));
      return;
    }
    var ask = isAr()
      ? ("إصدار أحدث " + r.latest + " موجود — أُنزّله وأتحقّق من بصمته؟ (لن يُشغَّل تلقائياً)")
      : ("A newer release " + r.latest + " exists — download and verify it? (it will not be run automatically)");
    if (!(window.confirm && window.confirm(ask))) return;
    rpc("updateDownload", { url: r.installer, sumsUrl: r.sums }).then(function(d){
      toastOk((isAr() ? "نُزّل وتحقّقت بصمته: " : "Downloaded and verified: ") + d.path + " · sha256 " + String(d.sha256).slice(0, 16) + "…");
    }).catch(function(e){
      toastErr((isAr() ? "فشل التنزيل أو التحقّق — " : "Download or verification failed — ") + (e && e.message ? e.message : e));
    });
  }).catch(function(e){
    toastErr((isAr() ? "تعذّر التحقّق من التحديث — " : "Update check failed — ") + (e && e.message ? e.message : e));
  });
};
function exportLog(){
  Promise.all([ rpc("settings"), rpc("state") ]).then(function(rs){
    var blob = new Blob([JSON.stringify({ app:"AFRAIM72", exported:new Date().toISOString(), settings:rs[0], state:rs[1] }, null, 2)],{type:"application/json"});
    var a=document.createElement("a"); a.href=URL.createObjectURL(blob); a.download="afraim72-log.json";
    document.body.appendChild(a); a.click(); a.remove();
    toastOk("Log exported — engine settings + current state (the engine has no event-log RPC yet)");
  }).catch(function(e){ toastErr("Log export failed — "+e.message); });
}

/* ================= capture-phase click routing ================= */
var HANDLED_ACT = {
  "start-now":       function(){ addFlow(true); },
  "add-later":       function(){ addFlow(false); },
  "add-queue":       function(){ addFlow(false); },
  "resume-all":      function(){ opAll("resume", function(i){ return i.status!=="complete" && i.status!=="downloading"; }, "Resume all"); },
  "pause-all":       function(){ opAll("pause", function(i){ return i.status==="downloading"; }, "Pause all"); },
  "pause-item":      function(){ var it=needSel(); if (it) itemAction("pause", it.id, it.name); },
  "retry-failed":    function(){ opAll("retry", function(i){ return i.status==="failed"; }, "Retry failed"); },
  "del-done":        function(){ opAll("remove", function(i){ return i.status==="complete"; }, "Clear completed", { withFiles:false }); },
  "remove-item":     function(){
    var it = needSel(); if (!it) return;
    Gset("delTarget = null");
    if (window.openRemoveDialog) window.openRemoveDialog(it);
  },
  "torrent-add":     function(act){ torrentAddFromDialog(act.closest(".dialog")||q("#dlg-torrent")); },
  "torrentfiles-add":function(act){ honestBannerIn(act.closest(".dialog")||"dlg-torrentfiles","torrent"); },
  "video-start":     function(act){ honestBannerIn(act.closest(".dialog")||"dlg-video","ytdlp"); },
  "video-later":     function(act){ honestBannerIn(act.closest(".dialog")||"dlg-video","ytdlp"); },
  "sched-start":     function(act){ honestBannerIn(act.closest(".dialog")||"dlg-scheduler","scheduler"); },
  "sched-stop":      function(act){ honestBannerIn(act.closest(".dialog")||"dlg-scheduler","scheduler"); },
  "sched-apply":     function(act){ honestBannerIn(act.closest(".dialog")||"dlg-scheduler","scheduler"); if (q("#dlg-settings")) { honestSettingsNote(); refresh(); } },
  "send-feedback":   function(act){ honestBannerIn(act.closest(".dialog")||"dlg-about","feedback"); }
};
var CTX_ACT = {
  ctxOpen:        "open",        /* openFile */
  ctxOpenFolder:  "openFolder",
  ctxRedownload:  "retry",
  ctxResume:      "resume",
  ctxStop:        "pause"
};
function classifyToast(t){
  t = String(t||"");
  if (/prototype 🙂/.test(t)) return "keep";            /* honest statement as-is */
  if (/torrent|DHT|magnet/i.test(t)) return "torrent";
  if (/Save-As|Folder picker|Browse for folder|Disk Cleanup|new tab|new window|incognito|Save link as/i.test(t)) return "native";
  if (/a72_|pack|italiano/i.test(t)) return "packs";
  if (/Subtitles|Audio streams|Quality menu|Clip mode|Tag picker|Queued 1080p/i.test(t)) return "ytdlp";
  if (/category|Settings reset|Staging|Bridge token|queue/i.test(t)) return "engine-write";
  return "generic";
}
function handleToastBtn(text, btn){
  var it = selItem();
  switch (text){
    case "Link address copied":
      if (it && it.url && navigator.clipboard && navigator.clipboard.writeText){
        navigator.clipboard.writeText(it.url).then(function(){ toastOk("Copied the real engine URL of "+it.name); }, function(){ toastErr("Clipboard write was blocked by the browser"); });
      } else toastErr(isAr()?"لا يوجد رابط حقيقي لنسخه":"There is no real URL to copy");
      return;
    case "Download address refreshed — ETag re-verified":
      if (it && it.url){
        rpc("probe",{ url: it.url }).then(function(r){
          toastOk("Re-probed "+it.name+" — HTTP "+r.status+" · "+(r.length!=null?fmtSize(+r.length):"size ?")+" · "+r.latency_ms+" ms"+(r.accept_ranges?" · resumable":" · no ranges"));
        }).catch(function(e){ toastErr("Re-probe failed — "+e.message); });
      } else toastErr(isAr()?"لا يوجد عنصر محدد":"No item selected");
      return;
    case "Sent to queue — position 2": {
      var pop = btn.closest(".extpop") || document;
      var cp = q("[data-copy]", pop);
      if (cp && /^https?:/i.test(cp.dataset.copy||"")){
        rpc("add",{ url: cp.dataset.copy, autoStart:false }).then(function(res){
          toastOk("Added to the engine queue"+((res&&res.id)?(" · id "+res.id):"")); refresh();
        }).catch(function(e){ toastErr("Engine refused — "+e.message); });
      } else honestToast("generic");
      return;
    }
    case "Opening AFRAIM72 main window…":
      if (window.closeAllDialogs) window.closeAllDialogs();
      if (window.gotoShot) window.gotoShot("dashboard");
      toastOk("Main window opened (real navigation)");
      return;
    case "Log attached (settings + last 50 events)":
      exportLog(); return;
    default: {
      var kind = classifyToast(text);
      if (kind==="keep"){ toastOk(text); return; }
      toastErr(msg(kind));
    }
  }
}
function onClickCapture(e){
  if (shotMode) return;
  var t = e.target;
  if (!t || !t.closest) return;

  /* The action belongs to the row it was clicked in. Selection used to be tracked by a
   * separate listener registered after this one, so a click on a row's own button ran this
   * handler first and the action went to whatever was selected before it — usually the
   * first item in the list, or nothing at all while the kit's `+data-id` selection held a
   * NaN. Reading the clicked row here makes the id the user sees the id that is sent. */
  var clickedRow = t.closest(".qrow");
  if (clickedRow && clickedRow.dataset.id) bridgeSel = String(clickedRow.dataset.id);

  /* per-row / per-card buttons -> REAL engine calls */
  var a2 = t.closest("[data-act2]");
  if (a2){
    e.stopPropagation(); e.preventDefault();
    var op = a2.dataset.act2, id = a2.dataset.id;
    var it = byId.get(String(id));
    itemAction(op, id, it ? it.name : ("item "+id));
    return;
  }
  /* main [data-act] buttons */
  var act = t.closest("[data-act]");
  if (act && HANDLED_ACT[act.dataset.act]){
    e.stopPropagation(); e.preventDefault();
    HANDLED_ACT[act.dataset.act](act, e);
    return;
  }
  /* context menu — real engine calls by id */
  for (var ctxId in CTX_ACT){
    if (t.id===ctxId || t.closest("#"+ctxId)){
      e.stopPropagation(); e.preventDefault();
      var cit = needSel(); if (!cit) return;
      itemAction(CTX_ACT[ctxId], cit.id, cit.name);
      return;
    }
  }
  /* honest-deferred kit controls */
  /* .torrent picker: the desktop shell returns a path, the engine reads the file itself */
  if (t.closest("#btnTorPick")){
    e.stopPropagation(); e.preventDefault();
    if (typeof window.a72PickTorrentFile !== "function"){
      toastErr(isAr()? "اختيار ملف .torrent يحتاج تطبيق سطح المكتب — الصق رابط magnet بدلًا منه" : "Choosing a .torrent file needs the desktop app — paste a magnet link instead");
      return;
    }
    window.a72PickTorrentFile().then(function(p){
      if (!p) return;
      toastOk((isAr()?"أُضيف ملف التورنت: ":"Torrent file added: ")+p);
      refresh();
    }).catch(function(err){
      toastErr((isAr()?"فشل إضافة ملف التورنت — ":"Could not add the torrent file — ")+(err && err.message ? err.message : err));
    });
    return;
  }
  if (t.closest("#btnAnalyze")){ e.stopPropagation(); e.preventDefault(); honestBannerIn(t.closest(".dialog")||"dlg-video","ytdlp"); return; }
  if (t.closest("#cctxA72")){ e.stopPropagation(); e.preventDefault(); honestBannerIn(t.closest(".dialog")||"dlg-browserctx","bridge"); return; }
  if (t.closest("#fpill")){
    e.stopPropagation(); e.preventDefault();
    var pop = t.closest(".extpop") || document;
    var cp = q("[data-copy]", pop);
    if (cp && /^https?:/i.test(cp.dataset.copy||"")){
      if (window.openDialog) window.openDialog("addurl");
      var u = q("#addurlUrl"); if (u) u.value = cp.dataset.copy;
      realProbe();
      toastOk("Sent to the engine — probing the real link now");
    } else honestToast("generic");
    return;
  }
  /* data-bridge Connect/Reconnect — REAL rpc measurement, not an HMAC pantomime */
  var bb = t.closest("[data-bridge]");
  if (bb){
    e.stopPropagation(); e.preventDefault();
    var card = bb.closest(".bcard");
    var st = card && q(".st", card);
    var t0 = performance.now();
    if (st){ st.className="st verify"; st.innerHTML='<span class="dot b pulse"></span>Measuring engine RPC…'; }
    rpc("settings").then(function(s){
      var ms = Math.round(performance.now()-t0);
      if (st){ st.className="st ok"; st.innerHTML='<span class="dot g"></span>Engine RPC answered · '+ms+' ms'; }
      toastOk("Engine RPC verified in "+ms+" ms — settings read succeeded");
      paintSettings(s);
    }).catch(function(err){
      if (st){ st.className="st err"; st.innerHTML='<span class="dot"></span>Engine unreachable — '+esc(err.message); }
      toastErr("Bridge check failed honestly — "+err.message);
    });
    return;
  }
  /* engine chip click — real re-check */
  if (t.closest("#bridgeChip")){
    e.stopPropagation(); e.preventDefault();
    var tt0 = performance.now();
    rpc("state").then(function(d){
      var ms = Math.round(performance.now()-tt0);
      toastOk("Engine answered in "+ms+" ms — "+(Array.isArray(d.items)?d.items.length:0)+" item(s) · v"+(d.version||"?"));
      latencyMs = performance.now()-tt0; ingestState(d);
    }).catch(function(err){ toastErr("Engine check failed — "+err.message); });
    return;
  }
  /* Sim toggle — permanently honest */
  if (t.closest("#btn-sim")){
    e.stopPropagation(); e.preventDefault();
    Gset("simOn = false");
    var sb = t.closest("#btn-sim");
    sb.classList.remove("on"); sb.textContent = "Sim ✕ (real engine)";
    toastOk(isAr()?"المحاكاة مغلقة نهائيًا — كل الأرقام الآن حية من المحرك أو تفشل بأمانة"
                  :"Simulation permanently off — every number now comes from the engine (or fails honestly)");
    return;
  }
  /* speed-limit toggle — the engine owns the real limit; no write RPC exists */
  if (t.closest("#tglSpeed")){
    e.stopPropagation(); e.preventDefault();
    var tg = t.closest("#tglSpeed"); tg.classList.remove("on");
    honestToast("engine-write");
    return;
  }
  /* every remaining data-toast button is a fake toast by design — intercept ALL of them */
  var tb = t.closest("[data-toast]");
  if (tb){
    e.stopPropagation(); e.preventDefault();
    handleToastBtn(tb.dataset.toast, tb);
    return;
  }
}
document.addEventListener("click", onClickCapture, true);

/* track the real selected row (kit selection uses +data-id which breaks on uuid ids) */
document.addEventListener("click", function(e){
  var row = e.target.closest ? e.target.closest(".qrow") : null;
  if (row && row.dataset.id){ bridgeSel = String(row.dataset.id); paintProgressNow(); }
}, false);
document.addEventListener("contextmenu", function(e){
  var row = e.target.closest ? e.target.closest(".qrow") : null;
  if (row && row.dataset.id) bridgeSel = String(row.dataset.id);
}, true);
/* keyboard Delete — open the REAL remove dialog for the selected row */
document.addEventListener("keydown", function(e){
  if (shotMode) return;
  if ((e.key==="Delete"||e.key==="Del") && document.activeElement && !/INPUT|TEXTAREA/.test(document.activeElement.tagName)){
    var ov = q("#overlay");
    if (ov && !ov.classList.contains("on")){
      var it = needSel();
      if (it){ e.preventDefault(); e.stopPropagation(); Gset("delTarget = null"); if (window.openRemoveDialog) window.openRemoveDialog(it); }
    }
  }
}, true);

/* ================= window.A72 — the public adapter API ================= */
window.A72 = {
  rpc: rpc,
  state: function(){ return rpc("state"); },
  list: function(){ return rpc("list"); },
  settings: function(){ return rpc("settings"); },
  add: function(opts){ return rpc("add", opts||{}); },
  pause: function(id){ return rpc("pause", { id:id }); },
  resume: function(id){ return rpc("resume", { id:id }); },
  retry: function(id){ return rpc("retry", { id:id }); },
  remove: function(id, withFiles){ return rpc("remove", { id:id, withFiles: !!withFiles }); },
  openFile: function(id){ return rpc("openFile", { id:id }); },
  openFolder: function(id){ return rpc("openFolder", { id:id }); },
  probe: function(url){ return rpc("probe", { url:url }); },
  probeLinks: function(urls){ return rpc("probeLinks", { urls: urls }); },
  onState: function(fn){ if (typeof fn==="function") hooks.push(fn); },
  offState: function(fn){ var i = hooks.indexOf(fn); if (i>-1) hooks.splice(i,1); },
  refresh: refresh,
  isConnected: function(){ return connected; },
  honest: function(dlgId, reason){ if (dlgId) honestBannerIn(dlgId, reason||"generic"); else honestToast(reason||"generic"); },
  probePageLinks: probePageLinks,
  adapted: function(){ return lastAdapted.slice(); },
  live: live
};

/* The screen wiring (wiring.js) and the desktop shell hooks (desktop.js) call
 * window.rpc directly. It used to live only inside this IIFE, so every one of those
 * calls fell through to "no rpc" in the live app — the Statistics screen could not
 * read the engine at all — while shot mode hid it behind staged data. The entry point
 * the wiring calls now exists on window, and window.A72.rpc stays as the second seam. */
window.rpc = rpc;


/* The About dialog used to carry a hardcoded "Version 1.0.0 · Build 72" that no build
 * ever produced. It now shows what the engine reports, and a dash until it answers. */
function paintVersion(){
  var about = q("#aboutVersion");
  if (about) about.textContent = version ? ("Version " + version) : "Version —";
  var inst = q("#updState-app");
  if (inst) inst.textContent = version ? ("installed " + version) : "installed —";
}

/* ================= boot ================= */
if (!shotMode){
  Gset("simOn = false");                     /* the kit's fake simulation never runs again */
  Gset("speedLimitOn = false");       /* v2.18.4: the engine decides, not the kit */
  var arr0 = kitItems();
  if (arr0){ arr0.length = 0; if (window.renderDashboard) window.renderDashboard(); }  /* clear the demo seed immediately */
  setInterval(pollOnce, POLL_MS);
  pollOnce();
  paintVersion();
  console.log("[A72] bridge-real active — POST /rpc + 800ms state poll; simulation off; kit controls wired to the real engine");
} else {
  console.log("[A72] shot mode (?shot=1) — bridge passive so reference screenshots keep their staged data");
}
})();
