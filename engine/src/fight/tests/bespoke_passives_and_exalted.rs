// SPDX-License-Identifier: AGPL-3.0-or-later
//! Unit tests for melee/firearm bespoke passives, Vinquibus bayonet, Deconstructor
//! melee modding, and Warframe Exalted & Pseudo-Exalted weapon resolution.

use super::*;
use crate::arena::Arena;
use crate::build::loadout::{resolve, resolve_for};
use crate::data::arcanes::ArcaneFx;
use crate::formation::FoeSpec;
use crate::model::{Faction, StackPolicy, WeaponBase};
use crate::rules::damage::DamageType;
use crate::rules::space::Vec2;

fn tenno_for(frame_id: &str, strength: f64, augments: &[&str]) -> crate::data::tenno::Tenno {
    let mut t = crate::data::tenno::default_tenno().clone();
    t.id = frame_id.to_string();
    t.ability_strength = strength;
    t.augments = augments.iter().map(|s| (*s).to_string()).collect();
    t
}

fn build_fight_with_tenno(
    id: &str,
    mod_ids: &[&str],
    tenno: &crate::data::tenno::Tenno,
    duration: f64,
) -> FightParams {
    let base = WeaponBase::from_data(id, true, &[]);
    let pool = crate::data::mods::pool_for_weapon(id);
    let picked: Vec<&crate::model::ModDef> = mod_ids
        .iter()
        .map(|mid| {
            pool.iter()
                .find(|m| m.id == *mid)
                .unwrap_or_else(|| panic!("{id}: missing mod {mid}"))
        })
        .collect();
    let panel = resolve_for(&base, &picked, StackPolicy::Emergent, tenno);
    let mut arena = Arena::training(duration);
    arena.tenno = tenno.clone();
    let mut p = FightParams::from_panel(&panel, &arena, &ArcaneFx::none());
    p.foe = frail_target(TargetMode::InfiniteHealth, 0.0, 0.0);
    p
}

#[test]
fn signature_melee_passives_activate_only_for_matching_warframes() {
    // Dual Keres Prime + Khora: +20% heavy attack efficiency, capped at 90%.
    let dk = WeaponBase::from_data("dual_keres_prime", true, &[]);
    let pool = crate::data::mods::pool_for_weapon("dual_keres_prime");
    let reflex = pool.iter().find(|m| m.id == "reflex_coil").unwrap();
    let focus = pool.iter().find(|m| m.id == "focus_energy").unwrap();

    let neutral = resolve(&dk, &[], StackPolicy::Emergent);
    let khora = resolve_for(&dk, &[], StackPolicy::Emergent, &tenno_for("khora_prime", 1.0, &[]));
    assert!((neutral.heavy_attack_efficiency - 0.0).abs() < 1e-9);
    assert!((khora.heavy_attack_efficiency - 0.20).abs() < 1e-9);

    let capped = resolve_for(
        &dk,
        &[reflex, focus],
        StackPolicy::Emergent,
        &tenno_for("khora", 1.0, &[]),
    );
    assert!((capped.heavy_attack_efficiency - 0.90).abs() < 1e-6);

    // Tekko Prime + Atlas: +6% flat base status chance before status-chance mods.
    let tekko = WeaponBase::from_data("tekko_prime", true, &[]);
    let t_pool = crate::data::mods::pool_for_weapon("tekko_prime");
    let prowess = t_pool.iter().find(|m| m.id == "melee_prowess").unwrap();
    let base_sc = resolve(&tekko, &[prowess], StackPolicy::Emergent).status_chance;
    let atlas_sc = resolve_for(
        &tekko,
        &[prowess],
        StackPolicy::Emergent,
        &tenno_for("atlas_prime", 1.0, &[]),
    )
    .status_chance;
    assert!(
        atlas_sc > base_sc + 0.06 * 1.8,
        "flat +6% base SC is multiplied by Melee Prowess: {base_sc} -> {atlas_sc}"
    );

    // Volnus Prime + Gara: +100% slam radial damage additive with Seismic Wave.
    let volnus = WeaponBase::from_data("volnus_prime_heavy_slam", true, &[]);
    let v_bare = resolve(&volnus, &[], StackPolicy::Emergent);
    let v_gara = resolve_for(&volnus, &[], StackPolicy::Emergent, &tenno_for("gara_prime", 1.0, &[]));
    assert!((v_bare.slam_damage - 0.0).abs() < 1e-9);
    assert!((v_gara.slam_damage - 1.0).abs() < 1e-9);
    let p_bare = build_fight_with_tenno("volnus_prime_heavy_slam", &[], crate::data::tenno::default_tenno(), 3.0);
    let p_gara = build_fight_with_tenno("volnus_prime_heavy_slam", &[], &tenno_for("gara_prime", 1.0, &[]), 3.0);
    let bare_sim = monte_carlo(&p_bare, 4, 7).mean_damage;
    let gara_sim = monte_carlo(&p_gara, 4, 7).mean_damage;
    assert!(
        (gara_sim / bare_sim - 2.0).abs() < 0.05,
        "Volnus slam radial doubles with Gara: {bare_sim} -> {gara_sim}"
    );
}

#[test]
fn warfan_slams_emit_secondary_fixed_impact_component_and_paracesis_boosts_sentient() {
    for wf in ["arum_spinosa", "gunsen", "gunsen_prime", "quassus", "quassus_prime", "vericres"] {
        let slam_id = format!("{wf}_heavy_slam");
        let base = WeaponBase::from_data(&slam_id, true, &[]);
        let mut panel = resolve(&base, &[], StackPolicy::Emergent);
        let sec = panel
            .secondary_slam
            .as_ref()
            .unwrap_or_else(|| panic!("{slam_id} missing secondary_slam"));
        assert!((sec.damage.get(DamageType::Impact) - 25.0).abs() < 1e-6);
        assert!((sec.radius_m - 3.0).abs() < 1e-6);
        assert!(!sec.combo_scales);

        panel.crit_chance = 0.0;
        if let Some(inputs) = panel.critical_inputs.as_mut() {
            inputs.set_supplied_chance(0.0, panel.base_crit_chance);
        }
        if let Some(rad) = panel.radial.as_mut() {
            rad.crit_chance = 0.0;
            if let Some(inputs) = rad.critical_inputs.as_mut() {
                inputs.set_supplied_chance(0.0, rad.base_crit_chance);
            }
        }
        let mut p = FightParams::from_panel(&panel, &Arena::training(4.0), &ArcaneFx::none());
        p.foe = frail_target(TargetMode::InfiniteHealth, 0.0, 0.0);
        let with_sec = monte_carlo(&p, 1, 3).mean_damage;
        p.secondary_slam = None;
        let without_sec = monte_carlo(&p, 1, 3).mean_damage;
        assert!(
            with_sec > without_sec,
            "{slam_id} secondary slam adds damage: {without_sec} -> {with_sec}"
        );
    }

    let para = WeaponBase::from_data("paracesis", true, &[]);
    let mut panel = resolve(&para, &[], StackPolicy::Emergent);
    panel.crit_chance = 0.0;
    if let Some(inputs) = panel.critical_inputs.as_mut() {
        inputs.set_supplied_chance(0.0, panel.base_crit_chance);
    }
    let arena = Arena::training(5.0);
    let mut p_g = FightParams::from_panel(&panel, &arena, &ArcaneFx::none());
    p_g.foe = frail_target(TargetMode::InfiniteHealth, 0.0, 0.0);
    p_g.foe.faction = Faction::Grineer;
    assert!(p_g.resets_sentient_adaptation);
    assert_eq!(p_g.faction_multiplier_for(Faction::TauSentient), 1.60);
    let mut p_s = p_g.clone();
    p_s.foe.faction = Faction::Sentient;
    p_s.faction_multiplier = panel
        .faction_damage
        .iter()
        .find(|(f, _)| *f == Faction::Sentient)
        .map_or(1.0, |(_, v)| 1.0 + *v);

    let dg = monte_carlo(&p_g, 1, 5).mean_damage;
    let ds = monte_carlo(&p_s, 1, 5).mean_damage;
    assert!((ds / dg - 1.60).abs() < 0.05, "Paracesis deals +60% vs Sentient: {dg} -> {ds}");
}

#[test]
fn pride_wrath_tonkkatt_and_spinnerex_bespoke_passives_fire_in_sim() {
    for id in ["pride", "wrath"] {
        let spec = crate::data::weapons::spec(id).unwrap();
        let sb = spec
            .bespoke
            .as_deref()
            .and_then(|b| b.slam_hit_buff)
            .expect("slam_hit_buff");
        assert_eq!(sb.max_stacks, 10);
        assert!((sb.per_stack - 0.15).abs() < 1e-9);
    }

    let tk_base = WeaponBase::from_data("tonkkatt", true, &[]);
    let mut tk_panel = resolve(&tk_base, &[], StackPolicy::Emergent);
    tk_panel.crit_chance = 0.0;
    if let Some(inputs) = tk_panel.critical_inputs.as_mut() {
        inputs.set_supplied_chance(0.0, tk_panel.base_crit_chance);
    }
    let mut tk = FightParams::from_panel(&tk_panel, &Arena::training(15.0), &ArcaneFx::none());
    tk.foe = frail_target(TargetMode::InfiniteHealth, 0.0, 0.0);
    let with_heat = monte_carlo(&tk, 1, 11).mean_damage;
    tk.combo_tier_heat = None;
    let without_heat = monte_carlo(&tk, 1, 11).mean_damage;
    assert!(
        with_heat > without_heat * 1.015,
        "Tonkkatt combo-tier Heat increases damage: {without_heat} -> {with_heat}"
    );

    // Spinnerex: Toxin death burst damages nearby enemies on kill (6 m away: outside 3 m whip reach, inside 10 m burst)
    let base = WeaponBase::from_data("spinnerex", true, &[]);
    let panel = resolve(&base, &[], StackPolicy::Emergent);
    let arena = Arena::training(12.0);
    let mut sp = FightParams::from_panel(&panel, &arena, &ArcaneFx::none());
    let frail = || {
        let mut f = frail_target(TargetMode::InstantRespawn, 0.0, 0.0);
        f.base_health = 1200.0;
        f
    };
    sp.foe = frail();
    sp.others = vec![FoeSpec {
        id: String::new(),
        params: frail(),
        body_parts: mono_body(1.0),
        at: Vec2::new(arena.target_at.x + 6.0, arena.target_at.y),
    }];
    assert!(sp.toxin_death_burst_part.is_some());
    let with_burst = monte_carlo(&sp, 8, 17).mean_damage_by_body.0[1];
    sp.toxin_death_burst_part = None;
    let without_burst = monte_carlo(&sp, 8, 17).mean_damage_by_body.0[1];
    assert_eq!(without_burst, 0.0);
    assert!(
        with_burst > 0.0,
        "Spinnerex toxin death burst damages 6 m bystander: {without_burst} -> {with_burst}"
    );
}

#[test]
fn chamber_cascade_overdrive_and_concealed_explosives_operate_in_combat() {
    // Magnus Prime Chamber Cascade: 100% free ammo when triggered
    let mut mag = build_fight_with_tenno("magnus_prime", &[], crate::data::tenno::default_tenno(), 10.0);
    mag.bespoke.as_mut().unwrap().free_ammo_on_hit = Some(crate::model::FreeAmmoOnHitSpec {
        chance: 1.0,
        duration_seconds: 4.0,
    });
    let r_free = monte_carlo(&mag, 1, 3);
    assert_eq!(r_free.mean_reloads, 0.0, "100% Chamber Cascade never reloads");

    // Athodai Prime Overdrive: weakpoint kill grants +100% fire rate + free ammo for 12s
    let base = WeaponBase::from_data("athodai_prime", true, &[]);
    let panel = resolve(&base, &[], StackPolicy::Emergent);
    let mut arena = Arena::training(8.0);
    arena.body_parts = vec![BodyPart {
        name: "head".into(),
        aim_weight: 1.0,
        multiplier: 3.0,
        is_head: true,
        is_weak_point: true,
        crit_bonus: true,
        ..Default::default()
    }];
    let mut ath = FightParams::from_panel(&panel, &arena, &ArcaneFx::none());
    ath.foe = frail_target(TargetMode::InstantRespawn, 1.0, 0.0);
    let with_od = monte_carlo(&ath, 1, 9);
    let mut no_od = ath.clone();
    no_od.bespoke.as_mut().unwrap().overdrive_on_weakpoint_kill = None;
    let without_od = monte_carlo(&no_od, 1, 9);
    assert!(
        with_od.mean_shots > without_od.mean_shots * 1.5,
        "Overdrive doubles fire rate & grants free ammo: {} vs {}",
        without_od.mean_shots,
        with_od.mean_shots
    );
    assert_eq!(with_od.mean_reloads, 0.0);

    // Concealed Explosives on Hikou Prime: 80% chance 250 Blast in 10m
    let mut hikou = build_fight_with_tenno(
        "hikou_prime",
        &["concealed_explosives"],
        crate::data::tenno::default_tenno(),
        6.0,
    );
    assert!(hikou.impact_explosion.is_some());
    let with_ce = monte_carlo(&hikou, 2, 13).mean_damage;
    hikou.impact_explosion = None;
    let without_ce = monte_carlo(&hikou, 2, 13).mean_damage;
    assert!(
        with_ce > without_ce * 2.0,
        "Concealed Explosives adds 250 Blast impacts: {without_ce} -> {with_ce}"
    );
}

#[test]
fn vinquibus_bayonet_and_deconstructor_melee_modding_and_shard_cycle() {
    let v_base = WeaponBase::from_data("vinquibus_melee", true, &[]);
    let v_pool = crate::data::mods::pool_for_weapon("vinquibus_melee");
    let spire = v_pool
        .iter()
        .find(|m| m.id == "harrowing_spire")
        .expect("harrowing_spire in bayonet pool");
    assert_eq!(resolve(&v_base, &[], StackPolicy::Emergent).follow_through, Some(0.4));
    assert_eq!(resolve(&v_base, &[spire], StackPolicy::Emergent).follow_through, Some(0.5));

    let v_block = WeaponBase::from_data("vinquibus_melee_block", true, &[]);
    let block_panel = resolve(&v_block, &[spire], StackPolicy::Emergent);
    assert!(
        block_panel.combo_script.iter().any(|h| {
            h.event_timing
                .is_some_and(|e| matches!(e.kind, crate::model::MeleeEventKind::Ranged))
        }),
        "Harrowing Spire block combo embeds GunbladeGunshot ranged trace"
    );

    let decon = build_fight_with_tenno(
        "deconstructor_prime",
        &["pressure_point", "fury", "whirlwind", "power_throw"],
        crate::data::tenno::default_tenno(),
        4.0,
    );
    assert!((decon.fire_rate - 1.3333334 * 1.3).abs() < 1e-4);
    assert!((decon.projectile_speed_mps.unwrap() - 40.0 * 2.8).abs() < 1e-4);

    let rec = record(&decon, 7, 0.0, 4.0, 500, 0);
    let types: Vec<DamageType> = rec
        .events()
        .iter()
        .filter_map(|e| match &e.kind {
            crate::record::Kind::Damage(d) if !d.radial => Some(d.dtype),
            _ => None,
        })
        .take(3)
        .collect();
    assert_eq!(
        types,
        vec![DamageType::Impact, DamageType::Puncture, DamageType::Slash],
        "Deconstructor rotates Impact -> Puncture -> Slash across consecutive throws"
    );
}

#[test]
fn exalted_weapons_scale_with_strength_augments_and_bespoke_ricochet() {
    // Exalted Blade + Chromatic Blade at 200% Ability Strength
    let eb = WeaponBase::from_data("exalted_blade", true, &[]);
    let excal_plain = tenno_for("excalibur_umbra", 1.0, &[]);
    let excal_chroma = tenno_for("excalibur_umbra", 2.0, &["chromatic_blade"]);
    let p_plain = resolve_for(&eb, &[], StackPolicy::Emergent, &excal_plain);
    let p_chroma = resolve_for(&eb, &[], StackPolicy::Emergent, &excal_chroma);

    assert!((p_plain.damage.total() - 250.0).abs() < 1e-6);
    assert!(
        (p_chroma.damage.total() - 500.0).abs() < 1e-6,
        "200% Ability Strength doubles Exalted Blade base damage"
    );
    assert!(
        (p_chroma.damage.get(DamageType::Heat) - 500.0).abs() < 1e-6,
        "Chromatic Blade converts IPS to Heat by default"
    );
    assert!(
        (p_chroma.status_chance - 0.15 * (1.0 + 6.0)).abs() < 1e-6,
        "Chromatic Blade adds +300% * Strength SC"
    );

    let mut excal_elec = tenno_for("excalibur_umbra", 2.0, &["chromatic_blade"]);
    excal_elec.emissive_element = Some(DamageType::Electricity);
    let p_elec = resolve_for(&eb, &[], StackPolicy::Emergent, &excal_elec);
    assert!(
        (p_elec.damage.get(DamageType::Electricity) - 500.0).abs() < 1e-6
            && p_elec.damage.get(DamageType::Heat).abs() < 1e-9,
        "Chromatic Blade converts IPS to the chosen emissive element"
    );

    // Desert Wind + Reactive Storm at 200% Strength
    let dw = WeaponBase::from_data("desert_wind", true, &[]);
    let baruuk = tenno_for("baruuk_prime", 2.0, &["reactive_storm"]);
    let p_dw = resolve_for(&dw, &[], StackPolicy::Emergent, &baruuk);
    assert!((p_dw.status_chance - 0.15 * (1.0 + 5.0)).abs() < 1e-6);

    // Neutralizer weakpoint-only 4-target ricochet at 50% damage
    let neut = WeaponBase::from_data("neutralizer", true, &[]);
    let cyte = tenno_for("cyte_09", 1.0, &[]);
    let n_panel = resolve_for(&neut, &[], StackPolicy::Emergent, &cyte);
    assert_eq!(n_panel.ricochet.unwrap().bounces, 4);
    assert!(n_panel.ricochet.unwrap().weakpoint_only);
    assert!((n_panel.ricochet.unwrap().damage_scale - 0.5).abs() < 1e-9);

    let arena = Arena::training(3.0);
    let others: Vec<FoeSpec> = [2.0, -2.0, 4.0, -4.0]
        .into_iter()
        .map(|dx| FoeSpec {
            id: String::new(),
            params: frail_target(TargetMode::InfiniteHealth, 0.0, 0.0),
            body_parts: mono_body(1.0),
            at: Vec2::new(arena.target_at.x + dx, arena.target_at.y),
        })
        .collect();

    let mut p_head = FightParams::from_panel(&n_panel, &arena, &ArcaneFx::none());
    p_head.foe = frail_target(TargetMode::InfiniteHealth, 0.0, 0.0);
    p_head.others = others.clone();
    p_head.body_parts = vec![BodyPart {
        name: "head".into(),
        aim_weight: 1.0,
        multiplier: 3.0,
        is_head: true,
        is_weak_point: true,
        crit_bonus: true,
        ..Default::default()
    }];

    let mut p_body = p_head.clone();
    p_body.body_parts = mono_body(1.0);

    let head_by_body = monte_carlo(&p_head, 2, 5).mean_damage_by_body.0;
    let body_by_body = monte_carlo(&p_body, 2, 5).mean_damage_by_body.0;
    assert!(
        head_by_body[1..5].iter().all(|&d| d > 0.0),
        "Weakpoint hit ricochets to all 4 nearby enemies: {head_by_body:?}"
    );
    assert!(
        body_by_body[1..5].iter().all(|&d| d == 0.0),
        "Bodyshot does not trigger Neutralizer ricochet: {body_by_body:?}"
    );

    // Shattered Lash: 400 base damage scaled by Ability Strength.
    let sl = WeaponBase::from_data("shattered_lash", true, &[]);
    let sl_panel = resolve_for(&sl, &[], StackPolicy::Emergent, &tenno_for("gara_prime", 1.5, &[]));
    assert!((sl_panel.damage.get(DamageType::Puncture) - 600.0).abs() < 1e-6);
    let sl_hold = WeaponBase::from_data("shattered_lash_hold", true, &[]);
    let slh_panel = resolve_for(&sl_hold, &[], StackPolicy::Emergent, &tenno_for("gara_prime", 1.5, &[]));
    assert!((slh_panel.damage.get(DamageType::Slash) - 600.0).abs() < 1e-6);

    // Whipclaw: 150 even-IPS radial strike, 25% status chance, 20 combo points per cast,
    // scales with Condition Overload and melee range mods (Primed Reach).
    let wc = WeaponBase::from_data("whipclaw", true, &[]);
    let pool = crate::data::mods::pool_for_build("whipclaw", &[]);
    let reach = pool.iter().find(|m| m.id == "primed_reach").expect("primed_reach");
    let khora = tenno_for("khora_prime", 1.0, &[]);
    let wc_base_panel = resolve_for(&wc, &[], StackPolicy::Emergent, &khora);
    let wc_rad = wc_base_panel.radial.as_ref().expect("whipclaw radial");
    assert!((wc_rad.damage.total() - 150.0).abs() < 1e-4);
    assert!((wc_rad.status_chance - 0.25).abs() < 1e-9);
    assert!((wc_rad.radius_m - 5.0).abs() < 1e-9);
    assert!(wc_rad.takes_condition_overload);
    assert!((wc_base_panel.combo_script[0].combo_points - 20.0).abs() < 1e-9);

    let wc_reach_panel = resolve_for(&wc, &[reach], StackPolicy::Emergent, &khora);
    assert!((wc_reach_panel.radial.as_ref().unwrap().radius_m - (5.0 + 2.9997)).abs() < 1e-6);

    let wc_no_co = build_fight_with_tenno(
        "whipclaw",
        &["primed_fever_strike", "volcanic_edge", "weeping_wounds"],
        &khora,
        20.0,
    );
    let wc_with_co = build_fight_with_tenno(
        "whipclaw",
        &["primed_fever_strike", "volcanic_edge", "weeping_wounds", "condition_overload"],
        &khora,
        20.0,
    );
    let dmg_no_co = monte_carlo(&wc_no_co, 16, 42).mean_damage;
    let dmg_with_co = monte_carlo(&wc_with_co, 16, 42).mean_damage;
    assert!(
        dmg_with_co > dmg_no_co * 2.5,
        "Condition Overload must scale Whipclaw radial strike: {dmg_no_co} -> {dmg_with_co}"
    );

    // Shadow Clones (Blade Storm): 1500 True damage, 5% CC / 1.2x CD, 3 combo points,
    // equips dagger-exclusive Covert Lethality without offering regular dagger stances.
    let bs = WeaponBase::from_data("blade_storm", true, &[]);
    let bs_panel = resolve_for(&bs, &[], StackPolicy::Emergent, &tenno_for("ash_prime", 1.0, &[]));
    assert!((bs_panel.damage.get(DamageType::True) - 1500.0).abs() < 1e-6);
    assert!((bs_panel.crit_chance - 0.05).abs() < 1e-9);
    assert!((bs.base_crit_damage - 1.2).abs() < 1e-9);
    assert!((bs_panel.crit_damage - f64::from(crate::rules::critical::quantize(1.2))).abs() < 1e-6);
    assert!((bs_panel.combo_script[0].combo_points - 3.0).abs() < 1e-9);
    let bs_pool: Vec<&str> = crate::data::mods::pool_for_build("blade_storm", &[])
        .into_iter()
        .map(|m| m.id)
        .collect();
    assert!(bs_pool.contains(&"covert_lethality"));
    assert!(!bs_pool.contains(&"homing_fang"));
    assert!(!bs_pool.contains(&"pointed_wind"));
    assert!(!bs_pool.contains(&"stinging_thorn"));
}

#[test]
fn timed_headshots_and_headshot_kills_preserve_the_signature_rifles_magazine() {
    for (id, reserve) in [("perigale", 24.), ("perigale_prime", 64.)] {
        let mut p = build_fight_with_tenno(id, &[], crate::data::tenno::default_tenno(), 9.);
        assert_eq!(p.reserve_ammo, reserve);
        for frame in ["voruna", "voruna_prime"] {
            let held = build_fight_with_tenno(id, &[], &tenno_for(frame, 1., &[]), 9.);
            assert_eq!(held.reserve_ammo, reserve + 24.);
        }
        p.body_parts = mono_body(1.);
        assert!(monte_carlo(&p, 1, 7).mean_reloads > 0.);
        p.body_parts[0].is_head = true;
        assert_eq!(monte_carlo(&p, 1, 7).mean_reloads, 0.);
        p.bespoke.as_mut().unwrap().free_ammo_on_headshots.as_mut().unwrap().within_seconds = 0.001;
        assert!(monte_carlo(&p, 1, 7).mean_reloads > 0.);
        p.foe = frail_target(TargetMode::InstantRespawn, 1., 0.);
        assert_eq!(monte_carlo(&p, 1, 7).mean_reloads, 0.);
    }
}

#[test]
fn sprint_reload_bonus_requires_the_action_and_uses_the_matching_frame() {
    for id in ["acceltra", "acceltra_prime"] {
        let base = WeaponBase::from_data(id, false, &[]);
        let neutral = resolve(&base, &[], StackPolicy::Emergent);
        for (frame, bonus) in [("volt", 0.25), ("gauss", 0.5), ("gauss_prime", 0.5)] {
            let mut holder = tenno_for(frame, 1., &[]);
            let stationary = resolve_for(&base, &[], StackPolicy::Emergent, &holder);
            assert_eq!(stationary.reload_seconds, neutral.reload_seconds);
            holder.state.sprint_on_reload = true;
            let sprinting = resolve_for(&base, &[], StackPolicy::Emergent, &holder);
            assert_eq!(sprinting.reload_bonus - stationary.reload_bonus, bonus);
            assert!((sprinting.reload_seconds * (1. + bonus) - stationary.reload_seconds).abs() < 1e-6);
        }
    }
}

#[test]
fn quad_barrel_cannot_fire_the_three_rounds_left_after_a_volley() {
    let mut p = build_fight_with_tenno("kuva_hek_quad", &[], crate::data::tenno::default_tenno(), 10.);
    assert_eq!(p.ammo_cost, 4.);
    p.magazine_size = 7.;
    p.infinite_reserve = false;
    p.reserve_ammo = 0.;
    let empty = run_once(&p, &mut crate::rules::rng::Rng::new(9));
    assert_eq!(empty.shots, 1);
    p.reserve_ammo = 1.;
    let reloaded = run_once(&p, &mut crate::rules::rng::Rng::new(9));
    assert_eq!(reloaded.shots, 2);
    assert!(reloaded.reloads > 0);
}

#[test]
fn nyx_counts_confused_enemies_once_across_the_affinity_boundary() {
    let p = FightParams::default();
    let body = |distance, expiry| {
        let mut b = crate::fight::starting_conditions::spawn(&p.foe, Vec2::new(p.player_at.x + distance, p.player_at.y));
        b.debuffs.confusion = vec![expiry; 10];
        b
    };
    let mut bodies = vec![body(50.0, 1.0), body(50.1, 1.0), body(2.0, 0.5)];
    let read = |bs: &[Body], at| crate::fight::run::confusion_crit_bonus(&p, bs, at);
    assert_eq!(read(&bodies, 0.0), f64::from(0.8_f32));
    assert_eq!(read(&bodies, 0.5), f64::from(0.4_f32));
    assert_eq!(read(&bodies, 1.0), 0.0);
    bodies.extend((0..6).map(|_| body(2.0, 1.0)));
    assert_eq!(read(&bodies, 0.0), 2.0);
}

#[test]
fn nyx_uses_one_relative_crit_grant_per_firearm_and_polls_confusion() {
    use crate::rules::ammo::Pickup;
    use crate::target::{StartingConditions, StartingStatus};
    let run = |frame, slot, solo, initial| {
        let mut p = FightParams {
            tenno: tenno_for(frame, 1.0, &[]),
            ammo_class: slot,
            arcane: ArcaneFx::none(),
            duration_seconds: 0.9,
            fire_rate: 4.0,
            multishot: 1.0,
            base_crit_chance: 5.0,
            unmodded_crit_chance: 5.0,
            damage: DamageVector::new().with(DamageType::Radiation, 10.0),
            status_chance: if initial { 0.0 } else { 1.0 },
            body_parts: mono_body(1.0),
            ..FightParams::default()
        };
        p.tenno.state.solo_weapon = solo;
        if initial {
            p.foe.starting_conditions = Some(Box::new(StartingConditions {
                armor_strip_pct: 0.0, shield_strip_pct: 0.0, fixed_types: None, extra_types: 0,
                statuses: [("radiation".into(), StartingStatus {
                    stacks: 10, seconds: 0.1, damage_per_tick: 0.0, slow_pct: 0.0,
                })].into(),
            }));
        }
        let mut rec = crate::record::Record::window(0.0, 0.9, 1000, 0);
        let r = run_once_traced(&p, &mut Rng::new(75), None, &mut rec);
        let tiers: Vec<_> = rec.events().iter().filter_map(|e| match &e.kind {
            crate::record::Kind::Damage(d) if d.origin == crate::record::Origin::Own => Some(d.crit_tier),
            _ => None,
        }).collect();
        let expected = if slot.is_none() || frame == "excalibur" {
            [5, 5, 5, 5]
        } else if initial {
            [7, 7, 5, 5]
        } else {
            [5, 5, 7, 7]
        };
        assert_eq!(tiers, expected, "{frame} {slot:?} solo={solo} initial={initial}");
        assert_eq!(r.shots, 4);
        r.crit_tier_sum
    };
    for frame in ["nyx", "nyx_prime"] {
        for slot in [Pickup::Primary, Pickup::Secondary] {
            for solo in [false, true] {
                // Four shots at 0, 0.25, 0.5, 0.75. A single +40% grant adds two tiers.
                assert_eq!(run(frame, Some(slot), solo, true), 24);
                assert_eq!(run(frame, Some(slot), solo, false), 24);
            }
        }
        assert_eq!(run(frame, None, false, true), 20);
    }
    assert_eq!(run("excalibur", Some(Pickup::Primary), true, true), 20);
}
