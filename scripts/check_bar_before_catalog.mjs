// SPDX-License-Identifier: AGPL-3.0-or-later
// A BUILD BAR REDRAWN BEFORE ITS PAGE HAS A BUILD draws nothing, and throws
// nothing: the Warframe and companion pages show before the catalogue arrives,
// and the account's answer redraws every bar on screen meanwhile. A bar that
// read the empty build threw inside that answer, which then never drew the
// sign-in entry, loaded the notices or started a sync.
//
//   WFSIM_BASE=http://127.0.0.1:<port> node scripts/check_bar_before_catalog.mjs
import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";
import { openApp } from "./cdp.mjs";

const app = await openApp({ boot: 12000 });
const { evaluate, check } = app;
const extension = readFileSync(new URL("../web/src/static/app/01-ext.js", import.meta.url), "utf8");
const settled = await runInNewContext(extension + "\nextReady.then(() => extSettled, () => false)", {
  fetch: async () => ({ok:true, headers:{get:() => "application/javascript"}, text:async () => { throw Error("interrupted"); }}),
  document: {createElement:() => ({}), querySelector:() => null},
});
check("an interrupted extension body leaves routing available", settled);
const timedOut = await Promise.race([
  runInNewContext(extension + "\nextReady.then(() => extSettled, () => false)", {
    timeoutSignal: () => { const c = new AbortController(); setTimeout(() => c.abort(), 20); return c.signal; },
    fetch: (_url, init) => new Promise((_res, rej) => {
      if (!init?.signal) return;
      init.signal.addEventListener("abort", () => rej(new Error("aborted")), { once: true });
    }),
    document: {createElement:() => ({}), querySelector:() => null},
    setTimeout, clearTimeout,
  }),
  new Promise((r) => setTimeout(() => r("hung"), 250)),
]);
check("a stalled extension fetch times out instead of hanging routing", timedOut === true, String(timedOut));

const r = await evaluate(`(async () => {
  const sleep = (ms) => new Promise(r => setTimeout(r, ms));
  localStorage.clear(); sessionStorage.clear();
  const loose = [];
  addEventListener('unhandledrejection', (e) => loose.push(String(e.reason && e.reason.message || e.reason)));
  const real = api;
  const one = async (path, bar) => {
    WFCAT = null; wf = null; comp = null;
    let open;
    const gate = new Promise((res) => { open = res; });
    api = (p, b, ...rest) => (p === '/api/warframe/catalog' ? gate.then(() => real(p, b, ...rest)) : real(p, b, ...rest));
    history.pushState({}, '', path); route(); await sleep(800);
    const shown = !!document.getElementById(bar).offsetParent;
    // THE ACCOUNT ANSWERS WHILE THE CATALOGUE IS HELD, saying something new.
    accountState = { ...accountState, providers: ['held'] };
    let threw = '';
    try { await loadAccount(); } catch (e) { threw = String(e && e.message || e); }
    open(); await sleep(2500);
    api = real;
    return { path, shown, threw, drawn: document.getElementById(bar).children.length > 0 };
  };
  const frame = await one(warframePath(META.warframes[0]), 'preset-bar-warframes');
  const host = await one(companionPath(compHosts()[0]), 'preset-bar-companions');
  history.pushState({}, '', '/weapons/Laetum/simulator');
  await route();
  const catalog = await loadWarframeCatalog();
  const panels = ['sb-wielder','sb-frame'].map(name => document.querySelector('#sim-build-info .' + name));
  WFCAT = null;
  let calls = 0;
  api = (p, ...args) => p === '/api/warframe/catalog' ? Promise.resolve(++calls === 1 ? {} : catalog) : real(p, ...args);
  panels.forEach(panel => panel.replaceChildren());
  renderSimWielder(panels[0]);
  renderSimFrame(panels[1]);
  await sleep(50);
  const buttons = panels.map(panel => panel.querySelector('[data-catalog-retry]'));
  const retry = calls === 1 && !WFCAT && buttons.every(Boolean);
  buttons.forEach(button => button?.click());
  await sleep(50);
  const recovered = calls === 2 && !!WFCAT && panels.every(panel => panel.textContent && !panel.querySelector('[data-catalog-retry]'));

  history.pushState({}, '', '/operator');
  WFCAT = null;
  api = (p, ...args) => p === '/api/warframe/catalog' ? Promise.reject(Error('offline')) : real(p, ...args);
  route();
  await sleep(100);
  const again = $('operator-page').querySelector('[data-catalog-retry]');
  api = real;
  again?.click();
  for (let i = 0; again && !op && i < 100; i++) await sleep(50);
  const routed = !!again && !again.isConnected && !!op;

  const owner = wfFrames().find(f => wfExaltedWeapons(f.id).length);
  history.pushState({}, '', warframePath(owner) + '/exalted');
  await route();
  const w = wfExaltedWeapons(owner.id)[0];
  const cfg = wfExBarCfg(w), saved = presetEntry('saved', wfExNormalize(null,w));
  cfg.store([saved]);
  const bar = $('preset-bar-wf-exalted');
  const items = () => ddReg.get('dd-preset-' + BUILDS).items;
  const optional = {...cfg, info:undefined};
  renderPresetBarIn(bar, optional);
  openPresetLibrary(optional, bar);
  const guarded = items().every(item => !item.info) && !document.querySelector('.preset-library-results .preset-library-info:not([hidden])');
  presetLibraryWindow.close();
  renderPresetBarIn(bar, cfg);
  const entry = items().find(item => item.value === saved.id);
  const preview = !!cfg.info && !!entry.info();
  openPresetLibrary(cfg, bar);
  const row = document.querySelector('.preset-library-item');
  const details = row.querySelector('.preset-library-info');
  details.open = true;
  await sleep(50);
  const drawn = !!details.querySelector('.preset-info-body').textContent;
  const other = presetWeapon();
  row.querySelector('[data-library-open]').click();
  const opened = other !== w.id && presetWeapon() === other && cfg.active() === saved.id && wfExState?.weapon === w.id;
  // Built-in routes must not freeze while /api/cloud/page.js is still pending.
  const prevExtReady = extReady;
  let releaseExt = null;
  extSettled = false;
  extReady = new Promise((res) => { releaseExt = res; });
  const homeNav = await Promise.race([nav('/').then(() => 'ok'), sleep(4000).then(() => 'hung')]);
  const homeRenderedWhileExtPending = homeNav === 'ok' && !$('home-page').hidden && document.body.classList.contains('on-home');
  const weaponNav = await Promise.race([nav('/weapons/Torid').then(() => 'ok'), sleep(4000).then(() => 'hung')]);
  const weaponStateWhileExtPending = {
    nav: weaponNav,
    path: location.pathname,
    homeHidden: $('home-page').hidden,
    configHidden: document.querySelector('.config-page').hidden,
    onBuildLibrary: document.body.classList.contains('on-build-library'),
  };
  const weaponRenderedWhileExtPending = weaponNav === 'ok' && location.pathname === '/weapons/Torid'
    && $('home-page').hidden && !document.querySelector('.config-page').hidden
    && document.body.classList.contains('on-build-library');
  releaseExt();
  extReady = prevExtReady;
  extSettled = true;
  return { frame, host, loose, routed, retry, recovered, guarded, preview, drawn, opened,
    homeRenderedWhileExtPending, weaponRenderedWhileExtPending, weaponStateWhileExtPending };
})()`);
console.log(JSON.stringify(r, null, 1));
for (const [what, x] of [["the Warframe page", r.frame], ["a companion page", r.host]]) {
  check(`${what}'s bar is on screen while its catalogue is held`, x.shown, JSON.stringify(x));
  check(`...the account answering then throws nothing`, !x.threw, x.threw);
  check(`...and the bar is drawn once the catalogue lands`, x.drawn, JSON.stringify(x));
}
check("an equipment route recovers after a catalog rejection", r.routed);
check("the simulator shares a failed catalog request and offers retries", r.retry);
check("a valid retry redraws both panels", r.recovered);
check("presets without info omit preview controls", r.guarded);
check("saved exalted presets have dropdown and library previews", r.preview && r.drawn);
check("Open applies the exalted preset with a different weapon active", r.opened);
check("built-in routes render without blocking on a pending extension fetch",
  r.homeRenderedWhileExtPending && r.weaponRenderedWhileExtPending,
  JSON.stringify({ home: r.homeRenderedWhileExtPending, weapon: r.weaponRenderedWhileExtPending, weaponState: r.weaponStateWhileExtPending }));
check("no promise was left rejected", !r.loose.length, JSON.stringify(r.loose));
await app.finish("a build bar redrawn before its page has a build");
