// THE MCP SERVER'S QUERIES RUN WITH NO PAGE. `mcp/headless.js` is the page's
// headless part, copied; this runs every query in it against the engine
// `mcp/engine.js` bundles, with a host like the worker's — the published board
// read off `site/board/`, English, no screen. A query that reaches for a page
// global, or answers only with a build on screen, fails here and not in front
// of an agent. No browser; seconds.
import { readFileSync, existsSync } from "node:fs";
import { resolve, dirname } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const { HEADLESS_QUERIES, HEADLESS_RETIRED, headlessCheckArgs, headlessSchema, headlessToolName, headlessUnknown,
  headlessSeat, headlessStateAxes } =
  await import(pathToFileURL(resolve(ROOT, "mcp/headless.js")));
const { decodeShare, useShareHost } =
  await import(pathToFileURL(resolve(ROOT, "worker/share_codec.js")));

let failed = 0;
const check = (name, ok, detail = "") => {
  console.log(`${ok ? "  ok" : "FAIL"}  ${name}${ok ? "" : `  — ${String(detail).slice(0, 300)}`}`);
  if (!ok) failed++;
};

// THE ENGINE AS THE WORKER LOADS IT: the page's glue, and the wasm the site
// serves, by the path `engine.js` imports it from.
const src = readFileSync(resolve(ROOT, "mcp/engine.js"), "utf8");
const wasmPath = resolve(ROOT, "mcp", src.match(/^import module from "([^"]+)";$/m)[1]);
check("the engine the worker bundles is a file the site serves", existsSync(wasmPath), wasmPath);
const glue = src.split("\n").filter((l) => !/^(import|export) /.test(l)).join("\n");
const engine = new Function(`${glue}\nreturn wasm_bindgen;`)();
engine.initSync({ module: new WebAssembly.Module(readFileSync(wasmPath)) });
const packs = [...src.matchAll(/^import pack\d+ from "([^"]+)";$/gm)].map(([, p]) => resolve(ROOT, "mcp", p));
check("the engine bundles its data packs, each a file the site serves", packs.length > 0 && packs.every(existsSync), packs.join(", "));
for (const p of packs) {
  const err = engine.install_data(readFileSync(p, "utf8"));
  check(`the pack ${p.split(/[\\/]/).pop()} installs`, !err, err);
}
const api = (path, body) => JSON.parse(engine.api(path, JSON.stringify(body ?? {})));

const meta = api("/api/meta");
const namesMatch = src.match(/^import I18N_NAMES from "([^"]+)";$/m);
const names = Object.values(namesMatch
  ? JSON.parse(readFileSync(resolve(ROOT, "mcp", namesMatch[1]), "utf8"))
  : api("/api/i18n/names"));
const host = {
  meta: () => meta,
  names: () => names,
  async board(id) {
    const f = resolve(ROOT, "site/board", `${id}.json`);
    return existsSync(f) ? JSON.parse(readFileSync(f, "utf8")) : null;
  },
  api: async (path, body) => api(path, body),
  tr: (s) => s,
  origin: "https://wfsim.app",
  screen_weapon: () => null,
  screen_build: () => null,
};
const run = async (id, args) => {
  const q = HEADLESS_QUERIES.find((x) => x.id === id);
  return headlessCheckArgs(q, args) || q.run(args, host);
};

for (const q of HEADLESS_QUERIES) {
  check(`${q.id}: a tool name MCP accepts`, /^[a-zA-Z0-9_-]{1,64}$/.test(headlessToolName(q.id)));
  check(`${q.id}: its schema is an object`, headlessSchema(q.args).type === "object");
}

const found = await run("builder.weapons.find", { query: "月神" });
check("a weapon is found by its Chinese name", found.rows && found.rows.some((r) => r.id === "soma"), JSON.stringify(found));
check("...with the address its page lives at", found.rows && found.rows.every((r) => r.url.startsWith("https://wfsim.app/weapons/")),
  JSON.stringify(found.rows));

for (const [query, id, name] of [
  ["捕月主手", "catchmoon_primary", "Catchmoon (Primary)"],
  ["捕月副手", "catchmoon_secondary", "Catchmoon (Secondary)"],
  ["捕月（主要武器）", "catchmoon_primary", "Catchmoon (Primary)"],
  ["捕月（次要武器）", "catchmoon_secondary", "Catchmoon (Secondary)"],
  ["捕月 (主要武器)", "catchmoon_primary", "Catchmoon (Primary)"],
  ["捕月 (次要武器)", "catchmoon_secondary", "Catchmoon (Secondary)"],
  ["Catchmoon Primary", "catchmoon_primary", "Catchmoon (Primary)"],
  ["Catchmoon Secondary", "catchmoon_secondary", "Catchmoon (Secondary)"],
  ["Ｃａｔｃｈｍｏｏｎ（Ｐｒｉｍａｒｙ）", "catchmoon_primary", "Catchmoon (Primary)"],
  ["瑟普梵侍刃", "sepfahn_one_handed", "Sepfahn (Nikana)"],
  ["瑟普梵（侍刃）", "sepfahn_one_handed", "Sepfahn (Nikana)"],
  ["瑟普梵（长棍）", "sepfahn_two_handed", "Sepfahn (Staff)"],
  ["Sepfahn Nikana", "sepfahn_one_handed", "Sepfahn (Nikana)"],
  ["Sepfahn Staff", "sepfahn_two_handed", "Sepfahn (Staff)"],
  ["Ｓｅｐｆａｈｎ（Ｓｔａｆｆ）", "sepfahn_two_handed", "Sepfahn (Staff)"],
]) {
  const result = await run("builder.weapons.find", { query });
  check(`a complete modular name finds its entry: ${query}`, result.found === 1
    && result.rows?.[0]?.id === id && result.rows[0].name === name, JSON.stringify(result));
}

if (process.argv.includes("--weapons-find")) {
  console.log(failed ? `\n${failed} failed` : "\nthe installed MCP engine finds complete weapon names in either width");
  process.exit(failed ? 1 : 0);
}

const board = await run("builder.board.read", { weapon: "soma_prime", limit: 1 });
const top = (board.rows || []).find((r) => r.build);
check("a board reads with no weapon on screen", !!top, JSON.stringify(board).slice(0, 300));
check("...each row with the link that opens it", (board.rows || []).every((r) => /\?bench=.+&mode=.+&riven=[01]$/.test(r.link)),
  JSON.stringify((board.rows || []).map((r) => r.link)));
check("...and its cards by name, not id", top && top.mods.every((m) => !/^[a-z0-9_]+$/.test(m)), top && top.mods);

const stats = top && await run("builder.stats.read", { build: top.build });
check("a row's build reads the stats panel", !!stats && Array.isArray(stats.forms) && stats.forms.length > 0,
  JSON.stringify(stats).slice(0, 300));

const zhMods = await run("builder.mods.find", { weapon: "torid", query: "膛线" });
check("mods are found by Chinese name with no page", zhMods.found > 0 && zhMods.rows.some((r) => r.id === "serration"),
  JSON.stringify(zhMods).slice(0, 300));
const exMods = await run("builder.mods.find", { weapon: "torid", slot: "exilus", limit: 40 });
check("exilus slot filter returns only exilus mods", exMods.found > 0 && exMods.rows.every((r) => r.exilus) && !exMods.rows.some((r) => r.id === "serration"),
  JSON.stringify(exMods).slice(0, 300));
const zhArc = await run("builder.arcanes.find", { weapon: "torid", query: "主要·无情" });
check("arcanes are found by Chinese name with no page", zhArc.found > 0 && zhArc.rows.some((r) => r.id === "primary_merciless"),
  JSON.stringify(zhArc).slice(0, 300));
const evos = await run("builder.evolutions.list", { weapon: "torid" });
check("evolutions list returns Incarnon tiers with no page", (evos.tiers || []).length >= 4 && evos.tiers[0].options.length > 0,
  JSON.stringify(evos).slice(0, 300));
const modes = await run("builder.modes.list", { weapon: "torid" });
const valModes = await run("builder.modes.list", { weapon: "kuva_bramma" });
const kitModes = await run("builder.modes.list", { weapon: "catchmoon_primary" });
check("modes list exposes modes, valence, and modular assembly",
  (modes.modes || []).some((m) => m.id === "cycle") && !!valModes.valence && !!kitModes.assembly,
  JSON.stringify({ modes, val: valModes.valence, asm: kitModes.assembly }).slice(0, 300));

const linkRes = top && await run("builder.build.link", { build: top.build });
const shareTo = new Map(), shareFrom = new Map();
const takeSi = (x) => { if (x && x.si != null) { shareTo.set(x.id, x.si); shareFrom.set(x.si, x.id); } };
meta.weapons.forEach((w) => { takeSi(w); (w.evolutions || []).forEach((t) => (t.options || []).forEach(takeSi)); });
Object.values(meta.mod_pools || {}).forEach((xs) => xs.forEach(takeSi));
(meta.arcanes || []).forEach(takeSi);
Object.values(meta.riven_stats || {}).forEach((xs) => xs.forEach(takeSi));
useShareHost({
  index: { to: shareTo, from: shareFrom },
  evoPrefixFor: (wid) => {
    const w = meta.weapons.find((x) => x.id === wid);
    const first = (((w && w.evolutions) || [])[0]?.options || [])[0];
    return first && first.id.startsWith(wid + "_") ? wid + "_" : "";
  },
  rivenName: (rv) => (rv.bonuses || []).join("/"),
});
const linkCode = linkRes && new URL(linkRes.url).searchParams.get("b");
const linkDec = linkCode && await decodeShare(linkCode);
check("builder.build.link produces a share link that decodes back to the build",
  !!linkDec && linkDec.w === top.build.weapon
  && top.build.mods.every((m) => linkDec.slots.some((s) => s.mod === m.split("@")[0])),
  JSON.stringify({ url: linkRes?.url, dec: linkDec }).slice(0, 300));

const sampleRiven = api("/api/riven", {
  weapon: "torid", rank: 8, polarity: "madurai",
  bonuses: [{ id: "critical_chance", roll: 1 }, { id: "critical_damage", roll: 1 }],
  malus: { id: "zoom", roll: 1 },
});
const rivenLine = (sampleRiven.stats || []).map((s) => s.text).join(" ");
const rivenLink = await run("builder.build.link", { build: { weapon: "torid", mods: ["serration"] }, riven: rivenLine });
const rivenCode = rivenLink?.url && new URL(rivenLink.url).searchParams.get("b");
const rivenDec = rivenCode && await decodeShare(rivenCode);
check("builder.build.link parses a riven card and embeds it in the share link",
  !!rivenDec && rivenDec.w === "torid" && rivenDec.rivens.length === 1
  && rivenDec.rivens[0].s.bonuses.length === 2 && rivenDec.rivens[0].s.malus?.id === "zoom",
  JSON.stringify({ rivenLine, rivenLink, rivenDec }).slice(0, 300));

const badRiven = await run("builder.build.link", { build: { weapon: "torid", mods: ["serration"] }, riven: "+999% Critical Chance +120% Critical Damage" });
check("builder.build.link refuses an out-of-range riven value",
  badRiven.ok === false && badRiven.reason === "riven_out_of_range", JSON.stringify(badRiven));
const badBuild = await run("builder.build.link", { build: { weapon: "torid", mods: ["not_a_real_mod"] } });
check("builder.build.link refuses an invalid build",
  badBuild.ok === false && badBuild.reason === "invalid_build", JSON.stringify(badBuild));
const fullMods = (meta.weapons.find((w) => w.id === "torid").mods || []).slice(0, 8);
const fullSlots = await run("builder.build.link", { build: { weapon: "torid", mods: fullMods }, riven: rivenLine });
check("builder.build.link refuses seating a riven when all 8 main slots are full",
  fullSlots.ok === false && fullSlots.reason === "slots_full", JSON.stringify(fullSlots));

// THE RIVEN ANALYST WITH NO PAGE: published rows against the riven-free #1.
const rvBoard = (await host.board("acceltra_prime")) || [];
const rv = await run("builder.rivens.read", { weapon: "acceltra_prime" });
const rvGroup = (rv.groups || []).find((g) => g.riven_free && g.rivens.length);
const rvFree = rvGroup && Math.max(...rvBoard.filter((r) => !r.riven && r.benchmark === rvGroup.ruler_id
  && (r.mode || "base") === rvGroup.mode).map((r) => r.score));
const rvTop = rvGroup && Math.max(...rvBoard.filter((r) => r.riven && r.benchmark === rvGroup.ruler_id
  && (r.mode || "base") === rvGroup.mode).map((r) => r.score));
check("a riven's gain is its published score over the riven-free #1's", !!rvGroup
  && Math.abs(rvGroup.rivens[0].gain - (rvTop / rvFree - 1)) < 1e-9, JSON.stringify(rv).slice(0, 300));
check("...and its stats by name, not id", !!rvGroup && rvGroup.rivens.every((x) => x.bonuses.every((b) => !/^[a-z_]+$/.test(b))),
  JSON.stringify(rvGroup && rvGroup.rivens[0]));

const nobody = await run("builder.stats.read", {});
check("with no screen, a missing build is refused, not guessed", nobody.ok === false && nobody.reason === "missing_argument",
  JSON.stringify(nobody));
const typo = await run("builder.board.read", { weapon: "somaa" });
check("a mistyped weapon is refused with what was meant", typo.ok === false && typo.alternatives.includes("soma"),
  JSON.stringify(typo));

// A RETIRED NAME POINTS SOMEWHERE REAL: it is no longer a query, and what
// replaces it is one. The mechanism is exercised with a name of its own, so the
// check reads the same whether or not anything has been retired yet.
const live = new Set(HEADLESS_QUERIES.map((q) => q.id));
for (const [old, use] of Object.entries(HEADLESS_RETIRED)) {
  check(`retired ${old} is not still a query`, !live.has(old));
  check(`retired ${old} points at a query that exists`, use === null || live.has(use), use);
}
HEADLESS_RETIRED["builder.check.retired"] = "builder.board.read";
const moved = headlessUnknown("builder.check.retired");
delete HEADLESS_RETIRED["builder.check.retired"];
check("a retired name is refused with where it went",
  moved && moved.reason === "retired" && moved.use === "builder.board.read" && moved.tool === "builder_board_read",
  JSON.stringify(moved));
check("a name nobody retired is not answered as retired", headlessUnknown("builder.never.was") === null);

// A SAVED BUILD AND THE WIRE ARE ONE TRANSLATION BOTH WAYS: every riven-free
// board row's build, stored as a saved build's state and read back, is the
// build it was — across every weapon with a board, so an exilus, a stance, an
// evolution, a valence, a Kitgun's parts and a second arcane seat all pass
// through it.
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
// THE EVOLUTIONS AS INSTALLED: a tier a build leaves out holds its first option
// (`evolutions::complete`), so a row stated before its Genesis and the same row
// read back with the defaults are one build.
const installed = (p) => {
  const tiers = (meta.weapons.find((x) => x.id === p.weapon) || {}).evolutions || [];
  const ids = (p.evolutions || []).filter(Boolean);
  if (!tiers.length) return ids.slice().sort();
  return tiers.map((t) => ids.find((id) => t.options.some((o) => o.id === id)) || (t.options[0] || {}).id)
    .filter(Boolean).sort();
};
const norm = (p) => ({
  weapon: p.weapon, mods: (p.mods || []).filter(Boolean).slice().sort(),
  arcane: (Array.isArray(p.arcane) ? p.arcane : [p.arcane]).filter((x) => x && x !== "none"),
  evolutions: installed(p), mode: p.mode || null,
  valence: p.valence_element ? [p.valence_element, p.valence_bonus] : null, assembly: p.assembly || null,
});
let trips = 0;
const broken = [];
for (const w of meta.weapons) {
  const b = await run("builder.board.read", { weapon: w.id, limit: 1 });
  for (const r of (b.rows || []).filter((x) => x.build)) {
    trips++;
    const back = headlessSeat(meta, { weapon: w.id, ...headlessStateAxes(meta, r.build, w.id) });
    if (!same(norm(back), norm(r.build))) broken.push({ weapon: w.id, sent: norm(r.build), back: norm(back) });
  }
}
check(`${trips} board builds, saved and read back, are the builds they were`, trips > 100 && broken.length === 0,
  JSON.stringify(broken.slice(0, 2)));

console.log(failed ? `\n${failed} failed` : "\nthe MCP server's queries run with no page");
process.exit(failed ? 1 : 0);
