/*!
 * AFRAIM72 Connector 2.6 — linkFilter (R7-1, S-21, comparison row 48/ADD)
 * Pure decision module: which browser downloads the extension offers to AFRAIM72.
 *
 * Least-privilege contract (owner D12/B5, verbatim constraints):
 *   - NO <all_urls> ever: the feature rides the manifest's existing activeTab +
 *     optional_host_permissions shape; the downloads API here is read-only.
 *   - Per-site opt-in JOIN: the default mode is a whitelist — a site that never
 *     joined is never intercepted (named reason), and the FEATURE defaults off.
 *   - Honest refusals: every non-intercepted decision carries a named reason so the
 *     popup can show exactly why a download was left alone.
 *
 * This file is dependency-free and environment-agnostic (UMD): the service worker
 * loads it via importScripts(), the MV2 page via <script>, the node test suite via
 * require() — one identical implementation, zero drift between the three.
 */
(function (root, factory) {
  if (typeof module === "object" && module.exports) module.exports = factory();
  else root.a72LinkFilter = factory();
})(typeof self !== "undefined" ? self : this, function () {
  "use strict";

  // Opt-in defaults: nothing is intercepted until the user enables and joins sites.
  const DEFAULTS = {
    enabled: false,
    mode: "whitelist", // "whitelist" = per-site join (owner's opt-in rule); "blacklist" = all but refused hosts
    whitelist: [],
    blacklist: [],
    types: [], // lowercased extensions without dots; empty = every type
  };

  // sanitize one host/entry: lowercase, strip scheme/path/port, keep bare hostname
  function cleanEntry(s) {
    if (typeof s !== "string") return null;
    let v = s.trim().toLowerCase();
    if (!v) return null;
    v = v.replace(/^[a-z][a-z0-9+.-]*:\/\//, ""); // scheme
    v = v.split("/")[0].split("?")[0].split("#")[0]; // path/query/fragment
    v = v.split("@").pop() || v; // userinfo
    v = v.split(":")[0]; // port
    v = v.replace(/^\.+|\.+$/g, ""); // leading/trailing dots are paste noise
    if (!/^[a-z0-9.-]+$/.test(v)) return null; // hostname chars only
    // a joinable site is a DOMAIN (contains a dot) — or the explicit loopback name;
    // a stray ".jpj" paste (an extension, not a host) is dropped here, named in tests
    if (!v.includes(".") && v !== "localhost") return null;
    return v;
  }

  // sanitize one extension: lowercase, no leading dot, filename-safe
  function cleanType(s) {
    if (typeof s !== "string") return null;
    let v = s.trim().toLowerCase().replace(/^\.+/, "");
    if (!v || !/^[a-z0-9]{1,16}$/.test(v)) return null;
    return v;
  }

  // storage payload → trusted settings shape (never trust raw storage objects)
  function normalizeSettings(raw) {
    const s = raw && typeof raw === "object" ? raw : {};
    const arr = (v, clean) =>
      Array.isArray(v)
        ? Array.from(
            new Set(
              v
                .map(clean)
                .filter(Boolean)
            )
          ).sort()
        : [];
    return {
      enabled: s.enabled === true,
      mode: s.mode === "whitelist" ? "whitelist" : s.mode === "blacklist" ? "blacklist" : DEFAULTS.mode,
      whitelist: arr(s.whitelist, cleanEntry),
      blacklist: arr(s.blacklist, cleanEntry),
      types: arr(s.types, cleanType),
    };
  }

  function hostOf(u) {
    try {
      return new URL(u).hostname.toLowerCase() || null;
    } catch (_) {
      return null;
    }
  }

  function extOf(u) {
    try {
      const p = new URL(u).pathname;
      const m = p.match(/\.([a-z0-9]{1,16})$/i);
      return m ? m[1].toLowerCase() : null;
    } catch (_) {
      return null;
    }
  }

  // does a joined host cover this hostname? exact, or a subdomain of it
  // (joining example.com covers cdn.example.com — one join, the site's assets too)
  function hostCovers(joined, host) {
    return host === joined || (host.length > joined.length && host.endsWith("." + joined));
  }

  function mimeExt(mime) {
    // a coarse mime → ext map for downloads whose URL carries no extension
    const m = (mime || "").toLowerCase();
    const table = {
      "application/zip": "zip",
      "application/x-zip-compressed": "zip",
      "application/x-rar-compressed": "rar",
      "application/vnd.rar": "rar",
      "application/x-7z-compressed": "7z",
      "application/pdf": "pdf",
      "video/mp4": "mp4",
      "video/x-matroska": "mkv",
      "video/webm": "webm",
      "audio/mpeg": "mp3",
      "image/png": "png",
      "image/jpeg": "jpg",
      "application/octet-stream": "bin",
    };
    return table[m.split(";")[0].trim()] || null;
  }

  /**
   * The decision. Returns { intercept, reason } — a named reason for EVERY
   * non-interception (the popup surfaces it verbatim; never a silent skip).
   */
  function decide(url, mime, rawSettings) {
    const s = normalizeSettings(rawSettings);
    if (!s.enabled) return { intercept: false, reason: "disabled" };
    const host = hostOf(url);
    if (!host) return { intercept: false, reason: "unparseable-url" };
    if (s.mode === "whitelist") {
      const joined = s.whitelist.some((j) => hostCovers(j, host));
      if (!joined) return { intercept: false, reason: "host-not-joined" };
    } else {
      if (s.blacklist.some((j) => hostCovers(j, host)))
        return { intercept: false, reason: "host-blocked" };
    }
    if (s.types.length > 0) {
      const ext = extOf(url) || mimeExt(mime);
      if (!ext || !s.types.includes(ext)) {
        return { intercept: false, reason: "type-not-matched" };
      }
    }
    return { intercept: true, reason: "matched" };
  }

  return { DEFAULTS, normalizeSettings, decide, cleanEntry, cleanType };
});
