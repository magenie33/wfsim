// SPDX-License-Identifier: AGPL-3.0-or-later
/// THE COMPUTE PAGE (`/compute`) — what this browser is doing for WFSim's free
/// services and what it did, and, signed in, every device of the account
/// (docs/BOARD.md §"Contribution"). This browser's task list lives in this
/// browser alone and is never sent. A task is drawn by its KIND
/// (`COMPUTE_KINDS`), which names it from public facts only — a board order is a
/// weapon, a ruler and a mode, never its mods or who submitted it — so a new
/// kind of work adds an entry there and nothing on the page.
const COMPUTE_LOG_KEY = "wfsim-compute-log";
const COMPUTE_LOG_MAX = 50;
/// The task this browser is on: `{ kind, ...facts, started, done, total }`.
let computeNow = null;
/// HOW LONG THIS BROWSER COMPUTED TODAY (the UTC day): the time a task was in
/// hand, counted between its signs of life — a start, a progress tick, an end —
/// each gap at most `COMPUTED_GAP_MS`, so a page the browser froze holding a task
/// adds nothing for the freeze. Kept in this browser, as its task list is.
const COMPUTED_KEY = "wfsim-computed-today", COMPUTED_GAP_MS = 120_000;
let computedLast = 0;
const utcDay = (t = Date.now()) => new Date(t).toISOString().slice(0, 10);
function computedToday() {
  try { const v = JSON.parse(localStorage.getItem(COMPUTED_KEY) || "null"); return v && v.day === utcDay() ? Number(v.ms) || 0 : 0; }
  catch (_) { return 0; }
}
function computedTick(now = Date.now()) {
  if (computedLast) {
    const from = Math.max(computedLast, Date.parse(utcDay(now) + "T00:00:00Z"), now - COMPUTED_GAP_MS);
    if (now > from) try { localStorage.setItem(COMPUTED_KEY, JSON.stringify({ day: utcDay(now), ms: computedToday() + (now - from) })); } catch (_) { /* shown as nothing more */ }
  }
  computedLast = now;
}
let computeEditing = null;
let computeRemoving = null;
let computeDrawnAt = 0;

const COMPUTE_KINDS = {
  user_calculation: {
    name: "Player calculation", verb: "Simulate",
    what: (task) => [weaponInfo(task.weapon)?.name || task.weapon, tr(task.calculation === "simulation" ? "Simulation" : "Optimization")].filter(Boolean).join(" · "),
    href: () => null,
  },
  // `verb` is which of the three verbs the task is: one build fought, or a search.
  board: {
    name: "Leaderboard order",
    verb: "Simulate",
    what: (t) => {
      const w = META && (META.weapons || []).find((x) => x.id === t.weapon);
      return [w ? w.name : t.weapon, benchmarkName(t.ruler), t.mode && t.mode !== "base" && w ? modeLabel(w, t.mode) : ""]
        .filter(Boolean).join(" · ");
    },
    href: (t) => (META && t.weapon ? `${weaponPath(t.weapon)}?bench=${encodeURIComponent(t.ruler)}` : null),
  },
  // A RIVEN GAIN someone asked about in a chat: the weapon and the ruler, never
  // the card's rolls or who asked.
  riven_gain: {
    name: "Riven gain",
    verb: "Optimize",
    what: (t) => {
      const w = META && (META.weapons || []).find((x) => x.id === t.weapon);
      return [w ? w.name : t.weapon, benchmarkName(t.ruler)].filter(Boolean).join(" · ");
    },
    href: () => null,
  },
};
const computeKind = (t) => COMPUTE_KINDS[t && t.kind] || { name: "Task", verb: "", what: () => "", href: () => null };
/// THE NUMBER A TASK FOUND: a simulation's is the score of the build it was
/// given, a search's the best build it found among those it tried.
function computeResultHtml(t) {
  if (t.score == null) return "";
  const v = `${fmtScore(t.score)} ${metricLabel(metricOf(t.metric))}`;
  if (computeKind(t).verb !== "Optimize") return escHtml(tr("computed {s}").replace("{s}", v));
  const of = t.search && t.search.builds ? ` · ${tr("{b} builds, {s} fights").replace("{b}", computeCount(t.search.builds)).replace("{s}", computeCount(t.search.fights))}` : "";
  return escHtml(tr("best {s}").replace("{s}", v) + of);
}

/// THE QUESTION, asked once on a computer that can compute and has not
/// answered the current statement (69-board-work.js `computeConsent`): a card
/// in the corner, never a dialog, never on a card page a bot photographs, and
/// gone once answered either way. Asking for more requires a new consent
/// version; wording changes and narrower resource use preserve existing consent.
const computeAskable = () => WASM && computeConsent() === null
  && !/\/card$|^\/appraise\//.test(location.pathname);
function computeAskHtml() {
  return `<b>${aT("Compute WFSim together?")}</b>
    <p>${aT("Turned on, this device joins the other volunteers in running WFSim's simulation and optimization tasks for every player. A result counts only when two volunteers compute it separately and get exactly the same answer, and your device is one of them.")}</p>
    <p>${aT("Solo and Together each default to a 0–50% range of this device's processing power. Set either end from 0% to 100% in the compute menu, by dragging or typing. It adjusts within that range to keep the page responsive; CPU usage is approximate. Combined targets above 100% share in proportion. Together runs only while a WFSim page is open, pauses on battery unless you allow it, and uses power and produces heat. One click stops it.")}</p>
    <p>${aT("It is a voluntary contribution: everything it computes is free for every player, WFSim never makes money from it, and it is unpaid. Your contribution is counted to this browser, and, if you like, under your name on the contributors' ranking.")}</p>
    <div class="ca-acts"><button class="run-btn btn-sm" data-compute-ask="yes">${aT("Join")}</button>
      <button class="ghost-btn btn-sm" data-compute-ask="no">${aT("No thanks")}</button>
      <a href="/compute">${aT("Learn more")}</a></div>`;
}
/// …AND WHILE COMPUTING IS ON, THE RING IN THE TOP BAR (`#compute-mark`):
/// work nobody can see is work nobody agreed to keep doing. It is drawn at a
/// fixed size whenever computing is on, so a task starting or ending fills
/// it rather than moving the bar; it links to this page, and the settings
/// menu holds the switch (10-weapon-search.js `renderComputePicker`).
function computeChrome() {
  let ask = document.getElementById("compute-ask");
  if (computeAskable()) {
    if (!ask) {
      ask = document.createElement("div");
      ask.id = "compute-ask";
      ask.setAttribute("role", "region");
      // BOTTOM LEFT: Nona's button holds the bottom right.
      ask.style.cssText = "position:fixed;left:16px;bottom:16px;z-index:50;max-width:360px;padding:14px 16px;"
        + "border:1px solid var(--line);border-radius:10px;background:var(--surface);box-shadow:0 6px 24px rgba(0,0,0,.25);font-size:13px;line-height:1.6";
      ask.addEventListener("click", (e) => {
        const b = e.target.closest("[data-compute-ask]");
        if (b) setBoardVerify(b.dataset.computeAsk === "yes");
      });
      document.body.appendChild(ask);
    }
    ask.innerHTML = computeAskHtml();
  } else if (ask) ask.remove();
  const mark = document.getElementById("compute-mark");
  if (!mark) return;
  mark.hidden = !(WASM && boardVerifyOn());
  if (!mark.hidden) computeMarkPaint(mark);
  computeLinkPaint();
}
function computeMarkPaint(mark) {
  const st = computeState(), f = computeFraction();
  mark.dataset.state = st.key;
  mark.classList.toggle("cm-spin", st.key === "computing" && f === null);
  const arc = mark.querySelector(".cm-arc");
  if (arc) arc.style.strokeDashoffset = st.key === "computing" ? String(100 * (1 - (f === null ? 0.25 : f))) : "";
  const label = `${st.text}${st.key === "computing" && f !== null ? ` ${Math.round(f * 100)}%` : ""}`;
  mark.title = label;
  mark.setAttribute("aria-label", label);
  computeLinkPaint();
}
function computeLinkPaint() {
  const link = $("compute-link"), count = $("compute-count"), mark = $("compute-mark");
  if (!link) return;
  link.hidden = (!count || count.hidden) && (!mark || mark.hidden);
  const parts = [];
  if (computingCount !== null) parts.push(tr("{n} devices computing WFSim together now").replace("{n}", computeCount(computingCount)));
  if (mark && !mark.hidden) parts.push(mark.title);
  link.title = parts.join(" · ");
  link.setAttribute("aria-label", parts.join(" · ") || tr("Compute together"));
}
/// THE STATE, one answer for the ring and the page's own line: `{ key, text }`,
/// where `key` is what the ring draws — computing, waiting, paused, held or off.
function computeState() {
  const held = computeHeld();
  const s = (key, text) => ({ key, text: tr(text) });
  if (!WASM) return s("off", "This copy of WFSim does not compute; the site at wfsim.app does.");
  if (!boardVerifyOn()) return s("off", "Computing is off in this browser.");
  if (boardBanned) return { key: "off", text: tr("This browser is given no work until {t}: a result it sent differed from the server's own.")
    .replace("{t}", new Date(boardBannedUntil).toLocaleString(accountLocale())) };
  if (held === "battery") return s("held", "Paused while this device runs on battery.");
  if (held === "data") return s("held", "Paused while the browser saves data.");
  if (held === "limit") return s("held", "Paused at 0%.");
  if (held === "busy") return s("held", "Paused while this page is busy.");
  if (boardStale) return s("held", "A new version is out; this page refreshes itself once what you started ends.");
  if (computeNow) return s("computing", "Computing now.");
  if (syncWaitReason === "independent_witness") return s("waiting", "Waiting for independent verification. No first computation available.");
  return s("waiting", "Waiting for the next task.");
}
/// HOW FAR THE TASK IS, 0..1, or null when its size is not known (a riven gain).
const computeFraction = () => (computeNow && computeNow.total ? Math.min(1, computeNow.done / computeNow.total) : null);

function computeLog() {
  try {
    const l = JSON.parse(localStorage.getItem(COMPUTE_LOG_KEY) || "[]");
    // A riven gain's stored 0 is a misread search row (69-board-work.js
    // `rivenGainOnce`), not a measurement: it is drawn as no number at all.
    return Array.isArray(l) ? l.map((t) => (t && t.kind === "riven_gain" && t.score === 0 ? { ...t, score: null } : t)) : [];
  } catch (_) { return []; }
}
/// A TASK BEGUN, advanced and ended — called by whatever does the work.
function computeStart(task) {
  computeNow = { ...task, started: Date.now(), done: 0, total: 0 };
  computedLast = 0; computedTick();
  computeRedraw();
  computeChrome();
  scheduleUserTasks();
}
/// `search`: a search's own status (08-checkpoint-api.js `quickFleet`), its starts drawn as lanes.
function computeProgress(done, total, search) {
  if (computeNow) { computeNow.done = done; computeNow.total = total; if (search) computeNow.search = search; computedTick(); }
  computeRedraw(true);
  scheduleUserTasks("progress");
}
function computeEnd(result) {
  const t = computeNow;
  computeNow = null;
  scheduleUserTasks();
  if (t) computedTick();
  computedLast = 0;
  if (t && result) {
    const { done: _d, total: _t, search: _s, ...facts } = t;
    const entry = { ...facts, at: Date.now(), ms: result.ms, ...(result.cpu_ms != null ? { cpu_ms: result.cpu_ms } : {}),
      work: result.work, score: result.score, metric: result.metric,
      ...(result.record ? { record: result.record } : {}), ...(result.search ? { search: result.search } : {}),
      ...(result.unsent ? { unsent: true } : {}) };
    try { localStorage.setItem(COMPUTE_LOG_KEY, JSON.stringify([entry, ...computeLog()].slice(0, COMPUTE_LOG_MAX))); } catch (_) { /* this page only */ }
    // …HELD FULL ON THE CARD a moment, then into the list, today's count asked again.
    computeJustDone = { task: entry, until: Date.now() + COMPUTE_DONE_MS };
    setTimeout(computeLive, COMPUTE_DONE_MS + 20);
    // A PACK'S ROW NOT SENT YET has changed nothing the server counts: its
    // points are asked when the pack's answers go (69-board-work.js `sendAnswers`).
    if (!result.unsent) {
      devicePointsAt = 0;
      Promise.resolve(loadDevicePoints()).then(computeLive);
    }
  }
  computeRedraw();
  computeChrome();
}
/// Drawn again while the page is open — a progress tick at most once a second.
function computeRedraw(tick) {
  const mark = document.getElementById("compute-mark");
  if (mark && !mark.hidden) computeMarkPaint(mark);
  if (typeof authKindOf !== "function" || authKindOf(location.pathname) !== "compute") return;
  if (tick === true) { if (Date.now() - computeDrawnAt >= 1000) { computeDrawnAt = Date.now(); computeLive(); } return; }
  renderAuthPage("compute");
}

let deviceLink = { code: "", account: null, loading: false, detail: null, error: "", done: false };

function deviceLinkDraw(main) {
  const raw = new URLSearchParams(location.search).get("device_code");
  if (!raw) { main.querySelector("#compute-device-link")?.remove(); return; }
  let block = main.querySelector("#compute-device-link");
  if (!block) {
    block = document.createElement("section");
    block.id = "compute-device-link";
    block.className = "block";
    main.prepend(block);
  }
  const account = accountState.account?.id || null;
  if (deviceLink.code !== raw || deviceLink.account !== account) {
    deviceLink = { code: raw, account, loading: false, detail: null, error: "", done: false };
  }
  const code = escHtml(raw), detail = deviceLink.detail;
  const content = !account ? `<p>${aT("Sign in to claim this computing device.")}</p>
      <a class="run-btn" href="/login?return=${encodeURIComponent(`/compute?device_code=${raw}`)}">${aT("Sign in")}</a>`
    : deviceLink.done || detail?.claimed ? `<p role="status">${aT("Device claimed. Its unclaimed contribution is now in your account.")}</p>`
    : deviceLink.error ? `<p role="status">${aT(deviceLink.error)}</p>`
    : detail ? `<p><b>${escHtml(detail.label)}</b> · ${escHtml(detail.id)}</p>
      <p>${aT("Approve the code shown by the client you started.")}</p>
      <button class="run-btn" data-auth="compute-device-link-approve"${deviceLink.loading ? " disabled" : ""}>${aT("Claim this device")}</button>`
    : `<p role="status">${aT("Loading…")}</p>`;
  block.innerHTML = `<div class="bh"><h2>${aT("Claim a computing device")}</h2></div><div class="bb"><p><code>${code}</code></p>${content}</div>`;
  if (account && !detail && !deviceLink.error && !deviceLink.loading) {
    deviceLink.loading = true;
    const current = deviceLink;
    accountCall("POST", "/api/account/devices/link/review", { user_code: raw }).then(r => {
      if (deviceLink !== current) return;
      current.loading = false;
      if (r?.ok) current.detail = r;
      else current.error = "This code has expired. Run login in your client again.";
      if (location.pathname === "/compute") deviceLinkDraw(main);
    }).catch(() => {
      if (deviceLink !== current) return;
      current.loading = false;
      current.error = "The device could not be loaded. Reload to try again.";
      if (location.pathname === "/compute") deviceLinkDraw(main);
    });
  }
}

async function deviceLinkApprove() {
  if (!deviceLink.detail || deviceLink.loading || deviceLink.done) return;
  const current = deviceLink;
  current.loading = true;
  deviceLinkDraw($("auth-page"));
  const r = await accountCall("POST", "/api/account/devices/link/approve", { user_code: current.code }).catch(() => null);
  if (current !== deviceLink) return;
  current.loading = false;
  if (r?.ok) { current.done = true; await loadDevices(); }
  else current.error = "The device could not be claimed. Run login in your client again.";
  if (location.pathname === "/compute") computeDraw($("auth-page"));
}

let computeCliRelease = null, computeCliAsked = false;
const CLI_RELEASE_ORIGIN = "https://wfsim-1388973035.cos.ap-shanghai.myqcloud.com";
async function loadComputeCli(main) {
  if (computeCliAsked) return;
  computeCliAsked = true;
  const r = await fetchJson("/api/cli/latest").catch(() => null);
  if (!(r?.v === 1 && /^[0-9A-Za-z.-]+$/.test(r.version || "") && r.files && typeof r.files === "object")) return;
  computeCliRelease = r;
  if (location.pathname === "/compute") computeDraw(main);
}
function computeCliHtml() {
  const r = computeCliRelease;
  if (!r) return "";
  const names = { "x86_64-linux": "Linux x86-64", "x86_64-windows": "Windows x86-64", "aarch64-macos": "macOS Apple Silicon", "x86_64-macos": "macOS Intel" };
  const links = Object.entries(names).flatMap(([target, label]) => {
    const file = r.files[target], url = file?.urls?.[0];
    if (typeof url !== "string" || !url.startsWith(`${CLI_RELEASE_ORIGIN}/cli/releases/`) || !/^[a-f0-9]{64}$/.test(file.sha256 || "")) return [];
    return [`<a class="ghost-btn btn-sm" href="${escHtml(url)}">${escHtml(label)}</a>`];
  }).join("");
  if (!links) return "";
  const base = `${CLI_RELEASE_ORIGIN}/cli/releases/${encodeURIComponent(r.version)}`;
  return `<section class="block" id="compute-cli"><div class="bh"><h2>${aT("Official CLI")}</h2></div><div class="bb">
    <p>${aT("Run Together in a terminal or on a server.")}</p><div class="compute-overview-controls">${links}</div>
    <p><code>wfsim join</code></p>${r.npm === true ? `<p><code>npx wfsim@latest join</code></p>` : ""}
    <p class="set-note">${aT("Default CPU range: 0–50%. Sign in later with wfsim login to claim this device.")}</p>
    <p class="auth-foot"><a href="https://github.com/magenie33/wfsim/blob/main/client/README.md" target="_blank" rel="noopener">${aT("Instructions")}</a> ·
      <a href="${base}/SHA256SUMS">SHA-256</a> · <a href="${base}/source.zip">${aT("Source code")}</a></p></div></section>`;
}


/// WHAT A DEVICE IS CALLED until its owner names it — the owner's own name
/// always wins (`device-rename`). Read the way account pages everywhere read it:
/// ua-parser-js (MIT, pinned and served same-origin, web/lib/pins.json) for the
/// system, the browser — WeChat's, QQ's, Quark, UC among them — and a phone's
/// model, the browser's own client hints for the model a reduced user agent
/// hides ("K"), and an iPad told from the Mac it claims to be by its touch.
/// `deviceGuessReady()` loads it once; until then, and where it cannot load,
/// the coarse family from the user agent stands in.
const DEVICE_LIB = "/lib/ua-parser-1.0.41.min.js";
let deviceGuess = null, deviceGuessing = null;
const deviceLabelOf = (thing, browser) => [thing, browser].filter(Boolean).join(" · ").slice(0, 40) || tr("Device");
function deviceGuessReady() {
  if (deviceGuessing) return deviceGuessing;
  deviceGuessing = (async () => {
    try {
      if (typeof UAParser !== "function") {
        await new Promise((ok, no) => {
          const el = document.createElement("script");
          el.src = DEVICE_LIB; el.async = true; el.onload = ok; el.onerror = no;
          document.head.appendChild(el);
        });
      }
      const r = new UAParser(navigator.userAgent).getResult();
      let model = r.device.model && r.device.model !== "K" ? r.device.model : "";
      const hints = navigator.userAgentData;
      if (!model && hints && hints.getHighEntropyValues) {
        try { model = (await hints.getHighEntropyValues(["model"])).model || ""; } catch (_) { /* refused: no model */ }
      }
      const ipad = r.os.name === "Mac OS" && navigator.maxTouchPoints > 1;
      const os = ipad ? "iPadOS" : r.os.name === "Mac OS" ? "macOS" : r.os.name || "";
      const kind = ipad ? "iPad" : r.device.model === "iPhone" ? "iPhone" : "";
      const thing = kind || (model ? [r.device.vendor, model].filter(Boolean).join(" ") : os);
      deviceGuess = deviceLabelOf(thing, (r.browser.name || "").replace(/^Mobile /, ""));
    } catch (_) { deviceGuess = null; }
    return computeDeviceGuess();
  })();
  return deviceGuessing;
}
function computeDeviceGuess() {
  if (deviceGuess) return deviceGuess;
  const ua = navigator.userAgent || "";
  const os = /Android/.test(ua) ? "Android" : /iPhone/.test(ua) ? "iPhone" : /iPad/.test(ua) ? "iPad"
    : /Macintosh|Mac OS X/.test(ua) ? (navigator.maxTouchPoints > 1 ? "iPad" : "macOS") : /Windows/.test(ua) ? "Windows"
    : /CrOS/.test(ua) ? "ChromeOS" : /Linux/.test(ua) ? "Linux" : "";
  const browser = /MicroMessenger/.test(ua) ? "WeChat" : /Edg\//.test(ua) ? "Edge" : /Firefox\//.test(ua) ? "Firefox"
    : /Chrome\//.test(ua) ? "Chrome" : /Safari\//.test(ua) ? "Safari" : "";
  return deviceLabelOf(os, browser);
}
const computeOwnId = () => { try { return (localStorage.getItem(VERIFIER_KEY) || "").slice(0, 6); } catch (_) { return ""; } };

const computeAgo = (iso) => {
  const t = typeof iso === "number" ? iso : Date.parse(iso || "");
  if (!Number.isFinite(t)) return "";
  const m = Math.floor((Date.now() - t) / 60000);
  if (m < 1) return tr("just now");
  if (m < 60) return tr("{n} min ago").replace("{n}", String(m));
  if (m < 48 * 60) return tr("{n} h ago").replace("{n}", String(Math.floor(m / 60)));
  return new Date(t).toLocaleDateString(accountLocale());
};
/// AN HOUR OR MORE IS SAID IN HOURS: a day's core time summed over a machine's
/// cores runs to hundreds of hours, and "16112 min" is not a number anyone reads.
const computeTook = (ms) => (ms < 60000 ? tr("{n} s").replace("{n}", String(Math.max(1, Math.round(ms / 1000))))
  : ms < 3_600_000 ? tr("{n} min").replace("{n}", String(Math.round(ms / 60000)))
  : tr("{n} h").replace("{n}", (ms / 3_600_000).toLocaleString(accountLocale(), { maximumFractionDigits: 1 })));
const computePts = (n) => escHtml(Number(n || 0).toLocaleString(accountLocale()));
/// HOW LONG A TASK TOOK is the clock from taken to done. A board order's
/// `cpu_ms` is its pieces' time SUMMED OVER ITS CORES — six cores for five
/// seconds is thirty — said as core time beside it, never as how long it took.
/// An entry kept before `cpu_ms` held that sum in `ms`.
const taskWallMs = (t) => (t.started && t.at > t.started ? t.at - t.started : t.ms || 0);
const taskCoreMs = (t) => (t.kind === "board" ? Number(t.cpu_ms ?? t.ms) || 0 : 0);
function computeTookHtml(t) {
  const wall = taskWallMs(t), core = taskCoreMs(t);
  return `${computeTook(wall)}${core > 1.5 * wall ? ` · ${tr("{t} of core time").replace("{t}", computeTook(core))}` : ""}`;
}
function computeTaskHtml(t) {
  const k = computeKind(t);
  const what = escHtml(k.what(t));
  const href = k.href(t);
  return `${escHtml(tr(k.name))}${what ? ` · ${href ? `<a href="${escHtml(href)}">${what}</a>` : what}` : ""}`;
}

/// Detailed controls use the same shares as the top bar; the overview opens this card.
function computeHereHtml() {
  return `<div class="block shut" id="compute-browser"><div class="bh"><h2>${aT("Compute settings")}</h2></div><div class="bb"><div class="cs"></div>${boardVerifyOn() && computeSlept ? `<p class="set-note" style="margin:8px 0 0">${
      aT("The browser put this page to sleep a moment ago, and computing together stopped while it slept. To keep it computing while you are away, add wfsim.app to the sites your browser keeps active: in Edge, Settings › System and performance › Never put these sites to sleep; in Chrome, Settings › Performance › Always keep these sites active.")}</p>` : ""}</div></div>`;
}

function computeCommunityHtml() {
  const signed = !!accountState.account, d = signed ? devicesState : devicePoints;
  const points = d && (signed || !d.claimed) ? `<div class="kv"><dt>${aT(signed ? "Account" : "This device")}</dt><dd><b>${computePts(d.points)}</b> ${aT("Points")}
    <span class="set-note"> · ${escHtml(tr("{n} in the last 30 days").replace("{n}", computeCount(d.recent)))}</span></dd></div>` : "";
  const identity = signed ? `${computeHonourHtml(d)}${d?.contributor_rank ? `<div class="kv"><dt>${aT("Contributor rank")}</dt><dd>${contributorRankBar(d.contributor_rank)}</dd></div>` : ""}`
    : accountState.providers.length ? `<p class="set-note">${d && !d.claimed ? aT("Kept for this browser until you sign in here; the first account to sign in takes them all.") : ""}
      <a href="/login?return=${encodeURIComponent("/compute")}">${aT("Sign in to count it under your name")}</a></p>` : "";
  return `<div class="block" id="compute-community"><div class="bh"><h2>${aT("Together")}</h2>
    <a class="ghost-btn btn-sm" href="/contributors">${aT("Contributors")}</a></div><div class="bb">
    <div class="compute-community-totals"><div><b data-community="devices">—</b><span>${aT("devices computing together now")}</span></div>
      <div><b data-community="scores">—</b><span>${aT("scores computed by players' devices")}</span></div></div>
    <div data-community-identity><dl class="kvs">${points}${signed ? identity : ""}</dl>${signed ? "" : identity}</div></div></div>`;
}
function computeCommunityPaint() {
  const root = $("compute-community");
  if (!root) return;
  for (const [key, value] of [["devices", computingCount], ["scores", tallyTo?.volunteers ?? null]]) {
    const el = root.querySelector(`[data-community="${key}"]`);
    if (value === null) el.textContent = "—";
    else if (key === "devices") el.textContent = computeCount(value);
    else computeRoll(el, value, n => computeCount(Math.round(n)));
  }
}

/// THE HONOUR, once earned: a device of the account said yes and has been
/// credited. Before that, the one line saying how it is earned.
function computeHonourHtml(d) {
  if (!d) return "";
  const v = d.volunteer;
  return `<div class="kv"><dt>${aT("Honour")}</dt><dd>${v
    ? `<b>${aT("WFSim Volunteer")}</b> · ${escHtml(tr("since {date}").replace("{date}", new Date(v).toLocaleDateString(accountLocale())))}`
    : aT("WFSim Volunteer, once a device you turned on has computed its first task")}</dd></div>`;
}

/// EVERY DEVICE OF THE ACCOUNT — the server's word on what each last did and
/// holds now, named as its owner calls it; this browser marked.
let deviceBatch = null;
function deviceManager() {
  const owner = accountState.account?.id;
  if (deviceBatch?.owner !== owner) {
    deviceBatch = { owner, open: false, query: "", status: "", selected: new Map(), action: "", prefix: "", busy: false, message: "" };
    computePages.devices = 0;
    computeEditing = computeRemoving = null;
  }
  return deviceBatch;
}

function matchingDevices(batch, devices) {
  const query = batch.query.trim().toLowerCase();
  return devices.filter(d => (!query || [d.id, d.label].some(value => value?.toLowerCase().includes(query))) &&
    (!batch.status || (batch.status === "working" ? !!d.now : batch.status === "idle" ? !d.now : !d.now && !d.last_at)));
}

function ambiguousDeviceIds(devices) {
  const seen = new Set(), ambiguous = new Set();
  for (const d of devices) {
    if (seen.has(d.id)) ambiguous.add(d.id);
    seen.add(d.id);
  }
  return ambiguous;
}

function deviceBatchButton(action, label, disabled = false) {
  return `<button type="button" class="ghost-btn btn-sm" data-auth="device-bulk-${action}"${disabled ? " disabled" : ""}>${escHtml(label)}</button>`;
}
function deviceBatchControls(batch, selectableCount, page) {
  const count = batch.selected.size;
  const number = (key, n) => tr(key).replace("{n}", computeCount(n));
  if (batch.busy) return `<p role="status">${aT("Updating devices…")}</p>`;
  if (batch.action) {
    const rename = batch.action === "label";
    return `<div class="device-bulk-actions">${rename
      ? `<label>${aT("Name prefix")} <input id="device-bulk-prefix" maxlength="33" value="${escHtml(batch.prefix)}"></label>
         <span data-device-example></span>`
      : `<span>${aT("Removed devices keep their earned points. Signing in on them lists them again.")}</span>`}
      ${deviceBatchButton("confirm", number(rename ? "Rename {n} devices" : "Remove {n} devices", count), !count || (rename && !batch.prefix.trim()))}
      ${deviceBatchButton("cancel", tr("Cancel"))}</div>`;
  }
  return `<div class="device-bulk-actions">
    ${page.pages > 1 ? deviceBatchButton("page", tr("Select this page")) : ""}
    ${deviceBatchButton("all", number("Select all {n} matches", selectableCount), !selectableCount)}
    ${deviceBatchButton("clear", tr("Clear selection"), !count)}
    <span role="status">${escHtml(number("{n} selected", count))}</span>
    ${deviceBatchButton("label", tr("Rename"), !count)}${deviceBatchButton("remove", tr("Remove"), !count)}
    </div>`;
}

function updateDeviceExample() {
  const el = $("compute-devices")?.querySelector("[data-device-example]");
  if (!el || !deviceBatch) return;
  const prefix = deviceBatch.prefix.trim(), first = deviceBatch.selected.keys().next().value;
  el.textContent = prefix && first ? tr("Example: {name}").replace("{name}", prefix + "-" + first) : "";
  $("compute-devices").querySelector('[data-auth="device-bulk-confirm"]').disabled = !prefix || !first;
}

function redrawDeviceList() {
  const root = $("compute-devices"), batch = deviceManager();
  if (!root || !devicesState || !batch.owner) return;
  const body = root.querySelector("[data-device-list]");
  if (body) body.innerHTML = computeDeviceList(devicesState, batch);
  for (const field of root.querySelectorAll("[data-device-filter]")) field.disabled = batch.busy || !!batch.action;
  updateDeviceExample();
}

function redrawDeviceManager() {
  const root = $("compute-devices");
  if (!root || !devicesState || !accountState.account) return;
  const view = document.createElement("template");
  view.innerHTML = computeDevicesHtml();
  root.querySelector(".bb").replaceChildren(...view.content.querySelector(".bb").childNodes);
  for (const field of root.querySelectorAll("[data-device-filter]")) field.disabled = deviceBatch.busy || !!deviceBatch.action;
  updateDeviceExample();
}

async function deviceBatchAct(action) {
  const batch = deviceManager();
  if (!batch?.owner || !devicesState || batch.busy || $("compute-devices")?.dataset.owner !== batch.owner) return;
  if (action === "open" || action === "close") {
    batch.open = action === "open"; batch.action = batch.query = batch.status = batch.message = "";
    batch.selected.clear(); computePages.devices = 0; computeEditing = computeRemoving = null;
    redrawDeviceManager(); return;
  }
  if (!batch.open) return;
  if ((action === "all" || action === "page") && !batch.action) {
    const matches = matchingDevices(batch, devicesState.devices);
    const scope = action === "all" ? matches : computeSlice(matches, "devices").rows;
    const ambiguous = ambiguousDeviceIds(devicesState.devices);
    for (const d of scope) {
      if (!ambiguous.has(d.id)) batch.selected.set(d.id, d.claimed_at);
    }
  } else if (action === "clear" && !batch.action) batch.selected.clear();
  else if (action === "cancel") batch.action = "";
  else if (["label", "remove"].includes(action) && batch.selected.size) { batch.action = action; batch.message = ""; }
  else if (action === "confirm" && batch.action && batch.selected.size) {
    const devices = Array.from(batch.selected, ([id, claimed_at]) => ({ id, claimed_at }));
    const operation = batch.action, prefix = batch.prefix.trim();
    if (operation === "label" && !prefix) return;
    batch.busy = true; redrawDeviceList();
    let changed = 0;
    try {
      for (let i = 0; i < devices.length; i += 500) {
        if (deviceBatch !== batch || accountState.account?.id !== batch.owner) return;
        const reply = await accountCall("POST", "/api/account/devices/bulk",
          { account: batch.owner, action: operation, prefix, devices: devices.slice(i, i + 500) });
        if (!reply?.ok || !Array.isArray(reply.updated)) break;
        for (const id of reply.updated) if (batch.selected.delete(id)) changed++;
      }
      if (deviceBatch !== batch || accountState.account?.id !== batch.owner) return;
      batch.message = tr("Updated {n} devices.").replace("{n}", computeCount(changed));
      if (batch.selected.size) batch.message += " " + tr("{n} unconfirmed. Review the list before retrying.").replace("{n}", computeCount(batch.selected.size));
      await loadDevices();
      if (deviceBatch === batch && devicesState) {
        const claims = new Map(devicesState.devices.map(d => [d.id, d.claimed_at]));
        const ambiguous = ambiguousDeviceIds(devicesState.devices);
        for (const [id, stamp] of batch.selected) {
          if (ambiguous.has(id) || claims.get(id) !== stamp) batch.selected.delete(id);
        }
      }
    } finally { batch.busy = false; batch.action = ""; }
  }
  if (deviceBatch === batch && accountState.account?.id === batch.owner && authKindOf(location.pathname) === "compute") redrawDeviceManager();
}

function computeDevicesHtml() {
  const batch = deviceManager();
  if (!accountState.providers.length) return "";
  if (!accountState.account) {
    return `<div class="block" id="compute-devices"><div class="bh"><h2>${aT("Your devices")}</h2></div><div class="bb"><p class="set-note" style="margin:0">${
      aT("Signed in, every device you leave computing shows here together, and its work counts under your name.")}
      <a href="/login?return=${encodeURIComponent("/compute")}">${aT("Sign in")}</a></p></div></div>`;
  }
  const s = devicesState;
  if (!s) return "";
  const filters = batch.open ? `<div class="device-bulk-actions"><input type="search" data-device-filter="query" aria-label="${aT("Find devices by name or ID")}" placeholder="${aT("Find devices by name or ID")}" value="${escHtml(batch.query)}">
    <select data-device-filter="status" aria-label="${aT("Device activity")}">${[["","All devices"],["working","Computing"],["idle","No current task"],["never","Nothing computed yet"]].map(([key,label]) =>
      `<option value="${key}"${key === batch.status ? " selected" : ""}>${aT(label)}</option>`).join("")}</select></div>` : "";
  return `<div class="block" id="compute-devices" data-owner="${escHtml(batch.owner)}"><div class="bh"><h2>${aT("Your devices")}</h2></div><div class="bb">
    ${s.devices.length || batch.open ? deviceBatchButton(batch.open ? "close" : "open", tr(batch.open ? "Done" : "Manage devices"), batch.busy) : ""}
    ${filters}<div data-device-list>${computeDeviceList(s, batch)}</div></div></div>`;
}
function computeDeviceList(s, batch) {
  const own = computeOwnId();
  const matches = matchingDevices(batch, s.devices);
  const ambiguous = batch.open ? ambiguousDeviceIds(s.devices) : new Set();
  const page = computeSlice(matches, "devices");
  const rows = page.rows.map((d) => {
    const name = d.label || tr("Device {id}").replace("{id}", d.id);
    const here = d.id === own ? ` <span class="set-note">${aT("(this browser)")}</span>` : "";
    const status = d.now ? `${aT("Computing")}: ${computeTaskHtml(d.now)}`
      : d.last_at ? escHtml(tr("Last answered {when}").replace("{when}", computeAgo(d.last_at))) : aT("Nothing computed yet");
    const pts = `${computePts(d.points)} · ${escHtml(tr("{n} in the last 30 days").replace("{n}", Number(d.recent || 0).toLocaleString(accountLocale())))}`;
    if (computeEditing === d.id) {
      return `<div class="kv"><dt><input id="device-label" maxlength="40" value="${escHtml(d.label || computeDeviceGuess())}"></dt><dd></dd>
        <button class="ghost-btn btn-sm" data-auth="device-rename-save" data-id="${d.id}">${aT("Save")}</button>
        <button class="ghost-btn btn-sm" data-auth="device-rename-cancel">${aT("Cancel")}</button></div>`;
    }
    if (computeRemoving === d.id) {
      return `<div class="kv"><dt>${escHtml(name)}</dt><dd>${aT("Remove it from this list? Its points stay yours; signed in on it again, it is listed again.")}</dd>
        <button class="btn-danger btn-sm" data-auth="device-remove-confirm" data-id="${d.id}">${aT("Remove")}</button>
        <button class="ghost-btn btn-sm" data-auth="device-remove-cancel">${aT("Cancel")}</button></div>`;
    }
    const pick = batch.open ? `<input type="checkbox" data-device-pick="${escHtml(d.id)}" aria-label="${escHtml(name)}"${batch.selected.has(d.id) ? " checked" : ""}${batch.busy || batch.action || ambiguous.has(d.id) ? " disabled" : ""}> ` : "";
    if (batch.open) return `<div class="kv"><dt><label>${pick}${escHtml(name)}${here}</label></dt><dd>${status}<br><span class="set-note">${pts} · ${escHtml(d.id)}${ambiguous.has(d.id) ? " · " + aT("Duplicate device ID") : ""}</span></dd></div>`;
    return `<div class="kv"><dt>${escHtml(name)}${here}</dt><dd>${status}<br><span class="set-note">${pts}</span></dd>
      <button class="ghost-btn btn-sm" data-auth="device-rename" data-id="${d.id}">${aT("Rename")}</button>
      <button class="ghost-btn btn-sm" data-auth="device-remove" data-id="${d.id}">${aT("Remove")}</button>
      <button class="ghost-btn btn-sm" data-auth="compute-ledger-device" data-id="${d.id}">${aT("Ledger")}</button></div>${ledgerDeviceHtml(d.id)}`;
  }).join("");
  const total = `${computePts(s.points)} · ${escHtml(tr("{n} in the last 30 days").replace("{n}", Number(s.recent || 0).toLocaleString(accountLocale())))}`;
  // A REMOVED DEVICE'S POINTS ARE STILL IN THE TOTAL, and the list says so (worker/contribution.js `release`).
  const removed = s.removed && s.removed.count ? `<p class="set-note" style="margin:4px 0 0">${escHtml(tr("{n} removed devices, their {p} points still counted")
    .replace("{n}", Number(s.removed.count).toLocaleString(accountLocale())).replace("{p}", Number(s.removed.points).toLocaleString(accountLocale())))}</p>` : "";
  return `${batch.open ? deviceBatchControls(batch, matches.filter(d => !ambiguous.has(d.id)).length, page) : ""}${batch.message ? `<p role="status">${escHtml(batch.message)}</p>` : ""}
    ${rows ? `<dl class="kvs">${rows}</dl>${computePagerHtml(page)}` : `<p class="set-note">${aT(s.devices.length ? "No matching devices" : "No device yet: leave WFSim open on a device while you are signed in.")}</p>`}
    ${s.devices.length || removed ? `<p class="set-note" style="margin:8px 0 0">${aT("All together")}: ${total}</p>${removed}` : ""}`;

}

/// WHAT THIS BROWSER DID, newest first, with the points each will add once
/// another computer's answer agrees.
/// WHERE EACH RECENT RESULT STANDS, asked of the server by this browser's own id
/// for the ones still open — a board order of `/api/board/mine`, a riven gain of
/// `/api/appraise/mine` — and kept on the entry once it is final, confirmed or
/// gone, so the list says it after the task is long done.
const taskKey = (t) => `${t.identity}|${t.ruler}|${t.mode}`;
const taskOpen = (t) => !["confirmed", "gone"].includes(t.state);
async function loadTaskStates() {
  const id = typeof verifierId === "function" ? verifierId() : null;
  if (!id) return;
  // A ROW NOT SENT YET is the server's to know nothing of: asked, it would say `gone`.
  const orders = computeLog().filter((t) => t.kind === "board" && t.identity && !t.unsent && taskOpen(t));
  const gains = computeLog().filter((t) => t.kind === "riven_gain" && taskOpen(t));
  const [o, g] = await Promise.all([
    orders.length ? postBoardWork("/api/board/mine", { verifier: id, orders: orders.map(({ identity, ruler, mode }) => ({ identity, ruler, mode })) }) : null,
    gains.length ? postBoardWork("/api/appraise/mine", { verifier: id, tasks: gains.map(({ code, weapon, at }) => ({ code, weapon, at })) }) : null,
  ]);
  const byOrder = new Map(o && o.ok ? o.orders.map((x) => [taskKey(x), { state: x.state, at: x.at }]) : []);
  const byGain = new Map(g && g.ok ? g.tasks.map((x) => [x.at, { state: x.state, at: x.agreed_at, code: x.code }]) : []);
  if (!byOrder.size && !byGain.size) return;
  const log = computeLog().map((t) => {
    const s = t.kind === "riven_gain" ? byGain.get(t.at) : t.identity && byOrder.get(taskKey(t));
    return s ? { ...t, state: s.state, ...(s.code && !t.code ? { code: s.code } : {}), ...(s.at ? { confirmedAt: Date.parse(s.at) } : {}),
      changedAt: s.state !== t.state ? Date.now() : t.changedAt } : t;
  });
  try { localStorage.setItem(COMPUTE_LOG_KEY, JSON.stringify(log)); } catch (_) { /* this page only */ }
}

/// A PACK'S ROWS SENT (69-board-work.js `sendAnswers`): theirs to ask about from now on.
function computeSent(keys) {
  if (!keys.length) return;
  const sent = new Set(keys);
  const log = computeLog().map((t) => (t.unsent && t.identity && sent.has(taskKey(t)) ? (({ unsent: _u, ...rest }) => rest)(t) : t));
  try { localStorage.setItem(COMPUTE_LOG_KEY, JSON.stringify(log)); } catch (_) { /* this page only */ }
}

/// A RECORD AS THE BOARD'S OWN ROW, so the builder's card draws it (`boardRowState`).
const taskRow = (t) => {
  const r = t.record || {};
  return { mods: r.mods, arcanes: r.arcanes, evolutions: r.evolutions, exilus: r.exilus, valence: r.valence, mode: t.mode || r.mode,
    ...(r.riven_pos && r.riven_pos.length ? { riven: { bonuses: r.riven_pos, malus: r.riven_neg || null, rolls: r.riven_rolls } } : {}),
    ...(r.assembly ? { ...r.assembly } : {}) };
};
const taskPts = (t) => Math.round(Number(t.work || 0) / 1e9);
/// THE LIVE BLOCK (`#rt-live`) — today's tiles, the task being computed and the
/// list — is drawn ONCE and changed in place from then on (`computeLive`); a
/// redraw of the page keeps that node where it stands (`computeDraw`). Drawn
/// again, a card sliding in, a pill turning green or a number counting up was
/// cut off every second and everything under it jumped. docs/UI.md §"The compute
/// page changes in place".
let computeOpenTask = null;
const computePages = Object.create(null);
const LIST_PAGE_SIZE = 10;
function computeSlice(rows, key, size = LIST_PAGE_SIZE) {
  const pages = Math.max(1, Math.ceil(rows.length / size));
  const page = Math.max(0, Math.min(computePages[key] || 0, pages - 1));
  computePages[key] = page;
  return { rows: rows.slice(page * size, (page + 1) * size), key, page, pages, total: rows.length };
}
function computePagerHtml({ key, page, pages = null, total, hasNext = page < pages - 1, loading = false }, attributes = null) {
  if (pages != null ? pages <= 1 : page === 0 && !hasNext) return "";
  const button = (to, label, disabled) => `<button type="button" class="ghost-btn btn-sm" ${attributes ? attributes(to) : `data-auth="compute-page" data-page-key="${escHtml(key)}" data-page="${to}"`}${disabled || loading ? " disabled" : ""}>${aT(label)}</button>`;
  const label = pages == null ? trF("Page {page}", { page: page + 1 }) : trF("Page {page} of {pages} · {total} entries", { page: page + 1, pages, total });
  return `<nav class="compute-pager" aria-label="${escHtml(tr("Pagination"))}">${button(page - 1, "Previous page", page === 0)}
    <span aria-live="polite">${escHtml(label)}</span>
    ${button(page + 1, "Next page", !hasNext)}</nav>`;
}
const computeStill = () => matchMedia("(prefers-reduced-motion: reduce)").matches;
const computeCount = (x) => Number(x || 0).toLocaleString(accountLocale());
/// WHEN "TODAY" STARTS OVER: 00:00 UTC, said in the reader's own time and zone.
function computeDayHtml() {
  const midnight = new Date(utcDay() + "T00:00:00Z");
  const at = new Intl.DateTimeFormat(accountLocale(), { hour: "2-digit", minute: "2-digit" }).format(midnight);
  const zone = new Intl.DateTimeFormat(accountLocale(), { timeZoneName: "short" }).formatToParts(midnight).find((x) => x.type === "timeZoneName");
  return `<p class="set-note" data-day style="margin:6px 0 0">${escHtml(trF(tr("Today starts over every day at {time} ({zone}), for everyone at once."), { time: at, zone: zone ? zone.value : "" }))}</p>`;
}
function computeOverviewHtml() {
  // NOT BEFORE THE META: a reader landing on /compute is drawn once before it
  // arrives, and a task names its weapon, ruler and metric through it.
  if (typeof META === "undefined" || !META) return "";
  const toggle = WASM ? `<label class="compute-toggle"><input type="checkbox" data-cs="on">${aT("Compute together")} <span class="set-note" data-cs-v="together"></span></label>` : "";
  return `<div class="block" id="rt-live"><div class="bh"><h2>${aT("Your contribution today")}</h2><span class="sub">${aT("This device")}</span></div><div class="bb">
    <div class="compute-overview-controls">${toggle}<button type="button" class="ghost-btn btn-sm" data-auth="compute-settings">${aT("Compute settings")}</button>
      <button type="button" class="ghost-btn btn-sm" data-auth="compute-reload"${boardStale ? "" : " hidden"}>${aT("refresh now")}</button></div>
    <p class="set-note" id="compute-state">${escHtml(computeState().text)}</p><div data-now></div>
    <div class="rt-today"><div class="rt-tile"><b data-tile="tasks"></b><span>${aT("tasks finished today")}</span></div>
      <div class="rt-tile gold" data-gold><b data-tile="points"></b><span>${aT("points credited today")}</span></div>
      <div class="rt-tile"><b data-tile="pending"></b><span>${aT("points pending verification")}</span></div>
      <div class="rt-tile"><b data-tile="ms"></b><span>${aT("time computing today")}</span></div></div>
    ${computeDayHtml()}</div></div>`;
}
function computeRecentHtml() {
  if (typeof META === "undefined" || !META) return "";
  return `<div class="block" id="compute-history"><div class="bh"><h2>${aT("Recent tasks on this browser")}</h2></div><div class="bb">
    <div class="rt-list" data-list></div><div data-pager></div>
    <p class="set-note" data-empty hidden style="margin:8px 0 0">${aT("Nothing yet.")}</p>
    <p class="set-note" style="margin:8px 0 0">${aT("A result counts once another device, of another owner on another network, computes exactly the same number. Open a task to see the build and the fight. This list stays in this browser.")}</p></div></div>`;
}
/// Keep card nodes and layout slots mounted; update their bodies around the live block.
function computeDraw(main) {
  const t = document.createElement("template");
  t.innerHTML = computePage();
  const col = main.querySelector("#compute-workspace"), fresh = t.content.getElementById("compute-workspace");
  if (col && col.dataset.lang === fresh.dataset.lang) {
    const ids = new Set([...fresh.children].map(el => el.id));
    for (const el of [...col.children]) if (el.id && !ids.has(el.id)) el.remove();
    for (const el of [...fresh.children]) {
      const old = el.id && document.getElementById(el.id);
      if (!old || !col.contains(old)) { col.append(el); continue; }
      if (["rt-live", "compute-history"].includes(el.id) || (old.dataset.owner === el.dataset.owner && old.contains(document.activeElement) && document.activeElement.matches("input, textarea, select, [contenteditable]"))) continue;
      if (el.id === "compute-community") {
        const identity = old.querySelector("[data-community-identity]"), next = el.querySelector("[data-community-identity]").innerHTML;
        if (identity.innerHTML !== next) identity.innerHTML = next;
        continue;
      }
      if (el.id === "compute-demand") {
        old.querySelector(".bh .set-note").textContent = el.querySelector(".bh .set-note").textContent;
      }
      if (el.id === "compute-devices") old.dataset.owner = el.dataset.owner || "";
      if (el.classList.contains("block")) old.querySelector(":scope > .bb").replaceChildren(...el.querySelector(":scope > .bb").childNodes);
    }
  } else main.replaceChildren(t.content);
  updateDeviceExample();
  for (const field of main.querySelectorAll("[data-device-filter]")) field.disabled = !!(deviceBatch?.busy || deviceBatch?.action);
  deviceLinkDraw(main);
  loadComputeCli(main);
  // EVERY BLOCK FOLDS, as the rest of the site's do (70-result-panel.js `wireBlockFolds`).
  wireBlockFolds(main.querySelectorAll(".block[id]"));
  renderComputePicker();
  computeOpened();
}
/// EVERYTHING THE LIVE BLOCK SHOWS, brought up to date. Cheap: a tick calls it.
function computeLive() {
  const root = document.getElementById("rt-live");
  const state = document.getElementById("compute-state");
  if (state && state.textContent !== computeState().text) state.textContent = computeState().text;
  const reload = root?.querySelector('[data-auth="compute-reload"]');
  if (reload) reload.hidden = !boardStale;
  computeCommunityPaint();
  if (!root) return;
  computeLiveTiles(root);
  computeLiveNow(root);
  const history = $("compute-history");
  if (history) computeLiveList(history);
}

/// A NUMBER COUNTS to its new value instead of jumping; drawn the first time as it is.
const computeRolled = new WeakMap();
function computeRoll(el, to, fmt) {
  const from = computeRolled.get(el);
  if (from === to) return;
  computeRolled.set(el, to);
  if (from === undefined || computeStill()) { el.textContent = fmt(to); return; }
  const t0 = performance.now();
  const step = (now) => {
    if (computeRolled.get(el) !== to) return;
    const k = Math.min(1, (now - t0) / 700);
    el.textContent = fmt(from + (to - from) * (1 - (1 - k) ** 3));
    if (k < 1) requestAnimationFrame(step);
  };
  requestAnimationFrame(step);
}
/// TODAY IS THE SERVER'S COUNT (`/api/board/points` `today`): this list keeps
/// the last fifty tasks of one browser, and a machine finishes hundreds a day.
/// Points still flying to the tile are held back until they land.
let computeInFlight = 0;
function computeLiveTiles(root) {
  const day = (devicePoints && devicePoints.today) || { tasks: 0, ms: 0, points: 0 };
  const tile = (k) => root.querySelector(`[data-tile="${k}"]`);
  computeRoll(tile("tasks"), Number(day.tasks || 0), computeCount);
  const pts = tile("points");
  const held = Number(day.points || 0) - computeInFlight;
  computeRoll(pts, computeInFlight ? Math.max(held, computeRolled.get(pts) || 0) : held, (x) => `+${computeCount(Math.round(x))}`);
  // PENDING: results kept here or taken that no fact has confirmed yet (69-board-work.js `pendingPoints`).
  if (tile("pending")) computeRoll(tile("pending"), boardProtocol === 8 ? pendingPoints() : 0, (x) => `+${computeCount(Math.round(x))}`);
  // NONE IS NONE: `computeTook` never says less than a second.
  computeRoll(tile("ms"), computedToday(), (x) => (x < 500 ? "0" : computeTook(x)));
}

/// THE TASK BEING COMPUTED: one card that stays while computing is on, task or
/// none — only what is in it changes. A task just finished holds it, full and
/// green, for `COMPUTE_DONE_MS` before it drops into the list, even when the
/// next one has already begun: cut short, the finish was never seen.
const COMPUTE_DONE_MS = 1400;
let computeJustDone = null;
const computeSubOf = (t, w) => (t.kind === "board" ? [computeRulerName(t.ruler), w && t.mode ? modeLabel(w, t.mode) : t.mode].filter(Boolean).join(" · ")
  : t.kind === "riven_gain" ? [tr("Riven gain"), computeRulerName(t.ruler)].filter(Boolean).join(" · ") : "");
const computeRulerName = (id) => benchShort(id);
const computeWeaponOf = (t) => (t && t.weapon ? (META.weapons || []).find((x) => x.id === t.weapon) : null);
function computeLiveNow(root) {
  const slot = root.querySelector("[data-now]");
  if (!(WASM && boardVerifyOn())) { slot.replaceChildren(); return; }
  let card = slot.firstElementChild;
  if (!card) {
    slot.innerHTML = `<div class="rt-now idle"><img alt="" hidden><div style="min-width:0"><div class="rt-eyebrow"><span class="rt-dot"></span><span data-k="eyebrow"></span></div>
      <div class="rt-now-name" data-k="name"></div><div class="rt-now-sub" data-k="sub"></div><div class="rt-bar"><i></i></div><div class="rt-lanes" data-lanes></div></div>
      <div class="rt-now-side"><div class="rt-pct" data-k="pct"></div><div class="rt-t" data-k="t"></div></div></div>`;
    card = slot.firstElementChild;
  }
  const done = computeJustDone && Date.now() < computeJustDone.until ? computeJustDone.task : null;
  const n = done ? null : computeNow;
  const t = done || n, w = computeWeaponOf(t);
  const f = n ? computeFraction() : done ? 1 : 0;
  card.className = `rt-now ${n ? "computing" : done ? "done" : "idle"}${n && f === null ? " unknown" : ""}`;
  const set = (k, v) => { const e = card.querySelector(`[data-k="${k}"]`); if (e.textContent !== v) e.textContent = v; };
  const img = card.querySelector("img");
  if (w && w.image) { const src = IMG(w.image); if (img.getAttribute("src") !== src) img.src = src; img.hidden = false; }
  else if (t) img.hidden = true;
  // A NEW TASK'S BAR STARTS EMPTY, never drawn back from the last one's end.
  const bar = card.querySelector(".rt-bar i");
  const id = t ? String(t.started) : "";
  if (card.dataset.task !== id) { card.dataset.task = id; bar.style.transition = "none"; bar.style.width = "0%"; void bar.offsetWidth; bar.style.transition = ""; }
  bar.style.width = `${Math.round(100 * (f || 0))}%`;
  computeLanes(card.querySelector("[data-lanes]"), n && n.search && n.search.starts || []);
  set("eyebrow", n ? tr("Computing") : done ? tr("Computed — another device checks it next") : computeState().text);
  set("name", t ? (w ? tr(w.name) : tr(computeKind(t).name)) : "");
  set("sub", t ? computeSubOf(t, w) : "");
  set("pct", n ? (f === null ? computeTook(Date.now() - n.started) : `${Math.round(100 * f)}%`) : done ? "100%" : "");
  set("t", n ? (f === null ? (n.done ? tr("{n} fights").replace("{n}", computeCount(n.done)) : "") : computeTook(Date.now() - n.started))
    : done ? computeTook(taskWallMs(done)) : "");
}

/// A SEARCH'S STARTS, one lane each, in the words the optimizer's own progress
/// uses (80-optimizer-preset.js `renderOptProgress`): where each start is in
/// its round, and which have settled.
function computeLanes(box, starts) {
  if (box.children.length !== starts.length) box.innerHTML = starts.map(() => `<div class="rt-lane"><span></span><i><b></b></i></div>`).join("");
  starts.forEach((s, i) => {
    const el = box.children[i];
    const text = `${optStartLabel(s, i)} · ${optLaneText(s)}`;
    const label = el.querySelector("span");
    if (label.textContent !== text) label.textContent = text;
    el.classList.toggle("settled", !!s.settled);
    const passes = Math.max(1, s.passes || 1);
    const within = ((s.pass || 1) - 1 + (s.at + 1) / Math.max(1, s.of)) / passes;
    el.querySelector("b").style.width = `${s.settled ? 100 : Math.round(100 * within)}%`;
  });
}

/// THE LIST, keyed by task: a new card slides in at the top and the ones under
/// it glide down to make room; a card whose state changed changes in place.
const computeKeyOf = (t) => (t.identity ? taskKey(t) : `${t.kind}|${t.at}`);
const computeCardState = (t) => ((t.kind === "board" && t.identity) || t.kind === "riven_gain" ? t.state || "waiting" : "local");
function computePillHtml(t, fresh) {
  const n = computeCount;
  const s = computeCardState(t);
  if (s === "local") return `<span class="rt-pill rt-gone">${escHtml(tr("≈ {n} points").replace("{n}", n(taskPts(t))))}</span>`;
  if (s === "confirmed") return `<span class="rt-pill rt-ok${fresh ? " rt-fresh" : ""}"><svg class="rt-tick" viewBox="0 0 12 12" aria-hidden="true"><path d="M2 6.5 5 9.2 10 3"/></svg>${
    escHtml(tr("confirmed +{n}").replace("{n}", n(taskPts(t))))}</span>`;
  if (s === "checking") return `<span class="rt-pill rt-check">${aT("results differ — the server is checking")}</span>`;
  if (s === "gone") return `<span class="rt-pill rt-gone">${aT("not counted — the row was no longer owed")}</span>`;
  return `<span class="rt-pill rt-wait"><span class="rt-dot"></span>${escHtml(tr("waiting for another device · about +{n}").replace("{n}", n(taskPts(t))))}</span>`;
}
function computeCompactCardHtml({ tag = "div", attrs = "", image, name, sub = "", result = "", side = "" }) {
  return `<${tag} class="rt-card" ${attrs}>${image ? `<img src="${escHtml(image)}" alt="">` : "<span></span>"}
    <span class="rt-copy"><span class="rt-name">${name}</span><span class="rt-sub">${sub}</span>
      ${result ? `<span class="rt-result">${result}</span>` : ""}</span><span class="rt-side">${side}</span></${tag}>`;
}
function computeCardEl(t) {
  const w = computeWeaponOf(t);
  const tpl = document.createElement("template");
  tpl.innerHTML = computeCompactCardHtml({
    attrs: `data-auth="compute-task" data-key="${escHtml(computeKeyOf(t))}" data-state="${escHtml(computeCardState(t))}" role="button" tabindex="0"`,
    image: w?.image ? IMG(w.image) : "",
    name: `${computeKind(t).verb ? `<span class="rt-verb" data-verb="${escHtml(computeKind(t).verb)}">${aT(computeKind(t).verb)}</span>` : ""}${escHtml(w ? tr(w.name) : tr(computeKind(t).name))}`,
    sub: escHtml(computeSubOf(t, w)), result: t.score != null ? computeResultHtml(t) : "",
    side: `<span data-pill>${computePillHtml(t, false)}</span><span class="rt-when" data-when></span>`,
  });
  return tpl.content.firstElementChild;
}
let computeDetail = null;
function computeLiveList(root) {
  const list = root.querySelector("[data-list]");
  const held = computeJustDone && Date.now() < computeJustDone.until ? computeJustDone.task.at : null;
  const page = computeSlice(computeLog().filter((t) => t.at !== held), "recent");
  const log = page.rows;
  root.querySelector("[data-empty]").hidden = page.total > 0 || held !== null;
  const pager = root.querySelector("[data-pager]"), signature = `${page.page}|${page.pages}|${page.total}|${LANG}`;
  if (pager.dataset.signature !== signature) { pager.innerHTML = computePagerHtml(page); pager.dataset.signature = signature; }
  const have = new Map([...list.querySelectorAll(":scope > .rt-card")].map((el) => [el.dataset.key, el]));
  const first = !list.dataset.drawn;
  list.dataset.drawn = "1";
  const tops = new Map([...have.values()].map((el) => [el, el.getBoundingClientRect().top]));
  const still = computeStill();
  const want = [];
  let lands = 0;
  for (const t of log) {
    const key = computeKeyOf(t);
    let el = have.get(key);
    if (!el) {
      el = computeCardEl(t);
      if (!first && !still && Date.now() - t.at < 60_000) {
        el.classList.add("rt-arrive");
        el.addEventListener("animationend", () => el.classList.remove("rt-arrive"), { once: true });
      }
    } else if (el.dataset.state !== computeCardState(t)) {
      el.dataset.state = computeCardState(t);
      const fresh = el.dataset.state === "confirmed";
      el.querySelector("[data-pill]").innerHTML = computePillHtml(t, fresh && !still);
      if (fresh) computeCelebrate(el, t, lands++);
    }
    const when = `${computeAgo(t.at)} · ${computeTook(taskWallMs(t))}`;
    const w = el.querySelector("[data-when]");
    if (w.textContent !== when) w.textContent = when;
    const open = computeOpenTask === key;
    el.classList.toggle("rt-open", open);
    want.push(el);
    const weapon = computeWeaponOf(t);
    if (open && weapon && t.record) {
      const sig = `${key}|${t.state}`;
      if (!computeDetail || computeDetail.sig !== sig) {
        const tpl = document.createElement("template");
        tpl.innerHTML = computeTaskDetail(t, weapon).trim();
        computeDetail = { sig, el: tpl.content.firstElementChild };
      }
      want.push(computeDetail.el);
    }
  }
  if (!computeOpenTask) computeDetail = null;
  let cur = list.firstElementChild;
  for (const el of want) {
    if (el === cur) cur = cur.nextElementSibling;
    else list.insertBefore(el, cur);
  }
  while (cur) { const next = cur.nextElementSibling; cur.remove(); cur = next; }
  if (still) return;
  for (const [el, top] of tops) {
    if (!el.isConnected) continue;
    const dy = top - el.getBoundingClientRect().top;
    if (Math.abs(dy) > 1) el.animate([{ transform: `translateY(${dy}px)` }, { transform: "none" }], { duration: 450, easing: "cubic-bezier(.2,.8,.2,1)" });
  }
}
/// CONFIRMED: the card lights, and its points fly to today's gold tile, which
/// counts them in as they land — several at once go one after another.
function computeCelebrate(el, t, order) {
  el.classList.add("rt-lit");
  setTimeout(() => el.classList.remove("rt-lit"), 1600 + order * 160);
  devicePointsAt = 0;
  const asked = loadDevicePoints();
  const glow = () => {
    const g = document.querySelector("#rt-live [data-gold]");
    if (!g) return;
    g.classList.add("rt-glow");
    setTimeout(() => g.classList.remove("rt-glow"), 900);
  };
  const pill = el.querySelector("[data-pill]"), target = document.querySelector('#rt-live [data-tile="points"]');
  const pts = taskPts(t);
  if (computeStill() || !pill || !target || !pts) { Promise.resolve(asked).then(() => { computeLive(); glow(); }); return; }
  computeInFlight += pts;
  const a = pill.getBoundingClientRect(), b = target.getBoundingClientRect();
  const fly = document.createElement("div");
  fly.className = "rt-fly";
  fly.textContent = `+${computeCount(pts)}`;
  fly.style.left = `${a.left + a.width / 2 - 14}px`;
  fly.style.top = `${a.top - 6}px`;
  document.body.append(fly);
  const dx = b.left + 10 - (a.left + a.width / 2 - 14), dy = b.top - (a.top - 6);
  fly.animate([
    { transform: "translate(0,0) scale(1)", opacity: 0 },
    { transform: "translate(0,-14px) scale(1.15)", opacity: 1, offset: 0.18 },
    { transform: `translate(${dx}px,${dy}px) scale(.8)`, opacity: 0.9 },
  ], { duration: 950, delay: order * 160, easing: "cubic-bezier(.5,0,.3,1)", fill: "backwards" }).finished
    .catch(() => null)
    .then(() => Promise.resolve(asked))
    .then(() => { fly.remove(); computeInFlight = Math.max(0, computeInFlight - pts); computeLive(); glow(); });
}
/// ONE TASK OPENED: how far it has come, the fight, the build as the builder
/// draws it, and the way into both.
function computeTaskDetail(t, w) {
  const clock = (ms) => (ms ? new Date(ms).toLocaleTimeString(accountLocale()) : "");
  const st = t.state;
  const step = (on, label, note) => `<div class="tl-step${on ? " on" : ""}"><span class="tl-dot"></span><b>${aT(label)}</b><small>${escHtml(note || "")}</small></div>`;
  const third = st === "checking" ? step(true, "the server is checking", "") : st === "gone" ? step(false, "no longer owed", "")
    : step(st === "confirmed", "another volunteer confirmed", st === "confirmed" ? `${clock(t.confirmedAt)} · ${tr("another owner, another network")}` : tr("waiting"));
  const sim = `${weaponPath(w.id)}/simulator?task=${encodeURIComponent(computeKeyOf(t))}`;
  // A SEARCH SHOWS WHAT IT TRIED AND WHAT IT CONCLUDED: the same build card, as its answer.
  const search = t.kind === "riven_gain";
  const mode = t.mode || (t.record && t.record.mode);
  const here = search ? step(true, "searched here", `${clock(t.at)} · ${computeTookHtml(t)}${t.search ? ` · ${
    tr("{b} builds, {s} fights").replace("{b}", computeCount(t.search.builds)).replace("{s}", computeCount(t.search.fights))}` : ""}`)
    : step(true, "computed here", `${clock(t.at)} · ${computeTookHtml(t)}`);
  return `<div class="rt-detail"><div class="rt-h">${aT("Progress")}</div><div class="tl">
      ${step(true, "task taken", clock(t.started))}${here}${third}
      ${step(st === "confirmed", "points credited", st === "confirmed" ? `+${taskPts(t)}` : st === "gone" ? tr("none") : "")}</div>
    <div class="rt-h">${aT("The fight")}</div><dl class="rt-fight">
      <dt>${aT("Ruler")}</dt><dd>${escHtml(benchmarkName(t.ruler))}</dd>
      ${mode ? `<dt>${aT("Mode")}</dt><dd>${escHtml(modeLabel(w, mode))}</dd>` : ""}
      ${t.score != null ? `<dt>${aT(search ? "Best found" : "Result")}</dt><dd><b>${escHtml(fmtScore(t.score))}</b> ${escHtml(metricLabel(metricOf(t.metric)))}</dd>` : ""}</dl>
    <div class="rt-h">${aT(search ? "The answer: the best build the search found for this riven" : "The build")}</div>${cardOfState(boardRowState(w, taskRow(t)), w)}
    <div class="rt-acts"><a class="run-btn btn-sm" href="${escHtml(sim)}">${aT("Open this build in the simulator")}</a>
      <a class="ghost-btn btn-sm" href="${escHtml(weaponPath(w.id))}/benchmark">${aT("See this weapon's board")}</a></div></div>`;
}
/// A TASK OPENED FROM ITS LINK (`?task=`): its ruler's fight and its build, in
/// the simulator, from this browser's own list.
async function openComputeTask(w, key) {
  const t = computeLog().find((x) => computeKeyOf(x) === key);
  if (!t || t.weapon !== w.id || !t.record) return false;
  await agentDo("shell.preset.open", { bar: "scenario", preset: t.ruler }).catch(() => null);
  openBuildPreview(boardRowState(w, taskRow(t)), w.id);
  return true;
}

/// THE WHOLE PICTURE, above this browser's own: what the board asks for and
/// what is answering it, asked when the page opens and on every refresh, signed
/// in or not. Missing or expired counts remain unknown.
/// ONE OBJECT FOR EVERY READER (docs/BOARD.md §"Demand"): the bucket's own
/// address first, and the worker's copy of the same object where it is not reached.
let computeDemand = null;
let computeDemandExpiry = null;
function currentComputeDemand(d, at = serverNow()) {
  if (!d?.ok || d.v !== 1 || ![d.at, d.counts_at, d.expires_at].every(value => typeof value === "string"
    && Number.isFinite(Date.parse(value)) && new Date(value).toISOString() === value)
    || !(d.order_epoch === null || typeof d.order_epoch === "string" && Number.isFinite(Date.parse(d.order_epoch))
      && new Date(d.order_epoch).toISOString() === d.order_epoch)) return false;
  return Date.parse(d.counts_at) <= Date.parse(d.at) && Date.parse(d.at) <= at && at < Date.parse(d.expires_at)
    && (computingEpoch === undefined || computingEpoch === d.order_epoch);
}
function scheduleComputeDemandExpiry() {
  clearTimeout(computeDemandExpiry);
  computeDemandExpiry = null;
  if (!computeDemand) return;
  const remaining = Date.parse(computeDemand.expires_at) - serverNow();
  computeDemandExpiry = setTimeout(() => {
    computeDemandExpiry = null;
    if (!currentComputeDemand(computeDemand)) { computeDemand = null; computeRedraw(); }
    else scheduleComputeDemandExpiry();
  }, Math.max(1, remaining));
}
async function loadComputeDemand() {
  let r = await fetchJson(`${BOARD_ORIGIN}/demand.json`);
  if (!currentComputeDemand(r)) r = await accountCall("GET", "/api/board/demand");
  if (currentComputeDemand(r) && (!currentComputeDemand(computeDemand)
    || Date.parse(r.counts_at) >= Date.parse(computeDemand.counts_at))) computeDemand = r;
  else if (!currentComputeDemand(computeDemand)) computeDemand = null;
  scheduleComputeDemandExpiry();
}
/// HOURS AS A COUNTDOWN: days, hours and minutes, to the minute, the larger
/// units dropped while they are zero. The pace beside it says what it rests on.
function demandHours(h) {
  const all = Math.round(h * 60), d = Math.floor(all / 1440), hh = Math.floor((all % 1440) / 60), m = all % 60;
  const n = (x) => x.toLocaleString(accountLocale());
  if (!all) return tr("under a minute");
  if (d) return tr("{d} d {h} h {m} min").replace("{d}", n(d)).replace("{h}", n(hh)).replace("{m}", n(m));
  return hh ? tr("{h} h {m} min").replace("{h}", n(hh)).replace("{m}", n(m)) : tr("{m} min").replace("{m}", n(m));
}
/// EACH KIND OF ORDER BY ITS NAME, as the worker lists them (worker/contribution.js
/// `ORDER_KINDS`); a kind this page does not know yet is shown by its id.
const ORDER_KIND_NAMES = { rescore: "rescores after a model change {n}", sweep: "background leaderboard measurements {n}",
  new_build: "new builds {n}", refresh: "requested score refreshes {n}", riven_gain: "riven gains {n}", user_calculation: "player calculations {n}",
  board: "leaderboard calculations {n}", board_review: "leaderboard reviews {n}", chat: "riven analyses {n}", survey: "survey searches {n}",
  family_build: "related weapon searches {n}", verification: "result checks {n}", unattributed_calculation: "unattributed calculations {n}" };
const QUEUE_PIPELINE_STAGES = [
  ["computing", "Leased", "leased {n}", "seg-computing"],
  ["verifying", "Verifying", "verifying {n}", "seg-verifying"],
  ["ready", "Ready in pool", "in pool {n}", "seg-ready"],
  ["staged", "Queued on server", "on server {n}", "seg-staged"],
];
function validStageCounts(row, expectedTotal) {
  if (!row || typeof row !== "object") return null;
  const counts = {};
  let sum = 0;
  for (const [key] of QUEUE_PIPELINE_STAGES) {
    const v = row[key];
    if (!Number.isSafeInteger(v) || v < 0) return null;
    counts[key] = v;
    sum += v;
  }
  return sum === expectedTotal ? counts : null;
}
function validSplitCounts(row, expectedTotal) {
  if (!row || typeof row !== "object") return null;
  const { active, staged } = row;
  if (!Number.isSafeInteger(active) || active < 0 || !Number.isSafeInteger(staged) || staged < 0) return null;
  return active + staged === expectedTotal ? { active, staged } : null;
}
function computeZoneOrders(queue) {
  if (!queue || !Number.isSafeInteger(queue.total) || queue.total < 0 || !Array.isArray(queue.zones)) return null;
  let sum = 0, previous = -1;
  const orders = [];
  for (const pair of queue.zones) {
    if (!Array.isArray(pair) || pair.length !== 2) return null;
    const [zone, total] = pair;
    if (!Number.isInteger(zone) || zone <= previous || zone > 99 || !Number.isSafeInteger(total) || total < 1) return null;
    previous = zone;
    sum += total;
    orders.push({ zone, total });
  }
  if (sum !== queue.total) return null;
  if (Array.isArray(queue.zone_states) && queue.zone_states.length === orders.length) {
    const hasDetailed = queue.zone_states.some((z) => z && ("computing" in z || "verifying" in z || "ready" in z));
    if (hasDetailed) {
      const detailed = queue.zone_states.map((z, i) => z && z.zone === orders[i].zone && z.total === orders[i].total
        ? validStageCounts(z, orders[i].total) : null);
      if (detailed.every(Boolean)) orders.forEach((o, i) => { o.states = detailed[i]; });
    } else {
      const split = queue.zone_states.map((z, i) => z && z.zone === orders[i].zone && z.total === orders[i].total
        ? validSplitCounts(z, orders[i].total) : null);
      if (split.every(Boolean)) orders.forEach((o, i) => { o.split = split[i]; });
    }
  }
  return orders;
}
function computeQueuePipelineHtml(queue, total, n) {
  if (!queue) return "";
  if (queue.states !== undefined) {
    const full = validStageCounts(queue.states, total);
    if (!full) return "";
    const bar = total > 0 ? `<div class="demand-bar pipeline-bar">${QUEUE_PIPELINE_STAGES
      .filter(([key]) => full[key] > 0)
      .map(([key, , , cls]) => `<div class="${cls}" style="flex:${Math.max(full[key] / total, 0.018)}"></div>`).join("")}</div>` : "";
    const tiles = QUEUE_PIPELINE_STAGES.map(([key, label, , cls]) =>
      `<div class="demand-state"><span class="demand-dot ${cls}"></span><span class="demand-state-label">${aT(label)}</span><b>${escHtml(n(full[key]))}</b></div>`
    ).join("");
    return `${bar}<div class="demand-states">${tiles}</div>`;
  }
  const split = validSplitCounts(queue, total);
  if (split && split.staged > 0) {
    const segs = [["ready", split.active, "seg-ready"], ["staged", split.staged, "seg-staged"]].filter(([, v]) => v > 0);
    const bar = total > 0 ? `<div class="demand-bar pipeline-bar">${segs
      .map(([, v, cls]) => `<div class="${cls}" style="flex:${Math.max(v / total, 0.018)}"></div>`).join("")}</div>` : "";
    return `${bar}<div class="demand-states"><div class="demand-state"><span class="demand-dot seg-ready"></span><span class="demand-state-label">${aT("In active pool")}</span><b>${escHtml(n(split.active))}</b></div>
      <div class="demand-state"><span class="demand-dot seg-staged"></span><span class="demand-state-label">${aT("Queued on server")}</span><b>${escHtml(n(split.staged))}</b></div></div>`;
  }
  return "";
}
function computeDemandHtml() {
  const fresh = currentComputeDemand(computeDemand), d = fresh ? computeDemand : {};
  const n = (x) => Number(x || 0).toLocaleString(accountLocale());
  const big = (x) => `<b style="font-size:16px">${escHtml(x)}</b>`;
  const orders = d.queue !== undefined ? computeZoneOrders(d.queue) : Array.isArray(d.orders) && d.orders.every(o => o && typeof o.kind === "string"
    && Number.isSafeInteger(o.total) && o.total >= 0) ? d.orders : null;
  const owed = orders?.reduce((sum, o) => sum + o.total, 0);
  const counted = Number.isSafeInteger(owed) && owed >= 0;
  const pace = fresh && Number.isSafeInteger(d.per_hour?.volunteers) && d.per_hour.volunteers >= 0;
  const done = pace ? d.per_hour.volunteers : null;
  const sourceNames = { requested: "from user requests {n}", system: "system generated {n}", unattributed: "source unknown {n}" };
  const pipeline = counted && d.queue ? computeQueuePipelineHtml(d.queue, owed, n) : "";
  const list = (counted ? orders : []).filter(o => o.total).map(o => {
    const sources = Object.keys(sourceNames).map(key => o.sources?.[key]);
    const valid = sources.every(value => Number.isSafeInteger(value) && value >= 0) && sources.reduce((sum, value) => sum + value, 0) === o.total;
    const zoneDetail = o.states
      ? QUEUE_PIPELINE_STAGES.filter(([key]) => o.states[key] > 0).map(([key, , shortLabel]) => tr(shortLabel).replace("{n}", n(o.states[key]))).join(" · ")
      : o.split && o.split.staged > 0
        ? [["in pool {n}", o.split.active], ["on server {n}", o.split.staged]].filter(([, v]) => v > 0).map(([label, v]) => tr(label).replace("{n}", n(v))).join(" · ")
        : "";
    const source = zoneDetail || (valid ? Object.entries(sourceNames).filter(([key]) => o.sources[key]).map(([key, name]) =>
      tr(name).replace("{n}", n(o.sources[key]))).join(" · ") : "");
    const label = d.queue && Number.isInteger(o.zone) && o.zone >= 0 && o.zone <= 99
      ? tr("Zone {zone} · {n}").replace("{zone}", String(o.zone).padStart(2, "0"))
      : tr(ORDER_KIND_NAMES[o.kind] || `${o.kind} {n}`);
    return `<li><span>${escHtml(label.replace("{n}", n(o.total)))}</span>${
      source ? `<span class="set-note">${escHtml(source)}</span>` : ""}</li>`;
  }).join("");
  // EACH SURVEY IS A GOAL the reader can watch close: every riven shape of one
  // weapon, how many are confirmed and how many begun.
  const goals = (d.surveys || []).map((g) => {
    const w = (META && META.weapons || []).find((x) => x.id === g.weapon);
    const pct = (x) => (g.shapes ? Math.min(100, (100 * x) / g.shapes) : 0).toFixed(1);
    return `<div class="goal">${w && w.image ? `<img src="${IMG(w.image)}" alt="">` : "<span></span>"}<div style="min-width:0">
      <div class="goal-h"><b>${escHtml(tr("Every riven of {w}").replace("{w}", w ? tr(w.name) : g.weapon))}</b>
        <span>${escHtml(tr("{a} of {n} confirmed").replace("{a}", n(g.agreed)).replace("{n}", n(g.shapes)))}</span></div>
      <div class="goal-bar"><i class="begun" style="width:${pct(g.started)}%"></i><i style="width:${pct(g.agreed)}%"></i></div>
      <div class="set-note">${escHtml(tr("{n} begun · each shape uses the Four elements strategy, and counts once two owners on two networks agree").replace("{n}", n(g.started)))}${
        g.clear_hours == null ? "" : ` · ${escHtml(tr("done in {t}").replace("{t}", demandHours(g.clear_hours)))}`}</div></div></div>`;
  }).join("");
  const clearance = counted && owed > 0 && Number.isFinite(d.clear_hours) && d.clear_hours >= 0
    ? `<div class="kv"><dt>${aT("Cleared in")}</dt><dd>${big(demandHours(d.clear_hours))}
      <div class="set-note">${aT("at the last 24 hours' average compute")}</div></dd></div>` : "";
  const countedAt = d.counts_at ?? d.at;
  const updated = Number.isFinite(Date.parse(countedAt))
    ? tr("Updated {time}").replace("{time}", new Date(countedAt).toLocaleString(accountLocale())) : "";
  return `<div class="block" id="compute-demand"><div class="bh"><h2>${aT("Task queue")}</h2><span class="set-note" style="margin-left:auto">${
    escHtml(updated)}</span></div><div class="bb"><dl class="kvs">
    <div class="kv"><dt>${aT("Computing now")}</dt><dd><span class="online-dot"></span>${big(computingCount === null ? "—" : n(computingCount))} ${aT("devices")}</dd></div>
    <div class="kv"><dt>${aT("Total orders")}</dt><dd style="min-width:0">${big(counted ? n(owed) : "—")} ${aT("tasks")}${pipeline}${
      list ? `<ul class="order-list">${list}</ul>` : ""}</dd></div>
    ${goals ? `<div class="kv"><dt>${aT("Goals")}</dt><dd style="min-width:0">${goals}</dd></div>` : ""}
    <div class="kv"><dt>${aT("Done per hour")}</dt><dd>${big(done === null ? "—" : n(done))} ${aT("rows of scores")}${
      pace ? `<div class="set-note">${aT("the last 24 hours' average")}</div>` : ""}</dd></div>
    ${clearance}
  </dl></div></div>`;
}

/// THE NAV'S COUNT: how many computers are computing for WFSim now, read from
/// the work signal (`work.json`, 69-board-work.js `SIGNAL_URL`), which the edge
/// answers and no worker sees — when the page starts, each minute on the compute
/// page and at most every five minutes anywhere else. The number as it is, zero
/// too, and nothing where it cannot be read.
/// Home, support, the bar and the compute page draw this same live count.
let computingCount = null;
let computingEpoch;
let computingAskedAt = 0;
const COMPUTING_EVERY_MS = 60_000;
const COMPUTING_AWAY_EVERY_MS = 5 * 60_000;
async function navComputing() {
  const el = document.getElementById("compute-count");
  // NOT ON A DEV SERVER: it hands out no work, and the live count is not its own.
  if (!el || document.hidden || !WASM) return;
  const every = ["/", "/weapons", "/compute", "/support"].includes(location.pathname) ? COMPUTING_EVERY_MS : COMPUTING_AWAY_EVERY_MS;
  // A SECOND OF SLACK so the minute's tick is not skipped by its own jitter.
  if (Date.now() - computingAskedAt < every - 1000) return;
  computingAskedAt = Date.now();
  const r = await fetch(SIGNAL_URL, { cache: "no-cache" }).then((x) => (x.ok ? x.json() : null)).catch(() => null);
  if (!r || !Number.isSafeInteger(r.computing) || r.computing < 0) return;
  computingCount = r.computing;
  computingEpoch = r.order_epoch === null || typeof r.order_epoch === "string" && Number.isFinite(Date.parse(r.order_epoch))
    ? r.order_epoch : undefined;
  if (computeDemand && !currentComputeDemand(computeDemand)) { computeDemand = null; scheduleComputeDemandExpiry(); }
  const n = computingCount.toLocaleString(accountLocale());
  el.innerHTML = `<span class="online-dot"></span>${escHtml(n)}`;
  el.title = tr("{n} devices computing WFSim together now").replace("{n}", n);
  el.hidden = false;
  computeLinkPaint();
  renderHomeTally();
  renderSupportCounts();
  computeRedraw();
}
navComputing();
setInterval(navComputing, COMPUTING_EVERY_MS);
addEventListener("visibilitychange", navComputing);

function computePage() {
  const cards = [computeDemandHtml(), computeOverviewHtml(), computeCommunityHtml(), computeHereHtml(), computeDevicesHtml(), computeCliHtml(), computeRecentHtml(), ledgerHereHtml(), ledgerAccountHtml()]
    .map((html, i) => html.replace('id="', `data-layout-order="${i}" id="`)).join("");
  return `<div id="compute-workspace" class="compute-workspace" data-card-layout data-lang="${escHtml(LANG)}">
    <div id="compute-intro" class="compute-intro" data-layout-header><div><h1 class="page">${aT("Compute together")}</h1>
      <p class="set-note">${aT("The volunteers' devices compute WFSim's free features together. Everything they compute is free for every player, and WFSim never makes money from it.")}</p></div></div>${cards}</div>`;
}

/// DRAWN: this browser's points asked, the account's devices asked once per
/// account however the reader arrived — signing in on this page included — and
/// again every half minute while the page stays open, and a device claimed
/// before it had a name given its guess. Cheap when called again, which every
/// redraw does.
let computeTimer = null;
let computeAskedFor = null;
let computeClock = null;
function computeOpened() {
  Promise.resolve(loadDevicePoints()).then(computeLive);
  computeLive();
  // THE CLOCKS ON THE PAGE — a task's time, each card's age — every second.
  if (!computeClock) computeClock = setInterval(() => {
    if (authKindOf(location.pathname) !== "compute") { clearInterval(computeClock); computeClock = null; return; }
    computeLive();
  }, 1000);
  const who = accountState.account && accountState.account.id;
  if (who) deviceGuessReady();
  if (who && computeAskedFor !== who) { computeAskedFor = who; computeRefresh(); }
  // ONCE A VISIT, NEVER A RENDER: this runs on every redraw, and a redraw asked
  // for here redrew for ever — the page froze.
  if (!computeTimer) {
    computeTimer = setInterval(computeRefresh, 30000);
    Promise.all([loadComputeDemand(), navComputing(), loadTaskStates(), loadLedgers(), Date.now() - tallyAt >= TALLY_EVERY_MS ? loadHomeTally() : null]).then(computeRedraw);
  }
}
async function computeRefresh() {
  if (authKindOf(location.pathname) !== "compute") { clearInterval(computeTimer); computeTimer = null; computeAskedFor = null; return; }
  const ledgers = Date.now() - ledgerAskedAt >= LEDGER_EVERY_MS || ledgerAskedFor !== ((accountState.account || {}).id || null);
  await Promise.all([loadComputeDemand(), navComputing(), loadTaskStates(), ledgers ? loadLedgers() : null]);
  if (!accountState.account) return computeRedraw();
  const owner = accountState.account.id;
  await loadDevices();
  if (accountState.account?.id !== owner) return;
  const own = computeOwnId();
  const mine = devicesState && devicesState.devices.find((d) => d.id === own && !d.label);
  if (mine) {
    const label = await deviceGuessReady();
    if (accountState.account?.id !== owner) return;
    await accountCall("POST", "/api/account/devices/label", { id: own, label });
    await loadDevices();
  }
  computeRedraw();
}

/// THE PAGE'S BUTTONS, through the account pages' one click handler.
async function computeAct(el, what) {
  if (what.startsWith("device-bulk-")) return deviceBatchAct(what.slice("device-bulk-".length));
  if (what === "compute-device-link-approve") return deviceLinkApprove();
  const id = el.dataset.id;
  if (what === "compute-reload") return reloadForRelease();
  if (what === "compute-settings") {
    const settings = $("compute-browser");
    if (settings) { setFold(settings, false); settings.scrollIntoView({ block: "nearest", behavior: computeStill() ? "instant" : "smooth" }); }
    return;
  }
  if (what === "compute-page") {
    computePages[el.dataset.pageKey] = Math.max(0, Number(el.dataset.page) || 0);
    if (el.dataset.pageKey === "devices" && deviceBatch?.open) { redrawDeviceList(); return; }
    if (el.dataset.pageKey === "recent") computeOpenTask = null;
  }
  if (what.startsWith("compute-ledger")) return ledgerAct(el, what);
  else if (what === "device-rename") computeEditing = id;
  else if (what === "device-rename-cancel" || what === "device-remove-cancel") { computeEditing = null; computeRemoving = null; }
  else if (what === "device-remove") computeRemoving = id;
  else if (what === "compute-task") computeOpenTask = computeOpenTask === el.dataset.key ? null : el.dataset.key;
  else if (what === "device-rename-save") {
    const v = ($("device-label") || {}).value || "";
    const r = await accountCall("POST", "/api/account/devices/label", { id, label: v });
    if (!(r && r.ok)) { presetToast(tr("That name cannot be used.")); return; }
    computeEditing = null;
    await loadDevices();
  } else if (what === "device-remove-confirm") {
    const r = await accountCall("POST", "/api/account/devices/remove", { id });
    if (r && r.ok) { computeRemoving = null; await loadDevices(); }
  }
  renderAuthPage("compute");
}
