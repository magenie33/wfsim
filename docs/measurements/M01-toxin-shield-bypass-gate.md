# M1 — Is Toxin's shield-bypass damage reduced by the enemy shield gate?

*Protocol and setup: [MEASUREMENTS.md](../MEASUREMENTS.md). Cross-references `M<n>` are files in this folder.*

**Question.** When an enemy's shields break, a 0.1 s gate lets only 5% of
damage reach health. Toxin never touches shields — is its direct damage
gated inside that window, or does it pass in full?

**Resolution (2026-12-20, client `2026.12.18.12.51` + U45 Simulacrum Issue `#62`):**
Toxin (`DT_POISON = 6`) bypasses **both** enemy shields and the enemy `0.1 s`
shield-gate window (`IsShieldBypassDamageType(6) == 1` at `0xe788d0` /
`0xf46d09`..`0xf46d8f`, `100%` to Health on the breaking hit and inside the
`0.1 s` window). Non-bypassing body hits (`HitProxy` populated: gunfire,
projectiles, beams, radial AoE, melee swings, slams, Electricity/Gas radial
ticks) are gated to `5%` (`0.050000001f`) on both breaking-hit overflow and
hits landing strictly inside `dt < 0.100 s` (expiring at exact `dt = 0.100 s`).
Packets with `mHitProxy == NULL` (Heat DoT, Slash `DT_CINEMATIC` DoT, Blast
1.5 s single-target expiry, non-Toxin body Lua `AddDamage` extra hits) take
`0%` while the gate is active; weakpoint hits (`Spaceman/Head` `Weakness = 1`)
and `DT_FINISHER` (`True`) bypass the gate at `100%`.

**Previous protocol (kept for reference):**

**Primary method — kill-threshold discrimination (no recording, no number
reading).** Turn the transient into a persistent binary: pick a level where
target health `H` sits between the gated and ungated toxin damage,
`0.05·T < H ≤ T`. Then the breaking shot either kills on the spot (ungated)
or leaves the target standing (gated).

- **Target.** Corpus **Crewman** (no armor, Head 3.0x; base @L1: 90 HP /
  120 shields). Level ≈ **5** (≈115 HP / ≈148 shields — robust to ±20%
  formula error).
- **Weapons.** *Shield whittler*: any unmodded pure-IPS weapon (bare
  Braton) — IPS never touches health while shields are up. *Verdict shot*:
  **Lex + Pathogen Rounds** (+90% Toxin): panel 180 physical + `T` = 162
  Toxin.
- **Steps.**
  1. Whittle the shield bar visibly low (<20%, eyeball is fine) with body
     shots from the whittler.
  2. One **body** shot with the Lex (never the head — weakspots bypass the
     gate). The 180 physical certainly finishes the shield; the 162 Toxin
     lands the same instant.
  3. Outcome: **instant death** → Toxin ungated (assumption confirmed).
     **Survives the instant** → Toxin is gated (fix MECHANICS.md + engine).
  4. Repeat ≥5×. A crit on the verdict shot cannot flip the result
     (gated 0.05 × 324 ≈ 16 ≪ H). If a Toxin *proc* ticks afterwards
     (green DoT numbers), void that trial — the DoT could kill a
     should-survive target over 6 s.

**Alternative (needs reading numbers).** Same setup at a high level; read
the white (health-pool) damage number of the breaking shot: ≈`T` ungated,
≈`0.05·T` gated. Requires the recording setup below.
