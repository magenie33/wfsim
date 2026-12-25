// SPDX-License-Identifier: AGPL-3.0-or-later
// IN-SITE ENTITY OWNERSHIP: every Mod, Arcane, Weapon/Warframe/Companion header
// and Enemy stays inside WFSim on click, with Warframe Wiki and warframe.market
// rendered as explicit secondary external links. Standalone `/mods/<Wiki_Name>`
// and `/arcanes/<Wiki_Name>` pages plus `/mods` and `/arcanes` catalogs render
// cleanly in both English and Chinese.
//
//   WFSIM_BASE=http://127.0.0.1:<port> node scripts/check_entity_pages.mjs
import { openApp } from "./cdp.mjs";

const app = await openApp({ boot: 12000, base: process.env.WFSIM_BASE });
const { evaluate, check, send, sleep } = app;

const errors = [];
app.on("Runtime.exceptionThrown", (p) => {
  const d = p.exceptionDetails;
  errors.push("EXCEPTION " + ((d.exception && (d.exception.description || d.exception.value)) || d.text));
});
app.on("Runtime.consoleAPICalled", (p) => {
  if (p.type === "error") errors.push("CONSOLE " + p.args.map((a) => a.value || a.description || "").join(" "));
});

// 1. Builder: weapon header keeps name in-site with secondary Wiki link; clicking
// an equipped mod, stats source, or arcane opens the in-site inspector drawer.
await app.load("/weapons/Torid/builder", 12000);
const b = await evaluate(`(async () => {
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  await sleep(1800);
  const wName = document.getElementById("w-name");
  const headerWl = wName && wName.querySelector("a.wl");
  const headerWk = wName && wName.querySelector("a.wk");

  // Equip Serration in slot 0 and Primary Crux in arcane slot 0 so both exist.
  equipMod(0, "serration", 10);
  setArcane("primary_crux", 0);
  renderMods();
  renderArcanes();
  await sleep(800);

  const slotLink = document.querySelector("#mod-slots .slot.filled a.wl");
  const slotHref = slotLink ? slotLink.getAttribute("href") : "";
  slotLink.click();
  await sleep(400);

  const drawerOpen = !document.getElementById("ent-drawer").hidden;
  const drawerTitle = (document.getElementById("ent-drawer-title") || {}).textContent || "";
  const fullHref = (document.getElementById("ent-drawer-open") || {}).getAttribute("href") || "";
  const wikiHref = (document.querySelector('#ent-drawer a[href*="wiki.warframe.com"]') || {}).getAttribute("href") || "";
  const drainBefore = (document.querySelector("#ent-drawer [data-ent-drain]") || {}).textContent || "";
  const minus = document.querySelector('#ent-drawer [data-ent-rk="-1"]');
  if (minus) minus.click();
  await sleep(150);
  const drainAfter = (document.querySelector("#ent-drawer [data-ent-drain]") || {}).textContent || "";
  const stillOnTorid = location.pathname.includes("/weapons/Torid/builder");

  // Close drawer and click the stats breakdown source link.
  document.getElementById("ent-drawer-close").click();
  await sleep(200);
  const closedAfterBtn = document.getElementById("ent-drawer").hidden;
  const srcLink = document.querySelector("#stats-rows .ssrc a.wl");
  const srcText = srcLink ? srcLink.textContent : "";
  if (srcLink) srcLink.click();
  await sleep(300);
  const drawerFromSrc = !document.getElementById("ent-drawer").hidden;

  // Click arcane slot link -> switches drawer to Primary Crux.
  const arcLink = document.querySelector("#arcane-slots .slot.filled a.wl");
  const arcHref = arcLink ? arcLink.getAttribute("href") : "";
  if (arcLink) arcLink.click();
  await sleep(300);
  const arcTitle = (document.getElementById("ent-drawer-title") || {}).textContent || "";

  // Click "Full page" -> navigates in-site to /arcanes/Primary_Crux.
  document.getElementById("ent-drawer-open").click();
  await sleep(500);
  const landedPath = location.pathname;
  const landedH1 = (document.getElementById("ent-name") || {}).textContent || "";
  const pageVisible = !document.getElementById("entity-page").hidden;

  return {
    headerHasNoWl: !headerWl,
    headerWkHref: headerWk ? headerWk.getAttribute("href") : "",
    slotHref, drawerOpen, drawerTitle, fullHref, wikiHref,
    drainBefore, drainAfter, stillOnTorid, closedAfterBtn,
    srcText, drawerFromSrc, arcHref, arcTitle,
    landedPath, landedH1, pageVisible,
  };
})()`);

check("weapon header text is in-site with secondary Wiki badge",
  b.headerHasNoWl && b.headerWkHref === "https://wiki.warframe.com/w/Torid",
  JSON.stringify({ headerHasNoWl: b.headerHasNoWl, headerWkHref: b.headerWkHref }));
check("equipped mod links in-site to /mods/Serration",
  b.slotHref === "/mods/Serration", b.slotHref);
check("clicking equipped mod opens in-site drawer without leaving the builder",
  b.drawerOpen && b.drawerTitle === "Serration" && b.stillOnTorid && b.fullHref === "/mods/Serration",
  JSON.stringify({ drawerOpen: b.drawerOpen, drawerTitle: b.drawerTitle, fullHref: b.fullHref, stillOnTorid: b.stillOnTorid }));
check("drawer contains secondary Warframe Wiki link",
  b.wikiHref === "https://wiki.warframe.com/w/Serration", b.wikiHref);
check("interactive rank stepper updates drain live in the drawer",
  b.drainBefore.includes("14") && b.drainAfter.includes("13"),
  `${b.drainBefore} -> ${b.drainAfter}`);
check("close button dismisses the drawer and stats breakdown source reopens it",
  b.closedAfterBtn && b.srcText.includes("Serration") && b.drawerFromSrc,
  JSON.stringify({ closedAfterBtn: b.closedAfterBtn, srcText: b.srcText, drawerFromSrc: b.drawerFromSrc }));
check("clicking equipped arcane opens Primary Crux in drawer and Full page navigates to /arcanes/Primary_Crux",
  b.arcHref === "/arcanes/Primary_Crux" && b.arcTitle === "Primary Crux"
  && b.landedPath === "/arcanes/Primary_Crux" && b.landedH1 === "Primary Crux" && b.pageVisible,
  JSON.stringify({ arcHref: b.arcHref, arcTitle: b.arcTitle, landedPath: b.landedPath, landedH1: b.landedH1, pageVisible: b.pageVisible }));

// 2. Standalone routes: Warframe mod with '&', catalog indexes, and Chinese localization.
for (const [path, expectH1] of [
  ["/mods/Calm_%26_Frenzy", "Calm & Frenzy"],
  ["/mods", "Mods"],
  ["/arcanes", "Arcanes"],
]) {
  await app.load(path, 12000);
  const p = await evaluate(`(async () => {
    await new Promise((r) => setTimeout(r, 900));
    return {
      hidden: document.getElementById("entity-page").hidden,
      h1: (document.getElementById("ent-name") || {}).textContent || "",
      bodyLen: ((document.getElementById("ent-body") || {}).textContent || "").trim().length,
    };
  })()`);
  check(`standalone ${path} renders cleanly`, !p.hidden && p.h1 === expectH1 && p.bodyLen > 40, JSON.stringify(p));
}

// 3. Chinese standalone mod page: localized heading, polarity badge sizing,
// rank-synced engine rules, external link wording, sibling link & 0px overflow.
await app.setLang("zh", 12000);
await app.load("/zh/mods/Galvanized_Chamber", 12000);
await send("Emulation.setDeviceMetricsOverride", { width: 390, height: 844, deviceScaleFactor: 1, mobile: true });
await sleep(900);
const zh = await evaluate(`(async () => {
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const h1 = (document.getElementById("ent-name") || {}).textContent || "";
  const en = (document.getElementById("ent-en") || {}).textContent || "";
  const sib = document.querySelector('#ent-body a[data-entity-id="split_chamber"]');
  const extLabel = (document.querySelector("#ent-body .ent-ext-label") || {}).textContent || "";
  const polImg = document.querySelector("#ent-tags .tag img.pol");
  const polRect = polImg ? polImg.getBoundingClientRect() : null;
  const rulesBefore = (document.querySelector("#ent-body [data-ent-rules]") || {}).textContent || "";
  const minus = document.querySelector('#ent-body [data-ent-rk="-1"]');
  if (minus) minus.click();
  await sleep(150);
  const rulesAfter = (document.querySelector("#ent-body [data-ent-rules]") || {}).textContent || "";
  const overflow = document.documentElement.scrollWidth - window.innerWidth;
  return {
    h1, en, hasSibling: !!sib, extLabel,
    polW: polRect ? Math.round(polRect.width) : 0,
    polH: polRect ? Math.round(polRect.height) : 0,
    rulesBefore, rulesAfter, overflow,
  };
})()`);
check("Chinese /zh/mods/Galvanized_Chamber renders localized heading, English subtitle, family sibling and 0px mobile overflow",
  zh.h1 && zh.h1 !== "Galvanized Chamber" && zh.en === "Galvanized Chamber" && zh.hasSibling && zh.overflow <= 1,
  JSON.stringify(zh));
check("Chinese external link label is clean (外部链接, not 友好外链)",
  zh.extLabel === "外部链接", JSON.stringify({ extLabel: zh.extLabel }));
check("standalone detail page polarity icon stays badge-sized inside .tag",
  zh.polW > 0 && zh.polW <= 16 && zh.polH > 0 && zh.polH <= 16,
  JSON.stringify({ polW: zh.polW, polH: zh.polH }));
check("WFSim engine rules update live when stepping mod rank",
  zh.rulesBefore.length > 0 && zh.rulesAfter.length > 0 && zh.rulesBefore !== zh.rulesAfter,
  JSON.stringify({ rulesBefore: zh.rulesBefore, rulesAfter: zh.rulesAfter }));

check("zero console or runtime exceptions across entity flows", errors.length === 0, errors.join(" | "));
await app.finish("in-site entity inspector and standalone mod/arcane pages work cleanly");
