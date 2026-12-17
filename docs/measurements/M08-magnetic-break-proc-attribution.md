# M8 — Magnetic break damage forces ordinary Electricity ✅ (owner, 2026-11-12)

*Protocol and setup: [MEASUREMENTS.md](../MEASUREMENTS.md). Cross-references `M<n>` are files in this folder.*

Breaking shields or Overguard under Magnetic creates an Electricity damage
packet with a separate forced Electricity proc. The current Magnetic count
and broken pool maximum supply its base; the breaking weapon supplies its
modifier context. Earlier Magnetic appliers do not supply that context.

The owner confirms the two-stage status-damage rule: the break packet receives
status damage, and the ordinary proc inherits that scaled source and receives
status damage again. For a common multiplier `S`, the new DoT contribution
therefore contains `S²`. Existing Electricity seeds are unchanged. The proc
inherits the source amount, not the parent's mitigated health damage.

The packet deals body damage independently of the proc. Electricity immunity
can refuse the forced proc while the packet still deals damage. A packet kill
earns ordinary kill effects once, clears the dead body's statuses and does not
seed the fresh spawn or count as a weak-point kill.

The forced proc uses ordinary Electricity: element percentage, faction/Roar,
status duration, area propagation, shared accumulator and the latest-application
landing. It joins an existing pile's clock. Only a fresh inactive pile starts
its first tick immediately. A body application moves the pile to the body;
a later head Electricity application restores its head landing and lethal
weak-point classification (M100).

## Formula and normalization

Client `2026.12.15.13.05` defines `ShieldBreakPercentMaxShield` as
`0x3a03126f` and `OverguardBreakPercentMaxOverguard` as `0x3ba3d70a` on
`/Lotus/Types/Enemies/BaseInjuryHandlers/BaseMagneticDamageProc`.
Use zero for an unbroken pool and binary32 for each operation.

```
n = min(current_Magnetic_count, 10)
shield = f32(f32(maximum_shield * f32(0.0005)) * n)
overguard = f32(f32(maximum_overguard * f32(0.005)) * n)
Q = trunc_i32(f32(shield + overguard))
```

With weapon base weak-point bonus `W`, target proxy weak-point multiplier `V`
and generic damage factor `A`, the retained break source is:

```
normalized = floor(f32(f32(Q / f32(1 + f32(max(W,0) * V))) + 0.5))
seed = f32(normalized * A)
```

For the fixed owner target (Overguard 103,623 → `Q = 5181`), Laetum `W = 0.5`,
selected Grineer head `V = 1` and `A = 2` give `normalized = 3454` and
`seed = 6908`. The fresh ordinary Electricity group starts at 1:
`(6908 + 1) * 0.5 = 3454.5 -> 3455`. Own Electricity +165% yields float32
`9154.42578125 -> 9154`. Both body and head aim match; +80% headshot damage
and +200% Magnetic do not alter this body-anchored route.

## Gameplay controls

The owner confirms breaking-weapon attribution by comparing a weapon with
status duration against another without duration but with an Electricity mod.
The proc properties follow the weapon that breaks the pool. Exact durations,
weapon identities and additional tick values were not supplied.

M100 preserves the quantitative controls: Laetum +80% headshot damage, Lavos
+200% Magnetic, stripped Steel Path level 50 Corrupted Heavy Gunner Eximus,
10 Magnetic stacks: body/head aim both give 3455; +165% Electricity gives 9154.
The count at break is snapshotted. Counts for 2764 and tentative 1382 remain
unconfirmed. The pool/proxy normalization above reproduces both controls
without adjusting target stats or fitting a universal multiplier.

## Shield maximum and cross-level controls (owner, 2026-11-13)

These measurements use the 0.005 Shield coefficient. At level 100 the
0.0005 client coefficient predicts Q = 95 and an ordinary tick of 95.5
(displayed as 96). This prediction awaits an in-game measurement.

Setup: regular Corrupted Crewman, Steel Path, Kuva Nukor, Lavos +200% Magnetic,
10 Magnetic at Shield break. The owner confirms every tick is 958 at level 100.

| Level | Shield Disruption | Measured Electric tick | Model maximum Shield |
| --- | --- | ---: | ---: |
| 80 | absent | 807 | 16128 |
| 100 | absent | 958 | 19157 |
| 120 | absent | 1098 | 21948 |
| 80 | −18% | 662 | 13225 |

The Corrupted Shield curve is evaluated in binary32 (`base = 120`, base level 1).
Steel Path applies `1.58114` (`1.5811400413513184`) in binary32 with half-up
integer rounding before and after level scaling. At level 100:

```
initial = round(120 * 1.58114) = 190
curve = 63.77061462402344
stored = round(190 * curve) = 12116
maximum = round(12116 * 1.58114) = 19157
Q = trunc(f32(f32(19157 * f32(0.005)) * 10)) = 957
normalized = 957                         # Kuva Nukor W = 0
retained source = 957 * 2 = 1914         # selected proxy generic modifier
ordinary tick = (1 + 1914) * 0.5 = 957.5 -> 958
```

At level 80 the player Shield Disruption factor enters the final maximum query,
after level writeback and after the Steel Path multiplier, before integer
rounding: `round(f32(f32(10200 * 1.58114) * f32(1 - 0.18))) = 13225`. Early
application instead gives a 543 tick and fails the 662 control.

### Adopted Empowered ordering

Empowered mission multipliers (`2 + 0.5 * N` for Archimedea/Netracells, `3 + N`
for Icebind) adopt the same before-level installation order as Steel Path,
applying the full Shield factor before and after level writeback. This is an
implementation assumption rather than a mode-specific gameplay measurement.

## Historical external cross-check

The [2024 forum report](https://forums.warframe.com/topic/1409188-how-does-magnet-status-work-after-update-36)
records Crewman maximum shield 14789 and Electric ticks 38 with Lanka versus 74
with Gammacor, and Elite Crewman maximum 18486 with ticks 47 versus 93. With
one Magnetic stack, the pool source truncates to 73 or 92. Lanka `W = 1` versus
Gammacor `W = 0`, with head proxy `V = 1` / `A = 2`, reproduces all four
displayed ticks.
