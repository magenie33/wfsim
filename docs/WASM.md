# WASM: the engine runs in the player's browser

`scripts/build_site_app.py` rebuilds `site/app/` (needs `rustup target add
wasm32-unknown-unknown` + `cargo install wasm-bindgen-cli` at the Cargo.lock
version); wrangler deploys `site/`.

**THE DEPLOY RETRIES CLOUDFLARE, NOT ITSELF.** The deploy command is `bash
scripts/deploy.sh`. It runs `npx wrangler deploy` and retries up to four
times with a 10/30/60 s backoff, but ONLY when the output carries one of the
phrases Cloudflare's own API produces when it is unwell:

```
GET /accounts/<id>/workers/scripts/wfsim/secrets -> 503 Service Unavailable
upstream connect error or disconnect/reset before headers
[ERROR] Received a malformed response from the API
```

Anything else — a wrong binding, a missing `site/`, a bad `wrangler.jsonc` —
fails on the FIRST attempt and says so, because retrying a real error three
times buys nothing and costs the reader three copies of one message. A build
that fails leaves the site on the previous commit with nothing in the repo to
show for it, which is the whole reason this is worth a script: a push that
looks green in git can be a site that never moved.

## Two workers

Cloudflare delivery uses two workers. The website host in `docs/SERVERS.md`
serves the same static release directly and forwards dynamic requests to the
placed backend. The edge worker retains the Cloudflare website entrance and
cached-DNS fallback.

- **`wfsim-edge`** (`wrangler.edge.jsonc`, `worker/edge.js`) runs where the
  reader is and answers the site's own files itself (`worker/pages.js`
  `edgeServe`): the page, its markdown twin, and every hashed file under
  `/asset/`, `/pkg/` and `/ocr/`. Everything else goes to the second worker
  through the `BACKEND` service binding.
- **`wfsim`** (`wrangler.jsonc`, `worker/index.js`) holds the databases, the
  secrets and the crons, and Smart Placement runs it near its Postgres.

**ONE WORKER CANNOT BE BOTH.** Placement moves the whole script, and
`run_worker_first` sends the page and the engine through the script, so a
placed front door carried every reader's download to the database's city and
back (`Cf-Placement: remote-LHR` on `/` and on the module). The two configs
share one assets block, which `scripts/check_edge_worker.mjs` holds equal.
`scripts/ship.py` deploys `wfsim` first, then `wfsim-edge`, from the same CI
artifact after the push. A failed backend deployment stops the release before
the edge advances. Both workers need the same assets because routes passed to
`BACKEND`, including weapon builders, can return the backend's HTML.
`scripts/check_edge_worker.mjs` exercises this publication order and failure
path without deploying. The separate Workers Build (`scripts/deploy.sh`) is
bound to `wfsim`; its command must use only `wrangler.jsonc`, since an edge
config under that bound name would make `BACKEND` call itself.

A request the edge passes on keeps its headers, so the placed worker reads the
reader's address from `cf-connecting-ip` and the country from `cf-ipcountry`
where `request.cf` did not travel.

wfsim.app serves static files only; every simulation and optimizer run executes
on the visitor's own CPU, inside the browser, via WebAssembly. The native local
server stays fully working — it is the dev harness and shares all code with the
wasm build. The frontend talks to the engine only through JSON endpoints
(`/api/meta`, `/api/panel`, `/api/simulate`, `/api/opt-buffs`, `/api/optimize`
+ status/cancel), so the wasm build swaps fetch for a wasm call.

---

## The layers

Code cites these by phase number.

**Phase 1 — the data is embedded.** `engine/build.rs` compiles the `data/` tree
into the engine behind one provider, on native and wasm alike, so nothing reads
`data/` from disk at runtime and nothing assumes a working directory.

**Phase 2 — the API layer.** `webapi/` (`wfsim-webapi`) holds every endpoint
function; the native server keeps only sockets, routing, static assets and the
background-job registry. `wasm/` (`wfsim-wasm`, a `cdylib` over `wasm-bindgen`)
exposes `api(endpoint, body)` dispatching to the same functions, plus the
long-running entries (`optimize`, `simulate_progress`, the shard calls).

**Phase 3 — the optimizer is serial under wasm.** A Web Worker has no threads,
so `evaluate_batch` has a wasm32 branch that evaluates the jobs in order with
the identical per-job seeds — the same results as native, just serial.

**Phase 4 — the transport shim.** The static deployment's `index.html` sets
`window.WFSIM_WASM = true`; a Web Worker (`worker.js`) then owns the wasm
module and `api()` is worker RPC, with optimize start/status/cancel emulated
against it so the progress UI is the same. Unset (the native server), `api()`
is plain fetch. Cancel terminates the worker and re-initialises it.

## One engine a page

**THE PAGE DOWNLOADS AND COMPILES THE MODULE ONCE, and every worker is handed
the compiled `WebAssembly.Module`** (`06-transport.js` `spawnEngine`, the one
place a worker is made). `worker.js` loads nothing but its glue: it waits for
an `engine` message carrying the module, or its `url` when the browser will not
post a module across, or the `cause` of a download the page could not make,
which it reports as its own `load_failed`.

A worker that fetched its own module made a page's every lane a fresh 9 MB
download: eight at once on a run, before the first could fill the cache, and
another for each lane made later — a cancel, a dead lane, the community's
work. On a slow line any of them was cut mid-body, and a page left behind by a
release asked for a module the site no longer served. A module in the page's
memory is none of these.

- **A stalled download ends** (`ENGINE_STALL_MS` with no bytes), and a `cut`
  or `network` failure is tried once more; a failed download is forgotten, so
  the next lane made is the next try.
- **The boot screen's progress is the page's** (`__wfsimBootProgress`).
- **It starts with the page and compiles as it arrives**: `index.html` preloads
  the module, so its download overlaps app.js's rather than following it, and
  `compileStreaming` compiles the body as it comes in.
- `check_calc_recovers.mjs` blocks the module in every worker's own session and
  proves lanes still answer; then blocks it at the page and proves the lane
  fails at once, saying why.

## Code and data

**THE MODULE IS CODE, AND ITS DATA TRAVELS AS PACKS.** `engine/build.rs`
strips each `data/**.yaml` of its comments and sorts it into a pack by how
often it moves (`pack_of`): `data`, what a number is computed from; `text`, the
locales; `site`, the board's bookkeeping, the image map and the market's names.
A native build embeds every file. A wasm build embeds none and answers nothing
until each pack is handed to it (`install_data`, `engine::data::install`), so a
translation, a rescore or a measured weapon is a new pack of a few hundred
kilobytes, and the module a reader already holds stays cached.

- **Published beside the module** under `pack.<name>.<hash>.json`
  (`scripts/data_packs.py`, which finds them through cargo's report of the
  build) and named in `/release.json` `packs`, app.js `ENGINE_PACKS`, a preload
  each, and `mcp/engine.js`'s imports.
- **Every host installs what it calls for**: a call reads `data`, `/api/meta`
  and `/api/warframe/catalog` read `site` too, and `/api/i18n` reads `text`
  (wasm/src/lib.rs `needs`). The
  MCP worker, the bot, the witness and `scripts/wasm_engine.mjs` install all
  three; the page's workers only `data`, handed with the module, because the
  page reads those answers from the build's files.
- **The engine id reads the same files** (`lean_yaml`), so a source note moves
  no engine; `ship_data_packs` holds its list and its stripping to the `data`
  pack's, file for file, and fails the build where they part.
- **…and only what a number is computed from.** A data file is read less its
  prose (the keys of `data/prose.yaml`, which the engine holds only as
  `prose::Prose` and `check_prose` lets be read only in a `describe` module or
  the web api); Rust as its tokens (`scripts/rust_tokens.py`), so comments,
  layout and test-only items move nothing. The overlay's code (`ENGINE_ID_NOT`)
  and `data/surveys/` (`ENGINE_SOURCES_NOT`) are excluded. Rewording a card, a
  rule or a comment moves no engine.

## Answers the build already knows

The catalogs (`/api/meta`, `/api/i18n`, `/api/warframe/catalog`,
`/api/catalogue`) take no body and depend on the module and its packs alone, so
the build asks the module it publishes once (`scripts/engine_views.mjs`
`VIEWS`) and writes each answer beside it as `<view>.<hash>.json`, named in
app.js `ENGINE_VIEWS`; the two every boot reads are preloaded. `api()` reads the file and asks a lane only where the file did not
come. Weapon library routes defer engine and pack downloads until a computation needs them. Other routes start the engine at boot and do not wait for it. The page draws
from the catalog, and the first computation is what waits (`engine.ready`
says how long the engine took).

## Checkpoint / resume (a reload kills the run)

A page reload terminates the dedicated worker, and no browser mechanism
avoids it: a SharedWorker is torn down the moment its last client disconnects,
and a nested `new Worker()` inside one crashes it outright. So the run cannot
be made to survive; instead losing it is made cheap.

- `run_funnel(…, start_round, on_checkpoint)` fires after every COMPLETED
  round with the surviving field, and `start_round` skips straight to a
  saved round taking `alive` as its input. Seeds key off the ABSOLUTE
  round index, so a resumed run draws exactly the numbers an
  uninterrupted one would — pinned by
  `a_resumed_funnel_lands_on_the_same_leaderboard`.
- A checkpoint holds IDENTITIES only — `(ordered pool indices,
  evolution-set index, exilus choice, arcane index)` — so it fits
  localStorage and cannot drift from what the enumerator would produce.
  `webapi::run_optimize_resumable` rebuilds the candidates from them
  (`optimizer::rebuild_candidate`); a checkpoint that no longer resolves
  to any build under the current scope is refused, not silently emptied.
- `jobs_at_start` travels with it: the round schedule is a function of
  the ORIGINAL field size, so deriving it from the (already narrowed)
  survivor list would shorten the schedule and change what round N means.
- The page stores one checkpoint (`wfsim-optimize-checkpoint`) together
  with the REQUEST that produced it, and a resume replays that stored
  request — never one re-derived from the form, which may have been
  edited since. It is dropped on completion, on cancel, when a fresh run
  starts, and after 24 h. Resuming takes a click; it costs minutes of the
  visitor's CPU, so it is never automatic.
- A `beforeunload` guard warns while a run is in flight.
- **The screen is a resume point too**, every 8,192 candidates walked. It
  is the one phase with no rounds in it, so before that a reload during it
  cost the whole pass. A screen cut is `(candidates walked, survivors as
  (sequence number, arcane))` — POSITIONS in the walk, not builds: the walk
  is deterministic, so re-walking regenerates them, and the resumed screen
  pays only to re-evaluate the survivors, not for the scope it had already
  rejected. `a_resumed_screen_lands_on_the_same_survivors` pins the set.
  Only the SERIAL (wasm) screen emits cuts: the threaded screen's heap lags
  its producer, so a cut taken there would not be a consistent prefix.
  Honouring a cut works on both.
- Best-so-far also comes from INSIDE a round, every 4096 jobs. A round is
  one blocking `evaluate_batch` call and round 1 of a materialized scope is
  millions of jobs — round boundaries alone are far too coarse a heartbeat
  to answer a cancel with.
- **The inside of a round is not resumable.** Rounds are the resume
  granularity, so a reload 4 minutes into a 5-minute round 1 replays that
  round.

---

## Build notes

- Static assets are `include_str!`'d into the native server — rebuild
  (`cargo build --release -p wfsim-web`) and restart after any static
  edit. Serve `site/` locally with
  `python -m http.server 8000 --directory site`.
- The UI never uses native `prompt()/alert()/confirm()` dialogs — inline
  inputs only.
- Determinism: per-job seeds are fixed; serial wasm evaluation must
  reproduce native results bit-for-bit (same seed math, same order).
- The optimizer only calls the engine (CORE.md §5).

---

## Gas

**A FIGHT'S WORK IS WHAT ITS SOURCE RAN.** `#[wfsim_gas_macro::metered]`
(`tools/gas-macro`) on a module's top-level fn, impl or trait makes every
function body charge its WEIGHT once per call, every loop its body's weight
each turn and every closure its body's each call — so a `find` over a long
list costs what the list's length makes it. A weight is counted from the
source as written, before any charge is inserted — its expressions and
statements, a loop's or a closure's body left to it — so the count is a
property of the program, the same natively and in wasm, at any optimisation
level, inlined or not. A body of weight 8 or less with no loop charges nothing. The count is per thread (`fight::gas`); a body's
loops add to a stack tally paid in once as it returns. `shard_onto` reads it
around its runs, a shard carries it (`Shard.gas`) and a merge sums it, so any
split of the runs gives the same count. Work is `gas · GAS_PRICE_PER_MILLION /
10^6 + runs · RUN_PRICE` (docs/BOARD.md §"Contribution").

- **WHAT COUNTS IS WHAT A RUN EXECUTES IN THE METERED SOURCES** (`METERED` in
  `scripts/check_gas.mjs`): fight, rules, model, the target, formations, the
  record. Parsing, folding, data loading and the allocator are outside them
  and never count.
- **A NEW FUNCTION THERE CARRIES THE ATTRIBUTE**, or `check_gas` fails —
  whatever its visibility, `pub(in …)` included.
- **A `macro_rules!` BODY THAT LOOPS IS A `metered_expr!`**, or `check_gas`
  fails: an attribute cannot see into a macro, and its turns would count as
  one expression.
- **A NEW VERB** whose work runs in other modules adds them to `METERED`
  (annotating every item), and reads `gas_now()` around its unit of work the way
  `shard_onto` does around its runs.
- **METERED SOURCE IS PART OF THE ENGINE ID.** Changes may move counts. Run
  work.yml before adopting new point prices; performance releases can retain
  the current prices without adopting a new fit.
- **NATIVE AND WASM COUNT THE SAME**, held by `check_gas` on every commit; an
  answer from the native client and one from a browser agree to the bit.
- **Cost:** about 5% of a fight's wall time, native and wasm.

---

## A size claim is made on the wire, not on disk

**Images are SAME-ORIGIN, and the art ships with the site.** `site/img/` holds
every file `data/assets.yaml` references (`scripts/fetch_images.py` fills
`web/cache/img/`, `build_site_app.py` copies it and FAILS the build on a
missing one). A third-party image host is unreliable to blocked from mainland
China; same-origin means that if wfsim.app loads, its art loads.

**A SIZE CLAIM IS MADE ON THE WIRE, NOT ON DISK.** Cloudflare answers `br`, so
the raw byte count is not a number about any reader: a 6.7 MB wasm is
**1,336 KB** downloaded. Judge a change by compressing both sides with the
same brotli. `wasm-opt -Oz` takes 6.74 MB to 5.89 MB, which reads as 13% and
is **-0.3% on the wire**, because it shrinks CODE and 59% of this binary is
DATA. Not shipping the 43% of `data/` that is comments (`engine/build.rs`)
moves it: 1,192 KB to 927 KB, **-22%**. wasm-opt runs anyway, for the 1.5 MB
it takes off the blob this repo COMMITS every build.
The art is Digital Extremes' and this repository makes no grant in it —
`LICENSE-DATA.md` §4. No Warframe or Digital Extremes logo is used anywhere, so
the only mark here stays ours.
A `wiki:` prefix in `assets.yaml` means the CDN lacks that file and the FETCHER
takes it from the wiki; the cached name and the page's URL are the bare name.

## Memory

**A LANE KEEPS ITS PEAK FOR LIFE.** A wasm instance's linear memory grows and
never shrinks, so what a lane holds is the HIGHEST it ever went, not what is
live. Every lane is its own instance, and a reader who gives the board N lanes
pays it N times. The cost to watch is therefore a LOADER's transient peak: a
catalog that builds its whole input at once and then throws it away keeps that
input's size anyway.

- **The weapon catalog holds only parents' inherited fields** (`weapons::catalog::all`):
  the parents are read off the text first, and every other file is parsed,
  merged and converted one at a time. Holding all of them, plus a copy of each
  for the id lookup, made every lane 50 MB where it is now 20.
- **A data pack goes in as bytes** (`install_data_bytes`). wasm-bindgen copies
  a JS string into the module at three bytes a character from its first
  non-ASCII one, so the 4.6 MB pack, whose first em dash is 8 KB in, held a
  lane at 19 MB before its first fight; as bytes it holds 10.6.
- Surveys stay in native test builds; compute lanes carry no survey files in
  their module or data pack.
- **An evolution ladder is read per weapon** (`evolutions::for_weapon`): a lane
  parses the files of the weapons it fights, and `pool()`, every one of them,
  is for the checks that walk the whole catalog.
- **Rare blocks of `AttackSpec` are boxed.** A handful of weapons fill them,
  and inline they put kilobytes on every one of two thousand entries.
- Repeated weapon admissions borrow their immutable reason text. The English,
  structured text and template retain the same fields without one copy per
  form; parameterized and verbatim admissions retain their rendered values.
- **Shared melee inputs reuse immutable rows.** Weapons using the same tree
  and context retain one compiled sequence. A build copies its selected inputs
  before resolving weapon-specific charge, so one weapon cannot alter another.
  The action catalog uses JSON-compatible YAML and decodes directly; a full
  YAML document must not overlap the weapon loader's retained data.
  Only actions referenced by the supported input trees enter the runtime catalog.
- **A lane is warmed with a `rest`, never an endpoint.** The worker answers it
  after the module loads without entering the engine; `/api/meta` is the
  costliest answer there is (~70 MB to build), so a warm-up that asked for it
  left that lane at 70 MB.
- The quick fleet retains screened runs as typed accumulators, serializing them
  only at the worker boundary. Every element order, run and RNG state survives
  promotion to the full measurement.

`check_lane_memory` holds the ceiling. To find where a peak comes from,
profile the native endpoint under `dhat` — its "at t-gmax" view is the number
that matters here, not "at t-end".

## The quick descent across the fleet

The optimizer's search is a descent from each start (docs/OPTIMIZER.md, "The
quick descent"), and it runs on EVERY worker, whatever the number of starts. A
worker is one thread and the page is not cross-origin isolated, so workers
share no memory and none can wait for another; the descent is therefore split
into steps the PAGE drives (`woptQuickFleet`):

1. Worker 0 LEADS: `quick_fleet: { lead, fresh, scores }`. It runs the whole
   descent again on every score it holds — no simulation, and its candidate
   lists and legality are cached between calls (`Fleet`, a thread-local that
   lives as long as the worker). A start that reaches builds nobody has scored
   PAUSES and the next start runs, so one call returns every start's next
   batch: `{ pending: [...] }`. An item is a build, or `{build, runs}` — a
   step screen's short measurement (docs/OPTIMIZER.md, "Each step is
   screened"), answered `rough: true` with its runs (`shards`), or `{build,
   shards}`, a full measurement that continues them, answered with its best
   order's runs (`shard`). The page spreads unmeasured neighbors round robin
   across the slices, then assigns promoted builds by their pilot gas.
   The previous batch's measured worker milliseconds per build size the next
   slices, from two to eight per worker, targeting a second of scoring each.
   The median pilot gas weights each unknown in the mixed batch's estimate.
   It dispatches heavier estimates first. Each slice keeps request order so the
   worker's grouping by run count preserves positional replies. A queue outside
   the leader's full-then-single-short grouping or with unreadable pilot gas
   uses contiguous slices. The page restores the leader's original score order.
2. The page splits the batch across all workers, the leader included:
   `quick_fleet: { score: [...] }` → each build's score and the element order
   it scored best at.
3. Once no start pauses, each finalist is measured by the simulator. A
   multi-worker fleet sends whole replays to free workers; a single worker
   or a single finalist runs directly. The leader retains the original rows,
   rejects missing, duplicate or stale measurements, and ranks in screen order
   on ties. Replays and score receipts travel as opaque JSON strings, preserving
   the run order, floating-point sums and integer work of the serial result.

Worker creation, dispatch and scheduling failures settle the search as an error
and clear all pending calls and watchdogs. Rest calls use the same failure
handling; a returned result cannot overwrite an already failed search.

Every build is scored on the one paired stream wherever it runs, so the fleet
lands exactly where one process does
(`a_descent_split_across_workers_lands_where_one_worker_does`). There is no
time budget: the run goes until every start has settled, with a progress line
and a Cancel in front of it.

## A simulation runs on a worker fleet

**A SIMULATION RUNS ON A WORKER FLEET.** The runs are INDEPENDENT given their
index. Browser pools use the selected CPU share with a ceiling of 16 lanes.
The desktop pool can use every logical processor. Workers may finish in any
order; the page merges their results in assigned run order so per-run gains
remain paired.
Measured on the multi-target ruler with the board's #1 Phantasma Prime build:
**85.7 s → 18.3 s**. THE ENABLER IS THE SEED — each run's dice are a pure
function of `(seed, index)`. THE MERGE IS IN RUST, so there is one
implementation of the arithmetic: the page schedules and collects,
`simulate_merged` computes every field. A `Shard` carries SUMS rather than
runs — 24 KB at a thousand runs against 8 MB — plus one
`(value, rng_state)` per run, because the BENCHMARK FIGHT — the middle run by
the scenario's metric — is what the replay shows; the merge ranks those and
REPLAYS the winner.

**A JSON NUMBER IN JAVASCRIPT IS A DOUBLE**: the 64-bit RNG state travels as
two `u32` halves (`RunKey`), or it comes back ROUNDED and the merge replays a
fight that never happened — every mean matching to the last bit while only the
benchmark fight's own figures (`sample`) disagree. Asserted three times: on
the summary (`eight_shards_are_one_run`), on the whole response
(`a_fleet_of_shards_reports_what_one_worker_reports`), and ON THE WIRE in
`check_run_counts`, the only one that could catch the rounding.

A COMPARISON IS TO A PART IN 10^12, not bit for bit: floating-point addition
is not associative.

**…BUT ONE GROUPING IS ONE ANSWER, ON EVERY TARGET.** Folded the same way —
one run per shard, as the board scorer does — wasm, Windows native and Linux
native produce the same bits: every run and every report field of 90 board
rows across all three rulers, and the published score of each row measured by
the current engine. The tolerance above is for a DIFFERENT grouping and for
nothing else. THE WIRE HAS TO BE LOSSLESS for that to reach the page: a shard
crosses to the merge as text, and serde_json parses a number with correct
rounding only under `float_roundtrip` (`Cargo.toml`) — without it the fleet's
report is a ULP off the scorer's on most rows.
`a_number_read_back_from_text_is_the_same_bits` holds it.

## One executor

**A PERSON'S RUN OUTRANKS BACKGROUND WORK.** The simulator and the quick calc
share the worker pool; a person's Run holds priority for its duration, and
background work yields between pieces, never mid-piece, so the foreground
waits for one piece rather than for the scan (`check_run_outranks_scan.mjs`).

**SOLO AND TOGETHER SHARE ONE BUDGET IMPLEMENTATION.** `ComputeBudget` charges
heavy lane calls, native board calls and optimizer calls to their consumer's
fractional-core time budget. Calls wait before their next safe piece, without
changing the engine request. Concurrent requested shares above 100% are scaled
proportionally; waiting, cancellation and range changes use the same queue.
Metadata and control calls remain available at zero. The browser adjusts ranges
from visible-page scheduling delay; it cannot measure machine-wide CPU idle time.
The control is an average execution budget, not an instantaneous CPU cap. One
engine call is atomic: a long individual fight or legacy search call finishes
before a new budget can take effect. Fixed grouping of volunteer reports and
ordered optimizer scores remain unchanged (`check_compute_ranges`, `check_quick_fleet`).

**THE RUN COUNT IS NOT ONE OF THE THINGS THAT ADAPT.** Adaptation is a property
of the SCHEDULER — how the work is cut up, which lane takes it, what waits for
what. How many runs an answer is measured over decides the ANSWER, and an
answer that depends on the machine reading it is not a measurement: the same
build would score differently on a phone and a workstation, and no two board
rows would be comparable. A slow machine waits longer for the same number. It
does not get a cheaper one.

So what a measured per-run cost buys is what to SAY, never what to compute: an
honest estimate of the time left (`check_calc_eta.mjs`), and an admission when
the answer will take longer than a reader will wait.

## A long sim says how far it has got

**A LONG SIM SAYS HOW FAR IT HAS GOT.** The run count is unbounded and so is
the cost per run: single-target is about a millisecond, a 361-body fight
~28 ms. `simulate_progress` is the wasm entry (its own, not a flag on `api`,
because `/api/simulate` is the one endpoint whose cost is unbounded), the
worker forwards `{done, total}`, and the panel draws a bar, THE COUNT and a
time remaining. The count, because "412 / 1000" is a number a reader can act
on. THE ANSWER IS UNCHANGED — the callback observes and never steers — and the
throttle is in the WASM layer at one message per percent. The remaining time
is hidden below a second and before 5%.
