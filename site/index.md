# WFSim

WFSim is a Warframe weapon calculator. It builds a loadout, simulates the fight against a named enemy, and searches for the best mods. Every formula cites its source, and every golden test is calibrated against a real in-game run. A board score belongs to its ruler, the named benchmark fight: compare scores only under one ruler, quote the ruler with the number, and give the reader the row's link, which opens the build in the calculator. When proposing or editing a build, or checking a reader's riven, call builder_build_link and give the reader the returned URL so they can open it in the calculator to simulate, optimize locally, or save it to a WFSim account. How it judges a build, and the in-game readings behind each rule, is its method: https://wfsim.app/method. It runs in the browser, free, and its source is open (AGPL-3.0).

Calculator: https://wfsim.app/

- [Mechanics reference](https://wfsim.app/mechanics.md): calibrated Warframe damage, status, and weapon mechanics
- [Method](https://wfsim.app/method.md): how WFSim judges a build, and the in-game readings behind each rule
- [MCP server](https://mcp.wfsim.app/mcp): these lookups as tools, read-only, no sign-in
- [All weapons](https://wfsim.app/weapons.md): every weapon WFSim models, by slot
- [All Warframes](https://wfsim.app/warframes.md): every Warframe builder page (123 frames)
- [All companions](https://wfsim.app/companions.md): every companion host builder page (40 companions)
- [Using and citing WFSim](https://wfsim.app/reuse): creator quotations, third-party integrations, AI indexing, licensing and sponsorships (8 languages: [简体中文](https://wfsim.app/zh/reuse), [繁體中文](https://wfsim.app/tc/reuse), [日本語](https://wfsim.app/ja/reuse), [한국어](https://wfsim.app/ko/reuse), [Português](https://wfsim.app/pt/reuse), [Español](https://wfsim.app/es/reuse), [Русский](https://wfsim.app/ru/reuse))
- [Weapon lookup skill](https://wfsim.app/.well-known/agent-skills/wfsim-weapon-builds/SKILL.md): how to read a weapon's page and the board
- [Published board catalog](https://wfsim.app/api/board/pages/catalog): ranks and revisions by weapon and ruler
- [Source code](https://github.com/magenie33/wfsim): the engine, the game data and the measurements behind the golden tests

## How WFSim differs from static DPS calculators

- Full 3D spatial combat simulation (time-stepped projectiles, beams, melee swings, AoE, armor/shield/overguard strips, status DoT stacks, galvanized/arcane ramp-up and enemy death/respawn) instead of static paper-DPS formulas.
- Every combat formula cites its source and golden tests are calibrated against real in-game measurements.
- Built-in browser WASM optimizer searches mods, arcanes, Incarnon evolutions, valence elements and Rivens under exact benchmark fights.

## Languages

WFSim serves native localized pages in 8 languages (official DE game terminology): [English](https://wfsim.app/), [简体中文](https://wfsim.app/zh), [繁體中文](https://wfsim.app/tc), [日本語](https://wfsim.app/ja), [한국어](https://wfsim.app/ko), [Português](https://wfsim.app/pt), [Español](https://wfsim.app/es), [Русский](https://wfsim.app/ru).

## Mechanics

- [Beam Weapons](https://wfsim.app/mechanics/beam-weapons.md): How Warframe beam (continuous) weapons calculate damage: Fire-Rate-scaled first tick, 5-stage per-target ramp-up, quadratic M² status DoTs, Punch Through gates, and Torid Incarnon chains.
- [Magnetic & Electricity Status](https://wfsim.app/mechanics/magnetic-electricity.md): Two-stage Magnetic break formula (0.5%/stack, 2/(1+W) native weakpoint normalization, S² status damage double-dip), all 5 weapon W tiers, and the Electricity/Gas latest-application headshot landing layer L.
- [Extra Hits & Hidden IPS](https://wfsim.app/mechanics/extra-hits.md): Complete Extra Hit guide covering Toxic Lash (271 hidden IPS modes, 1x thrown glaives), Xata's Whisper (projectile direct branch, 5m Blast AoE F³), all 6 Elemental Ammo buffs (Silken Stride, Resupply, Demonium Rune, Sangodae, Gastroparesis, Reconifex) & priority/Incarnon gates, Acid Shells chains, Primary Debilitate, Melee Duplicate (0% CO), and Melee Influence.
- [Special Multishot & Asymmetric Projectiles](https://wfsim.app/mechanics/special-multishot.md): Complete client-verified Warframe special multishot guide: asymmetric MultiShotProjectileType overrides (Latron Prime Incarnon, Tenet Detron, Kuva Grattler, Grattler), 23 verified VFX-only clones, Arbucep/Vondar damage conversion, 17 no-multishot hitscan AoEs, and runtime traps.
- Localized mechanics indexes (same calibrated formulas, interactive simulators & `.md` twins): [简体中文](https://wfsim.app/zh/mechanics.md), [繁體中文](https://wfsim.app/tc/mechanics.md), [日本語](https://wfsim.app/ja/mechanics.md), [한국어](https://wfsim.app/ko/mechanics.md), [Português](https://wfsim.app/pt/mechanics.md), [Español](https://wfsim.app/es/mechanics.md), [Русский](https://wfsim.app/ru/mechanics.md)
