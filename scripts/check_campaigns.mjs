// SPDX-License-Identifier: AGPL-3.0-or-later
// Run the account routes and the production pack picker on the same campaign.
import assert from "node:assert/strict";
import { testDb } from "./pg/test_db.mjs";
import { accountRoute, sha256 } from "../worker/accounts.js";
import { rowAsk } from "../worker/board_tasks.js";
import { facts, refusalsFor } from "../worker/factory.js";
import { dialsOf, forgetDials } from "../worker/dials.js";
import { promoteMeritTasks, settleMeritTasks } from "../worker/merit.js";
import { campaignDispatch, campaignsRoute, recordCampaignPreferredLease, stageCampaignMerit,
  syncCampaigns, settleCampaignPledges } from "../worker/campaigns.js";

const L = await testDb("library"), A = await testDb("accounts");
const env = { LIBRARY: L, ACCOUNTS: A, AUTH_SECRET: "secret", FACTORY_TOKEN: "factory" };
const now = Date.now(), at = new Date(now).toISOString(), day = at.slice(0, 10);
const ruler = "standard_single_target", engine = "e1";
refusalsFor(false);
const f = facts();
for (const account of ["alice", "bob"]) {
  await A.run("INSERT INTO entity_accounts(id,created_at,username) VALUES (?,?,?)", account, at, account);
  await A.run("INSERT INTO state_login_sessions(token_hash,account,expires_at) VALUES (?,?,'2099-01-01')",
    await sha256(account), account);
}
await A.run(`INSERT INTO state_account_priority_credit(account,balance,day,auto_priority,since,granted_at)
  VALUES ('alice',1000,?,0,?,?)`, day, at, at);
const balance = async () => (await A.get("SELECT balance FROM state_account_priority_credit WHERE account='alice'")).balance;
const pledge = () => A.get("SELECT * FROM record_campaign_merit_pledges WHERE account='alice'");
async function configure(values) {
  for (const [name, value] of Object.entries(values))
    await L.run(`INSERT INTO state_factory_parameters(name,value,set_by,set_at) VALUES (?,?,'check',?)
      ON CONFLICT(name) DO UPDATE SET value=excluded.value`, name, value, at);
  forgetDials();
}
async function call(suffix = "", body, user = "alice") {
  const path = suffix === "export" ? "/api/account/export" : "/api/campaigns" + suffix;
  const request = new Request("https://wfsim.app" + path, {
    method: body ? "POST" : "GET",
    headers: { origin: "https://wfsim.app", "content-type": "application/json",
      ...(user === "factory" ? { authorization: "Bearer factory" } : user ? { cookie: "wfsim_session=" + user } : {}) },
    body: JSON.stringify(body),
  });
  const response = await (suffix === "export" ? accountRoute : campaignsRoute)(request, env, path);
  return response.json();
}
async function success(...args) {
  const result = await call(...args);
  assert.equal(result.ok, true, JSON.stringify(result));
  return result;
}
const scope = { weapon: "braton_prime", ruler };
const official = { weapon: "torid", ruler, why: "Check coverage", pinned: true };
const dispatch = async (owner = "alice", roll = 0) =>
  campaignDispatch(env, { owner }, "device-" + owner, await dialsOf(env), now, { roll: () => roll });
assert.equal((await call()).enabled, false);
assert.equal((await call("", scope)).ok, false);
assert.equal((await call("/official", official, "factory")).ok, false);
assert.deepEqual((await dispatch()).tokens, []);

const asks = ["torid", "soma_prime", "braton_prime", "braton_prime", "latron_prime"].map((weapon, i) =>
  rowAsk("arrivals-" + day, { identity: "build" + i, ruler, mode: "base" },
    JSON.stringify({ weapon, mods: ["mod" + i] }), at, null, now));
for (const { payload } of asks) await L.run("INSERT INTO state_board_pending_work(batch,build_id,ruler,mode) VALUES (?,?,?,?)",
  payload.batch, payload.identity, ruler, payload.mode);
await f.demandAll(env, asks, engine, now);
const ids = (await L.all("SELECT question FROM relation_task_consumers ORDER BY payload::jsonb->>'identity'")).map(r => r.question);
const [urgent, operator, first, second, personal] = ids;
async function zone(id, value) {
  await L.run("UPDATE relation_task_consumers SET zone=? WHERE question=?", value, id);
  await L.run("SELECT factory_restate(?)", id);
}
for (const id of ids) await zone(id, 21);
await configure({ campaigns_on: 1, merit_priority: 1, merit_share_pct: 100 });
assert.equal((await call("/official", official)).ok, false);
await success("/official", official, "factory");
const pinned = (await success()).campaigns[0];
assert.equal(pinned.kind, "official");
assert.equal(pinned.pinned, true);
assert.equal(pinned.why, official.why);
const statePath = "/" + pinned.id + "/state";
assert.equal((await call(statePath, { pinned: false })).ok, false);
await success(statePath, { pinned: false }, "factory");
assert.equal((await success()).campaigns[0].pinned, false);
await success(statePath, { pinned: true }, "factory");
assert.equal((await call("", scope)).ok, false);
await configure({ campaigns_community_create_on: 1, campaign_min_gap: 3 });
assert.equal((await call("", scope)).reason, "insufficient_gap");
await configure({ campaign_min_gap: 1, campaign_max_created_per_account: 1 });
assert.equal((await call("", { ...scope, why: "custom" })).ok, false);
await success("", scope);
const list = await success();
const campaign = list.campaigns.find(c => c.kind === "community");
assert.equal(campaign.why, "");
assert.equal(list.campaigns[0].id, pinned.id);
assert.equal((await call("", { weapon: "soma_prime", ruler })).reason, "campaign_limit");
assert.equal((await success("", scope, "bob")).id, campaign.id);
assert.equal((await success()).campaigns.filter(c => c.weapon === scope.weapon && c.ruler === ruler).length, 1);
const path = "/" + campaign.id;
await success(path + "/join", {});
await success(path + "/leave", {});
assert.equal((await success()).mine.joined_campaign_id, null);
for (const who of ["alice", "bob"]) await success(path + "/join", {}, who);
await success(path + "/wish", {});
await call(path + "/wish", {});
assert.deepEqual((await success()).mine.wished_ids, [campaign.id]);
assert.equal((await A.get("SELECT count(*) AS n FROM record_campaign_wishes")).n, 1);
await A.run("UPDATE record_campaign_wishes SET day='2000-01-01'");
await success(path + "/wish", {});
assert.equal((await A.get("SELECT count(*) AS n FROM record_campaign_wishes")).n, 2);
assert.equal((await success("", undefined, null)).mine, null);
await syncCampaigns(env);
await configure({ campaigns_on: 0 });
assert.deepEqual((await dispatch()).tokens, []);
await configure({ campaigns_on: 1, campaign_pref_share_pct: 80, campaign_pref_floor_pct: 50 });
assert.equal((await dispatch("alice", 0.79)).campaignId, campaign.id);
assert.equal((await dispatch("alice", 0.8)).campaignId, null);
await zone(operator, 2);
assert.equal((await dispatch("alice", 0.5)).campaignId, null);
assert.equal((await dispatch("alice", 0.49)).campaignId, campaign.id);
const picks = async (n, extra = []) => (await L.all(`SELECT id FROM factory_candidates(?,0,4,?,?,
  'alice','net-a',NULL,600,0,'["open"]','["simulate"]',?,NULL,NULL,NULL,true)`,
  at, engine, JSON.stringify([...(await dispatch()).tokens, ...extra]), n)).map(r => r.id);
const partial = await picks(3);
assert.deepEqual(new Set(partial.slice(0, 2)), new Set([first, second]));
assert.equal(partial[2], operator);
await zone(urgent, 0);
assert.deepEqual(await picks(1), [urgent]);
await configure({ campaign_yield_to_zone00: 0 });
assert.equal((await picks(1))[0], partial[0]);
await L.run(`INSERT INTO record_private_explorations(request_id,holder,submitted_at,build,weapon,ruler,mode,prefer,question,task_id)
  SELECT 'request','explore:alice',?,'{}','latron_prime',?,'base',true,id,task_id FROM state_compute_scheduling WHERE id=?`, at, ruler, personal);
assert.deepEqual(await picks(1, ["explore:alice"]), [personal]);

assert.equal((await call(path + "/pledge", { amount: 15 })).ok, false);
assert.equal((await call(path + "/pledge", { amount: 1010 })).ok, false);
assert.equal(await balance(), 1000);
await success(path + "/pledge", { amount: 150 });
assert.equal(await balance(), 850);
assert.equal((await pledge()).amount, 150);
const exported = await success("export", {});
assert.equal(exported.campaign_join.campaign_id, campaign.id);
assert.equal(exported.campaign_pledges[0].amount, 150);
await zone(personal, 10);
const priority = () => L.all("SELECT * FROM state_merit_priority_tasks ORDER BY id");
async function promote(price) {
  assert.equal((await stageCampaignMerit(env)).staged, 1);
  assert.equal((await pledge()).spent, price);
  assert.equal((await promoteMeritTasks(env)).promoted, 1);
  const rows = await priority();
  assert.ok(rows.every(r => r.source_kind === "campaign"));
  return rows.at(-1).computation;
}
const saved = await promote(100);
assert.deepEqual((await L.all("SELECT zone FROM state_compute_scheduling ORDER BY zone")).map(r => r.zone), [0, 2, 10, 11, 21]);
async function verify(id, preferred) {
  for (const owner of ["alice", "bob"]) {
    const device = "device-" + owner;
    const camp = preferred ? await dispatch(owner) : null;
    const w = { owner, device, net: "net-" + owner, lanes: 4, siblings: [device, ...(camp?.tokens || [])] };
    const pack = await f.nextPack(env, w, engine, { n: 1, lease_ms: 60000 });
    assert.equal(pack?.questions[0].question, id);
    if (preferred) await recordCampaignPreferredLease(env, camp.campaignId, pack.lease, pack.questions, at);
    await f.answerPack(env, w, { lease: pack.lease, engine, done: true,
      answers: [{ question: id, result: { score: 42, metric: "kpm" }, work: 5e9 }] });
    if (owner === "alice") {
      assert.equal((await L.get("SELECT state FROM state_compute_scheduling WHERE id=?", id)).state, "open");
      assert.ok(!(await picks(3)).includes(id));
    }
  }
  assert.equal((await L.get("SELECT state FROM state_compute_scheduling WHERE id=?", id)).state, "fact");
  await settleMeritTasks(env);
}
await verify(saved, true);
assert.equal((await L.get("SELECT count(*) AS n FROM state_campaign_preferred_leases WHERE question=?", saved)).n, 2);
assert.equal((await priority())[0].actual_merit, 0);
assert.equal((await pledge()).spent, 0);
assert.equal((await pledge()).state, "active");
assert.equal(await balance(), 850);
await syncCampaigns(env);
assert.equal((await success()).campaigns.find(c => c.id === campaign.id).settled_tasks, 1);
const paid = await promote(10);
assert.notEqual(paid, saved);
for (const id of [urgent, operator, personal]) await zone(id, 21);
await verify(paid, false);
assert.equal((await priority())[1].actual_merit, 10);
for (let i = 0; i < 2; i++) {
  await syncCampaigns(env);
  await settleCampaignPledges(env);
  assert.equal((await L.get("SELECT state FROM entity_compute_campaigns WHERE id=?", campaign.id)).state, "completed");
  assert.equal((await pledge()).refunded, 140);
  assert.equal(await balance(), 990);
}
assert.equal((await A.get("SELECT count(*) AS n FROM record_priority_credit_entries WHERE kind='refund'")).n, 1);
console.log("Campaign access, pack preference, independent witnesses and Merit settlement passed");
