use super::*;

/// One configurable buff an evolution grants — everything the Sim's and
/// the Optimizer's buff cards need, with no caller-side knowledge of which
/// effect produced it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EvoBuffCard {
    /// The `apply_buff_config` key this card writes.
    pub id: &'static str,
    pub max_stacks: u32,
    /// PERMANENT stacks (no in-sim trigger, no decay): the count is a
    /// static choice for the run, so the card defaults locked.
    pub permanent: bool,
    pub opens_at: CardOpens,
    /// Mechanical retention class derived from the evolution's clock and reset rule.
    pub lifetime: crate::model::BuffLifetime,
    /// Finite duration in seconds when `lifetime == BuffLifetime::Timed`.
    pub duration_seconds: Option<f64>,
}

/// See [`EvoBuffCard::opens_at`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardOpens {
    /// Earned in the run.
    Zero,
    /// Nothing decays it, so a lull does not cost it.
    Full,
}

impl EvolutionDef {
    /// EVERY configurable buff this evolution grants.
    ///
    /// The match below is EXHAUSTIVE on purpose: adding an `EvoEffect`
    /// variant fails to compile until someone states whether it is a buff
    /// the user can configure. That is the whole point — a buff that
    /// exists in the engine but not on the cards is invisible, and the
    /// only way to keep the two in step is to make forgetting impossible.
    /// `permanent` is the ONE thing this has to get right: a permanent buff
    /// has no trigger and no decay, so it survives a lull and starts full,
    /// while every timed buff starts EARNED at zero (docs/BUFFS.md).
    pub fn buff_cards(&self) -> Vec<EvoBuffCard> {
        self.active_effects()
            .filter_map(|e| match e {
                // THE MELEE FIVE. Unconditional stat changes — no trigger, no
                // stacks, nothing to configure — so no card, the same answer
                // `FlatBaseDamage` and its siblings get one arm down.
                // A MELEE INCARNON IS A BUFF AND GETS A BUFF'S CARD. It is
                // entered by a heavy attack rather than by an animation, it is
                // on for a stated number of seconds, and it changes numbers on
                // swings the weapon already has — so it belongs where the
                // reader looks for a window, and the two knobs mean what they
                // mean everywhere else (docs/BUFFS.md): STACKS is "you walked
                // in with it up", NO TIMEOUT is the window never closing.
                //
                // ONLY THE TIER THAT STATES THE WINDOW draws it. A card that
                // only lowers the arming — the Praedos's Swift Transmute —
                // states no seconds and is not a second buff.
                EvoEffect::IncarnonWindow { seconds: Some(s), .. } => Some(EvoBuffCard {
                    id: "melee_incarnon",
                    max_stacks: 1,
                    // EARNED, like every other timed buff: the fight opens
                    // un-armed and buys the window with a heavy attack.
                    permanent: false,
                    opens_at: CardOpens::Zero,
                    lifetime: crate::model::BuffLifetime::Timed,
                    duration_seconds: Some(*s),
                }),
                EvoEffect::BaseDamageBonus(_)
                | EvoEffect::InitialCombo(_)
                | EvoEffect::MeleeComboDuration(_)
                | EvoEffect::ComboCountChance(_)
                | EvoEffect::Impale(..)
                | EvoEffect::ImpalePuncture(..)
                | EvoEffect::ImpaleVulnerability(..)
                | EvoEffect::HeldChargeBlast
                | EvoEffect::ReloadChamber { .. }
                | EvoEffect::ReserveOnPierce { .. }
                | EvoEffect::ImpaleEfficiency(..)
                | EvoEffect::SlideSlash(..)
                | EvoEffect::DamageField(..)
                | EvoEffect::CrowdEfficiency(..)
                | EvoEffect::ReserveOnKill(..)
                | EvoEffect::PickupCombo(..)
                | EvoEffect::EnergyDamage(..)
                | EvoEffect::ShieldBreakDamage(..)
                | EvoEffect::BreakCrit(..)
                | EvoEffect::SlashKillShields(..)
                | EvoEffect::ToxinKillRegen(..)
                | EvoEffect::BreakBlockCombo(..)
                | EvoEffect::FinisherStun(..)
                | EvoEffect::FinisherResilience(..)
                | EvoEffect::FinisherStunRadius(..)
                | EvoEffect::FinisherKnockdownRadius(..)
                | EvoEffect::NeutralStunChance(..)
                | EvoEffect::FinisherKillRegen { .. }
                | EvoEffect::IncarnonMobility { .. }
                | EvoEffect::FinisherRadius(..)
                | EvoEffect::ShardEcho(..)
                | EvoEffect::ComboOnShard(..)
                | EvoEffect::ShardGrowth(..)
                | EvoEffect::ShardBlast(..)
                | EvoEffect::ShardWeakspot(..)
                | EvoEffect::SpectralRapiers(..)
                | EvoEffect::HeavyKillPuncture(..)
                | EvoEffect::AerialReach(..)
                | EvoEffect::AimGlideProjectile(..)
                | EvoEffect::HeavySlamSlow(..)
                | EvoEffect::NearbyAttackSpeed { .. }
                | EvoEffect::SlideCombo(..)
                | EvoEffect::FinisherCombo(..)
                | EvoEffect::UndamagedCombo(..)
                | EvoEffect::FinalSpeed(..)
                | EvoEffect::FinisherEfficiency(..)
                | EvoEffect::SlideKillEfficiency(..)
                | EvoEffect::FinisherComboChance(..)
                | EvoEffect::HeavyKillWindup(..)
                | EvoEffect::SetHeavyEfficiency(_)
                | EvoEffect::SlideCritDamage(_)
                | EvoEffect::SlideRange(_)
                | EvoEffect::GroundFinisherDamage(_)
                | EvoEffect::TransformedCritDamage(_)
                | EvoEffect::HeavySlamEfficiency(_)
                | EvoEffect::ImpactToPuncture(_)
                | EvoEffect::HeavyAttackEfficiency(_)
                | EvoEffect::ComboCountOnSlamHit(_)
                | EvoEffect::ComboCountOnStatusHit { .. }
                | EvoEffect::SpectralDaggers(_)
                | EvoEffect::SpectralDaggerFlatBaseDamage(_)
                | EvoEffect::StatusDurationBonus(_)
                | EvoEffect::IncarnonWindow { .. }
                | EvoEffect::MeleeRange(_)
                | EvoEffect::FollowThroughBonus(_)
                | EvoEffect::SlamRadiusBonus(_)
                | EvoEffect::HeavyWindUpSpeed(_)
                | EvoEffect::ProcConversion { .. } => None,
                // No card: nothing to configure about a payout that cannot
                // happen. The disclosure line is what this perk gets.
                EvoEffect::OutOfScope { .. } => None,
                // PAYS NOTHING, which is the whole point — the sim reproduces
                // the game, and the game pays nothing here.
                EvoEffect::LiveBug { .. } => None,
                EvoEffect::StackingDamageOnPlainHit { max_stacks, duration, .. } => Some(EvoBuffCard {
                    id: "on_plain_hit_damage",
                    max_stacks: *max_stacks,
                    permanent: false,
                    opens_at: CardOpens::Zero,
                    lifetime: crate::model::BuffLifetime::Timed,
                    duration_seconds: Some(*duration),
                }),
                EvoEffect::StackingReloadSpeedOnHeadshot { max_stacks, duration, .. } => Some(EvoBuffCard {
                    id: "on_headshot_reload_speed",
                    max_stacks: *max_stacks,
                    permanent: false,
                    opens_at: CardOpens::Zero,
                    lifetime: crate::model::BuffLifetime::Timed,
                    duration_seconds: Some(*duration),
                }),
                // OPENS WHERE THE PRECOMBAT LIST LEAVES IT — full, since it
                // performs the trigger until the cap. NOT `permanent`, which
                // means something narrower here: no trigger the sim can fire.
                // This one the fight fires too, so a card set to zero builds
                // back.
                EvoEffect::StackingGrant {
                    trigger, grant, max_stacks, duration, cleared_by, precombat, card, ..
                } => {
                    let lifetime = crate::model::BuffLifetime::from_clock_and_clear(*duration, *cleared_by);
                    Some(EvoBuffCard {
                        id: card.unwrap_or_else(|| stacking_card_id(*trigger, *grant)),
                        max_stacks: *max_stacks,
                        permanent: false,
                        opens_at: if *precombat { CardOpens::Full } else { CardOpens::Zero },
                        lifetime,
                        duration_seconds: (*duration < crate::model::NO_TIMEOUT).then_some(*duration),
                    })
                }
                EvoEffect::StackingMultishotOnFiring { max_stacks, .. } => Some(EvoBuffCard {
                    id: "on_firing_multishot",
                    max_stacks: *max_stacks,
                    permanent: false,
                    opens_at: CardOpens::Zero,
                    lifetime: crate::model::BuffLifetime::Magazine,
                    duration_seconds: None,
                }),
                EvoEffect::StackingMultishotOnStatus { max_stacks, duration, .. } => Some(EvoBuffCard {
                    id: "on_status_multishot",
                    max_stacks: *max_stacks,
                    permanent: false,
                    opens_at: CardOpens::Zero,
                    lifetime: crate::model::BuffLifetime::Timed,
                    duration_seconds: Some(*duration),
                }),
                EvoEffect::StackingFireRatePerShellReloaded { max_stacks, .. } => {
                    Some(EvoBuffCard {
                        id: "per_shell_fire_rate",
                        max_stacks: *max_stacks,
                        permanent: false,
                        opens_at: CardOpens::Zero,
                        lifetime: crate::model::BuffLifetime::Magazine,
                        duration_seconds: None,
                    })
                }
                EvoEffect::StackingFireRateOnHeadshot { max_stacks, duration, .. } => Some(EvoBuffCard {
                    id: "on_headshot_fire_rate",
                    max_stacks: *max_stacks,
                    permanent: false,
                    opens_at: CardOpens::Zero,
                    lifetime: crate::model::BuffLifetime::Timed,
                    duration_seconds: Some(*duration),
                }),
                EvoEffect::BaseDamagePerFullBurst { max_stacks, .. } => Some(EvoBuffCard {
                    id: "full_burst_damage",
                    max_stacks: *max_stacks,
                    permanent: false,
                    opens_at: CardOpens::Zero,
                    lifetime: crate::model::BuffLifetime::Magazine,
                    duration_seconds: None,
                }),
                EvoEffect::HeadshotDamageOnStreak { duration, .. } => Some(EvoBuffCard {
                    id: "evo_headshot_streak",
                    max_stacks: 1,
                    permanent: false,
                    opens_at: CardOpens::Zero,
                    lifetime: crate::model::BuffLifetime::Timed,
                    duration_seconds: Some(*duration),
                }),
                EvoEffect::ReloadSpeedOnEmptyReload { .. }
                // Nor is Executioner's Fortune: it is a roll on an event the
                // sim already has, and its whole effect is a magazine counter.
                | EvoEffect::InstantReloadOnHeadshot { .. }
                // Nor is Spiteful Defilement: its condition is the TARGET's,
                // read live, with nothing for a player to set.
                | EvoEffect::CritDamageBelowStatusCount { .. }
                // Static stat changes — nothing to configure at runtime.
                | EvoEffect::FlatBaseStatusChanceByForm { .. }
                | EvoEffect::FlatBaseCritMultiplier(_)

                | EvoEffect::Indirect(..)
                | EvoEffect::AmmoMaxSet(_)
                | EvoEffect::FlatBaseAmmoMax(_)
                | EvoEffect::FlatBaseDamage(_)
                | EvoEffect::FlatBaseCritChance(_)
                | EvoEffect::FlatBaseMultishot(_)
                | EvoEffect::FlatBaseStatusChance(_)
                | EvoEffect::FlatBaseMagazine(_)
                | EvoEffect::FieldDurationOnEmptyReload(_)
                | EvoEffect::MultishotBeyondRange { .. }
                | EvoEffect::MultishotOnLastRound { .. }
                | EvoEffect::ArmorStripPerPunctureStatus(_)
                | EvoEffect::MultishotConsumesAmmo(_)
                | EvoEffect::ConditionOverload { .. }
                | EvoEffect::FireRateBonus { .. }
                | EvoEffect::BaseDamageBelowHalfHealth { .. }
                | EvoEffect::GatedByTenno { .. }
                | EvoEffect::DerivedStat { .. }
                | EvoEffect::CritChanceByBodyPart { .. }
                | EvoEffect::RoundRestoreOnStatusHit { .. }
                | EvoEffect::InstantReloadOnKill { .. }
                | EvoEffect::PowerShotCritPerHit { .. }
                | EvoEffect::MagGrowthOnEmptyReload { .. }
                | EvoEffect::CritOnUndamaged { .. }
                | EvoEffect::ReloadSpeedBonus(_)
                | EvoEffect::CritMultiplierBelowCritChance { .. }
                | EvoEffect::PostModCritChance(_)
                | EvoEffect::PostModStatusChance(_)
                | EvoEffect::HeadshotDamage(_)
                | EvoEffect::IncarnonChargeRate(_) => None,
                // Rolled per instance, not a buff with an uptime.
                EvoEffect::ChanceDamageOnNoncrit { .. } => None,
                // FRENZY'S CARD IS ITS CARD: it is up exactly when Frenzy is.
                EvoEffect::FrenzyInjectedElement { .. } => None,
                // The transformation grants no CARD: what it unlocks is a
                // FORM, whose own weapon entry carries every stat it brings.
                EvoEffect::UnlocksForm(_)
                | EvoEffect::Inert(_)
                | EvoEffect::Qualifier(_) => None,
            })
            .collect()
    }
}

/// THE BUFF CARD'S ID, derived from what the buff IS rather than carried in the
/// yaml. It is a durable name — the roster, the saved config and the sampler all
/// key on it — so it is a finite reviewable table and not a formatted string.
pub(crate) fn stacking_card_id(
    trigger: crate::model::BuffTrigger,
    grant: crate::model::BuffGrant,
) -> &'static str {
    use crate::model::BuffGrant as G;
    use crate::model::BuffTrigger as T;
    match (trigger, grant) {
        (T::Equip, G::FireRate) => "on_equip_fire_rate",
        (T::Firing, G::FireRate) => "on_firing_fire_rate",
        (T::Firing, G::BaseDamage) => "on_firing_damage",
        (T::Firing, G::Multishot) => "on_firing_multishot",
        (T::PunctureStatus, G::StatusChance) => "on_puncture_status_chance",
        (T::FinalNeutralHit, G::FireRate) => "on_final_neutral_hit_fire_rate",
        (T::AirborneKill, G::MeleeDamage) => "on_airborne_kill_damage",
        (T::ColdKill, G::InitialCombo) => "on_cold_kill_initial_combo",
        (T::StatusApplied, G::MeleeRange) => "on_status_range",
        (T::StatusApplied, G::FireRate) => "on_status_fire_rate",
        (T::StatusApplied, G::BaseDamage) => "on_status_damage",
        (T::Headshot, G::FireRate) => "on_headshot_fire_rate",
        (T::Headshot, G::BaseDamage) => "on_headshot_damage",
        (T::Headshot, G::Accuracy) => "on_headshot_accuracy",
        (T::Headshot, G::Recoil) => "on_headshot_recoil",
        (T::Headshot, G::AmmoEfficiency) => "on_headshot_ammo_efficiency",
        (T::Headshot, G::InfiniteAmmo) => "on_headshot_infinite_ammo",
        (T::ConsecutiveHeadshot, G::FlatBaseDamage) => "on_weakpoint_streak_damage",
        (T::ConsecutiveHeadshot, G::HeadshotDamage) => "on_weakpoint_streak_headshot_damage",
        (T::BurstHeadshot, G::FlatBaseDamage) => "on_burst_headshot_damage",
        (T::Hit, G::FlatBaseDamage) => "on_hit_damage",
        (T::Hit, G::Accuracy) => "on_hit_accuracy",
        (T::Hit, G::Recoil) => "on_hit_recoil",
        (T::PlainHit, G::BaseDamage) => "on_plain_hit_damage",
        (T::ReloadComplete, G::BaseDamage) => "on_reload_damage",
        (T::ReloadComplete, G::FireRate) => "on_reload_fire_rate",
        (T::Kill, G::FlatBaseDamage) => "on_kill_damage",
        (T::Kill, G::PunchThrough) => "on_kill_punch_through",
        (T::Kill, G::FireRate) => "on_kill_fire_rate",
        (T::Kill, G::AmmoEfficiency) => "on_kill_ammo_efficiency",
        (T::ReloadFromEmpty, G::FlatBaseDamage) => "on_empty_reload_damage",
        (T::ReloadFromEmpty, G::BaseCritDamage) => "on_empty_reload_crit_damage",
        (T::PierceThreeTargets, G::AmmoEfficiency) => "on_pierce_three_ammo_efficiency",
        (T::PunchThrough, G::CritChance) => "on_punch_through_crit_chance",
        (T::PunchThrough, G::FireRate) => "on_punch_through_fire_rate",
        (T::PunchThrough, G::BaseDamage) => "on_punch_through_damage",
        (T::Crit, G::StatusDamage) => "on_crit_status_damage",
        // THE FROZEN ID of Fevered Frenzy's card, the only buff on this pair.
        (T::AbilityCast, G::Multishot) => "evo_multishot",
        // A pair nobody has written a card for yet. It is still a real buff and
        // still runs; it just shares one generic id, which is visible the first
        // time two of them appear on one weapon and is the point at which the
        // pair earns a name above.
        _ => "stacking_grant",
    }
}
