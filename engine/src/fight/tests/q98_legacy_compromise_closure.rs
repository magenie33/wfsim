// SPDX-License-Identifier: AGPL-3.0-or-later
//! Regression tests for Q98 native target, damage, projectile, spool, battery,
//! and self-stagger mechanics.

use super::*;
use crate::build::loadout::resolve;
use crate::data::{enemies, mods, weapons};
use crate::model::{StackPolicy, WeaponBase};
use crate::record::Record;
use crate::rules::{geometry::Vec3, space::Vec2};

#[test]
fn thrax_spectral_delay_and_weakpoint_crit_bonus_match_native_clips() {
    let all = enemies::all();
    let thrax = all.iter().find(|e| e.id == "thrax_centurion").expect("thrax_centurion");
    let delay = thrax.spectral_form.as_ref().expect("spectral_form").delay_seconds;
    assert!((delay - 1.8630108).abs() < 1e-6, "got {delay}");
    assert!(thrax.body_parts.iter().any(|p| p.name == "head" && p.crit_bonus));

    let gunner = all
        .iter()
        .find(|e| e.id == "corrupted_heavy_gunner")
        .expect("corrupted_heavy_gunner");
    assert!(gunner.body_parts.iter().any(|p| p.name == "head" && p.crit_bonus));
}

#[test]
fn daikyu_gun_co_base_uses_default_base_damage_fallback() {
    let base = WeaponBase::from_data("daikyu", true, &[]);
    assert!((base.co_base - 10.0).abs() < 1e-6, "expected 10.0 CO base, got {}", base.co_base);
}

#[test]
fn cestra_rapid_reinforcement_multiplies_reload_time_numerator() {
    let plain = WeaponBase::from_data("cestra", true, &[]);
    let plain_res = resolve(&plain, &[], StackPolicy::Emergent);
    assert!((plain_res.reload_seconds - 2.0).abs() < 1e-6);

    let with_evo = WeaponBase::from_data("cestra", true, &["cestra_rapid_reinforcement"]);
    let evo_res = resolve(&with_evo, &[], StackPolicy::Emergent);
    assert!(
        (evo_res.reload_seconds - 1.0).abs() < 1e-6,
        "expected 1.0 s, got {}",
        evo_res.reload_seconds
    );

    let quickdraw = mods::pool_for_weapon("cestra")
        .into_iter()
        .find(|m| m.id == "quickdraw")
        .expect("quickdraw");
    let modded = resolve(&with_evo, &[&quickdraw], StackPolicy::Emergent);
    let expected = 1.0 / 1.48;
    assert!(
        (modded.reload_seconds - expected).abs() < 1e-6,
        "expected {expected} s, got {}",
        modded.reload_seconds
    );
}

#[test]
fn kuva_ogris_adhesive_blast_switches_to_embed_death_attack() {
    let mut base = WeaponBase::from_data("kuva_ogris", true, &[]);
    let default_res = resolve(&base, &[], StackPolicy::Emergent);
    let default_rad = default_res.radial.expect("default radial");
    assert!((default_rad.damage.total() - 687.0).abs() < 1e-6);
    assert!((default_rad.status_chance - 0.47).abs() < 1e-6);

    let adhesive = mods::pool_for_weapon("kuva_ogris")
        .into_iter()
        .find(|m| m.id == "adhesive_blast")
        .expect("adhesive_blast");
    let sticky_res = resolve(&base, &[&adhesive], StackPolicy::Emergent);
    let sticky_rad = sticky_res.radial.expect("sticky radial");
    assert!((sticky_rad.damage.total() - 500.0).abs() < 1e-6);
    assert!((sticky_rad.damage.get(DamageType::Blast) - 500.0).abs() < 1e-6);
    assert!((sticky_rad.status_chance - 0.10).abs() < 1e-6);

    // Progenitor valence scales EmbedDeathAttack identically to ExplosiveAttack.
    weapons::apply_valence(&mut base, "kuva_ogris", "heat", 0.60);
    let valenced = resolve(&base, &[&adhesive], StackPolicy::Emergent).radial.expect("radial");
    assert!((valenced.damage.total() - 800.0).abs() < 1e-6);
    assert!((valenced.damage.get(DamageType::Blast) - 500.0).abs() < 1e-6);
    assert!((valenced.damage.get(DamageType::Heat) - 300.0).abs() < 1e-6);
}

#[test]
fn cluster_flight_kinematics_are_loaded_on_bramma_and_zarr() {
    let bramma = weapons::spec("kuva_bramma").expect("kuva_bramma");
    let bf = bramma.bespoke.as_ref().and_then(|b| b.cluster_flight).expect("bramma cluster_flight");
    assert!((bf.speed - 10.0).abs() < 1e-6);
    assert!((bf.gravity_multiplier - 2.0).abs() < 1e-6);
    assert!((bf.embed_time - 0.5).abs() < 1e-6);
    assert!((bf.arc_deg - 180.0).abs() < 1e-6);

    for id in ["zarr", "kuva_zarr"] {
        let s = weapons::spec(id).expect(id);
        let cf = s.bespoke.as_ref().and_then(|b| b.cluster_flight).expect("cluster_flight");
        assert!((cf.speed - 8.0).abs() < 1e-6, "{id}");
        assert!((cf.gravity_multiplier - 1.0).abs() < 1e-6, "{id}");
        assert!((cf.embed_time - 0.5).abs() < 1e-6, "{id}");
        assert!((cf.arc_deg - 25.0).abs() < 1e-6, "{id}");
        assert!((cf.shift_deg - 15.0).abs() < 1e-6, "{id}");
    }
}

#[test]
fn native_spool_matches_unicorn_gorgon_and_phenmor_curves() {
    let gorgon = weapons::spec("gorgon")
        .expect("gorgon")
        .attack
        .sustained_fire_rate
        .as_deref()
        .copied()
        .expect("gorgon spool");
    let rps = 750.0 / 60.0;
    for (shots, expected) in [
        (0.0, 2.5),
        (1.0, 3.166667),
        (7.0, 7.166667),
        (14.0, 11.833334),
        (15.0, 12.5),
        (23.0, 12.5),
    ] {
        let got = gorgon.refire_rate(rps, shots);
        assert!((got - expected).abs() < 1e-4, "gorgon shots={shots}: got {got}, expected {expected}");
    }
    assert_eq!(gorgon.max_counter_shots(), 23.0);
    assert_eq!(gorgon.spindown_span_shots(), 15.0);

    let phenmor = weapons::spec("phenmor_incarnon")
        .expect("phenmor_incarnon")
        .attack
        .sustained_fire_rate
        .as_deref()
        .copied()
        .expect("phenmor spool");
    let p_rps = 800.0 / 60.0;
    for (shots, expected) in [
        (0.0, 13.333334),
        (1.0, 13.28),
        (50.0, 10.666667),
        (99.0, 8.053334),
        (100.0, 8.0),
    ] {
        let got = phenmor.refire_rate(p_rps, shots);
        assert!((got - expected).abs() < 1e-4, "phenmor shots={shots}: got {got}, expected {expected}");
    }
}

#[test]
fn wisemans_regard_ignores_target_puncture_crit_chance() {
    let p = FightParams {
        damage: DamageVector::new().with(DamageType::Impact, 100.0),
        base_crit_chance: 0.0,
        crit_multiplier: 2.0,
        status_chance: 0.0,
        forced_procs: vec![DamageType::Puncture],
        derived_status_from_crit: Some((1.0, 1.0, 0.0)),
        arcane: ArcaneFx::none(),
        fire_rate: 10.0,
        magazine_size: 100.0,
        duration_seconds: 2.0,
        body_parts: mono_body(1.0),
        ..no_status()
    };
    let r = run_once(&p, &mut Rng::new(7));
    // Forced Puncture stacks accumulate on the target (+25% target CC), yet weapon CC
    // stays 0% so Wiseman's Regard must grant 0% derived SC (only the 1 forced proc/shot).
    assert!(r.shots > 5);
    assert_eq!(r.procs, r.shots, "expected only 1 forced Puncture proc per shot, got {} procs in {} shots", r.procs, r.shots);
}

#[test]
fn chain_beam_hop_reads_victim_local_cold_and_puncture() {
    let run_with_cold_on = |cold_body: usize| -> f64 {
        let mut p = FightParams {
            damage: DamageVector::new().with(DamageType::Impact, 100.0),
            continuous: true,
            base_crit_chance: 1.0,
            crit_multiplier: 2.0,
            status_chance: 0.0,
            fire_rate: 10.0,
            magazine_size: 100.0,
            duration_seconds: 1.0,
            target_at: Vec2::new(0.0, 5.0),
            body_parts: mono_body(1.0),
            ..no_status()
        };
        p.foe.base_health = 1e9;
        p.foe.base_armor = 0.0;
        p.foe.base_shield = 0.0;
        p.foe.base_overguard = 0.0;
        p.arcane = ArcaneFx::none();
        p.others.push(crate::formation::FoeSpec {
            id: "hop".into(),
            params: p.foe.clone(),
            body_parts: p.body_parts.clone(),
            at: Vec2::new(1.0, 5.0),
        });
        let mut rec = Record::window(0.0, 5.0, 100, 0);
        let (mut f, mut me) = open(&p, Seat::WIELDER, &mut Rng::new(11), &rec, &None);
        let cold_target = &mut f.bodies[cold_body];
        let mit = cold_target.debuffs.mitigation(0.0, 1.0, 0.0, 1.0);
        let cold_procs = [DamageType::Cold; 10];
        settle_procs(
            &cold_procs,
            Seat::WIELDER,
            0.0,
            cold_body,
            InstanceScale {
                extra_proc_seconds: 0.0,
                native_source: None,
                native_part: None,
                mb_live: 100.0,
                crit_multiplier: 1.0,
                part_factor: 1.0,
                landing: Default::default(),
                attrition: 1.0,
                xh_bracket: 1.0,
                status_damage_live: 0.0,
            },
            &mut cold_target.debuffs,
            &mut me.gal,
            &mut me.arc,
            &mut cold_target.state,
            &p,
            &p,
            &mit,
            &mut f.r,
            &mut rec,
            &mut me.d.status,
            &p.foe,
            DEPTH_PROC,
        );
        let sv = TargetComposition {
            vector: p.damage,
            aimed_total: p.damage.total(),
            echo: None,
            stage_mb: 100.0,
            adaptive_enabled: false,
            displacement: Default::default(),
            chain_crit: Some(ChainCrit {
                cc_without_weakened: 1.0,
                cd_without_cold: 2.0,
                seed_crit: if cold_body == 0 { 3.0 } else { 2.0 },
                seed_attrition: 1.0,
            }),
        };
        let shares = TypeShares::of(&p.damage);
        let hop_body = &mut f.bodies[1];
        let hop_spec = p.body(1).unwrap();
        let inst = crate::rules::chain::Instance {
            target: 1,
            share: 1.0,
            multishot: false,
            headshot: false,
            part_factor: 1.0,
            status_part_factor: 1.0,
            status_landing: Default::default(),
        };
        let before_dmg = f.r.effective_damage();
        let _ = spread_hit(
            Seat::WIELDER,
            &mut windows_for(&p),
            &inst,
            hop_body,
            &hop_spec,
            if cold_body == 0 { 300.0 } else { 200.0 },
            shares,
            if cold_body == 0 { 3.0 } else { 2.0 },
            1,
            1.0,
            100.0,
            0.0,
            &[],
            &sv,
            &p,
            &p,
            &mut me.gal,
            &mut me.arc,
            &mut f.r,
            &mut rec,
            &mut me.d,
            0.1,
            SpreadBy::Chain,
            false,
            false,
            crate::model::CoBase::default(),
            None,
        );
        f.r.effective_damage() - before_dmg
    };
    let hop_dmg_when_seed_cold = run_with_cold_on(0);
    let hop_dmg_when_hop_cold = run_with_cold_on(1);
    assert!(
        (hop_dmg_when_seed_cold - 200.0).abs() < 1e-6,
        "un-chilled hop must take 2.0x crit (200), got {hop_dmg_when_seed_cold}"
    );
    assert!(
        (hop_dmg_when_hop_cold - 300.0).abs() < 1e-6,
        "frozen hop (10 Cold = +1.0x CD) must take 3.0x crit (300), got {hop_dmg_when_hop_cold}"
    );
}

#[test]
fn shedu_battery_declares_lock_until_full() {
    let shedu = weapons::spec("shedu").expect("shedu");
    let b = shedu.battery.as_deref().expect("shedu battery");
    assert!(b.lock_until_full);
}

#[test]
fn self_stagger_uses_exact_native_fire_unlock_durations() {
    let tiers = [1u8, 2, 3];
    let mut params = no_status();
    let mut run_at = |dist: f64, cautious: f64, psf: f64| -> Option<f64> {
        params.self_stagger_reduction = cautious;
        params.tenno.knockdown_resistance = psf;
        let mut arc = super::super::arcane::ArcRuntime::init(&params);
        let mut bespoke = BespokeState::new();
        let mut draws = crate::rules::rng::Draws::new(1);
        super::super::displacement::eval_player_self_stagger_parts(
            &mut arc,
            &mut bespoke,
            &mut draws,
            &params,
            Vec3([0.0, 0.0, 0.0]),
            Vec3([0.0, 0.0, dist]),
            10.0,
            &tiers,
            1.0,
        );
        bespoke.stagger_events.first().map(|&(_, d)| d)
    };
    // Native floor((len-1) * closeness + 0.5): 0.9 -> T3, 0.5 -> T2, 0.15 -> T1.
    assert!((run_at(1.0, 0.0, 0.0).unwrap() - 2.36666656).abs() < 1e-6);
    assert!((run_at(5.0, 0.0, 0.0).unwrap() - 0.79812211).abs() < 1e-6);
    assert!((run_at(8.5, 0.0, 0.0).unwrap() - 0.29535863).abs() < 1e-6);
    // Cautious Shot downgrades exactly one tier: T3 -> T2, T2 -> T1, T1 -> none.
    assert!((run_at(1.0, 1.0, 0.0).unwrap() - 0.79812211).abs() < 1e-6);
    assert!((run_at(5.0, 1.0, 0.0).unwrap() - 0.29535863).abs() < 1e-6);
    assert_eq!(run_at(8.5, 1.0, 0.0), None);
    // Primed Sure Footed (100% knockdown resistance) blocks all tiers unconditionally.
    assert_eq!(run_at(1.0, 0.0, 1.0), None);
}

#[test]
fn full_audit_p0_falloff_exponents_and_weapon_parameters_hold() {
    let fight_for = |id: &str| {
        let base = WeaponBase::from_data(id, true, &[]);
        let panel = resolve(&base, &[], StackPolicy::Emergent);
        FightParams::from_panel(&panel, &crate::arena::Arena::training(10.0), &crate::data::arcanes::ArcaneFx::none())
    };
    for (id, exp, ratio_at_90pct) in [
        ("epitaph_prime_uncharged", 0.8_f32, (0.1_f64).powf(0.8)),
        ("akarius_prime", 0.7_f32, (0.1_f64).powf(0.7)),
        ("laetum_incarnon", 0.2_f32, (0.1_f64).powf(0.2)),
        ("atomos_incarnon", 0.8_f32, (0.1_f64).powf(0.8)),
        ("kuva_bramma", 0.9_f32, (0.1_f64).powf(0.9)),
        ("kuva_ogris", 0.8_f32, (0.1_f64).powf(0.8)),
        ("corinth_prime_airburst", 0.9_f32, (0.1_f64).powf(0.9)),
    ] {
        let p = fight_for(id);
        let r = p.radial.unwrap_or_else(|| panic!("{id} radial"));
        assert_eq!(r.falloff_exponent, Some(exp), "{id}");
        let got = r.falloff_at(0.9 * r.radius_m);
        assert!((got - ratio_at_90pct).abs() < 1e-5, "{id}: got {got}, expected {ratio_at_90pct}");
    }
    // Kuva Zarr / Zarr cluster mini exponents and Sporelacer cluster proc chance.
    assert_eq!(fight_for("kuva_zarr").cluster.unwrap().blast.falloff_exponent, Some(0.1));
    assert_eq!(fight_for("zarr").cluster.unwrap().blast.falloff_exponent, Some(0.9));
    let spore = fight_for("sporelacer_secondary").cluster.unwrap();
    assert_eq!(spore.blast.falloff_exponent, Some(0.2));
    assert!((spore.blast.base_status_chance - 0.10).abs() < 1e-9);
    assert_eq!(spore.contact.base_status_chance, 0.0);
    // Coda Catabolyst reload grenades carry falloff_exponent 0.5.
    let cata = fight_for("coda_catabolyst").reload_grenade.unwrap();
    assert_eq!(cata.from_empty.blast.falloff_exponent, Some(0.5));
    assert_eq!(cata.partial.blast.falloff_exponent, Some(0.5));
    // Atomos Incarnon & Onos Incarnon have native recoil springs; Athodai alt ignores headshot bonus.
    assert!(fight_for("atomos_incarnon").recoil_runtime.is_some());
    assert!(fight_for("onos_incarnon").recoil_runtime.is_some());
    assert!(fight_for("athodai_alt").ignore_headshot_bonus);
    assert!(fight_for("athodai_prime_alt").ignore_headshot_bonus);
    // Sepulcrum lock-on carries 3-tier self-stagger [1, 2, 3].
    let sep = crate::data::unified_3d::radial_impulse_spec("sepulcrum_lockon").expect("sepulcrum_lockon radial_cc");
    assert_eq!(&*sep.self_tiers, &[1, 2, 3]);
    // Gaze Secondary Pax Charge regenerates at 25/s.
    let gaze = crate::data::weapons::kitguns::chamber("gaze_secondary").expect("gaze_secondary");
    assert_eq!(gaze.recharge_per_second, Some(25.0));
}

#[test]
fn cascadia_empowered_lethal_proc_stops_before_spilling_into_next_generation() {
    let mut p = no_status();
    p.arcane.flat_damage_on_status = 750.0;
    p.foe = Foe {
        base_health: 500.0,
        level: 1,
        base_level: 1,
        mode: crate::target::TargetMode::InstantRespawn,
        ..Foe::training_dummy()
    };
    let mut rec = Record::window(0.0, 5.0, 100, 0);
    let (mut f, mut me) = open(&p, Seat::WIELDER, &mut Rng::new(11), &rec, &None);
    let target = &mut f.bodies[0];
    let mit = target.debuffs.mitigation(0.0, 1.0, 0.0, 1.0);
    let initial_gen = target.state.generation;
    let procs = [DamageType::Heat, DamageType::Electricity];
    settle_procs(
        &procs,
        Seat::WIELDER,
        0.1,
        0,
        InstanceScale {
            extra_proc_seconds: 0.0,
            native_source: None,
            native_part: None,
            mb_live: 100.0,
            crit_multiplier: 1.0,
            part_factor: 1.0,
            landing: Default::default(),
            attrition: 1.0,
            xh_bracket: 1.0,
            status_damage_live: 0.0,
        },
        &mut target.debuffs,
        &mut me.gal,
        &mut me.arc,
        &mut target.state,
        &p,
        &p,
        &mit,
        &mut f.r,
        &mut rec,
        &mut me.d.status,
        &p.foe,
        DEPTH_PROC,
    );
    assert_eq!(f.r.kills, 1, "first 750 flat hit kills the 500 HP body");
    assert_eq!(target.state.generation, initial_gen + 1, "body respawned to next generation");
    assert_eq!(
        target.state.health, 500.0,
        "second proc must NOT spill Cascadia Empowered damage onto the respawned generation"
    );
    assert_eq!(
        target.debuffs.live_dot_count(DamageType::Electricity),
        0,
        "second proc must NOT write Electricity onto the respawned generation"
    );
}

#[test]
fn battery_recharge_does_not_double_credit_across_repeated_before_shot_checks() {
    let mut p = no_status();
    p.magazine_size = 20.0;
    p.battery = Some(crate::model::Battery {
        delay_partial_seconds: 0.4,
        delay_empty_seconds: 0.4,
        regen_per_second: 10.0,
        lock_until_full: false,
        empty_animation_seconds: None,
    });
    let mut rec = Record::window(0.0, 5.0, 100, 0);
    let mut rng = Rng::new(3);
    let (mut f, mut me) = open(&p, Seat::WIELDER, &mut rng, &rec, &None);
    me.ammo.loaded = 10.0;
    me.last_shot_t = 0.0;
    for mut t in [0.5, 0.6, 0.7] {
        super::super::before::before_the_shot(
            &p,
            &me.apl,
            false,
            &mut rec,
            &mut rng,
            &mut me.d,
            &mut t,
            &mut me.arc,
            &mut me.gal,
            &mut me.buff_stacks,
            &mut me.bar,
            &mut me.windows,
            &mut me.tendril,
            &mut me.crit_per_hit,
            &mut me.incarnon,
            &mut f.r,
            &mut f.bodies,
            &mut me.ammo,
            me.last_shot_t,
            &mut me.weakpoint_pile,
            &mut me.kill_buff_mark,
            &mut f.ghost_pile,
            &mut me.double_tap,
            &mut me.rs_armed,
            &mut me.opening_closed,
            &mut me.field_duration_boost,
            &mut me.beam,
            &mut me.target_ramps,
            &me.spool,
            &mut me.bespoke,
            0,
            None,
        );
    }
    // Total elapsed after 0.4s delay at t=0.7s is 0.3s * 10/s = 3.0 rounds (10 -> 13), NOT 1+2+3 = 6!
    assert!(
        (me.ammo.loaded + me.ammo.battery_credit - 13.0).abs() < 1e-9,
        "got loaded={} credit={}",
        me.ammo.loaded,
        me.ammo.battery_credit
    );
}
