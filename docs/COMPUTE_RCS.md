# Core seconds

A **reference core-second (RCS)** is one second of CPU time in a fixed
reference environment. Prices use integer reference core-milliseconds
(`rcs_ms`). The reference manifest identifies the CPU, operating system,
execution profile, artifacts and measurement procedure. Changing that
environment requires a separately versioned reference. An executor's elapsed
time is an observation for ETA and renewals.

The offline evaluator in `scripts/compute_rcs.py` takes a JSON file and
writes a JSON receipt to stdout. It has no production database or client
dependencies. Live dispatch uses RCS only through the opt-in pilot below.

## Measurement and pricing

Run `python3 scripts/compute_rcs.py measure suite.json > measurements.json`
on the declared reference host. A suite has `reference`, `samples` (at least
three), `timeout_seconds` and `tasks`. Only use a reviewed local suite.
Each task declares:

| Field | Value |
| --- | --- |
| `task` | Stable task identifier |
| `input` | Frozen semantic operation and input, hashed for split isolation |
| `estimator` | Versioned provider and cost-model family |
| `base_rcs_ms` | Positive estimate from the provider before calibration |
| `split` | `train` or independent `holdout` |
| `command`, `stdin` | Absolute executable with arguments, and its input text |
| `executions_per_sample` | Optional repeat count inside the command, default 1 |
| `executable_sha256`, `stdout_sha256` | Pinned executable and expected output |

The runner verifies the output of one warm-up and every retained repetition.
It records child user plus system CPU time, divided by executions in the
sample. Use a repeat count large enough to amortize startup. Pin any
interpreter, adapter and data artifacts in the reference manifest too. The
command must wait for all computation and exit without persistent children.
An adapter for a new CPU workload can supply the same input and receipt
without sharing WFSim internals.

Run `python3 scripts/compute_rcs.py calibrate measurements.json > prices.json`.
The input may also contain `incumbent` (the previous receipt's `model`) and
`minimum_tasks_per_split`. The estimator corrects the base price by the
median reference-to-base ratio on training tasks. A candidate may move by
at most 25% up or 20% down in one revision. It must reduce held-out median
relative error and avoid increasing held-out worst error. The resulting
errors must also satisfy `max_median_error_bp` and `max_worst_error_bp`
(default 25% and 100%). Keep separate,
fresh holdout evidence for successive promotions. An estimator with
insufficient evidence keeps its existing factor, or uses the provider's
base estimate. No device timings enter the fit.

## Automatic reference prices

The `RCS reference` workflow measures official board simulation requests on a standard GitHub-hosted `macos-15` ARM64 runner. The runner checks for an Apple M1 and macOS 15. The serial lane uses the macOS user-initiated QoS class. It verifies the release engine's signed native manifest using the official client's public keys, pins library and data hashes, and runs one synchronous compute lane. A model ID binds the reference profile, measurement code, adapter, engine and data. The runner label, hardware profile and OS version are recorded with each receipt. Before and after pricing, a separate process replays three frozen timing controls using the pinned reference engine and data in `tests/rcs/reference.json`. Controls are warmed and measured in rotating order. Each timing ratio must be within a factor of two of the anchor and within 20% of the median of the other two controls. The before/after median speed ratios must agree within 15%. Divide the observed CPU estimate by their geometric mean to express it on the frozen M1 baseline; the receipt keeps the raw readings. If the speed changes during a long batch, discard its prices. A bounded recovery remeasures up to two of the shorter audited tasks in full between fresh controls. Only the new, stable direct measurements can be admitted.

The reference warms the engine, then measures process CPU time for preparation, indexed runs, folds and scoring. Each of three pilot estimates samples four strata of run indices in chunks of four and projects the sampled cost over the order's actual run count. Small orders use all indices. A spread over 50% of the median leaves the input unpriced. Three different inputs outside the frozen control set compare short predictions with the median of three complete executions each. A batch with fewer than three stable non-control inputs uses complete timings for every retained input. Pilot and complete timings alternate. Projected prices require median relative error at most 25% and maximum error at most 50%; otherwise only sufficiently repeatable complete measurements can be recorded. The price is an estimate in integer reference core-ms. No provider-supplied starting price is needed. No score, witness or credit is submitted.

If a regional COS download fails, the reference runner tries the same bucket through global acceleration. Both routes use the same signed manifest and asset hashes.

On a branch push that changes the reference implementation, only public fixtures are timed. After integration, the hourly and manual jobs on main sample up to 32 unpriced simulations from the first 1,024 open tasks. The sample rotates hourly so persistently unsupported inputs do not block the prefix. Install `scripts/pg/install_rcs_reference.sql` once as the library owner to expose the bounded reader and append-only price writer to the pipeline role. The job records prices only under the same live engine. A retry keeps the first price for that computation and model. The `rcs-reference` artifact carries the model ID, validation results and sample timings. Selecting that model for dispatch remains the separate pilot control below.

To examine buffer depth, run `psql -v engine=<engine> -v refill_p95_s=<seconds> -f scripts/pg/dispatch_buffer_sample.sql` on the library. It groups recent devices by live lease count and estimates how long their first spare covers at their own highest five-minute completion rate in the previous six complete windows. At least three observed windows are required. Results can arrive in batches, and lease order approximates client execution order.

## Queue replay

Run `python3 scripts/compute_rcs.py replay queue.json`. Its input contains
`reference`, the pricing receipt's `model`, `target_rcs_ms`,
`max_rcs_ms`, `max_rows` and `eligible`. Eligible rows contain `task`,
`zone`, FIFO `position`, `estimator` and `base_rcs_ms`. Supply the exact
rows eligible for that executor and pass them in dispatch order. The
evaluator rejects mismatched reference versions, duplicate positions and
reordered rows.

The evaluator adds whole tasks until the target or count limit. An indivisible
task above target goes alone, including one above the ordinary work cap.
A fragment can leave below target on the approach to a large task, at a cap,
or at the end of eligible work. At a trial target of 600,000 core-milliseconds,
100 tasks priced at 6,000 fit one pack. A 1,200,000 task forms a pack on its own.
The replay does not simulate leases or decide eligibility.

## Trial evaluation

Run `python3 scripts/compute_rcs.py tune trial.json`. The evaluator returns
a candidate or keeps the incumbent. It never applies the result. Trial
production requires a collector that pairs concurrently observed windows
with persistent account-level cohort assignment. Use one price version,
the same eligibility rules and the same task mix strata across both arms.
An unhealthy dispatch window freezes the decision.

The input provides `incumbent_rcs_ms`, `minimum_windows`,
`minimum_accounts_per_arm`, `minimum_foreground_grants_per_arm`,
`minimum_eligible_slot_ms_per_arm`,
`max_idle_bp` (basis points), and absolute `guardrails` for
`first_grant_p95_ms`, `spare_hold_p95_ms`, `lease_expiry_bp` and
`requests_per_1000_rcs`. Each element of `windows` has a `window` id,
`candidate_rcs_ms`, `dispatch_healthy`, `baseline` and `trial`. An arm
contains those four guardrail metrics plus `accounts`, `foreground_grants`,
`eligible_slot_ms` and `idle_slot_ms`.

Each alternative is within 20% of the incumbent. Every retained window
must meet coverage, idle and guardrails, and foreground grant P95 may not
regress. A larger pack additionally needs to reduce idle time. The smallest
qualifying target is preferred. A production controller needs a versioned
promotion and rollback operation and a fresh observation window after each
change. The offline receipt is evidence for that operation.

Run `python3 scripts/check_compute_rcs.py` for the scoped checks.

## Production pilot

The opt-in Worker path uses the same zone ordering, eligibility and leases
as ordinary protocol 8. The RCS target bounds the adaptive budget in
`docs/COMPUTE_TASKS.md`. An indivisible oversized head can start on an empty
device. A measured spare must fit the remaining buffer.
Whole optimization requests continue down the existing standalone dispatch
path. Clients identify support with `queued-pack-v1`. Clients that omit it,
including older clients, follow their existing row sizing. The pilot also
uses row sizing during scarcity and engine grace. A missing price at the
head uses the row budget. A missing price later in a priced pack
ends that pack before the missing task.

Install the additive database contract emitted by
`node scripts/compute_rcs_schema.mjs` before setting the Worker pilot variable.
The database owner applies the generated transaction after comparing the
installed sync procedure with the expected source. Install prices for the
current engine and the approved model in `state_compute_rcs_prices`.
Pack size comes from the dispatch policy in `docs/BOARD.md`. Each price row references the immutable computation identity. Verify an import
against the approved price evidence before activating its model.

Set `WFSIM_RCS_PACK_PILOT` to a JSON object with `engine`, `model`
(the pricing model's SHA-256), `percent` (1–100) and `expires_at` (UTC, at most 24 hours ahead). Cohort assignment uses a stable account hash, with a
device hash for an unclaimed device. Expiry or removing the variable
returns new grants to row sizing. Existing grants retain their task list and leases.
The initial production trial requires qualified prices on the intended
cohort's queue prefix, representative reference samples, a measured
claim budget, comparable account windows and a rollback owner. Deployment
with the variable unset adds no pilot reads to ordinary dispatch.

The observation cohort uses the first 1% of the pilot hash range. The
five-minute UTC query in `scripts/pg/rcs_baseline.sql` reads existing
volunteer completion evidence by engine and reports cohort coverage and
device elapsed time. It can run with the dispatch pilot off. Windows
contain completed tasks only. Use reference-host samples for prices and
paired dispatch observations for the tuning guardrails.
