(() => {
const {lang: LANG, release: RELEASE_ID, route, view} = document.currentScript.dataset;
// ---- USAGE ------------------------------------------------------------------
//
// WHAT READERS DID, one point per thing, to `POST /api/e` (worker/index.js
// §USAGE). Everything is computed on the device, so this is the only way the
// site learns whether a visit produced a result. docs/ANALYTICS.md.

/// THE LIVE SITE, and the desktop shell that serves the same files. A dev
/// server or a check (127.0.0.1) is neither, so no test ever reaches a live
/// store — the short-link store and this one both ask here.
const LIVE_ORIGIN = "https://wfsim.app";
const LIVE_HOSTS = ["wfsim.app", "cn.wfsim.app", "wfsim.localhost"];
const liveSiteBase = () => location.hostname === "cn.wfsim.app" || location.origin === LIVE_ORIGIN ? "" : LIVE_ORIGIN;

/// A random id per browser, and nothing else about the reader. Clearable like
/// every other `wfsim-*` key; a browser that cannot store one gets one per page.
/// AN ID LIVES 13 MONTHS (`USAGE_CID_DAYS`), the ceiling audience measurement
/// may keep one without asking (docs/ANALYTICS.md §Rules): the day it was made
/// is kept beside it, and an id older than that is replaced.
const USAGE_CID = "wfsim-cid";
const USAGE_CID_BORN = "wfsim-cid-born";
const USAGE_CID_DAYS = 395;
let usageCid = null;
function usageVisitor() {
  if (usageCid) return usageCid;
  const today = new Date().toISOString().slice(0, 10);
  let born = null;
  try { usageCid = localStorage.getItem(USAGE_CID); born = localStorage.getItem(USAGE_CID_BORN); } catch (_) { /* private mode */ }
  const old = born && Date.parse(today) - Date.parse(born) > USAGE_CID_DAYS * 86400000;
  if (!/^[0-9a-f]{32}$/.test(usageCid || "") || old) return usageNewVisitor();
  // AN ID MADE BEFORE ITS DAY WAS KEPT starts its 13 months now.
  if (!born) { try { localStorage.setItem(USAGE_CID_BORN, today); } catch (_) { /* per page */ } }
  return usageCid;
}
function usageNewVisitor() {
  const b = crypto.getRandomValues(new Uint8Array(16));
  usageCid = Array.from(b, (x) => x.toString(16).padStart(2, "0")).join("");
  try {
    localStorage.setItem(USAGE_CID, usageCid);
    localStorage.setItem(USAGE_CID_BORN, new Date().toISOString().slice(0, 10));
  } catch (_) { /* per page, then */ }
  return usageCid;
}

/// THE READER'S OWN SWITCH, on /support beside what is counted. Browser storage,
/// so a browser that cannot keep it is counted — and says so by showing the id.
const USAGE_OFF = "wfsim-usage-off";
const usageOff = () => { try { return localStorage.getItem(USAGE_OFF) === "1"; } catch (_) { return false; } };

/// ONCE PER (event, subject) PER PAGE LOAD. A point says a reader got this far
/// with this thing, not how many times: forty edits to one build are one build.
const usageSent = new Set();

/// PASSIVE LIFECYCLE POINTS A FRAMED PANE MUST NOT REPEAT: the parent page
/// already reports its own boot, view, device, engine and account state.
/// Active edits and real errors inside a framed pane still send.
const EMBED_SKIP = new Set([
  "app.boot", "app.view", "app.device", "app.usable",
  "app.longtask", "app.blocking", "app.interaction",
  "view.weapon", "view.warframe", "view.companion", "view.mod", "view.arcane",
  "engine.ready", "account.state", "presets.saved", "road.probe",
]);

function usageSend(event, subject, n, route) {
  try {
    if (!LIVE_HOSTS.includes(location.hostname)) return;
    if (typeof EMBED !== "undefined" && EMBED && EMBED_SKIP.has(event)) return;
    // A reader who has asked not to be tracked is not.
    if (navigator.globalPrivacyControl || navigator.doNotTrack === "1" || usageOff()) return;
    // A PAGE THE BROWSER RENDERS AHEAD, in case it is opened, is not yet a
    // visit: the point waits for the reader to actually arrive.
    if (document.prerendering) {
      document.addEventListener("prerenderingchange", () => usageSend(event, subject, n, route), { once: true });
      return;
    }
    const key = `${event}\n${subject}`;
    if (usageSent.has(key)) return;
    usageSent.add(key);
    const seg = route ?? (location.pathname.split("/")[1] || "");
    const point = {
      v: 1, e: event, cid: usageVisitor(), subject: subject || "",
      route: !seg ? "home" : /^[a-z0-9_-]{1,32}$/.test(seg) ? seg : "other",
      lang: typeof LANG === "string" ? LANG : "en",
      shell: window.__WFSIM_DESKTOP__ ? "desktop" : "web",
      release: RELEASE_ID,
      ...(typeof n === "number" ? { n } : {}),
    };
    const at = liveSiteBase();
    fetch(`${at}/api/e`, { method: "POST", body: JSON.stringify(point), keepalive: true })
      .catch(() => {});
  } catch (_) { /* never the page's problem */ }
}


function countView() {
  if (document.prerendering || document.visibilityState !== "visible") return;
  document.removeEventListener("visibilitychange", countView);
  document.removeEventListener("prerenderingchange", countView);
  if (!document.documentElement.hasAttribute("data-language-redirect")) usageSend("app.view", view, undefined, route);
}
document.addEventListener("visibilitychange", countView);
document.addEventListener("prerenderingchange", countView);
countView();
})();
