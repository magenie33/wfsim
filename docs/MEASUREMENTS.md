# wfsim — In-game Measurement Protocols

Golden tests need real measurements. Each protocol here is written so a
single session produces an unambiguous answer. Add results inline (date +
numbers), then CORRECT the data/docs in place (decision 2026-07-24: no
per-file verification status - the recorded value is always the current
belief).

## U45-PELLET-SPOOL-AMMO-01

2026-12-30, isolated Tau PC45 sessions. Primary fire at 7 m, tracking
the chest. The hold tests specified a Lancer with 900,000 HP. Target level
and empty mod slots were not independently read back. Count fire events
and match the magazine change on that frame or the next. Check the input
edges separately because the firing flag can clear while the trigger is held.

Start with the indicated rounds **remaining**, keeping stock capacity.
Each digit is the observed debit for one shot before the first reload.
The 12 short holds used ADS. In the eight 30-round holds each weapon fired
from the hip first, then in ADS without changing weapons.

| Start | Weapons | Debits | Left | First shot after refill |
| ---: | --- | --- | ---: | --- |
| 4 | All four | `1111` | 0 | 2 ammo, 5 direct packets |
| 5 | All four | `1111` | 1 | 2 ammo, 5 direct packets |
| 11 | Kohm and Kuva Kohm | `1111222` | 1 | Trigger released before completion |
| 12 | Kohm and Kuva Kohm | `1111222` | 2 | Trigger released before completion |
| 30 | Kohm and Kuva Kohm | `111122233344` | 3 | Kuva only, 4 ammo, 12 direct packets |
| 30 | Kohmak and Twin Kohmak, first hold | `11112121221221221221` | 0 | Capture ended during reload |
| 30 | Both pistols, following hold | `1112122122122122122` | 0 | Capture ended during reload |

The two 30-round Kuva runs first showed loading 481.1 and 481.2 ms after shot
12, about two refire intervals at 4.167/s (samples about 16.7 ms apart).
The magazine went from 3 to 209 to 205. Each of the 12 direct packets on
the resumed shot showed 0.90 proc chance, up from 0.075 on shot 12. The
ordinary Kohm captures ended during reload. In both short Kohmak runs the
first four resumed shots cost `2111` with `5/2/3/4` direct packets. These
are linked hit counts. The captures had no projectile IDs.

In four separate controls with five rounds remaining, release after shot
four and press again 2.1–2.3 s later, before reload starts. All four
restarted with one round and one direct packet. Only Kohmak then fired
after refill, spending one round with two direct packets.

The 24 captures contain 223 shots spending 351 rounds. Replay the recorded
holds and reloads with the stage reset on re-press, one blocked packet on
refill, and a fresh fraction except for the second 30-round hold on the
same weapon. At those same stages, rounding each shot up disagrees on 58
debits. The model below matches all 223. This compares individual debits
with the observed firing schedule fixed.

**Model and limits.** For each native pellet count `p`, add
`max(1, p / 3)` to the previous fraction in single precision. Spend the
integer part and carry the fraction only when the shot fires. This fits
the observed debits, including shot eight on the pistols. Preserving the
fraction can explain 20 shots then 19, but stance, reserves and run order
changed together. The observations do not establish internal storage, an
ADS effect, or the lifetime of the fraction across reloads. The held
reload model retains one blocked packet while cadence and status follow
their own spool. Faster reloads and ammo efficiency were not measured.

## U45-FLOOR-ROUNDING-DOT-BATCH-01

Client 2026.12.18.12.51, original-byte Unicorn controls for #69–71.
`PoolScale` (0xf47191–0xf471c7) leaves channels at or below one alone.
With Puncture ×1.5 the 4.5/4.5/9 physical packet loses 20, 14, 10 and 3
Health at 0, 300, 937 and 2700 armor. Viral ×2 at 2700 yields 4.
`SubtractPools` (0x3f73c0) rounds each pool half up. Ten 0.49 hits cost
zero. A 220.6 packet through 100 Overguard and 120 ungated Shield costs
one Health. Negative Riven damage cannot heal or cause a minimum loss.

`DamageProc::AddStack` (0xfbe890), `Tick` (0x166df20) and the tree insert
(0x70de80) give three same-update seeds of 20 six packets with one initial
unit apiece. Toxin loses 186 Health and Slash loses 126. Three staggered
updates give eighteen packets. A Heat seed of 20 refreshed with 70 at
0.5 s ticks for 45.5 before rounding. See `fight/tests/damage_floor.rs`
and `fight/tests/dot_buckets.rs`.

## General setup

- HUD: enable damage numbers (Enhanced Damage Numbers). Color code:
  **blue = damage to shields**, white = health, yellow/orange/red = crits.
  One number per damage instance; a hit that splits across pools shows the
  pool parts separately (blue vs white).
- Lab: the Simulacrum is fine as a *measurement lab* (mechanics are the real
  game's); our engine just doesn't model the Simulacrum's own toggles.
  Pause AI. Discard any yellow/orange (crit) readings unless the protocol
  says otherwise.

---

## Recording setup (for any number-reading protocol)

- **Recorder:** OBS Studio with **Replay Buffer** (hotkey saves the last
  1–2 min; one save per trial). GPU-vendor instant replay (NVIDIA App /
  AMD ReLive) as a lighter alternative; Xbox Game Bar (Win+Alt+G, last
  30 s, 60 fps) as the zero-install fallback.
- **Frame rate:** 60 fps = 6 frames inside a 0.1 s window (sufficient);
  120 fps preferred if the game holds 120+ (uncap the in-game FPS limit).
- **Quality:** hardware encoder (NVENC/AMF) at **CQP 15–18** or ≥50 Mbps,
  native resolution — the payload is small damage-number glyphs; artifacts
  make them unreadable.
- **In-game:** damage numbers = Enhanced; motion blur / screen shake off,
  particles low.
- **Playback:** frame-step in MPC-HC (Ctrl+→) or mpv (`.` / `,`).
- **Window-width probe (M1b):** high fire rate = shots per window:
  Twin Grakatas 20/s (~2 in-window), Soma 15/s (~1–2). Frame-step to count
  how many post-break body hits show 5%-sized white numbers before full
  numbers resume. Keep the M1 verdict shot itself on a slow weapon (Lex).

**Bonus readings from the same session:**
- The physical spill of the breaking shot (white part next to the blue
  break) should be ≈ 5% of the spill → confirms the 5% leak value.
- **M1b — window width:** switch to a high fire-rate weapon (≥10/s), spray
  the body through a shield break: count how many post-break shots show
  tiny (5%) white numbers → confirms the 0.1 s window.
- **M1c — weakspot bypass:** repeat step 2 aiming at the **head**: the
  post-break numbers should be full-value (×3 location) even in-window.

**Result:** _not yet run._

---

---

## The queue — what is waiting on a session

Entries believed and never checked in game. This is the inbox of this file:
an item leaves it ONE way, by becoming an M-number below — run, written up,
and applied.

Being listed here is **not** an admission that a number is wrong. A gap the
model KNOWS it has is stated where the model is — `unmodeled:` in the weapon's
own yaml, or `data/unmodelled/reasons.yaml` — and a rule believed off the wiki
carries **Status: unverified** beside itself in `docs/MECHANICS.md`. This list
is only the order to measure them in.

| entry | what one session would settle |
| --- | --- |
| **Sentient Incision** (`venato`, `venato_prime`) | Compare rank0/max on fresh targets from each published damage-column mapping with no other mods, then with base-damage and same-element mods. Record direct noncrit numbers and matching-element first DoT ticks separately to settle ModifiedBase sizing, additive versus replacement behavior and the published DoT exclusion. Use a small Overguard pool to separate the breaking hit's spill from the next hit; repeat with normal/heavy swings, stance slam components and Melee Influence. Record unmapped target behavior and non-copying Extra Hit damage separately. |
| **Coda Motovore** (`coda_motovore`, all forms, M131) | M131 confirms the additive status bracket and Collision Force's sixfold coefficient. U45 client controls cover post-valence selection, ties and negative physical rivens. Record Fury/Primed Reach stacking in game. Separate heavy charge, first damage and full recovery; compare aerial slam and stance-combo slam damage at the same contact point. Timing and existing slam profiles retain their source values until measured. |
| **Every glaive** (MELEE §10) | On one fresh, paused target with the frame, enemy/level, mods, arcanes and combo recorded: separate quick and charged collisions, manual detonations without a collision, and Volatile bounce explosions. Record the direct number, first DoT tick and status icons separately; repeat after combining innate Electricity into Corrosive or Radiation to isolate forced procs. Falcor's charged collision should still force Electricity; Xoris's collision forces Impact and its manual detonation forces Impact plus Electricity. Then time ten throw/catch loops at a fixed distance. Targeted disputes: Xoris charged direct damage; Halikar quick detonation; Coda Pathocyst and Kestrel Prime quick detonation crit rates; Kestrel falloff; Cerata's separate innate Toxin; Falcor's innate punch through with Volatile cards; Power Throw’s per-release damage on each contact, explosion and resulting DoT. Record the opener and next three buffered throws, a miss between releases, and a throw after an interrupted chain. For Deconstructor, compare the six projectiles of one magazine with the first after reload. |
| **Nunchasa** (`nunchasa`, `nunchasa_alt`) | Confirm the full-charge cycle's body/weak-point and Blast charging, whether the alternate forces one Cold proc or the full Frozen state, and the 10 s trail's first tick and stacking. Stats and the current one-proc interpretation follow the weapon page. |
| **Onos** (`onos`, `onos_incarnon`) | The held beam's ramp: the yaml admits the damage climbs to ×2.5 over a hold and models none of it. Read the beam tick at trigger-down, mid-hold and at the top — is ×2.5 the end of a ramp or a step, what clock walks it, and does it survive letting go? Separately, the Incarnon form's charged arm-cannon shot is a second attack with its own explosion and has no entry at all. |
| **Stug** (`stug`, `stug_incarnon`, M109/M127) | M127 settles base-form discrete stacks; both forms' damage, refreshed 1.5 s lifespan, separate piles and capped merge detonation without residual stacks (10 base / 5 Incarnon); headshot explosion bonus; one charge per enemy direct hit and attached explosion, none from ground blobs, four rounds per charge. M109 explains full-at-birth blobs waiting for expiry. Evolution IV uses weapon-wide defaults. Still open: exact fractional-multishot probability; spawn-time emitter remainder; local combine distance, radius and falloff; secondary bounce collision geometry (hits excluded). |
| **Tenet Exec** (`tenet_exec_heavy_slam`, `tenet_exec_block_forward`, M110) | The shockwave beyond its width: the fan between a heavy slam's three lines; whether the blasts go off with the slam or as the wave travels; the falloff, which the module and the page state the opposite way round; and whether a slam-radius bonus widens a blast. |
| **Opticor** (`opticor`, `opticor_quick`) | Its catalog row claims the explosion's CO term reads **1000** — the direct hit's whole base, 250% of the radial's own. M72 measured that exact claim on the Vandal and it held to the point, but a row is transcribed for the entry it NAMES, so this one needs its own four readings: unmodded, and three CO brackets, direct and radial each. |
| **Opticor Vandal** (`opticor_vandal`, `opticor_vandal_quick`) | **Read — M72.** The explosion's term is 400, 388 was 400 quantized, and the charge ramps ×1 → ×2 over the firable 60% of the bar. One reading is still wanted, and it is cheap: a release at a KNOWN point (bar 0.70) to show the ramp is straight — the line predicts 291 + 150 unmodded. It stays here until the change set M72 records is applied. |
| **Melee heavy timing where action events are unavailable** | Available inputs use separate charge and motion clocks (`docs/MELEE.md` §9). For inputs using legacy scripts, time input to the next possible input at 1.0 attack speed, then with wind-up speed added, to identify which interval changes. M73 remains the recorded Tonfa reading. |
| **Coda Sporothrix** (`coda_sporothrix`, and `sporothrix` behind it) | **The barb's 0.9 s eruption**, which both yamls admit they do not model — and the delay is an infobox field, not prose. The panel is not the question: every stat checks out against the rendered page, explosion included (48 = 25 Slash + 23 Viral, 2.0 m, 5% / 3.0×, 55%). Five readings, in this order. **Does the barb still erupt when the direct hit KILLS?** — that is what decides whether the delay is scheduling or lost damage, and with 11 rounds at 1.83/s there are two barbs in the air at once. **Does the eruption crit?** — the infobox gives it 5% / 3.0×, so a yellow number is a one-shot confirmation. **Does it take the Coda's valence element**, which is stated as raising "the listed base damage", and **does it take base-damage mods** — the page declines to say for either. **Two status rolls**: *"Initial hit and explosion apply status separately"*, and the eruption carries innate Viral. |
| **The frame's timeline** (`data::casting`) | Three unmeasured times and one belief. Time, input to input, on top of M105's 1 s Transference: the Chained Sling (`CHAINED_SLING_SECONDS_UNMEASURED`, 1 s), the school's ability (1 s), and Hysteria's cast to the first claw swing (`CAST_SECONDS_UNMEASURED`, 1 s). The belief: Arcane Fury and Strike refresh one buff rather than stacking a second. |
| **Demolisher Devourer** (`demolisher_devourer`) | **Where M89's 0.8 actually sits.** Both readings behind it are HEADSHOT bleeds, and `3.0 × 0.8² = 1.92` — so "a 0.8 in the faction bracket" and "this unit's head multiplier is 1.92 rather than the page's 3.0" predict the same two numbers, and the Bane does not tell them apart because it moves only the faction term. Two shots do, with an unmodded Aklex Prime: the **body, non-critical bleed** (33.9 if the 0.8 is real, 52.9 if the head is what is wrong) and the **head, non-critical DIRECT** hit (360 against 288). The engine carries the first answer today. |
| **A Blast pile filled by a staggered pull** (M108) | Whether the rest of the pull that fills a pile is lost because it is the same PULL or the same INSTANT: M108's pellets all landed on one frame. Wiki `Secondary_Encumber` names the weapons whose one pull hits at several instants — Cyanex (rebounds), Kompressa (embed delay), Catchmoon (travel-time punch through). Fill the pile on an early hit of the pull and watch the host for 1.5 s: a later hit that leaves stacks behind says INSTANT, which is the engine today; nothing left says PULL. No number moves either way until the engine lands pellets at different instants. |
| **Pox, Coda Pox** (`pox`, `coda_pox`) | **How long the spore cloud lasts.** Both pages say "lingering for **4** seconds"; the module gives the Poison Cloud `EffectDuration = 5` on both, and the yamls carry the page's 4 (four ticks a second apart). One reading settles it: one spore on a lone dummy, nothing else firing, and count the cloud's Toxin ticks — four or five. The cloud's whole damage moves by a quarter either way. |
| **A Heavy Scythe's heavy** (`wrath_heavy`, `pride_heavy`, `hespar_heavy`, `thalys_heavy`) | Whether the infobox's 18x (Thalys 2.67x) or the class table's 6x is one heavy attack. Unmodded heavy at 1x combo on a dummy, both hits of the first heavy read: 18x is ~3960 per heavy on Wrath, 6x is ~1320. Every `melee_heavy_total_disputed` row is the same question on its class — a Dual Sword's 4x against 5x, a Dagger's 2x against 5x. |
| **Keratinos's own heavy** (`keratinos_heavy`) | The page's 6x spin then 5x lunge against the stance module's 9x first heavy and the infobox's 7x: count the spin's hits and read them unmodded at 1x combo. |
| **Zenistar's slide** (`zenistar_slide`) | 596 (the 26.0 patch note, 2x like every Heavy Blade) against the module's 260: one unmodded slide attack on a dummy. |
| **Melee heavy slam timing and slides absent from the action catalog** | Available slide inputs use action animation events. Unavailable slides retain the class module's duration; heavy slams retain a 2.0 s recovery. Time ten consecutive inputs for one weapon per affected class. |
| **Fired Up on a Verglas** (`fired_up`, `verglas`) | **Where the pile's Heat enters the hierarchy.** The wiki says only that it "will combine with elements on the weapon"; the engine places it LAST, after every mod and the innate Cold, pooling into a Heat mod's position (owner's rule, docs/MECHANICS.md §3 rule 8). A Sentinel with Fired Up at rank 5, the Verglas unmodded, fire 20+ rounds into a dummy: **Blast** on every pop after the first, 52 at the top, says it joins the Cold; Cold 26 beside Heat 26 says it does not combine at all. Then **Stormbringer** on the Verglas: Magnetic 49.4 and pure Heat 26 at the top is the engine; Radiation (Electricity + Heat) with Cold left pure says the pile sits before the innate. Then **Hellfire**: one Blast of 75.4 says it pools with the mod. Last, **the pause**: stop for 4 s and for 6 s and read the first pop after — the pile kept, then gone. |
| **Every riven at one disposition** (`build::rivens::DISPOSITION`) | DE's Dev Workshop "Ammo Efficiency Changes & Riven Disposition Retirement" (forums.warframe.com/topic/1529475, posted 2026-10-20) states every riven now reads "the equivalent to a Disposition of 1.2", shipping in the 2026-10-22 hotfix; the engine applied it the day before. Confirm after the hotfix that a card's values equal `base x 10 x (rank + 1) x 1.2 x config x roll`: read one known card (its rolls known from before, e.g. the M71 Magistar) on a weapon that was well below 1.2 and one well above, and see both moved by `1.2 / old disposition` with no reroll. |
| **The ammo-efficiency cap** (`rules::ammo::EFFICIENCY_CAP`, `data/notes.yaml` `ammo_efficiency_cap`) | Applied from DE's Dev Workshop ahead of its hotfix. **The cap**: a rifle under Energized Munitions plus Primary Crux at ten stacks, magazine counter read shot by shot — one round per four shots, never fewer. **Brain Storm and Skull Shots at ranks 1 and 2**: the post states only unranked (10%, 0.5 s) and max (40%, 2 s); the engine lerps to 20% / 1 s and 30% / 1.5 s — read DE's export. **The Boltor's Crimson Overture**: whether its +2 base-damage stacks fall from 4x to 3x with the efficiency ("the increase to Base Damage is unchanged"); the engine takes the card's one cap, 3x, for both. **Text**: DE's zh for Brain Storm, Skull Shots and Arcane Pistoleer (`scripts/de_i18n.py`), the zh names and text of Enough for Everyone and Crimson Overture (the Chinese client), and the new English wording of the Vasto's Reaper's Plenty. |
| **Lanka** (`lanka`, `lanka_uncharged`) | **Whether the listed rate adds to the draw.** wiki `Fire Rate` excludes the Lanka from `1 / (Charge Time + 1 / Fire Rate)` and its page prints "inf attacks/sec", but as a sniper the engine takes that formula: 1.0 + 1/1.0 = 2.0 s a full-charge shot, where the draw alone is 1.0 s. Fire it unmodded at full charge, back to back, and time ten shots (2.0 or 1.0 s each; the 10-round magazine reloads in between). A 1.0 s answer needs the yamls' dead `charge_cadence:` field made real. |

---

---

## The index — every entry, and what it settled

An entry is one file under `docs/measurements/`, named `M<n>-<subject>.md`.
**The M-number is the citation**: `data/` and `engine/` cite `M66`, never a
path, so an entry may be renamed but never renumbered.

| # | what it settled | read |
| --- | --- | --- |
| [M1](measurements/M01-toxin-shield-bypass-gate.md) | Is Toxin's shield-bypass damage reduced by the enemy shield gate? | · |
| [M2](measurements/M02-simulacrum-steel-path-toggle.md) | Simulacrum "Steel Path" toggle: does it still boost armor? | · |
| [M3](measurements/M03-corpus-parazon-mercy-cap.md) | Corpus Parazon Mercy cap | ✅ 2026-07-24 (informal) |
| [M4](measurements/M04-anarch-health-curve.md) | Which health curve do Anarchs use? | ✅ 2026-07-24 |
| [M5](measurements/M05-heat-inherit-context-sync.md) | Heat Inherit context sync is bidirectional | ✅ 2026-07-24 (informal) |
| [M6](measurements/M06-frozen-exit-semantics.md) | Frozen exit semantics | ✅ 2026-07-24 (informal) |
| [M7](measurements/M07-freeze-post-thaw-stacks.md) | Who owns the 3 fresh post-thaw Freeze stacks? | ✅ 2026-07-24 |
| [M8](measurements/M08-magnetic-break-proc-attribution.md) | Magnetic break Electricity uses the breaking weapon's context and ordinary body-anchored pile; integer Shield queries match cross-level controls | ✅ 2026-11-13 (owner) |
| [M9](measurements/M09-incarnon-transition-timings.md) | Incarnon transition timings and per-profile mode-switch calibration | ✅ 2026-07-26 · updated 2026-11-07 |
| [M10](measurements/M10-incarnon-reload-buff-reach.md) | What does a reload-speed buff reach on an Incarnon weapon? | ✅ 2026-07-30 (informal) |
| [M11](measurements/M11-on-hit-per-trigger-or-instance.md) | Is an "on hit" perk judged per trigger pull or per damage instance? | ✅ 2026-07-30 (informal) |
| [M12](measurements/M12-torid-lingering-fields-stack.md) | Do overlapping lingering fields STACK on one target? (Torid) | ✅ 2026-07-30 |
| [M13](measurements/M13-torid-field-tick-clock.md) | The lingering field's tick clock, stacking, and Renewed Horror | ✅ 2026-07-30 (informal) |
| [M14](measurements/M14-ammo-remainder-on-buff-expiry.md) | What happens to the ammo remainder when an efficiency buff expires? | ✅ 2026-07-30 |
| [M15](measurements/M15-torid-incarnon-chain-nodes.md) | Does every chain NODE carry a damage sphere, or only the beam's contact point? (Torid Incarnon) | · |
| [M16](measurements/M16-cernos-prime-tap-rate.md) | Tapped bow cadence: zero draw plus modded nock time | Derived from the bow formula |
| [M17](measurements/M17-arch-gun-exilus-slot.md) | Do Arch-Guns have an exilus slot, and is Zodiac Shred eligible? | · |
| [M18](measurements/M18-sentinel-aiming-and-beam-ammo.md) | Sentinel aiming, and the beam ammo cost (Verglas Prime 1 per tick, measured; Larkspur Prime per its page) | ✅ 2026-09-11 |
| [M19](measurements/M19-deadhead-stacking.md) | Do two Deadheads stack? (Primary + Secondary on one weapon) | · |
| [M20](measurements/M20-primary-frostbite-never-stacked.md) | Primary Frostbite could never earn a stack | · 2026-08-02 |
| [M21](measurements/M21-puncture-weakened-crit-explosions.md) | Puncture's Weakened was critting explosions | · 2026-08-02 |
| [M22](measurements/M22-primary-acuity-unconditional.md) | Primary Acuity was an unconditional +350%/+350% | · 2026-08-02 |
| [M23](measurements/M23-semi-rifle-cannonade-rules.md) | Semi-Rifle Cannonade stated its rules in prose and modelled none | · 2026-08-02 |
| [M24](measurements/M24-one-run-gain-cannot-rank.md) | a one-run gain screen cannot rank a status mod | · 2026-08-02 |
| [M25](measurements/M25-spectral-serration-invisibility-gate.md) | Spectral Serration paid +330% to builds that were not invisible | · 2026-08-02 |
| [M26](measurements/M26-arcanes-that-read-the-warframe.md) | the two arcanes that read a WARFRAME, and the one fact still missing | · 2026-08-02 |
| [M27](measurements/M27-buff-seed.md) | the buff seed decides nothing, or everything | · 2026-08-02 |
| [M28](measurements/M28-primary-frostbite-proc-source.md) | Primary Frostbite stacked off procs that applied no status | · 2026-08-02 |
| [M29](measurements/M29-reified-bane-reload-start.md) | Reified Bane starts at the reload, not at the end of it | · 2026-08-03 |
| [M30](measurements/M30-stat-lock-mod-bucket.md) | a stat LOCK stopped at the mod bucket | · 2026-08-04 |
| [M31](measurements/M31-riven-element-hierarchy.md) | a riven's two elements enter the hierarchy backwards, and a combined element may block the chain | · 2026-08-07 |
| [M32](measurements/M32-incarnon-explosion-base-form.md) | the Incarnon's explosion fired on every base-form shot | · 2026-08-07 |
| [M33](measurements/M33-primary-debilitate-split-base.md) | what base a Primary Debilitate split burns off | · 2026-08-08 — base decided, exponent open |
| [M34](measurements/M34-primary-debilitate-blast-threshold.md) | Primary Debilitate was dead on Blast, and only a run could tell | ✅ 2026-08-10 — threshold generalised |
| [M35](measurements/M35-riven-stat-pools-counted.md) | which riven stats a weapon can roll is not derivable, so it was counted | · 2026-08-08 |
| [M36](measurements/M36-felarx-incarnon-and-gun-co.md) | the Felarx's +2000% and Gun CO multiply | ✅ 2026-08-08 (owner) |
| [M37](measurements/M37-debilitate-dot-attrition-bug.md) | a Debilitate DoT eats Attrition TWICE, and it is a BUG | ✅ 2026-08-08 (owner) |
| [M38](measurements/M38-secondary-fortifier-rule.md) | Secondary Fortifier: the RULE is settled, the NUMBER is not — number superseded by M120 | · 2026-08-09 |
| [M39](measurements/M39-secondary-fortifier-level-shaped.md) | Secondary Fortifier's value is LEVEL-SHAPED, and can be negative | ✅ 2026-08-09 |
| [M40](measurements/M40-xatas-whisper-decode.md) | Xata's Whisper decodes exactly, and two of its clauses are still open | · 2026-08-09 |
| [M41](measurements/M41-hitscan-incarnon-explosion-cadence.md) | a hitscan Incarnon's explosion fires ONCE PER TRIGGER PULL | ✅ 2026-08-11 (owner) |
| [M42](measurements/M42-scourge-field-lifetime.md) | the Scourge's field dies when the NEXT THROW STARTS, not when it lands | · 2026-08-14 (owner) |
| [M43](measurements/M43-throw-cycle-includes-reload.md) | a throw pays for its own reload, so the listed rate is HALF the cycle | ✅ 2026-08-14 (owner) |
| [M44](measurements/M44-sniper-combo-and-scope.md) | the sniper combo and the scope, IMPLEMENTED AND UNMEASURED | · 2026-08-14 |
| [M45](measurements/M45-mausolon-lifted-synergy.md) | the Mausolon's Lifted synergy, UNMODELLED AND UNMEASURED | · 2026-08-15 |
| [M46](measurements/M46-chill-ladder.md) | the chill ladder, walked one stack at a time | ✅ 2026-08-16 (owner) |
| [M47](measurements/M47-body-radius-on-the-floor.md) | a body is 0.2 m across the floor, measured by walking into one | ✅ 2026-08-16 (owner) |
| [M48](measurements/M48-burston-prime-co-direct-share.md) | the Burston Prime's CO reads 13 of its 55 on the DIRECT hit too | ✅ 2026-08-16 (owner) |
| [M49](measurements/M49-dual-toxocyst-co-and-carnage-reign.md) | the Dual Toxocyst computes CO on a flat 75, and Carnage Reign's +33% is GATED, not dead | ✅ 2026-08-26 (owner) — resolved |
| [M50](measurements/M50-torid-incarnon-co-base.md) | the Torid Incarnon's CO reads a flat 51, and the default flipped | ✅ 2026-08-16 (owner) |
| [M51](measurements/M51-multiplying-class-reads-evolved-base.md) | a `Multiplying` entry reads its FULL evolved base, and the two CO classes disagree | ✅ 2026-08-16 (owner) |
| [M52](measurements/M52-chain-path-is-fixed.md) | a chain's path is FIXED, and its rule is not in the formation | ✅ 2026-08-17 (owner) |
| [M53](measurements/M53-burston-incarnon-punch-through.md) | the Burston Incarnon PUNCHES THROUGH, and its blast lands behind you | ✅ 2026-08-20 (owner) |
| [M54](measurements/M54-blast-detonation-weak-point.md) | a BLAST detonation carries the weak point ×3 to everything its sphere reaches (its Toxin half superseded by M91) | ✅ 2026-08-22 (owner) |
| [M55](measurements/M55-soma-prime-gunco-base.md) | the Soma Prime's GunCO reads its own 12, and neither Incarnon perk raises it | ✅ 2026-08-22 (owner) |
| [M56](measurements/M56-blast-detonation-no-elemental.md) | a BLAST detonation takes NO elemental bonus, and Lavos can imbue Gas as its own element | ✅ 2026-08-23 (owner) |
| [M57](measurements/M57-quantization-divides-by-moddedbase.md) | quantization divides by ModdedBase, not by the vector's total | ✅ 2026-08-23 (owner) |
| [M58](measurements/M58-status-tick-accumulator.md) | a status tick's accumulator starts at 1, not at 0 | ✅ 2026-08-23 (owner) |
| [M59](measurements/M59-laetum-incarnon-irradiate-echo.md) | the Laetum's Incarnon form doubles Secondary Irradiate's echo | ✅ 2026-08-24 (owner) |
| [M60](measurements/M60-headshot-bonuses-add.md) | headshot bonuses ADD, and the crit-tier ladder holds | ✅ 2026-08-25 (owner) |
| [M61](measurements/M61-shield-break-spillover.md) | a shot that BREAKS a shield keeps killing through it | ⚠ 2026-08-27 (owner) — open |
| [M62](measurements/M62-volley-settles-per-pellet.md) | a volley settles pellet by pellet, and every instance re-reads the target | ✅ 2026-08-27 (owner) |
| [M63](measurements/M63-grimoire-orb-strikes.md) | the Grimoire's orb is six unaimed strikes at ×0.8, and one of them is not a shot | ✅ 2026-08-28 (owner) |
| [M64](measurements/M64-tome-meter-is-a-clock.md) | a Tome's meter is a clock you spend, and a kill leaves ammo on it | ✅ 2026-08-28 (owner) |
| [M65](measurements/M65-tome-mods-eight.md) | the eight Tome mods, and two readings that were wrong about all of them | ✅ 2026-08-28 (owner) |
| [M66](measurements/M66-ballistica-prime-charge-x2.md) | the charge multiplier is (1 + progress), and a full charge is the ×2 end of it | ✅ 2026-08-30 (owner) |
| [M67](measurements/M67-ballistica-prime-incarnon-pierce-and-perks.md) | the Ballistica's Incarnon form pierces bodies, and its two tier-2 perks keep different clocks | ✅ 2026-08-30 (owner) |
| [M68](measurements/M68-primary-compression-evolved-base.md) | Primary Compression pays the EVOLVED base into the base-damage bucket, on the form that carries the AoE | ✅ 2026-08-31 (owner) |
| [M69](measurements/M69-slam-radial-and-flat-add.md) | a slam's radial figure is what a body takes, and a flat base add lands once | ✅ 2026-08-31 (owner) |
| [M70](measurements/M70-gas-cloud-kill-attribution.md) | a Gas cloud's kill is the WEAPON's kill | ✅ 2026-09-01 (owner) |
| [M71](measurements/M71-riven-malus-only-sign.md) | a malus-only riven stat keeps DE's sign, and the listings confirm the size | · 2026-09-01 |
| [M72](measurements/M72-opticor-vandal-co-base-and-ramp.md) | the Opticor Vandal's explosion takes Condition Overload on a base of 400, and its charge ramps ×1 → ×2 across the firable part of the bar | ⚠ 2026-09-02 (owner) — recorded, not implemented |
| [M73](measurements/M73-heavy-attack-two-clocks.md) | a heavy attack is two clocks and each takes its own bucket; a Tennokai swing skips the first | · 2026-09-03 (owner) |
| [M74](measurements/M74-melee-influence-attribution.md) | Melee Influence excludes its source and spreads within a 20 m sphere | · 2026-09-03 (owner) |
| [M75](measurements/M75-combo-point-per-hit-and-body.md) | a stance swing under 100% still earns a combo point, and every hit and body earns its own | · 2026-09-03 (owner) |
| [M76](measurements/M76-blast-one-hit-per-moment.md) | a Blast going off is one hit per MOMENT, not per stack | · 2026-09-03 (owner) |
| [M77](measurements/M77-electricity-stun-refresh.md) | Electricity's stun cannot be re-applied while it runs | · 2026-09-03 (owner) |
| [M78](measurements/M78-kuva-nukor-valence-in-co-base.md) | the valence bonus is inside the Condition Overload base, and the Kuva Nukor counts a status type nobody can see | · 2026-09-04 (owner) |
| [M79](measurements/M79-flat-base-add-and-eclipse.md) | a flat base-damage add rides BESIDE an attack's own multiplier, and Eclipse does not reach Condition Overload | · 2026-09-04 (owner) |
| [M80](measurements/M80-denominator-is-base-damage-only.md) | the quantization denominator is `base × (1 + base-damage mods)` and nothing else | ✅ 2026-09-04 (owner) |
| [M81](measurements/M81-independent-co-applies-after-quantization.md) | an `Independent` Condition Overload multiplier applies AFTER quantization | ✅ 2026-09-04 (owner) |
| [M82](measurements/M82-enemy-overguard-carries-over.md) | an enemy's Overguard carries its excess into what is under it; the depletion gate is the PLAYER's alone | ✅ 2026-09-07 (owner) |
| [M83](measurements/M83-gated-flat-add-and-the-co-base.md) | a Tenno-gated flat base add stays out of the Condition Overload base, exactly as the unconditional half of the same card does | ✅ 2026-09-10 (owner) |
| [M84](measurements/M84-paris-prime-incarnon-co-reads-the-evolved-base.md) | the Paris Prime's Incarnon form computes Condition Overload on ALL of its evolved base, and applies it as a multiplier | ✅ 2026-09-10 (owner) |
| [M85](measurements/M85-boar-incarnon-refuses-punch-through.md) | the Boar Incarnon takes NO punch through, where its base form does; its three self-aiming beams reach nine bodies in all, and only the aimed one can headshot | ✅ 2026-09-10 (owner) |
| [M86](measurements/M86-a-chain-prefers-a-body-nobody-has-reached.md) | a chain hop prefers a body no path has reached yet, and repeats one only when nothing fresh is in range — the rule for EVERY chaining weapon | ✅ 2026-09-10 (owner) |
| [M87](measurements/M87-demolisher-radiation-cannot-land.md) | a Demolisher's Radiation proc never lands; its Impact proc lands and does nothing | ✅ 2026-09-11 (owner) |
| [M88](measurements/M88-boar-prime-co-base-under-reified-bane.md) | Boar Prime's Condition Overload reads the weapon's own base in both forms; Reified Bane's +10 and +14 stay out, and the gated half is +14 | ✅ 2026-09-11 (owner) |
| [M89](measurements/M89-demolisher-flat-multiplier-in-the-faction-bracket.md) | a Demolisher takes a flat 0.8 inside the FACTION bracket, so a hit is ×0.8 and the status it applies is ×0.64 | ✅ 2026-09-13 (group) |
| [M90](measurements/M90-heat-dot-takes-the-weak-point-and-the-accumulator-does-not.md) | a Heat DoT DOES take the weak point, and the accumulator's 1 does NOT | ✅ 2026-09-13 (owner) |
| [M91](measurements/M91-one-weapon-five-elements-four-rows.md) | one weapon, five elements, four rows apiece: every damaging DoT takes the weak point (Toxin included, superseding M54) and a full Blast pile is ten numbers on the host | ✅ 2026-09-13 (owner) |
| [M92](measurements/M92-catalyzing-shields-fixed-gate-on-any-refill.md) | Catalyzing Shields gives its full fixed shield gate on ANY refill, however small — the mod page, not the Update 34 scaling | ✅ 2026-09-14 (owner) |
| [M93](measurements/M93-antique-unique-school-bonus-counts-other-schools.md) | an Antique mod's "unique School" bonus pays once per OTHER school seated on the artifact, never for its own | ✅ 2026-09-14 (owner) |
| [M94](measurements/M94-hysteria-stance-is-fixed-and-grants-ten.md) | Valkyr Talons: Hysteria is fixed in the stance slot; the card grants 5 and its matching slot doubles it to 10 (60 -> 70); the slot takes no Forma | ✅ 2026-09-14 (owner) |
| [M95](measurements/M95-hysteria-combo-points-per-hit.md) | Hysteria's combo points per hit, every combo: they follow no rule of the stance multiplier (a 100% opener earns 1 or 2, the 300% slide earns 1) | ✅ 2026-09-14 (owner) |
| [M96](measurements/M96-additional-combo-count-chance-repeats-per-whole-hundred.md) | Additional Combo Count Chance: each whole 100% repeats a hit's points, and the rest rolls once per BASE point for one (Dakra 9 9 9 8 7 8 at 179.4%, Hysteria 18 to 22 at 120%) | ✅ 2026-09-14 (owner) |
| [M97](measurements/M97-base-combo-points-gain-gate-and-timer.md) | a hit's base combo points (all of them on an ordinary stance, one a hit on Hysteria), Chance to Gain Combo Count as a gate per base point, and a 0-point hit leaving the combo timer alone | ✅ 2026-09-14 (owner) |
| [M98](measurements/M98-void-weakness-overguard-and-thrax-body.md) | Overguard takes Void ×1.5 on any unit; a Thrax Centurion's body takes it too, and the two never stack | ✅ 2026-09-15 (owner) |
| [M99](measurements/M99-heat-strip-steps-without-a-tick.md) | Heat's armour strip reaches 50% on a burn too short to tick, in the four steps, on the capped 2700 (11 → 107 on a Steel Path 210 Heavy Gunner) | ✅ 2026-09-16 (owner) |
| [M100](measurements/M100-electricity-and-gas-ticks-land-on-a-part.md) | Electricity/Gas retain per-stack hit seeds; the latest application part sets the whole tick's landing and headshot-kill classification. Magnetic break: 10 stacks give 3455 with body or head aim, and the count at break is snapshotted. The breaking weapon supplies an ordinary body-applied Electricity proc in the common pile. Single-stack head layers, crit quantization and Tesla neighbour landings are measured too | ✅ 2026-09-17 · 2026-10-26 · 2026-11-12 (owner) |
| [M101](measurements/M101-furis-co-reads-its-own-base-under-haven-foray.md) | the Furis's CO term reads its own base in both forms (20 base, 100 Incarnon), and Haven Foray's +28 and overshield +30 both stay out of it (298 / 282 / 266, 626) | ✅ 2026-09-18 (owner) |
| [M102](measurements/M102-latron-prime-double-tap-flensing-riddled.md) | Latron Prime: Double Tap reaches only the Incarnon explosion (148 + 1935), +40% a shot, one pile per form frozen at each swap; Flensing Spikes strips 20% per bullet for good; Riddled Target stacks keep their own clocks | ✅ 2026-09-20 (owner) |
| [M103](measurements/M103-latron-bounces-punch-through-and-the-gauge.md) | Latron: the Incarnon bounce is three deterministic REFLECTIONS and a weak-point kill sends it into the air, so it is admitted rather than modelled; the Incarnon form takes no punch through and the base form does; a round through two weak points charges the gauge twice and fires every other weak-point trigger twice | ✅ 2026-09-21 (owner) |
| [M105](measurements/M105-warframe-casts-snapshot-strength.md) | a Warframe cast SNAPSHOTS Ability Strength and keeps it for its duration — Valkyr's claws are the strength Hysteria was cast at; Transference out and back is 1 s; Arcane Power Ramp drops to zero at once on a repeated ability | ✅ 2026-09-26 (owner) |
| [M106](measurements/M106-assault-rifle-mods-take-launchers.md) | an "Assault Rifle" mod goes on a launcher — Tainted Mag on the Kuva Ogris — so every launcher draws the assault-rifle pool; whether Rifle Ammo Mutation does too, which the wiki names as refused on an Ogris, is open | ✅ 2026-09-27 (owner) |
| [M107](measurements/M107-critical-mutation-is-a-global-buff.md) | Critical Mutation is a GLOBAL buff — the beam takes it, every kill (a grenade's too) pays in at once, and a throw striking fewer than three enemies takes one step; the throw keeps pace with the reload and takes the weapon's mods | ✅ 2026-09-27 (owner) |
| [M104](measurements/M104-primary-compression-multiplies-on-the-latron-incarnon.md) | Primary Compression MULTIPLIES on the Latron Prime Incarnon rather than joining the base-damage bucket (2097 + 8042 against the bucket's 1074), a rank-2 card pays +70% a metre over the 3.2 m it takes, and the base form earns nothing | ✅ 2026-09-21 (owner) |
| [M108](measurements/M108-blast-pile-drops-the-rest-of-its-shot.md) | the shot that fills a Blast pile keeps nothing past ten: a Boar Prime at 8 procs a shot detonates on the second and leaves no stack, at ~17 pellets once a shot; every neighbour reading is one ten-stack pile (1920 + 288 per crit stack); the lost procs still show the icon and fire Cascadia Empowered (16 750s, 10 host pops) | ✅ 2026-09-29 (owner) |
| [M109](measurements/M109-stug-overflow-shot-waits-its-fuse.md) | a Stug shot carrying more stacks than the cap (multishot over 10, over 5 in Incarnon form) is reported to wait its 1.5 s fuse and lose the excess rather than detonate; built as read, with the count, the crossing and the explosion still to measure | ⚠ 2026-10-03 (owner) — open |
| [M110](measurements/M110-tenet-exec-shockwave-width.md) | a Tenet Exec shockwave is 3 m wide; built with three blasts 5 m apart down a line (three lines from a heavy slam), with the fan, the timing and the falloff still to measure | ⚠ 2026-10-05 (owner) — open |
| [M111](measurements/M111-dual-toxocyst-neurotoxin-and-ricochet-heads.md) | Neurotoxin adds 70% Toxin in Frenzy's and the mods' one Toxin bracket, and a Dual Toxocyst ricochet finds a head 20% of the time | ✅ 2026-10-09 (owner) |
| [M112](measurements/M112-arbucep-volley-costs-six-rounds.md) | an Arbucep pull spends six rounds, one a missile: the 36 magazine empties in six volleys | ✅ 2026-10-12 (owner) |
| [M113](measurements/M113-arbucep-multishot-is-a-fixed-factor-that-reaches-dots.md) | Arbucep multishot is a fixed damage factor (effective multishot over six, never rolled) on the hit and the explosion, and it reaches the DoT seed (720 explosion, ~360 Gas tick at +110%) | ✅ 2026-10-12 (owner) |
| [M114](measurements/M114-epitaph-never-reloads.md) | Epitaph and Epitaph Prime never reload, charged or uncharged: a full-charge shot is the draw plus 1/fire rate (1.027 s, Prime 0.931 s unmodded), and the arsenal's 0.6 s reload is never paid | ✅ 2026-10-13 (owner) |
| [M115](measurements/M115-extra-hit-reads-a-hidden-ips-split.md) | an Extra Hit reads a hidden Impact/Slash/Puncture split on many projectiles — the Akarius Prime's all-Impact rocket reads 10/10/80, most entries a third each — measured with Toxic Lash across 177 attacks | ✅ 2026-10-13 (白苓) |
| [M116](measurements/M116-forceful-finality-pays-the-emptying-burst.md) | Forceful Finality pays every round of the burst that EMPTIES the magazine — a partial one too, and under ammo efficiency only the burst that forces the reload; an Acuity takes the +5 | ✅ 2026-10-14 (owner) |
| [M117](measurements/M117-chamber-and-sniper-combo.md) | Vectis Prime: the chamber is its own factor read off the HUD's rounded-up counter; crit damage is quantized; Cold's crit damage reaches no AoE; the shot combo pays from the hip and builds only scoped; Deadhead is +30%; the Incarnon orb's timeline | ✅ 2026-10-20 (owner) |
| [M119](measurements/M119-multishot-rides-the-round.md) | Multishot adds instances to the weapon's own rounds, not rounds: a body a shot kills swallows the rest of it, a burst is one shot for that, and a punching round rolls its multishot again at each body | ✅ 2026-10-22 (owner) |
| [M120](measurements/M120-fortifier-is-eight-and-capped.md) | Secondary Fortifier is ×8, capped by the Overguard left, and checked as each instance lands on its own body; an instance that breaks the pool alone takes no bonus | ✅ 2026-10-22 (owner) |
| [M121](measurements/M121-haalvu-battery-refill-and-empty-animation.md) | Haalvu: a battery stopped short refills 0.5 s after the last shot at 300 a second; one fired dry waits 2 s, the reload animation, not the 1 s refill | ✅ 2026-10-23 (owner) |
| [M122](measurements/M122-tau-status-chance-vulnerability.md) | Tau multiplies the status chance a body receives by 1 + 10% a stack and counts for Condition Overload; reload speed does not reach a Haalvu's battery; Primary Crux no longer skips the burst reload | ✅ 2026-10-23 (owner) |
| [M123](measurements/M123-acuity-is-three-point-four-nine-eight.md) | Pistol Acuity at rank 10 is 0.318 x 11 = +349.8%, not the card's +350%: a 3x head under it is 8.247x, five Laetum readings to the digit; the card's own rank 7 (254%) says the same; M60's 0.19% was crit damage quantization | ✅ 2026-10-23 (owner) |
| [M124](measurements/M124-per-rank-values-and-card-rounding.md) | Linear per-rank mod values vs rounded card display: 74 mod lines updated to their per-rank increments (Critical Delay -0.1998, Condition Overload 0.7998, Galvanized Reflex +20.46 Initial Combo) | ✅ 2026-10-24 |
| [M125](measurements/M125-a-falling-initial-combo-stack-holds-the-counter.md) | Galvanized Reflex reads 81 at four stacks and 61 at three, 20.46 a stack kept with its decimals; a stack that falls leaves the counter where it was on a fresh combo timer, which takes it to the new floor one combo duration later | ✅ 2026-10-24 (owner) |
| [M126](measurements/M126-stug-blazing-barrel-resets.md) | Stug's Blazing Barrel stacks in both forms without a timer and clears on reload, entering Incarnon and exiting Incarnon; installing the adapter removes charged alternate fire | ✅ 2026-10-26 (owner) |
| [M127](measurements/M127-stug-base-blob-ticks-and-multishot.md) | Stug: both forms have a 1.5 s lifespan refreshed independently of the entity's damage clock and never combine piles; base-form ticks start at creation then every second, ten stacks detonate immediately, +300 yields attached damage 304/308/312 and explosions 375/525/1050; fractional multishot gives discrete stacks | ✅ 2026-10-26 (owner) |
| [M129](measurements/M129-glaive-throw-clock-and-recall.md) | Glaive charge uses wind-up speed and release motion uses attack speed; recall and detonation return at outbound speed, with no input or catch recovery delay; first and consecutive throws are distinct | ✅ 2026-10-28 (owner, qualitative) |
| [M130](measurements/M130-status-weights-before-quantization.md) | Laetum direct damage permits Impact to quantize to zero; Ocucor footage is confounded by Madurai, and Phantasma Prime status presence changes with its Focus school; random proc draws use quantized composition, with no component floor | 2026-10-31 · 2026-11-01 (owner; proc presence, no frequency measurement) |
| [M131](measurements/M131-coda-motovore-status-bracket.md) | Coda Motovore's Slash wheel adds to the status-chance mod bracket (Melee Prowess panel87%); Collision Force's card reports720%, confirming sixfold physical-mod potency. U45 controls establish post-valence wheel selection | 2026-11-01 (owner; panel and card values) |
| [M132](measurements/M132-vermisplicer-secondary-status.md) | Secondary Vermisplicer shares 39% status across five tendrils, 7.8% per tendril; assembly/loadout not identified | 2026-11-14 (owner-supplied panel reading) |
| [M133](measurements/M133-phantasma-beam-ramp-and-central-beam.md) | Phantasma Prime: innate beams merge into DoT `ModifiedBase`, continuous beam ramp (15%→100% over 0.6 s) scales DoT seeds (14 on tap, 669–690 at 10 stacks) and resets per target, and `CentralBeam` does not scale with multishot (`5×(1+MS)+1`) | ✅ 2026-11-26 (owner) |
| [M118](measurements/M118-vectis-prime-compression-and-combo-order.md) | Vectis Prime Incarnon: Primary Compression pays +12% at rank 5 and multiplies, on the direct hit and the orb; the shot combo counts a hit before it pays it; a frozen body takes +1.0 crit damage on the direct hit only; Galvanized Aptitude adds on the weapon's own base, not on Inciting Incident's +200 | ✅ 2026-10-22 (owner) |
| [M128](measurements/M128-aksondol-reload-wave-start.md) | Aksondol applies its Cold wave at reload start; the count, range and trigger interactions follow the wiki and remain unverified in game | ✅ 2026-10-27 (owner: timing only) |

## By weapon

Built from the `M<n>` citations in `data/weapons/`, so a weapon appears here
only where a reading of it is load-bearing in the roster. An entry that
settles a RULE rather than a weapon has no row and is found by number above.

| weapon | id | entries |
| --- | --- | --- |
| Aksondol | `aksondol` | [M128](measurements/M128-aksondol-reload-wave-start.md) |
| Amprex | `amprex` | [M15](measurements/M15-torid-incarnon-chain-nodes.md) |
| Arbucep | `arbucep` | [M112](measurements/M112-arbucep-volley-costs-six-rounds.md) · [M113](measurements/M113-arbucep-multishot-is-a-fixed-factor-that-reaches-dots.md) |
| Atomos | `atomos` | [M15](measurements/M15-torid-incarnon-chain-nodes.md) |
| Ballistica Prime | `ballistica_prime` | [M66](measurements/M66-ballistica-prime-charge-x2.md) · [M67](measurements/M67-ballistica-prime-incarnon-pierce-and-perks.md) · [M80](measurements/M80-denominator-is-base-damage-only.md) · [M81](measurements/M81-independent-co-applies-after-quantization.md) |
| Braton | `braton` | [M1](measurements/M01-toxin-shield-bypass-gate.md) |
| Braton Prime | `braton_prime` | [M41](measurements/M41-hitscan-incarnon-explosion-cadence.md) · [M56](measurements/M56-blast-detonation-no-elemental.md) · [M57](measurements/M57-quantization-divides-by-moddedbase.md) · [M58](measurements/M58-status-tick-accumulator.md) |
| Boar | `boar` | [M85](measurements/M85-boar-incarnon-refuses-punch-through.md) · [M86](measurements/M86-a-chain-prefers-a-body-nobody-has-reached.md) |
| Boar Prime | `boar_prime` | [M29](measurements/M29-reified-bane-reload-start.md) · [M85](measurements/M85-boar-incarnon-refuses-punch-through.md) · [M86](measurements/M86-a-chain-prefers-a-body-nobody-has-reached.md) · [M88](measurements/M88-boar-prime-co-base-under-reified-bane.md) |
| Burston | `burston` | [M15](measurements/M15-torid-incarnon-chain-nodes.md) · [M41](measurements/M41-hitscan-incarnon-explosion-cadence.md) · [M53](measurements/M53-burston-incarnon-punch-through.md) |
| Burston Prime | `burston_prime` | [M48](measurements/M48-burston-prime-co-direct-share.md) · [M54](measurements/M54-blast-detonation-weak-point.md) · [M68](measurements/M68-primary-compression-evolved-base.md) |
| Catabolyst | `catabolyst` | [M107](measurements/M107-critical-mutation-is-a-global-buff.md) |
| Cernos Prime | `cernos_prime` | [M16](measurements/M16-cernos-prime-tap-rate.md) · [M20](measurements/M20-primary-frostbite-never-stacked.md) · [M28](measurements/M28-primary-frostbite-proc-source.md) |
| Coda Catabolyst | `coda_catabolyst` | [M107](measurements/M107-critical-mutation-is-a-global-buff.md) |
| Coda Motovore | `coda_motovore` | [M131](measurements/M131-coda-motovore-status-bracket.md) |
| Cryotra | `cryotra` | [M47](measurements/M47-body-radius-on-the-floor.md) |
| Dual Toxocyst | `dual_toxocyst` | [M9](measurements/M09-incarnon-transition-timings.md) · [M49](measurements/M49-dual-toxocyst-co-and-carnage-reign.md) · [M111](measurements/M111-dual-toxocyst-neurotoxin-and-ricochet-heads.md) |
| Epitaph | `epitaph` | [M114](measurements/M114-epitaph-never-reloads.md) |
| Epitaph Prime | `epitaph_prime` | [M114](measurements/M114-epitaph-never-reloads.md) |
| Felarx | `felarx` | [M36](measurements/M36-felarx-incarnon-and-gun-co.md) · [M37](measurements/M37-debilitate-dot-attrition-bug.md) |
| Furis | `furis` | [M35](measurements/M35-riven-stat-pools-counted.md) · [M101](measurements/M101-furis-co-reads-its-own-base-under-haven-foray.md) |
| Gotva Prime | `gotva_prime` | [M30](measurements/M30-stat-lock-mod-bucket.md) |
| Grimoire | `grimoire` | [M63](measurements/M63-grimoire-orb-strikes.md) · [M64](measurements/M64-tome-meter-is-a-clock.md) |
| Haalvu | `haalvu` | [M121](measurements/M121-haalvu-battery-refill-and-empty-animation.md) · [M122](measurements/M122-tau-status-chance-vulnerability.md) |
| Kuva Nukor | `kuva_nukor` | [M78](measurements/M78-kuva-nukor-valence-in-co-base.md) |
| Kuva Ogris | `kuva_ogris` | [M106](measurements/M106-assault-rifle-mods-take-launchers.md) |
| Laetum | `laetum` | [M9](measurements/M09-incarnon-transition-timings.md) · [M10](measurements/M10-incarnon-reload-buff-reach.md) · [M11](measurements/M11-on-hit-per-trigger-or-instance.md) · [M15](measurements/M15-torid-incarnon-chain-nodes.md) · [M46](measurements/M46-chill-ladder.md) · [M59](measurements/M59-laetum-incarnon-irradiate-echo.md) · [M60](measurements/M60-headshot-bonuses-add.md) · [M61](measurements/M61-shield-break-spillover.md) · [M62](measurements/M62-volley-settles-per-pellet.md) · [M100](measurements/M100-electricity-and-gas-ticks-land-on-a-part.md) · [M130](measurements/M130-status-weights-before-quantization.md) |
| Latron Prime | `latron_prime` | [M102](measurements/M102-latron-prime-double-tap-flensing-riddled.md) · [M103](measurements/M103-latron-bounces-punch-through-and-the-gauge.md) · [M104](measurements/M104-primary-compression-multiplies-on-the-latron-incarnon.md) |
| Larkspur Prime | `larkspur_prime` | [M19](measurements/M19-deadhead-stacking.md) |
| Magistar | `magistar` | [M69](measurements/M69-slam-radial-and-flat-add.md) · [M79](measurements/M79-flat-base-add-and-eclipse.md) |
| Mandonel | `mandonel` | [M47](measurements/M47-body-radius-on-the-floor.md) |
| Mausolon | `mausolon` | [M45](measurements/M45-mausolon-lifted-synergy.md) |
| Nukor | `nukor` | [M78](measurements/M78-kuva-nukor-valence-in-co-base.md) |
| Ocucor | `ocucor` | [M39](measurements/M39-secondary-fortifier-level-shaped.md) · [M130](measurements/M130-status-weights-before-quantization.md) |
| Opticor | `opticor` | [M41](measurements/M41-hitscan-incarnon-explosion-cadence.md) |
| Opticor Vandal | `opticor_vandal` | [M72](measurements/M72-opticor-vandal-co-base-and-ramp.md) |
| Paris Prime | `paris_prime` | [M83](measurements/M83-gated-flat-add-and-the-co-base.md) · [M84](measurements/M84-paris-prime-incarnon-co-reads-the-evolved-base.md) |
| Phage | `phage` | [M133](measurements/M133-phantasma-beam-ramp-and-central-beam.md) |
| Phantasma | `phantasma` | [M15](measurements/M15-torid-incarnon-chain-nodes.md) · [M133](measurements/M133-phantasma-beam-ramp-and-central-beam.md) |
| Phantasma Prime | `phantasma_prime` | [M130](measurements/M130-status-weights-before-quantization.md) · [M133](measurements/M133-phantasma-beam-ramp-and-central-beam.md) |
| Phenmor | `phenmor` | [M9](measurements/M09-incarnon-transition-timings.md) |
| Praedos | `praedos` | [M73](measurements/M73-heavy-attack-two-clocks.md) |
| Sancti Magistar | `sancti_magistar` | [M69](measurements/M69-slam-radial-and-flat-add.md) |
| Scourge | `scourge` | [M42](measurements/M42-scourge-field-lifetime.md) |
| Scourge Prime | `scourge_prime` | [M43](measurements/M43-throw-cycle-includes-reload.md) |
| Soma Prime | `soma_prime` | [M55](measurements/M55-soma-prime-gunco-base.md) |
| Stug | `stug` | [M109](measurements/M109-stug-overflow-shot-waits-its-fuse.md) · [M126](measurements/M126-stug-blazing-barrel-resets.md) · [M127](measurements/M127-stug-base-blob-ticks-and-multishot.md) |
| Tenet Exec | `tenet_exec` | [M110](measurements/M110-tenet-exec-shockwave-width.md) |
| Torid | `torid` | [M12](measurements/M12-torid-lingering-fields-stack.md) · [M13](measurements/M13-torid-field-tick-clock.md) · [M15](measurements/M15-torid-incarnon-chain-nodes.md) · [M20](measurements/M20-primary-frostbite-never-stacked.md) · [M22](measurements/M22-primary-acuity-unconditional.md) · [M24](measurements/M24-one-run-gain-cannot-rank.md) · [M25](measurements/M25-spectral-serration-invisibility-gate.md) · [M27](measurements/M27-buff-seed.md) · [M50](measurements/M50-torid-incarnon-co-base.md) · [M51](measurements/M51-multiplying-class-reads-evolved-base.md) · [M52](measurements/M52-chain-path-is-fixed.md) |
| Verglas Prime | `verglas_prime` | [M22](measurements/M22-primary-acuity-unconditional.md) |
| Vermisplicer | `vermisplicer_secondary` | [M132](measurements/M132-vermisplicer-secondary-status.md) |
| Zylok | `zylok` | [M41](measurements/M41-hitscan-incarnon-explosion-cadence.md) |
