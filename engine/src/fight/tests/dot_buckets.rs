//! DamageProc::Tick controls from U45-FLOOR-ROUNDING-DOT-BATCH-01.
use super::*;
use crate::record::{Kind, Origin, Record};

fn packets(rec: &Record) -> Vec<(f32, f64)> {
    rec.events().iter().filter_map(|e| match &e.kind {
        Kind::Damage(d) if d.origin == Origin::Status => Some((d.raw as f32, d.effective)),
        _ => None,
    }).collect()
}

#[test]
fn single_hit_and_multishot_preserve_status_count_but_emit_six_packets() {
    for (ty, raw, loss) in [(DamageType::Toxin, 30.5_f32, 31.), (DamageType::Slash, 21.35, 21.)] {
        for (pellets, sc) in [(1., 3.), (3., 1.)] {
            let p = FightParams {
                damage: DamageVector::new().with(ty, 20.),
                dot_modified_base: Some(20.), multishot: pellets, status_chance: sc,
                base_status_chance: sc, forced_procs: vec![], duration_seconds: 6.5,
                fire_rate: 0.1, ..bare(ty)
            };
            let mut rec = Record::window(0., 7., 1000, 0);
            let r = run_once_traced(&p, &mut Rng::new(41), None, &mut rec);
            assert_eq!((r.procs, r.dot_ticks), (3, 6));
            assert_eq!(packets(&rec), vec![(raw, loss); 6]);
            assert_eq!(r.tally.dot(), loss * 6.);
        }
    }
}

struct Probe {
    p: FightParams,
    body: Body,
    rec: Record,
    result: RunResult,
}

impl Probe {
    fn new() -> Self {
        let p = bare(DamageType::Toxin);
        let body = Body {
            state: TargetState::spawn(&p.foe, p.target_at), debuffs: DebuffState::default(),
            fallen: false, irradiate: Default::default(),
        };
        Self { p, body, rec: Record::window(0., 12., 1000, 0), result: RunResult::default() }
    }

    fn apply(&mut self, ty: DamageType, at: f64, seed: f64, duration: f64, head: bool, depth: u32) {
        let p = &self.p;
        let part = if head { all_head().remove(0) } else { mono_body(1.).remove(0) };
        let scale = InstanceScale {
            extra_proc_seconds: duration - 6., native_source: None, native_part: None,
            mb_live: seed, crit_multiplier: 1., part_factor: 1., landing: ProcLanding::at(1., &part),
            attrition: 1., xh_bracket: 1., status_damage_live: 0.,
        };
        let mit = self.body.debuffs.mitigation(at, 1., 0., 1.);
        settle_procs(&[ty], Seat::WIELDER, at, 0, scale, &mut self.body.debuffs,
            &mut GalStacks::default(), &mut ArcRuntime::init(p), &mut self.body.state, p, p, &mit,
            &mut self.result, &mut self.rec, &mut Rng::new(41), &p.foe, depth);
    }

    fn tick(&mut self, until: f64) -> Vec<f32> {
        let p = &self.p;
        process_ticks(&mut windows_for(p), &mut self.body, &mut GalStacks::default(),
            &mut ArcRuntime::init(p), until, p, p, &mut self.result, &mut self.rec,
            &mut Rng::new(41), &p.foe, 0);
        packets(&self.rec).into_iter().map(|(raw, loss)| {
            assert_eq!(loss, f64::from((raw + 0.5).floor()));
            raw
        }).collect()
    }
}

#[test]
fn coincident_ticks_keep_distinct_update_buckets() {
    for (ty, coeff) in [(DamageType::Toxin, 0.5_f32), (DamageType::Slash, 0.35)] {
        for (updates, groups) in [
            ([0, 0, 0], &[240_f32][..]), ([0, 0, 1], &[90., 150.]),
            ([0, 1, 1], &[20., 220.]), ([0, 1, 2], &[20., 70., 150.]),
        ] {
            let mut q = Probe::new();
            for (frame, seed) in updates.into_iter().zip([20., 70., 150.]) {
                q.apply(ty, frame as f64 / 60., seed, 6., false, DEPTH_PROC);
            }
            assert_eq!(q.body.debuffs.live_dot_count(ty), 3);
            assert_eq!(q.body.debuffs.distinct_statuses(), 1);
            for d in &mut q.body.debuffs.dots { d.next_tick = 1.; }
            let expected: Vec<_> = groups.iter().map(|seed| (1. + seed) * coeff).collect();
            assert_eq!(q.tick(6.1), expected.repeat(6));
        }
    }
}

#[test]
fn source_and_duration_boundaries_and_heat_refresh() {
    use DamageType::*;
    let mut q = Probe::new();
    q.apply(Toxin, 0., 20., 6., false, DEPTH_PROC);
    q.apply(Toxin, 0., 70., 6., false, procs::DEPTH_DERIVED_PROC);
    assert_eq!(q.tick(6.1), [10.5, 35.5].repeat(6));
    for duration in [6., 9.] {
        let mut q = Probe::new();
        q.apply(Toxin, 0., 20., 6., true, DEPTH_PROC);
        q.apply(Toxin, 0., 70., duration, false, DEPTH_PROC);
        let mut expected = vec![45.5; 6];
        expected.resize(duration as usize, 35.5);
        assert_eq!(q.tick(9.1), expected);
    }
    let mut q = Probe::new();
    q.apply(Heat, 0., 20., 6., false, DEPTH_PROC);
    q.apply(Heat, 0.5, 70., 6., false, DEPTH_PROC);
    assert_eq!(q.body.debuffs.heat.as_ref().unwrap().stacks, 2);
    assert_eq!(q.tick(6.6), [45.5; 6]);
}

#[test]
fn bucket_wrap_reuses_phase_and_queue_keeps_the_longer_stack() {
    let mut q = Probe::new();
    for i in 0..11 {
        q.apply(DamageType::Toxin, i as f64 / 60., 20., 6., false, DEPTH_PROC);
    }
    assert_eq!(q.body.debuffs.dots[10].next_tick, 1.);
    let first = q.tick(1.2);
    assert_eq!(first[0], 20.5);
    assert_eq!(&first[1..], &[10.5; 9]);
    let mut q = Probe::new();
    for i in 0..40 {
        q.apply(DamageType::Slash, 0., 20., if i == 39 { 9. } else { 6. }, false, DEPTH_PROC);
    }
    let mut expected = vec![801. * 0.35_f32; 6];
    expected.resize(9, 21. * 0.35_f32);
    assert_eq!(q.tick(9.1), expected);
}

#[test]
fn toxic_lash_and_weapon_toxin_have_separate_sources() {
    use crate::data::abilities::{resolve, AbilityPick, Caster};
    let p = FightParams {
        damage: DamageVector::new().with(DamageType::Toxin, 20.),
        dot_modified_base: Some(20.), duration_seconds: 6.5, fire_rate: 0.1,
        abilities: resolve(&[AbilityPick { id: "toxic_lash", ..Default::default() }],
            &Caster::default(), "", "primary"),
        ..bare(DamageType::Toxin)
    };
    let rec = record(&p, 3, 0., 7., 1000, 0);
    let mut rows = packets(&rec);
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!(rows, [vec![(3.5, 4.); 6], vec![(10.5, 11.); 6]].concat());
}
