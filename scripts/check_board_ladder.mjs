// Independent scene, shooting and condition choices preserve the other axes and the URL.
//   WFSIM_BASE=http://127.0.0.1:<port> node scripts/check_board_ladder.mjs
import { openApp } from "./cdp.mjs";

const app = await openApp({ boot: 11000, lang: "en" });
const { evaluate, check, send, sleep, BASE } = app;
// THE BOARD'S OWN DOCUMENT, opened by its address: a built site carries only
// its route's page, so the board's controls exist only once it is the page.
await app.load("/benchmark");
const result = await evaluate(`(async () => {
  for (let i = 0; i < 100 && !document.getElementById('bench-scenes'); i++) await new Promise((r) => setTimeout(r, 100));
  const all = benchList(), bases = all.filter(b => b.id === b.base);
  const failures = [];
  const want = (ok, why) => { if (!ok) failures.push(why); };
  want(all.length === 98 && bases.length === 5, 'five fights: four full-ladder 24-cell rulers plus two-cell standard_crowd');
  for (const base of bases) {
    const mine = all.filter(b => b.base === base.id);
    if (base.id === 'standard_crowd') {
      want(mine.length === 2, 'standard_crowd: two condition cells');
      for (const b of mine) {
        benchPick = b.id;
        renderBenchBoard();
        const cond = (b.ladder || []).find(r => r.axis === 'conditions');
        const conds = [...document.querySelectorAll('[data-axis="conditions"]')];
        want(conds.length === 2, b.id + ': condition controls');
        want(b.scenario.aiming === false && b.scenario.headshot_pct === 0 && b.scenario.recoil_mode === 'aimed_part' && b.scenario.respawn_cooldown_seconds === 5, b.id + ': crowd fields');
        if (!cond) { failures.push(b.id + ': missing conditions metadata'); continue; }
        benchPick = b.id;
        benchWriteUrl();
        benchPick = null;
        benchReadUrl();
        want(benchCurrent().id === b.id, b.id + ': URL round trip');
      }
      continue;
    }
    want(mine.length === 24, base.id + ': twenty-four cells');
    for (const b of mine) {
      benchPick = b.id;
      renderBenchBoard();
      const scene = (b.ladder || []).find(r => r.axis === 'scene');
      const shot = (b.ladder || []).find(r => r.axis === 'shooting');
      const cond = (b.ladder || []).find(r => r.axis === 'conditions');
      const scenes = [...document.querySelectorAll('[data-axis="scene"]')];
      const shots = [...document.querySelectorAll('[data-axis="shooting"]')];
      const conds = [...document.querySelectorAll('[data-axis="conditions"]')];
      want(scenes.length === 4 && shots.length === 3 && conds.length === 2, b.id + ': separate rows');
      want(b.scenario.aiming === true && [100, 50, 0].includes(b.scenario.headshot_pct), b.id + ': shooting fields');
      if (!scene || !shot || !cond) { failures.push(b.id + ': missing axis metadata'); continue; }
      if (scene.tag === 'sp200' && b.scenario.headshot_pct === 50) {
        for (const next of scenes) {
          next.click();
          want(benchCurrent().ladder.find(r => r.axis === 'shooting').tag === shot.tag, b.id + ': scene keeps shooting');
          want(benchCurrent().ladder.find(r => r.axis === 'conditions').tag === cond.tag, b.id + ': scene keeps conditions');
        }
        benchPick = b.id;
        renderBenchBoard();
        for (const next of document.querySelectorAll('[data-axis="shooting"]')) {
          next.click();
          want(benchCurrent().ladder.find(r => r.axis === 'scene').tag === scene.tag, b.id + ': shooting keeps scene');
          want(benchCurrent().ladder.find(r => r.axis === 'conditions').tag === cond.tag, b.id + ': shooting keeps conditions');
        }
        benchPick = b.id;
        renderBenchBoard();
        for (const next of document.querySelectorAll('[data-axis="conditions"]')) {
          next.click();
          want(benchCurrent().ladder.find(r => r.axis === 'scene').tag === scene.tag, b.id + ': conditions keeps scene');
          want(benchCurrent().ladder.find(r => r.axis === 'shooting').tag === shot.tag, b.id + ': conditions keeps shooting');
        }
        benchPick = b.id;
        renderBenchBoard();
        for (const next of document.querySelectorAll('[data-bench]')) {
          if (next.dataset.bench === 'standard_crowd') continue;
          next.click();
          want(benchCurrent().cell_dir === b.cell_dir, b.id + ': fight keeps all axes');
        }
      }
      benchPick = b.id;
      benchWriteUrl();
      benchPick = null;
      benchReadUrl();
      want(benchCurrent().id === b.id, b.id + ': URL round trip');
    }
  }
  const pick = all.find(b => b.scenario.headshot_pct === 50 && b.cell && b.cell.scene && b.cell.conditions === 'boss');
  if (pick) { benchPick = pick.id; benchWriteUrl(); }
  return { failures, selected: pick && pick.id, path: location.pathname + location.search };
})()`);
check("all 98 cells have independent controls and stable URLs", result.failures.length === 0, JSON.stringify(result.failures));
if (result.selected) {
  await send("Page.navigate", { url: BASE + result.path });
  await sleep(11000);
  const cold = await evaluate(`benchCurrent().id`);
  check("a cold link restores all axes", cold === result.selected, cold);
}
await app.finish("scene, shooting and condition choices remain independent across all 98 cells");
