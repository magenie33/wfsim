// The FIFTEENTH check: the page FITS THE SCREEN IT IS ON.
//
// The failure it exists for: a mod grid at `repeat(2,1fr)` floors each track at
// MIN-CONTENT, so two 198px slots plus the gap is 404px inside a 326px column
// and the right-hand slots hang ~55px past the screen edge with their ⋯ button
// reachable only by panning sideways.
//
// Why a check rather than a one-line fix: horizontal overflow is INVISIBLE on
// the machine it is written on. Every desktop width has room, the browser
// silently allows the pan, and every other check asserts what the DOM SAYS —
// this is the class of bug where the DOM is correct and the layout is wrong.
//
// It asserts two things at each width, for the builder's mod grid and for the
// three preset bars, which are the other wide row on the page:
//   1. nothing sticks out past the viewport, and
//   2. the page does not scroll sideways at all.
// Plus one thing that is not about overflow: that a mod's NAME still has room
// to be a name, because the cheapest way to stop an overflow is to squeeze a
// column to nothing and call it fixed.
import { openApp } from "./cdp.mjs";

// boot: 0 — this check navigates once per SCREEN SIZE in its own loop,
// with its own wait each time, so the opener has nothing to wait for.
const app = await openApp({ boot: 0 });
const { evaluate, check, sleep, send, BASE } = app;

const SCREENS = [
  ["iPhone SE", 375, 667, true],
  ["Android", 360, 800, true],
  ["iPhone 14", 390, 844, true],
  ["tablet", 768, 1024, false],
  ["desktop", 1280, 900, false],
];
const TOPMENU_MAX = 768;

for (const [label, w, h, mobile] of SCREENS) {
  await send("Emulation.setDeviceMetricsOverride",
    { width: w, height: h, deviceScaleFactor: mobile ? 2 : 1, mobile });
  // A PHONE HAS A FINGER, and `mobile: true` alone does not give it one:
  // `navigator.maxTouchPoints` stays 0 and every touch-only behaviour goes
  // untested. This check is the one that is about phones.
  await send("Emulation.setTouchEmulationEnabled",
    { enabled: mobile, maxTouchPoints: mobile ? 5 : 1 });
  await send("Page.navigate", { url: BASE });
  await sleep(mobile ? 11000 : 9000);

  const r = await evaluate(`(async () => {
    const sleep = (ms) => new Promise(r => setTimeout(r, ms));
    history.pushState({}, '', '/weapons/Ocucor/builder'); route(); await sleep(2600);
    // The static check server has no account providers. Draw the signed-out
    // production entry so phone geometry covers the control readers need.
    accountState = { providers: ['email'], account: null, loaded: true };
    renderAccountEntry();
    // A FULL build, because an empty slot is narrow and proves nothing: the
    // overflow came from the content of a filled card.
    const pool = (META.weapons.find(w => w.id === 'ocucor') || {}).mods || [];
    for (let i = 0; i < 8 && i < pool.length; i++) slots[i] = { mod: pool[i], pol: null, rank: null };
    renderMods(); await sleep(1400);

    const vw = document.documentElement.clientWidth;
    // Everything that could stick out, measured where the reader meets it.
    const widest = (sel) => [...document.querySelectorAll(sel)]
      .filter(el => el.getBoundingClientRect().width > 0)
      .reduce((m, el) => Math.max(m, el.getBoundingClientRect().right), 0);
    const names = [...document.querySelectorAll('#mod-slots .slot .mn')]
      .map(el => Math.round(el.getBoundingClientRect().width)).filter(x => x > 0);
    const out = {};
  // ---- A FINGER SCROLLS, IT DOES NOT DRAG THE FIGHT --------------------
  //
  // A browser decides who owns a gesture at pointerdown and never gives it
  // back, so a body that drags on touch means the finger that started on it
  // can no longer scroll. A 19x19 formation covers the canvas in bodies, so on
  // a phone almost every scroll past the arena dragged an enemy instead — the
  // fight moved silently and the result it had just produced was for a fight
  // nobody was in any more.
  //
  // Only on the touch screens, because a mouse has no scroll to lose.
  if (navigator.maxTouchPoints > 0) {
    history.pushState({}, '', '/weapons/Torid/simulator'); route(); await sleep(2600);
    const add = document.querySelector('#preset-bar-simulator-scenarios .pchip.add');
    if (add) { add.click(); await sleep(1400); }
    // THE SCENE IS A CANVAS as of 2026-08-18, so the finger lands on the canvas
    // rather than on a circle - and touch-action is read from the canvas,
    // which is the element the browser asks about when it decides who owns the
    // gesture. The RULE has not moved: pan-y by default so the page still
    // scrolls, none while the move mode is on.
    const cv = () => document.querySelector('#sim-target-arena .arc-cv');
    out.dragToggle = !!document.querySelector('[data-touchdrag]');
    out.taDefault = cv() ? cv().style.touchAction : null;
    const swipe = async () => {
      const c = cv();
      if (!c) return;
      c.setPointerCapture = () => {};
      const host = document.querySelector('#sim-target-arena');
      const [ax, ay] = host.__arena.px(sim.target_at);
      const b = c.getBoundingClientRect();
      const x = b.left + ax, y = b.top + ay;
      const send = (type, cx, cy) => c.dispatchEvent(new PointerEvent(type,
        { bubbles: true, cancelable: true, pointerType: 'touch', pointerId: 1,
          isPrimary: true, button: 0, clientX: cx, clientY: cy }));
      send('pointerdown', x, y);
      for (let k = 1; k <= 6; k++) { send('pointermove', x, y - 14 * k); await sleep(30); }
      send('pointerup', x, y - 84);
      await sleep(600);
    };
    let was = JSON.stringify(sim.target_at);
    await swipe();
    out.swipeMovedTheFight = JSON.stringify(sim.target_at) !== was;
    // …AND THE MODE IS THERE FOR WHEN A READER DOES MEAN TO MOVE ONE.
    const tog = document.querySelector('[data-touchdrag]');
    if (tog) {
      tog.click(); await sleep(500);
      out.taWhileOn = cv() ? cv().style.touchAction : null;
      was = JSON.stringify(sim.target_at);
      await swipe();
      out.swipeMovedWhileOn = JSON.stringify(sim.target_at) !== was;
    }
  }

  // ---- THE RIVEN EDITOR, WITH A CARD OPEN ------------------------------
  //
  // A stat row is seven columns on a desktop, and on a phone its value box -
  // the one thing typed into - sat past the screen edge inside a section that
  // clips. Open a card, measure every control in the row against the screen.
  history.pushState({}, '', '/weapons/Acceltra_Prime/rivens'); route(); await sleep(2600);
  const rvId = newRiven(); await sleep(1600);
  out.rivenRows = document.querySelectorAll('#riven-stats .rv-row').length;
  out.rivenRight = Math.round(widest('#riven-stats .rv-row > *'));
  deleteRiven(rvId); await sleep(600);

  // ---- AND WITH A POPOVER OPEN ------------------------------------------
  //
  // THIS CHECK'S OWN BLIND SPOT: everything above measures a page AT REST, and
  // a popover is not on the page until it is opened. place putting a
  // popover's left edge at its anchor's is right on a desktop and is overflow
  // on a phone — a mod slot's ⋯ at x=295 of a 360px screen opens a 200px menu
  // running to 495, so the DOCUMENT goes 495 wide, the browser fits that into
  // 360, and the control being reached for sits off the right edge.
  //
  // The openings are the ones a builder page has, driven through the app's own
  // entry points, each measured on its own because a popover that overflows
  // only tells on the screen where its anchor is far right.
  //
  // IT PUTS ITSELF BACK ON THE BUILDER FIRST. The touch branch above navigates
  // to another weapon's SIMULATOR and stays there, so this ran against an
  // empty mod grid and every opening threw on a null - which reads exactly
  // like the bug it is here to catch. A block that depends on where the last
  // one left the page is a block that reports the wrong thing.
  history.pushState({}, '', '/weapons/Ocucor/builder'); route(); await sleep(2600);
  const pool2 = (META.weapons.find(x => x.id === 'ocucor') || {}).mods || [];
  for (let i = 0; i < 8 && i < pool2.length; i++) slots[i] = { mod: pool2[i], pol: null, rank: null };
  renderMods(); await sleep(1400);

  const popovers = [];
  for (const [name, open] of [
    ['slot menu', () => document.querySelector('#mod-slots .slot .dots').click()],
    ['mod picker', () => openPicker(7, slotEl(7))],
    ['arcane picker', () => openArcanePicker(document.querySelector('#arcane-slots .slot'), 0)],
    ['every-rank picker', () => openEveryRankPicker(document.getElementById('gp-ranks') || document.getElementById('quick-calc'))],
  ]) {
    closePopovers(); await sleep(300);
    let threw = null;
    try { open(); } catch (e) { threw = String(e); }
    await sleep(800);
    const shown = ['#slot-menu', '#mod-popover', '#arcane-popover', '#rank-popover', '#dd-popover']
      .map(sel => document.querySelector(sel))
      .filter(el => el && !el.hidden && el.getBoundingClientRect().width > 0);
    const rects = shown.map(el => el.getBoundingClientRect());
    popovers.push({
      name, threw,
      opened: rects.length > 0,
      left: rects.length ? Math.round(Math.min(...rects.map(b => b.left))) : null,
      right: rects.length ? Math.round(Math.max(...rects.map(b => b.right))) : null,
      scrollW: document.documentElement.scrollWidth,
    });
  }
  closePopovers(); await sleep(250);

  return {
      ...out,
      popovers,
      vw,
      // The page's own sideways scroll — the symptom a reader actually feels.
      scrollW: document.documentElement.scrollWidth,
      slotsRight: Math.round(widest('#mod-slots .slot')),
      barsRight: Math.round(widest('.preset-bar, .pbar, #build-bar, #scenario-bar')),
      cols: getComputedStyle(document.getElementById('mod-slots')).gridTemplateColumns,
      narrowestName: names.length ? Math.min(...names) : 0,
      // WHICH SLOT IS WHICH, read in DOM order. The grid is two tracks wide,
      // so nothing on screen said whether "slot 5" was the third row's left
      // cell or the first column's fifth — and slot order is not cosmetic,
      // elements combine in it.
      slotNos: [...document.querySelectorAll('#mod-slots .slot .slotno')]
        .map((e) => e.textContent.trim()).join(','),
      // THE TOPBAR'S BUDGET, and it is geometry rather than a style opinion:
      // at 360px an unmanaged bar wraps to two rows and squeezes the weapon
      // SEARCH — the site's own navigation — to 29px, which is what the phone
      // menu exists to fix. So this measures the two halves of that claim.
      //
      // ONE: nothing was DELETED to make the bar fit.
      // Every destination and every control is REACHABLE at every width — on a
      // desktop straight off the bar, on a phone after one tap on the
      // hamburger. Reachable is measured, not asserted from a display rule: a
      // real box on screen, inside the viewport on both sides.
      // (No backticks in here: this comment lives inside a template literal.)
      ...(() => {
        // THE BAR CARRIES THE SITE'S PAGES, TWO GROUP MENUS AND THE ASK; every
        // other entry is one click away inside a menu. BAR is what is on the
        // desktop bar with nothing opened.
        const BAR = ['.topnav .tnav[data-nav="home"]', '.topnav .tnav[data-nav="benchmark"]',
                     '#community-toggle', '.sup-link', '#lang-select', '#tbmore-toggle'];
        // ALL: nothing was DELETED to make the bar fit — every destination and
        // every control is still REACHABLE at every width, which is the claim
        // this check has always existed to make. Only the number of clicks
        // moved. The group BUTTONS are not in it: they are containers, and at
        // 768px and below they are not drawn, because the phone menu already
        // holds what they would have opened.
        const ALL = ['.topnav .tnav[data-nav="home"]', '.topnav .tnav[data-nav="benchmark"]',
                     '.tbmenu-link[data-nav="compute"]', '.tbmenu-link[data-nav="contributors"]',
                     '.sup-link', '.gh-link', '.qq-link', '.dc-link',
                     '#lang-select', '#theme-toggle', '#compute-select'];
        const missing = (SEL) => SEL.filter((s) => {
          const el = document.querySelector(s);
          if (!el) return true;
          const b = el.getBoundingClientRect();
          return b.width < 1 || b.height < 1 || b.right > vw + 0.5 || b.left < -0.5;
        });
        const tog = document.querySelector('.menu-toggle');
        const more = document.querySelector('#tbmore-toggle');
        const comm = document.querySelector('#community-toggle');
        const closed = missing(BAR);
        const accountClosed = missing(['#account']);
        // REACHED IN ANY ONE STATE: the hamburger open (at 768px and below it
        // holds everything), then each group's menu open in turn (above it,
        // one menu at a time). Clicking a button that is not drawn is a no-op.
        if (tog) tog.click();
        const states = [missing(ALL)];
        if (comm) { comm.click(); states.push(missing(ALL)); comm.click(); }
        if (more) { more.click(); states.push(missing(ALL)); more.click(); }
        if (tog) tog.click();
        const opened = ALL.filter((s) => states.every((m) => m.includes(s)));
        return {
          missingClosed: closed, missingOpen: opened,
          accountClosed,
          toggleDisplay: tog ? getComputedStyle(tog).display : 'absent',
          moreDisplay: more ? getComputedStyle(more).display : 'absent',
        };
      })(),
      // TWO: what the room bought. The search is the thing the old bar was
      // taking from, so it is the thing that has to be measurably better.
      searchW: Math.round((document.querySelector('.wsearch') || { getBoundingClientRect: () => ({ width: 0 }) })
        .getBoundingClientRect().width),
    };
  })()`);

  const tag = `[${label} ${w}px]`;
  check(`${tag} the mod grid stays on screen`, r.slotsRight <= r.vw + 0.5,
    `rightmost slot edge ${r.slotsRight} vs viewport ${r.vw}`);
  check(`${tag} nothing else sticks out either`, r.barsRight <= r.vw + 0.5,
    `rightmost bar edge ${r.barsRight} vs viewport ${r.vw}`);
  check(`${tag} the page does not scroll sideways`, r.scrollW <= r.vw + 0.5,
    `scrollWidth ${r.scrollW} vs clientWidth ${r.vw}`);

  // …AND IT STILL DOES NOT ONCE SOMETHING IS OPEN. A popover is placed rather
  // than laid out, so it is the one thing on the page that can leave the
  // viewport without any container noticing.
  for (const p of r.popovers || []) {
    check(`${tag} the ${p.name} opens`, p.opened === true,
      p.threw ? `threw ${p.threw}` : JSON.stringify(p));
    if (!p.opened) continue;
    check(`${tag} ...inside the screen, so its buttons can be tapped`,
      p.right <= r.vw + 0.5 && p.left >= -0.5,
      `${p.left}..${p.right} vs viewport ${r.vw}`);
    check(`${tag} ...without widening the page under it`,
      p.scrollW <= r.vw + 0.5, `scrollWidth ${p.scrollW} vs ${r.vw}`);
  }
  // NOTHING IS LOST AT ANY WIDTH — the two destinations and the six controls
  // are all on screen and inside it, once the menu is open.
  check(`${tag} every topbar destination and control is reachable`,
    r.missingOpen.length === 0, `unreachable: ${r.missingOpen.join(", ") || "none"}`);
  check(`${tag} the account entry is visible without opening navigation`,
    r.accountClosed.length === 0, `unreachable: ${r.accountClosed.join(", ") || "none"}`);
  // The hamburger is the phone's, and only the phone's: above the breakpoint
  // the same eight sit on the bar itself with nothing to open.
  check(`${tag} the menu is ${w <= TOPMENU_MAX ? "how a narrow screen reaches them" : "not in the way"}`,
    (r.toggleDisplay !== "none") === (w <= TOPMENU_MAX), `toggle display ${r.toggleDisplay}`);
  // The `⋯` is the DESKTOP's overflow and only the desktop's: below the
  // breakpoint it is `display:contents` and its children join the phone menu
  // directly, so there would be nothing left for it to open.
  check(`${tag} the overflow is ${w <= TOPMENU_MAX ? "not a second menu on a narrow screen" : "the desktop's"}`,
    (r.moreDisplay !== "none") === (w > TOPMENU_MAX), `⋯ display ${r.moreDisplay}`);
  if (w > TOPMENU_MAX) {
    check(`${tag} ...and the bar itself shows what a reader acts on`,
      r.missingClosed.length === 0, `hidden until opened: ${r.missingClosed.join(", ")}`);
  }
  // What the room bought. The old bar wrapped to two rows and left the search
  // at 29px on a 360px screen; one button in place of eight is what fixes it,
  // so the search has to come back with real width rather than merely exist.
  check(`${tag} the weapon search gets the room back`, r.searchW >= 120,
    `${r.searchW}px`);
  // A column squeezed to nothing is not a fixed layout. 90px is about a dozen
  // characters — enough to tell two mods apart, which is the job.
  // A FINGER SCROLLS, IT DOES NOT DRAG THE FIGHT. Only where a finger is
  // possible, because a mouse has no scroll to lose.
  if (mobile) {
    check(`${tag} a swipe that starts on a body does NOT move the fight`,
      r.swipeMovedTheFight === false, `touch-action ${r.taDefault}`);
    check(`${tag} ...and the scene still lets the page scroll through it`,
      r.taDefault === "pan-y", String(r.taDefault));
    check(`${tag} ...with a mode for when a reader does mean to move one`,
      r.dragToggle === true && r.swipeMovedWhileOn === true,
      `toggle ${r.dragToggle}, moved ${r.swipeMovedWhileOn}, on ${r.taWhileOn}`);
  }
  check(`${tag} a mod name still has room to be a name`, r.narrowestName >= 90,
    `narrowest name column ${r.narrowestName}px (grid: ${r.cols})`);
  // …and the grid says which cell is which. It belongs in the geometry check
  // because it IS a geometry question: the number exists only because two
  // columns leave the reading order ambiguous, and it is asserted at every
  // width because the wrapping is what changes between them.
  check(`${tag} a riven's stat rows keep every control on screen`,
    r.rivenRows > 0 && r.rivenRight <= r.vw + 0.5, `${r.rivenRows} rows, right edge ${r.rivenRight} of ${r.vw}`);
  check(`${tag} every slot is numbered, 1..8 in reading order`,
    r.slotNos === "1,2,3,4,5,6,7,8", r.slotNos);
}

// ---- AND IT FITS IN EVERY LANGUAGE ------------------------------------
//
// A WIDTH IS A TEXT MEASUREMENT, so a check that fixes the language is
// measuring one translation. Taking the browser's — `zh-CN` on the machine this
// is written on — measures the SHORT labels: the module tab strip is five flex
// children with no wrap, 342px in Chinese and **474px in English** at a 360px
// screen, so the DOCUMENT goes 474 wide, the browser fits that into 360, every
// page shrinks to 76% and the right quarter goes off the edge — which is where
// a mod card keeps its ⋯.
//
// It is the PHONE widths only and the overflow facts only: the touch, menu and
// numbering assertions above do not depend on how long a word is, and doubling
// a 130-second check to cover them again would buy nothing.
//
// IT NAMES THE OFFENDER. "the document is 474 wide" is a symptom that took a
// sweep to trace; the deepest element that crosses the edge is the answer, and
// printing it is what turns the next failure into a one-line diagnosis.
for (const lang of ["en", "zh"]) {
  await app.setLang(lang, 13000);
  for (const w of [360, 390, 430]) {
    await send("Emulation.setDeviceMetricsOverride",
      { width: w, height: 800, deviceScaleFactor: 2, mobile: true });
    await send("Page.navigate", { url: BASE + "/weapons/Ocucor/builder" });
    await sleep(9000);
    const g = await evaluate(`(async () => {
      const sleep = (ms) => new Promise(r => setTimeout(r, ms));
      // A FULL build again: an empty slot is narrow and proves nothing.
      const pool = (META.weapons.find((x) => x.id === 'ocucor') || {}).mods || [];
      for (let i = 0; i < 8 && i < pool.length; i++) slots[i] = { mod: pool[i], pol: null, rank: null };
      renderMods(); await sleep(1200);
      const vw = document.documentElement.clientWidth;
      // THE DEEPEST offenders only — an ancestor is wide because a child is,
      // so listing both says the same thing twice and neither of them is it.
      const strip = [...document.querySelectorAll(".module-tabs")].find(el => el.clientWidth && el.querySelector(".mtab"));
      let lastTabFits = !!strip;
      if (strip && strip.scrollWidth > strip.clientWidth) {
        const x = strip.scrollLeft;
        strip.scrollLeft = strip.scrollWidth;
        const last = [...strip.querySelectorAll(".mtab")].filter(el => el.offsetWidth).pop()?.getBoundingClientRect();
        lastTabFits = !!last && last.left >= 0 && last.right <= Math.min(vw, strip.getBoundingClientRect().right) + 1;
        strip.scrollLeft = x;
      }
      const over = [];
      document.querySelectorAll('body *').forEach((el) => {
        const b = el.getBoundingClientRect();
        if (b.right <= vw + 0.5 || (b.width === 0 && b.height === 0)) return;
        const tabs = el.closest(".module-tabs");
        if (tabs && tabs !== el && getComputedStyle(tabs).overflowX === "auto" && tabs.getBoundingClientRect().right <= vw + 0.5) return;
        if ([...el.children].some((c) => c.getBoundingClientRect().right > vw + 0.5)) return;
        over.push(el.tagName.toLowerCase() + '.' + String(el.className || '').split(' ')[0]
          + ' ->' + Math.round(b.right) + ' "' + (el.textContent || '').trim().slice(0, 16) + '"');
      });
      return { vw, lastTabFits, scrollW: document.documentElement.scrollWidth,
               over: [...new Set(over)].slice(0, 4) };
    })()`);
    const tag = `[${lang} ${w}px]`;
    check(`${tag} the last module tab is reachable by scrolling its strip`, g.lastTabFits);
    check(`${tag} nothing crosses the right edge`, g.over.length === 0,
      g.over.join(" | "));
    check(`${tag} ...so the page does not scroll sideways`,
      g.scrollW <= g.vw + 0.5, `scrollWidth ${g.scrollW} vs ${g.vw}`);
    // …AND A LONG MOD NAME DOES NOT WIDEN THE CARD. `.mn` is `nowrap` with an
    // ellipsis, which LOOKS like it cannot push — and `overflow:hidden` does
    // not zero a block's min-content contribution, so the untruncated name was
    // the card's minimum width all along: measured on a real card, 198px
    // normally and 528px with a long name in it. A `1fr` track floors at
    // min-content, so the grid was as wide as its longest name wanted and the
    // card ran off a 360px screen.
    //
    // The name is INJECTED rather than hunted for in the roster: what breaks it
    // is a length, the roster's longest name today is not the longest one
    // tomorrow, and a check that depends on which mods happen to exist is a
    // check that goes quiet when the data moves.
    //
    // ONLY THE EIGHT MAIN SLOTS COULD SHOW IT, which is why it was reported as
    // "the arcanes and the evolutions are fine and so is the exilus": the
    // exilus grid is the same class with ONE usually-empty card, so its
    // min-content is a stub and its track never reaches the floor.
    const long = await evaluate(`(async () => {
      const sleep = (ms) => new Promise(r => setTimeout(r, ms));
      const g = document.getElementById('mod-slots');
      g.querySelectorAll('.slot .mn').forEach((el) => {
        el.textContent = '超长名称测试'.repeat(6) + ' a very long mod name indeed';
      });
      await sleep(300);
      const vw = document.documentElement.clientWidth;
      const over = [];
      document.querySelectorAll('#mod-slots, #mod-slots *').forEach((el) => {
        const b = el.getBoundingClientRect();
        if (b.right > vw + 0.5) over.push(String(el.className || el.id).split(' ')[0]
          + ' ->' + Math.round(b.right));
      });
      return { vw, scrollW: document.documentElement.scrollWidth,
               card: Math.round(g.querySelector('.slot').getBoundingClientRect().width),
               over: [...new Set(over)].slice(0, 3) };
    })()`);
    check(`${tag} a long mod name does not push the card off screen`,
      long.over.length === 0 && long.scrollW <= long.vw + 0.5,
      `card ${long.card} in ${long.vw}: ${long.over.join(" | ") || "scrollWidth " + long.scrollW}`);
  }
}

// ---- THE COMBAT RECORD IS READABLE ON A PHONE ----------------------------
//
// It was technically there and effectively not: a ten-column ledger with a
// 1080px minimum, scrolling sideways inside a 326px window, with the column the
// whole panel exists for — where the number came from — furthest off the right
// edge. Everything else this file measures is a page AT
// REST; this is the one block that is deliberately WIDER than any phone, so it
// is the one that has to be asked whether it changed shape.
//
// A ROW BECOMES A CARD below 720px, so the property is: the table fits, every
// stacked cell says what it is, and the calculation is on screen.
{
  const w = 390;
  await send("Emulation.setDeviceMetricsOverride",
    { width: w, height: 844, deviceScaleFactor: 2, mobile: true });
  await send("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 5 });
  // A REAL NAVIGATION, and then a WAIT. `openApp` here is opened with `boot: 0`
  // because every other block on this page drives the SPA through `route()`, so
  // `app.load`'s default wait is zero and the page-side body ran before the app
  // existed.
  await send("Page.navigate", { url: BASE + "/weapons/Laetum/simulator" });
  const rec = await evaluate(`(async () => {
    const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
    for (let i = 0; i < 60 && typeof sim === "undefined"; i++) await sleep(500);
    const o = { vw: document.documentElement.clientWidth };
    sim.duration = 8; sim.runs = 6;
    markScenarioDirty && markScenarioDirty();
    await sleep(400);
    document.getElementById('run-sim').click();
    // GENEROUS ON PURPOSE: this block runs last, after every other screen has
    // driven a browser, and a loaded machine turns a two-second simulation into
    // a failure that says "the record is not on the panel".
    for (let i = 0; i < 400 && !document.getElementById('rp-scrub'); i++) await sleep(500);
    o.ranSim = !!document.getElementById('rp-scrub');
    o.block = !!document.querySelector('.fold[data-fold="record"]');
    const btn = document.getElementById('rec-load');
    o.button = !!btn;
    if (btn) btn.click();
    for (let i = 0; i < 60 && !document.querySelector('table.rec-t'); i++) await sleep(300);
    await sleep(600);
    const tbl = document.querySelector('table.rec-t');
    o.table = !!tbl;
    if (!tbl) return o;
    o.tableW = Math.round(tbl.getBoundingClientRect().width);
    // NOTHING RUNS OFF THE RIGHT EDGE — not the table, not a cell inside it.
    const over = [];
    tbl.querySelectorAll('td').forEach((el) => {
      const b = el.getBoundingClientRect();
      if (b.right > o.vw + 0.5) over.push(el.className || 'td');
    });
    o.over = [...new Set(over)].slice(0, 3);
    o.scrollW = document.documentElement.scrollWidth;
    // …AND A STACKED CELL SAYS WHAT IT IS, or it is a number with no name.
    // DIRECT CHILDREN ONLY. The calculation cell now contains a nested table —
    // quantization's own grid — and a descendant selector counted its cells as
    // unlabelled row cells.
    const cells = [...tbl.querySelectorAll('tr.rec-dmg > td')];
    o.cells = cells.length;
    o.labelled = cells.filter((el) => el.dataset.label).length;
    // THE COLUMN THE PANEL EXISTS FOR is the one most easily left off-screen.
    const calc = tbl.querySelector('tr.rec-dmg .rec-calc');
    o.calcOnScreen = !!calc && calc.getBoundingClientRect().right <= o.vw + 0.5
      && calc.getBoundingClientRect().width > 0;
    return o;
  })()`);
  check("phone 390 the combat record is on the panel",
    rec.block === true && rec.button === true && rec.table === true,
    `ran=${rec.ranSim} block=${rec.block} button=${rec.button} table=${rec.table}`);
  check("phone 390 ...and it fits the screen",
    rec.tableW <= rec.vw + 0.5 && (rec.over || []).length === 0
      && rec.scrollW <= rec.vw + 0.5,
    `table ${rec.tableW} in ${rec.vw}, ${(rec.over || []).join(" | ") || "no cell over"}`);
  check("phone 390 ...every stacked cell says what it is",
    rec.cells > 0 && rec.labelled === rec.cells, `${rec.labelled} of ${rec.cells}`);
  check("phone 390 ...and the calculation is on screen, not off the right edge",
    rec.calcOnScreen === true);
}

await app.finish("the page fits every screen it was measured on, in both languages");
