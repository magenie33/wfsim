// ---- Evolution ----
// Every tier (EVO I–IV) renders its options as CARDS — icon, name, and the
// verbatim effect text, like the mod/arcane cards. No tier is ever empty, and
// a tier with one option (the form) is a card with nothing to pick. Wiki-flagged
// broken evolutions carry a red BROKEN badge, and selecting one shows a red
// note: the engine really computes them as NO EFFECT.
// Evolution tiers are per weapon, not a fixed four: Zariman weapons run
// I-V (Laetum), Incarnon Genesis adapters I-IV. Build the numeral instead
// of indexing a table that stops at IV.
const ROMAN = (n) => {
  const T = [[10, "X"], [9, "IX"], [5, "V"], [4, "IV"], [1, "I"]];
  let out = "";
  for (const [v, sym] of T) while (n >= v) { out += sym; n -= v; }
  return out;
};
/// The modes this build may be played in, each with the reason it cannot be —
/// `[id, label, offReason]`, the same shape the Form control always took.
///
/// A mode a BUILD rules out is offered DISABLED, not dropped: "the weapon has
/// no Incarnon form while that mod is on it" is information, and a vanished
/// option is not. Asking for a cycle implies its unlock, and installing that
/// unlock takes a Cannonade off the weapon — so a build wearing one has no
/// cycle to run and the sim refuses it.
/// HOW A FORM IS FIRED, in one word. The trigger is weapon data; this is the
/// English for it, and a trigger with no entry simply contributes nothing
/// rather than printing its yaml token at a reader.
// WHAT A FORCED PROC IS CALLED. Two of them are not damage types at all —
// Lifted and Knockdown are their own procs — and a reader should not have to
// know which of the two machines carries which.
const PROC_WORD = {
  impact: "Impact", puncture: "Puncture", slash: "Slash",
  heat: "Heat", cold: "Cold", electricity: "Electricity", toxin: "Toxin",
  blast: "Blast", corrosive: "Corrosive", gas: "Gas", magnetic: "Magnetic",
  radiation: "Radiation", viral: "Viral",
  lifted: "Lifted", knockdown: "Knockdown",
};
/// WHAT FILLS A GAUGE, in words. Mirrors `build::loadout::ChargeOn` — a member the
/// page has no word for falls back to the id, which reads as obviously missing
/// rather than as a silently empty sentence.
const CHARGE_WORD = {
  weakpoint_hits: "weakpoint hits", direct_hits: "direct hits", kills: "kills",
};

/// A FORM, NAMED WITH WHAT TELLS IT FROM THE FORM BESIDE IT (`headlessFiredForm`).
const firedForm = (f) => headlessFiredForm(pageSay(), f);
/// Is this mode a CYCLE — one form filling a gauge the other spends?
const isCycleMode = (id) => headlessIsCycleMode(id);
/// THE FORM A MODE IS ABOUT (`headlessModeForm`).
const modeForm = (w, id) => headlessModeForm(w, id);

/// WHAT A MODE ACTUALLY IS, in sentences, derived from the weapon's own forms.
///
/// A mode was a NAME in a dropdown and nothing else, which is fine while every
/// weapon's second mode is the same mechanic — and stopped being fine the day
/// two weapons earned a form by killing rather than by hitting. "Cycle" does not say what fills the gauge, how much of it there
/// is, or what the earned form gets to fire, and those are precisely the
/// numbers that decide whether the mode is worth picking.
///
/// DERIVED, never written per weapon: the forms carry their trigger and their
/// gauge economy (`/api/meta`), so a weapon that arrives tomorrow explains
/// itself. Each sentence is ONE translated template with `{named}` holes, so a
/// weapon with different numbers costs no translation at all.
/// WHAT THIS MODE SWINGS, in the three numbers that decide between the seven:
/// how many swings, what they come to, and how long they take.
///
/// FROM THE STANCE WHEN ONE IS EQUIPPED, because that is the card that moves
/// them — a mode's NAME is fixed and its STRENGTH is not.
/// The form's own is what an empty stance slot fires.
const comboOf = (w, id) => {
  const f = ((w || {}).forms || []).find((x) => x.id === id);
  if (!f || f.mixed_attacks) return null;
  const sid = (slots[STANCE] || {}).mod;
  const m = sid ? modById(sid) : null;
  const fromStance = m && m.stance_combos ? m.stance_combos[id] : null;
  const c = fromStance || f.combo || null;
  if (!c) return null;
  return { ...c, seconds: c.seconds
    + (c.weapon_charge_inputs || 0) * (f.heavy_charge_seconds || 0)
    + (c.weapon_throw_inputs || 0) * (f.throw_charge_seconds || 0) };
};

function modeExplain(w, id) {
  const forms = (w || {}).forms || [];
  const def = forms.find((x) => x.is_default) || forms[0] || {};
  const earned = earnedForm(w);
  const alt = forms.find((x) => !x.is_default && !x.gauge_switched);
  // EVERY LINE HAS TO EARN ITS PLACE. "Nothing is spent to
  // be in it, so it can be held forever — a ruler ranks it" was true of the
  // mode it was printed under AND of every mode beside it, which is the
  // definition of a sentence that distinguishes nothing; the same goes for
  // "swung as its neutral combo for the whole engagement" under a heading that
  // already reads "Neutral Combo". What is left either carries a NUMBER or
  // names something this mode does and its neighbours do not.
  const swung = (f) => {
    const c = comboOf(w, f.id);
    if (!c) return [];
    const out = [];
    // THE THREE NUMBERS, all in ONE unit — a share of the WEAPON's base, which
    // is what makes the seven modes comparable at a glance.
    //
    // TWO CONVERSIONS GET THEM THERE. A script's multipliers are relative to
    // the ENTRY they are written in (`swing_share` carries it back, and it is
    // 1.0 on every entry but the slam, whose vector is zero because the whole
    // attack is its explosion), and the explosion is not in the script at all.
    // Without both the heavy slam read 100% for an attack that deals 300%.
    const share = f.swing_share === undefined ? 1 : f.swing_share;
    out.push(trF("{n} swings coming to {total}% of base, over {secs}s at 1.0x attack speed.", {
      n: c.swings, secs: (+c.seconds).toFixed(2),
      total: Math.round((c.total * share + (f.radial_share || 0)) * 100),
    }));
    // A SPIN REACHES THE WHOLE ROOM and an ordinary sweep reaches one body —
    // the one spatial fact separating two combos of the same weapon.
    if (c.spins > 0) {
      out.push(c.spins === c.swings
        ? tr("Every swing is a spin, reaching everything within the weapon's range.")
        : trF("{n} of them are spins, reaching everything within the weapon's range.",
          { n: c.spins }));
    }
    // A SLAM IS NOT BOUNDED BY REACH, which is what makes it the melee mode
    // that answers a crowd.
    if (f.slam) {
      out.push(tr("Its damage is an explosion centred on your own feet, so the weapon's reach does not bound it."));
    }
    // THE COUNTER IS SPENT HERE, and that makes this mode a different BUILD:
    // Blood Rush and Weeping Wounds read the counter this one empties.
    if (f.spends_combo) {
      out.push(tr("It spends the combo counter and is multiplied by it, so the cards that read that counter are worth far less here."));
    }
    if ((c.procs || []).length) {
      out.push(trF("Forces {procs}, whatever the status roll says.",
        { procs: c.procs.map((x) => tr(PROC_WORD[x] || x)).join(tr(", ")) }));
    }
    return out;
  };
  const out = [];
  const declared = ((w || {}).declared_modes || {})[id];
  const cycle = ((w || {}).mode_kinds || {})[id] === "cycle" || isCycleMode(id);
  const core = headlessStripZoomMode(id);
  const zoom = ((w || {}).mode_zooms || {})[id];
  if (declared && !cycle) {
    out.push(tr(declared.about));
  } else if (core === "base") {
    // …AND A MELEE WEAPON'S `base` IS A COMBO, whose FORM id is `neutral` and
    // therefore never equals the mode id.
    const lines = swung(def);
    if (lines.length) {
      out.push(...lines);
    } else {
      // "IT NEVER TRANSFORMS" IS ONLY WORTH SAYING WHERE IT COULD BE.
      out.push(forms.some((x) => x.gauge_switched)
        ? trF("Fired in its {form} for the whole fight — it never transforms.",
          { form: firedForm(def) })
        : trF("Fired in its {form} for the whole fight.", { form: firedForm(def) }));
    }
  } else if (core === "alternate") {
    out.push(trF("Fired in its {form} for the whole fight.", { form: firedForm(alt) }));
  } else if (core === "transformed") {
    // THE ONE CONSTRAINT THAT IS NOT TRUE OF ITS NEIGHBOURS stays, because it
    // is the only mode here you cannot actually play: it exists so a form's own
    // numbers can be read.
    out.push(trF("Its {form} alone, from the first second — a form that has to be bought and runs out, so this is here to read its numbers rather than to play.",
      { form: firedForm(earned) }));
  } else if (/_detonate$/.test(core) || (forms.find((x) => x.id === core) || {}).thrown) {
    // A THROW, which is worth saying for what happens to the glaive after it
    // strikes: away and back, or set off where the blast is worth most.
    const f = modeForm(w, id) || {};
    out.push(/_detonate$/.test(core)
      ? trF("{form}, then detonated in flight where the explosion catches the most enemies: the throw earns the combo counter and the explosion spends it, multiplied by it.", { form: tr(f.name || "") })
      : trF("{form}, left to fly out and back before the next one; nothing explodes.", { form: tr(f.name || "") }));
  } else if (forms.some((x) => x.id === core)) {
    // **A MODE WHOSE ID IS A FORM'S ID**, which is every melee mode and the
    // Kuva Hind's two extra triggers. `renderMode` DROPS an entry with no
    // lines, so a mode with no arm here is a mode that never draws.
    const f = forms.find((x) => x.id === core) || {};
    const lines = swung(f);
    // A GUN WHOSE MODE IS A FORM has no combo to state, so its trigger is what
    // there is to say — this arm may not REQUIRE a combo.
    out.push(...(lines.length ? lines
      : [trF("Fired in its {form} for the whole fight.", { form: firedForm(f) })]));
  }
  if (cycle && earned) out.push(...modeCycleExplain(w, id, earned));
  if (zoom) {
    out.push(trF("Scoped at {zoom}x magnification while aiming; ignored when hip-firing.",
      { zoom: Number(zoom).toFixed(1) }));
  }
  return out;
}

/// Cycle conditions read the same gauge, meter and attack fields as the fight.
function modeCycleExplain(w, id, earned) {
  const base = firedForm(modeForm(w, id));
  const other = firedForm(earned);
  const g = earned.gauge;
  const m = earned.meter;
  const out = [];
  if (g) {
    out.push(trF("Start in {base} with an empty gauge.", { base }));
    out.push(g.charge_on === "hits_and_weakpoints"
      ? trF("{n} charges fill the gauge: each primary body hit gives 0.5, each weak-point hit gives 1.",
        { n: g.charges_to_fill / 2 })
      : trF("{n} primary-fire {what} fill the gauge.", {
        n: g.charges_to_fill, what: tr(CHARGE_WORD[g.charge_on] || g.charge_on),
      }));
    if (g.charge_on !== "kills") out.push(tr("Multishot and punch-through contacts count separately."));
    if (g.single_shot) {
      out.push(trF("At full charge, fire {other} once, then return to {base} and charge the next shot.", { base, other }));
      out.push(trF("{other} uses {ammo} ammo from the shared magazine per shot; switching preserves the magazine and triggers no reload.",
        { other, ammo: earned.ammo_cost }));
    } else {
      out.push(trF("At full charge, switch to {other} with {rounds} base rounds. Return to {base} when that ammunition is spent, then refill the gauge.",
        { base, other, rounds: g.max_rounds }));
      out.push(tr("Switching either way refills the primary magazine from its reserve."));
    }
    if (earned.charge_seconds > 0) out.push(trF("Base alternate charge time: {seconds}s.", { seconds: earned.charge_seconds }));
    out.push(g.transmute_in > 0 || g.transmute_out > 0
      ? trF("Base transition times: {in}s in, {out}s out; reload speed scales both.",
        { in: (+g.transmute_in).toFixed(2), out: (+g.transmute_out).toFixed(2) })
      : tr("There is no transition animation either way."));
    if (g.charge_on === "kills") out.push(tr("Only primary-fire kills charge the gauge; without kills, keep firing the primary."));
  } else if (m) {
    out.push(trF("Start with a full meter; fire {other} once, then return to {base}.", { base, other }));
    out.push(trF("The meter refills in {seconds}s; each primary hit adds {hit}s and each secondary ammo pickup adds {pickup}s of charge.",
      { seconds: m.seconds_to_fill, hit: m.seconds_per_hit, pickup: m.seconds_per_ammo_pickup }));
    out.push(tr("Each full meter buys one alternate shot; primary fire continues while it recharges."));
    const timing = earned.orb_timing;
    if (timing) out.push(trF("Base throw animation: {windup}s wind-up and {recovery}s recovery, both scaled by fire rate.",
      { windup: timing.throw_seconds, recovery: timing.recovery_seconds }));
  }
  return out;
}

function modeOpts(w) {
  const ids = (w.modes || []);
  if (ids.length < 2) return [];
  const cost = (w.unlock_evo && (w.evo_forbids || {})[w.unlock_evo]) || [];
  const blocker = slots
    .map((s) => s.mod)
    .filter((m) => m && cost.includes(m))
    .map((m) => (modById(m) || {}).name || m)[0];
  const off = blocker
    ? `${blocker} ${tr("needs the same trigger on every firing mode, so this build has no Incarnon form")}`
    : null;
  // EVERY cycle: the mod takes the Incarnon form off the weapon, so none of
  // them has anything left to transform into.
  return ids.map((id) => [id, modeLabel(w, id), isCycleMode(id) ? off : null]);
}

/// The mode control, in the BUILDER, in a block of its own above the mods.
///
/// ALWAYS DRAWN. A weapon with one way to be fired is still being fired in it,
/// and a panel that says nothing leaves the reader to assume — which is the
/// same rule the Form control carried, and the reason a single form was stated
/// rather than hidden. Several modes
/// is a dropdown; one is a value.
/// THE VALENCE THIS WEAPON MAY HAVE, or null. One place asks the question, so a
/// control, a payload and a reset cannot disagree about whether the axis exists.
const valenceSpec = (id) => (weaponInfo(id) || {}).valence || null;

/// A build's valence, cleaned against the weapon it is being opened on
/// (`headlessDefaultValence`).
function defaultValence(id, st) { return headlessDefaultValence(META, id, st); }

/// The parts `/api/meta` publishes for a weapon, or `null` if it takes none.
const assemblySpec = (id) => (weaponInfo(id) || {}).assembly || null;

/// THE OTHER SLOT OF THE SAME CHAMBER, or `null`.
///
/// Slots share a chamber, wiki page and riven family. Each entry has its own
/// build, mod pool and route, so a slot change follows ordinary weapon routing.
const slotSibling = (id) => {
  const s = assemblySpec(id);
  if (!s) return null;
  const w = (META.weapons || []).find(
    (x) => x.id !== id && x.assembly && (x.assembly.family || x.assembly.chamber) === (s.family || s.chamber));
  return w ? w.id : null;
};

/// THIS WEAPON'S PARTS, repaired against what it can actually take
/// (`headlessDefaultAssembly`).
function defaultAssembly(id, st) { return headlessDefaultAssembly(META, id, st); }

/// THE PARTS BLOCK — two dropdowns, and what each part is worth beside it.
///
/// The block is HIDDEN on everything that is not modular, where Mode is always
/// drawn: every weapon is fired in some mode, and only a Kitgun has parts.
///
/// EACH OPTION CARRIES ITS OWN NUMBERS, because that is the whole decision. A
/// grip is damage, fire rate or a beam's reach, and (on a charge chamber) charge
/// time; a loader is
/// three additive deltas that may be NEGATIVE, plus a magazine and a reload.
/// A list of twenty names would say none of it, which is the Mode control's own
/// lesson.
/// ONE PART OF A KITGUN, swapped. A part is never absent, so there is no null.
function setAssemblyPart(part, v) {
  assembly = { ...assembly, [part]: v };
  markPresetDirty();
  renderAssembly();
  refreshPanel();
}

function renderAssembly() {
  const block = $("assembly-block");
  const box = $("assembly-row");
  if (!block || !box || !META) return;
  const w = $("weapon").value;
  const s = assemblySpec(w);
  block.hidden = !s;
  if (!s) return;
  if (!assembly) assembly = defaultAssembly(w, null);
  const sub = $("assembly-sub");
  if (sub) sub.textContent = tr("what this weapon is built from");

  // A ROUND COUNT AND A RELOAD ARE NOT THE SAME KIND OF NUMBER, so the block
  // trims its own rather than borrowing the results panel's two-significant
  // figures: "23 rounds" and "1.70 s" is what a card would say.
  const n = (v) => String(Math.round(Number(v) * 100) / 100);
  const sign = (v, unit) => (v > 0 ? "+" : "") + n(v) + (unit || "");
  const pc = (v) => Math.round(Number(v) * 1000) / 10;
  const gripItem = (g) => {
    const table = (s.grip_stats_by_link || {})[assembly.link] || s.grip_stats;
    const d = table && table[g.id];
    // A BEAM GRIP'S TRADE IS REACH, and its fire rate is the same on all five,
    // so the reach is what the hint shows in its place.
    const bits = d
      ? [`${n(d.damage)} ${tr("damage")}`,
         d.range_m != null ? `${n(d.range_m)} m` : `${n(d.fire_rate)}/s`,
         d.charge_seconds != null ? `${n(d.charge_seconds)} s ${tr("charge")}` : ""]
        .filter(Boolean)
      : [];
    return { id: g.id, label: tr(g.name), hint: bits.join(" · ") };
  };
  const loaderItem = (l) => {
    // ONLY WHAT IT MOVES. Two of the three deltas are zero on most loaders and
    // six are zero on all three, so printing every one would bury the ones that
    // decide the pick.
    const bits = [
      `${n(l.rounds)} ${tr("rounds")}`,
      `${n(l.reload_seconds)} s`,
      l.crit_chance ? `${sign(pc(l.crit_chance), "%")} ${tr("crit")}` : "",
      l.crit_multiplier ? `${sign(l.crit_multiplier)}x` : "",
      l.status_chance ? `${sign(pc(l.status_chance), "%")} ${tr("status")}` : "",
    ].filter(Boolean);
    return { id: l.id, label: tr(l.name), hint: bits.join(" · ") };
  };

  // THE PARTS, on the page's one ranked control — see `rankedSlot`. A part can
  // never be absent (a Kitgun without a grip is not a Kitgun), so the card has
  // no Remove.
  const partCfgs = {};
  const pick = (part, label, items, hint) => {
    const id = "dd-" + part;
    const cur = items.find((it) => it.id === assembly[part]);
    partCfgs[id] = {
      axis,
      label: tr(label),
      title: hint,
      value: assembly[part],
      removable: false,
      // A grip and a loader may share a name, so the SCAN's key carries the
      // part it belongs to.
      items: items.map((it) => ({ key: part + ":" + it.id, value: it.id, label: it.label, hint: it.hint })),
      card: cur ? { name: cur.label, lines: cur.hint ? [cur.hint] : [], title: hint } : null,
      onPick: (v) => { if (v && assembly[part] !== v) setAssemblyPart(part, v); },
    };
    return rankedSlot(id, partCfgs[id]);
  };

  const component = s.component || "loader";
  const linkItem = (l) => ({ id: l.id, label: tr(l.name), hint: [
    l.damage_delta ? `${sign(l.damage_delta)} ${tr("damage")}` : "",
    l.speed_delta ? `${sign(l.speed_delta)}/s` : "",
    l.crit_chance ? `${sign(pc(l.crit_chance), "%")} ${tr("crit")}` : "",
    l.status_chance ? `${sign(pc(l.status_chance), "%")} ${tr("status")}` : "",
  ].filter(Boolean).join(" · ") });
  const axis = { kind: "assembly", idx: 0 };
  box.innerHTML =
    pick("grip", "Grip", s.grips.map(gripItem),
      tr(s.kind === "zaw" ? "the grip adjusts damage and attack speed within this weapon class" : "the grip sets damage, fire rate and the charge — only this slot's five are offered, because a grip is what decides the slot")) +
    pick(component, component === "link" ? "Link" : "Loader", s[component + "s"].map(component === "link" ? linkItem : loaderItem),
      tr(component === "link" ? "the link adjusts damage, attack speed, critical chance and status chance" : "the loader sets the magazine and the reload, and adds three deltas that can be negative"));
  // THE SCAN FIRES WHEN A LIST IS OPENED — see `openRanked`. The strip that
  // reports it lives inside that list, where the ranking is being read.
  bindRankedSlots(box, partCfgs);
}

/// THE VALENCE BLOCK. Two controls, because a Lich hands you two facts: which
/// element, and how big the roll was.
///
/// THE ELEMENT IS MANDATORY. Every copy of an adversary
/// weapon comes out of a Lich carrying one, so there is no "none" to pick and
/// no empty state to open on: `defaultValence` starts on the first element at
/// the roll's ceiling. The weapon's own printed panel — the wiki infobox's
/// figure — is not a build anyone can play, and offering it as one put a
/// number nobody can reproduce on the same row as six that they can.
function renderValence() {
  const box = $("element-cfg");
  if (!box || !META) return;
  const w = weaponInfo($("weapon").value) || {};
  const s = valenceSpec(w.id);
  const sub = $("valence-sub");
  if (!s) { box.innerHTML = ""; if (sub) sub.textContent = ""; return; }
  if (sub) sub.textContent = tr("the bonus this copy came out of its Lich with — added as the weapon's own BASE damage, so elemental mods and status scale with it");
  const pct = (x) => Math.round(x * 1000) / 10;
  // ON THE PAGE'S ONE RANKED CONTROL — see `rankedSlot`. Which element wins is
  // the question a scan is worth the most on: a progenitor element is a whole
  // element entering the hierarchy, so the answer depends on the mods around it
  // and on the target, and no card states it.
  //
  // THE NAME AND THE NUMBER, and nothing else. An
  // evolution's description earns its space because the perks differ from each
  // other; seven elements do not — every one says the same sentence, so seven
  // copies of it is a wall of text between the reader and the seven numbers
  // that are the actual answer. What the bonus DOES is said once, by the
  // block's own subtitle.
  //
  // NO "NONE" OPTION. Every copy of an adversary weapon comes out of a Lich
  // carrying an element, so an empty valence is not a weaker build of this
  // weapon — it is a weapon nobody has, and a number nobody can reproduce.
  const axis = { kind: "valence", idx: 0 };
  const cfgs = {
    "dd-valence": {
      axis,
      label: tr("Element"),
      value: valence.element,
      // NO REMOVE. Every copy of an adversary weapon comes out of a Lich
      // carrying an element, so there is no empty state to offer.
      removable: false,
      items: s.elements.map((e) => ({ key: e, value: e, label: DT(e) })),
      card: { name: DT(valence.element) },
      onPick: (v) => { if (v && valence.element !== v) setValence({ element: v }); },
    },
  };
  box.innerHTML =
    rankedSlot("dd-valence", cfgs["dd-valence"]) +
    `<div class="runs-row"><label title="${escHtml(tr("how big the roll was, as a share of base damage — a Lich rolls it randomly and Valence Fusion raises it, capping at the number on the right"))}">${escHtml(tr("Valence bonus"))} <span class="unit">%</span> <input type="number" id="valence-bonus" min="${pct(s.min)}" max="${pct(s.max)}" step="0.5" value="${pct(valence.bonus)}"></label>` +
    `<span class="sim-hint">${escHtml(tr("rolls") + ` ${pct(s.min)}–${pct(s.max)}%`)}</span></div>`;
  bindRankedSlots(box, cfgs);
  const inp = $("valence-bonus");
  if (inp) {
    inp.disabled = !!startEdit;
    inp.addEventListener("change", () => setValence({ bonus: Number(inp.value) / 100 }));
  }
}

/// AN ADVERSARY WEAPON'S VALENCE — its element, and a bonus clamped to what a
/// Lich can roll, because a bonus past the cap is a weapon nobody can own.
function setValence({ element, bonus }) {
  const s = valenceSpec($("weapon").value);
  if (element != null) valence.element = element;
  if (bonus != null && !startEdit) valence.bonus = Math.min(Math.max(Number.isFinite(bonus) ? bonus : s.min, s.min), s.max);
  markPresetDirty(); renderValence(); refreshPanel();
  if (bonus != null && !startEdit && modSuffix() === "optimizer") renderOptStarts();
}

/// Conditional Warframe emissive element selector on an Exalted weapon page
/// (e.g. Exalted Blade when the linked Excalibur build seats Chromatic Blade).
function renderEmissive() {
  const box = $("emissive-cfg");
  const block = $("emissive-block");
  if (!box || !block || !META) return;
  const w = weaponInfo($("weapon").value) || {};
  const act = activeWeaponEmissive(w, buildWielder);
  show("emissive-block", !!act);
  renumberBlocks();
  const sub = $("emissive-sub");
  if (!act) {
    box.innerHTML = "";
    if (sub) sub.textContent = "";
    return;
  }
  const modNames = act.spec.mods.map((id) => LN("warframe_mods", id, prettify(id))).join(" · ");
  if (sub) sub.textContent = `${modNames} — ${tr("chosen by the Warframe's augment; replaces base IPS damage with this element")}`;
  const axis = { kind: "emissive_element", idx: 0 };
  const cfgs = {
    "dd-emissive": {
      axis,
      label: tr("Element"),
      value: act.value,
      removable: false,
      items: act.spec.choices.map((e) => ({ key: e, value: e, label: DT(e) })),
      card: { name: DT(act.value) },
      onPick: (v) => { if (v && act.value !== v) setWeaponEmissive(v); },
    },
  };
  box.innerHTML = rankedSlot("dd-emissive", cfgs["dd-emissive"]);
  bindRankedSlots(box, cfgs);
}

function setWeaponEmissive(element) {
  const w = weaponInfo($("weapon").value) || {};
  const act = activeWeaponEmissive(w, buildWielder);
  if (!act || !act.spec.choices.includes(element)) return;
  if (startEdit || (buildWielder.options && buildWielder.options[act.spec.id])) {
    buildWielder = {
      ...buildWielder,
      options: { ...(buildWielder.options || {}), [act.spec.id]: element },
    };
    if (!startEdit) markPresetDirty();
  } else {
    const list = presetListWithIds(WF_BUILDS, buildWielder.frame);
    const target = list.find((p) => p.id === act.preset.id);
    if (target) {
      target.state = {
        ...target.state,
        options: { ...(target.state.options || {}), [act.spec.id]: element },
      };
      storePresetList(WF_BUILDS, list, buildWielder.frame);
      const held = document.querySelector("#wielder-detail .wld-pane iframe");
      if (held && held.contentWindow) {
        try { held.contentWindow.location.reload(); } catch (_) {}
      }
    }
  }
  renderEmissive();
  renderSimBuild();
  refreshPanel();
}

/// HOW THE BUILD IS PLAYED, set by the dropdown and the agent door alike.
function setMode(v) {
  mode = v;
  // Keep the address bar honest: it may have said a mode, and it is not
  // saying this one any more.
  const q = new URLSearchParams(location.search);
  if (q.get("mode") && q.get("mode") !== v) {
    q.set("mode", v);
    history.replaceState(null, "", `${location.pathname}?${q}`);
  }
  markPresetDirty(); renderMode(); refreshPanel();
}

let modeApl = null;

/// Only the simulator's setup may supply code; a changed build waits for its own answer.
function modeAplHtml() {
  if (!modeApl || modeApl.key !== JSON.stringify(buildPayload())) {
    return `<div class="modedef-caption">${loadingHtml()}</div>`;
  }
  const r = modeApl.response;
  if (r.apl_error || r.error || !Array.isArray(r.apl)) {
    return `<div class="warn">${escHtml(r.apl_error || r.error || tr("APL unavailable"))}</div>`;
  }
  const code = (kind, lines) => `<pre class="modedef-code" data-apl="${kind}"><code>${escHtml(lines.join("\n"))}</code></pre>`;
  const pre = r.precombat || [];
  return (pre.length ? `<div class="modedef-caption">${escHtml(tr("Before the fight"))}</div>${code("precombat", pre)}` : "")
    + code("combat", r.apl);
}

function renderModeApl(response, key) {
  if (response) {
    if (key !== JSON.stringify(buildPayload())) return;
    modeApl = { key, response };
  }
  const box = $("mode-apl");
  if (box) box.innerHTML = modeAplHtml();
}

function renderMode() {
  const box = $("mode-row");
  if (!box || !META) return;
  const w = weaponInfo($("weapon").value) || {};
  const opts = modeOpts(w);
  const sub = $("mode-sub");
  // **THE MODE YOU ARE IN, and not the other six.** A dropdown names the
  // choices and says nothing about them, and the numbers that decide between
  // them — what fills the gauge, how much of it there is, what the earned form
  // gets to fire — are on no other screen. It FOLDS and remembers, because a
  // reader who has learned this weapon does not need it again.
  //
  // LISTING THEM ALL IS A WALL at seven modes: six blocks about something the
  // reader did not pick, with the one that IS theirs no longer findable. The
  // reason to list them was comparison, and comparison is what the BOARD does —
  // it ranks every mode of every weapon as its own row. So the picked one gets
  // its sentences; `modeExplain` still answers for any mode, and the control
  // beside it still names all seven.
  const explain = (id) => {
    const lines = modeExplain(w, id);
    if (!lines.length) return "";
    return foldBlock("mode-def", "APL", "",
      `<div class="modedef on">
        <div class="modedef-n">${escHtml(modeLabel(w, id))}</div>
        <div id="mode-apl">${modeAplHtml()}</div>
        <div class="modedef-caption">${escHtml(tr("What this mode is"))}</div>
        ${lines.map((s) => `<div class="modedef-l">${escHtml(s)}</div>`).join("")}
      </div>`, true);
  };

  if (!opts.length) {
    // ONE WAY TO FIRE IT. Named from the weapon's own form, so it reads as a
    // fact about the weapon rather than as a control somebody disabled — and
    // it still gets its sentence: "base" is a claim (it never transforms) and
    // not merely the absence of a choice.
    const only = (w.modes || ["base"])[0];
    box.innerHTML = `<label>${escHtml(tr("Mode"))} <span class="fixed-val">${
      escHtml(modeLabel(w, only))}</span></label>${explain(only)}`;
    if (sub) sub.textContent = tr("one firing mode");
    wireFolds(box);
    return;
  }
  // A build naming a mode this weapon does not offer falls back to how the
  // weapon is played — a stale preset, or one copied from another weapon.
  if (!opts.some(([id]) => id === mode)) mode = defaultMode(w.id, null);
  const why = (opts.find(([id]) => id === mode) || [])[2];
  if (sub) sub.textContent = tr("how this build is played");
  // RANKED, because a mode is a build axis like every other
  // (`engine::board::builds::BUILD_AXES`) and the cheapest of them to try: it moves
  // no other part of the build, so each one is a single simulation against the
  // same baseline. STILL A DROPDOWN — the axis is what measures a list, not
  // the shape of the control that opens it, so how a weapon is played stays
  // one click away.
  box.innerHTML = `<label>${escHtml(tr("Mode"))} ${ddButton("dd-mode", {
    axis: { kind: "mode", idx: 0 },
    axisLabel: tr("Mode"),
    value: mode,
    items: opts.map(([id, label, offReason]) => ({
      key: id, value: id, label: label + (offReason ? " ⊘" : ""),
      hint: offReason || "", disabled: !!offReason,
    })),
    onPick: (v) => setMode(v),
  })}</label>${why ? `<span class="warn">⊘ ${escHtml(why)}</span>` : ""}${
    explain(mode)}`;
  wireFolds(box);
}

function renderEvo() {
  const tiers = weaponEvos();
  const rows = [];
  const genesis = wikiUrl(wikiWeaponName(weaponInfo($("weapon").value)));
  const cfgs = {};
  for (const t of tiers) {
    const sel = evoSel[t.tier] || null;
    const id = "dd-evo-" + t.tier;
    const o = (t.options || []).find((x) => x.id === sel);
    cfgs[id] = {
      axis: { kind: "evo", idx: 0 },
      label: `EVO ${ROMAN(t.tier)}`,
      value: sel || "",
      // NO REMOVE: a finished Genesis has no empty tier, the same shape as a
      // part or an element.
      removable: false,
      fixed: evoFixed(t),
      items: t.options.map((x) => ({
        key: x.id,
        value: x.id,
        label: x.name,
        // The perk's own lines, flattened: a list row is one line, and the full
        // text is on the card of whichever perk is installed.
        hint: evoLines(x).join(" · "),
        // WHAT THE SIM DOES NOT MODEL, ON THE ROW YOU CHOOSE FROM — the whole
        // point of these chips is to be readable while deciding, which is
        // exactly when the list is open.
        extra: (x.broken ? ' <i class="bx">BROKEN</i>' : "") + evoGapChips(x, "i"),
      })),
      card: o ? evoCardOf(o, genesis) : null,
      onPick: (v) => { if (v) pickEvolution(t.tier, v); },
    };
    rows.push(rankedSlot(id, cfgs[id]));
  }
  $("evo-rows").innerHTML = rows.join("");
  // ONE AXIS FOR EVERY TIER, still: they are scanned in a single pass — a dozen
  // candidates, not seventy — so opening any tier's list measures them all and
  // the next tier's opens already answered. What changed is WHEN. The pass used
  // to run from this render, on the reasoning that the options were all on
  // screen at once; they are inside a closed list now, so it runs on open
  // (`openRanked`).
  bindRankedSlots($("evo-rows"), cfgs);
}

/// THE INSTALLED PERK, as its own card — the pieces `rankedSlot` draws.
///
/// A gap this app admits has to be ON THE PAGE, and a chip that appears only
/// inside an open list is a weaker promise than that (`check_disclosure`'s
/// subject). The list carries every option's chips because that is where the
/// choosing happens; this carries the chosen one's, plus the text and the wiki
/// link a list row cannot hold, and it is there without anybody opening
/// anything.
function evoCardOf(o, genesis) {
  // The broken warning lives INSIDE the card, so it never straddles the
  // divider into the next tier.
  const warn = o.broken
    ? `<span class="ed warn">⚠ ${escHtml(tr("does not work in-game (wiki) — the simulation computes it as NO EFFECT"))}</span>`
    : "";
  // THE CONDITION OVERLOAD CAVEAT. A perk flagged here raises base damage
  // WITHOUT feeding the CO term, so it reads strictly better than the tier's
  // other option and is not — every status is worth less, and past a couple of
  // statuses the other one overtakes it. Reported as a bug
  // precisely because the only place saying so was the CO row in the stats
  // panel, which is not where the comparison happens.
  const coNote = o.co_excluded
    ? `<span class="ed caveat" title="${escHtml(
        tr("Condition Overload computes on this weapon's ORIGINAL base damage — this perk's added base is excluded, so every status type is worth less than the card implies"),
      )}">◈ ${escHtml(tr("its added base does not feed Condition Overload"))}</span>`
    : "";
  return {
    name: o.name,
    // Evolutions have no standalone wiki pages, so they link to the WEAPON's —
    // which carries the same evolution tables and is where you wanted to end up
    // anyway.
    href: genesis,
    icon: o.icon,
    broken: o.broken,
    lines: evoLines(o),
    title: (o.effects || []).join(String.fromCharCode(10)),
    chips: (o.broken ? ' <i class="bx">BROKEN</i>' : "") + evoGapChips(o, "i"),
    notes: coNote + warn,
  };
}

/// SWAPPING ONE TIER'S PERK, and everything that follows from it.
function pickEvolution(tier, id) {
  evoSel[tier] = id;
  // ...and an installed form takes with it every mod that needed the weapon
  // not to have it (a Cannonade under the Incarnon form). Said out loud, never
  // silently: the slot emptying under you is exactly the kind of change a
  // build must not make without telling you.
  const no = forbiddenByEvos();
  const evicted = slots
    .filter((s) => s.mod && no.has(s.mod))
    .map((s) => (modById(s.mod) || {}).name || s.mod);
  if (evicted.length) {
    slots = slots.map((s) => (s.mod && no.has(s.mod) ? { ...s, mod: null, rank: null } : s));
    presetToast(`${tr("unequipped")}: ${evicted.join(", ")} — ${
      tr("it needs the same trigger on every firing mode")}`);
    renderMods();
  }
  renderEvo(); renderMode(); refreshPanel();
}

