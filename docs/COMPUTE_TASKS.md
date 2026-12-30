# Compute task modules

`worker/tasks.js` preserves the factory API and composes independent modules.
Business types register verbs and producers in `worker/factory.js`.

The target queue fields and module boundaries are specified in
[COMPUTE_QUEUE_CONTRACT.md](COMPUTE_QUEUE_CONTRACT.md). This file describes the
installed interfaces; target-only rules require separate implementation and
rollout qualification.

[Core seconds](COMPUTE_RCS.md) defines offline cost calibration, pack replay
and trial evaluation for the reference-based dispatch policy.

Ordinary queue reconciliation recovers only work already recorded in the
pending queue. Missing scores, newly added boards and library coverage do not
create tasks through reconciliation. It does not purge pending work. Complete
inventory capture requires an explicit `INVENTORY_ONLY=1` request. Operator
rescore remains an explicit source.

The legacy appraisal calibration endpoint acknowledges its disabled state
without scanning the library or creating work. Completed optimizer measurements
use the same observation entry as simulation.
A matching local simulation requests review only when its numeric result
differs; an engine identifier difference alone does not request review.

Official scoring claims overdue questions before reading inputs.
`fetch_score_inputs.mjs` resolves the claimed board references through indexed
queue, build and fact keys in one repeatable-read snapshot. Its disk spool
deduplicates aliases and preserves batch time/key order for every shard.
It retains at most 40,000 claimed questions, reads 256 calculation keys per
database call and exports only their builds and measurements. Cancelled batches
and missing builds do not enter the scoring input. The release job returns
unanswered leases even when preparation fails.

Scoring never enumerates the complete library or reconciles the queue.
Missing demand registration belongs to queue maintenance's backfill; it cannot
bypass leasing by being handed directly to a scorer. The database service backs up both databases to private R2.
`backup.yml` exports public builds on demand. The scoring artifact contains
only the current run's input.

| Module | Owns |
| --- | --- |
| `task_contract.js` | Canonical identity, witness independence and lifecycle constants |
| `task_ledger.js` | Demand registration, deduplication, withdrawal and durable state access |
| `task_dispatch.js` | Selection, claims, leases, renewal and release |
| `task_usage.js` | Compute-cost accounting |
| `task_verification.js` | Answers, agreement and verified facts |
| `task_delivery.js` | Consumer delivery and retries |
| `task_credit.js` | Idempotent contribution settlement and repayment |
| `task_observation.js` | Read-only health observations |
| `task_inventory.js` | Validation and publication of complete workload snapshots |
| `task_pipeline.js` | Independent consumer controls, bounded backlog observations and progress |
| `build_admission.js` | Leased build registration and bounded workflow-node admission |

The modules import common contracts, not business implementations or each
other. The composition root supplies explicit interfaces. Dispatch receives
lease metadata, demand eligibility, lease notification and usage charging;
it receives no registration, verification, credit or result-delivery interface.
An alternative dispatcher implements the same selection and lease API and is
supplied through the factory's `dispatcher` option.

Verb metadata declares official-producer restrictions. A new registered verb
or producer requires no type-name branch in dispatch. Business callbacks remain
owned by their producers. Lease-notification failure is observed without
discarding the lease returned to the witness.

## Computation identity and admission

A computation ID is the first 32 hexadecimal characters of SHA-256 over the
operation, a newline and canonical entity inputs. The operation declares the
required output: a board measurement, a best-build search or a complete report.
Inputs include the build, fight, seed, repetitions and search scope or budget.
Engine and release identifiers, review tokens, retention windows, upload
consent, source labels and executor thread counts do not participate.

`/api/computation/input` materializes calculation inputs through the actual
fight and search parsers. Simulation uses the existing build canonicalizer,
retaining element pairing and the exilus seat. A riven is identified by its
submitted stats, rolls, rank and polarity; local card names remain source
context. Optimization retains start order and slot positions because the
search algorithm consumes them. Missing mode retains its constructor semantics.
The page, bot and family intake use this same endpoint or Rust function.
`input_schema=1` identifies that admission contract without entering the hash.
An older request producer must reload before admitting persistent shared work;
older volunteers continue to execute compatible work.

`compute_admit_tasks` admits inputs, the current execution round, every trigger
snapshot and current consumer links in one transaction. A nonempty registered
producer, reference and trigger identity are required. Repeating a trigger is
idempotent; changing its payload is an identity conflict. A batch retains all
trigger snapshots while its last occurrence sets the current consumer link.
Deadlines and waiting priority may change without replacing a held lease.

`state_compute_scheduling.id` is the unique computation key. Taking a lease
keeps that entry occupied. Another source joins it and may promote its zone;
it cannot add another queue entry or replace the held lease. Independent
witnesses are execution attempts under that entry. Engine changes neither
reopen results nor recreate disputes.

The queue has three bands, with FIFO order within each zone.

- `00`–`09` serve interactive requests, corrections and operator orders.
  Explicit requests and matching-environment corrections use `00`.
- `10`–`19` serve Merit priority. Personal work defaults to `10` and
  campaign work to `11`.
- `20`–`99` serve automatic orders. Base autofill uses `20`, ordinary
  intake and family autofill use `21`, and periodic refresh uses `22`.

Dispatch selects the first executable
entry by zone, then FIFO position within that zone. A source promotion joins
the destination tail. Dependencies, unsupported capabilities and held leases
are eligibility constraints. They do not block other executable entries.
Sustained earlier-zone work can delay later zones; producer usage and deadlines
do not reorder a zone.

Runtime producers retain their usage rows. Admission initializes a missing row
at the current minimum usage. Charging and timing updates own existing rows.

A build workflow keeps every participating computation occupied until all its
required steps finish, including accepted output, durable delivery and derived
build intake. An ordinary source reuses a finished child while its parent remains active.
A fresh explicit recalculation can require another execution round within that
occupied entry; its input ID and active queue position remain held. Queued or
running requests merge their sources, highest priority and latest required
engine without replacing a held lease. After terminal closure, a new explicit
source may request a later execution under the same computation ID. A confirmed invalidation fences
an attempt within the occupied entry and records its system cause; the parent
continues to refer to its current attempt. Prior inputs and results remain
immutable history.

`relation_compute_task_sources` preserves each trigger snapshot separately from
`relation_task_consumers`, which owns current delivery. Workflow triggers retain
first intake, observations and system commands, even when they coalesce. Task
archives include source relations and immutable requirement snapshots. Delivery
binds the selected result and execution round, so an equal output from an older
round cannot acknowledge a newer request. Failed delivery retries the committed
result and keeps the computation occupied until every live consumer finishes. Missing initiator attribution never implies
a missing source.

Existing queued entries keep their original inputs, IDs, attempts and leases.
The code/schema rollout preserves retained queue entries. After live validation,
`compute_identity.mjs deduplicate-plan` prepares bounded equivalence groups for
retained report/search requests. `deduplicate-apply` merges only proven
duplicates, retaining sources, highest zone and original input/result history.
Running leases, active workflow bindings and pending verification are deferred
and checked again under the application lock. Opaque legacy board references
are deferred until their actual fights can be proven; source-less work is not
removed by duplicate consolidation. Normalization alone does not authorize
replacing a solitary old identity.
Local and offline queues deduplicate new work within their own store. Their
IDs remain held through pending completion deliveries; existing legacy local
entries are not rewritten or cancelled during startup.

### Explicit execution cutover

`task_reissue.mjs` pages unfinished execution rounds under a fixed task-id
cutoff, retaining queue-zone and FIFO order. The operator fences old writers
before applying `compute_reissue_task`. Each transaction records the old-to-new
round mapping, current demand snapshot and pending verification state. Imported
rounds without source snapshots capture their traceable live consumers first.
Untraceable work is reported separately; it cannot be silently reissued.

Reissue retains computation inputs, business scope, sources, deadlines and
capability requirements. It clears both leases, updates active workflow and
review bindings, and preserves historical candidates and contribution decisions.
An accepted result excludes a round from reissue. Repeating the same operation
returns its committed replacement; a failed transaction retains the old round.

Official HTTP answers must name the captured question, task and lease. Internal
official calls cannot omit that binding for a reissued computation. Old leases
and stale task ids cannot settle the replacement. Official release compares
the witness and each captured question, task and lease; a delayed cleanup cannot
release a later claim. Retained-order adoption registers demand without carrying
old candidates or leases. A legal retained request
format still uses the shared modules; its format alone does not select an old
execution path. Maintenance compensation is a separate adjustment ledger.

## Build intake and captured scope

All legal submitted builds are retained independently of frontend rankings.
Native intake preserves canonical mod ranks, riven stat/roll pairing and exact
build identity. It captures the current boards, scenarios, modes and family
relationships without simulating a fight. `scope: "library"` on
`/api/board/check` checks storage legality; ordinary board checks retain each
ruler's eligibility rules.

`build_intake_batch` stores the canonical build, an immutable intake intent,
its interned native plan and the original source bindings. Ordinary bounded
intake commits these writes and its exact inbox acknowledgement in one
transaction. Equipment commits its canonical record with the same
acknowledgement. A legacy mailbox or external family transfer acknowledges
after its own durable write.

The independent `admission` consumer registers the captured workflow and
creates its computation tasks, admitting at most 128
nodes per leased expansion slice. Each slice commits its tasks and source links
with its acknowledgement. A crash retains the obligation; an expired lease can
be reclaimed, and a stale token cannot acknowledge another claim.
The singleton daemon shares a rolling minute budget across intake registrations
and expanded nodes. Its disk reserve and turn limits are in `docs/SERVERS.md`.
Every legal arrival checks
the build's current applicable coverage through indexed measurement keys.
Previously stored scores count independently of frontend rank. Only missing
measurements create ordinary work; an active equivalent computation is shared.
A newly added board is discovered by a later arrival from any board.
Already active expansions keep their captured scope.
A local observation creates correction work only after native normalization
matches the official fight and the database still holds the compared baseline.
Equal values, stale baselines and different environments create no correction.
An enabled requested-board queue owns the captured request or observation.
It runs the same canonical intake without a second raw copy. An independently
admitted family continuation owns its winning input and scope through retries.
Its acknowledgement commits after canonical intake binds the source and plan.

Hourly and live intake share `inbox_reader.mjs`. Existing waiting reviews and
active higher-priority workflow continuations are read first, using their
declared queue zones. Missing source rows are excluded before the priority
limit. Remaining capacity alternates indexed FIFO arrivals with retained
ordinary inputs in bounded primary-key pages. FIFO metadata is created only
for new arrivals; installing the stage never backfills the historical inbox.
Scope enrichment is limited to each selected input. Read connections enforce a
five-second statement timeout and are read-only.

The live reader saves its ordinary scan cursor only after every captured input
is acknowledged and its file hash still matches. Restart retains the cursor;
reaching the scan's end wraps it so newly arrived lower ids are included in a
later cycle. A scan ending is not proof that the inbox is empty. A failed later
read leaves its captured prefix processable and still reports a failed cycle.
Original source ids and observations remain unchanged through retries.

### Raw inbox retirement

A bounded retirement page classifies each original id. A copied request or
family input can retire once the independent owner's payload and source match,
even while the downstream computation is pending. Native intake acknowledges
its own captured rows after it commits canonical custody. Historical canonical
links identify earlier processing while retaining only normalized input, so
they cannot confirm the original payload during a standalone cleanup. Unowned
reviews, workflow inputs, legacy winners, derived inputs and ordinary uploads
stay in the inbox. A legacy parent's success does not establish an input's
handoff.

`scripts/raw_inbox_retention.mjs` reports rows and logical bytes by class in
read-only mode. Each page compares at most 8 MiB of input. Rows larger than
64 KiB stay in the inbox without payload comparison. Write mode locks at most
128 selected rows per page and rechecks size and proof before deleting. A watch
cursor wraps and rechecks skipped rows. The checkpoint holds bounded progress
and counters. No archive is created.

The storage owner can attach the empty arrivals relation while the archive is
idle. Version-four submissions still reach the original relation during the
writer transition. Both relations remain visible to ordinary intake and share
its existing acknowledgement and position rules.

Deploy version-eight submission UUIDs to every writer before running
`begin-precopy-clean --writer-file`. The receipt records the generation,
deployed source, hashed writer checks for `wfsim`, `factoryd` and `pipeline`,
and confirmation that version-four raw writes have ended. Live and hourly
intake continue through the same view and acknowledge both disks. The legacy
source accepts deletions and its captured payloads are immutable during
pre-copy. Queue positions stay in their own relation.

The source scan keeps position-bearing, typed and independently referenced
inputs in a typed table on the attached disk. Immutable R2 parts hold only
ordinary, unpositioned legacy inputs. Each nonempty part is read back and
restored once in an independent database before the source range advances.
An acknowledgement behind the cursor retires its typed copy or records the
exact cold member that settled. A new owner behind the cursor moves the
member to the typed table and records its exclusion from the archive intake.
Both changes commit with the acknowledgement or owner. Each part's
exclusions expire when that part is consumed or retired.

An oversized input stops the cursor. After covering the old source, pause
live and hourly intake and drain or discard their captured files for the cut.
The fence identifies the deployed writer source and generation and includes
hashed readbacks for both stopped consumers and their retired capture
receipts. The cut clears the old parent, attaches the preserved inputs and
activates the archive in one transaction. Existing reads and exact
acknowledgements continue to use the parent and its indexes on each child.

The archive consumer verifies the original part and takes at most 64 members
at a time. Each transaction commits canonical intake, the part offset and
the removal of that slice's exclusions together. The final slice advances
the part and makes its exact object eligible for retirement. The next pass
starts at the committed offset. Both filesystem reserves apply to every
write. The consumer reduces and records the slice
size when it reaches an intake limit. An input that exceeds a limit on its
own remains pending with an explicit blocked receipt.
The storage owner can retire the exact R2 object after committed custody or
an aborted move that retained the original input. Its retirement receipt
advances after confirming the object's absence.
The move records the exact object key before upload and retains superseded
keys until the generation is cut or abandoned. Copy, cut, abort and retirement
use the same private work directory. An upload holds that directory's lock
until its process exits.

An engine-mismatched normalization refusal keeps the request pending; repeated
refusals back off from 30 seconds to six hours so other FIFO entries advance.
To upgrade an existing database, run `scripts/upgrade_correction_priority.sql`
as the schema owner using psql with `ON_ERROR_STOP=1`. Repeat `-v prepare=true`
until zero, run without flags, then repeat `-v promote=true` until all counts are zero.
Preparation preserves historical keys in the dispatch expression indexes.
Promotion retains active computation rounds, leases and answers.

A correction observation's engine identifies its measurement. It does not pin
the workflow's future execution engine. Execution uses the factory's current
compatibility checks; explicit engine requirements and task-round and lease
guards still apply.

Native intake generates standard riven corners for each measured build. It
measures the default corner and any submitted standard corner on the applicable
captured boards. An exact correction
observation for an actual roll outside the standard corners also measures
that roll on its observed ruler and mode. An incompatible target uses the existing
quick optimizer with compatible positions retained, then measures the accepted
result on that captured scope. Derived results continue their parent and never
start another family fanout. Intermediate family candidates can be retained
without advancing the accepted-result continuation.

Family expansion is captured in the transaction that first creates a submitted
canonical build. The creation key is the submitted identity, including when the
original requested measurement uses a separate public riven corner. Family
work uses zone `21` and the same intake, computation and publication boundaries.
Ordinary admission leaves family rows for the independent family consumer.

| Table | Contents |
| --- | --- |
| `entity_build_intake_plans` | Interned immutable native expansion plans |
| `entity_build_intake_intents` | Durable canonical input and captured business obligation |
| `relation_build_intake_sources` | Original source bindings retained after inbox acknowledgement |
| `state_build_admission_work` | Retryable intake and bounded expansion claims |
| `state_build_admission_turns` | Alternating requested and bulk lane selection within a zone |
| `state_build_inbox_positions` | Indexed FIFO positions for new raw arrivals |
| `entity_build_workflow_scopes` | Interned immutable board/scenario/mode snapshots |
| `entity_build_workflows` | One logical expansion, its root build, scope and initial source |
| `entity_build_workflow_expansions` | Frozen compact node plans, including accepted optimizer continuations |
| `state_build_workflows` | Active/terminal state, zone and temporary initiator attribution |
| `state_build_workflow_nodes` | Current dependency, computation, attempt and delivery references |
| `record_build_workflow_triggers` | Every accepted intake, mismatch or explicit system source |

The snapshot is shared across builds; canonical build records remain in the
library rather than being copied into stored plans. Templates and patches
avoid repeating a complete fight inside one expansion. Queue admission is
independent of scope construction: equivalent nodes share the same physical
computation and deliver separately to every consumer.

Coverage refill uses an owner-only entry into the same intake and computation
queues. It joins consecutive Native targets for one build and mode under a
single parent. The scope contains only those rulers. A transaction accepts at
most 32 targets across all its parents and preserves their cursor order and
individual source receipts. Equivalent targets have separate deliveries and
reuse the same task or retained fact. An identical active parent keeps its
existing admission and deliveries. Coverage attaches provenance to its
queued nodes after ordinary admission finishes. Only a task admitted by the
current batch advances its new-task count.

The supplier keeps its existing cursor and task ledger. It binds a batch
to that cursor, then verifies every disposition and task source on a
separate read-only connection before advancing. An uncertain commit without
complete readback holds the current cursor. Existing receipts remain
readable after a process restart or an overlapping batch. Before switching
writers, reconcile the previous receipt and resume at the next ordinal.
The `board_coverage.mjs` session reads one JSON command per verified batch
and reuses separate writer and reader connections to
`WFSIM_BOARD_COVERAGE_DATABASE_URL`. The operator supplies
`operation`, `checkpoint`, `proposal`, `sealed` and `pins` after each
production capacity check. An `admit` submits that batch and a `read`
checks its committed disposition without writing. A missing or uncertain
readback ends the session so the operator can hold that ordinal.
The explicit `scripts/board_coverage_schema.mjs --tablespace=NAME` installer
places these receipts in the capacity-qualified tablespace. Replacing the
workflow admission function preserves its identity, owner, privileges and
trusted search path. The normal library bootstrap leaves the coverage entry closed.

### Bulk order import

`compute_order_import.mjs` streams a newline-terminated JSON order list into the
shared compute ledger. A `demand` row carries the existing factory ask in `ask`,
including its stable `trigger_id` and `due_in_ms`. A `board_coverage` row carries
a Native-captured measurement plan and its exact target. Order kind selects the
admission contract. Producers of these rows share one import cursor, receipt,
queue watermark and restart protocol.

`board_coverage_gaps.mjs --binary=PATH --native=SHA --max-builds=N` writes orders
to stdout and its last library ID and counts to stderr. Use `--after=ID` to
continue a library scan or `--build=ID` to capture one build's gaps. The reader
pages the canonical library and chooses a valid selected measurement as the
anchor for each measured build. Native captures applicable scenarios and modes.
Indexed reads exclude existing measurements and covered in-flight scopes.
Admission rechecks current coverage and uses the existing workflow and delivery.

After the coverage schema, the storage owner installs the output of
`compute_order_import_schema.mjs --tablespace=NAME`. Installations that only
submit factory demands need only the import tables and ordinary compute schema.
The import installer derives its wider board entry from canonical coverage
admission and preserves the existing entry and source receipts. It keeps each
Native parent at its ordinary width. Import tables store progress and physical
task receipts for the existing execution queue.

Run `compute_order_import.mjs run ID FILE --target=N --engine=ID --max-open=N`
using the owner connection in `WFSIM_COMPUTE_ORDER_DATABASE_URL`. Each page
commits the tasks, byte cursor and new task IDs together. Independent indexed
readback validates the receipt. A database rollback can retry the same page
after readback proves the receipt absent. An interrupted run uses the same ID, exact file,
engine and target. `status ID` reads progress, `pause ID` stops at a batch
boundary, and `resume ID` clears the pause for the next run. `--rows=N` selects
the batch size from 1 to 1,024, with 256 by default. `--batches=N --once` gives
an existing capacity supervisor a finite window and returns at the queue
watermark or after a confirmed rollback. The supervisor can recheck its
storage and host-pressure gates before starting another attempt.
The effective open queue count includes leased tasks. Only newly committed
physical task IDs advance the target. Exhausting the file reports the shortfall.

#### Automatic refill

Run the same import with `--refill-config=FILE` on the database host to keep
the file and writer and proof connections open across idle periods. The
service template `deploy/wfsim-compute-order-refill.service` takes the normal
import arguments through its environment file. Use the local PostgreSQL
connection and a fixed verified import ID and immutable source file.
Connections enforce an eight-second transaction timeout, with 16 MiB temporary
space on the writer and zero on the read-only proof connection. The
target or end of the approved source ends the service normally. A subsequent
source uses its own import ID. Stop the previous source's writer before
activating its successor, and start at the next undisposed source entry.

The configuration has `v: 1`, `input_sha256`, `order_epoch` (empty before
a cut), `ready_below`, `max_clear_hours`, absolute `data_directory` and
`wal_directory`, `root_reserve_bytes`, `data_reserve_bytes`, `wal_max_bytes`,
`wal_reserve_bytes`, `max_io_pressure` and `max_memory_pressure`. Set reserves
including an approved batch's peak allocation. The WAL and data directories
must resolve to the data volume. Pressure values are whole-host full PSI
avg10 percentages. Keep the service disabled until the operator qualifies
the input, role, volume paths and production budget.

The first-computation low watermark counts regular simulate and optimize tasks with no valid volunteer evidence on the served engine and no active
lease, dependencies or lane requirement, compatible with the supplied
engine and current order cut. It includes the fixed board input capability.
Each page needs host headroom, the served engine and a fresh demand observation
for the active cut. The measured first-computation rate bounds the fresh-stock
target to `max_clear_hours`. The transaction enforces the approved `--max-open`
ceiling across all phases. Unknown observations wait. A full queue
returns to the low-watermark check. A confirmed lock rollback retries at
the same byte; ambiguous writes go through the indexed receipt and the
same restart protocol as manual import.

For continuous approved stock, use
`run-stock MANIFEST --stock-anchor=ID --max-open=N --refill-config=FILE`.
The manifest holds `v: 1`, `engine`, `order_epoch` and `files`, an ordered
list of sealed sources. Each entry gives `id`, file basename `file`, inclusive
source ordinals `first` and `last`, `input_bytes` and `input_sha256`. The
ordinals must be consecutive and the file must contain one newline-terminated
order per ordinal. The anchor is the first approved import ID.

An existing refill service can use the stock command as its ExecStart.
Publish completely written sources alongside the root-owned manifest and
append their descriptors by atomic replacement. The service requires a
verified final cursor before advancing and waits for another descriptor
after the last source. It reuses each existing import ID and its database
progress after a restart. Keep the sealed prefix in the manifest. The
payload file of a finished source can be retired after its final receipt.
The capacity config supplies the cut and budgets, and the stock manifest
supplies the approved file digests. A different engine or order cut requires
a newly qualified manifest.

Use `accept-stock MANIFEST --stock-anchor=ID --max-pending-orders=N --max-pending-bytes=N`
to register sealed input separately from dispatch. It verifies each new file,
syncs it and its containing directory, and commits its immutable descriptor
before returning an independently read receipt. Its limits count the unprocessed
orders and bytes in that stock. Previously finished imports can join the
initial accepted prefix using their final task receipts.

Use `run-accepted-stock DIRECTORY --stock-anchor=ID --max-open=N --refill-config=FILE`
to dispatch from the accepted database prefix. The directory holds the sealed
files. The dispatcher can start before the first acceptance and continues from
the existing import ledgers after a restart. Keep each pending file available
until its final import receipt. Acceptance counts source orders. Task count
advances when dispatch commits independently verified task IDs.

Accepted coverage stock supports `--parallel-workers=N`. A single dispatcher
reserves queue space and FIFO positions for consecutive pages of one approved
file. Workers may commit pages out of order. A task stays unavailable in the
bulk zone until independent readback verifies the entire reserved window.
Promotion into an earlier priority zone uses its own position. Publication
releases the holds and advances the import cursor in one transaction.

After a crash, the dispatcher resumes the reserved window at the same file
offset with its original cap. Each committed page keeps its physical task IDs.
The serial importer requires a published window before starting a new page.
Released windows leave only the normal import receipts.

Admission reserves computation positions when accepting the intent, preserving
arrival order through deferred expansion. Requested and bulk lane heads share
turns within a zone; the declared zone remains authoritative. Aliases in one
correction share their execution round even when admitted in separate slices.
Proof retraction retires the affected measurement synchronously; execution of
its replacement proceeds through the independent admission consumer.

The daemon gives admission its own connection and control alongside verification,
contribution and delivery. Committed positive progress wakes the next bounded
pass; timers recover missed notifications. Pauses, retry delays and empty passes
remain bounded and do not block the other consumers.

`node scripts/build_admission_schema.mjs --tablespace wfsim_data` emits the
additive installation transaction for an existing task/workflow schema. It
requires the existing workflow indexes, adds a nullable node position and
creates new stage tables without scanning historical inputs or rewriting node
rows. The named tablespace holds the new tables and indexes. Before upgrading
the acknowledgement interface, drain the ordinary and explicit intake runners.
Apply the admission upgrade and the explicit request submit upgrade before
restarting intake with the matching scripts. Unacknowledged rows stay queued.

## Optimization output and retained tasks

An ordinary optimization submits every encountered legal build through the
normal build inbox, including intermediate candidates and final results.
Collection uses library legality independently of board eligibility and retains
paired riven rolls. Upload consent and durable outbox delivery remain unchanged.
Intermediate search scores are not correction observations. New and known builds
check current coverage and enter missing ordinary work in zone `21`. Completed user-visible finalists also pass their frozen final replay and
measured number to the existing simulation review entry. Only an exact official
fight with the same runs and seed and a differing current baseline creates
correction work in zone `00`. Cancelled, rough and refused rows do not qualify.

Selecting an official scenario pins the optimizer's final round to that ruler's
run count. Candidate screening keeps its own budget. The request and precision
label use the same resolver; custom scenarios retain the chosen simulation
count. Review compares normalized actual inputs in the native engine, excluding
inert search controls and capacity layout, without rerunning a finalist.

Family fill is a special optimization whose source identifies its parent
workflow and node. Its accepted result advances that parent's captured scope.
Intermediate candidates stay in the search run unless a shared ordinary source
allows upload through ordinary submit. Purpose belongs to source and delivery
context, outside computation identity.

Previously queued and leased calculations continue with their original inputs,
identities and leases. Disabling an automatic producer stops future creation;
it does not cancel its retained tasks. Existing ordinary optimization outputs
use ordinary submit; retained family-fill outputs retain their special purpose.
No legacy task is rekeyed, reset or recreated for this classification.

## Verification and delivery

Registration, deduplication, source binding and lease acquisition remain atomic
synchronous operations. Candidate answers and verification readiness commit
together before reception is acknowledged. Local validation and canonicalization
remain direct calls. A handoff contains durable identifiers rather than another
copy of the calculation input or result.

Native verification commits accepted output, exact credit decisions and delivery
readiness, then releases its verification claim. Delivery and contribution
consumers run independently on dedicated database connections. An unavailable
consumer retains its readiness marker and does not occupy verification. The
compatibility settlement API can drain these consumers inline for its callers.

Committed readiness wakes the native consumer through a notification containing
only its stage name. PostgreSQL combines equal notifications within one
transaction. Notifications carry no task data and are not acknowledgements;
periodic indexed reads recover missed wakeups. A wake received during a pass
requests another pass without overlapping that consumer. Shutdown drains work
already running.

| Consumer | Durable input | Completion |
| --- | --- | --- |
| Verification | `state_pending_verifications` | Accepted result or waiting decision committed; claim acknowledged |
| Delivery | `relation_task_consumers.delivery_at` | Guarded consumer writes and served acknowledgement committed |
| Contribution | `record_candidate_answers.credit_work` | Selected credit and hourly totals committed exactly once |

The native delivery consumer executes registered SQL adapters. Edge delivery
also supplies callback adapters and historical recovery. Producer eligibility
is applied before the batch limit; handlers retain their own idempotency and
superseded-generation checks. Current consumers read readiness indexes rather
than scanning result history. Historical recovery retains its separate cursors.

`node scripts/task_pipeline.mjs status` reports each consumer's control, durable
backlog, oldest pending item and latest progress. Counts exceeding the observation
bound carry `at_least`. `pause <consumer>` and `resume <consumer>` change admission
to that consumer's next pass; in-flight transactions finish. `run <consumer>`
performs one bounded native pass and respects the control. Commands use the
configured library owner connection. The daemon can observe controls but cannot
change them. Pausing a consumer preserves its work and upstream facts.
`status statistics` reports the complete-statistics pause and last snapshot
without a backlog count. `pause statistics` and `resume statistics` control
snapshot and demand publication independently of the four consumers; statistics
is not a runnable consumer. The work signal and heartbeat continue while its
old counts and timestamps remain unchanged.

Verified task state commits before consumer writes or contribution settlement.
Successful verification remains durable when either fails. Delivery batches
healthy consumers together; a failed batch is retried per consumer so one
failure does not hold successful consumers. Failed demands stay live for
redelivery. Failed contribution credits are repaid from durable answers.
The verifier commits `credit_work` and `credit_at` with its fact, preserving
its exact witness selection, corrected work and payment hour. Recovery consumes
these decisions without repeating verification or reconstructing its policy.
Unpaid decisions protect task detail from retention until payment completes.

Fact commitment marks live demands with `delivery_at` in the same transaction.
A request for an existing fact receives the same durable readiness marker,
regardless of that fact's age. Failed consumers retry after a minute; successful
delivery clears readiness and serves the demand. SQL consumers lock and check
the fact's engine and canonical result plus the demand's identity, registration
time and payload before applying writes. A superseded result or demand cannot
acknowledge replacement work. Pre-upgrade demands retain the bounded fact-time
cursor fallback. Each pass scans one time window, advancing through empty
windows and retaining failed facts for retry. Readiness delivery does not wait
for this historical cursor.

Consumers must make delivery idempotent by their stable demand identity.
Neither a delivery retry nor a repayment creates a new computation. Normal
pack delivery has a bounded number of database calls independent of its rows.
External callbacks must also reject superseded business generations when they
apply side effects; their preflight check cannot span an external service.

## Schema and rollout

Before deploying the Worker or factory daemon, apply the additive delivery
upgrade to the library database as its owner. Print it from the schema source:

```sh
node scripts/task_schema.mjs > task-delivery.sql
psql -d wfsim -X -v ON_ERROR_STOP=1 -f task-delivery.sql
node scripts/computation_schema.mjs accounts > computation-accounts.sql
psql -d wfsim_accounts -X -v ON_ERROR_STOP=1 -f computation-accounts.sql
```

The library upgrade adds `measurement_id` and private review snapshots.
The task id and acceptance time identify a measurement across deliveries.
Each producer supplies the exact selected finish time to the witness write,
including the native clock for an official measurement. A selected task
result and its ordered witnesses commit in one transaction. An empty set
or gaps in witness positions abort the write. A review can restore the
witnesses captured for its own baseline. The watchdog samples the latest
200 selections and reports missing or invalid attribution on tagged
community measurements.

The library upgrade also installs computation records, witness snapshots,
signature counters, score replacement cleanup and optimization retention. Apply
the account upgrade as its database owner and then the daemon grants. Existing
details are shortened only for optimization and appraisal. Public names must
not be enabled before both database upgrades have succeeded.

The verification stage stores `credit_position` with the pending credit so
asynchronous retries preserve the role. The optional owner-run
`scripts/backfill_compute_roles.sql` takes a last scanned answer id (initially
zero) and a bounded page size as PostgreSQL bind parameters. Run one batch
at a time and continue from `through` until it is null. A paid answer needs
exactly one matching proof and room in the unclassified device and hourly
totals. This pass classifies signatures only. It never awards points, creates
recent settlements or publishes a name.

The output installs the captured-workflow tables, inbox view, bounded admission
functions and grants, and adds nullable zone/capability columns. It also adds
nullable delivery and payment readiness, creates their partial
indexes concurrently and installs delivery and retention guards. Run outside a transaction
and confirm `demands_delivery`, `answers_credit_pending` and `compute_scheduling_zone` are valid and ready
before deploying code. The same upgrade installs the restricted inventory reader
and grants its execution to the existing pipeline role. Existing binaries
ignore the additive schema. A lock timeout or failed index build must be
resolved before deployment; an invalid concurrent index must be removed before
retrying. Deploy the Worker and daemon from the same validated commit, then
run normal queue reconciliation only to recover existing pending registrations.
Complete inventory capture remains an explicit operation.
The compute page reads queued orders independently of that scan. Rolling back code
retains the additive schema and inventory; no task or score backfill is needed.

## Complete demand

The stable `calculation_id` is `build_id|ruler|mode` (`calculationId` in code).
Dates and batches are not part of it. Each pending calculation has one
`(build_id, ruler, mode)` queue row; the wire continues carrying this ID as `ref`.
Repeated batches and refresh rounds merge into its original batch and may fill
an absent initiator. Only newly inserted calculations increase a pipeline batch's total.
A unique index enforces the calculation key. Existing pending legacy rows
continue to execute. The periodic refresh generator selects old valid measurements
in bounded pages, captures only the measured row using Native intake, and
registers a zone `22` system workflow. Its source key includes the baseline
measurement time. Admission checks that the baseline is still selected;
fact delivery uses the ordinary review's compare-and-update rule.
Explicit board corrections join the same computation and can promote its round.
Install the current `scripts/build_admission_schema.mjs` output as the
library storage owner before enabling the scheduled workflow.

The demand projection gives a full background-read statement budget when queue
counts or compute-cost estimates need refreshing. The normal budget applies
only while both caches remain valid; their refresh intervals are independent.
`counts_at` retains the queue count's sampling time across file publications.
Pending queue keys and consumer keys are unique, so their counting join needs
no intermediate grouping of every build, ruler and mode.

Each order's `sources` partitions its total into `requested`, `system` and
`unattributed`, using its recorded initiator. Anonymous, account and bot request
tags count as requested; the explicit system tag counts as system; absent or
unrecognized tags remain unattributed. These counts describe recorded causes,
not distinct people, execution devices or complete historical derivation chains.
Report orders use their current scheduling producer, the earliest live demand,
so shared computations count once and family searches retain their own category.

### Durable board registration

Native intake commits each build and its immutable intake intent through
`build_intake_batch` before acknowledging its inbox rows. Legacy board writers
retain their existing computation identities. Their pending business rows own
the obligation; `board_admission_changed` records unfinished registration in
the same transaction, including source changes and deletion.

With `board_admission=0`, registration, explicit board asks, backfill, retained-order
adoption and family-transfer recovery pause without reading source rows or creating tasks. Existing dispatch,
answers, verification, delivery and credit continue. The control does not delete
inputs or pending business orders.

With `board_admission=1`, the daemon and `ship_queue.sh --admit` advance the same
service. Each pass claims at most 250 registrations. Task admission and claim
acknowledgement commit together, after rechecking the source revision. An
interrupted claim expires; a changed source remains retryable. Registration
reuses accepted results and preserves existing task rounds, positions and leases.
Missing source data and refreshes not yet due remain explicitly deferred.
With the dial at zero, the API reports `mode=disabled`, `paused=true` and
`complete=false`. Ordinary maintenance reports retained sources and incomplete
recovery, then leaves registration paused. This status neither fails a normal
maintenance run nor claims that pending calculations have finished.

Historical recovery seeks at most 2,000 existing pending keys after a durable
database cursor. It yields while registration is pending. New writes are captured
independently of that cursor, including keys below it after recovery completes.
`board_recovery_open_max` bounds historical lookahead against an indexed, limited
read of open scheduling rows. A full window leaves the cursor unchanged until
execution frees capacity; new-source registration continues. Concurrent live
admission may exceed this background target, which is not an allocation quota.
Routine maintenance does not export the pending table or restart a historical
scan. Recovery completion describes registration progress, not completed fights.
Full inventory requires an explicit request.

Official scoring exports the exact computation, task round and claim beside
its captured inputs. Its result goes through official task acceptance and
producer delivery, retaining native measurement timing and provenance. Receipt
validation and candidate recording share the scheduling lock. Superseded claims
and rounds cannot supply a replacement's result; matching acknowledged results
can be retried. The scorer advances its receipt cursor only after every result
is acknowledged as a fact or spot check. Older official audit clients retain
their unqualified answer contract.

Full reconciliation captures builds, scores, queue rows and task lifecycle in one
read-only repeatable-read transaction. A lost connection aborts the capture;
partial files never become a published inventory. The engine walks that
snapshot with the existing admission gate before scene pacing. Retired rulers
and refused orphan rows are excluded.

GitHub-hosted Linux full queue maintenance adds an ephemeral 24 GiB swap
file while preserving existing swap. Capture and classifier scratch retain at
least 60 GiB free after allocation; insufficient capacity releases only unused
Android, .NET and GHC SDKs, then stops preparation if the reserve is still short.
Each ruler's temporary output is removed after its ordered merge succeeds.
The swap and scratch reserve are checked again after cache restoration, builds
and intake, immediately before the full capture.
Full reconciliation defaults to two concurrent ruler walks;
`WFSIM_INVENTORY_WORKERS` overrides that budget. The standalone classifier
uses a quarter of available memory for its SQLite pager, capped at 4 GiB.
In-process callers retain the 16 MiB default unless they supply a validated
`cacheKiB` budget, at most 16 GiB. These settings change resources only.

The scan also emits current canonical build records through the engine's
existing normalization, preserving mod ranks, assembly, wielder and explicit
riven rolls. A stored record wins for an identity already in the snapshot.
An absent current identity is bound to its existing source input before its
rows are asked. These insert-only bindings preserve source timestamps and
use no arrival or family-search path. Orphan rows and retired rulers require
no binding. A binding with no canonical source rejects the inventory.

The board adapter derives each candidate's canonical `simulate` question id
from its stored record, ruler and mode. Equal questions count once across
batches, build aliases and consumers. Current-engine verified facts awaiting
delivery count as zero computation. A spot check counts once even when its
board result is still owed. Independent registered consumers and current
verification work join the same question-id union. A missing build record or
incomplete lifecycle export rejects publication.

`factory_inventory_rows` exposes ids, lifecycle, verbs and live consumer kinds;
it exposes no requests or witness identity. Its owner-controlled search path
is captured when the schema is installed. Only the pipeline role receives
execution permission; it receives no direct task-table grants. Business
registration, cancellation and eligibility remain owned by their producers.

The authenticated inventory endpoint stores the classified snapshot without
adding a later database reading. It records input time, source commit, engine
and database snapshot. An older scan cannot overwrite newer inputs, and an
engine change invalidates its cached goal. The snapshot is derived observation
and never task input.

The queue workflow's `inventory_only` input skips intake and publishes the same
complete snapshot, including insert-only canonical build bindings. It stops
before queue admission or cleanup and rejects rescore, weapons, why, day and
cancel inputs. These scans serialize in an independent concurrency group so a
queue mutation run cannot block a requested count. Normal scheduled
reconciliation keeps its existing path.

Each full-inventory phase reports progress every thirty seconds. Its process
RSS, peak RSS, swap, available host memory, scratch space, Linux memory/I/O
pressure and cgroup memory events are recorded when available. The final exit
report retains CPU time and peak RSS; periodic readings survive a lost runner.
Native enumeration retains source records as JSON text for refusal diagnostics;
parsed records are temporary, and validated builds are shared across rulers.
`--inventory-workers 1..8` bounds concurrent ruler walks without changing their
admission rules or ordered outputs. Library normalization retains its shared pool.

### Sealed source consumers

`live_board.sh` defaults to `split_board_pipeline.mjs` through
`inventory_pipeline.mjs --serve`. Intake, normalization, workload inventory,
board projection and remote publication have separate processes and controls.

```mermaid
flowchart LR
  A[Atomic admission and source binding] --> L[Lease and candidate persistence]
  L --> V[Verification commits accepted fact and readiness]
  V --> D[Business delivery]
  V --> C[Contribution settlement]
  D --> S[Sealed normalized source cut]
  S --> I[Potential-work inventory and full QID audit]
  S --> B[Native board projection and independent row audit]
  I --> G[Snapshot-bound workload observation]
  B --> O[Immutable publication package]
  O --> P[Upload and file ACKs; stamp last]
```

Admission, deduplication, source capture, lease acquisition, candidate persistence
and each stage's output/readiness commit remain synchronous transactions.
Cheap validation and canonicalization are direct calls. Durable handoffs divide
independent retries or resource budgets. A batch carries references to committed
input versions; queue-only batches reference sealed input pages rather than
copying their rows into another message store. There is no event per simulated
hit or per small helper call.

The normalizer captures a repeatable-read database receipt, then normalizes
bounded pages through the native operator before opening its short SQLite write
transaction. Record interning, version references and the input cursor commit
together. A sealed cut pins engine, native adapter, normalizer contract, database
snapshot, input time and content digest. Its source invalidations are acknowledged
only after that handoff is durable. ACKs compare exact revisions, so later writes
stay pending. A lost response replays the same persisted receipt. Up to 128
256-key ACK chunks share one SQL call, targeting 4MiB of UTF-8 input.

Raw and canonical records share content-addressed compressed bodies. Source and
measurement versions retain validity intervals. Each consumer binds its own
sealed cut through read-only SQLite attachments and reads bounded pages without
an hours-long read transaction. Neither consumer writes canonical inputs or
copies their complete record bodies. Retention follows the minimum audited ACK;
a fast consumer cannot retire a slow consumer's input. History collection is
bounded and indexed. Protected inputs and unrelated generations remain retained.

Work inventory owns its compact candidate, score, leader, range, pending-work,
owner, membership and QID tables in a separate database. It retains the complete
potential question union, alias deduplication and lifecycle precedence. An
independent raw-input cursor reconstructs queue and task state. A separate sealed
input cursor derives candidates, measurement leaders and default dependencies;
the native gate then checks every expected membership and QID against the work
store, including registration flags. The full disk classifier checks the resulting
QID union and lifecycle precedence. Neither audit trusts production dirty markers
or uses production memberships to restrict its expected enumeration.

Work processing pins the latest sealed snapshot when a new span begins. It folds
every intervening cut in order, persisting each cut's input count, digest and
ordinal progress. New arrivals belong to the next span. One complete audit checks
the pinned snapshot before an atomic cumulative ACK; a crash retains the previous
audited ACK. The source owner validates the entire span receipt before retention.
Audit receipts cover every cut since the source owner's last observed ACK,
including earlier local audits whose replies it missed. Per-cut progress receipts
remain durable until covered; a source may accept an overlapping audited prefix
but rejects a gap or a different source/consumer contract. Intermediate replies
are optional, and source acknowledgement remains monotonic across GC and retry.
This coalesces repeated full audits without dropping lifecycle transitions or
registered obligations whose source disappears. Incremental audits retain their
own input cursor and do not depend on board completion.
Workload publication uses the completed source snapshot, engine and
input time; expired output remains historical and cannot claim a fresh goal.

Board projection consumes actual source and measurement versions directly.
Its independent audit reconstructs native normalization, eligible measured modes,
first-alias ordering, shape winners, entry floors, carried bytes, weapon files,
indexes and state counts. It must finish before freezing a publication manifest.
Its own change cursor derives affected old and current weapons independently
of the publisher's dirty markers. It reconstructs one weapon at a time and
reuses unchanged files only within the same pinned source/native/auditor
contracts and actual file hashes. Source counts advance with committed source
versions and are checked independently from the source changes. Publication
compares the frozen core-file manifest with the completed audit digest.
The stamp includes the audited source engine, snapshot, input time and contract
hashes. Its assembly clock and each measurement's clock retain their own meanings.
Board output does not wait for potential-work enumeration or its audit.

The source owner installs read indexes separately from normalized-value contracts.
Mode-completeness validation uses a partial covering index of exceptional sources,
so each publication page does not scan every source of that weapon. Index-only
maintenance preserves canonical rows, sealed receipts and consumer cursors; an
unexpected existing index definition requires attention rather than silent reuse.

The publisher consumes immutable packages in order and acknowledges changed
files durably, with the captured stamp last. Lost replies retry the same bytes.
Paused or unavailable publication retains packages while projection continues
within its outbox bound. Reaching a limit preserves the checkpoint and reports
backpressure; it never marks incomplete work complete.

`node scripts/board_pipeline.mjs status <work>` reports `intake`, `normalization`,
`inventory`, `projection` and `publication` controls and progress, pending packages
and retained blob bytes. `pause <work> <stage>` and `resume <work> <stage>` affect
that stage's next bounded pass. `deliver <work>` performs one publication pass.
Each consumer owns a kernel-held lock, durable cursor, audit and retry. Pausing
inventory permits audited board output; pausing projection permits inventory.

The source, work, independent work-audit and board databases have separate
`max_page_count` bounds. `WFSIM_BOARD_SOURCE_BYTES`, `WFSIM_BOARD_WORK_BYTES`,
`WFSIM_BOARD_AUDIT_BYTES` and `WFSIM_BOARD_PROJECTION_BYTES` select their bounds.
The work classifier's scratch database uses its audit bound.
`WFSIM_BOARD_OUTBOX_BYTES` bounds publication blobs. Work storage cannot allocate
inside the source or board databases. The filesystem retains an 8GiB reserve,
and the explicit rebuild growth budget covers its capture and generated state.
SQLite caches use 16MiB and disable memory mapping. Each native request contains
at most 256 items and 8MiB; input pages and work-only references keep that bound.

A missing catalog, changed engine, adapter or component contract requires an
explicit durable rebuild task. Startup cannot authorize a full capture, recreate
a missing initialized consumer or replace a retained generation. The controller
pins the expected PostgreSQL generation, filesystem, reason and growth budget.
An uncertain generation start or interrupted full capture requires operator
attention; a verified sealed cut resumes after restart.

```sh
node scripts/inventory_rebuild.mjs status --work "$WORK"
node scripts/inventory_rebuild.mjs request --work "$WORK" --bin "$BIN" \
  --mode board --reason "approved source and consumer rebuild" \
  --max-new-bytes "$INVENTORY_REBUILD_MAX_BYTES"
node scripts/inventory_rebuild.mjs cancel --work "$WORK" \
  --task "$REBUILD_TASK_ID" --reason "cancel this attempt"
```

`WORK` and `BIN` are absolute paths; requesting also requires `PG_URL`.
`INVENTORY_REBUILD_MAX_BYTES` has no default. Admission checks the assessed growth
budget plus reserve against current free space. These limits do not establish
full-population capacity. Cancellation retains partial inputs and task history.
Blocked preparation reports its required action while already sealed consumers
and audited publication packages remain independently runnable.

`replay_split_board.mjs` qualifies a complete frozen capture without PostgreSQL
or remote publication. It verifies every capture hash and binds the native binary,
normalizer and each consumer contract. An optional read-only normalized-source
cache must match the native contract and protected capture; adoption checks every
raw-record binding and inherits no fact, inventory, audit or publication completion.
All facts, queue pages, potential QIDs and outputs still pass through the new stages.
This is source-component reuse, rather than a fresh whole-chain normalization run.
The explicit total budget includes protected external input bytes and generated
state. The optional allocation file bounds all generated files under one directory
and selects a host free-space reserve. An independent operator watchdog monitors
long runs; quota exhaustion retains checkpoints and does not qualify capacity.

Explicit `INCREMENTAL_INVENTORY=0` selects the in-memory adapter. The classic
command-pipe inventory and relational inventory runners have separate explicit
rebuild modes. Select one source owner for a PostgreSQL generation. Engine
changes reuse legitimate facts and never request a rescore.

### Relational inventory runner

Both inventory runners write atomic phase status and bounded rotating events
under the work directory's `diagnostics/`. Source, engine, generation, epoch,
run id, row counts and process memory identify each attempt. Heartbeats update
`updated_at` without moving `last_progress_at`; a failed or interrupted run
retains its last phase and safe error code. Official scoring uses the same
diagnostics for claiming and input capture, uploaded even on failure with a
fourteen-day artifact lifetime. Diagnostic output goes to stderr so ranker
command pipes remain intact.

`inventory_relational_pipeline.mjs` is an alternative, explicitly selected
inventory runner. It requires the existing inventory schema and a binary
directory containing `wfsim-board`, `ENGINE` and `VERSION`:

```sh
mkdir -p /path/to/work
flock -n /path/to/work/inventory.lock node --max-old-space-size=192 \
  scripts/inventory_relational_pipeline.mjs /path/to/work /path/to/bin
```

Invoke another cycle while the returned `pending` is true; otherwise wait at
least a minute. The runner does not install a service or change `live_board.sh`.
Select exactly one inventory coordinator for a database generation. The
ranker coordinator and this runner must not run concurrently, even in separate
work directories. Board publication and queue admission remain separate
consumers; a published inventory count never creates or cancels work.

The native `--inventory-operator` supplies canonical records, admitted ruler
bits, modes, default dependencies, ruler families and the authoritative entry
decision. It holds no library. Requests are limited to 256 items and 8MiB.
The board adapter stores these relationships in SQLite and maintains group
maxima, reverse dependencies and score intervals through indexes. Semantic
comparison keys come from the engine; they do not define execution batches.
Unchanged maxima propagate nothing. Changed maxima visit the conservative
threshold-crossing interval, then ask the engine for the exact final decision.
Parents also invalidate their dependent rank and roll variants.

The first generation streams a complete source snapshot into disk indexes.
Subsequent cuts capture changed identities and lifecycle records without
expanding them into weapon cohorts. Adaptive input pages target 100ms within
the operator's item limit. Byte offsets, pending ranges, candidate jobs and
revision receipts survive process restart. A completed projection precedes
acknowledgment, and source updates after the cut retain their own dirty token.
Publication keeps the captured database clock. An expired cut retains its
baseline and takes a new delta cut; it does not renormalize history.

Engine, binary or algorithm changes require an explicit new rebuild task.
Compatible sealed input and relational checkpoints resume in the same
generation after a stateless native operator restart.
Bootstrap audits the question union with the disk classifier; CI independently
compares membership with the complete native walk. This is a board adapter
with explicit dependencies, not a general incremental SQL planner. A change
affecting every membership still requires proportional output work. The
indexed maximum query may examine multiple high scores when target admission
filters them; the time budget bounds cycles softly, not individual SQL calls.

Apply the additive task schema before enabling this path. When recovery is
required, preserve source tables, checkpoints and the last published inventory
and resolve the reported action before resuming. The legacy
`INCREMENTAL_INVENTORY=0` mode performs full library reads; switching modes is
an explicit operational decision and does not restore an inventory checkpoint.

The community goal sums `demand.json`'s `orders` and displays its update time.
These counts describe actual pending queue entries; admission owns which work
enters them. Leased work remains pending until completion. The page does not
expand the library into prospective work or require an inventory scan. Missing,
expired and different-engine inventory fields cannot hide queued orders.
An empty order list is zero; an unavailable reading is unknown. Failed refreshes
retain the previous reading and its original update time.

The page displays the demand producer's optional queue `clear_hours` estimate
at the last 24 hours' average compute. Missing cost samples or capacity leave
that estimate unknown without hiding the order count. The inventory's separate
clearance observation remains bound to its engine, snapshot and input time.

Each UTC day the queue records its forecast and compares actual completed rounds
at the previous forecast's per-verb prices. A type with no price in that forecast
keeps its own unpriced round count. The comparison reports the measured subtotal
and records a full work total only when every completed round has a price.
Cancellations do not contribute completed rounds.

The queue pipeline bounds intake independently of maintenance. A failed or
timed-out intake retains unacknowledged arrivals and still permits bounded
registration of committed data. The workflow reports
the intake failure after reconciliation; a published inventory does not turn
a failed intake into a successful run.

`check_task_modules` holds dependency boundaries, a new verb and producer,
substituted dispatch, failed consumers, failed credit and idempotent recovery.
`check_task_inventory` holds the full union, admission invariance, completion,
orphan/retired exclusion, extensibility, freshness and older-scan rejection.
`check_incremental_inventory` covers the catalog, frozen cuts, replay and exact
full-classifier audit. `check_incremental_inventory_pg` covers transactional
invalidation, restricted source reads, receipt-only writes and cut publication.
`check_inventory_pipeline` uses the actual ranker and an independent full engine
walk across source changes, retirement, alias deletion and durable processing.


A durable order cut cancels a captured scheduling tail without rewriting its
physical rows. `compute_order_cut_stage(jsonb)` records the operation id, source
receipt, task cutoff, original `(zone, position, id)` keep boundary and cut time.
Install and verify `worker/pg/order_cut_indexes.sql` separately before activation.
Its two online index builds read the existing heaps; they never run in worker
startup, the additive function upgrade or activation.

Pack writes recheck lease availability on the target row so a stale candidate
cannot supersede a valid lease before its ceiling.

Stage precedes the fresh protection snapshot. `compute_order_cut_protect(text,
jsonb)` imports the audited historical and required-parent ids, and
`compute_order_cut_capture(text)` adds indexed execution, previous-credential,
answer, result, verification and prior-round evidence. Preparing writes retain
new execution evidence under the same transaction barrier. Capture commits an immutable completion receipt and starting snapshot watermark
before activation. Preparing protection identities cannot be removed or changed;
new evidence can only grow that set. Activation
checks that receipt and the imported manifest's sorted newline-separated
SHA-256 and count, then commits one activation record. It never rereads
answer or result history. In-flight shared writers make activation refuse
promptly for retry; activation never queues a global lock behind capture. A missing or
invalid prerequisite index refuses activation. The imported historical manifest
is not a substitute for the fresh capture.

`state_compute_work` remains writable and hides cancelled rounds. Indexed
open ranges and finite protected ids supply effective dispatch and counts;
the scheduling write trigger checks again after the activation barrier. New
lease timestamps cannot manufacture protection. Late imported inputs retain
an irreversible cancellation receipt before insertion, so they cannot revive
work or create credit. An explicit fresh user source can open a separate round;
a replay of the cancelled source cannot attach to it. Required issued children
keep their workflow parent, while cancelled pending nodes cannot register.

## Declarative board orders

`worker/board_order_planner.js` plans explicit `builds * rulers * modes` orders
over weapon traits (`beam`, `continuous`, `incarnon`, `adversary`, `aoe`),
weapon classes, explicit weapon or build lists, and policies (`rescore`,
`rescore_all`, `missing`, `all`). `worker/board_order_catalog.js` exports the
engine's weapon traits, sustainable modes and benchmark admission rules, held
equal by `board_order_catalog_matches_worker_module` in `wfsim-webapi`.

`worker/board_orders.js` stores orders in `entity_board_orders` and ordered
entries in `relation_board_order_items` (`producer = 'board_order'`,
`ref = <order_id>|<ordinal>`). Each order reserves a `zone_position` block
(`order_base + ordinal`) in its target zone `00` through `99`, preserving
popularity and score order across bounded admission slices, in-zone `reorder`
and cross-zone `rezone`. `relation_task_consumers.zone_position` retains each
order's position so cancelling one order restores shared computations to the
remaining consumers' exact `(zone, zone_position)`. Rescores open a fresh round
under the canonical `simulate` computation ID and overwrite
`state_board_measurement_selection` in place after independent witness
agreement. `scripts/board_order.mjs` and `/api/board/orders/*` expose `preview`,
`create`, `admit`, `list`, `reorder`, `rezone`, `sync`, `why` and `cancel`.
`wfsim-factoryd` sweeps `state_compute_dispatch_phases` in bounded pages on
startup, engine release changes and periodic safety checks so open
`board_order` and `board_review` tasks pinned to retired engines advance to the
served engine and orphaned stale-engine rows with no live consumers are
withdrawn through `factory_restate`.
`worker/board_autofill.js` (`boardCoverageFill` in `scripts/factoryd.mjs`)
reads ruler families (`base` and `cell`) from `worker/board_order_catalog.js`,
`state_board_rank_winners` and `entity_weapon_builds`, automatically
discovering newly added benchmarks and ladder rungs. It schedules missing
measurements as bounded `autofill-*` `entity_board_orders` waves in Zone `20`
(top builds across all base benchmarks), Zone `21` (each family's top builds
across its sibling scenario variants, full weak-point aim first) and, when
`board_autofill_library_on` is `1`, Zone `22` (deeper ranked winners beyond
top-K by popularity and descending score, followed by complete keyset scans of
`entity_weapon_builds` across all applicable rulers, persisting its cursor in
`state_factory_findings`), ordered by missing partition, base-before-variant,
rank, rivenless-first and 30-day weapon popularity, gated by
`board_autofill_on`, `board_autofill_min_open`, `board_autofill_max_open`,
`board_autofill_batch`, `board_autofill_top_base`, `board_autofill_top_family`,
`board_autofill_library_on` and `board_autofill_queue_ceiling`.
`familyBoardPass` in `scripts/board_requested_intake.mjs` shares the same
Zone `20..22` open-queue watermark (`board_autofill_max_open`) before admitting
new same-weapon-family transfers into Zone `21`.
`scripts/check_board_orders.mjs` verifies these invariants on PGlite.


Cancelled scheduling, consumer and workflow history may remain physical.
Garbage collection does not subtract effective counts a second time. Activation
neither refills work nor changes producer admission controls. Complete workload
inventory reports are unavailable while a cut is active; effective PostgreSQL
queue counts remain authoritative. Restoring a full inventory report requires
separate qualification of its captured cut membership.


## Device throughput and refill

Both protocol 8 paths call `factory_refill` when a queued client has room
and requests work. Install the SQL from `node scripts/compute_rcs_schema.mjs`
before the Worker. An older Worker can continue using its pack parameters.

The device/time index supplies at most one full upload plus one answer
within the shorter of the lease and pack horizons. Only native, non-void
volunteer answers from this engine count. The oldest timestamp anchors the
clock. Each later receipt contributes its batch size and elapsed wall time
since the preceding receipt. Weight both by `exp(-age_ms / sync_low_ms)`.
This measures delivered throughput including transport and idle time.
One timestamp or expired history gives a bootstrap grant. A repeated receipt
adds no answers. The estimate has no separate storage or effect on credit.

For row sizing use the greater of measured milliseconds per row and the
valid client estimate. Buffer time covers the mean receipt interval plus
one population standard deviation per slot, with a floor of `sync_low_ms`
and a ceiling of `pack8_ms`. A grant can fill one slot's share up to the
requested time and the remaining capacity after live leases. An empty
device can take one indivisible row. Returning unnamed leases immediately
frees room. Spare deferral leaves the first-pack gate open.

RCS dispatch uses the weighted cost and elapsed time of completely
priced intervals. Direct prices and validated estimates share the precedence
rule in `docs/COMPUTE_RCS.md`. A slower local estimate scales throughput down by the
ratio of measured to local row time. Subtract the full reference cost of
live leases. Unpriced leases or missing calibration use row sizing.
The original demand and measured demand both participate in scarcity
checks. Task order, account fairness and independent witnesses apply
before any work is granted.

## Independent witnesses and credit

Dispatch uses the current device holder and devices linked directly through a
shared account. After unlinking or a transfer, that link restricts verification
for 30 days. A link does not authorize private work or move credit. Two devices
linked through different accounts on an intermediate device do not inherit
each other's links. A device without a known holder is its own witness.
A shared network also excludes a pair. Different networks alone do not prove
that different people operate the devices.

Every work request resolves current links. The verifier checks again in a
single account read per batch before forming a quorum. Credit recovery and
the settlement shadow use the same independence check. During account read
failures, retry settlement with the original evidence. A claim commits its
audit cursor in the same database transaction. The watchdog rechecks retained
rounds and selected scores using the owner at the credit hour, including a
first claim of previously unassigned hours. A new claim supersedes an older
cursor. The scan looks back 30 days, visits up to eight devices per pass, and
limits each device to 500 recent answers and 250 current build records. A pass
submits at most four different board repairs through the existing review
path. It never invents missing evidence. An official proof needs no replacement.

A current measurement that loses independent support is retired pending a
fresh independent review, with its exact measurement clock as the precondition.
An active factory result with insufficient support moves to official spot
review. The official reviewer must actually answer a spot check even when
its answer matches the recorded result. Official reviews require a running
official worker. A queued check alone supplies no additional witness.

After a joining engine has two independent matching answers that differ from
the served result, further picks skip that round for that engine. A void
answer cannot close the pair. Work already issued may finish. Proven work
on a different result can receive verification credit but cannot sign the
selected result. A cooldown, a review, or a change of the selected result
never reverses settled credit. Weekly and monthly counts still follow their
UTC periods.

### Deployment and monitoring

Apply the account upgrade from `node scripts/computation_schema.mjs accounts`
and the read grants in `deploy/factoryd_accounts_grants.sql` before starting
the updated daemon with `PG_ACCOUNTS_URL`. Apply the library task upgrade,
then deploy the matching daemon and Worker. The SQL-only dispatch upgrade
is also available from `scripts/dispatch_phases.mjs install-sql`. Neither
upgrade enables a paused workflow.

Compare fleet facts per five minutes, unused grants, verification latency,
and the share of divergent answers across comparable engine windows. Treat
the official spot backlog separately from disputes, nondeterministic tasks
and the pending volunteer verification queue. Inspect the oldest due
`state_witness_claim_audits` row and any `watchdog_failed:witness_claims`
finding before treating a quiet interval as complete.

The unsettled watchdog probes the last answer per question. It includes
disputes and nondeterministic work across engines. A spot check with a known
engine different from the served engine is outside the alert.

Run `node scripts/retire_stale_spot.mjs --engine=<served-engine> --batch=100 --limit=1000`
with the library owner's `PG_URL` and optional `PG_SOCKET` for a read-only preview.
Each page checks the public release against the supplied engine. Add
`--apply --operator=<name>` to withdraw delivered historical spot checks.
The batch bounds candidate rows per statement and the limit bounds withdrawals
per run. An active lease, pending verification, live demand or missing delivery
for the selected result prevents withdrawal. Each committed batch records its
operator, reason, time, engine counts and question/task/result keys under
`retire_stale_spot:<run>:<page>` in `state_factory_findings`. The result,
witnesses and selection history remain subject to normal archive retention.
A failed page leaves prior receipts intact. Repeat the preview for skipped
locks or remaining work.

## Campaign dispatch

Apply the SQL from `node scripts/compute_campaigns_schema.mjs library` to
the library and `node scripts/compute_campaigns_schema.mjs accounts` to the
accounts database. Install the matching `worker/pg/sync.sql` functions and
daemon grants before enabling `campaigns_on`. Community creation has its own
switch, `campaigns_community_create_on`.

`syncCampaigns` projects active work into `state_campaign_open_tasks`.
For a linked device, `campaignDispatch` selects a fraction of pack requests
using `campaign_pref_share_pct`. Under operator load the fraction becomes
`campaign_pref_floor_pct`. With `campaign_yield_to_zone00` enabled, eligible
zone `00` work takes precedence. Personal exploration retains its preference.
The picker checks witness independence for both first computations and
verification, then fills spare slots from `factory_phase_candidates` without
duplicating a question.

Campaign preference leaves the shared queue order intact. Merit crowdfunding
can promote individual rows into zone `11`. The preferred lease record in
`state_campaign_preferred_leases` lets settlement release the whole reserve
for a volunteer completion. See [Compute campaigns](BOARD.md#compute-campaigns)
for pledge refunds.

## Volunteer dispatch phases

The current task round and its linked candidate answers own the result. The
dispatch index projects one representative independent witness per answered
engine. One anchor represents a first computation on every other engine.
Within each business zone the picker skips whole incompatible owner/network
groups, merges eligible verification prefixes in FIFO order, then fills from
first computations. A device still passes the complete eligibility check.
Official arbitration and compatibility joins retain their existing rules.

The refill controller counts compatible, unleased first computations. Its
low mark covers first computations completed in the last five minutes, scaled to the
poll interval and the last successful refill duration, with the configured minimum for bootstrap. When measured throughput
is available the clearance allowance bounds fresh stock. The total admission
ceiling, input approval, host budgets and order-cut checks still apply.
Protocol 8 reports `independent_witness` when all indexed work requires a
different witness. Pack tasks carry `dispatch_phase`; factory-call doubles
7 and 8 record first computations and verifications granted, respectively.

A new empty database starts with a complete index. For an existing database,
apply the phase schema and matching sync procedures as owner. Their transaction
is rendered by `node scripts/dispatch_phases.mjs install-sql`. Run
`PG_URL=… node scripts/dispatch_phases.mjs build` to backfill in committed
pages. Concurrent writes maintain their phase within the same transaction;
a failed page resumes from its committed checkpoint. A new cut invalidates
the checkpoint. The daemon also advances one bounded page on its queue
maintenance clock, independently of the statistics projection. Until completion, claims use the existing eligible FIFO
picker. The read-only `status <engine>` command reports ready first and
verification counts up to its stated count ceiling. Rebuild before qualifying
the picker after an order cut.
