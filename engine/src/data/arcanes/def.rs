use super::*;

/// A parsed arcane definition (rank-parameterized).
#[derive(Debug, Clone)]
pub struct ArcaneDef {
    pub id: String,
    pub name: String,
    pub rarity: Rarity,
    pub max_rank: u32,
    pub requires: Option<String>,
    /// Weapon traits that make the effects inert — `requires` the other way.
    pub inert_on: Vec<String>,
    /// Weapon CLASSES that may equip this arcane at all. Empty = any weapon
    /// whose slot seats the arcane, which is almost all of them.
    ///
    /// An EQUIP rule, not a calc-layer gate. `requires` is
    /// the other thing — it lets the arcane equip and go inert, which is right
    /// for Akimbo Slip Strike and WRONG for these two: the game does not offer
    /// them at all. A picker that offers what the arsenal refuses is a worse
    /// way to say the same thing.
    pub equip_classes: Vec<&'static str>,
    /// …AND THE WEAPON TRAITS, for a family that is not a class.
    ///
    /// A CLASS could not say "Kitgun": a primary Tombfinger is a `rifle` and a
    /// secondary one a `pistol`, exactly like a Braton and a Lex, and the eight
    /// Pax and Residual arcanes go on neither. What separates them is that the
    /// weapon is MODULAR, which is a `traits:` entry on the roster and the same
    /// thing `incarnon` already is.
    ///
    /// An EQUIP rule like `equip_classes` beside it, and for its reason: the
    /// arsenal does not offer these on anything else, so a picker that did
    /// would be a worse way of saying the same thing. Both are ANDed — an
    /// arcane may narrow by either, or by both.
    pub equip_traits: Vec<&'static str>,
    /// DE'S COMPATIBILITY TAGS IT REFUSES, as a mod's `excludes_weapon`: an
    /// arcane is not offered on a weapon stating one of them (Melee Crescendo
    /// off a weapon that cannot perform finishers, `no_finisher`).
    pub excludes_weapon: Vec<&'static str>,
    /// WHICH ARCANE SEATS this arcane fits — `primary`, `secondary`, `melee`.
    ///
    /// Almost always the one directory it is filed under, which is the default
    /// and needs no yaml. The KITGUN family is why it can be a list: a Kitgun is
    /// one weapon with an entry in both slots, so a primary Tombfinger has a
    /// PRIMARY arcane seat and a secondary one a SECONDARY seat, and Pax Charge
    /// goes in either. Ids are globally unique across slots — a test asserts it,
    /// and `secondary(id)` is safe because of it — so filing the same arcane in
    /// two directories was never an option.
    pub seats: Vec<&'static str>,
    /// Verbatim in-game text with rank-varying numbers as `X`.
    pub description: crate::prose::Prose,
    /// WHAT THIS ARCANE DOES IN THE LIVE GAME THAT DE DID NOT MEAN IT TO.
    ///
    /// A FOURTH admission, and the only one that is not a shortfall: the sim
    /// computes this, it matches the game, and it is a bug — so a hotfix
    /// changes the answer and the number a player is reading today rests on
    /// something that can be taken away.
    ///
    /// Text rather than a flag, and rendered rather than a comment, for the
    /// same reason a weapon's `unmodeled:` lines are: this is the sentence the
    /// PLAYER needs, and a maintainer-only note would leave the page silent.
    /// The mechanism itself stays in comments and in MEASUREMENTS.
    pub live_bugs: Vec<String>,
    pub(super) perk: Option<String>,
    pub(super) effects: Vec<ArcEffect>,
}

impl ArcaneDef {
    /// Parsed effect clauses in YAML declaration order.
    pub fn effects(&self) -> &[ArcEffect] {
        &self.effects
    }

    /// Resolve this arcane at `rank` after filtering individual effect clauses.
    pub fn fx_filtered(
        &self,
        rank: u32,
        policy: StackPolicy,
        traits: &[&str],
        tenno: &crate::data::tenno::Tenno,
        mut keep: impl FnMut(usize, &ArcEffect) -> bool,
    ) -> ArcaneFx {
        if self.effects.iter().enumerate().all(|(i, e)| keep(i, e)) {
            return self.fx(rank, policy, traits, tenno);
        }
        let mut filtered = self.clone();
        let mut enervate_kept = true;
        filtered.effects = self
            .effects
            .iter()
            .enumerate()
            .filter(|(i, e)| {
                let ok = keep(*i, e);
                if matches!(e, ArcEffect::Elsewhere(t) if t == "on_hit") && !ok {
                    enervate_kept = false;
                }
                ok
            })
            .map(|(_, e)| e.clone())
            .collect();
        if !enervate_kept {
            filtered.perk = None;
        }
        filtered.fx(rank, policy, traits, tenno)
    }

    /// Does this arcane have an effect the sim knowingly does NOT model?
    ///
    /// `describe_at` already emitted "not modeled", but the card prefers DE's
    /// own text when there is one — and there always is — so the admission sat
    /// in the payload and never reached the screen. This gives the page a fact
    /// it can show ALONGSIDE the official text rather than instead of it
    /// (reported 2026-08-05: Primary Debilitate "doesn't work", and it does not).
    pub fn has_unmodeled(&self) -> bool {
        self.effects
            .iter()
            .any(|e| matches!(e, ArcEffect::Unmodeled { .. }))
    }

    /// The effects on this arcane that load but do NOTHING — what the card
    /// must admit it does not do.
    ///
    /// `ArcEffect::Inert` is where an effect goes when the loader has no arm
    /// for its kind, or has one and cannot use the shape it was given. That
    /// was invisible: `describe_at` prints nothing for it, `has_unmodeled`
    /// does not count it, and so Primary Deadhead's recoil reduction, Primary
    /// Dexterity's combo duration and Secondary Fortifier's overguard were
    /// silently doing zero on a card that promised them.
    ///
    /// DERIVED, never listed — the same rule the mod side follows
    /// (`data::mods::unmodeled_effects`): it reads the effects the loader
    /// actually built, so an arcane that starts dropping one discloses it
    /// without anyone remembering to come back here.
    pub fn unmodeled_effects(&self) -> Vec<String> {
        self.effects
            .iter()
            .filter_map(|e| match e {
                // `combo_duration_bonus` -> "combo duration bonus": the kind
                // IS the description, in the vocabulary the yaml chose.
                ArcEffect::Inert(why) => Some(why.replace('_', " ")),
                _ => None,
            })
            .collect()
    }

    /// Does it act on something this simulator does not have at all?
    pub fn has_out_of_scope(&self) -> bool {
        self.effects
            .iter()
            .any(|e| matches!(e, ArcEffect::OutOfScope { .. }))
    }

    /// Resolve this arcane at `rank` into the sim parameter block.
    ///
    /// Relative crit bonuses stay RELATIVE here (they join the mod buckets):
    /// resolving them against the weapon's base at this layer means resolving
    /// them against the DIRECT part's base, which silently excludes the
    /// explosion — every attack part has its own base crit stats, so only the
    /// sim can multiply them out. `traits` gates `requires` (calc-layer inert,
    /// like mods).
    pub fn fx(
        &self,
        rank: u32,
        policy: StackPolicy,
        traits: &[&str],
        tenno: &crate::data::tenno::Tenno,
    ) -> ArcaneFx {
        let rank = rank.min(self.max_rank);
        let mut fx = ArcaneFx {
            id: self.id.clone(),
            ..ArcaneFx::none()
        };
        if let Some(req) = &self.requires {
            if !traits.contains(&req.as_str()) {
                return fx; // required trait absent: effects inert, id kept
            }
        }
        if self.inert_on.iter().any(|t| traits.contains(&t.as_str())) {
            return fx;
        }
        if self.perk.as_deref() == Some("secondary_enervate") {
            fx.enervate_rank = Some(rank as u8);
        }
        let assumed = policy == StackPolicy::AssumedMax;
        for e in &self.effects {
            match e {
                ArcEffect::ComboCountChance(scale) => fx.combo_count_chance += scale.at(rank, self.max_rank),
                ArcEffect::ComboCountChanceOnLifted(scale) => fx.combo_count_chance_on_lifted += scale.at(rank, self.max_rank),
                ArcEffect::Buff {
                    trigger,
                    grant,
                    scale,
                    max_stacks,
                    duration,
                    all_drop,
                    one_per_instance,
                    max_distance_m,
                } => {
                    if policy == StackPolicy::BaseOnly {
                        continue; // sentinel: conditional never fires
                    }
                    // Every grant is stored as the raw per-rank value: a plain
                    // ratio, or a RELATIVE bonus the sim multiplies by the
                    // attack part's own base (CritDamage, StatusChance).
                    let per_stack = scale.at(rank, self.max_rank);
                    fx.buffs.push(ArcBuffSpec {
                        owner: self.id.clone(),
                        grant: *grant,
                        trigger: *trigger,
                        per_stack,
                        max_stacks: *max_stacks,
                        // AssumedMax = 100% uptime, which is a buff with no
                        // clock. Said as a duration rather than as a flag,
                        // like every other never-expires in the engine.
                        duration: if assumed {
                            crate::model::NO_TIMEOUT
                        } else {
                            *duration
                        },
                        all_drop: *all_drop,
                        one_per_instance: *one_per_instance,
                        max_distance_m: *max_distance_m,
                        // EARNED from zero: an arcane's stacks come from kills
                        // and procs, and a fight that cannot produce them must
                        // not be credited with them (docs/BUFFS.md).
                        initial_stacks: 0,
                    });
                }
                e @ (ArcEffect::TennoScaled { .. } | ArcEffect::ShieldStepDamage { .. }) => {
                    if policy == StackPolicy::BaseOnly {
                        continue; // sentinel: no Tenno stands behind it
                    }
                    // The gate first, then the value, then the rank's cap.
                    let (grant, bonus) = match e {
                        ArcEffect::TennoScaled { stat, above, per_unit, min_energy_pct, grant, cap } => {
                            let amount = if tenno.state.energy_pct + 1e-12 < *min_energy_pct { 0.0 } else {
                                (per_unit * (stat.of(tenno) - above).max(0.0)).min(cap.at(rank, self.max_rank))
                            };
                            fx.wielder_scaling.push(WielderScaling {
                                stat: *stat,
                                grant: *grant,
                                above: *above,
                                per_unit: *per_unit,
                                min_energy_pct: *min_energy_pct,
                                cap: cap.at(rank, self.max_rank),
                                initial_bonus: amount,
                            });
                            (*grant, amount)
                        }
                        ArcEffect::ShieldStepDamage { scale, step, overshield_factor, cap } => {
                            let normal = (tenno.shield / step).floor();
                            let over = (tenno.state.overshield_points / step).floor();
                            (ArcGrant::BaseDamage, ((normal + overshield_factor * over) * scale.at(rank, self.max_rank)).min(*cap))
                        }
                        _ => unreachable!(),
                    };
                    if bonus <= 0.0 {
                        continue; // no frame, or below the threshold: nothing to list
                    }
                    fx.buffs.push(ArcBuffSpec {
                        owner: self.id.clone(),
                        grant,
                        trigger: ArcTrigger::Passive,
                        per_stack: bonus,
                        max_stacks: 1,
                        // A Warframe stat does not decay mid-fight. It was a
                        // `pinned` flag beside a 0 s duration, which is a
                        // decay loop that would spin if anything ever read it.
                        duration: crate::model::NO_TIMEOUT,
                        all_drop: false,
                        // A passive has no instance to be one-per.
                        one_per_instance: false,
                        max_distance_m: None,
                        initial_stacks: 1,
                    });
                }
                ArcEffect::CondCritChance(sc) => {
                    if assumed {
                        fx.crit_chance_relative += sc.at(rank, self.max_rank);
                    }
                }
                ArcEffect::WeakpointCritChance(sc) => {
                    if assumed {
                        fx.weakpoint_crit_chance_relative += sc.at(rank, self.max_rank);
                    }
                }
                ArcEffect::AddedElement { element, scale, max_stacks } => {
                    // NOT GATED ON `assumed`, and that is the owner's call
                    // rather than a reading of the card: the trigger is a
                    // Warframe cast, which this arena has no way to perform, so
                    // the alternative to holding every stack is paying nothing
                    // at all. A melee player casts, so this is held for the
                    // whole engagement and the card's timer never runs out.
                    //
                    // The pile expires WHOLE in game, so holding the cap costs
                    // four casts a window rather than one — which makes this
                    // generous rather than neutral, and the data file says so.
                    let v = scale.at(rank, self.max_rank) * f64::from(*max_stacks);
                    match fx.added_elements.iter_mut().find(|(t, _)| t == element) {
                        Some(slot) => slot.1 += v,
                        None => fx.added_elements.push((*element, v)),
                    }
                }
                ArcEffect::Debilitate(sc) => {
                    // NOT gated on `assumed`: the roll is per damage instance
                    // and the sim rolls it, so this is emergent either way.
                    fx.debilitate_chance = sc.at(rank, self.max_rank);
                }
                ArcEffect::FinalDamageCap(sc) => {
                    if assumed {
                        fx.final_multiplier = 1.0 + sc.at(rank, self.max_rank);
                    }
                }
                // NOT gated on `assumed`: the sim arms it shot by shot.
                ArcEffect::WeakpointNextShotDamage(sc) => {
                    fx.weakpoint_next_shot_damage = sc.at(rank, self.max_rank);
                }
                ArcEffect::CondReloadSpeed(sc) => {
                    if assumed {
                        fx.reload_bonus += sc.at(rank, self.max_rank);
                    }
                }
                ArcEffect::HeadshotMultiplier { value, unlocks_at } => {
                    if rank >= *unlocks_at {
                        fx.headshot_multiplier_bonus += value;
                    }
                }
                ArcEffect::RechargeableMagazine { scale } => {
                    // THE DELAY IS THE RELOAD, shortened by reload speed like
                    // any other: "recharge delay is further reduced (stacking
                    // additively) by reload speed mods". So the bonus joins the
                    // bucket the mods already feed, and the panel's own
                    // `reload_seconds` IS the delay with nothing to recompute.
                    fx.reload_bonus += scale.at(rank, self.max_rank);
                    fx.rechargeable_magazine = true;
                }
                ArcEffect::ReloadSpeed { value, unlocks_at } => {
                    if rank >= *unlocks_at {
                        fx.reload_bonus += value;
                    }
                }
                ArcEffect::Recoil { scale, unlocks_at, when } => {
                    if rank >= *unlocks_at && when.is_none_or(|c| c.holds(tenno)) {
                        fx.recoil_bonus -= scale.at(rank, self.max_rank).abs();
                    }
                }
                ArcEffect::Accuracy { scale, when } => {
                    if when.map_or(assumed, |c| c.holds(tenno)) {
                        fx.accuracy_bonus += scale.at(rank, self.max_rank);
                    }
                }
                ArcEffect::PerColdDamage { scale, max_stacks } => {
                    fx.per_cold_base_damage = scale.at(rank, self.max_rank);
                    fx.cold_cap = *max_stacks;
                }
                ArcEffect::FlatDamageOnStatus(sc) => {
                    fx.flat_damage_on_status = sc.at(rank, self.max_rank);
                }
                ArcEffect::EncumberChance { scale: sc, condition } => {
                    fx.encumber_chance = sc.at(rank, self.max_rank);
                    fx.encumber_condition = *condition;
                }
                ArcEffect::ColdBurst { scale, radius0, radius1 } => {
                    fx.cold_burst_radius_m = radius0 + (radius1 - radius0) * f64::from(rank) / f64::from(self.max_rank.max(1));
                    fx.cold_bursts_on_puncture = scale.at(rank, self.max_rank).round() as u32;
                }
                ArcEffect::ExodiaContagion(sc) => fx.contagion = sc.at(rank, self.max_rank),
                ArcEffect::ExodiaEpidemic(sc) => fx.epidemic = sc.at(rank, self.max_rank),
                ArcEffect::ExodiaForce(sc) => fx.force = sc.at(rank, self.max_rank),
                ArcEffect::ExodiaBrave(sc) => fx.brave = sc.at(rank, self.max_rank),
                ArcEffect::PaxSeeker(sc) => fx.seeker_count = sc.at(rank, self.max_rank) as u32,
                ArcEffect::Residual { scale, element, damage, radius, interval, status } => {
                    let ramp = |[a,b]: [f64; 2]| a + (b-a) * rank as f64 / self.max_rank as f64;
                    fx.residual = Some(super::fx::Residual {
                        duration: scale.at(rank, self.max_rank), element: *element,
                        damage: ramp(*damage), radius: ramp(*radius), interval: *interval, status: *status,
                    });
                }
                // Team-context / out-of-scope — no sim payload.
                ArcEffect::PerAllyCritChance(_)
                | ArcEffect::Unmodeled { .. }
                | ArcEffect::OutOfScope { .. } => {}
                // AN ECHO NEEDS SOMEBODY TO ECHO TO, and until 2026-08-17 the
                // arena had one body — so this sat in the group above with the
                // team buffs, correctly worth nothing. A formation is what
                // turns it on: *"deal X% of the hit damage to enemies within
                // Xm"*, and there are enemies now.
                ArcEffect::AoeEcho { scale, radius0, radius1, needs_radiation } => {
                    fx.echo_share = scale.at(rank, self.max_rank);
                    fx.echo_needs_radiation_stacks = *needs_radiation;
                    fx.echo_radius_m = radius0
                        + (radius1 - radius0)
                            * if self.max_rank == 0 {
                                1.0
                            } else {
                                rank as f64 / self.max_rank as f64
                            };
                }
                // …AND SO DOES A SPREAD. Melee Influence is worth exactly
                // nothing against one body — the statuses it copies have
                // nowhere to go — so the ruler that can see it is the group
                // one, the same as the echo above.
                ArcEffect::StatusSpread { scale, radius0, radius1, seconds0, seconds1 } => {
                    let lerp = |a: f64, b: f64| {
                        a + (b - a)
                            * if self.max_rank == 0 {
                                1.0
                            } else {
                                rank as f64 / self.max_rank as f64
                            }
                    };
                    fx.influence_chance = scale.at(rank, self.max_rank);
                    fx.influence_radius_m = lerp(*radius0, *radius1);
                    fx.influence_seconds = lerp(*seconds0, *seconds1);
                }
                ArcEffect::DuplicateOnBaseCrit(sc) => fx.duplicate_chance = sc.at(rank, self.max_rank),
                ArcEffect::HeavyCritPerInput { scale, max_stacks } => {
                    fx.heavy_crit_per_input = scale.at(rank, self.max_rank);
                    fx.heavy_crit_max_stacks = *max_stacks;
                }
                ArcEffect::CritDamagePerPunctureChance(sc) => fx.crit_damage_per_puncture_chance = sc.at(rank, self.max_rank),
                ArcEffect::DuplicateStatusOnDisplacement(sc) => fx.displacement_stacks = sc.at(rank, self.max_rank) as usize,
                ArcEffect::MeleeVortex { chance, radius_m, duration_seconds } => {
                    if policy != StackPolicy::BaseOnly {
                        fx.melee_vortex_chance = chance.at(rank, self.max_rank);
                        fx.melee_vortex_radius_m = *radius_m;
                        fx.melee_vortex_duration_seconds = *duration_seconds;
                    }
                }
                ArcEffect::SlamPull { chance, radius, duration_seconds } => {
                    if policy != StackPolicy::BaseOnly {
                        fx.slam_pull_chance = *chance;
                        fx.slam_pull_radius_m = radius.at(rank, self.max_rank);
                        fx.slam_pull_duration_seconds = *duration_seconds;
                    }
                }
                ArcEffect::DamageVsFrozen(sc) => fx.frozen_multiplier = sc.at(rank, self.max_rank),
                ArcEffect::OverguardDamage(sc) => {
                    fx.overguard_multiplier = 1.0 + sc.at(rank, self.max_rank);
                }
                ArcEffect::AmmoEfficiency { scale, when } => {
                    if when.map_or(assumed, |c| c.holds(tenno)) {
                        fx.ammo_efficiency += scale.at(rank, self.max_rank);
                    }
                }
                // PER METRE, under BOTH policies. The arcane's own condition is
                // "on aim", which is a Tenno state the resolver already asks
                // (`TennoCondition::Aiming`) rather than a fight event the sim
                // would have to watch — so there is nothing here for Emergent
                // to hold back, unlike a stacking buff that has to be earned.
                ArcEffect::CompressionDamage(sc) => {
                    fx.compression_damage_per_m += sc.at(rank, self.max_rank);
                }
                ArcEffect::CompressionAmmoEfficiency(sc) => {
                    fx.compression_effectiveness_per_m += sc.at(rank, self.max_rank);
                }
                ArcEffect::Dauntless { cost, flat_damage } => {
                    if policy != StackPolicy::BaseOnly {
                        fx.dauntless_overguard_cost = cost.at(rank, self.max_rank);
                        fx.dauntless_flat_base_damage = flat_damage.at(rank, self.max_rank);
                    }
                }
                ArcEffect::Darkshot { crit_chance, duration } => {
                    if policy != StackPolicy::BaseOnly {
                        fx.darkshot_crit_chance += crit_chance.at(rank, self.max_rank);
                        fx.darkshot_duration = if assumed && tenno.state.invisible {
                            crate::model::NO_TIMEOUT
                        } else {
                            *duration
                        };
                    }
                }
                ArcEffect::ShotgunChipflip { threshold, bonus, duration } => {
                    if policy != StackPolicy::BaseOnly {
                        fx.chipflip_threshold = threshold.at(rank, self.max_rank).round() as u32;
                        fx.chipflip_bonus = *bonus;
                        fx.chipflip_duration = if assumed { crate::model::NO_TIMEOUT } else { *duration };
                    }
                }
                ArcEffect::MeleeScourge { chance, count } => {
                    if policy != StackPolicy::BaseOnly {
                        fx.scourge_chance = *chance;
                        fx.scourge_count = count.at(rank, self.max_rank).round() as u32;
                    }
                }
                ArcEffect::PlatedRound {
                    damage_per_stack,
                    baseline_clip,
                    power_attenuation,
                    duration,
                } => {
                    if policy != StackPolicy::BaseOnly {
                        fx.plated_round_per_stack = *damage_per_stack;
                        fx.plated_round_baseline_clip = *baseline_clip;
                        fx.plated_round_power_atten = *power_attenuation;
                        fx.plated_round_duration = if assumed {
                            crate::model::NO_TIMEOUT
                        } else {
                            duration.at(rank, self.max_rank)
                        };
                    }
                }
                ArcEffect::Inert(_) | ArcEffect::Elsewhere(_) => {}
            }
        }
        fx
    }

    /// Display line for a single effect clause `idx` at `rank`.
    pub fn describe_effect_at(&self, idx: usize, rank: u32) -> Option<String> {
        let rank = rank.min(self.max_rank);
        let e = self.effects.get(idx)?;
        if self.perk.as_deref() == Some("secondary_enervate")
            && matches!(e, ArcEffect::Elsewhere(t) if t == "on_hit")
        {
            return Some(format!(
                "On Hit: +10% flat Crit Chance per stack (resets after {} big crit{})",
                rank + 1,
                if rank == 0 { "" } else { "s" }
            ));
        }
        self.format_one_effect(e, rank)
    }

    /// Display lines at a rank — OUR statement of what the model computes
    /// (mirrors [`crate::model::ModEffect::describe`]).
    pub fn describe_at(&self, rank: u32) -> Vec<String> {
        let rank = rank.min(self.max_rank);
        let mut out = Vec::new();
        if self.perk.as_deref() == Some("secondary_enervate") {
            out.push("On Hit: +10% flat Crit Chance per stack".to_string());
            out.push(format!(
                "Resets after {} big crit{}",
                rank + 1,
                if rank == 0 { "" } else { "s" }
            ));
        }
        for e in &self.effects {
            if let Some(line) = self.format_one_effect(e, rank) {
                out.push(line);
            }
        }
        out
    }

    fn format_one_effect(&self, e: &ArcEffect, rank: u32) -> Option<String> {
        let at = |sc: &Scale| sc.at(rank, self.max_rank);
        let mut out = Vec::with_capacity(1);
        match e {
                ArcEffect::ComboCountChance(sc) => out.push(format!("{} additional Combo Count Chance", pct(at(sc)))),
                ArcEffect::ComboCountChanceOnLifted(sc) => out.push(format!("{} additional Combo Count Chance against Lifted enemies", pct(at(sc)))),
                ArcEffect::Buff {
                    trigger,
                    grant,
                    scale,
                    max_stacks,
                    duration,
                    all_drop,
                    one_per_instance,
                    max_distance_m,
                } => {
                    let what = match grant {
                        ArcGrant::BaseDamage => "Base Damage",
                        ArcGrant::Multishot => "Multishot",
                        ArcGrant::ReloadSpeed => "Reload Speed",
                        ArcGrant::CritDamage => "Critical Damage",
                        ArcGrant::CritChance => "Critical Chance",
                        ArcGrant::StatusChance => "Status Chance",
                        ArcGrant::AmmoEfficiency => "Ammo Efficiency",
                    };
                    let when = match trigger {
                        ArcTrigger::Kill => "On Kill",
                        ArcTrigger::HeadshotKill => "On Precision Headshot Kill",
                        ArcTrigger::MeleeKill => "On Melee Kill",
                        ArcTrigger::HeatStatus => "On Heat Status",
                        ArcTrigger::ElectricityStatus => "On Electricity Status",
                        ArcTrigger::ToxinStatus => "On Toxin Status",
                        ArcTrigger::ColdStatus => "On Cold Status",
                        ArcTrigger::WeakpointHit => "On Weak Point Hit",
                        ArcTrigger::Passive => "Always",
                        ArcTrigger::ComboSwap => "Per melee combo multiplier consumed on swap",
                    };
                    let within = max_distance_m.map_or(String::new(), |m| format!(" within {m}m"));
                    let decay = if *all_drop { "all drop on timeout" } else { "lose one on timeout" };
                    // The per-instance cap belongs on the CARD: it is the
                    // difference between a shotgun gaining one stack a shot and
                    // gaining twelve, and nothing else on screen says which.
                    let rate = if *one_per_instance { ", one per shot" } else { "" };
                    out.push(format!(
                        "{when}{within}: {} {what} per stack ×{max_stacks}{rate}, {duration}s ({decay})",
                        pct(at(scale))
                    ));
                }
                ArcEffect::TennoScaled { stat, above, per_unit, min_energy_pct, grant, cap } => {
                    let what = match grant {
                        ArcGrant::Multishot => "Multishot",
                        _ => "Damage",
                    };
                    let of = match stat {
                        TennoStat::Armor => "Warframe Armor",
                        TennoStat::MaxEnergy => "Warframe Max Energy",
                        TennoStat::Health => "Warframe Health",
                        TennoStat::Shields => "Warframe Shields",
                    };
                    let past = if *above > 0.0 { format!(" past {above}") } else { String::new() };
                    let gate = if *min_energy_pct > 0.0 {
                        format!(" while at or above {}% Energy", (min_energy_pct * 100.0).round())
                    } else {
                        String::new()
                    };
                    out.push(format!(
                        "{} {what} per point of {of}{past}, up to {}{gate}",
                        pct(*per_unit),
                        pct(at(cap))
                    ));
                }
                ArcEffect::CondCritChance(sc) => {
                    out.push(format!("{} Crit Chance (conditional)", pct(at(sc))));
                }
                ArcEffect::WeakpointCritChance(sc) => out.push(format!(
                    "On Roll: {} Crit Chance on weak-point hits",
                    pct(at(sc))
                )),
                ArcEffect::FinalDamageCap(sc) => out.push(format!(
                    "On Ability Cast: next shot ×{:.0} damage cap (0.5%/energy)",
                    1.0 + at(sc)
                )),
                ArcEffect::WeakpointNextShotDamage(sc) => out.push(format!(
                    "On Weak Point Hit: {} damage on the next shot",
                    pct(at(sc))
                )),
                ArcEffect::CondReloadSpeed(sc) => out.push(format!(
                    "On Ability Cast: {} Reload Speed (conditional)",
                    pct(at(sc))
                )),
                ArcEffect::HeadshotMultiplier { value, unlocks_at } => {
                    if rank >= *unlocks_at {
                        out.push(format!("{} to Headshot Multiplier", pct(*value)));
                    }
                }
                ArcEffect::RechargeableMagazine { scale } => out.push(format!(
                    "the magazine RECHARGES instead of reloading, {} Recharge Delay",
                    pct(at(scale))
                )),
                ArcEffect::ReloadSpeed { value, unlocks_at } => {
                    if rank >= *unlocks_at {
                        out.push(format!("{} Reload Speed", pct(*value)));
                    }
                }
                ArcEffect::Recoil { scale, unlocks_at, when } => {
                    if rank >= *unlocks_at {
                        out.push(format!(
                            "{} Weapon Recoil{}",
                            pct(-at(scale).abs()),
                            when.map(|c| format!(" {}", c.describe())).unwrap_or_default()
                        ));
                    }
                }
                ArcEffect::Accuracy { scale, when } => out.push(format!(
                    "{} Accuracy{}",
                    pct(at(scale)),
                    when.map(|c| format!(" {}", c.describe())).unwrap_or_default()
                )),
                ArcEffect::PerColdDamage { scale, max_stacks } => out.push(format!(
                    "{} Damage per Cold status on the target (×{max_stacks})",
                    pct(at(scale))
                )),
                ArcEffect::AddedElement { element, scale, max_stacks } => out.push(format!(
                    "{} {element:?} per Ability Cast (×{max_stacks}), held all fight",
                    pct(at(scale))
                )),
                ArcEffect::FlatDamageOnStatus(sc) => out.push(format!(
                    "On Status: +{:.0} flat damage of the proc's type",
                    at(sc)
                )),
                ArcEffect::EncumberChance { scale: sc, .. } => out.push(format!(
                    "On Status: {} chance of one extra random status",
                    pct(at(sc))
                )),
                ArcEffect::ColdBurst { scale, .. } => out.push(format!(
                    "On Puncture: apply {:.0} Cold stacks",
                    at(scale)
                )),
                ArcEffect::PerAllyCritChance(sc) => out.push(format!(
                    "{} Crit Chance per ally-affecting buff (team context)",
                    pct(at(sc))
                )),
                // …AND THE CARD STATES THE GATE. Not a footnote: the echo is
                // worth exactly nothing until the target is at 10 stacks, so a
                // line printing only the payout would describe the good half of
                // a conditional as if it were the whole thing.
                ArcEffect::AoeEcho { scale, needs_radiation, .. } => out.push(if *needs_radiation > 0 {
                    format!(
                        "on a target at {needs_radiation} Radiation stacks: {} of the hit damage echoed to nearby enemies (AoE)",
                        pct(at(scale))
                    )
                } else {
                    format!("{} of the hit damage echoed to nearby enemies (AoE)", pct(at(scale)))
                }),
                // THE THREE NUMBERS THE CARD IS, in the order they happen:
                // the roll, the clock it opens and the radius that clock makes
                // matter. A line printing only the chance would read as a
                // damage bonus, which is the one thing this card is not.
                ArcEffect::StatusSpread { scale, radius0, radius1, seconds0, seconds1 } => {
                    let ramp = |a: f64, b: f64| {
                        a + (b - a) * f64::from(rank) / f64::from(self.max_rank.max(1))
                    };
                    out.push(format!(
                        "on a melee Electricity status: {} chance that elemental statuses also land on everything within {:.0} m, for {:.0} s",
                        pct(at(scale)),
                        ramp(*radius0, *radius1),
                        ramp(*seconds0, *seconds1),
                    ));
                }
                ArcEffect::DuplicateOnBaseCrit(sc) => out.push(format!(
                    "on a base (yellow) critical melee hit: {} chance it strikes again, its crit and status rolled anew",
                    pct(at(sc))
                )),
                ArcEffect::HeavyCritPerInput { scale, max_stacks } => out.push(format!(
                    "each melee input that lands: +{} critical chance on the next heavy attack, up to {}; spent when that heavy connects",
                    pct(at(scale)),
                    pct(at(scale) * f64::from(*max_stacks))
                )),
                ArcEffect::ShieldStepDamage { scale, step, overshield_factor, cap } => out.push(format!(
                    "+{} melee damage per {step} shields and +{} per {step} overshields, up to {}",
                    pct(at(scale)), pct(at(scale) * overshield_factor), pct(*cap)
                )),
                ArcEffect::CritDamagePerPunctureChance(sc) => out.push(format!(
                    "+{:.1}x critical damage per 10% Puncture status chance", at(sc)
                )),
                ArcEffect::DuplicateStatusOnDisplacement(sc) => out.push(format!(
                    "{} additional stacks of active statuses on melee displacement", at(sc)
                )),
                ArcEffect::MeleeVortex { chance, radius_m, duration_seconds } => out.push(format!(
                    "on melee kill of a Magnetic-afflicted enemy: {} chance to pull enemies within {radius_m:.0}m for {duration_seconds:.1}s",
                    pct(at(chance))
                )),
                ArcEffect::SlamPull { chance, radius, duration_seconds } => out.push(format!(
                    "on Ground Slam: {} chance to pull enemies within {:.0}m for {duration_seconds:.1}s",
                    pct(*chance),
                    at(radius)
                )),
                ArcEffect::DamageVsFrozen(sc) => out.push(format!(
                    "x{:.2} damage to a target at ten Cold stacks — every melee hit and every spectral dagger",
                    at(sc)
                )),
                // "x8 Extra Damage to Overguard" is the total, measured (M120).
                ArcEffect::OverguardDamage(sc) => out.push(format!(
                    "×{:.0} damage to Overguard, up to the Overguard left",
                    1.0 + at(sc)
                )),
                ArcEffect::AmmoEfficiency { scale, when } => out.push(format!(
                    "{} ammo efficiency{}",
                    pct(at(scale)),
                    when.map(|c| format!(" {}", c.describe())).unwrap_or_default()
                )),
                // Per METRE OF RADIUS LOST, and the card says so — the number a
                // player can check against the panel is the weapon's, and the
                // panel is where it appears.
                ArcEffect::CompressionDamage(sc) => out.push(format!(
                    "while aiming: ×0.2 explosion radius, {} damage per metre of radius lost",
                    pct(at(sc))
                )),
                ArcEffect::CompressionAmmoEfficiency(sc) => out.push(format!(
                    "while aiming: {} ammo efficiency per metre of radius lost",
                    pct(at(sc))
                )),
                // Say so, rather than silently listing nothing: the panel's
                // job is to state what the model does, and "this one is out of
                // scope" is part of that.
                ArcEffect::Debilitate(sc) => out.push(format!(
                    "{} chance to split a 10-stack combined status into one of its parts",
                    pct(at(sc))
                )),
                ArcEffect::Dauntless { cost, flat_damage } => out.push(format!(
                    "while Overguard >= {:.0}: +{:.0} flat base damage, consuming {:.0} Overguard per hit",
                    at(cost),
                    at(flat_damage),
                    at(cost)
                )),
                ArcEffect::Darkshot { crit_chance, duration } => out.push(format!(
                    "on damaging enemy Overguard while invisible: {} Critical Chance for {duration:.0} s",
                    pct(at(crit_chance))
                )),
                ArcEffect::ShotgunChipflip { threshold, bonus, duration } => {
                    let n = at(threshold).round() as u32;
                    out.push(format!(
                        "{n}+ weak-point pellets in a shot (every {n} passes): {} Critical Chance for {duration:.0} s; {n}+ non-weak-point pellets (every {n} passes): {} Critical Damage for {duration:.0} s",
                        pct(*bonus),
                        pct(*bonus),
                    ));
                }
                ArcEffect::MeleeScourge { chance, count } => out.push(format!(
                    "while Combo Multiplier < 5x: {} chance on melee hit to apply {:.0} distinct random statuses (0 DoT damage)",
                    pct(*chance),
                    at(count),
                )),
                ArcEffect::PlatedRound { duration, .. } => out.push(format!(
                    "on reload: increased damage per round loaded based on max magazine size for {:.0} s",
                    at(duration),
                )),
                ArcEffect::ExodiaContagion(sc) => out.push(format!("Aim-gliding melee projectile gains +{} damage beyond 30 m", pct(at(sc)))),
                ArcEffect::ExodiaEpidemic(sc) => out.push(format!("Airborne slam suspends enemies for {} s", at(sc))),
                ArcEffect::ExodiaForce(sc) => out.push(format!("50% per melee status for {} weapon damage within 6 m", pct(at(sc)))),
                ArcEffect::ExodiaBrave(sc) => out.push(format!("{} energy/s for 4 s per heavy attack kill, up to 3 stacks", at(sc))),
                ArcEffect::PaxSeeker(sc) => out.push(format!("{} homing bolts on headshot kill", at(sc))),
                ArcEffect::Residual { scale, element, .. } => out.push(format!("20% on kill for a {:?} field lasting {} s", element, at(scale))),
                ArcEffect::Unmodeled { .. } => out.push("not modeled".to_string()),
                ArcEffect::OutOfScope { .. } => {
                    out.push("outside this simulator".to_string())
                }
                ArcEffect::Inert(_) | ArcEffect::Elsewhere(_) => {}
            }
        out.into_iter().next()
    }
}
