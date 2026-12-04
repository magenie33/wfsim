// A CARD ON THE EVERY-RANK LIST IS A ROW PER RANK, and its rank reaches the
// fight.
//
// The list (`/api/meta.every_rank`, editable in the quick calc) names cards
// whose lower ranks can beat their max. Each named card is offered once per
// rank in the builder's picker and in the quick calc's candidates; picking a
// lower rank seats the card at that rank; the build leaves the page as
// `<card>@<rank>` and comes back from that spelling as the same slot.
//
//   node scripts/check_every_rank.mjs
//
// Exits non-zero on the first failure.
import { openApp } from "./cdp.mjs";

const app = await openApp({ boot: 12000, base: process.env.WFSIM_BASE });
const { evaluate, check, send, sleep, BASE } = app;

await evaluate("localStorage.clear(); localStorage.setItem('wfsim-lang', 'en')");
await send("Page.navigate", { url: `${BASE}/weapons/Burston_Prime/builder` });
await sleep(14000);

const out = await evaluate(`(async () => {
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const r = {};
  r.listed = everyRank().mods.includes('hunter_track');
  // THE PICKER, for main slot 0, without a scan behind it.
  gainPrefs = { ...gainPrefs, on: false };
  openPicker(0, document.querySelectorAll('#mod-slots > .slot')[0]);
  await sleep(300);
  const rows = Array.from(document.querySelectorAll('#mod-menu .opt[data-id]')).map((o) => o.dataset.id);
  r.rows = rows.filter((id) => id.startsWith('hunter_track'));
  // PICKING RANK 0 seats the card at rank 0.
  const row = document.querySelector('#mod-menu .opt[data-id="hunter_track@0"]');
  if (row) row.click();
  await sleep(300);
  r.slot = { mod: slots[0].mod, rank: slots[0].rank };
  r.sent = buildPayload().mods;
  // …AND THE SPELLING COMES BACK AS THE SAME SLOT.
  const back = stateFromBuild(buildPayload(), 'burston_prime');
  r.back = { mod: back.slots[0].mod, rank: back.slots[0].rank };
  // THE QUICK CALC ASKS ABOUT EVERY OTHER RANK of the card this slot holds.
  r.cands = (await gainCandidates({ kind: 'mods', idx: 0 })).map((c) => c.id).filter((id) => id.startsWith('hunter_track'));
  // TAKING THE CARD OFF THE LIST takes its rows away; the default brings them back.
  setEveryRank({ ...everyRank(), mods: everyRank().mods.filter((x) => x !== 'hunter_track') });
  r.afterRemove = (await gainCandidates({ kind: 'mods', idx: 0 })).map((c) => c.id).filter((id) => id.startsWith('hunter_track@')).length;
  setEveryRank(null);
  r.afterReset = everyRank().mods.includes('hunter_track');
  closePopovers();
  return r;
})()`);

check("hunter_track is on the default every-rank list", out.listed, JSON.stringify(out));
check(
  "the picker offers it at max and at each lower rank",
  JSON.stringify(out.rows.slice().sort())
    === JSON.stringify(["hunter_track", "hunter_track@0", "hunter_track@1", "hunter_track@2", "hunter_track@3", "hunter_track@4"]),
  JSON.stringify(out.rows),
);
check("picking rank 0 seats the card at rank 0",
  out.slot.mod === "hunter_track" && out.slot.rank === 0, JSON.stringify(out.slot));
check("the build leaves the page as hunter_track@0",
  (out.sent || []).includes("hunter_track@0"), JSON.stringify(out.sent));
check("...and that spelling comes back as the same slot",
  out.back.mod === "hunter_track" && out.back.rank === 0, JSON.stringify(out.back));
check("the quick calc asks about every other rank",
  JSON.stringify(out.cands.slice().sort())
    === JSON.stringify(["hunter_track", "hunter_track@1", "hunter_track@2", "hunter_track@3", "hunter_track@4"]),
  JSON.stringify(out.cands));
check("a card taken off the list is asked at max only", out.afterRemove === 0, String(out.afterRemove));
check("the default list comes back", out.afterReset === true);

// THE EDITOR IS THE PICKER'S OWN CARDS, and a click toggles rather than equips.
// Driven by clicks, the only path a player has.
const ed = await evaluate(`(async () => {
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const r = {};
  setEveryRank(null);
  gainPrefs = { ...gainPrefs, on: true };
  everyRankOpen = false;
  renderQuickCalc();
  document.getElementById('gp-ranks').click();
  await sleep(200);
  const listed = () => Array.from(document.querySelectorAll('#quick-calc .pc-rank-list .opt[data-id]')).map((o) => o.dataset.id);
  r.rows = listed();
  r.cardShaped = !!document.querySelector('#quick-calc .pc-rank-list .opt img.mod');
  r.select = !!document.querySelector('#quick-calc .pc-ranks select');
  document.getElementById('gp-ranks-add').click();
  await sleep(200);
  const pop = document.getElementById('rank-popover');
  r.opened = !pop.hidden;
  r.heads = Array.from(pop.querySelectorAll('.menu-head')).map((h) => h.textContent);
  const slot0 = slots[0].mod;
  pop.querySelector('.opt[data-id="serration"]').click();
  await sleep(200);
  r.added = everyRank().mods.includes('serration');
  r.stillOpen = !pop.hidden;
  r.markedCur = pop.querySelector('.opt[data-id="serration"]').classList.contains('cur');
  r.inPanel = listed().includes('serration');
  r.slotUntouched = slots[0].mod === slot0;
  pop.querySelector('.opt[data-id="serration"]').click();
  await sleep(200);
  r.toggledOff = !everyRank().mods.includes('serration');
  document.querySelector('#quick-calc .rk-x[data-id="hunter_track"]').click();
  await sleep(200);
  r.removedByX = !everyRank().mods.includes('hunter_track') && !listed().includes('hunter_track');
  setEveryRank(null);
  closePopovers();
  return r;
})()`);

check("the editor lists the default cards as picker rows",
  ed.rows.includes("hunter_track") && ed.cardShaped && !ed.select, JSON.stringify(ed));
check("...and its add button opens the picker, mods and arcanes sectioned",
  ed.opened && ed.heads.length >= 1, JSON.stringify(ed.heads));
check("a click adds the card, marks it, and leaves the picker open",
  ed.added && ed.stillOpen && ed.markedCur && ed.inPanel, JSON.stringify(ed));
check("...without equipping it", ed.slotUntouched);
check("a second click takes it off again", ed.toggledOff);
check("the row's x removes a card", ed.removedByX);

const guarded = await evaluate(`(() => {
  const savedPrefs = gainPrefs, savedSlot = slots[0];
  try {
    gainPrefs = { ...gainPrefs, on: false, everyRank: { mods: ['amalgam_daikyu_target_acquired', 'no_return'], arcanes: [] } };
    const cards = everyRankMods();
    const maxOnly = cards.get('amalgam_daikyu_target_acquired'), ranked = cards.get('no_return');
    if (!maxOnly || !ranked) return { available: false };
    const inspect = (weapon, id, rank) => withPoolOf(META.weapons.find((w) => w.id === weapon), () => {
      slots[0] = { ...savedSlot, mod: id, rank };
      const el = buildSlot(0);
      return {
        buttons: el.querySelectorAll('.rk').length,
        label: (el.querySelector('.rank b') || {}).textContent,
        rank: slots[0].rank,
        wire: slotModId(slots[0]),
      };
    });
    const offers = everyRankOffers().filter(([k]) => k === 'mods').map(([, m]) => m.id);
    const panel = document.createElement('div');
    panel.innerHTML = everyRankPanel();
    return {
      available: true,
      maxOnlyFlag: maxOnly.lower_ranks_unmodelled === true,
      rankedFlag: !!ranked.lower_ranks_unmodelled,
      maxOnlyRanks: lowerRanks(maxOnly).map((m) => m.id),
      rankedRanks: lowerRanks(ranked).map((m) => m.id),
      maxOnlyOffered: offers.includes(maxOnly.id),
      rankedOffered: offers.includes(ranked.id),
      savedRemovable: !!panel.querySelector('.rk-x[data-id="amalgam_daikyu_target_acquired"]'),
      savedSelection: everyRank().mods.includes('amalgam_daikyu_target_acquired'),
      maxSlot: inspect('daikyu', maxOnly.id, maxOnly.max_rank),
      savedSlot: inspect('daikyu', maxOnly.id, 1),
      rankedSlot: inspect('lex', ranked.id, 0),
    };
  } finally {
    slots[0] = savedSlot;
    gainPrefs = savedPrefs;
  }
})()`);

check("the rank guard covers a retained max-only augment and a supported ordinary card",
  guarded.available && guarded.maxOnlyFlag && !guarded.rankedFlag, JSON.stringify(guarded));
check("max-only cards have no lower-rank candidates or every-rank add choice",
  guarded.maxOnlyRanks.length === 0 && !guarded.maxOnlyOffered, JSON.stringify(guarded));
check("an existing max-only every-rank selection stays visible and removable",
  guarded.savedSelection && guarded.savedRemovable, JSON.stringify(guarded));
check("a max-only card has a rank label without stepper buttons",
  guarded.maxSlot.buttons === 0 && guarded.maxSlot.label === "R5", JSON.stringify(guarded.maxSlot));
check("a saved unsupported rank is retained in the slot and on the wire",
  guarded.savedSlot.buttons === 0 && guarded.savedSlot.label === "R1/5"
    && guarded.savedSlot.rank === 1 && guarded.savedSlot.wire === "amalgam_daikyu_target_acquired@1",
  JSON.stringify(guarded.savedSlot));
check("a supported ordinary card retains every lower rank and its add choice",
  JSON.stringify(guarded.rankedRanks) === JSON.stringify(["no_return@0", "no_return@1", "no_return@2", "no_return@3", "no_return@4"])
    && guarded.rankedOffered, JSON.stringify(guarded));
check("a supported ordinary card retains its rank stepper and wire rank",
  guarded.rankedSlot.buttons === 2 && guarded.rankedSlot.label === "R0/5"
    && guarded.rankedSlot.wire === "no_return@0", JSON.stringify(guarded.rankedSlot));

await app.finish("a card on the every-rank list is a row per rank, and its rank reaches the fight");
