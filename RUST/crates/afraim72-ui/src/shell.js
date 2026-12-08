/* AFRAIM72 desktop shell bridge — injected by the tao/wry shell (src/desktop.rs).
 *
 * It is deliberately inert in a plain browser (window.ipc does not exist there),
 * so the SAME web assets run under afraim72-webui and inside the desktop window.
 * Everything here is window plumbing + native dialogs; no download logic.
 */
(function () {
  var ipc = window.ipc || null;
  var seq = 0;
  var waiting = {};

  var shell = {
    available: !!ipc,
    call: function (cmd, args) {
      if (!ipc) return Promise.resolve(null);
      var id = "n" + (++seq);
      return new Promise(function (resolve) {
        waiting[id] = resolve;
        try {
          ipc.postMessage(JSON.stringify({ id: id, cmd: cmd, args: args || {} }));
        } catch (e) {
          delete waiting[id];
          resolve(null);
        }
      });
    },
    resolve: function (id, value) {
      var fn = waiting[id];
      if (fn) {
        delete waiting[id];
        fn(value);
      }
    }
  };
  window.__a72shell = shell;

  function post(cmd, args) {
    shell.call(cmd, args);
  }

  /* ---- window controls: the kit draws its own minimize/maximize/close ---- */
  document.addEventListener(
    "mousedown",
    function (e) {
      var btn = e.target && e.target.closest ? e.target.closest("[data-a72-win]") : null;
      if (!btn) return;
      e.preventDefault();
      e.stopPropagation();
      var action = btn.getAttribute("data-a72-win");
      if (action === "min") post("win.min");
      else if (action === "max") post("win.max");
      else if (action === "close") post("win.close");
    },
    true
  );

  /* ---- drag the frameless window by its own title area ---- */
  document.addEventListener(
    "mousedown",
    function (e) {
      if (e.button !== 0) return;
      var zone = e.target && e.target.closest ? e.target.closest("[data-a72-drag]") : null;
      if (!zone) return;
      if (e.target.closest("button, a, input, select, textarea, [data-a72-win]")) return;
      post("win.drag");
    },
    true
  );

  /* ---- double click the title area = maximize/restore ---- */
  document.addEventListener("dblclick", function (e) {
    var zone = e.target && e.target.closest ? e.target.closest("[data-a72-drag]") : null;
    if (!zone) return;
    if (e.target.closest("button, a, input, select, textarea")) return;
    post("win.max");
  });

  /* ---- resize handles: a frameless window has no OS borders ---- */
  var EDGES = [
    ["n", "left:8px;right:8px;top:0;height:6px;cursor:ns-resize"],
    ["s", "left:8px;right:8px;bottom:0;height:6px;cursor:ns-resize"],
    ["w", "top:8px;bottom:8px;left:0;width:6px;cursor:ew-resize"],
    ["e", "top:8px;bottom:8px;right:0;width:6px;cursor:ew-resize"],
    ["nw", "left:0;top:0;width:10px;height:10px;cursor:nwse-resize"],
    ["ne", "right:0;top:0;width:10px;height:10px;cursor:nesw-resize"],
    ["sw", "left:0;bottom:0;width:10px;height:10px;cursor:nesw-resize"],
    ["se", "right:0;bottom:0;width:10px;height:10px;cursor:nwse-resize"]
  ];

  function mountResize() {
    if (!ipc || document.getElementById("a72-resize-layer")) return;
    var layer = document.createElement("div");
    layer.id = "a72-resize-layer";
    layer.style.cssText =
      "position:fixed;inset:0;pointer-events:none;z-index:2147483647";
    EDGES.forEach(function (pair) {
      var d = document.createElement("div");
      d.setAttribute("data-a72-resize", pair[0]);
      d.style.cssText = "position:absolute;pointer-events:auto;" + pair[1];
      d.addEventListener("mousedown", function (e) {
        if (e.button !== 0) return;
        e.preventDefault();
        post("win.resize", { dir: pair[0] });
      });
      layer.appendChild(d);
    });
    document.body.appendChild(layer);
  }

  /* ---- clipboard offer: the shell watched the Windows clipboard ---- */
  shell.clipboard = function (url) {
    try {
      if (typeof window.a72ClipboardOffer === "function") {
        window.a72ClipboardOffer(url);
        return;
      }
      if (typeof window.toast === "function") {
        window.toast("رابط في الحافظة: " + url, "i");
        return;
      }
    } catch (e) {
      /* never let a toast break the app */
    }
  };

  /* ---- native dialogs, for the page ---- */
  shell.openFiles = function (opts) {
    opts = opts || {};
    return shell.call("dialog.openFiles", {
      filters: opts.filters || [],
      start: opts.start || null,
      multiple: !!opts.multiple
    });
  };
  shell.openFolder = function (opts) {
    opts = opts || {};
    return shell.call("dialog.openFolder", { start: opts.start || null });
  };
  shell.saveFile = function (opts) {
    opts = opts || {};
    return shell.call("dialog.saveFile", {
      filters: opts.filters || [],
      start: opts.start || null,
      defaultName: opts.defaultName || null
    });
  };
  shell.config = function () {
    return shell.call("shell.config");
  };
  shell.setConfig = function (patch) {
    return shell.call("shell.setConfig", patch || {});
  };
  shell.autostart = function (on) {
    return shell.call("autostart.set", { on: !!on });
  };

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", mountResize);
  } else {
    mountResize();
  }
})();
