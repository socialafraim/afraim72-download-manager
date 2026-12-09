/* AFRAIM72 desktop layer — loaded after bridge-real.js (the kit's own adapter).
 *
 * Adds, without touching the kit's markup or its adapter:
 *   - the keyboard shortcuts the IDM comparison ranks high,
 *   - native Windows dialogs through the shell (window.__a72shell),
 *   - the clipboard offer the shell's watcher raises,
 *   - settings backup / restore through real file pickers.
 *
 * In a plain browser window.__a72shell is absent, so every native path degrades
 * to a clear toast instead of doing nothing.
 */
(function () {
  "use strict";

  var shell = window.__a72shell || null;
  var sel = null; // selected download id

  function toast(text, kind) {
    if (typeof window.toast === "function") return window.toast(text, kind || "");
    if (typeof window.a72Toast === "function") return window.a72Toast(text, kind || "");
    console.log("[A72]", text);
  }
  function rpcCall(method, params) {
    if (typeof window.rpc === "function") return window.rpc(method, params || {});
    if (window.A72 && typeof window.A72.rpc === "function") return window.A72.rpc(method, params || {});
    if (window.A72 && typeof window.A72.refresh === "function") return null;
    return null;
  }
  function openDialog(which) {
    var el = document.querySelector('[data-open="' + which + '"]');
    if (el) {
      el.click();
      return true;
    }
    var dlg = document.getElementById("dlg-" + which);
    if (dlg) {
      dlg.classList.add("on");
      return true;
    }
    return false;
  }

  /* ---- selection: the kit's rows carry data-id ---- */
  document.addEventListener(
    "mousedown",
    function (e) {
      var row = e.target && e.target.closest ? e.target.closest("[data-id]") : null;
      if (row) sel = row.getAttribute("data-id");
    },
    true
  );

  function needSel() {
    if (sel) return true;
    toast("اختر تنزيلًا أولًا", "warn");
    return false;
  }

  var KEYMAP = {
    F1: function () {
      openDialog("about") || toast("Help", "i");
    },
    F2: function () {
      openDialog("addurl");
    },
    "ctrl+r": function () {
      if (needSel()) rpcCall("resume", { id: sel });
    },
    "ctrl+s": function () {
      if (needSel()) rpcCall("pause", { id: sel });
    },
    "ctrl+o": function () {
      if (needSel()) rpcCall("openFolder", { id: sel });
    },
    "ctrl+e": function () {
      if (needSel()) rpcCall("openFile", { id: sel });
    },
    "ctrl+c": function () {
      if (!needSel()) return;
      rpcCall("itemMeta", { id: sel });
      var items = (window.A72 && window.A72.adapted && window.A72.adapted()) || [];
      var hit = null;
      for (var i = 0; i < items.length; i++) if (String(items[i].id) === String(sel)) hit = items[i];
      var url = hit && (hit.url || hit.src);
      if (!url) return toast("لا يوجد رابط منسوخ لهذا العنصر", "warn");
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(url).then(
          function () {
            toast("تم نسخ الرابط", "g");
          },
          function () {
            toast("تعذّر النسخ", "err");
          }
        );
      }
    },
    "ctrl+v": function () {
      openDialog("addurl");
      if (!navigator.clipboard || !navigator.clipboard.readText) return;
      navigator.clipboard.readText().then(function (t) {
        var input = document.querySelector("#dlg-addurl input, #dlg-addurl textarea");
        if (input && t) {
          input.value = t;
          input.dispatchEvent(new Event("input", { bubbles: true }));
        }
      });
    },
    "ctrl+a": function () {
      var rows = document.querySelectorAll("[data-id]");
      for (var i = 0; i < rows.length; i++) rows[i].classList.add("sel");
      toast(rows.length + " عنصرًا محددًا", "i");
    },
    "alt+enter": function () {
      if (!needSel()) return;
      if (!openDialog("progress")) toast("خصائص العنصر غير متاحة في هذه الشاشة", "warn");
    },
    delete: function () {
      if (!needSel()) return;
      if (!openDialog("delete")) rpcCall("remove", { id: sel });
    }
  };

  function combo(e) {
    var k = e.key;
    if (k === "Delete") return "delete";
    var low = (k || "").toLowerCase();
    var out = [];
    if (e.ctrlKey) out.push("ctrl");
    if (e.altKey) out.push("alt");
    if (e.shiftKey) out.push("shift");
    if (k && k.indexOf("F") === 0 && k.length <= 3) return k;
    out.push(low);
    return out.join("+");
  }

  document.addEventListener("keydown", function (e) {
    var tag = (e.target && e.target.tagName) || "";
    var typing = tag === "INPUT" || tag === "TEXTAREA" || (e.target && e.target.isContentEditable);
    var comboKey = combo(e);
    if (typing && !/^F\d$/.test(comboKey) && comboKey !== "alt+enter") return;
    var fn = KEYMAP[comboKey];
    if (!fn) return;
    e.preventDefault();
    fn();
  });

  /* ---- clipboard offer raised by the shell's watcher ---- */
  window.a72ClipboardOffer = function (url) {
    var host = document.createElement("div");
    host.style.cssText =
      "position:fixed;right:18px;bottom:18px;z-index:2147483000;background:#fff;border:1px solid #DCE3EF;" +
      "border-radius:12px;box-shadow:0 12px 32px rgba(10,30,65,.18);padding:12px 14px;max-width:420px;" +
      "font:12.5px/1.5 system-ui,Segoe UI,Arial;direction:rtl";
    var label = document.createElement("div");
    label.textContent = "رابط في الحافظة — هل تريد تنزيله؟";
    label.style.cssText = "color:#0A1E41;font-weight:700;margin-bottom:4px";
    var u = document.createElement("div");
    u.textContent = url;
    u.style.cssText = "color:#5A6B87;font-size:11.5px;word-break:break-all;margin-bottom:8px;direction:ltr;text-align:left";
    var add = document.createElement("button");
    add.textContent = "تنزيل";
    add.style.cssText = "background:#1B70DB;color:#fff;border:0;border-radius:8px;padding:6px 14px;font-weight:700;cursor:pointer";
    var no = document.createElement("button");
    no.textContent = "تجاهل";
    no.style.cssText = "background:#EEF3FA;color:#0A1E41;border:0;border-radius:8px;padding:6px 14px;margin-inline-start:8px;cursor:pointer";
    add.onclick = function () {
      rpcCall("add", { url: url, autoStart: true });
      host.remove();
    };
    no.onclick = function () {
      host.remove();
    };
    host.appendChild(label);
    host.appendChild(u);
    host.appendChild(add);
    host.appendChild(no);
    document.body.appendChild(host);
    setTimeout(function () {
      if (host.parentNode) host.remove();
    }, 20000);
  };

  /* ---- native dialogs + settings backup / restore ---- */
  window.a72PickTorrentFile = function () {
    if (!shell) return toast("اختيار الملفات الأصلية متاح في نسخة سطح المكتب", "warn");
    return shell
      .openFiles({
        filters: [{ name: "Torrent", exts: [".torrent"] }],
        multiple: false
      })
      .then(function (paths) {
        if (!paths || !paths.length) return null;
        /* the engine reads the file at this path; a rejection must reach the caller so the
           screen can show why, instead of the click looking like it did nothing */
        return Promise.resolve(rpcCall("torrentAdd", { path: paths[0] })).then(function () {
          return paths[0];
        });
      });
  };

  window.a72PickDownloadsFolder = function () {
    if (!shell) return toast("اختيار المجلد الأصلي متاح في نسخة سطح المكتب", "warn");
    return shell.openFolder({}).then(function (p) {
      if (!p) return null;
      rpcCall("settingsWrite", { patch: { downloads_dir: p } });
      toast("مجلد التنزيل: " + p, "g");
      return p;
    });
  };

  window.a72BackupSettings = function () {
    if (!shell) return toast("نسخ الإعدادات الاحتياطي متاح في نسخة سطح المكتب", "warn");
    return shell
      .saveFile({
        filters: [{ name: "AFRAIM72 settings", exts: [".json"] }],
        defaultName: "afraim72-settings.json"
      })
      .then(function (p) {
        if (!p) return null;
        rpcCall("settingsExport", { path: p });
        toast("تم حفظ نسخة الإعدادات", "g");
        return p;
      });
  };

  window.a72RestoreSettings = function () {
    if (!shell) return toast("استرجاع الإعدادات متاح في نسخة سطح المكتب", "warn");
    return shell
      .openFiles({ filters: [{ name: "AFRAIM72 settings", exts: [".json"] }], multiple: false })
      .then(function (paths) {
        if (!paths || !paths.length) return null;
        rpcCall("settingsRestore", { path: paths[0] });
        toast("تم استرجاع الإعدادات — أعد تحميل الشاشة", "g");
        return paths[0];
      });
  };

  /* ---- shell-owned toggles surfaced to the kit's settings screen ---- */
  window.a72ShellConfig = function () {
    return shell ? shell.config() : Promise.resolve(null);
  };
  window.a72ShellSet = function (patch) {
    return shell ? shell.setConfig(patch) : Promise.resolve(null);
  };
  window.a72Autostart = function (on) {
    return shell ? shell.autostart(on) : Promise.resolve(null);
  };
  window.__a72shellToast = function (text, kind) {
    toast(text, kind);
  };

  console.log("[A72] desktop layer active — shortcuts, native dialogs, clipboard offer");
})();
