/* AFRAIM72 screen wiring — the four kit screens that had no engine behind them.
 *
 * Loaded last, after bridge-real.js (the kit's adapter) and desktop.js.
 * Rules this file follows:
 *   - only methods the engine already answers through dispatch_rpc are called;
 *   - nothing is invented: a field with no engine source is shown as "—" with a
 *     title that says why, and a screen with no RPC at all says so out loud;
 *   - every rendered row comes from a real RPC response.
 *
 * Screens: Statistics (#dlg-stats), Torrent details (#dlg-torrentdetails),
 * the RSS settings page ([data-setpage="rss"]), Pair wizard (#dlg-pairwizard).
 */
(function () {
  "use strict";

  /* Shot mode renders the kit's staged reference data; the wiring stays out of
   * the way there exactly like bridge-real.js does. */
  if (new URLSearchParams(location.search).get("shot") === "1") {
    console.log("[A72] screen wiring passive in shot mode");
    return;
  }

  var A72 = window.A72 || null;
  function call(method, params) {
    var fn = (typeof window.rpc === "function") ? window.rpc
           : (window.A72 && typeof window.A72.rpc === "function") ? window.A72.rpc : null;
    if (!fn) return Promise.reject(new Error("no rpc"));
    return fn.call(window, method, params || {});
  }
  function $(sel) {
    return document.querySelector(sel);
  }
  function byId(id) {
    return document.getElementById(id);
  }
  function setText(id, value, why) {
    var n = byId(id);
    if (!n) return;
    n.textContent = value;
    if (why) n.title = why;
  }
  function toast(text, kind) {
    if (typeof window.toast === "function") return window.toast(text, kind || "");
    console.log("[A72]", text);
  }
  function fmtBytes(b) {
    b = Number(b) || 0;
    var u = ["B", "KB", "MB", "GB", "TB"],
      i = 0;
    while (b >= 1024 && i < u.length - 1) {
      b /= 1024;
      i++;
    }
    return (i ? b.toFixed(1) : b) + " " + u[i];
  }
  function fmtDur(sec) {
    sec = Math.max(0, Math.round(Number(sec) || 0));
    var h = Math.floor(sec / 3600),
      m = Math.floor((sec % 3600) / 60),
      s = sec % 60;
    return (h ? h + ":" + (m < 10 ? "0" : "") : "") + m + ":" + (s < 10 ? "0" : "") + s;
  }
  function row(html) {
    var d = document.createElement("div");
    d.innerHTML = html;
    return d.firstElementChild;
  }
  function note(text) {
    var d = document.createElement("div");
    d.className = "a72-note";
    d.style.cssText =
      "margin:8px 0;padding:8px 10px;border-radius:8px;background:#EEF3FA;color:#3C4B66;" +
      "font-size:11.5px;line-height:1.5;direction:rtl;text-align:right";
    /* v2.18.4: an English note in an RTL box put its full stop at the start of the line
       ("‎.No categories from the engine yet"). Each note keeps its own direction. */
    d.setAttribute("dir", "auto");
    d.style.unicodeBidi = "plaintext";
    d.textContent = text;
    return d;
  }
  function logLine(text) {
    var host = byId("stLog");
    if (!host) return;
    var d = document.createElement("div");
    var t = new Date();
    d.textContent =
      ("0" + t.getHours()).slice(-2) +
      ":" +
      ("0" + t.getMinutes()).slice(-2) +
      ":" +
      ("0" + t.getSeconds()).slice(-2) +
      "  " +
      text;
    host.insertBefore(d, host.firstChild);
    while (host.children.length > 40) host.removeChild(host.lastChild);
  }

  /* =====================  Statistics  ===================== */
  /* Real source: statsGet -> { bootAt, itemsByState{}, sessionReceivedBytes,
   * speedBps, inFlightBytes, sessionUploadedBytes, sessionTorrentDownloadedBytes,
   * shareRatio }. The upload figure is the torrent engine's own wire counter and the
   * ratio is uploaded/downloaded; with nothing downloaded yet the engine answers null
   * and the cell says "no ratio yet" instead of inventing a number. Reset session is a
   * real RPC (statsReset) that zeroes exactly these counters. */

  var statsState = { bootAt: null };

  var statsKeeper = null;

  function renderStats(d) {
    if (!d || typeof d !== "object") return;
    paintStats(d);
    if (statsKeeper) clearInterval(statsKeeper);
    statsKeeper = setInterval(function () {
      var dlg = byId("dlg-stats");
      if (!dlg || !dlg.classList.contains("on")) {
        clearInterval(statsKeeper);
        statsKeeper = null;
        return;
      }
      paintStats(d);
    }, 900);
  }

  function paintStats(d) {
    var by = d.itemsByState || {};
    var active = (by.downloading || 0) + (by.probing || 0) + (by.assembling || 0);
    var queued = by.queued || 0;

    setText("stSessDown", fmtBytes(d.sessionReceivedBytes));
    if (d.sessionUploadedBytes === undefined || d.sessionUploadedBytes === null) {
      setText("stSessUp", "—", "المحرك لم يرسل عدّاد الرفع في هذا الرد");
    } else {
      setText("stSessUp", fmtBytes(d.sessionUploadedBytes), "عدّاد الرفع الحقيقي من محرك التورنت");
    }
    if (d.shareRatio === null || d.shareRatio === undefined) {
      setText("stRatio", "—", "لا يوجد تنزيل تورنت بعد، فالنسبة بلا معنى");
    } else {
      setText("stRatio", Number(d.shareRatio).toFixed(2), "مرفوع ÷ منزّل (تورنت)");
    }
    if (d.bootAt) {
      var started = Date.parse(d.bootAt);
      if (!isNaN(started)) {
        statsState.bootAt = started;
        setText("stRun", fmtDur((Date.now() - started) / 1000), "منذ " + d.bootAt);
      }
    }
    setText("stActive", active + " / " + queued);
    setText("stSpeedNow", fmtBytes(d.speedBps) + "/s");

    var cats = byId("stCats");
    if (cats) {
      cats.innerHTML = "";
      var order = ["downloading", "queued", "paused", "completed", "failed", "missing", "probing", "assembling"];
      var max = 1;
      order.forEach(function (k) {
        if ((by[k] || 0) > max) max = by[k];
      });
      var any = false;
      order.forEach(function (k) {
        var n = by[k] || 0;
        if (!n) return;
        any = true;
        var r = row(
          '<div style="display:flex;align-items:center;gap:8px;margin:6px 0;font-size:11.5px;color:#3C4B66">' +
            '<span style="width:88px;text-align:left;direction:ltr">' +
            k +
            "</span>" +
            '<span style="flex:1;height:8px;background:#EEF3FA;border-radius:6px;overflow:hidden">' +
            '<span style="display:block;height:100%;width:' +
            Math.round((n / max) * 100) +
            '%;background:#1B70DB;border-radius:6px"></span></span>' +
            '<b style="width:28px;text-align:right;color:#0A1E41">' +
            n +
            "</b></div>"
        );
        cats.appendChild(r);
      });
      if (!any) cats.appendChild(note("لا توجد عناصر في هذه الجلسة بعد."));
      var sum = byId("stCatsSum");
      if (sum) sum.textContent = String(Object.keys(by).reduce(function (a, k) { return a + (by[k] || 0); }, 0));
    }
    logLine("statsGet \u2014 \u2066" + fmtBytes(d.sessionReceivedBytes) + "\u2069 \u0627\u0644\u062c\u0644\u0633\u0629\u060c \u2066" + fmtBytes(d.speedBps) + "/s\u2069");
  }

  /* v2.18.4: a failed statsGet must leave an EMPTY statistics screen, not the kit
     prepared numbers. Every field it could have filled goes to a dash, and the live flag
     drops so the dialog's own renderer stops drawing counters too. */
  function blankStats() {
    window.__a72StatsLive = false;
    ["stAllDown", "stAllUp", "stAllDone", "stSessDown", "stSessUp", "stRatio", "stRun",
     "stActive", "stDisk", "stQuota", "stSpeedNow", "stCatsSum", "stMonth"].forEach(function (id) {
      var el = byId(id);
      if (el) el.textContent = "\u2014";
    });
    var cats = byId("stCats");
    if (cats) cats.innerHTML = "";
    var today = byId("stCalToday");
    /* v2.18.4: every other calendar cell shows a dash; a bare day number read like a
       value. Offline says the same dash here. */
    if (today) today.textContent = "\u2014";
  }

  function refreshStats() {
    return call("statsGet", {})
      .then(function (d) {
        window.__a72StatsLive = true;
        renderStats(d);
        return d;
      })
      .catch(function (e) {
        blankStats();
        logLine("statsGet فشل: " + (e && e.message ? e.message : e));
        if (!window.__a72StatsToastShown) { window.__a72StatsToastShown = true; toast("تعذّر قراءة الإحصائيات من المحرك", "err"); }
      });
  }

  /* statsReset is a real arm: it zeroes the session counters and answers which ones.
   * Item states, the store and the files on disk are untouched. */
  function wireStatsReset() {
    var b = byId("statsReset");
    if (!b) return;
    b.addEventListener("click", function (ev) {
      ev.preventDefault();
      call("statsReset", {})
        .then(function (r) {
          var what = r && r.reset ? r.reset.join(", ") : "sessionReceivedBytes";
          toast("تم تصفير عدّادات الجلسة: " + what, "ok");
          logLine("statsReset — " + what);
          return refreshStats();
        })
        .catch(function (e) {
          toast("تعذّر تصفير الجلسة: " + (e && e.message ? e.message : e), "err");
        });
    });
  }

  /* =====================  Torrent details  ===================== */
  /* Real source: torrentList -> torrentDetails{id}. The renderer walks the
   * payload it actually got, so it shows the engine's own field names and never
   * a placeholder row. File priorities go back through torrentSetFilesPriority. */

  var td = { id: null };

  function pickTorrentId(list) {
    var arr = Array.isArray(list) ? list : list && list.jobs ? list.jobs : [];
    if (!arr.length) return null;
    var sel = window.__a72sel || null;
    for (var i = 0; i < arr.length; i++) {
      var id = arr[i].id || arr[i].jobId || arr[i].infoHash;
      if (sel && String(id) === String(sel)) return id;
    }
    return arr[0].id || arr[0].jobId || arr[0].infoHash || null;
  }

  function tdTable(rows, cols) {
    var t = document.createElement("div");
    t.style.cssText = "font-size:11.5px;color:#3C4B66;direction:ltr;text-align:left";
    if (!rows.length) {
      t.appendChild(note("لا توجد بيانات في هذا التبويب من المحرك."));
      return t;
    }
    var head = document.createElement("div");
    head.style.cssText = "display:flex;gap:10px;font-weight:700;color:#0A1E41;border-bottom:1px solid #DCE3EF;padding:4px 0";
    cols.forEach(function (c) {
      var s = document.createElement("span");
      s.style.flex = "1";
      s.textContent = c;
      head.appendChild(s);
    });
    t.appendChild(head);
    rows.forEach(function (r) {
      var line = document.createElement("div");
      line.style.cssText = "display:flex;gap:10px;padding:3px 0;border-bottom:1px solid #F1F4FA;word-break:break-all";
      cols.forEach(function (c, i) {
        var s = document.createElement("span");
        s.style.flex = "1";
        s.textContent = r[i] == null ? "—" : String(r[i]);
        line.appendChild(s);
      });
      t.appendChild(line);
    });
    return t;
  }

  /* Real file priorities: every row is a select that calls torrentSetFilesPriority
   * {infohash, priorities:[{index, priority}]}. The engine owns clamping and refusals;
   * the row re-reads torrentDetails afterwards so the shown value is the engine's. */
  function filesTable(d, files) {
    var wrap = document.createElement("div");
    wrap.style.cssText = "font-size:11.5px;color:#3C4B66;direction:ltr;text-align:left";
    if (!files.length) {
      wrap.appendChild(note("لا توجد بيانات ملفات في هذا الرد."));
      return wrap;
    }
    var infohash = d.infohash || d.infoHash || d.hash || td.id;
    var head = document.createElement("div");
    head.style.cssText = "display:flex;gap:10px;font-weight:700;color:#0A1E41;border-bottom:1px solid #DCE3EF;padding:4px 0";
    ["file", "size", "priority"].forEach(function (c) {
      var s = document.createElement("span");
      s.style.flex = "1";
      s.textContent = c;
      head.appendChild(s);
    });
    wrap.appendChild(head);
    files.forEach(function (f, i) {
      var line = document.createElement("div");
      line.style.cssText = "display:flex;gap:10px;padding:3px 0;border-bottom:1px solid #F1F4FA;word-break:break-all;align-items:center";
      var name = document.createElement("span");
      name.style.flex = "1";
      name.textContent = f.name || f.path || "—";
      var size = document.createElement("span");
      size.style.flex = "1";
      size.textContent = fmtBytes(f.size || f.length || 0);
      var cell = document.createElement("span");
      cell.style.flex = "1";
      var sel = document.createElement("select");
      sel.style.cssText = "font-size:11px;padding:1px 4px;border:1px solid #DCE3EF;border-radius:5px;background:#fff";
      /* The engine's own scale is -1 (SKIP: never fetched, never created on disk) through
       * 2 (high), and it clamps anything else. The old list sent 0 for "skip", which the
       * engine reads as the lowest priority and still downloads, and offered 4 and 7 that
       * silently became 2 — a control that lies about what it set. */
      var cur = f.priority != null ? Number(f.priority) : 2;
      [[-1, "skip"], [0, "low"], [1, "normal"], [2, "high"]].forEach(function (pair) {
        var o = document.createElement("option");
        o.value = String(pair[0]);
        o.textContent = pair[1];
        if (cur === pair[0]) o.selected = true;
        sel.appendChild(o);
      });
      sel.addEventListener("change", function () {
        var idx = f.index != null ? Number(f.index) : i;
        call("torrentSetFilesPriority", {
          infohash: infohash,
          priorities: [{ index: idx, priority: Number(sel.value) }],
        })
          .then(function () {
            toast("تم ضبط أولوية الملف " + idx + " على " + sel.value, "ok");
            logLine("torrentSetFilesPriority — file " + idx + " = " + sel.value);
            return refreshTorrentDetails();
          })
          .catch(function (e) {
            toast("تعذّر ضبط الأولوية: " + (e && e.message ? e.message : e), "err");
          });
      });
      cell.appendChild(sel);
      line.appendChild(name);
      line.appendChild(size);
      line.appendChild(cell);
      wrap.appendChild(line);
    });
    return wrap;
  }

  function renderTorrentDetails(d) {
    var host = byId("tdTabs");
    if (!host || !d) return;
    var panel = host.parentElement;
    var existing = panel.querySelector(".a72-td-live");
    if (existing) existing.remove();
    // the kit's staged file/tracker rows must not sit next to real ones
    Array.prototype.forEach.call(panel.children, function (ch) {
      if (ch !== host) ch.style.display = "none";
    });
    var box = document.createElement("div");
    box.className = "a72-td-live";
    box.style.cssText = "padding:10px 12px;overflow:auto;max-height:60vh;direction:rtl";

    var files = d.files || d.fileList || [];
    var trackers = d.trackers || [];
    var peers = d.peers || [];

    box.appendChild(note("بيانات حقيقية من torrentDetails — الاسم/الحالة: " + (d.name || d.state || d.id || "—")));
    /* torrentRecheck: the engine owns the stop → SHA-1 recheck → restart cycle, so the
     * button only asks for it and then re-reads torrentDetails — what is shown stays the
     * engine's answer. The id is the one this panel renders, never a stale selection. */
    var recheck = document.createElement("button");
    recheck.className = "btn gho sm";
    recheck.id = "tdRecheck";
    recheck.textContent = "Recheck";
    recheck.addEventListener("click", function () {
      var id = td.id;
      if (!id) { toast("لا توجد وظيفة تورنت محددة لإعادة فحصها", "err"); return; }
      call("torrentRecheck", { id: id })
        .then(function () { toast("أُعيد فحص التورنت من القرص", "ok"); return refreshTorrentDetails(); })
        .catch(function (e) { toast("فشل إعادة الفحص: " + (e && e.message ? e.message : e), "err"); });
    });
    box.appendChild(recheck);
    /* The seed rule is the engine's (seed_policy): the two numbers it holds for this item,
     * and a button that ends a session that is actually running. Both call the engine and
     * then re-read torrentDetails — the panel never assumes the change took. */
    var seedRow = document.createElement("div");
    seedRow.style.cssText = "display:flex;gap:8px;align-items:center;margin:6px 0;direction:ltr";
    function numInput(id, value) {
      var i = document.createElement("input");
      i.id = id;
      i.type = "number";
      i.min = "0";
      i.step = "0.1";
      i.value = String(value == null ? 0 : value);
      i.style.cssText = "width:72px;font-size:11px;padding:1px 4px;border:1px solid #DCE3EF;border-radius:5px";
      return i;
    }
    var ratioIn = numInput("tdSeedRatio", d.seed_ratio);
    var minIn = numInput("tdSeedMinutes", d.seed_minutes);
    var saveRule = document.createElement("button");
    saveRule.className = "btn gho sm";
    saveRule.id = "tdSaveSeedRule";
    saveRule.textContent = "\u062d\u0641\u0638 \u0642\u0627\u0639\u062f\u0629 \u0627\u0644\u0628\u0630\u0631";
    saveRule.addEventListener("click", function () {
      var id = td.id;
      if (!id) { toast("\u0644\u0627 \u062a\u0648\u062c\u062f \u0648\u0638\u064a\u0641\u0629 \u0645\u062d\u062f\u062f\u0629", "err"); return; }
      call("torrentSetSeedRule", { id: id, ratio: Number(ratioIn.value), minutes: Number(minIn.value) })
        .then(function (r) {
          var shown = r && r.seedRatio != null ? r.seedRatio : "?";
          var mins = r && r.seedMinutes != null ? r.seedMinutes : "?";
          toast("\u0642\u0627\u0639\u062f\u0629 \u0627\u0644\u0628\u0630\u0631: " + shown + "\u00d7 / " + mins + " \u062f\u0642\u064a\u0642\u0629", "ok");
          return refreshTorrentDetails();
        })
        .catch(function (e) { toast("\u062a\u0639\u0630\u0651\u0631 \u062d\u0641\u0638 \u0627\u0644\u0642\u0627\u0639\u062f\u0629: " + (e && e.message ? e.message : e), "err"); });
    });
    seedRow.appendChild(note("seed ratio"));
    seedRow.appendChild(ratioIn);
    seedRow.appendChild(note("minutes"));
    seedRow.appendChild(minIn);
    seedRow.appendChild(saveRule);
    if (d.state === "Seeding") {
      var stopSeed = document.createElement("button");
      stopSeed.className = "btn dng sm";
      stopSeed.id = "tdStopSeed";
      stopSeed.textContent = "Stop seeding";
      stopSeed.addEventListener("click", function () {
        var id = td.id;
        if (!id) return;
        call("torrentStopSeed", { id: id })
          .then(function () { toast("\u0623\u0648\u0642\u0641 \u0627\u0644\u0628\u0630\u0631", "ok"); return refreshTorrentDetails(); })
          .catch(function (e) { toast("\u062a\u0639\u0630\u0651\u0631 \u0625\u064a\u0642\u0627\u0641 \u0627\u0644\u0628\u0630\u0631: " + (e && e.message ? e.message : e), "err"); });
      });
      seedRow.appendChild(stopSeed);
    }
    box.appendChild(seedRow);
    box.appendChild(filesTable(d, files || []));
    if (trackers.length) {
      box.appendChild(note("Trackers"));
      box.appendChild(tdTable(trackers.map(function (t) { return [t.url || t, t.status || "—"]; }), ["tracker", "status"]));
    }
    if (peers.length) {
      box.appendChild(note("Peers"));
      box.appendChild(tdTable(peers.map(function (p) { return [p.addr || p.address || p.ip || "—", p.client || "—"]; }), ["peer", "client"]));
    }
    if (!files.length && !trackers.length && !peers.length) {
      box.appendChild(tdTable([["keys", Object.keys(d).join(", ")]], ["payload", ""]));
    }
    panel.appendChild(box);
  }

  function refreshTorrentDetails() {
    return call("torrentList", {})
      .then(function (list) {
        var id = pickTorrentId(list);
        if (!id) {
          var host = byId("tdTabs");
          if (host && host.parentElement && !host.parentElement.querySelector(".a72-td-live")) {
            var box = document.createElement("div");
            box.className = "a72-td-live";
            box.style.cssText = "padding:10px 12px";
            box.appendChild(note("لا توجد وظيفة تورنت مسجّلة في المحرك الآن — أضف تورنت أو ماجنت أولًا."));
            host.parentElement.appendChild(box);
          }
          return null;
        }
        td.id = id;
        return call("torrentDetails", { id: id }).then(function (d) {
          renderTorrentDetails(d);
          return d;
        });
      })
      .catch(function (e) {
        toast("تعذّر قراءة تفاصيل التورنت: " + (e && e.message ? e.message : e), "err");
      });
  }

  /* =====================  RSS settings page (10th)  ===================== */
  /* Real source: rssList {feeds:[{name,url,enabled,interval_minutes,
   * last_checked,last_new_count}]}, rssAdd {url,name}, rssRemove {url},
   * rssRefresh, rssRulesList. */

  function feedRow(f) {
    var dot = f.enabled === false ? "r" : "g";
    var when = f.last_checked ? String(f.last_checked) : "لم تُفحص بعد";
    var el = document.createElement("div");
    el.className = "feedrow";
    el.innerHTML =
      '<span class="dot ' + dot + '"></span>' +
      '<div class="fi"><b></b><span class="url"></span></div>' +
      '<span class="st num"></span>' +
      '<button class="rss-x" title="Remove feed">×</button>';
    el.querySelector("b").textContent = f.name || "(بلا اسم)";
    el.querySelector("span.url").textContent = f.url || "";
    el.querySelector("span.st").textContent = when + (f.last_new_count ? " · " + f.last_new_count + " جديد" : "");
    el.querySelector("button.rss-x").addEventListener("click", function () {
      call("rssRemove", { url: f.url })
        .then(function () {
          toast("تم حذف الخلاصة", "g");
          refreshRss();
        })
        .catch(function (e) {
          toast("تعذّر الحذف: " + (e && e.message ? e.message : e), "err");
        });
    });
    return el;
  }

  function renderFeeds(feeds) {
    var host = byId("rssFeeds");
    if (!host) return;
    host.innerHTML = "";
    if (!feeds || !feeds.length) {
      host.appendChild(note("لا توجد خلاصات محفوظة في المحرك. أضف رابط RSS تحت."));
      return;
    }
    feeds.forEach(function (f) {
      host.appendChild(feedRow(f));
    });
  }

  function renderRules(rules) {
    var host = byId("rssRules");
    if (!host || !Array.isArray(rules)) return;
    host.innerHTML = "";
    if (!rules.length) {
      host.appendChild(note("لا توجد قواعد تنزيل تلقائي بعد."));
      return;
    }
    rules.forEach(function (r) {
      var el = document.createElement("div");
      el.className = "rule";
      el.innerHTML = '<div class="rh"><b></b><span class="chip static"></span><button class="rss-x" title="Remove rule">×</button></div>';
      el.querySelector("b").textContent = r.name || r.title || r.id || "(قاعدة)";
      var feed = r.feed || r.feedUrl || r.feed_url || "";
      el.querySelector(".chip").textContent = feed ? "feed: " + feed : "—";
      var id = r.id || r.name;
      el.querySelector("button.rss-x").addEventListener("click", function () {
        call("rssRulesRemove", { id: id })
          .then(function () {
            toast("تم حذف القاعدة", "g");
            refreshRss();
          })
          .catch(function (e) {
            toast("تعذّر حذف القاعدة: " + (e && e.message ? e.message : e), "err");
          });
      });
      host.appendChild(el);
    });
  }

  function refreshRss() {
    return call("rssList", {})
      .then(function (d) {
        renderFeeds(d && d.feeds ? d.feeds : []);
      })
      .catch(function (e) {
        toast("تعذّر قراءة الخلاصات من المحرك: " + (e && e.message ? e.message : e), "err");
      })
      .then(function () {
        return call("rssRulesList", {})
          .then(function (d) {
            var rules = d && (d.rules || d.items) ? d.rules || d.items : Array.isArray(d) ? d : [];
            renderRules(rules);
          })
          .catch(function () {
            var host = byId("rssRules");
            if (host) {
              host.innerHTML = "";
              host.appendChild(note("قواعد RSS غير متاحة من المحرك الآن."));
            }
          });
      });
  }

  function wireRss() {
    var add = byId("rssAddFeed");
    var input = byId("rssFeedUrl");
    if (add && input) {
      add.addEventListener("click", function (ev) {
        ev.preventDefault();
        var url = (input.value || "").trim();
        if (!/^https?:\/\//i.test(url)) {
          toast("رابط الخلاصة لازم يبدأ بـ http أو https", "warn");
          return;
        }
        add.disabled = true;
        call("rssAdd", { url: url, name: "" })
          .then(function () {
            input.value = "";
            toast("تمت إضافة الخلاصة", "g");
            refreshRss();
          })
          .catch(function (e) {
            toast("تعذّرت الإضافة: " + (e && e.message ? e.message : e), "err");
          })
          .then(function () {
            add.disabled = false;
          });
      });
    }
    var check = byId("rssCheckNow");
    if (check) {
      check.addEventListener("click", function (ev) {
        ev.preventDefault();
        check.disabled = true;
        call("rssRefresh", {})
          .then(function () {
            toast("تم فحص الخلاصات", "g");
            refreshRss();
          })
          .catch(function (e) {
            toast("تعذّر الفحص: " + (e && e.message ? e.message : e), "err");
          })
          .then(function () {
            check.disabled = false;
          });
      });
    }
  }

  /* =====================  Pair wizard  ===================== */
  /* There is no pairing RPC in the engine (no pair-* method in dispatch_rpc).
   * What DOES exist is the bridge token the browser extension uses. So the
   * wizard shows the real token file and a real regenerate action, and states
   * plainly that QR pairing has no engine support yet. */

  function wirePairWizard() {
    var code = byId("pwCode");
    if (!code) return;
    code.textContent = "—";
    code.title = "لا يوجد RPC للمزامنة في المحرك";
    var wrap = code.parentElement;
    if (!wrap || wrap.querySelector(".a72-pair-note")) return;
    wrap.appendChild(
      note(
        "المحرك لا يوفّر أي method للمزامنة (لا يوجد أي method اسمه يبدأ بـ pair في dispatch_rpc)، فالرمز/الـQR هنا غير موصول بأي شيء حقيقي. " +
          "اللي بيشتغل فعلًا هو توكن الجسر اللي الإضافة بتستخدمه: تقدر تجدده من الزر تحت (bridgeRegenerate)."
      )
    );
    var btn = document.createElement("button");
    btn.className = "btn gho sm a72-pair-note";
    btn.textContent = "تجديد توكن الجسر";
    btn.style.marginTop = "6px";
    btn.addEventListener("click", function () {
      btn.disabled = true;
      call("bridgeRegenerate", {})
        .then(function (d) {
          var p = d && d.tokenFile ? d.tokenFile : "—";
          code.textContent = p;
          toast("تم تجديد التوكن — أعد تشغيل الجسر ليُستخدم", "g");
        })
        .catch(function (e) {
          toast("تعذّر التجديد: " + (e && e.message ? e.message : e), "err");
        })
        .then(function () {
          btn.disabled = false;
        });
    });
    wrap.appendChild(btn);
  }

  /* =====================  open hooks  ===================== */
  document.addEventListener(
    "click",
    function (e) {
      var t = e.target;
      if (!t || !t.closest) return;
      if (t.closest('[data-open="stats"]') || t.closest('[data-shot="stats"]')) setTimeout(refreshStats, 80);
      else if (t.closest('[data-open="torrentdetails"]')) setTimeout(refreshTorrentDetails, 80);
      else if (t.closest('[data-open="pairwizard"]')) setTimeout(wirePairWizard, 80);
      else if (t.closest('[data-set="rss"]')) setTimeout(refreshRss, 120);
      else if (t.closest('[data-open="about"]')) setTimeout(wireTools, 80);
    },
    true
  );

  /* selection id, used to pick the torrent job the details screen shows */
  document.addEventListener(
    "mousedown",
    function (e) {
      var r = e.target && e.target.closest ? e.target.closest("[data-id]") : null;
      if (r) window.__a72sel = r.getAttribute("data-id");
    },
    true
  );

  /* Browser integration — the extension the app ships (v2.18.3).
   * Two real actions and nothing invented: copy the package where the user can see it,
   * and open the folder it ships in. Both come back with the actual path. */
  function wireExtension() {
    var copyBtn = byId("a72ExtCopy"),
      openBtn = byId("a72ExtOpen"),
      pathNode = byId("a72ExtPath");
    if (!copyBtn && !openBtn) return;
    call("extensionInfo", {})
      .then(function (info) {
        if (!pathNode || !info) return;
        pathNode.textContent = info.chrome || info.root || "—";
        pathNode.title = "Connector " + (info.version || "?") + " — " + (info.root || "");
      })
      .catch(function (e) {
        if (pathNode) pathNode.textContent = "— (" + e.message + ")";
      });
    if (copyBtn)
      copyBtn.addEventListener("click", function () {
        copyBtn.disabled = true;
        call("copyExtension", { browser: "chrome" })
          .then(function (r) {
            toast("تم نسخ الإكستنشن إلى " + r.path + " (" + r.files + " ملفاً)", "g");
          })
          .catch(function (e) {
            toast("تعذّر نسخ الإكستنشن: " + e.message, "err");
          })
          .then(function () {
            copyBtn.disabled = false;
          });
      });
    if (openBtn)
      openBtn.addEventListener("click", function () {
        call("openExtensionFolder", { browser: "chrome" })
          .then(function (r) {
            toast("فتحت مجلد الإكستنشن: " + r.path, "g");
          })
          .catch(function (e) {
            toast("تعذّر فتح المجلد: " + e.message, "err");
          });
      });
  }

  /* The About row for the video downloader printed a staged "installed
   * stable@2026.10.30" whatever the machine actually had. ytDlpStatus is the engine's own
   * detection — it names the binary it found and its version, or says why nothing is
   * there. The row is painted from that answer, and when nothing is installed the same
   * row offers the engine's own checksum-verified install instead of pretending. */
  function wireTools() {
    var state = byId("updState-ytdlp");
    if (!state) return Promise.resolve();
    var install = byId("updInstall-ytdlp");
    var ffState = byId("updState-ffmpeg");
    function paintOne(t, row, chip) {
      if (!row) return;
      if (t.available) {
        row.textContent = (t.version ? t.version + " \u00b7 " : "") + (t.path || t.source || "");
        row.title = "source: " + (t.source || "?");
      } else {
        row.textContent = "\u063a\u064a\u0631 \u0645\u062b\u0628\u0651\u062a \u2014 " +
          (t.reason || "not installed in this environment");
        row.title = t.reason || "";
      }
      if (chip) {
        chip.textContent = (t.name || "?") + " " + (t.available ? t.version || "\u2713" : "\u2014");
        chip.title = t.available ? t.path || "" : t.reason || "";
      }
    }
    function paint(s) {
      var t = (s && s.ytDlp) || {};
      paintOne(t, state, byId("vchip-ytdlp"));
      paintOne((s && s.ffmpeg) || {}, ffState, byId("vchip-ffmpeg"));
      if (install) install.style.display = t.available ? "none" : "";
    }
    if (install && !install.__a72wired) {
      install.__a72wired = true;
      install.addEventListener("click", function () {
        install.disabled = true;
        toast("\u062c\u0627\u0631\u064d \u062a\u062b\u0628\u064a\u062a yt-dlp \u0645\u0646 \u0627\u0644\u0625\u0635\u062f\u0627\u0631 \u0627\u0644\u0631\u0633\u0645\u064a\u2026", "ok");
        call("ytDlpInstall", {})
          .then(function (r) {
            toast("\u062a\u0645 \u062a\u062b\u0628\u064a\u062a yt-dlp \u2014 " + ((r && (r.path || r.version)) || "ok"), "ok");
            return refresh();
          })
          .catch(function (e) {
            toast("\u062a\u0639\u0630\u0651\u0631 \u062a\u062b\u0628\u064a\u062a yt-dlp: " + (e && e.message ? e.message : e), "err");
          })
          .then(function () {
            install.disabled = false;
          });
      });
    }
    function refresh() {
      return call("ytDlpStatus", {})
        .then(paint)
        .catch(function (e) {
          state.textContent = "\u062a\u0639\u0630\u0651\u0631 \u0642\u0631\u0627\u0621\u0629 \u0627\u0644\u062d\u0627\u0644\u0629: " + (e && e.message ? e.message : e);
        });
    }
    return refresh();
  }

  function boot() {
    wireStatsReset();
    wireRss();
    wireExtension();
    wireTools();
    if (A72 && typeof A72.onState === "function") {
      A72.onState(function () {
        /* keep an open Statistics screen live, quietly */
        if (byId("dlg-stats") && byId("dlg-stats").classList.contains("on")) refreshStats();
      });
    }
    console.log("[A72] screen wiring active — stats, torrent details, RSS, pair wizard");
  }

  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", boot);
  else boot();

  window.a72Screens = {
    stats: refreshStats,
    torrentDetails: refreshTorrentDetails,
    rss: refreshRss,
    pair: wirePairWizard,
    extension: wireExtension,
    tools: wireTools
  };
})();
