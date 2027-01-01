// Report ids are captured before restoring a weapon canonicalizes its address.
let initialTaskReport = { path: location.pathname, measurement: new URLSearchParams(location.search).get("measurement"),
  optimization: new URLSearchParams(location.search).get("task-result"), analysis: location.search };
// ---- views: '/' = the weapon list (home); '/weapons/<Wiki_Name>' = the
// BUILD LIBRARY; '/weapons/<Wiki_Name>/builder' = the BUILDER;
// '/weapons/<Wiki_Name>/simulator' = the SIMULATOR (tests the
// current build); '/weapons/<Wiki_Name>/optimizer' = the OPTIMIZER — one
// tab per module (the page's three modules, "Simulator
// sits in the middle"). URLs mirror wiki page names
// (display name, spaces → '_'); an id appears only where that name is shared
// by two weapons — see `urlSlug`.
// The weapon <select> stays the internal source of truth; the home grid
// and the path just drive it.
// The path rules — `wikiWeaponName`, `wikiSlug`, `weaponSlug` — are the
// headless part's (`87-headless.js`), so a link a query returns is this one.
const urlSlug = (w) => weaponSlug(META.weapons || [], w);
const weaponPath = (id) => headlessWeaponPath(META.weapons || [], id);
function nav(path) {
  path = localizedAppPath(path);
  const moved = location.pathname + location.search + location.hash !== path;
  if (moved) history.pushState(null, "", path);
  const routed = route();
  // A NEW PAGE STARTS AT THE TOP.
  //
  // `pushState` does not touch the scroll position, so a click from halfway
  // down the home grid lands on a weapon page ALREADY scrolled into the middle
  // of a panel nobody chose — on every in-app link, since they all come here.
  //
  // ONLY ON A FORWARD MOVE, and only when the path actually changed. `route()`
  // is called on its own for a re-render — a language switch, a share import,
  // every check in `scripts/` — and jumping those to the top would throw away a
  // position the reader never left. BACK and FORWARD go through `popstate`,
  // which never reaches this line, so the browser's own restored position
  // stands and `history.scrollRestoration` is left alone.
  //
  // AFTER the `pushState`, never before. The entry being LEFT records its
  // scroll at the moment the new one is pushed, so scrolling first would file
  // "top of page" against the page the reader is about to come back to.
  //
  // `instant`, not the default `auto`: `auto` defers to CSS, and a smooth
  // scroll from the bottom of a 500-weapon grid is an animation nobody asked
  // for on top of a navigation.
  if (moved) window.scrollTo({ top: 0, left: 0, behavior: "instant" });
  return routed;
}
/// THE SERVED TITLE STAYS while the reader is still on the page it was served
/// for. The SPA fallback's canonical is "/", so every other address it answers
/// takes the app's own title, and so does every page after the first.
const SERVED_PATH = (() => {
  try { return new URL(document.querySelector('link[rel="canonical"]').href).pathname; } catch (_) { return null; }
})();
const SERVED_LANG = urlLocaleOf(SERVED_PATH || "") || "en";
let servedTitleLeft = false;
function servedTitleKept() {
  if (!servedTitleLeft && LANG === SERVED_LANG && location.pathname === SERVED_PATH) return true;
  servedTitleLeft = true;
  return false;
}
let routeGen = 0;
extReady.then(() => {
  if (!bootRouted) return;
  if (!Object.keys(EXT.pages).length && !Object.keys(EXT.hooks).length && !Object.keys(EXT.strings).length) return;
  if (typeof renderAccountEntry === "function") renderAccountEntry();
  if (typeof renderPartners === "function") renderPartners();
  if (!$("support-page")?.hidden && typeof renderSupport === "function") renderSupport();
});
async function route() {
  // BOOT DRAWS THE FIRST PAGE, from whatever address a redirect left by then.
  if (!bootRouted) return;
  const gen = ++routeGen;
  normalizeUserProfileAddress();
  setAccountPanel(false, false);
  if (typeof closeUserTaskPanel === "function") closeUserTaskPanel(false);
  closeProfileWeaponPicker(false);
  $("riven-quick-edit")?.close();
  closeArenaEditor(false);
  if (typeof closeEntityDrawer === "function") closeEntityDrawer(false);
  libraryBeforeRoute();
  normalizeLibraryAddress();
  normalizeWarframeLibraryAddress();
  leaveStartEdit();
  // A RIVEN APPRAISAL'S LINK (81-appraisal.js) becomes its weapon's optimizer.
  const appraiseCode = location.pathname.match(/^\/appraise\/([A-Za-z0-9]{3,12})\/?$/);
  if (appraiseCode) { await openAppraisal(appraiseCode[1], new URLSearchParams(location.search).has("freeze")); return; }
  if (/^\/nona\/help\/card\/?$/.test(location.pathname)) {
    document.body.classList.add("on-card");
    document.documentElement.dataset.theme = "light";
    await renderNonaHelpCard(new URLSearchParams(location.search).get("topic"));
    return;
  }
  // THE CONTRIBUTORS' LONG IMAGE (45-card-page.js), a card of no weapon.
  if (/^\/contributors\/card\/?$/.test(location.pathname)) {
    document.body.classList.add("on-card");
    document.documentElement.dataset.theme = "light";
    await renderContributorsCard();
    return;
  }
  // A SHARED LINK is answered before anything else on the page is drawn for
  // it, and the query is stripped afterwards so a refresh does not import the
  // same preview a second time. The reader saves a copy explicitly.
  const shared = SHARE_ENABLED && new URLSearchParams(location.search).get(SHARE_PARAM);
  // A LINK POSTED WHILE SHARING WAS ON still has to open something. The query
  // is stripped either way, so a refresh cannot retry it; with sharing off the
  // visitor gets the weapon's own page and a line saying why, which is a page
  // rather than a blank.
  if (!SHARE_ENABLED && new URLSearchParams(location.search).get(SHARE_PARAM)) {
    history.replaceState(null, "", location.pathname);
    setTimeout(() => presetToast(tr("sharing is off for now — this link opened the weapon instead")), 900);
  }
  if (shared) {
    history.replaceState(null, "", location.pathname);
    // DRAW THE PAGE FIRST, then land the payload into it. Returning here
    // instead left the visitor on the home grid staring at nothing until they
    // refreshed: `importShare` fills the editor in, but which module is
    // VISIBLE is this function's job and it had been skipped. The query is
    // already stripped, so this re-entry takes the ordinary path.
    const expected = routeGen + 1;
    await route();
    if (routeGen === expected) await importShare(shared, true);
    return;
  }
  // …AND A SHORT ONE, whose id boot already took off the address. The page is
  // drawn first on the same terms; the build lands when the store answers.
  if (SHARE_ENABLED && SHORT_SHARE_ID) {
    const id = SHORT_SHARE_ID, sig = SHORT_SHARE_SIG;
    SHORT_SHARE_ID = SHORT_SHARE_SIG = null;
    const expected = routeGen + 1;
    const drawn = route();
    shortShareCode(id).then(async (code) => {
      await drawn;
      if (routeGen !== expected) return;
      if (!code) { presetToast(tr("that share link could not be found")); return; }
      if (await importShare(code, true)) {
        incomingShare = { preset: activePreset, key: prepareShare().key,
          url: SHARE_ORIGIN + weaponPath(presetWeapon()) + "/s/" + id + (sig ? "/" + sig : "") };
        if (sig) showShareBy(id, sig);
      }
    });
    return;
  }
  // `/support` is a page of the SHELL, not a fourth module and not a weapon's
  // tab: it belongs to no weapon, so it sits beside the home grid rather than
  // under /weapons/<name>.
  const lp = urlLocalePrefix(location.pathname);
  const appPath = stripLocalePrefix(location.pathname);
  const support = /^\/support\/?$/.test(appPath);
  const bench = /^\/benchmark\/?$/.test(appPath);
  const dl = /^\/download\/?$/.test(appPath);
  // `/utility/<tab>` — live state, reminders and the game dictionary.
  // Bare `/utility` is its first tab.
  const utilRoute = appPath.match(/^\/utility(?:\/([a-z]+))?\/?$/);
  const util = utilRoute && UTILITY_TABS.some(([t]) => t === (utilRoute[1] || UTILITY_TABS[0][0]))
    ? (utilRoute[1] || UTILITY_TABS[0][0]) : null;
  if (util && !utilRoute[1]) history.replaceState(history.state, "", `${lp}/utility/${util}`);
  // `/login`, `/signup`, `/reset`, `/account` — the account's pages, which
  // belong to no weapon (`17-account.js`) — and any page an extension mounts.
  let authKind = authKindOf(appPath);
  // `/warframes/<Wiki_Name>` — the Warframe builder, a page of its own that
  // belongs to no weapon. Matched by id or by the wiki name, like a weapon.
  const wfRoute = appPath.match(/^\/warframes\/([^/]+?)(?:\/(?:builder|build-library|exalted|simulator))?\/?$/);
  const wfSlug = wfRoute && decodeURIComponent(wfRoute[1]).trim().toLowerCase().replace(/[\s-]+/g, "_");
  const wfHit = wfSlug && wfFrames().find((f) =>
    f.id === wfSlug || (f.name_en || f.name).toLowerCase().replace(/[\s-]+/g, "_") === wfSlug ||
    f.name.toLowerCase().replace(/[\s-]+/g, "_") === wfSlug) || null;
  const opRoute = /^\/operator\/?$/.test(appPath);
  // `/companions/<Name>` — a companion host, the layer between a robotic weapon
  // and the Warframe that owns it.
  const compRoute = appPath.match(/^\/companions\/([^/]+?)(?:\/builder)?\/?$/);
  const compSlug = compRoute && decodeURIComponent(compRoute[1]).trim().toLowerCase().replace(/[\s-]+/g, "_");
  const compHit = compSlug && compHosts().find((c) =>
    c.id === companionId(compSlug) || (c.name_en || c.name).toLowerCase().replace(/[\s-]+/g, "_") === compSlug
      || c.name.toLowerCase().replace(/[\s-]+/g, "_") === compSlug) || null;
  if (compHit && compSlug === COMP_LEGACY_ID) history.replaceState(history.state, "",
    lp + companionPath(compHit) + (/\/builder\/?$/.test(appPath) ? "/builder" : "") + location.search + location.hash);
  // `/mods`, `/mods/<Wiki_Name>`, `/arcanes`, `/arcanes/<Wiki_Name>` — in-site
  // entity catalog and standalone detail pages.
  const entMatch = appPath.match(/^\/(mods|arcanes)(?:\/([^/]+))?\/?$/);
  let entRoute = null;
  if (entMatch) {
    const kind = entMatch[1] === "mods" ? "mod" : "arcane";
    if (!entMatch[2]) {
      entRoute = { kind, index: true, entity: null };
    } else {
      let rawSlug = entMatch[2];
      try { rawSlug = decodeURIComponent(rawSlug); } catch (_) {}
      const ent = await resolveEntity(kind, rawSlug, true);
      if (gen !== routeGen) return;
      if (ent) entRoute = { kind, index: false, entity: ent };
    }
  }
  // `/<name>` — a category the builder does not hold yet (`holds: placeholder`).
  const stub = entRoute ? null : placeholderSlots().find((sl) => appPath.replace(/\/$/, "").toLowerCase() === placeholderPath(sl)) || null;
  const m = (support || bench || dl || util || wfHit || opRoute || compHit || entRoute || stub || authKind) ? null : appPath.match(/^\/weapons\/([^/]+?)(\/builder|\/build-library|\/simulator|\/optimizer|\/rivens|\/riven-analyst|\/enemies|\/benchmark|\/card)?\/?$/);
  const w = m && headlessWeaponAt(META.weapons || [], m[1]);
  // Only paths unmatched by built-in routes wait for extension page mounting.
  if (!extSettled && appPath !== "/" && !support && !bench && !dl && !util && !wfHit && !opRoute && !compHit && !entRoute && !stub && !w && !authKind) {
    await extReady;
    if (gen !== routeGen) return;
    authKind = authKindOf(appPath);
  }
  // The active module: "" = builder, "simulator", "optimizer".
  const mod = w ? (m[2] === "/builder" ? "" : m[2] ? m[2].slice(1) : "build-library") : "";
  beginPageTiming();
  releaseBoardCache(w ? w.id : null);
  if (w) {
    const path = lp + weaponPath(w.id) + (mod === "build-library" ? "" : "/" + (mod || "builder"));
    if (location.pathname !== path) history.replaceState(history.state, "", path + location.search + location.hash);
  } else if (entRoute && !entRoute.index) {
    const path = lp + entRoute.entity.path;
    if (location.pathname !== path) history.replaceState(history.state, "", path + location.search + location.hash);
  }
  // WHICH PAGE, as a kind and never an address: one point per kind per load.
  const viewKind = w ? `weapon_${(mod || "builder").replace(/-/g, "_")}` : support ? "support" : bench ? "benchmark"
    : dl ? "download" : util ? `utility_${util}` : wfHit ? "warframe" : opRoute ? "operator"
    : compHit ? "companion" : entRoute ? (entRoute.index ? `${entRoute.kind}s` : entRoute.kind) : stub ? "placeholder" : authKind ? authView(authKind) : "home";
  pageTiming.kind = viewKind;
  track("app.view", viewKind);
  if (w && mod !== "card") track("view.weapon", w.id);
  else if (wfHit && wfHit.id !== "prototype") track("view.warframe", wfHit.id);
  else if (compHit && !compHit.prototype_scope) track("view.companion", compHit.id);
  else if (entRoute && !entRoute.index && entRoute.entity && /^[a-z0-9_]{1,64}$/.test(entRoute.entity.id)) {
    if (entRoute.kind === "mod") track("view.mod", entRoute.entity.id);
    else if (entRoute.kind === "arcane") track("view.arcane", entRoute.entity.id);
  }
  // WHICH WAY IN, where the link that led here names it (`?from=`): said once,
  // then taken off the address so a copied link does not carry it on.
  const door = new URLSearchParams(location.search).get("from");
  if (door !== null) {
    if (/^[a-z_]{1,24}$/.test(door)) track("door.open", door);
    const u = new URL(location.href);
    u.searchParams.delete("from");
    history.replaceState(history.state, "", u.pathname + u.search + u.hash);
  }
  document.body.classList.toggle("on-home", !w && !support && !bench && !dl && !util && !wfHit && !opRoute && !compHit && !entRoute && !stub && !authKind);
  document.body.classList.toggle("on-auth", !!authKind);
  $("auth-page").hidden = !authKind;
  document.body.classList.toggle("on-warframe", !!wfHit);
  document.body.classList.toggle("on-operator", opRoute);
  document.body.classList.toggle("on-companion", !!compHit);
  document.body.classList.toggle("on-entity", !!entRoute);
  $("warframe-page").hidden = !wfHit;
  $("operator-page").hidden = !opRoute;
  $("companion-page").hidden = !compHit;
  $("entity-page").hidden = !entRoute;
  $("slot-page").hidden = !stub;
  document.body.classList.toggle("on-support", support);
  document.body.classList.toggle("on-benchmark", bench);
  document.body.classList.toggle("on-download", dl);
  document.body.classList.toggle("on-simulator", mod === "simulator");
  document.body.classList.toggle("on-optimizer", mod === "optimizer");
  document.body.classList.toggle("on-rivens", mod === "rivens");
  document.body.classList.toggle("on-ranalyst", mod === "riven-analyst");
  // THE LONG IMAGE is the page and nothing else, in the light theme whatever
  // the reader's choice: a chat shows it on either background.
  document.body.classList.toggle("on-card", mod === "card");
  if (mod === "card") document.documentElement.dataset.theme = "light";
  document.body.classList.toggle("on-enemies", mod === "enemies");
  // THE WEAPON'S OWN BOARD, and NOT `on-benchmark`: that class already
  // means the site-wide ranking page, and one class with two meanings is
  // two pages hiding each other's blocks.
  document.body.classList.toggle("on-wbench", mod === "benchmark");
  document.body.classList.toggle("on-build-library", mod === "build-library");
  libraryLeaving(mod);
  // THE BODY THIS DOCUMENT DID NOT SHIP, before anything draws into it. The
  // four pages below are the ones a document carries only when it IS one of
  // them (`11-page-bodies.js`), and the route runs again once the file lands —
  // `ensurePageBodies` answers null the second time, so it cannot loop.
  if (w || wfHit || opRoute || compHit || entRoute || stub) {
    const cardsAsk = ensureI18nCards();
    if (cardsAsk) {
      cardsAsk.then(() => {
        if (routeGen !== gen) return;
        if (w) {
          if (mod !== "build-library" && weaponEditorReady && $("weapon").value === w.id) {
            renderMods(); renderArcanes(); renderEvo();
          }
        } else if (wfHit) {
          if (WFCAT && wf && wf.frame === wfHit.id) renderWarframe();
        } else if (opRoute) {
          if (WFCAT && op) renderOperator();
        } else if (compHit) {
          if (WFCAT && comp && comp.companion === compHit.id) renderCompanion();
        } else if (entRoute) {
          invalidateEntityIndex();
          showEntityPage(entRoute);
        } else if (stub) {
          renderPlaceholder(stub);
        }
      });
    }
  }
  const away = dl ? "download-page" : support ? "support-page"
    : bench ? "bench-page" : null;
  if (away) {
    const ask = ensurePageBodies(away);
    if (ask) ask.then(() => { if (gen === routeGen) route(); });
  }
  $("home-page").hidden = !!w || support || bench || dl || util || !!wfHit || opRoute || !!compHit || !!entRoute || !!stub || !!authKind;
  placeHomeSearch();
  $("support-page").hidden = !support;
  $("bench-page").hidden = !bench;
  $("download-page").hidden = !dl;
  $("utility-page").hidden = !util;
  if (!util) clearUtilityPanel();
  // The nav says where you are. `data-nav` rather than a path compare: the
  // roster lives at "/" and a path compare there matches every page.
  const here = bench ? "benchmark" : util ? "utility" : authKind === "recommendations" ? "recommendations" : authKind === "compute" ? "compute" : (!w && !support && !dl && !wfHit && !opRoute && !compHit && !entRoute && !stub && !authKind) ? "home" : "";
  document.querySelectorAll(".tnav").forEach((a) => {
    a.classList.toggle("sel", a.dataset.nav === here);
  });
  // …AND THE COMMUNITY'S MENU, on any of its own pages.
  const community = $("community-toggle");
  if (community) community.classList.toggle("sel", ["compute", "contributors", "clan", "community_projects"].includes(authKind));
  const workspace = document.querySelector(".config-page");
  workspace.hidden = !w;
  if (!w) workspace.removeAttribute("data-route-pending");
  if (typeof renderPartners === "function") renderPartners();
  const modName = { "build-library": "Build Library", simulator: "Simulator", optimizer: "Optimizer", rivens: "Rivens", "riven-analyst": "Riven Analyst", enemies: "Enemies", benchmark: "Benchmark" }[mod];
  const modTitle = modName ? ` · ${tr(modName)}` : "";
  // A TITLE CARRIES THE SEARCH TERMS, not the headline: nobody looks for
  // "Simulacrum Prime", and the tab/result/share-card is the one place that
  // has to be found rather than enjoyed. ONE SHAPE, "<subject> — <what it
  // is> | WFSim"; the document a crawler was served keeps its own, the
  // bilingual title the site build wrote, because Google indexes the title
  // it rendered, not the one it fetched (docs/UI.md §Page titles).
  const what = { w: tr("Warframe build & DPS"), wf: tr("Warframe build"), comp: tr("Companion"), mod: tr("Warframe Mod"), arcane: tr("Warframe Arcane") };
  const title = authKind ? `${tr({ oauth: "Connected apps & access tokens", login: "Sign in", signup: "Create an account", reset: "Reset your password",
    account: "Account settings", sync: "Cloud sync", compute: "Compute together",
    contributors: "Contributors", honours: "Honours", community_projects: "Community Projects", clan: "Clan", notifications: "Notifications", recommendations: "My recommendations", scope: "Modelling scope" }[authKind] || (EXT.pages[authKind] || {}).title || "")} | WFSim`
    : support ? `${tr("Support WFSim")}`
    : dl ? `${tr("Download WFSim for Windows, Mac and Linux")}`
    : bench ? `${tr("Benchmark")} | WFSim`
    : util ? `${tr(utilityTitle(util))} | WFSim`
    : wfHit ? `${wfHit.name} — ${what.wf} | WFSim`
    : compHit ? `${compHit.name} — ${what.comp} | WFSim`
    : opRoute ? `${tr("Operator")} | WFSim`
    : entRoute ? (entRoute.index ? `${tr(entRoute.kind === "mod" ? "Mods" : "Arcanes")} | WFSim` : `${entRoute.entity.name} — ${what[entRoute.kind]} | WFSim`)
    : stub ? `${tr(stub.name)} | WFSim`
    : w ? `${weaponEntryName(w)}${modTitle} — ${what.w} | WFSim` : `WFSim — ${tr("Warframe Builder, Simulator & Optimizer")}`;
  if (!servedTitleKept()) document.title = title;
  trailPush();
  // A REMINDER IS WATCHED FROM EVERY PAGE, not only from /utility.
  reminderWatch();
  // The top bar's "Sign in" carries this page as where to come back to.
  renderAccountEntry();
  if (wfHit || compHit || opRoute) {
    const page = $(wfHit ? "warframe-page" : compHit ? "companion-page" : "operator-page");
    if (!await ensureWarframeCatalog(page, route, wfHit?.name || compHit?.name || tr("Operator"))) return;
  }
  if (wfHit) {
    showWarframe(wfHit.id);
    renderWarframeLibrary();
    if (gen !== routeGen) return;
  } else if (compHit) {
    showCompanion(compHit.id);
    renderCompanionLibrary();
    if (gen !== routeGen) return;
  } else if (opRoute) {
    showOperator();
    if (gen !== routeGen) return;
  } else if (entRoute) {
    await showEntityPage(entRoute);
    if (gen !== routeGen) return;
  } else if (stub) {
    renderPlaceholder(stub);
  } else if (authKind) {
    authArrive();
    renderAuthPage(authKind);
  } else if (support) {
    renderSupport();
  } else if (dl) {
    renderDownloadPage();
  } else if (util) {
    showUtility(util);
  } else if (bench) {
    // THE ONLY SURFACE THAT RANKS ACROSS WEAPONS, and therefore the only one
    // that needs every weapon's rows. It draws first with whatever is in hand
    // and redraws when the rest lands, so the page is never a spinner.
    renderPartners();
    showBenchBoard();
  } else if (w) {
    // The destination owns the screen before its board or editor is ready.
    // Keep the old editor state intact for its pending saves, but never show it.
    const pending = !weaponEditorReady || $("weapon").value !== w.id
      || boardRequestedRulers(w.id).some(b => !boardHasCell(w.id, b));
    if (pending) {
      workspace.dataset.routePending = w.id;
      renderWeaponIdentity(w, mod);
      renderModuleTabs(mod, w.id);
      const doc = $("doc");
      if (decodeURIComponent(doc.dataset.url || "") !== decodeURIComponent(weaponPath(w.id)) || doc.libraryRows) doc.hidden = true;
      $("weapon-route-status").innerHTML = `${loadingHtml()}<div class="w-skel" aria-hidden="true"><div class="w-skel-bar"></div><div class="w-skel-card"><span class="w-skel-line w-skel-h"></span><span class="w-skel-line"></span><span class="w-skel-line w-skel-short"></span></div><div class="w-skel-card"><span class="w-skel-line w-skel-h"></span><span class="w-skel-line"></span></div></div>`;
      $("weapon-route-status").hidden = false;
    }
    if (mod === "build-library") {
      // A cold library only needs the equipment catalog and published rows.
      if ($("weapon").value !== w.id) {
        flushPresetSaves();
        clearTimeout(panelTimer);
        panelGeneration++;
        panelKey = null;
        weaponEditorReady = false;
        activePreset = null;
        activeScenario = null;
        $("weapon").value = w.id;
      }
      if (!weaponEditorReady) currentPool = weaponModPool(w);
      workspace.removeAttribute("data-route-pending");
      $("weapon-route-status").hidden = true;
      const state = boardFileState(w.id);
      state.preview = ruler => {
        if (gen === routeGen && libraryActive && finder.b === ruler) refreshLibraryRows();
      };
      renderWeaponIdentity(w, mod);
      renderModuleTabs(mod, w.id);
      const board = loadWeaponBoard(w.id);
      renderBuildLibrary();
      const complete = board.then(() => {
        if (gen === routeGen) refreshLibraryRows();
      });
      refreshExecutionDock();
      renderQuickCalc();
      renderJump();
      markPageUsable(gen);
      // Navigation callers can use the complete selection; the cold shell is already usable.
      if (window.__wfsimReady) await complete;
      return;
    }
    const board = loadWeaponBoard(w.id);
    if (pending && !document.hidden) {
      // Yield a paint even when the board is already cached.
      await new Promise(resolve => {
        const fallback = setTimeout(resolve, 100);
        requestAnimationFrame(() => { clearTimeout(fallback); setTimeout(resolve, 0); });
      });
    }
    await board;
    if (gen !== routeGen) return;
    // `?mode=` — HOW the linked build is played, carried by the link that made
    // it. A board row is a weapon AND a mode ("Burston Prime, base form"), so a
    // link that dropped the second half landed on a page measuring something
    // else.
    //
    // The QUERY, not a path segment: the path mirrors the wiki's page name and
    // its next segment is already the module (`/simulator`), so a mode there
    // would be a third meaning for one slot.
    //
    // READ BEFORE THE SWITCH. Loading a weapon restores its preset, and that
    // rewrites the address to the weapon's plain path — so by the time the
    // weapon is on screen the query is already gone, and the mode with it.
    const measurement = new URLSearchParams(location.search).get("measurement")
      || (initialTaskReport?.path === location.pathname ? initialTaskReport.measurement : null);
    const optimizationId = new URLSearchParams(location.search).get("task-result")
      || (initialTaskReport?.path === location.pathname ? initialTaskReport.optimization : null);
    const analysisQuery = mod === "riven-analyst" ? (location.search || (initialTaskReport?.path === location.pathname ? initialTaskReport.analysis : "")) : "";
    initialTaskReport = null;
    const wantMode = new URLSearchParams(location.search).get("mode");
    // …AND THE CARD'S OWN QUESTION, for the same reason (45-card-page.js).
    const cardAsk = mod === "card" ? cardParams() : null;
    // WHICH RULER, from a board row. A row is a build AND the ruler it was
    // measured under; arriving with only the build gives you a number you
    // cannot reproduce, and arriving with neither gave you the FIRST ruler's
    // leader whichever board you clicked.
    const wantBench = new URLSearchParams(location.search).get("bench");
    const benchAddress = wantBench ? location.pathname + location.search + location.hash : null;
    // WHICH OF THE TWO LEADERS — see the link builder. Null when the link
    // predates the parameter, which means "whichever row leads".
    const rivenParam = new URLSearchParams(location.search).get("riven");
    const wantRiven = rivenParam === null ? null : rivenParam === "1";
    // THE ROWS BEFORE THE WEAPON, because everything below reads them
    // SYNCHRONOUSLY: `switchWeapon` builds this weapon's presets out of them
    // and `applyBenchLink` opens one BY NAME. A board that lands afterwards is
    // a deep link that opens the wrong build, which is what a board link exists
    // to stop. Awaited before the editor is shown.
    if (!weaponEditorReady || $("weapon").value !== w.id) {
      switchWeapon(w.id);
    }
    if (wantBench && !applyBenchLink(w, wantBench, wantMode, wantRiven)) {
      history.replaceState(history.state, "", benchAddress);
      workspace.dataset.routePending = w.id;
      const status = $("weapon-route-status");
      status.hidden = false;
      const failed = boardFileState(w.id).failed.has(wantBench);
      status.textContent = tr(failed ? "The board could not be reached." : "No build has been measured under these board conditions.");
      if (failed) {
        const retry = document.createElement("button");
        retry.className = "ghost-btn small"; retry.textContent = tr("Retry");
        retry.onclick = () => { boardFileState(w.id).failed.delete(wantBench); route(); };
        status.append(" ", retry);
      }
      markPageUsable(gen);
      return;
    }
    // A TASK THIS BROWSER COMPUTED (73-compute.js), opened from its list.
    const wantTask = new URLSearchParams(location.search).get("task");
    if (wantTask) {
      const opened = await openComputeTask(w, wantTask);
      if (gen !== routeGen) return;
      if (opened) history.replaceState(null, "", location.pathname);
    }
    if (wantMode && (w.modes || []).includes(wantMode)) {
      if (wantMode !== mode) {
        mode = wantMode;
        renderMode();
        renderMods();
        refreshPanel();
      }
      // ...and put it back on the address bar, which the restore just cleared.
      // Kept rather than stripped: the link has to survive a refresh and a
      // bookmark, and `renderMode` rewrites it when the visitor changes mode so
      // it never says something the page is not doing.
      if (new URLSearchParams(location.search).get("mode") !== wantMode) {
        const q = new URLSearchParams();
        if (wantBench) q.set("bench", wantBench);
        if (rivenParam !== null) q.set("riven", rivenParam);
        q.set("mode", wantMode);
        history.replaceState(null, "", `${location.pathname}?${q}`);
      }
    }
    renderWeaponIdentity(w, mod);
    renderModuleTabs(mod);
    // Arriving on the simulator: refresh its build summary (builder edits
    // don't re-render sim views while they are hidden). The SCENARIO is one
    // state shared with the optimizer, so each tab redraws its own copy of
    // those fields on arrival — the other tab may have moved them, and the
    // tabs are CSS-hidden rather than re-rendered.
    if (mod === "simulator") renderSim();
    if (mod === "simulator") {
      await openSimulationReport(w, measurement);
      if (gen !== routeGen) return;
    }
    if (mod === "optimizer") {
      renderOpt(); await openOptimizationReport(optimizationId);
      if (gen !== routeGen) return;
      await refreshOptimizerHistory(true);
      if (gen !== routeGen) return;
    } else optimizationReport = null;
    if (mod === "rivens") renderRivens();
    if (mod === "riven-analyst") { history.replaceState(history.state, "", localizedAppPath(weaponPath(w.id) + "/riven-analyst" + analysisQuery)); renderRivenAnalyst(); }
    else closeRivenAnalysisDialog(false);
    if (mod === "card") renderCardPage(w, cardAsk);
    if (mod === "enemies") renderEnemies();
    if (mod === "benchmark") renderWeaponBench();
    renderBuildLibrary();
    renderQuickCalc();
    workspace.removeAttribute("data-route-pending");
    $("weapon-route-status").hidden = true;
  } else {
    renderHome();
  }
  // LAST: the jump menu indexes whatever the page has just become, and which
  // blocks a module shows is decided above.
  refreshExecutionDock();
  if (document.body.classList.contains("on-simulator")) { renderSimBuffs(); renderScenarioEditorView(); }
  renderJump();
  markPageUsable(gen);
}

// The current module's path suffix — weapon switches (search, select,
// preset load) keep the visitor on the tab they are on.
const modSuffix = () => libraryModuleSuffix();
const weaponTabPath = (id, module) => localizedAppPath(weaponPath(id) + (module === "build-library" ? "" : "/" + (module || "builder")));
const weaponModPath = (id) => weaponTabPath(id, modSuffix());
const WEAPON_TABS = [["build-library", "Build Library"], ["", "Builder"], ["simulator", "Simulator"],
  ["optimizer", "Optimizer"], ["rivens", "Rivens"], ["riven-analyst", "Riven Analyst"], ["enemies", "Enemies"]];

// Module links follow the active weapon entry.
function renderModuleTabs(mod = modSuffix(), weapon = $("weapon").value) {
  $("module-tabs").innerHTML = WEAPON_TABS.map(([id, label]) => `<a class="mtab ${mod === id ? "sel" : ""}" href="${weaponTabPath(weapon, id)}">${tr(label)}</a>`).join("");
}

// WHAT AN ARCANE SEAT IS CALLED: the pool it draws, which is a weapon type or
// a Kitgun's own. "add Kitgun arcane" is the sentence, so the Kitgun label is
// singular here.
const ARC_POOL_LABEL = { primary: "Primary", secondary: "Secondary", melee: "Melee",
  kitgun: "Kitgun", zaw: "Zaw", archgun: "Arch-Gun" };

/// Hold redraws between pointerdown and click. The root survives refreshes.
/// A cancelled gesture or a release outside the control also drains the queue.
function filterPress(selector, refresh) {
  let active;
  function finish(press) {
    if (!press || press !== active) return;
    active = null;
    press.listeners.abort();
    clearTimeout(press.timer);
    if (press.pending) setTimeout(() => {
      if (press.button.isConnected) refresh();
    }, 0);
  }
  function start(event) {
    const button = event.target.closest(selector);
    if (!button || !event.isPrimary || event.button !== 0) return;
    finish(active);
    const press = active = { button, listeners: new AbortController() };
    const options = { capture: true, signal: press.listeners.signal };
    const release = e => {
      if (e.pointerId !== event.pointerId) return;
      if (e.type === "pointercancel") finish(press);
      else press.timer = setTimeout(() => finish(press), 400);
    };
    window.addEventListener("pointerup", release, options);
    window.addEventListener("pointercancel", release, options);
    window.addEventListener("blur", () => finish(press), { once: true, signal: options.signal });
    button.addEventListener("click", () => finish(press), options);
  }
  return { start, defer() {
    if (!active?.button.isConnected) return false;
    active.pending = true;
    return true;
  } };
}

/// Restore keyboard focus only to the same choice. A page may remove options.
function filterFocus(root, selector) {
  const old = document.activeElement;
  if (!root.contains(old) || !old.matches(selector)) return () => {};
  const keys = Object.entries(old.dataset);
  return () => {
    if (old.isConnected || document.activeElement !== document.body) return;
    const next = [...root.querySelectorAll(selector)].find(el =>
      el.tagName === old.tagName && keys.every(([k, v]) => el.dataset[k] === v));
    next?.focus({ preventScroll: true });
  };
}

/// Segments with optional counts keep the visible selection and button state together.
function segmentButton(label, selected, attrs, { count, disabled, hint } = {}) {
  const classes = [count == null ? "seg" : "", selected ? "on" : ""].filter(Boolean).join(" ");
  const title = hint ? ` title="${escHtml(hint)}"` : "";
  const total = count == null ? "" : `<em>${escHtml(count)}</em>`;
  return `<button type="button" class="${classes}" aria-pressed="${selected}" ${attrs}${disabled ? " disabled" : ""}${title}>${escHtml(label)}${total}</button>`;
}

/// THE FILTERS INSIDE ONE SLOT — the weapon type where the slot is not one, the
/// class, the tags — one state shape and one drawing, read by the home page's
/// sections and by the board, so a chip means the same thing on both pages.
const slotFilterNew = () => ({ type: "", cls: "", tags: [] });
const weaponClassKey = (w) => w.subtype || w.mod_class || "";
const weaponTagLabel = (id) => tr(((META && META.weapon_tags) || []).find((t) => t.id === id)?.name || id);
const slotFilterMatch = (st, w) => (!st.type || w.weapon_type === st.type)
  && (!st.cls || weaponClassKey(w) === st.cls)
  && st.tags.every((t) => (w.tags || []).includes(t));
const filterChip = (label, sel, attrs, n) => `<button type="button" class="bchip${sel ? " sel" : ""}" ${attrs}${sel == null ? "" : ` aria-pressed="${!!sel}"`}>${
  escHtml(label)}${n != null ? ` <span class="bcnt">${n}</span>` : ""}</button>`;
/// A ROW ONLY WHERE IT HAS A CHOICE TO OFFER: one type, one class or no tag in
/// the list is nothing to filter by, and a row of one chip reads as broken.
function slotFilterRows(ws, st) {
  const count = (f) => ws.filter(f).length;
  const chip = (label, sel, k, v, n) => filterChip(label, sel, `data-sf="${k}" data-v="${escHtml(v)}"`, n);
  const types = [...new Set(ws.map((w) => w.weapon_type).filter(Boolean))];
  const classes = [...new Set(ws.map(weaponClassKey).filter(Boolean))]
    .sort((a, b) => count((w) => weaponClassKey(w) === b) - count((w) => weaponClassKey(w) === a));
  const tags = ((META && META.weapon_tags) || []).map((t) => t.id)
    .filter((id) => ws.some((w) => (w.tags || []).includes(id)));
  const row = (label, body) => `<div class="slotf-row"><span class="slotf-lab">${escHtml(tr(label))}</span>${body}</div>`;
  return (types.length > 1 ? row("Type", chip(tr("All"), !st.type, "type", "")
      + types.map((t) => chip(tr(ARC_POOL_LABEL[t] || t), st.type === t, "type", t, count((w) => w.weapon_type === t))).join("")) : "")
    + (classes.length > 1 ? row("Class", chip(tr("All"), !st.cls, "cls", "")
      + classes.map((c) => chip(tr(c), st.cls === c, "cls", c, count((w) => weaponClassKey(w) === c))).join("")) : "")
    + (tags.length ? row("Tags", tags.map((t) => chip(weaponTagLabel(t), st.tags.includes(t), "tag", t,
      count((w) => (w.tags || []).includes(t)))).join("")) : "");
}
/// A CLICK ON ONE OF THOSE CHIPS: type and class are single choices a second
/// click clears; tags stack.
function slotFilterClick(st, el) {
  const k = el.dataset.sf, v = el.dataset.v;
  if (k === "tag") st.tags = st.tags.includes(v) ? st.tags.filter((t) => t !== v) : [...st.tags, v];
  else st[k] = st[k] === v ? "" : v;
}
/// A SEARCH MATCHES EITHER NAME: a reader on the Chinese page types "Braton" as
/// often as 布莱顿.
const nameMatches = (q, ...names) => !q || names.some((n) => n && String(n).toLowerCase().includes(q.trim().toLowerCase()));


/// Same-named weapons in different slots include the slot wherever chosen by name.
const weaponEntryName = (w) => headlessWeaponEntryName(META, w, tr);

/// WHAT THE HOME PAGE IS FILTERED BY, kept for the visit: one search across
/// every slot, the active vault slot, and each weapon slot's own chips.
const homeFilters = {};
let homeQuery = "";
let homeActiveSlot = null;
const homeVaultExpanded = {};
const HOME_VAULT_LIMIT = 12;
const HOME_VAULT_PRIMARY_MIN = 3;
/// A SLOT'S FILTERS START CLOSED ON HOME so the compact vault stays tight; a
/// reader's own toggle wins.
const homeOpen = {};
const homeFiltersOpen = (id) => homeOpen[id] ?? false;

function placeHomeSearch() {
  const search = $("wsearch-input")?.closest(".wsearch");
  const entry = $("home-search"), anchor = $("topbar-search-anchor");
  if (!search || !entry || !anchor) return;
  if (!$("home-page").hidden) {
    if (search.parentNode !== entry) entry.prepend(search);
  } else if (search.parentNode !== anchor.parentNode) anchor.after(search);
}
document.addEventListener("keydown", (event) => {
  if ($("home-page")?.hidden || event.key !== "/" || event.ctrlKey || event.altKey || event.metaKey || event.isComposing
    || event.target.closest?.("input,textarea,select,[contenteditable]")) return;
  event.preventDefault(); $("wsearch-input").focus();
});

function renderHome() {
  renderHomeFacts();
  renderHomeBench();
  renderPartners();
  renderHomeHot();
  const box = $("home-sections");
  if (!box) return;
  const tag = (t) => `<span class="tag">${escHtml(tr(t))}</span>`;
  // Warframe cards omit repetitive "Builder" pills; Companions keep their real kind.
  const frameCard = (f) => `<a class="wcard" href="${warframePath(f)}">
      ${imgTag(IMG(f.image), "wc-img")}
      <div class="wc-info"><div class="wc-name">${escHtml(f.name)}</div></div></a>`;
  const companionCard = (c) => {
    const kind = HOT_COMPANION_KIND[c.kind] || c.kind || "";
    return `<a class="wcard" href="${companionPath(c)}">
      ${imgTag(null, "wc-img")}
      <div class="wc-info"><div class="wc-name">${escHtml(tr(c.name))}</div>
      ${kind ? `<div class="wc-tags">${tag(kind)}</div>` : ""}</div></a>`;
  };
  // THE OPERATOR IS ITS OWN SLOT, never a Warframe: a player has exactly one,
  // where a Warframe is one of many they can own.
  const operatorCard = () => `<a class="wcard" href="/operator">
      ${imgTag(IMG(META && META.operator_image), "wc-img")}
      <div class="wc-info"><div class="wc-name">${escHtml(tr("Operator"))}</div>
      <div class="wc-tags">${tag("Focus school")}</div></div></a>`;
  const placeholderCard = (slot) => `<a class="wcard" href="${placeholderPath(slot)}">
      ${imgTag(null, "wc-img")}
      <div class="wc-info"><div class="wc-name">${escHtml(tr(slot.name))}</div>
      <div class="wc-tags">${tag("Not built yet")}</div></div></a>`;
  // A WEAPON CARD'S TAGS say what differs INSIDE its slot: its class, its tags
  // (`WeaponSpec::tags`), and its weapon type wherever the slot is not one. A
  // Kitgun sits in each slot its grips reach — one card per slot, each opening
  // that slot's entry. "Prime" is in the name already, so it is not repeated.
  const weaponCard = (w) => {
    const tags = [
      tag(weaponClassKey(w)),
      ...(w.tags || []).filter((t) => t !== "prime" && weaponTagLabel(t) !== tr(weaponClassKey(w)))
        .map((t) => `<span class="tag">${escHtml(weaponTagLabel(t))}</span>`),
      w.weapon_type && w.weapon_type !== w.slot ? tag(ARC_POOL_LABEL[w.weapon_type] || w.weapon_type) : "",
    ].join("");
    return `<a class="wcard" href="${weaponPath(w.id)}">
      ${imgTag(IMG(w.image), "wc-img")}
      <div class="wc-info">
        <div class="wc-name">${escHtml(weaponEntryName(w))}</div>
        <div class="wc-tags">${tags}</div>
      </div>
    </a>`;
  };
  // A SLOT'S FILTERS appear once it holds enough to need them.
  const FILTER_FROM = 7;
  const sections = ((META && META.equipment_slots) || []).map((slot) => {
    if (slot.holds === "warframe") {
      const all = wfFrames();
      return { slot, total: all.length, cards: all.filter((f) => nameMatches(homeQuery, f.name, f.name_en, slot.name, tr(slot.name))).map(frameCard) };
    }
    if (slot.holds === "companion") {
      const all = compHosts();
      return { slot, total: all.length, cards: all.filter((c) => nameMatches(homeQuery, c.name, c.name_en, tr(c.name), c.kind, slot.name, tr(slot.name))).map(companionCard) };
    }
    if (slot.holds === "placeholder") {
      return { slot, total: 1, cards: nameMatches(homeQuery, tr(slot.name), slot.name) ? [placeholderCard(slot)] : [] };
    }
    if (slot.holds === "operator") {
      return { slot, total: 1, cards: nameMatches(homeQuery, tr("Operator"), "Operator") ? [operatorCard()] : [] };
    }
    const all = (META.weapons || []).filter((w) => w.slot === slot.id);
    const st = homeFilters[slot.id] || (homeFilters[slot.id] = slotFilterNew());
    const kept = all.filter((w) => slotFilterMatch(st, w) && searchHit(w, homeQuery.trim().toLowerCase()));
    const rows = all.length >= FILTER_FROM ? slotFilterRows(all, st) : "";
    return { slot, total: all.length, cards: kept.map(weaponCard), filters: rows,
      active: !!st.type + !!st.cls + st.tags.length };
  }).filter((x) => x.total);

  if (!homeActiveSlot || !sections.some((x) => x.slot.id === homeActiveSlot)) {
    const preferred = sections.find((x) => x.slot.id === "primary")
      || sections.find((x) => x.slot.holds === "weapon")
      || sections[0];
    homeActiveSlot = preferred ? preferred.slot.id : null;
  }

  const mainSlots = sections.filter((x) => x.total >= HOME_VAULT_PRIMARY_MIN);
  const minorSlots = sections.filter((x) => x.total < HOME_VAULT_PRIMARY_MIN);
  const minorSelected = minorSlots.some((x) => x.slot.id === homeActiveSlot);
  const smoothScroll = (el) => {
    if (!el) return;
    const reduce = matchMedia("(prefers-reduced-motion: reduce)").matches;
    el.scrollIntoView({ behavior: reduce ? "auto" : "smooth", block: "start" });
  };

  // Sticky section anchor bar directly below the hero.
  const nav = $("home-nav");
  if (nav) {
    const q = $("home-q");
    const typing = q && document.activeElement === q;
    const benchVisible = $("home-bench") && !$("home-bench").hidden;
    const hotVisible = $("home-hot") && !$("home-hot").hidden;
    const jumps = [
      benchVisible ? `<button type="button" class="bchip nav-anchor" data-anchor="home-bench">${escHtml(tr("Benchmark"))}</button>` : "",
      `<button type="button" class="bchip nav-anchor" data-anchor="home-sections">${escHtml(tr("Equipment"))}</button>`,
      hotVisible ? `<button type="button" class="bchip nav-anchor" data-anchor="home-hot">${escHtml(tr("Popular"))}</button>` : "",
      `<button type="button" class="bchip nav-anchor" data-anchor="home-method">${escHtml(tr("Mechanics"))}</button>`,
    ].filter(Boolean).join("");
    nav.innerHTML = `<div class="slotf-row"><input id="home-q" class="slotf-search" type="search"
      placeholder="${escHtml(tr("Search by name"))}" value="${escHtml(homeQuery)}"></div>
      <div class="slotf-row snav-strip"><span class="snav-group">${jumps}</span></div>`;
    nav.querySelectorAll("[data-anchor]").forEach((el) => {
      el.onclick = () => smoothScroll($(el.dataset.anchor));
    });
    const input = $("home-q");
    // ON A PHONE THE HERO FILLS THE SCREEN, so typing brings the search and
    // its results to the top rather than leaving them below the fold.
    onTyped(input, () => {
      homeQuery = input.value;
      renderHome();
      if (matchMedia("(max-width: 700px)").matches) $("home-nav").scrollIntoView({ block: "start" });
    });
    if (typing) { input.focus(); input.setSelectionRange(input.value.length, input.value.length); }
  }

  // Searching via #home-q shows every matching slot; normal browsing renders
  // one active slot in place with an expand brake so the page stays compact.
  if (homeQuery.trim()) {
    const matched = sections.filter((x) => x.cards.length);
    box.innerHTML = matched.length ? matched.map((x) => `
      <section class="wgroup" id="home-${x.slot.id}">
        <h2 class="home-h">${escHtml(tr(x.slot.name))} <span class="muted">${
          x.cards.length === x.total ? x.total : `${x.cards.length} / ${x.total}`}</span></h2>
        <div class="wgrid">${x.cards.join("")}</div>
      </section>`).join("")
      : `<div class="sim-empty">${escHtml(tr("No weapon matches these filters."))}</div>`;
    return;
  }

  const cur = sections.find((x) => x.slot.id === homeActiveSlot) || sections[0];
  if (!cur) { box.innerHTML = ""; return; }
  const expanded = !!homeVaultExpanded[cur.slot.id] || cur.active > 0;
  const visibleCards = expanded ? cur.cards : cur.cards.slice(0, HOME_VAULT_LIMIT);
  const canToggle = cur.cards.length > HOME_VAULT_LIMIT && cur.active === 0;
  const vaultTabs = mainSlots.map((x) => `<button type="button" class="htab${x.slot.id === cur.slot.id ? " on" : ""}" data-vslot="${escHtml(x.slot.id)}">${escHtml(tr(x.slot.name))}<span class="hcnt">${x.total}</span></button>`).join("")
    + (minorSlots.length ? `<span class="home-more-wrap"><button type="button" class="htab${minorSelected ? " on" : ""}" data-vmore-btn aria-expanded="false">${escHtml(tr("More"))}<span class="hcnt">${minorSlots.length}</span></button><div class="home-more-menu" hidden>${minorSlots.map((x) => `<button type="button" class="home-more-item${x.slot.id === cur.slot.id ? " sel" : ""}" data-vslot="${escHtml(x.slot.id)}"><span>${escHtml(tr(x.slot.name))}</span><span class="bcnt">${x.total}</span></button>`).join("")}</div></span>` : "");

  box.innerHTML = `
    <section class="wgroup home-vault" id="home-${cur.slot.id}">
      <div class="hot-top">
        <h2 class="home-h">${escHtml(tr("Equipment"))}</h2>
        <div class="hot-tabs">${vaultTabs}</div>
      </div>
      ${cur.filters ? `<details class="slotf-box" data-slot="${escHtml(cur.slot.id)}"${
        homeFiltersOpen(cur.slot.id) ? " open" : ""}><summary>${escHtml(tr("Filters"))}${
        cur.active ? ` <span class="bcnt">${cur.active}</span>` : ""}</summary>${cur.filters}</details>` : ""}
      ${visibleCards.length ? `<div class="wgrid">${visibleCards.join("")}</div>`
        : `<div class="sim-empty">${escHtml(tr("No weapon matches these filters."))}</div>`}
      ${canToggle ? `<div class="home-vault-foot"><button type="button" class="ghost-btn small" data-vault-toggle>${escHtml(
        expanded ? trF("Back to the top {n}", { n: HOME_VAULT_LIMIT }) : trF("Show all ({n})", { n: cur.cards.length })
      )}</button></div>` : ""}
    </section>`;

  const vMoreBtn = box.querySelector("[data-vmore-btn]");
  const vMoreMenu = box.querySelector(".home-more-menu");
  if (vMoreBtn && vMoreMenu) {
    vMoreBtn.onclick = (ev) => {
      ev.stopPropagation();
      const open = vMoreMenu.hidden;
      vMoreMenu.hidden = !open;
      vMoreBtn.setAttribute("aria-expanded", String(open));
    };
  }
  box.querySelectorAll("[data-vslot]").forEach((el) => {
    el.onclick = () => {
      homeActiveSlot = el.dataset.vslot;
      renderHome();
    };
  });
  const toggleBtn = box.querySelector("[data-vault-toggle]");
  if (toggleBtn) {
    toggleBtn.onclick = () => {
      homeVaultExpanded[cur.slot.id] = !homeVaultExpanded[cur.slot.id];
      renderHome();
    };
  }
  box.querySelectorAll("details[data-slot]").forEach((d) => {
    d.ontoggle = () => { homeOpen[d.dataset.slot] = d.open; };
  });
  box.querySelectorAll("[data-sf]").forEach((el) => {
    el.onclick = () => { slotFilterClick(homeFilters[el.closest("[data-slot]").dataset.slot], el); renderHome(); };
  });
}

document.addEventListener("click", (e) => {
  if (e.target.closest(".home-more-wrap, [data-home-more-btn], .snav-more-menu")) return;
  document.querySelectorAll(".home-more-menu:not([hidden])").forEach((m) => {
    m.hidden = true;
    const btn = m.parentElement?.querySelector("[data-home-more-btn], [data-vmore-btn]");
    if (btn) btn.setAttribute("aria-expanded", "false");
  });
});

