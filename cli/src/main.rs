// SPDX-License-Identifier: AGPL-3.0-or-later
//! wfsim command-line entry point.
//!
//! For now it runs the basic "shoot the training dummy" Monte Carlo: Dual
//! Toxocyst base form + Secondary Enervate, 50% headshots, 1000 runs x 10 s.
//! See `engine::fight` for the (deliberately basic) model and its assumptions.

use std::path::Path;
use wfsim_engine::data::arcanes::ArcaneFx;
use wfsim_engine::rules::damage::{DamageType, DamageVector};
use wfsim_engine::fight::{monte_carlo, BuffLock, FightParams, LockedBuff};
use wfsim_engine::target::TargetMode;
use wfsim_engine::target::{BodyPart, Foe};
use wfsim_engine::data::enemies::EnemySpec;
use wfsim_engine::model::CoBehavior;
use wfsim_engine::rules::scaling;

// ---- Demo-build fixtures (harness-local) --------------------------------
// The ENGINE knows no specific weapon; this demo harness does. Values are
// the historical calibration profile: Dual Toxocyst default build
// (Commodore's Fortune + Evolved Autoloader + Fevered Frenzy) + Secondary
// Enervate, humanoid dummy, 10 s.

fn dual_toxocyst_baseline() -> FightParams {
    FightParams {
        by_round_reload: None,
        unmodded_range_m: f64::INFINITY,
        base_projectile_speed_scale: 1.0,
        summoned_by: None,
        triggers_pistol_ammo: false,
        mercy_weakpoint_damage: 0.0,
        puncture_max_stacks_bonus: 0,
        weakpoint_void_proc_seconds: 0.0,
        status_spread_chance: 0.0,
        consume_ammo_only_on_hit: false,
        impact_radial: None,
        max_live_projectiles: None,
        clip_charge_modded_magazine: 0.0,
        radial_on_every_pierced_body: false,
        spontaneous_singularity: None,
        bursting_mass: None,
        simulor_parts: None,
        mutalist_parts: None,
        compression_keeps: 1.0,
        bespoke: None,
        resets_sentient_adaptation: false,
        is_melee_weapon: false,
        stance_slam_combo_scales: false,
        secondary_slam: None,
        heavy_radial: None,
        combo_tier_heat: None,
        glaive_pods: None,
        sticky_grenade_chance: 0.0,
        impact_explosion: None,
        reload_return: None,
        toxin_death_burst_part: None,
        empty_reload_radial: None,
        power_shot_crit_per_hit: None,
        has_central_beam: false,
        spread_scaling: None,
        live_accuracy: false,
        homing: None,
        projectile_reverse_query: false,
        scene_3d: None,
        rebound_blast: None,
        ballistics: None,
        melee_sweep: None,
        glaive_3d: None,
        ranged_melee_3d: None,
        beast_melee_3d: None,
        ignore_headshot_bonus: false,
        radial_first: false,
        wave_ignore_headshot: false,
        radial_impulse: None,
        self_stagger_reduction: 0.0,
        slam_pull_radius_m: 0.0,
        saxum_set: None,
        jugulus_set: None,
        mecha_set: None,
        mecha_empowered_bonus: 0.0,
        hunter_slash_damage_bonus: 0.0,
        tek_set: None,
        strain_set: None,
        strain_infection_crit_damage_per_cyst: 0.0,
        aero_set: None,
        carnis_set: None,
        motus_airborne_block: 0.0,
        boreal_airborne_dr: 0.0,
        proton_wall_latch_multiplier: 1.0,
        faction_damage: Vec::new(),
        additional_projectile: None,
        critical_inputs: None,
        weakness_bonus: None,
        target_preference: None,
        overguard_damage_bonus: 0.0,
        refire: wfsim_engine::model::RefireRule::Rate,
        heavy_damage_mods_apply: true,
        combo_damage_applies: true,
        wait_for_lingering: false,
        damage_loss_per_body: 0.0,
        also_acting: Vec::new(),
        frame: None,
        abilities_live: None,
        apl_inserted: Default::default(),
        form: wfsim_engine::model::FormKind::Base,
        alt_fire_toggles: false,
        sample_by: wfsim_engine::rules::metrics::RunStat::KillProgress,
        ground_finisher_explosion: None,
            acid_shells: None,
        // NOT A MELEE WEAPON: no combo counter, no script, no follow through.
        combo_script: Vec::new(),
            downed_script: Default::default(),
        heavy_script: Vec::new(),
        melee_heavy: None,
        melee_profiles: Default::default(),
        combo_hits_per_enemy: None,
        heavy_status: None,
        melee_damage_mods_apply: true,
        universal_damage_mods_apply: true,
        follow_through: None,
        melee_radius: None,
        slam: None,
        respawn_cooldown_seconds: 0.0,
        retarget_delay_seconds: 0.0,
        recoil_mode: wfsim_engine::model::RecoilMode::Off,
        infinite_health: true,
        shockwave: None,
        heavy: None,
        tennokai: wfsim_engine::model::Tennokai::default(),
        spends_combo: false,
        combo_multiplies_damage: false,
        combo_duration_seconds: 0.0,
        power_spike_decay: None,
        combo_frozen: false,
        initial_combo: 0.0,
        melee_combo_initial: 0,
        melee_combo_held: false,
        heavy_attack_efficiency: 0.0,
        crit_chance_per_combo: 0.0,
        combo_count_chance_on_lifted: 0.0,
        combo_gain_chance: 0.0,
        combo_count_on_slam_hit: 0.0,
        combo_count_on_status_hit: None,
        base_armor_strip_on_impact: 0.0,
        status_vulnerability_on_heated_hit: 0.0,
        heavy_random_status_at_combo: 0.0,
        combo_chance_on_bleed: 0.0,
        blocked_damage_storage: 0.0,
        blocking_ally_transfer: 0.0,
        ally_transfer_radius: 0.0,
        gore_chance: 0.0,
        heavy_teleport_range: 0.0,
        ground_finisher_damage: 0.0,
            evolution_field: None,
            melee_perks: Default::default(),
            windup_bonus: 0.0,
            unmodded_puncture: 0.0,
        heavy_shock_fraction: 0.0,
        status_chance_on_lifted: 0.0,
            forced_impact_range: None,
            pins_corpses: false, glass_cast: None, stun_on_contact_seconds: 0.0, knockdown_on_contact: false,
        status_chance_per_combo: 0.0,
        combo_count_chance: 0.0,
        heavy_attack_damage: 0.0,
        slam_damage: 0.0,
        // Ordinary — only the Laetum's Incarnon form differs, and this is not it.
        echo_multiplier: 1.0,
        // NO WARFRAME behind this fixture: no auras, no shards.
        squad: wfsim_engine::data::tenno::SquadEffects::default(),
        abilities: Vec::new(),
        target_id: "e1".to_string(),
        punch_through_m: 0.0,
        infinite_body_punch_through: false,
        projectile_width_m: 0.0,
        projectile_speed_mps: None,
        // AIMED: the calibration profile is a pistol pointed at a dummy.
        unaimed_headshot_chance: None,
        // …AND IT DEPLOYS NOTHING: this fixture throws no orb.
        orb: None,
        orb_strike: None,
        orb_blast: None,
        spectral_dagger: None,
        cold_trail: None,
        reload_cold_radius_per_round_m: None,
        // A ROUND LEAVES ON THE TRIGGER, like every gun but one.
        windup_seconds: 0.0,
        no_magazine: false,
        is_battery_or_tome: false,
        strip_on_kill_in_range: None,
        // NO METER: this fixture has nothing gated behind a clock, and one
        // player is behind it.
        meter: None,
        squad_size: 1,
        // No weapon: nothing to be out of range of.
        range_m: f64::INFINITY,
        super_crit_on_status: None,
        weakpoint_stacks: None,
        spawn_on_kill: None,
        kill_streak_summon: None,
        kill_streak_summon_opens_active: false,
        kill_streak_opens_at: 0,
        enervate_stacks: 0,
        influence_open: None,
        rage_open: None,
        tenno: wfsim_engine::data::tenno::default_tenno().clone(),
        // The historical calibration profile is a point-blank fight, and this
        // weapon lists no falloff to notice a range with anyway.
        falloff: None,
        // …and nothing misses: the calibration profile is a fixed reference.
        spread: None,
        player_at: wfsim_engine::rules::space::Vec2::ORIGIN,
        target_at: wfsim_engine::rules::space::Vec2::new(0.0, wfsim_engine::rules::space::CONTACT_RANGE_M),
        // Not a charge weapon: inert without charge_seconds.
        charge_cadence: wfsim_engine::model::ChargeCadence::DrawThenRate,
        bow_cycle: None,
        sustained_fire_rate: None,
        battery: None,
        rs_on_reload: 0.0,
        armor_strip_per_puncture: 0.0,
        instant_reload: None,
        headshot_streak: None,
        crit_damage_below_status_count: None,
        burst: None,
        beam_ramp_floor: 0.20,
        beam_ramp: None,
        syndicate_radial: None,
        weapon_life_steal: 0.0,
        pellet_damage: Vec::new(),
        multishot_adds_damage: false,
        sniper_combo: None,
        combo_initial: 0,
        combo_held: false,
        combo_builds: true,
        tendril_max: 0,
        tendril_range_m: 0.0,
        tendril_acquire_deg: 0.0,
        crit_chance_per_tendril: 0.0,
        sc_per_tendril: 0.0,
        tendrils_initial: 0,
        tendrils_held: false,
        magazine_refill_on_kill: 0.0,
        radial: None,
        cluster: None,
        reload_grenade: None,
        blob: None,
        embed: None,
        lingering: None,
        continuous: false,
        field_duration_on_empty_reload: 1.0,
        multishot_on_last_round: 0.0,
        base_multishot_on_last_round: 0.0,
        multishot_ammo_bonus: 0.0,
        headshot_damage_bonus: 0.0,
        noncrit_bonus: None,
        stacking_buffs: Vec::new(),
        damage: DamageVector::new()
            .with(DamageType::Impact, 7.5)
            .with(DamageType::Puncture, 60.0)
            .with(DamageType::Slash, 7.5),
        resting: None,
        per_hit_element: None,
        adaptive_element: None,
        base_crit_chance: 0.05,
        crit_tier_upgrade_chance: 0.0,
        slash_on_crit: 0.0,
        crit_multiplier: 2.0,
        crit_multiplier_below_crit_chance: None,
        unmodded_crit_chance: 0.05,
        unmodded_crit_damage: 2.0,
        status_chance: 0.37,
        base_status_chance: 0.37,
        forced_procs: Vec::new(),
        attractor_seconds: None,
        lock_on: None,
        toggle: None,
        status_duration_multiplier: 1.0,
        fire_rate: 1.0,
        unmodded_fire_rate: 1.0,
        charges_from_magazine: false,
        charge_seconds: None, // not a charge weapon (that is a bow's cadence)
        charge_speed: None,
        frenzy: false,
        locked_stats: Vec::new(),
        locked_buffs: Vec::new(),
        cycle: None,
        magazine_size: 12.0,
        reload_seconds: 2.35,
        infinite_reserve: true,
        has_reserve: true,
        recoil_runtime: None,
        // The ammo economy, inert here: an infinite reserve takes no pickups.
        ammo_drops: false,
        ammo_pickup: 0.0,
        ammo_conversion: 0.0,
        ammo_class: None,
        pickup_range_m: f64::INFINITY,
        landscape: false,
        ammo_cost: 1.0,
        headshot_bonus_multiplicative: false,
        applies_microwave: false,
        independent_procs: &[],
        last_round_damage: 0.0,
        first_round_damage: 0.0,
        base_damage_on_reload: None,
        base_damage_on_eximus_weakpoint: None,
        crit_chance_per_hit: None,
        crit_chance_per_hit_initial_stacks: 0,
        crit_chance_per_hit_held: false,
        recoil_reduction: 0.,
        unmodded_reserve: 0.,
        reserve_ammo: 72.0,
        bodyshot_damage_bonus: 0.,
        arrow_recovery: 0.,
        holstered_reload_fraction: 0.0,
        compression_multiplier: 1.0,
        compression_base_damage: 0.0,
        base_damage_below_half_health: 0.0,
        crit_chance_on_undamaged: 0.0,
        crit_damage_on_undamaged: 0.0,
        ammo_efficiency_applies: true,
        multishot: 1.0,
        base_multishot: 1.0,
        seeker: None,
        base_damage_bonus: 0.0,
        co_per_type: 0.0,
        co_behavior: CoBehavior::AdditiveWithBaseDamage,
        co_base: wfsim_engine::model::CoBase::whole(),
        unswung_fraction: 0.0,
        co_stack: None,
        multishot_stack: None,
        crit_chance_on_headshot: None,
        on_weakpoint: None,
        weakpoint_open: None,
        crit_chance_stack: None,
        status_damage_multiplier: 1.0,
        native_status_damage_bonus: None,
        status_damage_of_type: Vec::new(),
        elem_dot_bonus: Vec::new(),
        faction_multiplier: 1.0,
        dot_modified_base: None,
        extra_hit_reads_shift: 0.0,
        reload_bonus: 0.0,
        reload_from_empty_speed: 0.0,
        weakpoint_damage: 0.0,
        headshot_multiplier: None,
        weakpoint_crit_chance_relative: 0.0,
        bodyshot_crit_chance_multiplier: 1.0,
        derived_status_from_crit: None,
        derived_crit_from_status: None,
        consecutive_hit_damage: None,
        consecutive_hit_radial_only: false,
        consecutive_throw_damage: None,
        round_restore_on_status: None,
        instant_reload_on_kill: None,
        magazine_growth_on_empty_reload: None,
        crit_damage_on_kill: None,
        fire_rate_on_reload: None,
        proc_conversion: None,
        independent_status_proc: None,
        arcane: ArcaneFx {
            id: "secondary_enervate".to_string(),
            enervate_rank: Some(5),
            ..ArcaneFx::none()
        },
        body_parts: BodyPart::humanoid(),
        gauge_charging_body_parts: Vec::new(),
        foe: Foe::training_dummy(),
        duration_seconds: 10.0,
        // ONE BODY — a fixture, not a formation.
        others: Vec::new(),
        // …and the weapon points AT it.
        aim_at: None,
        beam: None,
        ricochet: None,
        thrown_bounce: None,
    }
}

/// Base form as played: Fevered Frenzy's +50 base scales the vector
/// pro-rata (75 → 125), Commodore's Fortune sets base crit to 25%; Frenzy
/// locked, Fevered pre-stacked to 20 (+100% multishot).
fn dual_toxocyst_base_params() -> FightParams {
    FightParams {
        frame: None,
        abilities_live: None,
        damage: DamageVector::new()
            .with(DamageType::Impact, 7.5)
            .with(DamageType::Puncture, 60.0)
            .with(DamageType::Slash, 7.5)
            .scale(125.0 / 75.0),
        base_crit_chance: 0.25,
        frenzy: true,
        locked_buffs: vec![BuffLock::permanent(LockedBuff::Frenzy)],
        multishot: 2.0,
        ..dual_toxocyst_baseline()
    }
}

/// Incarnon Form (pseudo-reload model, gauge locked full).
fn dual_toxocyst_incarnon_params() -> FightParams {
    FightParams {
        frame: None,
        abilities_live: None,
        damage: DamageVector::new()
            .with(DamageType::Impact, 25.0)
            .with(DamageType::Puncture, 62.5)
            .with(DamageType::Slash, 37.5),
        base_crit_chance: 0.31,
        crit_multiplier: 3.0,
        status_chance: 0.43,
        fire_rate: 4.5,
        unmodded_fire_rate: 4.5,
        frenzy: true,
        magazine_size: 270.0,
        reload_seconds: 3.35,
        ammo_efficiency_applies: false,
        multishot: 2.0,
        ..dual_toxocyst_baseline()
    }
}

fn main() {
    // transform_modes: the two Dual Toxocyst forms are separate weapons.
    let params = dual_toxocyst_base_params(); // Frenzy passive live
    let runs = 1000;
    let seed = 0xC0FFEE;

    println!("wfsim {} — dummy engagement", env!("CARGO_PKG_VERSION"));
    println!(
        "weapon: Dual Toxocyst (base, built) | {:.0} dmg (12.5I/100P/12.5S), {:.0}% crit, {:.1}x crit, {:.0}% status, {:.1} fire/s",
        params.damage.total(),
        params.base_crit_chance * 100.0,
        params.crit_multiplier,
        params.status_chance * 100.0,
        params.fire_rate,
    );
    let total_weight: f64 = params.body_parts.iter().map(|p| p.aim_weight).sum();
    let parts = params
        .body_parts
        .iter()
        .map(|p| {
            format!(
                "{} {:.0}% (x{:.1}{})",
                p.name,
                p.aim_weight / total_weight * 100.0,
                p.multiplier,
                if p.is_head { ", head" } else { "" },
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    println!(
        "perk: Secondary Enervate (max) | aim: {} | {} runs x {:.0} s",
        parts, runs, params.duration_seconds,
    );
    println!(
        "status sim v1: Stagger/Weakened/Bleed | Frenzy live (fire rate) | no elements yet | unverified"
    );
    println!();

    let s = monte_carlo(&params, runs, seed);

    println!("shots/run:        {:.0}", s.mean_shots);
    println!("crit rate:        {:.1}%", s.mean_crit_rate * 100.0);
    println!("big-crit rate:    {:.1}%", s.mean_big_crit_rate * 100.0);
    println!("headshot rate:    {:.1}%", s.mean_headshot_rate * 100.0);
    println!();
    println!("damage / {:.0}s run:", s.duration_seconds);
    println!("  mean:  {:>10.1}", s.mean_damage);
    println!("  std:   {:>10.1}", s.std_damage);
    println!("  min:   {:>10.1}", s.min_damage);
    println!("  max:   {:>10.1}", s.max_damage);
    println!(
        "  procs: {:>5.1}/run | DoT: {:>7.1} ({:.0}% of effective)",
        s.mean_procs,
        s.mean_dot_damage,
        s.mean_dot_damage / s.mean_effective_damage * 100.0,
    );
    println!();
    println!("sustained DPS:    {:.1}", s.dps);

    // Enemy library, loaded from data/enemies/ (single source of truth).
    let enemies_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../data/enemies");
    let thrax = EnemySpec::load(&enemies_dir.join("thrax_centurion.yaml"))
        .expect("load data/enemies/thrax_centurion.yaml");

    // Thrax Centurion stat table at a few interesting levels.
    println!();
    println!(
        "{} (base @L{}: {:.0} HP / {:.0} armor / {:.0} overguard):",
        thrax.name,
        thrax.stats.base_level,
        thrax.stats.health,
        thrax.stats.armor,
        thrax.stats.overguard,
    );
    println!(
        "  {:>7} {:>3}  {:>13} {:>8} {:>5} {:>13}",
        "level", "SP", "health", "armor", "DR", "overguard"
    );
    for (level, sp) in [(55u32, false), (155, true), (9999, false), (9999, true)] {
        let t = thrax
            .target_params(level, sp, false, TargetMode::InstantRespawn)
            .expect("valid thrax target");
        let armor = t.armor();
        println!(
            "  {:>7} {:>3}  {:>13.0} {:>8.0} {:>4.0}% {:>13.0}",
            level,
            if sp { "yes" } else { "no" },
            t.max_health(),
            armor,
            scaling::armor_damage_reduction(armor) * 100.0,
            t.overguard(),
        );
    }

    // Rigor check: combinations that don't exist in-game are rejected.
    if let Err(e) = thrax.target_params(100, false, true, TargetMode::InstantRespawn) {
        println!("  eximus toggle: REJECTED ({e})");
    }

    // ------------------------------------------------------------------
    // FOCUS: Incarnon Form damage. Two INDEPENDENT tests - separate runs,
    // separate targets, zero interaction (single-target sim; no shared AoE).
    let inc = dual_toxocyst_incarnon_params();

    // Test 1: custom dummy - infinite health, zero armor/overguard, no
    // resistances. Pure throughput measurement.
    let s1 = monte_carlo(&inc, runs, seed);
    println!();
    println!("[Incarnon test 1] vs plain dummy (infinite HP, no resistances, 10 s):");
    println!(
        "  pulls {:.0} | pellets {:.0} | crit {:.1}% | big-crit {:.1}% | head {:.1}%",
        s1.mean_shots,
        s1.mean_pellets,
        s1.mean_crit_rate * 100.0,
        s1.mean_big_crit_rate * 100.0,
        s1.mean_headshot_rate * 100.0,
    );
    println!(
        "  procs {:.1}/run ({:.2}/pellet) | DoT {:.0} ({:.0}% of effective)",
        s1.mean_procs,
        s1.mean_procs / s1.mean_pellets,
        s1.mean_dot_damage,
        s1.mean_dot_damage / s1.mean_effective_damage * 100.0,
    );
    println!(
        "  raw = effective DPS: {:.0} (no mitigation on this target)",
        s1.dps
    );

    // Test 2 - THE ULTIMATE STRESS TEST (standard benchmark for every
    // weapon,): Thrax Centurion @9999 STEEL PATH, instant
    // respawn, Secondary Enervate equipped (always on in this sim).
    // 9.67M health behind 15.5M neutral Overguard.
    let inc2 = FightParams {
        foe: thrax
            .target_params(9999, true, false, TargetMode::InstantRespawn)
            .expect("valid thrax target"),
        duration_seconds: 60.0,
        ..dual_toxocyst_incarnon_params()
    };
    let s2 = monte_carlo(&inc2, 300, seed);
    println!();
    println!("[ULTIMATE STRESS TEST] vs Thrax @9999 STEEL PATH (instant respawn, 300 x 60 s):");
    println!(
        "  raw DPS {:.0} | effective DPS {:.0} | kills/run {:.3}",
        s2.dps, s2.effective_dps, s2.mean_kills
    );
    println!(
        "  procs {:.0}/run | DoT {:.0} - every instance lands on the 15.5M
   neutral Overguard pool (armor never engages), hence raw == effective",
        s2.mean_procs, s2.mean_dot_damage
    );
}
