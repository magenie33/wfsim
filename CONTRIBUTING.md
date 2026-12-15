<div align="center">

<img src="web/src/static/logo.svg" width="110" alt="WFSim" />

# Contributing to WFSim

[**wfsim.app**](https://wfsim.app) ·
[Discord](https://discord.gg/H4BMqvYFVg) ·
QQ group [995078378](https://qm.qq.com/q/uiXrMSTs8S) ·
[README](README.md)

</div>

Thanks for your interest! WFSim's core goal is to match in-game
measurements, which shapes what contributions look like — **you don't need to
write Rust to make the most valuable contributions here.**

## Read this first: the repo moves fast

One maintainer, on the order of 30 commits a day. That single fact should shape
how you contribute:

- **A branch's base rots in days, not months.** A large PR opened against last
  week's `main` will not merge cleanly. That is not the contributor's fault and
  it is not a judgement on the work — it is arithmetic.
- **Some files are rewritten constantly** — `web/src/static/app/`,
  `webapi/src/`, `engine/src/build/loadout/`. A PR touching them competes with
  the maintainer's own edits every day it stays open.
- **`engine/` and `optimizer/` are maintainer-led.** They carry the model every
  number in the product comes out of, they move fastest, and a change in them is
  argued against measurements rather than reviewed for style. Open an issue
  before writing code in either: a patch that arrives without one is competing
  with a rewrite it cannot see.
- **So: open an issue before writing anything over ~300 lines.** Say what you
  want to build and where you think it plugs in; the maintainer confirms the
  interface and the landing spot; then it goes in as small pieces. This is not
  bureaucracy, it is the only shape that survives the pace.

Everything in §1–§3 below is immune to all of this, which is part of why it is
ranked first: a measurement, a data fix or a translation does not have a base
to rot.

## Where contributions land

### 1. In-game measurements (most valuable, no code)

The engine is only as trustworthy as its measurement baseline, and one person
cannot run every test in game. A good measurement report contains: weapon +
exact mod config, target (unit, level, Simulacrum settings), and the observed
numbers (per-hit damage, crit tiers, proc ticks). Protocol and existing
baselines: [`docs/MEASUREMENTS.md`](docs/MEASUREMENTS.md). Open an issue with
your numbers — **discrepancies against the sim are especially welcome.**

An accepted measurement becomes a numbered `M<n>` entry in that document,
credited to whoever ran it. The number is permanent: the engine can be
rewritten around it and the entry still says who established the fact.

### 2. Game data (`data/`, YAML — no code)

Weapons, mods, arcanes, enemies, evolutions, rivens. Data is normalized —
anything reusable is defined once and referenced by `id` (stable English slugs,
never translated). Read [`data/README.md`](data/README.md) for the reference
graph and [`docs/DATA_SOURCES.md`](docs/DATA_SOURCES.md) for sourcing rules.
Two sources, always cross-checked: the wiki and DE's Public Export (never
WFCD). Each entry cites its source.

### 3. Translations (`data/i18n/<locale>/`, YAML — no code, lowest barrier)

A locale is a directory whose YAML files merge into one overlay — hand-written
name, UI and prose tables alongside generated card descriptions (see
[`data/README.md`](data/README.md) for the exact layout). Fill `id → name`
lines per table; ten lines is a fine PR, and anything untranslated just keeps
showing English. CI validates every key against the real ids, so a typo cannot
break anything.

**A string is transcribed, never translated.** Names come from the official CN
client — DE's own Chinese is routinely non-literal, so a name derived from the
English is wrong more often than not. If you cannot reach a source, leave it
empty and say so; an empty line is honest, a guessed one is a bug that reads as
a feature.

### 4. Engine mechanics (`engine/`, Rust)

Every formula carries a comment pointing at its source (wiki page / datamine /
measurement). New mechanics need golden tests calibrated against in-game
measurements — an implementation without a measurement to compare against does
not count as correct, no matter how faithful it looks. Catalog:
[`docs/MECHANICS.md`](docs/MECHANICS.md).

### 5. Optimizer / web UI (`optimizer/`, `web/`)

For page work, read the [brand and interface guide](docs/BRAND.md) and open
[the component preview](docs/brand-preview.html) locally in a browser.

The optimizer only ever calls the engine — never add a simplified damage
formula to it. Static files and `data/` are compiled into the binary, so
rebuild `wfsim-web` after editing either. Never build or commit `site/` in a
PR — CI builds and publishes it; test against `wfsim-web` and run
`node scripts/check_page_bodies.mjs` and `node scripts/check_comment_style.mjs`.

This is the area where the pace warning above bites hardest. Issue first.

### 6. Engine performance (`engine/`, Rust — measurable, low review risk)

The one area where a contribution can be judged by a number rather than by
taste, and where you do not need to know the game to help.

```sh
cargo run --release --bin one_fight -- save    # baseline, on YOUR machine
#   …change the engine…
cargo run --release --bin one_fight            # cost delta, and did the answer move
```

**The answer must not move.** The tool compares both means exactly against your
baseline and exits non-zero if either changed — an optimisation that changes a
number is a bug, and this is the one thing it will not let you miss. It catches
a change of one part in 10¹².

**Read its table across, not down.** The default is three weapon shapes,
because a change to the inner loop rarely moves them together: `-C
target-cpu=native` measured −23% / −36% / **+31%** across them.

Before you start, [`docs/DEVELOPMENT.md` §5](docs/DEVELOPMENT.md) says where
wins have come from: build flags are noise or a lottery across shapes, and the
wins came from reading the per-instance path for ALLOCATIONS, not from guessing
at arithmetic.

Two things worth knowing before you aim:

- **`one_fight` measures one simulation.** The optimizer's cost is
  `sims × ms/run`, and the `sims` half belongs to `wfsim-truth`. Neither tool
  alone is a performance claim about the search.
- **It measures native; the product ships as wasm.** Good for ranking two
  versions of the same code, not for predicting a phone.

## What gets acted on

- **A reproduction** — a share link plus the number you got in game. This is
  the fastest path from "that looks wrong" to a fix, by a wide margin.
- **A measurement**, in the protocol above.
- **A data correction with its source.**
- "This number looks wrong", with nothing attached, is a starting point rather
  than a report. Expect to be asked for one of the three above; that is not a
  brush-off, it is the only thing that can be acted on.

## Roadmap

The maintainer sets the order of work. **Agreeing that something is worth doing
is not the same as agreeing it is worth doing next** — a good suggestion can sit
in the backlog for a long time, and that is not a rejection.

Conversely, what the project already admits it does not model is not a bug
report: [`docs/UNMODELLED.md`](docs/UNMODELLED.md) lists the edges by reason,
and the app states them on the page.

## Ground rules

- **Contributor License Agreement.** Follow [CLA §7](CLA.md#7-how-to-sign) when
  you submit code, data, translations, documentation or measurement reports
  for inclusion. For an optimizer idea, start with the approach and a
  reproducible comparison in an issue. The maintainer decides how to implement
  the change.
- **Before a PR:** `cargo test --workspace` green,
  `cargo clippy --workspace --all-targets -- -D warnings` clean, and
  `node scripts/check_page_bodies.mjs` + `node scripts/check_comment_style.mjs`
  passing (CI enforces all of them). Toolchain is pinned via `mise install`.
- **Hooks and commit hygiene:** run `git config core.hooksPath .githooks` once
  per clone. Never commit `site/`, and do not include AI co-author trailers in
  commit messages (`check_commit_trailers`).
- **Engine changes need tests.** Golden tests for new mechanics; existing golden
  values may only change with a measurement justifying it — including the
  maintainer's.
- **English everywhere** (code, comments, docs, data). i18n is an overlay; ids
  and source strings stay English. Issues and PR discussion can be in Chinese.
- **Small, focused PRs.** See the pace section — this one is load-bearing here,
  not boilerplate.
- **External tools & clients:** third-party volunteer compute clients follow
  [`docs/CLIENTS.md`](docs/CLIENTS.md); external tools linking to or integrating
  with `wfsim.app` follow [`TRADEMARK.md`](TRADEMARK.md) and may apply for
  listing on [Community Projects](https://wfsim.app/community/projects).
- Working with an AI coding agent? The condensed repo rulebook lives in
  [`AGENTS.md`](AGENTS.md) — point your agent at it.

## Accepting contributions

Before incorporating outside work from a pull request, issue or other channel,
the maintainer verifies who can grant rights to each part. Verify the signature
and exact agreement version for each contributor. When an entity holds the
rights, retain the agreement signed by its authorized representative as
required by CLA §1. Review identified third-party material under its own terms
for the intended distribution.

Keep the submission or patch revision and the signature permalink with the
acceptance record. Add the contributor's numeric GitHub account ID, the full
commit of the signed `CLA.md`, and the permalink to
[`.github/cla-signed.txt`](.github/cla-signed.txt). For a separately signed
entity agreement, retain the agreement privately and link the maintainer's
public confirmation of its scope. Ask the contributor to confirm the
applicable agreement when an older signature or its scope is unclear.

Require a successful `cla` status on the current pull request commit before
accepting it. After recording a signature on `main`, recheck the pull request
with `gh workflow run cla.yml --ref main -f pull_request=<number>`. For a
manual import, record the same provenance in the accepting commit.
