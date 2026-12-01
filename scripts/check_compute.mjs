// THE COMPUTE PAGE (`/compute`, web/src/static/app/73-compute.js) — docs/BOARD.md
// §"Contribution". This browser's tasks are drawn from what it kept and by each
// task's KIND: a board order as its weapon, ruler and mode, linked to that
// board, never its mods; a kind the page does not know still draws. A task in
// progress shows how far it is. Signed in, every device of the account is
// listed by its name, this browser marked, with what each is doing or last
// did; one claimed before it had a name is given its guess; a device is renamed
// and removed inline, with no native dialog. The account is answered by
// interception.
//   node scripts/check_compute.mjs        (WFSIM_BASE=<origin> for a dev server)
import { openApp } from "./cdp.mjs";
import { checkComputeRanges } from "./check_compute_ranges.mjs";

await checkComputeRanges();

const app = await openApp({ boot: 13000, base: process.env.WFSIM_BASE });
const { evaluate, check } = app;
await app.setLang("en", 20000);

// The publication signal is live, unlike this fixture's local task endpoints.
await evaluate(`(() => {
  const fetchLocal = window.fetch;
  window.fetch = (url, init) => String(url) === SIGNAL_URL
    ? Promise.resolve(new Response(null, { status: 404 })) : fetchLocal(url, init);
})()`);

const budgetRun = await evaluate(`(async () => {
  if (!WASM) return { native: true };
  const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));
  const saved = { ...computeRange('solo') }, gains = gainPrefs.on;
  gainPrefs.on = false; restartCalc();
  const body = { weapon: 'braton_prime', enemy: 'thrax_centurion', level: 200, duration: 1, runs: 12 };
  try {
    setComputePct(0);
    const controller = new AbortController();
    let finished = false;
    const cancelled = simulateFleet(body, null, { signal: controller.signal }).then(result => { finished = true; return result; });
    await sleep(150);
    const zero = !finished && computeBudget.running.solo === 0;
    controller.abort();
    const stopped = await Promise.race([cancelled, sleep(2000).then(() => ({ timeout: true }))]);
    let resumed = false;
    const pending = simulateFleet(body).then(result => { resumed = true; return result; });
    await sleep(150);
    const waiting = !resumed;
    setComputePct(50);
    const result = await Promise.race([pending, sleep(10000).then(() => ({ timeout: true }))]);
    const reference = await api('/api/simulate', body);
    return { zero, cancelled: stopped.cancelled === true, waiting, resumed: result.runs === 12,
      unchanged: result.runs === reference.runs && Math.abs(result.score - reference.score) < 1e-12
        && Math.abs(result.dps - reference.dps) < Math.abs(reference.dps) * 1e-12 + 1e-12,
      error: result.error || reference.error };
  } finally {
    setComputeRange('solo', 'min', saved.min); setComputeRange('solo', 'max', saved.max);
    gainPrefs.on = gains;
  }
})()`);
check("[built site] Solo at zero starts no simulation piece and cancellation still settles", budgetRun.native || budgetRun.zero && budgetRun.cancelled, JSON.stringify(budgetRun));
check("[built site] raising Solo's zero limit resumes the same calculation with every run and the same measurement", budgetRun.native || budgetRun.waiting && budgetRun.resumed && budgetRun.unchanged, JSON.stringify(budgetRun));

const r = await evaluate(`(async () => {
  const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
  const realFetch = window.fetch;
  const own = "ownown" + "0".repeat(18);
  localStorage.setItem("wfsim-verifier", own);
  localStorage.setItem("wfsim-compute-log", JSON.stringify([
    { kind: "board", weapon: "torid", ruler: "standard_single_target", mode: "base", mods: ["secret"], at: Date.now() - 120000, started: Date.now() - 125000, ms: 32000, work: 3400000000,
      identity: "b1", state: "confirmed", score: 123.4567, metric: "kpm", record: { weapon: "torid", mods: ["serration"] } },
    { kind: "appraise", at: Date.now() - 7200000, ms: 90000, work: 1e9 },
    { kind: "riven_gain", weapon: "furis", ruler: "standard_single_target", at: Date.now() - 10800000, ms: 95000, work: 1e9,
      score: 254.3244, metric: "kpm", search: { builds: 1840, fights: 22080 } },
    { kind: "riven_gain", weapon: "furis", ruler: "standard_single_target", at: Date.now() - 14400000, ms: 95000, work: 1e9, score: 0, metric: "kpm" },
  ]));
  let account = null;
  let devices = [
    { id: "ownown", label: null, claimed_at: "2026-10-08", points: 12, recent: 12, last_at: null,
      now: { kind: "board", weapon: "furis", ruler: "standard_single_target", mode: "base" } },
    { id: "abcdef", label: "Study PC", claimed_at: "2026-10-08", points: 30, recent: 5, last_at: new Date(Date.now() - 600000).toISOString(), now: null },
  ];
  const posted = [], bulkCalls = [];
  let failNextBatch = false;
  window.fetch = async (url, o = {}) => {
    const path = String(url);
    const reply = (j, status = 200) => new Response(JSON.stringify(j), { status, headers: { "content-type": "application/json" } });
    if (path === "/api/account") return reply({ ok: true, providers: ["email"], account });
    if (path === "/api/account/devices") return reply({ ok: true, named: false, decided: true, points: 42, recent: 17, devices });
    if (path === "/api/account/devices/bulk") {
      const b = JSON.parse(o.body), ids = new Set(b.devices.map(d => d.id));
      bulkCalls.push([b.action, ids.size]);
      if (failNextBatch && ids.size < 500) { failNextBatch = false; return reply({ok:false}); }
      if (b.action === "remove") devices = devices.filter(d => !ids.has(d.id));
      else devices = devices.map(d => ids.has(d.id) ? {...d, label:b.prefix + "-" + d.id} : d);
      return reply({ok:true,updated:[...ids]});
    }
    if (path === "/api/account/devices/label" || path === "/api/account/devices/remove") {
      const b = JSON.parse(o.body);
      posted.push([path.split("/").pop(), b]);
      if (path.endsWith("label")) devices = devices.map((d) => (d.id === b.id ? { ...d, label: b.label } : d));
      else devices = devices.filter((d) => d.id !== b.id);
      return reply({ ok: true });
    }
    // A RIVEN GAIN ASKS WHERE IT STANDS as a board order does: the newer one is credited.
    if (path === "/api/appraise/mine") {
      const b = JSON.parse(o.body);
      const newest = Math.max(...b.tasks.map((t) => t.at));
      return reply({ ok: true, tasks: b.tasks.map((t) => (t.at === newest
        ? { at: t.at, code: "AB12", state: "confirmed", agreed_at: new Date().toISOString() } : { at: t.at, code: "CD34", state: "waiting" })) });
    }
    if (path === "/api/board/points") return reply({ ok: true, points: 12, recent: 12, claimed: !!account });
    // THE LEDGERS: an hour kept on this device, a day before held by an account since ended.
    const ago = (h) => new Date(Date.now() - h * 3600000).toISOString().slice(0, 13);
    const ledger = (you) => ({ ok: true, from: ago(720), earlier: true, refused: false,
      summary: { tasks: 9, points: 30, device: you ? 0 : 12, you: you ? 30 : 0, other: you ? 0 : 18 }, unpaid: { disagreed: 2, waiting: 1, refused: 0 },
      hours: [{ hour: ago(30), tasks: 6, points: 18, holder: you ? "you" : "other", closed: !you }, { hour: ago(1), tasks: 3, points: 12, holder: you ? "you" : "device", closed: false }] });
    if (path === "/api/board/ledger") return reply(ledger(false));
    if (path === "/api/account/devices/ledger") return reply(ledger(true));
    if (path.startsWith("/api/account/ledger")) return reply({ ok: true, from: ago(720), devices: [{ id: "ownown", label: null, removed: false }, { id: "zzzzzz", label: null, removed: true }],
      hours: [{ hour: ago(1), id: "ownown", points: 5 }, { hour: ago(1), id: "zzzzzz", points: 7 }] });
    if (path === "/api/cloud/sync") return reply({ ok: true, full: false, entries: [], next: null, cursor: 0 });
    return realFetch(url, o);
  };
  const page = () => document.getElementById("auth-page");
  const rowsOf = (title) => {
    const block = [...page().querySelectorAll(".block")].find((b) => (b.querySelector(".bh h2") || {}).textContent === title);
    // THE DEVICES' ROWS: the honour below them is a row of its own.
    return block ? [...block.querySelectorAll(".kv")].filter((k) => k.querySelector("dt").textContent !== "Honour") : [];
  };
  const out = {};
  history.pushState({}, "", "/compute"); route(); await loadAccount(); await sleep(500);
  const cards = () => [...page().querySelectorAll("#compute-history .rt-card")];
  out.recent = cards().map((k) => k.textContent.replace(/\\s+/g, " ").trim());
  // EVERY BLOCK FOLDS, the site's way, and stays folded when the page is drawn again.
  out.folds = [...page().querySelectorAll(".block[id]")].map((b) => [b.id, !!b.querySelector(":scope > .bh > .fold-c")]);
  const demand = document.getElementById("compute-browser");
  setFold(demand, false);
  demand.querySelector(":scope > .bh").click();
  out.shut = demand.classList.contains("shut");
  renderAuthPage("compute"); await sleep(200);
  out.stillShut = document.getElementById("compute-browser").classList.contains("shut")
    && document.getElementById("compute-browser").querySelectorAll(":scope > .bh > .fold-c").length === 1;
  document.getElementById("compute-browser").querySelector(":scope > .bh").click();
  out.secret = page().textContent.includes("secret");
  // OPENED, a task shows its build and the way to its weapon's board; the list
  // node is the same one after the page is drawn again around it.
  const live = document.getElementById("compute-history");
  cards()[0].click(); await sleep(300);
  out.took = (page().querySelector("#compute-history .rt-detail") || { textContent: "" }).textContent.replace(/\\s+/g, " ");
  out.link = (page().querySelector('#compute-history .rt-detail a[href$="/benchmark"]') || { getAttribute: () => null }).getAttribute("href");
  out.kept = document.getElementById("compute-history") === live;
  cards()[0].click(); await sleep(200);
  out.closed = !page().querySelector("#compute-history .rt-detail");
  out.signIn = !!page().querySelector('a[href^="/login"]');
  // THIS BROWSER'S LEDGER: the split, the unpaid by why, its days, a day opening into its hours.
  const lg = document.getElementById("compute-ledger");
  out.ledger = lg ? lg.textContent.replace(/\\s+/g, " ") : "";
  out.ledgerDays = lg ? lg.querySelectorAll(".lg-day").length : 0;
  if (lg) { lg.querySelector(".lg-day").click(); await sleep(300); }
  out.ledgerHours = page().querySelectorAll("#compute-ledger .lg-hour").length;
  out.ledgerMore = !!page().querySelector('[data-auth="compute-ledger-span"]');
  out.leak = page().textContent.includes(own);
  // THE NOW ROW IS DRAWN WHILE COMPUTING IS ON, so it is turned on for this.
  localStorage.setItem("wfsim-compute-consent", JSON.stringify({ v: COMPUTE_CONSENT_V, on: true, at: new Date().toISOString() }));
  computeStart({ kind: "board", weapon: "torid", ruler: "standard_single_target", mode: "base" });
  computeProgress(50, 100);
  computeRedraw();
  const pct = page().querySelector("#rt-live .rt-now .rt-pct");
  out.now = pct ? pct.textContent : null;
  out.bar = (page().querySelector("#rt-live .rt-now .rt-bar i") || { style: {} }).style.width;
  computeEnd(null);
  localStorage.removeItem("wfsim-compute-consent");

  account = { id: "acc1", created_at: "", identities: [{ provider: "email", label: "a@x" }] };
  history.pushState({}, "", "/"); route(); await sleep(100);
  history.pushState({}, "", "/compute"); route(); await loadAccount(); await sleep(800);
  const mine = rowsOf("Your devices");
  out.devices = mine.map((k) => k.querySelector("dt").textContent.replace(/\\s+/g, " ").trim());
  out.status = mine.map((k) => (k.querySelector("dd") || { textContent: "" }).textContent.replace(/\\s+/g, " ").trim());
  out.guessed = posted.find(([what, b]) => what === "label" && b.id === "ownown");
  page().querySelector('[data-auth="compute-ledger-device"][data-id="abcdef"]').click(); await sleep(400);
  out.deviceLedger = (page().querySelector(".lg-device") || { textContent: "" }).textContent.replace(/\\s+/g, " ");
  out.accountLedger = (document.getElementById("compute-account-ledger") || { textContent: "" }).textContent.replace(/\\s+/g, " ");
  page().querySelector('[data-auth="device-rename"][data-id="abcdef"]').click(); await sleep(200);
  const input = document.getElementById("device-label");
  out.editing = !!input;
  input.value = "Garage Mac";
  page().querySelector('[data-auth="device-rename-save"]').click(); await sleep(400);
  out.renamed = rowsOf("Your devices").map((k) => k.querySelector("dt").textContent.replace(/\\s+/g, " ").trim());
  page().querySelector('[data-auth="device-remove"][data-id="abcdef"]').click(); await sleep(200);
  out.asks = page().textContent.includes("Remove it from this list? Its points stay yours");
  page().querySelector('[data-auth="device-remove-confirm"]').click(); await sleep(400);
  out.after = rowsOf("Your devices").length;
  out.posted = posted;
  devices = Array.from({length:504}, (_,i) => ({...devices[0], id:"f"+String(i).padStart(5,"0"), label:i < 503 ? "Lab" : "Home", now:null}));
  await loadDevices(); renderAuthPage("compute");
  const button = a => page().querySelector('[data-auth="device-bulk-' + a + '"]');
  button("open").click();
  const search = page().querySelector("[data-device-filter=query]");
  search.value = "lab"; search.dispatchEvent(new Event("input", {bubbles:true}));
  button("page").click();
  out.pageSelection = deviceBatch.selected.size === 10;
  button("all").click();
  page().querySelector('[data-page-key="devices"][data-page="1"]').click();
  out.crossPage = page().querySelectorAll("[data-device-pick]:checked").length === 10;
  page().querySelector("[data-device-pick]").click();
  button("remove").click(); button("cancel").click();
  out.cancelSafe = !bulkCalls.length && deviceBatch.selected.size === 502;
  button("label").click();
  const prefix = page().querySelector("#device-bulk-prefix"); prefix.value = "Rack";
  prefix.dispatchEvent(new Event("input",{bubbles:true}));
  out.preview = page().querySelector("[data-device-example]").textContent.includes("Rack-f00000");
  failNextBatch = true;
  button("confirm").click(); await sleep(200);
  out.partial = deviceBatch.selected.size === 2 && devices.filter(d => d.label.startsWith("Rack-")).length === 500;
  button("label").click(); button("confirm").click(); await sleep(200);
  out.bulkDone = devices.filter(d => d.label.startsWith("Rack-")).length === 502 && devices.some(d => d.label === "Home") &&
    JSON.stringify(bulkCalls) === JSON.stringify([["label",500],["label",2],["label",2]]);
  const filter = page().querySelector("[data-device-filter=query]");
  filter.value="Rack"; filter.dispatchEvent(new Event("input",{bubbles:true}));
  button("all").click(); button("remove").click(); button("confirm").click(); await sleep(200);
  out.bulkRemove = devices.length === 2 && devices.some(d => d.label === "Home");

  window.fetch = realFetch;
  localStorage.removeItem("wfsim-compute-log");
  return out;
})()`, 40000);

check("this browser's tasks are drawn by kind, a board order as its weapon and ruler, confirmed with its points",
  r.recent[0] && r.recent[0].startsWith("SimulateTorid") && r.recent[0].includes("Standard Single Target") && r.recent[0].includes("confirmed +3"), JSON.stringify(r.recent));
check("...a simulation says what it computed, a search the best it found among the builds it tried",
  r.recent[0] && r.recent[0].includes("computed 123.4567 KPM")
  && r.recent[2] && r.recent[2].startsWith("OptimizeFuris") && r.recent[2].includes("best 254.3244 KPM · 1,840 builds"), JSON.stringify(r.recent));
check("a task says how long it took by the clock, its cores' summed time beside it as core time",
  r.recent[0].includes("· 5 s") && r.took.includes("5 s · 32 s of core time"), JSON.stringify([r.recent[0], r.took.slice(0, 200)]));
check("every block of the compute page folds as the site's do", r.folds.length >= 3 && r.folds.every(([, c]) => c), JSON.stringify(r.folds));
check("...and a folded one stays folded, with one caret, when the page is drawn again", r.shut && r.stillShut);
check("a riven gain asks the server where it stands: one credited says confirmed, one not yet waits for another computer",
  r.recent[2] && r.recent[2].includes("confirmed +1") && r.recent[3] && r.recent[3].includes("waiting for another device"), JSON.stringify(r.recent));
check("...and a search's stored 0, a misread row, is drawn as no number at all", r.recent[3] && r.recent[3].startsWith("Optimize") && !r.recent[3].includes("KPM"),
  JSON.stringify(r.recent));
check("...opened, linked to that weapon's board, and its mods never drawn closed", r.link === "/weapons/Torid/benchmark" && !r.secret && r.closed,
  `${r.link} ${r.secret} ${r.closed}`);
check("...the list is changed in place, never drawn again", r.kept);
check("...and a kind the page does not know still draws", r.recent[1] && r.recent[1].startsWith("Task"), JSON.stringify(r.recent));
check("signed out, it says how to count the work under a name", r.signIn);
check("this browser's ledger says where its points went, the unpaid by why, another account never named",
  r.ledger.includes("30 points in all — 12 kept on this device, 0 in your account, 18 in another account.")
  && r.ledger.includes("2 disagreed with the agreed result, 1 wait for another computer's result")
  && r.ledger.includes("another account (no longer holds it) 18") && r.ledger.includes("this device 12"), r.ledger);
check("...a day each, newest first, a day opening into its hours, and all history a click away",
  r.ledgerDays === 2 && r.ledgerHours === 1 && r.ledgerMore, `${r.ledgerDays} ${r.ledgerHours} ${r.ledgerMore}`);
check("...and the page never draws this browser's full id", !r.leak);
check("a task in progress shows how far it is", r.now === "50%" && r.bar === "50%", `${r.now} ${r.bar}`);
check("signed in, every device is listed by its name, this browser marked",
  / · .* \(this browser\)$/.test(r.devices[0]) && r.devices[1] === "Study PC" && r.devices.length === 2, JSON.stringify(r.devices));
check("...with what each is doing, or when it last answered",
  /^Computing: Leaderboard order · Furis/.test(r.status[0]) && /^Last answered 10 min ago/.test(r.status[1]), JSON.stringify(r.status));
check("this browser, claimed before it had a name, is given its guess", !!r.guessed && /·/.test(r.guessed[1].label),
  JSON.stringify(r.guessed));
check("an owner opens a listed device's ledger under its row, its points said as the account's own",
  r.deviceLedger.includes("30 in your account") && r.deviceLedger.includes("your account 18"), r.deviceLedger);
check("...and the account's points by day, device by device, a removed one said as removed",
  /Device zzzzzz \(removed\) 7/.test(r.accountLedger) && r.accountLedger.includes("Points by day"), r.accountLedger);
check("a filtered selection spans pages and cancelling sends nothing", r.pageSelection && r.crossPage && r.cancelSafe);
check("batch rename previews the label and retries only unconfirmed devices", r.preview && r.partial && r.bulkDone);
check("bulk removal leaves unmatched and deselected devices alone", r.bulkRemove);
check("a device is renamed inline", r.editing && r.renamed.includes("Garage Mac"), JSON.stringify(r.renamed));
check("...and removed after an inline question", r.asks && r.after === 1
  && r.posted.some(([what, b]) => what === "remove" && b.id === "abcdef"), JSON.stringify(r.posted));

// THE QUESTION BEFORE ANY COMPUTING (69-board-work.js `computeConsent`): on a
// computer that can compute and has not answered, a card asks once; an old
// default's "yes" is no answer; a no is kept and not asked again; a yes turns
// it on with the statement and the time; a card page a bot photographs never
// carries it; and while it is on a ring in the top bar says so, at one size
// whether a task runs or not. Solo and together are two sliders in the menu.
const c = await evaluate(`(async () => {
  const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
  const out = { wasm: WASM };
  const card = () => !!document.getElementById("compute-ask");
  localStorage.removeItem("wfsim-compute-consent");
  localStorage.setItem("wfsim-board-verify", "yes");
  history.pushState({}, "", "/"); computeChrome();
  out.asked = card(); out.offBefore = !boardVerifyOn();
  document.querySelector('#compute-ask [data-compute-ask="no"]').click(); await sleep(50);
  const no = JSON.parse(localStorage.getItem("wfsim-compute-consent") || "null");
  computeChrome();
  out.no = !card() && no && no.on === false && no.v === COMPUTE_CONSENT_V && !boardVerifyOn();
  localStorage.removeItem("wfsim-compute-consent");
  history.pushState({}, "", "/weapons/Torid/card"); computeChrome();
  out.cardPage = !card();
  history.pushState({}, "", "/"); computeChrome();
  document.querySelector('#compute-ask [data-compute-ask="yes"]').click(); await sleep(50);
  const yes = JSON.parse(localStorage.getItem("wfsim-compute-consent") || "null");
  out.yes = !card() && boardVerifyOn() && yes.on === true && Number.isFinite(Date.parse(yes.at));
  const mark = () => document.getElementById("compute-mark");
  const bar = () => [mark().getBoundingClientRect().width, document.querySelector(".wsearch").getBoundingClientRect().width];
  computeStart({ kind: "board", weapon: "torid", ruler: "standard_single_target", mode: "base" });
  out.mark = mark().hidden ? "" : mark().getAttribute("aria-label");
  out.during = bar();
  computeEnd(null);
  out.after = bar(); out.idle = mark().dataset.state;
  setBoardVerify(false); out.off = mark().hidden; setBoardVerify(true);
  computeBattery = { charging: false }; out.battery = computeHeld(); computeBattery = null;
  computeBattery = { charging: false }; setComputeOnBattery(true); out.batteryAllowed = computeHeld();
  setComputeOnBattery(false); computeBattery = null;
  // HOW MUCH (69-board-work.js \`communityPower\`): the together share of the
  // device whether or not the reader is at it, as lanes each running a share of
  // the time; past 100% with solo, while the reader computes, the two in proportion.
  const cores = detectedCores().n;
  setCommunityShare(30);
  lastTouched = Date.now(); out.power30 = communityPower(); out.want30 = cores * 0.3;
  out.lanes30 = communityLanes(); out.duty30 = communityDuty();
  setCommunityShare(100); setComputePct(100);
  out.alone100 = communityPower();
  readerInFlight += 1; out.shared100 = communityPower(); readerInFlight -= 1;
  setCommunityShare(30); setComputePct(50);
  readerInFlight += 1; out.under100 = communityPower(); readerInFlight -= 1;
  out.cores = cores;
  // THE TWO SLIDERS (10-weapon-search.js \`computeSharesHtml\`), in the menu.
  renderComputePicker();
  const cs = document.getElementById("compute-select");
  out.sliders = cs ? cs.querySelectorAll('input[type="range"]').length : 0;
  const tog = cs && cs.querySelector('[data-cs="together"][data-bound="max"]');
  if (tog) { tog.value = "60"; tog.dispatchEvent(new Event("change", { bubbles: true })); }
  out.set60 = communityShare() === 60;
  out.sum = cs ? (cs.querySelector("[data-cs-sum]") || {}).textContent : "";
  const number = end => cs.querySelector('input[type="number"][data-cs="together"][data-bound="' + end + '"]');
  number('max').value = '17'; number('max').dispatchEvent(new Event('change', { bubbles: true }));
  number('min').value = '3'; number('min').dispatchEvent(new Event('change', { bubbles: true }));
  out.numericRange = { ...computeRange('together') };
  out.numericSaved = JSON.parse(localStorage.getItem(COMPUTE_RANGES_KEY)).together;
  const menu = cs.closest('.tbmore'), menuWasOpen = menu?.classList.contains('open');
  const topbar = cs.closest('.topbar'), topbarWasOpen = topbar?.classList.contains('menu-open');
  menu?.classList.add('open');
  topbar?.classList.add('menu-open');
  const focused = number('min'); focused.focus(); focused.value = '2'; renderComputePicker();
  out.editKept = document.activeElement === focused && focused.value === '2' && number('min') === focused;
  focused.dispatchEvent(new Event('change', { bubbles: true })); focused.blur();
  if (!menuWasOpen) menu?.classList.remove('open');
  if (!topbarWasOpen) topbar?.classList.remove('menu-open');
  const minimum = cs.querySelector('input[type="range"][data-cs="together"][data-bound="min"]');
  minimum.value = '19'; minimum.dispatchEvent(new Event('input', { bubbles: true }));
  out.crossed = { ...computeRange('together') };
  number('max').value = '0'; number('max').dispatchEvent(new Event('change', { bubbles: true }));
  out.zero = boardVerifyOn() && computeHeld() === 'limit' && computeState().key === 'held'
    && computeRange('together').min === 0 && computeRange('together').max === 0
    && cs.querySelector('[data-cs="on"]').checked && !number('max').disabled;
  out.zeroWant = boardSyncBody(verifierId(), { want: 60000, results: [] }).want_ms;
  number('max').value = ''; number('max').dispatchEvent(new Event('change', { bubbles: true }));
  out.emptyKept = number('max').value === '0' && computeRange('together').max === 0;
  setComputeRange('together', 'max', 50);
  computeBudget.pressure(500); computeBudget.pressure(500);
  out.autoZero = computeHeld() === 'busy' && boardSyncBody(verifierId(), { want: 60000, results: [] }).want_ms === 0;
  resumeCut = { lease: 'budget-paused', task: { question: 'budget-row' }, cut: { folded: 1 } };
  out.autoReturned = keptCut({ lease: 'budget-paused', row: 'budget-row' }) === null && resumeCut === null;
  computeBudget.pressure(0, 1);
  setCommunityShare(30);
  out.resumed = boardVerifyOn() && computeHeld() === '';
  localStorage.removeItem("wfsim-community-share"); renderComputePicker();
  // THE ROAD (69-board-work.js \`computeRoad\`): one the reader named is the only
  // one a call takes, with every road dropping; automatic tries the other.
  const servesWas = relayServes, fetchWas = window.fetch;
  relayServes = () => true;
  const hit = [];
  window.fetch = async (url) => { hit.push(String(url).startsWith(RELAY) ? "relay" : "direct"); throw new Error("dropped"); };
  const roadTried = async (v) => {
    setComputeRoad(v); hit.length = 0; await postBoardWork("/api/board/work", {});
    return [...new Set(hit)].sort().join(",");
  };
  out.roadRelay = await roadTried("relay");
  out.roadDirect = await roadTried("direct");
  out.roadAuto = await roadTried("auto");
  window.fetch = fetchWas;
  setComputeRoad("relay"); document.querySelectorAll(".cs").forEach((h) => { h.dataset.words = ""; }); renderComputePicker();
  const sel = document.querySelector('#compute-select [data-cs="road"]');
  out.roadShown = sel ? sel.value : null;
  if (sel) { sel.value = "direct"; sel.dispatchEvent(new Event("change", { bubbles: true })); }
  out.roadSet = computeRoad();
  setComputeRoad("auto"); out.roadKept = localStorage.getItem("wfsim-compute-road");
  relayServes = servesWas; document.querySelectorAll(".cs").forEach((h) => { h.dataset.words = ""; }); renderComputePicker();
  // AN OLDER YES IS NO ANSWER to a statement that now says more.
  localStorage.setItem("wfsim-compute-consent", JSON.stringify({ v: COMPUTE_CONSENT_V - 1, on: true, at: new Date().toISOString() }));
  out.oldYes = !boardVerifyOn();
  localStorage.removeItem("wfsim-compute-consent");
  return JSON.stringify(out);
})()`);
const k = JSON.parse(c);
check("[built site] nothing computes until asked: a card asks, and an old default's yes is no answer", k.wasm && k.asked && k.offBefore, c);
check("...a no is kept and not asked again", k.no, c);
check("...a card page a bot photographs never carries it", k.cardPage, c);
check("...a yes turns it on, kept with the statement and when", k.yes, c);
check("while it runs the top bar's ring says so", /Computing now/.test(k.mark), c);
check("...the ring keeps its size when the task ends, so nothing on the bar moves",
  k.during[0] > 0 && k.during[0] === k.after[0] && k.during[1] === k.after[1] && k.idle === "waiting", c);
check("...it leaves only when computing is turned off, and a battery holds it unless the reader allows it",
  k.off && k.battery === "battery" && k.batteryAllowed === "", c);
check("together takes its share of the device whether or not the reader is at it, as lanes running that share of the time",
  Math.abs(k.power30 - k.want30) < 1e-9 && k.lanes30 === Math.ceil(k.want30 - 1e-9) && Math.abs(k.duty30 * k.lanes30 - k.want30) < 1e-9, c);
check("...past 100% with solo, while the reader computes, the two share the device in proportion; within it, they never touch",
  k.alone100 === k.cores && Math.abs(k.shared100 - k.cores / 2) < 1e-9 && Math.abs(k.under100 - k.want30) < 1e-9, c);
check("solo and together each have two range endpoints, together's edit is kept and the combined maximum is shown",
  k.sliders === 4 && k.set60 && /110% requested/.test(k.sum), c);
check("numeric endpoints keep single-percentage-point values and persist the same range",
  k.numericRange.min === 3 && k.numericRange.max === 17 && JSON.stringify(k.numericRange) === JSON.stringify(k.numericSaved), c);
check("repainting preserves an unfinished numeric edit and its focused node", k.editKept, c);
check("moving the lower handle past the upper handle keeps the range ordered", k.crossed.min === 19 && k.crossed.max === 19, c);
check("zero keeps Together enabled and editable while asking for no new work", k.zero && k.zeroWant === 0 && k.emptyKept, c);
check("raising zero resumes without asking for consent again", k.resumed, c);
check("an adaptive zero target asks for no new work and retains no paused lease", k.autoZero && k.autoReturned, c);
check("...and a yes to an older statement is asked again", k.oldYes, c);
check("a road the reader names in the menu is the only one taken, even when it drops the call; automatic tries both",
  k.roadRelay === "relay" && k.roadDirect === "direct" && k.roadAuto === "direct,relay"
  && k.roadShown === "relay" && k.roadSet === "direct" && k.roadKept === null, c);

// WHEN THE READER COMPUTES, WHATEVER THEY RUN (69-board-work.js `readerBusy`),
// which is when solo and together past 100% share in proportion: a call of
// theirs counts and a together call does not, a search between calls counts,
// and so does another tab's word. A computation, not a catalog: those are the
// build's files and never reach a lane (docs/WASM.md §"Answers the build already knows").
const y = await evaluate(`(async () => {
  const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
  const out = {};
  for (let i = 0; i < 200 && readerBusy(); i++) await sleep(50);
  out.idle = !readerBusy();
  const mine = api("/api/targets", {});
  out.reader = readerInFlight > 0 && readerBusy();
  await mine;
  out.after = !readerBusy();
  const theirs = api("/api/targets", {}, null, { community: true });
  out.community = readerInFlight === 0 && !readerBusy();
  await theirs;
  await initUserTasks();
  const rows = userTasks.rows;
  userTasks.rows = [{ id: 'search-busy-check', kind: 'optimization', state: 'running', destination: 'local' }];
  out.search = readerBusy();
  userTasks.rows[0].state = 'interrupted'; out.searchLatched = !readerBusy(); userTasks.rows = rows;
  const scan = gainScan.running; gainScan.running = true; gainScan.beat = 0;
  out.scanLatched = !readerBusy(); gainScan.running = scan;
  const other = new BroadcastChannel("wfsim-reader-busy");
  other.postMessage({ until: Date.now() + 2000 }); await sleep(100);
  out.otherTab = readerBusy(); other.close(); otherTabBusyUntil = 0;
  return JSON.stringify(out);
})()`);
const yr = JSON.parse(y);
check("[built site] the reader's own call counts as their computing, and a together call does not",
  yr.idle && yr.reader && yr.after && yr.community, y);
check("...a search between calls counts, and so does another tab computing", yr.search && yr.otherTab, y);
check("...but an interrupted search or a stale scan does not keep the reader busy",
  yr.searchLatched && yr.scanLatched, y);

// A BOARD ORDER FIGHTS ON EVERY LANE ITS SHARE BUYS (69-board-work.js
// `measureRow`), and its score, metric and work are the single fold's to the
// bit: the shards are folded in run order however the lanes raced.
const f = await evaluate(`(async () => {
  const out = { wasm: !!WASM };
  if (!WASM) return JSON.stringify(out);
  const rows = await (await fetch("/board/braton_prime.json")).json();
  const row = rows.find((r) => r.benchmark === "standard_single_target" && (r.mode || "base") === "base" && !(r.mods || []).includes("riven"));
  const record = { weapon: "braton_prime" };
  for (const k of ["mods", "evolutions", "arcanes", "valence", "exilus"]) if (row[k] !== undefined) record[k] = row[k];
  const order = await api("/api/board/order", { record, ruler: "standard_single_target", mode: "base" });
  const request = { ...order.request, runs: 48 };
  const one = await api("/api/board/fold", { request, from: 0, count: 48 });
  const want = await api("/api/board/score", { ruler: "standard_single_target", request, acc: one.acc });
  // This fixture owns the lanes; the dispatcher has separate work/lease fixtures.
  const dispatch = workOnce;
  workOnce = async () => false;
  try {
    setCommunityShare(100); setBoardVerify(true); lastTouched = 0;
    const used = new Set();
    (await boardLanes(communityLanes())).forEach((l, i) => {
      const call = l.call;
      l.call = (p, b, x, c) => { if (p === "/api/board/runs") used.add(i); return call(p, b, x, c); };
    });
    const got = await measureRow(request, "standard_single_target", () => true);
    out.lanes = communityLanes(); out.used = used.size;
    out.same = !!got && got.score === want.score && got.metric === want.metric && got.work === want.work;
    out.got = got && [got.score, got.metric, got.work]; out.want = [want.score, want.metric, want.work];
    return JSON.stringify(out);
  } finally {
    setBoardVerify(false);
    localStorage.removeItem("wfsim-community-share"); lastTouched = Date.now();
    workOnce = dispatch;
  }
})()`);
const fr = JSON.parse(f);
check("[built site] a board order fights on more than one lane when its share buys them",
  !fr.wasm || fr.lanes < 2 || fr.used >= 2, f);
check("...and its score, metric and work are the single fold's to the bit", !fr.wasm || fr.same, f);

// A ROW CUT SHORT RESUMES (69-board-work.js `RESUME_KEY`): the page's own loop
// computes a row, the page goes (`pagehide`) mid-row and keeps that row back from
// what it gives back, and the next ask renews it before anything else and folds
// on from where it stood — the uncut row's bits. Taken since, another engine's,
// or computing turned off, the cut is dropped. The board's endpoints are stubbed.
// PROTOCOL 7, the one a page falls back to (`boardProtocol`): protocol 8's loop
// is scripts/check_compute_queue.mjs's.
const rs = await evaluate(`(async () => {
  const out = { wasm: !!WASM };
  if (!WASM) return JSON.stringify(out);
  boardProtocol = 7;
  const wait = async (ok, ms) => { const end = Date.now() + ms; while (!ok()) { if (Date.now() > end) return false; await new Promise((r) => setTimeout(r, 20)); } return true; };
  const kick = () => { if (computeWake) computeWake(); };
  const rows = await (await fetch("/board/braton_prime.json")).json();
  const row = rows.find((r) => r.benchmark === "standard_single_target" && (r.mode || "base") === "base" && !(r.mods || []).includes("riven"));
  const record = { weapon: "braton_prime" };
  for (const k of ["mods", "evolutions", "arcanes", "valence", "exilus"]) if (row[k] !== undefined) record[k] = row[k];
  const RUNS = 600;
  const order = await api("/api/board/order", { record, ruler: "standard_single_target", mode: "base" });
  const request = { ...order.request, runs: RUNS };
  const one = await api("/api/board/fold", { request, from: 0, count: RUNS });
  const want = await api("/api/board/score", { ruler: "standard_single_target", request, acc: one.acc });
  const realApi = api;
  api = (p, b, x, o) => (p === "/api/board/order" ? realApi(p, b, x, o).then((r) => (r && r.ok ? { ...r, request: { ...r.request, runs: RUNS } } : r)) : realApi(p, b, x, o));
  const T = { question: "a".repeat(32), identity: "resume-row", record, ruler: "standard_single_target", mode: "base" };
  const L = "b".repeat(32);
  const calls = [];
  let handed = false, held = true;
  const realFetch = window.fetch;
  window.fetch = async (url, init) => {
    const path = typeof url === "string" ? url : url.url;
    if (!/^\\/api\\/board\\/(work|renew|answers|release)$/.test(path)) return realFetch(url, init);
    const body = JSON.parse(init.body);
    calls.push([path, body]);
    const reply = (j) => new Response(JSON.stringify(j), { status: 200, headers: { "content-type": "application/json" } });
    if (path === "/api/board/work") {
      if (handed || body.ahead) return reply({ ok: true, work: null, pack: null });
      handed = true;
      return reply({ ok: true, work: null, pack: { lease: L, lease_ms: 300000, tasks: [T] } });
    }
    if (path === "/api/board/renew") return reply({ ok: true, held, renew_ms: 300000 });
    return reply({ ok: true });
  };
  const beacons = [];
  navigator.sendBeacon = (path, body) => { beacons.push([path, JSON.parse(String(body))]); return true; };
  const consent = (on) => localStorage.setItem("wfsim-compute-consent", JSON.stringify({ v: COMPUTE_CONSENT_V, on, at: new Date().toISOString() }));
  const stored = () => JSON.parse(localStorage.getItem(RESUME_KEY) || "null");
  setCommunityShare(100); lastTouched = 0;
  consent(true);
  kick();
  // CUT SHORT a few folds in, as a reload does it: the browser's pagehide.
  out.started = await wait(() => resumeCut && resumeCut.cut.folded > 0 && resumeCut.cut.folded < RUNS / 2, 60000);
  dispatchEvent(new Event("pagehide"));
  const gone = beacons.find(([p]) => p === "/api/board/answers");
  out.keep = !!gone && gone[1].lease === L && gone[1].done === true && gone[1].keep === T.question;
  const kept = stored();
  out.saved = !!kept && kept.engine === ENGINE_ID && kept.lease === L && kept.task.question === T.question && kept.cut.folded > 0;
  out.cutAt = kept && kept.cut.folded;
  out.bytes = (localStorage.getItem(RESUME_KEY) || "").length;
  // …AND RESUMED by the next ask: renewed first, nothing asked before it, folded on to the uncut bits.
  const mark = calls.length;
  kick();
  out.answered = await wait(() => calls.some(([p, b]) => p === "/api/board/answers" && b.answers.some((a) => a.question === T.question)), 120000);
  const after = calls.slice(mark);
  const firstRenew = after.findIndex(([p, b]) => p === "/api/board/renew" && b.question === T.question && b.lease === L);
  const firstWork = after.findIndex(([p]) => p === "/api/board/work");
  out.renewedFirst = firstRenew >= 0 && (firstWork < 0 || firstRenew < firstWork);
  out.order = after.slice(0, 4).map(([p, b]) => p.slice(11) + (b.ahead ? "+ahead" : ""));
  const a = (after.find(([p, b]) => p === "/api/board/answers" && b.answers.some((x) => x.question === T.question)) || [null, { answers: [] }])[1];
  const got = a.answers.find((x) => x.question === T.question);
  out.same = !!got && a.lease === L && got.score === want.score && got.metric === want.metric && got.work === want.work;
  out.got = got && [got.score, got.metric, got.work]; out.want = [want.score, want.metric, want.work];
  out.cleared = stored() === null;
  // A ROW TAKEN SINCE: the renewal says so, the cut is dropped and nothing is answered.
  const cutOf = (question, engine = ENGINE_ID) => localStorage.setItem(RESUME_KEY, JSON.stringify({ ...kept, engine, task: { ...T, question } }));
  held = false;
  cutOf("c".repeat(32));
  let m = calls.length;
  kick();
  out.lostRenewed = await wait(() => calls.slice(m).some(([p, b]) => p === "/api/board/renew" && b.question === "c".repeat(32)), 30000);
  await wait(() => stored() === null, 10000);
  out.lostDropped = stored() === null && !calls.slice(m).some(([p, b]) => p === "/api/board/answers" && b.answers.some((x) => x.question === "c".repeat(32)));
  // ANOTHER ENGINE'S FOLD is never resumed, nor renewed.
  held = true;
  cutOf("d".repeat(32), "0".repeat(12));
  m = calls.length;
  kick();
  await wait(() => stored() === null, 30000);
  out.engineDropped = stored() === null && !calls.slice(m).some(([p, b]) => p === "/api/board/renew" && b.question === "d".repeat(32));
  // COMPUTING TURNED OFF drops it.
  consent(false);
  cutOf("e".repeat(32));
  m = calls.length;
  kick();
  await wait(() => stored() === null, 30000);
  out.offDropped = stored() === null && !calls.slice(m).some(([p, b]) => p === "/api/board/renew" && b.question === "e".repeat(32));
  window.fetch = realFetch; api = realApi;
  localStorage.removeItem("wfsim-compute-consent"); localStorage.removeItem("wfsim-community-share"); lastTouched = Date.now();
  return JSON.stringify(out);
})()`);
const rz = JSON.parse(rs);
check("[built site] a page that goes mid-row keeps that row back from what it gives back, its fold saved with its engine",
  !rz.wasm || (rz.started && rz.keep && rz.saved), rs);
check("...the next ask renews it before asking for anything, and folds on to the uncut row's bits", !rz.wasm || (rz.answered && rz.renewedFirst && rz.same && rz.cleared), rs);
check("...a row taken since is dropped unanswered, another engine's fold never renewed, and turning computing off drops it",
  !rz.wasm || (rz.lostRenewed && rz.lostDropped && rz.engineDropped && rz.offDropped), rs);

// A PAGE THE BROWSER FREEZES (69-board-work.js `computeFrozen`): what it holds
// goes back at once, by beacon, and woken it asks for work at once and /compute
// says the browser put it to sleep, with how to keep the site awake. Frozen and
// woken here as the browser does, by its own lifecycle.
await evaluate(`(() => {
  window.__beacons = [];
  navigator.sendBeacon = (path, body) => { window.__beacons.push([path, String(body)]); return true; };
  localStorage.setItem("wfsim-compute-consent", JSON.stringify({ v: COMPUTE_CONSENT_V, on: true, at: new Date().toISOString() }));
  heldPack = { lease: "f".repeat(32), verifier: "z".repeat(24), tasks: [], next: 0, sentAt: Date.now(), until: Date.now() + 60_000,
    unsent: [{ key: "k", question: "e".repeat(32), score: 1, metric: "kpm", work: 1 }] };
  window.__woke = false; computeWake = () => { window.__woke = true; };
  return true;
})()`);
await app.send("Page.setWebLifecycleState", { state: "frozen" });
await app.sleep(300);
await app.send("Page.setWebLifecycleState", { state: "active" });
await app.sleep(300);
const z = JSON.parse(await evaluate(`(async () => {
  const out = { beacons: window.__beacons, frozen: computeFrozen, woke: window.__woke, slept: computeSlept, held: heldPack };
  history.pushState({}, "", "/compute"); route(); await new Promise((ok) => setTimeout(ok, 400));
  out.note = (document.getElementById("compute-browser") || { textContent: "" }).textContent.includes("put this page to sleep");
  localStorage.removeItem("wfsim-compute-consent");
  return JSON.stringify(out);
})()`));
// …ITS PACK'S ANSWERS SO FAR WITH IT, in the one beacon that gives back the rest.
const handed = z.beacons.map(([p, b]) => [p, JSON.parse(b)]).find(([p]) => p === "/api/board/answers");
check("a page the browser freezes hands back what it holds at once, its pack's answers so far with it",
  z.held === null && handed && handed[1].lease === "f".repeat(32) && handed[1].done === true
  && handed[1].answers.length === 1 && handed[1].answers[0].question === "e".repeat(32) && !("key" in handed[1].answers[0]), JSON.stringify(z));
check("...woken, it asks for work at once, and /compute says the browser put it to sleep", z.frozen && z.woke && z.slept && z.note, JSON.stringify(z));

// WHAT A DEVICE IS CALLED until its owner names it (73-compute.js
// \`deviceGuessReady\`): the pinned library, served from this origin, reads the
// system, the browser and a phone's model — a browser inside WeChat too.
const WECHAT = "Mozilla/5.0 (Linux; Android 13; V2227A Build/TP1A.220624.014; wv) AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/111.0.5563.116 Mobile Safari/537.36 XWEB/5235 MMWEBSDK/20230805 MicroMessenger/8.0.42.2460(0x28002A35) WeChat/arm64 Weixin NetType/WIFI Language/zh_CN ABI/arm64";
const here = JSON.parse(await evaluate(`(async () => JSON.stringify({ label: await deviceGuessReady(), lib: typeof UAParser === "function" }))()`));
await app.send("Emulation.setUserAgentOverride", { userAgent: WECHAT });
const wx = await evaluate(`(async () => { deviceGuess = null; deviceGuessing = null; return await deviceGuessReady(); })()`);
check("a device is first called by its system and browser, read by the library this site serves itself",
  here.lib && / · /.test(here.label), JSON.stringify(here));
check("...and a phone by its maker and model, a browser inside WeChat by WeChat", wx === "Vivo V2227A · WeChat", wx);

// TODAY IS THE UTC DAY, its start said in the reader's own time; and the time
// this browser computed counts a task in hand between its signs of life, a
// freeze adding no more than one gap.
const day = await evaluate(`(() => {
  const out = {};
  out.since = pointsSince() === new Date().toISOString().slice(0, 10) + "T00";
  localStorage.removeItem(COMPUTED_KEY);
  computeStart({ kind: "board", weapon: "torid", ruler: "standard_single_target", mode: "base" });
  computedLast = Date.now() - 30_000; computeProgress(1, 10);
  out.ticked = Math.round(computedToday() / 1000);
  computedLast = Date.now() - 600_000; computeProgress(2, 10);
  out.frozen = Math.round((computedToday() - out.ticked * 1000) / 1000);
  computeEnd(null);
  const before = computedToday(); computeProgress(3, 10); out.idle = computedToday() === before;
  localStorage.setItem(COMPUTED_KEY, JSON.stringify({ day: "2000-01-01", ms: 5_000_000 }));
  out.yesterday = computedToday();
  localStorage.removeItem(COMPUTED_KEY);
  const midnight = new Date(new Date().toISOString().slice(0, 10) + "T00:00:00Z");
  out.note = computeDayHtml().includes(new Intl.DateTimeFormat(accountLocale(), { hour: "2-digit", minute: "2-digit" }).format(midnight));
  return out;
})()`);
check("today's points are asked from the UTC day's first hour", day.since, JSON.stringify(day));
check("...and the page says when that is, in the reader's own time", day.note, JSON.stringify(day));
check("time computing counts a task in hand between its signs of life", Math.abs(day.ticked - 30) <= 1, JSON.stringify(day));
check("...a frozen page adding at most one gap, nothing with no task, and nothing of another day",
  Math.abs(day.frozen - 120) <= 1 && day.idle && day.yesterday === 0, JSON.stringify(day));

await app.finish("the compute page shows what each device does, by kind, and nothing private");
