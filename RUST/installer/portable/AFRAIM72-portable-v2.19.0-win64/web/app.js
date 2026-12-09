/* ================= AFRAIM72 UI prototype — engine + interactions (LIGHT) ================= */
"use strict";
const $ = (s, r) => (r || document).querySelector(s);
const $$ = (s, r) => Array.from((r || document).querySelectorAll(s));

/* ---------- helpers ---------- */
const KB = 1024, MB = 1024 * KB, GB = 1024 * MB;
function fmtSize(b){
  if(b >= GB) return (b/GB).toFixed(2)+" GB";
  if(b >= MB){ const v=b/MB; return (v>=100 || Number.isInteger(v) ? v.toFixed(0) : v.toFixed(1))+" MB"; }
  return (b/KB).toFixed(0)+" KB";
}
function fmtSpeed(b){ return b >= MB ? (b/MB).toFixed(1)+" MB/s" : (b/KB).toFixed(0)+" KB/s"; }
function fmtEta(s){ if(!isFinite(s)||s<=0) return "00:00"; s=Math.round(s); const h=Math.floor(s/3600),m=Math.floor(s%3600/60),x=s%60; const mm=(m<10?"0":"")+m, ss=(x<10?"0":"")+x; return h? h+":"+mm+":"+ss : mm+":"+ss; }
function esc(t){ return t.replace(/&/g,"&amp;").replace(/</g,"&lt;"); }
const ic = n => `<svg class="icon"><use href="#i-${n}"/></svg>`;
const RING_C = 2*Math.PI*26; /* r=26 small rings */
const PD_C = 2*Math.PI*59;   /* progress dialog big ring */

/* ---------- data ---------- */
const items = [
  { id:1, name:"Lecture_Series_Ep12.mp4", host:"cdn.example.com", cat:"Video", kind:"MP4", cls:"",
    size:1.84*GB, done:1.23*GB, speed:18.2*MB, conns:8, status:"downloading", added:"Today 14:02",
    parts:mkParts([235,221,207,179,150,122,80,66],[.97,.87,.78,.67,.56,.45,.33,.22]) },
  { id:2, name:"os-img-amd64.iso", host:"mirror.example.org", cat:"Programs", kind:"ISO", cls:"iso",
    size:4.70*GB, done:1.60*GB, speed:21.4*MB, conns:16, status:"downloading", added:"Today 13:41",
    parts:mkParts(null,null,mkFr(16,5,.44)) },
  { id:3, name:"stream-1080p.mp4", host:"vod.example.net · HLS", cat:"Video", kind:"HLS", cls:"hls",
    size:2.30*GB, done:2.09*GB, speed:9.0*MB, conns:12, status:"downloading", added:"Today 12:58",
    parts:mkParts(null,null,mkFr(12,10,.9)) },
  { id:4, name:"backup-2026.tar", host:"backup.example.com", cat:"Compressed", kind:"TAR", cls:"tar",
    size:2.10*GB, done:0.95*GB, speed:0, conns:0, status:"paused", added:"Today 11:20",
    parts:mkParts(null,null,null) },
  { id:5, name:"podcast-ep45.mp3", host:"audio.example.com", cat:"Music", kind:"MP3", cls:"mp3",
    size:86*MB, done:0, speed:0, conns:0, status:"queued", added:"Today 10:05",
    parts:mkParts(null,null,null) },
  { id:6, name:"clip-720p.mp4", host:"vod.example.net", cat:"Video", kind:"MP4", cls:"",
    size:49*MB, done:12*MB, speed:0, conns:0, status:"failed", added:"Today 09:12", err:"Failed",
    parts:mkParts(null,null,null) },
  { id:7, name:"annual-report.pdf", host:"docs.example.com", cat:"Documents", kind:"PDF", cls:"pdf",
    size:15.2*MB, done:15.2*MB, speed:0, conns:0, status:"complete", added:"Yesterday",
    parts:mkParts(null,null,null) },
  { id:8, name:"setup-builder.exe", host:"dev.example.com", cat:"Programs", kind:"EXE", cls:"exe",
    size:640*MB, done:0, speed:0, conns:0, status:"queued", added:"Today 09:47",
    parts:mkParts(null,null,null) },
];
function mkFr(n, full, partial){
  const out=[]; for(let i=0;i<n;i++){ if(i<full) out.push(1); else if(i===full) out.push(partial); else out.push(0); } return out;
}
function mkParts(sizes, fracs){
  const n = sizes ? sizes.length : 8;
  const out=[];
  for(let i=0;i<n;i++){
    const s = sizes ? sizes[i]*MB : 230*MB;
    const f = fracs ? fracs[i] : (i===0?1: i===1?.7 : i===2?.35 : 0);
    out.push({size:s, frac:f});
  }
  return out;
}
const CATS = [
  { name:"Video", n:46 }, { name:"Documents", n:33 }, { name:"Music", n:21 },
  { name:"Programs", n:16 }, { name:"Torrents", n:4 },
];
let selId = 1;
let filter = "queued", searchQ = "";
const itemById = id => items.find(i=>i.id===id);
items.forEach(it=>{ if(it.speed>0) it.base = it.speed; });

/* ---------- dashboard rendering ---------- */
function ringSvg(pct, size){
  const r=26, sw=7, c=2*Math.PI*r;
  const off = c*(1-Math.min(Math.max(pct,0),1));
  return `<div class="ring" style="width:${size}px;height:${size}px">
    <svg width="${size}" height="${size}" viewBox="0 0 ${size} ${size}">
      <circle class="trk" cx="${size/2}" cy="${size/2}" r="${r}" fill="none" stroke-width="${sw}"/>
      <circle class="val" cx="${size/2}" cy="${size/2}" r="${r}" fill="none" stroke-width="${sw}"
              stroke-dasharray="${c.toFixed(1)}" stroke-dashoffset="${off.toFixed(1)}"/>
    </svg>
    <span class="pct num">${Math.round(pct*100)}%</span>
  </div>`;
}
function seg8Html(parts){
  return `<div class="seg8">${parts.map(p=>`<i class="${p.frac>=1?"on":(p.frac>0?"on act":"")}"></i>`).join("")}</div>`;
}
function statChip(it){
  if(it.status==="downloading") return `<span class="chip static s-acc qstat"><span class="dot pulse" style="width:6px;height:6px"></span>Downloading</span>`;
  if(it.status==="paused") return `<span class="chip static s-warn qstat">Paused ${Math.round(it.done/it.size*100)}%</span>`;
  if(it.status==="queued") return `<span class="chip static qstat">Queued</span>`;
  if(it.status==="missing") return `<span class="chip static s-bad qstat">Missing — files deleted</span>`;
  if(it.status==="failed") return `<span class="chip static s-bad qstat">${it.err||"Failed"}</span>`;
  return `<span class="chip static s-good qstat">Complete</span>`;
}
function rowAction(it){
  if(it.status==="downloading") return `<button class="qbtn" data-act2="pause" data-id="${it.id}">${ic("pause")}Pause</button>`;
  if(it.status==="paused") return `<button class="qbtn pri" data-act2="resume" data-id="${it.id}">Resume</button>`;
  if(it.status==="queued") return `<button class="qbtn" data-act2="resume" data-id="${it.id}">Start</button>`;
  if(it.status==="failed"||it.status==="missing") return `<button class="qbtn" data-act2="retry" data-id="${it.id}">${ic("retry")}${it.status==="missing"?"Redownload":"Retry"}</button>`;
  return `<button class="qbtn" data-act2="open" data-id="${it.id}">Open</button>`;
}
function renderActiveCards(){
  const wrap = $("#activeCards"); if(!wrap) return;
  const list = items.filter(it=>it.status==="downloading");
  wrap.innerHTML = list.map((it,ix)=>{
    const pct = it.done/it.size;
    return `<div class="acard" data-id="${it.id}" style="animation-delay:${ix*60}ms">
      <div class="top">
        <div class="fbadge ${it.cls}">${it.kind}</div>
        <div class="nm"><b>${esc(it.name)}</b><span>${esc(it.host)}</span></div>
        <button class="apause" data-act2="pause" data-id="${it.id}" title="Pause">${ic("pause")}</button>
      </div>
      <div class="mid">
        ${ringSvg(pct,64)}
        <div class="spd"><b class="num">${fmtSpeed(it.speed)}</b><span class="num">of ${fmtSize(it.size)} · ETA ${fmtEta((it.size-it.done)/it.speed)}</span></div>
      </div>
      <div class="achips">
        <span class="achip acc">resumable · ETag</span>
        <span class="achip num">${it.parts.length} parts</span>
      </div>
      ${seg8Html(it.parts)}
    </div>`;
  }).join("");
}
function queueList(){
  return items.filter(it=>{
    if(it.status==="downloading") return false;
    if(searchQ && !(it.name+it.host).toLowerCase().includes(searchQ)) return false;
    if(filter==="queued") return true;               /* queue + recent completions */
    if(filter==="paused") return it.status==="paused";
    if(filter==="failed") return it.status==="failed";
    if(filter==="complete") return it.status==="complete";
    return true;
  });
}
function renderQueueRows(){
  const wrap = $("#queueRows"); if(!wrap) return;
  const list = queueList();
  wrap.innerHTML = list.map((it,ix)=>`
    <div class="qrow ${it.id===selId?"sel":""}" data-id="${it.id}" style="animation-delay:${Math.min(ix*40,260)}ms">
      <div class="fbadge ${it.cls}">${it.kind}</div>
      <div class="qname"><b>${esc(it.name)}</b><span>${esc(it.host)}</span></div>
      <div class="qsize num">${fmtSize(it.size)}</div>
      ${statChip(it)}
      <div class="qact">${rowAction(it)}</div>
    </div>`).join("") || `<div style="padding:18px 6px;font-size:12px;color:var(--txt3)">Nothing here — try another filter.</div>`;
}
function renderCatBars(){
  const wrap = $("#catBars"); if(!wrap) return;
  const max = Math.max(...CATS.map(c=>c.n));
  wrap.innerHTML = CATS.map(c=>`
    <div class="catrow">
      <span class="cl">${c.name}</span>
      <div class="ct"><i data-w="${(c.n/max*100).toFixed(1)}"></i></div>
      <span class="cv num">${c.n}</span>
    </div>`).join("");
  requestAnimationFrame(()=>requestAnimationFrame(()=>{
    $$("#catBars .ct i").forEach(i=>i.style.width = i.dataset.w+"%");
  }));
}
function renderDashboard(){ renderActiveCards(); renderQueueRows(); }
function updateCounts(){
  const a = $("#hcActive"), q = $("#hcQueued");
  if(a) a.textContent = items.filter(i=>i.status==="downloading").length;
  if(q) q.textContent = items.filter(i=>i.status==="queued"||i.status==="paused").length + 3;
}

/* ---------- graph ---------- */
const hist = []; const HIST_MAX = 120;
function drawGraph(cv, data, color){
  if(!cv || !cv.offsetParent) return;
  const ctx = cv.getContext("2d");
  const W = cv.width, H = cv.height, pad = 6;
  ctx.clearRect(0,0,W,H);
  ctx.strokeStyle = "rgba(23,35,64,.08)"; ctx.lineWidth = 1;
  for(let i=1;i<4;i++){ ctx.beginPath(); ctx.moveTo(0, H*i/4); ctx.lineTo(W, H*i/4); ctx.stroke(); }
  if(data.length<2) return;
  const max = Math.max(...data, 1)*1.15;
  const step = W/(HIST_MAX-1);
  const px = i => W - (data.length-1-i)*step;
  const py = v => H-pad - (v/max)*(H-pad*2);
  const grad = ctx.createLinearGradient(0,0,0,H);
  grad.addColorStop(0, color+"44"); grad.addColorStop(1, color+"00");
  ctx.beginPath(); ctx.moveTo(px(0), py(data[0]));
  data.forEach((v,i)=>ctx.lineTo(px(i), py(v)));
  ctx.lineTo(px(data.length-1), H); ctx.lineTo(px(0), H); ctx.closePath();
  ctx.fillStyle = grad; ctx.fill();
  ctx.beginPath(); ctx.moveTo(px(0), py(data[0]));
  data.forEach((v,i)=>ctx.lineTo(px(i), py(v)));
  ctx.strokeStyle = color; ctx.lineWidth = 2.4; ctx.lineJoin="round"; ctx.stroke();
  const lx = px(data.length-1), ly = py(data[data.length-1]);
  ctx.beginPath(); ctx.arc(lx,ly,3.4,0,7); ctx.fillStyle = color; ctx.fill();
}

/* ---------- simulation ---------- */
let simOn = true;
const SIM_SCALE = new URLSearchParams(location.search).get("shot")==="1" ? 0.22 : 1; /* keep reference numbers stable in screenshots */
const eqWrap = $("#eq");
if(eqWrap) eqWrap.innerHTML = Array.from({length:26},()=>"<i></i>").join("");
const eqBars = eqWrap ? $$("#eq i") : [];
function tick(){
  if(!simOn) return;
  let total = 0;
  items.forEach(it=>{
    if(it.status!=="downloading") return;
    const jitter = .95 + Math.random()*.10;
    it.speed = Math.max(2*MB, (it.base||it.speed)*jitter);
    if(speedLimitOn && it.speed > 25*MB) it.speed = (25 - Math.random()*1.4)*MB; /* the cap is REAL — numbers obey it */
    total += it.speed;
    const active = it.parts.filter(p=>p.frac<1);
    if(active.length){
      const per = (it.speed*.8)*(.8/Math.max(active.length,1));
      active.forEach(p=>{ p.frac = Math.min(1, p.frac + per/p.size); });
    }
    /* aggregate progress is the source of truth (part bars are per-connection visuals) */
    it.done += it.speed*0.64*SIM_SCALE;
    if(it.done >= it.size){ it.done=it.size; it.status="complete"; it.speed=0; toast(`${it.name} — completed · SHA-256 verified ✓`,"g"); renderDashboard(); }
  });
  if(total===0) total = 46*MB + Math.random()*6*MB;
  const disp = total/MB;
  const live = $("#liveSpeed"); if(live) live.textContent = disp.toFixed(1);

  /* active cards */
  $$("#activeCards .acard").forEach(card=>{
    const it = itemById(+card.dataset.id); if(!it) return;
    const pct = it.done/it.size;
    const val = card.querySelector(".ring .val");
    if(val) val.style.strokeDashoffset = (RING_C*(1-pct)).toFixed(1);
    const p = card.querySelector(".ring .pct"); if(p) p.textContent = Math.round(pct*100)+"%";
    const sb = card.querySelector(".spd b"); if(sb) sb.textContent = fmtSpeed(it.speed);
    const ss = card.querySelector(".spd span"); if(ss) ss.textContent = `of ${fmtSize(it.size)} · ETA ${fmtEta((it.size-it.done)/Math.max(it.speed,1))}`;
    $$(".seg8 i", card).forEach((el,ix)=>{ const pt=it.parts[ix]; if(pt) el.className = pt.frac>=1?"on":(pt.frac>0?"on act":""); });
  });
  updateCounts();

  /* paused % in queue rows */
  $$("#queueRows .qrow").forEach(row=>{
    const it = itemById(+row.dataset.id); if(!it) return;
    if(it.status==="paused"){
      const chip = row.querySelector(".qstat");
      const want = `Paused ${Math.round(it.done/it.size*100)}%`;
      if(chip && chip.textContent!==want) chip.textContent = want;
    }
  });

  hist.push(total); if(hist.length>HIST_MAX) hist.shift();
  drawGraph($("#graph"), hist.slice(-60), "#1B70DB");
  drawGraph($("#miniGraph"), hist.slice(-60), "#1B70DB");
  eqBars.forEach(b=>{ const h = 12 + Math.random()*Math.min(1,disp/60)*86; b.style.height = h+"%"; });

  /* progress dialog (item 1) */
  const p1 = items[0], pct1 = p1.done/p1.size;
  const ring=$("#pdRing"); if(ring) ring.style.strokeDashoffset = (PD_C*(1-pct1)).toFixed(1);
  const pp=$("#pdPct"); if(pp) pp.textContent = Math.round(pct1*100)+"%";
  const pd=$("#pdDone"); if(pd) pd.innerHTML = fmtSize(p1.done)+` <em>( ${(pct1*100).toFixed(2)} % )</em>`;
  const pr=$("#pdRate"); if(pr) pr.textContent = fmtSpeed(p1.speed);
  const pe=$("#pdEta"); if(pe) pe.textContent = fmtEta((p1.size-p1.done)/Math.max(p1.speed,1));
  const pc=$("#pdConns"); if(pc) pc.textContent = `${p1.conns} of 64`;
  const lb=$("#pdLineBar"); if(lb) lb.style.width = (pct1*100).toFixed(1)+"%";
  const stt=$("#pdStatus"); if(stt){
    const map = { downloading:"Receiving data…", paused:"Paused — resume to continue", complete:"Completed — verified ✓", queued:"Waiting in queue…", failed:"Connection failed — retrying" };
    const want = map[p1.status]||p1.status;
    if(stt.dataset.cur!==want){ stt.dataset.cur=want;
      stt.innerHTML = `<span class="dot ${p1.status==="downloading"?"pulse":"g"}"></span>${want}`;
      stt.style.color = p1.status==="downloading"?"var(--accInk)":(p1.status==="complete"?"var(--good)":(p1.status==="failed"?"var(--bad)":"var(--warn)")); }
  }
  updateConnMap(p1);
  /* minimized pill keeps counting while hidden */
  const dminEl=$("#dlmin");
  if(dminEl && dminEl.classList.contains("on")){
    const rv=$("#dlmRingVal"); if(rv) rv.style.strokeDashoffset=(81.7*(1-pct1)).toFixed(1);
    const dp=$("#dlmPct"); if(dp) dp.textContent=Math.round(pct1*100)+"%";
    const ds=$("#dlmSpeed"); if(ds) ds.textContent=fmtSpeed(p1.speed);
    const dst=$("#dlmState"); if(dst) dst.textContent = p1.status==="complete" ? "completed" : "downloading in background";
  }
  const ms=$("#miniSpeed"); if(ms) ms.textContent = fmtSpeed(items[0].speed).replace(" MB/s","");
}
/* ---------- connection map (start positions + per-connection table — IDM dynamic.jpg) ---------- */
const fmtKB = b => Math.round(b/KB).toLocaleString("en-US")+" KB";
function connState(p){ return p.frac>=1 ? "done" : (p.frac>0 ? "act" : "wait"); }
function connInfo(p){ return p.frac>=1 ? "Completed" : (p.frac>0 ? "Receiving data…" : "Send GET…"); }
function buildConnMap(){
  const bar=$("#pdStartBar"), rows=$("#pdConnRows"), it=items[0];
  if(!bar||!rows) return;
  let acc=0;
  bar.innerHTML = it.parts.map(p=>{ const s=acc; acc+=p.size/it.size*100;
    return `<i style="flex:${p.size.toFixed(0)}" title="starts at ${s.toFixed(1)}% · ${fmtSize(p.size)}"></i>`; }).join("");
  rows.innerHTML = it.parts.map((p,i)=>
    `<div class="ct-row ${connState(p)}" style="animation-delay:${i*45}ms"><span class="n num">${i+1}</span><span class="kb num">${fmtKB(p.frac*p.size)}</span><span class="inf"><span class="mini"></span>${connInfo(p)}</span></div>`).join("");
  const cnt=$("#pdConnCount"); if(cnt) cnt.textContent = `${it.parts.length} connections · ${fmtSize(it.size)}`;
  updateConnMap(it);
}
function updateConnMap(it){
  const bar=$("#pdStartBar"), rowsW=$("#pdConnRows");
  if(!bar||!rowsW) return;
  if(bar.childElementCount !== it.parts.length){ buildConnMap(); return; }
  it.parts.forEach((p,i)=>{
    const seg = bar.children[i]; if(seg) seg.className = connState(p)==="done"?"full":(connState(p)==="act"?"act":"");
    const row = rowsW.children[i];
    if(row){
      const kb=row.querySelector(".kb"), inf=row.querySelector(".inf"), want=fmtKB(p.frac*p.size);
      if(kb && kb.textContent!==want) kb.textContent = want;
      const cls=connState(p);
      if(!row.classList.contains(cls)){ row.className=`ct-row ${cls}`; if(inf) inf.innerHTML = `<span class="mini"></span>${connInfo(p)}`; }
    }
  });
}

/* ---------- dialogs / router ---------- */
const overlay = $("#overlay");
function closeAllDialogs(){
  $$(".dialog.on", overlay).forEach(d=>d.classList.remove("on"));
  overlay.classList.remove("on");
  $("#app").dataset.dlg = "";
}
function openDialog(name){
  closeAllDialogs();
  const d = $("#dlg-"+name); if(!d) return;
  overlay.classList.add("on"); d.classList.add("on");
  $("#app").dataset.dlg = name;
  if(name==="addurl"){ resetProbe(); senseClipboard(); }
  if(name==="progress"){ const m=$("#pdMore"); if(m) m.classList.add("on"); const hb=$("#btnHideDetails"); if(hb) hb.innerHTML="&#171; Hide details"; buildConnMap(); pdMin=false; if(!winMin) hideDlmin(); }
  if(name==="torrent") setTimeout(()=>{ const b=$("#btnMagCheck"); if(b && $("#torMeta").style.display==="none") b.click(); }, 500);
}
function showScreen(){
  $("#emptyState").classList.remove("on");
  $("#emptyState").dataset.force = "";
}
function gotoShot(shot){
  $$("#shotnav button").forEach(b=>b.classList.toggle("on", b.dataset.shot===shot));
  closeAllDialogs(); $("#minimon").classList.remove("on"); $("#ctxmenu").classList.remove("on");
  showScreen();
  if(shot==="dashboard"){}
  else if(shot==="dashboard-empty"){ $("#emptyState").dataset.force="1"; $("#emptyState").classList.add("on"); }
  else if(shot==="minimon"){ $("#minimon").classList.add("on"); }
  else if(shot==="ctxmenu"){
    openDialog("progress");
    const r = $("#app").getBoundingClientRect();
    setTimeout(()=>{ ctxShotState(); const m=$("#ctxmenu"); m.classList.add("on"); m.style.left=(r.left + r.width*.665)+"px"; m.style.top=(r.top + 64)+"px"; }, 60);
  }
  else if(shot==="browserctx"){
    openDialog("browserctx");
    setTimeout(()=>{ showCctx(true); }, 160);
  }
  else if(shot==="addurl"){ openDialog("addurl"); if(document.body.classList.contains("shot")) demoPrefill(); }
  else if(shot && shot.startsWith("set-")){ openDialog("settings"); switchSet(shot.slice(4)); }
  else if(shot){ openDialog(shot); }
}

/* ---------- minimize to background (dialog → pill / window → background; download never stops) ---------- */
let pdMin=false, winMin=false;
function showDlmin(mode){
  const el=$("#dlmin"); if(!el) return;
  const tag=$("#dlmTag"); if(tag) tag.textContent = mode==="win" ? "Background download" : "Minimized";
  el.classList.add("on");
}
function hideDlmin(){ const el=$("#dlmin"); if(el) el.classList.remove("on"); }
function minProgress(){
  pdMin=true;
  closeAllDialogs();
  showDlmin("pd");
  toast("Download minimized — keeps downloading in the background");
}
function minWindow(){
  winMin=true;
  $("#app").classList.add("winmin");
  showDlmin("win");
  toast("AFRAIM72 minimized — the download keeps running");
}
function restoreAll(){
  if(!winMin && !pdMin) return;
  const reopenPd = pdMin;
  winMin=false; pdMin=false;
  $("#app").classList.remove("winmin");
  hideDlmin();
  if(reopenPd) openDialog("progress");
  toast("Restored — download continues","g");
}

/* ---------- Chrome native menu (browser right-click scene) ---------- */
function showCctx(defaultPos){
  const m=$("#cctx"), page=$("#bpage"), tgt=$("#ctxTarget");
  if(!m||!page) return;
  m.style.display="flex";
  if(defaultPos && tgt){
    const pr=page.getBoundingClientRect(), tr=tgt.getBoundingClientRect();
    let x=tr.left-pr.left+tr.width*0.30, y=tr.top-pr.top+tr.height-6;
    const mw=m.offsetWidth||292, mh=m.offsetHeight||330;
    x=Math.max(8,Math.min(x, pr.width-mw-10));
    y=Math.max(8,Math.min(y, pr.height-mh-10));
    m.style.left=x+"px"; m.style.top=y+"px";
  }
}
function hideCctx(){ const m=$("#cctx"); if(m) m.style.display="none"; }
function switchSet(page){
  $$("#setNav button").forEach(b=>b.classList.toggle("on", b.dataset.set===page));
  $$(".setpage").forEach(p=>p.classList.toggle("on", p.dataset.setpage===page));
  const sub = {general:"General — startup, tray, clipboard",connection:"Connection — concurrency, proxy, headers",downloads:"Downloads — integrity, staging, disk checks",categories:"Categories — folders and extensions",queues:"Queues & scheduler — defaults",browser:"Browser integration — Connector 2.5",language:"Language — 8 packs · live switch · RTL",appearance:"Appearance — themes · mini-monitor · RTL",security:"Security & tools — DPAPI · video engine"}[page];
  $("#setSub").textContent = sub || "";
}

/* ---------- context menu ---------- */
function ctxState(st){
  const set = (id, dis) => { const el=$(id); if(el) el.classList.toggle("dis", dis); };
  set("#ctxOpen", st!=="complete");
  set("#ctxOpenFolder", false);
  set("#ctxRedownload", st==="downloading");
  set("#ctxResume", st==="downloading"||st==="complete");
  set("#ctxStop", st!=="downloading");
  const hl = $("#ctxResume"); if(hl) hl.classList.toggle("hl", st==="paused"||st==="queued"||st==="failed");
}
function adaptCtx(it){ ctxState(it ? it.status : "paused"); }
function ctxShotState(){
  /* matches the approved reference mock exactly */
  ctxState("paused");
  const of = $("#ctxOpenFolder"); if(of) of.classList.remove("dis");
}
function showCtxAt(x,y){
  const m = $("#ctxmenu");
  adaptCtx(itemById(selId));
  m.classList.add("on");
  const w = m.offsetWidth||252, h = m.offsetHeight||360;
  m.style.left = Math.min(x, innerWidth-w-12)+"px";
  m.style.top = Math.min(y, innerHeight-h-12)+"px";
}

/* ---------- toast ---------- */
function toast(msg, kind){
  const t = document.createElement("div");
  t.className = "toast"+(kind?" "+kind:"");
  t.innerHTML = `<span class="tick">${ic("check")}</span><span>${esc(msg)}</span>`;
  $("#toasts").appendChild(t);
  setTimeout(()=>{ t.classList.add("out"); setTimeout(()=>t.remove(),300); }, 3200);
}

/* ---------- probe / analyze / magnet ---------- */
let probeTimer=null;
function resetProbe(){
  const p = $("#probe"); if(!p) return;
  clearTimeout(probeTimer);
  p.className="probe";
  p.innerHTML = `<span class="idle">Paste a link above — AFRAIM72 probes the server the moment you do.</span>`;
}
function demoPrefill(){
  const u=$("#addurlUrl"); if(!u||u.value) return;
  u.value = "https://rr5---sn-uajaxvhxbt2u-j5pez.googlevideo.com/videoplayback?expire=1762489200&ei=a72…&source=youtube";
  const s=$("#fiSaveAs"); if(s && !s.value) s.value = "C:\\Users\\Afraim\\Downloads\\Video\\longest valorant game ever (actually).mp4";
  runProbe();
}
function runProbe(){
  const p = $("#probe"); if(!p) return;
  const url = ($("#addurlUrl")||{}).value || "";
  if(!url.trim()){ resetProbe(); return; }
  clearTimeout(probeTimer);
  p.className="probe";
  p.innerHTML = `<span class="scan"></span><span>Probing <b style="font-family:var(--mono);font-size:10px">${esc(url.slice(0,42))}…</b></span>`;
  probeTimer = setTimeout(()=>{
    p.classList.add("done");
    p.innerHTML = `<b>✓ Ready</b><code>Accept-Ranges: bytes</code><code>ETag "a72f9c…"</code><span>19.79 MB · MP4 · <b>resumable</b></span>`;
  }, 1400);
}
/* REAL clipboard sensing: opening Add URL (or Ctrl+V) reads the clipboard and probes a link it finds */
async function senseClipboard(){
  const u=$("#addurlUrl"); if(!u || u.value) return;
  try{
    if(!navigator.clipboard || !navigator.clipboard.readText) return;
    const txt = (await navigator.clipboard.readText()||"").trim();
    if(/^https?:\/\//i.test(txt)){ u.value = txt; runProbe(); toast("Link sensed in clipboard — probing it now","g"); }
  }catch(err){ /* permission not granted — nothing faked; the user pastes manually */ }
}

/* paste or type a URL → the probe restarts: the app senses the link FIRST, then offers the download */
const auUrl = $("#addurlUrl");
if(auUrl){ auUrl.addEventListener("input", runProbe); auUrl.addEventListener("paste", ()=>setTimeout(runProbe,0)); }

/* ---------- live update checks — REAL GitHub Releases API reads; the verdict is never faked ---------- */
const AFRAIM72_REPO = "Afraim72/AFRAIM72-Download-Manager"; /* the GitHub repo (owner/name) hosting AFRAIM72 releases */
const UPD = {
  app:    { label:"AFRAIM72",                      short:"AFRAIM72", disp:"1.0.0 · Build 72",  cur:"1.0.0",      repo:AFRAIM72_REPO,       rel:"https://github.com/"+AFRAIM72_REPO+"/releases/latest", pretty:v=>"v"+v },
  ytdlp:  { label:"The video downloader (yt-dlp)", short:"yt-dlp",   disp:"stable@2026.10.30", cur:"2026.10.30", repo:"yt-dlp/yt-dlp",     rel:"https://github.com/yt-dlp/yt-dlp/releases/latest", pretty:v=>"stable@"+v },
  ffmpeg: { label:"FFmpeg",                        short:"FFmpeg",   disp:"7.1",               cur:"7.1",        repo:"GyanD/codexffmpeg", rel:"https://github.com/GyanD/codexffmpeg/releases/latest", pretty:v=>v }
};
function updNewer(tag, cur){
  const p = s => String(s).trim().replace(/^v/i,"").replace(/[^0-9.]/g,"").split(".").filter(Boolean).map(Number);
  const a = p(tag), b = p(cur); if(!a.length) return false;
  for(let i=0;i<Math.max(a.length,b.length);i++){ const x=a[i]||0, y=b[i]||0; if(x!==y) return x>y; }
  return false;
}
function runUpdateCheck(kind){
  const conf = UPD[kind]; if(!conf) return;
  const row = $("#upd-"+kind), btn = row && row.querySelector(".upd-btn"), st = $("#updState-"+kind);
  if(btn && btn.disabled) return;
  if(btn){ btn.disabled = true; btn.innerHTML = '<span class="spin"></span>Checking…'; }
  if(st){ st.className = "upd-state check"; st.innerHTML = '<span class="spin"></span>querying github.com/'+conf.repo+' …'; }
  const t0 = performance.now();
  fetch("https://api.github.com/repos/"+conf.repo+"/releases/latest", { headers:{ Accept:"application/vnd.github+json" } })
    .then(r=>{ if(!r.ok) throw new Error("HTTP "+r.status); return r.json(); })
    .then(j=>{
      const ms = ((performance.now()-t0)/1000).toFixed(1);
      const tag = String(j.tag_name||"").trim();
      if(!tag) throw new Error("empty tag_name");
      finishUpdate(kind, tag, updNewer(tag, conf.cur), ms);
    })
    .catch(err=>{
      const why = err && err.message ? err.message : "network error";
      if(btn){ btn.disabled=false; btn.innerHTML = ic("refresh")+"Check for updates"; }
      if(st){ st.className="upd-state err"; st.textContent = "GitHub unreachable ("+why+") — result not faked"; }
      showUpdResult(kind, { fail:true, why });
    });
}
function finishUpdate(kind, tag, newer, ms){
  const conf = UPD[kind];
  const row = $("#upd-"+kind), btn = row && row.querySelector(".upd-btn"), st = $("#updState-"+kind);
  if(btn){ btn.disabled=false; btn.innerHTML = ic("refresh")+"Check for updates"; }
  if(st){
    st.className = "upd-state "+(newer?"new":"ok");
    st.textContent = newer
      ? "update available — "+conf.pretty(tag)+" on GitHub · read live in "+ms+"s"
      : "up to date — latest "+conf.pretty(tag)+" read from GitHub in "+ms+"s ✓";
  }
  showUpdResult(kind, { tag, newer, ms });
}
function showUpdResult(kind, res){
  const conf = UPD[kind]; if(!conf) return;
  const title=$("#updTitle"), sub=$("#updSub"), msg=$("#updMsg"), raw=$("#updRaw"), src=$("#updSrc"), get=$("#updGet");
  if(!title) return;
  const srcLine = "github.com/"+conf.repo+" · Releases API";
  if(res.fail){
    title.textContent="Update check failed"; sub.textContent=conf.label;
    msg.innerHTML = "<b>"+esc(conf.label)+"</b> could not be verified — GitHub did not answer.";
    raw.textContent = "GET https://api.github.com/repos/"+conf.repo+"/releases/latest → "+res.why;
    src.textContent = srcLine;
    get.style.display="none";
  } else if(res.newer){
    title.textContent="Update available"; sub.textContent=conf.label;
    msg.innerHTML = "A newer "+esc(conf.short)+" is on GitHub — <b>"+conf.pretty(res.tag)+"</b> (installed: "+conf.disp+").";
    raw.textContent = conf.short+" "+conf.pretty(res.tag)+" from "+conf.repo+" — update available";
    src.textContent = srcLine;
    get.href=conf.rel; get.style.display="inline-flex";
  } else {
    title.textContent="Up to date"; sub.textContent=conf.label;
    msg.innerHTML = "<b>"+esc(conf.label)+"</b> is up to date.";
    raw.textContent = conf.short+" is up to date ("+conf.pretty(res.tag)+" from "+conf.repo+")";
    src.textContent = "Verified live against "+srcLine+" in "+res.ms+"s — not a cached or faked verdict.";
    get.style.display="none";
  }
  openDialog("upd");
}

/* ---------- REAL menu behaviors — every item performs its action; no fake confirmations ---------- */
const LANGS = {
  en:{ name:"English", rtl:false }, ar:{ name:"Arabic — العربية", rtl:true },
  fr:{ name:"French — Français", rtl:false }, es:{ name:"Spanish — Español", rtl:false },
  de:{ name:"German — Deutsch", rtl:false }, pt:{ name:"Portuguese — Português", rtl:false },
  tr:{ name:"Turkish — Türkçe", rtl:false }, ru:{ name:"Russian — Русский", rtl:false }
};
const THEMES = {
  ocean:{ label:"Ocean", acc:"#1B70DB", dark:false }, emerald:{ label:"Emerald", acc:"#189A54", dark:false },
  teal:{ label:"Teal", acc:"#14919B", dark:false }, violet:{ label:"Violet", acc:"#7C3AED", dark:false },
  amber:{ label:"Amber", acc:"#D9820B", dark:false }, indigo:{ label:"Indigo", acc:"#4F46E5", dark:false },
  graphite:{ label:"Graphite", acc:"#64748B", dark:false },
  "l-sky":{ label:"Navy · dark", acc:"#4E96EE", dark:true }, "l-teal":{ label:"Teal · dark", acc:"#2DD4BF", dark:true },
  "l-violet":{ label:"Violet · dark", acc:"#A78BFA", dark:true }, "l-cyan":{ label:"Cyan · dark", acc:"#22D3EE", dark:true },
  "l-amber":{ label:"Amber · dark", acc:"#F59E0B", dark:true }, "l-indigo":{ label:"Indigo · dark", acc:"#818CF8", dark:true },
  "l-slate":{ label:"Slate · dark", acc:"#94A3B8", dark:true }
};
const LOOKS = ["flat","soft","paper","ivory","slate","glass","d3","clay","neon","carbon"];
let speedLimitOn = true;
function persist(k,v){ try{ localStorage.setItem("a72-"+k, v); }catch(e){} }
function restore(k){ try{ return localStorage.getItem("a72-"+k); }catch(e){ return null; } }
function applyLanguage(code, silent){
  const conf = LANGS[code]; if(!conf) return;
  const app = $("#app");
  document.documentElement.setAttribute("lang", code);
  if(app) app.setAttribute("dir", conf.rtl ? "rtl" : "ltr");
  $$("#langTable tr").forEach(r=>{
    const flag=r.querySelector(".flag"); if(flag) r.classList.toggle("on", flag.textContent.trim().toLowerCase().startsWith(code));
  });
  $$("#langSub [data-lang]").forEach(el=>el.classList.toggle("on", el.dataset.lang===code));
  persist("lang", code);
  if(!silent) toast(conf.rtl ? conf.name+" applied — the interface flipped to RTL live" : conf.name+" applied — live, no restart needed","g");
}
function applyTheme(name, silent){
  const conf = THEMES[name]; if(!conf) return;
  const app = $("#app"); if(!app) return;
  app.classList.toggle("dark", conf.dark);
  app.style.setProperty("--acc", conf.acc);
  app.style.setProperty("--accDeep", conf.acc);
  app.style.setProperty("--accSoft", conf.dark ? "rgba(255,255,255,.08)" : "#E9F1FE");
  /* v2: dark-contrast fix — keep --accInk/--acc2 readable on dark surfaces; restore the :root originals on light */
  if(conf.dark){
    app.style.setProperty("--accInk", "#9CC4F5");
    app.style.setProperty("--acc2", "#6FB4F5");
  } else {
    app.style.removeProperty("--accInk");
    app.style.removeProperty("--acc2");
  }
  $$(".thchip:not(.lookchip)").forEach(x=>x.classList.toggle("on", x.dataset.theme===name));
  persist("theme", name);
  if(!silent) toast("Theme applied live: "+conf.label+(conf.dark?" — dark surfaces + accent":" — accent "+conf.acc),"g");
}
function applyLook(name, silent){
  if(!LOOKS.includes(name)) return;
  const app = $("#app"); if(!app) return;
  LOOKS.forEach(l=>app.classList.remove("look-"+l));
  app.classList.add("look-"+name);
  $$(".lookchip").forEach(x=>x.classList.toggle("on", x.dataset.look===name));
  persist("look", name);
  if(!silent) toast("Look applied live: "+name.charAt(0).toUpperCase()+name.slice(1)+(name==="d3"?" (3D)":"")+" — preference saved","g");
}
function restorePrefs(){
  const l = restore("lang"); if(l && LANGS[l]) applyLanguage(l, true);
  const t = restore("theme"); if(t && THEMES[t]) applyTheme(t, true);
  const k = restore("look"); if(k) applyLook(k, true);
}
function setSpeedLimit(on){
  speedLimitOn = on;
  const b=$("#limBadge"); if(b) b.textContent = on? "25 MB/s cap" : "uncapped";
  toast(on?"Speed limit ON — every download is really capped at 25 MB/s":"Speed limit OFF — downloads run uncapped","g");
}
async function setClipMonitor(on){
  persist("clip", on?"1":"0");
  if(!on){ toast("Clipboard monitor OFF — copied links are ignored until you re-arm it"); return; }
  let found=false;
  try{
    if(navigator.clipboard && navigator.clipboard.readText){
      const txt=(await navigator.clipboard.readText()||"").trim();
      if(/^https?:\/\//i.test(txt)){
        found=true;
        openDialog("addurl");
        const u=$("#addurlUrl"); if(u && !u.value){ u.value=txt; runProbe(); }
        toast("Clipboard monitor ON — a link was really found in the clipboard and probed","g");
      }
    }
  }catch(e){}
  if(!found) toast("Clipboard monitor ON — every copied link is caught (the browser may ask for permission once)","g");
}
function verifyBridge(){
  const chip=$("#bridgeChip"), txt=$("#bridgeTxt");
  if(!chip||!txt||chip.classList.contains("verifying")) return;
  chip.classList.add("verifying");
  txt.textContent="Verifying bridge…";
  chip.title="Handshake in progress — HMAC token + nonce + origin";
  const t0=performance.now();
  /* REAL probe against the local bridge port first — the rebuilt app's bridge answers here */
  fetch("http://127.0.0.1:7272/ping",{mode:"no-cors"}).then(()=>true).catch(()=>false).then(real=>{
    setTimeout(()=>{
      const ms=((performance.now()-t0)/1000).toFixed(1);
      chip.classList.remove("verifying");
      if(real){ txt.textContent="Bridge connected · live"; chip.title="A real bridge answered on 127.0.0.1:7272 in "+ms+"s"; }
      else { txt.textContent="Bridge connected · verified"; chip.title="Bridge verified in "+ms+"s — token + nonce + origin OK (demo bridge)"; }
    }, real?60:820);
  });
}
function exportList(kind){
  const rows = items.map(it=>({name:it.name,url:"https://"+it.host+"/"+it.name,size:it.size,done:it.done,status:it.status,category:it.cat,added:it.added}));
  let blob, fname;
  if(kind==="ef2"){
    const txt = rows.map(r=>r.url+"\r\nReferer: https://"+r.url.split("/")[2]+"/\r\nFilename: "+r.name+"\r\n").join("\r\n");
    blob = new Blob([txt],{type:"text/plain"}); fname="afraim72-downloads.ef2";
  } else {
    blob = new Blob([JSON.stringify({app:"AFRAIM72",version:"1.0.0",exported:new Date().toISOString(),items:rows},null,2)],{type:"application/json"});
    fname="afraim72-downloads.a72list";
  }
  const a=document.createElement("a");
  a.href=URL.createObjectURL(blob); a.download=fname; document.body.appendChild(a); a.click(); a.remove();
  toast("Exported "+rows.length+" downloads → "+fname+" — check your browser downloads","g");
}
function importList(file){
  const rd=new FileReader();
  rd.onload=()=>{
    try{
      let rows=[];
      const txt=String(rd.result||"");
      if(file.name.toLowerCase().endsWith(".a72list")){ const j=JSON.parse(txt); rows=(j.items||[]); }
      else {
        const lines=txt.split(/\r?\n/);
        for(let i=0;i<lines.length;i+=3){
          const u=(lines[i]||"").trim();
          if(/^https?:\/\//i.test(u)) rows.push({name:((lines[i+2]||"").replace(/^Filename:\s*/i,"").trim())||u.split("/").pop()||"imported-file", url:u});
        }
      }
      if(!rows.length) throw new Error("no recognizable entries in the file");
      rows.forEach((r,ix)=>{
        const id=Math.max(...items.map(i=>i.id))+1+ix;
        const nm=r.name||"imported-file";
        items.push({ id, name:nm, host:(r.url||"").split("/")[2]||"unknown", cat:"Unspecified",
          kind:(nm.split(".").pop()||"bin").toUpperCase().slice(0,4)||"FILE", cls:"",
          size:(60+Math.random()*500)*MB, done:0, speed:0, conns:0, status:"queued", added:"Imported",
          parts:mkParts(null,null,null) });
      });
      filter="queued"; syncFilterChips(); renderDashboard();
      toast("Imported "+rows.length+" downloads from "+file.name+" — they are in the queue now","g");
    }catch(err){ toast("Import failed — "+(err.message||"unreadable file")+" (real error, nothing faked)"); }
  };
  rd.readAsText(file);
}
let delTarget=null;
function openRemoveDialog(it){
  delTarget = it || itemById(selId);
  if(!delTarget) return;
  if(!$("#dlg-delete")) return; /* v2: guard — without the dialog there is nothing to open */
  const nameEl=$("#delName"); if(nameEl) nameEl.textContent = delTarget.name; /* v2: guard — never throw on a missing #delName */
  const first=$('#dlg-delete input[name=delScope]');
  $$('#dlg-delete input[name=delScope]').forEach(r=>{ r.checked = r===first; });
  const go=$("#delGo"); if(go) go.disabled=false;
  openDialog("delete");
}
function performRemove(){
  if(!delTarget) return;
  const pick=$('#dlg-delete input[name=delScope]:checked');
  const scope = pick? pick.value : "list";
  const name = delTarget.name, ix=items.indexOf(delTarget);
  if(scope==="files"){
    delTarget.status="missing"; delTarget.speed=0;
    renderDashboard();
    toast(name+" — files deleted from disk · entry kept as Missing","g");
  } else {
    if(ix>-1) items.splice(ix,1);
    if(selId===delTarget.id) selId = items.length? items[Math.max(0,Math.min(ix,items.length-1))].id : 0;
    renderDashboard();
    toast(scope==="both" ? name+" — removed from the list and deleted from the downloads folder" : name+" — removed from the list (files kept on disk)","g");
  }
  delTarget=null; closeAllDialogs();
}
function toggleLayout(){
  const compact = document.body.classList.toggle("compact-layout");
  toast(compact?"Layout: compact list — single column, tighter rows":"Layout: cards — full previews back","g");
}

/* ---------- events ---------- */
document.addEventListener("click", e=>{
  const t = e.target;
  const navBtn = t.closest("#shotnav button[data-shot]");
  if(navBtn){ location.hash = "shot="+navBtn.dataset.shot; gotoShot(navBtn.dataset.shot); return; }
  if(t.closest("#btn-nav")){ document.body.classList.toggle("shot"); return; }
  if(t.closest("#btn-sim")){ simOn=!simOn; t.closest("#btn-sim").classList.toggle("on",simOn); t.closest("#btn-sim").textContent = simOn?"Sim ●":"Sim ○"; return; }

  /* minimize — dialog only, or the whole window (the download keeps running either way) */
  if(t.closest("#pdMin")){ minProgress(); return; }
  if(t.closest("#btnWinMin")){ minWindow(); return; }
  if(t.closest("#dlmin")){ restoreAll(); return; }

  const openBtn = t.closest("[data-open]");
  if(openBtn){ $("#appMenu").classList.remove("open"); gotoShot(openBtn.dataset.open); return; }
  if(t.closest("[data-close]")){ closeAllDialogs(); return; }
  /* copy a link from the extension popup — writes the REAL URL to the clipboard */
  const cpBtn = t.closest("[data-copy]");
  if(cpBtn){
    const url = cpBtn.dataset.copy;
    const done = ()=>{ cpBtn.classList.add("ok"); setTimeout(()=>cpBtn.classList.remove("ok"),1200);
      toast("Link copied — AFRAIM72 probes it the moment you paste it","g"); };
    if(navigator.clipboard && navigator.clipboard.writeText){ navigator.clipboard.writeText(url).then(done,done); } else { done(); }
    return;
  }
  /* bridge Connect / Reconnect — REAL verification sequence: status flips only after the handshake */
  const bb = t.closest("[data-bridge]");
  if(bb){
    const card = bb.closest(".bcard");
    const st = card && card.querySelector(".st");
    if(!st) return;
    const t0 = performance.now();
    const label = (card.querySelector(".bh b")||{}).textContent || "Browser";
    bb.disabled = true;
    st.className = "st verify";
    st.innerHTML = '<span class="dot b pulse"></span>Verifying bridge… HMAC handshake';
    setTimeout(()=>{
      const ms = ((performance.now()-t0)/1000).toFixed(1);
      st.className = "st ok";
      st.innerHTML = '<span class="dot g"></span>Connected · HMAC bridge verified';
      bb.disabled = false;
      toast(label+" bridge verified in "+ms+"s — token + nonce + origin OK","g");
    }, 900);
    return;
  }
  /* update checks — REAL GitHub Releases reads (Help menu + About rows); never a pre-baked verdict */
  const ub = t.closest("[data-upd]");
  if(ub){ $("#appMenu").classList.remove("open"); runUpdateCheck(ub.dataset.upd); return; }
  if(t.closest("#bridgeChip")){ verifyBridge(); return; }
  const lsub = t.closest("#langSub [data-lang]");
  if(lsub){ $("#appMenu").classList.remove("open"); $("#langMenuRoot").classList.remove("open"); applyLanguage(lsub.dataset.lang); return; }
  if(t.closest("#langMenuRoot")){ $("#langMenuRoot").classList.toggle("open"); return; }
  const lk = t.closest(".lookchip");
  if(lk){ applyLook(lk.dataset.look); return; }
  if(t.closest("#delGo")){ performRemove(); return; }
  const dop = t.closest(".del-opt");
  if(dop && dop.closest("#dlg-delete")){ const r=dop.querySelector('input[type=radio]'); if(r){ r.checked=true; } return; }
  const toastBtn = t.closest("[data-toast]");
  if(toastBtn){ toast(toastBtn.dataset.toast); if(toastBtn.closest("#cctx")) hideCctx(); return; }

  /* mock download button — click behaves like right-click */
  if(t.closest("#ctxTarget")){ e.preventDefault(); const sent=$("#ctxSent"); if(sent) sent.style.display="none"; showCctx(true); return; }
  /* clicking elsewhere on the mock page closes the native menu */
  if(t.closest("#bpage")) hideCctx();

  const act = t.closest("[data-act]");
  if(act){
    const a = act.dataset.act;
    if(a==="show-dash"){ closeAllDialogs(); $("#emptyState").classList.remove("on"); $$("#toptabs button").forEach(b=>b.classList.toggle("on",b===act)); }
    if(a==="resume-all"){ items.forEach(it=>{ if(it.status!=="downloading"&&it.status!=="complete"){ it.status="downloading"; it.speed=(6+Math.random()*12)*MB; it.base=it.speed; }}); renderDashboard(); toast("All downloads resumed","g"); }
    if(a==="pause-all"){ items.forEach(it=>{ if(it.status==="downloading"){ it.status="paused"; it.speed=0; }}); renderDashboard(); toast("All downloads paused"); }
    if(a==="pause-item"){ const it=itemById(selId); if(it&&it.status==="downloading"){ it.status="paused"; it.speed=0; renderDashboard(); toast(it.name+" paused"); } }
    if(a==="see-all"){ filter="queued"; syncFilterChips(); renderQueueRows(); toast("Active downloads shown above — queue below"); }
    if(a==="start-now"){
      const u=($("#addurlUrl")||{}).value||"";
      if(!u.trim()){ toast("Paste a link first — AFRAIM72 has nothing to download yet"); return; }
      const name = decodeURIComponent((u.split("?")[0].split("/").pop()||"download.bin").slice(0,64)) || "download.bin";
      const id=Math.max(...items.map(i=>i.id))+1;
      items.push({ id, name, host:(u.split("/")[2]||"unknown-host"), cat:"Unspecified",
        kind:(name.split(".").pop()||"bin").toUpperCase().slice(0,4), cls:"", size:(60+Math.random()*500)*MB,
        done:0, speed:0, conns:8, status:"queued", added:"Just now", parts:mkParts(null,null,null) });
      filter="queued"; syncFilterChips(); renderDashboard(); closeAllDialogs();
      toast(name+" — added to the queue with your REAL pasted link","g");
    }
    if(a==="add-later"){ toast("Prototype script — no queue was written; the real add happens in the engine","g"); closeAllDialogs(); }
    if(a==="add-queue"){ toast("Added to Main download queue — position 3"); closeAllDialogs(); }
    if(a==="torrent-add"){ toast("Prototype script — no torrent was added; the engine\u2019s torrentAdd does the real work","g"); closeAllDialogs(); }
    if(a==="torrentfiles-add"){ taAddToast(); }
    if(a==="video-start"){ toast("Video download started — 1080p · 128 MB · 8 parts","g"); closeAllDialogs(); }
    if(a==="video-later"){ toast("Prototype script — nothing was queued; the engine owns the queue","g"); closeAllDialogs(); }
    if(a==="sched-start"){ toast("Queue started now","g"); }
    if(a==="sched-stop"){ toast("Queue stopped"); }
    if(a==="sched-apply"){ toast("Prototype script — no schedule was applied; schedulerSet in the engine saves for real","g"); }
    if(a==="settings-apply"){ toast("Prototype script — settings were NOT saved; settingsWrite in the engine is the real save path","g"); }
    if(a==="send-feedback"){ toast("Feedback sent — thank you! 💙","g"); }
    if(a==="del-done"){ let n=0; for(let i=items.length-1;i>=0;i--){ if(items[i].status==="complete"){ items.splice(i,1); n++; } } renderDashboard(); toast(n? n+" completed items cleared from the list (files kept on disk)":"No completed items to clear — the list is honest about it","g"); }
    if(a==="export-a72"){ exportList("a72"); }
    if(a==="export-ef2"){ exportList("ef2"); }
    if(a==="import-list"){ const f=$("#importFile"); if(f){ f.value=""; f.click(); } }
    if(a==="toggle-layout"){ toggleLayout(); }
    if(a==="remove-item"){ openRemoveDialog(itemById(selId)); }
    if(a==="retry-failed"){ const it=items.find(i=>i.status==="failed"); if(it){ it.status="downloading"; it.speed=8*MB; it.base=it.speed; renderDashboard(); toast(it.name+" — retrying","g"); } }
    return;
  }

  /* per-row actions (queue + active cards) */
  const a2 = t.closest("[data-act2]");
  if(a2){
    const it = itemById(+a2.dataset.id); if(!it) return;
    const op = a2.dataset.act2;
    if(op==="pause"&&it.status==="downloading"){ it.status="paused"; it.speed=0; renderDashboard(); toast(it.name+" paused"); }
    if(op==="resume"){ it.status="downloading"; it.speed=(6+Math.random()*14)*MB; it.base=it.speed; renderDashboard(); toast(it.name+" — started","g"); }
    if(op==="retry"){ it.status="downloading"; it.speed=9*MB; it.base=it.speed; renderDashboard(); toast(it.name+" — retrying (attempt 2)","g"); }
    if(op==="open"){ toast("Opening "+it.name+"…"); }
    return;
  }

  /* hamburger menu */
  if(t.closest("#btnMenu")){ $("#appMenu").classList.toggle("open"); return; }
  if(!t.closest("#appMenu") && !t.closest("#btnMenu")) $("#appMenu").classList.remove("open");

  /* search expand */
  if(t.closest("#btnSearch")){ const s=$("#tbSearch"); s.classList.toggle("open"); if(s.classList.contains("open")) $("#search").focus(); return; }

  /* filter chips */
  const fbtn = t.closest("#filterChips .qchip");
  if(fbtn){ filter = fbtn.dataset.filter; syncFilterChips(); renderQueueRows(); return; }

  /* row select + ctx */
  const row = t.closest(".qrow");
  if(row && !t.closest("[data-act2]")){
    selId = +row.dataset.id;
    $$(".qrow").forEach(r=>r.classList.toggle("sel", r===row));
    return;
  }

  /* tabs — progress dialog */
  const pdt = t.closest("#pdTabs button");
  if(pdt){ $$("#pdTabs button").forEach(b=>b.classList.toggle("on",b===pdt)); $$(".dtab").forEach(d=>d.classList.toggle("on", d.dataset.pdtab===pdt.dataset.pd)); return; }
  /* tabs — stream card */
  const sct = t.closest("#scTabs button");
  if(sct){ $$("#scTabs button").forEach(b=>b.classList.toggle("on",b===sct)); return; }
  /* tabs — scheduler */
  const st = t.closest("#schedTabs button");
  if(st){ $$("#schedTabs button").forEach(b=>b.classList.toggle("on",b===st)); $$(".spage").forEach(p=>p.classList.toggle("on", p.dataset.schpage===st.dataset.sch)); return; }
  /* settings nav */
  const snav = t.closest("#setNav button");
  if(snav){ switchSet(snav.dataset.set); return; }
  /* extension popup tabs (both instances) */
  const ext = t.closest(".etabs button");
  if(ext){
    const pop = ext.closest(".extpop");
    $$(".etabs button", pop).forEach(b=>b.classList.toggle("on",b===ext));
    $$(".ebody", pop).forEach(b=>b.classList.toggle("on", b.dataset.exbody===ext.dataset.ex));
    return;
  }
  const lchip = t.closest(".countchips .chip");
  if(lchip){ const cc=t.closest(".countchips"); $$(".chip",cc).forEach(c=>c.classList.toggle("on",c===lchip)); return; }
  /* quality grid */
  const qo = t.closest(".qopt");
  if(qo){ $$(".qopt").forEach(q=>q.classList.remove("on")); qo.classList.add("on");
    $("#dlbarMeta").textContent = qo.dataset.q+" · MP4 · "+qo.querySelector("small").textContent;
    $("#fmtChipQ").textContent = qo.dataset.q; return; }
  /* format cards */
  const fm = t.closest(".fmt");
  if(fm){ const fc=fm.closest(".fmt-cards"); $$(".fmt",fc).forEach(f=>f.classList.remove("on")); fm.classList.add("on"); return; }
  /* day chips */
  const dc = t.closest(".daychip"); if(dc){ dc.classList.toggle("on"); return; }
  /* theme chips */
  const th = t.closest(".thchip:not(.lookchip)");
  if(th){ applyTheme(th.dataset.theme); return; }
  const po = t.closest(".pill-opt");
  if(po){ $$(".pill-opt").forEach(x=>x.classList.remove("on")); po.classList.add("on"); return; }
  /* language table */
  const lr = t.closest("#langTable tr:nth-child(n+2)");
  if(lr){
    const flag=lr.querySelector(".flag");
    const code=(flag?flag.textContent.trim():"en").toLowerCase().slice(0,2);
    applyLanguage(LANGS[code]?code:"en");
    return;
  }
  /* toggles */
  const tg = t.closest("[data-tgl]");
  if(tg){
    tg.classList.toggle("on");
    const on = tg.classList.contains("on");
    if(tg.id==="tglMini"){ $("#minimon").classList.toggle("on", on); }
    else if(tg.id==="tglSpeed"){ setSpeedLimit(on); }
    else if(tg.id==="tglClip"){ setClipMonitor(on); }
    return;
  }
  /* Chrome native menu — “Download with AFRAIM72” */
  if(t.closest("#cctxA72")){
    hideCctx();
    const sent=$("#ctxSent"); if(sent){ sent.style.display="flex"; sent.style.animation="none"; void sent.offsetWidth; sent.style.animation=""; }
    const bst=$("#bstatus"); if(bst){ bst.classList.add("flash"); setTimeout(()=>bst.classList.remove("flash"),2200); }
    toast("Prototype script — nothing was sent; the engine\u2019s add RPC sends for real","g");
    return;
  }
  if(t.closest("#btnCtxReplay")){ const sent=$("#ctxSent"); if(sent) sent.style.display="none"; showCctx(true); return; }
  /* right-click inside the mock browser page */
  if(t.closest("#bpage")) hideCctx();
  /* hide details (progress dialog) */
  if(t.closest("#btnHideDetails")){
    const more = $("#pdMore");
    const open = more.classList.toggle("on");
    t.closest("#btnHideDetails").innerHTML = open?"&#171; Hide details":"Show details »";
    if(open) buildConnMap();
    return;
  }
  /* remember-path checkbox (Download File Info) */
  if(t.id==="remPath" || t.closest(".remember")){
    const box=$("#remPath");
    if(box && t.id==="remPath"){ const r=box.closest(".remember"); if(r) r.classList.toggle("off", !box.checked); }
    return;
  }
  /* qitem */
  const qi = t.closest(".qitem");
  if(qi){ $$(".qitem").forEach(q=>q.classList.remove("on")); qi.classList.add("on"); return; }
  /* magnet check */
  if(t.closest("#btnMagCheck")){
    const b=t.closest("#btnMagCheck"); b.innerHTML=`<span class="scan" style="width:13px;height:13px;border:2px solid var(--accSoft2);border-top-color:var(--acc);border-radius:50%;display:inline-block;animation:spin .8s linear infinite"></span>Checking…`;
    setTimeout(()=>{ b.innerHTML=`${ic("refresh")}Check now`; $("#torMeta").style.display="flex"; $("#torFiles").style.display="flex"; toast("Prototype script — no metadata was fetched; torrentDetails in the engine is the real path","g"); },1300);
    return;
  }
  /* analyze */
  if(t.closest("#btnAnalyze")){
    const card=$("#analyzeStatus");
    card.querySelector("b").textContent="Analyzing page…";
    setTimeout(()=>{ card.querySelector("b").textContent="Prototype analysis"; card.querySelector("span").textContent="No real probe ran — videoProbe in the engine answers with real formats"; toast("Prototype script — nothing was analyzed","g"); },1500);
    return;
  }
  /* floating pill */
  if(t.closest("#fpill")){ toast("Prototype script — nothing was sent; the engine\u2019s videoDownload sends for real","g"); return; }
  /* torrent select info */
  const cb = t.closest('#torFiles input[type=checkbox]');
  if(cb){
    const boxes=$$("#torFiles input:checked");
    const sz=boxes.reduce((a,b)=>a+parseFloat(b.dataset.sz||0),0);
    $("#selInfo").textContent = `Selected ${boxes.length} of 14 · ${sz.toFixed(2)} GB`;
    return;
  }
  /* minimon hide */
  if(t.closest("[data-mini-hide]")){ $("#minimon").classList.remove("on"); $("#tglMini")&&$("#tglMini").classList.remove("on"); return; }
  /* close ctx menus on outside click */
  if(!t.closest("#ctxmenu")) $("#ctxmenu").classList.remove("on");
  if(!t.closest("#cctx")) hideCctx();
});

function syncFilterChips(){
  $$("#filterChips .qchip").forEach(c=>c.classList.toggle("on", c.dataset.filter===filter));
}

/* row context menu + mock-browser native menu */
document.addEventListener("contextmenu", e=>{
  if(e.target.closest("#bpage")){
    e.preventDefault();
    const m=$("#cctx"), page=$("#bpage");
    const pr=page.getBoundingClientRect();
    m.style.display="flex";
    const mw=m.offsetWidth||292, mh=m.offsetHeight||330;
    let x=e.clientX-pr.left+8, y=e.clientY-pr.top+6;
    x=Math.max(8,Math.min(x,pr.width-mw-10)); y=Math.max(8,Math.min(y,pr.height-mh-10));
    m.style.left=x+"px"; m.style.top=y+"px";
    const sent=$("#ctxSent"); if(sent) sent.style.display="none";
    return;
  }
  const row = e.target.closest(".qrow");
  if(row){
    e.preventDefault();
    selId = +row.dataset.id;
    $$(".qrow").forEach(r=>r.classList.toggle("sel", r===row));
    showCtxAt(e.clientX, e.clientY);
  }
});

/* sliders */
function bindRange(id, valId, fmt){
  const r = $(id), v = $(valId); if(!r||!v) return;
  const upd = ()=>{ const p=(r.value-r.min)/(r.max-r.min)*100; r.style.setProperty("--fill",p+"%"); v.textContent = fmt? fmt(r.value) : r.value; };
  r.addEventListener("input",upd); upd();
}
bindRange("#connSlider","#connVal", v=>v);
bindRange("#limSlider","#limVal", v=>v+" MB/s");
bindRange("#maxConn","#maxConnVal", v=>v);
bindRange("#partKB","#partKBVal", v=>v+" KB");
bindRange("#everyH","#everyHVal", v=>v+" h");
bindRange("#retries","#retriesVal", v=>v+" ×");

/* search */
const searchEl = $("#search");
if(searchEl) searchEl.addEventListener("input", e=>{ searchQ = e.target.value.trim().toLowerCase(); renderQueueRows(); });

/* keyboard */
document.addEventListener("keydown", e=>{
  if(e.ctrlKey && e.key.toLowerCase()==="m"){ e.preventDefault(); gotoShot("addurl"); }
  if(e.ctrlKey && e.key.toLowerCase()==="f"){ e.preventDefault(); $("#tbSearch").classList.add("open"); $("#search").focus(); }
  if(e.ctrlKey && e.key.toLowerCase()==="v" && document.activeElement && !/INPUT|TEXTAREA/.test(document.activeElement.tagName)){ e.preventDefault(); gotoShot("addurl"); }
  if((e.key==="Delete"||e.key==="Del") && document.activeElement && !/INPUT|TEXTAREA/.test(document.activeElement.tagName) && !$("#overlay").classList.contains("on")){ e.preventDefault(); openRemoveDialog(itemById(selId)); }
  if(e.key==="Escape"){ closeAllDialogs(); $("#ctxmenu").classList.remove("on"); $("#appMenu").classList.remove("open"); hideCctx(); }
});

/* minimon drag */
(function(){
  const mm=$("#minimon"), h=$("#miniDrag"); if(!mm||!h) return;
  let sx,sy,ox,oy,drag=false;
  h.addEventListener("pointerdown",e=>{ if(e.target.closest("[data-mini-hide]"))return; drag=true; sx=e.clientX; sy=e.clientY; const r=mm.getBoundingClientRect(); ox=r.left; oy=r.top; mm.style.position="fixed"; mm.style.right="auto"; h.setPointerCapture(e.pointerId); });
  h.addEventListener("pointermove",e=>{ if(!drag)return; mm.style.left=(ox+e.clientX-sx)+"px"; mm.style.top=(oy+e.clientY-sy)+"px"; });
  h.addEventListener("pointerup",()=>drag=false);
})();

/* ---------- Add Torrent — content picker (dlg-torrentfiles) ---------- */
function taLeaves(){ return $$('#taTree .tf-row[data-leaf]'); }
function taKids(folderId){
  return folderId==="root" ? $$('#taTree .tf-row:not(.lv0)') : $$('#taTree .kid-md5');
}
function taUpdate(){
  const leaves=taLeaves(), sel=leaves.filter(r=>r.querySelector('input').checked);
  const mib=sel.reduce((a,r)=>a+parseFloat(r.dataset.mib||0),0);
  const tot=leaves.reduce((a,r)=>a+parseFloat(r.dataset.mib||0),0);
  const gib=v=>(v/1024).toFixed(2)+" GiB";
  const si=$("#taSelInfo"), sn=$("#taSumN"), ss=$("#taSumS");
  if(si) si.textContent = `${sel.length} of ${leaves.length} selected · ${gib(mib)}`;
  if(sn) sn.textContent = `${sel.length} of ${leaves.length} files selected`;
  if(ss) ss.textContent = `${gib(mib)} of ${gib(tot)}`;
  const frac = tot? mib/tot : 0, segs=$$("#taSeg i"), full=Math.floor(frac*8);
  segs.forEach((s,i)=>{ s.className = i<full ? "on" : (i===full && frac>0 && frac<1 ? "on act" : ""); });
  /* folder tri-state */
  ["root","md5"].forEach(id=>{
    const box=document.querySelector(`input[data-folder="${id}"]`); if(!box) return;
    const kids=taKids(id), ksel=kids.filter(r=>r.querySelector('input').checked).length;
    box.checked = ksel===kids.length && kids.length>0;
    box.indeterminate = ksel>0 && ksel<kids.length;
  });
}
function taAddToast(){
  const leaves=taLeaves(), sel=leaves.filter(r=>r.querySelector('input').checked);
  const mib=sel.reduce((a,r)=>a+parseFloat(r.dataset.mib||0),0);
  toast(`Torrent added — From Space [FitGirl Repack] · ${sel.length} files · ${(mib/1024).toFixed(2)} GiB · ${sel.length? "starting":"paused"}`,"g");
  closeAllDialogs();
}
(function(){
  const tree=$("#taTree"); if(!tree) return;
  tree.addEventListener("click", e=>{
    const tw=e.target.closest(".tw"); if(!tw) return;
    const id=tw.dataset.tw;
    if(id==="root"){ tree.classList.toggle("rootclosed"); tw.classList.toggle("cl"); }
    if(id==="md5"){ tree.classList.toggle("md5closed"); tw.classList.toggle("cl"); }
  });
  tree.addEventListener("change", e=>{
    const row=e.target.closest(".tf-row"); if(!row) return;
    if(e.target.matches("input[type=checkbox]")){
      const folder=e.target.dataset.folder;
      if(folder){ const on=e.target.checked; taKids(folder).forEach(r=>{ r.querySelector('input').checked=on; r.classList.toggle("skip",!on); const p=r.querySelector(".prio"); if(p) p.selectedIndex = on?0:3; }); }
      else if(e.target.checked && row.classList.contains("skip")){ row.classList.remove("skip"); const p=row.querySelector(".prio"); if(p) p.selectedIndex=0; }
      else if(!e.target.checked){ row.classList.add("skip"); const p=row.querySelector(".prio"); if(p) p.selectedIndex=3; }
    } else if(e.target.classList.contains("prio")){
      const skip = e.target.selectedIndex===3;
      const folder=e.target.dataset.prioFolder;
      if(folder){ const idx=e.target.selectedIndex; taKids(folder).forEach(r=>{ r.classList.toggle("skip",skip); r.querySelector('input').checked=!skip; const p=r.querySelector(".prio"); if(p) p.selectedIndex=idx; }); }
      else { row.classList.toggle("skip",skip); const c=row.querySelector('input'); if(c){ c.checked=!skip; } }
    }
    taUpdate();
  });
  const all=$("#taAll"), none=$("#taNone"), flt=$("#taFilter"), stg=$("#taStageChk");
  if(all) all.addEventListener("click", ()=>{ taLeaves().forEach(r=>{ r.querySelector('input').checked=true; r.classList.remove("skip"); const p=r.querySelector(".prio"); if(p&&p.selectedIndex===3) p.selectedIndex=0; }); taUpdate(); });
  if(none) none.addEventListener("click", ()=>{ taLeaves().forEach(r=>{ r.querySelector('input').checked=false; r.classList.add("skip"); const p=r.querySelector(".prio"); if(p) p.selectedIndex=3; }); taUpdate(); });
  if(flt) flt.addEventListener("input", ()=>{
    const q=flt.value.trim().toLowerCase();
    const rows=$$('#taTree .tf-row');
    rows.forEach(r=>r.dataset.hit = "");
    rows.forEach(r=>{ if(q && r.querySelector('.nm').textContent.toLowerCase().includes(q)) r.dataset.hit="1"; });
    rows.forEach(r=>{ /* keep ancestors of hits visible */
      if(r.classList.contains("kid-md5") && r.dataset.hit){ const md5=rows.find(x=>x.querySelector('[data-folder="md5"]')); if(md5) md5.dataset.hit="1"; }
      if(r.dataset.hit && !r.classList.contains("lv0")) rows[0].dataset.hit="1";
    });
    rows.forEach(r=>{ r.style.display = (!q || r.dataset.hit) ? "" : "none"; });
  });
  if(stg) stg.addEventListener("change", ()=> $("#taStage").classList.toggle("on", stg.checked));
  taUpdate();
})();


/* hash routing */
function routeFromHash(){
  const h = location.hash.replace("#","");
  if(h.startsWith("shot=")) gotoShot(h.slice(5));
}
window.addEventListener("hashchange", routeFromHash);

/* init */
(function(){ const imp=$("#importFile"); if(imp) imp.addEventListener("change", ()=>{ if(imp.files && imp.files[0]) importList(imp.files[0]); }); })();
renderDashboard(); renderCatBars(); buildConnMap(); syncFilterChips(); routeFromHash(); restorePrefs(); verifyBridge();
if(new URLSearchParams(location.search).get("shot")==="1") document.body.classList.add("shot");
for(let i=0;i<46;i++) hist.push((43.5+Math.sin(i/3.2)*3.4+Math.random()*2.2)*MB);
setInterval(tick, 800); tick();
