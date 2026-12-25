// ---- UTILITY ----------------------------------------------------------------
//
// The game's live state, reminders and multilingual dictionary (docs/UI.md).
// Each live-state tab registers in `UTILITY_KINDS` (worker/world.js).

/// Each tab is `[path, title]`.
const UTILITY_TABS = [["fissures", "Void Fissures"], ["arbitrations", "Arbitrations"],
  ["reminders", "Reminders"], ["dictionary", "Dictionary"], ["drops", "Drop Tables"]];
const utilityTitle = (tab) => (UTILITY_TABS.find(([t]) => t === tab) || UTILITY_TABS[0])[1];
/// EACH KIND, by the worker's `kind`: `{ tab, render(), describe(item),
/// nameOf(key, names, value), attributes: [[key]], build(box), next(r),
/// possible(r), stats(r, open) }` — `attributes` are what a reminder may hold,
/// in the order its editor offers them; `build` draws a reminder made from
/// nothing into the Reminders tab; `next`, for a kind known ahead, says when a
/// reminder fires next; `possible` says whether anything can ever match it
/// (null: not known yet); `stats` says how often one like it comes.
const UTILITY_KINDS = {};
let utilityTab = null;
let utilityShortcutAccount = null;
let utilityShortcutRequest = null;
let utilityShortcuts = [];
let utilityPanel = null;

/// A NAME FROM THE WORKER is `{en, zh}`; a missing one is the id it names.
const worldName = (n, id) => (n && (n[LANG] || n[baseLocale(LANG)] || n.en)) || id || "";

/// TIME LEFT, as h:mm:ss — the same in every language.
function utilityLeft(ms) {
  const s = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(s / 3600), m = Math.floor(s / 60) % 60;
  return `${h}:${String(m).padStart(2, "0")}:${String(s % 60).padStart(2, "0")}`;
}

function showUtility(tab) {
  if (tab !== utilityTab) reminderDraft = null;
  utilityTab = tab;
  if (tab === "reminders") {
    reminderRead();
    $("rem-toasts")?.replaceChildren();
  } else reminderHistory = null;
  renderUtility();
  refreshUtilityShortcuts();
  if (tab !== "dictionary" && Date.now() - worldAt >= WORLD_ON_PAGE_MS) worldLoad().then(renderUtility);
  utilityClock();
}

const utilityAccountLinks = () => accountState.account?.id === utilityShortcutAccount ? utilityShortcuts : [];
const utilityPanelHref = (id) => `/utility/${UTILITY_TABS[0][0]}?tool=${encodeURIComponent(id)}`;

function renderUtilityTabs(selected = null) {
  const unread = reminderHits().filter((h) => !h.read).length;
  const tabs = UTILITY_TABS.map(([t, title]) => `<a class="mtab${!selected && t === utilityTab ? " sel" : ""}" href="/utility/${t}">${
    escHtml(tr(title))}${t === "reminders" && unread ? ` <span class="tbadge">${unread}</span>` : ""}</a>`);
  const links = utilityAccountLinks();
  const shortcuts = [];
  for (const item of links) {
    const name = escHtml(worldName(item.names));
    if (item.module) {
      tabs.push(`<a class="mtab${item.id === selected ? " sel" : ""}" href="${utilityPanelHref(item.id)}"${item.id === selected ? ' aria-current="page"' : ""}>${name}</a>`);
    } else {
      shortcuts.push(`<a class="ghost-btn" data-native href="${escHtml(item.path)}">${name}</a>`);
    }
  }
  const nav = $("utility-tabs");
  nav.classList.toggle("has-utility-shortcuts", links.length > 0);
  nav.innerHTML = tabs.join("") + (shortcuts.length ? `<div class="utility-shortcuts">${shortcuts.join("")}</div>` : "");
}

function clearUtilityPanel() {
  if (!utilityPanel) return;
  utilityPanel.cleanup?.();
  utilityPanel = null;
  const panel = $("utility-tool-panel");
  panel.replaceChildren();
  panel.hidden = true;
}

function renderUtilityPanel(tool) {
  const key = JSON.stringify([utilityShortcutAccount, tool.module, location.search]);
  if (utilityPanel?.key === key) return;
  clearUtilityPanel();
  const host = $("utility-tool-panel");
  host.hidden = false;
  host.textContent = tr("Loading…");
  const pending = { key, cleanup: null };
  utilityPanel = pending;
  import(tool.module).then((panel) => {
    if (utilityPanel !== pending) return;
    const body = document.createElement("div");
    host.replaceChildren(body);
    pending.cleanup = panel.mount(body, utilityPanelHref(tool.id));
  }).catch(() => {
    if (utilityPanel !== pending) return;
    host.textContent = tr("Could not load this page.");
    const retry = document.createElement("button");
    retry.type = "button";
    retry.className = "ghost-btn small";
    retry.textContent = tr("Retry");
    retry.addEventListener("click", () => location.reload());
    host.append(" ", retry);
  });
}

function refreshUtilityShortcuts() {
  const account = accountState.account?.id ?? null;
  const changed = account !== utilityShortcutAccount;
  if (changed) {
    utilityShortcutAccount = account;
    utilityShortcutRequest = null;
    utilityShortcuts = [];
  }
  if (!utilityTab || $("utility-page").hidden) return;
  if (changed) renderUtility();
  if (!account || utilityShortcutRequest) return;
  const request = accountCall("GET", "/api/cloud/tools");
  utilityShortcutRequest = request;
  request.then((result) => {
    if (utilityShortcutRequest !== request || accountState.account?.id !== account) return;
    if (!result?.ok || !Array.isArray(result.tools)) { utilityShortcutRequest = null; return; }
    utilityShortcuts = result.tools.filter((item) => typeof item?.path === "string" &&
      /^\/api\/cloud\/[a-z0-9-]+(?:\/[a-z0-9-]+)*$/.test(item.path) && typeof item.names?.en === "string" &&
      (!item.module || (typeof item.id === "string" && /^[a-z][a-z0-9-]{0,39}$/.test(item.id) && item.module === item.path + "/panel.js")));
    if (!$("utility-page").hidden) renderUtility();
  });
}

function renderUtility() {
  renderBell();
  if (!utilityTab || $("utility-page").hidden) return;
  const wanted = new URLSearchParams(location.search).get("tool");
  const tool = wanted && utilityAccountLinks().find((item) => item.module && item.id === wanted);
  $("h-utility").textContent = tool ? worldName(tool.names) : tr(utilityTitle(utilityTab));
  for (const [t] of UTILITY_TABS) $(`utility-${t}`).hidden = !!tool || t !== utilityTab;
  renderUtilityTabs(tool?.id);
  if (tool) { renderUtilityPanel(tool); return; }
  clearUtilityPanel();
  if (utilityTab === "dictionary") showDictionary();
  else if (utilityTab === "drops") showDrops();
  else if (utilityTab === "reminders") renderReminders();
  else Object.values(UTILITY_KINDS).forEach((k) => { if (k.tab === utilityTab) k.render(); });
}

/// THE STATE WHERE THE PAGE CANNOT SHOW IT: still loading, or unreachable.
/// Null when there is a world to draw.
function worldWaitHtml() {
  if (world) return null;
  return worldFailed
    ? `<div class="sim-empty">${escHtml(tr("The world state could not be reached."))} <button type="button" class="ghost-btn small" data-world-retry>${escHtml(tr("Retry"))}</button></div>`
    : `<div class="sim-empty">${loadingHtml()}</div>`;
}
document.addEventListener("click", (e) => {
  if (e.target.closest("[data-world-retry]")) { worldFailed = false; renderUtility(); worldLoad().then(renderUtility); }
});

// ---- THE FEED ---------------------------------------------------------------

/// THE WORLD AS THE WORKER LAST ANSWERED — `{read_at_ms, items}` — or null.
let world = null;
let worldAsk = null;
let worldFailed = false;
let worldAt = 0;
/// Asked each minute while a Utility page is open — DE refreshes its file each
/// minute — and every two minutes elsewhere while a reminder waits, since what
/// it waits for stays open for most of an hour.
const WORLD_ON_PAGE_MS = 60_000;
const WORLD_ELSEWHERE_MS = 120_000;

/// THE LIVE SITE, from a dev server and the desktop client too: the worker is
/// the only reader of DE's file and answers any origin.
function worldLoad() {
  if (worldAsk) return worldAsk;
  worldAsk = (async () => {
    try {
      const r = await fetch(`${LIVE_ORIGIN}/api/world`, { cache: "no-cache" });
      const j = await r.json();
      if (!j.ok) throw new Error(j.error);
      world = j;
      worldFailed = false;
    } catch (_) {
      worldFailed = true;
    } finally {
      worldAt = Date.now();
      worldAsk = null;
    }
    reminderCheck();
  })();
  return worldAsk;
}
/// What is open now, of one kind; null before the first answer.
const worldOf = (kind) => world && world.items.filter((x) => x.kind === kind && x.ends_at_ms > Date.now());

/// EVERYTHING A REMINDER CAN NAME, open or not — `{tiers, missions, planets,
/// nodes}`, and every fissure combination seen with how often it came — asked
/// once, when a reminder is first built from nothing or listed.
let worldNames = null;
let worldNamesAsk = null;
let worldNamesFailed = false;
let worldNamesAt = 0;
/// The worker keeps its answer this long; a list on screen longer asks again,
/// so how long ago the last fissure opened follows the log.
const WORLD_NAMES_MS = 600_000;
const worldNamesStale = () => Date.now() - worldNamesAt >= WORLD_NAMES_MS;
function worldNamesLoad() {
  if (worldNamesAsk) return worldNamesAsk;
  if (worldNames && !worldNamesStale()) return Promise.resolve();
  worldNamesFailed = false;
  worldNamesAsk = fetch(`${LIVE_ORIGIN}/api/world/names`).then((r) => r.json())
    .then((j) => { if (!j.ok) throw new Error(j.error); worldNames = j; })
    .catch(() => { worldNamesFailed = !worldNames; })
    .finally(() => { worldNamesAsk = null; worldNamesAt = Date.now(); });
  return worldNamesAsk;
}

/// ONE CLOCK: each second the countdowns on screen move and an ended row
/// leaves; the feed is asked again when it is due. It stops when there is
/// neither a Utility page on screen nor a reminder to watch for.
let utilityTimer = null;
function utilityClock() {
  if (utilityTimer) return;
  utilityTimer = setInterval(() => {
    const onPage = !$("utility-page").hidden;
    if (!onPage && !reminders().length) { clearInterval(utilityTimer); utilityTimer = null; return; }
    const onWorldTab = onPage && utilityTab !== "dictionary";
    if ((onWorldTab || reminders().length) && !worldAsk
      && Date.now() - worldAt >= (onWorldTab ? WORLD_ON_PAGE_MS : WORLD_ELSEWHERE_MS)) worldLoad().then(renderUtility);
    const now = Date.now();
    let ended = false;
    document.querySelectorAll(`${onPage ? "#utility-page [data-ends], " : ""}#rem-bell.open [data-ends], #rem-toasts [data-ends]`).forEach((el) => {
      const left = Number(el.dataset.ends) - now;
      if (left <= 0) ended = true;
      el.textContent = utilityLeft(left);
    });
    if (ended) renderUtility();
  }, 1000);
}

// ---- REMINDERS --------------------------------------------------------------
//
// KEPT IN THIS BROWSER, synced to a signed-in account like a saved build
// (37-sync.js), and fired while the site is open, on any page. A reminder is
// `{id, kind, attributes, names, made_at_ms, quiet?}` and matches an item of its
// kind whose attributes hold every one it states (`reminderMatches`).

const REMINDERS_KEY = "wfsim-reminders";
/// Items a reminder already fired for (id → its end), so one fires once.
const REMINDERS_SEEN_KEY = "wfsim-reminders-seen";
/// What fired, newest first: `{id, reminder, kind, attributes, names, ends_at_ms, at_ms, read}`.
const REMINDERS_HITS_KEY = "wfsim-reminders-hits";
const REMINDERS_HITS_MAX = 30;
/// 1 when the reader asked for a system notification, before the choice moved
/// to `NOTIFY_KEY` (49-notices.js), which still honours it.
const REMINDERS_SYSTEM_KEY = "wfsim-reminders-system";

function storedJson(key, empty) {
  try { const v = JSON.parse(localStorage.getItem(key)); return v == null ? empty : v; } catch (_) { return empty; }
}
function storeJson(key, v) {
  try { localStorage.setItem(key, JSON.stringify(v)); } catch (_) { /* this page only */ }
}
const reminders = () => { const v = storedJson(REMINDERS_KEY, []); return Array.isArray(v) ? v : []; };
const reminderHits = () => { const v = storedJson(REMINDERS_HITS_KEY, []); return Array.isArray(v) ? v : []; };
const reminderMatches = (r, item) => item.kind === r.kind
  && Object.entries(r.attributes || {}).every(([k, v]) => item.attributes[k] === v);

/// A NEW REMINDER, and what it already matches counts as seen: the reader is
/// looking at it, so it is not news.
function reminderAdd(kind, attributes, names) {
  const r = { id: Math.random().toString(36).slice(2, 12), kind, attributes, names, made_at_ms: Date.now() };
  storeJson(REMINDERS_KEY, [...reminders(), r]);
  const seen = storedJson(REMINDERS_SEEN_KEY, {});
  for (const item of (world ? world.items : [])) if (reminderMatches(r, item)) seen[item.id] = item.ends_at_ms;
  storeJson(REMINDERS_SEEN_KEY, seen);
  utilityClock();
  syncSoon();
  return r;
}
function reminderRemove(id) {
  storeJson(REMINDERS_KEY, reminders().filter((r) => r.id !== id));
  syncSoon();
}
/// A QUIET REMINDER fires into the bell only — no card, no system notification.
function reminderQuiet(id) {
  storeJson(REMINDERS_KEY, reminders().map((r) => r.id !== id ? r
    : r.quiet ? Object.fromEntries(Object.entries(r).filter(([k]) => k !== "quiet")) : { ...r, quiet: true }));
  syncSoon();
}

/// ON EVERY ROUTE: a reader with a reminder has the clock running, and a first
/// answer asked for, whichever page they are on.
function reminderWatch() {
  if ($("utility-page").hidden) reminderHistory = null;
  renderUtility();
  if (!reminders().length) return;
  utilityClock();
  if (!world && !worldAsk && !worldAt) worldLoad().then(renderUtility);
}

/// WHAT FIRED SINCE THE LAST ANSWER: each open item a reminder matches and has
/// not fired for. It is kept under the bell and counted on it; a reminder not
/// set quiet also says it in a card in the corner, and — if the reader asked
/// and the tab is in the background — in a system notification.
function reminderCheck() {
  if (!world) return;
  const rs = reminders();
  const now = Date.now();
  const seen = Object.fromEntries(Object.entries(storedJson(REMINDERS_SEEN_KEY, {})).filter(([, end]) => end > now));
  const fresh = [];
  for (const item of world.items) {
    if (item.ends_at_ms <= now || seen[item.id]) continue;
    // WHAT WAS OPEN WHEN A REMINDER WAS MADE IS NOT NEWS to it, on whichever
    // browser it was made: one synced here would otherwise fire at once.
    const r = rs.find((x) => reminderMatches(x, item) && !(item.started_at_ms < (x.made_at_ms || 0)));
    if (!r) continue;
    seen[item.id] = item.ends_at_ms;
    fresh.push({ id: item.id, reminder: r.id, kind: item.kind, attributes: item.attributes, names: item.names, ends_at_ms: item.ends_at_ms, at_ms: now, read: false });
  }
  storeJson(REMINDERS_SEEN_KEY, seen);
  if (!fresh.length) return;
  storeJson(REMINDERS_HITS_KEY, [...fresh, ...reminderHits()].slice(0, REMINDERS_HITS_MAX));
  // WHERE IT IS SAID is the bell's (49-notices.js): a card and a system
  // notification for each one not set quiet, and the bell for all of them.
  const loud = fresh.filter((h) => !(rs.find((x) => x.id === h.reminder) || {}).quiet);
  if (utilityTab === "reminders" && !$("utility-page").hidden) reminderRead();
  else noticeCards("reminders", loud.map((h) => ({ title: (UTILITY_KINDS[h.kind] || { describe: () => h.kind }).describe(h),
    ends: h.ends_at_ms, link: "/utility/reminders" })));
  noticeSystem("reminders", loud.map((h) => ({ tag: h.id, body: reminderSay(h), link: "/utility/reminders" })));
  renderUtility();
}

/// ONE FIRED ITEM IN A SENTENCE: what it is, and how long it stays open.
const reminderSay = (h) => trF("{what} is open — {left} left", {
  what: (UTILITY_KINDS[h.kind] || { describe: () => h.kind }).describe(h),
  left: utilityLeft(h.ends_at_ms - Date.now()) });
function reminderRead() {
  const hs = reminderHits();
  if (hs.some((h) => !h.read)) storeJson(REMINDERS_HITS_KEY, hs.map((h) => ({ ...h, read: true })));
}

/// A REMINDER IN WORDS: each attribute it holds, by name. The names were
/// copied from the item it was made from; an item on screen now that carries
/// the same attribute names it instead, so a corrected name reaches it.
function reminderLabel(r) {
  const kind = UTILITY_KINDS[r.kind];
  if (!kind) return r.kind;
  const live = worldOf(r.kind) || [];
  return kind.attributes.filter(([k]) => k in (r.attributes || {})).map(([k]) => {
    const v = r.attributes[k];
    const now = live.find((x) => x.attributes[k] === v);
    return kind.nameOf(k, now ? now.names : r.names, v);
  }).join(" · ");
}

/// UNDER A REMINDER: how many it matches open now, or, for a kind known ahead
/// and nothing open, when it fires next. Missing from the available data is
/// reported without claiming that the game has never opened such a mission.
function reminderStatus(r) {
  const open = (worldOf(r.kind) || []).filter((x) => reminderMatches(r, x)).length;
  const kind = UTILITY_KINDS[r.kind];
  if (!open && kind && kind.possible && kind.possible(r) === false) return { text: tr("No matching mission found"), never: true };
  const next = !open && kind && kind.next ? kind.next(r) : null;
  const stats = kind && kind.stats ? kind.stats(r, open) : null;
  return { text: [next || trF("{n} open now", { n: open }), stats].filter(Boolean).join(" · "), never: false };
}

/// A MOMENT PAST, as how long ago, in the same units.
function utilityAgo(ms) {
  const m = Math.floor((Date.now() - ms) / 60000);
  if (m < 1) return tr("just now");
  if (m < 60) return trF("{n} min ago", { n: m });
  const h = Math.floor(m / 60);
  return h < 48 ? trF("{n} h ago", { n: h }) : trF("{n} d ago", { n: Math.floor(h / 24) });
}

/// A MOMENT AHEAD, in the reader's own time zone: weekday, date and time.
const utilityWhen = (ms) => new Date(ms).toLocaleString(LANG === "en" ? "en-GB" : (LOCALE_BCP47[LANG] || "en-GB"),
  { weekday: "short", month: "numeric", day: "numeric", hour: "2-digit", minute: "2-digit" });

// ---- A REMINDER FROM A ROW --------------------------------------------------
//
// THE BELL ON A ROW opens, under it, the reminder being made: what it will hold,
// each a chip the reader turns off or on. One at a time, on any list; every
// chip off is no reminder, so Save waits.

/// `{kind, id, pick: Set}`, or null.
let reminderDraft = null;
const BELL_SVG = `<svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M18 8a6 6 0 0 0-12 0c0 7-3 9-3 9h18s-3-2-3-9"/><path d="M13.7 21a2 2 0 0 1-3.4 0"/></svg>`;

function reminderBellHtml(item) {
  const on = reminders().some((r) => reminderMatches(r, item));
  const open = reminderDraft && reminderDraft.id === item.id;
  return `<button type="button" class="fbell${on ? " on" : ""}${open ? " open" : ""}" data-rbell="${escHtml(item.id)}"
    title="${escHtml(tr(on ? "A reminder matches this" : "Remind me of ones like this"))}" aria-label="${
    escHtml(tr("Remind me of ones like this"))}">${BELL_SVG}</button>`;
}
/// The editor, when this row's is open; `lead` says what it reminds of.
function reminderDraftHtml(item, lead) {
  if (!reminderDraft || reminderDraft.id !== item.id) return "";
  const kind = UTILITY_KINDS[item.kind];
  const chips = kind.attributes.filter(([k]) => item.attributes[k] != null).map(([k]) =>
    filterChip(kind.nameOf(k, item.names, item.attributes[k]), reminderDraft.pick.has(k), `data-rpick="${k}"`)).join("");
  return `<div class="frem">
      <span class="slotf-lab">${escHtml(lead)}</span>
      <div class="slotf-row">${chips}</div>
      <div class="frem-act">
        <button type="button" class="ghost-btn small" data-rsave${reminderDraft.pick.size ? "" : " disabled"}>${escHtml(tr("Save reminder"))}</button>
        <button type="button" class="ghost-btn small" data-rcancel>${escHtml(tr("Cancel"))}</button>
      </div>
    </div>`;
}
/// THE BELLS AND THE EDITOR IN `box` answer clicks; `rows` are the items drawn,
/// and a new draft holds the attributes in `defaults` the item has.
function reminderDraftWire(box, rows, defaults) {
  box.querySelectorAll("[data-rbell]").forEach((el) => {
    el.onclick = () => {
      const item = rows.find((x) => x.id === el.dataset.rbell);
      reminderDraft = reminderDraft && reminderDraft.id === item.id ? null
        : { kind: item.kind, id: item.id, pick: new Set(defaults.filter((k) => item.attributes[k] != null)) };
      renderUtility();
    };
  });
  const ed = box.querySelector(".frem");
  const item = ed && rows.find((x) => reminderDraft && x.id === reminderDraft.id);
  if (!item) return;
  ed.querySelectorAll("[data-rpick]").forEach((el) => {
    el.onclick = () => {
      const k = el.dataset.rpick;
      if (reminderDraft.pick.has(k)) reminderDraft.pick.delete(k); else reminderDraft.pick.add(k);
      renderUtility();
    };
  });
  ed.querySelector("[data-rsave]").onclick = () => {
    if (!reminderDraft.pick.size) return;
    reminderAdd(item.kind, Object.fromEntries([...reminderDraft.pick].map((k) => [k, item.attributes[k]])), item.names);
    reminderDraft = null;
    renderUtility();
    presetToast(tr("Reminder saved"));
  };
  ed.querySelector("[data-rcancel]").onclick = () => { reminderDraft = null; renderUtility(); };
}

/// The kind the Reminders tab is building a reminder for.
let reminderNewKind = null;

let reminderHistory = null;
async function loadReminderHistory(history, before) {
  history.loading = true;
  history.failed = false;
  history.requestedBefore = before;
  try {
    const r = await fetch(`${LIVE_ORIGIN}/api/world/reminder-history`, {
      method: "POST", credentials: "omit", headers: { "content-type": "application/json" },
      body: JSON.stringify({ rules: history.rules, before }),
    });
    const j = await r.json();
    if (!j.ok || !Array.isArray(j.items)) throw new Error(j.error);
    history.items = before ? history.items.concat(j.items) : j.items;
    history.before = j.before;
    history.older ||= !!before;
  } catch (_) {
    history.failed = true;
  } finally {
    history.loading = false;
    history.at = Date.now();
    if (reminderHistory === history) renderUtility();
  }
}

function renderReminderHistory(rs) {
  const rules = rs.filter((r) => Object.hasOwn(UTILITY_KINDS, r.kind))
    .map(({ kind, attributes, made_at_ms }) => ({ kind, attributes: attributes || {}, made_at_ms: made_at_ms || 0 }));
  const key = JSON.stringify(rules);
  if (reminderHistory?.key !== key) {
    reminderHistory = { key, rules, items: [], before: null, loading: false, failed: false, older: false, at: 0 };
  }
  const h = reminderHistory;
  if (rules.length && !h.loading && !h.failed && !h.older && Date.now() - h.at >= WORLD_ON_PAGE_MS) loadReminderHistory(h, null);
  const local = new Intl.DateTimeFormat(LANG === "en" ? "en-GB" : (LOCALE_BCP47[LANG] || "en-GB"), { dateStyle: "short", timeStyle: "short" });
  const rows = h.items.map((item) => `<div class="brow frow"><span class="bname">
      ${escHtml(UTILITY_KINDS[item.kind].describe(item))}
      <span class="fnode">${escHtml(local.formatRange(item.started_at_ms, item.ends_at_ms))}</span>
    </span></div>`).join("");
  const box = $("reminder-history");
  box.innerHTML = `${rules.length ? `<p class="bench-note">${escHtml(tr("Matching missions since each reminder was created, up to one year. Times are in your time zone."))}</p>` : ""}
    ${rows ? `<div class="bench-rows">${rows}</div>` : ""}
    ${h.failed ? `<div class="sim-empty">${escHtml(tr("Could not load reminder history."))}
      <button type="button" class="ghost-btn small" data-history-retry>${escHtml(tr("Retry"))}</button></div>`
    : h.loading ? `<div class="sim-empty">${loadingHtml()}</div>`
    : !rows ? `<div class="sim-empty">${escHtml(tr("Nothing has fired yet."))}</div>`
    : h.before ? `<div class="frem-act"><button type="button" class="ghost-btn small" data-history-more>${escHtml(tr("Show more"))}</button></div>` : ""}`;
  const more = box.querySelector("[data-history-more]");
  const retry = box.querySelector("[data-history-retry]");
  const load = (before) => { loadReminderHistory(h, before); renderUtility(); };
  if (more) more.onclick = () => load(h.before);
  if (retry) retry.onclick = () => load(h.requestedBefore);
}

function renderReminders() {
  const box = $("utility-reminders");
  if (!box) return;
  const rs = reminders();
  if (!worldNamesAsk && worldNamesStale() && rs.some((r) => r.kind === "fissure")) worldNamesLoad().then(renderUtility);
  box.innerHTML = `<p class="bench-note rem-lead">${escHtml(tr("Reminders live in this browser and fire while WFSim is open in it, on any page."))}
      <a href="/notifications#notify-settings">${escHtml(tr("How you are told"))}</a></p>
    <h3 class="wgroup-h">${escHtml(tr("New reminder"))}</h3>
    <div id="reminder-new"></div>
    <h3 class="wgroup-h">${escHtml(tr("Your reminders"))}</h3>
    ${rs.length ? `<div class="bench-rows">${rs.map((r) => { const st = reminderStatus(r); return `
      <div class="brow frow">
        <span class="ftier">${escHtml(UTILITY_KINDS[r.kind] ? tr(utilityTitle(UTILITY_KINDS[r.kind].tab)) : r.kind)}</span>
        <span class="bname">${escHtml(reminderLabel(r))}
          <span class="fnode${st.never ? " warn" : ""}">${escHtml(st.text)}${
            r.cloud_sync === false && accountState.account ? ` · ${escHtml(tr("This browser only"))}` : ""}</span></span>
        ${filterChip(tr("Pop up"), !r.quiet, `data-rquiet="${escHtml(r.id)}" title="${escHtml(tr("Off: kept under the bell only"))}"`)}
        <button type="button" class="ghost-btn small" data-rdel="${escHtml(r.id)}">${escHtml(tr("Delete"))}</button>
      </div>`; }).join("")}</div>`
      : `<div class="sim-empty">${escHtml(tr("No reminders yet. Make one above, or with the bell on a row of a list."))}</div>`}
    <h3 class="wgroup-h">${escHtml(tr("Recently fired"))}</h3>
    <div id="reminder-history"></div>`;
  renderReminderHistory(rs);
  box.querySelectorAll("[data-rdel]").forEach((el) => {
    el.onclick = () => { reminderRemove(el.dataset.rdel); renderUtility(); };
  });
  box.querySelectorAll("[data-rquiet]").forEach((el) => {
    el.onclick = () => { reminderQuiet(el.dataset.rquiet); renderUtility(); };
  });
  // ONE BUILDER AT A TIME, the picked kind's own (`UTILITY_KINDS[kind].build`).
  const tabAt = (k) => UTILITY_TABS.findIndex(([t]) => t === k.tab);
  const builders = Object.entries(UTILITY_KINDS).filter(([, k]) => k.build).sort(([, a], [, b]) => tabAt(a) - tabAt(b));
  if (!builders.some(([id]) => id === reminderNewKind)) reminderNewKind = builders.length ? builders[0][0] : null;
  const fresh = $("reminder-new");
  fresh.innerHTML = `<div class="slotf-row">${builders.map(([id, k]) =>
    filterChip(tr(utilityTitle(k.tab)), id === reminderNewKind, `data-rkind="${id}"`)).join("")}</div><div></div>`;
  fresh.querySelectorAll("[data-rkind]").forEach((el) => {
    el.onclick = () => { reminderNewKind = el.dataset.rkind; renderUtility(); };
  });
  if (reminderNewKind) UTILITY_KINDS[reminderNewKind].build(fresh.lastElementChild);
}

// ---- DICTIONARY -------------------------------------------------------------

const DICTIONARY_URL = "/warframe-dictionary.json";
const DICTIONARY_PAGE_SIZE = 8;
const DICTIONARY_KIND_RANK = {
  Warframe: 0, Weapon: 1, Companion: 2, Mod: 3, Arcane: 4, Ability: 5,
  Relic: 6, Blueprint: 7, Resource: 8, Quest: 9, Location: 10, Syndicate: 11,
  Intrinsic: 12, Faction: 13, Wildlife: 14, Mission: 15, Enemy: 16, Item: 17,
  Cosmetic: 18, Challenge: 19, Codex: 20,
};
let openDictionaryRoute;

function dictionaryKey(text) {
  return text.normalize("NFKD").toLowerCase()
    .replace(/(\p{Script=Latin})\p{M}+/gu, "$1").normalize("NFC")
    .replace(/['’]/g, "").replace(/[^\p{L}\p{N}\p{M}]+/gu, " ").trim();
}

function dictionaryIndex(rows) {
  const index = new Map(), byId = new Map(), entries = [];
  let maxWords = 1;
  for (let i = 0; i < rows.length; i += 1) {
    const row = rows[i];
    byId.set(row[0], row);
    const cols = row.slice(2).map((name) => name ? dictionaryKey(name) : "");
    entries.push({ row, cols, order: i, kindRank: DICTIONARY_KIND_RANK[row[1]] ?? 99 });
    const keys = new Set(cols.filter(Boolean));
    for (const key of keys) {
      if (!index.has(key)) index.set(key, []);
      index.get(key).push(row);
      maxWords = Math.max(maxWords, key.split(" ").length);
    }
  }
  return { index, byId, entries, maxWords };
}

function dictionaryMatches(text, { index, entries, maxWords }, primaryCols = [0]) {
  const key = dictionaryKey(text);
  if (!key) return [];

  const linked = [...text.matchAll(/[\[［]([^\]］]+)[\]］]/g)]
    .flatMap((match) => index.get(dictionaryKey(match[1])) || []);
  if (linked.length) return [...new Set(linked)];

  const compact = /\p{Script=Han}/u.test(key);
  const needle = compact ? key.replaceAll(" ", "") : key;
  const wordPrefix = key + " ";
  const wordNeedle = " " + key + " ";
  const primarySet = new Set(primaryCols.filter((c) => c >= 0));
  const scored = [];

  for (const entry of entries) {
    let bestTier = 99, bestExtra = 1e9;
    for (let col = 0; col < entry.cols.length; col += 1) {
      const name = entry.cols[col];
      if (!name) continue;
      const searchable = compact ? name.replaceAll(" ", "") : name;
      if (!searchable.includes(needle)) continue;
      const primary = primarySet.has(col);
      let tier;
      if (searchable === needle) tier = primary ? 0 : 1;
      else if (name.startsWith(wordPrefix)) tier = primary ? 2 : 4;
      else if (searchable.startsWith(needle)) tier = primary ? 3 : 5;
      else if ((" " + name + " ").includes(wordNeedle)) tier = primary ? 6 : 8;
      else tier = primary ? 7 : 9;
      const extra = searchable.length - needle.length;
      if (tier < bestTier || (tier === bestTier && extra < bestExtra)) {
        bestTier = tier;
        bestExtra = extra;
      }
    }
    if (bestTier < 99) scored.push({ entry, tier: bestTier, extra: bestExtra });
  }
  if (scored.length) {
    scored.sort((a, b) => a.tier - b.tier || a.entry.kindRank - b.entry.kindRank
      || a.extra - b.extra || a.entry.order - b.entry.order);
    return scored.map((item) => item.entry.row);
  }

  // Take the longest nonoverlapping names from pasted chat. Short individual
  // words create false matches in prices, abbreviations and player names.
  const words = key.split(" "), embedded = new Set();
  for (let start = 0; start < words.length; start += 1) {
    for (let end = Math.min(words.length, start + maxWords); end > start; end -= 1) {
      if (end === start + 1 && words[start].length < 4) continue;
      const rows = index.get(words.slice(start, end).join(" "));
      if (!rows) continue;
      for (const row of rows) embedded.add(row);
      start = end - 1;
      break;
    }
  }
  if (embedded.size) return [...embedded];

  if (words.length > 1) {
    const tokens = words.map((w) => compact ? w.replaceAll(" ", "") : w).filter(Boolean);
    const tokenHits = [];
    for (const entry of entries) {
      let bestTier = 99, bestLen = 1e9;
      for (let col = 0; col < entry.cols.length; col += 1) {
        const name = entry.cols[col];
        if (!name) continue;
        const searchable = compact ? name.replaceAll(" ", "") : name;
        if (!tokens.every((tok) => searchable.includes(tok))) continue;
        const tier = primarySet.has(col) ? 0 : 1;
        if (tier < bestTier || (tier === bestTier && searchable.length < bestLen)) {
          bestTier = tier;
          bestLen = searchable.length;
        }
      }
      if (bestTier < 99) tokenHits.push({ entry, tier: bestTier, len: bestLen });
    }
    tokenHits.sort((a, b) => a.tier - b.tier || a.entry.kindRank - b.entry.kindRank
      || a.len - b.len || a.entry.order - b.entry.order);
    return tokenHits.map((item) => item.entry.row);
  }
  return [];
}

function dictionaryLanguage(code) {
  return { zh: "zh-Hans", cn: "zh-Hans-CN", tc: "zh-Hant" }[code] || code;
}

function dictionaryCopyName(name, code) {
  const label = escHtml(trF("Copy {name}", { name }));
  return `<button type="button" class="dictionary-copy-name" data-dictionary-copy
    aria-label="${label}" title="${label}"><span lang="${escHtml(dictionaryLanguage(code))}">${escHtml(name)}</span>
    <span class="dictionary-copy-icon" aria-hidden="true">⧉</span></button>`;
}

function showDictionary() {
  if (openDictionaryRoute) { openDictionaryRoute(); return; }
  const input = $("dictionary-search"), status = $("dictionary-status");
  const results = $("dictionary-results"), more = $("dictionary-more"), retry = $("dictionary-retry");
  let data, pageLanguage, english, openEntry, matches = [], shown = DICTIONARY_PAGE_SIZE;

  function primaryColumn(row) {
    return pageLanguage >= 0 && row[pageLanguage + 2] ? pageLanguage : english;
  }

  function card(row) {
    const [id, kind] = row;
    const primary = primaryColumn(row);
    const names = data.languages.map(([code, label], index) => {
      const name = row[index + 2];
      return name && index !== primary ? `<div class="dictionary-translation">
        <dt lang="${escHtml(dictionaryLanguage(code))}">${escHtml(label)}</dt>
        <dd>${dictionaryCopyName(name, code)}</dd>
      </div>` : "";
    }).join("");
    return `<li class="dictionary-card" data-dictionary-entry="${id}">
      <div class="dictionary-card-head">
        <div>
          <span class="dictionary-kind">${escHtml(tr(kind))}</span>
          <h2>${dictionaryCopyName(row[primary + 2], data.languages[primary][0])}</h2>
        </div>
        <button type="button" class="ghost-btn small" data-dictionary-share="${id}">${escHtml(tr("copy link"))}</button>
      </div>
      <input class="dictionary-share-link" type="url" readonly hidden aria-label="${escHtml(tr("copy link"))}" />
      <dl class="dictionary-translations">${names}</dl>
    </li>`;
  }

  function renderResults() {
    results.innerHTML = matches.slice(0, shown).map(card).join("");
    more.hidden = matches.length <= shown;
  }

  function showResults(rows, message) {
    matches = rows;
    shown = DICTIONARY_PAGE_SIZE;
    status.textContent = message;
    renderResults();
  }

  function search() {
    const rows = dictionaryMatches(input.value, data, [english, pageLanguage]);
    showResults(rows, !dictionaryKey(input.value) ? "" : rows.length
      ? trF("{n} dictionary entries", { n: rows.length })
      : tr("No matching game names."));
  }

  openDictionaryRoute = () => {
    if (!data) return;
    const params = new URLSearchParams(location.search);
    const entry = params.get("entry");
    const q = params.get("q");
    const key = entry !== null ? `e:${entry}` : q !== null ? `q:${q}` : null;
    if (key === openEntry) return;
    openEntry = key;
    if (entry === null) {
      if (q !== null) input.value = q;
      search();
      return;
    }
    const row = data.byId.get(entry);
    input.value = row ? row[primaryColumn(row) + 2] : "";
    showResults(row ? [row] : [], row ? "" : tr("This dictionary entry could not be found."));
  };

  async function load() {
    retry.hidden = true;
    status.textContent = tr("Loading…");
    try {
      const response = await fetch(DICTIONARY_URL, { signal: timeoutSignal(20000) });
      if (!response.ok) throw new Error("dictionary unavailable");
      const { languages, rows } = await response.json();
      data = { languages, ...dictionaryIndex(rows) };
      pageLanguage = languages.findIndex(([code]) => code === LANG);
      if (pageLanguage < 0) pageLanguage = languages.findIndex(([code]) => code === baseLocale(LANG));
      english = languages.findIndex(([code]) => code === "en");
      openDictionaryRoute();
    } catch (_) {
      status.textContent = tr("The dictionary could not be loaded.");
      retry.hidden = false;
    }
  }

  onTyped(input, () => {
    const url = new URL(location.href);
    if (url.searchParams.has("entry")) {
      url.searchParams.delete("entry");
      history.replaceState(history.state, "", url);
      openEntry = data ? null : undefined;
    }
    if (data) search();
  });
  retry.onclick = load;
  more.onclick = () => { shown += DICTIONARY_PAGE_SIZE; renderResults(); };
  results.onclick = async (event) => {
    const share = event.target.closest("[data-dictionary-share]");
    if (share) {
      const origin = window.__WFSIM_DESKTOP__ || location.hostname === "wfsim.localhost" ? LIVE_ORIGIN : location.origin;
      const url = new URL("/utility/dictionary", origin);
      url.searchParams.set("entry", share.dataset.dictionaryShare);
      try {
        await navigator.clipboard.writeText(url.href);
        presetToast(tr("link copied"));
      } catch (_) {
        const link = share.closest("li").querySelector(".dictionary-share-link");
        link.value = url.href;
        link.hidden = false;
        link.select();
        presetToast(tr("Copy the selected text"));
      }
      return;
    }

    const name = event.target.closest("[data-dictionary-copy]")?.firstElementChild;
    if (!name) return;
    try {
      await navigator.clipboard.writeText(name.textContent);
      presetToast(tr("text copied"));
    } catch (_) {
      const range = document.createRange(), selection = getSelection();
      range.selectNodeContents(name);
      selection.removeAllRanges();
      selection.addRange(range);
      presetToast(tr("Copy the selected text"));
    }
  };
  load();
}

// ---- DROP TABLES ------------------------------------------------------------

const DROPS_URL = "/warframe-drops.json";
const DROPS_PAGE_SIZE = 10;
const DROPS_ROW_LIMIT = 8;
const DROPS_KINDS = [
  ["all", "All"], ["0", "Mod"], ["1", "Relic"],
  ["2", "Resource"], ["3", "Prime / Blueprint"], ["4", "Arcane"],
];
const DROPS_KIND_NAMES = ["Mod", "Relic", "Resource", "Prime / Blueprint", "Arcane", "Item"];
const DROPS_SRC_NAMES = [
  "Mission", "Bounty", "Quest / Key", "Activity",
  "Enemy", "Enemy", "Enemy", "Enemy", "Enemy",
];
const DROPS_EXAMPLES = ["Adaptation", "Condition Overload", "Argon Crystal", "Orokin Cell", "Melee Duplicate"];
let openDropsRoute;

function showDrops() {
  if (openDropsRoute) { openDropsRoute(); return; }
  const input = $("drops-search"), filters = $("drops-filters");
  const status = $("drops-status"), results = $("drops-results");
  const more = $("drops-more"), retry = $("drops-retry");
  let data = null, langIdx = 0, kindFilter = "all", openItem = undefined;
  let matches = [], shown = DROPS_PAGE_SIZE;
  const expanded = new Set();

  const pickName = (names) => (names && ((langIdx > 0 && names[langIdx]) || names[0])) || "";
  const pctStr = (v) => `${Number(v.toFixed(2))}%`;
  const rarityClass = (intact) => intact <= 4 ? "rare" : intact <= 15 ? "uncommon" : "common";

  function renderBoosters(mask, hasRelics) {
    if (!mask) return "";
    const pills = [];
    if (mask & 1) pills.push(`<span class="drops-boost yes">✓ ${escHtml(tr("Resource Booster ×2"))}</span>`);
    if (mask & 2) pills.push(`<span class="drops-boost no">✕ ${escHtml(tr("No Resource Booster"))}</span>`);
    if (mask & 4) pills.push(`<span class="drops-boost yes">✓ ${escHtml(tr("Resource Drop Chance (Steel Path ×4)"))}</span>`);
    if (mask & 8) pills.push(`<span class="drops-boost no">✕ ${escHtml(tr("No Resource Drop Chance"))}</span>`);
    if (mask & 16) pills.push(`<span class="drops-boost yes">✓ ${escHtml(tr("Mod Drop Chance (Steel Path ×4)"))}</span>`);
    if (mask & 32) pills.push(`<span class="drops-boost yes">✓ ${escHtml(tr("Loot Abilities (Nekros / Khora)"))}</span>`);
    if (mask & 64) pills.push(`<span class="drops-boost yes">✓ ${escHtml(tr("Credit Booster ×2"))}</span>`);
    if (mask & 128) {
      const msg = hasRelics ? "Relic refinement only (no drop boosters)" : "Mission/reward table only (no drop boosters)";
      pills.push(`<span class="drops-boost no">✕ ${escHtml(tr(msg))}</span>`);
    }
    if (!pills.length) return "";
    const note = (mask & 127)
      ? `<span class="drops-boost-note">${escHtml(tr("Pickups and regular enemy drops only; mission rewards and bosses excluded."))}</span>` : "";
    return `<div class="drops-boosters">${pills.join("")}${note}</div>`;
  }

  function openFissuresForEra(eraCode) {
    if (!data || eraCode < 0 || !data.eras[eraCode]) return [];
    const tier = data.eras[eraCode];
    return (worldOf("fissure") || []).filter((f) => f.attributes?.tier === tier);
  }

  function renderFilters() {
    filters.innerHTML = `<div class="slotf-row">${DROPS_KINDS.map(([k, label]) =>
      filterChip(tr(label), kindFilter === k, `data-dkind="${k}"`)).join("")}</div>`;
    filters.querySelectorAll("[data-dkind]").forEach((el) => {
      el.onclick = () => {
        kindFilter = el.dataset.dkind;
        clearItemParam();
        renderFilters();
        search();
      };
    });
  }

  function clearItemParam() {
    const url = new URL(location.href);
    if (url.searchParams.has("item")) {
      url.searchParams.delete("item");
      history.replaceState(history.state, "", url);
      openItem = data ? null : undefined;
    }
  }

  function openBySlug(slug) {
    const url = new URL(location.href);
    url.searchParams.set("item", slug);
    history.pushState({}, "", url);
    openItem = undefined;
    openDropsRoute();
  }

  function renderFissureStrip(eraCode) {
    const tier = data.eras[eraCode];
    const open = openFissuresForEra(eraCode);
    if (!tier || !open.length) return "";
    const now = Date.now();
    const rows = open.slice(0, 3).map((f) => `<a class="drops-fissure-pill" href="/utility/fissures?tier=${tier}">
      <span>${escHtml(worldName(f.names.tier, tier))} · ${escHtml(worldName(f.names.mission, f.attributes.mission))}</span>
      <span class="drops-muted">${escHtml(worldName(f.names.node, f.attributes.node))}${f.attributes.list !== "normal" ? ` · ${escHtml(fissureListName(f.attributes.list))}` : ""}</span>
      <span class="drops-time" data-ends="${f.ends_at_ms}">${utilityLeft(f.ends_at_ms - now)}</span>
    </a>`).join("");
    const extra = open.length > 3 ? `<a class="drops-more-link" href="/utility/fissures?tier=${tier}">${escHtml(trF("All {n} open fissures", { n: open.length }))}</a>` : "";
    return `<div class="drops-sub"><h3 class="drops-sub-h">${escHtml(tr("Open Void Fissures"))}</h3><div class="drops-fissures">${rows}${extra}</div></div>`;
  }

  function renderCard(item) {
    const [slug, kind, names, drops, rrefs, locs, selfRelicIdx, bmask] = item;
    const primary = pickName(names);
    const enSub = langIdx > 0 && names[0] && names[0] !== primary ? `<span class="drops-en">${escHtml(names[0])}</span>` : "";
    const badges = [`<span class="dictionary-kind">${escHtml(tr(DROPS_KIND_NAMES[kind] || "Item"))}</span>`];
    let relicHtml = "", fissureStripHtml = "";
    if (typeof selfRelicIdx === "number" && selfRelicIdx >= 0) {
      const rel = data.relics[selfRelicIdx];
      const active = rel[2] === 1;
      badges.push(`<span class="drops-badge ${active ? "active" : "vaulted"}">${escHtml(tr(active ? "Unvaulted" : "Vaulted"))}</span>`);
      fissureStripHtml = renderFissureStrip(rel[1]);
      const rewardRows = rel[3].map(([rewIdx, p0, , , p3]) => {
        const rew = data.items[rewIdx];
        const rname = pickName(rew[2]);
        return `<li class="drops-row">
          <button type="button" class="drops-jump" data-drops-jump="${rew[0]}">
            <span class="drops-dot ${rarityClass(p0)}" aria-hidden="true"></span>
            <span>${escHtml(rname)}</span>
          </button>
          <span class="drops-pct">${pctStr(p0)} → ${pctStr(p3)}</span>
        </li>`;
      }).join("");
      relicHtml = `<div class="drops-sub">
        <div class="drops-sub-head"><h3 class="drops-sub-h">${escHtml(tr("Relic Rewards"))}</h3><span class="drops-muted">${escHtml(tr("Intact → Radiant"))}</span></div>
        <ul class="drops-list">${rewardRows}</ul>
      </div>`;
    }

    const locText = locs && ((langIdx > 0 && locs[langIdx]) || locs[0]);
    const locHtml = locText ? `<div class="drops-loc"><strong>${escHtml(tr("Location"))}</strong>: ${escHtml(locText)}</div>` : "";
    const boostHtml = renderBoosters(bmask || 0, rrefs.length > 0 && !drops.length);

    let fromRelicsHtml = "";
    if (rrefs.length) {
      const showAll = expanded.has(`r:${slug}`);
      const shownRefs = showAll ? rrefs : rrefs.slice(0, DROPS_ROW_LIMIT);
      const rows = shownRefs.map(([ridx, p0, , , p3]) => {
        const rel = data.relics[ridx];
        const rSlug = data.relicSlug.get(ridx);
        const active = rel[2] === 1;
        const openCount = active ? openFissuresForEra(rel[1]).length : 0;
        const tier = data.eras[rel[1]];
        const fBadge = openCount && tier
          ? `<a class="drops-fissure-tag" href="/utility/fissures?tier=${tier}">${escHtml(trF("{n} open", { n: openCount }))}</a>` : "";
        return `<li class="drops-row">
          <span class="drops-src-main">
            <span class="drops-dot ${rarityClass(p0)}" aria-hidden="true"></span>
            <button type="button" class="drops-jump" data-drops-jump="${rSlug}">${escHtml(pickName(rel[0]))}</button>
            <span class="drops-badge ${active ? "active" : "vaulted"}">${escHtml(tr(active ? "Unvaulted" : "Vaulted"))}</span>
            ${fBadge}
          </span>
          <span class="drops-pct">${pctStr(p0)} → ${pctStr(p3)}</span>
        </li>`;
      }).join("");
      const expBtn = !showAll && rrefs.length > DROPS_ROW_LIMIT
        ? `<button type="button" class="ghost-btn small drops-expand" data-drops-expand="r:${slug}">${escHtml(trF("Show all {n}", { n: rrefs.length }))}</button>` : "";
      fromRelicsHtml = `<div class="drops-sub">
        <div class="drops-sub-head"><h3 class="drops-sub-h">${escHtml(tr("Relics"))} (${rrefs.length})</h3><span class="drops-muted">${escHtml(tr("Intact → Radiant"))}</span></div>
        <ul class="drops-list">${rows}</ul>${expBtn}
      </div>`;
    }

    let dropsHtml = "";
    if (drops.length) {
      const showAll = expanded.has(`d:${slug}`);
      const shownDrops = showAll ? drops : drops.slice(0, DROPS_ROW_LIMIT);
      const rows = shownDrops.map(([sidx, stage, eff, base, qty]) => {
        const [stype, snames] = data.sources[sidx];
        const tags = [];
        if (stage) tags.push(stage.length === 1 ? trF("Rot {r}", { r: stage }) : stage);
        if (qty) tags.push(/^\d/.test(qty) ? `×${qty}` : tr(qty));
        const tagHtml = tags.length ? ` <span class="drops-muted">· ${escHtml(tags.join(" · "))}</span>` : "";
        const baseHint = base && base !== eff ? ` title="${escHtml(trF("Drop chance {b}%", { b: pctStr(base) }))}"` : "";
        return `<li class="drops-row">
          <span class="drops-src-main">
            <span class="drops-stype">${escHtml(tr(DROPS_SRC_NAMES[stype] || "Mission"))}</span>
            <span class="drops-sname">${escHtml(pickName(snames))}${tagHtml}</span>
          </span>
          <span class="drops-pct"${baseHint}>${pctStr(eff)}</span>
        </li>`;
      }).join("");
      const expBtn = !showAll && drops.length > DROPS_ROW_LIMIT
        ? `<button type="button" class="ghost-btn small drops-expand" data-drops-expand="d:${slug}">${escHtml(trF("Show all {n}", { n: drops.length }))}</button>` : "";
      const heading = typeof selfRelicIdx === "number" && selfRelicIdx >= 0 ? tr("Where to Farm This Relic") : tr("Drop Sources");
      dropsHtml = `<div class="drops-sub">
        <div class="drops-sub-head"><h3 class="drops-sub-h">${escHtml(heading)} (${drops.length})</h3><span class="drops-muted">${escHtml(tr("Drop chance"))}</span></div>
        <ul class="drops-list">${rows}</ul>${expBtn}
      </div>`;
    }

    const noneHtml = !locHtml && !relicHtml && !fromRelicsHtml && !dropsHtml
      ? `<p class="drops-muted">${escHtml(tr("No active drop table entry."))}</p>` : "";

    return `<li class="dictionary-card drops-card" data-drops-item="${slug}">
      <div class="dictionary-card-head">
        <div>
          <div class="drops-badges">${badges.join("")}</div>
          <h2>${escHtml(primary)}${enSub}</h2>
        </div>
        <button type="button" class="ghost-btn small" data-drops-share="${slug}">${escHtml(tr("copy link"))}</button>
      </div>
      <input class="dictionary-share-link" type="url" readonly hidden aria-label="${escHtml(tr("copy link"))}" />
      ${locHtml}${boostHtml}${fissureStripHtml}${relicHtml}${fromRelicsHtml}${dropsHtml}${noneHtml}
    </li>`;
  }

  function renderExamples() {
    const chips = DROPS_EXAMPLES.map((en) => data.byEn.get(en.toLowerCase())).filter(Boolean).map((it) =>
      `<button type="button" class="ghost-btn small" data-drops-jump="${it[0]}">${escHtml(pickName(it[2]))}</button>`).join("");
    results.innerHTML = `<li class="drops-empty">
      <p>${escHtml(tr("Search any Mod, Relic, Resource, Arcane, or Prime part in your language or English to see where it drops."))}</p>
      <div class="drops-examples">${chips}</div>
    </li>`;
    more.hidden = true;
  }

  function renderResults() {
    if (!matches.length && !dictionaryKey(input.value) && kindFilter === "all" && openItem == null) {
      renderExamples();
      return;
    }
    results.innerHTML = matches.slice(0, shown).map(renderCard).join("");
    more.hidden = matches.length <= shown;
  }

  function search() {
    if (!data) return;
    const key = dictionaryKey(input.value);
    const kindCode = kindFilter === "all" ? null : Number(kindFilter);
    if (!key && kindCode === null) {
      matches = [];
      status.textContent = trF("{n} items · {r} relics", { n: data.items.length, r: data.relics.length });
      renderResults();
      return;
    }
    const pool = kindCode === null ? data.items : data.items.filter((it) => it[1] === kindCode);
    if (!key) {
      matches = pool;
      shown = DROPS_PAGE_SIZE;
      status.textContent = trF("{n} items", { n: matches.length });
      renderResults();
      return;
    }
    const compact = /\p{Script=Han}/u.test(key);
    const needle = compact ? key.replaceAll(" ", "") : key;
    const exact = [], prefix = [], contains = [];
    for (const it of pool) {
      const keys = data.itemKeys.get(it[0]);
      let rank = 3;
      for (const k of keys) {
        const s = compact ? k.replaceAll(" ", "") : k;
        if (s === needle) { rank = 0; break; }
        if (s.startsWith(needle)) rank = Math.min(rank, 1);
        else if (s.includes(needle)) rank = Math.min(rank, 2);
      }
      if (rank === 0) exact.push(it);
      else if (rank === 1) prefix.push(it);
      else if (rank === 2) contains.push(it);
    }
    matches = [...exact, ...prefix, ...contains];
    shown = DROPS_PAGE_SIZE;
    status.textContent = matches.length ? trF("{n} drop entries", { n: matches.length }) : tr("No matching items.");
    renderResults();
  }

  openDropsRoute = () => {
    if (!data) return;
    const params = new URLSearchParams(location.search);
    const wanted = params.get("item");
    const q = params.get("q");
    const key = wanted !== null ? `i:${wanted}` : q !== null ? `q:${q}` : null;
    if (key === openItem) {
      if (matches.length) renderResults();
      return;
    }
    openItem = key;
    if (wanted === null) {
      if (q !== null) {
        const exact = data.byEn.get(q.trim().toLowerCase());
        if (exact) {
          input.value = pickName(exact[2]);
          matches = [exact];
          shown = DROPS_PAGE_SIZE;
          status.textContent = "";
          renderResults();
          return;
        }
        input.value = q;
      }
      search();
      return;
    }
    const hit = data.bySlug.get(wanted);
    input.value = hit ? pickName(hit[2]) : "";
    matches = hit ? [hit] : [];
    shown = DROPS_PAGE_SIZE;
    status.textContent = hit ? "" : tr("This drop entry could not be found.");
    renderResults();
  };

  async function load() {
    retry.hidden = true;
    status.textContent = tr("Loading…");
    renderFilters();
    try {
      const response = await fetch(DROPS_URL, { signal: timeoutSignal(20000) });
      if (!response.ok) throw new Error("drops unavailable");
      const raw = await response.json();
      const bySlug = new Map(), byEn = new Map(), itemKeys = new Map(), relicSlug = new Map();
      for (const it of raw.items) {
        bySlug.set(it[0], it);
        if (it[2][0]) byEn.set(it[2][0].toLowerCase(), it);
        const ks = new Set(it[2].filter(Boolean).map(dictionaryKey));
        ks.delete("");
        itemKeys.set(it[0], [...ks]);
        if (typeof it[6] === "number" && it[6] >= 0) relicSlug.set(it[6], it[0]);
      }
      data = { ...raw, bySlug, byEn, itemKeys, relicSlug };
      langIdx = Math.max(0, raw.langs.indexOf(raw.langs.includes(LANG) ? LANG : baseLocale(LANG)));
      openDropsRoute();
    } catch (_) {
      status.textContent = tr("Drop tables could not be loaded.");
      retry.hidden = false;
    }
  }

  onTyped(input, () => { clearItemParam(); if (data) search(); });
  retry.onclick = load;
  more.onclick = () => { shown += DROPS_PAGE_SIZE; renderResults(); };
  results.onclick = async (event) => {
    const exp = event.target.closest("[data-drops-expand]");
    if (exp) { expanded.add(exp.dataset.dropsExpand); renderResults(); return; }
    const jump = event.target.closest("[data-drops-jump]");
    if (jump) { openBySlug(jump.dataset.dropsJump); return; }
    const share = event.target.closest("[data-drops-share]");
    if (share) {
      const origin = window.__WFSIM_DESKTOP__ || location.hostname === "wfsim.localhost" ? LIVE_ORIGIN : location.origin;
      const url = new URL("/utility/drops", origin);
      url.searchParams.set("item", share.dataset.dropsShare);
      try {
        await navigator.clipboard.writeText(url.href);
        presetToast(tr("link copied"));
      } catch (_) {
        const link = share.closest("li").querySelector(".dictionary-share-link");
        link.value = url.href;
        link.hidden = false;
        link.select();
        presetToast(tr("Copy the selected text"));
      }
    }
  };
  load();
}
