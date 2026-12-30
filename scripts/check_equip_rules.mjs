// WHAT A MOD'S CARD SAYS THE WEAPON MAY DO — the equip rule, and the LOCK.
//
// Two claims, one pair of mod families (the Cannonades and the Acuity twins),
// both about a weapon the game will not let you build or a number it will not
// let you move. Cannonade eligibility follows the weapon's static SEMI_AUTO
// compatibility tag, so Dual Toxocyst and Pandero never wear it while Euphona
// Prime and Magnus do.
//
// The engine decides (`pool_for_weapon`) and the page acts on it on SCREEN:
//
//   · the picker never offers the mod on Dual Toxocyst or Pandero, and does on
//     Euphona Prime and Magnus
//   · the mode control lives in the builder, not the simulator
//   · a request carrying Dual Toxocyst + Semi-Pistol Cannonade is refused
//
// Then the LOCK, on Magnus: "set weapon's Fire Rate to its default ignoring
// other bonuses", so the panel pins the stat and NAMES what pinned it.
import { openApp } from "./cdp.mjs";

// ENGLISH, so the assertions below read the strings the repo's source is
// written in rather than a locale's rendering of them.
const app = await openApp({ lang: "en", boot: 12000 });
const { evaluate, check } = app;
await app.load("/weapons/Dual_Toxocyst/builder", 12000);

const MOD = "semi_pistol_cannonade";

const r = await evaluate(`(async () => {
  const sleep=ms=>new Promise(r=>setTimeout(r,ms));
  const go = async (p) => { history.pushState({},'',p); route(); await sleep(1500); };
  await sleep(1000);
  const out = {};
  // What the PICKER shows, read off the rendered rows rather than the pool.
  const offered = async () => {
    const slot = document.querySelector('#mod-slots .slot.empty') || document.querySelector('#mod-slots .slot');
    slot.click(); await sleep(600);
    const ids = [...document.querySelectorAll('#mod-menu .opt[data-id]')].map(e => e.dataset.id);
    closePopovers();
    return ids;
  };

  out.incarnonOffered = (await offered()).includes('${MOD}');
  await go('/weapons/Pandero/builder');
  out.panderoOffered = (await offered()).includes('${MOD}');
  await go('/weapons/Euphona_Prime/builder');
  out.euphonaOffered = (await offered()).includes('${MOD}');
  await go('/weapons/Magnus/builder');
  out.plainOffered = (await offered()).includes('${MOD}');
  await go('/weapons/Phenmor/builder');
  out.phenmorOffered = (await offered()).includes('semi_rifle_cannonade');
  await go('/weapons/Torid/builder');
  out.toridOffered = (await offered()).includes('semi_rifle_cannonade');
  await go('/weapons/Latron_Prime/builder');
  out.latronOffered = (await offered()).includes('semi_rifle_cannonade');

  await go('/weapons/Dual_Toxocyst/builder');
  const trigger = document.querySelector('#mode-row [data-dd]');
  out.modeIsOneDropdown = !!trigger && trigger.tagName === 'BUTTON';

  // ...and the FIGHT does not offer a weapon form/mode control (excluding recoil_mode).
  await go('/weapons/Dual_Toxocyst/simulator');
  const formish = (el) => {
    const k = el.dataset.k || '';
    if (k === 'recoil_mode') return false;
    return /form|mode/i.test(k + ' ' + (el.dataset.dd || '') + ' ' + (el.id || ''));
  };
  out.fightOffersForm = [...document.querySelectorAll('#sim-technique [data-k], #sim-technique [data-dd]')]
    .some(formish);

  // A request carrying an incompatible Cannonade on Dual Toxocyst or Phenmor is refused.
  const refused = await api('/api/simulate', {
    weapon: 'dual_toxocyst', form: 'base', mods: ['${MOD}'], arcane: 'none',
    enemy: 'thrax_centurion', level: 100, duration: 5, runs: 1, headshot_pct: 100, seed: 7,
  });
  out.simRefused = refused && refused.ok === false ? String(refused.error || '') : '';
  const phenmorRefused = await api('/api/simulate', {
    weapon: 'phenmor', form: 'base', evolutions: ['phenmor_evo1_incarnon_form'],
    mods: ['semi_rifle_cannonade'], arcane: 'none',
    enemy: 'thrax_centurion', level: 100, duration: 5, runs: 1, headshot_pct: 100, seed: 7,
  });
  out.phenmorRefused = phenmorRefused && phenmorRefused.ok === false ? String(phenmorRefused.error || '') : '';

  // ---- THE LOCK, on a pistol that can wear the mod.
  await go('/weapons/Magnus/builder');
  slots.forEach(s => { s.mod = null; s.rank = null; }); renderMods(); await sleep(600);
  // Equip it and read the panel: Fire Rate must sit at the weapon's own value
  // and say what pinned it there.
  const slot2 = document.querySelector('#mod-slots .slot.empty');
  slot2.click(); await sleep(600);
  document.querySelector('#mod-menu .opt[data-id="${MOD}"]').click(); await sleep(2500);
  const frRowEl = () => [...document.querySelectorAll('#stats-rows .srow')]
    .find((r) => /Fire Rate/i.test(r.querySelector('.sk')?.textContent || ''));
  const frRow = frRowEl();
  out.frRow = frRow ? frRow.textContent.replace(/\\s+/g, ' ').trim() : '';
  // ...AND WHAT THE LOCK IGNORES. Creeping Bullseye is the pistol's
  // fire-rate-for-crit trade, so this is the build the question came from:
  // under a Cannonade its -20% must not be in the number, and the row must
  // not list it as though it were.
  const slot3 = document.querySelector('#mod-slots .slot.empty');
  slot3.click(); await sleep(600);
  document.querySelector('#mod-menu .opt[data-id="creeping_bullseye"]').click(); await sleep(2500);
  const withSlow = frRowEl();
  out.frLocked = withSlow ? withSlow.textContent.replace(/\\s+/g, ' ').trim() : '';
  out.frDead = withSlow
    ? [...withSlow.querySelectorAll('.ssrc')].map(e => ({
        text: e.textContent.replace(/\\s+/g, ' ').trim(), dead: e.classList.contains('sdead') }))
    : [];
  out.frBucket = !!(withSlow && withSlow.querySelector('.sbucket'));
  // THE OTHER HALF OF THE FAMILY. Pistol Acuity locks MULTISHOT with the same
  // sentence, and two multishot mods under it is the case where the bucket
  // line would print a visibly false equation — 1.0 x (1 + 1.20 + 0.60) =
  // x1.0 — rather than merely an unmarked row. (No backticks in here: this
  // whole block is inside a template literal.)
  for (const id of ['pistol_acuity', 'barrel_diffusion', 'lethal_torrent']) {
    const s = document.querySelector('#mod-slots .slot.empty');
    s.click(); await sleep(600);
    document.querySelector(\`#mod-menu .opt[data-id="\${id}"]\`).click(); await sleep(1800);
  }
  await sleep(1500);
  const msRow = [...document.querySelectorAll('#stats-rows .srow')]
    .find((r) => /Multishot/i.test(r.querySelector('.sk')?.textContent || ''));
  out.msLocked = msRow ? msRow.textContent.replace(/\\s+/g, ' ').trim() : '';
  out.msDead = msRow
    ? [...msRow.querySelectorAll('.ssrc')].map(e => e.classList.contains('sdead')) : [];
  out.msBucket = !!(msRow && msRow.querySelector('.sbucket'));
  return out;
})()`);

check("Dual Toxocyst is never offered the Cannonade", r.incarnonOffered === false);
check("Pandero is never offered the Cannonade", r.panderoOffered === false);
check("Euphona Prime is offered the Cannonade", r.euphonaOffered === true);
check("a plain semi-auto pistol is offered the Cannonade", r.plainOffered === true);
check("Phenmor is never offered Semi-Rifle Cannonade", r.phenmorOffered === false);
check("Torid is never offered Semi-Rifle Cannonade", r.toridOffered === false);
check("Latron Prime is offered Semi-Rifle Cannonade", r.latronOffered === true);
check("the mode lives in the BUILDER", r.modeIsOneDropdown === true);
check("...and the fight does not offer it at all", r.fightOffersForm === false);
check("the sim refuses an incompatible Cannonade", /cannot be equipped/.test(r.simRefused), JSON.stringify(r.simRefused));
check("the sim refuses Semi-Rifle Cannonade on Phenmor", /cannot be equipped/.test(r.phenmorRefused), JSON.stringify(r.phenmorRefused));
check("the panel pins Fire Rate at the weapon's default",
  /locked at the weapon's default by/.test(r.frRow) && /Semi-Pistol Cannonade/.test(r.frRow),
  JSON.stringify(r.frRow));
// The row must not argue with itself: the number stays the weapon's, and the
// bonus it is ignoring is struck through and SAID, not silently listed as a
// contribution (owner — the question was whether the lock works at
// all, asked of a panel that showed both answers at once).
console.log("locked row:", JSON.stringify(r.frLocked), JSON.stringify(r.frDead));
const frOf = (s) => (String(s).match(/([\d.]+)\/s/) || [])[1];
check("a -20% fire-rate mod under the lock does not move the number",
  frOf(r.frLocked) && frOf(r.frLocked) === frOf(r.frRow) && !/→/.test(r.frLocked),
  `${JSON.stringify(r.frRow)} vs ${JSON.stringify(r.frLocked)}`);
check("...and its line is marked ignored, not listed as a contribution",
  r.frDead.length > 0 && r.frDead.every((x) => x.dead) && /ignored/i.test(r.frLocked),
  JSON.stringify(r.frDead));
check("...and no bucket arithmetic is drawn for a stat with an empty bucket",
  r.frBucket === false);
// The Acuity twins lock Multishot with the same sentence, so they answer to
// the same three claims — and two multishot mods under one is where a drawn
// bucket would be a false equation rather than just a confusing row.
console.log("locked multishot:", JSON.stringify(r.msLocked), JSON.stringify(r.msDead));
check("Multishot locks the same way, naming what pinned it",
  /locked at the weapon's default by/.test(r.msLocked) && /Pistol Acuity/.test(r.msLocked)
    && !/→/.test(r.msLocked),
  JSON.stringify(r.msLocked));
check("...with both ignored mods marked, and no arithmetic drawn",
  r.msDead.length === 2 && r.msDead.every(Boolean) && r.msBucket === false,
  `${JSON.stringify(r.msDead)} bucket ${r.msBucket}`);
await app.finish("a card's equip rule reaches the screen, both ways");
