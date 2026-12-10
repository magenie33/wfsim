// RIVEN APPRAISAL'S DOOR (worker/appraise.js), with no network: only a bot opens
// one, the page reads it without the chat it came from, every build handed back
// is kept, the first one the bot accepts wins once, and each channel's bot sees
// only its own.
//   node scripts/check_appraise.mjs
import { appraiseRoute, RIVEN_PRODUCERS } from "../worker/appraise.js";
import { testDb } from "./pg/test_db.mjs";

let failures = 0;
const check = (what, ok, detail = "") => {
  console.log(`  ${ok ? "ok " : "FAIL"}  ${what}${ok || !detail ? "" : `   ${detail}`}`);
  if (!ok) failures++;
};

const db = await testDb("library");
const LIBRARY = db;
const env = { BOT_RELAY_TOKEN: "relay", LIBRARY };
const call = async (method, path, body, headers = {}) => {
  if (body && typeof body === "object" && path.endsWith("/request")) body = {...body,input_schema:1};
  const r = await appraiseRoute(new Request(`https://x${path}`, { method, headers,
    ...(body === undefined ? {} : { body: typeof body === "string" ? body : JSON.stringify(body) }) }), env, path.split("?")[0]);
  return { status: r.status, body: await r.json() };
};
const bot = { authorization: "Bearer relay" };
const riven = { bonuses: [{ id: "critical_damage", roll: 1.1 }, { id: "multishot", roll: 1.1 }], malus: { id: "zoom", roll: 0.9 }, rank: 8 };
const ask = (asker, room = "g1", channel = "qq") => ({ channel, chat: { group_openid: room, msg_id: "m-" + asker }, asker, room,
  weapon: "torid", ruler: "standard_single_target", riven });

check("only a bot opens an appraisal", (await call("POST", "/api/appraise/new", ask("a"), { authorization: "Bearer no" })).status === 401);
const opened = await call("POST", "/api/appraise/new", ask("a"), bot);
const code = opened.body.code;
check("a bot opens one and gets a short code", opened.body.ok && /^[2-9A-HJKMNP-Z]{5}$/.test(code || ""), JSON.stringify(opened.body));

const page = await call("GET", `/api/appraise/${code.toLowerCase()}`);
check("the page reads it, in any case", page.body.ok && page.body.weapon === "torid" && page.body.riven.malus.id === "zoom" && page.body.done === false);
check("…and never where the chat is or who asked", !("chat" in page.body) && !("asker" in page.body) && !JSON.stringify(page.body).includes("m-a"));
check("an unknown code is a 404", (await call("GET", "/api/appraise/ZZZZZ")).status === 404);

for (let i = 0; i < 4; i++) await call("POST", "/api/appraise/new", ask("a"), bot);
const sixth = await call("POST", "/api/appraise/new", ask("a"), bot);
check("one asker opens at most five an hour", sixth.status === 429 && sixth.body.error === "asker_limit", JSON.stringify(sixth.body));

const build = { benchmark: "standard_single_target", weapon: "torid", mods: ["serration", "riven"], riven_pos: ["critical_damage", "multishot"], riven_neg: "zoom" };
check("a hand-back needs a build", (await call("POST", `/api/appraise/${code}/result`, { thanks: "x" })).status === 400);
const b1 = await call("POST", `/api/appraise/${code}/result`, { build, thanks: "  Kai  see https://evil.example/x  and evil.com  " });
const b2 = await call("POST", `/api/appraise/${code}/result`, { build: { ...build, mods: ["hornet_strike", "riven"] }, thanks: "B" });
check("every build handed back is kept, each told it may be first", b1.body.ok && b1.body.first && b2.body.first);
const thanked = (await db.all("SELECT thanks FROM record_appraisal_candidates ORDER BY id")).map((r) => r.thanks);
check("unverified typed names cannot become calculator attribution", thanked.every(name => name === ""), JSON.stringify(thanked));

const c1 = (await call("POST", "/api/appraise/claim", { channel: "qq" }, bot)).body;
check("the bot is handed both builds to judge, with the chat to answer", c1.judge.length === 2 && c1.judge[0].chat.msg_id === "m-a" && c1.judge[0].build.mods[0] === "serration");
const c2 = (await call("POST", "/api/appraise/claim", { channel: "qq" }, bot)).body;
check("…once, while it is judging them", c2.judge.length === 0);
check("another channel's bot sees none of them", (await call("POST", "/api/appraise/claim", { channel: "discord" }, bot)).body.judge.length === 0);

const [r1, r2] = c1.judge.map((j) => j.id);
const c3 = (await call("POST", "/api/appraise/claim", { channel: "qq", judged: [{ id: r2, ok: true, verdict: { score: 87.3 } }] }, bot)).body;
check("the first build the bot accepts wins", c3.tell.length === 1 && c3.tell[0].code === code && c3.tell[0].result_id === r2 && c3.tell[0].calculator.name === null && c3.tell[0].verdict.score === 87.3, JSON.stringify(c3.tell));
const c4 = (await call("POST", "/api/appraise/claim", { channel: "qq", judged: [{ id: r1, ok: true }], told: [code] }, bot)).body;
const row = await db.get("SELECT winner, told_at FROM entity_appraisal_requests WHERE code = ?", code);
check("…once: a later acceptance changes nothing", row.winner === r2, JSON.stringify(row));
check("…and a told appraisal is not handed out to tell again", c4.tell.length === 0 && Date.parse(row.told_at) > 0);
const late = await call("POST", `/api/appraise/${code}/result`, { build, thanks: "C" });
check("a build handed back after the win is still kept, and told it was not first", late.body.ok && late.body.first === false);
const one = await call("GET", `/api/appraise/${code}?result=${r2}`);
check("one handed-back build reads by its id, with whom to thank", one.body.result && one.body.result.id === r2
  && one.body.result.build.mods[0] === "hornet_strike" && one.body.result.calculator.name === null && one.body.result.thanks === "");
check("…and only under its own appraisal", !(await call("GET", `/api/appraise/${opened.code}?result=999`)).body.result);
const done = await call("GET", `/api/appraise/${code}`);
check("the page reads completion without exposing an unverified typed name", done.body.done === true && done.body.thanked === "");

const other = (await call("POST", "/api/appraise/new", ask("names"), bot)).body.code;
await call("POST", `/api/appraise/${other}/result`, { build, thanks: "a 片达人" });
check("a name carrying a listed word is not carried into a chat at all, though the build counts",
  (await db.get("SELECT thanks FROM record_appraisal_candidates WHERE code = ?", other)).thanks === "");

const frozenAsk = (await call("POST", "/api/appraise/new", ask("frozen", "g9", "wechat"), bot)).body.code;
const lost = (await call("POST", "/api/appraise/new", ask("lost", "g9", "wechat"), bot)).body.code;
const toFreeze = async (channel = "wechat") => (await call("POST", "/api/appraise/claim", { channel }, bot)).body.freeze || [];
check("an appraisal just opened is not handed back to freeze", !(await toFreeze()).includes(lost));
await db.run("UPDATE entity_appraisal_requests SET at = ? WHERE code IN (?, ?)", new Date(Date.now() - 90_000).toISOString(), frozenAsk, lost);
await db.run("UPDATE entity_appraisal_requests SET request = '{}' WHERE code = ?", frozenAsk);
const again = await toFreeze();
check("one still unfrozen a minute on is handed back to its bot to freeze", again.includes(lost), JSON.stringify(again));
check("…never one already frozen", !again.includes(frozenAsk));
check("…nor to another channel's bot", !(await toFreeze("qq")).includes(lost));

// Agreed appraisal winners route through board_request_submit when enabled, and fall back cleanly when paused.
const calls = [];
const mockReqEnv = (enabled) => ({
  LIBRARY: {
    prepare(sql) {
      return {
        bind(...args) {
          return {
            async run() {
              calls.push({ sql, args });
              if (sql.includes("UPDATE entity_appraisal_requests SET agreed_at")) return { meta: { changes: 1 } };
              if (sql.includes("board_request_submit") && !enabled) throw new Error("requested board intake is paused");
              return { meta: { changes: 1 } };
            },
          };
        },
      };
    },
  },
});
const agreedBuild = { weapon: "furis", mode: "cycle", mods: ["crack_shot", "riven"], riven_pos: ["fire_rate", "toxin"], riven_neg: "status_duration" };
await RIVEN_PRODUCERS.chat.on_fact(mockReqEnv(true),
  { ref: "JTG5D", producer: "chat", initiator: "bot:test", question: "q1", payload: { weapon: "furis", ruler: "standard_single_target" } },
  { engine: "7658629dbf9e", result: { build: agreedBuild, score: 262.52 }, work: 100 });
const reqCall = calls.find(c => c.sql.includes("board_request_submit"));
check("agreed appraisal winner routes through board_request_submit when enabled",
  !!reqCall && JSON.parse(reqCall.args[2]).benchmark === "standard_single_target" && reqCall.args[3] === "bot:test",
  JSON.stringify(reqCall));
calls.length = 0;
await RIVEN_PRODUCERS.chat.on_fact(mockReqEnv(false),
  { ref: "JTG5D", producer: "chat", initiator: "bot:test", question: "q1", payload: { weapon: "furis", ruler: "standard_single_target" } },
  { engine: "7658629dbf9e", result: { build: agreedBuild, score: 262.52 }, work: 100 });
check("agreed appraisal winner falls back to build_inbox_submit when requested intake is paused",
  calls.some(c => c.sql.includes("board_request_submit")) && calls.some(c => c.sql.includes("build_inbox_submit")),
  JSON.stringify(calls.map(c => c.sql)));

if (failures) { console.log(`\n${failures} failed`); process.exit(1); }
console.log("\nan appraisal is asked once, answered once");
