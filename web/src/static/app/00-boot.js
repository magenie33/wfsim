// SPDX-License-Identifier: AGPL-3.0-or-later
// WFSim build configurator — PURE CONFIG. Modules: Mods / Arcane / Evolution /
// Element; each weapon enables only the ones it has. Data from /api/meta;
// official polarity icons from the wiki, art from DE's Public Export.

const $ = (id) => document.getElementById(id);
const BOARD_ORIGIN = location.hostname === "cn.wfsim.app" ? "" : "https://cdn.wfsim.app";
/// A SIGNAL THAT ABORTS AFTER `ms`, for every fetch with a clock. Never
/// `AbortSignal.timeout` bare: it is Chrome 103 / Safari 16, and an older phone
/// threw on it during boot, which the page reports as "could not start".
const timeoutSignal = (ms) => {
  if (AbortSignal.timeout) return AbortSignal.timeout(ms);
  const c = new AbortController();
  setTimeout(() => c.abort(), ms);
  return c.signal;
};
/// A UNIQUE CLIENT ID (RFC 4122 v4 when Web Crypto is available). Never
/// `crypto.randomUUID` bare: it requires a secure context and newer WebViews
/// (Safari 15.4+), and threw in older mobile/embedded browsers.
function randomId() {
  if (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function") return crypto.randomUUID();
  if (typeof crypto !== "undefined" && typeof crypto.getRandomValues === "function") {
    const b = new Uint8Array(16);
    crypto.getRandomValues(b);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    const h = [...b].map((x) => x.toString(16).padStart(2, "0")).join("");
    return `${h.slice(0, 8)}-${h.slice(8, 12)}-${h.slice(12, 16)}-${h.slice(16, 20)}-${h.slice(20)}`;
  }
  return Date.now().toString(36) + "-" + Math.random().toString(36).slice(2) + "-" + Math.random().toString(36).slice(2);
}
/// AN INPUT METHOD IS COMPOSING (pinyin before its characters are picked).
/// A box that redraws itself must wait for `onTyped`, and an Enter or Esc
/// during it picks or cancels a candidate — never the page's own action.
const imeComposing = (e) => e.isComposing || e.keyCode === 229;
/// TYPED TEXT, once an input method has committed it: a handler that redraws
/// the box under a composition kills it, and nothing Chinese can be typed.
function onTyped(el, fn) {
  el.addEventListener("input", (e) => { if (!e.isComposing) fn(e); });
  el.addEventListener("compositionend", fn);
}
/// A SHORT SHARE LINK'S ID, taken off the address BEFORE anything reads it:
/// `/weapons/<name>/s/<id>` becomes the weapon's own path, so boot, the router
/// and the board all see an ordinary weapon page, and `route` lands the build
/// the id names (`30-share.js`). A signed link carries one more segment, the
/// signature, which names who shared it.
let SHORT_SHARE_SIG = null;
let SHORT_SHARE_ID = (() => {
  const m = location.pathname.match(/^((?:\/(?:zh|tc|pt|es|ja|ko|ru))?\/weapons\/[^/]+)\/s\/([0-9A-Za-z]{10})(?:\/([0-9A-Za-z]{8}))?\/?$/);
  if (!m) return null;
  history.replaceState(null, "", m[1]);
  SHORT_SHARE_SIG = m[3] || null;
  return m[2];
})();
/// A PAGE INSIDE A PAGE: the weapon's wielder block frames the Warframe and
/// Operator pages themselves, so the module is edited by its own code over its
/// own stored builds. `?embed` drops the shell's chrome and nothing else.
const EMBED = new URLSearchParams(location.search).has("embed");
if (EMBED) document.documentElement.classList.add("embed");
/// A FRAME SIZES ITSELF TO ITS PAGE: it tells whoever holds it how tall it is
/// (`iframe.wld-frame`), so the pane grows with what is edited in it and never
/// scrolls inside a scroll. Nested frames chain the same way, each to its parent.
if (EMBED && window.parent !== window) {
  let told = 0;
  const tell = () => {
    const h = Math.ceil(document.documentElement.getBoundingClientRect().height);
    if (Math.abs(h - told) > 2) { told = h; window.parent.postMessage({ wfsim: "height", h }, location.origin); }
  };
  addEventListener("load", () => new ResizeObserver(tell).observe(document.body));
}
addEventListener("message", (e) => {
  if (e.origin !== location.origin || !e.data || e.data.wfsim !== "height") return;
  for (const f of document.querySelectorAll("iframe.wld-frame")) {
    if (f.contentWindow === e.source) f.style.height = `${Math.max(240, e.data.h)}px`;
  }
});
// WHICH BUILD THIS FILE IS. `scripts/build_site_app.py` replaces the literal;
// the dev server ships `dev`, which is the right answer there.
//
// IT IS A DIGEST OF THE SERVED SOURCES AND NOTHING ELSE — no commit, no clock.
// The question `checkBuildMatches` asks is "is this page's markup the markup
// this script expects", so the token has to move when `app.js` or `index.html`
// moves and STAY STILL otherwise. It is stamped into all 386 prerendered pages,
// and anything volatile in it rewrites every one of them on every build: a
// clock did it once per run, a commit sha does it once per commit, and both
// bury the diffs that matter under 386 identical one-line changes.
const BUILD_ID = "dev";
// …AND WHICH COMMIT, for a human reading the footer. It is NOT part of the
// guard and never goes into the HTML: it changes on every commit, including the
// ones that touch nothing this page serves. Drawn at boot instead.
const BUILD_SHA = "dev";
/// …AND WHICH RELEASE — the one identifier that is comparable ACROSS SHELLS.
///
/// `BUILD_ID` covers this file and the markup; a release covers the engine
/// module too, which is where two clients disagreeing about a NUMBER actually
/// differ. When a reader says "the desktop gives me something else", this is
/// the string that answers it, so every shell prints it — docs/DISTRIBUTION.md.
const RELEASE_ID = "dev";
/// …AND WHICH ENGINE: a digest of the code and data a number is computed from
/// (`engine_id` in the site build), which two results must share to be compared
/// run by run. Translations are not in it. The dev server's is `dev`.
const ENGINE_ID = "dev";

/// WHAT THIS REPOSITORY HOLDS, COUNTED BY THE BUILD.
///
/// `/support` is the one page on this site that asks for something, and it was
/// the one page with no number on it: "the domain, Cloudflare, time" is three
/// nouns, and every other page here refuses to make a claim a reader cannot
/// check. The counts below are that claim in this project's own currency —
/// tests, browser checks, in-game measurements, commits — and they are COUNTED
/// rather than typed, because a figure somebody has to remember to update is a
/// figure that is wrong within a week.
///
/// WHAT IS NOT HERE is anything the page can count for itself: the roster is
/// `META.weapons`, the pools are `META.mod_pools`, the board is `BOARD`. Those
/// need no build step at all and are right on the dev server too.
///
/// `null` on the dev server, the same rule `BUILD_ID` follows: a page that was
/// not generated by the site build has nothing honest to say here, so it says
/// nothing rather than a stale literal.
const PROJECT_FACTS = null;
/// THE HTML AND THIS FILE MUST BE THE SAME BUILD.
///
/// They are deployed as separate files and cached separately, so a browser can
/// hold an old `index.html` and a new `app.js` — and then the app looks for
/// markup the page it is running in has never had, which surfaces as "WFSim
/// could not start" over a stack nobody can act on.
///
/// TRUNCATION IS RULED OUT as the other suspect: `<script src="/app.js">` is
/// the last line of the document, so an app.js that RAN is one whose whole page
/// was parsed.
///
/// ONE reload, carrying the query with it — a share link is `?b=<code>` and
/// dropping it would turn a stale page into a lost build. If the reload comes
/// back stale too, say so plainly rather than looping.
/// IT THROWS RATHER THAN RETURNING FALSE, and that is not a style choice: an
/// `init` that RETURNS resolves, and the `.then` on it marks the boot ready and
/// REMOVES the banner — so a message written here would be wiped by the very
/// success path it is meant to replace. Caught while proving this bites.
let bootReported = false;
function checkBuildMatches() {
  const el = document.getElementById("build-stamp");
  const page = el ? (el.textContent || "").trim() : "";
  if (BUILD_ID === "dev" || !page || page === "dev" || page === BUILD_ID) return;
  const url = new URL(location.href);
  if (url.searchParams.get("_v") === BUILD_ID) {
    // A FRESH FETCH CAME BACK STALE TOO. Reloading again would loop, so this is
    // where it stops and says something a reader can act on.
    if (window.__wfsimBootFailed) {
      bootReported = true;
      window.__wfsimBootFailed(
        "This page is cached from an older version. Clear the site data and reload. / 本页是旧版本的缓存，请清除站点数据后刷新。",
        `page ${page}, script ${BUILD_ID}`,
      );
    }
    throw new Error(`stale page: ${page} vs ${BUILD_ID}`);
  }
  url.searchParams.set("_v", BUILD_ID);
  location.replace(url.toString());
  throw new Error("reloading for a page from this build");
}
// THE dropdown's registry. Declared here rather than beside the rest of the
// component because the topbar's language control is drawn by an IIFE that
// runs at load — a `const` further down the file is in its temporal dead zone
// at that moment, which is a ReferenceError rather than an ordering nit.
const DD_SEARCH_MIN = 6;
const ddReg = new Map();
// Transport mode (docs/WASM.md phase 4): the static wasm deployment's
// index.html sets window.WFSIM_WASM = true — then a Web Worker owns the
// wasm engine and api() below is worker RPC. Unset (the native server),
// api() is plain fetch.
const WASM = !!window.WFSIM_WASM;
// Art is SAME-ORIGIN in both deployments: the native server reads
// web/cache/img/, and the static build derives site/img/ from it
// (build_site_app.py `ship_art`). Hotlinking the CDN instead 301s to
// raw.githubusercontent.com — unreliable to blocked from mainland China, which
// is where the players are.
//
// `wiki:` (data/assets.yaml) marks a file the CDN does not carry; it changes
// where the BUILD fetches from, not where the page asks — the cache holds it
// under its bare name like everything else.
//
// `.webp` IS APPENDED, NOT SUBSTITUTED — `Sobek.png.webp` — because six names
// in this cache differ only by extension for different pictures (`Sobek.png`
// is the shotgun, `Sobek.jpg` is Shattering Justice). `ship_art` derives that
// name and `img_response` strips it back.
const IMG = (name) => headlessImg(name);
// Polarity icons are vendored locally (pol/, shipped with both deployments)
// — no more slow wiki 302 redirects. Omni (universal) uses the "Any" symbol
// (a PNG); the rest are SVGs. Relative path: the app page sits at "/"
// natively and at "/app/" on the static deployment.
const POL = (p) => `/pol/${p === "Omni" ? "Any" : p}_Pol.${p === "Omni" ? "png" : "svg"}`;

