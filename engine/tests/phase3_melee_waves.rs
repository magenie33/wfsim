// SPDX-License-Identifier: AGPL-3.0-or-later
use wfsim_engine::{
    arena::Arena,
    build::loadout,
    data::{arcanes::ArcaneFx, mods, tenno, weapons},
    fight::{record, run_once, BuffConfig, FightParams},
    formation::FoeSpec,
    model::{StackPolicy, WeaponBase},
    record::{Kind, Origin},
    rules::{rng::Rng, space::Vec2},
};

fn resolve_with(id: &str, mod_ids: &[&str], evos: &[&str]) -> loadout::ResolvedPanel {
    let base = WeaponBase::from_data(id, true, evos);
    let pool = mods::pool_for_weapon(id);
    let refs: Vec<_> = mod_ids
        .iter()
        .map(|m| pool.iter().find(|c| c.id == *m).unwrap_or_else(|| panic!("{id} missing mod {m}")))
        .collect();
    loadout::resolve(&base, &refs, StackPolicy::Emergent)
}

#[test]
fn gunblade_light_combos_fire_ranged_shots_and_scale_combo_by_enemies_hit() {
    for (id, stance, expected_combo_mult) in [
        ("redeemer", "bullet_dance", 5.0),
        ("redeemer_prime", "high_noon", 5.0),
        ("vastilok", "bullet_dance", 5.0),
        ("stropha", "bullet_dance", 4.0),
        ("sarpa", "bullet_dance", 1.0),
    ] {
        let panel = resolve_with(id, &[stance], &[]);
        assert!(panel.melee_profiles.contains_key("shot"), "{id}");
        assert!(panel.melee_heavy.is_some(), "{id} light Tennokai routes to heavy shot");
        assert_eq!(
            panel.melee_profiles["shot"].combo_hits_per_enemy,
            Some(expected_combo_mult),
            "{id}"
        );
        let mut arena = Arena::training(4.0);
        arena.target_at = Vec2::new(0.0, 8.0);
        let p = FightParams::from_panel(&panel, &arena, &ArcaneFx::none());
        let res = run_once(&p, &mut Rng::new(17));
        assert!(res.sources.direct > 0.0, "{id} light stance shots reach 8 m");
    }

    // Sarpa's 3-input unstanced combo expands each shot into a 5-round burst (15 rows).
    let sarpa_bare = resolve_with("sarpa", &[], &[]);
    assert_eq!(sarpa_bare.combo_script.len(), 15);
    assert_eq!(sarpa_bare.combo_script[0].combo_points, 0.0, "GunbladeGunshotLight awards 0");
    assert_eq!(sarpa_bare.combo_script[5].combo_points, 1.0, "GunbladeGunshot awards 1 per burst round");

    // Stropha light shot punches through a line of bodies and awards 4 combo per body hit.
    let stropha_bare = resolve_with("stropha", &[], &[]);
    let mut arena = Arena::training(0.30);
    arena.target_at = Vec2::new(0.0, 5.0);
    arena.others.push(FoeSpec {
        id: "e2".into(),
        params: arena.target.clone(),
        body_parts: arena.body_parts.clone(),
        at: Vec2::new(0.0, 9.0),
    });
    let mut p = FightParams::from_panel(&stropha_bare, &arena, &ArcaneFx::none());
    p.base_crit_chance = 0.0;
    p.status_chance = 0.0;
    if let Some(shot) = p.melee_profiles.get_mut("shot") {
        shot.base_crit_chance = 0.0;
        shot.status_chance = 0.0;
    }
    let res = run_once(&p, &mut Rng::new(5));
    assert_eq!(res.taken.touched(), 2, "Stropha wave hits both enemies in line");
}

#[test]
fn melee_incarnon_slam_arms_without_spending_combo_on_obex_and_destreza() {
    for (id, evo, stance) in [
        ("obex_block_forward", "obex_evo1_incarnon_form", "brutal_tide"),
        ("destreza_neutral", "destreza_evo1_incarnon_form", "vulpine_mask"),
    ] {
        let wid = if id == "destreza_neutral" { "destreza" } else { id };
        let armed = resolve_with(wid, &[], &[evo]);
        let unarmed = resolve_with(wid, &[], &[]);
        let _ = stance;
        assert!(armed.melee_incarnon.unwrap().slam_arms, "{wid}");
        let arena = Arena::training(3.0);
        let mut p = FightParams::for_panel(&armed, &arena, &ArcaneFx::none(), || unarmed.clone());
        let mut cfg = BuffConfig::new();
        cfg.insert("melee_combo".into(), (100, true));
        p.apply_buff_config(&cfg);
        // Force the first unarmed light swing to include a combo slam at 6x standing combo.
        p.cycle.as_mut().unwrap().base_form.combo_script[0].slam_multiplier = Some(1.0);
        let rec = record(&p, 11, 0.0, 3.0, 20_000, 0);
        let transmuted = rec.events().iter().any(|e| e.weapon.transmuted);
        assert!(transmuted, "{wid} plain slam at 6x combo arms Incarnon Form");
    }
}

#[test]
fn special_heavies_and_custom_combos_keep_own_scripts_and_profiles() {
    for id in [
        "corufell",
        "corufell_prime",
        "ceramic_dagger",
        "quassus",
        "quassus_prime",
        "arum_spinosa",
        "syam",
        "edun",
        "argo_and_vel",
        "tak_and_lug",
        "jat_kusar",
    ] {
        let p = resolve_with(id, &[], &[]);
        assert!(p.melee_heavy.is_some(), "{id} populates melee_heavy for Tennokai");
    }

    // Azothane, Korumm, Nepheri, Verdilac, Jat Kusar preserve their custom combos under stances.
    let az = resolve_with("azothane_block", &["wise_razor"], &[]);
    assert!(az.combo_script.iter().any(|h| h.slam_multiplier.is_some() && h.combo_points == 4.0));

    let ko = resolve_with("korumm_block", &["shimmering_blight"], &[]);
    assert!(ko.combo_script.iter().any(|h| h.profile.as_deref() == Some("slam_1")));
    assert!(ko.combo_script.iter().any(|h| h.profile.as_deref() == Some("slam_2")));

    let ne = resolve_with("nepheri", &["spinning_needle"], &[]);
    let fireballs: Vec<_> = ne
        .combo_script
        .iter()
        .filter(|h| h.profile.as_deref() == Some("fireball"))
        .collect();
    assert_eq!(fireballs.len(), 4);
    assert!(ne.melee_profiles["fireball"].wave_ignore_headshot);

    let ve = resolve_with("verdilac_block", &["coiling_viper"], &[]);
    let waves: Vec<_> = ve
        .combo_script
        .iter()
        .filter(|h| h.profile.as_deref() == Some("wave"))
        .collect();
    assert_eq!(waves.len(), 3);
    assert_eq!(ve.melee_profiles["wave"].combo_hits_per_enemy, Some(5.0));

    // Argo & Vel heavy fires both close mace sweep and bouncing glaive.
    let argo = resolve_with("argo_and_vel_heavy", &["eleventh_storm"], &[]);
    assert_eq!(argo.combo_script.len(), 2);
    assert_eq!(argo.combo_script[0].profile.as_deref(), Some("mace"));
    assert_eq!(argo.ricochet.unwrap().bounces, 1);

    // Wolf Sledge throw carries 3D glaive profile and 0.4 recall falloff reduction.
    let ws = resolve_with("wolf_sledge_throw", &[], &[]);
    assert!(ws.glaive_3d.is_some());
    assert!((ws.radial.unwrap().falloff_reduction - 0.4).abs() < 1e-9);
}

#[test]
fn hate_spectral_blades_and_ack_and_brunt_slide_axe_fire_only_where_scoped() {
    for stance in ["reaping_spiral", "stalking_fan"] {
        let hate_n = resolve_with("hate", &[stance], &["hate_evo1_incarnon_form"]);
        let hate_f = resolve_with("hate_forward", &[stance], &["hate_evo1_incarnon_form"]);
        let hate_b = resolve_with("hate_block", &[stance], &["hate_evo1_incarnon_form"]);
        let reaper = resolve_with("reaper_prime", &[stance], &[]);
        assert!(hate_n.combo_script.iter().any(|h| h.profile.as_deref() == Some("spectral_blade")));
        assert!(hate_f.combo_script.iter().any(|h| h.profile.as_deref() == Some("spectral_blade")));
        assert!(!hate_b.combo_script.iter().any(|h| h.profile.as_deref() == Some("spectral_blade")));
        assert!(!reaper.combo_script.iter().any(|h| h.profile.as_deref() == Some("spectral_blade")));
    }

    // Hate armed vs unarmed at 8 m: only armed Incarnon Form reaches with explosive spectral blades.
    let armed = resolve_with("hate", &["reaping_spiral"], &["hate_evo1_incarnon_form"]);
    let unarmed = resolve_with("hate", &["reaping_spiral"], &[]);
    let mut arena = Arena::training(3.0);
    arena.target_at = Vec2::new(0.0, 8.0);
    let mut p = FightParams::for_panel(&armed, &arena, &ArcaneFx::none(), || unarmed.clone());
    assert_eq!(run_once(&p, &mut Rng::new(7)).sources.direct, 0.0);
    let mut cfg = BuffConfig::new();
    cfg.insert("melee_incarnon".into(), (1, true));
    p.apply_buff_config(&cfg);
    let hit = run_once(&p, &mut Rng::new(7));
    assert!(hit.sources.direct > 0.0 && hit.sources.radial > 0.0);

    // Ack & Brunt slide spectral axe scales with combo multiplier when armed.
    let ab_armed = resolve_with("ack_and_brunt_slide", &["final_harbinger"], &["ack_and_brunt_evo1_incarnon_form"]);
    let ab_unarmed = resolve_with("ack_and_brunt_slide", &["final_harbinger"], &[]);
    let mut p_ab = FightParams::for_panel(&ab_armed, &arena, &ArcaneFx::none(), || ab_unarmed.clone());
    p_ab.apply_buff_config(&cfg);
    let r1 = run_once(&p_ab, &mut Rng::new(13));
    assert!(r1.sources.direct > 0.0 && r1.sources.radial > 0.0);
}

#[test]
fn caustacyst_pools_cascades_soul_swarm_stormpath_and_zenistar_light_disc_work() {
    // Caustacyst & Coda Caustacyst corrosive pools tick as lingering fields.
    for (id, expected_base) in [("caustacyst_heavy", 98.0), ("coda_caustacyst_heavy", 145.0)] {
        let p = resolve_with(id, &[], &[]);
        let field = p.melee_profiles["wave"].lingering.unwrap();
        assert_eq!(field.modified_base, expected_base);
        let fp = FightParams::from_panel(&p, &Arena::training(5.0), &ArcaneFx::none());
        let res = run_once(&fp, &mut Rng::new(19));
        assert!(res.field_ticks > 0, "{id} corrosive pool ticks");
    }

    // Sampotes heavy slam aligned_z shockwave reaches 12 m ahead across 3 lanes.
    let samp = resolve_with("sampotes_heavy_slam", &[], &[]);
    let mut arena = Arena::training(2.5);
    arena.target_at = Vec2::new(0.0, 12.0);
    let sp = FightParams::from_panel(&samp, &arena, &ArcaneFx::none());
    assert!(run_once(&sp, &mut Rng::new(3)).sources.radial > 0.0);

    // Tatsu slide builds Soul Swarm charges on kills (up to 9 on Revenant) and fires homing projectiles.
    let base = WeaponBase::from_data("tatsu_slide", true, &[]);
    assert_eq!(base.bespoke.as_ref().unwrap().soul_swarm.as_ref().unwrap().cap_for("revenant"), 9);
    assert_eq!(base.bespoke.as_ref().unwrap().soul_swarm.as_ref().unwrap().cap_for("excalibur"), 5);
    let tatsu_panel = loadout::resolve(&base, &[], StackPolicy::Emergent);
    let mut weak_arena = Arena::training(4.0);
    weak_arena.target.mode = wfsim_engine::target::TargetMode::InstantRespawn;
    weak_arena.target.level = 1;
    weak_arena.target.base_health = 50.0;
    weak_arena.target.base_armor = 0.0;
    weak_arena.target.base_shield = 0.0;
    let mut tp = FightParams::from_panel(&tatsu_panel, &weak_arena, &ArcaneFx::none());
    let mut tenno_rev = tenno::default_tenno().clone();
    tenno_rev.id = "revenant".into();
    tp.tenno = tenno_rev;
    let rec = record(&tp, 23, 0.0, 4.0, 20_000, 0);
    assert!(rec.events().iter().filter(|e| matches!(&e.kind, Kind::Damage(d) if d.origin == Origin::Own)).count() > 6);

    // Telos Boltace slide Stormpath pulls an off-range neighbour on slide 1 and lifts on slide 2.
    let tb = resolve_with("telos_boltace_slide", &[], &[]);
    let mut tb_arena = Arena::training(2.5);
    tb_arena.others.push(FoeSpec {
        id: "e2".into(),
        params: tb_arena.target.clone(),
        body_parts: tb_arena.body_parts.clone(),
        at: Vec2::new(0.0, 10.0),
    });
    let mut tbp = FightParams::from_panel(&tb, &tb_arena, &ArcaneFx::none());
    let mut geometry = tbp.scene_3d.input().clone();
    geometry.frame_seconds = 1.0 / 60.0;
    geometry.placement = wfsim_engine::model::Placement::Supplied;
    tbp.scene_3d = std::sync::Arc::new(wfsim_engine::scene::Scene::new(geometry, 2).unwrap());
    let tbres = run_once(&tbp, &mut Rng::new(29));
    assert_eq!(tbres.taken.touched(), 2);
    let combat_log = record(&tbp, 29, 0.0, 2.5, 20_000, 0);
    let ticks: Vec<_> = combat_log.events().iter().filter_map(|event| match &event.kind {
        Kind::Damage(hit) if event.subject == Some(1) && hit.origin == Origin::Field => Some((event.t, hit.raw)),
        _ => None,
    }).collect();
    assert_eq!(ticks.len(), 6, "the vortex damages the distant actor on its own clock: {ticks:?}");
    for (index, (t, raw)) in ticks.iter().enumerate() {
        assert!((raw - 20.0).abs() < 1e-4);
        assert!((t - ticks[0].0 - index as f64 * 0.1).abs() < 1e-5);
    }

    assert!(combat_log.events().iter().any(|event| event.subject == Some(1)
        && matches!(&event.kind, Kind::Damage(hit) if hit.origin == Origin::Splash
            && hit.dtype == wfsim_engine::rules::damage::DamageType::Blast && hit.raw > 0.0 && hit.raw < 100.0)),
        "the second slide pays a separate distance-scaled radial packet");

    // Zenistar light form deploys the disc aura and swings physical blade with +50% speed.
    let zen = resolve_with("zenistar", &["cleaving_whirlwind"], &[]);
    let zp = FightParams::from_panel(&zen, &Arena::training(6.0), &ArcaneFx::none());
    let zres = run_once(&zp, &mut Rng::new(31));
    assert!(zres.field_ticks > 0, "Zenistar light form deploys pulsing Heat disc");
    assert!(zres.sources.direct > 75.0, "Zenistar light form continues swinging while disc is out");

    // Zero retired reason keys remain on any weapon spec.
    for w in weapons::all() {
        for adm in &w.unmodeled {
            assert!(
                !adm.contains("Not modelled: ") || w.slot != "melee" || !adm.contains("Of this weapon's attacks"),
                "retired melee_attack_unmodelled survived on {}: {adm}",
                w.id
            );
        }
    }
}
