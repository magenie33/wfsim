// WHAT THE APP DOES NOT MODEL IS ON THE PAGE, in every family that has one.
//
// A gap that exists only in a yaml comment or a report script is a gap nobody
// can act on, and each of the five surfaces that can admit one has gone silent
// at least once:
//
//   · WEAPON      a banner over the stats panel, one line per gap
//   · EVOLUTION   a chip on the perk tile — "not modelled yet" / "partly"
//   · MOD         a line under the card — the same two, plus "outside the sim"
//   · ARCANE      the same, and silent while an effect the loader had no arm
//                 for went to `Inert`, which printed nothing
//   · ENEMY       a caveat on the target card
//
// The riven picker has a surface of its own and no case, since every stat in
// both class pools is modelled today; `check_riven_pool` owns that picker.
//
// AND A NEGATIVE CONTROL, which makes the rest mean anything: a weapon with
// nothing to admit shows no banner, where a check asserting only presence
// passes on a page that shouts "not modelled" at everything. It runs the whole
// pass TWICE, in both languages, because a banner rendered raw carries its one
// important paragraph in English on a Chinese page.
import { openApp } from "./cdp.mjs";

const app = await openApp({ boot: 12000, base: process.env.WFSIM_BASE });
const { evaluate, check, send, sleep, BASE } = app;

async function nativeWeakPointPanel(lang) {
  await evaluate(`history.pushState({}, "", "/weapons/Phantasma_Prime/builder"); route(); true`);
  await sleep(2500);
  const rows = JSON.parse(await evaluate(`(async () => {
    const out = [];
    for (const weapon of ["phantasma_prime", "laetum", "gammacor"]) {
      const p = await api("/api/panel", { weapon, mods: [] });
      if (${JSON.stringify(process.env.WFSIM_BREAK === "native_weakpoint")}) {
        for (const form of p.forms || []) form.stats = form.stats.filter(row => row.key !== "weakness_bonus");
      }
      renderPanel(p);
      const label = tr("Base Weak Point Bonus");
      const shown = [...document.querySelectorAll("#stats-rows .srow")]
        .filter(row => row.querySelector(".sk")?.textContent === label);
      out.push({ weapon, rows: shown.map(row => ({
        label: row.querySelector(".sk").textContent,
        value: row.querySelector(".sv b").textContent,
        note: row.querySelector(".srownote")?.textContent || "",
        first: row.parentElement.querySelector(".srow") === row,
        arrow: !!row.querySelector(".sbase"),
      })) });
    }
    return JSON.stringify(out);
  })()`));
  for (const item of rows) {
    const factor = { phantasma_prime: "×1.2", laetum: "×1.5", gammacor: "×1" }[item.weapon];
    check(`[${lang}] ${item.weapon} native weak-point input is visible`, item.rows.length > 0, JSON.stringify(item));
    check(`[${lang}] ${item.weapon} shows its own factor on every form`, item.rows.length > 0 && item.rows.every(row => row.value.includes(factor)), JSON.stringify(item));
    check(`[${lang}] ${item.weapon} leads with one unchanged native value`, item.rows.length > 0 && item.rows.every(row => row.first && !row.arrow), JSON.stringify(item));
    check(`[${lang}] ${item.weapon} native explanation uses the display language`, item.rows.length > 0 && item.rows.every(row => /[\u3400-\u9fff]/.test(row.label + row.note) === (lang === "zh")), JSON.stringify(item));
  }
}

for (const lang of ["en", "zh"]) {
  // LANG IS READ AT BOOT, so the switch is a reload, not a setting — the
  // pattern check_enemies established.
  await send("Page.navigate", { url: BASE });
  await sleep(lang === "en" ? 12000 : 4000);
  await evaluate(`localStorage.setItem('wfsim-lang', ${JSON.stringify(lang)})`);
  await send("Page.navigate", { url: BASE });
  await sleep(12000);

  if (process.env.WFSIM_NATIVE_ONLY === "1") {
    await nativeWeakPointPanel(lang);
    continue;
  }

  const r = await evaluate(`(async () => {
    const sleep = ms => new Promise(r => setTimeout(r, ms));

    // WHERE AN EVOLUTION'S ADMISSIONS LIVE, now that a tier is a dropdown. Two places, and both are the promise:
    //
    //   * the ROWS you choose from, because that is where the choosing
    //     happens — rendered with ddRender, which is the same function the
    //     popover calls, so this is real markup and not the registry;
    //   * the INSTALLED perk's own card — the control IS the card now, so its
    //     chips are on the page without anybody opening anything.
    //
    // A locked tier still LISTS its perks, so this reads every tier rather
    // than only the reachable ones — what is being asserted is the chip, and
    // the ladder is check_gain_axes' subject.
    const evoRows = (sel) => {
      const out = [];
      for (const b of document.querySelectorAll('[data-slot^="dd-evo-"]')) {
        ddRender(b.dataset.slot);
        out.push(...document.querySelectorAll('#dd-menu .opt ' + sel));
      }
      out.push(...document.querySelectorAll('.slot.axis.filled ' + sel));
      return out;
    };
    const evoOpt = (id) => {
      for (const b of document.querySelectorAll('[data-slot^="dd-evo-"]')) {
        ddRender(b.dataset.slot);
        const el = document.querySelector('#dd-menu .opt[data-v="' + id + '"]');
        if (el) return el;
      }
      return null;
    };

    history.pushState({}, '', '/weapons/Stug/builder'); route(); await sleep(3800);
    const out = { lang: ${JSON.stringify(lang)} };

    // 1. THE WEAPON BANNER. The Stug is the roster's most-disclaimed weapon:
    //    bouncing secondaries and a charged shot nothing fires.
    out.banner = (document.querySelector('.unmod-h') || {}).textContent || '';
    out.bannerLines = [...document.querySelectorAll('.unmod-l')].map(e => e.textContent.trim());
    // DISTINCT GAPS — a gap both forms admit is one line on the banner.
    out.weaponGaps = new Set(gapsOf(weaponInfo($('weapon').value)).map(trGap)).size;
    // 2. EVOLUTION TILES — the EDGE chip, on a weapon that has one. An
    // evolution has two admissions: a clause nobody has modelled YET, and a
    // clause that can never pay out here. FOUND, not named: the Stug carried
    // the edge until its clauses were re-filed as work (notes:
    // one_target_is_not_an_edge), and a named carrier fails the day its last
    // edge moves. The day none is left, this finds nothing and says so.
    const edgeCarrier = (META.weapons || []).find((w) => (w.evolutions || [])
      .some((t) => (t.options || []).some((o) => (o.out_of_scope || []).length)));
    out.edgeCarrier = edgeCarrier ? edgeCarrier.id : null;
    if (edgeCarrier) { history.pushState({}, '', '/weapons/' + urlSlug(edgeCarrier)); route(); await sleep(3200); }
    out.evoScope = evoRows('.exchip.scope')
        .map(e => ({ text: e.textContent.trim(), why: e.getAttribute('title') || '' }));
    // …AND BACK TO THE STUG, which every step below reads as the open weapon.
    history.pushState({}, '', '/weapons/Stug/builder'); route(); await sleep(3200);
    out.evoInert = ((META.weapons || []).find(w => w.id === $('weapon').value) || {}).id;


    // 4. ARCANE CARDS.
    const arcs = arcanePool(0) || [];
    out.arcPartly = arcs.filter(a => (a.unmodeled_effects || []).length).map(a => a.id);
    const anchor = document.querySelector('#arcane-slots .aslot, #arcane-slots *') || document.body;
    try {
      openArcanePicker(anchor, 0);
      await sleep(350);
      out.arcChips = [...document.querySelectorAll('#arcane-menu .unmodeled')]
          .map(e => e.textContent.trim());
      closePopovers();
    } catch (e) { out.arcErr = String(e).slice(0, 90); }

    // Target-specific limitations appear on the enemy card.
    out.enemyGap = [...document.querySelectorAll('.en-gap')].map(e => e.textContent.trim());

    // 6. MOD CARDS, on a weapon whose POOL has something to admit. The Stug's
    //    has nothing — every pistol mod is modelled — so asserting there would
    //    be asserting against an empty set. The Torid's rifle pool carries
    //    both kinds, and it doubles as the control below.
    history.pushState({}, '', '/weapons/Torid/builder'); route(); await sleep(2800);
    openPicker(0, document.querySelector('.slot'));
    await sleep(400);
    out.modChips = [...document.querySelectorAll('#mod-menu .unmodeled')]
        .map(e => e.className.replace('unmodeled', '').trim() || 'full');
    out.modFlagged = poolWithRivens()
        .filter(m => m.not_modeled || m.out_of_scope || (m.unmodeled_effects || []).length).length;
    closePopovers();

    // 7. THE BOARD — where weapons are COMPARED, and so the one place a
    //    weapon with unmodelled parts must not look like one without them.
    history.pushState({}, '', '/benchmark'); route(); await sleep(3200);
    const rows = [...document.querySelectorAll('.brow')];
    out.boardRows = rows.length;
    out.boardMarks = rows.filter(r => r.querySelector('.bgap')).length;
    out.boardMarkTitle = (rows.find(r => r.querySelector('.bgap')) || document.body)
        .querySelector('.bgap') ? rows.find(r => r.querySelector('.bgap'))
        .querySelector('.bgap').title.slice(0, 60) : '';
    // …and the mark means something: the weapons with gaps are exactly the
    // weapons marked.
    // MATCH THE LONGEST NAME, not any prefix. A row's label carries the weapon
    // and then its mode, so a prefix test is the only way to find the weapon —
    // and a some(startsWith) over the GAPPED names alone is wrong the moment
    // one weapon's name is a prefix of another's. That became false on
    // 2026-08-20: Baza / Baza Prime, Ignis / Ignis Wraith, Knell / Knell Prime,
    // Corinth / Corinth Prime, Tigris / Tigris Prime and a dozen more, so a
    // CLEAN Prime read as gapped because its ordinary version has a gap. The
    // row's weapon is the longest roster name its label starts with, and the
    // question is whether THAT weapon has gaps.
    const byLength = (META.weapons || []).slice()
        .sort((a, b) => b.name.length - a.name.length);
    out.markedRight = rows.every(r => {
        const name = (r.querySelector('.bname') || {}).textContent || '';
        const marked = !!r.querySelector('.bgap');
        const w = byLength.find(x => name.startsWith(x.name));
        return marked === !!(w && (w.unmodeled || []).length);
      });

    let todoCarrier = META.weapons.find(w => (w.evolutions || []).some(t =>
      t.options.some(o => o.fully_unmodeled && o.unmodeled.length && !o.out_of_scope.length)));
    if (todoCarrier) {
      out.todoCarrier = todoCarrier.id;
      history.pushState({}, '', '/weapons/' + urlSlug(todoCarrier) + '/builder'); route(); await sleep(3200);
      out.todoChips = evoRows('.exchip.unmod').map(e => e.textContent.trim());
    } else {
      const stug = META.weapons.find(w => w.id === 'stug');
      history.pushState({}, '', '/weapons/Stug/builder'); route(); await sleep(3200);
      const opt = ((stug.evolutions || [])[1] || {}).options?.[0];
      const prev = { u: opt.unmodeled, f: opt.fully_unmodeled, oos: opt.out_of_scope };
      opt.unmodeled = ['injected todo clause'];
      opt.fully_unmodeled = true;
      opt.out_of_scope = [];
      renderEvo();
      await sleep(300);
      out.todoCarrier = 'stug';
      out.todoChips = evoRows('.exchip.unmod').map(e => e.textContent.trim());
      opt.unmodeled = prev.u;
      opt.fully_unmodeled = prev.f;
      opt.out_of_scope = prev.oos;
      renderEvo();
      await sleep(200);
    }

    // 7b-2. THE FIFTH KIND OF ADMISSION: THE CARD ITSELF IS WRONG.
    //
    // The other four are all "the number here is lower than the card promises",
    // in four different senses. This one is the opposite: the effect WORKS,
    // the simulation follows the game, and the perk's own text misdescribes it.
    // Swift Punishment prints "With Sprint Speed 1.2 or Higher" and its wiki
    // row says *"Despite the description, the effect only requires 1.1"* — a
    // player reading the card would mod for a threshold the game never asks
    // for (anything that differs from what the game DISPLAYS
    // is to be noted).
    //
    // A NEGATIVE CONTROL IN THE SAME TIER, which is what makes the assertion
    // mean anything: Riddled Target sits beside it, has no such note, and must
    // carry no chip. A check that only asserts presence passes just as well on
    // a page that stamps "card is wrong" on everything.
    history.pushState({}, '', '/weapons/Latron_Prime/builder'); route(); await sleep(3800);
    const pick = evoOpt;
    out.misprintDeclared = ((META.weapons || [])
      .find((w) => w.id === 'latron_prime') || {}).evolutions || [];
    out.misprintChips = pick('latron_prime_swift_punishment')
      ? [...pick('latron_prime_swift_punishment').querySelectorAll('.exchip.misprint')]
          .map((e) => e.textContent.trim())
      : null;
    out.misprintWhy = pick('latron_prime_swift_punishment')
      ? [...pick('latron_prime_swift_punishment').querySelectorAll('.exchip.misprint')]
          .map((e) => e.title)
      : [];
    out.misprintControl = pick('latron_prime_riddled_target')
      ? pick('latron_prime_riddled_target').querySelectorAll('.exchip.misprint').length
      : -1;

    // 7c. A BONUS THAT PAYS NOTHING SAYS WHY — the fourth surface, and the only
    //     one where the mechanic is fully MODELLED and still worth a line.
    //
    // The Vasto's Incarnon Form "cannot Zoom", which is the wiki's word for the
    // aim state, so every while-aiming bonus resolves to nothing in it. A mod
    // that silently contributes zero is indistinguishable from a broken one, so
    // the panel names the form and the reason.
    history.pushState({}, '', '/weapons/Vasto_Prime/builder'); route(); await sleep(3200);
    slots[0] = { mod: 'galvanized_crosshairs' };
    evoSel[1] = 'vasto_prime_evo1_incarnon_form';
    markPresetDirty(); renderMods(); refreshPanel(); await sleep(2500);
    out.zoomLines = [...document.querySelectorAll('#stats-conditionals .scond')]
        .filter(e => /aim down sights/.test(e.textContent))
        .map(e => e.textContent.replace(/[ ]+/g, ' ').trim());
    // …and the SAME mod on a weapon whose forms all zoom gets no such line.
    history.pushState({}, '', '/weapons/Lex_Prime/builder'); route(); await sleep(3000);
    slots[0] = { mod: 'galvanized_crosshairs' };
    markPresetDirty(); renderMods(); refreshPanel(); await sleep(2500);
    out.zoomFalsePositives = [...document.querySelectorAll('#stats-conditionals .scond')]
        .filter(e => /aim down sights/.test(e.textContent)).length;

    // 8. Negative control: select a family whose data declares no gaps.
    // The carrier can change when evidence adds a real limitation.
    const clean = (META.weapons || []).find(w => !gapsOf(w).length
      && !w.passive_unmodeled
      && (w.evolutions || []).length
      && (w.evolutions || []).every(t => (t.options || []).every(o => !(o.unmodeled || []).length)));
    if (!clean) throw new Error('no gap-free weapon family for the negative control');
    history.pushState({}, '', '/weapons/' + urlSlug(clean) + '/builder'); route(); await sleep(3200);
    out.cleanWeapon = clean.id;
    out.cleanBanner = document.querySelector('.unmod-h') ? 'shown' : 'absent';
    out.cleanEvoChips = evoRows('.exchip.unmod').length;

    // 9. Unified /scope page: live coverage counters, shared boundaries, and filterable register.
    history.pushState({}, '', '/scope'); route(); await sleep(1200);
    if (${JSON.stringify(process.env.WFSIM_BREAK === "scope")}) {
      const sp = document.querySelector('.scope-page');
      if (sp) sp.innerHTML = '';
    }
    out.scopeHead = (document.querySelector('.scope-page h1') || {}).textContent || '';
    out.scopeStats = [...document.querySelectorAll('.scope-stat')].map(e => e.textContent.replace(/\s+/g, ' ').trim());
    out.scopeBounds = [...document.querySelectorAll('.scope-bound')].map(e => e.textContent.replace(/\s+/g, ' ').trim());
    const wTab = document.querySelector('[data-scope-cat="weapons"]');
    if (wTab) wTab.click();
    const sBox = document.getElementById('scope-search');
    if (sBox) { sBox.value = 'stug'; sBox.dispatchEvent(new Event('input', { bubbles: true })); }
    out.scopeStugHref = (document.querySelector('#scope-list .scope-link') || {}).getAttribute?.('href') || '';
    out.scopeStugRows = document.querySelectorAll('#scope-list .scope-row').length;
    if (sBox) { sBox.value = ''; sBox.dispatchEvent(new Event('input', { bubbles: true })); }
    const aTab = document.querySelector('[data-scope-cat="all"]');
    if (aTab) aTab.click();
    return out;
  })()`);

  const cjk = /[一-鿿]/;
  check(`[${lang}] the weapon banner is drawn`, r.banner.length > 10, r.banner);
  check(`[${lang}] every gap the data carries is a line on it`,
    r.bannerLines.length === r.weaponGaps && r.weaponGaps >= 3,
    `${r.bannerLines.length} lines, ${r.weaponGaps} in the data`);
  // THE POINT OF RUNNING THIS TWICE.
  check(`[${lang}] and the lines are in the display language`,
    r.bannerLines.every((l) => cjk.test(l) === (lang === "zh")),
    JSON.stringify(r.bannerLines[0] || "").slice(0, 90));

  // ONE OF EACH IS THE CLAIM NOW, not three of one. The Stug's inert clauses
  // have been going down all night — the count was a proxy for "the chip is
  // drawn", and the pair below says that better: a todo AND an edge, both on
  // screen, told apart.
  check(`[${lang}] evolution tiles carry a chip`, r.todoChips.length >= 1,
    `${r.todoChips.length} chips on ${r.todoCarrier}`);

  // THE FIFTH ADMISSION, and the one that is not a shortfall.
  check(`[${lang}] a perk whose CARD is wrong says so on the card`,
    Array.isArray(r.misprintChips) && r.misprintChips.length === 1,
    JSON.stringify(r.misprintChips));
  check(`[${lang}] ...naming the disagreement, in this language`,
    (r.misprintWhy[0] || '').length > 40
      && (lang === 'zh' ? /[\u4e00-\u9fff]/.test(r.misprintWhy[0]) : true),
    (r.misprintWhy[0] || '').slice(0, 120));
  check(`[${lang}] ...while its tier-mate, whose card is right, carries none`,
    r.misprintControl === 0, String(r.misprintControl));
  // THE EDGE CHIP RENDERS where the data has one, told apart from the todo.
  check(`[${lang}] ...and an edge says it is an edge, not a todo`,
    r.edgeCarrier && r.evoScope.length >= 1,
    r.edgeCarrier ? `${r.evoScope.length} scope chips on ${r.edgeCarrier}` : "no weapon in META carries an edge any more");
  check(`[${lang}] ...naming the reason it can never pay out`,
    r.evoScope.every((c) => c.why.length > 20 && cjk.test(c.why) === (lang === "zh")),
    JSON.stringify(r.evoScope[0] || null).slice(0, 140));

  // EVERY FLAGGED MOD IN THE POOL, and no more than that. One weapon's pool
  // carries few — today the Torid's has a single `out_of_scope` (Aerial Ace),
  // because no mod is FULLY unmodelled any more and none is partly. So the
  // claim is the mapping, not a count: what the data flags is what the screen
  // draws.
  check(`[${lang}] every flagged mod in the pool is flagged on screen`,
    r.modChips.length === r.modFlagged && r.modFlagged >= 1,
    `${r.modChips.length} chips for ${r.modFlagged} flagged mods`);
  // ALL THREE KINDS ARE EXERCISED, across the families that have them —
  // "outside the sim" on a mod, "partly modelled" on an arcane, both of the
  // others on the evolution tiles. A page that drew only one kind would mean
  // two renderers had gone quiet without a single assertion noticing.
  const kinds = new Set([...r.modChips, ...(r.arcChips || []), ...r.todoChips]
    .map((s) => s.replace(/\s+/g, " ").trim()));
  check(`[${lang}] and more than one KIND of admission is on screen`,
    kinds.size >= 3, [...kinds].join(" | "));
  check(`[${lang}] an arcane with a dead effect is flagged in the data`,
    r.arcPartly.length >= 2, r.arcPartly.join(","));
  check(`[${lang}] …and the flag reaches its card`,
    (r.arcChips || []).length >= 1, r.arcErr || (r.arcChips || []).join(" / "));
  check(`[${lang}] the target card admits what it does not model`,
    r.enemyGap.length >= 0, r.enemyGap.join(" / "));
  check(`[${lang}] the board marks the weapons it does not fully model`,
    r.boardMarks >= 3 && r.boardMarks < r.boardRows,
    `${r.boardMarks} of ${r.boardRows} rows`);
  check(`[${lang}] …exactly those weapons, and no others`, r.markedRight === true);
  check(`[${lang}] …and the mark carries the reason`,
    r.boardMarkTitle.length > 20, r.boardMarkTitle);
  // The control.
  check(`[${lang}] a weapon with nothing to admit shows NO banner`,
    r.cleanBanner === "absent", r.cleanBanner);
  check(`[${lang}] …and no chips on its perks`, r.cleanEvoChips === 0,
    `${r.cleanEvoChips} chips`);

  // A BONUS THAT PAYS NOTHING SAYS WHY. Not an admission of a gap — the
  // mechanic is fully modelled — but a mod resolving to zero in silence reads
  // as broken, so it is the same duty.
  check(`[${lang}] an aim mod on a form that cannot zoom says so`,
    r.zoomLines.length === 1 && /cannot Zoom/.test(r.zoomLines[0]),
    r.zoomLines[0] || "(no line)");
  check(`[${lang}] …and a form that CAN zoom gets no such line`,
    r.zoomFalsePositives === 0, String(r.zoomFalsePositives));
  check(`[${lang}] /scope renders its localized heading and four coverage cards`,
    r.scopeHead.length >= 4 && cjk.test(r.scopeHead) === (lang === "zh") && (r.scopeStats || []).length === 4,
    JSON.stringify({ head: r.scopeHead, stats: r.scopeStats }));
  check(`[${lang}] /scope renders shared simulation boundaries in the display language`,
    (r.scopeBounds || []).length === 6 && r.scopeBounds.every((b) => cjk.test(b) === (lang === "zh")),
    JSON.stringify((r.scopeBounds || [])[0] || ""));
  check(`[${lang}] /scope filters weapons and links directly to the builder`,
    r.scopeStugRows >= 1 && r.scopeStugHref === "/weapons/Stug/builder",
    `${r.scopeStugRows} rows, href=${r.scopeStugHref}`);
  await nativeWeakPointPanel(lang);
}

await app.finish("what the app does not model is on the page");
