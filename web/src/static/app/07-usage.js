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

// ---- Application instrumentation ---------------------------------------------
// Timings carry page kinds and durations only; no target, input or event text.
let pageTiming = { started: 0, kind: "boot", usable: null, longest: 0, blocking: 0, interaction: 0 };
let pageTimingTimer = null;
const pageTimingSupport = { longtask: false, event: false };
function flushPageTiming() {
  if (pageTiming.usable === null) return;
  const kind = pageTiming.kind;
  if (pageTimingSupport.longtask) {
    track("app.longtask", kind, Math.round(pageTiming.longest));
    track("app.blocking", kind, Math.round(pageTiming.blocking));
  }
  if (pageTimingSupport.event && pageTiming.interaction) track("app.interaction", kind, Math.round(pageTiming.interaction));
}
function beginPageTiming() {
  flushPageTiming(); clearTimeout(pageTimingTimer);
  const boot = !window.__wfsimReady;
  pageTiming = { started: boot ? 0 : performance.now(), kind: "boot", usable: null,
    longest: boot ? pageTiming.longest : 0, blocking: boot ? pageTiming.blocking : 0, interaction: 0 };
  window.__wfsimPerformance = pageTiming;
}
function markPageUsable(gen) {
  requestAnimationFrame(() => requestAnimationFrame(() => {
    if (!bootRouted || gen !== routeGen || pageTiming.kind === "boot" || pageTiming.usable !== null || document.hidden) return;
    pageTiming.usable = performance.now() - pageTiming.started;
    track("app.usable", pageTiming.kind, Math.round(pageTiming.usable));
    pageTimingTimer = setTimeout(flushPageTiming, 30_000);
  }));
}
if (typeof PerformanceObserver === "function") {
  for (const type of ["longtask", "event"]) {
    try {
      if (PerformanceObserver.supportedEntryTypes && !PerformanceObserver.supportedEntryTypes.includes(type)) continue;
      new PerformanceObserver((list) => {
        for (const entry of list.getEntries()) {
          if (document.hidden || entry.startTime < pageTiming.started) continue;
          if (type === "longtask") {
            pageTiming.longest = Math.max(pageTiming.longest, entry.duration);
            pageTiming.blocking += Math.max(0, entry.duration - 50);
          } else pageTiming.interaction = Math.max(pageTiming.interaction, entry.duration);
        }
      }).observe(type === "event" ? { type, buffered: true, durationThreshold: 16 } : { type, buffered: true });
      pageTimingSupport[type] = true;
    } catch (_) { /* this browser does not report this timing */ }
  }
}
addEventListener("pagehide", flushPageTiming);
addEventListener("visibilitychange", () => { if (document.hidden) flushPageTiming(); else if (pageTiming.usable === null) markPageUsable(routeGen); });

/// /support's "what is counted": this browser's id, and the switch.
function renderUsageNote() {
  const id = $("usage-id"), btn = $("usage-off");
  if (!id || !btn) return;
  id.textContent = usageVisitor();
  btn.textContent = tr(usageOff() ? "count this browser again" : "stop counting this browser");
  btn.onclick = () => {
    try { localStorage.setItem(USAGE_OFF, usageOff() ? "0" : "1"); } catch (_) { /* nothing to keep it in */ }
    renderUsageNote();
  };
  const forget = $("usage-forget"), said = $("usage-forget-said");
  if (!forget || !said) return;
  forget.textContent = tr("delete what is counted under this id");
  forget.onclick = () => usageForget(forget, said);
}

/// DELETE EVERYTHING KEPT UNDER THIS BROWSER'S ID, then take a new one: what
/// is counted next is not tied to what came before. Said inline, never a dialog.
async function usageForget(btn, said) {
  btn.disabled = true;
  said.textContent = "";
  try {
    const at = liveSiteBase();
    const r = await fetch(`${at}/api/e/forget`, { method: "POST", body: JSON.stringify({ cid: usageVisitor() }) });
    if (!r.ok) throw new Error(String(r.status));
    const { deleted } = await r.json();
    usageNewVisitor();
    said.textContent = tr("Deleted {n} records from WFSim's database. This browser has a new id.").replace("{n}", Number(deleted).toLocaleString());
  } catch (_) {
    said.textContent = tr("Could not reach WFSim — nothing was deleted. Try again later.");
  }
  btn.disabled = false;
  renderUsageNote();
}

/// HOW THIS PAGE WAS REACHED, as `app.boot`'s subject: the browser's own
/// navigation type when it is not a fresh one ("reload", "back_forward"), else
/// where the reader came from — "from_site", "direct", or "from_<host>". The
/// referrer's HOST and never its path: which site sent someone, not which page.
/// A reload a new release caused says so (`reloadForRelease`), read once.
const USAGE_ARRIVAL = "wfsim-arrival";
function usageArrival() {
  const nav = (performance.getEntriesByType("navigation")[0] || {}).type || "navigate";
  let told = null;
  try { told = sessionStorage.getItem(USAGE_ARRIVAL); sessionStorage.removeItem(USAGE_ARRIVAL); } catch (_) { /* none */ }
  if (nav === "reload" && /^release_[a-z]+$/.test(told || "")) return told;
  if (nav !== "navigate") return nav.replace(/[^a-z_]/g, "_");
  let host = "";
  try { host = document.referrer ? new URL(document.referrer).hostname : ""; } catch (_) { /* none */ }
  if (!host) return "direct";
  if (LIVE_HOSTS.includes(host)) return "from_site";
  return ("from_" + host.replace(/^www\./, "").replace(/[^a-z0-9]+/g, "_")).slice(0, 64);
}

/// WHAT THIS DEVICE CAN DO, never what it is: a model or a user agent goes stale
/// with every new device, and the questions are about traits — tapped or
/// clicked, room for the editor, cores for the community's work, an in-app
/// browser that limits downloads. COARSE CLASSES ONLY, so the point cannot
/// single a device out: `<input>_<width>_<browser>` as `app.device`'s subject,
/// the cores rounded down to a step as its `n`.
const USAGE_CORES = [1, 2, 4, 6, 8, 12, 16, 24, 32];
function usageDevice() {
  const q = (m) => !!(window.matchMedia && matchMedia(m).matches);
  const coarse = q("(any-pointer: coarse)"), fine = q("(any-pointer: fine)");
  const input = q("(pointer: none)") ? "nopointer"
    : q("(pointer: coarse)") ? (fine ? "touchmouse" : "touch")
    : coarse ? "mousetouch" : "mouse";
  const w = innerWidth;
  const width = w <= 640 ? "narrow" : w <= 1024 ? "medium" : "wide";
  const ua = navigator.userAgent || "";
  const browser = /MicroMessenger\//.test(ua) ? "wechat" : /\sQQ\//.test(ua) ? "qq" : "browser";
  const cores = USAGE_CORES.filter((c) => c <= (navigator.hardwareConcurrency || 0)).pop() || 0;
  return { subject: `${input}_${width}_${browser}`, cores };
}

/// AN UNCAUGHT FAILURE IN THIS PAGE'S OWN CODE, as `app.error`: `boot` before the
/// app is ready (the reader sees "could not start"), `script` or `promise`
/// after — and WHERE in our own file, as `<kind>_<file>_<line>_<column>`, which
/// with the point's release names the line in that build's committed bundle.
/// A PLACE, NEVER THE MESSAGE — that can carry what the reader typed. Only this
/// origin's files count, so a browser extension's errors are not ours.
const USAGE_FILES = [["/asset/app.", "app"], ["/asset/nona.", "nona"]];
function usagePlace(text) {
  const at = typeof text === "string" ? text.indexOf(location.origin + "/") : -1;
  const m = at < 0 ? null : /^(\/[^\s:)]*):(\d+):(\d+)/.exec(text.slice(at + location.origin.length));
  if (!m) return null;
  const file = (USAGE_FILES.find(([p]) => m[1].startsWith(p)) || [, "page"])[1];
  return `${file}_${m[2]}_${m[3]}`;
}
/// THE PAGE'S SKELETON, which this code never takes out: our own code failing
/// with any of it gone failed on a page something else took apart — an
/// extension, a translator, a reader mode — and is said `foreign_…`, apart from
/// the failures that are ours to fix.
const USAGE_SKELETON = ["home-page", "auth-page", "support-page", "download-page", "bench-page", "utility-page", "topmenu", "account", "weapon"];
const usageForeign = () => USAGE_SKELETON.some((id) => !document.getElementById(id));
/// `place` is null for another origin's failure, "" for ours with no position.
function usageError(kind, place) {
  if (place === null) return;
  const k = window.__wfsimReady ? kind : "boot";
  track("app.error", `${usageForeign() ? "foreign_" : ""}${place ? `${k}_${place}` : k}`.slice(0, 64), Math.round(performance.now()));
}
window.addEventListener("error", (e) => usageError("script",
  e && typeof e.filename === "string" && e.filename.startsWith(location.origin + "/")
    ? usagePlace(`${e.filename}:${e.lineno}:${e.colno}`) || "" : null));
window.addEventListener("unhandledrejection", (e) => usageError("promise",
  usagePlace(e && e.reason && e.reason.stack)));

/// Fire and forget. Never awaited, never throws, never delays a render — a
/// failed point is a point missing, and nothing the reader can see.
/// A text/plain body is a SIMPLE request: the desktop shell posts cross-origin
/// without a preflight.
const usageRoute = () => stripLocalePrefix(location.pathname).split("/")[1] || "";
function track(event, subject = "", n) { usageSend(event, subject, n, usageRoute()); }
/// NONA'S POINTS, which reach the counter through the door (`wfsim.usage`):
/// her own events only, named as literals in `nona/`, where
/// `check_usage_events` reads them beside the page's.
function trackNona(event, subject, n) { if (/^nona\.[a-z]+$/.test(event)) usageSend(event, subject, n, usageRoute()); }
