/*!
 * R7-1 (S-21) — link_filter.js pure unit tests (node:test, zero dependencies).
 * Run: node --test 14-EXTENSION-2.6.0/tests/
 * The same file the service worker imports is what these tests exercise (the UMD
 * bridge makes that identity literal — one implementation, no test-only copy).
 */
"use strict";

const test = require("node:test");
const assert = require("node:assert/strict");
const path = require("node:path");
const f = require(path.join(__dirname, "..", "chrome", "link_filter.js"));

test("defaults are opt-in: nothing is intercepted before the user enables the feature", () => {
  const d = f.DEFAULTS;
  assert.equal(d.enabled, false);
  assert.equal(d.mode, "whitelist");
  const r = f.decide("https://site.test/file.zip", "", d);
  assert.equal(r.intercept, false);
  assert.equal(r.reason, "disabled");
});

test("whitelist mode: a joined site is intercepted, an unjoined one is refused BY NAME", () => {
  const s = f.normalizeSettings({ enabled: true, mode: "whitelist", whitelist: ["example.com"] });
  assert.equal(f.decide("https://example.com/a/setup.exe", "", s).intercept, true);
  assert.equal(f.decide("https://example.com/a/setup.exe", "", s).reason, "matched");
  const refused = f.decide("https://other.test/file.zip", "", s);
  assert.equal(refused.intercept, false);
  assert.equal(refused.reason, "host-not-joined");
  // a join covers the site's subdomains (one join, the site's assets too)
  assert.equal(f.decide("https://cdn.example.com/f/file.zip", "", s).intercept, true);
  // a longer name that merely ENDS with the joined host is NOT covered
  assert.equal(f.decide("https://notexample.com/f/file.zip", "", s).reason, "host-not-joined");
});

test("blacklist mode: everything except the refused hosts", () => {
  const s = f.normalizeSettings({ enabled: true, mode: "blacklist", blacklist: ["ads.test"] });
  assert.equal(f.decide("https://ok.test/f.zip", "", s).intercept, true);
  assert.equal(f.decide("https://ads.test/f.zip", "", s).reason, "host-blocked");
  assert.equal(f.decide("https://cdn.ads.test/f.zip", "", s).reason, "host-blocked");
});

test("types: an empty list means every type; a non-empty list needs a real match (ext or mime)", () => {
  const s = f.normalizeSettings({ enabled: true, mode: "blacklist", types: ["exe", "zip", "mp4"] });
  assert.equal(f.decide("https://h.test/a/setup.exe", "", s).intercept, true);
  assert.equal(f.decide("https://h.test/a/setup.EXE?x=1", "", s).intercept, true);
  assert.equal(f.decide("https://h.test/movie.mp4", "", s).intercept, true);
  const miss = f.decide("https://h.test/page.html", "text/html", s);
  assert.equal(miss.reason, "type-not-matched");
  // no URL extension → the mime maps onto a type (application/zip → zip)
  assert.equal(f.decide("https://h.test/getfile?id=9", "application/zip", s).intercept, true);
  // no ext and an unmapped mime → refused, never guessed
  assert.equal(f.decide("https://h.test/getfile?id=9", "application/x-unknown", s).reason, "type-not-matched");
});

test("normalizeSettings sanitizes hostile storage shapes (never trusts raw objects)", () => {
  const s = f.normalizeSettings({
    enabled: "yes", // truthiness games → boolean only via === true
    mode: "chaos",
    whitelist: ["HTTPS://Example.com/path", ".JPJ", "sub.EXAMPLE.com", 42, ""],
    types: [".EXE", "mp3", "toolongextension17", ""],
  });
  assert.equal(s.enabled, false);
  assert.equal(s.mode, "whitelist", "an unknown mode falls back to the opt-in join");
  assert.deepEqual(s.whitelist, ["example.com", "sub.example.com"]);
  assert.deepEqual(s.types, ["exe", "mp3"]);
  assert.equal(f.normalizeSettings(null).enabled, false);
  assert.equal(f.normalizeSettings(undefined).mode, "whitelist");
});

test("unparseable urls are refused by name, never intercepted", () => {
  const s = f.normalizeSettings({ enabled: true, mode: "blacklist" });
  assert.equal(f.decide("not a url", "", s).reason, "unparseable-url");
  assert.equal(f.decide("", "", s).reason, "unparseable-url");
});
