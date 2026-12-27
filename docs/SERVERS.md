# Servers

What runs where, and the rule that decides it. Addresses and keys are in
`private/` (`private/qq/bot.json` for the bot and the board server,
`private/hetzner/` for the database, `private/hk/` for the China door); this
file names roles.

## Why a machine exists

A machine is kept for one of three reasons and no other:

1. **State** — the library, the one irreplaceable thing (docs/BOARD.md).
2. **A fixed address** — QQ answers only calls from a whitelisted IP.
3. **Long work** — a fight, a projection, a browser drawing a card.

Everything else runs where it costs no machine (the edge) or no standing one
(GitHub Actions).

## Where a service goes

Asked in this order; the first answer that settles it wins.

1. **Is the problem measured?** A service moves for a failure counted in its
   logs, never to match a picture. A move with nothing measured behind it buys
   nothing and costs a machine.
2. **Who waits on it?** A reader waiting — a chat, a page — puts the service
   near the reader and the platform it answers through. Background work that
   retries on its next cycle can sit across a slow link.
3. **What crosses the link?** A service that reads the database whole each
   cycle belongs beside it; one that pulls deltas does not.
4. **Does it harm the irreplaceable?** The database's machine runs only what
   talks to the database, and only what its disk can spare.

## The roles

| role | where | runs | why there |
| --- | --- | --- | --- |
| edge | Cloudflare | the website fallback, the worker (the door, the factory's API, accounts), the board in R2 behind `cdn.wfsim.app`, the MCP worker, the edge worker; `wfsim-cloud` for money | placed API, shared data and fallback delivery |
| website | configured website host | nginx, the checked static release, same-origin API forwarding, certificate renewal and the read-only `wfsim-dcstat` statistics service (`stats.wfsim.app`) | a direct website entrance; the data core and placed API remain together |
| data core | netcup, Manassas | Postgres, `wfsim-factoryd` over its unix socket, the database tunnel, verified task archives and database backups | the library, and the settler that writes it every second |
| board server | Tencent, mainland | `wfsim-live` (docs/BOARD.md §"The live board"), `wfsim-pg-tunnel` | background: it pulls the facts that moved and pushes the files that did, so a lost push is sent on the next cycle; the data core's disk has none to spare |
| China door | Tencent, Hong Kong | the QQ bot (`wfsim-bot`, its Chrome kept current by `update-chrome.timer`), the complete website entrance at `cn.wfsim.app` and its anonymous board relay (docs/DISTRIBUTION.md §"The relay") | a checked website mirror and API road for mainland readers, beside the bot's fixed address |
| official batch | GitHub Actions | CI, `ship.yml`, and the clock: `queue`, `scores`, `settle`, `survey`, `publish`, `mirrors` | long work with no standing machine |
| distribution | Tencent COS, mirrors | the desktop channel (docs/DISTRIBUTION.md) | reachable from the mainland |

`ship.yml` deploys the bot to the China door and the live board to the board
server (`scripts/ship_bot.py`, `bot.json`'s `live`). The data core's daemon is
deployed with `python scripts/ship_factoryd.py` from the same source commit
after changes to its worker or scripts; `--verify` checks its commit and heartbeat.

An unchanged live board keeps its process and actual `VERSION`. Shipping compares
both checked CI binaries and the complete runtime inventory, including witness
packs and runtime release fields. Commit/release labels and already expired,
valid acceptance entries do not change the running engine; active acceptance
entries and every other field must match. A stable active process
must have started after every runtime, unit and environment-file change; missing,
changed or unknown state uses the normal deployment path.

The board/intake build runs in the pinned Linux container without deployment
credentials. Shipping promotes the exact source/input/target-verified artifact;
the legacy path builds only when no prepared artifact exists. An invalid prepared
artifact stops the release. Compilation never establishes that a remote service
already loaded its files; the remote byte and process-start proof still applies.
After deploying or confirming `/opt/wfsim-board/bin/`, `scripts/ship_bot.py`
stages immutable copies keyed by engine and SHA-256 and atomically rolls the
pinned `wfsim-intake` (`wfsim-board-requested`) and current-engine `describe`
fallback (`wfsim-board-read` and `wfsim-board-producer-1120`) when installed on
that host, restoring the previous pins if a restarted service fails its health
check.

Board code and binaries stay under the deployment root. Persistent state uses
`WFSIM_BOARD_WORK_ROOT`, `WFSIM_BOARD_DATA_MOUNT` and `WFSIM_BOARD_DATA_UUID` from
`/etc/wfsim-live.env`. The production unit requires that configuration. Before
creating state, bounded processing and each file delivery check the real work
path, mounted device, local ext4/xfs type and filesystem UUID. Missing or changed
mounts fail; no work directory is created on the system disk. Shipping does not
create a default state directory or replace this environment configuration.
Before changing live files or restarting intake, shipping runs the new guard
as the unit's actual service user against its configured environment files.
Unavailable storage or insufficient access rejects deployment before those writes.
The loaded-runtime proof checks the selected data root using only these
allowlisted environment values. Mount provisioning, retained-data copying and
the corresponding systemd mount dependency require their own reviewed operation.

An unchanged bot keeps its loaded process. Its single deploy inventory includes
all bot modules, transitive relative imports, generated engine, WASM packs,
stylesheet and images. The active Node process must use that root and have
started after every runtime, unit and environment-file change. Style/package
directory entries must match and remain stable throughout the probe. A file
replaced without restarting, a missing import or an unknown probe cannot skip
deployment. The live proof runs before any co-hosted bot upload.

## Website host

`WEBSITE_TARGET` enables `scripts/ship_website.py` in the release job. It is JSON
with `host` (`user@address`), `port`, `key` and `known_hosts`. The release environment's
`WEBSITE_SSH_KEY` and `WEBSITE_KNOWN_HOSTS` supply the two files. The host receives
the existing CI artifact after the backend and edge workers deploy; it builds
nothing. Every file is verified before an atomic directory switch. Failed health
checks restore the previous directory. Live board files are excluded and remain
served from their authoritative bucket through the backend.

`WEBSITE_MIRROR_TARGET` adds the Hong Kong entrance to the same publication.
It has the same connection fields, with `hostname` set to `cn.wfsim.app`;
the release environment's `WEBSITE_MIRROR_SSH_KEY` and
`WEBSITE_MIRROR_KNOWN_HOSTS` populate `private/hk/website_key` and `known_hosts`.
Both entrances receive the same checked artifact. The mirror uses the existing
COS courier when `BOT_VIA_COS=1`; its temporary object is deleted after transfer.

The mirror installs `deploy/hk-website.nginx`. `scripts/website_config.py`
derives its static locations and discovery maps from `deploy/website.nginx`.
The installer backs up managed configuration, checks nginx before a graceful
reload, and restores its own files and the release pointer after failed health.
The existing bot must keep its active process during this configuration step.
Published board files, public statistics and the work signal go to the public CDN directly;
they do not add placed Worker requests. The anonymous relay keeps its original
origin whitelist and strips cookies.

Local website health ignores environment proxies and waits up to eight seconds
for two fresh connections to read the complete checked release. Only a missing
route may wait for nginx's asynchronous reload; a wrong release fails at once.

A failed mirror keeps publication failed even if the main entrance advanced.
Recovery uses the same qualified source and CI site artifact: rerun the failed
ship job, or load the reviewed mirror target and its SSH files and run
`WEBSITE_TARGET="" python scripts/ship_website.py --site "$CHECKED_SITE"`.
This mirror-only command builds nothing and leaves the main entrance and bot
alone. A fresh ship dispatch can skip an already generated build; that skip
does not recover the mirror. Publication is complete only after both entrances
and the backend serve the qualified release.

`deploy/website.nginx` serves the static release, retains the previous hashed
assets and forwards dynamic routes through `/etc/nginx/wfsim-backend.conf`.
That private include names the backend's HTTPS host, verifies its certificate,
and replaces `X-WFSim-Website` and `X-WFSim-Website-IP` with the shared
`WEBSITE_PROXY_SECRET` and the socket's client address. It never trusts a
visitor's forwarded address. The worker restores the canonical URL and address
only with the valid secret, preserving same-origin checks, OAuth callbacks,
cookies and network independence. Proxy geography is unknown rather than the
website server's country.

Weapon modules serve the weapon's prerendered document and canonical URL.
The browser uses the requested address to open the module.

The Hong Kong include additionally replaces `X-WFSim-Website-Host` with
`cn.wfsim.app`, authenticated with its existing `RELAY_SECRET`. That credential
cannot restore the main site's hostname. The browser's `Origin` and account
cookie pass through unchanged; the backend still authenticates the user's
session and checks same-origin writes against the restored entrance.

The private include's body allowance covers the backend's upload limits;
`worker/live_board.js` owns the board upload limit. It clears upstream `Alt-Svc`
and NEL policies because the website host negotiates its own transport.

The certificate is renewed with certbot's webroot at `/srv/wfsim/acme`.

The website host also runs `wfsim-dcstat.service` as an unprivileged read-only
process on loopback (`127.0.0.1:40111`) behind `/etc/nginx/sites-available/stats.wfsim.app`,
serving the pinned audited `Sim.DCStat` build at `https://stats.wfsim.app` on a
separate origin with no database access and no host-only session cookie sharing.
It samples only `https://cdn.wfsim.app/stats/contributors.json` hourly with
engine polling disabled (`DC_ENGINE_ENABLED=0`) and stores its state in
`/var/lib/wfsim-dcstat`. The independently maintained
[Sim.DCStat repository](https://github.com/ZTKenan/Sim.DCStat) by kenan holds the
service source, read-only API, data-flow and retention rules, and maintenance CLI.
`wrangler.acme.jsonc` routes only HTTP validation paths while DNS still points at
the edge. Its `WEBSITE_ACME_ORIGIN` is the website host's reachable HTTP hostname.
After DNS changes, nginx serves the same validation files directly.

The `website dns` workflow checks DNS read/write access by creating and removing
a temporary TXT record. With `apply=true`, it verifies the host's TLS and release
before changing the two website names. It saves the existing mappings and restores
the Worker domains if a change fails. It checks `CF_DNS_TOKEN`, `CF_API_TOKEN`
and `CF_WORKERS_TOKEN` in order; publishing Workers alone does not grant DNS edit access.

The `website proxy recovery` workflow uses a reviewed root A record receipt to
enable the existing Cloudflare entrance while retaining its origin address.
Its plan checks the release, complete app digest and API before any DNS write.
Apply changes only that record's proxy flag and TTL, and verifies every other
root/www record, Worker route and custom domain is unchanged. Failed health
checks restore the original proxy flag and TTL only while the record still
matches this operation. The before receipt also supports a guarded rollback.
Both DNS workflows share one concurrency group and the release environment.

## Factory capacity and deployment

The online ranking reader runs independently as `wfsim-board-read.service`.
`node scripts/board_read_schema.mjs --http-role <existing-role>` prints its
first-install transaction. Use an administrative session for role creation,
then `SET LOCAL ROLE` to the library schema owner before the schema DDL in that
transaction. An existing mailbox or ranking schema refuses this installer.
It adds no historical mailbox rows or compute orders. The separate
`wfsim_board_read` role can read canonical inputs and update derived ranking
state. Its login credentials are provisioned outside the artifact. Before
startup, an administrator grants `SET ON PARAMETER temp_file_limit` to the
configured reader role; each reader connection sets this limit to `16MB`.

The immutable reader runtime includes `board_result_flow.mjs`, its relative
imports and the locked Postgres client. `/etc/wfsim-board-read.env` supplies
`PG_URL`, `WFSIM_BOARD_READ_SOURCE`, `WFSIM_BOARD_READ_BIN`,
`WFSIM_BOARD_READ_NATIVE_SHA` and the three board data-storage settings. The
source UUID comes from `state_board_input_source`; the native SHA pins the
existing board binary. Give this reader its own work root on the configured
data mount. It does not replace the live board's runtime or state.

Enable only a weapon/ruler partition whose source identities and complete
historical coverage have been qualified. Set `canonical_sources` explicitly
and enqueue its partition key through `board_input_put`. Verify the resulting
complete pages, leaders, actual website and one subsequent source update.
Disabling that partition restores its existing static rows on the next read.
Stopping the reader leaves the last complete snapshot available. Neither
operation changes task admission or computation controls.

The unique daemon pulses `daemon_at` and `daemon_commit` every ten seconds
through its reserved owner session, independently of statistics and their
connection queue. Losing ownership stops the pulse. A heartbeat updates only
an existing snapshot row; it never invents statistics. Successful statistics
alone update the snapshot's `at` and counts, preserving any newer heartbeat.
A first snapshot without a daemon owner carries an expired heartbeat.
The work signal has its own connection and sampling clock; complete snapshot
and demand failures cannot block it or refresh its statistics. The primary,
signal and statistics control pools each have one connection.
`node scripts/task_pipeline.mjs status statistics` reads the statistics control,
dependency readiness, cursor, last complete time and pending-work existence
without counting queues. `pause statistics`
skips complete snapshot and demand reads, including ordinary `--once`, while
all other required ticks continue. `resume statistics` resumes its durable
projection through the existing background connection. Its one-second pump
advances several bounded steps per turn and yields through the existing
capacity duty budget. [COMPUTE_STATISTICS.md](COMPUTE_STATISTICS.md) specifies
sealing, explicit installation and halt recovery.
Controls use the configured library owner connection; the daemon only reads
them. A pause preserves old counts and timestamps and remains visible in status
and daemon logs. Apply the daemon's cancellation-ledger SELECT grant before
using its effective-open work signal.
The fair table and settlement use separate pools from background maintenance. Background jobs run one at a time and use
per-statement and idle-transaction timeouts. The home tally and demand picture
share one rolling score read for a minute; scores remain
the source, and a failed read is retried rather than cached as zero.

`scripts/factory_capacity.mjs` reads CPU availability, including cgroup CPU
quotas, host load and Linux memory/I/O pressure. Expensive demand samples and
the tally back off according to elapsed time and pressure, then recover
gradually. This changes execution budgets, never fairness, witness counts or
credit. Complete statistics attempt a seal after catching up and when their
last sample is ten seconds old; repeated publication retains that sample's
clock. Its compute-cost estimate is kept between ten minutes
and one hour. The tally refreshes
up to ten minutes, preserving a longer configured interval. The daemon records the
resources and measured durations in `factory_findings.capacity`.

Initiator cleanup locks at most 1,000 completed rows per table and uses indexed
state ranges to skip active rows. Task retention archives at most 100 questions
per call in private R2 before pruning; the unarchived daemon call returns zero.
Both skip locked rows. Delivery, recent activity, credit and current calibration
proof keep their retention guards.

Board registration uses the same background lane and adaptive execution budget.
Its `board_admission` dial defaults to zero. Install the additive upgrade printed
by `node scripts/board_admission_schema.mjs` as the schema owner before deploying
the matching worker, daemon and scoring workflow. The upgrade retains every
business row, task, lease, result and credit; it creates no historical tasks at
installation. Verify its functions, privileges and read-only Hyperdrive parameter
probes, then enable the dial for a controlled nonempty registration and official
result pass. Keep it enabled only after the work and its delivery are confirmed.
Inspect database statement statistics and slow/error logs immediately and again
after five minutes. PGlite and local TCP checks do not qualify that transport.
To stop registration, set the dial to zero and retain its durable rows and
cursor. Rollback must preserve accepted results and pending official receipts;
the older explicit `--backfill` adapter remains available for recovery.

`WFSIM_BACKGROUND_DUTY_PCT` sets each adaptive job's wall-time budget
(1–25, default 5), not a CPU utilization limit.
`WFSIM_BACKGROUND_MAX_MS` bounds sample backoff (60,000–3,600,000, default
3,600,000). `WFSIM_BACKGROUND_AUTO=0` keeps the configured clocks. Overrides
belong in `/etc/wfsim-factoryd.env`, not edits to source on each machine.

On an existing database host with PostgreSQL, the versioned schemas and Node
at `/usr/local/bin/node`, `python scripts/ship_factoryd.py --bootstrap` creates
the OS/database role, installs its grants and an initial local-socket environment,
then deploys. The grant sources are `deploy/factoryd_grants.sql` and
`deploy/factoryd_accounts_grants.sql`. Existing environment files are preserved;
`FACTORY_ENV_FILE` explicitly supplies a replacement, with mode 640.

`FACTORY_TARGET`, `FACTORY_SSH_KEY` and `FACTORY_KNOWN_HOSTS` select another
host; otherwise the target comes from `private/hetzner/ssh.env`. R2 credentials
come from the environment or `private/hetzner/r2-public.env`. Neither is in the
bundle. Deployment builds the required indexes concurrently from their schema
definitions, runs every tick once before switching, and restores the previous
daemon if post-deployment verification fails.

The daemon is a singleton per database: a reserved Postgres session owns an
advisory lock and losing that session stops it. Copying deployment configuration
to another host does not create another primary database or a second settler.
Move the active daemon by stopping the old service before starting the new one.

Bulk order refill accepts `--max-open` up to 1,000,000 effective open tasks.
An operator can set a lower watermark to fit the data volume and clearance
budget. The importer counts leased and reserved work toward capacity. Pending
source files have their own intake budget. A committed batch receipt keeps the
source cursor verifiable after its task detail retires.

For a large stock after an order cut, install `deploy/stock_epoch_index.sql`
and `deploy/stock_epoch_due_index.sql` with the active `cutoff`, target
`tablespace` and `lock_wait` for the online build, plus covering partial
indexes on `state_compute_scheduling` (`state IN ('disputed','spot','nondeterministic')`
with `INCLUDE (task_id, opened_at)`, `state = 'open' AND task_id <= cutoff`,
and `verb IN ('simulate_report','optimize_report')`) and `entity_compute_specs`
(`verb IN ('simulate_report','optimize_report')`). The stock-epoch indexes
cover only new open tasks; protected older tasks keep their separate ordered
read, and a cut earlier than the installed index uses the canonical picker.

The unsettled watchdog reads disputes and unstable results across engines.
Its separate spot branch includes the served engine and unknown engines.
Install the covering spot index as the table owner outside a transaction.
Verify the index is ready and valid before checking both prepared plan modes.

```sql
CREATE INDEX CONCURRENTLY compute_scheduling_spot_engine
  ON state_compute_scheduling (fact_engine, id) INCLUDE (task_id, opened_at)
  WHERE state = 'spot';
```

Ranking readers, catalog batches and capture jobs use `WFSIM_BOARD_DATA_RESERVE_BYTES`
for the mounted Data volume. The default is 32 GiB and the minimum is 16 GiB.
Catalog batches also reserve their forecast allocation and WAL headroom.

## Database storage

`python scripts/ship_health.py` installs `wfsim-health.timer`, using the same
explicit target options as the daemon deploy. It runs `scripts/pg_health.py`
each minute on the data core.
It uses bounded read-only SQL and bounded reads of the public ranking catalog and its revision-bound first page. It records
daemon heartbeat, snapshot and inventory age separately, engine mismatch, oldest outstanding publication for an enabled ranking by availability time, settlement
backlog, archive failure, lock holders, idle transactions and resource pressure.
An unsuccessful probe is unknown and degraded, never an empty healthy result.
The monitor neither repairs services nor changes work or credit.

`/var/lib/wfsim-health/status.json` is the latest observation. Its
`events.ndjson` and two rotated files retain at most 6 MiB; the system journal
also receives each observation. An incident id ties repeated samples and the
recovery together. Exit 1 means a completed degraded observation, accepted by
the unit; `status` and `alerts` in the JSON are the health result. An active
timer or service alone does not prove healthy work. A missing or older-than-
three-minutes status file means monitoring itself is stale.

For an incident, save the status and events, `journalctl -u wfsim-health
-u wfsim-task-archive -u wfsim-factoryd --since '30 minutes ago'`, and the board
host's `journalctl -u wfsim-live` plus its work directory's `diagnostics/`.
Match source, engine, generation, epoch and run id before comparing samples.
SQL statements, task bodies, credentials and connection URLs are excluded.
`sudo -u postgres python3 /opt/wfsim-health/scripts/pg_health.py --once` prints
a fresh observation without replacing the retained incident state.

`python scripts/ship_work_calibration.py` installs the named calibration read
before the work-price job uses it. The pipeline role can execute this bounded
function without selecting factory tables. Its query is also the official
calibration API's source. Reads use short read-only transactions, and native
sample bodies remain inside the fitting job.

The inbox reader disables PostgreSQL JIT on its read-only connections. Its ID
cursor seeks the global position primary key, checks pending payloads at their
recorded physical generation and merges the bounded result with legacy and
equipment IDs in the same order. Install the reader function rendered by
`node scripts/build_inbox_schema.mjs --reader` under the canonical schema owner.

Raw inbox retirement uses the library owner's connection on the data host.
Install the build-admission schema before the requested submission upgrade
(`node scripts/board_requested_schema.mjs --upgrade-submit`). Intake readers
keep the original queries until the family input and reader grant exist.
Confirm the family handoffs and matching intake readers before running a watch.
Use `node scripts/raw_inbox_retention.mjs --state <path>` for a resumable read-only
inventory page. With `--watch` it follows the cursor continuously and starts a
new sweep when it reaches the end. Write watches use `--apply` and a separate
checkpoint. `WFSIM_RAW_INBOX_ROOT_RESERVE_BYTES` is the reviewed system disk
floor including spare WAL capacity. Watches pause on disk or host pressure and
resume from the saved cursor. The report's logical bytes describe the inspected
rows. Measure filesystem space independently of row deletion.

Nightly recovery uses `scripts/pg_backup.py` and private R2. Verify the latest
manifest and part digests and rehearse an isolated restore. The manual
`backup.yml` artifact only exports public builds (see `docs/BOARD.md`).

Configure admission in `/etc/wfsim-factoryd.env` before lifting a storage pause.
Set `WFSIM_ADMISSION_PATHS` to colon-separated absolute paths on all PostgreSQL
data, WAL and tablespace filesystems (default `/`). Each must have at least
`WFSIM_ADMISSION_MIN_FREE_MIB` available (default 8192). Low space or a failed
probe delays admission for 30 seconds without claiming work.
`WFSIM_ADMISSION_PER_MINUTE` (default 120) and `WFSIM_ADMISSION_PER_TURN`
(default 8) count intake registrations and expanded nodes together. The rolling
window is local to the daemon and resets on restart. Watch free bytes, WAL
growth and the effective queue while tuning. These limits leave other stages
running and do not change the database pause.

`python scripts/ship_task_archive.py` installs the versioned archive tool and
`wfsim-task-archive.timer` beside the database. It requires the database host's
existing private R2 rclone configuration. `TASK_DETAIL_KEEP_DAYS` in
`worker/task_contract.js` owns the seven-day hot window. The timer runs serial
bounded batches, with eight-second statements and one-second lock waits. Each
pass spends at most thirty seconds starting batches; individual transfers and
the service retain their own timeout. Failed uploads or readbacks leave rows
in PostgreSQL. The archive contains complete questions, answers, closed demands,
engine refusals and dispatch hints; builds, scores and contribution aggregates
remain independent live records.

Leave `settled_prune_on` off (the default) when verified archival is required.
Enabling it allows factoryd to delete settled intermediates directly without
an R2 receipt. Its minimum age is the hot window plus one day. An archive
outage or backlog lasting longer than this margin can still lose detail.

Each object captures 500 tasks by default, bounded at 5,000. After both
objects pass full readback, pruning still locks and rechecks at most 100 tasks
per transaction. `WFSIM_TASK_ARCHIVE_BATCH` in
`/etc/wfsim-task-archive.env` sets the capture target; a statement timeout
reduces that attempt's target. The journal reports capture, publication and
pruning time separately. Capture size changes object overhead, not retention
eligibility or the deletion lock budget.

Archives use `r2:wfsim-pg-backup/task-details-v1/<UTC day>/<batch>/`, outside
the nightly backup's thirty-day expiry. Each gzip object has a final manifest
with question ids, cutoff, byte counts and SHA-256 hashes. This captures history;
only PostgreSQL supplies current state. Archive age does not assert that its
rows were deleted: pruning rechecks both eligibility and exact content under
the question lock. `python scripts/pg_task_archive.py --verify <manifest>` reads
and checks a batch independently. Local status is
`/var/lib/wfsim-task-archive/latest.json`; failures are in the service journal.

`worker/pg/library.sql` sets vacuum thresholds on the factory and board tables:
2% of dead versions plus a fixed floor, with an earlier insert threshold to keep
new pages visible to index-only reads. `scores_pace` covers both time-ordered
score reads and rolling provenance counts; they share one timestamp index.

Routine vacuum makes dead tuple and index space reusable by later writes;
reusable space inside a relation is distinct from free filesystem space.
Maintenance runs serially with a disk budget for WAL, temporary files and any
replacement index, and stops before the reserve is exhausted. `VACUUM FULL`
requires a replacement table and is unsuitable for an almost-full filesystem.

## Database volume lifecycle

Large indexes and temporary query files may use a separate PostgreSQL tablespace
on a mounted data volume. PostgreSQL must require that mount before starting;
a mounted volume is part of the database, even when it holds only indexes.
Move indexes individually with bounded lock waits, or rebuild them concurrently
in the target tablespace to preserve foreground writes. Keep filesystem reserve
for WAL and cancel maintenance before it exhausts that reserve.

Logical database backups include the objects in every tablespace. A restore
must create the tablespace directories and ownership before restoring globals,
or omit tablespace definitions and use `pg_restore --no-tablespaces` on the
custom archives. Provider server snapshots do not include attached volumes.

Before removing a volume, move every table and index back, reset every role or
database setting that uses its tablespace, and drop the empty tablespace. Remove
the mount dependency only after PostgreSQL no longer references it; then unmount,
detach and delete the volume. The destination needs space for the moved objects
and normal database operations.

## One instance

**A service runs on one host.** Two bots claim the same messages, and a chat
sees every reply twice; two live boards take the same submissions and push the
same files. So:

- A move stops the old instance before the new one starts.
- A unit a ship still restarts on a host that no longer runs the service
  idles there (a drop-in `ExecStart=/bin/sleep infinity`) until the ship's
  target names the new host, then is disabled.
- A host runs nothing a role above does not name.

## Where it is heading

Design rules for the next move, each taken only when the first test above
says so:

- **The bot's answer belongs at the edge**, the way the MCP worker answers
  from the engine; the China door keeps only the fixed address QQ requires.
  Discord's interactions are an HTTPS endpoint the edge already can serve.
- **A card is a published product**: drawn when a weapon's heads move
  (docs/BOARD.md §"The heads") and served from R2, so a chat never waits on a
  browser.
- **Official compute is a trusted client of the factory**, asking for work by
  the volunteers' own protocol, not a pipeline of its own.
- **The projector belongs beside the data** once what it publishes makes the
  cross-border hop count, on a disk of its own.
