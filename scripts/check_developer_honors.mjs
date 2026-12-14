import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";
import { testDb } from "./pg/test_db.mjs";
import { clientSource } from "./ci_client_inputs.mjs";
import { contributorAccounts, witnessNames } from "../worker/contributor_identity.js";
import { contributorProfilesRoute } from "../worker/contributor_profiles.js";
import { communityProjectsRoute } from "../worker/community_projects.js";

const ACCOUNTS = await testDb("accounts"), env = { ACCOUNTS, CLOUD: { fetch: async () =>
  Response.json({ ok: true, marks: { recipient: { kind: "fixture", tier: "patron" } } }) } };
const profile = "a".repeat(32);
await ACCOUNTS.run("INSERT INTO entity_accounts(id,created_at,username,profile_id) VALUES ('recipient','2026-01-01','developer',?)", profile);
await ACCOUNTS.run("INSERT INTO relation_account_login_identities(provider,subject,account,label,linked_at) VALUES ('github','54000348','recipient','SuperExboom','2026-01-01')");
await ACCOUNTS.run("INSERT INTO state_account_public_attribution(account,named,label,chosen_at) VALUES ('recipient',1,'fixture','2026-01-01')");
const grant = readFileSync(new URL("../worker/pg/grant_simfleet_honors.sql", import.meta.url), "utf8");
await ACCOUNTS.exec(grant);
await ACCOUNTS.exec(grant);
const explicit = await testDb("accounts");
await explicit.run("INSERT INTO entity_accounts(id,created_at,username) VALUES ('confirmed','2026-01-01','developer'),('different','2026-01-01','other')");
await assert.rejects(explicit.exec(grant), /no linked GitHub account/);
await explicit.exec("ROLLBACK");
await explicit.exec("SET wfsim.honors_recipient='confirmed'");
await explicit.exec(grant);
assert.equal((await explicit.get("SELECT count(*)::int AS n FROM relation_account_developer_honors WHERE account='confirmed'")).n, 2);
await explicit.run("INSERT INTO relation_account_login_identities(provider,subject,account,label,linked_at) VALUES ('github','54000348','different','other','2026-01-01')");
await assert.rejects(explicit.exec(grant), /differs from linked GitHub account/);
await explicit.exec("ROLLBACK");
const account = (await contributorAccounts(env, ["recipient"])).get("recipient");
assert.deepEqual(account.developer_honors, ["community_developer", "core_developer"]);
assert.equal(account.label, "fixture");
const route = async () => (await communityProjectsRoute(new Request("https://wfsim.app/api/community/projects"), env, "/api/community/projects")).json();
const listed = (await route()).projects[0];
assert.deepEqual(listed.developer, { name: "developer", profile, mark: { kind: "fixture", tier: "patron" },
  developer_honors: account.developer_honors });
assert.equal(listed.category, undefined);
const witness = { owner: "recipient", device: "account:recipient", completed_at: "2026-01-01" };
assert.deepEqual((await witnessNames(env, [witness]))[0], { ...listed.developer, completed_at: witness.completed_at });
await ACCOUNTS.run("UPDATE entity_accounts SET display_name='Renamed' WHERE id='recipient'");
assert.equal((await route()).projects[0].developer.name, "Renamed");
assert.equal((await witnessNames(env, [witness]))[0].name, "Renamed");
const path = "/api/contributors/profile/" + profile;
const response = await contributorProfilesRoute(new Request("https://wfsim.app" + path + "?view=identity"), env, path);
assert.deepEqual((await response.json()).profile.developer_honors, account.developer_honors);
await ACCOUNTS.run("UPDATE state_account_public_attribution SET named=0 WHERE account='recipient'");
assert.deepEqual((await route()).projects[0].developer, { name: null, profile: null });
assert.deepEqual((await witnessNames(env, [witness]))[0], { name: null, profile: null, completed_at: witness.completed_at });
assert.equal((await contributorProfilesRoute(new Request("https://wfsim.app" + path + "?view=identity"), env, path)).status, 404);
const source = clientSource("scripts/check_developer_honors.mjs");
const badge = runInNewContext(source.slice(source.indexOf("function developerHonors("), source.indexOf("async function communityProjectsPage")) + "\ndeveloperHonors", { aT: text => text });
assert.match(badge(account.developer_honors), /WFSim Core Developer.*WFSim Community Developer/);
assert.equal(badge(["unrecognized"]), "");
const slot = { isConnected: true, innerHTML: "" }, main = { innerHTML: "", querySelector: () => slot };
const pageEnd = source.indexOf("\n}\n", source.indexOf("async function communityProjectsPage("));
assert(pageEnd > source.indexOf("async function communityProjectsPage("));
const render = runInNewContext(source.slice(source.indexOf("function developerHonors("), pageEnd + 2) + "\ncommunityProjectsPage", {
  aT: text => text, tr: text => text, escHtml: text => text, extHookNow: (_, mark) => mark ? "Existing identity mark" : "",
  userProfileLink: (id, name) => id ? '<a href="/user/' + id + '">' + name + '</a>' : name,
  accountCall: async () => ({ ok: true, projects: [listed, { name: "Second project",
    developer: listed.developer, description: "Second description", links: { homepage: "https://example.com", download: "https://example.com/download" } }] }),
});
await render(main);
assert.match(main.innerHTML, /Community Projects/);
assert.match(main.innerHTML, /Apply for project listing/);
assert.match(main.innerHTML, /discord.gg\/H4BMqvYFVg/);
assert.match(main.innerHTML, /qm.qq.com\/q\/uiXrMSTs8S/);
assert.match(slot.innerHTML, /Verified by WFSim/);
assert.match(slot.innerHTML, new RegExp("/user/" + profile));
assert.match(slot.innerHTML, /github.com\/superexboom\/simfleet/);
assert.match(slot.innerHTML, /class="public-identity"/);
assert.match(slot.innerHTML, /Existing identity mark.*WFSim Core Developer.*WFSim Community Developer/);
assert.match(slot.innerHTML, /Second project/);
assert.match(slot.innerHTML, /Project homepage/);
assert.match(slot.innerHTML, /Download/);
assert.doesNotMatch(slot.innerHTML, /Volunteer computing/);
console.log("developer honors: grant, coexistence, profile, project link, anonymity and badge rendering pass");
