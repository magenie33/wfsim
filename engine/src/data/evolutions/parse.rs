use super::*;

#[derive(Debug, Deserialize)]
pub(super) struct EvoFile {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) weapon: String,
    pub(super) tier: u32,
    /// 1-based place among this tier's options, in the order the wiki's
    /// Evolutions table lists them. Position 1 is what an unstated tier holds.
    pub(super) position_in_tier: u32,
    /// Wiki `File:` name for the evolution's icon.
    #[serde(default)]
    pub(super) icon: Option<String>,
    /// Verbatim in-game/wiki effect text (evolutions have no ranks, so no
    /// X templating).
    #[serde(default)]
    pub(super) description: Option<crate::prose::Prose>,
    /// Wiki-flagged non-functional evolutions apply NOTHING.
    #[serde(default)]
    pub(super) currently_broken: bool,
    /// Does THIS evolution's flat base damage stay out of the weapon's GunCO
    /// term? **DEFAULT YES** — an omitted field means EXCLUDED, and `false` is
    /// the explicit opt-out nothing uses yet.
    ///
    /// The other reading — that the CO catalog "lists only discrepant attacks",
    /// so an unlisted perk feeds the term in full — loses 15 to 0. Eleven
    /// catalog rows print a DOUBLE value ("100 or 124"), the only rows where
    /// anyone measured an evolved weapon, and all eleven exclude; four measured
    /// perks agree (M49, M50), three of them unlisted. The Torid's is the
    /// decisive shape: two tier-2 perks giving panels of 102 and 82 both solve
    /// to a CO base of ~51.
    ///
    /// AND THE ERROR IS ASYMMETRIC — including it OVERSTATES, the worse
    /// direction for a calculator promising in-game numbers, and reaches 186
    /// weapon+perk pairs by 37% on average. THE FLAG IS THE PERK'S rather than
    /// the weapon's, because the catalog names perks. ON A `Multiplying` ENTRY
    /// THE CLASS ANSWERS FIRST and this is never read (M51): the two forms of
    /// one group can be different classes with OPPOSITE answers.
    #[serde(default)]
    pub(super) co_base_excludes_this_evolution: Option<bool>,
    /// …and on WHICH FORM it was measured, when the reading covers one of them.
    /// `base` or `incarnon`; omitted means the perk's whole transform group.
    ///
    /// A perk belongs to a GROUP and a reading comes off an ENTRY. Usually that
    /// gap does not matter, because the catalog rows name a weapon and both its
    /// forms behave alike. The Torid is where it does: both its forms are now
    /// measured on the same two perks and they answer OPPOSITELY — the Incarnon
    /// form is `Adding` and excludes (M50), the base form is `Multiplying` and
    /// feeds in full (M51). Recording the first without this scope would have
    /// asserted the second and been wrong.
    #[serde(default)]
    pub(super) co_base_excludes_only_form: Option<String>,
    /// *"Does not affect Incarnon Form"* — the whole perk is the BASE form's.
    ///
    /// It is the EVOLUTION's flag and not an effect's because that is how the
    /// card reads it: on all eleven entries carrying the sentence it is the
    /// last clause and it qualifies everything before it, magazine and ammo
    /// and range together.
    #[serde(default)]
    pub(super) base_form_only: bool,
    pub(super) effects: Vec<Value>,
}

pub(super) fn f(v: &Value, k: &str) -> Option<f64> {
    v.get(k).and_then(Value::as_f64)
}

pub(super) fn effect(v: &Value) -> Option<EvoEffect> {
    let kind = v.get("kind").and_then(Value::as_str)?;
    // A LIVE BUG SHORT-CIRCUITS THE KIND. Declared beside the effect it kills
    // rather than as a flag on the evolution, because a perk's two clauses can
    // disagree — Carnage Reign's +60 base damage works and its "+33% per
    // Status Type" does not (MEASUREMENTS M49). Intercepting here means every
    // effect kind gets it for free and no arm has to remember to check.
    // A MISPRINT DOES NOT SHORT-CIRCUIT, which is the whole difference between
    // it and `live_bug` one line below: the effect works and is parsed exactly
    // as it would be without the note. Collected by the caller, because it
    // belongs to the perk's card rather than to the effect's arithmetic.
    if let Some(note) = v.get("live_bug").and_then(Value::as_str) {
        return Some(EvoEffect::LiveBug {
            clause: kind.replace('_', " ").into(),
            note: note.to_string(),
        });
    }
    Some(match kind {
        "flat_base_damage" => EvoEffect::FlatBaseDamage(f(v, "value").unwrap_or(0.0)),
        "frenzy_injected_element" => {
            match v.get("element").and_then(Value::as_str).and_then(crate::rules::damage::DamageType::from_name) {
                Some(element) => EvoEffect::FrenzyInjectedElement { element, amount: f(v, "amount").unwrap_or(0.0) },
                None => EvoEffect::Inert("frenzy_injected_element without a known `element:`".into()),
            }
        }
        // …AND THE RELATIVE ONE, which is how a MELEE Genesis is written.
        "base_damage_bonus" => EvoEffect::BaseDamageBonus(f(v, "value").unwrap_or(0.0)),
        "initial_combo" => EvoEffect::InitialCombo(f(v, "value").unwrap_or(0.0)),
        "melee_combo_duration" => EvoEffect::MeleeComboDuration(f(v, "value").unwrap_or(0.0)),
        "combo_count_chance" => EvoEffect::ComboCountChance(f(v, "value").unwrap_or(0.0)),
        "impale_on_heavy_slam" => EvoEffect::Impale(f(v,"radius_m")?, f(v,"duration")?, f(v,"per_combo_seconds")?),
        "puncture_while_impaled" => EvoEffect::ImpalePuncture(f(v,"value")? as usize),
        "impale_status_vulnerability" => EvoEffect::ImpaleVulnerability(f(v,"value")?),
        "crowd_efficiency" => EvoEffect::CrowdEfficiency(f(v, "value")?, f(v, "radius_m")?, v.get("min_targets")?.as_u64()?.try_into().ok()?),
        "reserve_on_kill" => EvoEffect::ReserveOnKill(f(v, "chance")?, f(v, "value")?),
        "pickup_combo" => EvoEffect::PickupCombo(f(v, "value")?),
        "energy_damage" => EvoEffect::EnergyDamage(crate::model::EnergyDamage {
            value: f(v, "value")?,
            energy: f(v, "energy").filter(|&e| e > 0.)?,
            duration: f(v, "duration")?,
            max_stacks: v.get("max_stacks")?.as_u64()?.try_into().ok()?,
            decay: crate::model::BuffDecay::from_id(v.get("decay")?.as_str()),
        }),
        "shield_break_damage" => EvoEffect::ShieldBreakDamage(f(v, "value")?, f(v, "duration")?),
        "break_crit" => EvoEffect::BreakCrit(f(v, "value")?, f(v, "duration")?),
        "slash_kill_shields" => EvoEffect::SlashKillShields(f(v, "value")?),
        "toxin_kill_regen" => EvoEffect::ToxinKillRegen(v.get("min_stacks")?.as_u64()?.try_into().ok()?, f(v, "rate")?, f(v, "duration")?),
        "break_block_combo" => EvoEffect::BreakBlockCombo(f(v, "value")?, f(v, "duration")?),
        "finisher_stun" => EvoEffect::FinisherStun(f(v, "radius_m")?),
        "finisher_resilience" => EvoEffect::FinisherResilience(f(v, "value")?, v.get("max_stacks")?.as_u64()?.try_into().ok()?),
        "held_charge_blast" => EvoEffect::HeldChargeBlast,
        "reload_chamber" => EvoEffect::ReloadChamber { speed_bonus: f(v, "speed_bonus")?, punch_through_m: f(v, "punch_through_m")? },
        "reserve_on_pierce" => EvoEffect::ReserveOnPierce { chance: f(v, "chance")?, fraction: f(v, "fraction")? },
        "heavy_efficiency_on_impale" => EvoEffect::ImpaleEfficiency(f(v,"value")?, f(v,"duration")?, v.get("min_targets")?.as_u64()? as usize),
        "slide_slash_and_reach" => EvoEffect::SlideSlash(f(v,"range_m")?, f(v,"duration")?),
        "melee_damage_field" => EvoEffect::DamageField(crate::model::MeleeDamageField {
            heavy_slam: match v.get("on")?.as_str()? {
                "heavy_slam" => true,
                "kill" => false,
                _ => return Some(EvoEffect::Inert("unknown melee damage field trigger".into())),
            },
            damage: f(v, "damage")?, radius_m: f(v, "radius_m")?, seconds: f(v, "duration")?,
            status_chance: f(v, "status_chance")?, first_tick: f(v, "first_tick")?,
        }),
        "stun_radius_on_transform_or_finisher" => EvoEffect::FinisherStunRadius(f(v, "value")?),
        "finisher_knockdown_radius" => EvoEffect::FinisherKnockdownRadius(f(v, "radius_m")?),
        "stun_on_neutral_contact" => EvoEffect::NeutralStunChance(f(v, "value")?),
        "finisher_kill_regen" => EvoEffect::FinisherKillRegen { rate: f(v, "health_per_second")?, seconds: f(v, "seconds")? },
        "incarnon_mobility" => EvoEffect::IncarnonMobility { sprint: f(v, "sprint")?, parkour: f(v, "parkour")? },
        "radial_on_finisher" => EvoEffect::FinisherRadius(f(v, "radius_m")?),
        "shard_echo" => EvoEffect::ShardEcho(f(v,"value")?, f(v,"duration")?),
        "combo_on_shard" => EvoEffect::ComboOnShard(f(v,"value")?),
        "shard_growth" => EvoEffect::ShardGrowth(v.get("max_growths")?.as_u64()? as usize, f(v,"value")?, f(v,"impale_seconds")?),
        "shard_blast" => EvoEffect::ShardBlast(f(v,"radius_m")?, f(v,"value")?, f(v,"chain_delay")?),
        "shard_lifetime_damage" => EvoEffect::ShardWeakspot(f(v,"duration")?, f(v,"damage_multiplier")?, serde_norway::from_value(v.get("proxy")?.clone()).ok()?),
        "spectral_rapiers" => EvoEffect::SpectralRapiers(f(v,"speed_mps")?, f(v,"lifetime")?, f(v,"radius_m")?, f(v,"stage_delay")?),
        "puncture_on_heavy_kill" => EvoEffect::HeavyKillPuncture(f(v,"value")?, v.get("max_stacks")?.as_u64()? as usize),
        "aerial_melee_reach" => EvoEffect::AerialReach(f(v,"value")?),
        "aim_glide_projectile" => EvoEffect::AimGlideProjectile(true),
        "heavy_slam_slow" => EvoEffect::HeavySlamSlow(f(v,"radius_m")?, f(v,"seconds")?, f(v,"speed_multiplier")?),
        "attack_speed_per_nearby_enemy" => EvoEffect::NearbyAttackSpeed {
            value: f(v, "value")?, range_m: f(v, "range_m")?, cap: v.get("max_stacks")?.as_u64()? as usize,
        },
        "combo_per_slide_contact" => EvoEffect::SlideCombo(f(v, "value")?),
        "combo_on_finisher" => EvoEffect::FinisherCombo(f(v, "value")?),
        "combo_on_undamaged" => EvoEffect::UndamagedCombo(f(v, "value")?),
        "final_melee_speed_bonus" => EvoEffect::FinalSpeed(f(v, "value")?),
        "finisher_heavy_efficiency" => EvoEffect::FinisherEfficiency(f(v, "value")?, f(v, "duration")?),
        "slide_kill_heavy_efficiency" => EvoEffect::SlideKillEfficiency(f(v, "value")?, f(v, "duration")?),
        "finisher_combo_chance" => EvoEffect::FinisherComboChance(f(v, "value")?, f(v, "duration")?),
        "heavy_kill_windup" => EvoEffect::HeavyKillWindup(f(v, "value")?, f(v, "duration")?),
        "base_heavy_efficiency" => EvoEffect::SetHeavyEfficiency(f(v, "value")?),
        "slide_base_crit_damage" => EvoEffect::SlideCritDamage(f(v, "value")?),
        "slide_range_m" => EvoEffect::SlideRange(f(v, "value")?),
        "ground_finisher_damage" => EvoEffect::GroundFinisherDamage(f(v, "value")?),
        "incarnon_crit_damage" => EvoEffect::TransformedCritDamage(f(v, "value")?),
        "heavy_slam_efficiency" => EvoEffect::HeavySlamEfficiency(f(v, "value")?),
        "impact_to_puncture" => EvoEffect::ImpactToPuncture(f(v, "value")?),
        "heavy_attack_efficiency" => EvoEffect::HeavyAttackEfficiency(f(v, "value").unwrap_or(0.0)),
        "incarnon_window" => EvoEffect::IncarnonWindow {
            arm_at_combo: f(v, "arm_at_combo"),
            seconds: f(v, "seconds"),
            slam_arms: v.get("slam_arms").and_then(Value::as_bool).unwrap_or(false),
        },
        "combo_count_on_slam_hit" => {
            EvoEffect::ComboCountOnSlamHit(f(v, "value").unwrap_or(0.0))
        }
        "melee_range_bonus_m" => EvoEffect::MeleeRange(f(v, "value").unwrap_or(0.0)),
        "combo_count_on_status_hit" => {
            let Some(status) = v.get("status").and_then(Value::as_str).and_then(crate::rules::damage::DamageType::from_name)
            else {
                return Some(EvoEffect::Inert("combo_count_on_status_hit without a known `status:`".into()));
            };
            EvoEffect::ComboCountOnStatusHit { status, value: f(v, "value").unwrap_or(0.0) }
        }
        "spectral_daggers" => EvoEffect::SpectralDaggers(crate::model::SpectralDaggerRules {
            max_alive: v.get("max_alive").and_then(Value::as_u64).unwrap_or(0) as u32,
            seek_range_m: f(v, "seek_range_m").unwrap_or(0.0),
            orbit_seconds: f(v, "orbit_seconds").unwrap_or(0.0),
            max_orbit_seconds: f(v, "max_orbit_seconds").unwrap_or(5.0),
            spawn_stagger_seconds: f(v, "spawn_stagger_seconds").unwrap_or(0.5),
            forced_cold_stacks: v.get("forced_cold_stacks").and_then(Value::as_u64).unwrap_or(0) as u32,
        }),
        "spectral_dagger_flat_base_damage" => {
            EvoEffect::SpectralDaggerFlatBaseDamage(f(v, "value").unwrap_or(0.0))
        }
        "status_duration_bonus" => EvoEffect::StatusDurationBonus(f(v, "value").unwrap_or(0.0)),
        "follow_through_bonus" => EvoEffect::FollowThroughBonus(f(v, "value").unwrap_or(0.0)),
        "slam_radius_bonus" => EvoEffect::SlamRadiusBonus(f(v, "value").unwrap_or(0.0)),
        "heavy_windup_speed_bonus" => EvoEffect::HeavyWindUpSpeed(f(v, "value").unwrap_or(0.0)),
        "proc_conversion" => {
            let ty = |k: &str| {
                v.get(k).and_then(Value::as_str).and_then(crate::rules::damage::DamageType::from_name)
            };
            match (ty("from"), ty("to")) {
                (Some(from), Some(to)) => EvoEffect::ProcConversion {
                    from,
                    to,
                    chance: f(v, "value").unwrap_or(0.0),
                },
                // A TYPE THE ENGINE DOES NOT KNOW IS INERT, not a panic: an
                // evolution is transcribed by hand and a typo should read as a
                // perk that does nothing rather than take the roster down.
                _ => EvoEffect::Inert("proc_conversion with an unknown damage type".into()),
            }
        }
        "flat_base_crit_chance" => EvoEffect::FlatBaseCritChance(f(v, "value").unwrap_or(0.0)),
        "flat_base_multishot" => EvoEffect::FlatBaseMultishot(f(v, "value").unwrap_or(0.0)),
        "stacking_fire_rate_per_shell_reloaded" => {
            EvoEffect::StackingFireRatePerShellReloaded {
                per_stack: f(v, "per_stack").unwrap_or(0.0),
                max_stacks: v.get("max_stacks").and_then(Value::as_u64).unwrap_or(0) as u32,
            }
        }
        "flat_base_status_chance" => {
            EvoEffect::FlatBaseStatusChance(f(v, "value").unwrap_or(0.0))
        }
        "flat_base_status_chance_by_form" => EvoEffect::FlatBaseStatusChanceByForm {
            base: f(v, "base").unwrap_or(0.0),
            incarnon: f(v, "incarnon").unwrap_or(0.0),
        },
        "flat_base_crit_multiplier" => {
            EvoEffect::FlatBaseCritMultiplier(f(v, "value").unwrap_or(0.0))
        }
        // A CONDITION IS NEVER IGNORED. This arm read `value` and nothing else
        // for as long as it existed, so Fortress Salvo's "With Armor Over 450"
        // paid out to everybody — the exact failure `gated_by_tenno` was written
        // to prevent, on a kind that predates it. The
        // conditional form is a GATE now, so the neutral frame's 105 armor
        // shuts it and a real frame opens it with no code change.
        "punch_through_bonus" if v.get("condition").is_some() => {
            match tenno_condition(v) {
                Some(gate) => EvoEffect::GatedByTenno {
                    gate,
                    grant: crate::model::GatedGrant::PunchThrough,
                    value: f(v, "value").unwrap_or(0.0),
                },
                None => EvoEffect::Inert(
                    "punch_through_bonus with an unreadable `condition:`".into(),
                ),
            }
        }
        // THE HANDLING FAMILY — the same kinds a mod states them with, from the
        // one table (`IndirectStat::from_kind`). NEGATIVE recoil means less, the
        // convention the mods carry (Primed Stabilizer ramps -0.15 -> -0.9).
        k if crate::model::IndirectStat::from_kind(k).is_some() => EvoEffect::Indirect(
            crate::model::IndirectStat::from_kind(k).expect("guarded"),
            f(v, "value").unwrap_or(0.0),
        ),
        "multishot_beyond_range" => EvoEffect::MultishotBeyondRange {
            value: f(v, "value").unwrap_or(0.0),
            metres: f(v, "metres").unwrap_or(0.0),
        },
        "ammo_reserve_set" => EvoEffect::AmmoMaxSet(f(v, "value").unwrap_or(0.0)),
        "flat_base_ammo_max" => EvoEffect::FlatBaseAmmoMax(f(v, "value").unwrap_or(0.0)),
        "flat_base_magazine" => EvoEffect::FlatBaseMagazine(f(v, "value").unwrap_or(0.0)),
        "field_duration_on_empty_reload" => {
            EvoEffect::FieldDurationOnEmptyReload(f(v, "value").unwrap_or(1.0))
        }
        // `base:` IS REQUIRED, with no default, because the two spellings of
        // this perk are two different mechanics and a default would silently
        // pick one. A yaml that does not say loads as Inert and is reported as
        // unmodelled, which is the honest outcome for a card nobody has read.
        "armor_strip_per_puncture_status" => {
            EvoEffect::ArmorStripPerPunctureStatus(f(v, "value").unwrap_or(0.0))
        }
        "multishot_on_last_round" => match v.get("base").and_then(serde_norway::Value::as_bool) {
            Some(base) => EvoEffect::MultishotOnLastRound {
                value: f(v, "value").unwrap_or(0.0),
                base,
            },
            None => EvoEffect::Inert("multishot_on_last_round without `base:`".into()),
        },
        "multishot_consumes_ammo" => {
            EvoEffect::MultishotConsumesAmmo(f(v, "value").unwrap_or(0.0))
        }
        // REAVER'S RAPTURE, and the trigger is what picks this arm: a
        // `base_damage` grant on a `full_burst` trigger. Both are read rather
        // than assumed — the same grant on another trigger is a different perk
        // and stays inert until someone models it.
        "stacking_buff"
            if v.get("trigger").and_then(Value::as_str) == Some("full_burst")
                && v.get("grants").and_then(Value::as_str) == Some("base_damage") =>
        {
            EvoEffect::BaseDamagePerFullBurst {
                per_stack: f(v, "per_stack").unwrap_or(0.0),
                max_stacks: v.get("max_stacks").and_then(Value::as_u64).unwrap_or(1) as u32,
            }
        }
        // THE GENERAL ARM. Everything the sim's own vocabulary can already
        // express, named by a yaml: trigger, grant, size, cap, clock, decay and
        // what takes the pile. It sits BELOW the arm above, which carries
        // reasoning a generic one cannot.
        "stacking_buff"
            if v.get("trigger").and_then(Value::as_str).and_then(crate::model::BuffTrigger::from_id).is_some()
                && v.get("grants").and_then(Value::as_str).and_then(crate::model::BuffGrant::from_id).is_some() =>
        {
            let trigger = crate::model::BuffTrigger::from_id(v.get("trigger").and_then(Value::as_str).unwrap()).unwrap();
            let grant = crate::model::BuffGrant::from_id(v.get("grants").and_then(Value::as_str).unwrap()).unwrap();
            let duration = f(v, "duration_seconds")
                .or_else(|| f(v, "duration"))
                .unwrap_or(crate::model::NO_TIMEOUT);
            EvoEffect::StackingGrant {
                trigger,
                grant,
                per_stack: f(v, "per_stack").unwrap_or(0.0),
                max_stacks: v.get("max_stacks").and_then(Value::as_u64).unwrap_or(1) as u32,
                duration,
                // Default 1.0 so a perk that does NOT roll reads as certain
                // rather than as never firing — and a hidden roll is the one
                // thing the rendered wiki card omits (Headcracker's 50%), so
                // this default is only ever right when someone checked.
                chance: f(v, "chance").unwrap_or(1.0),
                // The Galvanized family unless the card says otherwise: one
                // stack drops on timeout and the timer restarts.
                decay: crate::model::BuffDecay::from_id(v.get("decay").and_then(Value::as_str)),
                cleared_by: crate::model::ClearedBy::from_id(v.get("cleared_by").and_then(Value::as_str)),
                // Earned before the fight (`StackingBuff::precombat`);
                // `precombat_only_on_a_trigger_a_player_performs_alone` holds
                // the data to a trigger that needs no enemy.
                precombat: v
                    .get("precombat")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                // A CLOSED LIST: a card id a saved preset already carries.
                card: match v.get("card").and_then(Value::as_str) {
                    Some("evo_reload_damage") => Some("evo_reload_damage"),
                    _ => None,
                },
            }
        }
        // A stacking buff whose trigger or grant this engine has no word for
        // loads inert, and NAMES the payload so the pinned inert list tells
        // two of them apart.
        "stacking_buff" => EvoEffect::Inert(format!(
            "stacking_buff {}",
            v.get("grants").and_then(Value::as_str).unwrap_or("no payload")
        )),
        // THE CONDITION IS READ NOW, and it is a question about the PLAYER
        // rather than about this weapon: "With Sprint Speed 1.2 or Higher".
        // Unread, the perk paid out on every build including the ones that
        // cannot reach the threshold.
        "condition_overload" => EvoEffect::ConditionOverload {
            per_type: f(v, "value").unwrap_or(0.0),
            min_sprint: sprint_condition(v),
        },
        "crit_on_undamaged" => EvoEffect::CritOnUndamaged {
            crit_chance: f(v, "crit_chance").unwrap_or(0.0),
            crit_multiplier: f(v, "crit_multiplier").unwrap_or(0.0),
        },
        // ONE KIND FOR EVERY "WITH <player stat>" PERK. The `grant:` names the
        // bracket, so a multishot gate and a crit-damage gate cannot be
        // confused for one another, and an unreadable `condition:` falls to
        // Inert rather than paying out unconditionally.
        "magazine_growth_on_empty_reload" => EvoEffect::MagGrowthOnEmptyReload {
            per_stack: f(v, "per_stack").unwrap_or(0.0),
            max_stacks: v.get("max_stacks").and_then(Value::as_u64).unwrap_or(1) as u32,
        },
        "instant_reload_on_kill" => {
            EvoEffect::InstantReloadOnKill { chance: f(v, "chance").unwrap_or(0.0) }
        }
        "power_shot_crit_per_hit" => EvoEffect::PowerShotCritPerHit {
            per_stack: f(v, "per_stack").unwrap_or(0.0),
            max_stacks: v.get("max_stacks").and_then(Value::as_u64).unwrap_or(0) as u32,
        },
        "round_restore_on_status_hit" => {
            let Some(status) = v.get("status").and_then(Value::as_str).and_then(crate::rules::damage::DamageType::from_name)
            else {
                return Some(EvoEffect::Inert(
                    "round_restore_on_status_hit with an unreadable `status:`".into(),
                ));
            };
            EvoEffect::RoundRestoreOnStatusHit {
                status,
                chance: f(v, "chance").unwrap_or(0.0),
                rounds: f(v, "rounds").unwrap_or(1.0),
            }
        }
        "crit_chance_by_body_part" => EvoEffect::CritChanceByBodyPart {
            // No defaults that pay out: a missing multiplier is 1 (ordinary),
            // a missing bonus is 0.
            bodyshot_multiplier: f(v, "bodyshot_multiplier").unwrap_or(1.0),
            weakpoint_bonus: f(v, "weakpoint_bonus").unwrap_or(0.0),
        },
        "status_chance_from_crit_chance" => EvoEffect::DerivedStat {
            from_crit: true,
            rate: f(v, "rate").unwrap_or(0.0),
            cap: f(v, "cap").unwrap_or(0.0),
        },
        "crit_chance_from_status_chance" => EvoEffect::DerivedStat {
            from_crit: false,
            rate: f(v, "rate").unwrap_or(0.0),
            cap: f(v, "cap").unwrap_or(0.0),
        },
        "gated_by_tenno" => {
            let Some(gate) = tenno_condition(v) else {
                return Some(EvoEffect::Inert("gated_by_tenno with an unreadable `condition:`".into()));
            };
            let grant = match v.get("grants").and_then(Value::as_str) {
                Some("combo_count_chance") => crate::model::GatedGrant::ComboCountChance,
                Some("heavy_attack_efficiency") => crate::model::GatedGrant::HeavyAttackEfficiency,
                Some("ground_finisher_damage") => crate::model::GatedGrant::GroundFinisherDamage,
                Some("block_combo_chance") => crate::model::GatedGrant::BlockComboChance,
                Some("flat_follow_through") => crate::model::GatedGrant::FlatFollowThrough,
                Some("condition_overload") => crate::model::GatedGrant::ConditionOverload,
                Some("fire_rate") => crate::model::GatedGrant::FireRate,
                Some("multishot") => crate::model::GatedGrant::Multishot,
                Some("base_crit_damage") => crate::model::GatedGrant::BaseCritDamage,
                Some("projectile_speed") => crate::model::GatedGrant::ProjectileSpeed,
                Some("ammo_efficiency") => crate::model::GatedGrant::AmmoEfficiency,
                Some("accuracy") => crate::model::GatedGrant::Accuracy,
                Some("flat_base_damage") => crate::model::GatedGrant::FlatBaseDamage,
                Some("flat_base_magazine") => crate::model::GatedGrant::FlatBaseMagazine,
                Some("blast_radius") => crate::model::GatedGrant::BlastRadius,
                other => {
                    return Some(EvoEffect::Inert(format!(
                        "gated_by_tenno grants {}, which is not a bracket this engine has",
                        other.unwrap_or("nothing")
                    )))
                }
            };
            EvoEffect::GatedByTenno { gate, grant, value: f(v, "value").unwrap_or(0.0) }
        }
        "base_damage_below_half_health" => {
            EvoEffect::BaseDamageBelowHalfHealth {
                rate: f(v, "value").unwrap_or(0.0),
                excludes_own_flat: v
                    .get("excludes_own_flat")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            }
        }
        "fire_rate_bonus" => EvoEffect::FireRateBonus {
            value: f(v, "value").unwrap_or(0.0),
            // THE SAME `condition:` VOCABULARY the CO kind reads. One syntax
            // for "this perk asks about the player", so the second grant to
            // need it did not invent a second spelling.
            min_sprint: sprint_condition(v),
            // …AND THE ONE THAT ASKS WHETHER THE WEAPON IS DRAWN. *"With Melee
            // Weapon Equipped"* is not satisfied by a quick-melee swing, and
            // the arena's default is drawn.
            needs_melee_equipped: v
                .get("condition")
                .and_then(Value::as_str)
                .is_some_and(|c| c == "melee_equipped"),
        },
        // The CONDITION is the only thing that varies between the roster's
        // three copies, and it is read rather than assumed: absent means any
        // headshot pays (the Furis pair), `headshot_kill` means only a killing
        // one does (the Phenmor).
        "headshot_damage_on_headshot_streak" => EvoEffect::HeadshotDamageOnStreak {
            hits: v.get("hits").and_then(Value::as_u64).unwrap_or(0) as u32,
            within: f(v, "within_seconds").unwrap_or(0.0),
            value: f(v, "value").unwrap_or(0.0),
            duration: f(v, "duration_seconds").unwrap_or(0.0),
        },
        "crit_multiplier_below_status_count" => EvoEffect::CritDamageBelowStatusCount {
            threshold: v.get("threshold").and_then(Value::as_u64).unwrap_or(0) as u32,
            value: f(v, "value").unwrap_or(0.0),
        },
        "instant_reload_on_headshot" => EvoEffect::InstantReloadOnHeadshot {
            chance: f(v, "chance").unwrap_or(0.0),
            needs_kill: v.get("condition").and_then(Value::as_str) == Some("headshot_kill"),
        },
        // CONDITIONAL ONES STAY INERT. Ready Retaliation spells the same kind
        // with a `condition:`, which nothing here reads — so it falls through to
        // `Inert` and keeps saying so on its tile.
        "reload_speed_bonus" if v.get("condition").is_none() => {
            EvoEffect::ReloadSpeedBonus(f(v, "value").unwrap_or(0.0))
        }
        // …AND THE CONDITIONAL ONE, which needs a WINDOW to be a buff at all.
        // Only the Phenmor's page publishes one ("for 6 seconds"); the other
        // eleven Ready Retaliations state the bonus and no duration, and a
        // window nobody published is not one to invent — those files say so and
        // stay inert. So the duration is REQUIRED here rather than defaulted:
        // a missing one falls through to `Inert`, which is the honest answer
        // and the one whose tile says why.
        // NO `duration_seconds` REQUIRED any more, and that is the whole reason
        // eleven of the twelve weapons carrying this perk were inert. Only the
        // Phenmor's page publishes a window; the rest state the bonus and
        // nothing else — which read as missing data while the model was a
        // timer, and reads as "there is nothing to state" now that the window
        // IS the reload action.
        "reload_speed_bonus"
            if v.get("condition").and_then(Value::as_str) == Some("reload_from_empty") =>
        {
            EvoEffect::ReloadSpeedOnEmptyReload { value: f(v, "value").unwrap_or(0.0) }
        }
        // ON FIRING. `base:` is REQUIRED rather than defaulted, for the same
        // reason `multishot_on_last_round` requires it: the two brackets differ
        // only on builds that carry a multishot mod, so a wrong default is a
        // number that looks right on a bare weapon and is wrong on every real
        // build.
        // AN EDGE, DECLARED. The clause is transcribed as written and the
        // reason is one of UNMODELLED.md's classes — so the page can say "this
        // cannot pay out here, and here is why" instead of "not modelled yet".
        "out_of_scope" => {
            let Some(reason) = v.get("reason").and_then(Value::as_str).and_then(Scope::parse) else {
                return Some(EvoEffect::Inert("out_of_scope without a known `reason:`".into()));
            };
            EvoEffect::OutOfScope {
                clause: crate::prose::Prose::read(v, "clause").unwrap_or_else(|| "(no clause)".into()),
                reason,
            }
        }
        "stacking_multishot_on_firing" => {
            let Some(base) = v.get("base").and_then(Value::as_bool) else {
                return Some(EvoEffect::Inert("stacking_multishot_on_firing without `base:`".into()));
            };
            EvoEffect::StackingMultishotOnFiring {
                per_stack: f(v, "per_stack").unwrap_or(0.0),
                max_stacks: v.get("max_stacks").and_then(Value::as_u64).unwrap_or(1) as u32,
                base,
            }
        }
        // THE STATUS IS IN THE KIND, and it is READ rather than matched one
        // spelling at a time. This arm was hardcoded to Electricity for the
        // Furis's Stormburst, so the Latron family's Riddled Target — the same
        // mechanic, triggered by PUNCTURE — sat inert beside machinery that
        // already did everything it needed.
        k if k.starts_with("stacking_multishot_on_") && k.ends_with("_status") => {
            let name = &k["stacking_multishot_on_".len()..k.len() - "_status".len()];
            let Some(status) = crate::rules::damage::DamageType::from_name(name) else {
                // A type this engine does not know is reported, not silently
                // dropped: the kind NAMES it, so a typo would otherwise read as
                // a perk DE never wrote.
                return Some(EvoEffect::Inert(format!("stacking multishot on {name} status")));
            };
            EvoEffect::StackingMultishotOnStatus {
                status,
                per_stack: f(v, "per_stack").unwrap_or(0.0),
                max_stacks: v.get("max_stacks").and_then(Value::as_u64).unwrap_or(1) as u32,
                // Two spellings in the roster, both meaning seconds.
                duration: f(v, "duration").or_else(|| f(v, "duration_seconds")).unwrap_or(0.0),
            }
        }
        "on_headshot_fire_rate" => EvoEffect::StackingFireRateOnHeadshot {
            per_stack: f(v, "per_stack").unwrap_or(0.0),
            max_stacks: v.get("max_stacks").and_then(Value::as_u64).unwrap_or(1) as u32,
            duration: f(v, "duration").unwrap_or(0.0),
            // Default 1.0 so a perk that does NOT roll reads as certain rather
            // than as never firing.
            chance: f(v, "chance").unwrap_or(1.0),
            // The Galvanized family unless the card says otherwise — the same
            // default and the same word every other stacking buff here uses.
            decay: crate::model::BuffDecay::from_id(v.get("decay").and_then(Value::as_str)),
        },
        "crit_multiplier_below_crit_chance" => EvoEffect::CritMultiplierBelowCritChance {
            value: f(v, "value").unwrap_or(0.0),
            below: f(v, "below_crit_chance").unwrap_or(0.0),
        },
        "flat_crit_chance_after_mods" => {
            EvoEffect::PostModCritChance(f(v, "value").unwrap_or(0.0))
        }
        "flat_status_chance_after_mods" => {
            EvoEffect::PostModStatusChance(f(v, "value").unwrap_or(0.0))
        }
        "headshot_damage" => EvoEffect::HeadshotDamage(f(v, "value").unwrap_or(0.0)),
        "chance_damage_on_noncrit" => EvoEffect::ChanceDamageOnNoncrit {
            chance: f(v, "chance").unwrap_or(0.0),
            value: f(v, "value").unwrap_or(0.0),
        },
        "incarnon_charge_rate" => EvoEffect::IncarnonChargeRate(f(v, "value").unwrap_or(0.0)),
        "stacking_damage_on_plain_hit" => EvoEffect::StackingDamageOnPlainHit {
            per_stack: f(v, "per_stack").unwrap_or(0.0),
            max_stacks: v.get("max_stacks").and_then(Value::as_u64).unwrap_or(1) as u32,
            duration: f(v, "duration").unwrap_or(0.0),
        },
        "on_headshot_reload_speed" => EvoEffect::StackingReloadSpeedOnHeadshot {
            per_stack: f(v, "per_stack").unwrap_or(0.0),
            max_stacks: v.get("max_stacks").and_then(Value::as_u64).unwrap_or(1) as u32,
            duration: f(v, "duration").unwrap_or(0.0),
        },
        "unlocks_weapon" => EvoEffect::UnlocksForm(
            v.get("weapon")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
        ),
        // A QUALIFIER, not an effect: "Stacks up to 4x" caps the bonus above
        // it. See `EvoEffect::Qualifier`.
        other if other.starts_with("unmodelled_stacks_up_to") => {
            EvoEffect::Qualifier(other.to_string())
        }
        other => EvoEffect::Inert(other.to_string()),
    })
}

/// `condition: "sprint_speed >= 1.2"`, as a number — 0 when the card states no
/// speed. Kept for the two kinds that spell their gate this way.
pub(super) fn sprint_condition(v: &Value) -> f64 {
    match tenno_condition(v) {
        Some(crate::model::TennoCondition::SprintAtLeast(x)) => x,
        _ => 0.0,
    }
}

/// The `condition:` a perk asks of the player. An unknown word is `None`, which
/// the caller turns into an inert effect rather than a silently ungated grant.
pub(super) fn tenno_condition(v: &Value) -> Option<crate::model::TennoCondition> {
    v.get("condition").and_then(Value::as_str).and_then(crate::model::TennoCondition::from_id)
}
