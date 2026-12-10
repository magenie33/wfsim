import { openApp } from "./cdp.mjs";

const app = await openApp({ lang: "zh" });
const { evaluate, check, send } = app;
const route = "/utility/drops";

const cardsExpr = `Array.from(document.querySelectorAll("[data-drops-item]"), (card) => ({
  id: card.dataset.dropsItem,
  title: card.querySelector("h2").textContent,
  loc: card.querySelector(".drops-loc")?.textContent || "",
  badges: Array.from(card.querySelectorAll(".drops-badge"), (el) => el.textContent),
  boosts: Array.from(card.querySelectorAll(".drops-boost"), (el) => el.textContent),
  bom: card.querySelector(".drops-bom")?.textContent || "",
  rows: Array.from(card.querySelectorAll(".drops-row"), (el) => el.textContent.replace(/\\s+/g, " ").trim()),
}))`;

async function lookup(text, browser = app) {
  return browser.evaluate(`(() => {
    const input = document.getElementById("drops-search");
    input.value = ${JSON.stringify(text)};
    input.dispatchEvent(new Event("input", { bubbles: true }));
    return ${cardsExpr};
  })()`);
}

async function waitForLoaded(browser = app) {
  return browser.evaluate(`(async () => {
    for (let i = 0; i < 120; i += 1) {
      if (document.querySelector(".drops-examples button, [data-drops-item]")) return true;
      if (!document.getElementById("drops-retry").hidden) return false;
      await new Promise((resolve) => setTimeout(resolve, 100));
    }
    return false;
  })()`);
}

check("home boot does not download the drop tables or planner module", await evaluate(`
  !performance.getEntriesByType("resource").some((r) => r.name.includes("warframe-drops") || r.name.includes("drops-planner"))`));

await app.load(route);
check("the Drop Tables route loads its lazy module and index", await waitForLoaded());
check("the Drop Tables route has a Chinese heading", await evaluate(`
  !document.getElementById("utility-drops").hidden
    && document.getElementById("h-utility").textContent === "掉落查询"`));

let hits = await lookup("Adaptation");
check("English mod search renders localized Chinese card, Arbitration drops, and reward-only booster hint",
  hits.length === 1 && hits[0].title.includes("适应")
    && hits[0].rows.some((r) => r.includes("Arbitrations") && r.includes("2.5%"))
    && hits[0].boosts.some((b) => b.includes("不吃掉落加成")),
  JSON.stringify(hits[0]));

hits = await lookup("腐蚀扳机");
check("enemy mod search shows Mod Drop Chance booster and Loot Abilities hints",
  hits.length === 1 && hits[0].boosts.some((b) => b.includes("Mod 掉率")) && hits[0].boosts.some((b) => b.includes("摸尸")),
  JSON.stringify(hits[0]));

hits = await lookup("镀层 分裂膛室");
check("shop mod search shows Arbitration Honors vendor and Vitus Essence cost",
  hits.length === 1 && hits[0].rows.some((r) => r.includes("Arbitration Honors") && r.includes("20")),
  JSON.stringify(hits[0]));

hits = await lookup("托里德");
check("weapon search shows Clan Dojo Bio Lab source, direct recipe, and recursive base materials BOM",
  hits.length >= 1 && hits[0].rows.some((r) => r.includes("Bio Lab"))
    && hits[0].rows.some((r) => r.includes("突变原聚合物"))
    && hits[0].bom.includes("回收金属"),
  JSON.stringify(hits[0]));

hits = await lookup("螺钉步枪");
check("prerequisite weapon warns not to sell and lists Used In target",
  hits.some((h) => h.badges.some((b) => b.includes("前置")) && h.bom.includes("螺钉拐刃")),
  JSON.stringify(hits[0]));

hits = await lookup("氩结晶");
check("Chinese resource search shows official DE location, structured Void planet, and Resource Booster hints",
  hits.length === 1 && hits[0].loc.includes("虚空") && hits[0].rows.length > 0
    && hits[0].boosts.some((b) => b.includes("资源数量")) && hits[0].boosts.some((b) => b.includes("资源掉率")),
  JSON.stringify(hits[0]));

hits = await lookup("奥席金属");
check("Oxium shows Resource Booster YES and Resource Drop Chance NO",
  hits.length === 1 && hits[0].boosts.some((b) => b.includes("✓") && b.includes("资源数量"))
    && hits[0].boosts.some((b) => b.includes("✕") && b.includes("资源掉率")),
  JSON.stringify(hits[0]));

hits = await lookup("Lith G15");
check("Relic search merges Radiant drops, shows Unvaulted status, and lists 6 relic rewards",
  hits.length === 1 && hits[0].badges.includes("未入库") && hits[0].rows.length >= 10
    && hits[0].rows.some((r) => r.includes("→")),
  JSON.stringify(hits[0]));

// Test Multi-Profile Inventory & Pure Resource + Warframe Mixed Goals Net BOM Solver
await lookup("Wisp Prime");
await evaluate(`document.querySelector('[data-drops-add-goal="/Lotus/Powersuits/Wisp/WispPrime"]')?.click()`);
await lookup("奥罗金电池");
await evaluate(`document.querySelector('[data-drops-add-goal="/Lotus/Types/Items/MiscItems/OrokinCell"]')?.click()`);
await evaluate(`document.querySelector('[data-dmode="planner"]')?.click()`);

const planRes = await evaluate(`(() => {
  // Set pure resource goal Orokin Cell target qty = 50 (Wisp Prime also needs 5 -> gross 55)
  const gCell = document.querySelector('[data-goal-qty="/Lotus/Types/Items/MiscItems/OrokinCell"]');
  gCell.value = "50";
  gCell.dispatchEvent(new Event("change", { bubbles: true }));
  // Set Owned Orokin Cell = 12 -> Net Deficit should be 55 - 12 = 43
  const oCell = document.querySelector('[data-drops-owned="/Lotus/Types/Items/MiscItems/OrokinCell"]');
  oCell.value = "12";
  oCell.dispatchEvent(new Event("change", { bubbles: true }));
  const text = document.getElementById("drops-planner-pane").textContent;
  // Create a second game account profile and verify goals are isolated
  document.querySelector('[data-prof-act="new"]').click();
  const inp = document.querySelector(".drops-prof-input");
  inp.value = "小号";
  document.querySelector("[data-prof-form]").dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
  const altText = document.getElementById("drops-planner-pane").textContent;
  // Switch back to Main Account
  const sel = document.getElementById("drops-profile-select");
  sel.value = "p_main";
  sel.dispatchEvent(new Event("change", { bubbles: true }));
  const backText = document.getElementById("drops-planner-pane").textContent;
  return { has43: text.includes("缺 43"), altEmpty: altText.includes("暂无目标"), backHas43: backText.includes("缺 43") };
})()`);
check("Net BOM solver combines Warframe recipe + pure resource goal and deducts owned stock (5+50-12=43)",
  planRes.has43, JSON.stringify(planRes));
check("multi-account profiles isolate inventory and goals cleanly across switches",
  planRes.altEmpty && planRes.backHas43, JSON.stringify(planRes));

// Switch back to Lookup and verify jump, share link, mobile fit, and empty search
await evaluate(`document.querySelector('[data-dmode="lookup"]')?.click()`);
await lookup("Lith G15");
const jumped = await evaluate(`(() => {
  const btn = document.querySelector(".drops-jump");
  if (!btn) return null;
  const target = btn.dataset.dropsJump;
  btn.click();
  return { target, url: location.search, shown: document.querySelector("[data-drops-item]")?.dataset.dropsItem };
})()`);
check("clicking a relic reward jumps directly to that item",
  !!jumped && jumped.shown === jumped.target && jumped.url.includes("item=" + jumped.target),
  JSON.stringify(jumped));

const shared = await evaluate(`(async () => {
  let url;
  Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText(value) { url = value; } } });
  document.querySelector("[data-drops-share]")?.click();
  return url;
})()`);
check("Copy link creates a direct /utility/drops?item= share URL",
  typeof shared === "string" && shared.startsWith(app.BASE + route + "?item="),
  String(shared));

await send("Emulation.setDeviceMetricsOverride", { width: 360, height: 760, deviceScaleFactor: 1, mobile: true });
await lookup("托里德");
check("drop and crafting cards fit a narrow 360px phone without horizontal overflow", await evaluate(`
  document.documentElement.scrollWidth <= window.innerWidth`));

hits = await lookup("qzxvwunmatchedstring");
check("unknown input shows empty state message",
  !hits.length && await evaluate(`document.getElementById("drops-status").textContent === "没有找到匹配的物品。"`));

await app.finish("Drop Tables & Farm Planner covers recipes, shops, drops, multi-account inventory and Net BOM");
