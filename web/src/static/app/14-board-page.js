// ---- THE BOARD: one ruler, every weapon ---------------------------------
//
// WHAT IT IS FOR: the fastest way to see which weapons are
// strong, and which nobody has measured yet — so the empty rows are as much the
// point as the full ones. A visitor who fills one is finding an optimum for
// everybody, and a row that looks impossible is how a bug in this engine gets
// found from outside it.
//
// ONE NUMBER PER WEAPON, its best. Everything else about that weapon — the
// other builds, the deeper ranks — lives on the weapon's own page, which is
// where a click goes. That is what keeps this page O(weapons) whatever the
// board grows to, and what will let a benchmark hold a hundred builds per
// weapon without any of them being fetched to draw this.
let benchPick = null;

const benchList = () => META.benchmarks || [];
// THE LIST IS ALREADY IN THE RIGHT ORDER: `board::benchmarks::all()` puts the
// PRIMARY ruler first, so `[0]` is the one a reader should meet. It was path
// order until a second ruler arrived and put a brand-new empty board in front
// of the populated one.
const benchCurrent = () =>
  benchList().find((b) => b.id === benchPick) || benchList()[0] || null;

/// Published cell directories identify files; visible selection starts with the fight.
const benchSceneOf = (b) => (b && b.cell_dir) || "";
const benchScenes = () => [...new Set(benchList().map(benchSceneOf))];
function benchHierarchyFirst(list) {
  const bases = [...new Set(list.map((b) => b.base || b.id))];
  return list.map((b, i) => [bases.indexOf(b.base || b.id), i, b]).sort((x, y) => x[0] - y[0] || x[1] - y[1]).map((x) => x[2]);
}
/// A SCENE IN WORDS, as its rulers' `scene_name` says it.
const benchSceneName = (dir) => {
  const b = benchList().find((x) => benchSceneOf(x) === dir);
  return b && b.scene_name ? tr(b.scene_name) : dir;
};
const benchShort = (id) => headlessBenchmarkName(META, id, tr);
const benchParts = (id) => headlessBenchmarkParts(META, id);
const benchLabelOr = (id, fallback) => benchList().some((b) => b.id === id) ? benchShort(id) : fallback;

/// Preserve compatible dimensions in hierarchy order when one choice changes.
function benchChoose(id, axis, tag) {
  const current = benchParts(id);
  let choices = benchList().filter((b) => benchParts(b.id).some((x) => x.axis === axis && x.tag === tag));
  for (const part of current) {
    if (part.axis === axis) continue;
    const same = choices.filter((b) => benchParts(b.id).some((x) => x.axis === part.axis && x.tag === part.tag));
    if (same.length) choices = same;
  }
  return choices[0]?.id || id || benchList()[0]?.id;
}
function benchSelectorHtml(id, legacy = false) {
  const selected = benchList().find((b) => b.id === id) || benchList()[0];
  if (!selected) return "";
  const parts = benchParts(selected.id), base = parts[0].tag;
  const rows = parts.map((part) => {
    const pool = part.axis === "base" ? benchList() : benchList().filter((b) => (b.base || b.id) === base);
    const options = new Map();
    for (const b of pool) {
      const p = benchParts(b.id).find((x) => x.axis === part.axis);
      if (p && !options.has(p.tag)) options.set(p.tag, p);
    }
    return `<div class="board-choice-row" data-board-axis="${part.axis}"><span class="slotf-lab">${escHtml(tr(part.label))}</span><div class="board-choice-options">${[...options.values()].map((p) => {
      const next = benchChoose(selected.id, p.axis, p.tag);
      const old = !legacy ? "" : p.axis === "base" ? ` data-bench="${escHtml(p.tag)}"`
        : p.axis === "other" ? "" : ` data-axis="${p.axis}" data-scene="${escHtml(next)}"`;
      return filterChip(tr(p.name), p.tag === part.tag,
        `data-board-choice="${escHtml(next)}"${old}${options.size === 1 ? " disabled" : ""}`);
    }).join("")}</div></div>`;
  }).join("");
  return `<div class="board-selector" data-board-selected="${escHtml(selected.id)}">${rows}<div class="board-choice-summary">${escHtml(benchShort(selected.id))}</div></div>`;
}
function wireBenchSelector(root, pick) {
  root?.querySelectorAll("[data-board-choice]").forEach((button) => {
    button.onclick = () => pick(button.dataset.boardChoice);
  });
}
function openBenchSelector(anchor, id, pick) {
  closePopovers(anchor);
  let pop = $("board-choice-popover");
  if (!pop) {
    pop = document.createElement("div"); pop.id = "board-choice-popover";
    pop.className = "popover board-choice-popover"; pop.setAttribute("role", "dialog");
    pop.onclick = (event) => event.stopPropagation(); document.body.appendChild(pop);
  }
  pop.setAttribute("aria-label", tr("Choose a board"));
  let selected = id || benchList()[0]?.id;
  const position = () => {
    place(pop, anchor);
    const top = Math.max(6, Math.min(pop.getBoundingClientRect().top, innerHeight - 6 - pop.offsetHeight));
    pop.style.top = (scrollY + top) + "px";
  };
  const draw = () => {
    pop.innerHTML = benchSelectorHtml(selected) + `<button type="button" class="ghost-btn" data-board-apply>${escHtml(tr("Use this board"))}</button>`;
    wireBenchSelector(pop, (next) => { selected = next; draw(); position(); });
    pop.querySelector("[data-board-apply]").onclick = () => { pop.hidden = true; pick(selected); };
  };
  draw(); pop.hidden = false; position();
  pop.querySelector("[data-board-apply]").focus({ preventScroll: true });
}
function benchChecklistHtml(ids, selected) {
  const wanted = new Set(ids), rows = benchList().filter((b) => wanted.has(b.id));
  const bases = [...new Set(rows.map((b) => (b.base || b.id)))];
  return bases.map((base) => {
    const mine = rows.filter((b) => (b.base || b.id) === base);
    const scenes = [...new Set(mine.map((b) => benchParts(b.id).find((p) => p.axis === "scene")?.tag))];
    return `<details class="board-check-group"><summary>${escHtml(tr(benchParts(mine[0].id)[0].name))}</summary>` + scenes.map((scene) => {
      const cells = mine.filter((b) => benchParts(b.id).find((p) => p.axis === "scene")?.tag === scene);
      const label = benchParts(cells[0].id).find((p) => p.axis === "scene")?.name || "";
      const ticks = cells.map((b) => {
        const rest = benchParts(b.id).filter((p) => !["base", "scene"].includes(p.axis)).map((p) => tr(p.name)).join(" › ");
        return `<label class="fp-tick"><input type="checkbox" data-rb="${escHtml(b.id)}"${selected.has(b.id) ? " checked" : ""}><span title="${escHtml(benchShort(b.id))}">${escHtml(rest)}</span></label>`;
      }).join("");
      return `<div class="board-check-scene"><b>${escHtml(tr(label))}</b>${ticks}</div>`;
    }).join("") + `</details>`;
  }).join("");
}

/// THE FORM A CYCLE SPENDS — the gauge-fed one.
const earnedForm = (w) => headlessEarnedForm(w);
/// A MODE'S NAME, its FORM's, told from a sibling that reads the same
/// (`headlessModeLabel`).
const bareModeLabel = (w, id) => headlessBareModeLabel(pageSay(), w, id);
const modeLabel = (w, id) => headlessModeLabel(pageSay(), w, id);

/// WHICH BUILDS THE BOARD IS SHOWING — `all`, `plain` or `riven`.
///
/// The RANKING is one list: a riven build does not always beat a plain one, so
/// ranking them apart would publish a comparison the fight does not make. What this decides is which subset each weapon's SHOWN
/// row is drawn from — and the reason it exists is `plain`: under `all`, a
/// weapon whose riven build wins hides its plain build entirely, and those are
/// the builds most readers can actually make.
let benchRivenView = "all";
const BENCH_VIEWS = [
  ["all", "All builds"],
  ["plain", "No riven"],
  ["riven", "Riven only"],
];
const rowHasRiven = (r) => !!(r && r.riven);

/// WHICH ENTRANTS ARE BEING RANKED: a slot (or all of them), that slot's own
/// chips (`slotFilterRows`, the home page's), a name, and whether rows nobody
/// has measured are listed. All of it rides the address, so a filtered board
/// is a link a reader can send.
///
/// AN ABILITY-SCALED EXALTED WEAPON IS NEVER IN ANOTHER'S LIST. Its numbers
/// are its Warframe's ability's: it seats no capacity of its own and scales
/// with ability strength, so its KPM and a gun's are not like terms. "All"
/// leaves it out, and the Exalted slot ranks it in a list of its own.
let benchSlot = "all";
let benchSlotFilter = slotFilterNew();
let benchMeasuredOnly = false;
let benchByFamily = false;
let benchQuery = "";
const benchPool = () => (META.weapons || []).filter((w) => (benchSlot === "all" ? !w.exalted : w.slot === benchSlot));

/// THE ADDRESS IS THE STATE: read once when the page opens, written on every
/// change without a history entry per click.
function benchReadUrl() {
  const p = new URLSearchParams(location.search);
  benchPick = p.get("ruler") || benchPick;
  benchSlot = p.get("slot") || "all";
  benchSlotFilter = { type: p.get("type") || "", cls: p.get("class") || "",
    tags: (p.get("tags") || "").split(",").filter(Boolean) };
  benchRivenView = ["plain", "riven"].includes(p.get("riven")) ? p.get("riven") : "all";
  benchMeasuredOnly = p.get("measured") === "1";
  benchByFamily = p.get("family") === "1";
  benchQuery = p.get("q") || "";
}
function benchWriteUrl() {
  const p = new URLSearchParams();
  const cur = benchCurrent();
  if (cur && cur !== benchList()[0]) p.set("ruler", cur.id);
  if (benchSlot !== "all") p.set("slot", benchSlot);
  if (benchSlotFilter.type) p.set("type", benchSlotFilter.type);
  if (benchSlotFilter.cls) p.set("class", benchSlotFilter.cls);
  if (benchSlotFilter.tags.length) p.set("tags", benchSlotFilter.tags.join(","));
  if (benchRivenView !== "all") p.set("riven", benchRivenView);
  if (benchMeasuredOnly) p.set("measured", "1");
  if (benchByFamily) p.set("family", "1");
  if (benchQuery) p.set("q", benchQuery);
  const q = p.toString();
  if (/^\/benchmark\/?$/.test(stripLocalePrefix(location.pathname)) && location.search !== (q ? "?" + q : "")) {
    history.replaceState(history.state, "", location.pathname + (q ? "?" + q : ""));
  }
}

/// A BOARD ROW'S RIVEN, AS A LOCAL ITEM — the name it takes on the reader's
/// machine. Names are labels; read-only references below carry their own spec.
const boardRivenName = (rv) => headlessBoardRivenName(pageSay(), rv);

/// Board definitions stay outside the reader's owned custom collection.
const boardRivenState = (rv) => headlessBoardRivenState(rv);
const READONLY_RIVEN_PREFIX = "riven:readonly:";
const isReadOnlyRivenId = (id) => typeof id === "string" && id.startsWith(READONLY_RIVEN_PREFIX);
/// A self-contained reference survives saved starts and results across reloads.
function boardRivenRef(w, rv) {
  const spec = boardRivenState(rv);
  return READONLY_RIVEN_PREFIX + encodeURIComponent(JSON.stringify([rivenScope(w.id), spec]));
}
/// Resolve only the current family's read-only equipment, never an owned card.
function readOnlyRiven(id, weapon = rivenContextWeapon || presetWeapon()) {
  if (!isReadOnlyRivenId(id)) return null;
  try {
    const [scope, state, displayName] = JSON.parse(decodeURIComponent(id.slice(READONLY_RIVEN_PREFIX.length)));
    const line = (b) => b && typeof b.id === "string" && Number.isFinite(b.roll);
    if (scope !== rivenScope(weapon) || !state || !Array.isArray(state.bonuses)
        || !state.bonuses.every(line) || (state.malus !== null && !line(state.malus))
        || !Number.isInteger(state.rank) || state.rank < 0 || state.rank > (META.riven_rules?.max_rank ?? 8)
        || !["madurai", "vazarin", "naramon"].includes(state.polarity)) return null;
    return { id: id.slice(RIVEN_PREFIX.length), name: (typeof displayName === "string" && displayName) || boardRivenName({
      bonuses: state.bonuses.map((b) => b.id), malus: state.malus && state.malus.id,
      rolls: state.bonuses.map((b) => b.roll).concat(state.malus ? [state.malus.roll] : []),
    }), state, readonly: true };
  } catch (_) { return null; }
}
const inBenchView = (r) =>
  benchRivenView === "all"
  || (benchRivenView === "riven") === rowHasRiven(r);

/// The published index carries the leaders of the revisions in its catalog.
const benchRowsUnder = (cur, id) => rulerBoardIndex(cur)?.[id] || [];

const benchEntries = (cur, weapons) => {
  const out = [];
  for (const w of weapons) {
    let best = null, bestMode = (w.modes || ["base"])[0];
    for (const m of w.modes || ["base"]) {
      const rows = benchRowsUnder(cur, w.id)
        .filter((r) => r.benchmark === cur.id && (r.mode || "base") === m)
        .filter(inBenchView);
      const row = rows.length ? rows.reduce((a, r) => (r.score > a.score ? r : a), rows[0]) : null;
      if (row && (!best || row.score > best.score)) { best = row; bestMode = m; }
    }
    if (best || !benchMeasuredOnly) out.push({ w, mode: bestMode, row: best });
  }
  return out;
};

/// HOW MANY BUILDS ARE IN THE LIBRARY, asked once per page and cached.
///
/// The board is a STATIC FILE committed to the repo and served from the CDN,
/// which is what makes it fast and free — and what makes it only as fresh as
/// the last scoring run. Moving it behind a service to make it live would trade
/// the fast, unblockable path for a slow one; instead the file stays, and this
/// asks the library the one fact the file cannot carry about itself.
///
/// A COUNT is all that comes back. It is enough for the sentence it is in and
/// it is the most the store can honestly say: nothing about a submitter is kept
/// there, so nothing about one can be reported here.
let benchPending = null;
function benchPendingAsk() {
  if (benchPending !== null) return;
  benchPending = "asking";
  fetch("/api/board/pending")
    .then((r) => (r.ok ? r.json() : null))
    .then((j) => {
      benchPending = j && j.ok ? j : "failed";
      // Only a repaint, and only if the reader is still on the board — the
      // number is a footnote and never worth stealing a render for.
      if ($("bench-board")) renderBenchBoard();
    })
    .catch(() => { benchPending = "failed"; });
}

/// Report the outstanding work confirmed by the selected ruler.
function benchPendingNote(cur) {
  benchPendingAsk();
  if (!benchPending || typeof benchPending !== "object") return "";
  const note = (text) => ` <span class="bench-pending">${escHtml(text)}</span>`;
  let out = "";
  const owed = benchPending.owed && cur ? benchPending.owed[cur.id] : undefined;
  if (Number.isFinite(owed) && owed > 0) {
    out += note(tr("· {n} rows still being measured").replace("{n}", owed));
  }
  return out;
}

/// THE RULER'S FIGHT AS A PICTURE, drawn only while its fold is open: shut on
/// a phone by default, where it would fill the screen above the ranking, and
/// drawn the moment a reader opens it.
function benchArena(cur) {
  const fold = $("bench-arena-fold");
  const bar = $("bench-arena");
  if (fold && !fold.dataset.set) {
    fold.dataset.set = "1";
    fold.open = !matchMedia("(max-width: 700px)").matches;
    fold.ontoggle = () => { if (fold.open) benchArena(benchCurrent()); };
  }
  if (bar && cur && (!fold || fold.open)) {
    const sc = { ...defaultScenario(), ...headlessRulerScenario(META, cur.scenario, presetWeapon()) };
    sc.player_at = [...(sc.player_at || [0, 0])];
    sc.target_at = [...(sc.target_at || [0, CONTACT_M])];
    // THE RULER'S OWN CROWD, never `= []` and `= null`: a benchmark CAN have
    // a formation, and hardcoding its absence draws a single body for a
    // 361-body fight while the rules beside it say otherwise. A picture that
    // contradicts the standard beside it
    // is worse than no picture.
    sc.formation = (sc.formation || []).map((f) => ({ ...f, at: [...f.at] }));
    sc.aim_at = sc.aim_at ? [...sc.aim_at] : null;
    mountArena(bar, sc, (allEnemies().find((e) => e.id === sc.enemy) || allEnemies()[0]), { readonly: true });
  }
}

const benchPress = filterPress("#bench-picker button, #bench-filters button, #bench-filters summary", renderBenchBoard);
function renderBenchBoard() {
  const box = $("bench-board");
  if (!box || !META) return;
  if (benchPress.defer()) return;
  const picker = $("bench-picker");
  const cur = benchCurrent();
  if (picker) {
    picker.onpointerdown = benchPress.start;
    const restorePicker = filterFocus(picker, "[data-board-choice]");
    picker.innerHTML = benchSelectorHtml(cur?.id, true);
    restorePicker();
    wireBenchSelector(picker, (id) => { benchPick = id; benchShowPicked(); });
  }
  if ($("bench-scenes")) $("bench-scenes").replaceChildren();
  if (!cur) { box.innerHTML = ""; return; }
  // Keep the same touch targets while a board response replaces the rankings.
  const view = $("bench-view");
  view.setAttribute("aria-label", tr("Builds"));
  for (const [value, label] of BENCH_VIEWS) {
    let button = view.querySelector(`[data-bview="${value}"]`);
    if (!button) {
      button = document.createElement("button");
      button.type = "button";
      button.className = "bchip";
      button.dataset.bview = value;
      button.onclick = () => { benchRivenView = value; benchWriteUrl(); renderBenchBoard(); };
      view.append(button);
    }
    button.textContent = tr(label);
    button.classList.toggle("sel", benchRivenView === value);
    button.setAttribute("aria-pressed", benchRivenView === value);
  }
  // …AND WHICH ENTRANTS, one panel above the list: the slot,
  // that slot's own chips, measured-only and a name. Every row
  // of it is one scrolling line, so on a phone the list is not pushed below
  // the fold by filters.
  const filters = $("bench-filters");
  if (filters) {
    filters.onpointerdown = benchPress.start;
    const restoreFocus = filterFocus(filters, "button, summary");
    const slots = ((META && META.equipment_slots) || []).filter((sl) => sl.holds === "weapon");
    const inSlot = (id) => (META.weapons || []).filter((w) => w.slot === id).length;
    const sfChips = benchSlot === "all" ? "" : slotFilterRows(benchPool(), benchSlotFilter);
    const active = (benchSlot !== "all") + !!benchSlotFilter.type + !!benchSlotFilter.cls
      + benchSlotFilter.tags.length + benchMeasuredOnly + benchByFamily;
    const q = $("bench-q");
    const caret = q && document.activeElement === q && [q.selectionStart, q.selectionEnd, q.selectionDirection];
    const open = filters.querySelector("details") ? filters.querySelector("details").open
      : !matchMedia("(max-width: 700px)").matches;
    filters.innerHTML = `<div class="slotf-row"><input id="bench-q" class="slotf-search" type="search"
        placeholder="${escHtml(tr("Search by name"))}" value="${escHtml(benchQuery)}"></div>
      <details class="slotf-box"${open ? " open" : ""}><summary>${escHtml(tr("Filters"))}${
        active ? ` <span class="bcnt">${active}</span>` : ""}</summary>
      <div class="slotf-row"><span class="slotf-lab">${escHtml(tr("Equipment slot"))}</span>${
        filterChip(tr("All"), benchSlot === "all", `data-bslot="all"`)}${
        slots.map((sl) => filterChip(tr(sl.name), benchSlot === sl.id, `data-bslot="${escHtml(sl.id)}"`, inSlot(sl.id))).join("")}</div>
      ${sfChips}
      <div class="slotf-row"><span class="slotf-lab">${escHtml(tr("Builds"))}</span>${
        filterChip(tr("Hide unmeasured"), benchMeasuredOnly, `data-bmeasured="1"`)}${
        filterChip(tr("Best per family"), benchByFamily, `data-bfamily="1"`)}</div>
      </details>`;
    const redraw = () => { benchWriteUrl(); renderBenchBoard(); };
    filters.querySelectorAll("[data-bslot]").forEach((el) => {
      el.onclick = () => { benchSlot = el.dataset.bslot; benchSlotFilter = slotFilterNew(); redraw(); };
    });
    filters.querySelectorAll("[data-sf]").forEach((el) => {
      el.onclick = () => { slotFilterClick(benchSlotFilter, el); redraw(); };
    });
    filters.querySelector("[data-bmeasured]").onclick = () => { benchMeasuredOnly = !benchMeasuredOnly; redraw(); };
    filters.querySelector("[data-bfamily]").onclick = () => { benchByFamily = !benchByFamily; redraw(); };
    const input = $("bench-q");
    onTyped(input, () => { benchQuery = input.value; redraw(); });
    if (caret) {
      input.focus({ preventScroll: true });
      input.setSelectionRange(...caret);
    } else restoreFocus();
  }
  // THE RULES, under the ruler that makes them. Collapsed by default: a reader
  // who wants the ranking should not have to scroll a standard to reach it, and
  // one who doubts a row should not have to leave the page to check the terms.
  const rules = $("bench-rules");
  if (rules) {
    const rs = cur.rules || [];
    // THE DEFINITION FIRST AND IN VIEW, THE TERMS FOLDED. A ruler whose name
    // says "standard" says what that means where every reader sees it; the
    // rules are the detail behind it.
    const why = cur.standard
      ? `<p class="bstd">${escHtml(tr(cur.standard))}</p>` : "";
    rules.innerHTML = !rs.length && !why ? "" : `${why}${!rs.length ? "" : `<details class="brules">
      <summary>${escHtml(tr("What this benchmark measures"))}</summary>
      <ul>${rs.map((x) => `<li>${escHtml(tr(x))}</li>`).join("")}</ul>
    </details>`}`;
  }
  // THE RULER'S FIGHT, DRAWN. The rules above say it in sentences; this is
  // the same fight as a picture, by the same component the simulator uses, so
  // the two cannot describe different arenas.
  //
  // READ-ONLY, and doubly so: `mountArena` is told, and the scene also asks
  // `officialScenarioActive` at the gesture — a board's positions are pinned.
  benchArena(cur);
  const leaders = benchIndexOf(cur);
  if (!leaders.index && (leaders.asking || leaders.lost)) {
    box.innerHTML = leaders.asking
      ? `<div class="sim-empty">${loadingHtml("Loading the board…")}</div>`
      : `<div class="sim-empty">${escHtml(tr("The board could not be reached."))} <button type="button" class="ghost-btn small" id="bench-retry">${escHtml(tr("Retry"))}</button></div>`;
    const again = $("bench-retry");
    if (again) again.onclick = showBenchBoard;
    return;
  }
  // SORTED BY THE BENCHMARK'S OWN METRIC — it says which one it is measured in
  // (`scenario.metric`), and a second ruler may answer differently. Unmeasured
  // weapons sort last whatever the metric: a zero is not a low score, it is no
  // score, and putting it among the low ones would read as one. A RANK IS
  // COUNTED INSIDE THE LIST SHOWN, so a filtered board reads from #1.
  const familyKey = (w) => `${w.slot || ""}|${(w.riven_family || w.id || "").toLowerCase()}`;
  const dedupFamily = (rows) => {
    if (!benchByFamily) return rows;
    const picked = new Map();
    for (const entry of rows) {
      const k = familyKey(entry.w);
      if (!picked.has(k)) picked.set(k, entry);
    }
    return [...picked.values()];
  };
  const metric = metricLabel(metricOf((cur.scenario || {}).metric));
  const ranked = (weapons) => dedupFamily(benchEntries(cur, weapons.filter((w) =>
    slotFilterMatch(benchSlotFilter, w) && nameMatches(benchQuery, w.name, w.name_en)))
    .sort((a, b) => (b.row ? b.row.score : -1) - (a.row ? a.row.score : -1)));
  const head = (rows) => `<div class="bench-meta">${escHtml(
      tr(benchByFamily ? "{n} of {t} families measured · ranked by {m}" : "{n} of {t} weapons measured · ranked by {m}")
        .replace("{n}", rows.filter((r) => r.row).length).replace("{t}", rows.length).replace("{m}", metric))}${
      benchPendingNote(cur)}</div><p class="bench-note">${escHtml(measuredNote())}</p>`;
  const lists = [];
  const list = (rows) => {
    lists.push(rows);
    return rows.length ? `<div class="bench-rows" data-blist="${lists.length - 1}"></div><div class="bmore" data-bmore="${lists.length - 1}"></div>`
      : `<div class="sim-empty">${escHtml(tr("No weapon matches these filters."))}</div>`;
  };
  const pool = benchPool();
  // A RANK HOLDS UNDER THIS RULER'S FIGHT AND NO OTHER, said above the lists:
  // inside the collapsed rules, a reader comparing rows never sees it.
  const scope = `<p class="bench-note">${escHtml(tr("This ranking shows results in this benchmark's scenario, a starting point for a build. Adjust it to how you actually play."))}</p>`;
  if (benchSlot === "exalted") {
    // TWO LISTS, NEVER ONE — see `benchSlot`.
    const ability = ranked(pool.filter((w) => w.exalted)), weapon = ranked(pool.filter((w) => !w.exalted));
    box.innerHTML = scope + ([[ability, "Scales with ability strength — ranked on its own"], [weapon, "Does not scale with ability strength"]]
      .filter(([rows]) => rows.length).map(([rows, label]) =>
        `<h3 class="wgroup-h">${escHtml(tr(label))}</h3>${head(rows)}${list(rows)}`).join("")
      || `<div class="sim-empty">${escHtml(tr("No weapon matches these filters."))}</div>`);
  } else {
    const rows = ranked(pool);
    box.innerHTML = scope + head(rows) + (benchSlot === "all" && (META.weapons || []).some((w) => w.exalted)
      ? `<p class="bench-note">${escHtml(tr("Exalted weapons that scale with ability strength are ranked on their own, under Exalted Weapon."))}</p>` : "")
      + list(rows);
  }
  // ROWS ARRIVE AS THE READER SCROLLS: a batch now, the next when the end of
  // a list comes into view, until every row is on the page.
  if (benchScroll) benchScroll.disconnect();
  const more = (mark) => {
    const k = Number(mark.dataset.bmore), rows = lists[k];
    const into = box.querySelector(`[data-blist="${k}"]`);
    const at = into.children.length;
    into.insertAdjacentHTML("beforeend", rows.slice(at, at + BENCH_BATCH).map((e, j) => benchRowHtml(cur, e, at + j)).join(""));
    if (into.children.length >= rows.length) { if (benchScroll) benchScroll.unobserve(mark); mark.remove(); }
    else mark.textContent = trF("{n} of {t} shown · scroll for more", { n: into.children.length, t: rows.length });
  };
  benchScroll = typeof IntersectionObserver === "function"
    ? new IntersectionObserver((seen) => seen.forEach((e) => e.isIntersecting && more(e.target)), { rootMargin: "800px" })
    : null;
  box.querySelectorAll("[data-bmore]").forEach((mark) => {
    more(mark);
    // NO OBSERVER, NO PAGING: draw the rest at once rather than strand it.
    if (mark.isConnected) { if (benchScroll) benchScroll.observe(mark); else while (mark.isConnected) more(mark); }
  });
}
const BENCH_BATCH = 60;

/// A RULER OR SCENE PICKED: drawn at once, and again when its leaders land.
function benchShowPicked() {
  benchWriteUrl();
  const ask = benchIndexOf(benchCurrent()).load();
  renderBenchBoard();
  ask.then(() => { if ($("bench-board") && !$("bench-page").hidden) renderBenchBoard(); });
}
let benchScroll = null;

/// One overview entry per weapon; its link retains the winning build's full identity.
const benchRowHtml = (cur, { w, mode, row }, i) => `
      <div class="brow-group"><a class="brow${row ? "" : " none"}" href="${weaponPath(w.id)}${row ? "/builder" : ""}${
        // The winner's ruler, mode and riven group reproduce the displayed score.
        `?bench=${encodeURIComponent(cur.id)}&mode=${encodeURIComponent(mode)}${
          row ? `&riven=${rowHasRiven(row) ? 1 : 0}` : "&view=library"}`}">
        <span class="brank">${row ? `#${i + 1}` : "—"}</span>
        ${imgTag(IMG(w.image), "bimg")}
        <span class="bname">${escHtml(weaponEntryName(w))}${
          // THE BOARD IS WHERE WEAPONS ARE COMPARED, so it is the one place a
          // weapon with unmodelled parts must not look like one without them.
          // The mark is the banner's own ◈ and carries the same sentences.
          (w.unmodeled || []).length
            ? ` <span class="bgap" title="${escHtml(
                tr("this weapon has unmodelled mechanics — see the limits below")
                + ": " + gapsOf(w).map(trGap).join(" · "))}">◈</span>`
            : ""}</span>
        <span class="bscore">${row
          ? escHtml(row.shown != null ? String(row.shown) : row.score.toFixed(4))
            + (headlessMeasuredRecord(pageSay(), row, false) ? `<small class="bwhen" title="${escHtml(measuredNote())}">${headlessMeasuredRecord(pageSay(), row, false)}</small>` : "")
          : `<span class="bnone">${escHtml(tr("not measured"))}</span>`}</span>
      </a><div class="brow-credits">${computationBadge(w.id, row)}</div></div>`;
