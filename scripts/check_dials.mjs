// THE FACTORY'S DIALS (worker/dials.js): a value outside its bounds is never
// set and never used, a dial never set is its default, a change is in force
// within DIALS_FRESH_MS without a deploy, every change is logged, and a client
// is told the dials it reads with every hand-out.
//   node scripts/check_dials.mjs
import { dispatchPolicy } from "./dispatch_policy.mjs";
import { dialsOf, setDial, forgetDials, DIALS, DIAL_DEFAULTS, DIALS_FRESH_MS, CLIENT_DIALS } from "../worker/dials.js";
import { verifyRoute, PACK_PROTOCOL as PROTOCOL } from "../worker/verify.js";
import { testDb } from "./pg/test_db.mjs";

let failures = 0;
const check = (what, ok, detail = "") => {
  console.log(`  ${ok ? "ok " : "FAIL"}  ${what}${ok || !detail ? "" : `   ${detail}`}`);
  if (!ok) failures++;
};

const L = await testDb("library"), A = await testDb("accounts");
const env = { LIBRARY: L, ACCOUNTS: A, ASSETS: { fetch: async () => new Response(JSON.stringify({ engine: "e1", release: "r1" })) } };
const T0 = Date.parse("2026-10-14T00:00:00.000Z");

console.log("a dial never set is its default");
forgetDials();
const d0 = await dialsOf(env, T0);
check("every dial reads its default from an empty table", Object.keys(DIALS).every((k) => d0[k] === DIAL_DEFAULTS[k]), JSON.stringify(d0));
check("every default is inside its own bounds", Object.entries(DIALS).every(([, x]) => x.default >= x.min && x.default <= x.max));
for (const [name, value, min, max] of [
  ["campaigns_on", 0, 0, 1],
  ["campaigns_community_create_on", 0, 0, 1],
  ["campaign_pref_share_pct", 80, 0, 100],
  ["campaign_pref_floor_pct", 50, 0, 100],
  ["campaign_yield_to_zone00", 1, 0, 1],
  ["campaigns_max_active", 50, 1, 500],
  ["campaign_idle_days", 14, 1, 90],
  ["campaign_min_gap", 1, 1, 1000],
  ["campaign_max_created_per_account", 1, 1, 20],
  ["campaign_pledge_max", 50_000, 10, 10_000_000],
  ["merit_share_pct", 20, 0, 100],
  ["merit_personal_zone", 10, 10, 19],
  ["merit_campaign_zone", 11, 10, 19],
  ["merit_min_open_rows", 2, 0, 200],
  ["merit_max_open_rows", 500, 10, 10_000],
  ["board_autofill_library_on", 1, 0, 1],
]) {
  check(name + " has the expected default and bounds",
    d0[name] === value && DIALS[name].min === min && DIALS[name].max === max);
}
check("CLIENTS_PER_FACT is not a dial", !("clients_per_fact" in DIALS));
forgetDials();
check("no table at all is the defaults too", (await dialsOf({ LIBRARY: { prepare: () => ({ all: async () => { throw new Error("no table"); } }) } }, T0)).pack_ms === DIAL_DEFAULTS.pack_ms);

console.log("\na value outside its bounds is refused, and nothing is written");
for (const [name, value] of [["pack_ms", DIALS.pack_ms.max + 1], ["packs_held", DIALS.packs_held.min - 1], ["pack_max", 2.5], ["nope", 1]]) {
  const r = await setDial(env, name, value, "check", T0);
  check(`${name} = ${value} is refused`, r.ok === false, JSON.stringify(r));
}
check("...and no row or log line was written", !(await L.get("SELECT 1 FROM state_factory_parameters")) && !(await L.get("SELECT 1 FROM record_factory_parameter_changes")));
await L.run("INSERT INTO state_factory_parameters (name, value, set_by, set_at) VALUES ('pack_max', 100000, 'hand', 'x')");
forgetDials();
check("a row put out of bounds by hand is not used: the default is", (await dialsOf(env, T0)).pack_max === DIAL_DEFAULTS.pack_max);
await L.run("DELETE FROM state_factory_parameters");

console.log("\na change is in force within DIALS_FRESH_MS, and logged");
forgetDials();
await dialsOf(env, T0);
await L.run("INSERT INTO state_factory_parameters (name, value, set_by, set_at) VALUES ('pack_ms', 600000, 'hand', 'x')");
check("an isolate keeps what it read until DIALS_FRESH_MS has passed", (await dialsOf(env, T0 + DIALS_FRESH_MS - 1)).pack_ms === DIAL_DEFAULTS.pack_ms);
check("...and reads the table after it", (await dialsOf(env, T0 + DIALS_FRESH_MS)).pack_ms === 600_000);
await L.run("DELETE FROM state_factory_parameters");
forgetDials();
const set1 = await setDial(env, "pack_ms", 120_000, "owner", T0);
const set2 = await setDial(env, "pack_ms", 300_000, "owner", T0 + 1000);
check("a set in bounds is taken", set1.ok && set2.ok);
check("...and in force at once in the isolate that set it", (await dialsOf(env, T0 + 1000)).pack_ms === 300_000);
const autofillSet = await setDial(env, "board_autofill_max_open", 200_000, "owner", T0 + 2000);
check("board_autofill_max_open accepts 200,000 open items",
  autofillSet.ok && (await dialsOf(env, T0 + 2000)).board_autofill_max_open === 200_000, JSON.stringify(autofillSet));
const autofillMinSet = await setDial(env, "board_autofill_min_open", 100_000, "owner", T0 + 2100);
check("board_autofill_min_open accepts 100,000 low watermark",
  autofillMinSet.ok && (await dialsOf(env, T0 + 2100)).board_autofill_min_open === 100_000, JSON.stringify(autofillMinSet));
const autofillTopBase = await setDial(env, "board_autofill_top_base", 20, "owner", T0 + 2200);
const autofillTopFamily = await setDial(env, "board_autofill_top_family", 20, "owner", T0 + 2300);
check("board_autofill_top_base and top_family accept 20 builds",
  autofillTopBase.ok && autofillTopFamily.ok
  && (await dialsOf(env, T0 + 2300)).board_autofill_top_base === 20
  && (await dialsOf(env, T0 + 2300)).board_autofill_top_family === 20,
  JSON.stringify({ autofillTopBase, autofillTopFamily }));
const log = await L.all("SELECT value_before, value_after, set_by FROM record_factory_parameter_changes WHERE name = 'pack_ms' ORDER BY id");
check("every change is logged with the value before and after, and who set it",
  log.length === 2 && log[0].value_before === null && log[0].value_after === 120_000 && log[1].value_before === 120_000
  && log[1].value_after === 300_000 && log.every((x) => x.set_by === "owner"), JSON.stringify(log));

console.log("\na client is told the dials it reads");
await setDial(env, "packs_held", 3, "owner", Date.now());
const r = await (await verifyRoute(new Request("https://x/api/board/work", { method: "POST",
  body: JSON.stringify({ verifier: "a".repeat(24), engine: "e1", protocol: PROTOCOL, consent: { v: 1, at: "2026-10-08T08:00:00.000Z" }, lanes: 1 }) }), env, "/api/board/work")).json();
check("a hand-out carries every client dial, as in force", r.dials && CLIENT_DIALS.every((k) => k in r.dials) && r.dials.packs_held === 3 && r.dials.pack_ms === 300_000,
  JSON.stringify(r));
check("...and nothing a client does not read", r.dials && Object.keys(r.dials).length === CLIENT_DIALS.length);

env.WFSIM_TWO_SPARES = "0";
env.WFSIM_RCS_PACK_PILOT = JSON.stringify({ target_rcs_ms: 450000 });
const legacy = await dispatchPolicy(env, ["show"]);
check("legacy settings provide the initial policy", legacy.spares === 1 && legacy.target_rcs === 450);
await dispatchPolicy(env, ["set", "target_rcs", "1200.001"]);
await dispatchPolicy(env, ["set", "spares", "2"]);
const policy = await dispatchPolicy(env, ["set", "spare_picks", "4"]);
check("three stored controls override legacy settings in operator units",
  policy.target_rcs === 1200.001 && policy.spares === 2 && policy.spare_picks === 4 && Object.keys(policy).length === 3);
const runtime = await dialsOf(env, Date.now());
check("dispatch sees the same policy the operator reads", runtime.pack_target_rcs_ms === 1200001 && runtime.pack_spares === 2 && runtime.spare_pick_slots === 4);

console.log(failures ? `\n${failures} failed` : "\nthe dials are set within bounds, logged, and told");
process.exit(failures ? 1 : 0);
