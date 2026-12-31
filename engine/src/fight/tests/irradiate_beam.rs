// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;
use crate::data::abilities::{resolve, AbilityPick, Caster};
use crate::formation::FoeSpec;
use crate::record::{Kind, Origin, Record};
use crate::rules::space::Vec2;
use crate::target::{StartingConditions, StartingStatus};
use DamageType::{Heat, Toxin, Void};

fn victim(rad: bool) -> Foe {
    let mut f = frail_target(TargetMode::InfiniteHealth, 0., 0.);
    f.base_health = 1e8;
    if rad {
        let mut c = StartingConditions::default();
        c.statuses.insert(
            "radiation".into(),
            StartingStatus {
                stacks: 10,
                seconds: 15.,
                damage_per_tick: 0.,
                slow_pct: 0.,
            },
        );
        f.starting_conditions = Some(Box::new(c));
    }
    f
}

fn beam() -> FightParams {
    let mut p = FightParams {
        damage: DamageVector::new().with(Heat, 60.).with(Toxin, 40.),
        dot_modified_base: Some(100.),
        continuous: true,
        fire_rate: 10.,
        duration_seconds: 0.95,
        magazine_size: 200.,
        beam_ramp_floor: 0.2,
        multishot: 1.,
        base_multishot: 1.,
        player_at: Vec2::new(0., 0.),
        target_at: Vec2::new(0., 5.),
        foe: victim(true),
        ..flat_base()
    };
    p.arcane.echo_share = 1.8;
    p.arcane.echo_radius_m = 7.;
    p.arcane.echo_needs_radiation_stacks = 10;
    for x in [-3., 3.] {
        p.others.push(FoeSpec {
            id: format!("{x}"),
            params: victim(false),
            body_parts: mono_body(1.),
            at: Vec2::new(x, 5.),
        });
    }
    p
}
fn events(p: &FightParams, seed: u64) -> Record {
    let mut rec = Record::window(0., p.duration_seconds, 50000, 0);
    let r = run_once_traced(p, &mut Rng::new(seed), None, &mut rec);
    let plain = run_once(p, &mut Rng::new(seed));
    assert_eq!(r.tally.effective(), plain.tally.effective());
    rec
}
fn hits(r: &Record, b: u16, origin: Origin) -> Vec<&crate::record::Damage> {
    r.events()
        .iter()
        .filter_map(|e| match &e.kind {
            Kind::Damage(d) if e.subject == Some(b) && d.origin == origin => Some(d.as_ref()),
            _ => None,
        })
        .collect()
}
#[test]
fn beam_white_echo_has_one_full_seed_and_retains_status_opportunities() {
    for ms in [1., 2.] {
        let mut p = beam();
        p.multishot = ms;
        p.status_chance = 1.;
        let r = events(&p, 7);
        let echoes = hits(&r, 1, Origin::Echo);
        let direct = hits(&r, 0, Origin::Own);
        assert!(direct.first().unwrap().raw < direct.last().unwrap().raw);
        assert_eq!(echoes.len(), direct.len());
        for d in echoes {
            assert!((d.raw - 180.).abs() < 0.001, "ms {ms}, raw {}", d.raw);
            assert_eq!(d.procs.len(), ms as usize);
        }
    }
}
#[test]
fn echo_crit_is_independent_per_recipient_and_status_is_shared() {
    let mut p = beam();
    p.status_chance = 1.;
    p.base_crit_chance = 0.5;
    p.crit_multiplier = 2.;
    let mut different = false;
    let mut white_to_crit = false;
    let mut crit_to_white = false;
    for seed in 1..=12 {
        let r = events(&p, seed);
        for ((a, b), c) in hits(&r, 0, Origin::Own)
            .iter()
            .zip(hits(&r, 1, Origin::Echo))
            .zip(hits(&r, 2, Origin::Echo))
        {
            assert_eq!(b.procs, c.procs);
            assert_eq!(b.procs.len(), 1);
            different |= b.crit_tier != c.crit_tier;
            white_to_crit |= a.crit_tier == 0 && b.crit_tier == 1;
            crit_to_white |= a.crit_tier == 1 && b.crit_tier == 0;
            assert!((b.raw - 180. * (1. + b.crit_tier as f64)).abs() < 0.001);
        }
    }
    assert!(different && white_to_crit && crit_to_white);
}
#[test]
fn xata_is_the_only_echo_extra_and_never_reemits() {
    let mut p = beam();
    p.duration_seconds = 0.05;
    let pick = |id| AbilityPick {
        id,
        strength: Some(1.),
        duration_seconds: None,
        element: None,
    };
    p.abilities = resolve(
        &[pick("xatas_whisper"), pick("toxic_lash")],
        &Caster::default(),
        "pistol",
        "secondary",
    );
    let r = events(&p, 7);
    let echoes = hits(&r, 1, Origin::Echo);
    let extras = hits(&r, 1, Origin::ExtraHit);
    assert_eq!(echoes.len(), 1);
    assert_eq!(extras.len(), 1);
    assert_eq!(extras[0].dtype, Void);
    assert!((echoes[0].raw - 360.).abs() < 0.001);
    assert!((extras[0].raw - 360. * 0.26).abs() < 0.001);
    assert!(hits(&r, 0, Origin::Echo).is_empty());
}
#[test]
fn primary_suppresses_branch_activation_while_branch_activates_when_primary_unirradiated() {
    for primary in [false, true] {
        let mut p = beam();
        p.foe = victim(primary);
        p.status_chance = 1.;
        p.others[1].params = victim(true);
        p.others[1].at = Vec2::new(6., 5.);
        p.others.push(FoeSpec {
            id: "far".into(),
            params: victim(false),
            body_parts: mono_body(1.),
            at: Vec2::new(9., 5.),
        });
        chain(&mut p);
        let r = events(&p, 7);
        let far = hits(&r, 3, Origin::Echo);
        if primary {
            // mMaxConditionalStacks = 1: primary (10 Rad) occupies the slot and suppresses chain hop C.
            assert!(far.is_empty(), "chain hop C must be suppressed when primary B is at 10 Rad");
        } else {
            // Primary B < 10 Rad: chain hop C activates at C with unchained 1.0x radial base and copied procs.
            assert!(!far.is_empty());
            assert!(far.iter().all(|d| !d.procs.is_empty()));
            assert!(far.iter().all(|d| (d.raw - 180.).abs() < 0.001));
        }
        assert!(hits(&r, 2, Origin::Chain)
            .iter()
            .any(|d| !d.procs.is_empty()));
        assert_eq!(!hits(&r, 1, Origin::Echo).is_empty(), primary);
    }
}

#[test]
fn full_reception_has_no_falloff_and_respects_each_immunity() {
    for (radius, share) in [(4.5, 0.8), (7., 1.8)] {
        let mut p = beam();
        p.duration_seconds = 0.05;
        p.arcane.echo_radius_m = radius;
        p.arcane.echo_share = share;
        p.forced_procs = vec![Heat, Toxin];
        p.others[1].params.status_immunities.push(Heat);
        let edge = radius + crate::rules::space::BODY_RADIUS_M;
        p.others[1].at.x = edge;
        p.others[1].at.y = crate::rules::space::detonation_point(p.target_at, p.player_at).y;
        let mut outside = p.others[1].clone();
        outside.at.x += 0.001;
        p.others.push(outside);
        let r = events(&p, 17);
        let near = hits(&r, 1, Origin::Echo)[0];
        let rim = hits(&r, 2, Origin::Echo)[0];
        assert!((near.raw - 100. * share).abs() < 0.001);
        assert_eq!(near.raw, rim.raw);
        assert_eq!(near.procs, [Heat, Toxin]);
        assert_eq!(rim.procs, [Toxin]);
        assert!(hits(&r, 3, Origin::Echo).is_empty());
    }
}

#[test]
fn whisper_bonus_and_void_copy_end_together() {
    let mut p = beam();
    p.abilities = resolve(
        &[AbilityPick {
            id: "xatas_whisper",
            strength: Some(3.34),
            duration_seconds: Some(0.45),
            element: None,
        }],
        &Caster::default(),
        "pistol",
        "secondary",
    );
    for ms in [1., 2.] {
        p.multishot = ms;
        let r = events(&p, 17);
        let mut live = 0;
        let mut expired = 0;
        for e in r.events().iter().filter(|e| e.subject == Some(1)) {
            let Kind::Damage(d) = &e.kind else { continue };
            if d.origin == Origin::Echo {
                let expected = if e.t < 0.45 {
                    live += 1;
                    360.
                } else {
                    expired += 1;
                    180.
                };
                assert!((d.raw - expected).abs() < 0.001);
            }
            if d.origin == Origin::ExtraHit {
                assert!(e.t < 0.45);
                assert!((d.raw - 360. * 0.26 * 3.34).abs() < 0.001);
            }
        }
        assert!(live > 0 && expired > 0);
        assert_eq!(hits(&r, 1, Origin::ExtraHit).len(), live);
    }
}

#[test]
fn crowded_link_waits_one_frame_and_collects_repeated_contacts() {
    let mut p = beam();
    p.continuous = false;
    p.multishot = 3.;
    p.base_multishot = 3.;
    p.duration_seconds = 0.075;
    p.foe = victim(true);
    p.body_parts = BodyPart::humanoid();
    p.scene_3d = Some(std::sync::Arc::new(
        super::larkspur_and_tau4504::line_scene(&[(0.,5.),(-3.,5.),(3.,5.)], None)
            .with_shooting_policy(Some(0.), 0.)
    ));
    let r = events(&p, 7);
    let echoes = hits(&r, 1, Origin::Echo);
    assert_eq!(echoes.len(), 1);
    assert!((echoes[0].raw - 540.).abs() < 0.01);
    let time = r.events().iter().find(|e| matches!(&e.kind, Kind::Damage(d) if d.origin == Origin::Echo)).unwrap().t;
    assert!((time - p.scene_3d.as_ref().unwrap().input().frame_seconds).abs() < 1e-8);
}

fn chain(p: &mut FightParams) {
    p.beam = Some(crate::model::BeamGeometry {
        ramp: None,
        range_m: 20.,
        damage_radius_m: 0.,
        radius_takes_multishot: false,
        chain_hops: 2,
        chain_range_m: 7.,
        chain_damage_per_hop: 0.6,
        chain_compounds: false,
        chain_branching: crate::rules::chain::Branching::EachContact,
        chain_takes_multishot: true,
        chain_nodes_have_radius: false,
        beams_count: 1,
        beams_acquire_deg: 0.,
        beams_range_m: 20.,
    });
}

#[test]
fn linked_hits_share_the_condition_when_the_direct_victim_is_ineligible() {
    let mut p = beam();
    chain(&mut p);
    p.duration_seconds = 0.08;
    p.status_chance = 1.;
    p.arcane = arc("secondary_encumber");
    p.arcane.encumber_chance = 1.;
    p.foe.valid_double_procs = 0;
    p.body_parts = BodyPart::humanoid();
    for foe in &mut p.others {
        foe.params.valid_double_procs = crate::model::ProcCounters::ORDINARY_MASK;
        foe.body_parts = BodyPart::humanoid();
    }
    p.scene_3d = Some(std::sync::Arc::new(
        super::larkspur_and_tau4504::line_scene(&[(0.,5.),(-3.,5.),(3.,5.)], None)
            .with_shooting_policy(Some(0.), 0.)
    ));
    let r = events(&p, 7);
    assert_eq!(hits(&r, 0, Origin::Own)[0].procs.len(), 1);
    let mut lengths = [1,2].map(|i| hits(&r, i, Origin::Chain)[0].procs.len());
    lengths.sort();
    assert_eq!(lengths, [1,2]);
}
