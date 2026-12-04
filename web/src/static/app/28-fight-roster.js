/// WHO ELSE IS FIRING — the fight's roster of seats beside the open build.
///
/// A FIGHT IS n AGAINST m. The enemy half has been a list since the formation
/// existed (`sim.formation`, edited on the arena); this is the other half, and
/// it is drawn the same way for the same reason: a squadmate, a companion and
/// a summon are one thing to the engine — something with a build that acts on
/// its own clock — so the page offers ONE list rather than a control per kind.
///
/// A SEAT IS A LINK, NEVER A COPY. `{weapon, preset}` is the same shape the
/// wielder's is, and for the same reason: the preset is the build, so editing
/// it moves this fight too. A copy stored here would be a second answer to
/// "what is that build" with no rule for which wins.
///
/// THE OPEN BUILD IS THE FIRST SEAT and is not in this list, so an entry `i`
/// here is seat `i + 2` to a reader and `wielder`'s neighbour on the wire. It
/// is the one the page is about, the one the panel resolves and the only one a
/// board submission can carry — so it cannot be removed or pointed elsewhere.

/// The roster as stored, repaired: a list of `{weapon, preset}`.
const alsoActing = () => (Array.isArray(sim.also_acting) ? sim.also_acting : [])
  .filter((x) => x && weaponExists(x.weapon))
  .map((x) => ({ weapon: x.weapon, preset: x.preset || DEFAULT_PRESET_ID }));

/// HOW MANY SEATS A FIGHT MAY HOLD BESIDE THE OPEN BUILD — the engine's own
/// ceiling (`fight::MAX_COMBATANTS`, served at `/api/meta`), less the one the
/// page is about. Read rather than written down: a number copied here is two
/// declarations of one fact, and the day one moves the other is silently
/// wrong — the same rule `ARENA_MAX_BODIES` follows for the floor.
///
/// EIGHT IS A SQUAD WITH ITS COMPANIONS, which is what the ceiling is for.
const ROSTER_MAX = () => ((META && META.max_combatants) || 8) - 1;

/// ONE SEAT'S BUILD STATE, from the preset it names. The blank (`default`) is a
/// state of its own rather than a missing one: an unmodded weapon is a build,
/// and it is what a seat means before anybody picks a preset for it.
function seatState(ref) {
  const ps = presetListWithIds(BUILDS, ref.weapon);
  const p = ps.find((x) => x.id === ref.preset || x.name === ref.preset);
  return { ...((p && p.state) || {}), weapon: ref.weapon };
}

/// THE ROSTER, AS REQUEST FIELDS — one whole seat per entry, resolved through
/// the same `seatPayload` the open build goes through. `also_acting` on the
/// wire; `seat_from` reads each one exactly as it reads the reported build.
const alsoActingPayload = () => alsoActing().map((ref) => seatPayload(seatState(ref)));

/// The presets a seat can point at, the blank last — the same list and the
/// same ordering the wielder's preset control offers.
const seatPresetItems = (weapon) => [
  ...presetListWithIds(BUILDS, weapon).map((p) => ({ value: p.id, label: p.name, info: () => weaponPresetInfo(p, weapon) })),
  { value: DEFAULT_PRESET_ID, label: `${tr("Default")} · ${tr("read-only")}`,
    hint: tr("no build — unmodded") },
];

function carriedPrimaryPayload() {
  const ref = sim.carried_primary;
  if (!ref || !weaponExists(ref.weapon) || !(META?.weapons || []).find(w => w.id === presetWeapon())?.mod_pools?.some(p => ["nikana", "sword_and_shield", "dagger"].includes(p))) return null;
  const build = seatPayload(seatState(ref));
  return {weapon: build.weapon, mods: build.mods};
}

function carriedMeleeRef() {
  const paired = (META?.weapons || []).find(w => w.id === presetWeapon())?.paired_melee;
  return paired && sim.carried_melee?.weapon !== paired
    ? {weapon: paired, preset: DEFAULT_PRESET_ID} : sim.carried_melee;
}

function carriedMeleePayload() {
  const ref = carriedMeleeRef();
  if (!ref || !weaponExists(ref.weapon)) return null;
  const paired = (META?.weapons || []).find(w => w.id === presetWeapon())?.paired_melee;
  if (ref.weapon === paired && ref.preset === DEFAULT_PRESET_ID) return null;
  const build = seatPayload(seatState(ref));
  return paired ? build : { weapon: build.weapon, mods: build.mods };
}

function setRoster(list) {
  setScenarioFields({ also_acting: list.length ? list : null });
}

function renderRoster() {
  renderOptFight();
  const host = $("sim-roster");
  if (!host || !META) return;
  const list = alsoActing();
  const weapons = (META.weapons || [])
    .map((w) => ({ value: w.id, label: weaponEntryName(w), image: w.image }));
  const rows = list.map((ref, i) => `<div class="rs-row" data-seat="${i}">
      <span class="rs-n">${i + 2}</span>
      ${ddButton(`dd-seat-${i}`, {
    value: ref.weapon, search: true, items: weapons,
    onPick: (id) => {
      // A NEW WEAPON IS A NEW BUILD. Its presets are its own, so the one named
      // here cannot survive the change — it lands on the blank, which is the
      // only build every weapon has.
      const next = alsoActing();
      next[i] = { weapon: id, preset: DEFAULT_PRESET_ID };
      setRoster(next);
    },
  })}
      ${ddButton(`dd-seat-preset-${i}`, {
    value: ref.preset, items: seatPresetItems(ref.weapon),
    onPick: (id) => {
      const next = alsoActing();
      next[i] = { weapon: next[i].weapon, preset: id };
      setRoster(next);
    },
  })}
      <button class="ghost-btn small rs-x" data-drop="${i}"
        title="${escHtml(tr("take this one out of the fight"))}">×</button>
    </div>`).join("");
  const hits = sim.incoming_hits || [];
  const hitRows = hits.map((hit, i) => `<div class="incoming-hit" data-incoming="${i}">
    <label>${escHtml(tr("Time (s)"))} <input type="number" data-hit="at" min="0" step="any" value="${Number(hit.at)}"></label>
    <label>${escHtml(tr("Attack wind-up (s)"))} <input type="number" data-hit="windup_seconds" min="0" step="any" value="${Number(hit.windup_seconds) || 0}"></label>
    <label>${escHtml(tr("Attacking enemy number"))} <input type="number" data-hit="source_body" min="1" max="${1 + (sim.formation || []).length}" step="1" value="${hit.source_body == null ? "" : Number(hit.source_body) + 1}"></label>
    <label>${escHtml(tr("Incoming damage"))} <input type="number" data-hit="damage" min="0" step="any" value="${Number(hit.damage)}"></label>
    <label><input type="checkbox" data-hit="blocking"${hit.blocking ? " checked" : ""}> ${escHtml(tr("Blocking"))}</label>
    <label><input type="checkbox" data-hit="ally"${hit.ally_distance_m != null ? " checked" : ""}> ${escHtml(tr("Hit on ally"))}</label>
    ${hit.ally_distance_m == null ? "" : `<label>${escHtml(tr("Ally distance (m)"))} <input type="number" data-hit="ally_distance_m" min="0" step="any" value="${Number(hit.ally_distance_m)}"></label>`}
    <button type="button" data-remove-hit>${escHtml(tr("Remove"))}</button></div>`).join("");
  const full = list.length >= ROSTER_MAX();
  const carried = carriedMeleeRef();
  const paired = (META.weapons || []).find(w => w.id === presetWeapon())?.paired_melee;
  host.innerHTML = `<div class="rs">
    <div class="rs-row rs-you">
      <span class="rs-n">1</span>
      <span class="rs-me">${escHtml(tr("this build"))}</span>
      <span class="rs-hint">${escHtml(tr("the one this page is about, and the only one a board takes"))}</span>
    </div>
    ${(META.weapons || []).find(w => w.id === presetWeapon())?.mod_pools?.some(p => ["nikana", "sword_and_shield", "dagger"].includes(p)) ? `<div class="carried-melee">
      <span>${escHtml(tr("Carried primary"))}</span>
      ${ddButton("dd-carried-primary", {
        value: sim.carried_primary?.weapon || "", search: true,
        items: [{value: "", label: tr("None")}, ...META.weapons.filter(w => w.slot === "primary")
          .map(w => ({value: w.id, label: weaponEntryName(w), image: w.image}))],
        onPick: id => setScenarioFields({carried_primary: id ? {weapon:id, preset:DEFAULT_PRESET_ID} : null}),
      })}
      ${sim.carried_primary && weaponExists(sim.carried_primary.weapon) ? ddButton("dd-carried-primary-preset", {
        value: sim.carried_primary.preset, items: seatPresetItems(sim.carried_primary.weapon),
        onPick: preset => setScenarioFields({carried_primary:{...sim.carried_primary, preset}}),
      }) : ""}
    </div>` : ""}
    <div class="carried-melee">
      <span>${escHtml(tr("Carried melee"))}</span>
      ${paired ? escHtml(weaponEntryName(META.weapons.find(w => w.id === paired))) : ddButton("dd-carried-melee", {
        value: carried?.weapon || "", search: true,
        items: [{value: "", label: tr("None")}, ...(META.weapons || []).filter(w => w.slot === "melee")
          .map(w => ({value: w.id, label: weaponEntryName(w), image: w.image}))],
        onPick: id => setScenarioFields({carried_melee: id ? {weapon: id, preset: DEFAULT_PRESET_ID} : null}),
      })}
      ${carried && weaponExists(carried.weapon) ? ddButton("dd-carried-melee-preset", {
        value: carried.preset, items: seatPresetItems(carried.weapon),
        onPick: preset => setScenarioFields({carried_melee: {...carried, preset}}),
      }) : ""}
    </div>
    ${rows}
    <details${hits.length ? " open" : ""}><summary>${escHtml(tr("Incoming hits"))}</summary>
      ${hitRows}
      <button type="button" data-add-hit>${escHtml(tr("Add incoming hit"))}</button>
    </details>
    <div class="rs-add">
      <button class="ghost-btn small" id="rs-add"${full ? " disabled" : ""}
        >+ ${escHtml(tr("another gun"))}</button>
      <span class="rs-hint">${escHtml(list.length
    ? tr("everyone fires on their own clock, and the result reports each of them")
    : tr("a squadmate, a companion or a summon — anything with a build of its own"))}</span>
    </div>
  </div>`;
  const saveHits = next => setScenarioFields({incoming_hits: next});
  host.querySelector("[data-add-hit]").onclick = () => saveHits([...hits, {at: 0, damage: 0, blocking: true}]);
  host.querySelectorAll("[data-incoming]").forEach(row => {
    const i = Number(row.dataset.incoming);
    row.querySelector("[data-remove-hit]").onclick = () => saveHits(hits.filter((_, index) => index !== i));
    row.querySelectorAll("[data-hit]").forEach(el => {
      el.onchange = () => {
        const hit = {...hits[i]};
        const field = el.dataset.hit;
        if (!el.reportValidity()) return;
        if (field === "ally") hit.ally_distance_m = el.checked ? 0 : null;
        else if (field === "source_body") hit.source_body = el.value === "" ? null : Math.max(0, Math.trunc(Number(el.value)) - 1);
        else if (field === "blocking") hit.blocking = el.checked;
        else if (el.value !== "" && el.validity.valid) hit[field] = Number(el.value);
        saveHits(hits.map((v, index) => index === i ? hit : v));
      };
    });
  });
  const add = $("rs-add");
  if (add) {
    add.onclick = () => {
      // THE WEAPON IN FRONT OF YOU is what a new seat starts on, unmodded. It
      // is the one guess that is never wrong about intent: a reader adding a
      // seat is going to point it somewhere, and any other default would be
      // this page's opinion about who they play with.
      setRoster([...alsoActing(), { weapon: $("weapon").value, preset: DEFAULT_PRESET_ID }]);
    };
  }
  host.querySelectorAll("[data-drop]").forEach((b) => {
    b.onclick = () => {
      const next = alsoActing();
      next.splice(Number(b.dataset.drop), 1);
      setRoster(next);
    };
  });
}

// ---- the agent door's three actions, spread into `AGENT_ACTIONS` ----------
const ROSTER_ACTIONS = [
  {
    id: "simulator.roster.read",
    query: true,
    what: "Read who is firing: the open build as seat 1, and every other seat the fight holds as a weapon and the preset of it that is acting.",
    anchor: "#sim-roster",
    needs_weapon: true,
    args: {},
    run() { return agentRoster(); },
  },
  {
    id: "simulator.roster.add",
    writes: "scenario",
    what: "Put another gun in the fight — a squadmate, a companion or a summon. It acts on its own clock with its own build, and the result reports each seat separately. Omit preset for the weapon unmodded.",
    anchor: "#sim-roster",
    needs_weapon: true,
    args: {
      weapon: { kind: "string", required: true, what: "weapon id" },
      preset: { kind: "string", what: "a saved build of that weapon, by name" },
    },
    run({ weapon, preset }) {
      if (!weaponExists(weapon)) return agentNo("bad_argument", { argument: "weapon", because: "no weapon with that id" });
      const seats = alsoActing();
      if (seats.length >= ROSTER_MAX()) return agentNo("roster_full", { because: `a fight holds ${ROSTER_MAX() + 1} seats`, max_seats: ROSTER_MAX() + 1 });
      const own = presetListWithIds(BUILDS, weapon);
      const p = preset ? own.find((x) => x.id === preset || x.name === preset) : null;
      if (preset && !p) return agentNo("bad_argument", { argument: "preset", alternatives: own.map((x) => x.name).slice(0, 20) });
      return agentArena(() => {
        setRoster([...seats, { weapon, preset: p ? p.id : DEFAULT_PRESET_ID }]);
        return agentRoster();
      });
    },
  },
  {
    id: "simulator.roster.remove",
    writes: "scenario",
    what: "Take one seat out of the fight, by its number. Seat 1 is the open build and cannot be removed.",
    anchor: "#sim-roster",
    needs_weapon: true,
    args: { seat: { kind: "number", required: true, min: 2, max: 9, what: "seat number, as roster.read reports it" } },
    run({ seat }) {
      const seats = alsoActing();
      const i = Math.round(seat) - 2;
      if (i < 0 || i >= seats.length) return agentNo("bad_argument", { argument: "seat", alternatives: seats.map((_, n) => n + 2) });
      seats.splice(i, 1);
      return agentArena(() => { setRoster(seats); return agentRoster(); });
    },
  },
];
