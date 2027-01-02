# User calculation tasks

The top-right task center observes calculations started on their existing
pages. Those pages own configuration and submission. The center owns waiting
order, progress, cancellation, retry, executor transfers and saved report links;
it has no separate creation or configuration form.
The entry reserves two tabular digits for its active count and shows `00`
while idle.

## Types and executors

`USER_TASK_TYPES` supplies a request schema, validation, presentation, execution,
artifact storage and result links. `USER_TASK_EXECUTORS` supplies admission,
execution and cancellation. The queue interprets neither game inputs nor
result numbers. Adding a type does not require changing its lifecycle.

Simulation, optimization and saved-riven appraisal use the durable queue.
Appraisal uses `headlessRivenGainRequest`, followed by
`headlessAppraisalReplay`, the search and grade used by the chat workflow.
Appraisal reads current published rows after its official replay. Final search
measurements and simulations share the unified build observation flow described
in `docs/COMPUTE_TASKS.md`; intermediate search candidates only submit builds.
Saved cards remain editable in the original riven editor. Text import uses
`readRivenLines`, shared with chat and screenshot stat naming. A batch is an
atomic group of independent requests; each retains its own result and retry.

`UserTransientTask` represents automatic work. A new quick-calculation input
replaces its single slot and invalidates the previous generation. A live scan
retries a lost worker call once; cancellation or a new generation ends retries.
Its details retain worker health and the existing calculator reset. Work this device does
for other players appears separately and reads the existing contribution log.

`board-review` observes an independent review triggered by a matching official
simulation or completed optimizer finalist. Its persisted outbox and remote identity survive reloads without
holding a local calculation lock. Completion delivery creates the outbox before
it is acknowledged. Hiding an observation leaves the shared review running.
The server owns its verified number; browser storage keeps only linkage and
submission state, with at most fifty observations.

Local and offline work remains available without server registration. The local
queue deduplicates queued and running entries by computation ID within this
browser's store; the shared queue deduplicates globally. Each source retains
its own frozen context, authorization and completion delivery. Queue history IDs
remain separate from computation IDs. An appraisal additionally identifies its
grading ruler. Removing task history retains result artifacts and pending
source deliveries. Admission and cutover rules are in
[COMPUTE_TASKS.md](COMPUTE_TASKS.md).

## Local ownership

Acceptance freezes the request and its origin before awaiting storage. IndexedDB
`wfsim-user-tasks` stores lifecycle, ordering, artifact references, checkpoints
and pending commands/events. Acceptance is acknowledged after its transaction
commits. Progress is an in-memory observation broadcast between tabs.

Its object stores separate individually keyed tasks (`entity_calculation_tasks`),
reports (`entity_calculation_reports`), weapon-indexed lightweight report
metadata (`entity_report_meta`), completion records
(`record_task_completions`) and pending commands (`state_task_commands`).
`state_task_queue` retains ordering by identity, including completion and command
order, together with a monotonic revision. State mutations diff against a warm
snapshot when revisions match, issuing targeted puts and deletes for affected
records and broadcasting compact deltas across tabs. Build upload payloads,
receipts, stream cursors and authorizations have separate stores. Upgrades and
writes spanning those stores are atomic; a failed upgrade retains the original
database. Removing task history keeps saved reports, their metadata and pending
delivery data.

Optimization and appraisal show their current phase, completed build evaluations
and fights, batch counts and elapsed time on the task center and their pages.
Completed descents count only known starts and passes; a final verification
without a published total stays indeterminate. A completed search is 100%.
Loading contact and observed engine activity are distinct. Calculation-response
age is shown only for local workers that publish that signal. Repeated status
polls do not reset the last-progress clock. Visible clocks tick without replacing
controls; their timer stops when no active progress is visible. Appraisal replay
uses its own completed-run count and does not retain search counters.

A Web Lock selects one runner per executor across tabs. Each local task belongs
to the tab that submits it, retries it or requests transfer to this device.
Joining an existing computation preserves its owner. Other tabs observe progress
and wait for the owner's lifetime Web Lock to release. A visible tab can claim
queued work whose owner has closed or is absent. Eligibility is checked before
requesting the runner and again when claiming each task in storage. Recovery
runs under the executor lock, so a live local attempt cannot be interrupted by
an observer.

Wasm worker messages update search status. The optimizer polls that status or
the native job every 500 ms. Background throttling of the owning tab can delay
progress display and result collection.

The local resource
lock permits one explicit heavy calculation at a time, including an appraisal
replay following a community search. Each operation retains its existing
internal parallelism and power settings. Automatic calculations keep their
existing foreground priority rules.

States are `queued`, `running`, `interrupted`, `succeeded`, `failed` and
`cancelled`. An attempt and generation identify the only execution allowed to
settle a task. Per-task locks serialize cancellation, transfers and artifact
storage. Late results cannot settle cancelled or superseded attempts.

A lost local runner leaves its attempt interrupted unless an already committed
artifact can be adopted. Retry preserves inputs and identity. A compatible
native optimizer job can be reattached; compatible engine checkpoints can
resume their own task. Otherwise retry restarts. A queued request runs on the current available engine when its request schema
is compatible. The submitted engine remains provenance; incompatible checkpoints
restart from the fixed inputs. An incompatible request schema requires a fresh
request from the original page.

Without IndexedDB or Web Locks, the queue explicitly promises only this
session. It does not promise cross-tab ownership or reload recovery.
Native intermediate-build collection requires persistent task storage and an
explicit `__collect_builds` transport subscription. Session-only native runs
retain finalist delivery without subscribing or acknowledging that stream.
Wasm's memory fallback likewise retains no build-delivery guarantee on reload.

## Artifacts and delivery

Simulation summaries remain in the existing result store. Optimizer artifacts
retain every ranked result and its engine-produced replay request. Appraisal
artifacts also retain the replay verdict and its grade-time reference board.
The task stores references, never a second editable summary. The legacy optimizer
session cache is presentation only; a task report always reads its artifact,
and execution never reads that cache.

A result is stored before terminal state is committed. Reports open the
simulator, optimizer or personal Riven Analyst report in another tab in a
browser, without changing the original editor, and in-app inside single-window
shells (the desktop client and standalone PWAs). The analysis page and optimizer history read lightweight weapon-indexed
metadata from `entity_report_meta` and load full reports from
`entity_calculation_reports` on demand, keeping those histories available after
the queue item is removed. Frozen riven references retain the card's submitted rolls, rank and
polarity even if the owned card is subsequently edited or deleted. Local
artifacts remain until browser storage is cleared; simulation keeps its existing
bounded retention. An unavailable record is reported as unavailable.

Completion events are persisted with terminal state. The center marks unread
completions. Board submission uses captured ownership and the existing consent;
a chat appraisal reply uses its captured code. Delivery can be retried without
re-running the calculation. Removing history preserves artifacts and pending
delivery context. No browser notification permission is requested.

Each optimization and saved-card appraisal captures `origin.board_upload` when
accepted. Community requests carry that fixed choice as `__board_upload`;
retry and transfer retain it. Declining upload leaves computation available.
Local delivery also pauses while the current global upload switch is off.
The existing explicit purpose of a chat appraisal authorizes its delivery.

Legal builds encountered during ordinary search use a separate durable outbox,
including short-only candidates and distinct element orders. Reports retain
their ranking rather than the collection. Sparse arrivals share a 250 ms
background batching window; full 128-record batches proceed immediately.
Local persistence does not wait for that window or HTTP. Bounded batches retry
transport failures; permanent refusals retain their payload, source and reason
outside the pending queue. Task cancellation and removal preserve both.
Native cursors bind to a process-unique job token and acknowledge records only
after local storage commits. Native capture requires an explicit subscription;
read-only callers retain no delivery queue. Community delivery retains a signed
receipt for the original initiator; executor identity never replaces it
([BOARD.md](BOARD.md)).

## Community execution

`worker/user_tasks.js` is a producer of the shared fact factory.
`simulate_report` and `optimize_report` compare complete reports, including all
finalists and the fields needed to open or replay them. Wall-clock timings are
excluded from agreement; calculation fields and engine work participate.
Two independent witnesses are required for agreement and contribution credit.
Simulation and ordinary optimization deliver agreed reports. Riven appraisal
delivers the first candidate that passes the shared local replay, while the
factory continues independent confirmation in the background. A rejected
candidate advances an answer-id cursor so the next report can be replayed.
The existing simulation and quick search entry points perform the work.

Clients advertise `calculation-reports-v1`. The factory's shared eligibility
rule excludes these verbs for older clients, on protocol 8's JavaScript and SQL
paths and protocol 7. Official tooling must explicitly request this producer.
Explicit human requests enter zone `00` in FIFO order. A six-hour deadline
controls official eligibility rather than volunteer queue order. Its browser initiator
uses the existing cap and forgetting rules. Batch requests do not assert that someone
is actively waiting.

Community optimization and appraisal accept quick searches with up to 32
starts, 10 runs per candidate, 100 finalists and 1,000 runs per finalist.
The admission budget in `worker/user_tasks.js` weights the final fights and
candidate sweeps separately. It counts five branches per Four elements start,
charges each group of eight saved rivens and scales up for fights longer than
180 seconds. The standard one-start presets fit. Larger searches can run locally.

Only the current report holder can renew or submit a report. On redispatch,
an optimization or appraisal request and its execution round must both be at
least 24 hours old before an expired lease without any valid candidate ends
that request as failed. A request that has never been leased stays eligible.
Newer consumers of the same calculation keep their own waiting windows.

A random browser secret owns remote commands and results. The server stores
its hash, no account association. Losing that secret loses access; signing in
does not sync this queue to another browser. Calculation inputs are disclosed
to volunteers when the reader transfers them. Waiting optimization and appraisal
requests expire after 14 days; simulation requests retain 30 days. Completed
reports use the same duration from their verified completion;
reading it, retrying delivery and adding another consumer do not renew it.
Shared input/report payloads are removed once their last consumer expires;
aggregate contributions remain. Cancellation withdraws only that consumer.

Equal normalized inputs share one computation ID across deployments and
retention windows. An expired report requires a fresh execution round under that
same ID; adopting a retained report keeps its original completion and expiry.
An acceptance command retains its original authorization across retries.
Public computation records contain only weapon, kind, engine, completion time
and accepted witnesses. They expire after 14 days and disclose no private inputs
or report. Optimization attribution counts the task once for each accepted
witness; its finalists do not each create another optimization signature.

A separate `delivery` computation record identifies one delivered candidate.
It never adds credit or appears in optimization history. Its witnesses resolve
current identity preferences; agreed optimization records retain both accepted
people, ordered by completion, with calculation and verification roles. Local
delivery captures the signed-in public profile before execution and verifies
it again on registration. Only the server creates the `account:<account-id>`
witness namespace; a changed login cannot acquire an earlier calculation.

Acceptance commands are stable and idempotent, including after a lost response.
Cancellation tombstones prevent an earlier cancel from being lost to a later
acceptance. Transfers retain the logical task and frozen input. Remote
acceptance becomes durable before the old local attempt is stopped. If local
completion wins, the duplicate remote request is cancelled. Transfers restart
from identical inputs when no compatible checkpoint is available, as stated
beside the controls.

Remote observation batches pending ids and waits at least the server's stated
interval. Idle browsers do not continuously poll account state. Volunteer
reports are stored before submission and retried until acknowledged.

## Validation and deployment

`check_user_task_queue` exercises lifecycle, batches, transient generations,
checkpoints, delivery and transfer races with a negative cancellation control.
`check_user_task_service` runs the real schema and factory on PGlite.
`check_user_task_center`, `check_task_executors` and
`check_task_service_browser` drive the real page and WASM operations; the last
uses an isolated service and two independent test witnesses.

The release requires `schema.sql` and `sync.sql` to be applied before exposing
community execution, following `docs/BOARD.md`'s migration procedure. A native
dev server has no community backend and hides unsupported transfer controls.
