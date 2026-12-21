# M74 — Melee Influence source-target exclusion (2026-09-03; superseded 2026-12-21)

*Protocol and setup: [MEASUREMENTS.md](../MEASUREMENTS.md). Cross-references `M<n>` are files in this folder.*

**Superseded (2026-12-21, U45 `2026.12.18.12.51` `SpreadStatusOnCondition.lua` + Issue `#68`):**
Disassembly of `SpreadStatusOnCondition.lua` (`PROTO 4 PC 0152: JUMPIFEQ R17, R6 -> PC 0164`)
and 338 attributable single-source / dual-source U45 Simulacrum spreads confirm
that Melee Influence explicitly skips the source victim (`from`) on each spread
pass. On a lone target, Melee Influence deals `0` spread hits; when a single
melee swing strikes two targets A and B, A spreads to B (and others within
radius) while B spreads to A (and others within radius).

`spread_from_influence` in `engine/src/fight/spread.rs` now skips `b == from`.

### Historical note (2026-09-03)

The earlier single-target reading treated Melee Influence as hitting the struck
body itself and had `spread_from_influence` include `from`. That behavior is
superseded by the bytecode proof and single/dual-source control measurements
above.
