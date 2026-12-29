// THE WORKER — one script in front of a static site.
//
// wfsim.app is a Cloudflare Worker with STATIC ASSETS (`wrangler.jsonc`), not a
// Pages project, so the Pages conventions do nothing here: an endpoint this
// script does not claim answers with the SPA's HTML and a 200, which is the
// quietest possible failure.
//
// Two things make it work, both in `wrangler.jsonc`: `assets.binding: ASSETS`,
// so this script can hand a request back to the CDN unchanged; and
// `assets.run_worker_first: ["/api/*"]`, so the SPA fallback cannot claim an
// api path before the script sees it.
//
// WHAT THIS ENDPOINT DOES: stores a BUILD. It does NOT score it — the board is
// computed from the builds by `.github/workflows/board.yml`, running the same
// engine that ships to the browser, which is what makes a row reproducible, a
// forged score pointless and this endpoint safe to leave unauthenticated.
//
// KEYED BY IDENTITY, so writes are idempotent: a hundred players arriving at
// the same build produce ONE row, with no dedup pass and no counting.

import { decodeShare, useShareHost } from "./share_codec.js";
import { equipmentLibraryRoute } from "./equipment_library.js";
import { inboxSourceId,inboxGeneration } from "./inbox_source.js";
import { accountRoute, purgeDeleted, sessionAccount, initiatorCode, sameSite, limited } from "./accounts.js";
import { cloudPath, cloudRoute, READ_ONLY_CLOUD } from "./cloud.js";
import { agentRoute } from "./agents.js";
import { BOT_AUTH_DIRECTORY, botAuthDirectory } from "./bot_auth.js";
import { rollupUsage } from "./usage_days.js";
import { usageVisitor, logPoint, forgetVisitor } from "./usage_log.js";
import { EXT_DOCUMENTS, extDocument } from "./ext_documents.js";
import { ocrSample } from "./ocr_samples.js";
import { popularity } from "./popularity.js";
import { qqRoute } from "./qq.js";
import { worldRoute, purgeFissures } from "./world.js";
import { userTasksRoute } from "./user_tasks.js";
import { communityProjectsRoute } from "./community_projects.js";
import { advanceExplorations, rememberExploration } from "./explorations.js";
import { contributorProfilesRoute } from "./contributor_profiles.js";
import { appraiseRoute } from "./appraise.js";
import { watchdog, WATCHDOG_CRON, officialRoute } from "./factory.js";
import { boardReviewsRoute } from "./board_reviews.js";
import { familyRoute } from "./board_family.js";
import { boardTasksRoute } from "./board_tasks.js";
import { campaignsRoute } from "./campaigns.js";
import { BOARD_PENDING_KIND, BOARD_PENDING_FRESH_MS, readBoardPendingOwed, boardOrdersRoute } from "./board_orders.js";
import { boardInventoryRoute } from "./board_inventory.js";
import { boardPagesRoute } from "./board_pages.js";
import { boardRequestsRoute } from "./board_requests.js";
import { boardRequestedReview } from "./board_requested_reviews.js";
import { verifyRoute } from "./verify.js";
import { syncRoute } from "./sync.js";
import { noteFactoryCall } from "./factory_calls.js";
import { contributionRoute, publishContributors } from "./contribution.js";
import { oauthCors, oauthRoute } from "./oauth.js";
import { deviceLinkRoute } from "./device_link.js";
import { clientRelease, CLI_MANIFEST_PATH } from "./client_release.js";
import { meritRoute, mintMerit, settleMerit } from "./merit.js";
import { badgesArchiveOn, settleBadges } from "./badges.js";
import { clanRoute } from "./clan.js";
import { feedbackRoute } from "./feedback.js";
import { recommendationsRoute } from "./recommendations.js";
import { noticesRoute, purgeNotices } from "./notices.js";
import { liveKey, serveLive, pushLive } from "./live_board.js";
import { withDatabases } from "./db.js";
import { edgeServe, loadSeoI18n, localizeHtml, SHORT_SHARE_PATH } from "./pages.js";
import { websiteRequest } from "./website_proxy.js";
import { authorizeHarvest } from "./board_harvest.js";
import { databaseMaintenance, maintenanceResponse } from "./maintenance.js";

const MAX_BYTES = 4096;        // a build is a few hundred bytes; this is slack
export const BOARD_SUBMIT_BATCH_MAX = 128;
export const BOARD_SUBMIT_BATCH_BYTES = 131072;
// AN OUTER BOUND, NOT THE RULE — see below. It is `MAIN_SLOTS + 1`: eight main
// slots and the STANCE, which is the one extra card that rides `mods` (the
// exilus has a key of its own). EXPORTED so `check_board_submit.mjs` can hold
// it against the engine's own constant — this file has no game data and cannot
// derive it, so the only thing keeping the two in step is that assertion.
export const MAX_MODS = 9;
const ID_PLAIN = /^[a-z0-9_]{1,64}$/;
// A MOD BELOW ITS MAX RANK is `<card>@<rank>` (`engine::data::mods::RANK_MARK`),
// and only the axes marked `ranked` may carry one.
const RANKED_ID = /^[a-z0-9_]{1,64}(@[0-9]{1,2})?$/;

/// WHAT A SUBMISSION CARRIES, declared ONCE. Two things are derived from it —
/// the shape check and the stored record — because two hand-written lists is a
/// defect generator: adding an axis to one and not the other stores an
/// INCOMPLETE record, and what is missing is missing for ever.
///
/// `kind`: `id` is a single slug — `required` ones present and non-empty, the
/// rest optional, and an EMPTY optional axis is not written at all — and `ids`
/// is a list, always written.
///
/// SHAPE ONLY: whether these ids exist, whether the build is legal, and which
/// of them make it a DIFFERENT build are all questions about game data this
/// service has not got. `wfsim-intake` asks the engine all three.
// EXPORTED for `scripts/check_board_submit.mjs`, which asserts this table
// against the keys the PAGE actually sends, so a name added to `boardPayload()`
// and not here fails immediately. `axis` names which of
// `engine::board::builds::BUILD_AXES` an entry carries — not this worker's list to
// keep, so `scripts/check_build_axes.mjs` asserts every `on_board` axis is
// claimed by a row here.
export const AXES = [
  // THE RULER IS NOT PART OF WHAT THIS IS. A submission has
  // never carried a score — it carries a BUILD, and the number is produced by
  // the scorer. So the ruler a build happened to be measured under was never a
  // property of the record; it was a GATE, and the gate was expensive: of 914
  // distinct builds players had submitted, only 46 had ever been scored on more
  // than one board.
  //
  // THE STORE IS A LIBRARY OF BUILDS and every ruler crosses the whole of it, so
  // `benchmark` stays only as PROVENANCE — where the submitter happened to be —
  // and is `identity: false`, which is what lets the same build arriving from
  // two different fights be one record instead of two. It is optional because a
  // build uploaded from a scenario of the player's own has no ruler to name.
  { key: "benchmark", kind: "id" },
  // Not a build axis either, but it IS the record's identity: a build is a
  // statement about one weapon.
  { key: "weapon", kind: "id", required: true },
  // HOW IT WAS PLAYED — half the entrant's identity. Optional because records
  // written before the dimension existed are still in KV, and the scorer's
  // migration fallback is what reads those.
  { key: "mode", kind: "id", axis: "mode" },
  // THE PROGENITOR ELEMENT of an adversary weapon. The ELEMENT only: the ruler
  // scores every row at the roll's maximum, so the percentage is not a row's to
  // state. Empty on everything that is not out of a Lich.
  { key: "valence", kind: "id", axis: "valence" },
  // An OUTER BOUND, not the rule. Admission is the BENCHMARK's business —
  // "full" means every evolution tier and arcane seat THIS weapon has — and
  // this worker has no game data: it cannot know that a Laetum has five tiers
  // and a rifle none, so a fixed count here would be right for one benchmark
  // and silently wrong for the next.
  { key: "mods", kind: "ids", max: MAX_MODS, axis: "mods", ranked: true },
  { key: "evolutions", kind: "ids", max: 8, set: true, axis: "evolutions" },
  { key: "arcanes", kind: "ids", max: 4, axis: "arcanes" },
  // WHO HELD IT, and the only row here that is not flat. An Exalted weapon's
  // numbers are its Warframe's ability's, so the frame — and the Operator in
  // the same payload — is part of the BUILD rather than a term of the fight.
  // Which weapons those are is game data this service does not have, so it
  // takes the object from any submission, bounded, and the engine's door drops
  // it wherever a ruler supplies the frame instead.
  { key: "wielder", kind: "nested", max: 4096, axis: "wielder" },
  // A MODULAR WEAPON'S PARTS, as TWO FLAT IDS rather than as the object the
  // simulate request carries. Spellings are per-protocol and always have been
  // (`arcane` on a request, `arcanes` here); what is shared is the axis, which
  // both rows name. Flat because this worker's identity key is a join of
  // strings and its validation is `id`/`ids` — an object would need a third
  // kind, in the one file with no game data to check it against. The CHAMBER is
  // not here: it is the weapon, and `weapon` already carries it.
  // THE EXILUS SLOT'S MOD, its own key rather than a ninth entry in `mods`:
  // an exilus-eligible mod is legal in a MAIN slot too, so a flat list cannot
  // say which one came out of the exilus slot, and only the page knows. It
  // joined on 2026-08-25, when the rulers stopped excluding the slot — beam
  // range is exilus, and beam range is how many bodies a beam reaches.
  { key: "exilus", kind: "id", axis: "mods", ranked: true },
  { key: "grip", kind: "id", axis: "assembly" },
  { key: "loader", kind: "id", axis: "assembly" },
  { key: "link", kind: "id", axis: "assembly" },
  // Rolls retain their stat pairing; native intake canonicalizes both together.
  { key: "riven_pos", kind: "ids", max: 3, set: true, axis: "rivens" },
  { key: "riven_neg", kind: "id", axis: "rivens" },
  { key: "riven_rolls", kind: "numbers", max: 4, axis: "rivens" },
];

const bad = (msg, status = 400) =>
  new Response(JSON.stringify({ ok: false, error: msg }), {
    status, headers: { "content-type": "application/json" },
  });

/// THE BODY, PARSED AND SIZED, or the refusal to send back. Shared because two
/// endpoints take a build and must not disagree about what one is.
async function body(request, limit = MAX_BYTES, utf8 = false) {
  if (!request) return { err: "no request" };
  // Size first, before parsing: the cheapest rejection there is.
  const raw = await request.text();
  if (raw.length > limit) return { err: "payload too large" };
  const bytes = utf8 ? new TextEncoder().encode(raw).byteLength : raw.length;
  if (bytes > limit) return { err: "payload too large" };
  try { return { b: JSON.parse(raw), bytes }; } catch { return { err: "not json" }; }
}

/// A BUILD AS THIS SERVICE STORES ONE, or the name of the axis that failed.
///
/// SHAPE ONLY, and that is the whole of what this service can check. Whether
/// the build is LEGAL — how many mods a weapon may carry, whether a stance
/// hands capacity back, which evolutions exist — is a question about game data
/// this worker does not have, and `wfsim-intake` asks the engine it instead.
function record(b) {
  if (!b || typeof b !== "object" || Array.isArray(b)) return { err: "bad build" };
  const rec = { at: new Date().toISOString().slice(0, 10) };
  for (const a of AXES) {
    const v = b[a.key];
    const ID = a.ranked ? RANKED_ID : ID_PLAIN;
    if (a.kind === "id") {
      if (v !== undefined && typeof v !== "string") return { err: `bad ${a.key}` };
      const s = v || "";
      if (a.required ? !ID.test(s) : s && !ID.test(s)) return { err: `bad ${a.key}` };
      if (s) rec[a.key] = s;
    } else if (a.kind === "nested") {
      // SHAPE AND SIZE, which is all a service with no game data can say about
      // an object. `JSON.stringify` is also the bound: a record is stored
      // verbatim, so what is measured is what is kept.
      if (v === undefined) continue;
      if (v === null || typeof v !== "object" || Array.isArray(v)) return { err: `bad ${a.key}` };
      const text = JSON.stringify(v);
      if (text.length > a.max) return { err: `bad ${a.key}` };
      rec[a.key] = JSON.parse(text);
    } else {
      const list = v === undefined ? [] : v;
      if (!Array.isArray(list) || list.length > a.max) return { err: `bad ${a.key}` };
      if (!list.every((s) => a.kind === "numbers" ? typeof s === "number" && Number.isFinite(s) : typeof s === "string" && ID.test(s))) return { err: `bad ${a.key}` };
      if (list.length) rec[a.key] = list;
    }
  }
  return { rec };
}

const submissionSource = () => ({id:inboxSourceId(crypto.randomUUID()),generation:inboxGeneration()});

/// A BUILD INTO THE BOARD'S DOOR from inside the worker — an agreed riven gain
/// (appraise.js) — checked and stored exactly as a reader's submission is, with
/// who asked for it (docs/BOARD.md §"Who asked").
export async function submitRecord(env, build, initiator = null, origin = {}) {
  const built = record(build || {});
  if (built.err || !env.LIBRARY) return false;
  if(origin.id) {
    await env.LIBRARY.prepare("SELECT build_inbox_submit_family(?::text,?::text,?::text,?::text,?::text)")
      .bind(origin.id,built.rec.at,JSON.stringify(built.rec),initiator,origin.family_source||null).run();
  } else if (origin.requested) {
    const ruler = origin.ruler ?? built.rec.benchmark;
    if (typeof ruler === "string" && ID_PLAIN.test(ruler) && ID_PLAIN.test(built.rec.mode || "base")) {
      try {
        const args = [crypto.randomUUID(), built.rec.at, JSON.stringify(built.rec), initiator || "anonymous"];
        if (ruler !== built.rec.benchmark) args.push(ruler);
        await env.LIBRARY.prepare("SELECT board_request_submit(" + args.map(() => "?::text").join(",") + ")")
          .bind(...args).run();
        return true;
      } catch (_) { /* fall back to general inbox when requested intake is paused or absent */ }
    }
    const source=submissionSource();
    await env.LIBRARY.prepare("SELECT build_inbox_submit(?::text,?::text,?::text,?::text,NULL,NULL,?::bigint)")
      .bind(source.id,built.rec.at,JSON.stringify(built.rec),initiator,source.generation).run();
  } else {
    const source=submissionSource();
    await env.LIBRARY.prepare("SELECT build_inbox_submit(?::text,?::text,?::text,?::text,NULL,NULL,?::bigint)")
      .bind(source.id,built.rec.at,JSON.stringify(built.rec),initiator,source.generation).run();
  }
  return true;
}

async function submit(request, env) {
  if (!env.LIBRARY) return bad("the library is not configured", 503);
  const { b, err, bytes } = await body(request, BOARD_SUBMIT_BATCH_BYTES, true);
  if (err) return bad(err, err === "payload too large" ? 413 : 400);
  const many = !!b && typeof b === "object" && Object.hasOwn(b, "builds");
  const requested = b?.requested === true;
  if (requested && !sameSite(request)) return bad("invalid requested board input");
  if (requested && await limited(env, request, "board-request", "BOARD_LIMIT")) return bad("too many board requests", 429);
  if (many && (!Array.isArray(b.builds) || (!b.builds.length && !b.harvest))) return bad("bad builds");
  if (many && b.builds.length > BOARD_SUBMIT_BATCH_MAX) return bad("too many builds", 413);
  if (!many && bytes > MAX_BYTES) return bad("payload too large");
  let harvest;
  if (many && b.harvest !== undefined) {
    try { harvest = await authorizeHarvest(env, b.harvest, Date.now(), request); }
    catch (_) { return Response.json({ ok: false, error: "harvest authorization is unavailable", retryable: true }, { status: 503 }); }
    if (harvest.response) return harvest.response;
    if (harvest.error) return Response.json({ ok: false, error: harvest.error, retryable: harvest.retryable }, { status: harvest.status });
  }
  const checked = (many ? b.builds : [b]).map(build => {
    if (new TextEncoder().encode(JSON.stringify(build)).byteLength > MAX_BYTES) return { err: "payload too large" };
    if (harvest?.disabled) return { err: "build uploads are disabled for this search" };
    if (harvest && build?.weapon !== harvest.claims.weapon) return { err: "build does not match the harvest weapon" };
    const built = record(build);
    if (built.err || !requested) return built;
    const ruler = build?.requested_ruler ?? b?.requested_ruler ?? built.rec.benchmark;
    if (typeof ruler !== "string" || !ID_PLAIN.test(ruler) || !ID_PLAIN.test(built.rec.mode || "base"))
      return { err: "a requested board calculation requires a ruler and mode" };
    return { rec: built.rec, ruler, id: crypto.randomUUID() };
  });
  if (!many && checked[0].err) return bad(checked[0].err);
  const valid = checked.filter(item => !item.err);
  const result = many ? { ok: true, ...harvest?.public, results: checked.map(item => item.err
    ? { ok: false, error: item.err, retryable: false } : requested ? { ok: true, request: item.id } : { ok: true }) } : { ok: true };
  if (!valid.length) return new Response(JSON.stringify(result), { headers: { "content-type": "application/json" } });

  // PUBLIC BUILD RECORDS CONTAIN NO SUBMITTER. Not the IP, not a token, not a
  // timestamp that could order one person's submissions against another's.
  // The row is the build and the key it hashes to; `at` is the DAY, which is
  // coarse enough to say when and too coarse to identify anyone. The one thing
  // beside it is WHO ASKED: signed in, a code of the account its rows carry
  // until they are computed; signed out, `anonymous` (docs/BOARD.md §"Who asked").
  const account = harvest ? null : await sessionAccount(env, request).catch(() => null);
  const initiator = harvest ? harvest.claims.initiator : account ? await initiatorCode(env, "user", account) : "anonymous";

  // INTO THE INBOX, VERBATIM, under an id that means nothing.
  //
  // WHAT A BUILD IS CANNOT BE DECIDED HERE. Telling two apart needs the mod
  // POOL — an elemental card enters the element sequence and a plain one does
  // not, and the sequence decides the pairing (Torid, six mods: 12,424 DPS
  // against 46,583) — and this service has no game data. A key derived without
  // it would be a SECOND answer to the question that must have one, computed by
  // the half with no evidence. So the record is stored as it arrived and
  // `wfsim-intake` derives the key with the engine.
  //
  // AND THE CLIENT MAY NOT DERIVE IT EITHER, though it has the engine: an id
  // that arrives over the wire is an id an attacker chooses, and choosing one
  // is choosing which stored build to overwrite.
  //
  // A RESUBMISSION IS A SECOND ROW HERE and one row in `builds`. This is a
  // queue: two rows costing one intake is cheaper than a read to find out.
  //
  // A FAILURE HERE REACHES THE SUBMITTER, and must. This is the authoritative
  // write, and telling somebody "sent" when it was not is the one answer a
  // submission endpoint may never give.
  try {
    if (requested) {
      if (!many) {
        const item = valid[0];
        const args = [item.id, item.rec.at, JSON.stringify(item.rec), initiator];
        if (item.ruler !== item.rec.benchmark) args.push(item.ruler);
        const submit = env.LIBRARY.prepare("SELECT board_request_submit(" + args.map(() => "?::text").join(",") + ")").bind(...args);
        const receipt = b.exploration && await rememberExploration(env,account,b.exploration,item);
        if (receipt) await env.LIBRARY.batch([submit,receipt]);
        else await submit.run();
        return Response.json({ ok: true, request: item.id, ...(receipt ? { remembered:true } : {}) });
      }
      const values = valid.map(() => "(?::text, ?::text, ?::text, ?::text, ?::text)").join(", ");
      await env.LIBRARY.prepare(
        `SELECT board_request_submit(i.id,i.at,i.record,i.initiator,i.ruler) FROM (VALUES ${values}) AS i(id,at,record,initiator,ruler)`,
      ).bind(...valid.flatMap(item => [item.id, item.rec.at, JSON.stringify(item.rec), initiator, item.ruler])).run();
    } else {
      const values = valid.map(() => "(?, ?, ?, ?, ?::bigint)").join(", ");
      const sources = valid.map(() => submissionSource());
      const submit = env.LIBRARY.prepare(
        `SELECT build_inbox_submit(i.id,i.at,i.record,i.initiator,NULL,NULL,i.generation) FROM (VALUES ${values}) AS i(id,at,record,initiator,generation)`,
      ).bind(...valid.flatMap((item,i) => [sources[i].id,item.rec.at,JSON.stringify(item.rec),initiator,sources[i].generation]));
      const receipt = !many && b.exploration && sameSite(request) && await rememberExploration(env,account,b.exploration,
        { ...valid[0], id:sources[0].id, ruler:"" });
      if (receipt) {
        await env.LIBRARY.batch([submit,receipt]);
        return Response.json({ok:true,remembered:true});
      }
      await submit.run();
    }
  } catch (e) {
    console.log("inbox write failed:", (e && e.message) || String(e));
    return bad("the library could not be written", 503);
  }
  return new Response(JSON.stringify(result), {
    headers: { "content-type": "application/json" },
  });
}
/// HOW MANY BUILDS THE LIBRARY HOLDS — the count the static board cannot
/// carry, so the page can say "N builds have arrived since this board was
/// scored".
///
/// ONE QUERY. It was a walk of a key namespace metered at a thousand
/// operations a DAY — seven per reader, which took the board down at a
/// hundred and forty-three of them — and then a counter key with an hourly
/// corrector to avoid the walk. `COUNT(*)` replaces both.
///
/// A COUNT, AND NOTHING ELSE. No build, no weapon, no day: the library holds
/// nothing about a submitter, and this hands back less than it holds.
async function pending(request, env, ctx) {
  if (!env.LIBRARY) return bad("the library is not configured", 503);
  const cache = typeof caches !== "undefined" ? caches.default : null;
  const cacheKey = cache ? new Request(new URL("/api/board/pending", request.url).toString()) : null;
  if (cacheKey) {
    const hit = await cache.match(cacheKey);
    if (hit) return hit;
  }
  let count = null;
  let owed = null;
  let cachedHit = false;
  try {
    const cached = await env.LIBRARY.prepare(
      `SELECT body, at FROM state_factory_findings WHERE kind = '${BOARD_PENDING_KIND}'`,
    ).first();
    if (cached && typeof cached.body === "string") {
      const parsed = JSON.parse(cached.body);
      const stamp = Date.parse(cached.at || parsed?.at || "");
      if (Number.isFinite(stamp) && Date.now() - stamp <= BOARD_PENDING_FRESH_MS
          && parsed && parsed.owed && typeof parsed.owed === "object" && !Array.isArray(parsed.owed)) {
        count = Number.isFinite(Number(parsed.count)) ? Number(parsed.count) : null;
        owed = { ...parsed.owed };
        cachedHit = true;
      }
    }
  } catch (e) {
    if (e?.code !== "42P01" && e?.code !== "42501") {
      console.log("cached pending read failed:", (e && e.message) || String(e));
    }
  }
  if (!cachedHit) {
    try {
      // BOTH TABLES. A submission that has arrived but has not been through
      // intake yet is in the library as far as the submitter is concerned, and
      // the sentence this feeds is "N have arrived since this board was scored".
      let local;
      try { local = await env.LIBRARY.prepare("SELECT build_inbox_library_count() AS n").first(); }
      catch (error) { if (error?.code !== '42883') throw error; }
      if(!local)try { local = await env.LIBRARY.prepare("SELECT raw_inbox_library_count() AS n").first(); }
      catch (error) { if (error?.code !== '42883') throw error; }
      const r = local ?? await env.LIBRARY.prepare(
        "SELECT (SELECT COUNT(*) FROM entity_weapon_builds) + (SELECT COUNT(*) FROM record_build_submissions) AS n",
      ).first();
      if (r?.n != null && Number.isFinite(Number(r.n))) count = Number(r.n);
    } catch (e) {
      console.log("library count failed:", (e && e.message) || String(e));
    }
    try {
      // …AND WHAT IS STILL OWED, PER RULER. Combines active board orders with
      // any remaining legacy queue rows without scanning empty legacy views.
      owed = await readBoardPendingOwed(env.LIBRARY);
    } catch (e) {
      // AN ABSENT QUEUE IS NOT ZERO OWED, it is "this cannot be answered" — so
      // `null` travels and the page says nothing rather than "all done".
      console.log("queue count failed:", (e && e.message) || String(e));
      owed = null;
    }
  }
  if (owed !== null) {
    try {
      const reqs = await env.LIBRARY.prepare(
        `SELECT r.ruler, COUNT(*) AS n
         FROM state_board_requests s
         JOIN entity_board_requests r ON r.id = s.id
         WHERE s.phase IN ('pending', 'staged')
         GROUP BY r.ruler`,
      ).all();
      for (const row of (reqs && reqs.results) || []) {
        const ruler = String(row.ruler || "");
        const n = Number(row.n || 0);
        if (ruler && Number.isFinite(n) && n > 0) owed[ruler] = (owed[ruler] || 0) + n;
      }
    } catch (_) {
      // Optional requested-board tables may be absent in minimal test databases.
    }
  }
  const res = new Response(JSON.stringify({ ok: true, count, owed, capped: false }), {
    headers: {
      "content-type": "application/json",
      // A MINUTE. The board moves in hours, so a count up to a minute old is
      // exact enough for the sentence it is in.
      "cache-control": "public, max-age=60",
    },
  });
  if (cacheKey && count !== null) {
    const store = cache.put(cacheKey, res.clone());
    if (ctx && typeof ctx.waitUntil === "function") ctx.waitUntil(store);
    else await store;
  }
  return res;
}

// ---- SHORT SHARE LINKS -----------------------------------------------------
//
// A share code is the build, spelled out (`web/src/static/app/30-share.js`), and
// a posted link carrying it reads as a long random string — which is what
// phishing heuristics look for. So the code is STORED and the link names it by
// a short id: `/weapons/<Wiki_Name>/s/<id>`.
//
// CONTENT-ADDRESSED: the id is a hash of what is stored, computed HERE. The
// same build is always the same id, a write is idempotent (`INSERT OR
// IGNORE`), and a client cannot choose an id and so cannot choose which stored
// link to overwrite. It is a build and never a redirect: nothing stored here
// can send a reader anywhere but the weapon it names.

/// What a share code may contain: the version character, then the alphabet
/// every form travels in — the compact forms' own and base64url's. EXPORTED so
/// `check_share_short.mjs` can hold it against the page's `SHARE_TEXT_OK`.
export const SHARE_CODE = /^[0-5][A-Za-z0-9~.:;,!_%-]{1,1500}$/;
/// A weapon's URL slug (`urlSlug` on the page): every one in the roster is
/// letters, digits, `_` and `-`, so a slash has nowhere to hide.
const SHARE_WEAPON = /^[A-Za-z0-9_-]{1,80}$/;
/// Ten base62 characters is 59 bits: nobody guesses one and no two builds meet.
export const SHARE_ID = /^[0-9A-Za-z]{10}$/;
const B62 = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

/// The id of a (weapon, code) pair. The WEAPON is in the hash because the row
/// stores it, and a row whose weapon a first writer could pick would be a page
/// that opens under the wrong name.
export async function shareId(weapon, code, claim) {
  // A CLAIM IS PART OF WHAT IS STORED, so it is part of the id; without one the
  // hash is what it always was, and every id already posted still resolves.
  const text = `${weapon}\n${code}` + (claim ? `\n${JSON.stringify(claim)}` : "");
  const bytes = new Uint8Array(await crypto.subtle.digest(
    "SHA-256", new TextEncoder().encode(text)));
  let n = 0n;
  for (const b of bytes.slice(0, 8)) n = (n << 8n) | BigInt(b);
  let out = "";
  for (let i = 0; i < 10; i++) { out = B62[Number(n % 62n)] + out; n /= 62n; }
  return out;
}

/// Any origin may ask: the desktop client and the dev server both make links
/// that point here, and nothing here depends on who is asking.
const CORS = {
  "access-control-allow-origin": "*",
  "access-control-allow-methods": "GET, POST, OPTIONS",
  "access-control-allow-headers": "content-type",
};
const shareJson = (obj, status = 200, extra = {}) =>
  new Response(JSON.stringify(obj), {
    status, headers: { "content-type": "application/json", ...CORS, ...extra },
  });

async function shareStore(request, env) {
  if (!env.LIBRARY) return shareJson({ ok: false, error: "not configured" }, 503);
  const { b, err } = await body(request);
  if (err) return shareJson({ ok: false, error: err }, 400);
  const weapon = b && b.w, code = b && b.c;
  if (typeof weapon !== "string" || !SHARE_WEAPON.test(weapon)
      || typeof code !== "string" || !SHARE_CODE.test(code)) {
    return shareJson({ ok: false, error: "not a share code" }, 400);
  }
  let claim = null;
  if (b.m !== undefined) {
    claim = shareClaim(b.m, await shareNamesOf(env, request.url));
    if (!claim) return shareJson({ ok: false, error: "not a measurement" }, 400);
  }
  const id = await shareId(weapon, code, claim);
  try {
    // THE DAY, and nothing finer — the same promise every table here makes.
    await env.LIBRARY.prepare(
      "INSERT INTO entity_short_shares (id, weapon, code, at, claim) VALUES (?, ?, ?, ?, ?) ON CONFLICT DO NOTHING",
    ).bind(id, weapon, code, new Date().toISOString().slice(0, 10), claim && JSON.stringify(claim)).run();
  } catch (e) {
    console.log("share write failed:", (e && e.message) || String(e));
    return shareJson({ ok: false, error: "could not be stored" }, 503);
  }
  return shareJson({ ok: true, id, path: `/weapons/${weapon}/s/${id}` });
}

// ---- SHARE PREVIEW ---------------------------------------------------------
//
// A PASTED SHORT LINK PREVIEWS AS THE BUILD IT CARRIES. A chat reads the page's
// head without running it, and the weapon's own head describes the BOARD's best
// build — so a link to somebody's build previewed as somebody else's. The code
// is decoded by the page's own codec (`share_codec.js`, generated) against
// `site/share-names.json`, and nothing a sharer typed reaches the preview.

let shareNames = null;
async function shareNamesOf(env, url) {
  if (shareNames) return shareNames;
  const r = await env.ASSETS.fetch(new Request(new URL("/share-names.json", url)));
  if (!r.ok) return null;
  shareNames = await r.json();
  return shareNames;
}

/// THE SHARER'S MEASUREMENT, rebuilt field by field from what arrived, or null.
/// NOTHING TYPED: a scenario and an enemy are ids the names table knows, the
/// metric an id, the value the page's own spelling of a number (`fmtScore`), the
/// rest small integers. A forger can misstate the number and nothing else.
///   s   an official scenario's id — the whole fight, reproducible by anyone
///   k   metric id      v  the value as the page printed it
///   e   enemy id (absent for a target the sharer built)
///   l   level          sp 1 on the Steel Path      d  duration, seconds
export function shareClaim(m, table) {
  if (!m || typeof m !== "object" || Array.isArray(m) || !table) return null;
  const int = (x, lo, hi) => Number.isInteger(x) && x >= lo && x <= hi;
  if (!ID_PLAIN.test(String(m.k)) || String(m.k).length > 12) return null;
  if (typeof m.v !== "string" || !/^\d{1,12}(\.\d{1,12})?$/.test(m.v)) return null;
  const out = { k: m.k, v: m.v };
  if (m.s !== undefined) {
    if (!(table.scenarios || {})[m.s]) return null;
    return { s: m.s, ...out };
  }
  if (m.e !== undefined) {
    if (!(table.enemies || {})[m.e]) return null;
    out.e = m.e;
  }
  if (!int(m.l, 1, 9999) || !int(m.d, 1, 3600) || ![0, 1, undefined].includes(m.sp)) return null;
  out.l = m.l;
  if (m.sp) out.sp = 1;
  out.d = m.d;
  return out;
}

/// The claim as a sentence, or "" — and the number alone, for the title.
/// A metric is named by its id, uppercased: the engine's labels are exactly
/// that (`engine::rules::metrics`), and the id is what the claim carries.
export function claimText(c, table) {
  if (!c) return { line: "", headline: "", where: "" };
  const headline = `${c.v} ${String(c.k).toUpperCase()}`;
  if (c.s) {
    const where = `${table.scenarios[c.s]} benchmark`;
    return { headline, where, line: `${headline} in the ${where}.` };
  }
  const who = c.e ? table.enemies[c.e] : "a custom target";
  const where = `vs ${who} Lv ${c.l}${c.sp ? " SP" : ""}, ${c.d} s — the sharer's own fight`;
  return { headline, where, line: `${headline} ${where}.` };
}

/// What the codec asks of its host, from the names table: the frozen order, and
/// which weapons' evolution ids carry the weapon's own prefix.
export function shareHostOf(table) {
  const to = new Map(), from = new Map();
  table.order.forEach((id, i) => { to.set(id, i); from.set(i, id); });
  const prefixed = new Set(table.evolution_prefixed || []);
  return {
    index: { to, from },
    evoPrefixFor: (w) => (prefixed.has(w) ? w + "_" : ""),
    // A riven's local name is never shown here; its stats are.
    rivenName: () => "",
  };
}

/// A decoded build as the two lines a chat shows. ENGLISH, because the preview
/// is read by whoever the link is posted to and English is the one both markets
/// read; names only from the table, so nothing typed reaches it.
/// A decoded build as the names it shows — one reading for the text and the card.
export function shareBuildNames(d, table, host) {
  const nm = (id) => table.names[id] || String(id).replace(/_/g, " ").replace(/\b\w/g, (c) => c.toUpperCase());
  const slots = (d.slots || []).map((s) => s && s.mod).filter(Boolean);
  const pre = host.evoPrefixFor(d.w);
  return {
    weapon: nm(d.w),
    mods: slots.filter((m) => !String(m).startsWith("~")).map(nm),
    rivenSlots: slots.filter((m) => String(m).startsWith("~")).length,
    arcanes: (d.arcane || []).filter((a) => a && a !== "none").map(nm),
    evolutions: (d.evos || []).filter(Boolean).map((e) => nm(pre + e)),
    rivens: (d.rivens || []).map((r) => [
      ...(r.s.bonuses || []).map((b) => "+" + nm(b.id)),
      ...(r.s.malus ? ["−" + nm(r.s.malus.id)] : []),
    ].join(" ")),
  };
}

export function sharePreviewText(d, table, host, claim) {
  const { weapon, mods, arcanes, evolutions: evos, rivens } = shareBuildNames(d, table, host);
  const lines = [
    mods.length ? `Mods: ${mods.join(" · ")}` : "",
    rivens.length ? `Riven: ${rivens.join("; ")}` : "",
    arcanes.length ? `Arcane: ${arcanes.join(" · ")}` : "",
    evos.length ? `Evolutions: ${evos.join(" · ")}` : "",
  ].filter(Boolean);
  const said = claimText(claim, table);
  const build = lines.length ? lines.join(". ") + "." : `A ${weapon} build shared from WFSim.`;
  return {
    title: said.headline ? `${weapon} build — ${said.headline} | WFSim` : `${weapon} build | WFSim`,
    description: said.line ? `${said.line} ${build}` : build,
  };
}

const attr = (s) => String(s).replace(/&/g, "&amp;").replace(/"/g, "&quot;").replace(/</g, "&lt;");
/// The weapon page's head, restated for one build: title, description, the OG
/// and Twitter pair, `og:url` naming the link itself — and `noindex`, because a
/// thousand builds of one weapon are one page to a search engine (the canonical
/// still names the weapon).
export function rewriteShareHead(html, preview, url, image) {
  const meta = (key, name, value) => {
    const tag = `<meta ${key}="${name}" content="${attr(value)}" />`;
    const re = new RegExp(`<meta ${key}="${name}" content="[^"]*" />`);
    return (h) => (re.test(h) ? h.replace(re, tag) : h.replace("</head>", `${tag}\n</head>`));
  };
  return [
    (h) => h.replace(/<title>[^<]*<\/title>/, `<title>${attr(preview.title)}</title>`),
    meta("name", "description", preview.description),
    meta("property", "og:title", preview.title),
    meta("property", "og:description", preview.description),
    meta("property", "og:url", url),
    meta("name", "twitter:title", preview.title),
    meta("name", "twitter:description", preview.description),
    meta("name", "robots", "noindex"),
    ...(image ? [
      meta("property", "og:image", image),
      meta("property", "og:image:width", "1200"),
      meta("property", "og:image:height", "630"),
      meta("name", "twitter:card", "summary_large_image"),
      meta("name", "twitter:image", image),
    ] : []),
  ].reduce((h, f) => f(h), html);
}

/// THE CARD'S VERSION, in its address: a card is a pure function of the row and
/// this code, so a URL that names both may be cached for ever. Bump it when
/// `share_card.js` changes what it draws.
const SHARE_CARD_V = "1";

/// The build a short id names, decoded, with its table and claim — or null.
async function shareRowOf(id, env, url) {
  const row = await env.LIBRARY.prepare("SELECT weapon, code, claim FROM entity_short_shares WHERE id = ?").bind(id).first();
  const table = row && await shareNamesOf(env, url);
  if (!table) return null;
  const host = shareHostOf(table);
  useShareHost(host);
  const d = await decodeShare(row.code);
  return d && d.w ? { d, table, host, claim: row.claim ? JSON.parse(row.claim) : null } : null;
}

/// `/og/s/<id>.png`: the card for one short link, drawn on first ask and kept
/// in the edge cache under its versioned address. A 404 for anything that is
/// not a link, so a chat falls back to no image rather than a broken one.
async function shareCardResponse(id, request, env, ctx) {
  const cache = typeof caches !== "undefined" ? caches.default : null;
  const hit = cache && await cache.match(request);
  if (hit) return hit;
  let got = null;
  try { got = env.LIBRARY && await shareRowOf(id, env, request.url); } catch (e) {
    console.log("share card failed:", (e && e.message) || String(e));
  }
  if (!got) return new Response("not found", { status: 404, headers: { "content-type": "text/plain" } });
  const names = shareBuildNames(got.d, got.table, got.host);
  const { shareCardSvg } = await import("./share_card.js");
  const { sharePng } = await import("./share_png.js");
  const png = await sharePng(shareCardSvg({
    weapon: names.weapon, mods: names.mods, rivenSlots: names.rivenSlots,
    riven: names.rivens.join("; "), arcanes: names.arcanes, evolutions: names.evolutions,
    claim: got.claim ? (({ headline, where }) => ({ headline, line: where }))(claimText(got.claim, got.table)) : null,
  }));
  const res = new Response(png, { headers: {
    "content-type": "image/png",
    "cache-control": "public, max-age=31536000, immutable",
  } });
  if (cache && ctx) ctx.waitUntil(cache.put(request, res.clone()));
  return res;
}

/// The build a short id names, as a preview, or null — no row, an unreadable
/// code, a names table that is not there. Null serves the weapon page unchanged.
async function sharePreviewFor(id, env, url) {
  if (!env.LIBRARY) return null;
  try {
    const got = await shareRowOf(id, env, url);
    return got ? sharePreviewText(got.d, got.table, got.host, got.claim) : null;
  } catch (e) {
    console.log("share preview failed:", (e && e.message) || String(e));
    return null;
  }
}

async function shareFetch(id, env) {
  if (!SHARE_ID.test(id)) return shareJson({ ok: false, error: "not a share id" }, 404);
  if (!env.LIBRARY) return shareJson({ ok: false, error: "not configured" }, 503);
  const row = await env.LIBRARY.prepare("SELECT weapon, code, claim FROM entity_short_shares WHERE id = ?")
    .bind(id).first();
  if (!row) return shareJson({ ok: false, error: "no such link" }, 404);
  // FOREVER: the id is a hash of the row, so the row under it can never change.
  return shareJson({ ok: true, w: row.weapon, c: row.code, ...(row.claim ? { m: JSON.parse(row.claim) } : {}) }, 200,
    { "cache-control": "public, max-age=31536000, immutable" });
}

// ---- USAGE -----------------------------------------------------------------
//
// ONE DATA POINT PER THING A READER DID, into the usage log (worker/usage_log.js),
// the only place it is kept. The page computes everything on
// the device, so without this the edge cannot tell a bounce from an hour-long
// search. docs/ANALYTICS.md.

/// THE VOCABULARY, declared once and named by DOMAIN, never by a control: a
/// renamed event is a broken time series, and history cannot be backfilled.
/// EXPORTED so `check_usage_events.mjs` holds it against what the page sends.
export const USAGE_EVENTS = [
  "app.boot", "app.view", "app.error", "app.device", "app.usable", "app.longtask", "app.blocking", "app.interaction",
  "engine.ready", "engine.fail", "engine.fail_lane", "compute.background",
  "view.weapon", "view.warframe", "view.companion", "view.mod", "view.arcane",
  "builder.weapon", "builder.warframe", "builder.operator", "builder.riven",
  "builder.companion", "builder.enemy",
  "simulator.start", "simulator.run", "optimizer.start", "optimizer.run", "operator.run",
  "share.create", "share.entry", "share.open", "board.open", "board.submit", "desktop.download",
  "recommendation.view", "recommendation.ready", "recommendation.click", "recommendation.signin", "recommendation.error",
  "partner.view", "partner.copy", "partner.click", "partner.inquiry",
  "presets.saved", "door.seen", "door.open", "door.out", "account.state",
  "nona.open", "nona.ask", "nona.concise", "road.probe",
];
/// The wire's schema: what the page posts.
export const USAGE_SCHEMA = 1;
const USAGE_CID = /^[0-9a-f]{32}$/;
const USAGE_ROUTE = /^[a-z0-9_-]{1,32}$/;
const USAGE_LANG = /^[a-z]{2}(-[a-z0-9]{2,8})?$/;
const USAGE_RELEASE = /^[0-9A-Za-z._-]{1,40}$/;
const USAGE_SHELLS = ["web", "desktop"];
export const USAGE_CRAWLER = /(bot|crawler|spider|slurp)[/;\s)]|headlesschrome|lighthouse/i;

/// The point as it is read off the wire, or null for anything that is not one.
/// SHAPE ONLY, like `record`: whether a subject exists is game data this worker
/// has not got.
export function usagePoint(b, country) {
  if (!b || typeof b !== "object" || b.v !== USAGE_SCHEMA) return null;
  const s = (x) => (typeof x === "string" ? x : "");
  const subject = s(b.subject), n = b.n === undefined ? 0 : b.n;
  if (!USAGE_EVENTS.includes(b.e) || !USAGE_CID.test(s(b.cid))
      || !USAGE_ROUTE.test(s(b.route)) || !USAGE_LANG.test(s(b.lang))
      || !USAGE_RELEASE.test(s(b.release)) || !USAGE_SHELLS.includes(b.shell)
      || (subject && !ID_PLAIN.test(subject))
      || typeof n !== "number" || !Number.isFinite(n) || n < 0) return null;
  // NOTHING ELSE ABOUT THEM: no IP, no user agent; the country is the edge's.
  return { e: b.e, cid: b.cid, subject, route: b.route, lang: b.lang, shell: b.shell, release: b.release,
    country: /^[A-Z]{2}$/.test(s(country)) ? country : "", n };
}

async function usage(request, env) {
  const { b, err } = await body(request);
  if (err) return new Response(null, { status: 400, headers: CORS });
  // …OR THE EDGE'S HEADER, for a request the edge worker passed on (worker/edge.js).
  const point = usagePoint(b, (request.cf && request.cf.country) || request.headers.get("cf-ipcountry"));
  if (!point) return new Response(null, { status: 400, headers: CORS });
  if (!env.LIBRARY) return new Response(null, { status: 503, headers: CORS });
  // A CRAWLER THAT RUNS THE PAGE (Applebot, Googlebot) boots the app like a
  // reader and would be counted as one. Answered, never written.
  if (USAGE_CRAWLER.test(request.headers.get("user-agent") || "")) return new Response(null, { status: 204, headers: CORS });
  await logPoint(env, new Date().toISOString(), await usageVisitor(point.cid), point);
  return new Response(null, { status: 204, headers: CORS });
}

/// A BROWSER'S OWN ERASURE (/support#usage): every point kept under its id is
/// deleted, and the page takes a new id. The id is the proof — only the browser
/// holding it can name its rows.
async function usageForget(request, env) {
  const { b, err } = await body(request);
  if (err || !b || !USAGE_CID.test(typeof b.cid === "string" ? b.cid : "")) {
    return new Response(null, { status: 400, headers: CORS });
  }
  if (!env.LIBRARY) return new Response(null, { status: 503, headers: CORS });
  const deleted = await forgetVisitor(env, b.cid);
  return new Response(JSON.stringify({ ok: true, deleted }),
    { status: 200, headers: { ...CORS, "content-type": "application/json; charset=utf-8" } });
}

// A `.well-known` document with no extension gets no media type from the asset
// layer, and a scanner that reads the header takes it for something else.
const WELL_KNOWN_TYPES = { "/.well-known/api-catalog": "application/linkset+json" };
// …and the two a registry reads from another origin, which ARD requires to allow.
const WELL_KNOWN_OPEN = new Set(["/.well-known/ai-catalog.json", "/.well-known/agent-card.json"]);

export default {
  async scheduled(event, env, ctx) {
    if(databaseMaintenance(env))return;
    ctx.waitUntil((async () => {
      const f = withDatabases(env);
      try {
        // EACH JOB APART: one that throws never stops the others, and the
        // databases close only once every one has finished.
        const jobs = event.cron === WATCHDOG_CRON
          ? [watchdog(f.env), publishContributors(f.env), mintMerit(f.env), settleMerit(f.env), advanceExplorations(f.env),
            // BADGES: closed periods are archived and granted only when the owner
            // turns the switch on, and the pass never changes the queue's order.
            ...(badgesArchiveOn(f.env) ? [settleBadges(f.env)] : [])]
          : [rollupUsage(f.env), purgeDeleted(f.env), purgeNotices(f.env), purgeFissures(f.env)];
        (await Promise.allSettled(jobs)).forEach((r) => r.status === "rejected" && console.error("cron", event.cron, r.reason));
      } finally {
        await f.close();
      }
    })());
  },
  // THIS REQUEST'S DATABASES (worker/db.js), closed once it is answered. A
  // client connects on its first query, never before.
  async fetch(request, env, ctx) {
    request = websiteRequest(request, env);
    if (request instanceof Response) return request;
    if (new URL(request.url).pathname === CLI_MANIFEST_PATH) return clientRelease(request);
    if(databaseMaintenance(env)) {
      const path=new URL(request.url).pathname;
      if(path.startsWith("/api/") || path.startsWith("/og/"))return maintenanceResponse();
      return await edgeServe(request,env) || env.ASSETS.fetch(request);
    }
    const f = withDatabases(env);
    try {
      return await serve(request, f.env, ctx);
    } finally {
      if (ctx) ctx.waitUntil(f.close()); else await f.close();
    }
  },
};

/// A REQUEST THAT MAY WRITE THE ACCOUNTS: any sign-in step (an OAuth return is
/// a GET that makes a session), and any change to an account, its devices or
/// what the paid half keeps for it.
function accountWrite(request, path) {
  if (path.startsWith("/api/oauth/")) return request.method === "POST";
  if (path.startsWith("/api/auth/")) return true;
  if (request.method === "GET" || request.method === "HEAD") return false;
  if (path === "/api/campaigns" || /^\/api\/campaigns\/[^/]+\/(join|leave|wish|pledge)$/.test(path)) return true;
  return path === "/api/account" || path.startsWith("/api/account/") || path === "/api/notices/read" || path === "/api/feedback" || path === "/api/recommendations"
    || (cloudPath(path) && !READ_ONLY_CLOUD.has(path));
}

async function serve(request, env, ctx) {
    const path = new URL(request.url).pathname;
    // THE SITE'S OWN FILES first, exactly as the edge worker answers them.
    const own = await edgeServe(request, env);
    if (own) return own;
    // THE AGENT DOCUMENTS AND ENDPOINTS, drawn by the worker from one set of
    // constants (worker/agents.js) rather than served as files.
    const agent = await agentRoute(request, env, path);
    if (agent) return agent;
    if (path === BOT_AUTH_DIRECTORY) return botAuthDirectory(request, env);
    // A `.well-known` path is a document or nothing: html here is the SPA
    // fallback claiming a path a client will parse.
    if (EXT_DOCUMENTS.has(path)) return extDocument(request, env, path);
    if (path.startsWith("/.well-known/")) {
      const doc = await env.ASSETS.fetch(request);
      if ((doc.headers.get("content-type") || "").includes("text/html")) {
        return new Response("not found", { status: 404, headers: { "content-type": "text/plain" } });
      }
      if (!WELL_KNOWN_TYPES[path] && !WELL_KNOWN_OPEN.has(path)) return doc;
      const headers = new Headers(doc.headers);
      if (WELL_KNOWN_TYPES[path]) headers.set("content-type", WELL_KNOWN_TYPES[path]);
      if (WELL_KNOWN_OPEN.has(path)) headers.set("access-control-allow-origin", "*");
      return new Response(doc.body, { status: doc.status, headers });
    }
    // THE ACCOUNTS PAUSED (`ACCOUNTS_PAUSED`, a worker var) while they move
    // between databases: a sign-in, a change, a payment's webhook waits and is
    // tried again; what only reads goes on.
    if (env.ACCOUNTS_PAUSED === "1" && accountWrite(request, path)) {
      return new Response(JSON.stringify({ ok: false, reason: "maintenance" }),
        { status: 503, headers: { ...(path.startsWith("/api/oauth/") ? oauthCors : {}), "content-type": "application/json", "retry-after": "120", "cache-control": "no-store" } });
    }
    {
      const r = await oauthRoute(request, env, path) || await communityProjectsRoute(request, env, path) || await contributorProfilesRoute(request, env, path);
      if (r) return r;
    }
    {
      const r = await deviceLinkRoute(request, env, path);
      if (r) return r;
    }
    {
      const r = await contributionRoute(request, env, path);
      if (r) return r;
    }
    {
      const r = await clanRoute(request, env, path);
      if (r) return r;
    }
    {
      const r = await noticesRoute(request, env, path);
      if (r) return r;
    }
    {
      const r = await feedbackRoute(request, env, path);
      if (r) return r;
    }
    {
      const r = await recommendationsRoute(request, env, path, ctx);
      if (r) return r;
    }
    if (path === "/api/campaigns" || path.startsWith("/api/campaigns/")) return campaignsRoute(request, env, path);
    if (path === "/api/merit" || path === "/api/account/merit") return meritRoute(request, env, path);
    if (path.startsWith("/api/auth/") || path === "/api/account" || path.startsWith("/api/account/")) {
      const r = await accountRoute(request, env, path);
      if (r) return r;
    }
    if (cloudPath(path)) return cloudRoute(request, env, path);
    const card = path.match(/^\/og\/s\/([0-9A-Za-z]{10})\.png$/);
    if (card) return shareCardResponse(card[1], request, env, ctx);
    if (path === "/api/e") {
      if (request.method === "OPTIONS") return new Response(null, { status: 204, headers: CORS });
      return request.method === "POST" ? usage(request, env) : new Response(null, { status: 405, headers: CORS });
    }
    if (path === "/api/e/forget") {
      if (request.method === "OPTIONS") return new Response(null, { status: 204, headers: CORS });
      return request.method === "POST" ? usageForget(request, env) : new Response(null, { status: 405, headers: CORS });
    }
    if (path === "/api/s" || path.startsWith("/api/s/")) {
      if (request.method === "OPTIONS") return new Response(null, { status: 204, headers: CORS });
      if (path === "/api/s") {
        return request.method === "POST" ? shareStore(request, env) : shareJson({ ok: false, error: "POST only" }, 405);
      }
      return request.method === "GET"
        ? shareFetch(path.slice("/api/s/".length), env)
        : shareJson({ ok: false, error: "GET only" }, 405);
    }
    // A SHORT LINK OPENS THE WEAPON'S OWN PAGE — its prerendered title and
    // preview, which is what a chat shows when the link is pasted. The page
    // itself reads the id and asks `/api/s/<id>` for the build.
    const short = SHORT_SHARE_PATH.exec(path);
    if (short) {
      const [, lang, weapon, id] = short;
      const page = new URL(request.url);
      page.pathname = `/weapons/${weapon}`;
      const res = await env.ASSETS.fetch(new Request(page.toString(), request));
      const preview = res.ok && await sharePreviewFor(id, env, request.url);
      if (!preview && !lang) return new Response(res.body, { status: res.status, headers: res.headers });
      const headers = new Headers(res.headers);
      headers.delete("etag");
      headers.delete("content-length");
      const own = new URL(request.url);
      let html = await res.text();
      if (lang) {
        const seo = await loadSeoI18n(env, own.origin);
        html = localizeHtml(html, lang, `/weapons/${weapon}`, null, seo);
        headers.set("content-type", "text/html; charset=utf-8");
      }
      if (preview) {
        const image = `${own.origin}/og/s/${id}.png?v=${SHARE_CARD_V}`;
        html = rewriteShareHead(html, preview, own.origin + own.pathname, image);
      }
      return new Response(html, { status: res.status, headers });
    }
    if (path === "/api/qq" || path.startsWith("/api/qq/")) return qqRoute(request, env, path);
    if (path === "/api/world" || path.startsWith("/api/world/")) return worldRoute(request, env, ctx, path);
    if (path.startsWith("/api/user-tasks/")) return userTasksRoute(request, env, path);
    if (path.startsWith("/api/appraise/")) return appraiseRoute(request, env, path, ctx);
    if (["/api/board/work", "/api/board/answers", "/api/board/verify", "/api/board/release", "/api/board/renew", "/api/board/mine", "/api/board/ping"].includes(path)) return verifyRoute(request, env, path);
    if (path === "/api/board/family") return familyRoute(request, env);
    if (path === "/api/board/review") return boardRequestedReview(request, env, ctx);
    if (["/api/board/review/status", "/api/board/calibrate", "/api/board/retire"].includes(path)) return boardReviewsRoute(request, env, path, ctx);
    if (path === "/api/board/sync") return noteFactoryCall(request, env, path, onReply => syncRoute(request, env, { onReply }));
    if (path === "/api/board/ask" || path === "/api/board/adopt") return boardTasksRoute(request, env, path);
    if (path.startsWith("/api/board/orders/")) return boardOrdersRoute(request, env, path);
    if (path === "/api/board/inventory") return boardInventoryRoute(request, env);
    if (path === "/api/board/pages" || path === "/api/board/pages/catalog") return boardPagesRoute(request, env, ctx);
    if (path === "/api/board/requests/status") return boardRequestsRoute(request, env);
    if (path.startsWith("/api/tasks/official/")) return officialRoute(request, env, path);
    if (path.startsWith("/api/board/live/")) return pushLive(request, env, path.slice("/api/board/live/".length));
    {
      const key = liveKey(path);
      if (key) return serveLive(request, env, ctx, key);
    }
    if (path === "/api/ocr/sample") return ocrSample(request, env);
    if (path === "/api/popularity") return popularity(request, env, ctx);
    if (path === "/api/region") {
      if (request.method !== "GET") return bad("GET only", 405);
      const raw = String(request.cf?.country || request.headers.get("cf-ipcountry") || "").toUpperCase();
      const country = /^[A-Z]{2}$/.test(raw) && raw !== "XX" && raw !== "T1" ? raw : null;
      return new Response(JSON.stringify({ ok: true, country }), {
        headers: { "content-type": "application/json; charset=utf-8", "cache-control": "private, no-store" },
      });
    }
    if (path === "/api/board/pending") {
      return request.method === "GET" ? pending(request, env, ctx) : bad("GET only", 405);
    }
    if (["/api/equipment/submit", "/api/equipment/library"].includes(path)) return equipmentLibraryRoute(request, env, path);
    if (path === "/api/board/submit") {
      // A GET here is somebody looking for the board itself, which is a STATIC
      // FILE committed to the repo (`data/benchmarks/boards/`) and served from
      // the CDN — no read path goes through a service.
      return request.method === "POST"
        ? submit(request, env)
        : bad("the board is a static file — see /weapons/<name>, or data/benchmarks/boards/ in the repo", 405);
    }
    // EVERYTHING ELSE IS THE SITE, unchanged. Handing the request to the assets
    // binding is what keeps this script from becoming a thing the site depends
    // on: it adds one path and forwards the rest.
    return env.ASSETS.fetch(request);
}
