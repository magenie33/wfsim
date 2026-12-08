// ---- Rivens ------------------------------------------------------------
// A constructor bounded by the formula: every legal roll is available,
// including values inside the band rather than only its endpoints.
//
// The arithmetic is NOT duplicated: every change asks `/api/riven`, so a
// slider can never drift from what the sim would build, and a typed value
// comes back as the roll it implies. Under wasm that call is local.
let riven = null;      // the riven being edited
let rivenResolved = null;
const RIVENS = "rivens";   // its preset domain, per weapon like the builds

// The stat pool this weapon's rivens draw from. NOT its mod class: a bow's
// mods are `bow` and its rivens are `rifle`, so the server derives which pool
// applies and says so.
// Weapon metadata carries the engine's family exclusions and unresolved lines.
const rivenPoolAll = () => {
  const w = weaponInfo($("weapon").value);
  return (META.riven_stats || {})[w.riven_class || w.mod_class] || [];
};
const rivenPool = () => {
  const out = (weaponInfo($("weapon").value).riven_excludes) || [];
  const all = rivenPoolAll();
  return out.length ? all.filter((s) => !out.includes(s.id)) : all;
};
const rivenRules = () => META.riven_rules || { roll_min: 0.9, roll_max: 1.1, max_rank: 8 };
// Lookup goes through the UNFILTERED pool: a riven saved before its weapon
// learned it could not roll that stat still has to render and still resolves
// server-side (`resolved_slots` finds by id in the whole class pool). Only
// what the picker OFFERS narrows.
const rivenStat = (id) => rivenPoolAll().find((s) => s.id === id);
// The stat's NAME, without the placeholder or the unit: the row already
// shows the value, so repeating "X%" in the picker is noise.
//
// A riven line is OUR sentence built from DE's template, so it localizes the
// way every other engine-generated effect line does — through the locale's
// effect_phrases, which are the official client's words (data/i18n). There is
// nothing riven-specific to translate: "+150% Critical Chance" reads the same
// on a riven as on Point Strike.
// The unit sits between the hole and the name — `%` on most, `s` on Combo
// Duration — and is not part of what the stat is called.
// `rivenStatNameEn` is the headless part's (87-headless.js), which a surface
// with no page names stats with too.
const rivenStatName = (s) => tf(rivenStatNameEn(s));
// What a spliced stat is (see notes: spliced_riven_stat).
const RIVEN_SPLICED_NOTE = "A Riven Splicer's stat, made out of two rolled ones: always a bonus, at most one a card";

// The shape, in the notation everyone already uses: 2, 3, 2+1, 3+1 — the
// count of bonuses, and a +1 for the malus. It leads because it is the
// ONLY thing that decides the multipliers; a 2 and a 2+1 pay their bonuses
// differently before a single stat is chosen.
// The four are `HEADLESS_RIVEN_SHAPES` (87-headless.js), best first.
// A new card starts at 3+1 — the shape a riven worth
// making is in. Stated by ID, not by position, so the display order above
// stays a display decision and never doubles as the default.
const RIVEN_SHAPE_DEFAULT = "3+1";

// An EMPTY card: a draft per shape (`headlessBlankDraft`), nothing pre-picked.
function blankRiven() {
  const drafts = {};
  HEADLESS_RIVEN_SHAPES.forEach((s) => { drafts[s.id] = headlessBlankDraft(s.bonuses, s.malus); });
  return {
    shape: RIVEN_SHAPE_DEFAULT,
    drafts,
    bonuses: drafts[RIVEN_SHAPE_DEFAULT].bonuses,
    malus: drafts[RIVEN_SHAPE_DEFAULT].malus,
    rank: rivenRules().max_rank,
    polarity: "madurai",
  };
}

/// Bring a riven up to the four-draft shape (`headlessWithDrafts`).
const withDrafts = (r) => headlessWithDrafts(META, r);

/// Every slot filled? An unfinished card is not an ILLEGAL riven — it is one
/// that has not been described yet, and it must not be reported as an error.
const rivenComplete = () =>
  riven && riven.bonuses.every((s) => s.id) && (!riven.malus || riven.malus.id);

/// THE SAME CARD ON EVERY OTHER WEAPON IT FITS — a Prime and its base, a
/// Kitgun's other slot.
const rivenKin = (w) => ((META && META.weapons) || []).filter((x) =>
  w && x.riven_family && x.riven_family === w.riven_family && x.id !== w.id
  // …AND THE SAME CARD, which a family whose members took two kinds of riven
  // would not share.
  && (x.riven_class || x.mod_class) === (w.riven_class || w.mod_class));
/// A kin weapon's name, with its slot where the roster has two of that name
/// (a Kitgun's two entries are both the chamber).
const kinName = (x) => weaponEntryName(x);

let pendingRivenValue;
async function resolveRiven(pending) {
  if (!riven) return;
  // AN ANSWER FOR A CARD NO LONGER OPEN IS DROPPED: the list, or another card,
  // may be opened while the engine works, and drawing it read a closed card.
  const mine = riven;
  let resolved;
  try {
    // `pending` carries a typed VALUE for one slot; the server turns it into
    // the roll it implies, clamped, so the formula stays in one place.
    const body = { weapon: $("weapon").value, ...riven };
    if (pending) {
      const clone = JSON.parse(JSON.stringify(body));
      if (pending.slot === "malus") clone.malus.value = pending.value;
      else clone.bonuses[Number(pending.slot)].value = pending.value;
      resolved = await api("/api/riven", clone);
      if (riven !== mine) return;
      rivenResolved = resolved;
      // Adopt the roll the value implied, so slider and box agree.
      (rivenResolved.stats || []).forEach((s) => {
        const at = s.slot === "malus" ? riven.malus : riven.bonuses[Number(s.slot)];
        if (at) at.roll = s.roll;
      });
      saveRivenSoon();
    } else {
      resolved = await api("/api/riven", body);
      if (riven !== mine) return;
      rivenResolved = resolved;
    }
  } catch (e) {
    if (riven !== mine) return;
    rivenResolved = { ok: false, illegal: [String(e)], stats: [] };
  }
  renderRivenCard();
}

// The collection, guaranteed non-empty and with a live active name. There is
// ALWAYS one riven, exactly as the builder always has "build 1": a bar whose
// only option is "+ new" makes the visitor do a step the page could have done, and the first one is the empty card they were going to
// fill in anyway.
// Rivens are an OPTIONAL collection: zero is a legal, and the ordinary,
// number to own. Nothing is auto-created — a blank card
// standing in for "no riven" is a claim the visitor never made, and it put a
// phantom legendary in every weapon's mod pool. Custom enemies will be the
// same shape when they arrive.
// The stored list. It does NOT open anything: closing the last file is a
// state, and re-opening one behind the user's back would make "← all rivens" a
// button that does nothing.
//
// AND IT NO LONGER DELETES THE POINTER ON A MISS. It did, which made every
// reason the card was momentarily not in this list — a render that lands
// before the weapon switch completes, a family whose scope has moved — a
// silent forget of which card was open. A pointer at nothing opens nothing,
// which is the whole behaviour that was wanted; throwing it away as well is
// the part that could only lose something.
function ensureRivenList() {
  return loadPresetList(RIVENS);
}

/// OPEN A SAVED RIVEN for editing, or "" for the list. Its card is re-read from
/// storage by the render.
function openRiven(id) {
  flushPresetSaves();
  activeRiven = id;
  if (id) localStorage.setItem(presetActiveKey(RIVENS), id);
  else localStorage.removeItem(presetActiveKey(RIVENS));
  riven = null;
  renderRivens();
}

function rivenEditButton(id) {
  if (!isRivenId(id) || isReadOnlyRivenId(id)) return "";
  return `<button type="button" class="ghost-btn small" data-edit-riven="${escHtml(id.slice(RIVEN_PREFIX.length))}" onclick="event.stopPropagation(); openRivenEditor(this)">${escHtml(tr("Edit"))}</button>`;
}

function openRivenEditor(button) {
  const id = button.dataset.editRiven;
  const weapon = presetWeapon();
  const card = loadPresetList(RIVENS, weapon).find(p => p.id === id);
  if (!card || ocrReview || ocrNote?.state === "reading" || $("riven-quick-edit")) return;
  closePopovers();
  openRiven(id);
  const dialog = document.createElement("dialog");
  dialog.id = "riven-quick-edit";
  dialog.setAttribute("aria-labelledby", "riven-quick-title");
  dialog.innerHTML = `<div class="jump-head"><label id="riven-quick-title">${escHtml(tr("Riven"))} <input class="cu-name" maxlength="24" value="${escHtml(card.name)}" aria-label="${escHtml(tr("Name"))}"></label><button class="ghost-btn small">${escHtml(tr("Done"))}</button></div>`;
  const editor = $("riven-editor"), picker = $("riven-popover");
  const marker = document.createComment("riven picker");
  picker.before(marker);
  dialog.append(editor, picker);
  document.body.append(dialog);
  const name = dialog.querySelector(".cu-name");
  name.onchange = () => {
    const cards = loadPresetList(RIVENS, weapon);
    const current = cards.find(p => p.id === id);
    if (!current) return;
    name.value = name.value.trim() || current.name;
    if (current.name === name.value) return;
    storePresetList(RIVENS, cards.map(p => p.id === id ? { ...p, name: name.value } : p), weapon);
    renderRivenTools();
    renderRivenAll();
    refreshRivenNames();
  };
  dialog.querySelector("button").onclick = async () => {
    await pendingRivenValue;
    if (dialog.open) dialog.close();
  };
  dialog.oncancel = event => {
    event.preventDefault();
    if (!picker.hidden) closePopovers();
    else dialog.querySelector("button").click();
  };
  dialog.onclose = () => {
    name.onchange();
    flushPresetSaves();
    closePopovers();
    marker.replaceWith(picker);
    $("riven-ocr").after(editor);
    dialog.remove();
    refreshPanel();
    if (modSuffix() === "optimizer") renderOpt();
    rivenAnalysisDialog?.refreshCards();
    if (button.isConnected) button.focus({ preventScroll: true });
  };
  dialog.showModal();
}

/// "+ new riven": a blank card — or `card`, one read off a screenshot — saved
/// and opened. Returns its id.
function newRiven(card) {
  if (weaponInfo($("weapon").value)?.no_riven) return;
  const ps = loadPresetList(RIVENS);
  const name = freeName(ps, (n) => autoPresetName("riven", n));
  const id = newRivenId(loadPresetWhole(RIVENS));
  riven = { ...withDrafts(card && card.bonuses ? card : blankRiven()), __weapon: $("weapon").value };
  ps.push({ id, name, savedAt: Date.now(), state: snapshotRiven() });
  storePresetList(RIVENS, ps);
  openRiven(id);
  // THE LIST SHOWS NUMBERS, and they are the engine's — so a card that has
  // just appeared has to ask for them.
  refreshRivenNames();
  return id;
}

/// ✕ on a riven — and Cancel on one read off a screenshot: the card goes, and
/// every saved build in its family lets it go.
function deleteRiven(id) {
  deleteRivens(new Set([id]));
}

function deleteRivens(ids) {
  flushPresetSaves();
  const open = activeRivenId();
  storePresetList(RIVENS, loadPresetList(RIVENS).filter(x => !ids.has(x.id)));
  // `pruneDanglingRivens` below clears the LIVE build; these are the ones
  // nobody has open, which would otherwise come back holding an id nothing resolves.
  const kin = rivenKinWeapons();
  for (const id of ids) repointRivenInBuilds(kin, id, null);
  // Back to the LIST, not to another riven: deleting the thing you had open
  // is not a request to open a different one.
  openRiven(ids.has(open) ? "" : open);
  pruneDanglingRivens();
}

/// ⧉ on the open riven: a copy, saved and opened. Returns its id. The copy is
/// worth what the original is, so its printed values are seeded from it — a
/// copy of an identical spec cannot answer differently.
function copyRiven() {
  const open = activeRivenId();
  const ps = loadPresetList(RIVENS);
  const from = ps.find((x) => x.id === open) || {};
  const name = freeName(ps, (n) => (from.name || "riven") + " copy" + (n > 1 ? " " + n : ""));
  const id = newRivenId(loadPresetWhole(RIVENS));
  ps.push({ id, name, savedAt: Date.now(), state: snapshotRiven() });
  if (rivenNames[open]) rivenNames = { ...rivenNames, [id]: rivenNames[open] };
  storePresetList(RIVENS, ps);
  openRiven(id);
  refreshRivenNames();
  return id;
}

function renderRivens() {
  if (!META || !$("riven-block")) return;
  const block = $("riven-block"), noRiven = !!weaponInfo($("weapon").value)?.no_riven;
  block.classList.toggle("no-riven", noRiven);
  let note = block.querySelector(".no-riven-note");
  if (!note) {
    note = document.createElement("p");
    note.className = "no-riven-note";
    block.appendChild(note);
  }
  note.hidden = !noRiven;
  if (noRiven) {
    note.textContent = tr("This weapon takes no riven.");
    return;
  }
  wireRivenOcr();
  wireTypedRivens();
  renderRivenAppraisalControls();
  renderRivenOcr();
  const w = weaponInfo($("weapon").value);
  const ps = ensureRivenList();
  const open = ps.find((p) => p.id === activeRivenId());
  // The weapon, and nothing else.
  //
  // …AND WHOSE RIVEN IT IS, once a family has more than one member on the
  // roster. A card is the FAMILY's, so a riven the player
  // built on the Burston is in the Burston Prime's list — and silent sharing
  // reads as a bug the first time a riven you never made here turns up. It
  // names the other variants rather than counting them, because "also fits 1
  // other" is the one thing a reader cannot act on.
  const kin = rivenKin(w);
  // THE FAMILY IS NAMED IN THE READER'S LANGUAGE, by borrowing the localized
  // name of its BASE member rather than printing the family string. That
  // string is DE's module `Family` field and is always English, so a Chinese
  // page said "一张 Burston 紫卡" beside 伯斯顿 Prime — and inventing a
  // Chinese name for it would be a TRANSLATION of an id. The base member's
  // name is DE's own transcription and already in `names.yaml`.
  const base = [w, ...kin].find((x) => x.id === (w.riven_family || "").toLowerCase()
    .replace(/[^a-z0-9]+/g, "_"));
  $("riven-sub").textContent =
    w.name
    + (kin.length
      ? ` · ${tr("a {family} riven — it fits {others} too")
          .replace("{family}", (base && base.name) || w.riven_family)
          .replace("{others}", kin.map(kinName).join(", "))}`
      : "");
  renderRivenTools();
  if (!open) {
    // LIST MODE — nothing is being edited, so nothing pretends to be. The
    // editor's boxes are emptied rather than hidden: an empty container in
    // the flow keeps the page from jumping when a file is opened.
    riven = null;
    ["riven-shape", "riven-stats", "riven-foot", "riven-card"].forEach((id) => {
      if ($(id)) $(id).innerHTML = "";
    });
    renderRivenAll();
    return;
  }
  // EDIT MODE — the open file, re-read when the weapon changed under it.
  if (!riven || riven.__weapon !== w.id) {
    riven = { ...withDrafts(open.state || blankRiven()), __weapon: w.id };
  }
  renderRivenShape();
  renderRivenStats();
  renderRivenFoot();
  renderRivenAll();
  resolveRiven();
}

// "3 Bonus, 1 Malus" — the shape said in words, in whichever language.
const shapeWords = (s) =>
  `${s.bonuses} ${tr("Bonus")}${s.malus ? `, 1 ${tr("Malus")}` : ""}`;

function renderRivenShape() {
  const now = riven.shape || `${riven.bonuses.length}${riven.malus ? "+1" : ""}`;
  const shapeNow = HEADLESS_RIVEN_SHAPES.find((x) => x.id === now)
    || HEADLESS_RIVEN_SHAPES.find((x) => x.id === RIVEN_SHAPE_DEFAULT);
  $("riven-shape").innerHTML =
    `<span class="rv-lbl">${escHtml(tr("Shape"))}</span><span class="oseg">` +
    HEADLESS_RIVEN_SHAPES.map((s) =>
      `<span class="seg ${s.id === now ? "on" : ""}" data-rv="${s.id}"
             title="${escHtml(shapeWords(s))}">${s.id}</span>`).join("") +
    `</span><span class="rv-lbl dim">${escHtml(shapeWords(shapeNow))}</span>`;
  $("riven-shape").querySelectorAll("[data-rv]").forEach((el) => el.onclick = () => {
    const want = el.dataset.rv;
    if (want === riven.shape) return;
    // Park the current shape's stats in its own draft, then adopt the target
    // shape's. Nothing is discarded, so clicking back and forth is free.
    riven.drafts[riven.shape] = { bonuses: riven.bonuses, malus: riven.malus };
    riven.shape = want;
    const s = HEADLESS_RIVEN_SHAPES.find((x) => x.id === want);
    const d = riven.drafts[want] || headlessBlankDraft(s.bonuses, s.malus);
    riven.drafts[want] = d;
    riven.bonuses = d.bonuses;
    riven.malus = d.malus;
    markRivenDirty();
    renderRivens();
  });
}

// One row per rolled stat: the stat, where in its 0.9-1.1 band it landed, and
// what that comes to. The slider's ENDS are the band and the number box is
// clamped to the same, so an illegal roll is not something a control can
// express — "any legal riven and only legal ones" holds by construction.
function renderRivenStats() {
  const rules = rivenRules();
  const row = (slot, s, isMalus) => {
    const def = rivenStat(s.id);
    return `<div class="rv-row ${isMalus ? "malus" : ""}">
      <span class="rv-tag">${escHtml(tr(isMalus ? "Malus" : "Bonus"))}${def && def.spliced
        ? `<span class="rv-spl" title="${escHtml(tr(RIVEN_SPLICED_NOTE))}">${escHtml(tr("spliced"))}</span>` : ""}</span>
      <button class="rv-pick" data-slot="${slot}">${def ? escHtml(rivenStatName(def)) : escHtml(tr("choose a stat"))}</button>
      <input class="rv-roll" type="range" data-slot="${slot}"
             min="${rules.roll_min}" max="${rules.roll_max}" step="0.001" value="${s.roll}">
      <input class="rv-num" type="number" data-slot="${slot}" step="0.1" placeholder="—">
      <span class="rv-pct" data-slot="${slot}" title="${escHtml(tr("where this roll landed in its 0.9-1.1 band"))}"></span>
      <span class="rv-mult" data-slot="${slot}" title="${escHtml(tr("the roll itself — the random multiplier this stat drew, 0.900 to 1.100"))}"></span>
      <span class="rv-unit" data-slot="${slot}"></span>
    </div>`;
  };
  const box = $("riven-stats");
  if (!box) return;
  const displayed = riven.bonuses.map((s, i) => ({ slot: String(i), stat: s }))
    .concat(riven.malus ? [{ slot: "malus", stat: riven.malus }] : []);
  box.innerHTML = displayed.map((s) => row(s.slot, s.stat, s.slot === "malus")).join("");

  const at = (slot) => (slot === "malus" ? riven.malus : riven.bonuses[Number(slot)]);
  box.querySelectorAll(".rv-pick").forEach((el) =>
    el.onclick = () => openRivenPicker(el, el.dataset.slot));
  box.querySelectorAll(".rv-roll").forEach((el) => el.oninput = () => {
    at(el.dataset.slot).roll = Number(el.value);
    markRivenDirty();
    resolveRiven();
  });
  // The number box takes the VALUE, not the roll — the number printed on a
  // riven you own. Out of range snaps to the nearest legal end rather than
  // being refused, so typing is never a dead end.
  box.querySelectorAll(".rv-num").forEach((el) => el.onchange = () => {
    if (!at(el.dataset.slot).id || el.value === "") { renderRivenCard(); return; }
    markRivenDirty();
    pendingRivenValue = resolveRiven({ slot: el.dataset.slot, value: Number(el.value) });
  });
}

// The same searchable popover the mod and arcane pickers use — a riven stat
// is picked the way everything else on this page is picked.
function openRivenPicker(anchor, slot) {
  closePopovers();
  // ITS OWN popover. Borrowing the mod picker's nodes dragged the mod
  // picker's sort header in with them, and using it rendered the mod list
  // into this menu. Separate elements is the only
  // isolation that cannot leak.
  const pop = $("riven-popover");
  const search = $("riven-search");
  const menu = $("riven-menu");
  const at = slot === "malus" ? riven.malus : riven.bonuses[Number(slot)];
  const lines = riven.bonuses.concat(riven.malus ? [riven.malus] : []);
  const pool = rivenPool();
  const fits = (stat, line) => line === riven.malus ? stat.malus : stat.bonus !== false;
  const offers = stat => {
    if (!fits(stat, at)) return false;
    const other = lines.find(line => line !== at && line.id === stat.id);
    if (other && at.id) return pool.some(old => old.id === at.id && fits(old, other));
    if (other) return true;
    return !stat.spliced || !lines.some(line => line !== at && rivenStat(line.id)?.spliced);
  };
  const swapHint = id => {
    const index = lines.findIndex(line => line !== at && line.id === id);
    if (index < 0) return "";
    const text = lines[index] === riven.malus ? tr("Swap with Malus")
      : tr("Swap with Bonus {n}").replace("{n}", index + 1);
    return `<div>${escHtml(text)}</div>`;
  };
  const unconfirmed = weaponInfo($("weapon").value).riven_unconfirmed || [];
  const typed = (ALT_NAMES || []).concat(I18N ? [I18N] : [])
    .flatMap((l) => Object.entries(l.riven_words || {}).map(([w, ids]) => [rivenQueryFold(w), ids]));
  const draw = (q) => {
    const f = (q || "").trim().toLowerCase();
    const ff = rivenQueryFold(f);
    menu.innerHTML = pool
      .filter(offers)
      // Both languages match, exactly as the mod picker does, and every word a
      // player types for the stat (`riven_words`): 病毒伤害 finds Viral.
      .filter((x) => !f || `${rivenStatNameEn(x)} ${rivenStatName(x)}`.toLowerCase().includes(f)
        || (ff && typed.some(([w, ids]) => ids.includes(x.id) && w.includes(ff))))
      .map((x) => `<div class="opt ${x.id === at.id ? "search" : ""}" data-rvid="${x.id}">
        <div class="info"><div class="mn">${escHtml(rivenStatName(x))}</div>
        <div class="me">${swapHint(x.id)}${x.spliced ? `<div>${escHtml(tr("spliced — at most one a card"))}</div>` : ""}${x.modeled ? "" : `<div>${escHtml(tr("not modeled — it rolls and it names the riven, but it adds no damage"))}</div>`}${
          unconfirmed.includes(x.id) ? `<div>${escHtml(tr("unconfirmed — no card of this riven family says whether it rolls"))}</div>` : ""}</div></div>
      </div>`).join("") || `<div class="opt dis">${escHtml(tr("no matching stat"))}</div>`;
    menu.querySelectorAll("[data-rvid]").forEach((el) => el.onclick = async () => {
      const card = riven;
      if (pendingRivenValue) await pendingRivenValue;
      if (riven !== card || !(riven.bonuses.includes(at) || riven.malus === at)) return;
      const other = lines.find(line => line !== at && line.id === el.dataset.rvid);
      if (other) {
        const from = lines.indexOf(other), to = lines.indexOf(at);
        [lines[to], lines[from]] = [lines[from], lines[to]];
        riven.bonuses = lines.slice(0, riven.bonuses.length);
        if (riven.malus) riven.malus = lines.at(-1);
        riven.drafts[riven.shape] = { bonuses: riven.bonuses, malus: riven.malus };
      } else if (at.id !== el.dataset.rvid) {
        at.id = el.dataset.rvid;
        delete at.numeric_tag;
      }
      closePopovers();
      markRivenDirty();
      renderRivens();
    });
  };
  const r = anchor.getBoundingClientRect();
  pop.style.left = `${Math.max(8, Math.min(window.innerWidth - 340, r.left))}px`;
  pop.style.top = `${r.bottom + (pop.closest("dialog") ? 0 : window.scrollY) + 4}px`;
  pop.hidden = false;
  search.value = "";
  search.oninput = () => draw(search.value);
  draw("");
  search.focus();
}

function renderRivenFoot() {
  const rules = rivenRules();
  const pols = rules.polarities || ["madurai", "vazarin", "naramon"];
  // Polarity is a SYMBOL everywhere on this page; a name here would be the
  // one place it is spelled out.
  const cap = (s) => s.charAt(0).toUpperCase() + s.slice(1);
  $("riven-foot").innerHTML =
    `<label class="rv-lbl">${escHtml(tr("Rank"))} <input id="rv-rank" type="range" min="0" max="${rules.max_rank}" step="1" value="${riven.rank}">` +
    `<b id="rv-rank-n">${riven.rank}</b></label>` +
    `<span class="rv-lbl">${escHtml(tr("Polarity"))}</span><span class="oseg">` +
    pols.map((x) => `<span class="seg pol ${riven.polarity === x ? "on" : ""}" data-pol="${x}" title="${cap(x)}">${imgTag(POL(cap(x)), "pol")}</span>`).join("") +
    `</span>` +
    `<button class="ghost-btn small" id="rv-max">${escHtml(tr("roll everything maximal"))}</button>`;
  $("rv-rank").oninput = () => {
    riven.rank = Number($("rv-rank").value);
    $("rv-rank-n").textContent = riven.rank;
    markRivenDirty();
    resolveRiven();
  };
  $("riven-foot").querySelectorAll("[data-pol]").forEach((el) => el.onclick = () => {
    riven.polarity = el.dataset.pol; markRivenDirty(); renderRivenFoot(); resolveRiven();
  });
  // The ceiling, in one click: every bonus at the top of its band and the
  // malus at the bottom, which is the least harmful it can be.
  $("rv-max").onclick = () => {
    riven.bonuses.forEach((s) => { s.roll = rules.roll_max; });
    if (riven.malus) riven.malus.roll = rules.roll_min;
    markRivenDirty();
    renderRivens();
  };
}

// Every riven saved for this weapon, with what it actually rolls — the
// collection bar shows names, this shows the numbers you choose between. The values are the engine's, from the same refresh the
// mod lists use, so nothing here is a second opinion.
function renderRivenAll() {
  const box = $("riven-all");
  if (!box) return;
  const ps = loadPresetList(RIVENS);
  const active = activeRivenId();
  const cap = (s) => String(s || "").replace(/^./, (c) => c.toUpperCase());
  const weapon = (META.weapons || []).find((x) => x.id === $("weapon").value);
  // A stat may be saved as a bare id or as `{ id, roll }`; the auction search reads ids.
  const asStat = (x) => (typeof x === "string" ? { id: x } : x);
  box.innerHTML = ps.length
    ? ps.map((p) => {
        const st = p.state || {};
        const meta = rivenNames[p.id] || {};
        // THE SAME AUCTION SEARCH the equipped card carries, per saved riven.
        const wm = marketLink(rivenMarketUrl({
          bonuses: (st.bonuses || st.positives || []).map(asStat),
          malus: asStat(st.malus || st.curse || null),
        }, weapon), tr("find rivens with these stats on warframe.market"));
        const lines = meta.lines || [];
        const shape = st.shape || `${(st.bonuses || st.positives || []).length}${st.malus || st.curse ? "+1" : ""}`;
        const nBonus = (st.bonuses || st.positives || []).length;
        return `<div class="rv-all ${p.id === active ? "sel" : ""}" data-open="${escHtml(p.id)}">
          <div class="rv-all-h">
            <input type="checkbox" data-appraise-riven="${escHtml(p.id)}" aria-label="${escHtml(tr("Select riven"))}"${appraisalSelection.has(p.id) ? " checked" : ""}>${cloudMark(RIVENS, p)}${imgTag(POL(cap(st.polarity || "madurai")), "pol")}
            <b>${escHtml(p.name)}</b>
            ${meta.name ? `<span class="rv-official">${escHtml(meta.name)}</span>` : ""}${wm}${rivenEditButton(RIVEN_PREFIX + p.id)}${rivenAnalysisLink(RIVEN_PREFIX + p.id)}
            <span class="rv-meta">${shape} · ${escHtml(tr("Rank"))} ${st.rank ?? 8} · ${2 + 2 * (st.rank ?? 8)} ${escHtml(tr("capacity"))}</span>
          </div>
          <div class="rv-all-s">${
            lines.length
              ? lines.map((x, i) => `<span class="rv-chip ${i >= nBonus ? "neg" : ""}">${escHtml(tf(x))}</span>`).join("")
              : `<span class="sim-empty">${escHtml(tr("nothing rolled yet"))}</span>`
          }</div>
        </div>`;
      }).join("")
    : `<div class="sim-empty">${escHtml(tr("no rivens for this weapon yet"))}</div>`;
  box.querySelectorAll("[data-appraise-riven]").forEach((input) => {
    input.onclick = (event) => event.stopPropagation();
    input.onchange = () => {
      if (input.checked) appraisalSelection.add(input.dataset.appraiseRiven); else appraisalSelection.delete(input.dataset.appraiseRiven);
      renderRivenAppraisalControls();
    };
  });
  filterRivenRows();
  // THE CLOUD SWITCHES SYNC, the same as on the bar's chip, and opens nothing.
  box.querySelectorAll(".pcloud[data-cloud]").forEach((b) => b.addEventListener("click", (e) => {
    e.stopPropagation();
    if (setCloudSync(presetListKey(RIVENS), b.dataset.cloud, !b.classList.contains("on"))) renderRivens();
  }));
  // Clicking one opens it, the same as clicking its chip in the bar.
  // Clicking a card OPENS it — the list is the folder, this is the file.
  box.querySelectorAll("[data-open]").forEach((el) => el.onclick = (e) => {
    if (e.target.closest("a,button")) return;
    const p = loadPresetList(RIVENS).find((x) => x.id === el.dataset.open);
    if (!p) return;
    openRiven(p.id);
  });
}

function renderRivenCard() {
  const r = rivenResolved;
  const box = $("riven-stats");
  if (!box) return;
  // Blank every row first, so a slot that lost its stat does not keep an old
  // number sitting next to it.
  box.querySelectorAll(".rv-num").forEach((el) => { el.value = ""; el.disabled = true; });
  box.querySelectorAll(".rv-unit").forEach((el) => { el.textContent = ""; el.className = "rv-unit"; });
  box.querySelectorAll(".rv-pct").forEach((el) => { el.textContent = ""; el.className = "rv-pct"; });
  box.querySelectorAll(".rv-mult").forEach((el) => { el.textContent = ""; el.className = "rv-mult"; });
  (r && r.stats || []).forEach((s) => {
    const num = box.querySelector(`.rv-num[data-slot="${s.slot}"]`);
    const unit = box.querySelector(`.rv-unit[data-slot="${s.slot}"]`);
    const pct = box.querySelector(`.rv-pct[data-slot="${s.slot}"]`);
    const mult = box.querySelector(`.rv-mult[data-slot="${s.slot}"]`);
    // The CARD's precision, which is all anyone can read off a riven they
    // own. The roll behind it stays exact — this is the reading, not the
    // number the sim uses.
    const d = s.decimals ?? 2;
    if (num) {
      num.disabled = false;
      num.value = s.shown.toFixed(d);
      num.step = (0.1 ** d).toFixed(d);
      // The ends of the legal band, so the browser guards the box too.
      num.min = Math.min(s.min, s.max).toFixed(d);
      num.max = Math.max(s.min, s.max).toFixed(d);
      // In the box's OWN units: a faction stat holds a multiplier, so its
      // band reads x0.68 … x0.74 and never looks like a percentage.
      const u = (n) => (s.unit === "x" ? `x${n}` : `${n}${s.unit || ""}`);
      num.title = `legal range ${u(num.min)} … ${u(num.max)}`;
    }
    if (pct) {
      // How good the ROLL is, with shape and base divided out —
      // so two stats on one card compare, and so do two cards.
      const q = Math.round(s.percentile ?? 50);
      // A bare number in ANGLE brackets. An ordinal suffix read as clutter, and parentheses were taken — DE's own stat text
      // already uses them ("(x2 for Bows)").
      pct.textContent = `<${q}>`;
      pct.className = `rv-pct${q >= 90 ? " top" : ""}${q <= 10 ? " low" : ""}`;
      pct.title = tr("where this roll landed in its 0.9-1.1 band");
    }
    // ...and the ROLL ITSELF, next to it. The percentile says how good the
    // draw was, which is the reading you want when comparing two cards; the
    // multiplier is the number the game actually drew, which is the one you
    // can check against a riven you own (suggested by a player, 2026-08-03).
    // Both, because neither substitutes for the other: <100> and 1.100 are
    // the same fact, <50> and 1.000 are not obviously so, and a MALUS reads
    // backwards — its best draw is the SMALLEST multiplier.
    if (mult) {
      mult.textContent = Number(s.roll).toFixed(3);
      mult.className = "rv-mult";
      mult.title = tr("the roll itself — the random multiplier this stat drew, 0.900 to 1.100");
    }
    if (unit) {
      unit.textContent = tf(s.text);
      // RED IS THE MALUS SLOT, never a minus: recoil's bonus prints -50% and its
      // malus +50%.
      unit.className = `rv-unit${s.slot === "malus" ? " neg" : ""}${s.modeled ? "" : " unmodeled"}`;
    }
    const roll = box.querySelector(`.rv-roll[data-slot="${s.slot}"]`);
    if (roll) roll.value = s.roll;
  });
  const bad = (r && r.illegal) || [];
  if (!rivenComplete()) {
    const n = riven.bonuses.filter((s) => !s.id).length + (riven.malus && !riven.malus.id ? 1 : 0);
    const msg = n === 1
      ? tr("one more stat to finish this riven")
      : tr("pick {n} more stats to finish this riven").replace("{n}", n);
    $("riven-card").innerHTML = `<div class="rv-meta">${escHtml(msg)}</div>`;
    return;
  }
  $("riven-card").innerHTML = bad.length
    ? `<div class="error"><b>${escHtml(tr("not a legal riven"))}</b><ul>${bad.map((x) => `<li>${escHtml(x)}</li>`).join("")}</ul></div>`
    : `<div class="rv-name">${escHtml(headlessRivenTitle(META, r))}</div>
       ${r.name_tie ? `<div class="rv-meta">${escHtml(tr("Equal rolls: the exact name needs the card’s numeric tags."))}</div>` : ""}
       <div class="rv-meta">${r.drain} ${escHtml(tr("capacity"))} · ${escHtml(tr(r.class))} ${escHtml(tr("riven"))}</div>`
      // LEGAL AND SAID SO: no card of the family settles these either way.
      + ((r.unconfirmed || []).length ? `<div class="rv-meta">${escHtml(tr("unconfirmed on this weapon: {stats}")
        .replace("{stats}", r.unconfirmed.map((id) => { const d = rivenStat(id); return d ? rivenStatName(d) : id; }).join(", ")))}</div>` : "");
}

// Rivens are a PRESET COLLECTION, on the same bar as builds and the
// optimizer's scopes: "+ new" is a new riven, ⧉ duplicates one to branch a
// roll, ✎ renames, ✕ deletes. Edits auto-save into the active riven, so
// there is no save button — the same contract as everywhere else.
const markRivenDirty = () => { if (typeof markPresetDirty === "function") markPresetDirty(); saveRivenSoon(); };

// A riven is CONSUMED by the builder (it is a mod in the pool), so deleting one
// can leave a slot pointing at an id that no longer exists — which nothing
// downstream says: the slot renders blank and the panel prices a build with a
// hole in it.
/// EVERY BUILD THAT NAMES THIS RIVEN, MOVED — or cleared when it is gone.
///
/// A riven's id IS its name (`riven:<name>`), so renaming and deleting are one
/// operation seen from a build. Touching the LIVE build only is too narrow — a
/// weapon's OTHER saved builds keep an id nothing resolves — and filing rivens
/// by FAMILY widens that across weapons.
///
/// THE SCOPE IS PASSED IN rather than derived here: rename and delete pass the
/// FAMILY's members, which is every weapon whose pool offers this card.
///
/// A SLOT IS RECOGNISED BY ITS `mod` and everything else by the exact string.
/// Clearing drops the RANK with it, which a blind string walk cannot do, while
/// anything storing the id some other way still gets swapped.
function repointRivenInBuilds(weapons, from, to) {
  const before = RIVEN_PREFIX + from;
  const after = to ? RIVEN_PREFIX + to : null;
  let moved = 0;
  const walk = (v) => {
    if (Array.isArray(v)) return v.map(walk);
    if (v && typeof v === "object") {
      if (v.mod === before) {
        moved++;
        return after ? { ...v, mod: after } : { ...v, mod: null, rank: null };
      }
      return Object.fromEntries(Object.entries(v).map(([k, x]) => [k, walk(x)]));
    }
    return v === before ? (moved++, after) : v;
  };
  const key = presetListKey("builder-builds");
  const raw = localStorage.getItem(key);
  // The cheap gate: most builds have never heard of this name, and parsing the
  // build list on every rename would be the expensive way to find out.
  if (!raw || raw.indexOf(before) < 0) return moved;
  let list;
  try { list = JSON.parse(raw); } catch (_) { return moved; }
  if (!Array.isArray(list)) return moved;
  const own = new Set(weapons);
  localStorage.setItem(key, JSON.stringify(list.map((p) => (p && own.has(p.scope) ? walk(p) : p))));
  return moved;
}

/// The weapons that could be pointing at one of THIS weapon's rivens — every
/// entry filed under the same riven scope, which is what makes the card theirs
/// too. Derived from `rivenScope`, so a family that gains a variant tomorrow is
/// covered by nobody.
const rivenKinWeapons = () => {
  const scope = rivenScope($("weapon").value);
  return ((META && META.weapons) || [])
    .filter((w) => rivenScope(w.id) === scope).map((w) => w.id);
};

function pruneDanglingRivens() {
  let hit = false;
  slots.forEach((s) => {
    if (isRivenId(s.mod) && !modById(s.mod)) {
      s.mod = null; s.rank = null; hit = true;
    }
  });
  if (hit) { renderMods(); refreshPanel(); markPresetDirty(); }
}

function saveRivenSoon() {
  if (presetApplying) return;
  const ps = loadPresetList(RIVENS), open = activeRivenId(), state = snapshotRiven();
  const i = ps.findIndex(p => p.id === open);
  if (i < 0 || sameState(state, ps[i].state)) return;
  ps[i] = { ...ps[i], state, savedAt: Date.now() };
  if (!storePresetList(RIVENS, ps)) return;
  track("builder.riven");
  deferSave("riven-tools", () => { renderRivenTools(); refreshRivenNames(); }, 250);
}
/// A RIVEN SLOT'S RANK STEPPER WRITES THE CARD, because a riven's rank lives on
/// its card: the engine prints and fights the spec's rank, and a rank kept on
/// the slot instead moved the drain while the lines and the fight stood still.
/// Every build seating this card follows, as every one does in game.
function setRivenRank(rid, rank) {
  if (readOnlyRiven(rid)) {
    const seat = slots.findIndex((s) => s.mod === rid);
    if (seat < 0) return;
    if (buildPreviewActive()) {
      const spec = { ...readOnlyRiven(rid).state, rank };
      slots[seat].mod = READONLY_RIVEN_PREFIX + encodeURIComponent(JSON.stringify([rivenScope(presetWeapon()), spec, readOnlyRiven(rid).name]));
      refreshRivenNames(); renderMods(); return;
    }
    if (officialBuildActive() && !startEdit) copyActivePreset(buildBarCfg());
    else whileApplying(() => restoreState(materialiseReferencedRivens(snapshotBuildDocument()), presetWeapon()));
    rid = slots[seat].mod;
  }
  const ps = loadPresetList(RIVENS);
  const p = ps.find((x) => RIVEN_PREFIX + x.id === rid);
  if (!p) return;
  p.state = { ...(p.state || {}), rank };
  storePresetList(RIVENS, ps);
  if (riven && activeRivenId() === p.id) {
    riven.rank = rank;
    if ($("rv-rank")) { $("rv-rank").value = rank; $("rv-rank-n").textContent = rank; }
    resolveRiven();
  }
  rivenModCache = { key: null, list: [] };
  renderMods();
  refreshPanel();
  refreshRivenNames();
}

// The saved shape keeps `bonuses`/`malus` at the top level — that is what
// the engine reads — and carries the other three drafts alongside so a
// reload does not flatten them back into one.
const snapshotRiven = () => ({
  bonuses: riven.bonuses, malus: riven.malus, rank: riven.rank, polarity: riven.polarity,
  shape: riven.shape, drafts: riven.drafts,
});
let activeRiven = null;
/// WHICH CARD IS OPEN, by id — two cards may share a name now, so a name could
/// not say which.
const activeRivenId = () => activeRiven || localStorage.getItem(presetActiveKey(RIVENS)) || "";

// A custom is a FILE, and the tools strip says which of two modes you are in:
// LIST, nothing open — a real state rather than an empty editor, since most
// weapons own no riven; and EDIT, one open, named, with "← back" closing it.
//
// Deliberately NOT the preset bar: a preset is a label you invented for a state
// your module is always in, while a riven is a thing with its own name,
// capacity and polarity that other modules consume.
