# M74 — Melee Influence source-target exclusion (2026-09-03; superseded 2026-12-21)

*Protocol and setup: [MEASUREMENTS.md](../MEASUREMENTS.md). Cross-references `M<n>` are files in this folder.*

**Superseded (2026-12-21, U45 `2026.12.18.12.51` `SpreadStatusOnCondition.lua` + Issue `#68`):**
Disassembly of `SpreadStatusOnCondition.lua` (`PROTO 4 PC 0152: JUMPIFEQ R17, R6 -> PC 0164`)
and 338 attributable single-source / dual-source U45 Simulacrum spreads confirm
that Melee Influence explicitly skips the source victim (`from`) on each spread
pass. On a lone target, Melee Influence deals `0` spread hits; when a single
melee swing strikes two targets A and B, A spreads to B (and others within
radius) while B spreads to A (and others within radius).

### Native sphere and shield controls (2026.12.18.12.51)

The sphere visitor at `0x006f16a0` accepts squared 3D simulation-position
distance up to 400 m² inclusive, independent of capsule size and visibility.
For A at 2 m and B, C, D at 14, 18, 26 m, only B and C receive A's spread.
With 1000 base, 25% Electricity and 25% Blast procced and 25% Viral
unprocced, each receives `1000 × 0.50 × 1.55² = 1201.25` direct damage.
Condition Overload and weakpoint factors travel once from A. Status damage
uses the third faction factor.

The script packet R9 has a null hit proxy. During the 0.1 s shield gate,
1000 Electricity deals zero health damage, a body proxy leaks 50, and
1000 Toxin bypasses the gate in full. At 0.11 s Electricity deals 1000.
