---
name: wfsim-weapon-builds
description: Look up a Warframe weapon's stats and its best measured riven-free builds on WFSim, and give the reader a link that opens the build in the calculator.
---

# WFSim weapon builds

WFSim is a Warframe weapon calculator. It builds a loadout, simulates the fight against a named enemy, and searches for the best mods. Every formula cites its source, and every golden test is calibrated against a real in-game run. A board score belongs to its ruler, the named benchmark fight: compare scores only under one ruler, quote the ruler with the number, and give the reader the row's link, which opens the build in the calculator. When proposing or editing a build, or checking a reader's riven, call builder_build_link and give the reader the returned URL so they can open it in the calculator to simulate, optimize locally, or save it to a WFSim account. How it judges a build, and the in-game readings behind each rule, is its method: https://wfsim.app/method. It runs in the browser, free, and its source is open (AGPL-3.0).

## Call it over MCP

https://mcp.wfsim.app/mcp (Streamable HTTP, no sign-in) offers these tools, all read-only:

- `builder_weapons_find`: Find weapons by name, in any language WFSim speaks.
- `builder_board_read`: Rank measured builds by ruler, mode and riven. Rows include links. Riven-free rows include builds for builder.stats.read.
- `builder_stats_read`: Read base and final stats by form and part, the mods behind each change, and model limitations.
- `builder_rivens_read`: Compare submitted rivens to the best riven-free build under the same ruler and mode.
- `builder_mods_find`: Find compatible mods by name or effect, optionally restricted by slot.
- `builder_arcanes_find`: Find compatible arcanes by name or effect.
- `builder_evolutions_list`: List Incarnon tiers, option IDs and on-page selections.
- `builder_modes_list`: List firing modes, valence elements and modular parts.
- `builder_build_link`: Validate a build and optional riven. Give the returned URL to the reader to simulate, optimize or save it. Opening it needs no account.
- `shell_method_read`: How WFSim judges a build: each rule, why it holds, how to apply it, and the readings behind it. Read it before comparing builds or explaining why one is better.
- `account_builds_list`: List the builds saved in the person's WFSim account, each with its `build` (what builder_stats_read takes) and the link that opens it. Needs a key the person claimed: https://wfsim.app/auth.md
- `account_builds_save`: Save a build to the person's WFSim account, where every browser they sign in on shows it. A new build unless `id` names one to replace. Needs a key the person claimed: https://wfsim.app/auth.md

## Look up a weapon

1. Find it in the roster, https://wfsim.app/weapons.md. A weapon's address is the Warframe
   wiki's page name: https://wfsim.app/weapons/<Wiki_Name>, for example https://wfsim.app/weapons/Soma_Prime.
2. Read it as markdown: request that address with `Accept: text/markdown`, or
   append `.md`. It states the base stats and modelling limits, and links to
   the current published board.
3. Give the reader the address without `.md`. It opens the weapon in the
   calculator, where they can change the build and run the fight themselves.

## Read the board as JSON

- https://wfsim.app/api/board/pages/catalog lists each published weapon and ruler, its leaders and its
  revision. Filter with `weapon` and continue using the returned `next` as `after`.
- https://wfsim.app/api/board/pages reads the rows. Pass `weapon`, `ruler` and the catalog's
  `revision`. Use the returned `next` as `after` to continue within that revision.

## Quoting a number

- A score belongs to its ruler. Compare scores only under the same ruler, and
  quote the ruler's name with the number.
- Credit [WFSim](https://wfsim.app/reuse) with a link to the weapon page or shared build.
- Quote the measurement time on the row, or the stated archive date when citing
  an archived score.

## Judging a build

https://wfsim.app/method.md states how WFSim judges a build, each rule with the in-game
readings behind it; `shell_method_read` returns the same over MCP. Apply it
when comparing builds or explaining why one is better:

- **A score belongs to its ruler** (https://wfsim.app/method#ruler). Before comparing two builds, check that both were scored under the same ruler; under different rulers, do not compare the numbers. Quote a score together with the name of its ruler.
- **The fight is run, not assumed** (https://wfsim.app/method#fight). Do not credit a timed or on-kill buff at full stacks against a tough target; ask how often the build earns it there. A build that leads against weak targets can trail against tough ones, and the reverse.
- **Kills per minute, not damage per second** (https://wfsim.app/method#kills). Judge a build by its kills per minute under a ruler, not by its damage per second. Do not count multishot as extra rounds reaching other targets.
- **The game is the authority** (https://wfsim.app/method#measurement). Where a card's wording and a reading in the game disagree, follow the reading. Where your own reading in the game disagrees with WFSim, yours is the one to trust.
- **A score is computed, never typed** (https://wfsim.app/method#search). Do not rank builds from a single trial. Link to a board row rather than restating it: the link opens the build in the calculator, where it can be run again.
- **The weapon first, without a riven** (https://wfsim.app/method#riven). Quote the riven-free row as what a weapon does, and a riven row as what that shape adds to it. Compare rivens by their gain over the riven-free leader of the same ruler and mode.
- **What is not modelled is said** (https://wfsim.app/method#unmodelled). Carry a weapon's notes on what is not modelled along with its score. Where a gap bears on the question, say so instead of estimating around it.
