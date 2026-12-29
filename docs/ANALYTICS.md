# Analytics: how many people use WFSim, and how well

**Goal.** Answer two questions with numbers instead of guesses: *how many
people use wfsim.app*, and *how well do they use it*. Not marketing
attribution — where visitors come from is recorded as far as the site that
sent them, and no further. It records which module and which weapons are
exercised, and whether a visit produces a RESULT or nothing.

## Why the edge cannot answer it

Combat simulation and search run locally. `api()`
(`web/src/static/app/08-checkpoint-api.js`) dispatches to worker RPC on the
static build, so those completed calculations cannot be counted from network
requests. Accounts, usage points and community work still contact the server.
Cloudflare's own counts are also biased in ways that cannot be
filtered out on the free plan:

- **`/asset/*` and `/pkg/*` are `immutable`**, so a returning reader requests
  neither; the wasm count is new devices plus one re-download per release, and
  rises with how often the site ships.
- **Unique visitors are per IP.** Mobile IPv6 in China rotates, so one reader
  is several.
- **Crawlers, `.env` scanners and Cloudflare's own Early Hints fetches**
  (user agent `bastion early hints` / `nginx-ssl early hints`, answered 504)
  share the same counters. Referer and ASN are not queryable on the free plan.

The static mechanics indexes, articles and method pages send an `app.view` when
the HTML document becomes visible. These pages share the application's browser
ID, expiry and privacy controls on the same origin. Their routes are `mechanics`
and `method`; article subjects include the slug with underscores. A view adds
the browser to the web audience. Calculation-result counts still require a
result event. Markdown, JavaScript-disabled visits and automatic language
redirects send no article view. Separate origins have separate browser storage.

The edge is not an audience total: direct-origin requests are absent and
proxied subdomains can add unrelated traffic. Audience and results come from
the usage points below, and every count is read from the unsampled log.

## Reporting audience

Internal and public reports use the same definitions. Report observed browsers,
result-producing browsers and returning browsers, with their source, calendar
window and coverage. Browser ids are not exact people: storage resets and
multiple devices can increase them, while privacy choices and failed points
leave activity unobserved. Do not choose a larger source for a better-looking
number or infer a precise human count from requests, IPs or browser traits.

Preserve raw observations. Separate confirmed automation with its evidence;
uncertain traffic remains labelled as uncertain. A geography, hosting network,
headless trait or absence of a pointer alone does not establish automation.
Heuristic filters must be disclosed alongside their unscreened observations.

## Rules

- **A referrer is its HOST, never its path**: which site sent a reader, not
  which page. A page the browser prerenders is not counted until it is opened.
- **Same-origin, first-party.** Points post to wfsim.app itself. A third-party
  host that mainland China blocks would under-count exactly the players WFSim
  is for — no Google Analytics, no `static.cloudflareinsights.com`.
- **Event names derive from the DOMAIN, never the UI.** A renamed event is a
  permanently broken time series, because history cannot be backfilled. The
  vocabulary is `USAGE_EVENTS` in `worker/index.js`, and
  `scripts/check_usage_events.mjs` holds the page to it.
- **What the server records is never sent as a point.** An account made, a
  sync turned on, a payment: the accounts database already holds each one, and
  a second count of it is two numbers that disagree. A point counts only what
  the server cannot see — a page opened, a form left half done.
- **A DEVICE IS ITS TRAITS, NEVER ITS MODEL.** A user agent or a model list goes
  stale with every new device, and the questions are about traits: tapped or
  clicked, room for the editor, cores for the community's work, an in-app
  browser that limits downloads. Each trait is a handful of classes, so a point
  cannot single a device out; the user agent is read for the two in-app
  browsers alone and never sent. What a device DOES is measured where it can
  be — `compute.background` — rather than inferred from what it says it is.
- **No PII, no cookies, no accounts.** One random `wfsim-cid` in localStorage,
  clearable like every other `wfsim-*` key. No IP, no user agent is written.
- **AUDIENCE MEASUREMENT, AND NOTHING THAT WOULD STOP IT BEING ONE.** Counting
  runs without asking because it meets the conditions European regulators set
  for measuring a site's own audience: the purpose is WFSim's own use, nothing
  is shared or joined to other data, the reader is told and can object, an id
  lives at most 13 months (`USAGE_CID_DAYS`, `wfsim-cid-born`) and a point
  at most 90 days. A change that breaks one of these — a longer life, a third
  party, a join to an account — needs consent first, and is a different design.
- **A BROWSER CAN DELETE WHAT IS KEPT UNDER ITS ID**: `/support#usage` posts
  the id to `/api/e/forget`, which deletes its rows from the log, and the page
  takes a new id. The stored visitor is the id's hash, so only the browser
  holding the id can name its rows.
- **Global Privacy Control or Do Not Track set: nothing is sent.** Nor after
  the reader turns counting off on `/support#usage`, which also says what is
  counted and shows the browser's id — the footer links there.
  **That page states what is true now and promises nothing further**: when an
  account can be linked to a visitor, it changes in the same commit.
- **A crawler that runs the page is not a reader.** Applebot and Googlebot boot
  the app; the worker answers a point whose user agent is a crawler's
  (`USAGE_CRAWLER`) and writes nothing.
- **Only the live site and the desktop shell send** (`LIVE_HOSTS`,
  `07-usage.js`). A dev server or a check on 127.0.0.1 never writes the live
  log.
- **English ids only**, the same rule as wiki URLs.
- **Fire and forget.** A point is never awaited and a failure never reaches the
  page.

## What is collected

`track(event, subject, n)` in `web/src/static/app/07-usage.js` posts to
`POST /api/e`; the worker validates the shape and writes the point to the log
(`usage_points`, §"The log"), the only place a point is kept.

**Once per (event, subject) per page load.** A point says a reader got this far
with this thing, not how many times: forty edits to one build are one build.
Recommendation usage events count browser interactions, not votes. They contain
no account or build identifiers. Retained votes and permanent points come from
the accounts database; its current vote rows exclude withdrawn recommendations.
Weapon page kinds replace route hyphens with underscores, including
`weapon_build_library` and `weapon_riven_analyst`.

| event | fires when | subject | `n` |
| --- | --- | --- | --- |
| `app.boot` | the page has its catalog (`/api/meta`, the build's file or else the engine) | how the page was reached: `reload`, `back_forward`, `from_site`, `direct` or `from_<referrer host>`; a reload a newer release caused is `release_idle` (the page reloaded itself) or `release_asked` (the reader clicked) | ms since navigation |
| `app.view` | a page was drawn | page kind (`home`, `weapon_builder`, `weapon_simulator`, `warframe`, …); each account page is its own kind — `login`, `signup`, `reset`, `account`, `account_sync` (`AUTH_VIEWS`) — and a page an extension mounts names its own (`authView`) | — |
| `app.usable` | the visible route finished drawing and crossed two animation frames | page kind | ms since navigation for the initial route, since route entry for an in-page navigation |
| `recommendation.view` | a recommendation control becomes visible after account availability is known | entry: `library`, `preset`, `preset_info` | signed in: 0 or 1 |
| `recommendation.ready` | a visible control has a canonical identity and is enabled | entry | signed in: 0 or 1 |
| `recommendation.click` | a recommendation or withdrawal control is clicked | `<entry>_recommend` or `<entry>_withdraw` | signed in: 0 or 1 |
| `recommendation.signin` | a guest leaves to sign in, or returns with a valid recommendation intent | `<entry>_start` or `<entry>_return` | 0 on departure, 1 on return |
| `recommendation.error` | recommendation data or an action fails | `<entry>_<stage>_<reason>`; account points and history reads use `account` and `history`; reasons are fixed categories, never error text | — |
| `partner.view` | a language-scoped partner placement enters the viewport (≥50% visible) | `<partner_id>_<slot>` (`home`, `support`, `footer`) | — |
| `partner.copy` | a partner code copy button is clicked | `<partner_id>_<slot>` (`home`, `support`, `footer`) | — |
| `partner.click` | a partner outbound link is clicked (primary or middle click) | `<partner_id>_<slot>` (`home`, `support`, `footer`) | — |
| `partner.inquiry` | the partnership-note toggle is opened | `<slot>` (`home`, `support`) | — |
| `app.longtask` | the route's performance window is flushed, where Long Tasks are supported | page kind | longest observed main-thread task, ms |
| `app.blocking` | beside `app.longtask` | page kind | sum of each task's duration above 50 ms |
| `app.interaction` | the window is flushed and Event Timing reported an interaction | page kind | maximum observed event duration, ms; not a field INP estimate |
| `app.error` | this page's own code failed uncaught — another origin's script (an extension) is not counted | `boot` (the app did not start), `script`, `promise`, then where in our own file — `<kind>_<app\|nona\|page>_<line>_<column>`, read against that release's committed `site/asset/` bundle: a place, never the message; prefixed `foreign_` when the page's skeleton (`USAGE_SKELETON`) is missing a part this code never removes — a page an extension or a translator took apart | ms since navigation |
| `app.device` | the page has its catalog | what the device can do, in coarse classes: `<input>_<width>_<browser>` — input `touch`, `mouse`, `touchmouse` (touch first, a mouse too), `mousetouch`, `nopointer`; width `narrow` (≤640 px), `medium` (≤1024), `wide`; browser `wechat`, `qq` (their in-app browsers) or `browser` | the logical cores, rounded down to 1, 2, 4, 6, 8, 12, 16, 24 or 32 |
| `engine.ready` | the page's engine module compiled and its data packs arrived (docs/WASM.md §"Code and data") | — | ms since navigation |
| `engine.fail` | an engine worker failed to load, or stopped answering | why — `worker_load_stale` (a newer release no longer serves this page's files), `worker_load_offline` (the site did not answer either), else `worker_load_<cause>` where the worker said where its load broke — `glue` (the script beside the module), `network` (the module's or a data pack's fetch, made once a page — docs/WASM.md §"One engine a page"), `http` (a status not ok), `cut` (the body broke or stalled mid-download), `compile` (bytes that do not compile), `memory` (an instance the browser would not allocate), `data` (a data pack the engine would not install), `unclassified` (none of these) — and `worker_load` where it said nothing (`worker.js` itself did not load), `worker_load_timeout` (never said a word), `worker_silent` (stopped answering after it had) | ms since navigation |
| `engine.fail_lane` | beside an `engine.fail` of a lane, where it was lost | `<pool>_<sight>_<call>`: pool `reader` (the reader's own lanes) or `board` (the community's, 69-board-work.js), sight `shown` or `hidden` — a hidden tab is throttled or frozen by the browser — and the call the lane was running: the endpoint without `/api/` (`simulate`, `meta`, …), a message kind (`shard`, `merge`, `rest`), `load` before the lane ever answered, `idle` with none | minutes the page had been out of sight, 0 when shown |
| `view.weapon` | a weapon route opened (excluding bot card renders) | weapon id | — |
| `view.warframe` | a Warframe route opened (excluding `prototype`) | frame id | — |
| `view.companion` | a Companion route opened (excluding prototype scopes) | companion id | — |
| `view.mod` | a standalone `/mods/<Name>` page or the inspector drawer opened for a mod | mod id | — |
| `view.arcane` | a standalone `/arcanes/<Name>` page or the inspector drawer opened for an arcane | arcane id | — |
| `builder.weapon` | the weapon panel computed a build with ≥1 mod | weapon id | — |
| `builder.warframe` | the Warframe panel computed a non-default build (excluding `prototype`) with anything set — a mod, arcane, shard or Helminth ability (and in a framed pane, only after an edit) | frame id | — |
| `builder.operator` | the Operator builder answered for an explicit school/Artifact edit or a standalone saved Operator preset (never the untouched `operator_floor` default or a passive framed pane) | focus school id (empty if none chosen) | — |
| `builder.riven` | a custom riven was edited and saved | — | — |
| `builder.companion` | a card was seated on a companion build | companion id | — |
| `builder.enemy` | a custom target was edited and saved | — | — |
| `simulator.start` | a Run Sim began | weapon id | runs |
| `simulator.run` | a Run Sim finished (not stopped) | weapon id | runs |
| `optimizer.start` | a search began, or resumed | weapon id | — |
| `optimizer.run` | a search finished (not cancelled) | weapon id | seconds |
| `operator.run` | a weapon simulation, weapon optimization or Warframe APL simulation finished with a linked saved Operator build | focus school id | runs (when applicable) |
| `compute.background` | the page holding this browser's community work came back after 10 minutes or more out of sight | `kept` (a task finished meanwhile), `frozen` (none, and the browser froze the page), `stopped` (none, and at most one beat of work: held without a word), `idle` (it ran and was handed nothing) | minutes out of sight |
| `share.create` | a build left the page | weapon id | how, the first way per load: 1 link, 2 text, 3 share sheet, 4 image copy, 5 image download |
| `share.entry` | a build left the page | where the panel was opened: `bar` (the build bar's button), `finder` (a board build in the finder), `optimizer` (a search's finalist), `simulator` (the result), `profile` (a verified build on a user profile), `preset` (a saved build row), or `riven_analyst` (a riven analysis report) | — |
| `share.open` | a shared build landed in a reader's app | weapon id | — |
| `board.open` | a board build was opened into the builder | weapon id | — |
| `board.submit` | a build reached the board's inbox | weapon id | — |
| `desktop.download` | a desktop download link was clicked | — | — |
| `door.seen` | a greyed option naming another page was drawn: the share panel's, for readers it does not sign for | the way in: `share` | — |
| `door.open` | a page was reached by a link that names its way in (`?from=`), which is then taken off the address | the way in: `topbar`, `menu`, `share`, `support`, … | — |
| `door.out` | an outbound link marked by an extension (`data-ext-out`) was clicked (primary or middle click) | the link's declared target id | — |
| `account.state` | the server has answered whether this browser is signed in | `signed_in` or `signed_out` — never which account | — |
| `presets.saved` | the page has its catalog | `presets` or `customs` | how many this browser holds, board rows opened into a bar not counted |
| `nona.open` | Nona's panel was opened | — | 1 with a key set, 0 without |
| `nona.ask` | a reader message was sent to her — never its text | — | which reader message of this conversation it is |
| `nona.concise` | concise mode was switched in her settings | — | 1 on, 0 off |
| `road.probe` | once a day per browser, 15 s past boot, `board.meta.json` was fetched by each road in turn — direct from `cdn.wfsim.app`, where the page reads it (docs/DISTRIBUTION.md §"The relay") | `direct_ok`, `direct_failed`, `relay_ok`, `relay_failed` | ms the fetch took, or until it failed |

Framed panes (`?embed=1`) suppress passive lifecycle and view events
(`app.boot`, `app.view`, `app.device`, `app.usable`, `app.longtask`,
`app.blocking`, `app.interaction`, `view.weapon`, `view.warframe`,
`view.companion`, `view.mod`, `view.arcane`, `engine.ready`, `account.state`,
`presets.saved`, `road.probe`) because the host page already reports them;
explicit edits and errors inside a framed pane still report.

Route performance flushes 30 seconds after usable, when hidden, on leaving the
route or on page exit, subject to the same once-per-event-and-subject rule as
other usage points. Unsupported observations are omitted. The window includes
startup work for the initial route and main-thread work since entry for later
routes. These are browser observations, not engine-worker CPU measurements;
usable marks the visible shell after route drawing, not completion of every
background request. No input text, event target or raw interaction is sent.

An `engine.fail` from a visitor with no `app.boot` is a reader the site lost
before it could do anything — the one failure the edge cannot see.

## The log

**EVERY POINT, UNSAMPLED, AND THE ONLY SOURCE OF EVERY COUNT**: one row each in
`usage_points` (`wfsim` database, `worker/usage_log.js`) — its instant and day;
the visitor as the first 128 bits of the SHA-256 of the browser's id; the event,
subject and `n`; the first path segment the page was on (`home`, `weapons`,
`operator`, …; `other` for anything unexpected); the page language; `web` or
`desktop`; the release id; and the country, from the edge.

- **Kept 90 days** (`USAGE_LOG_DAYS`), deleted by the daily cron; after that
  only `usage_days` remains.
- **No pipeline role is granted it**, so the public library backup cannot read
  it; the server's own dump holds it like the accounts.
- **A failed write is a point missing**, logged and never the reader's: the
  endpoint answers either way.

## Reading it

```
python scripts/usage.py                    # last 14 complete UTC days
python scripts/usage.py --days 28 --shell web --summary
python scripts/usage.py --before 2026-11-06 --json
```

It needs `PG_URL` naming a role that owns `usage_points`. It prints, per day,
visitors and visitors with a result; each module's visitors; the top subjects
per event; and visitors by landing route, language, shell and country.

`--before` is an exclusive UTC date, today by default. Explicitly selecting
tomorrow includes today and marks it partial. `--shell web` or `desktop`
filters every read; the default reports both separately and their deduplicated
union. `--summary` reads only visitor aggregates; `--json` emits the same
report without visitor identifiers. Counts are browsers with observed points,
not exact people; a missing point is not evidence of no traffic.

Daily, whole-period and weekly visitors are sets of browser ids over their
calendar windows, never sums of daily counts. A result uses `RESULTS`;
returning visitors were seen in the seven calendar days before the window.
The two weekly windows are consecutive seven-day periods ending at `--before`,
including dates without observations. The report reads seven extra days for
returning counts and states its observed coverage; counts near the log's
beginning may lack their full lookback.
The grouped read aggregates one calendar day at a time within one SQL
statement, preserving one snapshot without sorting the whole window at once.

Countries `XX`, `ZZ`, empty or invalid are `unknown`, never `overseas`.
A browser observed in multiple markets is also unknown for the window;
its total visitor count remains one. A direct website proxy without edge
geography supplies `XX`, while a verified CDN edge behind it may forward its
two-letter country code; treat routing changes as a boundary when comparing
audience geography.
The log report classifies its source points; already kept daily totals retain
the classification used when they were written.

It also ranks the **most active visitors** — by days seen, then results — under
the first eight characters of their hash. A visitor is a browser and nothing
more; it becomes a person only if they tell us the id `/support` shows them,
and then `python scripts/usage.py --visitor <id>` lists everything it sent.

### Content editorial radar

```
python3 scripts/content_radar.py --days 28 --trend-days 7 --families
python3 scripts/content_radar.py --market china --slot melee --min-visitors 15 --prior 5 --json
```

Read-only editorial breakdown over `record_usage_events` through `scripts/pgq.mjs`
(`PG_URL`, including `pglite:<dir>`). It separates 28-day breadth (`reach`) from
weapon test depth (`tested`), rolls up Riven families with exact cross-variant
distinct browser sets, ranks 7-day Bayesian-smoothed surge
(`recent / (prior_weekly_avg + prior)`), classifies weapons into reach/research
quadrants, and lists mod and arcane lookup heat. Items below `--min-visitors`
are tagged as low-confidence observations, and `--json` emits aggregate metrics
with no visitor identifiers.

## The edge

The two sources split by what they answer. **The log answers who uses the site
and how**: visitors, results, modules, popularity, and every number said in
public. **Cloudflare answers whether the site runs**: requests, cache, status
classes, countries by IP, each worker's exceptions, and whether a cron ran.

```
python scripts/cf_traffic.py               # last 7 UTC days, with wrangler's login
python scripts/cf_traffic.py --days 3
```

Nothing from the edge is stored or fed into a count, and Cloudflare keeps it
only for its own retention. With `PG_URL` set the script prints the log's
visitors beside the edge's unique IPs. Compare the two and never sum them: they
differ by design (§"Why the edge cannot answer it"), so a gap that suddenly
widens can mean crawlers rose, the page stopped posting or routing changed.
Direct website delivery bypasses Cloudflare's proxy and its HTTP visitor
counts. Domain totals can still include proxied subdomains; that traffic does
not replace the missing website coverage. Mark a routing change as a boundary
in edge trends and use the usage log to compare audience across it.

## Community compute

The machines that compute the board are read from the server's own tables, never
from points — `verifiers` and `verifier_hours` already hold every result a device
sent (docs/BOARD.md §"Contribution"):

```
python scripts/compute.py            # every day verifier_hours holds
python scripts/compute.py --days 7 --before 2026-10-27 --json
```

Per UTC day: devices that sent results, those new that day, results, the hours
their fights took, the work credited, and each device's hours online. Then how
many of each day's new devices came back, how concentrated the work is, and the
devices computing in each hour of the day. Totals only: it reads the device ids
to count them, prints none, and never opens the accounts database. It reads
the library through `scripts/pgq.mjs` from whatever `PG_URL` names — the
tunnel to `pg.wfsim.app` (docs/BOARD.md §"Postgres").

`--before` is an exclusive UTC end day. The JSON receipt contains submissions,
credited work, participating devices, active device-hours and client-reported
elapsed time, with no device ids. Work is in billionths of a credited point;
it includes each credited witness, not a count of unique facts. Client elapsed
time is not a hardware-independent CPU-hour benchmark. Compare equal windows
and the same work units when assessing infrastructure capacity.

## Factory calls

**WHAT A VOLUNTEER'S CALL COSTS THE SERVER is measured, not guessed.** Every
call to `/api/board/work`, `/answers`, `/verify`, `/release`, `/renew`, `/mine`
and `/points` writes one point to the Analytics Engine dataset
`wfsim_factory_calls` (binding `FACTORY_CALLS`), apart from readers' points so
`USAGE_EVENTS` is untouched (`worker/factory_calls.js`). Schema 1:

| column | holds |
| --- | --- |
| `index1` | a salted hash of the device id (the id is its secret, never stored) |
| `blob1` | path |
| `blob2` | protocol, `""` when the call names none |
| `blob3` | HTTP status |
| `double1` | schema |
| `double2` | database calls — a statement, or a batch pipelined as one |
| `double3` | statements |
| `double4` | summed database wait ms; simultaneous account and library reads may overlap |
| `double5` | wall ms of the call |
| `blob4` | protocol 8 sync request with no held rows (`foreground`), with held rows (`refill`), or asking for no work (`maintenance`) |
| `blob5` | sync outcome, including `grant`, `spare_deferred` and `empty`; empty when the dispatch decision was never reached |
| `double6` | tasks granted by the sync |
| `double7`, `double8` | first computations and independent verifications granted |
| `double9`–`double14` | three count/sum-ms pairs for CLI pack handoffs at one, two and three total slots |
| `double15`–`double17` | one uniformly sampled handoff in ms per slot limit in this acknowledgement |

A handoff spans the preceding row's compute finish and the next pack's first row starting on the same runner. Cold starts, pauses, releases and standalone searches have no sample. The next completed row carries the sample in its outbox. Only acknowledgements count; a retry after a lost reply may repeat a sample. Divide the sum by its matching count. For median or P95, weight each sampled handoff by its matching count times `_sample_interval`. A zero count means no observation. Outstanding waits have no completed handoff yet.

Worker calls per device-hour and database calls per call are read from it;
`check_board_verify` ratchets the database calls of a protocol 7 ask and send.
The database's own side is `scripts/factory_pulse.mjs` (read-only).

## Retention

**The log keeps 90 days; `usage_days` keeps the totals for good.** The site
worker's cron (`worker/usage_days.js`, 00:30 UTC) writes each finished UTC day
the table lacks into the `wfsim` database, FROM THE LOG ALONE: per event, subject
and market the visitors and points; the day's visitors — `all`, `result`
(by the same `RESULTS` as `usage.py`, which `check_usage_events` holds equal),
`returning` (seen in the seven days before) and by country; and exact rolling
28-day (`POPULARITY_DAYS`) and 7-day (`TREND_DAYS`) deduplicated browser
snapshots (`reach_28d.*`, `reach_7d.*`, `tested_28d.weapon`, `tested_7d.weapon`)
for `market = 'all'` (true cross-market distinct browsers) and per market
(`china`, `overseas`, `unknown`). Totals only; no visitor id is kept. A trend
longer than a quarter is read from there:

```
psql "$PG_URL" -c "SELECT day, market, visitors FROM usage_days WHERE event = 'visitors' AND subject = 'all' ORDER BY day"
```

**A DAY THE LOG DOES NOT HOLD WHOLE IS NEVER WRITTEN**: the first is
`USAGE_LOG_FROM`, so the table has no rows between the last day the retired
sampled copy gave it and that one, rather than a short day that reads as a dip.
`returning` on the log's first seven days sees only the days before it the log
holds, so it reads low there. `sampled` is set on legacy sampled rows and on
rolling `reach_*` / `tested_*` snapshots whose window opens before
`USAGE_LOG_FROM`. A day is written whole and never revised. Its `visitors`/`all`
row goes last and marks it kept, so a run that stops part way is redone, and a
missed run is made up by the next.

## Shown publicly

**THE POPULARITY RANKING** on the home page (`15-home-hot.js`), from
`/api/popularity` (`worker/popularity.js`): over the last 28 finished UTC days
(four full weeks), every category ranks by exact deduplicated browser reach
(`reach_28d.weapon`, `reach_28d.warframe`, `reach_28d.companion`,
`reach_28d.operator`, `reach_28d.mod`, `reach_28d.arcane`), while weapon test
depth (`tested_28d.weapon` — browsers that finished a simulation or search) is
exposed separately under `tested`. One browser visiting an item across multiple
days or markets counts once. `?market=all|china|overseas` selects the market
slice (cached per market for an hour at each edge). When the newest finished day
lacks rolling snapshots, the endpoint falls back to 28-day daily sums. The page
shows each item's PLACE and relative heat bar, not the count. Totals the cron
already keeps; `/support` says it is shown. Nothing new is collected for it.

## Not collected

Referrer PATHS (a referrer is its host), campaign tags, Google Analytics, and any
third-party script on the critical path. No event is joined to an account, and
none carries a build beyond its weapon id or any text a reader typed.
