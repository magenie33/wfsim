// SPDX-License-Identifier: AGPL-3.0-or-later
//! WHICH TRIGGER A FIGHT SWITCHES OFF. The subject is `docs/BUFFS.md`
//! §"…AND A FIGHT CAN SWITCH OFF A TRIGGER" — the events still happen and
//! still score, the buff does not.
//!
//! THE VOCABULARY IS THE DATA'S OWN. A buff already declares what fires it, so
//! a switch per trigger needs no classification and cannot conflate two things
//! the data tells apart — a weak-point KILL is not a kill, and the coarse
//! vocabulary this replaced collapsed exactly those.

pub use crate::model::BuffLifetime;

/// EVERY TRIGGER, IN THE ORDER THE PAGE DRAWS THEM, with the group each sits
/// under. The order is the wire's and the panel's, so it lives in one place.
///
/// A GROUP IS PRESENTATION AND THE SWITCHES ARE THE TRUTH: a ruler says `kill`,
/// or names `headshot_kill` on its own, and the group header is a way to tick
/// several at once rather than a value anything stores.
pub const ALL: &[(&str, &str)] = &[
    ("kill", "kill"),
    ("headshot_kill", "kill"),
    ("melee_kill", "kill"),
    ("airborne_kill", "kill"),
    ("cold_kill", "kill"),
    ("hit", "hit"),
    ("crit", "hit"),
    ("final_neutral_hit", "hit"),
    ("plain_hit", "hit"),
    ("headshot", "hit"),
    ("weakpoint_hit", "hit"),
    ("consecutive_headshot", "hit"),
    ("punch_through", "hit"),
    ("pierce_three_targets", "hit"),
    ("reel_target", "hit"),
    ("five_head_pellets", "hit"),
    ("status_applied", "status"),
    ("hit_enemy_with_status", "status"),
    ("puncture_status", "status"),
    ("heat_status", "status"),
    ("electricity_status", "status"),
    ("toxin_status", "status"),
    ("cold_status", "status"),
    ("equip", "equip"),
    ("swap_consume_combo", "equip"),
    ("reload_complete", "reload"),
    ("reload_from_empty", "reload"),
    ("firing", "firing"),
    ("full_burst", "firing"),
    ("ability_cast", "cast"),
    ("roll", "movement"),
    ("bullet_jump_land", "movement"),
];

/// The buffs whose trigger is baked into their IDENTITY: a named field on
/// `FightParams`, or a card id `data::evolutions::stacking_card_id` derives FROM
/// a trigger the card itself does not carry.
///
/// CONDITION OVERLOAD IS NOT HERE, because its id is not one mechanic: it is
/// unconditional on a melee mod and earned on a KILL on a Galvanized one, so a
/// single hand-written answer is wrong for one of them whichever it names.
/// `StackSpec::earned_on` carries what that mod declared, and the page reads
/// the same field.
///
/// `Some(None)` is a buff nothing can deny — permanent stacks, no in-sim
/// trigger. `None` is an id this table has never heard of, which is a failing
/// test (`every_buff_card_says_what_triggers_it`) and never a silent pass.
pub fn of_builtin(id: &str) -> Option<Option<&'static str>> {
    Some(Some(match id {
        // Dual Toxocyst's passive: 3 s off a weak-point hit.
        "frenzy" => "headshot",
        // An evolution's CO-shaped multishot counts the statuses ON THE TARGET.
        "on_status_multishot" => "hit_enemy_with_status",
        "on_kill_multishot" | "on_kill_cd" | "on_kill_damage" | "on_kill_punch_through" | "on_kill_fire_rate"
        | "on_kill_ammo_efficiency" | "tendrils" | "critical_mutation"
        | "kill_streak" | "kill_streak_summon" => "kill",
        "on_headshot_kill_cc" => "headshot_kill",
        "heavy_status_duration" => "melee_kill",
        // An Eximus weak point is a weak point.
        "on_headshot_cc" | "on_eximus_weakpoint_bd" | "on_headshot_fire_rate"
        | "on_headshot_damage" | "on_headshot_reload_speed" | "on_burst_headshot_damage"
        | "on_headshot_accuracy" | "on_headshot_recoil" | "on_headshot_ammo_efficiency"
        | "on_headshot_infinite_ammo"
        // Leaded Gas, whose one window carries an element and a status bonus.
        | "on_weakpoint_element" => "headshot",
        "evo_headshot_streak" | "on_weakpoint_streak_damage"
        | "on_weakpoint_streak_headshot_damage" => "consecutive_headshot",
        // A landing hit, whatever it lands on: the shot combo counter,
        // Hata-Satya's pile, Secondary Enervate's.
        "sniper_combo" | "crit_per_hit" | "arcane:secondary_enervate" | "on_hit_damage"
        | "on_hit_accuracy" | "on_hit_recoil" => "hit",
        // Valkyr's Rage: melee hits and kills.
        "valkyr_rage" => "hit",
        "on_plain_hit_damage" => "plain_hit",
        "on_crit_status_damage" => "crit",
        "on_pierce_three_ammo_efficiency" => "pierce_three_targets",
        "on_punch_through_crit_chance" | "on_punch_through_fire_rate"
        | "on_punch_through_damage" => "punch_through",
        "on_reload_fr" | "on_reload_bd" | "on_reload_damage" | "on_reload_fire_rate"
        | "per_shell_fire_rate" => "reload_complete",
        "evo_reload_damage" | "on_empty_reload_damage"
        | "on_empty_reload_crit_damage" => "reload_from_empty",
        "on_firing_fire_rate" | "on_firing_damage" | "on_firing_multishot" => "firing",
        "full_burst_damage" => "full_burst",
        "on_puncture_status_chance" => "puncture_status",
        "on_equip_fire_rate" => "equip",
        "on_final_neutral_hit_fire_rate" => "final_neutral_hit",
        "on_airborne_kill_damage" => "airborne_kill",
        "on_cold_kill_initial_combo" => "cold_kill",
        "on_status_range" | "on_status_fire_rate" | "on_status_damage" => "status_applied",
        // MELEE INFLUENCE OPENS ON AN ELECTRICITY STATUS, and it is the
        // narrowest trigger on this list: the roll is only taken while the
        // window is SHUT, which is the card's "cannot refresh while active".
        "arcane:melee_influence" => "status_applied",
        "evo_multishot" => "ability_cast",
        // A MELEE INCARNON IS ARMED BY A HEAVY ATTACK, and that is the MODE's
        // business rather than the fight's: whether the loop contains one is a
        // build axis already, so there is no scenario switch that could take it
        // away. A ruler cannot say "no heavy attacks happen" the way it can say
        // "nothing dies".
        "melee_incarnon" | "melee_combo" => return Some(None),
        _ if id.starts_with("bespoke_headshot_kill_") => "headshot_kill",
        _ if id.starts_with("bespoke_headshot_") => "headshot",
        _ if id.starts_with("bespoke_kill_") => "kill",
        _ if id.starts_with("bespoke_firing_") => "firing",
        _ if id.starts_with("bespoke_hit_") => "hit",
        _ if id.starts_with("bespoke_crit_") => "crit",
        _ if id.starts_with("bespoke_status_applied_") => "status_applied",
        _ if id.starts_with("bespoke_gas_status_") => "hit_enemy_with_status",
        _ if id.starts_with("bespoke_reload_complete_") => "reload_complete",
        _ if id.starts_with("bespoke_reload_from_empty_") => "reload_from_empty",
        _ => return None,
    }))
}

/// Intrinsic retention class for every named builtin buff id in [`of_builtin`].
///
/// Self-declaring [`crate::model::StackingBuff`] and [`crate::model::StackSpec`]
/// entries derive their own [`BuffLifetime`] from their spec fields; this table
/// classifies the fixed built-in ids (`frenzy`, `tendrils`, `critical_mutation`,
/// `crit_per_hit`, `arcane:secondary_enervate`, etc.).
#[wfsim_gas_macro::metered]
pub fn lifetime_of_builtin(id: &str) -> Option<BuffLifetime> {
    of_builtin(id)?;
    Some(match id {
        "critical_mutation"
        | "evo_multishot"
        | "evo_reload_damage"
        | "on_empty_reload_damage"
        | "on_empty_reload_crit_damage"
        | "on_weakpoint_streak_headshot_damage" => BuffLifetime::Persistent,
        "tendrils"
        | "crit_per_hit"
        | "arcane:secondary_enervate"
        | "per_shell_fire_rate"
        | "on_firing_multishot"
        | "full_burst_damage"
        | "on_burst_headshot_damage" => BuffLifetime::Magazine,
        _ => BuffLifetime::Timed,
    })
}

/// Canonical switch name in [`ALL`] for a [`crate::model::BuffTrigger`].
#[wfsim_gas_macro::metered]
pub fn switch_of_trigger(t: crate::model::BuffTrigger) -> &'static str {
    match t {
        crate::model::BuffTrigger::DirectHit => "hit",
        crate::model::BuffTrigger::BurstHeadshot | crate::model::BuffTrigger::PrimaryWeakpoint => "headshot",
        other => other.id(),
    }
}

/// True when `token` is a bare trigger (`"kill"`), a lifetime-scoped rule
/// (`"kill:timed"`), an atomic effect denial (`"ef:mod:sentient_surge#0"`),
/// or an atomic allow exception (`"!ef:mod:bladed_rounds#0"`).
pub fn valid_switch(token: &str) -> bool {
    let raw = token.strip_prefix('!').unwrap_or(token);
    if let Some(rest) = raw.strip_prefix("ef:") {
        let Some((kind, tail)) = rest.split_once(':') else { return false };
        if !matches!(kind, "mod" | "arc" | "evo" | "wfarc" | "pas") {
            return false;
        }
        let Some((id, idx)) = tail.split_once('#') else { return false };
        return !id.is_empty()
            && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
            && !idx.is_empty()
            && idx.bytes().all(|b| b.is_ascii_digit());
    }
    if token.starts_with('!') {
        return false;
    }
    match token.split_once(':') {
        None => ALL.iter().any(|(id, _)| *id == token),
        Some((trig, life)) => {
            ALL.iter().any(|(id, _)| *id == trig) && BuffLifetime::from_id(life).is_some()
        }
    }
}

/// True when `denied` disables `(trigger, lifetime)`.
///
/// Bare `"kill"` denies every lifetime class under `"kill"`; `"kill:timed"`
/// denies only [`BuffLifetime::Timed`].
#[wfsim_gas_macro::metered]
pub fn is_denied(denied: &[String], trigger: Option<&str>, lifetime: BuffLifetime) -> bool {
    let Some(t) = trigger else { return false };
    let life = lifetime.id();
    denied.iter().any(|d| {
        d == t
            || d.strip_prefix(t)
                .and_then(|rest| rest.strip_prefix(':'))
                .is_some_and(|l| l == life)
    })
}

/// True when `denied` disables a specific atomic effect `effect_id`
/// (`"ef:mod:sentient_surge#0"`), honoring `"!ef:..."` allow exceptions over
/// broad `"kill"` or `"kill:timed"` rules.
#[wfsim_gas_macro::metered]
pub fn is_effect_denied(
    denied: &[String],
    effect_id: &str,
    trigger: Option<&str>,
    lifetime: BuffLifetime,
) -> bool {
    for d in denied {
        if let Some(allowed) = d.strip_prefix('!') {
            if allowed == effect_id {
                return false;
            }
        }
    }
    if denied.iter().any(|d| d == effect_id) {
        return true;
    }
    is_denied(denied, trigger, lifetime)
}

/// Trigger, retention class, finite duration, and optional buff-card id of one
/// atomic effect clause.
#[derive(Debug, Clone, PartialEq)]
pub struct TriggerClause {
    pub trigger: &'static str,
    pub lifetime: BuffLifetime,
    pub duration_seconds: Option<f64>,
    pub card_id: Option<String>,
}

/// Exhaustive classification of a [`crate::model::ModEffect`] clause: `Some`
/// when triggered by an event in [`ALL`], `None` for unconditional stats.
pub fn mod_effect_clause(e: &crate::model::ModEffect) -> Option<TriggerClause> {
    use crate::model::{ModEffect::*, NO_TIMEOUT};
    let c = |trigger: &'static str, lifetime: BuffLifetime, dur: Option<f64>, card: Option<&str>| {
        Some(TriggerClause {
            trigger,
            lifetime,
            duration_seconds: dur,
            card_id: card.map(str::to_string),
        })
    };
    match e {
        WhileTenno(_, inner) => mod_effect_clause(inner),
        GrantsStackingBuff(b) => c(
            switch_of_trigger(b.trigger),
            b.lifetime(),
            (b.duration < NO_TIMEOUT).then_some(b.duration),
            Some(b.id),
        ),
        OnKillMultishot { duration, .. } => c("kill", BuffLifetime::Timed, Some(*duration), Some("on_kill_multishot")),
        ConditionOverload { earned_on: Some(t), duration, .. } => {
            c(t, BuffLifetime::Timed, Some(*duration), Some("condition_overload"))
        }
        ConditionOverload { earned_on: None, .. } => None,
        OnHeadshotCritChance { duration, .. } => c("headshot", BuffLifetime::Timed, Some(*duration), Some("on_headshot_cc")),
        OnWeakpointElementAndStatus { duration, .. } => c("headshot", BuffLifetime::Timed, Some(*duration), Some("on_weakpoint_element")),
        OnHeadshotKillCritChance { duration, .. } => c("headshot_kill", BuffLifetime::Timed, Some(*duration), Some("on_headshot_kill_cc")),
        OnKillCritDamage { duration, .. } => c("kill", BuffLifetime::Timed, Some(*duration), Some("on_kill_cd")),
        OnEximusWeakpointDamage { duration, .. } => c("headshot", BuffLifetime::Timed, Some(*duration), Some("on_eximus_weakpoint_bd")),
        OnReloadFireRate { duration, .. } => c("reload_complete", BuffLifetime::Timed, Some(*duration), Some("on_reload_fr")),
        OnReloadDamage { duration, .. } => c("reload_complete", BuffLifetime::Timed, Some(*duration), Some("on_reload_bd")),
        OnEquipHandling { duration, .. } => c("equip", BuffLifetime::Timed, Some(*duration), None),
        PerTendril { .. } => c("kill", BuffLifetime::Magazine, None, Some("tendrils")),
        MagazineRefillOnKill(_) => c("kill", BuffLifetime::Instant, None, None),
        CritPerKill(..) => c("kill", BuffLifetime::Persistent, None, Some("critical_mutation")),
        CritChancePerHit(_) => c("hit", BuffLifetime::Magazine, None, Some("crit_per_hit")),
        ConsecutiveHitDamage { duration, .. } => c("hit", BuffLifetime::Timed, Some(*duration), None),
        ConsecutiveThrowDamage { .. } => c("hit", BuffLifetime::Magazine, None, None),
        StripOnKillInRange(..) => c("kill", BuffLifetime::Instant, None, None),
        AcidShells(_) => c("kill", BuffLifetime::Instant, None, None),
        HealEveryStatusHits(..) => c("status_applied", BuffLifetime::Instant, None, None),
        KnockdownOnContact | SlamPullRadius(_) | PetrifyHits(..) => c("hit", BuffLifetime::Instant, None, None),
        DischargeRandomStatus => c("hit", BuffLifetime::Instant, None, None),
        ReloadCriticalPerStep(_) => c("reload_complete", BuffLifetime::Magazine, None, None),
        BurstHeadCritical(_) => c("headshot", BuffLifetime::Magazine, None, None),
        WeakpointKillEnergy(_) => c("headshot_kill", BuffLifetime::Instant, None, None),
        AirborneKillTrap(_) => c("kill", BuffLifetime::Instant, None, None),
        WeakpointElementWindow(_) => c("headshot_kill", BuffLifetime::Timed, Some(15.0), None),
        NextCastStrengthOnHit(..) => c("hit", BuffLifetime::Instant, None, None),
        DisarmOnHit(_) => c("hit", BuffLifetime::Instant, None, None),
        EnergyOrbPerCold(_) => c("kill", BuffLifetime::Instant, None, None),
        ConcealOnThreeHits(secs) => c("hit", BuffLifetime::Timed, Some(*secs), None),
        CondBuff { trigger, duration, .. } => c(
            trigger,
            if *duration > 0.0 { BuffLifetime::Timed } else { BuffLifetime::Magazine },
            (*duration > 0.0).then_some(*duration),
            None,
        ),
        Indirect(
            crate::model::IndirectStat::StripOnKill
            | crate::model::IndirectStat::OrbDrop,
            _,
        ) => c("kill", BuffLifetime::Instant, None, None),
        Indirect(crate::model::IndirectStat::StatusSpread, _) => {
            c("status_applied", BuffLifetime::Instant, None, None)
        }
        TargetPreference(_)
        | OverguardDamage(_)
        | AdditionalForcedProcs(..)
        | LastRoundDamage(_)
        | CritLossPerLonelyThrow(_)
        | TennoScaled { .. }
        | FirstRoundDamage(_)
        | BounceCount(_)
        | ExplodeOnBounce(_)
        | BounceBlastRadius(_)
        | DischargeBank { .. }
        | AddedSpread { .. }
        | AimedShotDamage(_)
        | DischargeDamage(_)
        | BaseDamage(_)
        | BaseDamageIfNoEnemyWithin { .. }
        | BaseDamageBeyondTargetRange { .. }
        | Multishot(_)
        | CritChance(_)
        | CritDamage(_)
        | StatusChance(_)
        | PostModStatusChance(_)
        | FireRate(_)
        | AbilityStat(..)
        | ChargeRate(_)
        | ReloadSpeed(_)
        | SlashOnCrit(_)
        | StatusDamage(_)
        | AmmoEfficiency(_)
        | Element(..)
        | PostCoalesceElement(..)
        | NonCritDamage(_)
        | DamageConversion { .. }
        | CombinedElement(..)
        | AdaptiveElement(_)
        | Physical(..)
        | Indirect(..)
        | FactionDamage(..)
        | MagazineCapacity(_)
        | FlatBaseMagazine(_)
        | BlastRadius(_)
        | StatusDuration(_)
        | WeakpointDamage(_)
        | HeadshotDamage(_)
        | WeakpointCritChance(_)
        | CritChancePerCombo(_)
        | StatusChancePerCombo(_)
        | MeleeComboDuration(_)
        | InitialCombo(_)
        | HeavyAttackEfficiency(_)
        | MeleeComboDurationMultiplier(_)
        | MeleeRange(_)
        | AdditionalTargets(_)
        | SlamDamage(_)
        | HeavyAttackDamage(_)
        | Tennokai { .. }
        | CritChanceHeavyDoubled(_)
        | CritChanceOnSlide(_)
        | HeavyWindUpSpeed(_)
        | ComboCountChance(_)
        | ComboGainChance(_)
        | ComboCountChanceOnLifted(_)
        | BaseArmorStripOnImpact(_)
        | StatusVulnerabilityOnHeatedHit(_)
        | HeavyRandomStatusAtCombo(_)
        | ComboChanceOnBleed(_)
        | EquippedSecondaryFireRate(_)
        | EquippedShotgunReload(_)
        | BlockedDamageStorage(_)
        | BlockingAllyTransfer(_)
        | AllyTransferRadius(_)
        | GoreChance(_)
        | HeavyTeleportRange(_)
        | StrainInfectionCdPerCyst(_)
        | GroundFinisherDamage(_)
        | HeavyShockFraction(_)
        | StatusChanceOnLifted(_)
        | WeaponLifeSteal(_)
        | SyndicateRadial { .. }
        | GrantsLingering(_)
        | LingeringAreaFraction(_)
        | ComboDuration(_)
        | IndependentStatusProc(..)
        | ProcConversion { .. }
        | SpontaneousSingularityDamage(_)
        | SpontaneousSingularityVortexChance(_)
        | BurstingMass { .. }
        | VolatileVariantInstantBarb
        | FlatBlastRadius(_)
        | RadialStatusChanceBonus(_)
        | StickyGrenade(_)
        | ProjectileBounces(_)
        | FluxStatus(..)
        | AmmoOnlyOnHit
        | ShootHealthOrb(_)
        | PunctureMaxStacks(_)
        | MercyWeakpointDamage(_)
        | WeakpointVoidProcSeconds(_)
        | DestroyShieldProjector(_)
        | MagazineBurst(..)
        | DischargeRecharge(_)
        | BuckshotExchange(..)
        | GrenadePayload(_)
        | GrantedFieldHeatSeconds(_)
        | ImpactExplosion { .. } => None,
    }
}

/// Exhaustive classification of an [`crate::model::ArcEffect`] clause.
pub fn arc_effect_clause(
    arcane_id: &str,
    max_rank: u32,
    e: &crate::model::ArcEffect,
) -> Option<TriggerClause> {
    use crate::model::{ArcEffect::*, ArcTrigger, NO_TIMEOUT};
    let card = || Some(format!("arcane:{arcane_id}"));
    match e {
        Buff { trigger, duration, .. } => {
            let trig = trigger.id()?;
            let combo_swap = *trigger == ArcTrigger::ComboSwap;
            let timed = combo_swap || *duration < NO_TIMEOUT;
            Some(TriggerClause {
                trigger: trig,
                lifetime: if timed { BuffLifetime::Timed } else { BuffLifetime::Persistent },
                duration_seconds: if combo_swap {
                    Some(30.0)
                } else {
                    timed.then_some(*duration)
                },
                card_id: card(),
            })
        }
        // Pull duration controls target movement. The trigger retains no buff.
        MeleeVortex { .. } | SlamPull { .. } => Some(TriggerClause {
            trigger: if matches!(e, MeleeVortex { .. }) { "melee_kill" } else { "hit" },
            lifetime: BuffLifetime::Instant,
            duration_seconds: None,
            card_id: None,
        }),
        Elsewhere(tag) if tag == "on_hit" => Some(TriggerClause {
            trigger: "hit",
            lifetime: BuffLifetime::Magazine,
            duration_seconds: None,
            card_id: card(),
        }),
        StatusSpread { seconds1, .. } => Some(TriggerClause {
            trigger: "status_applied",
            lifetime: BuffLifetime::Timed,
            duration_seconds: Some(*seconds1),
            card_id: card(),
        }),
        WeakpointCritChance(_) => Some(TriggerClause {
            trigger: "roll",
            lifetime: BuffLifetime::Timed,
            duration_seconds: Some(4.0),
            card_id: None,
        }),
        FinalDamageCap(_) => Some(TriggerClause {
            trigger: "ability_cast",
            lifetime: BuffLifetime::Magazine,
            duration_seconds: None,
            card_id: None,
        }),
        WeakpointNextShotDamage(_) => Some(TriggerClause {
            trigger: "weakpoint_hit",
            lifetime: BuffLifetime::Magazine,
            duration_seconds: None,
            card_id: None,
        }),
        CondReloadSpeed(_) => Some(TriggerClause {
            trigger: "ability_cast",
            lifetime: BuffLifetime::Timed,
            duration_seconds: Some(5.0),
            card_id: None,
        }),
        AddedElement { .. } => Some(TriggerClause {
            trigger: "ability_cast",
            lifetime: BuffLifetime::Timed,
            duration_seconds: Some(25.0),
            card_id: None,
        }),
        FlatDamageOnStatus(_) => Some(TriggerClause {
            trigger: "status_applied",
            lifetime: BuffLifetime::Instant,
            duration_seconds: None,
            card_id: None,
        }),
        EncumberChance { .. } => Some(TriggerClause {
            trigger: "status_applied",
            lifetime: BuffLifetime::Instant,
            duration_seconds: None,
            card_id: None,
        }),
        ColdBurst { .. } => Some(TriggerClause {
            trigger: "puncture_status",
            lifetime: BuffLifetime::Instant,
            duration_seconds: None,
            card_id: None,
        }),
        Darkshot { duration, .. } => Some(TriggerClause {
            trigger: "hit",
            lifetime: BuffLifetime::Timed,
            duration_seconds: Some(*duration),
            card_id: None,
        }),
        ShotgunChipflip { duration, .. } => Some(TriggerClause {
            trigger: "hit",
            lifetime: BuffLifetime::Timed,
            duration_seconds: Some(*duration),
            card_id: None,
        }),
        PlatedRound { duration, .. } => Some(TriggerClause {
            trigger: "reload_complete",
            lifetime: BuffLifetime::Timed,
            duration_seconds: Some(duration.at(max_rank, max_rank)),
            card_id: None,
        }),
        DuplicateOnBaseCrit(_) => Some(TriggerClause {
            trigger: "crit",
            lifetime: BuffLifetime::Instant,
            duration_seconds: None,
            card_id: None,
        }),
        HeavyCritPerInput { .. } => Some(TriggerClause {
            trigger: "hit",
            lifetime: BuffLifetime::Magazine,
            duration_seconds: None,
            card_id: None,
        }),
        AoeEcho { .. }
        | MeleeScourge { .. }
        | DuplicateStatusOnDisplacement(_) => Some(TriggerClause {
            trigger: "hit",
            lifetime: BuffLifetime::Instant,
            duration_seconds: None,
            card_id: None,
        }),
        ExodiaBrave(_) => Some(TriggerClause {
            trigger: "melee_kill", lifetime: BuffLifetime::Timed, duration_seconds: Some(4.), card_id: None,
        }),
        PaxSeeker(_) | Residual { .. } => Some(TriggerClause {
            trigger: if matches!(e, PaxSeeker(_)) { "headshot_kill" } else { "kill" },
            lifetime: BuffLifetime::Instant, duration_seconds: None, card_id: None,
        }),
        ExodiaForce(_) | Debilitate(_) => Some(TriggerClause {
            trigger: "status_applied",
            lifetime: BuffLifetime::Instant,
            duration_seconds: None,
            card_id: None,
        }),
        ExodiaContagion(_) | ExodiaEpidemic(_)
        | ComboCountChance(_)
        | ComboCountChanceOnLifted(_)
        | TennoScaled { .. }
        | CondCritChance(_)
        | HeadshotMultiplier { .. }
        | ReloadSpeed { .. }
        | Recoil { .. }
        | Accuracy { .. }
        | PerColdDamage { .. }
        | OverguardDamage(_)
        | DamageVsFrozen(_)
        | CritDamagePerPunctureChance(_)
        | ShieldStepDamage { .. }
        | AmmoEfficiency { .. }
        | CompressionDamage(_)
        | CompressionAmmoEfficiency(_)
        | PerAllyCritChance(_)
        | RechargeableMagazine { .. }
        | Dauntless { .. }
        | Unmodeled { .. }
        | Inert(_)
        | Elsewhere(_) => None,
    }
}

/// Exhaustive classification of an [`crate::model::EvoEffect`] clause.
pub fn evo_effect_clause(e: &crate::model::EvoEffect) -> Option<TriggerClause> {
    use crate::model::{EvoEffect::*, NO_TIMEOUT};
    let c = |trigger: &'static str, lifetime: BuffLifetime, dur: Option<f64>, card: Option<&str>| {
        Some(TriggerClause {
            trigger,
            lifetime,
            duration_seconds: dur,
            card_id: card.map(str::to_string),
        })
    };
    match e {
        StackingGrant { trigger, grant, duration, cleared_by, card, .. } => {
            let cid = card.unwrap_or_else(|| crate::data::evolutions::stacking_card_id(*trigger, *grant));
            c(
                switch_of_trigger(*trigger),
                BuffLifetime::from_clock_and_clear(*duration, *cleared_by),
                (*duration < NO_TIMEOUT).then_some(*duration),
                Some(cid),
            )
        }
        SlashKillShields(..) | ReserveOnKill(..) => c("kill", BuffLifetime::Instant, None, None),
        ToxinKillRegen(_, _, duration) => c("kill", BuffLifetime::Timed, Some(*duration), None),
        EnergyDamage(spec) => c("ability_cast", BuffLifetime::Timed, Some(spec.duration), None),
        StackingDamageOnPlainHit { duration, .. } => c("plain_hit", BuffLifetime::Timed, Some(*duration), Some("on_plain_hit_damage")),
        StackingReloadSpeedOnHeadshot { duration, .. } => c("headshot", BuffLifetime::Timed, Some(*duration), Some("on_headshot_reload_speed")),
        StackingMultishotOnFiring { .. } => c("firing", BuffLifetime::Magazine, None, Some("on_firing_multishot")),
        StackingMultishotOnStatus { duration, .. } => c("hit_enemy_with_status", BuffLifetime::Timed, Some(*duration), Some("on_status_multishot")),
        StackingFireRatePerShellReloaded { .. } => c("reload_complete", BuffLifetime::Magazine, None, Some("per_shell_fire_rate")),
        StackingFireRateOnHeadshot { duration, .. } => c("headshot", BuffLifetime::Timed, Some(*duration), Some("on_headshot_fire_rate")),
        BaseDamagePerFullBurst { .. } => c("full_burst", BuffLifetime::Magazine, None, Some("full_burst_damage")),
        HeadshotDamageOnStreak { duration, .. } => c("consecutive_headshot", BuffLifetime::Timed, Some(*duration), Some("evo_headshot_streak")),
        ReloadSpeedOnEmptyReload { .. } => c("reload_from_empty", BuffLifetime::Instant, None, None),
        FieldDurationOnEmptyReload(_) => c("reload_from_empty", BuffLifetime::Magazine, None, None),
        MagGrowthOnEmptyReload { .. } => c("reload_from_empty", BuffLifetime::Persistent, None, None),
        InstantReloadOnKill { .. } => c("kill", BuffLifetime::Instant, None, None),
        InstantReloadOnHeadshot { needs_kill, .. } => c(
            if *needs_kill { "headshot_kill" } else { "headshot" },
            BuffLifetime::Instant,
            None,
            None,
        ),
        FinisherKnockdownRadius(_) => c("hit", BuffLifetime::Instant, None, None),
        RoundRestoreOnStatusHit { .. } => c("hit_enemy_with_status", BuffLifetime::Instant, None, None),
        ComboCountOnStatusHit { .. } => c("hit_enemy_with_status", BuffLifetime::Instant, None, None),
        PowerShotCritPerHit { .. } => c("hit", BuffLifetime::Magazine, None, None),
        HeavyKillPuncture(..) => c("melee_kill", BuffLifetime::Persistent, None, None),
        HeavyKillWindup(_, secs) | SlideKillEfficiency(_, secs) => {
            c("melee_kill", BuffLifetime::Timed, Some(*secs), None)
        }
        FinisherKillRegen { seconds, .. } => {
            c("melee_kill", BuffLifetime::Timed, Some(*seconds), None)
        }
        SpectralDaggers(g) => c("kill", BuffLifetime::Timed, Some(g.orbit_seconds), None),
        DamageField(field) => c(
            if field.heavy_slam { "hit" } else { "kill" },
            BuffLifetime::Timed,
            Some(field.seconds),
            None,
        ),
        ReloadChamber { .. } => c("reload_complete", BuffLifetime::Magazine, None, None),
        ReserveOnPierce { .. } => c("punch_through", BuffLifetime::Instant, None, None),
        SlideSlash(_, secs)
        | ImpaleEfficiency(_, secs, _)
        | FinisherEfficiency(_, secs)
        | FinisherComboChance(_, secs) => c("hit", BuffLifetime::Timed, Some(*secs), None),
        HeavySlamSlow(..)
        | AimGlideProjectile(_)
        | AerialReach(_)
        | SpectralRapiers(..)
        | ShardWeakspot(..)
        | ShardBlast(..)
        | ShardGrowth(..)
        | ComboOnShard(_)
        | ShardEcho(..)
        | IncarnonMobility { .. }
        | FinisherRadius(_)
        | NeutralStunChance(_)
        | CrowdEfficiency(..)
        | PickupCombo(..)
        | ShieldBreakDamage(..)
        | BreakCrit(..)
        | BreakBlockCombo(..)
        | FinisherStun(..)
        | FinisherResilience(..)
        | FinisherStunRadius(_)
        | HeldChargeBlast
        | ImpaleVulnerability(_)
        | ImpalePuncture(_)
        | Impale(..)
        | NearbyAttackSpeed { .. }
        | SlideCombo(_)
        | FinisherCombo(_)
        | UndamagedCombo(_)
        | FinalSpeed(_)
        | SetHeavyEfficiency(_)
        | SlideCritDamage(_)
        | SlideRange(_)
        | GroundFinisherDamage(_)
        | TransformedCritDamage(_)
        | HeavySlamEfficiency(_)
        | ImpactToPuncture(_)
        | FlatBaseDamage(_)
        | BaseDamageBonus(_)
        | InitialCombo(_)
        | MeleeComboDuration(_)
        | ComboCountChance(_)
        | HeavyAttackEfficiency(_)
        | ComboCountOnSlamHit(_)
        | SpectralDaggerFlatBaseDamage(_)
        | MagazineCapacityBonus(_)
        | StatusDurationBonus(_)
        | MeleeRange(_)
        | IncarnonWindow { .. }
        | FollowThroughBonus(_)
        | SlamRadiusBonus(_)
        | HeavyWindUpSpeed(_)
        | ProcConversion { .. }
        | FlatBaseCritChance(_)
        | FlatBaseMultishot(_)
        | FlatBaseStatusChance(_)
        | FlatBaseStatusChanceByForm { .. }
        | FlatBaseCritMultiplier(_)
        | Indirect(..)
        | AmmoMaxSet(_)
        | FlatBaseAmmoMax(_)
        | FlatBaseMagazine(_)
        | MultishotBeyondRange { .. }
        | MultishotOnLastRound { .. }
        | ArmorStripPerPunctureStatus(_)
        | MultishotConsumesAmmo(_)
        | FrenzyInjectedElement { .. }
        | ConditionOverload { .. }
        | FireRateBonus { .. }
        | BaseDamageBelowHalfHealth { .. }
        | CritChanceByBodyPart { .. }
        | DerivedStat { .. }
        | GatedByTenno { .. }
        | CritOnUndamaged { .. }
        | ReloadSpeedBonus(_)
        | ReloadTimeBonus(_)
        | CritDamageBelowStatusCount { .. }
        | CritMultiplierBelowCritChance { .. }
        | PostModCritChance(_)
        | PostModStatusChance(_)
        | HeadshotDamage(_)
        | ChanceDamageOnNoncrit { .. }
        | IncarnonChargeRate(_)
        | UnlocksForm(_)
        | Inert(_)
        | Unmodelled { .. }
        | Qualifier(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ArcTrigger, BuffTrigger};

    #[test]
    fn crowd_control_fires_once_without_a_retained_buff() {
        use crate::model::{ArcEffect, EvoEffect, ModEffect, Scale};
        let scale = || Scale { rank0: None, rank_max: 1.0, ranks: None };
        let vortex = ArcEffect::MeleeVortex { chance: scale(), radius_m: 5.0, duration_seconds: 1.0 };
        let slam = ArcEffect::SlamPull { chance: 1.0, radius: scale(), duration_seconds: 1.0 };
        for (clause, trigger) in [
            (mod_effect_clause(&ModEffect::KnockdownOnContact), "hit"),
            (mod_effect_clause(&ModEffect::SlamPullRadius(5.0)), "hit"),
            (arc_effect_clause("vortex", 5, &vortex), "melee_kill"),
            (arc_effect_clause("slam", 5, &slam), "hit"),
            (evo_effect_clause(&EvoEffect::FinisherKnockdownRadius(5.0)), "hit"),
        ] {
            let clause = clause.unwrap();
            assert_eq!(clause.trigger, trigger);
            assert_eq!(clause.lifetime, BuffLifetime::Instant);
            assert_eq!(clause.duration_seconds, None);
        }
    }

    /// EVERY TRIGGER THE ENUMS SPELL HAS A SWITCH, AND EVERY SWITCH IS SPELLED.
    /// A trigger with no entry in [`ALL`] is a buff no scenario can reach; an
    /// entry nothing produces is a control that moves no number.
    #[test]
    fn the_switch_list_and_the_triggers_agree() {
        let mut spelled: Vec<&str> = Vec::new();
        for t in [
            BuffTrigger::AirborneKill, BuffTrigger::ColdKill, BuffTrigger::FinalNeutralHit, BuffTrigger::PunctureStatus,
            BuffTrigger::Kill, BuffTrigger::Hit, BuffTrigger::Crit, BuffTrigger::PlainHit,
            BuffTrigger::Headshot, BuffTrigger::HeadshotKill, BuffTrigger::ConsecutiveHeadshot,
            BuffTrigger::ReelTarget, BuffTrigger::FiveHeadPellets, BuffTrigger::PunchThrough, BuffTrigger::PierceThreeTargets, BuffTrigger::StatusApplied,
            BuffTrigger::HitEnemyWithStatus(crate::rules::damage::DamageType::Heat),
            BuffTrigger::Equip,
            BuffTrigger::ReloadComplete, BuffTrigger::ReloadFromEmpty,
            BuffTrigger::FullBurst, BuffTrigger::Firing, BuffTrigger::AbilityCast,
        ] {
            spelled.push(t.id());
        }
        for t in [
            ArcTrigger::Kill, ArcTrigger::HeadshotKill, ArcTrigger::MeleeKill,
            ArcTrigger::WeakpointHit, ArcTrigger::HeatStatus,
            ArcTrigger::ElectricityStatus, ArcTrigger::ToxinStatus, ArcTrigger::ColdStatus,
            ArcTrigger::ComboSwap,
        ] {
            spelled.push(t.id().expect("only Passive has none"));
        }
        // Conditional mod/arcane triggers carried via CondBuff / AssumedMax arms.
        spelled.extend(["roll", "bullet_jump_land"]);
        assert_eq!(ArcTrigger::Passive.id(), None);
        spelled.sort_unstable();
        spelled.dedup();
        let mut listed: Vec<&str> = ALL.iter().map(|(id, _)| *id).collect();
        listed.sort_unstable();
        assert_eq!(spelled, listed, "the switch list and the trigger enums disagree");
    }

    /// A GROUP IS A GROUP OF SOMETHING, and the groups are CONTIGUOUS — the
    /// page draws [`ALL`] in order and a group appearing twice would be two
    /// headers over one set.
    #[test]
    fn every_group_is_contiguous_and_holds_a_switch() {
        let mut groups: Vec<&str> = ALL.iter().map(|(_, g)| *g).collect();
        groups.dedup();
        assert_eq!(
            groups,
            ["kill", "hit", "status", "equip", "reload", "firing", "cast", "movement"]
        );
    }

    /// A BUILTIN NAMES A TRIGGER THE LIST KNOWS, so the card the page greys and
    /// the buff the run drops are the same claim.
    #[test]
    fn every_builtin_names_a_listed_trigger() {
        for id in ["frenzy", "on_status_multishot", "on_kill_multishot", "tendrils", "critical_mutation",
                   "kill_streak_summon", "on_headshot_kill_cc", "sniper_combo", "evo_reload_damage",
                   "full_burst_damage", "evo_multishot"] {
            let t = of_builtin(id).unwrap_or_else(|| panic!("{id} is not in the table"));
            let t = t.unwrap_or_else(|| panic!("{id} claims no trigger"));
            assert!(ALL.iter().any(|(x, _)| *x == t), "{id} names `{t}`, not a switch");
            assert!(lifetime_of_builtin(id).is_some(), "{id} names no lifetime");
        }
        assert_eq!(of_builtin("melee_combo"), Some(None));
        assert_eq!(lifetime_of_builtin("evo_multishot"), Some(BuffLifetime::Persistent));
        assert_eq!(lifetime_of_builtin("critical_mutation"), Some(BuffLifetime::Persistent));
        assert_eq!(lifetime_of_builtin("tendrils"), Some(BuffLifetime::Magazine));
        assert_eq!(lifetime_of_builtin("on_kill_multishot"), Some(BuffLifetime::Timed));
        assert_eq!(of_builtin("nothing_of_the_sort"), None);
    }

    #[test]
    fn scoped_switches_validate_and_match_only_their_lifetime() {
        assert!(valid_switch("kill"));
        assert!(valid_switch("kill:timed"));
        assert!(valid_switch("kill:magazine"));
        assert!(valid_switch("kill:persistent"));
        assert!(valid_switch("kill:instant"));
        assert!(!valid_switch("kill:unknown"));
        assert!(!valid_switch("unknown:timed"));

        let timed_only = vec!["kill:timed".to_string(), "headshot_kill:timed".to_string()];
        assert!(is_denied(&timed_only, Some("kill"), BuffLifetime::Timed));
        assert!(!is_denied(&timed_only, Some("kill"), BuffLifetime::Persistent));
        assert!(!is_denied(&timed_only, Some("kill"), BuffLifetime::Magazine));
        assert!(!is_denied(&timed_only, Some("kill"), BuffLifetime::Instant));

        let all_kills = vec!["kill".to_string()];
        for life in BuffLifetime::ALL {
            assert!(is_denied(&all_kills, Some("kill"), *life));
        }
    }

    #[test]
    fn atomic_effect_switches_validate_and_honor_allow_exceptions() {
        assert!(valid_switch("ef:mod:sentient_surge#0"));
        assert!(valid_switch("!ef:mod:sentient_surge#1"));
        assert!(valid_switch("ef:arc:primary_deadhead#0"));
        assert!(valid_switch("ef:evo:reavers_rapture#0"));
        assert!(valid_switch("ef:wfarc:arcane_fury#0"));
        assert!(valid_switch("ef:pas:sniper_combo#0"));
        assert!(!valid_switch("ef:unknown:foo#0"));
        assert!(!valid_switch("ef:mod:#0"));
        assert!(!valid_switch("ef:mod:foo#"));
        assert!(!valid_switch("ef:mod:foo#x"));

        let rules = vec![
            "kill:timed".to_string(),
            "ef:mod:sentient_surge#0".to_string(),
            "!ef:mod:galvanized_diffusion#1".to_string(),
        ];
        assert!(is_effect_denied(
            &rules,
            "ef:mod:sentient_surge#0",
            Some("kill"),
            BuffLifetime::Instant,
        ));
        assert!(!is_effect_denied(
            &rules,
            "ef:mod:sentient_surge#1",
            Some("kill"),
            BuffLifetime::Magazine,
        ));
        assert!(is_effect_denied(
            &rules,
            "ef:arc:secondary_merciless#0",
            Some("kill"),
            BuffLifetime::Timed,
        ));
        assert!(!is_effect_denied(
            &rules,
            "ef:mod:galvanized_diffusion#1",
            Some("kill"),
            BuffLifetime::Timed,
        ));
    }
}
