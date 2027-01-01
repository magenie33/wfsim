// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;
use crate::build::loadout::{resolve_for, ResolvedPanel};
use crate::model::{BuffGrant, StackPolicy, WeaponBase};

fn panel(id: &str, evos: &[&str], arena: &crate::arena::Arena) -> ResolvedPanel {
    resolve_for(
        &WeaponBase::from_data(id, true, evos),
        &[],
        StackPolicy::Emergent,
        &arena.tenno,
    )
}

fn cycle(id: &str, perk: &str) -> FightParams {
    let arena = crate::arena::Arena::training(20.);
    let first = format!("{id}_evo1_incarnon_form");
    let evos = [first.as_str(), perk];
    FightParams::incarnon_cycle_from_panels(
        &panel(&format!("{id}_incarnon"), &evos, &arena),
        &panel(id, &evos, &arena),
        false,
        LockMode::Initial(0),
        &arena,
        &ArcaneFx::none(),
    )
}

#[test]
fn forced_stances_are_local_to_each_panel() {
    let mut arena = crate::arena::Arena::training(20.);
    arena.tenno.state.aiming = false;
    let params = |id| FightParams::from_panel(&panel(id, &[], &arena), &arena, &ArcaneFx::none());
    for id in ["tenet_diplos_lock_on", "quatz_burst"] {
        let p = params("quatz").with_toggle(params(id), 0., 0.);
        assert!(!p.tenno.state.aiming);
        assert!(p.toggle.unwrap().other.tenno.state.aiming);
    }
    arena.tenno.state.aiming = true;
    let p = FightParams::from_panel(
        &panel("pandero_alt", &[], &arena),
        &arena,
        &ArcaneFx::none(),
    );
    assert!(!p.tenno.state.aiming);
    let evos = ["vasto_evo1_incarnon_form"];
    let p = FightParams::incarnon_cycle_from_panels(
        &panel("vasto_incarnon", &evos, &arena),
        &panel("vasto", &evos, &arena),
        false,
        LockMode::Initial(0),
        &arena,
        &ArcaneFx::none(),
    );
    assert!(!p.tenno.state.aiming);
    assert!(p.cycle.unwrap().base_form.tenno.state.aiming);
}

#[test]
fn only_the_owning_form_can_earn_refresh_clear_or_spend_stacks() {
    for (id, perk, grant, value) in [
        (
            "onos",
            "onos_sequential_skullbuster",
            BuffGrant::HeadshotDamage,
            0.3,
        ),
        (
            "laetum",
            "laetum_reapers_plenty",
            BuffGrant::AmmoEfficiency,
            0.4,
        ),
    ] {
        let p = cycle(id, perk);
        let base = &p.cycle.as_ref().unwrap().base_form;
        let i = base
            .stacking_buffs
            .iter()
            .position(|b| b.grant == grant)
            .unwrap();
        assert_eq!(p.stacking_buffs[i].per_stack, 0.);
        let mut stacks: Vec<_> = base
            .stacking_buffs
            .iter()
            .map(|_| LiveStacks::default())
            .collect();
        let mut arc = ArcRuntime::init(&p);
        let mut draws = crate::rules::rng::Draws::new(7);
        let mut hit = |form: &FightParams, t, head, stacks: &mut [LiveStacks]| {
            weakpoint_contact(
                form,
                &mut arc,
                &mut windows_for(form),
                stacks,
                &mut LiveStacks::default(),
                &[],
                &mut crate::record::Record::off(),
                t,
                &mut draws,
                head,
                head,
                false,
            );
        };
        hit(&p, 0., true, &mut stacks);
        assert_eq!(stacks[i].stacks, 0);
        hit(base, 1., true, &mut stacks);
        assert_eq!(buff_total(base, grant, &mut stacks, 1.), value);
        hit(&p, 2., false, &mut stacks);
        assert_eq!(stacks[i].stacks, 1);
        hit(&p, 5., true, &mut stacks);
        assert_eq!(buff_total(&p, grant, &mut stacks, 5.), 0.);
        assert_eq!(buff_total(base, grant, &mut stacks, 6.), value);
        if grant == BuffGrant::AmmoEfficiency {
            assert_eq!(buff_total(base, grant, &mut stacks, 7.1), 0.);
        } else {
            hit(base, 8., false, &mut stacks);
            assert_eq!(stacks[i].stacks, 0);
        }
    }
}

#[test]
fn last_round_kills_refill_before_reload_selection() {
    for id in ["lato", "lato_prime", "lato_vandal"] {
        let mut p = cycle(id, &format!("{id}_exact_penance"));
        assert_eq!(p.instant_reload_on_kill, None);
        let base = &mut p.cycle.as_mut().unwrap().base_form;
        assert_eq!(base.instant_reload_on_kill, Some(0.5));
        **base = FightParams {
            instant_reload_on_kill: Some(1.),
            magazine_size: 1.,
            reload_seconds: 3.,
            fire_rate: 2.,
            ammo_cost: 1.,
            damage: DamageVector::new().with(DamageType::Impact, 500.),
            ..flat_base()
        };
        p.foe = frail_target(TargetMode::InstantRespawn, 0., 0.);
        p.body_parts = mono_body(1.);
        p.duration_seconds = 2.;
        let r = run_once(&p, &mut Rng::new(7));
        assert!(r.kills >= 3, "{id} {}", r.kills);
        assert_eq!(r.reloads, 0);
        p.cycle.as_mut().unwrap().base_form.instant_reload_on_kill = None;
        assert_eq!(run_once(&p, &mut Rng::new(7)).kills, 1);
    }
}

#[test]
fn base_capacity_survives_transform_and_never_expands_the_gauge() {
    let mut p = cycle("atomos", "atomos_resonant_restore");
    assert_eq!(p.magazine_growth_on_empty_reload, None);
    let cy = p.cycle.as_mut().unwrap();
    let growth = cy.base_form.magazine_growth_on_empty_reload;
    assert_eq!(growth, Some((5., 7)));
    cy.arms = Arms::Gauge {
        charge_on: crate::model::ChargeOn::WeakpointHits,
        charges_to_fill: 3,
    };
    *cy.base_form = FightParams {
        magazine_growth_on_empty_reload: growth,
        magazine_size: 2.,
        fire_rate: 5.,
        ammo_cost: 1.,
        body_parts: all_head(),
        reload_seconds: 0.5,
        ..flat_base()
    };
    let p = FightParams {
        cycle: p.cycle,
        body_parts: all_head(),
        magazine_size: 4.,
        fire_rate: 5.,
        ammo_cost: 1.,
        duration_seconds: 12.,
        ..flat_base()
    };
    let rec = record(&p, 7, 0., 12., 5000, 0);
    let mut entered = false;
    let mut exited = false;
    for e in rec.events() {
        if e.weapon.transmuted {
            assert_eq!(e.weapon.magazine_max, 4);
            assert_eq!(e.weapon.idle_magazine.unwrap().1, 7);
            entered = true;
        } else if entered {
            assert_eq!(e.weapon.magazine_max, 7);
            exited = true;
        }
    }
    assert!(entered && exited);
}

#[test]
fn delayed_kills_use_the_applying_form_even_after_a_switch() {
    for dtype in [
        DamageType::Slash,
        DamageType::Toxin,
        DamageType::Heat,
        DamageType::Blast,
    ] {
        let (mut p, mut body, mut gal, mut arc, mut r, mut rec) =
            super::m100_latest_proc_part::applications(dtype, &[(false, false)], true, false);
        let mut original = cycle("lato", "lato_exact_penance");
        original.cycle.as_mut().unwrap().base_form.form = p.form;
        p.form = crate::model::FormKind::Incarnon;
        p.cycle = original.cycle;
        process_ticks(
            &mut windows_for(&p),
            &mut body,
            &mut gal,
            &mut arc,
            BLAST_FUSE + 0.01,
            &p,
            &p,
            &mut r,
            &mut rec,
            &mut Rng::new(1),
            &p.foe,
            0,
        );
        assert_eq!(r.kills, 1, "{dtype:?}");
        assert_eq!(arc.reload_rolls, [0.5], "{dtype:?}");
    }
}

#[test]
fn toggled_forms_keep_both_unique_slots() {
    let a = cycle("onos", "onos_sequential_skullbuster")
        .cycle
        .unwrap()
        .base_form;
    let b = cycle("laetum", "laetum_reapers_plenty")
        .cycle
        .unwrap()
        .base_form;
    let p = a.with_toggle(*b, 0., 0.);
    let other = &p.toggle.as_ref().unwrap().other;
    assert_eq!(p.stacking_buffs.len(), other.stacking_buffs.len());
    assert!(p.stacking_buffs.len() >= 2);
    for (a, b) in p.stacking_buffs.iter().zip(&other.stacking_buffs) {
        assert_eq!(a.id, b.id);
        assert_ne!(a.per_stack == 0., b.per_stack == 0.);
    }
}
