use super::*;
use crate::rules::damage::quantize_base_crit_damage;
use crate::rules::critical::CriticalInputs;
use crate::rules::upgrades::{relative_for, stacking_add, UpgradeType};

/// HOW MUCH BIGGER A SLAM IS FOR HAVING BEEN DROPPED FROM HEIGHT.
///
/// *"Slam radius is determined from the height at which the slam attack is
/// used, with the radius scaling up to 150% of the listed value, achieved by
/// slamming from a height of at least 15 meters"* (wiki, Melee).
///
/// A SLAM MODE'S LOOP IS `climb -> slam -> recover`, and the climb is the
/// player's own time — the same freedom [`crate::fight::heavy_cycle_seconds`]
/// spends on the combo counter — so it reaches the 15 m that sentence names.
/// The climb itself is not charged, which is the model's declared gap.
///
/// IT PAYS A COMBO'S TRAILING SLAM NOTHING: that one is swung on the ground at
/// the end of a ground combo, which is why this multiplies the attack's own
/// `radial` and not every explosion whose epicentre is the wielder.
pub(super) const SLAM_HEIGHT_RADIUS_SCALE: f64 = 1.5;

/// Resolve a mod set in slot order against a weapon base.
/// Resolve a build for the NEUTRAL Tenno (`data/tenno/default.yaml`): aiming,
/// no frame chosen, no ability running. The panel's and the optimizer's
/// default view, and the historical behaviour of every caller.
pub fn resolve(base: &WeaponBase, mods: &[&ModDef], policy: StackPolicy) -> ResolvedPanel {
    resolve_for(base, mods, policy, crate::data::tenno::default_tenno())
}

/// Resolve a build for a GIVEN Tenno — the fight's second actor. Every
/// `condition:` a mod card states is a question about this player: aiming,
/// invisible, airborne. A gated effect whose condition is false is absent from
/// the static buckets AND from the emergent specs handed to the sim, so the
/// buff never arms rather than arming and contributing zero.
pub fn resolve_for(
    base: &WeaponBase,
    mods: &[&ModDef],
    policy: StackPolicy,
    tenno: &crate::data::tenno::Tenno,
) -> ResolvedPanel {
    let additional_projectile = base.additional_projectile.as_ref().map(|additional| {
        Box::new(resolve_for(additional, mods, policy, tenno))
    });
    // A GATED FLAT BASE-DAMAGE ADD IS A CHANGE TO THE WEAPON, folded BEFORE
    // anything reads the panel: Haven Foray's "With Overshields: Increase Base
    // Damage by +40" makes the same weapon a plain "+40" would. The only gated
    // grant that cannot be a term added later, since the other four join a
    // bucket and this moves the number every bucket multiplies.
    // A FORM THAT CANNOT ZOOM CANNOT BE AIMING. The wiki's word for aiming IS
    // "Zoom", and DE settled the consequence in a patch note about Mesa's
    // Regulators: the buffs "never actually applied due to the 'on aim'
    // criteria not being fulfilled". Answered HERE because it is per FORM — the
    // Vasto aims and its Incarnon form does not.
    //
    // A SPRINT GATE READS THE MOD ON THE GUN, which is why the Tenno is
    // adjusted before any gate is asked. VERBATIM, from the Notes cell of both
    // Swift Punishment and Deadly Pace: *"Equipping Amalgam Serration will
    // allow any Warframe to reach the threshold."*
    //
    // Its "+25% Sprint Speed" is a WARFRAME stat the weapon carries. The
    // roster's sprint figures are UNMODDED and the slowest frame is 0.9, so
    // 0.9 x 1.25 = 1.125 clears the 1.1 those perks require and not the 1.2
    // their cards print. Sprint mods are a share of the BASE, added together.
    let mut adjusted: Option<crate::data::tenno::Tenno> = None;
    let sprint_bonus: f64 = mods
        .iter()
        .flat_map(|m| m.effects.iter())
        .filter_map(|e| match e {
            ModEffect::Indirect(IndirectStat::SprintSpeed, v) => Some(*v),
            _ => None,
        })
        .sum();
    if sprint_bonus > 0.0 {
        let mut t = tenno.clone();
        t.sprint *= 1.0 + sprint_bonus;
        adjusted = Some(t);
    }
    if base.cannot_zoom && tenno.state.aiming {
        let mut t = adjusted.take().unwrap_or_else(|| tenno.clone());
        t.state.aiming = false;
        adjusted = Some(t);
    }
    // …AND A FORM ENTERED BY AIMING IS AIMING, whatever the scenario says: the
    // burst and the lock-on fire only from the sights (FormKind::Aimed).
    if base.form == crate::model::FormKind::Aimed && !tenno.state.aiming {
        let mut t = adjusted.take().unwrap_or_else(|| tenno.clone());
        t.state.aiming = true;
        adjusted = Some(t);
    }
    let tenno = adjusted.as_ref().unwrap_or(tenno);
    let open_flat = || {
        base.gated
            .iter()
            .filter(|t| t.grant == GatedGrant::FlatBaseDamage && t.gate.holds(tenno))
    };
    let gated_flat: f64 = open_flat().map(|t| t.value).sum();
    // …AND HOW MUCH OF IT THE GunCO TERM'S BASE GROWS BY, which is the perk's
    // own answer carried on the term. Two sums, for the reason `apply` keeps
    // two: a build can hold one gated add that feeds and one that does not.
    let gated_into_co: f64 = open_flat().map(|t| t.into_co).sum();
    // …AND THE SAME QUESTION FOR THE MAGAZINE. Folded into the BASE here rather
    // than into the modded size below, so a gated +14 and a plain +14 are the
    // same weapon everywhere the magazine is read — the mods multiply it, the
    // by-shell reload counts it, and a charged form's ammo ratio has it in both
    // halves of its fraction.
    //
    // "Increased Base Magazine Capacity does not affect Incarnon Form" (Lone
    // Gun, Extended Volley): the same `incarnon.is_none()` guard `apply` puts
    // on the ungated spelling, kept here because this add cannot happen there —
    // `apply` never sees a Tenno.
    let gated_mag: f64 = if base.gauge_form.is_none_or(|f| f.single_shot) {
        base.gated
            .iter()
            .filter(|t| t.grant == GatedGrant::FlatBaseMagazine && t.gate.holds(tenno))
            .map(|t| t.value)
            .sum()
    } else {
        0.0
    };
    let owned;
    // AN EXALTED WEAPON IS SUMMONED BY AN ABILITY, so the wielder's strength is
    // a property of the WEAPON here rather than a buff on top of it: it scales
    // the base first, and the gated add below lands on the scaled one, which is
    // the order the game states (the page's numbers ARE the ability at 100%).
    let exalted_additive_mult = if base.exalted {
        base.bespoke.as_deref().and_then(|b| b.exalted_additive_damage_multiplier)
    } else {
        None
    };
    let summon_strength = tenno.exalted_strength(base.summoned_by.or(base.exalted.then_some(base.weapon_id)));
    let strength = if base.exalted && exalted_additive_mult.is_none() { summon_strength } else { 1.0 };
    // THE FIGHT'S FLAT BASE DAMAGE (the Extra stats grid), in the same order
    // a gated add takes: on the base after strength, each half saying whether
    // the CO base reads it.
    let fight_flat = tenno.bonuses.flat_base_damage.max(0.0);
    let fight_flat_co = tenno.bonuses.flat_base_damage_co.max(0.0);
    let sig_flat_sc = base
        .bespoke
        .as_deref()
        .and_then(|bs| bs.signature.as_ref())
        .filter(|s| s.matches(&tenno.id))
        .map_or(0.0, |s| s.flat_base_status_chance);
    let zoom = if tenno.state.aiming { base.zoom_level(tenno.state.scope_zoom) } else { crate::model::ZoomLevel::default() };
    let has_scoped_attack = base.scope.iter().any(|level| level.attack.is_some());
    let grenade_payload = mods.iter().flat_map(|m| &m.effects).find_map(|e| match e {
        ModEffect::GrenadePayload(rule) => Some(*rule),
        _ => None,
    });
    let piercing_discharge = base.form == crate::model::FormKind::Charged
        && mods
            .iter()
            .flat_map(|m| &m.effects)
            .any(|e| matches!(e, ModEffect::DischargeRecharge(_)));
    let base = if piercing_discharge
        || grenade_payload.is_some()
        || has_scoped_attack
        || gated_flat > 0.0
        || gated_mag > 0.0
        || strength != 1.0
        || fight_flat > 0.0
        || fight_flat_co > 0.0
        || sig_flat_sc > 0.0
    {
        let mut b = base.clone();
        if piercing_discharge {
            b.radial = None;
            b.infinite_body_punch_through = true;
        }
        if let Some(rule) = grenade_payload {
            let spec = b.bespoke.get_or_insert_with(Default::default);
            spec.grenade_payload = Some(rule);
            spec.airborne_detonation = true;
            match rule {
                crate::model::GrenadePayload::Napalm => {
                    b.base_vector = DamageVector::new().with(DamageType::Heat, 325.);
                    b.co_base = 325.;
                    b.projectile_speed_mps = Some(30.);
                    if let Some(rad) = &mut b.radial {
                        rad.base_vector = b.base_vector;
                        rad.co_base = 325.;
                        rad.on_direct_hit = true;
                    }
                }
                crate::model::GrenadePayload::Tether { .. } => {
                    if let Some(rad) = &mut b.radial {
                        rad.falloff_reduction = 0.5;
                    }
                }
            }
        }
        if has_scoped_attack {
            let profile = zoom.attack.unwrap_or_default();
            b.scale_base_damage(1.0 + profile.damage_bonus);
            b.base_fire_rate *= 1.0 + profile.fire_rate_bonus;
            b.punch_through_m += profile.punch_through_m;
            if profile.blast_radius_m == 0.0 {
                b.radial = None;
            } else if let Some(radial) = b.radial.as_mut() {
                radial.radius_m = profile.blast_radius_m;
            }
        }
        b.scale_base_damage(strength);
        if gated_flat > 0.0 {
            // A GATED FLAT ADD ASKS THE SAME QUESTION THE UNGATED ONE DOES,
            // and Guardian's Might is why it must: one card, +20 unconditional
            // and +74 with overshields, and answering the two halves
            // differently made the perk's own gate move the CO base
            // (MEASUREMENTS M83).
            b.add_flat_base_damage(gated_flat, gated_into_co);
        }
        b.add_flat_base_damage(fight_flat_co, fight_flat_co);
        b.add_flat_base_damage(fight_flat, 0.0);
        b.magazine_size += gated_mag;
        b.base_status_chance += sig_flat_sc;
        owned = b;
        &owned
    } else {
        base
    };
    // THE FIGHT'S OWN BONUSES SEED THE BUCKETS, before a single mod is read —
    // which is the whole of what "the effect equals stuffing in another mod"
    // means. They are ADDITIVE with the mods by
    // construction, because they are in the same variable, so nothing
    // downstream had to learn the concept: every bucket's arithmetic, every
    // lock, every panel row and the optimizer's own scoring treat them as one
    // more card in the build.
    //
    // A LOCK STILL WINS. `locks("multishot")` zeroes the bucket further down,
    // and a fight bonus is in it — which is right: "set to its default ignoring
    // other bonuses" does not make an exception for where the bonus came from.
    let fb = &tenno.bonuses;
    let universal_base_damage = if base.universal_damage_mods_apply { fb.base_damage } else { 0.0 };
    // …AND THE ARCHON SHARDS, which land in the SAME buckets a mod of that stat
    // feeds (chance, status chance, Melee Critical Damage); `unmodelled_reason`
    // names why any other pays nothing. Added into
    // `fb`'s own terms rather than beside them, so every lock, every panel line
    // and the optimizer's scoring treat a socket as one more card.
    let shards = tenno.shard_bonuses(base.slot);
    let (mut base_damage, mut multishot, mut cc, mut cd, mut sc, mut fr, mut status_damage) = (
        // THE AMP AURAS JOIN THIS BUCKET, which is where their own page puts
        // them: "Rifle Amp adds to the base damage as Serration and Heavy
        // Caliber do", with the formula spelled out —
        // `Base x (1 + Serration + Heavy Caliber + Rifle Amp)`. So the amps are
        // worth LESS the more Serration is already in the sum, which is the
        // whole reason a reader wants to see them in it rather than as a final
        // multiplier.
        // …AND A MELEE GENESIS, for the same reason and in the same bucket: the
        // Magistar Incarnon Form's `+100% Melee Damage` is a bracket term
        // beside Pressure Point, so it is worth less the more Pressure Point is
        // already in the sum. That is the whole difference from a gun Genesis's
        // `+14 Base Damage`, which is added to the weapon's own number.
        universal_base_damage
            + tenno.aura_damage_bonus(base.class, base.mod_pools)
            + base.evo_base_damage_bonus
            + exalted_additive_mult.map_or(0.0, |m| m * summon_strength - 1.0),
        fb.multishot,
        fb.crit_chance + shards.crit_chance,
        fb.crit_damage + shards.crit_damage,
        fb.status_chance + shards.status_chance + tenno.aura_status_chance_bonus(base.class, base.mod_pools),
        // NOT doubled by `fire_rate_mod_multiplier`: the bow x2 is printed on
        // the CARD of a fire-rate mod, and a fight bonus has no card.
        fb.fire_rate,
        fb.status_damage,
    );
    // THE SCOPE'S OWN CRIT, and it joins the ordinary buckets. Most snipers'
    // zoom grants a critical CHANCE or MULTIPLIER rather than headshot damage
    // (the Lanka +50% chance at 8x, the Rubico family +50% multiplier), and
    // "these zoom buffs ... generally stack additively with similar buffs from
    // mods" (wiki `Sniper Rifle`) — so they are bucket terms, not their own
    // factor. Added HERE, above the lock site, so a mod that pins crit chance
    // wipes this too: "set to its default ignoring other bonuses" does not make
    // an exception for where the bonus came from.
    // THE LEVEL THE TENNO IS ON, and nothing at all from the hip.
    cc += zoom.crit_chance;
    cd += zoom.crit_multiplier;
    // …and the Lanka's, which is NOT a bucket term. Its bonus is "a flat
    // +20/30/50 critical chance, applied after mods", so it lands on the
    // post-mod layer beside the other flat grants rather than being multiplied
    // by the weapon's unmodded 25%.
    // THE FIGHT'S FLAT CRIT CHANCE joins the same post-mod layer: an ability's
    // "+X% critical chance" is percentage points, never scaled by the base.
    let post_mod_cc_extra = zoom.crit_chance_post_mod + fb.flat_crit_chance;
    // RELOAD STARTS AT THE EVOLUTION'S BONUS, not at zero. Rapid Reinforcement
    // and its family feed the SAME additive bucket the mods do — one bucket, so
    // an evolution's +60% and Primed Fast Hands' +55% sum rather than
    // multiplying, which is the shape every other shared stat here has.
    let mut rl = base.evo_reload_bonus + fb.reload_speed;
    // Magazine-capacity and status-duration additive buckets.
    let mut mag = fb.magazine + base.evo_magazine_capacity_bonus;
    let mut sdur = fb.status_duration + base.evo_status_duration_bonus;
    let mut stacked_spread: Option<(&'static str, f64)> = None;
    // Sentient Surge's three, carried to the sim rather than spent here: all
    // three depend on fight state (how many tendrils are up, whether anything
    // died) that the panel cannot know.
    let (mut per_tendril_cc, mut per_tendril_sc, mut mag_refill) = (0.0, 0.0, 0.0);
    // A syndicate augment's radial, resolved from the six-effect table.
    let mut syndicate_radial = base.bespoke.as_ref().and_then(|b| b.innate_syndicate.as_deref())
        .and_then(crate::data::syndicates::get).copied();
    // Blast RANGE bucket (Firestorm / Fulmination): + the sum, of base radius.
    let mut br = 0.0;
    let mut weapon_life_steal = 0.0;
    let mut base_damage_if_no_enemy_within = Vec::new();
    let mut base_damage_beyond_target_range = Vec::new();
    let mut flat_base_magazine = 0.0;
    let mut post_mod_status_chance = 0.0;
    let mut headshot_damage = 0.0;
    // Hunter Munitions: its own bucket, because its roll is its own.
    let mut slash_on_crit = 0.0;
    // Unconditional weapon-level CO (Carnage Reign) seeds the static rate.
    // …AND THE HALF THAT ASKS ABOUT THE PLAYER. "With Sprint Speed 1.2 or
    // Higher" is a question about who is carrying the gun, so it is answered
    // here rather than in `apply`, which never sees a Tenno. The neutral player
    // sprints at 0.9 — the slowest frame — so a perk gated on speed pays
    // nothing until someone says which frame is holding it.
    // …AND THE HALF THAT ASKS ABOUT THE PLAYER, summed once for every bracket.
    // The neutral Tenno opens none of these gates, so a build that does not say
    // which frame is holding the gun pays nothing for them — which is the
    // honest default and the same rule every other Tenno field here follows.
    let gate = |g: GatedGrant| -> f64 {
        base.gated
            .iter()
            .filter(|t| t.grant == g && (t.gate.holds(tenno) ||
                (matches!(t.gate, crate::model::TennoCondition::MeleeEquipped) && base.slot == "melee" && tenno.state.solo_weapon)))
            .map(|t| t.value)
            .sum()
    };
    let mut ammo_efficiency = gate(GatedGrant::AmmoEfficiency);
    br += gate(GatedGrant::BlastRadius);
    let mut co = base.innate_co_per_type + gate(GatedGrant::ConditionOverload);
    let (mut co_stack, mut multishot_stack): (Option<StackSpec>, Option<StackSpec>) = (None, None);
    let mut crit_chance_on_headshot: Option<TimedBuff> = None;
    // LEADED GAS' window — an element and a status bonus a weak point turns on.
    let mut on_weakpoint: Option<crate::model::WeakpointBuff> = None;
    let mut crit_chance_stack: Option<StackSpec> = None;
    // …and the weak-point crit bucket starts at the EVOLUTION's, not at zero,
    // because the card says it is additive with the mods that write here.
    let mut consecutive_hit: Option<(f64, u32, f64)> = None;
    let mut consecutive_throw_damage = None;
    // A THROWN GLAIVE'S BOUNCE CARDS — docs/MELEE.md §10.
    let mut bounce_delta = 0.0f64;
    let mut explode_on_bounce = 0.0f64;
    let mut bounce_blast_radius_m = 0.0f64;
    // SYNTH CHARGE. Summed, though only one such mod exists — a bucket of one
    // is still a bucket, and a second card would otherwise silently replace the
    // first.
    let mut last_round_damage = 0.0f64;
    let mut grenade_crit_per_kill: Option<(f64, f64)> = None;
    let mut grenade_crit_loss = 0.0f64;
    let mut first_round_damage = 0.0f64;
    // STACKING BUFFS THE MODS GRANT — see `ModEffect::GrantsStackingBuff`.
    // They join the weapon's own list below rather than replacing anything, so
    // a build can carry a perk's buff and a mod's at once.
    // THE WIELDER'S ARCANES THAT ARM A BUFF ON THIS SLOT (Arcane Fury) run as
    // a mod's buff does: the same trigger, grant and clock.
    let mut mod_buffs: Vec<StackingBuff> =
        tenno.weapon_buffs.iter().filter(|w| w.slot == base.slot).map(|w| w.buff).collect();
    // Degrees of cone added AFTER the accuracy divisor — see
    // `ModEffect::AddedSpread`.
    let mut added_spread = 0.0f64;
    let (mut wp_dmg, mut wp_cc) = (0.0, base.evo_weakpoint_crit_chance_relative);
    let mut crit_damage_on_kill: Option<TimedBuff> = None;
    let mut fire_rate_on_reload: Option<TimedBuff> = None;
    let mut base_damage_on_reload: Option<TimedBuff> = None;
    let mut base_damage_on_eximus_weakpoint: Option<TimedBuff> = None;
    let mut crit_chance_per_hit: Option<CritPerHit> = None;
    // MELEE COMBO. Four buckets and one clock — all zero on every gun, which is
    // what keeps this function's answer unchanged for them.
    let mut cc_per_combo = 0.0f64;
    // The `(x2 for Heavy Attacks)` cards' second copy, for an explosion that IS
    // a heavy attack on a form that is not (a detonated glaive).
    let mut cc_heavy_again = 0.0f64;
    let mut sc_per_combo = 0.0f64;
    // AN EVOLUTION'S COMBO TERMS JOIN THE MODS' BUCKETS, the same sums.
    let mut combo_duration_add =
        base.evo_melee_combo_duration + tenno.aura_melee_combo_duration_bonus(base.class, base.mod_pools);
    let mut initial_combo = tenno.aura_initial_combo_bonus(base.class, base.mod_pools);
    let mut heavy_efficiency = base.evo_heavy_attack_efficiency + gate(GatedGrant::HeavyAttackEfficiency);
    let mut combo_duration_mult = 1.0f64;
    let use_air_combo = (tenno.state.airborne || tenno.state.aim_gliding)
        && matches!(base.form, crate::model::FormKind::Neutral | crate::model::FormKind::Forward | crate::model::FormKind::Block | crate::model::FormKind::BlockForward)
        && !base.aerial_script.is_empty();
    let mut melee_range_add = if use_air_combo { base.melee_perks.aerial_reach } else { 0.0 };
    let mut additional_targets = 0.0f64;
    let mut target_preference = None;
    let mut overguard_damage_bonus = 0.0;
    let mut extra_forced_procs = Vec::new();
    let mut mod_knockdown_on_contact = false;
    let mut slam_pull_radius_m = 0.0f64;
    let mut slam_damage = 0.0f64;
    let mut heavy_damage = 0.0f64;
    let mut combo_count_chance = base.evo_combo_count_chance + gate(GatedGrant::ComboCountChance);
    let mut combo_count_chance_on_lifted = 0.0f64;
    let mut combo_gain_chance = 0.0f64;
    let mut base_armor_strip_on_impact = 0.0;
    let mut status_vulnerability_on_heated_hit = 0.0;
    let mut heavy_random_status_at_combo = 0.0;
    let mut combo_chance_on_bleed = 0.0;
    let mut blocked_damage_storage = 0.0;
    let mut blocking_ally_transfer = 0.0;
    let mut ally_transfer_radius = 0.0;
    let mut gore_chance = tenno.carried_gore_chance;
    let mut heavy_teleport_range = 0.0;
    let mut strain_infection_crit_damage_per_cyst = 0.0;
    let mut ground_finisher_damage = base.evo_finisher_damage + gate(GatedGrant::GroundFinisherDamage);
    let mut heavy_shock_fraction = 0.0;
    let mut status_chance_on_lifted = 0.0f64;
    let mut windup_speed = tenno.aura_heavy_windup_speed_bonus(base.class, base.mod_pools);
    // TENNOKAI: off until a card says otherwise, and every knob a sum.
    let mut tk = Tennokai::default();
    // Seconds a mod adds to the sniper combo's decay window (Harkonar Scope).
    let mut combo_seconds_bonus = 0.0f64;
    // Assembled from the card's three columns; `seen` is what tells "no augment"
    // from "an augment whose radius happens to be zero".
    let mut acid = AcidShells { single_pulse: false, blast_and_stagger: false, flat_damage: 0.0, flat_element: DamageType::Corrosive, health_fraction: 0.0, radius_m: 0.0 };
    let mut acid_seen = false;
    let mut requires_ground_finisher = false;
    let mut attached_radius_m = None;
    let mut aimed_damage = 0.0;
    let mut radial_sc_bonus = 0.0f64;
    let mut volatile_variant_instant_barb = false;
    let mut ss_damage = 0.0f64;
    let mut ss_vortex_chance = 0.0f64;
    let mut ss_seen = false;
    let mut bursting_mass: Option<(f64, f64)> = None;
    let overshield_damage: f64 = base.gated.iter().filter(|g|
        g.grant == GatedGrant::FlatBaseDamage && g.gate == crate::model::TennoCondition::Overshields
    ).map(|g| g.value).sum();
    let mut bespoke = base.bespoke.clone();
    let mut ricochet = base.ricochet;
    let mut ammo_only_on_hit = base.consume_ammo_only_on_hit;
    let mut sticky_grenade_chance = if bespoke.as_ref().is_some_and(|b| b.sticky_mine) { 1.0 } else { 0.0 };
    let mut impact_explosion_spec: Option<(f64, f64, f64, f64, bool)> = None;
    // CARRIED, NOT SPENT — the mods that scale off the PLAYER. Folded in
    // `resolve_for`, which has the Tenno, the same way `base.gated` is.
    let mut tenno_scaled: Vec<TennoScaledTerm> = base.tenno_scaled.clone();
    // A field a MOD leaves on a weapon that has none (Nightwatch Napalm), with
    // the share of the blast AREA it covers.
    let mut granted_lingering: Option<&'static LingeringBase> = None;
    let mut granted_area_fraction = 1.0f64;
    // READY RETALIATION arrives on the BASE (an evolution wrote it there),
    // unlike the two above which arrive from mods — so the policy split is
    // here rather than in the mod loop.
    //
    // AssumedMax spends it into the RELOAD BUCKET, which is what the panel and
    // the optimizer's ranking read — a panel is a statement about a reload, and
    // in this arena every reload is from empty. Emergent hands it to the sim,
    // which applies it to each reload and to nothing else: a transmute
    // animation is scaled by the same bucket and is NOT a reload, so folding it
    // into `rl` there would have sped up an animation this perk never touches.
    // A sentinel's conditional never fires.
    let mut rs_on_reload = match policy {
        StackPolicy::Emergent => base.rs_on_empty_reload,
        StackPolicy::AssumedMax => {
            rl += base.rs_on_empty_reload;
            0.0
        }
        _ => 0.0,
    };
    // SEEDED FROM THE EVOLUTION, so a Genesis and a mod reach the one runtime.
    // A mod overwrites it — a build cannot hold two of these and a rule for a
    // case that cannot arise is a rule nobody can check, which is the same
    // argument `StripOnKillInRange` makes one screen down.
    let mut independent_status_proc = None;
    let mut proc_conv: Option<ProcConv> = base.evo_proc_conversion.map(|(from, to, chance)| {
        ProcConv { from, to, chance, low_rate_threshold: 0.0, low_rate_multiplier: 1.0 }
    });
    let mut elem_bonus: Vec<(DamageType, f64)> = Vec::new();
    let mut mercy_wp_dmg = 0.0f64;
    let mut puncture_max_stacks_bonus = 0usize;
    let mut weakpoint_void_proc_seconds = 0.0f64;
    let mut physical_conversion = None;
    let mut elemental_conversion = None;
    let mut post_coalesce_elements = Vec::new();
    let mut noncrit_bonus = base.noncrit_bonus;
    let mut adaptive_element = None;
    // SEEDED from the weapon, not empty: an evolution's indirect stat is a
    // property of the weapon by the time `resolve` runs (evolutions are folded
    // into `WeaponBase` first), and it shares its bucket with the mods'.
    let mut indirect: Vec<(IndirectStat, f64)> = base.indirect.clone();
    if let Some(recoil) = zoom.attack.map(|p| p.recoil_reduction).filter(|v| *v != 0.0) {
        indirect.push((IndirectStat::Recoil, recoil));
    }
    // …plus any the PLAYER's state opens. Same bucket the mods and the
    // unconditional evolutions feed, so it sums rather than multiplying.
    {
        let ps = gate(GatedGrant::ProjectileSpeed);
        if ps != 0.0 {
            match indirect.iter_mut().find(|(s, _)| *s == IndirectStat::ProjectileSpeed) {
                Some((_, v)) => *v += ps,
                None => indirect.push((IndirectStat::ProjectileSpeed, ps)),
            }
        }
        let acc = gate(GatedGrant::Accuracy);
        if acc != 0.0 {
            match indirect.iter_mut().find(|(s, _)| *s == IndirectStat::Accuracy) {
                Some((_, v)) => *v += acc,
                None => indirect.push((IndirectStat::Accuracy, acc)),
            }
        }
    }
    // Charge-rate bonuses, summed apart from fire rate: both shorten the draw,
    // only fire rate also raises an uncharged form's cadence.
    let mut cr = 0.0f64;
    // JAHU CANTICLE's strip, `(fraction, radius_m)` — see
    // `ModEffect::StripOnKillInRange`.
    let mut strip_on_kill_in_range: Option<(f64, f64)> = None;
    // THE INVOCATIONS' contributions to the FIGHT's own knobs.
    let (mut ability_strength_bonus, mut ability_duration_bonus) = (0.0f64, 0.0f64);
    let mut faction_bonus: Vec<(Faction, f64)> = Vec::new();
    // Physical (IPS) bonuses, per type — scale the base of that physical type.
    let mut phys_bonus: Vec<(DamageType, f64)> = Vec::new();
    // Stats LOCKED from modding by an equipped mod (Pistol Acuity → multishot,
    // Semi-Pistol Cannonade → fire_rate). Their bucket is zeroed after the loop.
    let mut disabled: Vec<&str> = Vec::new();
    // PACED BY CASTING: the weapon's attack speed is held at its base like an
    // Acuity's stat, and Casting Speed fills the bucket after the locks.
    if base.paced_by_casting {
        disabled.push("fire_rate");
    }
    if !base.takes_multishot {
        disabled.push("multishot");
    }

    for m in mods {
        // `requires`: a mod whose required weapon trait is absent is INERT here
        // (calc-layer, not an equip block) — skip all of its effects/locks.
        if let Some(req) = m.requires {
            if !base.traits.contains(&req) {
                continue;
            }
        }
        for &d in &m.disables {
            if !disabled.contains(&d) {
                disabled.push(d);
            }
        }
        // …AND A SET THAT ENHANCES ITS OWN MEMBERS scales what this one grants.
        // Completion, not per member: the Sacrificial pair is worth 25% more
        // EACH once both are in, and one alone is worth its face.
        let self_scale = crate::data::mod_sets::self_scale_for(m, mods);
        for e in &m.effects {
            let boosted;
            let e = if self_scale > 1.0 {
                boosted = e.scaled(self_scale);
                boosted.as_ref().unwrap_or(e)
            } else {
                e
            };
            // Unwrap the player gates HERE so no arm below has to know about
            // them: a gated effect either becomes its inner effect or vanishes.
            // `aiming` is the older, bare form of the same idea; the Tenno one
            // asks the player's state instead of a threaded bool.
            let e: &ModEffect = match e {
                ModEffect::WhileTenno(c, inner) if c.holds(tenno) => inner,
                ModEffect::WhileTenno(..) => continue,
                other => other,
            };
            match *e {
                ModEffect::WhileTenno(..) => {
                    unreachable!("unwrapped above")
                }
                // DOUBLE TAP does not join a bucket — it carries its own
                // multiplier to the sim, which is the whole point of the card's
                // "multiplicatively stacks with damage bonuses like Serration".
                ModEffect::AddedSpread { degrees, weapons } => {
                    if weapons.is_empty()
                        || weapons.iter().any(|&w| w == base.weapon_id || w == base.group_id)
                    {
                        let owner = m.effects.iter().find_map(|effect| match effect {
                            ModEffect::GrantsStackingBuff(b) => Some(b.id),
                            _ => None,
                        });
                        if let Some(id) = owner {
                            let entry = stacked_spread.get_or_insert((id, 0.0));
                            assert_eq!(entry.0, id, "multiple independent spread buffs");
                            entry.1 += degrees;
                        } else {
                            added_spread += degrees;
                        }
                    }
                }
                ModEffect::GrantsStackingBuff(mut b) => {
                    if b.trigger == crate::model::BuffTrigger::PrimaryWeakpoint {
                        if base.form != crate::model::FormKind::Base {
                            continue;
                        }
                        b.trigger = crate::model::BuffTrigger::Headshot;
                    }
                    if matches!(b.grant, BuffGrant::ProjectileSpeed | BuffGrant::BeamRangePercent) {
                        match policy {
                            StackPolicy::AssumedMax => {
                                let stat = if b.grant == BuffGrant::ProjectileSpeed {
                                    IndirectStat::ProjectileSpeed
                                } else {
                                    IndirectStat::BeamRangePercent
                                };
                                let v = b.per_stack * f64::from(b.max_stacks);
                                if let Some(x) = indirect.iter_mut().find(|(s, _)| *s == stat) {
                                    x.1 += v;
                                } else {
                                    indirect.push((stat, v));
                                }
                            }
                            StackPolicy::Emergent => mod_buffs.push(b),
                            StackPolicy::BaseOnly => {}
                        }
                        continue;
                    }
                    mod_buffs.push(b);
                }
                ModEffect::LastRoundDamage(v) => last_round_damage += v,
                ModEffect::CritPerKill(v, cap) => grenade_crit_per_kill = Some((v, cap)),
                ModEffect::CritLossPerLonelyThrow(v) => grenade_crit_loss += v,
                // THE CHAMBERS SUM, which is the wiki's own "stacks additively
                // with … for up to 140% bonus damage" — one factor, two cards.
                ModEffect::FirstRoundDamage(v) => first_round_damage += v,
                ModEffect::ConsecutiveHitDamage { per_stack, max_stacks, duration } => {
                    consecutive_hit = Some((per_stack, max_stacks, duration));
                }
                // ON A THROW FORM ALONE: the card sits in the glaive's pool, and
                // a swing is not a throw.
                ModEffect::ConsecutiveThrowDamage { per_stack, max_stacks } => {
                    if base.form.is_throw() || (base.slot == "sentinel" && base.mod_pools.contains(&"glaive")) {
                        consecutive_throw_damage = Some((per_stack, max_stacks));
                    }
                }
                ModEffect::BounceCount(v) => bounce_delta += v,
                ModEffect::ExplodeOnBounce(v) => explode_on_bounce += v,
                ModEffect::BounceBlastRadius(v) => bounce_blast_radius_m += v,
                ModEffect::DischargeBank { cap, radius, rpm } => {
                    bespoke.get_or_insert_with(Default::default).discharge_bank = Some((cap, radius, 60. / rpm));
                }
                // CARRIED, NOT SPENT — the player is not here. It is folded in
                // `resolve_for`, which has the Tenno, exactly as `gated` is.
                ModEffect::TennoScaled { stat, above, unit, per_unit, cap, grant } => {
                    tenno_scaled.push(TennoScaledTerm { stat, above, unit, per_unit, cap, grant });
                }
                ModEffect::AimedShotDamage(v) => aimed_damage = stacking_add(aimed_damage, v),
                ModEffect::DischargeDamage(v) => {
                    if base.form == crate::model::FormKind::Charged {
                        base_damage = stacking_add(base_damage, v);
                    }
                }
                ModEffect::BaseDamage(v) => base_damage = stacking_add(base_damage, v),
                ModEffect::BaseDamageIfNoEnemyWithin { bonus, metres } => {
                    base_damage_if_no_enemy_within.push((bonus, metres));
                }
                ModEffect::BaseDamageBeyondTargetRange { bonus, metres } => {
                    base_damage_beyond_target_range.push((bonus, metres));
                }
                ModEffect::Multishot(v) => multishot = stacking_add(multishot, v),
                ModEffect::CritChance(v) => cc = stacking_add(cc, v),
                // The per-tendril halves do NOT join `cc`/`sc` here: their
                // size depends on how many tendrils are up, which is a fact
                // about the fight and not about the build. They travel to the
                // sim as rates and are spent there, the same way an on-reload
                // buff is.
                ModEffect::PerTendril { crit_chance, status_chance } => {
                    per_tendril_cc += crit_chance;
                    per_tendril_sc += status_chance;
                }
                // HATA-SATYA. Same split as the tendrils above and for the
                // same reason — how many hits are in the pile is a fact about
                // the fight — except that the panel HAS an honest maximum to
                // show, because the card publishes one (500%). Assumed-max is
                // that number itself rather than a stack count times a rate:
                // the ceiling is what DE published and the arithmetic under it
                // is ours.
                ModEffect::CritChancePerHit(c) => match policy {
                    StackPolicy::AssumedMax => cc += c.max_bonus,
                    StackPolicy::Emergent => crit_chance_per_hit = Some(c),
                    StackPolicy::BaseOnly => {} // sentinel: conditional never fires
                },
                // THE FOUR MELEE COMBO BUCKETS. Each is a plain sum: the wiki
                // writes Blood Rush and Weeping Wounds INSIDE the same bracket
                // as Point Strike and Rime Rounds, heavy efficiency "stacks
                // additively", and combo duration is seconds added to seconds.
                ModEffect::CritChancePerCombo(v) => cc_per_combo += v,
                ModEffect::StatusChancePerCombo(v) => sc_per_combo += v,
                ModEffect::MeleeComboDuration(v) => combo_duration_add += v,
                ModEffect::InitialCombo(v) => initial_combo += v,
                ModEffect::HeavyAttackEfficiency(v) => heavy_efficiency += v,
                // MULTIPLICATIVE, so two of them compose rather than cancel —
                // which is what a relative card means and is why it is not in
                // the seconds bucket beside Body Count.
                ModEffect::MeleeComboDurationMultiplier(v) => combo_duration_mult *= 1.0 + v,
                ModEffect::MeleeRange(v) => melee_range_add += v,
                ModEffect::AdditionalTargets(v) => additional_targets += v,
                ModEffect::TargetPreference(p) => target_preference = Some(p),
                ModEffect::OverguardDamage(v) => overguard_damage_bonus += v,
                ModEffect::AdditionalForcedProcs(ty, n) => extra_forced_procs.extend(std::iter::repeat_n(ty, n as usize)),
                ModEffect::KnockdownOnContact => mod_knockdown_on_contact = true,
                ModEffect::SlamPullRadius(v) => slam_pull_radius_m = slam_pull_radius_m.max(v),
                ModEffect::SlamDamage(v) => slam_damage += v,
                ModEffect::HeavyAttackDamage(v) => heavy_damage += v,
                ModEffect::ComboCountChance(v) => combo_count_chance += v,
                ModEffect::ComboCountChanceOnLifted(v) => combo_count_chance_on_lifted += v,
                ModEffect::ComboGainChance(v) => combo_gain_chance += v,
                ModEffect::BaseArmorStripOnImpact(v) => base_armor_strip_on_impact += v,
                ModEffect::StatusVulnerabilityOnHeatedHit(v) => status_vulnerability_on_heated_hit += v,
                ModEffect::HeavyRandomStatusAtCombo(v) => heavy_random_status_at_combo += v,
                ModEffect::ComboChanceOnBleed(v) => combo_chance_on_bleed += v,
                ModEffect::EquippedSecondaryFireRate(_) | ModEffect::EquippedShotgunReload(_) => {}
                ModEffect::BlockedDamageStorage(v) => blocked_damage_storage += v,
                ModEffect::BlockingAllyTransfer(v) => blocking_ally_transfer += v,
                ModEffect::AllyTransferRadius(v) => ally_transfer_radius += v,
                ModEffect::GoreChance(v) => gore_chance += v,
                ModEffect::HeavyTeleportRange(v) => heavy_teleport_range += v,
                ModEffect::StrainInfectionCdPerCyst(v) => strain_infection_crit_damage_per_cyst += v,
                ModEffect::GroundFinisherDamage(v) => ground_finisher_damage += v,
                ModEffect::HeavyShockFraction(v) => heavy_shock_fraction += v,
                ModEffect::StatusChanceOnLifted(v) => status_chance_on_lifted += v,
                ModEffect::HeavyWindUpSpeed(v) => windup_speed += v,
                ModEffect::Tennokai {
                    enabled, chance, every_n_hits, window_seconds, damage, crit_damage,
                    status_chance, range_m, chain_seconds, damage_needs_chain, curse_resets_combo,
                    curse_heat_per_second, curse_seconds,
                } => {
                    // ONE CARD CARRIES THESE and they compose the way the rest
                    // do: the longest chain, and a term either card states.
                    tk.range_m += range_m;
                    tk.chain_seconds = tk.chain_seconds.max(chain_seconds);
                    tk.damage_needs_chain |= damage_needs_chain;
                    tk.curse_resets_combo |= curse_resets_combo;
                    tk.curse_heat_per_second = tk.curse_heat_per_second.max(curse_heat_per_second);
                    tk.curse_seconds = tk.curse_seconds.max(curse_seconds);
                    tk.enabled |= enabled;
                    tk.chance += chance;
                    // A CADENCE REPLACES THE ROLL and the SHORTEST one wins,
                    // which is the only reading that composes: two cards each
                    // promising "every N hits" cannot both be waited for.
                    if every_n_hits > 0 {
                        tk.every_n_hits = if tk.every_n_hits == 0 {
                            every_n_hits
                        } else {
                            tk.every_n_hits.min(every_n_hits)
                        };
                    }
                    tk.window_seconds = tk.window_seconds.max(window_seconds);
                    tk.damage += damage;
                    tk.crit_damage += crit_damage;
                    tk.status_chance += status_chance;
                }
                // …AND THE ONE THAT NAMES THE SLIDE. It joins the ordinary
                // relative crit bucket, but only on the form that IS a slide —
                // which is a question `resolve` can answer and the fight loop
                // would have to ask again on every swing.
                // …AND THE ONE THAT DOUBLES ON A HEAVY. The card's own words,
                // so it is the card that carries the rule — Blood Rush sits in
                // the same bracket and does not double.
                ModEffect::CritChanceHeavyDoubled(v) => {
                    cc += v;
                    cc_heavy_again += v;
                    if base.form.is_heavy() {
                        cc += v;
                    }
                }
                ModEffect::CritChanceOnSlide(v) => {
                    if base.form == crate::model::FormKind::Slide {
                        cc += v;
                    }
                }
                ModEffect::WeaponLifeSteal(v) => weapon_life_steal = stacking_add(weapon_life_steal, v),
                ModEffect::MagazineRefillOnKill(v) => mag_refill += v,
                // The card names one of six; the payload is the syndicate's.
                ModEffect::SyndicateRadial { syndicate, amount } => {
                    syndicate_radial = crate::data::syndicates::get(syndicate).copied().filter(|_| amount > 0.0).map(|mut radial| {
                        radial.affinity_to_fill /= amount;
                        radial
                    });
                }
                ModEffect::CritDamage(v) => cd = stacking_add(cd, v),
                ModEffect::StatusChance(v) => sc = stacking_add(sc, v),
                ModEffect::PostModStatusChance(v) => post_mod_status_chance += v,
                // "(x2 for Bows)" is on the CARD of every fire-rate mod, so it
                // is the mod's own bonus that doubles — penalties included
                // (Critical Delay reads −40% on a bow). Buff-granted fire rate
                // joins the bucket further down UNDOUBLED: no such card says it.
                ModEffect::FireRate(v) => fr = stacking_add(fr, v * base.fire_rate_mod_multiplier),
                // ONE CARD, so the last one wins rather than the two adding —
                // a build cannot hold two Jahus, and a rule for a case that
                // cannot arise is a rule nobody can check.
                ModEffect::StripOnKillInRange(f, r) => strip_on_kill_in_range = Some((f, r)),
                // AT THE CAP. See `ModEffect::AbilityStat` for why that is
                // nearly exact on the one weapon that can carry these.
                ModEffect::AbilityStat(stat, per, max) => {
                    let total = per * f64::from(max);
                    match stat {
                        AbilityStat::Strength => ability_strength_bonus += total,
                        AbilityStat::Duration => ability_duration_bonus += total,
                        // The other two are transcribed and pay nothing — the
                        // card says which, and there is no bucket to add to.
                        AbilityStat::Efficiency | AbilityStat::EnergyRegen => {}
                    }
                }
                // The draw's own bucket. `fire_rate_mod_multiplier` is the
                // bow x2, which belongs to fire-rate mods and not to this.
                ModEffect::ChargeRate(v) => cr += v,
                ModEffect::ReloadSpeed(v) => rl = stacking_add(rl, v),
                ModEffect::StatusDamage(v) => status_damage = stacking_add(status_damage, v),
                // Independent of everything else: it is its own roll on a
                // crit, so it is its own bucket rather than joining status.
                ModEffect::SlashOnCrit(v) => slash_on_crit += v,
                ModEffect::AmmoEfficiency(v) => ammo_efficiency += v,
                // Physical (IPS) bonus: accumulate per type; applied to the
                // BASE physical component below (NOT the elemental hierarchy).
                ModEffect::Physical(t, v) => {
                    let v = v * base.physical_mods.as_ref().map_or(1.0, |p| p.spec.multiplier);
                    if let Some(x) = phys_bonus.iter_mut().find(|(a, _)| *a == t) {
                        x.1 += v;
                    } else {
                        phys_bonus.push((t, v));
                    }
                }
                ModEffect::AdaptiveElement(ref spec) => adaptive_element = Some(spec.clone()),
                ModEffect::DamageConversion { to, physical: true } => physical_conversion = Some(to),
                ModEffect::DamageConversion { to, physical: false } => elemental_conversion = Some(to),
                ModEffect::PostCoalesceElement(t, v) => {
                    post_coalesce_elements.push((t, v));
                    elem_bonus.push((t, v));
                }
                ModEffect::NonCritDamage(v) => noncrit_bonus = Some((1.0, v)),
                ModEffect::Element(t, v) | ModEffect::CombinedElement(t, v) => {
                    if let Some(x) = elem_bonus.iter_mut().find(|(a, _)| *a == t) {
                        x.1 += v;
                    } else {
                        elem_bonus.push((t, v));
                    }
                }
                ModEffect::OnKillMultishot {
                    per_stack,
                    max_stacks,
                    duration,
                } => match policy {
                    StackPolicy::AssumedMax => multishot += per_stack * max_stacks as f64,
                    StackPolicy::Emergent => {
                        let scaled_base = if base.has_central_beam && base.base_multishot > 1.0 {
                            base.base_multishot - 1.0
                        } else {
                            base.base_multishot
                        };
                        multishot_stack = Some(StackSpec {
                            per_stack: scaled_base * per_stack,
                            max_stacks,
                            duration,
                            initial_stacks: 0, // EARNED — docs/BUFFS.md §Activation policy
                            earned_on: Some("kill"),
                        })
                    }
                    StackPolicy::BaseOnly => {} // sentinel: conditional never fires
                },
                ModEffect::ConditionOverload {
                    per_stack,
                    max_stacks,
                    duration,
                    earned_on,
                } => match policy {
                    StackPolicy::AssumedMax => co += per_stack * max_stacks as f64,
                    StackPolicy::Emergent => {
                        co_stack = Some(StackSpec {
                            per_stack,
                            max_stacks,
                            duration,
                            // EARNED — docs/BUFFS.md §Activation policy — UNLESS
                            // the card has nothing to earn, which is what
                            // `earned_on` states and melee's Condition Overload
                            // is: routing it through the Galvanized family's
                            // earned-on-a-kill path made it pay nothing at all,
                            // in all seven modes.
                            //
                            // NOT DERIVED FROM `duration == NO_TIMEOUT`, which
                            // would have been the cheap test and is wrong:
                            // LOCKING a buff card writes exactly that duration,
                            // and locking "removes the expiry and nothing else
                            // — the count still starts where the card sets it".
                            initial_stacks: if earned_on.is_none() { max_stacks } else { 0 },
                            earned_on,
                        })
                    }
                    StackPolicy::BaseOnly if earned_on.is_none() => co += per_stack * max_stacks as f64,
                    StackPolicy::BaseOnly => {}
                },
                ModEffect::OnHeadshotCritChance { bonus, duration } => match policy {
                    StackPolicy::AssumedMax => cc += bonus,
                    StackPolicy::Emergent => {
                        crit_chance_on_headshot = Some(TimedBuff {
                            // RELATIVE, deliberately: `cc += bonus` is what
                            // the AssumedMax arm does, and that bonus reaches
                            // EVERY attack part through the bucket. Resolving
                            // it against the direct part's base here made the
                            // same mod skip the explosion under Emergent.
                            value: bonus,
                            duration,
                            initial_active: false, // EARNED, like every timed buff
                        })
                    }
                    StackPolicy::BaseOnly => {} // sentinel: conditional never fires
                },
                // LEADED GAS. Under AssumedMax the status half joins its
                // bucket and the ELEMENT does not: an element is a share of the
                // base added to the damage VECTOR, and the vector is built
                // above this loop. So the assumed-max panel understates it, and
                // the fight — which has the window — is where it pays.
                ModEffect::OnWeakpointElementAndStatus { element, bonus, duration } => {
                    match policy {
                        StackPolicy::AssumedMax => sc += bonus,
                        StackPolicy::Emergent => {
                            on_weakpoint = Some(crate::model::WeakpointBuff {
                                element,
                                bonus,
                                duration,
                            })
                        }
                        StackPolicy::BaseOnly => {}
                    }
                }
                ModEffect::OnHeadshotKillCritChance {
                    per_stack,
                    max_stacks,
                    duration,
                } => match policy {
                    StackPolicy::AssumedMax => cc += per_stack * max_stacks as f64,
                    StackPolicy::Emergent => {
                        crit_chance_stack = Some(StackSpec {
                            per_stack, // RELATIVE — see crit_chance_on_headshot above
                            max_stacks,
                            duration,
                            initial_stacks: 0, // EARNED — docs/BUFFS.md §Activation policy
                            earned_on: Some("headshot_kill"),
                        })
                    }
                    StackPolicy::BaseOnly => {} // sentinel: conditional never fires
                },
                ModEffect::Indirect(stat, v) => {
                    if let Some(x) = indirect.iter_mut().find(|(s, _)| *s == stat) {
                        x.1 += v;
                    } else {
                        indirect.push((stat, v));
                    }
                }
                // Conditional handling buff (Reflex Draw): handling-only and
                // temporary — listed from the card, never a static panel stat.
                ModEffect::OnEquipHandling { .. } => {}
                // Faction bonus: additive within a faction (Bane + Roar share
                // one bracket); the matching-faction multiply happens at sim
                // time. Merge by faction here.
                ModEffect::FactionDamage(fac, v) => {
                    if let Some(x) = faction_bonus.iter_mut().find(|(f, _)| *f == fac) {
                        x.1 += v;
                    } else {
                        faction_bonus.push((fac, v));
                    }
                }
                ModEffect::ComboDuration(v) => combo_seconds_bonus += v,
                ModEffect::AcidShells(part) => {
                    acid_seen = true;
                    match part {
                        AcidShellsPart::SinglePulse => acid.single_pulse = true,
                        AcidShellsPart::GroundFinisherRadius(radius) => {
                            requires_ground_finisher = true;
                            acid.radius_m = radius;
                        }
                        AcidShellsPart::BlastAndStagger(radius) => {
                            acid.blast_and_stagger = true;
                            acid.radius_m = radius;
                        }
                        AcidShellsPart::FlatDamage(element, v) => {
                            acid.flat_element = element;
                            acid.flat_damage += v;
                        }
                        AcidShellsPart::HealthFraction(v) => acid.health_fraction += v,
                        AcidShellsPart::RadiusM(v) => acid.radius_m += v,
                    }
                }
                ModEffect::HealEveryStatusHits(n, heal) => {
                    bespoke.get_or_insert_with(Default::default).heal_every_status_hits = Some((n, heal))
                }
                ModEffect::PetrifyHits(n, seconds) => {
                    bespoke.get_or_insert_with(Default::default).petrify_hits = Some((n, seconds))
                }
                ModEffect::DischargeRandomStatus => {
                    if base.form == crate::model::FormKind::Charged {
                        bespoke.get_or_insert_with(Default::default).discharge_random_status = true;
                    }
                }
                ModEffect::ReloadCriticalPerStep(v) => {
                    let rule = bespoke.get_or_insert_with(Default::default);
                    rule.reload_health_fraction = 0.5;
                    rule.reload_critical_per_step = v;
                }
                ModEffect::BurstHeadCritical(v) => {
                    if base.burst.is_some() {
                        bespoke.get_or_insert_with(Default::default).burst_head_critical = v;
                    }
                }
                ModEffect::FluxStatus(low, high) => {
                    bespoke.get_or_insert_with(Default::default).flux_status_range = Some((low, high))
                }
                ModEffect::ProjectileBounces(extra) => {
                    if base.radial.is_none() {
                        let profile = ricochet.get_or_insert(crate::model::Ricochet {
                            reflects_from_surfaces: true,
                            walls_only: true,
                            weakpoint_only: false,
                            chance: 1.,
                            bounces: 0,
                            headshot_chance: 0.,
                            damage_scale: 1.,
                            range_m: f64::INFINITY,
                        });
                        profile.bounces += extra;
                    }
                }
                ModEffect::GrantedFieldHeatSeconds(seconds) => {
                    bespoke.get_or_insert_with(Default::default).granted_field_heat_seconds = Some(seconds)
                }
                ModEffect::GrenadePayload(_) => {}
                ModEffect::WeakpointElementWindow(v) => {
                    bespoke.get_or_insert_with(Default::default).weakpoint_element_window = v
                }
                ModEffect::NextCastStrengthOnHit(step, cap) => {
                    bespoke.get_or_insert_with(Default::default).next_cast_strength = Some((step, cap));
                }
                ModEffect::DisarmOnHit(v) => {
                    if base.form == crate::model::FormKind::AltFire {
                        bespoke.get_or_insert_with(Default::default).disarm_on_hit = v;
                    }
                }
                ModEffect::EnergyOrbPerCold(v) => bespoke.get_or_insert_with(Default::default).energy_orb_per_cold = v,
                ModEffect::ConcealOnThreeHits(seconds) => {
                    let rule = bespoke.get_or_insert_with(Default::default);
                    rule.conceal_seconds = seconds;
                    if !tenno.state.invisible {
                        for effect in mods.iter().flat_map(|m| &m.effects) {
                            if let ModEffect::WhileTenno(crate::model::TennoCondition::Invisible, effect) = effect {
                                match **effect {
                                    ModEffect::CritDamage(v) => rule.concealed_crit += v,
                                    ModEffect::BaseDamage(v) => rule.concealed_damage += v,
                                    _ => {}
                                }
                            }
                        }
                    }
                }
                ModEffect::MagazineBurst(delay, refund) => {
                    bespoke.get_or_insert_with(Default::default).magazine_burst = Some((delay, refund))
                }
                ModEffect::DischargeRecharge(v) => bespoke.get_or_insert_with(Default::default).recharge_critical = v,
                ModEffect::BuckshotExchange(range, refund) => {
                    bespoke.get_or_insert_with(Default::default).buckshot_exchange = Some((range, refund))
                }
                ModEffect::AirborneKillTrap(v) => {
                    bespoke.get_or_insert_with(Default::default).airborne_trap_seconds = v
                }
                ModEffect::DestroyShieldProjector(v) => {
                    bespoke.get_or_insert_with(Default::default).destroy_shield_projector = v
                }
                ModEffect::ShootHealthOrb(v) => bespoke.get_or_insert_with(Default::default).orb_shot_bonus = v,
                ModEffect::WeakpointKillEnergy(v) => {
                    bespoke.get_or_insert_with(Default::default).weakpoint_kill_energy = v
                }
                ModEffect::AmmoOnlyOnHit => ammo_only_on_hit = true,
                ModEffect::StickyGrenade(v) => sticky_grenade_chance = v.clamp(0.0, 1.0),
                ModEffect::ImpactExplosion { chance, damage, radius_m, falloff_reduction, dissolves_projectile } => {
                    if !dissolves_projectile || base.bespoke.as_ref().is_none_or(|b| !b.ignores_dissolving_blast) {
                        impact_explosion_spec = Some((chance, damage, radius_m, falloff_reduction, dissolves_projectile));
                    }
                }
                ModEffect::GrantsLingering(field) => granted_lingering = Some(field),
                ModEffect::LingeringAreaFraction(v) => granted_area_fraction = v,
                ModEffect::MagazineCapacity(v) => mag += v,
                ModEffect::FlatBaseMagazine(v) => flat_base_magazine += v,
                ModEffect::BlastRadius(v) => br += v,
                ModEffect::FlatBlastRadius(v) => attached_radius_m = Some(v),
                ModEffect::RadialStatusChanceBonus(v) => radial_sc_bonus += v,
                ModEffect::VolatileVariantInstantBarb => volatile_variant_instant_barb = true,
                ModEffect::SpontaneousSingularityDamage(v) => {
                    ss_seen = true;
                    ss_damage += v;
                }
                ModEffect::SpontaneousSingularityVortexChance(v) => {
                    ss_seen = true;
                    ss_vortex_chance += v;
                }
                ModEffect::BurstingMass { damage_share, radius_m } => {
                    bursting_mass = Some((damage_share, radius_m));
                }
                ModEffect::StatusDuration(v) => sdur += v,
                // Weak-point effects: conditional on the PART HIT, not on an
                // uptime — so they are active under EVERY policy and the sim
                // gates them on `is_head`. AssumedMax is about a buff's stack
                // count, not about where a bullet lands: no policy can make a
                // body shot into a head shot.
                //
                // Folding the CC half into the plain bucket under
                // AssumedMax splits ONE mod down the middle — Acuity's Weak
                // Point Damage stays conditional while its Weak Point Crit
                // Chance becomes unconditional. On the panel (always
                // AssumedMax) that read the Burston Incarnon's 28% as 126%,
                // and handed the same 126% to the RADIAL, which can never
                // weak-point-hit at all. The arcane source of the same effect
                // (Cascadia Accuracy) was already in this bucket, so the mod
                // was the only thing in the engine claiming otherwise.
                ModEffect::WeakpointDamage(v) => wp_dmg += v,
                ModEffect::MercyWeakpointDamage(v) => mercy_wp_dmg += v,
                ModEffect::PunctureMaxStacks(n) => puncture_max_stacks_bonus += n as usize,
                ModEffect::WeakpointVoidProcSeconds(s) => {
                    weakpoint_void_proc_seconds = weakpoint_void_proc_seconds.max(s);
                }
                ModEffect::HeadshotDamage(v) => headshot_damage += v,
                ModEffect::WeakpointCritChance(v) => wp_cc += v,
                ModEffect::OnKillCritDamage { bonus, duration } => match policy {
                    StackPolicy::AssumedMax => cd += bonus,
                    StackPolicy::Emergent => {
                        crit_damage_on_kill = Some(TimedBuff {
                            value: bonus, // RELATIVE — see crit_chance_on_headshot above
                            duration,
                            initial_active: false, // Sharpened Bullets seeds inactive
                        })
                    }
                    StackPolicy::BaseOnly => {} // sentinel: conditional never fires
                },
                ModEffect::OnReloadDamage { bonus, duration } => match policy {
                    StackPolicy::AssumedMax => base_damage += bonus,
                    StackPolicy::Emergent => {
                        base_damage_on_reload = Some(TimedBuff {
                            // RELATIVE: the sim adds it into the base-damage
                            // bucket alongside Serration, which is where the
                            // card's "+X% Damage" belongs.
                            value: bonus,
                            duration,
                            initial_active: false, // no reload has happened yet
                        })
                    }
                    StackPolicy::BaseOnly => {} // sentinel: conditional never fires
                },
                // EXIMUS ADVANTAGE, the same three-policy shape as Deadly
                // Efficiency above: the panel folds it in at its maximum, the
                // sim earns it. What the sim adds that the panel cannot is the
                // TARGET's half — a fight against a non-Eximus never opens the
                // window at all, and the panel has no target to ask.
                ModEffect::OnEximusWeakpointDamage { bonus, duration } => match policy {
                    StackPolicy::AssumedMax => base_damage += bonus,
                    StackPolicy::Emergent => {
                        base_damage_on_eximus_weakpoint = Some(TimedBuff {
                            value: bonus,
                            duration,
                            initial_active: false, // no weak point has been hit yet
                        })
                    }
                    StackPolicy::BaseOnly => {} // sentinel: conditional never fires
                },
                ModEffect::OnReloadFireRate { bonus, duration } => match policy {
                    StackPolicy::AssumedMax => fr += bonus,
                    StackPolicy::Emergent => {
                        fire_rate_on_reload = Some(TimedBuff {
                            value: base.base_fire_rate * bonus,
                            duration,
                            initial_active: false, // Pressurized Magazine seeds inactive
                        })
                    }
                    StackPolicy::BaseOnly => {} // sentinel: conditional never fires
                },
                // Event mechanic — carried to the sim under every policy;
                // contributes no static panel stat.
                ModEffect::IndependentStatusProc(ty, chance) => independent_status_proc = Some((ty, chance)),
                ModEffect::ProcConversion { from, to, chance, low_rate_threshold, low_rate_multiplier } => {
                    proc_conv = Some(ProcConv { from, to, chance, low_rate_threshold, low_rate_multiplier });
                }
                // Conditional buff at its assumed-max total — applied only under
                // AssumedMax (panel/optimizer); emergent leaves it to the sim.
                ModEffect::CondBuff { bucket, value: v, .. } => {
                    if policy == StackPolicy::AssumedMax {
                        match bucket {
                            CondBucket::BaseDamage => base_damage += v,
                            CondBucket::Multishot => multishot += v,
                            CondBucket::CritChance => cc += v,
                            CondBucket::CritDamage => cd += v,
                            CondBucket::StatusChance => sc += v,
                            CondBucket::StatusDamage => status_damage = stacking_add(status_damage, v),
                            CondBucket::FireRate => fr += v,
                            CondBucket::ReloadSpeed => rl += v,
                        }
                    }
                }
            }
        }
    }

    // …AND THE BONUSES THE PLAYER DECIDES, folded once the whole build is in.
    //
    // AFTER the loop rather than inside it, because a term is a function of
    // the Tenno and not of the mod that carried it: two cards reading the same
    // stat pay their own steps and the sum joins the bucket once, which is what
    // "Both the Damage and Status chance bonuses are additive" means on the
    // Basmu's own card.
    //
    // THE NEUTRAL PLAYER PAYS FOR NONE OF IT. `TennoStat::of` reads the fight's
    // Tenno, and a build that has not said which frame is holding the gun has
    // 250 health and 105 armor — the honest default, and the same one every
    // gated grant above already follows.
    for t in &tenno_scaled {
        let v = t.value(tenno);
        match t.grant {
            crate::model::ArcGrant::BaseDamage => base_damage += v,
            crate::model::ArcGrant::StatusChance => sc += v,
            crate::model::ArcGrant::Multishot => multishot += v,
            crate::model::ArcGrant::CritDamage => cd += v,
            // A grant no card has asked for yet. Loudly nothing rather than
            // quietly the wrong bucket: `data::mods` refuses an unknown grant
            // at load, so reaching here means one was added to that list and
            // not to this one.
            _ => {}
        }
    }

    // …AND WHAT THE PRECOMBAT LIST EARNED, on the panel at the count the fight
    // opens on (`StackingBuff::precombat`): it is up before the first shot. A
    // flat base add joins the bucket at the share it is worth — the fight's own
    // conversion — so the CO term never reads it. Folded here, it leaves the
    // live list below, as a conditional mod does under this policy.
    let folded = |b: &StackingBuff| {
        policy == StackPolicy::AssumedMax
            && b.precombat
            && matches!(b.grant, BuffGrant::Multishot | BuffGrant::FlatBaseDamage)
    };
    {
        let unmodded = base.base_vector.total();
        let earned = |g: BuffGrant| -> f64 {
            base.stacking_buffs.iter().chain(mod_buffs.iter())
                .filter(|b| folded(b) && b.grant == g)
                .map(|b| b.per_stack * f64::from(b.initial_stacks))
                .sum()
        };
        multishot += earned(BuffGrant::Multishot);
        if unmodded > 0.0 {
            base_damage += earned(BuffGrant::FlatBaseDamage) * (1.0 + base_damage) / unmodded;
        }
    }

    if base.group_id == "exalted_blade" && tenno.augments.iter().any(|a| a == "chromatic_blade") {
        let chosen = tenno.emissive_element.filter(|dt| dt.is_primary_element()).unwrap_or(DamageType::Heat);
        physical_conversion = Some(chosen);
        sc += tenno.chromatic_blade_status.unwrap_or(3.0) * strength;
    }
    if base.group_id == "desert_wind" && tenno.augments.iter().any(|a| a == "reactive_storm") {
        sc += 2.5 * strength;
    }

    if !base.melee_damage_mods_apply && base.slot == "melee" {
        base_damage = universal_base_damage;
        heavy_damage = 0.0;
        base_damage_on_reload = None;
        base_damage_on_eximus_weakpoint = None;
        base_damage_if_no_enemy_within.clear();
        base_damage_beyond_target_range.clear();
    }

    if let Some(b) = base.bespoke.as_deref() {
        initial_combo += b.innate_initial_combo;
        if b.sentient_damage_bonus != 0.0 {
            for faction in [Faction::Sentient, Faction::TauSentient] {
                if let Some(x) = faction_bonus.iter_mut().find(|(f, _)| *f == faction) {
                    x.1 += b.sentient_damage_bonus;
                } else {
                    faction_bonus.push((faction, b.sentient_damage_bonus));
                }
            }
        }
        if tenno.state.aiming {
            wp_cc += b.aimed_headshot_crit_chance_bonus;
        } else {
            ammo_efficiency += b.hip_ammo_efficiency_bonus;
        }
        if tenno.state.sprint_on_reload {
            rl += b.sprint_reload_speed_bonus;
        }
        if let Some(sig) = b.signature.as_ref().filter(|s| s.matches(&tenno.id)) {
            flat_base_magazine += sig.flat_base_magazine;
            windup_speed += sig.heavy_windup_speed_bonus;
            heavy_efficiency += sig.heavy_attack_efficiency_bonus;
            slam_damage += sig.slam_radial_damage_bonus;
            rl += sig.reload_speed_bonus;
            if tenno.state.sprint_on_reload {
                rl += sig.sprint_reload_speed_bonus;
            }
            multishot += sig.multishot_bonus;
            combo_duration_add += sig.combo_duration_seconds;
            if sig.projectile_speed_bonus != 0.0 {
                if let Some(x) = indirect.iter_mut().find(|(s, _)| *s == IndirectStat::ProjectileSpeed) {
                    x.1 += sig.projectile_speed_bonus;
                } else {
                    indirect.push((IndirectStat::ProjectileSpeed, sig.projectile_speed_bonus));
                }
            }
            if sig.ammo_max_bonus != 0.0 {
                if let Some(x) = indirect.iter_mut().find(|(s, _)| *s == IndirectStat::AmmoMax) {
                    x.1 += sig.ammo_max_bonus;
                } else {
                    indirect.push((IndirectStat::AmmoMax, sig.ammo_max_bonus));
                }
            }
            if sig.punch_through_m != 0.0 {
                if let Some(x) = indirect.iter_mut().find(|(s, _)| *s == IndirectStat::PunchThrough) {
                    x.1 += sig.punch_through_m;
                } else {
                    indirect.push((IndirectStat::PunchThrough, sig.punch_through_m));
                }
            }
        }
    }

    // Apply `disables`: a locked stat cannot be modified — zero its mod bucket
    // (and any conditional stacks feeding it); the weapon's base value stays.
    //
    // A LOCK IS ABSOLUTE, AND THE MOD BUCKET IS NOT THE WHOLE OF IT. Both
    // families that carry one say the same sentence: "Equipping this mod will
    // set weapon's Fire Rate to its default ignoring other bonuses, EVEN
    // NEGATIVE EFFECTS" (wiki, Semi-Rifle/Shotgun/Pistol Cannonade) and
    // "...will set weapon's Multishot to its default ignoring other bonuses,
    // even negative effects" (Primary/Pistol Acuity). "Its default" is the
    // WEAPON'S value, so a source that never passed through the mod bucket —
    // an evolution's permanent bonus, an arcane's live stacks, the weapon's own
    // Frenzy passive — is not exempt just because the loop above cannot see it. The out-of-bucket layers are shadowed here, and
    // `locked` carries the fact to the SIM, which owns the live ones.
    let locked_stat = |s: &str| disabled.contains(&s);
    // …AND AN EVOLUTION'S "+N BASE MULTISHOT" GOES WITH IT: "Base" names the
    // bracket the mods multiply, and an Acuity holds the weapon at its own
    // count (M116). An Incarnon FORM's multishot is that form's own panel.
    let own_multishot = if locked_stat("multishot") {
        base.base_multishot - base.evo_base_multishot
    } else {
        base.base_multishot
    };
    // Wiki Coda_Motovore: the wheel grants the ordinary stat brackets. The
    // physical buckets already contain amplified mods, including rivens.
    let physical_bonus = base.physical_mods.as_ref().map_or(crate::model::PhysicalModBonus::default(), |p| p.bonus(&phys_bonus));
    sc += physical_bonus.status_chance_bonus;
    melee_range_add += physical_bonus.range_m;
    let evo_ms_bonus = if locked_stat("multishot") {
        0.0
    } else {
        gate(GatedGrant::Multishot)
    };
    let ms_last_round = if locked_stat("multishot") { 0.0 } else { base.multishot_on_last_round };
    let evo_fr_bonus = if locked_stat("fire_rate") {
        0.0
    } else {
        // …plus the half that asks about the PLAYER. Answered here, where the
        // Tenno is; the neutral player sprints at 0.9 — the slowest frame — so
        // a perk gated on speed pays nothing until someone says which frame is
        // holding the gun.
        base.evo_fire_rate_bonus + gate(GatedGrant::FireRate) + physical_bonus.fire_rate_bonus
    };
    // PRELUDE OF MIGHT, resolved here because it is the one evolution whose
    // condition is the BUILD's own output: "with Critical Chance below 40%".
    // Computed against the same expression the panel publishes, so the tile and
    // the number can never disagree about whether it is on.
    //
    // It joins the BASE multiplier, so crit-damage mods multiply it — the raw
    // wikitext says "Increase Base Critical Damage Multiplier by +3x", the same
    // wording `flat_base_crit_multiplier` already models for Critical Parallel.
    // It shipped for one commit added AFTER the mods instead, which on a
    // Primed Target Cracker build is 10.14x against the correct 13.44x. The
    // difference only appears once a crit-damage mod is on, which is why
    // reading the rendered page rather than the wikitext missed it: the word
    // that decides it is "Base".
    // ONE STAT DERIVED FROM THE OTHER, both grants computed from the PRE-GRANT
    // modded values. No weapon carries both — the Dera has one and the
    // Cestra/Sicarus/Vectis the other — so the order cannot matter, and
    // computing them this way means it never will.
    let modded_cc_pre = relative_for(UpgradeType::WEAPON_CRIT_CHANCE, base.base_crit_chance, cc, base.post_mod_crit_chance + post_mod_cc_extra);
    let modded_sc_pre = relative_for(UpgradeType::WEAPON_PROC_CHANCE, base.base_status_chance, sc, base.post_mod_status_chance + post_mod_status_chance);
    let derived = |spec: Option<(f64, f64)>, from: f64| -> f64 {
        spec.map_or(0.0, |(rate, cap)| (rate * from).min(cap))
    };
    let cc_from_sc = derived(base.base_crit_from_status, modded_sc_pre);
    let sc_from_cc = derived(base.base_status_from_crit, modded_cc_pre);

    let resolved_cc = relative_for(UpgradeType::WEAPON_CRIT_CHANCE, base.base_crit_chance + cc_from_sc, cc, base.post_mod_crit_chance + post_mod_cc_extra);
    let prelude_cd = match base.crit_multiplier_below_crit_chance {
        Some((bonus, below)) if resolved_cc < below => bonus,
        _ => 0.0,
    };
    for &d in &disabled {
        match d {
            "multishot" => {
                multishot = 0.0;
                multishot_stack = None;
            }
            "fire_rate" => {
                fr = 0.0;
                fire_rate_on_reload = None;
            }
            "crit_chance" => {
                cc = 0.0;
                crit_chance_on_headshot = None;
                crit_chance_stack = None;
                crit_chance_per_hit = None;
                wp_cc = 0.0;
            }
            "crit_damage" => {
                cd = 0.0;
                crit_damage_on_kill = None;
            }
            "status_chance" => sc = 0.0,
            "base_damage" => {
                base_damage = 0.0;
                base_damage_on_reload = None;
                base_damage_on_eximus_weakpoint = None;
            }
            // A LOCK TAKES THE WINDOW TOO. "Set to its default ignoring other
            // bonuses" cannot mean the static half only — that was the bug the
            // Cannonades taught (MEASUREMENTS M30), and this is the third
            // on-reload buff to need the same line.
            "reload_speed" => {
                rl = 0.0;
                rs_on_reload = 0.0;
            }
            _ => {}
        }
    }
    if base.paced_by_casting {
        fr = tenno.casting_speed_bonus;
    }

    // The vector build, shared by the direct hit and the radial part: both
    // run the SAME mod math on their OWN base vector (elemental mods are a
    // percentage of THAT part's base damage — MECHANICS §7 "radial attack
    // parts"). Returns (resolved vector, that part's ModifiedBase).
    //
    // Split the (base-damage-scaled) innate vector. Physical IPS stays a fixed
    // component; innate PRIMARY elements (Torid's Toxin, Verglas Prime's Cold)
    // go into their own bucket, which the hierarchy places LAST — the mods
    // combine among themselves and the innate takes what is left over
    // (MECHANICS §3 rule 2; placing them FIRST is the superseded draft the doc
    // calls out). They still scale with base-damage
    // mods like the rest of the base. (A physical-innate weapon leaves `input`
    // empty here, so this is a no-op for Dual Toxocyst.)
    // THE MODDED MAGAZINE, computed HERE because on one weapon it is a damage
    // stat and the damage is built below. Incarnon charge pools and a bow's
    // nocked arrow have fixed capacities. DE Update 38.5 states that bows
    // cannot have their magazine increased: https://www.warframe.com/en/patch-notes/pc/38-5-0
    let mag_size = if base.gauge_form.is_some_and(|f| !f.single_shot)
        || base.bow_cycle.is_some()
        || base.bespoke.as_ref().is_some_and(|b| b.clip_charge.is_some())
    {
        base.magazine_size
    } else {
        // ROUNDED TO THE NEAREST ROUND, not floored (wiki Magazine_Warp,
        // Primed_Magazine_Warp notes): a one-round Tonkor under Primed
        // Magazine Warp holds 1 × 1.55 → 2. Never below ONE round: a
        // negative-magazine riven on a bow (base 1) still leaves the arrow
        // nocked in game, so 0 would stop it firing.
        ((base.magazine_size + flat_base_magazine) * (1.0 + mag)).round().max(1.0)
    };
    // …AND WHAT A FULL CHARGE IS WORTH. The Phantasma's alt fire spends the
    // magazine to buy damage — "directly proportional to the amount of ammo
    // consumed" — so a bigger magazine is a longer charge and a bigger bomb.
    // The listed numbers are a full charge of the UNMODDED magazine, which is
    // what the arsenal shows, so this is a ratio against that.
    //
    // Applied to the BASE VECTOR, before the elemental hierarchy: the whole
    // attack is bigger, so ModifiedBase, the elements and every status payload
    // ride along without a second rule. See
    // `data::weapons::AttackSpec::charge_ammo_per_second`.
    let clip_charge_modded_magazine = base
        .bespoke
        .as_ref()
        .and_then(|b| b.clip_charge)
        .map_or(0.0, |cc_spec| {
            ((cc_spec.base_magazine + flat_base_magazine) * (1.0 + mag))
                .round()
                .max(1.0)
        });
    let charge_ratio = tenno.state.charge_release_ratio.unwrap_or(1.0);
    let charge_rounds = (mag_size * charge_ratio).ceil().max(base.ammo_cost).min(mag_size);
    let charge_scale = match (
        base.charge_ammo_per_second,
        base.bespoke.as_ref().and_then(|b| b.clip_charge),
    ) {
        (Some(_), _) if base.magazine_size > 0.0 => charge_rounds / base.magazine_size,
        (_, Some(cc_spec)) if cc_spec.base_magazine > 0.0 => {
            clip_charge_modded_magazine / cc_spec.base_magazine
        }
        _ => 1.0,
    };
    // ---- PRIMARY COMPRESSION ------------------------------------------
    // The arcane shrinks the explosion to a fifth while aiming and pays for
    // every metre given up. What it is worth is a property of the WEAPON, so
    // the two halves meet HERE and nowhere else: the arcane brings two ramps
    // per METRE, the weapon brings the radius those metres come off and its own
    // row in the published table (docs/CATALOGS.md §2).
    //
    //   radius_lost_m  = radius_considered × (1 − 0.2)     # continuous
    //   damage_bonus = damage_per_metre(rank) × radius_lost_m
    //
    // MODDED, not base: the table's Primed Firestorm column is exactly 1.44×
    // its base column on every row that can take the mod, which is the same
    // 1 + br this build already spent on the radius below.
    //
    // AND IT IS AIM-GATED, which is not a footnote on a weapon like this: the
    // whole card reads "on aim", so a scenario whose Tenno is not aiming gets
    // nothing at all rather than a reduced share. Same treatment every
    // `aiming` mod gets — the condition is a question about the player.
    let mut compression = None;
    if let Some(c) = base.compression.as_ref().filter(|_| tenno.state.aiming) {
        // WHICH radius. The attack's own, modded — unless the row names one
        // this weapon's data does not carry (the Vectis pair read a 0.1 m embed
        // radial instead of their 6.7 m headshot explosion), in which case the
        // row's metres ARE the answer and `effectiveness` is the transcribed
        // account of how far off that is rather than a second multiplication.
        // Those metres are MODDED too: the table's Primed Firestorm column is
        // 1.44x on the Vectis (+8% -> +11.52%) and the Miter (+16% -> +23.04%).
        let radial_melee_add = melee_range_add + base.evo_melee_range_m;
        let attack_radius = base
            .radial
            .as_ref()
            .map(|r| {
                (attached_radius_m.unwrap_or(r.radius_m) * if r.takes_blast_radius_mods { 1.0 + br } else { 1.0 }
                    + if r.takes_melee_range_mods { radial_melee_add } else { 0.0 })
                    .max(0.0)
            })
            .or_else(|| base.lingering.as_ref().map(|f| f.radius_m * (1.0 + br)))
            .unwrap_or(0.0);
        let merged = c.radius_calculation == "merged";
        let primary_radius_lost_m = if merged {
            crate::data::weapons::spec(base.group_id).and_then(|s| s.attack.radial.as_ref()).map_or(0.0, |r| {
                let radius = (attached_radius_m.unwrap_or(r.radius_m) * if r.takes_blast_radius_mods { 1.0 + br } else { 1.0 }
                    + if r.takes_melee_range_mods { radial_melee_add } else { 0.0 })
                    .max(0.0);
                radius * (1.0 - COMPRESSION_RADIUS_KEPT)
            })
        } else { 0.0 };
        let considered = c
            .reads_radius_m
            .map_or(if merged { attack_radius } else { attack_radius * c.effectiveness }, |m| m * (1.0 + br));
        compression = Some(Compression {
            primary_radius_lost_m,
            radius_lost_m: considered * (1.0 - COMPRESSION_RADIUS_KEPT),
            // THE ROW'S OTHER COLUMN, and the same split Condition Overload
            // has: `adds` joins the base-damage bucket and is diluted by
            // Serration, `multiplies` stands beside it. Most weapons multiply;
            // Ambassador, Battacor, Ferrox, Opticor, Trumna and every
            // Braton/Burston Incarnon add.
            adds: c.stacking == "adds",
        });
    }

    // THE BASE-DAMAGE BUCKET IS AN ARGUMENT because one attack part takes none
    // of it: the Okina's spectral dagger is "not affected by melee damage
    // bonuses", and on a melee weapon that bucket is exactly those.
    let shard_elements = tenno.shard_elements(base.slot);
    let build_channels =|weights: Option<&std::collections::BTreeMap<String, f64>>, base_vector: &DamageVector,
                     elem_bonus: Option<&mut Vec<(DamageType, f64)>>,
                     base_damage: f64,
                     inject: bool,
                     piled: Option<(DamageType, f64)>|
     -> (DamageVector, f64) {
        let mut converted_base;
        let base_vector = if let Some(to) = physical_conversion {
            converted_base = *base_vector;
            let mut amount = 0.0;
            for t in [DamageType::Impact, DamageType::Puncture, DamageType::Slash] {
                amount += converted_base.get(t);
                converted_base.set(t, 0.0);
            }
            converted_base.add(to, amount);
            &converted_base
        } else { base_vector };
        let original_base = base_vector.total();
        // UT 217 reads the collapsed UT 253 result at launch (0x01478c38, 0x00a94fd8).
        let modified_base = relative_for(UpgradeType::WEAPON_DAMAGE_AMOUNT, original_base, base_damage, 0.0)
            * (1. + aimed_damage);
        let scale = if original_base != 0.0 { modified_base / original_base } else { 1.0 + base_damage };
        let mut physical = DamageVector::new();
        let mut input = ElementalInput::default();
        for (t, v) in base_vector.iter_nonzero() {
            let v = v * weights.and_then(|w| w.get(t.name())).copied().unwrap_or(1.0);
            if v == 0. { continue; }
            if Some(t) == base.separate_innate_element {
                physical.add(t, v * scale);
            } else if t.is_primary_element() {
                input.innate.push((t, v * scale));
            } else {
                // Physical (IPS): base_t × (1 + Σ physical mods) × (1 + base dmg).
                // The physical bucket follows the source damage query.
                let pb = phys_bonus.iter().find(|(a, _)| *a == t).map_or(0.0, |(_, x)| *x);
                physical.add(t, v * scale * (1.0 + pb).max(0.0));
            }
        }

        // Mod-added elements append AFTER the innate ones, in mod order (first
        // placement establishes an element's position; later same-element mods
        // merge there).
        for m in mods {
            // ONE MOD, TWO ELEMENTS: THE LAST ONE LISTED GOES FIRST.
            //
            // Wiki, Damage §combining: "the hierarchy priority will be given to
            // the LAST elemental stat listed on the Riven mod" — its worked
            // example is a riven with "+100% Electricity first and +90% Toxin
            // last", where the TOXIN combines with a mod higher up and the
            // Electricity with one lower down. So a mod's own elements enter
            // the hierarchy in REVERSE of how the card prints them.
            //
            // Only a riven can carry two, so this reverses nothing else.
            // A Phantasma Prime with Magnetic / Cold / riven(Toxin,
            // Electricity) / Electricity reads Magnetic + Toxin in game;
            // listed-order pairing gives Viral + Electricity, because Cold
            // meets the riven's Toxin where the game has it meet the
            // Electricity.
            //
            // The wiki's other half needs no code: "if no other elemental
            // damage mods are present, the elements on the Riven mod will
            // combine with itself" — reversed or not they stay adjacent, so
            // they pair with each other exactly as they did.
            let mut own: Vec<(DamageType, f64)> = Vec::new();
            for e in &m.effects {
                match *e {
                    ModEffect::Element(t, v) => own.push((t, modified_base * v)),
                    ModEffect::DamageConversion { to, physical: true } if base.conversion_sets_element_priority => {
                        own.push((to, 0.0));
                    }
                    ModEffect::CombinedElement(t, v) => {
                        input.direct_secondary.push((t, modified_base * v))
                    }
                    _ => {}
                }
            }
            for (t, v) in own.into_iter().rev() {
                input.push(t, v);
            }
        }
        let mut elem_bonus = elem_bonus;
        for &(t, bonus) in base.injected_elements.iter().filter(|_| inject) {
            input.injected.push((t, modified_base * bonus));
            // The injection "behaves like a Toxin mod, additive with
            // elemental mods" (frenzy.yaml) — so it ALSO raises that
            // element's DoT tick bracket (1 + element bonuses). Recorded
            // once, from the direct part's pass.
            if let Some(eb) = elem_bonus.as_deref_mut() {
                if let Some(x) = eb.iter_mut().find(|(a, _)| *a == t) {
                    x.1 += bonus;
                } else {
                    eb.push((t, bonus));
                }
            }
        }
        // …AND THE ARCHON SHARDS' ELEMENTS, last of all and on every hit
        // (`Tenno::shard_elements`). Their DoT share joins the element's
        // bracket as an elemental mod's does.
        for (t, bonus) in &shard_elements {
            input.injected.push((*t, modified_base * bonus));
            if let Some(eb) = elem_bonus.as_deref_mut() {
                match eb.iter_mut().find(|(a, _)| a == t) {
                    Some(x) => x.1 += bonus,
                    None => eb.push((*t, *bonus)),
                }
            }
        }
        // …AND A COMPANION'S PILE (Fired Up), LAST: *"Heat applied by this mod
        // will combine with elements on the weapon"* (W`Fired_Up`) states no
        // order; the owner's rule puts it after every element on the weapon,
        // pooling where a mod of its element sits. Unmeasured — MEASUREMENTS
        // §Open. Its DoT share is read per tick (`FightParams::element_at`).
        if let Some((e, bonus)) = piled.filter(|(_, b)| *b > 0.0) {
            input.injected.push((e, modified_base * bonus));
        }
        let mut damage = elements::combine(&physical, &input);
        let tau_amt = damage.get(DamageType::Tau);
        if tau_amt > 0.0 {
            let mut chosen_ips = None;
            'outer: for m in mods {
                if let Some(req) = m.requires {
                    if !base.traits.contains(&req) {
                        continue;
                    }
                }
                for e in m.effects.iter().rev() {
                    let e = match e {
                        ModEffect::WhileTenno(c, inner) if c.holds(tenno) => inner.as_ref(),
                        ModEffect::WhileTenno(..) => continue,
                        other => other,
                    };
                    let candidate = match *e {
                        ModEffect::Physical(ips, _) => Some(ips),
                        ModEffect::DamageConversion { to, physical: true }
                            if base.conversion_sets_element_priority && to.tau_composite().is_some() =>
                        {
                            Some(to)
                        }
                        _ => None,
                    };
                    if let Some(ips) = candidate {
                        if damage.get(ips) > 0.0 {
                            chosen_ips = Some(ips);
                            break 'outer;
                        }
                    }
                }
            }
            if let Some((ips, comp)) = chosen_ips.and_then(|ips| ips.tau_composite().map(|c| (ips, c))) {
                let merged = damage.get(ips) + tau_amt;
                damage.set(ips, 0.0);
                damage.set(DamageType::Tau, 0.0);
                damage.add(comp, merged);
            }
        }
        if let Some(to) = elemental_conversion {
            let entries: Vec<_> = damage.iter_nonzero().filter(|(t, _)|
                t.is_primary_element() || t.is_secondary_element()).collect();
            let amount = entries.iter().map(|(_, v)| v).sum();
            for (t, _) in entries {
                damage.set(t, 0.0);
            }
            damage.add(to, amount);
        }
        for &(t, v) in &post_coalesce_elements {
            damage.add(t, modified_base * v);
        }
        // Madurai Phoenix Talons (+30% normalized Physical Damage): applies to
        // Warframe weapons (excluding Companions/Sentinels) after elemental and
        // post-coalesce mods, before 1/16 quantization. Skips completely on
        // 0-IPS weapons; never alters `modified_base`, so DoTs are unaffected.
        if tenno.operator_school == "madurai" && !matches!(base.slot, "sentinel" | "companion") {
            let ips_sum = damage.get(DamageType::Impact)
                + damage.get(DamageType::Puncture)
                + damage.get(DamageType::Slash);
            if ips_sum > 0.0 {
                let scale = (ips_sum + modified_base * 0.30) / ips_sum;
                for t in [DamageType::Impact, DamageType::Puncture, DamageType::Slash] {
                    let cur = damage.get(t);
                    if cur > 0.0 {
                        damage.set(t, cur * scale);
                    }
                }
            }
        }
        (damage, modified_base)
    };
    let build_in = |vec: &DamageVector, bonuses: Option<&mut Vec<(DamageType, f64)>>, bd, inject, pile| {
        build_channels(None, vec, bonuses, bd, inject, pile)
    };
    let build = |base_vector: &DamageVector, elem_bonus: Option<&mut Vec<(DamageType, f64)>>| {
        build_in(base_vector, elem_bonus, base_damage, true, None)
    };

    // THE SAME HIT WITH FRENZY DOWN. The injection rides a timed buff, so the
    // fight needs both vectors and picks one per shot; built before `build`
    // adds the injection to the DoT brackets.
    let resting = (!base.injected_elements.is_empty()).then(|| {
        let mut bonus = elem_bonus.clone();
        let (damage, _) =
            build_in(&base.base_vector.scale(charge_scale), Some(&mut bonus), base_damage, false, None);
        crate::build::loadout::ResolvedResting {
            damage,
            elem_dot_bonus: bonus.into_iter().map(|(t, v)| (t, 1.0 + v)).collect(),
            injected: base.injected_elements.clone(),
        }
    });
    let (damage, modified_base) = if base.bespoke.as_ref().is_some_and(|b| b.fixed_direct_vector) {
        elem_bonus.clear();
        (base.base_vector, base.base_vector.total())
    } else {
        build(&base.base_vector.scale(charge_scale), Some(&mut elem_bonus))
    };
    // The base attack's own shares are what the vector's bracket already holds,
    // so a reading replaces them rather than adding to them.
    let reads_shift = |reads: Option<[f64; 3]>| {
        reads.map_or(0.0, |read| {
            let total = base.base_vector.total();
            [DamageType::Impact, DamageType::Slash, DamageType::Puncture]
                .into_iter()
                .zip(read)
                .map(|(t, share)| {
                    let own = if total > 0.0 { base.base_vector.get(t) / total } else { 0.0 };
                    let bonus = phys_bonus.iter().find(|(a, _)| *a == t).map_or(0.0, |(_, x)| *x);
                    (share - own) * bonus
                })
                .sum::<f64>()
        })
    };
    // The radial part (Laetum Incarnon's 300 Radiation explosion): its own
    // base vector, crit and status stats, modded by the same buckets.
    let a_resolved_in = |r: &RadialBase, base_damage: f64| {
        // THE EXPLOSION RIDES THE CHARGE TOO. "Damage dealt by the plasma bomb
        // is directly proportional to the amount of ammo consumed" — the bomb
        // IS the explosion on this weapon, and the direct hit is the smaller
        // half of it.
        let (rd, rmb) = build_in(&r.base_vector.scale(charge_scale), None, base_damage, true, None);
        let melee_slam = r.blast_kind == crate::model::BlastKind::Slam && base.slot == "melee" && base.class != "glaive";
        ResolvedRadial {
            unattached_radius_m: None,
            critical_inputs: Some(CriticalInputs::selected(r.base_crit_chance, quantize_base_crit_damage(r.base_crit_damage),
                cc + if r.blast_kind == crate::model::BlastKind::InFlight { cc_heavy_again } else { 0.0 }, cd,
                base.post_mod_crit_chance + post_mod_cc_extra, fb.final_crit_damage)),
            delay_seconds: r.delay_seconds,
            delay_max_seconds: r.delay_max_seconds,
            falloff_exponent: r.falloff_exponent,
            blast_kind: r.blast_kind,
            damage: rd,
            modified_base: rmb,
            // The post-mod flat layer (Elemental Excess) is a WEAPON stat
            // change, so the explosion takes it too.
            crit_chance: relative_for(UpgradeType::WEAPON_CRIT_CHANCE, r.base_crit_chance,
                cc + if r.blast_kind == crate::model::BlastKind::InFlight { cc_heavy_again } else { 0.0 },
                base.post_mod_crit_chance + post_mod_cc_extra),
            crit_damage: relative_for(UpgradeType::WEAPON_CRIT_DAMAGE, quantize_base_crit_damage(r.base_crit_damage), cd, fb.final_crit_damage),
            base_crit_chance: r.base_crit_chance,
            base_crit_damage: quantize_base_crit_damage(r.base_crit_damage),
            status_chance: relative_for(UpgradeType::WEAPON_PROC_CHANCE, r.base_status_chance, sc, base.post_mod_status_chance + post_mod_status_chance).max(0.0),
            base_status_chance: r.base_status_chance,
            forced_procs: r.forced_procs,
            // Blast RANGE mods scale the radius; the falloff FLOOR is
            // unchanged ("Only mods that increase the explosion radius change
            // how far the falloff reaches; they do not change the floor").
            // THE BUCKET REACHES MOST EXPLOSIONS AND NOT ALL OF THEM. The
            // Shedu's "cannot benefit from Firestorm (Primed) despite being
            // area of effect" is the roster's first exception, and it is worth
            // a branch rather than a comment because Primary Compression pays
            // per metre of this number.
            // …AND A SLAM'S OWN RADIUS CARD. Seismic Slam is `+100% Slam
            // Radius`, which is a different bucket from the blast-radius mods
            // above: those are Firestorm and Fulmination, which no melee weapon
            // can hold, and this one pays on a slam and on nothing else.
            radius_m: (r.radius_m
                * if r.takes_blast_radius_mods { 1.0 + br } else { 1.0 }
                * if r.blast_kind == crate::model::BlastKind::Slam {
                    1.0 + base.evo_slam_radius_bonus
                } else {
                    1.0
                }
                + if r.takes_melee_range_mods { melee_range_add + base.evo_melee_range_m } else { 0.0 })
                .max(0.0),
            falloff_start_m: r.falloff_start_m
                * if r.takes_blast_radius_mods { 1.0 + br } else { 1.0 },
            falloff_reduction: r.falloff_reduction,
            takes_condition_overload: melee_slam || r.takes_condition_overload,
            co_from_direct_hit: r.co_from_direct_hit,
            co_direct_target_only: r.co_direct_target_only,
            takes_multishot: r.takes_multishot,
            on_direct_hit: r.on_direct_hit,
            combo_scales: r.combo_scales,
            fixed_damage: false,
            co_base: if melee_slam { CoBase::new(rmb, rmb, CoStage::MeleeSlam) } else { r.co_base_pair() },
            extra_hit_reads_shift: reads_shift(r.extra_hit_reads),
        }
    };
    let a_resolved = |r: &RadialBase| {
        let bd = if !r.takes_melee_damage_mods && base.slot == "melee" {
            universal_base_damage
        } else {
            base_damage
        };
        a_resolved_in(r, bd)
    };
    // THE PILE AT EVERY COUNT, for the direct hit and the explosion beside it.
    // Every other attack part — bomblets, grenades, a blob, an orb — is on no
    // robotic weapon, and takes none of it.
    let effective_base_radial = if sticky_grenade_chance >= 1.0 {
        base.sticky_radial.as_ref().or(base.radial.as_ref())
    } else {
        base.radial.as_ref()
    };
    let per_hit_element = tenno.element_per_hit.filter(|e| e.max_stacks() > 0).map(|spec| {
        let at = |v: &DamageVector, k: u32| {
            build_in(&v.scale(charge_scale), None, base_damage, true, Some((spec.element, spec.bonus(k)))).0
        };
        let n = spec.max_stacks();
        crate::build::loadout::ResolvedPerHitElement {
            spec,
            damage: (1..=n).map(|k| at(&base.base_vector, k)).collect(),
            radial: effective_base_radial.map_or_else(Vec::new, |r| (1..=n).map(|k| at(&r.base_vector, k)).collect()),
        }
    });
    let combo_tier_heat = base.bespoke.as_deref().and_then(|b| b.combo_tier_heat).filter(|c| c.max_stacks > 0).map(|spec| {
        let at = |v: &DamageVector, k: u32| {
            build_in(&v.scale(charge_scale), None, base_damage, true, Some((DamageType::Heat, spec.heat_per_stack * f64::from(k)))).0
        };
        let n = spec.max_stacks;
        crate::build::loadout::ResolvedComboTierHeat {
            spec,
            damage: (1..=n).map(|k| at(&base.base_vector, k)).collect(),
            radial: effective_base_radial.map_or_else(Vec::new, |r| (1..=n).map(|k| at(&r.base_vector, k)).collect()),
        }
    });
    let glaive_pods = base.bespoke.as_deref().and_then(|b| b.glaive_pods).filter(|_| base.form.is_throw()).map(|gp| {
        let mut pod_vec = DamageVector::new();
        pod_vec.add(DamageType::Viral, gp.damage);
        crate::build::loadout::ResolvedGlaivePods {
            explosion: ResolvedRadial {
                damage: pod_vec,
                modified_base: gp.damage,
                status_chance: gp.status_chance,
                base_status_chance: gp.status_chance,
                crit_damage: 1.0,
                base_crit_damage: 1.0,
                radius_m: gp.radius_m,
                on_direct_hit: true,
                combo_scales: false,
                fixed_damage: true,
                co_base: CoBase::new(gp.damage, gp.damage, CoStage::Radial),
                ..ResolvedRadial::default()
            },
            on_hit_chance: gp.on_hit_chance,
            on_detonate_count: gp.on_detonate_count,
        }
    });
    let reload_return = base.bespoke.as_deref().and_then(|b| b.reload_return).map(|rr| match rr {
        crate::model::ReloadReturnSpec::ReturningBlades {
            speed_mps, forced_crit_chance, buff_hits_required, reload_speed_bonus, buff_duration_seconds,
        } => crate::build::loadout::ResolvedReloadReturn::ReturningBlades {
            speed_mps, forced_crit_chance,
            buff_hits_required,
            reload_speed_bonus,
            buff_duration_seconds,
        },
        crate::model::ReloadReturnSpec::EmbeddedBlast {
            max_embedded, blast_damage, radius_m, falloff_reduction, crit_chance, crit_multiplier, status_chance,
        } => {
            let mut bv = DamageVector::new();
            bv.add(DamageType::Blast, blast_damage);
            let rb = RadialBase {
                co_from_direct_hit: false,
                co_direct_target_only: false,
                delay_max_seconds: None,
                falloff_exponent: (falloff_reduction > 0.0 && falloff_reduction < 1.0).then_some(falloff_reduction as f32),
                delay_seconds: 0.0,
                base_vector: bv,
                base_crit_chance: crit_chance,
                base_crit_damage: crit_multiplier,
                base_status_chance: status_chance,
                blast_kind: crate::model::BlastKind::Contact,
                radius_m,
                takes_blast_radius_mods: true,
                takes_melee_range_mods: false,
                falloff_start_m: 0.0,
                falloff_reduction,
                forced_procs: crate::rules::damage::ForcedProcs::default(),
                takes_condition_overload: false,
                takes_multishot: false,
                on_direct_hit: true,
                combo_scales: false,
                takes_melee_damage_mods: true,
                extra_hit_reads: None,
                co_base: blast_damage,
            };
            crate::build::loadout::ResolvedReloadReturn::EmbeddedBlast {
                max_embedded,
                explosion: a_resolved(&rb),
            }
        }
    });
    let impact_explosion = impact_explosion_spec.map(|(chance, dmg, rad_m, falloff, dissolves_projectile)| {
        let mut bv = DamageVector::new();
        bv.add(DamageType::Blast, dmg);
        ImpactExplosion {
            chance,
            dissolves_projectile,
            self_stagger_reduction: indirect.iter().filter(|(stat, _)| *stat == IndirectStat::SelfStagger)
                .map(|(_, value)| value).sum::<f64>().clamp(0.0, 1.0),
            part: ResolvedRadial {
                damage: bv,
                modified_base: dmg,
                crit_damage: 1.0,
                base_crit_damage: 1.0,
                radius_m: rad_m * (1.0 + br).max(0.0),
                falloff_start_m: 0.0,
                falloff_reduction: falloff,
                takes_multishot: true,
                on_direct_hit: true,
                combo_scales: false,
                fixed_damage: true,
                co_base: CoBase::new(dmg, dmg, CoStage::Radial),
                ..ResolvedRadial::default()
            },
        }
    });
    // THE SPECTRAL DAGGER, through every bucket but the base-damage one — see
    // `build_in` — and only on a panel whose Genesis tier makes them.
    let spectral_dagger = base.spectral_dagger.as_ref().zip(base.spectral_dagger_rules).map(|(g, rules)| {
        ResolvedSpectralDagger {
            strike: a_resolved_in(&g.strike, 0.0),
            blast: a_resolved_in(&g.blast, 0.0),
            speed_mps: g.speed_mps,
            rules,
        }
    });
    let radial = effective_base_radial.map(|base_r| {
        let mut r = a_resolved(base_r);
        if let Some(radius) = attached_radius_m {
            r.unattached_radius_m = Some(r.radius_m);
            r.radius_m = (radius
                * if base_r.takes_blast_radius_mods { 1.0 + br } else { 1.0 }
                + if base_r.takes_melee_range_mods { melee_range_add + base.evo_melee_range_m } else { 0.0 })
                .max(0.0);
        }
        if radial_sc_bonus != 0.0 && !locked_stat("status_chance") {
            r.status_chance = relative_for(
                UpgradeType::WEAPON_PROC_CHANCE,
                base_r.base_status_chance,
                sc + radial_sc_bonus,
                base.post_mod_status_chance + post_mod_status_chance,
            )
            .max(0.0);
        }
        if volatile_variant_instant_barb {
            r.delay_seconds = 0.0001;
            r.delay_max_seconds = None;
        }
        if r.blast_kind == crate::model::BlastKind::Slam {
            r.radius_m *= SLAM_HEIGHT_RADIUS_SCALE;
        }
        r
    });
    let impact_radial = base.impact_radial.as_ref().map(&a_resolved);
    // THE BOUNCE EXPLOSION, through the same buckets as the detonation beside it.
    let thrown_bounce = base.thrown_bounce.as_ref().map(|b| {
        let mut explosion = a_resolved(&b.explosion);
        explosion.radius_m += bounce_blast_radius_m;
        crate::build::loadout::ThrownBounce {
            bounces: (f64::from(b.bounces) + bounce_delta).round().max(0.0) as u32,
            explosion_chance: (b.explosion_chance + explode_on_bounce).clamp(0.0, 1.0),
            explosion,
        }
    });
    // THE WEAPON'S OWN SLAM, through the same buckets — it is the same attack
    // part seen from a different swing, and a combo that ends on one should not
    // read a different Serration from the swing it ends.
    let slam = base.slam.as_ref().map(&a_resolved);
    let secondary_slam = base.secondary_slam.as_ref().map(&a_resolved);
    let heavy_radial = base.heavy_radial.as_ref().map(&a_resolved);
    let empty_reload_radial = base.empty_reload_radial.as_ref().map(|r| {
        let mut radial = a_resolved(r);
        radial.delay_seconds = crate::rules::sim::reload_time(r.delay_seconds, rl);
        radial
    });
    // THE BOMBLETS, both halves through the same buckets: they are the weapon's
    // damage arriving in a smaller package, so a Serration the shell reads is a
    // Serration they read.
    let cluster = base.cluster.as_ref().map(|c| ResolvedCluster {
        count: c.count,
        contact: a_resolved(&c.contact),
        blast: a_resolved(&c.blast),
        contact_co_behavior: c.contact_co_behavior,
        contact_co_base_fraction: c.contact_co_base_fraction,
    });
    // THE RELOAD GRENADES, the same buckets again — a Serration the beam reads
    // is a Serration the throw reads.
    let reload_grenade = base.reload_grenade.as_ref().map(|g| Box::new(ResolvedReloadGrenade {
        count: g.count,
        fan_deg: g.fan_deg,
        from_empty_release_share: g.from_empty_release_share,
        partial_release_share: g.partial_release_share,
        speed_mps: g.speed_mps,
        gravity_multiplier: g.gravity_multiplier,
        from_empty: crate::build::loadout::ResolvedGrenadeThrow {
            contact: a_resolved(&g.from_empty.contact),
            blast: a_resolved(&g.from_empty.blast),
        },
        partial: crate::build::loadout::ResolvedGrenadeThrow {
            contact: a_resolved(&g.partial.contact),
            blast: a_resolved(&g.partial.blast),
        },
        contact_co: g.contact_co,
        last_round_factor: 1.0 + last_round_damage,
        crit_per_kill: grenade_crit_per_kill.map(|(v, cap)| (v, cap, grenade_crit_loss)),
        mutation_initial_stacks: 0,
        mutation_held: false,
    }));
    // THE BLOB, the same buckets. Its stacks are the fight's: a multishot buff
    // that arrives mid-fight lays more of them (`fight::resolve`).
    let blob = base.blob.as_ref().map(|b| {
        let with_flat = |r: &RadialBase| {
            let mut part = r.clone();
            let total = part.base_vector.total();
            if total > 0.0 {
                part.base_vector = part.base_vector.scale((total + b.flat_base_damage) / total);
            }
            a_resolved(&part)
        };
        crate::build::loadout::ResolvedBlob {
            explosion_direct_events: b.explosion_direct_events,
            hit: with_flat(&b.hit),
            flat_base_damage: b.flat_base_damage,
            hit_base_per_stack: b.hit.base_vector.total(),
            explosion_base_per_stack: b.explosion.base_vector.total(),
            cap: b.cap,
            lifespan_seconds: b.lifespan_seconds,
            explosion: with_flat(&b.explosion),
            radius_at_cap_m: b.radius_at_cap_m * if b.explosion.takes_blast_radius_mods { 1.0 + br } else { 1.0 },
        }
    });
    // THE EMBEDDED ORB, both parts through the same buckets as any explosion.
    let embed = base.embed.as_ref().map(|e| crate::build::loadout::ResolvedEmbed {
        hit: a_resolved(&e.hit),
        body_every_seconds: e.body_every_seconds,
        body_more_hits: e.body_more_hits,
        hover_seconds: e.hover_seconds,
        head_only: e.head_only,
        hit_takes_co: e.hit_takes_co,
        head_after_seconds: e.head_after_seconds,
        head_explosion_hits: e.head_explosion_hits,
        head_explosion_uses_head_bracket: e.head_explosion_uses_head_bracket,
        detonate_on_host_death: e.detonate_on_host_death,
        explosion: a_resolved(&e.explosion),
        spores: e.spores.as_ref().map(|sp| crate::build::loadout::ResolvedEmbedSpores {
            count: sp.count,
            flight_seconds: sp.flight_seconds,
            compounds_crit: sp.compounds_crit,
            blast: a_resolved(&sp.blast),
        }),
    });

    // The lingering FIELD (Torid's Toxin cloud): its own base vector, crit and
    // status stats, through the SAME mod buckets — three patch notes settle
    // that ("Fixed Torid gas clouds not receiving damage buffs from mods";
    // "…the Torid's gas cloud not allowing for criticals"). Tick rate and
    // duration are NOT mod-scaled: fire-rate mods change shots per second, not
    // the cloud's own clock, and the cloud is not a status effect so status
    // duration does not reach it either.
    // A MOD MAY LEAVE A FIELD ON A WEAPON THAT HAS NONE (Nightwatch Napalm),
    // and its radius is a share of the BLAST rather than a number of its own —
    // DE's card: "across 90% of the explosion area". Area, not radius, so the
    // radius is `sqrt(fraction)` of the blast's, read AFTER blast-radius mods
    // so that "Firestorm increases the effective area" needs no arm of its own.
    //
    // The weapon's own field wins if it has one: nothing in the roster is in
    // that position, and a mod silently replacing an attack part would be the
    // worse answer if one ever is.
    // Read off the weapon's OWN blast, not the resolved one: the field's radius
    // goes through `* (1 + br)` a few lines down like every other field, so
    // taking the modded radial here would grow it twice.
    let granted = granted_lingering.filter(|_| base.lingering.is_none()).map(|f| {
        let blast = base.radial.as_ref().map_or(0.0, |r| r.radius_m);
        // THE VALENCE REACHES IT, and it reaches the BASE rather than the
        // base-damage bucket. Nightwatch Napalm on a Kuva Ogris: 150 a tick
        // becomes 240 on a 60% roll, and 612 with +155% base damage — which is
        // `240 x 2.55` and not `150 x 3.15`, so the two orders are told apart
        // by the measurement rather than assumed.
        //
        // A GRANTED part cannot be reached by `apply_valence`: the mod is
        // resolved here, long after the weapon's own vectors were scaled. This
        // is that gap closed, and `base.lingering` — a weapon's OWN field — is
        // scaled over there beside the radial, for the day an adversary weapon
        // carries one.
        LingeringBase {
            radius_m: blast * granted_area_fraction.max(0.0).sqrt(),
            base_vector: f.base_vector.scale(1.0 + base.valence_bonus),
            ..f.clone()
        }
    });
    let a_lingering = |f: &LingeringBase| {
        let (fd, fmb) = if f.elemental_mods_apply {
            build(&f.base_vector, None)
        } else {
            let scaled = f.base_vector.scale(1.0 + base_damage);
            let total = scaled.total();
            (scaled, total)
        };
        let turret_scale = if base.bespoke.as_ref().is_some_and(|b| b.turret_disc.is_some()) {
            let modded_fr = base.refire.modified_rate(base.base_fire_rate, stacking_add(fr, evo_fr_bonus));
            modded_fr / base.base_fire_rate.max(1e-9)
        } else {
            1.0
        };
        ResolvedLingering {
            critical_inputs: f.can_crit.then(|| CriticalInputs::selected(f.base_crit_chance, quantize_base_crit_damage(f.base_crit_damage),
                cc, cd, base.post_mod_crit_chance + post_mod_cc_extra, fb.final_crit_damage)),
            heavy_damage_mods_apply: base.heavy_damage_mods_apply,
            melee_scaling: f.melee_scaling,
            damage: fd,
            modified_base: fmb,
            crit_chance: if f.can_crit {
                relative_for(UpgradeType::WEAPON_CRIT_CHANCE, f.base_crit_chance, cc, base.post_mod_crit_chance + post_mod_cc_extra)
            } else {
                0.0
            },
            crit_damage: if f.can_crit { relative_for(UpgradeType::WEAPON_CRIT_DAMAGE, quantize_base_crit_damage(f.base_crit_damage), cd, fb.final_crit_damage) } else { 1.0 },
            status_chance: if f.status_mods_apply {
                relative_for(UpgradeType::WEAPON_PROC_CHANCE, f.base_status_chance, sc, base.post_mod_status_chance + post_mod_status_chance).max(0.0)
            } else {
                f.base_status_chance
            },
            base_crit_chance: f.base_crit_chance,
            base_crit_damage: quantize_base_crit_damage(f.base_crit_damage),
            base_status_chance: f.base_status_chance,
            tick_rate: f.tick_rate
                * turret_scale
                * if f.melee_scaling.is_some_and(|s| s.tick_rate_from_attack_speed) { (1.0 + fr).max(0.01) } else { 1.0 },
            duration_seconds: f.duration_seconds,
            first_tick_delay_seconds: f.first_tick_delay_seconds,
            forced_procs: f.forced_procs,
            radius_m: if base.bespoke.as_ref().is_some_and(|b| b.turret_disc.is_some()) { f.radius_m } else { f.radius_m * (1.0 + br) } + if f.melee_scaling.is_some_and(|s| s.radius_from_melee_range) { melee_range_add + base.evo_melee_range_m } else { 0.0 },
            falloff_start_m: f.falloff_start_m * (1.0 + br),
            falloff_reduction: f.falloff_reduction,
            falloff_exponent: None,
            stacking: f.stacking,
            takes_condition_overload: f.takes_condition_overload,
            co_behavior: None,
            forced_proc_count: 1,
            excludes_live_base_damage: false,
            co_base: f.co_from_parent.then(|| CoBase::unclamped(base.co_base, f.base_vector.total(), CoStage::Field)),
            co_status_types: None,
            takes_compression: f.takes_compression,
        }
    };
    let lingering = base.lingering.as_ref().or(granted.as_ref()).map(&a_lingering);
    let simulor_parts = base.bespoke.as_ref().and_then(|b| b.simulor_orb).map(|spec| {
        let bcc = base.radial.as_ref().map_or(base.base_crit_chance, |r| r.base_crit_chance);
        let bcd = base.radial.as_ref().map_or(base.base_crit_damage, |r| r.base_crit_damage);
        let bsc = base.radial.as_ref().map_or(base.base_status_chance, |r| r.base_status_chance);
        let mk_rad = |dmg: f64, radius: f64, falloff: f64, forced: crate::rules::damage::ForcedProcs| {
            a_resolved(&RadialBase {
                co_from_direct_hit: false,
                co_direct_target_only: false,
                delay_max_seconds: None,
                falloff_exponent: (falloff > 0.0 && falloff < 1.0).then_some(falloff as f32),
                delay_seconds: 0.0,
                base_vector: DamageVector::new().with(DamageType::Magnetic, dmg),
                base_crit_chance: bcc,
                base_crit_damage: bcd,
                base_status_chance: bsc,
                blast_kind: crate::model::BlastKind::Contact,
                radius_m: radius,
                takes_blast_radius_mods: true,
                takes_melee_range_mods: false,
                falloff_start_m: 0.0,
                falloff_reduction: falloff,
                forced_procs: forced,
                takes_condition_overload: false,
                takes_multishot: true,
                extra_hit_reads: None,
                on_direct_hit: true,
                co_base: dmg,
                combo_scales: false,
                takes_melee_damage_mods: false,
            })
        };
        let merge = [2u32, 3, 4].map(|n| {
            let idx = (n - 2) as usize;
            let rad_m = spec.merge_max_radius_m * (f64::from(n) / 4.0).sqrt();
            mk_rad(
                spec.merge_magnetic_damage[idx],
                rad_m,
                spec.merge_falloff_reduction,
                crate::rules::damage::ForcedProcs::default(),
            )
        });
        let forced_elec = crate::rules::damage::ForcedProcs::from_types([DamageType::Electricity]);
        let detonate = [1u32, 2, 3, 4].map(|n| {
            let frac = f64::from(n - 1) / 3.0;
            let rad_m = spec.detonate_min_radius_m
                + (spec.detonate_max_radius_m - spec.detonate_min_radius_m) * frac;
            mk_rad(spec.detonate_damage, rad_m, spec.detonate_falloff_reduction, forced_elec)
        });
        let mut spontaneous_impact = mk_rad(
            spec.detonate_damage,
            base.radial.as_ref().map_or(5.0, |r| r.radius_m),
            spec.detonate_falloff_reduction,
            crate::rules::damage::ForcedProcs::default(),
        );
        if ss_seen && ss_damage != 0.0 {
            let mult = 1.0 + ss_damage;
            spontaneous_impact.damage = spontaneous_impact.damage.scale(mult);
            spontaneous_impact.modified_base *= mult;
        }
        // LotusBlackHole::DealDamageTick (0x004ac990) queries proc and elemental upgrades without crit upgrades.
        let vortex = a_lingering(&LingeringBase {
            co_from_parent: false,
            melee_scaling: None,
            base_vector: DamageVector::new().with(DamageType::Magnetic, spec.vortex_damage),
            base_crit_chance: if ss_seen { bcc } else { 0.0 },
            base_crit_damage: if ss_seen { bcd } else { 1.0 },
            base_status_chance: if ss_seen { bsc } else { 0.30 },
            tick_rate: 1.0 / spec.vortex_interval_seconds.max(1e-6),
            duration_seconds: spec.merged_life_seconds,
            first_tick_delay_seconds: spec.vortex_interval_seconds,
            forced_procs: crate::rules::damage::ForcedProcs::default(),
            radius_m: spec.vortex_radius_m,
            falloff_start_m: 0.0,
            falloff_reduction: 0.0,
            stacking: FieldStacking::Stack,
            takes_condition_overload: false,
            elemental_mods_apply: true,
            can_crit: ss_seen,
            status_mods_apply: true,
            takes_compression: base.compression.is_some(),
        });
        Box::new(crate::build::loadout::ResolvedSimulorParts {
            spec,
            merge,
            detonate,
            spontaneous_impact,
            vortex,
        })
    });
    let mutalist_parts = base.bespoke.as_ref().and_then(|b| b.mutalist_orb).and_then(|spec| {
        let expiry = radial?;
        let bcc = base.radial.as_ref().map_or(0.05, |r| r.base_crit_chance);
        let bcd = base.radial.as_ref().map_or(1.5, |r| r.base_crit_damage);
        let bsc = base.radial.as_ref().map_or(0.40, |r| r.base_status_chance);
        let merge = a_resolved(&RadialBase {
            co_from_direct_hit: false,
            co_direct_target_only: false,
            delay_max_seconds: None,
            falloff_exponent: None,
            delay_seconds: 0.0,
            base_vector: DamageVector::new().with(DamageType::Electricity, spec.merge_electricity_damage),
            base_crit_chance: bcc,
            base_crit_damage: bcd,
            base_status_chance: bsc,
            blast_kind: crate::model::BlastKind::Contact,
            radius_m: spec.merge_radius_m,
            takes_blast_radius_mods: true,
            takes_melee_range_mods: false,
            falloff_start_m: 0.0,
            falloff_reduction: 0.5,
            forced_procs: crate::rules::damage::ForcedProcs::default(),
            takes_condition_overload: false,
            takes_multishot: true,
            extra_hit_reads: None,
            on_direct_hit: true,
            co_base: spec.merge_electricity_damage,
            combo_scales: false,
            takes_melee_damage_mods: false,
        });
        let contact = a_lingering(&LingeringBase {
            co_from_parent: false,
            melee_scaling: None,
            base_vector: DamageVector::new().with(DamageType::Radiation, spec.contact_radiation_dps),
            base_crit_chance: 0.0,
            base_crit_damage: 1.0,
            base_status_chance: 1.0,
            tick_rate: 1.0,
            duration_seconds: spec.life_seconds,
            first_tick_delay_seconds: 0.0,
            forced_procs: crate::rules::damage::ForcedProcs::default(),
            radius_m: spec.contact_radius_m,
            falloff_start_m: 0.0,
            falloff_reduction: 0.0,
            stacking: FieldStacking::Refresh,
            takes_condition_overload: false,
            elemental_mods_apply: true,
            can_crit: false,
            status_mods_apply: true,
            takes_compression: false,
        });
        Some(Box::new(crate::build::loadout::ResolvedMutalistParts {
            spec,
            contact,
            merge,
            expiry,
        }))
    });

    // MOD SET bonuses — resolved with native cross-slot unique-member counting
    // and `POWER_WEAPON` exclusion (`engine::data::mod_sets::count_set`).
    let crit_tier_upgrade_chance: f64 = crate::data::mod_sets::set_def("vigilante")
        .map_or(0.0, |s| {
            let n = crate::data::mod_sets::count_set("vigilante", mods, tenno, base.exalted);
            s.per_mod * n as f64
        });
    // Gladiator shares Blood Rush's bracket, including the linked Warframe's cards.
    let set_crit_per_combo: f64 = if base.slot == "melee" {
        crate::data::mod_sets::combo_crit_sets(mods, tenno)
            .map(|(set, count)| set.per_mod * count as f64).sum()
    } else { 0.0 };

    // Nira (+150%/pc on WEAPON_MELEE_SLAM_DAMAGE_BONUS, additive with Seismic Wave,
    // blocked on POWER_WEAPON / Exalted melee).
    let nira_count = if base.slot == "melee" {
        crate::data::mod_sets::count_set("nira", mods, tenno, base.exalted)
    } else { 0 };
    if nira_count > 0 {
        let per = crate::data::mod_sets::set_def("nira").map_or(1.5, |s| s.per_mod);
        slam_damage += per * nira_count as f64;
    }

    // Amar (10/20/30 m Heavy Attack teleport — reaches Exalted melee via ApplyUpgradesExalted).
    if base.slot == "melee" {
        let amar_count = crate::data::mod_sets::count_set("amar", mods, tenno, false);
        if amar_count > 0 {
            let per = crate::data::mod_sets::set_def("amar").map_or(10.0, |s| s.per_mod);
            heavy_teleport_range += per * amar_count as f64;
        }
    }

    // Synth (+5%/pc holstered auto-reload on Primary/Secondary, additive on channel 225).
    if matches!(base.slot, "primary" | "secondary") {
        let synth_count = crate::data::mod_sets::count_set("synth", mods, tenno, base.exalted);
        if synth_count > 0 {
            let per = crate::data::mod_sets::set_def("synth").map_or(0.05, |s| s.per_mod);
            let add_rate = per * synth_count as f64;
            if let Some(x) = indirect.iter_mut().find(|(s, _)| *s == IndirectStat::HolsteredReload) {
                x.1 += add_rate;
            } else {
                indirect.push((IndirectStat::HolsteredReload, add_rate));
            }
        }
    }

    let saxum_set = crate::data::mod_sets::saxum_at(
        crate::data::mod_sets::count_set("saxum", mods, tenno, base.exalted),
    );
    let jugulus_set = (base.slot == "melee")
        .then(|| {
            crate::data::mod_sets::jugulus_at(
                crate::data::mod_sets::count_set("jugulus", mods, tenno, base.exalted),
            )
        })
        .flatten();
    let mecha_compat = !matches!(
        tenno.companion_kind.as_deref(),
        Some("helminth_charger" | "kavat" | "vulpaphyla" | "sentinel" | "moa" | "hound")
    );
    let mecha_set = mecha_compat
        .then(|| {
            crate::data::mod_sets::mecha_at(
                crate::data::mod_sets::count_set("mecha", mods, tenno, false),
            )
        })
        .flatten();
    let mecha_empowered_bonus = tenno.squad(base.class).marked_damage_bonus;
    let hunter_slash_damage_bonus = if base.class == "beast_claws" {
        let n = crate::data::mod_sets::count_set("hunter", mods, tenno, false);
        crate::data::mod_sets::set_def("hunter").map_or(0.25, |s| s.per_mod) * n as f64
    } else {
        0.0
    };
    let tek_compat = !matches!(
        tenno.companion_kind.as_deref(),
        Some("kubrow" | "predasite" | "helminth_charger" | "sentinel" | "moa" | "hound")
    );
    let tek_set = tek_compat
        .then(|| {
            crate::data::mod_sets::tek_at(
                crate::data::mod_sets::count_set("tek", mods, tenno, false),
                tenno.companion_ability_duration,
                tenno.tek_collateral,
            )
        })
        .flatten();
    let strain_compat = !matches!(
        tenno.companion_kind.as_deref(),
        Some(k) if k != "helminth_charger"
    );
    let strain_set = strain_compat
        .then(|| {
            crate::data::mod_sets::strain_at(
                crate::data::mod_sets::count_set("strain", mods, tenno, false),
                if base.class == "beast_claws" { tenno.strain_fever_per_cyst } else { 0.0 },
                tenno.strain_eruption,
            )
        })
        .flatten();
    let aero_set = crate::data::mod_sets::aero_at(
        crate::data::mod_sets::count_set("aero", mods, tenno, false),
    );
    let carnis_set = crate::data::mod_sets::carnis_at(
        crate::data::mod_sets::count_set("carnis", mods, tenno, false),
    );
    let motus_airborne_block = crate::data::mod_sets::motus_airborne_block(
        crate::data::mod_sets::count_set("motus", mods, tenno, false),
        false,
    );
    let boreal_airborne_dr = crate::data::mod_sets::boreal_airborne_dr(
        crate::data::mod_sets::count_set("boreal", mods, tenno, base.exalted),
    );
    let proton_wall_latch_multiplier = crate::data::mod_sets::proton_damage_multiplier(
        crate::data::mod_sets::count_set("proton", mods, tenno, false),
    );

    // Accuracy scales the base envelope before flat spread additions.
    let effective_base_spread = base.spread.or_else(|| {
        ((added_spread > 0.0 || stacked_spread.is_some()) && !base.form.is_melee()).then_some(crate::model::SpreadSpec {
            min_deg: 0.0,
            max_deg: 0.0,
            sampling: Some(crate::model::SpreadSampling {
                horizontal_ratio: 0.5,
                uniform: false,
                hip_min_deg: Some(0.0),
                hip_max_deg: Some(0.0),
            }),
        })
    });
    let spread_scaling = effective_base_spread.map(|s| {
        let bonus = indirect
            .iter()
            .find(|(st, _)| *st == IndirectStat::Accuracy)
            .map_or(0.0, |(_, v)| *v);
        let (min, max) = match s.sampling.filter(|_| !tenno.state.aiming) {
            Some(profile) => (profile.hip_min_deg.unwrap_or(s.min_deg), profile.hip_max_deg.unwrap_or(s.max_deg)),
            None => (s.min_deg, s.max_deg),
        };
        crate::model::SpreadScaling {
            base: Spread { min_deg: min, max_deg: max, sampling: s.sampling },
            accuracy_bonus: bonus,
            added_spread,
            runtime: crate::model::SpreadRuntime {
                stacked_spread,
                ..base.spread_runtime[usize::from(!tenno.state.aiming)]
            },
        }
    });
    let spread = spread_scaling.map(|s| s.resolved(0.0));

    // BEAM LENGTH: the weapon's reach, and the ONE bracket the wiki states for
    // it — VERBATIM (Galvanized Acceleration, Notes): *"Sinister Reach will not
    // be affected by this mod as it gives a flat beam length increase AFTER
    // percent bonuses."* So the flat metres land outside the percentage, which
    // is the opposite of how every damage bucket in this engine works and is
    // worth 3.6 m on a 20 m beam carrying both.
    //
    // INFINITY IS THE ORDINARY CASE and needs no arm of its own: a weapon that
    // declares no range keeps one under any bonus, which is also what makes
    // "only affects the Panthera's alt-fire" and "only the Phantasma's primary
    // fire" fall out of the data rather than being transcribed — the entry
    // those notes exclude is the one with no range to extend.
    //
    // A CHAIN IS NOT THE BEAM. "Weapon Range Mods (like Sinister Reach) no
    // longer affect the distance of chains for chainable Beam weapons (like the
    // Amprex). Main Beam distance is still affected by them" (Update 22.14), and
    // `chain_range_m` is a separate field this never touches.
    let beam_range_flat: f64 = indirect
        .iter()
        .filter(|(s, _)| *s == IndirectStat::BeamRange)
        .map(|(_, v)| *v)
        .sum();
    // Ballista Measure extends direct falloff and beam reach. Radial
    // falloff and projectile velocity have separate upgrades.
    let range_bonus: f64 = indirect.iter()
        .filter(|(s, _)| *s == IndirectStat::Range)
        .map(|(_, v)| *v).sum();
    let beam_range_pct: f64 = range_bonus + indirect
        .iter()
        .filter(|(s, _)| *s == IndirectStat::BeamRangePercent)
        .map(|(_, v)| *v)
        .sum::<f64>();
    let beam_range_m = {
        // …AND MELEE REACH, which is the same quantity by another name: a
        // hammer's 2.5 m is the distance a body has to stand within to be hit,
        // exactly as a beam's range is. Reach and Primed Reach add METRES —
        // DE's own cards say `+2.3 Range` and `+3 Range` — so they join `flat`
        // rather than `pct`, and on a hammer Primed Reach more than doubles it.
        let ranged = base.follow_through.is_none() && base.combo_script.iter().any(|h|
            h.event_timing.is_some_and(|e| matches!(e.kind, crate::model::MeleeEventKind::Ranged)));
        let melee_range = if ranged { 0.0 } else { melee_range_add + base.evo_melee_range_m };
        (base.range_m * (1.0 + beam_range_pct) + beam_range_flat + melee_range).max(0.0)
    };

    // Punch-through depth in metres (`docs/MECHANICS.md` §Punch Through):
    // - Contact AoE (`BlastKind` excluding `Terminal`/`InFlight`) and `lingering`
    //   clouds refuse punch-through mods unless `punch_through_mods` overrides.
    // - Continuous beams with `damage_radius_m > 0` suppress surface punch-through
    //   before reading innate depth or mods; avatar pierce stays separate.
    let beam_radius_locks_pt = base.beam.is_some_and(|b| b.damage_radius_m > 0.0);
    let contact_blast = base
        .radial
        .as_ref()
        .is_some_and(|r| !matches!(r.blast_kind, crate::model::BlastKind::Terminal | crate::model::BlastKind::InFlight));
    let takes_mods = volatile_variant_instant_barb
        || base
            .punch_through_mods
            .unwrap_or(!contact_blast && !beam_radius_locks_pt && base.lingering.is_none());
    // A CHANCE TO EXPLODE ON A BOUNCE TAKES IT ALL AWAY — the Volatile cards'
    // own *"(Disables Punch Through)"*: a glaive that passed through bodies
    // would never bounce off one.
    let punch_through_m = if explode_on_bounce > 0.0
        || thrown_bounce.is_some_and(|b| b.explosion_chance > 0.0)
        || beam_radius_locks_pt
    {
        0.0
    } else if base.ballistics.is_some_and(|b| b.infinite_puncture_depth) {
        crate::rules::space::INFINITE_PUNCH_THROUGH_M
    } else if !takes_mods {
        base.punch_through_m
    } else {
        base.punch_through_m
            + gate(GatedGrant::PunchThrough)
            + indirect
                .iter()
                .filter(|(s, _)| *s == IndirectStat::PunchThrough)
                .map(|(_, v)| *v)
                .sum::<f64>()
    }
    .max(0.0);

    // ONE PROJECTILE SPEED BRACKET, paid twice: it stretches the falloff
    // window and it shortens the flight.
    let ps = (1.0
        + indirect
            .iter()
            .find(|(s, _)| *s == IndirectStat::ProjectileSpeed)
            .map_or(0.0, |(_, v)| *v))
    .max(0.0);
    let falloff = base.falloff.as_ref().map(|f| {
        // DE's `Reduction` is the share REMOVED at the far end, so the share
        // kept is its complement: Hek's 0.8 is the page's "100% to 20%".
        Falloff::from_spec(f, ps * (1.0 + range_bonus))
    });
    let projectile_speed_mps = base.projectile_speed_mps
        .map(|v| crate::rules::sim::projectile_initial_speed(v, v * ps));
    let projectile_range_scale = match (base.projectile_speed_mps, projectile_speed_mps) {
        (Some(base_v), Some(eff_v)) if base_v > 0.0 => eff_v / base_v,
        _ if base.form.is_throw() => ps,
        _ => 1.0,
    };

    let melee_heavy = base.melee_heavy.as_ref().map(|b| Box::new(resolve_for(b, mods, policy, tenno)));
    let stance_heavy = mods.iter().find_map(|m| m.stance)
        .and_then(|c| c.iter().find(|(f, _)| *f == "heavy").map(|(_, h)| *h))
        .filter(|h| h.iter().any(|r| r.event_timing.is_some()))
        .filter(|h| h.iter().all(|r| r.event_timing.is_none_or(|e| !matches!(e.kind, crate::model::MeleeEventKind::Throw | crate::model::MeleeEventKind::Ranged))))
        .filter(|_| melee_heavy.is_none() && !base.keep_own_combo)
        .filter(|_| !base.combo_script.iter().any(|h| h.profile.is_some() || h.event_timing.is_some_and(|e|
            matches!(e.kind, crate::model::MeleeEventKind::Ranged))))
        .or_else(|| (!base.heavy_script.is_empty()).then_some(base.heavy_script.as_slice()));
    let heavy = stance_heavy.filter(|_| base.tennokai_can_convert).map(|script| {
        let input = script[0].event_timing.unwrap().input;
        let first = script.iter().take_while(|h| h.event_timing.unwrap().input == input);
        crate::model::HeavyAttack {
            multiplier: first.clone().map(|h| h.multiplier * f64::from(h.hits)).sum(),
            windup_seconds: first.clone().map(|h| {
                if h.event_timing.is_some_and(|e| e.weapon_charge) {
                    base.heavy.map_or(h.windup_seconds, |b| b.windup_seconds)
                } else { h.windup_seconds }
            }).sum(),
            swing_seconds: first.map(|h| h.delay_seconds).sum(),
        }
    }).or(base.heavy).filter(|_| base.tennokai_can_convert || base.form == crate::model::FormKind::Heavy);
    let critical_inputs = {
            let selected = CriticalInputs::selected(base.base_crit_chance + cc_from_sc,
                quantize_base_crit_damage(base.base_crit_damage + prelude_cd + gate(GatedGrant::BaseCritDamage)),
                cc, cd, base.post_mod_crit_chance + post_mod_cc_extra, fb.final_crit_damage);
            if let Some((_, below)) = base.crit_multiplier_below_crit_chance.filter(|_| prelude_cd > 0.0) {
                selected.with_damage_gate(quantize_base_crit_damage(base.base_crit_damage + gate(GatedGrant::BaseCritDamage)), below, cd, fb.final_crit_damage)
            } else { selected }
    };
    ResolvedPanel {
        effective_aiming: tenno.state.aiming,
        additional_projectile,
        heavy_damage_mods_apply: base.heavy_damage_mods_apply,
        combo_damage_applies: base.combo_damage_applies,
        wait_for_lingering: base.wait_for_lingering,
        damage_loss_per_body: base.damage_loss_per_body,
        melee_damage_mods_apply: base.melee_damage_mods_apply,
        universal_damage_mods_apply: base.universal_damage_mods_apply,
        form: base.form,
        alt_fire_toggles: base.alt_fire_toggles,
        class: base.class,
        summoned_by: base.summoned_by,
        triggers_pistol_ammo: base.slot == "secondary" && !base.excludes_pistoleer,
        slot: base.slot,
        mod_pools: base.mod_pools,
        punch_through_m,
        infinite_body_punch_through: base.infinite_body_punch_through,
        projectile_width_m: base.projectile_width_m,
        projectile_speed_mps,
        homing: base.homing,
        projectile_reverse_query: base.projectile_reverse_query,
        // A THROWN GLAIVE OR FINITE-LIVED PROJECTILE FLIES FURTHER AS IT FLIES FASTER
        // (maximum flight lifetime is invariant to projectile speed).
        range_m: beam_range_m * projectile_range_scale,
        unmodded_range_m: base.range_m,
        base_projectile_speed_scale: ps,
        damage,
        adaptive_element,
        resting,
        per_hit_element,
        radial,
        cluster,
        reload_grenade,
        reload_cold_radius_per_round_m: base.reload_cold_radius_per_round_m.map(|m| m * (1.0 + br).max(0.0)),
        cold_trail: base.cold_trail,
        blob,
        embed,
        spread,
        spread_scaling,
        falloff,
        lingering,
        slash_on_crit,
        ammo_efficiency,
        crit_tier_upgrade_chance,
        continuous: base.continuous,
        field_duration_on_empty_reload: base.field_duration_on_empty_reload,
        multishot_beyond_range: base.multishot_beyond_range,
        base_damage_if_no_enemy_within: if locked_stat("base_damage") {
            Vec::new()
        } else {
            base_damage_if_no_enemy_within
        },
        base_damage_beyond_target_range: if locked_stat("base_damage") {
            Vec::new()
        } else {
            base_damage_beyond_target_range
        },
        multishot_on_last_round: ms_last_round,
        // Locked the same way: an Acuity says "set to its default ignoring
        // other bonuses", and a bigger base for one burst is a bonus.
        base_multishot_on_last_round: if locked_stat("multishot") {
            0.0
        } else {
            base.base_multishot_on_last_round
        },
        multishot_ammo_bonus: base.multishot_ammo_bonus,
        gauge_form: base.gauge_form,
        // Blast Range reaches the beam's sphere too — wiki: "The 2.3 meter
        // damage radius from the point of impact CAN benefit from Firestorm
        // (Primed)." Same `br` bucket the radial and the field use.
        beam: base.beam.map(|b| BeamGeometry {
            damage_radius_m: b.damage_radius_m * (1.0 + br),
            ..b
        }),
        ricochet,
        rebound_blast: base.rebound_blast,
        ballistics: base.ballistics,
        melee_sweep: base.melee_sweep,
        melee_sweep_dual: base.melee_sweep_dual,
        glaive_3d: base.glaive_3d,
        ranged_melee_3d: base.ranged_melee_3d,
        beast_melee_3d: base.beast_melee_3d,
        radial_impulse: crate::data::unified_3d::radial_impulse_spec(base.weapon_id)
            .or_else(|| crate::data::unified_3d::radial_impulse_spec(base.group_id)),
        self_stagger_reduction: indirect
            .iter()
            .filter(|(stat, _)| *stat == IndirectStat::SelfStagger)
            .map(|(_, value)| value)
            .sum::<f64>()
            .clamp(0.0, 1.0),
        ignore_headshot_bonus: base.ignore_headshot_bonus,
        radial_first: base.radial_first,
        wave_ignore_headshot: base.wave_ignore_headshot,
        thrown_bounce,
        unaimed_headshot_chance: base.unaimed_headshot_chance,
        // A FIRE-RATE MOD SHORTENS THE WIND-UP, the same bucket and the same
        // reciprocal application the throw animation and a charge draw get.
        windup_seconds: base.windup_seconds / (1.0 + fr).max(1e-9),
        // ---- MELEE ------------------------------------------------------
        //
        // THE SCRIPT COMES ACROSS AT 1.0x, which is what the stance publishes,
        // and the FIGHT divides by the live attack speed.
        //
        // Scaling it here by `1 + fr` is wrong twice over: it misses the
        // WEAPON's own attack speed (a Magistar swings at 0.833x, so its 3.00 s
        // combo takes 3.60 s — 66 swings a minute against 80), and it freezes
        // the answer at build time where no live buff can reach it.
        // `panel.fire_rate` is the whole attack speed in one number, so the
        // loop divides by it as a charge weapon divides its draw.
        // THE WIND-UP IS SHORTENED HERE and the DELAY is not, which is the two
        // clocks made concrete: this bucket is Killing Blow's and the two
        // evolutions', and the delay divides by the live attack speed in the
        // fight loop where a buff can still reach it.
        // AND THE STANCE DECIDES WHICH SCRIPT IT IS. A stance mod publishes a
        // combo per FORM, and installing one REPLACES the entry's own — so the
        // same weapon in the same mode is a different sequence of swings under
        // Crushing Ruin and under Shattering Storm. The entry's own script is
        // the UNSTANCED fallback, which is what an empty stance slot gives you.
        heavy_script: if let Some(mh) = melee_heavy.as_deref() {
            mh.combo_script.clone()
        } else {
            stance_heavy.map_or_else(
                Vec::new,
                |h| rewrite_profile_events(h.to_vec(), &base.melee_profiles),
            )
        },
        melee_heavy,
        melee_profiles: base.melee_profiles.iter().map(|(id, profile)|
            (id.clone(), resolve_for(profile, mods, policy, tenno))).collect(),
        combo_hits_per_enemy: base.combo_hits_per_enemy,
        downed_script: base.downed_script.clone(),
        combo_script: {
            let script = mods
                .iter()
                .find_map(|m| m.stance)
                .and_then(|c| c.iter().find(|(f, _)| *f == base.form.id()).map(|(_, h)| h))
                .filter(|_| !base.keep_own_combo
                    && !(base.form == crate::model::FormKind::Heavy
                        && base.combo_script.iter().any(|h| h.profile.is_some()
                            || h.event_timing.is_some_and(|e| matches!(e.kind, crate::model::MeleeEventKind::Ranged)))))
                .map_or_else(|| base.combo_script.clone(), |h| h.to_vec());
            let mut script = if use_air_combo { base.aerial_script.to_vec() } else { script };
            if use_air_combo {
                for h in &mut script {
                    if h.profile.as_deref() == Some("aim_glide_projectile") {
                        if tenno.state.aim_gliding && base.melee_profiles.get("aim_glide_projectile").is_some_and(|p| p.glass_cast.is_some()) {
                            h.incarnon_only = false;
                            continue;
                        }
                        if tenno.state.aim_gliding && base.melee_perks.aim_glide_projectile { continue; }
                        h.profile = None;
                        h.multiplier = 0.0;
                        if let Some(timing) = &mut h.event_timing { timing.kind = crate::model::MeleeEventKind::Idle; }
                    }
                }
            }
            if base.form == crate::model::FormKind::HeavySlam && tenno.state.aim_gliding
                && base.shockwave.is_some_and(|sw| sw.shatters_glass) {
                if let Some(index) = base.aerial_script.iter().position(|h| h.profile.as_deref() == Some("aim_glide_projectile")) {
                    let mut cast = base.aerial_script[index].clone();
                    let lead: f64 = base.aerial_script[..index].iter().map(|h| h.delay_seconds).sum();
                    cast.hit_delay_seconds = Some(lead + cast.hit_delay_seconds.unwrap_or(0.0));
                    cast.delay_seconds += lead;
                    cast.incarnon_only = false;
                    cast.input_end = Some(true);
                    cast.next_swing_index = None;
                    if let Some(timing) = &mut cast.event_timing { timing.starts_input = true; timing.ends_action = true; }
                    script.insert(0, cast);
                }
            }
            let script = rewrite_profile_events(script, &base.melee_profiles);
            for (i, h) in script.iter().enumerate() {
                assert!(h.hit_delay_seconds.is_none_or(|t| t.is_finite() && t >= 0.0 && t <= h.delay_seconds),
                    "melee contact must be inside its animation segment");
                assert!(h.next_swing_index.is_none_or(|i| i < script.len()),
                    "melee loop target must name a script row");
                assert!(h.next_swing_index.is_none() || i + 1 == script.len(),
                    "only the final melee row can redirect the loop");
            }
            let last = script.len().saturating_sub(1);
            script
                .iter()
                .enumerate()
                .map(|(i, h)| crate::model::ComboHit {
                    innate_channel_weights: Default::default(),
                    channel_damage: (!h.innate_channel_weights.is_empty()).then(|| {
                        let (v, _) = build_channels(Some(&h.innate_channel_weights), &base.base_vector.scale(charge_scale), None, base_damage, true, None);
                        std::sync::Arc::new(if v.total() > 0. { v } else { DamageVector::new() })
                    }),
                    windup_seconds: (if h.event_timing.is_some_and(|e| e.throw_charge) {
                        base.throw_charge_seconds.expect("timed throw needs its weapon charge")
                    } else if h.event_timing.is_some_and(|e| e.weapon_charge) {
                        base.heavy.map_or(h.windup_seconds, |b| b.windup_seconds)
                    } else { h.windup_seconds })
                        / (1.0 + windup_speed + base.evo_heavy_windup_speed).max(1e-9),
                    // THE COMBO'S CLOSING SLAM sends the shockwave, whichever
                    // stance supplied it: *"Each heavy blade stance will trigger
                    // a shockwave on the last hit of the forward block combo"*
                    // (wiki, Tenet Exec) — the form says whether, the script when.
                    sends_shockwave: base.shockwave.is_some_and(|sw|
                        h.slam_multiplier.is_some() && (sw.all_slams || i == last)),
                    ..h.clone()
                })
                .collect()
        },
        // FOLLOW THROUGH IS NOT MODDABLE — no card in the pool moves it, and
        // the wiki's own table is per weapon class — but an EVOLUTION is
        // (Crushing Verdict's `+40% Follow Through`), so the entry's value is
        // the base and a Genesis scales it.
        follow_through: base
            .follow_through
            .map(|f| {
                let f = if base.group_id == "vinquibus_melee" && f < 1.0 && mods.iter().any(|m| m.stance.is_some()) {
                    0.5
                } else {
                    f
                };
                ((f + gate(GatedGrant::FlatFollowThrough)) * (1.0 + base.evo_follow_through_bonus)).clamp(0., 1.)
            }),
        target_preference,
        overguard_damage_bonus,
        melee_radius: base.melee_radius.map(|r| crate::model::MeleeRadius {
            radius_m: (r.radius_m + melee_range_add + base.evo_melee_range_m).max(0.0),
            max_targets: (r.max_targets as f64 + additional_targets).max(0.0) as usize,
        }),
        spends_combo: base.spends_combo,
        combo_multiplies_damage: base.combo_multiplies_damage,
        // *"Melee Combo duration cannot be reduced below 0.1 seconds"* (wiki),
        // which is a floor rather than a clamp on the bucket: a negative mod
        // could otherwise stop the counter existing at all.
        // SECONDS FIRST, THEN THE RELATIVE CARD, which is the order the cards
        // themselves imply: Body Count adds twelve seconds to the weapon's
        // five, and Corrupt Charge halves what you have. The wiki's floor is
        // applied last — *"Melee Combo duration cannot be reduced below 0.1
        // seconds"* — so a build stacking penalties still has a counter.
        // ZERO IS ITS OWN RULE: *"A zero or negative combo duration PREVENTS
        // INCREASING the combo counter"*, which is a harder stop than a 0.1 s
        // clock and is reported beside it in `combo_frozen`. A melee riven's
        // Combo Duration malus is what reaches it — -7.3 s at disposition 1.2
        // against a five-second weapon.
        combo_duration_seconds: ((base.combo_duration_seconds + combo_duration_add)
            * combo_duration_mult)
            .max(0.1),
        combo_frozen: (base.combo_duration_seconds + combo_duration_add) * combo_duration_mult
            <= 0.0,
        // STRAIGHT THROUGH: no mod touches it, and the caller is what needs it
        // — resolving the same weapon a second time without the tier that
        // states it is how the un-armed half of the fight is built.
        melee_incarnon: base.melee_incarnon,
        // …PLUS WHAT A GENESIS OPENS THE COUNTER AT. The Magistar's Incarnon
        // Form is +30, which is 0.75 s of refill against a 0.8 s wind-up.
        initial_combo: initial_combo + base.evo_initial_combo,
        // *"stacks additively and is capped at 90%; with both Focus Energy and
        // Reflex Coil, 10% of the combo counter will still be consumed"*.
        heavy_attack_efficiency: heavy_efficiency.clamp(0.0, 0.9),
        slam,
        secondary_slam,
        heavy_radial,
        combo_tier_heat,
        glaive_pods,
        reload_return,
        sticky_grenade_chance,
        impact_explosion,
        shockwave: base.shockwave,
        // THE HEAVY'S WIND-UP TAKES THE SAME BUCKET the script's does, because
        // it is the same clock: a Tennokai swing is a heavy attack, and the
        // window's own speed bonus is on top of whatever the build bought.
        heavy: heavy.map(|h| crate::model::HeavyAttack {
            windup_seconds: h.windup_seconds
                / (1.0 + windup_speed + base.evo_heavy_windup_speed).max(1e-9),
            ..h
        }),
        tennokai: Tennokai {
            // Tennokai skips heavy charge while retaining the heavy animation's events.
            windup_seconds: 0.0,
            ..tk
        },
        crit_chance_per_combo: cc_per_combo + set_crit_per_combo,
        status_chance_per_combo: sc_per_combo,
        combo_count_chance,
        combo_count_chance_on_lifted,
        combo_gain_chance,
        combo_count_on_slam_hit: base.evo_combo_count_on_slam_hit,
        combo_count_on_status_hit: base.evo_combo_count_on_status_hit,
        spectral_dagger,
        base_armor_strip_on_impact,
        status_vulnerability_on_heated_hit,
        heavy_random_status_at_combo,
        combo_chance_on_bleed,
        blocked_damage_storage,
        blocking_ally_transfer,
        ally_transfer_radius,
        gore_chance,
        heavy_teleport_range,
        evolution_field: base.melee_perks.field.map(|field| {
            let element = if field.heavy_slam { DamageType::Heat } else { DamageType::Toxin };
            let innate = field.damage + if field.heavy_slam { 0.0 } else { base.unswung_base };
            let (damage, modified_base) = build_in(&DamageVector::new().with(element, innate), None,
                if field.heavy_slam { base_damage - base.evo_base_damage_bonus } else { base_damage }, true, None);
            ResolvedLingering {
                damage, modified_base, base_crit_damage: 1.0, crit_damage: 1.0,
                status_chance: field.status_chance, radius_m: field.radius_m, duration_seconds: field.seconds, tick_rate: 1.0,
                first_tick_delay_seconds: field.first_tick, ..Default::default()
            }
        }),
        melee_perks: crate::model::MeleePerks {
            block_combo_chance: gate(GatedGrant::BlockComboChance),
            stance_slam_flat_fraction: base.slam.as_ref().filter(|r| r.base_vector.total() > 0.)
                .map_or(0., |r| (base.unswung_base / r.base_vector.total()).clamp(0., 1.)),
            ..base.melee_perks
        },
        unmodded_puncture: base.base_vector.get(DamageType::Puncture) * (1.0 + base_damage),
        windup_bonus: windup_speed + base.evo_heavy_windup_speed,
        ground_finisher_damage,
        heavy_shock_fraction,
        status_chance_on_lifted,
        heavy_attack_damage: heavy_damage,
        slam_damage,
        slam_pull_radius_m,
        saxum_set,
        jugulus_set,
        mecha_set,
        mecha_empowered_bonus,
        hunter_slash_damage_bonus,
        tek_set,
        strain_set,
        strain_infection_crit_damage_per_cyst,
        aero_set,
        carnis_set,
        motus_airborne_block,
        boreal_airborne_dr,
        proton_wall_latch_multiplier,
        no_magazine: base.no_magazine,
        is_battery_or_tome: base.is_battery_or_tome,
        // THE ORB'S GEOMETRY, MODDED — and one of the three distances is NOT.
        //
        // The orb's REACH and its detonation RADIUS take the blast-radius
        // bucket; a chain HOP does not, and stays at the six metres the page
        // gives it however much Fulmination is on the build. That asymmetry is the whole reason the hop's range is
        // carried as its own field rather than read off the reach: the two are
        // the same number today and only one of them moves.
        //
        // MULTISHOT lands in the chain COUNT rather than making a second orb,
        // which is why it is added here, where the resolved multishot is,
        // instead of in the fight.
        orb: base.orb.map(|o| ResolvedOrb {
            fuse_seconds: o.fuse_seconds,
            strike_interval_seconds: o.strike_interval_seconds,
            strike_radius_m: o.strike_radius_m * (1.0 + br),
            launch_speed_mps: o.speed_mps,
            speed_after_contact_mps: o.speed_after_contact_mps,
            // FLOOR, not a coin — measured (M63). A panel reading x2.1 hits
            // six bodies every strike, never five and never seven, which is
            // what tells `3 x multishot` apart from `multishot + 2`.
            chain_bodies: (o.chain_bodies_per_multishot
                * own_multishot
                * (1.0 + evo_ms_bonus + multishot))
                .floor()
                .max(1.0) as u32,
            chain_range_m: o.chain_range_m,
            chain_damage_per_hop: o.chain_damage_per_hop,
            // A FIRE-RATE MOD SPEEDS THE THROW UP, which is
            // the same bucket and the same reciprocal application a charge
            // draw gets: the animation is divided by what the bucket did.
            throw_seconds: o.throw_seconds / (1.0 + fr).max(1e-9),
            recovery_seconds: o.recovery_seconds / (1.0 + fr).max(1e-9),
            unaimed_headshot_chance: base.unaimed_headshot_chance,
        }),
        // THE RECHARGE CLOCK, unmodded — see `ResolvedMeter`.
        meter: base.meter.map(|m| ResolvedMeter {
            seconds_to_fill: m.seconds_to_fill,
            seconds_per_hit: m.seconds_per_hit,
            seconds_per_ammo_pickup: m.seconds_per_ammo_pickup,
        }),
        modified_base,
        extra_hit_reads_shift: reads_shift(base.extra_hit_reads),
        // Elemental Excess adds its crit/status FLAT, after the mod
        // multiply (wiki) — a different layer from the base-stat one.
        critical_inputs: Some(critical_inputs),
        crit_chance: critical_inputs.chance(0.0, 0.0),
        // A GATED "+Nx Base Critical Damage Multiplier" joins the BASE, so the
        // crit-damage mods multiply it — which is what "Base" earns on the card.
        // …AND THE FIGHT'S FINAL CRIT DAMAGE after every relative bonus.
        // QUANTIZED where the flat grants have joined and before the relative
        // mods (MECHANICS §Quantization, M117).
        crit_damage: critical_inputs.damage(critical_inputs.chance(0.0, 0.0), 0.0, 0.0),
        // What the line above added, in the same post-mod units, so the sim
        // subtracts exactly what was granted — including through a crit-damage
        // LOCK, which zeroes `cd` for both expressions at once.
        crit_multiplier_below_crit_chance: base
            .crit_multiplier_below_crit_chance
            .filter(|_| prelude_cd > 0.0)
            .map(|(_, below)| {
                let without = base.base_crit_damage + gate(GatedGrant::BaseCritDamage);
                let granted = quantize_base_crit_damage(without + prelude_cd) - quantize_base_crit_damage(without);
                (granted * (1.0 + cd), below)
            }),
        // No upper clamp: status chance ABOVE 100% is meaningful (a
        // guaranteed proc plus an extra roll) — DT resolves to 129%.
        status_chance: relative_for(UpgradeType::WEAPON_PROC_CHANCE, base.base_status_chance + sc_from_cc, sc,
            base.post_mod_status_chance + post_mod_status_chance).max(0.0),
        base_crit_chance: base.base_crit_chance,
        base_crit_damage: quantize_base_crit_damage(base.base_crit_damage),
        base_status_chance: base.base_status_chance,
        fire_rate: base.refire.modified_rate(base.base_fire_rate, stacking_add(fr, evo_fr_bonus)),
        base_fire_rate: base.base_fire_rate,
        refire: base.refire,
        // A charged weapon's fire-rate bonuses DIVIDE the draw instead of
        // multiplying a rate (wiki Fire Rate: on charge weapons the bonus
        // "decreases the charge time"). Same bucket, reciprocal application —
        // and on a bow the bucket already carries the x2.
        // The DRAW's divisor. Charge-rate bonuses always count; fire-rate
        // ones count only where the weapon lets them (an Arch-Gun does not).
        charge_ammo_per_second: base.charge_ammo_per_second,
        sustained_fire_rate: base.sustained_fire_rate,
        // Whichever one the field above resolved from — the weapon's if it has
        // one, otherwise the mod's.
        lingering_base: base.lingering.clone().or(granted),
        battery: base.battery,
        recharge_per_second: base.recharge_per_second,
        echo_multiplier: base.echo_multiplier,
        // A MAGAZINE-EATING CHARGE STATES ITS OWN TIME. `magazine / rate`
        // seconds, because that is how long the magazine takes to be spent —
        // so a magazine mod lengthens the charge as well as paying for the
        // damage it buys. Charge-speed bonuses still divide it: they raise the
        // RATE, which is the same thing as shortening the draw.
        charge_seconds: match (base.charge_ammo_per_second, base.charge_seconds) {
            (Some(rate), _) if rate > 0.0 => {
                let from_rate = if base.fire_rate_shortens_draw {
                    fr + evo_fr_bonus
                } else {
                    0.0
                };
                Some(crate::rules::sim::charge_time(mag_size * charge_ratio / rate, cr + from_rate))
            }
            _ => base.charge_seconds.map(|c| {
            let from_rate = if base.fire_rate_shortens_draw {
                fr + evo_fr_bonus
            } else {
                0.0
            };
            let c = if base.bespoke.as_ref().is_some_and(|b| b.charge_volley) {
                c * (mag_size * charge_ratio).max(1.0)
            } else {
                base.bespoke.as_ref().and_then(|b| b.charge_input.as_ref())
                    .zip(tenno.state.charge_release_ratio).map_or(c, |(rule, fraction)| rule.full_seconds * fraction)
            };
            crate::rules::sim::charge_time(c, cr + from_rate) + base.post_charge_hold_seconds
            }),
        },
        charge_speed: (base.charge_seconds.is_some() || base.charge_ammo_per_second.is_some())
            .then_some(crate::model::ChargeSpeed {
                hold_seconds: base.post_charge_hold_seconds,
                multiplier: 1.0 + cr + if base.fire_rate_shortens_draw { fr + evo_fr_bonus } else { 0.0 },
                fire_rate: base.fire_rate_shortens_draw,
            }),
        // …AND IT COSTS THE WHOLE MAGAZINE. "Charging consumes ammo, up to a
        // full magazine on full charge" — so the shot's price is the magazine
        // it just spent, which is also why a bigger magazine is not free.
        ammo_cost: match base.charge_ammo_per_second {
            Some(rate) if rate > 0.0 => charge_rounds,
            _ if base.bespoke.as_ref().is_some_and(|b| b.charge_volley) => {
                (mag_size * charge_ratio + 1e-9).floor().clamp(1.0, mag_size)
            }
            _ => base.ammo_cost,
        },
        headshot_bonus_multiplicative: base.headshot_bonus_multiplicative,
        charge_cadence: base.charge_cadence,
        bow_cycle: base.bow_cycle.map(|b| crate::model::BowCycle {
            nock_seconds: b.nock_seconds / crate::rules::sim::time_divisor(1.0 + rl),
            ..b
        }),
        // A fire-rate bonus shortens the gap WITHIN a burst as well as the gap
        // between bursts (wiki: it "affect[s] both the speed of the burst as
        // well as the time between bursts"), which is what makes a burst
        // weapon scale linearly like every other gun.
        //
        // The `.max(1.0)` is the wiki's one exception, stated outright: "Burst
        // Delay is not affected by net negative Fire Rate bonuses." So Critical
        // Delay stretches the gap between bursts and leaves the burst itself
        // alone — the weapon keeps more of its rate than the card's number
        // suggests, and only a burst weapon does that.
        burst: base.burst.map(|b| crate::model::BurstSpec {
            count: if base.bespoke.as_ref().is_some_and(|bs| bs.burst_empties_magazine) {
                mag_size.round().max(1.0) as u32
            } else {
                b.count
            },
            delay_seconds: if base.bespoke.as_ref().is_some_and(|bs| bs.fixed_burst_delay) {
                b.delay_seconds
            } else {
                b.delay_seconds / (1.0 + fr + evo_fr_bonus).max(1.0)
            },
        }),
        // THE SCOPE'S OWN HEADSHOT BONUS joins this bracket rather than
        // multiplying it — *"These zoom buffs ... generally stack additively
        // with similar buffs from mods"* (wiki `Sniper Rifle` §Zoom Buffs) —
        // and it is paid only while aiming, for the same reason the combo is.
        // `tenno` here is already the aim-corrected one, so an Incarnon form
        // that cannot zoom pays nothing without knowing why.
        headshot_damage_bonus: base.headshot_damage_bonus
            + headshot_damage
            + zoom.headshot_damage,
        weakness_bonus: base.weakness_bonus,
        noncrit_bonus,
        stacking_buffs: base
            .stacking_buffs
            .iter()
            .chain(mod_buffs.iter())
            .filter(|b| !locked_stat(b.grant.locked_stat()) && !folded(b))
            // A LOCKED STAT TAKES ITS BUFFS WITH IT, and they go rather than
            // going quiet: a card that opens, stacks and grants nothing is a
            // measurement a player cannot make (the rule `check_equip_rules`
            // asserts — "a buff whose only grant is that stat is not offered").
            // Every one of these grants exactly one stat, so the filter is the
            // whole rule.
            .map(|b| StackingBuff {
                grant: if base.slot == "melee" && b.grant == BuffGrant::BaseDamage
                    && (!base.melee_damage_mods_apply || !base.universal_damage_mods_apply) {
                    BuffGrant::MeleeDamage
                } else { b.grant },
                // Profiles share runtime stack indices; mask a grant without removing its seat.
                per_stack: if !base.melee_damage_mods_apply && base.slot == "melee"
                    && matches!(b.grant, BuffGrant::BaseDamage | BuffGrant::FlatBaseDamage | BuffGrant::MeleeDamage) {
                    0.0
                } else { match b.grant {
                    // ONE conversion: a FireRate buff arrives as a fraction of
                    // the base rate and leaves as the absolute rate it is worth,
                    // because the sim adds it inside the bracket fire-rate mods
                    // live in.
                    BuffGrant::FireRate => base.base_fire_rate * b.per_stack,
                    // …and the same trick for a FLAT base-damage add, which
                    // arrives as the number on the card and leaves as the share
                    // of the base-damage bucket worth the same thing. The mods
                    // are in by now, so `(1 + base_damage) / base` is a constant — and it
                    // is what preserves the one difference that matters: this
                    // is not diluted by Serration, because the equivalent share
                    // grows with `base_damage` exactly as fast as the bucket does.
                    BuffGrant::FlatBaseDamage => {
                        let unmodded = base.base_vector.total();
                        if unmodded > 0.0 {
                            b.per_stack * (1.0 + base_damage) / unmodded
                        } else {
                            0.0
                        }
                    }
                    // …and once more for a BASE crit-damage add, which arrives
                    // as the "+1x" on the card and leaves as the post-mod
                    // multiplier it is worth. Same reason as the two above: the
                    // sim adds it to a total the mods are already inside.
                    BuffGrant::BaseCritDamage => b.per_stack * (1.0 + cd),
                    // …and a punch-through grant obeys the rule the static
                    // metres do: an attack that takes no punch-through mods
                    // takes none from a card either (`takes_mods` above).
                    BuffGrant::PunchThrough if !takes_mods => 0.0,
                    _ => b.per_stack,
                } },
                // …and the same conversion for HOW MANY a trigger grants: 0
                // means "one per shell loaded", which is the modded magazine.
                // It cannot be resolved earlier — the magazine does not exist
                // until the mods are in — and it is what makes a magazine mod
                // a trade rather than a free stat on a by-round reloader.
                stacks_per_trigger: if b.stacks_per_trigger == 0 {
                    mag_size.max(1.0) as u32
                } else {
                    b.stacks_per_trigger
                },
                per_shell: b.stacks_per_trigger == 0,
                // NO OPENING STACKS of its own: a pile you can be caught
                // without is earned by the fight, and one the player builds
                // alone carries the count the precombat list presses toward.
                initial_stacks: b.initial_stacks,
                ..*b
            })
            .collect(),
        multishot: {
            let fixed = if base.has_central_beam && own_multishot > 1.0 { 1.0 } else { 0.0 };
            fixed + relative_for(
                UpgradeType::WEAPON_FIRE_ITERATIONS,
                own_multishot - fixed,
                stacking_add(evo_ms_bonus, multishot),
                0.0,
            )
        },
        base_multishot: own_multishot,
        has_central_beam: base.has_central_beam,
        // Magazine capacity: +% of base, rounded to the nearest whole round.
        // A charge-backed Incarnon magazine is a fixed resource OUTSIDE the
        // ammo system — magazine mods are inert, so it never scales.
        magazine_size: mag_size,
        // Reserve: +% of base, the same shape as the magazine, and floored
        // for the same reason — a fraction of a round is not a round. The
        // bonus is the Ammo Reserve bucket the panel already shows, which is
        // where Ammo Chain and a riven's Ammo Maximum land.
        unmodded_reserve: base.ammo_reserve,
        ammo_reserve: ((base.ammo_reserve
            + base
                .bespoke
                .as_ref()
                .and_then(|b| b.signature.as_ref())
                .filter(|s| s.matches(&tenno.id))
                .map_or(0.0, |s| s.flat_ammo_max))
            * (1.0
                + indirect
                    .iter()
                    .find(|(s, _)| *s == IndirectStat::AmmoMax)
                    .map_or(0.0, |(_, v)| *v)))
        .floor(),
        has_reserve: base.has_reserve,
        ammo_pickup: base.ammo_pickup,
        ammo_conversion: indirect
            .iter()
            .find(|(s, _)| *s == IndirectStat::AmmoConversion)
            .map_or(0.0, |(_, v)| *v),
        no_resupply: base.no_resupply,
        super_crit_on_status: base.super_crit_on_status,
        bespoke: {
            if let Some((_, radius, _)) = bespoke.as_mut().and_then(|b| b.discharge_bank.as_mut()) {
                *radius *= 1. + br;
            }
            if overshield_damage != 0. {
                bespoke.get_or_insert_with(Default::default).overshield_damage = overshield_damage;
            }
            if let Some(spec) = bespoke.as_mut().filter(|_| base.base_vector.total() > 0.) {
                // Same conversion as BuffGrant::FlatBaseDamage. CO keeps its own base.
                spec.flat_damage_scale = (1. + base_damage) / base.base_vector.total();
            }
            bespoke
        },
        empty_reload_radial,
        heavy_status: base.heavy_status,
        physical_mod_bonus: base.physical_mods.as_ref().map(|_| Box::new(physical_bonus)),
        weakpoint_stacks: base.weakpoint_stacks,
        spawn_on_kill: base.spawn_on_kill,
        kill_streak_summon: base.kill_streak_summon,
        beam_ramp_floor: base.beam_ramp_floor,
        beam_ramp: base.beam_ramp,
        applies_microwave: base.applies_microwave,
        independent_procs: base.independent_procs,
        pins_corpses: base.pins_corpses,
            glass_cast: base.glass_cast,
            stun_on_contact_seconds: base.stun_on_contact_seconds,
            knockdown_on_contact: base.knockdown_on_contact || mod_knockdown_on_contact,
            forced_impact_range: base.forced_impact_range.map(|mut r| {
                if r.scales_with_projectile_speed {
                    r.within_m = r.within_m.map(|m| m * projectile_range_scale);
                    r.beyond_m = r.beyond_m.map(|m| m * projectile_range_scale);
                }
                r
            }),
        forced_procs: base.forced_procs.iter().copied().chain(extra_forced_procs).collect(),
        multishot_adds_damage: base.multishot_adds_damage,
        // ONE RESOLVE PER ELEMENT. The recursion terminates because the clone
        // clears `pellet_elements` — and it has to be a re-resolve rather than
        // a retyped result, because an innate element enters the elemental
        // HIERARCHY (MECHANICS §3 rule 2) and a finished vector cannot say
        // which of its Blast the mods put there.
        //
        // The whole base vector becomes `total` of the named element, which is
        // what "each projectile deals one of six elements" means: the missile
        // is that element, not a blend with it.
        pellet_damage: base
            .pellet_elements
            .iter()
            .map(|e| {
                let mut one = base.clone();
                one.pellet_elements = Vec::new();
                one.base_vector = crate::rules::damage::DamageVector::new()
                    .with(*e, base.base_vector.total());
                if let Some(r) = one.radial.as_mut() {
                    r.base_vector =
                        crate::rules::damage::DamageVector::new().with(*e, r.base_vector.total());
                }
                let p = resolve_for(&one, mods, policy, tenno);
                (p.damage, p.radial.map_or_else(DamageVector::new, |r| r.damage))
            })
            .collect(),
        attractor_seconds: base.attractor_seconds,
        lock_on: base.lock_on.map(|mut l| {
            if l.beam_auto_lock {
                l.range_m = if l.range_m <= 0.0 {
                    beam_range_m
                } else {
                    (l.range_m * (1.0 + beam_range_pct) + beam_range_flat).max(0.0)
                };
            }
            l
        }),
        tendril_max: base.tendril_max,
        tendril_range_m: if base.tendril_max > 0 {
            (base.tendril_range_m * (1.0 + beam_range_pct) + beam_range_flat).max(0.0)
        } else {
            base.tendril_range_m
        },
        tendril_acquire_deg: base.tendril_acquire_deg,
        // The mod's seconds ride the weapon's own window — see
        // `ModEffect::ComboDuration`. The counter is carried from the hip too:
        // it pays there, and only an aimed hit builds it (M117).
        sniper_combo: base.sniper_combo.map(|c| crate::model::SniperCombo {
            seconds: c.seconds + combo_seconds_bonus,
            ..c
        }),
        sniper_combo_builds: tenno.state.aiming && base.bespoke.as_ref().and_then(|b| b.lightning_chain)
            .is_none_or(|rule| zoom.magnification.unwrap_or(0.0) >= rule.combo_zoom),
        crit_chance_per_tendril: per_tendril_cc,
        crit_chance_per_hit,
        acid_shells: (acid_seen && !requires_ground_finisher).then_some(acid),
        ground_finisher_explosion: requires_ground_finisher.then_some(acid),
        consume_ammo_only_on_hit: ammo_only_on_hit,
        impact_radial,
        max_live_projectiles: base.max_live_projectiles,
        clip_charge_modded_magazine,
        radial_on_every_pierced_body: volatile_variant_instant_barb,
        spontaneous_singularity: ss_seen.then_some((ss_damage, ss_vortex_chance)),
        bursting_mass,
        simulor_parts,
        mutalist_parts,
        sc_per_tendril: per_tendril_sc,
        magazine_refill_on_kill: mag_refill,
        syndicate_radial,
        weapon_life_steal,
        // A BY-ROUND RELOAD IS PAID PER SHELL, so it grows with the modded
        // magazine. `mag_size` is the same number the magazine field above
        // reports, which is what keeps the two from disagreeing.
        reload_seconds: match (base.by_round_reload, base.bespoke.as_ref().and_then(|b| b.clip_charge)) {
            (Some((start, per, end)), _) => crate::rules::sim::reload_time(start + per * mag_size + end, rl),
            (_, Some(cc_spec)) => {
                crate::rules::sim::reload_time(cc_spec.empty_delay_seconds, rl)
                    + clip_charge_modded_magazine / cc_spec.regen_per_second.max(1e-9)
            }
            (None, None) => crate::rules::sim::reload_time(base.base_reload, rl),
        },
        by_round_reload: base.by_round_reload,
        reload_bonus: rl,
        reload_from_empty_speed: base.reload_from_empty_speed,
        // https://wiki.warframe.com/w/Pax_Seeker — mod elements multiply the
        // entire bolt, including the grip offset outside the multishot roll.
        seeker: base.seeker.map(|rule| {
            let mut input = ElementalInput::default();
            let (mut chance, mut damage) = (cc, cd);
            for m in mods {
                for e in m.effects.iter().rev() {
                    match *e {
                        ModEffect::Element(t, v) => input.push(t, v),
                        ModEffect::CombinedElement(t, v) => input.direct_secondary.push((t, v)),
                        ModEffect::CritChance(v) => chance += v,
                        ModEffect::CritDamage(v) => damage += v,
                        _ => {}
                    }
                }
            }
            let ips = DamageVector::new().with(DamageType::Puncture, 0.5).with(DamageType::Slash, 0.5);
            Box::new((rule, ResolvedLingering {
                damage: elements::combine(&ips, &input),
                critical_inputs: Some(CriticalInputs::selected(base.base_crit_chance, quantize_base_crit_damage(base.base_crit_damage),
                    chance, damage, base.post_mod_crit_chance + post_mod_cc_extra, fb.final_crit_damage)),
                forced_procs: crate::rules::damage::ForcedProcs::from_types([DamageType::Impact]),
                takes_condition_overload: true, co_behavior: Some(crate::model::CoBehavior::Independent),
                excludes_live_base_damage: true,
                ..Default::default()
            }))
        }),
        base_damage_bonus: base_damage,
        // A LOCKED base damage takes this with it, the same rule the live
        // buffs follow: a lock is "set to its default ignoring other bonuses".
        base_damage_below_half_health: if locked_stat("base_damage") { 0.0 } else { base.base_damage_below_half_health },
        // CONVERTED, and each by its OWN bucket: "+40% Base Critical Chance" is
        // multiplied by the crit-chance mods and "+2x Base Critical Damage
        // Multiplier" by the crit-damage ones, exactly as the unconditional
        // `flat_base_crit_*` grants beside them are.
        crit_chance_on_undamaged: if locked_stat("critical_chance") { 0.0 } else { base.crit_chance_on_undamaged * (1.0 + cc) },
        crit_damage_on_undamaged: if locked_stat("critical_damage") { 0.0 } else { base.crit_damage_on_undamaged * (1.0 + cd) },
        co_behavior: base.co_behavior,
        compression,
        co_base: base.co_base_pair(),
        unswung_fraction: base.unswung_fraction(),
        co_per_type: co,
        co_stack,
        multishot_stack,
        crit_chance_on_headshot,
        on_weakpoint,
        crit_chance_stack,
        power_shot_crit_per_hit: base.power_shot_crit_per_hit,
        status_damage_multiplier: relative_for(UpgradeType::WEAPON_PROC_DAMAGE, 1.0, status_damage, 0.0),
        native_status_damage_bonus: status_damage as f32,
        status_damage_of_type: tenno.shard_status_damage_of_type(base.slot),
        status_duration_multiplier: 1.0 + sdur,
        elem_dot_bonus: elem_bonus.into_iter().map(|(t, v)| (t, 1.0 + v)).collect(),
        indirect,
        recoil_runtime: base.recoil_runtime,
        faction_damage: faction_bonus,
        weakpoint_damage: wp_dmg,
        mercy_weakpoint_damage: mercy_wp_dmg,
        puncture_max_stacks_bonus,
        weakpoint_void_proc_seconds,
        headshot_multiplier: base.headshot_multiplier,
        // RELATIVE; direct-head only, so the sim uses the direct base.
        weakpoint_crit_chance_relative: wp_cc,
        bodyshot_crit_chance_multiplier: base.bodyshot_crit_chance_multiplier,
        consecutive_hit_damage: consecutive_hit.or(base.consecutive_hit_damage),
        consecutive_hit_radial_only: base.consecutive_hit_radial_only,
        consecutive_throw_damage,
        // Charge pools bypass the magazine's last-shot query.
        last_round_damage: if base.form == crate::model::FormKind::Incarnon {
            0.0
        } else {
            last_round_damage
        },
        first_round_damage,
        // The card's numbers converted into POST-MOD units, so the sim adds one
        // term and never has to know about the status bucket. Same units trick
        // `BuffGrant::FlatBaseDamage` and `BaseCritDamage` take.
        derived_status_from_crit: base
            .base_status_from_crit
            .map(|(rate, cap)| (rate * (1.0 + sc), cap * (1.0 + sc), sc_from_cc * (1.0 + sc))),
        derived_crit_from_status: base
            .base_crit_from_status
            .map(|(rate, cap)| (rate * (1.0 + cc), cap * (1.0 + cc), cc_from_sc * (1.0 + cc))),
        round_restore_on_status: base.round_restore_on_status,
        instant_reload_on_kill: base.instant_reload_on_kill,
        magazine_growth_on_empty_reload: base.magazine_growth_on_empty_reload.map(|(per, max)| {
            // A charge-backed Incarnon magazine is outside the ammo system and
            // the mods never scale it — the same exception `mag_size` makes two
            // hundred lines up, so the grant follows the magazine it grows.
            let scaled = if base.gauge_form.is_some_and(|f| !f.single_shot) { per } else { per * (1.0 + mag) };
            (scaled, max)
        }),
        crit_damage_on_kill,
        fire_rate_on_reload,
        rs_on_reload,
        armor_strip_per_puncture: base.armor_strip_per_puncture,
        strip_on_kill_in_range,
        ability_strength_bonus,
        ability_duration_bonus,
        instant_reload: base.instant_reload_on_headshot,
        headshot_streak: base.headshot_streak,
        crit_damage_below_status_count: base.crit_damage_below_status_count,
        base_damage_on_reload,
        base_damage_on_eximus_weakpoint,
        independent_status_proc: independent_status_proc.map(|(ty, chance)| {
            let modded = relative_for(UpgradeType::WEAPON_PROC_CHANCE, chance, sc,
                base.post_mod_status_chance + post_mod_status_chance);
            (ty, chance, modded)
        }),
        proc_conversion: proc_conv,
        locked: disabled.to_vec(),
    }
}

#[wfsim_gas_macro::metered]
fn rewrite_profile_events(
    script: Vec<crate::model::ComboHit>,
    profiles: &std::collections::BTreeMap<String, crate::model::WeaponBase>,
) -> Vec<crate::model::ComboHit> {
    if script.is_empty() || script.iter().any(|h| h.event_timing.is_none()) {
        return script;
    }
    let needs_drop = script.iter().any(|h| {
        h.incarnon_only && h.profile.as_ref().is_some_and(|p| !profiles.contains_key(p))
    });
    let needs_burst = script.iter().any(|h| {
        h.profile
            .as_ref()
            .and_then(|p| profiles.get(p))
            .and_then(|b| b.profile_burst)
            .is_some_and(|b| b.count > 1)
    });
    if !needs_drop && !needs_burst {
        return script;
    }
    let repeat_input = script
        .last()
        .and_then(|h| h.next_swing_index)
        .and_then(|idx| script.get(idx))
        .and_then(|h| h.event_timing)
        .map(|et| et.input);
    let mut out = Vec::with_capacity(script.len());
    let mut cursor = 0usize;
    while cursor < script.len() {
        let et0 = script[cursor].event_timing.unwrap();
        let key = (et0.input, et0.action);
        let mut end = cursor + 1;
        while end < script.len() && script[end].event_timing.map(|e| (e.input, e.action)) == Some(key) {
            end += 1;
        }
        let slice = &script[cursor..end];
        let action_dur: f64 = slice.iter().map(|r| r.delay_seconds).sum();
        let action_windup = slice[0].windup_seconds;
        let action_wc = et0.weapon_charge;
        let action_tc = et0.throw_charge;
        let mut elapsed = 0.0;
        let mut events: Vec<(f64, crate::model::ComboHit)> = Vec::new();
        for r in slice {
            let at = elapsed + r.hit_delay_seconds.unwrap_or(0.0);
            elapsed += r.delay_seconds;
            if r.incarnon_only && r.profile.as_ref().is_some_and(|p| !profiles.contains_key(p)) {
                continue;
            }
            let burst = r
                .profile
                .as_ref()
                .and_then(|p| profiles.get(p))
                .and_then(|b| b.profile_burst)
                .filter(|b| b.count > 1);
            if let Some(b) = burst {
                for shot_i in 0..b.count {
                    events.push((at + f64::from(shot_i) * b.delay_seconds, r.clone()));
                }
            } else {
                events.push((at, r.clone()));
            }
        }
        events.sort_by(|a, b| a.0.total_cmp(&b.0));
        if events.is_empty() {
            let mut idle = slice[0].clone();
            idle.profile = None;
            idle.incarnon_only = false;
            idle.multiplier = 0.0;
            idle.slam_multiplier = None;
            idle.combo_points = 0.0;
            idle.combo_points_base = 0.0;
            idle.forced_procs.clear();
            if let Some(et) = idle.event_timing.as_mut() {
                et.kind = crate::model::MeleeEventKind::Idle;
            }
            events.push((action_dur, idle));
        }
        let effective_dur = action_dur.max(events.last().map_or(action_dur, |(at, _)| *at));
        let n_ev = events.len();
        let mut prev_at = 0.0;
        for (k, (at, mut r)) in events.into_iter().enumerate() {
            let delta = (at - prev_at).max(0.0);
            prev_at = at;
            let ends_action = k + 1 == n_ev;
            let recovery = if ends_action { (effective_dur - at).max(0.0) } else { 0.0 };
            r.hit_delay_seconds = Some(delta);
            r.delay_seconds = delta + recovery;
            r.windup_seconds = if k == 0 { action_windup } else { 0.0 };
            r.input_end = Some(false);
            r.next_swing_index = None;
            if let Some(et) = r.event_timing.as_mut() {
                et.starts_input = false;
                et.ends_action = ends_action;
                et.weapon_charge = k == 0 && action_wc;
                et.throw_charge = k == 0 && action_tc;
            }
            out.push(r);
        }
        cursor = end;
    }
    let mut i = 0usize;
    while i < out.len() {
        let inp = out[i].event_timing.unwrap().input;
        let mut j = i + 1;
        while j < out.len() && out[j].event_timing.unwrap().input == inp {
            j += 1;
        }
        if let Some(et) = out[i].event_timing.as_mut() {
            et.starts_input = true;
        }
        out[j - 1].input_end = Some(true);
        i = j;
    }
    if let Some(rep_in) = repeat_input {
        let target = out
            .iter()
            .position(|r| r.event_timing.unwrap().input >= rep_in)
            .unwrap_or(0);
        if let Some(last) = out.last_mut() {
            last.next_swing_index = Some(target);
        }
    }
    out
}
