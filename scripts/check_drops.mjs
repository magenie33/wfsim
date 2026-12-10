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
    for (let i = 0; i < 100; i += 1) {
      if (document.querySelector(".drops-examples button, [data-drops-item]")) return true;
      if (!document.getElementById("drops-retry").hidden) return false;
      await new Promise((resolve) => setTimeout(resolve, 100));
    }
    return false;
  })()`);
}

check("home boot does not download the drop tables", await evaluate(`
  !performance.getEntriesByType("resource").some((r) => r.name.includes("warframe-drops"))`));

await app.load(route);
check("the Drop Tables route loads its index", await waitForLoaded());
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

hits = await lookup("氩结晶");
check("Chinese resource search shows official DE location, drop sources, and Resource Booster hints",
  hits.length === 1 && hits[0].loc.includes("虚空") && hits[0].rows.length > 0
    && hits[0].boosts.some((b) => b.includes("资源数量")) && hits[0].boosts.some((b) => b.includes("资源掉率")),
  JSON.stringify(hits[0]));

hits = await lookup("奥席金属");
check("Oxium shows Resource Booster YES and Resource Drop Chance NO",
  hits.length === 1 && hits[0].boosts.some((b) => b.includes("✓") && b.includes("资源数量"))
    && hits[0].boosts.some((b) => b.includes("✕") && b.includes("资源掉率")),
  JSON.stringify(hits[0]));

hits = await lookup("Nikana Prime Blueprint");
check("Prime part search shows Relic sources with Intact to Radiant chances",
  hits.length === 1 && hits[0].rows.some((r) => r.includes("→")),
  JSON.stringify(hits[0]));

hits = await lookup("Lith G15");
check("Relic search merges Radiant drops, shows Unvaulted status, and lists 6 relic rewards",
  hits.length === 1 && hits[0].badges.includes("未入库") && hits[0].rows.length >= 10,
  JSON.stringify(hits[0]));
check("Relic card shows both rewards and farm locations",
  hits.length === 1 && hits[0].rows.some((r) => r.includes("→")),
  JSON.stringify(hits[0]?.rows?.slice(0, 8)));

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
await lookup("奥罗金电池");
check("drop cards fit a narrow 360px phone without horizontal overflow", await evaluate(`
  document.documentElement.scrollWidth <= window.innerWidth
    && document.querySelector("[data-drops-share]")?.getBoundingClientRect().right <= window.innerWidth`));

hits = await lookup("qzxvwunmatchedstring");
check("unknown input shows empty state message",
  !hits.length && await evaluate(`document.getElementById("drops-status").textContent === "没有找到匹配的物品。"`));

await app.finish("Drop Tables searches mods, relics, resources and blueprints");
