// SPDX-License-Identifier: AGPL-3.0-or-later
//! Unit and integration tests for Phase 2 firearm orbs, cluster bomblet CO,
//! manual-detonation mines, shootable cubes, duplex triggers, spool status, and
//! multi-stage ranged attacks.

use super::*;
use crate::arena::Arena;
use crate::build::loadout::resolve;
use crate::data::arcanes::ArcaneFx;
use crate::formation::FoeSpec;
use crate::model::{CoBehavior, StackPolicy, WeaponBase};
use crate::rules::damage::DamageType;
use crate::rules::space::Vec2;

pub(super) fn build_weapon_fight(id: &str, mod_ids: &[&str], evos: &[&str], duration: f64) -> FightParams {
    let base = WeaponBase::from_data(id, false, evos);
    let pool = crate::data::mods::pool_for_weapon(id);
    let picked: Vec<&crate::model::ModDef> = mod_ids
        .iter()
        .map(|mid| {
            pool.iter()
                .find(|m| m.id == *mid)
                .unwrap_or_else(|| panic!("{id}: missing mod {mid}"))
        })
        .collect();
    let panel = resolve(&base, &picked, StackPolicy::Emergent);
    let mut p = FightParams::from_panel(&panel, &Arena::training(duration), &ArcaneFx::none());
    p.foe = frail_target(TargetMode::InfiniteHealth, 0.0, 0.0);
    p.body_parts = mono_body(1.0);
    p
}

pub(super) fn strip_crit(p: &mut FightParams) {
    p.base_crit_chance = 0.0;
    p.unmodded_crit_chance = 0.0;
    p.crit_multiplier = 1.0;
    p.unmodded_crit_damage = 1.0;
    if let Some(inputs) = p.critical_inputs.as_mut() {
        inputs.set_supplied_chance(0.0, 0.0);
        inputs.set_supplied_damage(1.0, 1.0, None);
    }
    if let Some(rad) = p.radial.as_mut() {
        rad.crit_chance = 0.0;
        rad.base_crit_chance = 0.0;
        rad.crit_damage = 1.0;
        rad.base_crit_damage = 1.0;
        if let Some(inputs) = rad.critical_inputs.as_mut() {
            inputs.set_supplied_chance(0.0, 0.0);
            inputs.set_supplied_damage(1.0, 1.0, None);
        }
    }
    if let Some(ir) = p.impact_radial.as_mut() {
        ir.crit_chance = 0.0;
        ir.base_crit_chance = 0.0;
        ir.crit_damage = 1.0;
        ir.base_crit_damage = 1.0;
        if let Some(inputs) = ir.critical_inputs.as_mut() {
            inputs.set_supplied_chance(0.0, 0.0);
            inputs.set_supplied_damage(1.0, 1.0, None);
        }
    }
    if let Some(l) = p.lingering.as_mut() {
        l.crit_chance = 0.0;
        l.base_crit_chance = 0.0;
        l.crit_damage = 1.0;
        l.base_crit_damage = 1.0;
        l.critical_inputs = None;
    }
    if let Some(cl) = p.cluster.as_mut() {
        cl.contact.crit_chance = 0.0;
        cl.contact.base_crit_chance = 0.0;
        cl.contact.crit_damage = 1.0;
        cl.contact.base_crit_damage = 1.0;
        cl.contact.critical_inputs = None;
        cl.blast.crit_chance = 0.0;
        cl.blast.base_crit_chance = 0.0;
        cl.blast.crit_damage = 1.0;
        cl.blast.base_crit_damage = 1.0;
        cl.blast.critical_inputs = None;
    }
    if let Some(sp) = p.simulor_parts.as_mut() {
        for m in &mut sp.merge {
            m.crit_chance = 0.0;
            m.base_crit_chance = 0.0;
            m.crit_damage = 1.0;
            m.base_crit_damage = 1.0;
            m.critical_inputs = None;
        }
        for d in &mut sp.detonate {
            d.crit_chance = 0.0;
            d.base_crit_chance = 0.0;
            d.crit_damage = 1.0;
            d.base_crit_damage = 1.0;
            d.critical_inputs = None;
        }
        sp.spontaneous_impact.crit_chance = 0.0;
        sp.spontaneous_impact.base_crit_chance = 0.0;
        sp.spontaneous_impact.crit_damage = 1.0;
        sp.spontaneous_impact.base_crit_damage = 1.0;
        sp.spontaneous_impact.critical_inputs = None;
        sp.vortex.crit_chance = 0.0;
        sp.vortex.base_crit_chance = 0.0;
        sp.vortex.crit_damage = 1.0;
        sp.vortex.base_crit_damage = 1.0;
        sp.vortex.critical_inputs = None;
    }
    if let Some(mp) = p.mutalist_parts.as_mut() {
        mp.contact.crit_chance = 0.0;
        mp.contact.base_crit_chance = 0.0;
        mp.contact.crit_damage = 1.0;
        mp.contact.base_crit_damage = 1.0;
        mp.contact.critical_inputs = None;
        mp.merge.crit_chance = 0.0;
        mp.merge.base_crit_chance = 0.0;
        mp.merge.crit_damage = 1.0;
        mp.merge.base_crit_damage = 1.0;
        mp.merge.critical_inputs = None;
        mp.expiry.crit_chance = 0.0;
        mp.expiry.base_crit_chance = 0.0;
        mp.expiry.crit_damage = 1.0;
        mp.expiry.base_crit_damage = 1.0;
        mp.expiry.critical_inputs = None;
    }
    if let Some(em) = p.embed.as_mut() {
        for r in [&mut em.hit, &mut em.explosion] {
            r.crit_chance = 0.0;
            r.base_crit_chance = 0.0;
            r.crit_damage = 1.0;
            r.base_crit_damage = 1.0;
            r.critical_inputs = None;
        }
        if let Some(sp) = em.spores.as_mut() {
            sp.blast.crit_chance = 0.0;
            sp.blast.base_crit_chance = 0.0;
            sp.blast.crit_damage = 1.0;
            sp.blast.base_crit_damage = 1.0;
            sp.blast.critical_inputs = None;
        }
    }
}

#[test]
fn cluster_bomblet_co_applies_unclamped_fraction_on_contact_only() {
    for (id, want_beh, want_frac) in [
        ("zarr", CoBehavior::AdditiveWithBaseDamage, 25.0 / 15.0),
        ("kuva_zarr", CoBehavior::AdditiveWithBaseDamage, 50.0 / 15.0),
        ("kulstar", CoBehavior::AdditiveWithBaseDamage, 200.0 / 75.0),
        ("sporelacer_secondary", CoBehavior::AdditiveWithBaseDamage, 57.0 / 9.0),
        ("phantasma_charged", CoBehavior::Independent, 1.0),
        ("phantasma_prime_charged", CoBehavior::Independent, 1.0),
    ] {
        let base = WeaponBase::from_data(id, false, &[]);
        let cl = base.cluster.unwrap_or_else(|| panic!("{id}: missing cluster"));
        assert_eq!(cl.contact_co_behavior, Some(want_beh), "{id} behavior");
        assert!(
            (cl.contact_co_base_fraction.unwrap() - want_frac).abs() < 1e-9,
            "{id} fraction"
        );
    }

    // Zarr: 1 shot = 25 Impact direct + 500 Blast radial + 6 bomblets x (15 Blast contact + 50 Blast radial) = 915.
    // Fire 2 shots where Shot 1 forces 1 non-damaging Cold proc:
    // Shot 2 sees 1 status type -> +25 on direct + 6 * (15 * 25/15) = +150 on bomblet contacts, 0 on radials = +175!
    let mut plain = build_weapon_fight("zarr", &[], &[], 2.0);
    strip_crit(&mut plain);
    plain.magazine_size = 2.0;
    plain.infinite_reserve = false;
    plain.reserve_ammo = 0.0;
    plain.forced_procs = vec![DamageType::Cold];
    plain.status_chance = 0.0;
    plain.base_status_chance = 0.0;
    if let Some(r) = plain.radial.as_mut() {
        r.status_chance = 0.0;
        r.base_status_chance = 0.0;
    }
    if let Some(cl) = plain.cluster.as_mut() {
        cl.contact.status_chance = 0.0;
        cl.contact.base_status_chance = 0.0;
        cl.blast.status_chance = 0.0;
        cl.blast.base_status_chance = 0.0;
    }
    let mut with_co = plain.clone();
    with_co.co_per_type = 1.0;

    let d0 = run_once(&plain, &mut Rng::new(7)).effective_damage();
    let d1 = run_once(&with_co, &mut Rng::new(7)).effective_damage();
    assert!((d0 - 1180.0).abs() < 1e-6, "2 unprimed Zarr shots (2 x 590): {d0}");
    assert!(
        (d1 - d0 - 175.0).abs() < 1e-6,
        "Shot 2 gains +25 direct + 6 * 25 bomblet contact = +175 CO delta, got {} ({d0} -> {d1})",
        d1 - d0
    );

    // Phantasma Charged: Multiplying CO (`independent`, 1.0) on Shot 2 sees 2 status types
    // (`Cold` on Shot 1 direct + forced `Impact` on Shot 1 bomblet blasts) -> +200% on direct (15)
    // and 5x bomblet contacts (5 * 3 = 15) = +60, while parent radial (73) and bomblet blasts (5 * 18) get 0.
    let mut ph0 = build_weapon_fight("phantasma_charged", &[], &[], 5.0);
    strip_crit(&mut ph0);
    ph0.magazine_size = 2.0;
    ph0.ammo_cost = 1.0;
    ph0.infinite_reserve = false;
    ph0.reserve_ammo = 0.0;
    ph0.forced_procs = vec![DamageType::Cold];
    ph0.status_chance = 0.0;
    ph0.base_status_chance = 0.0;
    if let Some(r) = ph0.radial.as_mut() {
        r.status_chance = 0.0;
        r.base_status_chance = 0.0;
    }
    if let Some(cl) = ph0.cluster.as_mut() {
        cl.contact.status_chance = 0.0;
        cl.contact.base_status_chance = 0.0;
        cl.blast.status_chance = 0.0;
        cl.blast.base_status_chance = 0.0;
    }
    let mut ph1 = ph0.clone();
    ph1.co_per_type = 1.0;
    let p_base = run_once(&ph0, &mut Rng::new(7)).effective_damage();
    let p_co = run_once(&ph1, &mut Rng::new(7)).effective_damage();
    assert!(
        (p_co - p_base - 60.0).abs() < 1e-6,
        "Phantasma charged multiplying CO delta expected 60.0, got {} ({p_base} -> {p_co})",
        p_co - p_base
    );
}

#[test]
fn simulor_orb_merges_activates_vortex_detonates_and_supports_spontaneous_singularity() {
    // 4 Simulor shots over 2.1 s in vortex mode:
    // Merges at S=2 (120), S=3 (140), S=4 (160) = 420 + 4 vortex ticks x 50 = 200 -> 620 total!
    let mut p = build_weapon_fight("simulor", &[], &[], 2.1);
    strip_crit(&mut p);
    p.magazine_size = 4.0;
    p.infinite_reserve = false;
    p.reserve_ammo = 0.0;
    if let Some(sp) = p.simulor_parts.as_mut() {
        for m in &mut sp.merge {
            m.status_chance = 0.0;
            m.base_status_chance = 0.0;
        }
        sp.vortex.status_chance = 0.0;
        sp.vortex.base_status_chance = 0.0;
    }
    let res = run_once(&p, &mut Rng::new(7));
    let expected = 120.0 + 140.0 + 160.0 + 4.0 * 50.0;
    assert!(
        (res.effective_damage() - expected).abs() < 1.0,
        "Simulor 3 merges (420) + 4 vortex ticks (200) = 620, got {}",
        res.effective_damage()
    );

    // Detonate mode on Synoid Simulor: merges 150 + 175 + 200 = 525, then AltFire detonates for 240 Magnetic + forced Electricity!
    let modes = crate::data::weapons::play_modes("synoid_simulor");
    let det_mode = modes.iter().find(|m| m.id == "detonate").expect("detonate mode");
    let mut syn = build_weapon_fight("synoid_simulor", &[], &[], 1.4);
    strip_crit(&mut syn);
    syn.magazine_size = 4.0;
    syn.infinite_reserve = false;
    syn.reserve_ammo = 0.0;
    syn.apl_inserted = det_mode.rules();
    if let Some(sp) = syn.simulor_parts.as_mut() {
        for m in &mut sp.merge {
            m.status_chance = 0.0;
            m.base_status_chance = 0.0;
        }
        for d in &mut sp.detonate {
            d.status_chance = 0.0;
            d.base_status_chance = 0.0;
        }
    }
    let syn_res = run_once(&syn, &mut Rng::new(7));
    assert!(
        syn_res.effective_damage() >= 150.0 + 175.0 + 200.0 + 240.0 - 1.0,
        "Synoid Simulor merges (525) + manual detonation (240 + forced Electricity DoT): {}",
        syn_res.effective_damage()
    );
    assert!(syn_res.procs >= 1, "manual detonation forces Electricity proc");

    // Spontaneous Singularity on Simulor: 1 shot explodes immediately for 200 * 1.9 = 380 Magnetic!
    let mut ss = build_weapon_fight("simulor", &["spontaneous_singularity"], &[], 0.25);
    strip_crit(&mut ss);
    if let Some(sp) = ss.simulor_parts.as_mut() {
        sp.spontaneous_impact.status_chance = 0.0;
        sp.spontaneous_impact.base_status_chance = 0.0;
    }
    ss.spontaneous_singularity = Some((0.90, 0.0));
    let ss_res = run_once(&ss, &mut Rng::new(7));
    assert!(
        (ss_res.effective_damage() - 380.0).abs() < 1.0,
        "Spontaneous Singularity immediate impact 200 * 1.9 = 380, got {}",
        ss_res.effective_damage()
    );
}

#[test]
fn mutalist_quanta_passthrough_and_bursting_mass_scale_correctly() {
    let orb_base = WeaponBase::from_data("mutalist_quanta_orb", false, &[]);
    let orb_panel = resolve(&orb_base, &[], StackPolicy::Emergent);
    let parts = *orb_panel.mutalist_parts.expect("mutalist_parts");

    let mut bs = BespokeState::new();
    bs.mutalist_orbs.push(super::super::interactive_orbs::LiveMutalistOrb {
        stacks: 3,
        at: super::super::interactive_orbs::OrbCentre::Planar(Vec2::new(1.0, 0.0)),
        expires_at: 10.0,
        next_contact_tick: 1.0,
        accumulated_damage: DamageVector::new(),
        accumulated_mb: 0.0,
        compression: false,
        bursting_mass: Some((2.0, 15.0)),
        parts,
    });
    let mut pre = DamageVector::new();
    pre.add(DamageType::Puncture, 25.0);
    let mut qv = pre.quantized_against(25.0);
    let mut mb = 25.0;
    let mut fc = 0.0;
    let mut cd_mult = 1.0;
    super::super::interactive_orbs::apply_mutalist_passthrough(
        0.5, 1, &mut bs, &mut pre, &mut qv, &mut mb, &mut fc, &mut cd_mult,
    );
    assert!((mb - 16.5).abs() < 1e-6, "0.66 * 25 = 16.5, got {mb}");
    assert!((pre.total() - 99.0).abs() < 1e-6, "16.5 + 82.5 Elec = 99.0, got {}", pre.total());
    assert!((fc - 0.25).abs() < 1e-9);
    assert!((cd_mult - 1.25).abs() < 1e-9);
    assert!((bs.mutalist_orbs[0].accumulated_damage.total() - qv.total()).abs() < 1e-6);

    // Add a second orb (K=2): flat_crit adds +0.50, while cd_mult remains 1.25 (applied once!).
    bs.mutalist_orbs.push(bs.mutalist_orbs[0]);
    let mut pre2 = DamageVector::new();
    pre2.add(DamageType::Puncture, 25.0);
    let mut qv2 = pre2.quantized_against(25.0);
    let mut mb2 = 25.0;
    let mut fc2 = 0.0;
    let mut cd_mult2 = 1.0;
    super::super::interactive_orbs::apply_mutalist_passthrough(
        0.5, 1, &mut bs, &mut pre2, &mut qv2, &mut mb2, &mut fc2, &mut cd_mult2,
    );
    assert!((mb2 - 25.0 * 0.66 * 0.66).abs() < 1e-6);
    assert!((fc2 - 0.50).abs() < 1e-9);
    assert!((cd_mult2 - 1.25).abs() < 1e-9, "1.25x crit damage must not compound across 2 orbs");

    // Full end-to-end orb_passthrough + Bursting Mass simulation vs plain primary fire!
    let modes = crate::data::weapons::play_modes("mutalist_quanta");
    let pass_mode = modes.iter().find(|m| m.id == "orb_passthrough").expect("orb_passthrough");
    let pool = crate::data::mods::pool_for_weapon("mutalist_quanta");
    let bm = pool.iter().find(|m| m.id == "bursting_mass").expect("bursting_mass");

    let base_pri = WeaponBase::from_data("mutalist_quanta", false, &[]);
    let base_orb = WeaponBase::from_data("mutalist_quanta_orb", false, &[]);
    let arena = Arena::training(12.0);
    let p_pri_plain = resolve(&base_pri, &[], StackPolicy::Emergent);
    let mut f_plain = FightParams::from_panel(&p_pri_plain, &arena, &ArcaneFx::none());
    f_plain.foe = frail_target(TargetMode::InfiniteHealth, 0.0, 0.0);

    let p_pri_bm = resolve(&base_pri, &[bm], StackPolicy::Emergent);
    let p_orb_bm = resolve(&base_orb, &[bm], StackPolicy::Emergent);
    let mut f_pri = FightParams::from_panel(&p_pri_bm, &arena, &ArcaneFx::none());
    let mut f_orb = FightParams::from_panel(&p_orb_bm, &arena, &ArcaneFx::none());
    f_pri.foe = frail_target(TargetMode::InfiniteHealth, 0.0, 0.0);
    f_orb.foe = frail_target(TargetMode::InfiniteHealth, 0.0, 0.0);
    f_pri.apl_inserted = pass_mode.rules();
    f_orb.apl_inserted = pass_mode.rules();
    let f_combo = f_pri.with_toggle(f_orb, 0.0, 0.0);

    let d_plain = monte_carlo(&f_plain, 2, 11).mean_damage;
    let d_combo = monte_carlo(&f_combo, 2, 11).mean_damage;
    assert!(
        d_combo > d_plain * 6.0,
        "Orb passthrough + Bursting Mass (200% detonation) should vastly exceed plain fire: {d_combo} vs {d_plain}"
    );
}

#[test]
fn manual_detonation_mines_and_quanta_cube_detonate_work() {
    // Castanas: 2-round magazine, 160 Electricity radial with forced Electricity proc, manual detonation!
    let mut cas = build_weapon_fight("castanas", &[], &[], 0.8);
    strip_crit(&mut cas);
    cas.infinite_reserve = false;
    cas.reserve_ammo = 0.0;
    if let Some(r) = cas.radial.as_mut() {
        r.status_chance = 0.0;
        r.base_status_chance = 0.0;
    }
    let cas_res = run_once(&cas, &mut Rng::new(7));
    assert!(
        cas_res.effective_damage() >= 320.0,
        "2 Castanas mines manually detonated for >= 320 Electricity: {}",
        cas_res.effective_damage()
    );
    assert!(cas_res.procs >= 2, "each Castanas detonation forces Electricity proc");

    // Penta live-grenade cap = 5: 1 pull with multishot = 7.0 is capped at 5 live grenades (5 * 350 = 1750 Blast)!
    let mut penta = build_weapon_fight("penta", &[], &[], 1.5);
    strip_crit(&mut penta);
    penta.damage = DamageVector::new();
    penta.magazine_size = 1.0;
    penta.infinite_reserve = false;
    penta.reserve_ammo = 0.0;
    penta.multishot = 7.0;
    penta.base_multishot = 7.0;
    if let Some(r) = penta.radial.as_mut() {
        r.status_chance = 0.0;
        r.base_status_chance = 0.0;
    }
    let penta_res = run_once(&penta, &mut Rng::new(7));
    assert!(
        (penta_res.effective_damage() - 5.0 * 350.0).abs() < 1.0,
        "7-multishot Penta capped at 5 live grenades (1750 Blast), got {}",
        penta_res.effective_damage()
    );

    // Quanta `cube_detonate` mode: lobs cube (10 ammo) and shoots it with primary beam for 600 Blast in 6 m (0 falloff)!
    // Place a second target 4.5 m away: contact cube (0.5 m radius) misses body 1, while shot cube (6.0 m radius) hits body 1 for full 600 Blast!
    let modes = crate::data::weapons::play_modes("quanta");
    let cube_mode = modes.iter().find(|m| m.id == "cube_detonate").expect("cube_detonate");
    let mut q_pri = build_weapon_fight("quanta", &[], &[], 0.35);
    let mut q_cube = build_weapon_fight("quanta_cube", &[], &[], 0.35);
    strip_crit(&mut q_pri);
    strip_crit(&mut q_cube);
    q_pri.status_chance = 0.0;
    q_cube.status_chance = 0.0;
    if let Some(r) = q_cube.radial.as_mut() {
        r.status_chance = 0.0;
    }
    let neighbour = FoeSpec {
        id: String::new(),
        at: Vec2::new(q_pri.target_at.x, q_pri.target_at.y + 4.5),
        params: frail_target(TargetMode::InfiniteHealth, 0.0, 0.0),
        body_parts: mono_body(1.0),
    };
    q_pri.others = vec![neighbour.clone()];
    q_cube.others = vec![neighbour];
    q_pri.magazine_size = 11.0;
    q_cube.magazine_size = 11.0;
    q_pri.infinite_reserve = false;
    q_cube.infinite_reserve = false;
    q_pri.reserve_ammo = 0.0;
    q_cube.reserve_ammo = 0.0;
    q_pri.apl_inserted = cube_mode.rules();
    q_cube.apl_inserted = cube_mode.rules();
    let q_combo = q_pri.with_toggle(q_cube, 0.0, 0.0);
    let q_res = run_once(&q_combo, &mut Rng::new(7));
    let b1 = q_res.taken.by_body().0[1];
    assert!(
        (b1 - 600.0).abs() < 1.0,
        "Quanta shot cube deals 600 Blast with 0 falloff at 4.5 m to neighbour, got {b1}"
    );
}

#[test]
fn zylok_duplex_cadence_and_precisions_payoff_headshot_pairs() {
    // Zylok Prime + Precision's Payoff: base 210 + 30 = 240.
    // 4 duplex pairs on 100% headshots ramp 240 -> 260 -> 280 -> 300 (sum 2160 vs 1920 bodyshots).
    let mut p_head = build_weapon_fight(
        "zylok_prime",
        &[],
        &["zylok_prime_precisions_payoff"],
        3.5,
    );
    strip_crit(&mut p_head);
    p_head.status_chance = 0.0;
    p_head.base_status_chance = 0.0;
    p_head.headshot_damage_bonus = 0.0;
    p_head.infinite_reserve = false;
    p_head.reserve_ammo = 0.0;
    p_head.magazine_size = 8.0;
    p_head.body_parts = vec![BodyPart {
        name: "head".into(),
        aim_weight: 1.0,
        multiplier: 1.0,
        is_head: true,
        is_weak_point: true,
        crit_bonus: false,
        ..Default::default()
    }];

    let mut p_body = p_head.clone();
    p_body.body_parts = mono_body(1.0);

    let d_head = run_once(&p_head, &mut Rng::new(7)).effective_damage();
    let d_body = run_once(&p_body, &mut Rng::new(7)).effective_damage();
    assert!((d_body - 1920.0).abs() < 2.0, "bodyshots: 8 * 240 = 1920, got {d_body}");
    assert!(
        (d_head - 2160.0).abs() < 4.0,
        "4 headshot duplex pairs ramp 240 -> 260 -> 280 -> 300 (sum 2160), got {d_head}"
    );
}

#[test]
fn kohm_spool_scales_per_pellet_status_chance_inversely_with_pellets() {
    let mut p = build_weapon_fight("kuva_kohm", &[], &[], 0.1);
    p.magazine_size = 1.0;
    p.infinite_reserve = false;
    p.reserve_ammo = 0.0;
    let mut procs = 0u32;
    let trials = 200u32;
    for seed in 1..=trials {
        procs += run_once(&p, &mut Rng::new(u64::from(seed))).procs;
    }
    let mean_procs = f64::from(procs) / f64::from(trials);
    assert!(
        mean_procs > 0.78 && mean_procs < 1.0,
        "opening 1-pellet Kuva Kohm shot should proc ~90% of the time (not 7.5%), got {mean_procs}"
    );
}

#[test]
fn sporothrix_delay_and_volatile_variant_instant_multi_pierce_blast() {
    let mut base_short = build_weapon_fight("sporothrix", &[], &[], 0.5);
    strip_crit(&mut base_short);
    base_short.sniper_combo = None;
    base_short.magazine_size = 1.0;
    base_short.infinite_reserve = false;
    base_short.reserve_ammo = 0.0;
    base_short.status_chance = 0.0;
    base_short.base_status_chance = 0.0;
    if let Some(r) = base_short.radial.as_mut() {
        r.status_chance = 0.0;
        r.base_status_chance = 0.0;
    }
    let mut base_after_delay = base_short.clone();
    base_after_delay.duration_seconds = 1.2;
    let d_short = run_once(&base_short, &mut Rng::new(7)).effective_damage();
    let d_after = run_once(&base_after_delay, &mut Rng::new(7)).effective_damage();
    assert!((d_short - 371.0).abs() < 1.0, "0.9s delayed barb has not erupted at 0.5s: {d_short}");
    assert!((d_after - 412.0).abs() < 1.0, "0.9s delayed barb (41) erupts by 1.2s: {d_after}");

    let base_spec = WeaponBase::from_data("sporothrix", false, &[]);
    let pool = crate::data::mods::pool_for_weapon("sporothrix");
    let vv = pool.iter().find(|m| m.id == "volatile_variant").expect("volatile_variant");
    let pfs = pool.iter().find(|m| m.id == "primed_firestorm").expect("primed_firestorm");
    let panel = resolve(&base_spec, &[vv, pfs], StackPolicy::Emergent);
    let rad = panel.radial.expect("sporothrix radial");
    assert!((panel.punch_through_m - 3.0).abs() < 1e-9, "AoE punch-through unlocked at 3.0m");
    assert!((rad.delay_seconds - 0.0001).abs() < 1e-9, "barb embed timer");
    assert!(
        (rad.radius_m - 4.0 * 1.44).abs() < 1e-6,
        "4m attached radius before Primed Firestorm: expected {}, got {}",
        4.0 * 1.44,
        rad.radius_m
    );
    assert!(
        (rad.status_chance - 0.53 * 1.5).abs() < 1e-6,
        "+50% radial status chance: expected {}, got {}",
        0.53 * 1.5,
        rad.status_chance
    );

    let mut p_vv = FightParams::from_panel(&panel, &Arena::training(0.4), &ArcaneFx::none());
    strip_crit(&mut p_vv);
    p_vv.status_chance = 0.0;
    p_vv.base_status_chance = 0.0;
    if let Some(r) = p_vv.radial.as_mut() {
        r.status_chance = 0.0;
        r.base_status_chance = 0.0;
    }
    p_vv.foe = frail_target(TargetMode::InfiniteHealth, 0.0, 0.0);
    p_vv.body_parts = mono_body(1.0);
    let dir = Vec2::new(
        p_vv.target_at.x - p_vv.player_at.x,
        p_vv.target_at.y - p_vv.player_at.y,
    );
    let norm = (dir.x * dir.x + dir.y * dir.y).sqrt().max(1.0);
    let behind = Vec2::new(
        p_vv.target_at.x + 2.0 * dir.x / norm,
        p_vv.target_at.y + 2.0 * dir.y / norm,
    );
    p_vv.others = vec![FoeSpec {
        id: String::new(),
        at: behind,
        params: frail_target(TargetMode::InfiniteHealth, 0.0, 0.0),
        body_parts: mono_body(1.0),
    }];
    let vv_res = run_once(&p_vv, &mut Rng::new(7));
    let by_body = &vv_res.taken.by_body().0;
    assert!(
        by_body[0] > 371.0 + 41.0 + 35.0 && by_body[1] > 371.0 + 41.0 + 35.0,
        "both lined-up targets take direct + 2 barb explosions: body0={}, body1={}",
        by_body[0],
        by_body[1]
    );
}

#[test]
fn lenz_cold_pulse_tenet_plinx_mag_scaling_alternox_field_panthera_miss_and_azima_disc() {
    // 1. Lenz immediate Cold pulse + forced Cold proc before 1.3s Blast collapse!
    let mut lenz = build_weapon_fight("lenz", &[], &[], 1.5);
    strip_crit(&mut lenz);
    lenz.status_chance = 0.0;
    lenz.base_status_chance = 0.0;
    if let Some(ir) = lenz.impact_radial.as_mut() {
        ir.status_chance = 0.0;
        ir.base_status_chance = 0.0;
    }
    let lenz_early = run_once(&lenz, &mut Rng::new(7));
    assert!((lenz_early.effective_damage() - 60.0).abs() < 1.0, "50 Impact + 10 Cold pulse = 60, got {}", lenz_early.effective_damage());
    assert_eq!(lenz_early.procs, 2, "forced Impact + forced Cold on impact");

    // 2. Tenet Plinx Charged mag scaling + 50% radial SC + 2.0s battery delay!
    let base_plinx = WeaponBase::from_data("tenet_plinx_charged", false, &[]);
    let plinx_pool = crate::data::mods::pool_for_weapon("tenet_plinx_charged");
    let slip = plinx_pool.iter().find(|m| m.id == "primed_slip_magazine").expect("primed_slip_magazine");
    let p_plinx = resolve(&base_plinx, &[slip], StackPolicy::Emergent);
    assert!((p_plinx.damage.total() - 1600.0).abs() < 1.0, "direct 1600: {}", p_plinx.damage.total());
    assert!((p_plinx.radial.unwrap().damage.total() - 1600.0).abs() < 1.0, "radial 1600");
    assert!((p_plinx.radial.unwrap().status_chance - 0.50).abs() < 1e-9, "50% radial SC");
    assert!((p_plinx.reload_seconds - 2.8).abs() < 1e-9, "2.0s delay + 16/20s refill = 2.8s, got {}", p_plinx.reload_seconds);
    assert!((p_plinx.magazine_size - 1.0).abs() < 1e-9, "alt-fire remains 1 shot per full battery");

    // 3. Alternox Alt lingering field + 10s terminal blast + Primary Compression!
    let mut alt0 = build_weapon_fight("alternox_alt", &[], &[], 11.0);
    strip_crit(&mut alt0);
    alt0.magazine_size = 1.0;
    alt0.infinite_reserve = false;
    alt0.reserve_ammo = 0.0;
    if let Some(l) = alt0.lingering.as_mut() {
        l.crit_chance = 0.0;
        l.base_crit_chance = 0.0;
        l.crit_damage = 1.0;
        l.base_crit_damage = 1.0;
        l.status_chance = 0.0;
        l.base_status_chance = 0.0;
    }
    if let Some(r) = alt0.radial.as_mut() {
        r.status_chance = 0.0;
        r.base_status_chance = 0.0;
    }
    let mut alt_comp = alt0.clone();
    alt_comp.compression_multiplier = 2.0;
    let d_alt0 = run_once(&alt0, &mut Rng::new(7)).effective_damage();
    let d_alt_comp = run_once(&alt_comp, &mut Rng::new(7)).effective_damage();
    assert!((d_alt0 - 650.0).abs() < 2.0, "10 x 50 field + 150 delayed blast = 650, got {d_alt0}");
    assert!((d_alt_comp - 1300.0).abs() < 4.0, "Primary Compression 2x scales both field and blast to 1300, got {d_alt_comp}");

    // 4. Panthera Alt: missing target out of range (gap > 6 m) spends 0 ammo (`reloads == 0`)!
    let mut pan = build_weapon_fight("panthera_alt", &[], &[], 40.0);
    pan.player_at = Vec2::new(0.0, 0.0);
    pan.target_at = Vec2::new(20.0, 0.0);
    let pan_res = run_once(&pan, &mut Rng::new(7));
    assert_eq!(pan_res.effective_damage(), 0.0);
    assert_eq!(pan_res.reloads, 0, "Panthera sawblade spends 0 ammo when missing");

    // 5. Azima Alt: 1 full-magazine (75 rounds) turret disc spins for 75 volleys of four traces plus a 75 Blast end burst.
    let mut az = build_weapon_fight("azima_alt", &[], &[], 12.0);
    strip_crit(&mut az);
    az.infinite_reserve = false;
    az.reserve_ammo = 0.0;
    if let Some(l) = az.lingering.as_mut() {
        l.crit_chance = 0.0;
        l.base_crit_chance = 0.0;
        l.crit_damage = 1.0;
        l.base_crit_damage = 1.0;
        l.status_chance = 0.0;
        l.base_status_chance = 0.0;
    }
    if let Some(r) = az.radial.as_mut() {
        r.status_chance = 0.0;
        r.base_status_chance = 0.0;
    }
    let az_res = run_once(&az, &mut Rng::new(7));
    assert!(
        (az_res.effective_damage() - 6075.0).abs() < 5.0,
        "Azima turret disc 300 x 20 + 75 Blast = 6075, got {}",
        az_res.effective_damage()
    );
}

#[test]
fn tysis_and_coda_tysis_deal_three_embedded_corrosive_ticks_and_scale_with_valence() {
    for (id, direct, tick, head) in [
        ("tysis", 49.0, 27.0, false),
        ("tysis", 49.0, 27.0, true),
        ("coda_tysis", 76.0, 59.0, false),
    ] {
        let mut p = build_weapon_fight(id, &[], &[], 3.0);
        strip_crit(&mut p);
        p.magazine_size = 1.0;
        p.infinite_reserve = false;
        p.reserve_ammo = 0.0;
        p.status_chance = 0.0;
        p.base_status_chance = 0.0;
        if head {
            p.body_parts = vec![BodyPart {
                name: "head".to_string(),
                aim_weight: 1.0,
                multiplier: 1.0,
                is_head: true,
                is_weak_point: true,
                crit_bonus: false,
                ..Default::default()
            }];
        }
        if let Some(em) = p.embed.as_mut() {
            em.hit.status_chance = 0.0;
            em.hit.base_status_chance = 0.0;
        }
        let got = run_once(&p, &mut Rng::new(7)).effective_damage();
        let want = direct + 3.0 * tick;
        assert!(
            (got - want).abs() < 1e-6,
            "{id} (head={head}): expected {direct} + 3 * {tick} = {want}, got {got}"
        );
    }

    // Progenitor valence (+60% Toxin) scales both the 76 dart impact and each 59 embedded tick.
    let mut base = WeaponBase::from_data("coda_tysis", false, &[]);
    crate::data::weapons::apply_valence(&mut base, "coda_tysis", "toxin", 0.60);
    let panel = resolve(&base, &[], StackPolicy::Emergent);
    let mut p = FightParams::from_panel(&panel, &Arena::training(3.0), &ArcaneFx::none());
    p.foe = frail_target(TargetMode::InfiniteHealth, 0.0, 0.0);
    p.body_parts = mono_body(1.0);
    strip_crit(&mut p);
    p.magazine_size = 1.0;
    p.infinite_reserve = false;
    p.reserve_ammo = 0.0;
    p.status_chance = 0.0;
    p.base_status_chance = 0.0;
    if let Some(em) = p.embed.as_mut() {
        em.hit.status_chance = 0.0;
        em.hit.base_status_chance = 0.0;
    }
    let got = run_once(&p, &mut Rng::new(7)).effective_damage();
    let want = 253.0 * 1.60;
    assert!(
        (got - want).abs() < 1.5,
        "Coda Tysis +60% valence: expected ~{want}, got {got}"
    );
}

#[test]
fn zymos_headshots_suppress_contact_blast_burrow_explode_and_compound_spore_crits() {
    // 1. Body hit: 23 direct + 61 contact Toxin blast = 84.
    let mut body = build_weapon_fight("zymos", &[], &[], 3.0);
    strip_crit(&mut body);
    body.magazine_size = 1.0;
    body.infinite_reserve = false;
    body.reserve_ammo = 0.0;
    body.forced_procs.clear();
    body.status_chance = 0.0;
    body.base_status_chance = 0.0;
    if let Some(r) = body.radial.as_mut() {
        r.status_chance = 0.0;
        r.base_status_chance = 0.0;
    }
    if let Some(em) = body.embed.as_mut() {
        em.explosion.status_chance = 0.0;
        em.explosion.base_status_chance = 0.0;
        if let Some(sp) = em.spores.as_mut() {
            sp.blast.status_chance = 0.0;
            sp.blast.base_status_chance = 0.0;
        }
    }
    let got_body = run_once(&body, &mut Rng::new(7)).effective_damage();
    assert!((got_body - 84.0).abs() < 0.5, "Zymos body shot: expected 84, got {got_body}");

    // 2. Weak-point hit (1.0x head part so direct stays 23): suppresses 61 contact blast,
    //    detonates 953 Toxin at 1.1 s, and lands 5 x 333 = 1665 Toxin homing spores -> 2641.
    let mut head = body.clone();
    head.body_parts = vec![BodyPart {
        name: "head".to_string(),
        aim_weight: 1.0,
        multiplier: 1.0,
        is_head: true,
        is_weak_point: true,
        crit_bonus: false,
        ..Default::default()
    }];
    let got_head = run_once(&head, &mut Rng::new(7)).effective_damage();
    assert!(
        (got_head - 2641.0).abs() < 1.0,
        "Zymos uncritted headshot: expected 23 + 953 + 5*333 = 2641, got {got_head}"
    );

    // 3. Spore crit compounding: give spores 50% modded CC and 2.5x modded CD;
    //    compounds_crit doubles CC to 100% (tier 1) and CD to 5.0x -> 1 + 1 * (5.0 - 1) = 5.0x!
    let mut crit_head = head.clone();
    if let Some(em) = crit_head.embed.as_mut() {
        if let Some(sp) = em.spores.as_mut() {
            sp.blast.crit_chance = 0.50;
            sp.blast.base_crit_chance = 0.50;
            sp.blast.crit_damage = 2.5;
            sp.blast.base_crit_damage = 2.5;
            sp.blast.critical_inputs = None;
        }
    }
    let got_crit_head = run_once(&crit_head, &mut Rng::new(7)).effective_damage();
    let want_crit_head = 23.0 + 953.0 + 5.0 * 333.0 * 5.0;
    assert!(
        (got_crit_head - want_crit_head).abs() < 2.0,
        "Zymos compounded spore crits: expected {want_crit_head}, got {got_crit_head}"
    );
}

#[test]
fn arca_scisco_target_analysis_stacks_flat_crit_and_status_chance_on_hits() {
    let mut p = build_weapon_fight("arca_scisco", &[], &[], 4.0);
    assert_eq!(p.stacking_buffs.len(), 2, "Arca Scisco carries flat CC and flat SC stacking buffs");
    p.status_chance = 0.0;
    p.base_status_chance = 0.0;
    // Set base crit chance to 80% and crit multiplier to 2.0x: without Target Analysis 20% of shots
    // are non-crits; once 5 stacks (+20% flat CC) are up, every shot reaches >=100% CC!
    p.base_crit_chance = 0.80;
    p.unmodded_crit_chance = 0.80;
    p.crit_multiplier = 2.0;
    p.unmodded_crit_damage = 2.0;
    if let Some(inputs) = p.critical_inputs.as_mut() {
        inputs.set_supplied_chance(0.80, 0.80);
        inputs.set_supplied_damage(2.0, 2.0, None);
    }
    let mut no_passive = p.clone();
    no_passive.stacking_buffs.clear();

    let mut sum_with = 0.0;
    let mut sum_without = 0.0;
    for seed in 1..=40 {
        sum_with += run_once(&p, &mut Rng::new(seed)).effective_damage();
        sum_without += run_once(&no_passive, &mut Rng::new(seed)).effective_damage();
    }
    assert!(
        sum_with > sum_without * 1.07,
        "Target Analysis +20% flat CC must materially raise damage ({sum_without} -> {sum_with})"
    );
}

#[test]
fn angstrum_rockets_and_ballistica_burst_modes_are_wired() {
    for (id, per_rocket_charge) in [("angstrum", 0.5), ("prisma_angstrum", 0.2)] {
        let mut p = build_weapon_fight(id, &[], &[], 2.0);
        assert_eq!(p.ammo_cost, 3.0, "{id}: full charge spends full magazine");
        assert!((p.charge_seconds.unwrap() - 3.0 * per_rocket_charge).abs() < 1e-6);
        // Accelerating rocket flight: zero at contact, ~0.40s at 9 m (vs 0.06s at constant 150 m/s).
        assert_eq!(p.flight_seconds(0.0), 0.0);
        let t9 = p.flight_seconds(9.0);
        assert!((0.39..=0.43).contains(&t9), "{id}: 9m accelerating flight expected ~0.40s, got {t9}");
        // Single-round magazine still fires one rocket (200 direct + 250 radial = 450).
        strip_crit(&mut p);
        p.magazine_size = 1.0;
        p.infinite_reserve = false;
        p.reserve_ammo = 0.0;
        p.status_chance = 0.0;
        p.base_status_chance = 0.0;
        if let Some(r) = p.radial.as_mut() {
            r.status_chance = 0.0;
            r.base_status_chance = 0.0;
        }
        let got = run_once(&p, &mut Rng::new(7)).effective_damage();
        assert!((got - 450.0).abs() < 1.0, "{id}: 200 direct + 250 radial = 450, got {got}");

        // Full 3-round magazine fires a 3-rocket volley in one pull (3 * 450 = 1350).
        p.magazine_size = 3.0;
        let full = run_once(&p, &mut Rng::new(7));
        assert_eq!(full.shots, 1, "{id}: single volley empties 3-round mag");
        assert!((full.effective_damage() - 1350.0).abs() < 1.0, "{id}: 3 rockets = 1350, got {}", full.effective_damage());

        // Magazine mod scales volley count and full charge time linearly.
        let mag_p = build_weapon_fight(id, &["slip_magazine"], &[], 2.5);
        assert_eq!(mag_p.magazine_size, 4.0);
        assert_eq!(mag_p.ammo_cost, 4.0);
        assert!((mag_p.charge_seconds.unwrap() - 4.0 * per_rocket_charge).abs() < 1e-6);

        // Partial charge_release_pct selects 1 / 2 / 3 rockets at the measured thresholds.
        let base = WeaponBase::from_data(id, false, &[]);
        for (pct, want_rockets) in [(0.0, 1.0), (0.65, 1.0), (0.67, 2.0), (1.0, 3.0)] {
            let mut tenno = crate::data::tenno::default_tenno().clone();
            tenno.state.charge_release_ratio = Some(pct);
            let panel = crate::build::loadout::resolve_for(&base, &[], StackPolicy::Emergent, &tenno);
            assert_eq!(panel.ammo_cost, want_rockets, "{id} at ratio {pct}");
        }
    }

    for (base_id, burst_id, burst_total) in [
        ("ballistica", "ballistica_burst", 100.0),
        ("rakta_ballistica", "rakta_ballistica_burst", 300.0),
    ] {
        let modes = crate::data::weapons::play_modes(base_id);
        assert!(
            modes.iter().any(|m| m.id == "alternate_cycle" && m.weapon_id == burst_id),
            "{base_id} must expose alternate_cycle fed by {burst_id}"
        );
        let mut p = build_weapon_fight(burst_id, &[], &[], 0.30);
        strip_crit(&mut p);
        p.magazine_size = 4.0;
        p.infinite_reserve = false;
        p.reserve_ammo = 0.0;
        p.status_chance = 0.0;
        p.base_status_chance = 0.0;
        let got = run_once(&p, &mut Rng::new(7)).effective_damage();
        assert!(
            (got - burst_total).abs() < 1.0,
            "{burst_id}: 4-bolt burst expected {burst_total}, got {got}"
        );
    }
}
