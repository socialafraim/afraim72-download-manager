/* ================= AFRAIM72 — bridge-real.js (T6-A16 + R2-06 wiring) =================
   Real engine adapter: every visible control either
     A) calls the REAL engine over POST /rpc (methods: list/state/add/pause/
        resume/retry/remove/probe/probeLinks/settings/openFile/openFolder +
        R2: moveRename/queueMove/itemMeta/settingsWrite/schedulerGet/schedulerSet/
        rssAdd/rssList/rssRemove/rssRefresh/videoProbe/videoDownload/
        bridgeRegenerate/feedbackSend + torrentAdd/torrentList/torrentDetails/
        torrentPause/torrentResume/torrentRecheck/torrentRemove),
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

/* ---------- honest message catalog (AR/EN twins) — R2-06: rewritten for the
   RPCs that NOW EXIST. A message stays only where a capability is genuinely
   absent (native dialogs, pack install, per-file torrent selection, reset RPC). ---------- */
var MSG = {
  torrent:      { ar:"لا يوجد مصدر تورنت حقيقي (مغناطيس أو ملف ‎.torrent) هنا — لن يُختلق شيء؛ ألصق مغناطيسًا أو اختر ملفًا حقيقيًا", en:"No real torrent source (magnet or .torrent file) is present here — nothing will be invented; paste a magnet or pick a real file." },
  ytdlp:        { ar:"شغّل «تحليل» أولًا — المحرك يعيد جواب yt-dlp الحقيقي أو خطأه الصادق (مثل: yt-dlp غير مثبّت في هذه البيئة)", en:"Run Analyze first — the engine returns yt-dlp's real answer or its honest error (e.g. yt-dlp is not installed in this environment)." },
  scheduler:    { ar:"المحرك يخزّن نوافذ الوقت فقط (schedulerSet) — «كل ساعة/إعادة المحاولة/الحصة» حقول واجهة لا تُحفظ في المحرك، لن تُزيَّف", en:"The engine stores time windows only (schedulerSet) — every-h/retries/quota are UI fields the engine does not persist; nothing is invented." },
  settings:     { ar:"الكتابة متاحة الآن عبر settingsWrite — المفاتيح المسموحة فقط: downloads_dir · user_agent · speed_limit_enabled · speed_limit_bps · categories · queues · scheduler · saved_sites · language — والرد بالإعدادات الكاملة الفعّالة", en:"Writing is now real via settingsWrite — whitelisted keys only: downloads_dir · user_agent · speed_limit_enabled · speed_limit_bps · categories · queues · scheduler · saved_sites · language — the reply is the full effective settings." },
  feedback:     { ar:"الإرسال حقيقي — السطر يُكتب في feedback.log داخل مجلد بيانات المحرك", en:"Sending is real — the line lands in feedback.log inside the engine's data dir." },
  native:       { ar:"هذه الوظيفة تحتاج تطبيق سطح المكتب (حوارات النظام الأصلية) — غير متاحة في هذه الجلسة", en:"This needs the desktop app (native OS dialogs) — not available in this session." },
  packs:        { ar:"تثبيت حزم اللغات يحتاج تطبيق سطح المكتب — اللغات الثمانية المدمجة تعمل الآن بشكل حي", en:"Language-pack install needs the desktop app — the 8 built-in languages already switch live." },
  "engine-write":{ ar:"المحرك لا يوفر RPC لهذه الوظيفة — لن تُزيَّف النتيجة", en:"The engine has no RPC for this — the result will not be faked." },
  bridge:       { ar:"لا رابط حقيقي في سياق هذه الصفحة — لن يُختلق تحميل (قائمة المتصفح هنا مشهد عرض فقط)", en:"No real link exists in this page context — no download will be invented (this browser menu is a display scene)." },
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
    "border:1px solid rgba(226,76,76,.45);color:#C33;border-radius:10px;padding:7px 10px;" +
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
function adapt(raw){
  var segs = Array.isArray(raw.seg) ? raw.seg : (Array.isArray(raw.segments) ? raw.segments : []);
  var recv = 0, parts = [];
  for (var i=0;i<segs.length;i++){
    var s = segs[i];
    var r = +s.received||0; recv += r;
    var span = Math.max(0, (+s.end||0)-(+s.start||0)+1);
    parts.push({ size: span, frac: span>0 ? Math.min(1, r/span) : 0 });
  }
  var stRaw = String(raw.state==null?"":raw.state);
  var st = stRaw.toLowerCase();
  var status = ({ queued:"queued", probing:"downloading", downloading:"downloading",
                  assembling:"downloading", paused:"paused", completed:"complete",
                  failed:"failed", missing:"missing" })[st] || "queued";
  var total = +raw.total_size||0; if (total<0) total = 0;      /* engine uses -1 for unknown */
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
    engineState: stRaw || status, isTorrent: !!raw.is_torrent, parts: parts, base: speed
  };
}

function kitItems(){ var a = G("items"); return (a && a.length!==undefined) ? a : null; }

function ingestState(d){
  connected = true; lastError = null;
  version = String(d.version||version||"");
  speedBps = +d.speedBps||0;
  rawItems = Array.isArray(d.items) ? d.items : [];
  live.connected=true; live.speedBps=speedBps; live.version=version; live.lastError=null;
  paint(rawItems);
  fireHooks();
}
function offline(errMsg){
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
function pollOnce(){
  if (shotMode) return Promise.resolve();
  var t0 = performance.now();
  return rpc("state").then(function(d){
    latencyMs = performance.now()-t0; live.latencyMs = latencyMs;
    ingestState(d);
  }, function(err){
    return fetch("/api/state", { cache:"no-store" }).then(function(r){
      if (!r.ok) throw new Error("HTTP "+r.status+" from /api/state");
      return r.json();
    }).then(function(d){
      latencyMs = performance.now()-t0; live.latencyMs = latencyMs;
      ingestState(d);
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
    var map = { downloading:"Receiving data…", paused:"Paused — resume to continue", complete:"Completed — verified ✓",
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
     names the state and not a cause. */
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
      var chips = ['<span class="vchip">Accept-Ranges '+(r.accept_ranges?"✓":"✗")+'</span>'];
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
/* R2-06: the add-dialog optional fields (queue/description/user/password/limitBps)
   are NOW REAL add() params — the old "deferred note" change-handler is gone. */
/* verifyBridge — REAL rpc status (kit's version claimed success even when the ping failed) */
window.verifyBridge = engineChipCheck;
/* openDialog wrapper — repaint real values when dialogs open */
var origOpenDialog = window.openDialog;
window.openDialog = function(name){
  var r = origOpenDialog ? origOpenDialog.apply(this, arguments) : undefined;
  try {
    if (name==="progress") paintProgressNow();
    if (name==="settings"){ setTimeout(paintSettings, 350); honestSettingsNote(); }
    if (name==="addurl") honestDiskNote();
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
function addFlow(autoStart){
  var uEl = q("#addurlUrl");
  var url = (uEl && uEl.value || "").trim();
  if (!url){ toastErr(isAr()?"ألصق رابطًا أولًا — لا يوجد شيء لإضافته":"Paste a link first — there is nothing to add"); if (uEl) uEl.focus(); return; }
  var p = { url: url, autoStart: !!autoStart };
  var cat = q("#fiCat"); if (cat && cat.value) p.category = cat.value;
  /* R2-06: queue — real add() param; the value comes from the repainted real settings.queues options */
  var qq = q("#fiQueue");
  if (qq){ var qv = (qq.options[qq.selectedIndex] && (qq.options[qq.selectedIndex].value || qq.options[qq.selectedIndex].textContent)) || ""; if (qv && qv.trim()) p.queue = qv.trim(); }
  var sv = q("#fiSaveAs"); var v = sv && sv.value ? sv.value.trim().replace(/[\\/]+$/,"") : "";
  if (v){
    var segs = v.split(/[\\/]/); var fn = segs.pop();
    if (fn) p.fileName = fn;
    if (segs.length) p.folder = segs.join("\\");
  }
  var seg = q("#connSlider"); if (seg && +seg.value>0) p.segments = +seg.value;
  /* R2-06: description — real add() param */
  var ds = q("#fiDesc"); if (ds && ds.value.trim()) p.description = ds.value.trim();
  /* R2-06: per-download speed limit — real add() param (bytes/sec, engine validates >= 0) */
  var slG = q("#slGlobal");
  if (slG && slG.checked){
    var sval = (q("#slValue") && q("#slValue").value || "").trim();
    var mb = parseFloat(sval);
    if (!isNaN(mb) && mb > 0) p.limitBps = Math.round(mb * MB);
    else {
      var kbps = lastSettings && +lastSettings.speed_limit_kbps || 0;
      if (kbps > 0) p.limitBps = kbps * 1024;
      else { toastErr(isAr()?"حدد قيمة الحد (ميغابايت/ث) أو ابقَ على «بلا حد»":"Enter a limit value (MB/s) or keep \"Unlimited\""); return; }
    }
  }
  /* R2-06: login — real add() params (the seeded bullet-only demo password is NOT sent) */
  var uu = q("#fiUser"), pp = q("#fiPass");
  if (uu && uu.value.trim()) p.user = uu.value.trim();
  if (pp && pp.value && !/^[•\u2022\*]+$/.test(pp.value)) p.password = pp.value;
  var ck = q("#dlg-addurl .sg-body textarea"); if (ck && ck.value.trim()) p.cookies = ck.value.trim();
  var rf = ck && ck.parentElement ? q("input", ck.parentElement) : null;
  if (rf && rf.value.trim() && rf.value.indexOf("video-site.example")<0) p.referer = rf.value.trim(); /* skip the seeded demo value */
  rpc("add", p).then(function(res){
    var nm = p.fileName || url.split("?")[0].split("/").pop() || "download";
    toastOk((isAr()?"أُضيف إلى المحرك":"Added to the engine")+": "+nm+((res&&res.id)?(" · id "+res.id):"")+(autoStart?" · downloading":" · queued")+(p.queue?(" · queue "+p.queue):"")+(p.limitBps?(" · limit "+fmtSpeed(p.limitBps)):""));
    if (window.closeAllDialogs) window.closeAllDialogs();
    refresh();
  }).catch(function(err){ toastErr((isAr()?"رفض المحرك الطلب — ":"Engine refused the download — ")+err.message); /* dialog stays open */ });
}

/* R2-06: settings note — writes are REAL now (settingsWrite whitelist); the old
   "read-only" honest banner text is replaced by the real whitelist statement. */
function honestSettingsNote(){
  var d = q("#dlg-settings"); if (!d) return;
  var body = q(".dlg-body", d) || d;
  if (!body.querySelector(".a72-honest[data-a72-reason='settings']")){
    var b = document.createElement("div"); b.className="a72-honest"; b.setAttribute("data-a72-reason","settings");
    b.textContent = msg("settings");
    body.insertBefore(b, body.firstChild);
  }
  if (!q("#a72EngSet")){
    rpc("settings").then(function(s){ lastSettings = s; paintSettings(s); }).catch(function(){});
  } else if (lastSettings) paintSettings(lastSettings);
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
  /* real engine settings JSON — live read + real writes via settingsWrite */
  var d = q("#dlg-settings");
  var host = d && (q(".dlg-body", d)||d);
  if (host && !q("#a72EngSet", host)){
    var det = document.createElement("details"); det.id="a72EngSet"; det.className="seg-group";
    det.innerHTML = '<summary>Engine settings — live (reads via settings · writes via settingsWrite whitelist)</summary><div class="sg-body"><pre class="mono" style="font-size:10.5px;max-height:180px;overflow:auto;margin:0">'+
      esc(JSON.stringify(s, null, 2))+'</pre></div>';
    host.appendChild(det);
  } else if (host){
    var pre = q("#a72EngSet pre", host); if (pre) pre.textContent = JSON.stringify(s, null, 2);
  }
  /* R2-06: repaint the REAL writable surfaces */
  paintSpeedLimitFromSettings(s);
  paintCategoriesFromSettings(s);
  paintQueuesFromSettings(s);
  paintSavedSitesFromSettings(s);
  var uaInp = q("#dlg-settings input[value^='AFRAIM72/']");
  if (uaInp && s.user_agent){ uaInp.value = s.user_agent; }
  var ddInp = q("#setDownloadsDir"); if (ddInp && s.downloads_dir) ddInp.value = s.downloads_dir;
}
/* R2-06: global speed limit — real values from the engine settings */
function paintSpeedLimitFromSettings(s){
  var on = !!s.speed_limit_enabled;
  var tg = q("#tglSpeed"); if (tg) tg.classList.toggle("on", on);
  var kbps = +s.speed_limit_kbps||0;
  var badge = q("#limBadge");
  if (badge) badge.textContent = on ? (kbps>0 ? ("cap "+(kbps/1024).toFixed(kbps%1024?1:0)+" MB/s") : "cap (limit value 0)") : "uncapped";
  var slv = q("#slValue"); if (slv && kbps>0 && !slv.value) slv.value = (Math.round(kbps/1024*10)/10)+" MB/s";
  var g = q("#slGlobal"), u = q("#slUnlimited");
  if (g && u && !g.checked && !u.checked){ (on?g:u).checked = true; }
}
/* R2-06: categories — real rows in settings + real options in the add dialog */
function paintCategoriesFromSettings(s){
  var cats = Array.isArray(s.categories) ? s.categories : null;
  if (!cats) return;
  qa('#dlg-settings [data-setpage="categories"] .srow').forEach(function(row, ix){
    var c = cats[ix]; if (!c) return;
    var b = q(".info b", row), sp = q(".info span", row);
    if (b) b.textContent = c.name;
    if (sp) sp.textContent = (c.folder||"\u2014")+" · "+((c.extensions||[]).map(function(e){ return e.charAt(0)==="."?e:"."+e; }).join(" ") || "no extensions");
    row.dataset.catname = c.name;
  });
  var sel = q("#fiCat");
  if (sel){
    var cur = sel.value;
    sel.innerHTML = cats.map(function(c){ return '<option'+(c.name===cur?" selected":"")+">"+esc(c.name)+"</option>"; }).join("")+'<option>Unspecified</option>';
  }
}
/* R2-06: queues — real names into the add-dialog select + the row ctx submenu + scheduler sidebar */
function paintQueuesFromSettings(s){
  var qs = Array.isArray(s.queues) ? s.queues : null;
  if (!qs || !qs.length) return;
  var sel = q("#fiQueue");
  if (sel){
    var cur = sel.selectedIndex;
    sel.innerHTML = qs.map(function(qq){ return '<option value="'+esc(qq.name)+'"'+(qq.speed_limit_kbps>0?" data-limitk="+qq.speed_limit_kbps:"")+">"+esc(qq.name)+(qq.speed_limit_kbps>0?" · "+(qq.speed_limit_kbps/1024).toFixed(qq.speed_limit_kbps%1024?1:0)+" MB/s":"")+"</option>"; }).join("");
    if (cur >= 0 && cur < sel.options.length) sel.selectedIndex = cur;
  }
  var sub = q("#ctxQueueSub");
  if (sub){
    var sep = sub.querySelector(".sep"), dq = q("#ctxDequeue", sub);
    qa(".ci[data-q]", sub).forEach(function(el){ if (el.parentNode) el.parentNode.removeChild(el); });
    qs.forEach(function(qq){
      var el = document.createElement("div"); el.className="ci"; el.setAttribute("data-q", qq.name);
      el.textContent = qq.name + (qq.speed_limit_kbps>0 ? " · "+(qq.speed_limit_kbps/1024).toFixed(qq.speed_limit_kbps%1024?1:0)+" MB/s" : "");
      sub.insertBefore(el, sep||dq||null);
    });
  }
  qa("#dlg-scheduler .qitem").forEach(function(item, ix){
    var qq = qs[ix]; if (!qq) return;
    var b = q("b", item), sp = q("span", item);
    if (b) b.textContent = qq.name;
    if (sp) sp.textContent = qq.enabled ? ("engine queue · max "+qq.max_concurrent+(qq.speed_limit_kbps>0?" · "+(qq.speed_limit_kbps/1024).toFixed(qq.speed_limit_kbps%1024?1:0)+" MB/s":"")) : "engine queue · disabled";
  });
}
/* R2-06: saved sites — real rows from settings.saved_sites */
function paintSavedSitesFromSettings(s){
  var sites = Array.isArray(s.saved_sites) ? s.saved_sites : null;
  if (!sites) return;
  qa("#dlg-settings [data-siteremove]").forEach(function(btn){
    var host = btn.getAttribute("data-siteremove");
    var row = btn.closest(".srow"); if (!row) return;
    var sp = q(".info .mono", row);
    if (sp) sp.textContent = sites.indexOf(host)>=0 ? "saved in the engine (settingsWrite saved_sites)" : "not saved — Test/Remove writes via settingsWrite";
  });
}
function honestDiskNote(){
  var n = q("#dlg-addurl .note.ok"); if (!n) return;
  n.textContent = (isAr()?"⚠ ":"⚠ ") + (isAr()?"التحقق من مساحة القرص يجري داخل المحرك قبل بدء التحميل":"Disk space is verified by the engine before the download starts.");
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
}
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
  /* R2-06: torrent — REAL torrentAdd{uri} (the engine's torrent manager is live) */
  "torrent-add":     function(act){ torrentAddFromDialog(act); },
  /* R2-06: picker OK — REAL torrentAdd{base64} of the actually-loaded .torrent; honest banner when none was loaded */
  "torrentfiles-add":function(act){
    if (window.__A72_TORRENT_B64__){
      rpc("torrentAdd", { base64: window.__A72_TORRENT_B64__ }).then(function(r){
        lastTorId = r && r.id || lastTorId;
        if (window.closeAllDialogs) window.closeAllDialogs();
        refresh();
        toastOk("torrentAdd{base64} — the engine accepted the loaded .torrent"+(r&&r.name?(" · "+r.name):"")+(r&&r.id?(" · job "+r.id):""));
      }).catch(function(err){ honestBannerIn("dlg-torrentfiles","torrent"); toastErr("torrentAdd error — "+err.message); });
    } else {
      honestBannerIn("dlg-torrentfiles","torrent");
    }
  },
  /* R2-06: video — REAL videoDownload (yt-dlp) with the honest engine reply/error verbatim */
  "video-start":     function(act){ videoDownloadFlow(act.closest(".dialog"), false); },
  "video-later":     function(act){ videoDownloadFlow(act.closest(".dialog"), true); },
  /* R2-06: scheduler — REAL schedulerSet/settingsWrite; no invented "next start" predictions */
  "sched-start":     function(act){ schedulerApply("start"); },
  "sched-stop":      function(act){ schedulerApply("stop"); },
  "sched-apply":     function(act){ schedulerApply("apply"); },
  /* R2-06: settings footer OK — REAL settingsWrite of the changed whitelisted fields (or an empty patch = real re-read) */
  "settings-ok":     function(){ settingsOkFlow(); },
  /* R2-06: feedback — REAL feedbackSend (real log line; reply saved:true,path) */
  "send-feedback":   function(act){
    var ta = q("#dlg-about .feedback textarea");
    var text = ta && ta.value ? ta.value.trim() : "";
    if (!text){ toastErr(isAr()?"اكتب نص الملاحظات أولًا — المحرك يرفض النص الفارغ":"Write the feedback text first — the engine refuses an empty text"); return; }
    rpc("feedbackSend", { text: text }).then(function(r){
      if (ta) ta.value = "";
      toastOk((isAr()?"حُفظت الملاحظة فعليًا في ":"Feedback really saved to ")+(r&&r.path?r.path:"feedback.log"));
    }).catch(function(err){ toastErr("feedbackSend error — "+err.message); });
  }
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
  if (/torrent|DHT|magnet|Tag picker|\.torrent/i.test(t)) return "torrent";
  if (/Save-As|Folder picker|Browse for folder|Disk Cleanup|Choose folder|Restarting from byte|Keep partial|new tab|new window|incognito|Save link as|DevTools/i.test(t)) return "native";
  if (/a72_|pack|italiano/i.test(t)) return "packs";
  if (/Subtitles|Audio streams|Quality menu|Clip mode|Queued 1080p/i.test(t)) return "ytdlp";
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
  /* R2-06 REAL handlers for the old honest-deferred controls */
  if (t.closest("#btnMagCheck")){ e.stopPropagation(); e.preventDefault(); torrentCheckNow(t); return; }
  if (t.closest("#btnDht")){ e.stopPropagation(); e.preventDefault(); torrentDhtReal(t); return; }
  if (t.closest("#btnAnalyze")){ e.stopPropagation(); e.preventDefault(); videoAnalyzeFlow(t); return; }
  if (t.closest("#cctxA72")){ e.stopPropagation(); e.preventDefault(); cctxA72Real(t); return; }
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
      if (st){ st.className="st ok"; st.innerHTML='<span class="dot g"></span>Engine RPC answered · '+ms+' ms (read-only)'; }
      toastOk("Engine RPC verified in "+ms+" ms — settings read succeeded (no HMAC bridge in this session)");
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
  /* R2-06: speed-limit toggle — REAL settingsWrite{speed_limit_enabled,speed_limit_bps}; reply = full effective settings */
  if (t.closest("#tglSpeed")){
    e.stopPropagation(); e.preventDefault();
    var tg = t.closest("#tglSpeed");
    var on = !tg.classList.contains("on");
    var kbps = lastSettings && +lastSettings.speed_limit_kbps || 0;
    var patch = { speed_limit_enabled: on };
    if (on && kbps<=0){
      var sv = (q("#slValue") && q("#slValue").value || "").trim();
      var mb = parseFloat(sv);
      if (isNaN(mb) || mb<=0){
        tg.classList.remove("on");
        toastErr(isAr()?"حدّد «الحد العام» أولًا (حقل ميغابايت/ث) — المحرك يرفض حدًا بقيمة صفر":"Set a global limit first (MB/s field) — the engine refuses a zero limit");
        return;
      }
      patch.speed_limit_bps = Math.round(mb*MB);
    }
    var wantOn = on;
    rpc("settingsWrite", { patch: patch }).then(function(s){
      lastSettings = s; paintSettings(s);
      toastOk((isAr()?"حُفظ فعليًا في المحرك — الحد العام ":"Really saved in the engine — global limit ")+(s.speed_limit_enabled?("ON · "+(+s.speed_limit_kbps/1024).toFixed(1)+" MB/s"):"OFF")+" · reply = full effective settings");
    }).catch(function(err){
      tg.classList.toggle("on", !wantOn);           /* revert to the engine's real state */
      toastErr("settingsWrite error — "+err.message);
    });
    tg.classList.toggle("on", on);                  /* optimistic flip; reverted on error */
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
  /* R2-06: the full new surface — every method here is really dispatched by the engine */
  moveRename: function(id, folder, name){ var p={ id:id }; if (folder) p.folder=folder; if (name) p.name=name; return rpc("moveRename", p); },
  queueMove: function(id, queue){ return rpc("queueMove", { id:id, queue:queue }); },
  itemMeta: function(id, meta){ var p={ id:id }; if (meta && meta.description!==undefined) p.description=meta.description; if (meta && meta.limitBps!==undefined) p.limitBps=meta.limitBps; return rpc("itemMeta", p); },
  settingsWrite: function(patch){ return rpc("settingsWrite", { patch: patch||{} }); },
  schedulerGet: function(){ return rpc("schedulerGet", {}); },
  schedulerSet: function(config){ return rpc("schedulerSet", { config: config }); },
  rssAdd: function(url, name){ var p={ url:url }; if (name) p.name=name; return rpc("rssAdd", p); },
  rssList: function(){ return rpc("rssList", {}); },
  rssRemove: function(url){ return rpc("rssRemove", { url:url }); },
  rssRefresh: function(url){ return url ? rpc("rssRefresh", { url:url }) : rpc("rssRefresh", {}); },
  videoProbe: function(url){ return rpc("videoProbe", { url:url }); },
  videoDownload: function(url, format){ var p={ url:url }; if (format) p.format=format; return rpc("videoDownload", p); },
  bridgeRegenerate: function(){ return rpc("bridgeRegenerate", {}); },
  feedbackSend: function(text){ return rpc("feedbackSend", { text:text }); },
  torrentAdd: function(p){ return rpc("torrentAdd", p||{}); },
  torrentList: function(){ return rpc("torrentList", {}); },
  torrentDetails: function(id){ return rpc("torrentDetails", { id:id }); },
  torrentPause: function(id){ return rpc("torrentPause", { id:id }); },
  torrentResume: function(id){ return rpc("torrentResume", { id:id }); },
  torrentRecheck: function(id){ return rpc("torrentRecheck", { id:id }); },
  torrentRemove: function(id){ return rpc("torrentRemove", { id:id }); },
  onState: function(fn){ if (typeof fn==="function") hooks.push(fn); },
  offState: function(fn){ var i = hooks.indexOf(fn); if (i>-1) hooks.splice(i,1); },
  refresh: refresh,
  isConnected: function(){ return connected; },
  honest: function(dlgId, reason){ if (dlgId) honestBannerIn(dlgId, reason||"generic"); else honestToast(reason||"generic"); },
  probePageLinks: probePageLinks,
  adapted: function(){ return lastAdapted.slice(); },
  live: live
};

/* ================= R2-06 wiring — the previously honest-deferred controls ================= */
var lastTorId = null;          /* the real torrent job id from the last torrentAdd */
var lastVideoProbe = null;     /* the REAL VideoInfo from the last videoProbe */

/* ---- torrent: real torrentAdd{uri} + torrentDetails painted verbatim ---- */
function torrentAddFromDialog(act){
  var ta = q("#magnetInput");
  var uri = (ta && ta.value || "").trim();
  if (!uri){ honestBannerIn("dlg-torrent","torrent"); return; }
  rpc("torrentAdd", { uri: uri }).then(function(r){
    lastTorId = r && r.id || null;
    if (window.closeAllDialogs) window.closeAllDialogs();
    refresh();
    toastOk((isAr()?"قبل محرك التورنت الطلب فعليًا — ":"torrentAdd accepted by the real engine — ")+(r&&r.name?r.name+" · ":"")+(r&&r.infohash?("infohash "+r.infohash+" · "):"")+(r&&r.id?("job "+r.id):""));
  }).catch(function(err){
    honestBannerIn("dlg-torrent","torrent");
    toastErr("torrentAdd error — "+err.message);
  });
}
function torrentCheckNow(btn){
  var ta = q("#magnetInput");
  var uri = (ta && ta.value || "").trim();
  if (!uri){ honestBannerIn("dlg-torrent","torrent"); return; }
  btn.innerHTML = '<span class="scan" style="width:13px;height:13px;border:2px solid var(--accSoft2);border-top-color:var(--acc);border-radius:50%;display:inline-block;animation:spin .8s linear infinite"></span>Checking…';
  rpc("torrentAdd", { uri: uri }).then(function(r){
    lastTorId = r && r.id || lastTorId;
    btn.innerHTML = ic("refresh")+"Check now";
    return rpc("torrentDetails", { id: lastTorId }).then(function(d){ paintTorrentReal(d, uri); });
  }).catch(function(err){
    btn.innerHTML = ic("refresh")+"Check now";
    honestBannerIn("dlg-torrent","torrent");
    toastErr("torrent error — "+err.message);
  });
}
/* paint REAL TorrentJobState fields — no invented file lists, no invented seeder counts */
function paintTorrentReal(d, uri){
  var meta = q("#torMeta"), files = q("#torFiles");
  if (!meta) return;
  meta.style.display = "flex";
  var sizeTxt = d.total_size>0 ? fmtSize(+d.total_size) : "size unknown until metadata arrives";
  meta.innerHTML =
    '<div class="ic"><svg class="icon"><use href="#i-package"/></svg></div>'+
    '<div style="flex:1;min-width:0"><b>'+esc(d.name||uri.slice(0,42))+'</b>'+
    '<span>'+sizeTxt+' · pieces '+d.pieces_done+"/"+d.pieces_total+' · peers known '+d.peers_known+
    (d.trackers && d.trackers.length ? " · trackers "+d.trackers.length : "")+
    ' · state '+esc(d.state||"?")+(d.error?(" · "+esc(d.error)):"")+'</span></div>'+
    '<span class="chip static'+(d.state==="Completed"?" s-good":"")+'">'+esc(d.source_kind||"")+' · '+esc(d.state||"")+'</span>';
  if (files){
    files.style.display = "flex";
    files.innerHTML =
      '<div class="ph"><b style="font-size:12.5px">Torrent job — REAL engine fields</b><span class="num">'+(d.id||"")+'</span></div>'+
      '<div class="ta-info"><span>Info hash v1</span><b class="mono" style="font-size:10.5px">'+esc(d.infohash||"—")+'</b></div>'+
      '<div class="ta-info"><span>Downloaded</span><b class="num">'+fmtSize(+d.downloaded_bytes||0)+'</b></div>'+
      '<div class="ta-info"><span>Folder</span><b class="mono" style="font-size:10.5px">'+esc(d.folder||"—")+'</b></div>'+
      '<div class="ta-info"><span>Peers known</span><b class="num">'+(d.peers_known!=null?d.peers_known:"—")+' <i>(real torrentDetails field — per-file selection is not exposed by this engine build)</i></b></div>'+
      (d.last_activity?'<div class="ta-info"><span>Last activity</span><b>'+esc(d.last_activity)+'</b></div>':"");
  }
  var okState = d.state && d.state.toLowerCase()!=="fetchingmetadata";
  toastOk(okState
    ? ("torrentDetails — real engine answer: "+d.state+(d.total_size>0?(" · "+fmtSize(+d.total_size)):""))
    : ("torrentDetails — real engine answer: "+d.state+" (peers have not answered yet — no metadata is invented)"));
}
function torrentDhtReal(){
  if (!lastTorId){ honestBannerIn("dlg-torrent","torrent"); return; }
  rpc("torrentDetails", { id: lastTorId }).then(function(d){
    toastOk("DHT — real peers_known from torrentDetails: "+d.peers_known+" · state "+d.state+(d.error?(" · "+d.error):""));
    paintTorrentReal(d, "");
  }).catch(function(err){ toastErr("torrentDetails error — "+err.message); });
}

/* ---- video: real videoProbe / videoDownload with the engine's own words ---- */
function videoUrlFor(dlg){
  if (!dlg) return "";
  var inp = q("#pageUrl", dlg);
  if (inp && inp.value.trim()) return inp.value.trim();
  var cp = q("[data-copy]", dlg);                          /* real link listed in the popup */
  return cp && /^https?:/i.test(cp.dataset.copy||"") ? cp.dataset.copy : "";
}
function videoAnalyzeFlow(){
  var dlg = q("#dlg-videoinfo") || q("#dlg-video");
  var url = videoUrlFor(dlg);
  if (!url){ honestToast("ytdlp"); return; }
  var st = q("#analyzeStatus");
  if (st) st.innerHTML = '<div class="ic"><svg class="icon"><use href="#i-zap"/></svg></div><div style="flex:1"><b>videoProbe — asking yt-dlp via the engine…</b><span>'+esc(url.slice(0,52))+'</span></div>';
  rpc("videoProbe", { url: url }).then(function(info){
    lastVideoProbe = info;
    if (st) st.innerHTML = '<div class="ic"><svg class="icon"><use href="#i-zap"/></svg></div><div style="flex:1"><b>'+esc(info.title||"—")+'</b><span>'+(info.formats?info.formats.length:0)+" formats · "+(info.duration_secs!=null?Math.round(info.duration_secs/60)+":"+("0"+Math.round(info.duration_secs%60)).slice(-2):"duration ?")+' · extractor '+esc(info.extractor||"—")+'</span></div>';
    paintVideoFormatsReal(info);
    toastOk("videoProbe — real yt-dlp answer: "+(info.formats?info.formats.length:0)+" format(s)");
  }).catch(function(err){
    lastVideoProbe = null;
    /* the engine's own honest message, verbatim — e.g. "yt-dlp is not installed in this environment" */
    if (st) st.innerHTML = '<div class="ic"><svg class="icon"><use href="#i-zap"/></svg></div><div style="flex:1"><b style="color:var(--bad)">videoProbe failed — real engine result</b><span>'+esc(err.message)+'</span></div>';
    toastErr("videoProbe — "+err.message);
  });
}
/* rebuild the quality grid / format cards from REAL probe fields only */
function paintVideoFormatsReal(info){
  var dl = q("#dlg-video");
  var vids = (info.formats||[]).filter(function(f){ return f.vcodec && f.vcodec!=="none"; });
  vids = vids.sort(function(a,b){ return (b.height||0)-(a.height||0); }).slice(0,5);
  var grid = q("#qGrid", dl);
  if (grid && vids.length){
    grid.innerHTML = vids.map(function(f,i){
      var lbl = f.height ? f.height+"p" : (f.id||"?");
      var sz = f.filesize ? fmtSize(+f.filesize) : (f.tbr ? Math.round(f.tbr)+" kbps" : "size ?");
      return '<div class="qopt'+(i===0?" on":"")+'" data-q="'+esc(f.id||lbl)+'"><b>'+esc(lbl)+'</b><small>'+esc(sz)+' · '+esc(f.ext)+'</small></div>';
    }).join("");
    var meta = q("#scMeta", dl); if (meta) meta.textContent = "REAL formats from videoProbe — pick one and download";
    var bar = q("#dlbarMeta", dl); if (bar && vids[0]) bar.textContent = (vids[0].height?vids[0].height+"p":vids[0].id)+" · "+vids[0].ext+(vids[0].filesize?(" · "+fmtSize(vids[0].filesize)):"");
  }
  var cards = q("#fmtCards", dl);
  if (cards){
    var all = (info.formats||[]).slice(0,4);
    if (all.length){
      cards.innerHTML = all.map(function(f,i){
        var lbl = (f.height?f.height+"p":"audio/other")+" · "+f.ext;
        var sub = f.filesize?fmtSize(+f.filesize):(f.tbr?Math.round(f.tbr)+" kbps":"size ?");
        return '<div class="fmt'+(i===0?" on":"")+'"><div><b>'+esc(lbl)+'</b><span>'+esc(sub)+' · id '+esc(f.id)+'</span></div><span class="ck"><svg class="icon"><use href="#i-check"/></svg></span></div>';
      }).join("");
    }
  }
}
function videoDownloadFlow(dlg, later){
  var url = videoUrlFor(dlg);
  if (!url){ honestBannerIn(dlg||"dlg-video","ytdlp"); return; }
  var format = "";
  if (lastVideoProbe){
    var on = q(".qopt.on", q("#dlg-video")) || q(".fmt.on", q("#dlg-video"));
    if (on && on.dataset.q) format = on.dataset.q;
  }
  rpc("videoDownload", { url: url, format: format }).then(function(r){
    refresh();
    toastOk((isAr()?"بدأ التحميل فعليًا في ": "videoDownload started — ")+"yt-dlp → "+(r&&r.folder||"downloads dir")+(format?(" · format "+format):"")+" · "+(r&&r.note||""));
    if (later) toastWarn(isAr()?"المحرك لا يوفر تأجيلًا — التحميل الحقيقي بدأ الآن":"the engine has no defer RPC — the real download started now");
    if (window.closeAllDialogs && dlg && dlg.id==="dlg-videoinfo") window.closeAllDialogs();
  }).catch(function(err){
    /* the engine's own honest error, verbatim — e.g. "yt-dlp is not installed in this environment" */
    honestBannerIn(dlg||"dlg-video","ytdlp");
    toastErr("videoDownload — "+err.message);
  });
}
/* stream-card Audio / Subtitles / Clip tabs — REAL probe fields or an honest no-data note */
function videoTabReal(kind){
  var dl = q("#dlg-video"); if (!dl) return;
  var meta = q("#scMeta", dl);
  if (!lastVideoProbe){
    if (meta) meta.textContent = isAr()?"شغّل «تحليل» في حوار حفظ الفيديو أولًا — عندها تُعرض الحقول الحقيقية فقط":"Run Analyze (video Save-As dialog) first — only real fields are shown after it";
    return;
  }
  var fs = lastVideoProbe.formats||[];
  if (kind==="audio"){
    var au = fs.filter(function(f){ return f.vcodec==="none"; });
    if (meta) meta.textContent = au.length ? ("REAL audio formats: "+au.slice(0,3).map(function(f){ return f.ext+(f.tbr?(" "+Math.round(f.tbr)+" kbps"):""); }).join(" · ")) : "no audio-only formats in the real probe";
  } else if (kind==="subs"){
    if (meta) meta.textContent = isAr()?"مخطط videoProbe لا يبلّغ عن مسارات الترجمة — لا تُختلق قوائم":"the videoProbe schema reports formats only — subtitle lists are not invented";
  } else if (kind==="clip"){
    /* The engine takes clip, subtitles, container, audio-only and quality since the video
       round (ec781596), so the note that stood here - that videoDownload carries no trim
       parameter and clipping is not supported - is false. This shell still sends only
       {url, format}, so replacing it with a promise would be false in the other direction.
       Nothing is claimed: the line is cleared and the tab keeps the real probe fields. */
    if (meta) meta.textContent = "";
  }
}

/* ---- chrome-menu “Download with AFRAIM72” — real add() of the page-context link ---- */
function cctxA72Real(){
  var bst = q("#bstatus");
  var url = bst ? (bst.textContent||"").trim() : "";
  if (!/^https?:/i.test(url)){ honestToast("bridge"); return; }
  rpc("add", { url: url, autoStart: false }).then(function(res){
    var sent = q("#ctxSent");
    if (sent){
      sent.style.display = "flex"; sent.style.animation = "none"; void sent.offsetWidth; sent.style.animation = "";
      var name = decodeURIComponent((url.split("?")[0].split("/").pop()||"file"));
      sent.innerHTML = '<svg style="color:var(--good)"><use href="#i-check"/></svg><div><b>Sent to AFRAIM72 — real add()</b><span>'+esc(name)+' · queued by the engine'+(res&&res.id?(" · id "+res.id):"")+'</span></div>';
    }
    refresh();
    toastOk("add() accepted the real page link"+(res&&res.id?(" — engine id "+res.id):""));
  }).catch(function(err){
    honestBannerIn("dlg-browserctx","bridge");
    toastErr("add error — "+err.message);
  });
}

/* ---- scheduler: REAL schedulerGet paint + schedulerSet / settingsWrite{scheduler_enabled} ---- */
function schedulerDayIndices(){
  var days = [];
  qa("#dayChips .daychip").forEach(function(c, ix){ if (c.classList.contains("on")) days.push(ix); });
  return days.length ? days : [0,1,2,3,4,5,6];   /* no chip selected = every day (the engine validates 0..=6) */
}
function schedulerConfigFromDialog(){
  var times = qa('#dlg-scheduler input[type="time"]');
  var start = times[0] && times[0].value || "23:00";
  var end = times[1] && times[1].value || "07:30";
  return { windows: [{ start_hm: start, end_hm: end, days: schedulerDayIndices(), speed_limit_kbps: 0 }] };
}
function paintSchedulerReal(){
  rpc("schedulerGet", {}).then(function(cfg){
    var note = q("#schedNote");
    var w = cfg.scheduler && cfg.scheduler.windows || [];
    if (w.length){
      var times = qa('#dlg-scheduler input[type="time"]');
      if (times[0] && !times[0].dataset.a72real){ times[0].value = w[0].start_hm; }
      if (times[1] && !times[1].dataset.a72real){ times[1].value = w[0].end_hm; }
      qa("#dayChips .daychip").forEach(function(c, ix){ if (w[0].days && w[0].days.length) c.classList.toggle("on", w[0].days.indexOf(ix)>=0); });
    }
    if (note) note.innerHTML = '<span class="dot g" style="width:6px;height:6px"></span>' +
      esc("Real engine config — scheduler "+(cfg.enabled?"enabled":"disabled")+" · "+w.length+" window(s)")+
      (w.length? " · "+esc(w.map(function(x){ return x.start_hm+"–"+x.end_hm+" ["+(x.days||[]).join(",")+"]"+(x.speed_limit_kbps?(" "+x.speed_limit_kbps+" kbps"):""); }).join(" ; ")) : "") +
      (w.length?"":" — no windows stored (schedulerSet writes them)")+
      " · no next-start prediction is invented";
  }).catch(function(err){
    var note = q("#schedNote");
    if (note) note.textContent = "⚠ schedulerGet — "+err.message;
  });
}
function schedulerApply(mode){
  var honest = function(){ honestBannerIn("dlg-scheduler","scheduler"); };
  if (mode==="apply" || mode==="start"){
    var cfg = schedulerConfigFromDialog();
    rpc("schedulerSet", { config: cfg }).then(function(s){
      lastSettings = s; paintSettings(s);
      var after = (mode==="start") ? rpc("settingsWrite", { patch: { scheduler_enabled: true } }) : Promise.resolve(s);
      after.then(function(s2){
        if (mode==="start"){ lastSettings = s2; paintSettings(s2); }
        paintSchedulerReal();
        var note = q("#schedNote");
        toastOk((isAr()?"طُبّق فعليًا عبر schedulerSet — الإعدادات الفعّالة من المحرك: ":"Really applied via schedulerSet — effective config: ")+"scheduler "+(s2.scheduler_enabled?"enabled":"disabled")+(note?" · (real config painted in the dialog)":""));
      });
    }).catch(function(err){ honest(); toastErr("schedulerSet error — "+err.message); });
  } else if (mode==="stop"){
    rpc("settingsWrite", { patch: { scheduler_enabled: false } }).then(function(s){
      lastSettings = s; paintSettings(s); paintSchedulerReal();
      toastOk((isAr()?"أُوقف فعليًا — scheduler_enabled=false في المحرك":"Really stopped — scheduler_enabled=false in the engine"));
    }).catch(function(err){ honest(); toastErr("settingsWrite error — "+err.message); });
  }
}

/* ---- settings footer OK: real settingsWrite of the changed whitelisted fields ---- */
function settingsOkFlow(){
  var patch = {};
  var dd = q("#setDownloadsDir");
  if (dd && dd.value.trim() && lastSettings && dd.value.trim()!==lastSettings.downloads_dir) patch.downloads_dir = dd.value.trim();
  var ua = q("#dlg-settings input[value^='AFRAIM72/']");
  if (ua && ua.value.trim() && lastSettings && ua.value.trim()!==lastSettings.user_agent) patch.user_agent = ua.value.trim();
  var lim = q("#limSlider");
  if (lim && lastSettings && Math.round(+lastSettings.speed_limit_kbps/1024) !== +lim.value) patch.speed_limit_bps = Math.round(+lim.value*MB);
  rpc("settingsWrite", { patch: patch }).then(function(s){
    lastSettings = s; paintSettings(s);
    var keys = Object.keys(patch);
    toastOk((keys.length
      ? ("settingsWrite applied "+keys.join(", ")+" — ")
      : (isAr()?"لم تتغير حقول قابلة للكتابة — patch فارغ والرد هو الإعدادات الفعّالة الكاملة":"no writable field changed — empty patch, reply = full effective settings")) +
      (keys.length?(isAr()?"حُفظت في المحرك (settings.json)":"saved in the engine (settings.json)"):""));
  }).catch(function(err){ toastErr("settingsWrite error — "+err.message); });
}

/* ---- row ctx menu: REAL moveRename + queueMove ---- */
function ctxMoveRenameReal(){
  var it = needSel(); if (!it) return;
  var folder = window.prompt(isAr()?"المجلد الجديد (اتركه فارغًا لعدم التغيير)":"New folder (leave empty to keep)", it.folder||"");
  if (folder === null) return;
  var name = window.prompt(isAr()?"الاسم الجديد (اتركه فارغًا لعدم التغيير)":"New name (leave empty to keep)", it.name||"");
  if (name === null) return;
  var p = { id: it.id };
  if (folder.trim() && folder.trim()!==it.folder) p.folder = folder.trim();
  if (name.trim() && name.trim()!==it.name) p.name = name.trim();
  if (!p.folder && !p.name){ toastWarn(isAr()?"لا تغيير مطلوب — لم يُرسل شيء للمحرك":"Nothing to change — nothing was sent to the engine"); return; }
  rpc("moveRename", p).then(function(r){
    refresh();
    toastOk((isAr()?"نُفّذ فعليًا عبر moveRename — ":"moveRename done — ")+"folder "+(r&&r.folder||"?")+" · name "+(r&&r.name||"?"));
  }).catch(function(err){ toastErr("moveRename error — "+err.message); });
}
function ctxQueueMoveReal(queue){
  var it = needSel(); if (!it) return;
  rpc("queueMove", { id: it.id, queue: queue }).then(function(r){
    refresh();
    toastOk((isAr()?"نُقل فعليًا عبر queueMove إلى طابور ":"queueMove done — queue ")+(r&&r.queue||queue)+" · "+it.name);
  }).catch(function(err){
    /* the engine names the configured queues in its error — shown verbatim */
    toastErr("queueMove error — "+err.message);
  });
}

/* ---- categories: REAL settingsWrite{categories} ---- */
function catWrite(cats, okMsg){
  rpc("settingsWrite", { patch: { categories: cats } }).then(function(s){
    lastSettings = s; paintSettings(s);
    toastOk(okMsg+" — settingsWrite{categories} saved in the engine");
  }).catch(function(err){ toastErr("settingsWrite{categories} error — "+err.message); });
}
function catEditReal(btn){
  var row = btn.closest(".srow"); if (!row) return;
  var ix = qa('#dlg-settings [data-setpage="categories"] .srow').indexOf(row);
  var cats = (lastSettings && lastSettings.categories) || [];
  var c = cats[ix];
  if (!c){ toastErr(isAr()?"لا توجد فئة محرك في هذا الصف":"No engine category on this row"); return; }
  var folder = window.prompt(isAr()?"مجلد الفئة «"+c.name+"»":"Folder for category \""+c.name+"\"", c.folder||"");
  if (folder === null) return;
  var exts = window.prompt(isAr()?"الامتدادات مفصولة بمسافات (بدون نقاط)":"Extensions, space-separated (no dots)", (c.extensions||[]).map(function(e){ return e.replace(/^\./,""); }).join(" "));
  if (exts === null) return;
  var next = cats.map(function(x,i){ return i===ix ? { name:x.name, folder:folder.trim()||x.folder, extensions: exts.trim()? exts.trim().split(/[\s,]+/):x.extensions, site_pattern:x.site_pattern||"" } : x; });
  catWrite(next, "category \""+c.name+"\" updated");
}
function catAddReal(){
  var name = window.prompt(isAr()?"اسم الفئة الجديدة":"New category name", "");
  if (name === null) return;
  name = name.trim();
  if (!name){ toastErr(isAr()?"اسم فارغ — المحرك يرفض فئة بلا اسم":"Empty name — the engine refuses a category without a name"); return; }
  var cats = (lastSettings && lastSettings.categories) || [];
  if (cats.some(function(c){ return c.name===name; })){ toastErr(isAr()?"الفئة موجودة بالفعل في المحرك":"that category already exists in the engine"); return; }
  var dd = (lastSettings && lastSettings.downloads_dir) || "";
  cats = cats.concat([{ name:name, folder:(dd?dd.replace(/[\\/]+$/,"")+(dd.charAt(dd.length-1)==="\\"?"\\":"/"):"")+name, extensions:[], site_pattern:"" }]);
  catWrite(cats, "category \""+name+"\" added");
}

/* ---- queues: REAL settingsWrite{queues} ---- */
function queueNewReal(){
  var name = window.prompt(isAr()?"اسم الطابور الجديد":"New queue name", "");
  if (name === null) return;
  name = name.trim();
  if (!name){ toastErr(isAr()?"اسم فارغ — المحرك يرفض طابورًا بلا اسم":"Empty name — the engine refuses a queue without a name"); return; }
  var qs = (lastSettings && lastSettings.queues) || [];
  if (qs.some(function(x){ return x.name===name; })){ toastErr(isAr()?"الطابور موجود بالفعل في المحرك":"that queue already exists in the engine"); return; }
  qs = qs.concat([{ name:name, max_concurrent:3, speed_limit_kbps:0, on_finish:"Nothing", enabled:true }]);
  rpc("settingsWrite", { patch: { queues: qs } }).then(function(s){
    lastSettings = s; paintSettings(s); paintSchedulerReal();
    toastOk((isAr()?"أُنشئ الطابور فعليًا في المحرك: ":"queue really created in the engine: ")+name+" — settingsWrite{queues}");
  }).catch(function(err){ toastErr("settingsWrite{queues} error — "+err.message); });
}
function queueDeleteReal(){
  var sel = q("#dlg-scheduler .qitem.on b");
  var name = sel ? sel.textContent.trim() : "";
  if (!name){ toastErr(isAr()?"حدد طابورًا من القائمة أولًا":"Select a queue in the list first"); return; }
  if (name==="Main"){ toastErr(isAr()?"الطابور الرئيسي Main ثابت في المحرك ولا يُحذف (حفظ بنيوي صادق)":"the Main queue is a structural invariant in the engine and cannot be deleted"); return; }
  var qs = ((lastSettings && lastSettings.queues) || []).filter(function(x){ return x.name!==name; });
  if (qs.length === ((lastSettings && lastSettings.queues) || []).length){ toastErr(isAr()?"الطابور غير موجود في إعدادات المحرك":"that queue is not in the engine settings"); return; }
  rpc("settingsWrite", { patch: { queues: qs } }).then(function(s){
    lastSettings = s; paintSettings(s);
    toastOk((isAr()?"حُذف الطابور فعليًا من المحرك: ":"queue really deleted from the engine: ")+name);
  }).catch(function(err){ toastErr("settingsWrite{queues} error — "+err.message); });
}

/* ---- site logins: REAL settingsWrite{saved_sites} (+ a real probe for Test) ---- */
function siteTestReal(host){
  var sites = ((lastSettings && lastSettings.saved_sites) || []).slice();
  if (sites.indexOf(host)<0) sites.push(host);
  rpc("settingsWrite", { patch: { saved_sites: sites } }).then(function(s){
    lastSettings = s; paintSettings(s);
    return rpc("probe", { url: "https://"+host+"/" });
  }).then(function(r){
    toastOk((isAr()?"اختبار حقيقي: الموقع محفوظ في saved_sites والمحرك وصل إليه — ":"real test: host saved via settingsWrite and the engine reached it — ")+"HTTP "+r.status+" · "+r.latency_ms+" ms"+(r.accept_ranges?" · resumable":" · no ranges")+" (credentials are applied by the engine on downloads)");
  }).catch(function(err){
    toastErr((isAr()?"اختبار صادق فشل — ":"honest test failed — ")+err.message);
  });
}
function siteRemoveReal(host){
  var sites = ((lastSettings && lastSettings.saved_sites) || []).filter(function(x){ return x!==host; });
  rpc("settingsWrite", { patch: { saved_sites: sites } }).then(function(s){
    lastSettings = s; paintSettings(s);
    toastOk((isAr()?"أُزيل فعليًا من saved_sites في المحرك: ":"really removed from the engine's saved_sites: ")+host);
  }).catch(function(err){ toastErr("settingsWrite{saved_sites} error — "+err.message); });
}

/* ---- maintenance: honest — no reset/wipe RPC exists (verified in browser_api::settings_rpc) ---- */
function maintenanceHonest(kind){
  if (kind==="reset"){
    /* no reset RPC in the engine — an empty settingsWrite is a REAL re-read of the effective settings, nothing is reset */
    rpc("settingsWrite", { patch: {} }).then(function(s){
      lastSettings = s; paintSettings(s);
      toastWarn((isAr()?"لا يوجد RPC إعادة ضبط في المحرك — لم يُعاد ضبط شيء؛ أُعيدت قراءة الإعدادات الفعّالة فقط (settingsWrite{})":"no reset RPC exists in the engine — nothing was reset; only the effective settings were re-read (settingsWrite{})"));
    }).catch(function(err){ toastErr("settingsWrite error — "+err.message); });
  } else {
    honestBannerIn("dlg-settings","engine-write");
    toastWarn((isAr()?"مسح ملفات التجميد يحتاج RPC من المحرك غير موجود — لن يُختلق نجاح":"wiping staging files needs an engine RPC that does not exist — no success will be invented"));
  }
}

/* ---- bridge token: REAL bridgeRegenerate + the honest old-token note ---- */
function bridgeRegenReal(){
  rpc("bridgeRegenerate", {}).then(function(r){
    toastOk((isAr()?"دُوّر التوكن فعليًا وكُتب في ":"token really rotated and written to ")+(r&&r.tokenFile||"bridge-token.txt"));
    toastWarn((isAr()?"⚠ الجسر يواصل بالتوكن القديم حتى إعادة التشغيل":"⚠ the bridge keeps serving the old token until restart"));
  }).catch(function(err){ toastErr("bridgeRegenerate error — "+err.message); });
}

/* ---- default folder: REAL settingsWrite{downloads_dir} on change ---- */
function bindDownloadsDirInput(){
  var inp = q("#setDownloadsDir");
  if (!inp || inp.dataset.a72wired) return;
  inp.dataset.a72wired = "1";
  inp.addEventListener("change", function(){
    var v = inp.value.trim();
    if (!v){ toastErr(isAr()?"مسار فارغ — المحرك يرفض downloads_dir فارغ":"empty path — the engine refuses an empty downloads_dir"); return; }
    rpc("settingsWrite", { patch: { downloads_dir: v } }).then(function(s){
      lastSettings = s; paintSettings(s);
      toastOk((isAr()?"حُفظ مجلد التنزيلات فعليًا في المحرك: ":"downloads_dir really saved in the engine: ")+v);
    }).catch(function(err){ toastErr("settingsWrite{downloads_dir} error — "+err.message); });
  });
}

/* ---- per-item limit (progress dialog Speed-limit tab) — REAL itemMeta{limitBps} ---- */
function itemLimitReal(bps){
  var it = needSel(); if (!it) return;
  rpc("itemMeta", { id: it.id, limitBps: bps }).then(function(r){
    toastOk((isAr()?"حدّ العنصر حُفظ فعليًا عبر itemMeta — ":"per-item limit really saved via itemMeta — ")+it.name+" · "+(bps>0?fmtSpeed(bps):"unlimited"));
    refresh();
  }).catch(function(err){ toastErr("itemMeta error — "+err.message); });
}

/* ---- drop zone: REAL torrentAdd{base64} for .torrent files, real add(url) for links ---- */
function fileToB64(file, cb){
  var rd = new FileReader();
  rd.onload = function(){
    var bytes = new Uint8Array(rd.result||[]), bin = "", chunk = 0x8000;
    for (var i=0;i<bytes.length;i+=chunk){ bin += String.fromCharCode.apply(null, bytes.subarray(i,i+chunk)); }
    cb(btoa(bin));
  };
  rd.readAsArrayBuffer(file);
}
function handleTorrentFile(file){
  if (!/\.torrent$/i.test(file.name||"")){ toastErr((isAr()?"ليس ملف ‎.torrent — ":"not a .torrent file — ")+file.name); return; }
  fileToB64(file, function(b64){
    window.__A72_TORRENT_B64__ = b64;
    rpc("torrentAdd", { base64: b64 }).then(function(r){
      lastTorId = r && r.id || null;
      refresh();
      toastOk("torrentAdd{base64} — real engine accept"+(r&&r.name?(" · "+r.name):"")+(r&&r.id?(" · job "+r.id):""));
    }).catch(function(err){ toastErr("torrentAdd error — "+err.message); });
  });
}
function handleLinkDrop(text){
  var lines = String(text||"").split(/\r?\n/).map(function(s){ return s.trim(); }).filter(function(u){ return /^https?:\/\//i.test(u) || /^magnet:/i.test(u); });
  if (!lines.length){ toastErr(isAr()?"لا روابط صالحة في ما أُسقط":"no valid links in what was dropped"); return; }
  var okN=0, firstErr=null, chain=Promise.resolve();
  lines.forEach(function(u){
    chain = chain.then(function(){
      if (/^magnet:/i.test(u)) return rpc("torrentAdd",{uri:u}).then(function(){ okN++; }, function(e){ if(!firstErr) firstErr=e.message; });
      return rpc("add",{ url:u, autoStart:false }).then(function(){ okN++; }, function(e){ if(!firstErr) firstErr=e.message; });
    });
  });
  chain.then(function(){
    refresh();
    if (okN===lines.length) toastOk((isAr()?"أُضيف ":"really added ")+okN+(isAr()?" عنصرًا إلى المحرك من الإسقاط":" item(s) to the engine from the drop"));
    else toastErr((isAr()?"أُضيف ":"added ")+okN+"/"+lines.length+" — engine error: "+(firstErr||"unknown"));
  });
}
function bindDropZone(){
  var dz = q("#dropZoneGeneral");
  var fileInp = q("#a72TorFile");
  if (fileInp && !fileInp.dataset.a72wired){
    fileInp.dataset.a72wired = "1";
    fileInp.addEventListener("change", function(){ if (fileInp.files && fileInp.files[0]) handleTorrentFile(fileInp.files[0]); fileInp.value=""; });
  }
  if (dz && !dz.dataset.a72wired){
    dz.dataset.a72wired = "1";
    dz.addEventListener("click", function(){ if (fileInp) fileInp.click(); });
    ["dragover","dragenter"].forEach(function(ev){ dz.addEventListener(ev, function(e){ e.preventDefault(); dz.classList.add("on"); }); });
    ["dragleave","drop"].forEach(function(ev){ dz.addEventListener(ev, function(e){ e.preventDefault(); dz.classList.remove("on"); }); });
    dz.addEventListener("drop", function(e){
      var dt = e.dataTransfer; if (!dt) return;
      if (dt.files && dt.files.length){ handleTorrentFile(dt.files[0]); }
      else if (dt.getData){ handleLinkDrop(dt.getData("text/uri-list")||dt.getData("text/plain")); }
    });
  }
  /* drop a .torrent straight onto the torrent dialog or the content picker — feeds Picker OK with real bytes */
  ["#dlg-torrent","#dlg-torrentfiles"].forEach(function(sel){
    var d = q(sel);
    if (d && !d.dataset.a72wired){
      d.dataset.a72wired = "1";
      d.addEventListener("drop", function(e){
        e.preventDefault();
        if (e.dataTransfer && e.dataTransfer.files && e.dataTransfer.files.length) handleTorrentFile(e.dataTransfer.files[0]);
        else if (e.dataTransfer) handleLinkDrop(e.dataTransfer.getData("text/uri-list")||e.dataTransfer.getData("text/plain"));
      });
      d.addEventListener("dragover", function(e){ e.preventDefault(); });
    }
  });
}

/* ---- progress dialog Speed-limit tab — real itemMeta on real changes ---- */
function bindPdLimit(){
  var dlg = q("#dlg-progress"); if (!dlg || dlg.dataset.a72wired) return;
  dlg.dataset.a72wired = "1";
  var lim = q("#limSlider"), on = q("#limOn");
  function send(){
    if (!on || !on.checked) return;                       /* disabled = no per-item limit write */
    var radios = qa('#dlg-progress input[name="pdl"]');
    var perItem = radios[1] && radios[1].checked;
    var mb = lim ? +lim.value : 0;
    itemLimitReal(perItem ? Math.round(mb*MB) : 0);       /* global mode → per-item unlimited (0); the global cap is engine-wide */
  }
  if (on) on.addEventListener("change", send);
  if (lim) lim.addEventListener("change", send);
  qa('#dlg-progress input[name="pdl"]').forEach(function(r){ r.addEventListener("change", send); });
}

/* ---- video stream-card real handlers ---- */
function bindVideoReal(){
  var dl = q("#dlg-video"); if (!dl || dl.dataset.a72wired) return;
  dl.dataset.a72wired = "1";
  dl.addEventListener("click", function(e){
    if (shotMode) return;
    var vt = e.target.closest("[data-vtab]");
    if (vt){ if (vt.disabled) return; videoTabReal(vt.dataset.vtab); return; }
    var va = e.target.closest("[data-vadd]");
    if (va){ videoDownloadFlow(dl, false); return; }
    var qm = e.target.closest("#btnQualityMenu");
    if (qm){
      if (lastVideoProbe){
        var fs = lastVideoProbe.formats||[];
        toastOk("REAL formats ("+fs.length+"): "+fs.slice(0,6).map(function(f){ return (f.height?f.height+"p":f.id)+"·"+f.ext+(f.filesize?(" "+fmtSize(f.filesize)):""); }).join(" · "));
      } else toastWarn(msg("ytdlp"));
      return;
    }
  });
}

/* ---- the Clip tab: kept in the row, switched off ---- */
/* This shell sends only {url, format} to videoDownload, so a clip range typed in that tab
   would be dropped on the floor by the engine. A control that does nothing is worse than a
   control that is off, so the tab stays where the design puts it and is disabled: no click,
   no note, no promise. The engine can clip since ec781596 - this shell does not pass the
   range yet, and that is the whole of it. */
function disableClipTabReal(){
  var btns = document.querySelectorAll('#dlg-video [data-vtab="clip"]');
  for (var i = 0; i < btns.length; i++){
    var b = btns[i];
    b.disabled = true;
    b.setAttribute("aria-disabled", "true");
    b.style.opacity = ".55";          /* the app's own disabled look (.bcard .acts button:disabled) */
    b.style.pointerEvents = "none";
  }
}
document.addEventListener("DOMContentLoaded", disableClipTabReal);
setTimeout(disableClipTabReal, 300);

/* ---- ctx menu + settings buttons + scheduler buttons + maintenance bindings ---- */
document.addEventListener("click", function(e){
  if (shotMode) return;
  var t = e.target; if (!t || !t.closest) return;
  if (t.closest("#ctxMoveRename")){ e.preventDefault(); ctxMoveRenameReal(); return; }
  var qi = t.closest("#ctxQueueSub .ci[data-q]");
  if (qi){ e.preventDefault(); ctxQueueMoveReal(qi.getAttribute("data-q")); return; }
  if (t.closest("#ctxDequeue")){ e.preventDefault(); ctxQueueMoveReal("Main"); return; }
  if (t.closest("#btnQueueNew")){ e.preventDefault(); queueNewReal(); return; }
  if (t.closest("#btnQueueDelete")){ e.preventDefault(); queueDeleteReal(); return; }
  var ce = t.closest(".cat-edit"); if (ce){ e.preventDefault(); catEditReal(ce); return; }
  if (t.closest("#btnAddCatSettings")){ e.preventDefault(); catAddReal(); return; }
  if (t.closest("#btnAddCat")){ e.preventDefault(); catAddReal(); return; }
  var stb = t.closest("[data-sitetest]"); if (stb){ e.preventDefault(); siteTestReal(stb.getAttribute("data-sitetest")); return; }
  var srb = t.closest("[data-siteremove]"); if (srb){ e.preventDefault(); siteRemoveReal(srb.getAttribute("data-siteremove")); return; }
  if (t.closest("#btnBridgeRegen")){ e.preventDefault(); bridgeRegenReal(); return; }
  if (t.closest("#btnWipeStaging")){ e.preventDefault(); maintenanceHonest("wipe"); return; }
  if (t.closest("#btnResetSettings")){ e.preventDefault(); maintenanceHonest("reset"); return; }
}, false);   /* bubble phase: the capture-phase router above already handled data-act/data-toast first */

/* ---- dialog-open repaints ---- */
var origOpenDialog2 = window.openDialog;
window.openDialog = function(name){
  var r = origOpenDialog2 ? origOpenDialog2.apply(this, arguments) : undefined;
  try {
    if (!shotMode){
      if (name==="scheduler"){ paintSchedulerReal(); }
      if (name==="settings"){ bindDownloadsDirInput(); }
      if (name==="progress"){ bindPdLimit(); }
      if (name==="video"){ bindVideoReal(); }
    }
  } catch(e){}
  return r;
};

/* prime the real settings once so every repaint has REAL values even before the settings dialog opens */
function primeSettings(){
  rpc("settings").then(function(s){ lastSettings = s; paintSettings(s); bindDropZone(); }).catch(function(){});
}


/* ================= R8: the Statistics surface paints REAL statsGet ========= */
/* owner defect #5/#6 close-out: the ported Statistics dialog reads the engine's
   statsGet — session bytes, per-state counters, speed, boot time. Where the
   engine carries nothing, the row keeps its dash and SAYS it is empty. */
var statsTimer = null;
function paintStats(s){
  var $ = function(id){ return document.getElementById(id); };
  if(!$("stSessDown")) return;
  $("stSessDown").textContent = fmtSize(s.sessionReceivedBytes || 0);
  var up = s.sessionUploadedBytes;
  $("stSessUp").textContent = (up === null || up === undefined) ? "—" : fmtSize(up);
  $("stRatio").textContent = (s.shareRatio === null || s.shareRatio === undefined) ? "—" : String(s.shareRatio);
  $("stActive").textContent = String(
    ((s.itemsByState || {}).downloading || 0) + " / " +
    ((s.itemsByState || {}).queued || 0)
  );
  $("stSpeedNow").textContent = fmtSpeed(s.speedBps || 0);
  var boot = s.bootAt ? new Date(s.bootAt).getTime() : Date.now();
  var run = Math.max(0, (Date.now() - boot) / 1000);
  var hh = Math.floor(run / 3600), mm2 = Math.floor((run % 3600) / 60), ss3 = Math.floor(run % 60);
  $("stRun").textContent = (hh ? hh + ":" : "") +
    (mm2 < 10 ? "0" : "") + mm2 + ":" + (ss3 < 10 ? "0" : "") + ss3;
  var note = $("statsNote");
  if (note) note.firstChild.nodeValue = "Live from the engine — statsGet answered just now ";
}
function watchStats(){
  if (statsTimer) { clearInterval(statsTimer); statsTimer = null; }
  statsTimer = setInterval(function(){
    var dlg = document.getElementById("dlg-stats");
    if (!dlg || !dlg.classList.contains("on")) return;   /* paint only while open */
    rpc("statsGet", {}).then(paintStats).catch(function(){
      var note = document.getElementById("statsNote");
      if (note) note.firstChild.nodeValue = "No engine answered statsGet — these rows stay empty rather than invent numbers ";
    });
  }, 2000);
}
/* hook: the dialog opener already toggles .on on #dlg-stats — start watching on boot */
document.addEventListener("DOMContentLoaded", watchStats);
setTimeout(watchStats, 300);

/* ================= boot ================= */
if (!shotMode){
  Gset("simOn = false");                     /* the kit's fake simulation never runs again */
  Gset("speedLimitOn = true");
  var arr0 = kitItems();
  if (arr0){ arr0.length = 0; if (window.renderDashboard) window.renderDashboard(); }  /* clear the demo seed immediately */
  setInterval(pollOnce, POLL_MS);
  pollOnce();
  primeSettings();                           /* R2-06: real settings once — every repaint gets engine values */
  bindDropZone();                            /* R2-06: drop zone + dialog drops (also bound after settings) */
  console.log("[A72] bridge-real active — POST /rpc + 800ms state poll; simulation off; kit controls wired to the real engine (R2-06: settingsWrite/scheduler/torrent/video/feedback/moveRename/queueMove/itemMeta live)");
} else {
  console.log("[A72] shot mode (?shot=1) — bridge passive so reference screenshots keep their staged data");
}
})();
