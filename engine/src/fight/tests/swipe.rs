use super::*;
use crate::model::{StackPolicy, WeaponBase};
use crate::rules::space::Vec2;

fn params(mods: &[&str], neighbours: &[(f64, f64)]) -> FightParams {
    let base = WeaponBase::from_data("adarza_claws", false, &[]);
    let mut pool = crate::data::mods::pool_for_weapon("adarza_claws");
    crate::data::mods::with_ranks(&mut pool, mods.iter().copied());
    let cards: Vec<_> = mods.iter().map(|id| pool.iter().find(|m| m.id == *id).unwrap()).collect();
    let mut panel = crate::build::loadout::resolve(&base, &cards, StackPolicy::Emergent);
    panel.crit_chance = 0.0;
    if let Some(inputs) = panel.critical_inputs.as_mut() { inputs.set_supplied_chance(panel.crit_chance, panel.base_crit_chance); }
    panel.status_chance = 0.0;
    let mut arena = crate::arena::Arena::training(0.01);
    arena.target_at = Vec2::new(0.0, 10.0);
    arena.body_parts = vec![BodyPart { name: "torso".into(), aim_weight: 1.0,
        multiplier: 1.0, is_head: false, is_weak_point: false, crit_bonus: false }];
    arena.others = neighbours.iter().enumerate().map(|(i, &(x, y))| crate::formation::FoeSpec {
        id: format!("near{i}"), params: Foe::training_dummy(), body_parts: arena.body_parts.clone(),
        at: Vec2::new(x, y + 10.0),
    }).collect();
    FightParams::from_panel(&panel, &arena, &crate::data::arcanes::ArcaneFx::none())
}

#[test]
fn swipe_ranks_and_kavat_claw_eligibility_bind_the_pool() {
    let mut eligible_count = 0;
    for w in crate::data::weapons::all().iter().filter(|w| w.class == "beast_claws") {
        let pool = crate::data::mods::pool_for_weapon(&w.id);
        let has_swipe = pool.iter().any(|m| m.id == "swipe");
        if !has_swipe { continue; }
        eligible_count += 1;
        for rank in 0..=3 {
            let id = crate::data::mods::ranked_id("swipe", rank, 3);
            let card = if rank == 3 { pool.iter().find(|m| m.id == "swipe").unwrap().clone() }
                else { crate::data::mods::at_rank(&id).unwrap() };
            let base = WeaponBase::from_data(&w.id, false, &[]);
            let panel = crate::build::loadout::resolve(&base, &[&card], StackPolicy::Emergent);
            let area = panel.melee_radius.unwrap();
            assert_eq!(area.max_targets, rank as usize + 2);
            assert_eq!(area.radius_m, 1.0 + (rank + 1) as f64 * 0.5);
        }
    }
    assert_eq!(eligible_count, 8);
    assert_eq!(crate::data::companions::companion_mod("swipe").unwrap().compat, "kavat_claws");
    assert!(crate::data::companions::seatable_by("smeeta_kavat").all(|m| m.id != "swipe"));
}

#[test]
fn swipe_hits_each_neighbour_once_up_to_its_rank_limit() {
    let crowd = [(0.5, 0.0), (0.0, 0.5), (-0.5, 0.0), (0.0, -0.5), (0.6, 0.0), (0.7, 0.0)];
    for (mods, count) in [(vec![], 1), (vec!["swipe@0"], 2), (vec!["swipe@1"], 3),
                          (vec!["swipe@2"], 4), (vec!["swipe"], 5)] {
        let p = params(&mods, &crowd);
        let r = posed::run(&p, &mut Rng::new(4));
        let hit: Vec<_> = r.taken.by_body().0.into_iter().filter(|d| *d > 0.0).collect();
        assert_eq!(r.shots, 1);
        assert_eq!(hit.len(), count, "{mods:?}");
        for amount in &hit { assert!((amount - hit[0]).abs() < 1e-9, "{hit:?}"); }
    }
}

#[test]
fn swipe_range_intersects_the_body_at_the_posed_jaw_height() {
    let reference = posed::record(&params(&["swipe"], &[]), 4, 0.0, 0.01, 100, 0);
    let flight = &reference.spatial_flights().iter()
        .find(|trace| trace.flight.entity == Some("beast_melee_3d")).unwrap().flight;
    let [jaw_x, jaw_y, jaw_z] = flight.muzzle.0;
    for (card, radius) in [("swipe", 3.0), ("swipe@0", 1.5)] {
        // The fixture has torso and head spheres at different heights.
        let radius_sum = radius + crate::rules::space::BODY_RADIUS_M;
        let dy = (jaw_y - 1.0).abs().min((jaw_y - 1.5).abs());
        let edge = (radius_sum.powi(2) - dy.powi(2)).sqrt();
        let z = jaw_z - 10.0;
        let crowd = [(jaw_x + edge - 0.001, z), (jaw_x + edge + 0.001, z)];
        let result = posed::run(&params(&[card], &crowd), &mut Rng::new(4));
        let damage = result.taken.by_body().0;
        assert!(damage[1] > 0.0, "{card} inside the jaw sphere");
        assert_eq!(damage[2], 0.0, "{card} outside the jaw sphere");
    }
}

#[test]
fn swipe_does_not_inflate_a_lone_target_and_records_other_contacts() {
    let alone = posed::run(&params(&[], &[]), &mut Rng::new(4));
    let swipe = posed::run(&params(&["swipe"], &[]), &mut Rng::new(4));
    assert_eq!(alone.taken.by_body().0, swipe.taken.by_body().0);
    let p = params(&["swipe"], &[(0.5, 0.0)]);
    let record = posed::record(&p, 4, 0.0, 0.01, 100, 0);
    assert!(record.events().iter().any(|e| e.subject == Some(1)
        && matches!(&e.kind, crate::record::Kind::Damage(d) if d.origin == crate::record::Origin::MeleeRadius)));
}
