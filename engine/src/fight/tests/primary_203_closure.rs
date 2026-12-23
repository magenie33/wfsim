// SPDX-License-Identifier: AGPL-3.0-or-later
//! Packet and assembly controls from PRIMARY-203-CLOSURE-01.
use super::*;
use super::phase2_guns_orbs::{build_weapon_fight, strip_crit};
use crate::build::loadout::{resolve_for, ResolvedPanel};
use crate::data::weapons::kitguns::{assemble, Assembly};
use crate::model::{StackPolicy, WeaponBase};
use crate::rules::{chain, rng::Draws, space::Vec2, status::HitProcs};

fn panel(id: &str, cards: &[&str], aimed: bool, zoom: f64) -> ResolvedPanel {
    let mut t = crate::data::tenno::default_tenno().clone();
    t.state.aiming = aimed;
    t.state.scope_zoom = zoom;
    let base = WeaponBase::from_data(id, false, &[]);
    let mut pool = crate::data::mods::pool_for_weapon(id);
    crate::data::mods::with_ranks(&mut pool, cards.iter().copied());
    let mods = cards.iter().map(|id| pool.iter().find(|m| m.id == *id).unwrap()).collect::<Vec<_>>();
    resolve_for(&base, &mods, StackPolicy::Emergent, &t)
}

fn close(x: f64, y: f64) {
    assert!((x - y).abs() < 1e-4, "{x} != {y}");
}

#[test]
fn nested_crit_uses_the_direct_stats_and_independent_draws() {
    for (id, cc, cd) in [
        ("braton_incarnon", 0.3, 3.), ("mk1_braton_incarnon", 0.2, 2.4),
        ("braton_prime_incarnon", 0.3, 3.), ("braton_vandal_incarnon", 0.38, 3.2),
        ("burston_incarnon", 0.3, 3.), ("burston_prime_incarnon", 0.28, 3.),
        ("battacor_charged", 0.34, 3.), ("opticor_vandal", 0.24, 2.6),
        ("opticor_vandal_quick", 0.24, 2.6),
    ] {
        let b = WeaponBase::from_data(id, false, &[]);
        let rad = b.radial.as_ref().unwrap();
        assert!(b.radial_first);
        close(rad.base_crit_chance, cc);
        close(rad.base_crit_damage, cd);
        close(b.base_crit_chance, cc);
        close(b.base_crit_damage, cd);
    }
    let p = FightParams {
        radial_first: true, radial: Some(radial_of(0., 0.5)), duration_seconds: 0.1,
        base_crit_chance: 0.5, crit_multiplier: 2., body_parts: mono_body(1.),
        arcane: ArcaneFx::none(), ..no_status()
    };
    let mut pairs = [false; 4];
    for seed in 1..100 {
        let r = run_once(&p, &mut Rng::new(seed));
        pairs[usize::from(r.sources.direct > 100.) + 2 * usize::from(r.sources.radial > 400.)] = true;
    }
    assert_eq!(pairs, [true; 4]);
}

#[test]
fn aimed_damage_multiplies_the_base_bucket_and_zoom_adds_after_relative_crit() {
    let base = panel("vulkar", &[], false, 0.).modified_base;
    for (aimed, cards, factor) in [
        (true, &["lasting_purity"][..], 1.6),
        (false, &["serration", "lasting_purity"], 2.65),
        (true, &["lasting_purity", "serration"], 4.24),
    ] {
        close(panel("vulkar", cards, aimed, 0.).modified_base / base, factor);
    }
    for (zoom, add) in [(3., 0.15), (5., 0.25), (8., 0.50)] {
        close(panel("lanka", &["point_strike"], true, zoom).crit_chance, 0.25 * 2.5 + add);
        close(panel("lanka", &["point_strike"], false, zoom).crit_chance, 0.25 * 2.5);
    }
}

#[test]
fn attached_barbs_set_radius_before_firestorm_and_use_power_falloff() {
    for (id, radius) in [("sporothrix", 1.7), ("coda_sporothrix", 2.)] {
        for (mods, scale) in [
            (&["volatile_variant"][..], 1.),
            (&["firestorm", "volatile_variant"], 1.24),
            (&["volatile_variant", "primed_firestorm"], 1.44),
            (&["primed_firestorm", "volatile_variant"], 1.44),
        ] {
            let r = panel(id, mods, true, 0.).radial.unwrap();
            close(r.radius_m, 4. * scale);
            close(r.for_attachment(false).radius_m, radius * scale);
            close(r.falloff_at(r.radius_m * 0.5), 0.933033);
            close(r.falloff_at(r.radius_m + 0.01), 0.);
        }
    }
}

#[test]
fn discharge_only_damage_and_per_packet_status() {
    let first = crate::data::mods::ranked_id("higasa_serration", 0, 5);
    for (id, factor) in [("higasa", 1.), ("higasa_charged", 5.5)] {
        let base = panel(id, &[], true, 0.).modified_base;
        let p = panel(id, &["higasa_serration"], true, 0.);
        close(p.modified_base / base, factor);
        close(panel(id, &[&first], true, 0.).modified_base / base, if factor == 1. { 1. } else { 1.75 });
        let mut d = Draws::new(73);
        let mut seen = std::collections::BTreeSet::new();
        let active = build_weapon_fight(id, &["higasa_serration"], &[], 1.);
        for _ in 0..512 {
            let mut packet = HitProcs::default();
            packet_extras(&active, 0, &[], &mut d, &mut packet, 0.);
            assert_eq!(packet.len(), usize::from(factor > 1.));
            for ty in packet { seen.insert(ty.name()); }
        }
        assert_eq!(seen.len(), if factor > 1. { 13 } else { 0 });
    }
}

#[test]
fn health_reload_prices_missing_fraction_against_max_health() {
    let p = panel("hema", &["necrophagic_vigor"], true, 0.);
    let rule = p.bespoke.unwrap();
    close(rule.reload_health_fraction, 0.5);
    for (hp, expected) in [(500., 3.6), (250., 2.4), (50., 0.4), (5., 0.)] {
        close(wielder::reload_critical(hp, rule.reload_critical_per_step), expected);
    }
    for (hp, loaded, cap, rounds, paid) in [
        (600., 0., 100., 100., 500.), (600., 50., 100., 50., 250.),
        (600., 99., 100., 1., 5.), (50., 0., 100., 10., 50.),
        (1., 0., 100., 1., 1.), (600., 0., 200., 200., 500.),
        (0., 0., 100., 0., 0.),
    ] {
        assert_eq!(wielder::health_reload(1000., hp, loaded, cap, cap - loaded), (rounds, paid));
    }
}

#[test]
fn primary_grips_keep_native_amount_and_form_channels() {
    for (grip, range, damage, auto, delta) in [
        ("brash", 30., 33., 17., -20.), ("palmaris", 28., 34., 18., -15.),
        ("shrewd", 26., 35., 18., -10.), ("steadyslam", 20., 39., 28., 29.),
        ("tremor", 16., 41., 37., 58.),
    ] {
        let gun = |name: &str| assemble(&Assembly {
            chamber: name.into(), grip: grip.into(), loader: "thunderdrum".into(),
        }).unwrap();
        for b in [gun("gaze"), gun("vermisplicer")] {
            assert_eq!((b.fire_rate, b.range_m), (8., Some(range)));
        }
        let v = gun("vermisplicer");
        close(v.damage.values().sum(), damage);
        close(v.damage["impact"], 6. + (damage - 37.) / 4.);
        let a = gun("rattleguts");
        close(a.damage.values().sum(), auto);
        if grip == "palmaris" { close(a.damage["radiation"], 8.625 * 18. / 17.5); }
        let t = gun("tombfinger");
        for (mode, n, blast) in [("base", 3., 50.), ("charged", 2., 432.)] {
            let b = &t.blasts[mode];
            close(b.direct.values().sum(), 58. + delta);
            close(b.direct["radiation"], 18. + delta / n);
            close(b.damage["radiation"], blast + delta);
        }
    }
}

#[test]
fn star_search_uses_one_origin_and_serial_decay() {
    let b = panel("vermisplicer_primary", &[], true, 0.).beam.unwrap();
    let pts = [0., 7.1, 6.9, -5.9, 6.1].map(|x| Vec2::new(x, 0.));
    let hits = chain::resolve(&pts, &[0], chain::Splash { at: pts[0], radius_m: 0. }, chain::Spec {
        hops: b.chain_hops, range_m: b.chain_range_m, falloff: b.chain_damage_per_hop,
        compounds: b.chain_compounds, branching: b.chain_branching,
    });
    assert_eq!(hits.iter().map(|h| (h.target, h.share)).collect::<Vec<_>>(),
        [(0, 1.), (3, 0.75), (4, 0.5625), (2, 0.421875)]);
    close(panel("gaze_primary", &[], true, 0.).beam.unwrap().damage_radius_m, 2.2);
}

#[test]
fn projectile_groups_and_ignored_iterations() {
    use interactive_orbs::OrbCentre;
    let center = OrbCentre::Planar(Vec2::new(0., 0.));
    assert!(center.within_merge_range(OrbCentre::Planar(Vec2::new(3.5, 0.))));
    assert!(!center.within_merge_range(OrbCentre::Planar(Vec2::new(3.501, 0.))));
    for id in ["ferrox", "tenet_ferrox"] {
        assert!(panel(id, &[], true, 0.).radial.unwrap().takes_multishot);
    }
    for id in ["ferrox_thrown", "tenet_ferrox_thrown", "enkaus_alt"] {
        close(panel(id, &["split_chamber"], true, 0.).multishot, 1.);
    }
    for (id, damage) in [("simulor", 200.), ("synoid_simulor", 240.)] {
        let mut p = build_weapon_fight(id, &[], &[], 1.6);
        strip_crit(&mut p);
        p.magazine_size = 1.;
        p.infinite_reserve = false;
        p.reserve_ammo = 0.;
        p.multishot = 2.;
        let r = run_once(&p, &mut Rng::new(7));
        close(r.sources.radial, damage * 2.);
    }
}

#[test]
fn ignore_headshot_keeps_weakpoint_chance_only() {
    for id in ["ignis", "trumna_grenade", "trumna_prime_grenade", "sporelacer_primary"] {
        assert!(panel(id, &[], true, 0.).ignore_headshot_bonus);
    }
    assert!(!panel("ignis_wraith", &[], true, 0.).ignore_headshot_bonus);
    let mut p = FightParams {
        duration_seconds: 0.1, body_parts: all_head(), ignore_headshot_bonus: true,
        arcane: ArcaneFx::none(), weakpoint_damage: 2., base_crit_chance: 0.,
        unmodded_crit_chance: 0.5, weakpoint_crit_chance_relative: 2.,
        ..no_status()
    };
    p.body_parts[0].multiplier = 3.;
    p.body_parts[0].crit_bonus = true;
    let r = run_once(&p, &mut Rng::new(7));
    assert_eq!((r.crits, r.headshots), (1, 0));
    close(r.sources.direct, 150.);
}

#[test]
fn impact_conversion_rolls_once_and_skips_existing_slash() {
    use DamageType::{Impact, Slash};
    let p = build_weapon_fight("vulkar", &["hunter_munitions", "internal_bleeding"], &[], 1.);
    for rate in [2.49, 2.5, 2.51] {
        let mut d = Draws::new(217);
        let mut hits = 0;
        for _ in 0..4000 {
            let mut packet = HitProcs::from_slice(&[Impact, Impact]);
            roll_proc_conversion(&p, &mut d, rate, &[], &mut packet);
            hits += usize::from(packet.contains(&Slash));
        }
        let chance = f64::from(hits as u32) / 4000.;
        assert!((chance - if rate < 2.5 { 0.7 } else { 0.35 }).abs() < 0.03);
    }
    let mut d = Draws::new(27);
    for initial in [&[Impact, Slash][..], &[Slash], &[]] {
        let mut packet = HitProcs::from_slice(initial);
        roll_proc_conversion(&p, &mut d, 1., &[], &mut packet);
        assert_eq!(&packet[..], initial);
    }
    assert_eq!(d.status.next_f64(), Draws::new(27).status.next_f64());
}

#[test]
fn weakened_replaces_stacks_on_each_arrow_and_explosion() {
    let index = DEBUFF_ROSTER.iter().position(|(id, _)| *id == "weakened").unwrap();
    for id in ["evensong", "evensong_quick"] {
        let actual = build_weapon_fight(id, &[], &[], 2.);
        assert_eq!(actual.bespoke.as_ref().unwrap().kill_multishot_aura, Some((0.35, 30., 50.)));
        let mut p = FightParams {
            bespoke: actual.bespoke, duration_seconds: 0.5, body_parts: mono_body(1.),
            radial: actual.radial.map(|_| radial_of(0., 0.)), arcane: ArcaneFx::none(), ..no_status()
        };
        for (vip, guard, expected) in [(false, 0., 7), (true, 0., 5), (false, 1e6, 5), (true, 1e6, 3)] {
            p.foe = frail_target(TargetMode::InfiniteHealth, 0., guard);
            p.foe.stack_caps = vip.then_some(crate::target::StackCaps { general: 4, impact: 4, puncture: 3 });
            let trace = replay(&p, 7, 60);
            assert_eq!(trace.frames.iter().map(|f| f.debuffs[0][index] as usize).max(), Some(expected), "{id} {vip} {guard}");
            let r = run_once(&p, &mut Rng::new(7));
            assert_eq!(r.procs as usize, expected * if p.radial.is_some() { 2 } else { 1 });
        }
    }
}

#[test]
fn pierced_contacts_carry_direct_procs_without_another_blast() {
    let mut p = FightParams {
        radial_first: true, duration_seconds: 0.1, radial: Some(radial_of(0., 1.)),
        base_crit_chance: 1., slash_on_crit: 1., punch_through_m: 3.,
        target_at: Vec2::new(0., 5.), body_parts: mono_body(1.),
        foe: frail_target(TargetMode::InfiniteHealth, 0., 0.),
        arcane: ArcaneFx::none(), ..no_status()
    };
    let one = run_once(&p, &mut Rng::new(17));
    assert_eq!(one.procs, 2);
    p.others.push(crate::formation::FoeSpec {
        id: "behind".into(), at: Vec2::new(0., 9.), params: p.foe.clone(), body_parts: p.body_parts.clone(),
    });
    let two = run_once(&p, &mut Rng::new(17));
    assert_eq!(two.procs, 3);
    close(two.sources.radial, one.sources.radial);
}

#[test]
fn kill_aura_refreshes_in_affinity_range() {
    let p = build_weapon_fight("evensong", &[], &[], 60.);
    let ally = FightParams { player_at: Vec2::new(p.player_at.x + 50., p.player_at.y), ..flat_base() };
    let far = FightParams { player_at: Vec2::new(p.player_at.x + 51., p.player_at.y), ..flat_base() };
    let mut seats = [&p, &ally, &far].into_iter().enumerate().map(|(i, params)| {
        open(params, Seat(i), &mut Rng::new(7), &crate::record::Record::off(), &None).1
    }).collect::<Vec<_>>();
    for at in [0., 29.] {
        seats[0].arc.on_kill(&p, at, 1.);
        run::distribute_kill_auras(&mut seats);
        for seat in &seats[..2] { assert_eq!(seat.arc.multishot_aura, (0.35, at + 30.)); }
        assert_eq!(seats[2].arc.multishot_aura, (0., 0.));
    }
}
