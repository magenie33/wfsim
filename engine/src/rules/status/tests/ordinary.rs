use super::*;
use crate::rules::upgrades::{OperationType, UpgradeEntry, UpgradeType};
use std::cell::Cell;

#[test]
fn evaluator_weights_and_bitmask_selection_match_damage_components() {
    let mut components = [0.0_f32; 23];
    components[0] = 25.0;
    components[2] = 75.0;
    let slash_only = [ProcEvaluator { DamageTypes: 1 << 2, WeightMultiplier: 1.0, CanActivateFromOwnProc: false }];
    let weighted = [ProcEvaluator { DamageTypes: (1 << 0) | (1 << 2), WeightMultiplier: 2.0, CanActivateFromOwnProc: false }];
    assert_eq!(handler_weight(&slash_only, &components), 75.0);
    assert_eq!(handler_weight(&weighted, &components), 200.0);
    assert!(slash_only[0].selects(2));
    assert!(!slash_only[0].selects(0));
}

#[test]
fn ordinary_sampler_evaluates_weights_lazily_and_honors_skip_and_vulnerability() {
    let mut components = [0.0_f32; 23];
    components[2] = 100.0;
    let mut graph: [Vec<ProcEvaluator>; 33] = std::array::from_fn(|_| Vec::new());
    graph[2].push(ProcEvaluator { DamageTypes: 1 << 2, WeightMultiplier: 1.0, CanActivateFromOwnProc: false });
    let handlers: [&[ProcEvaluator]; 33] = std::array::from_fn(|i| graph[i].as_slice());

    let evaluations = Cell::new(0);
    let mut rng = NativeRng::new(11);
    sample(0.0, 0, || {
        evaluations.set(evaluations.get() + 1);
        [0.0; 33]
    }, || rng.unit(), |_| panic!("zero chance cannot proc"));
    assert_eq!(evaluations.get(), 0, "zero chance skips weight computation");

    let mut skipped = ProcCounters::default();
    generate(1.0, 1, &components, &handlers, &mut skipped, &mut rng);
    assert_eq!(skipped.mask(), 0, "skip flag suppresses procs");

    let mut guaranteed = ProcCounters::default();
    generate(2.0, 0, &components, &handlers, &mut guaranteed, &mut rng);
    assert_eq!(guaranteed.count(ProcType::new(2).unwrap()), 2);

    let vuln = crate::rules::upgrades::target_proc_chance(0.5, [UpgradeEntry {
        UpgradeType: UpgradeType::AVATAR_PROC_CHANCE_VULNERABILITY,
        OperationType: OperationType::ADD,
        Value: 0.25,
    }]);
    assert!((vuln - 0.75).abs() < 1e-6);
}

#[test]
fn prefixes_round_each_addition_before_the_next_weight() {
    let mut weights = [0.0; 32];
    weights[0] = 1.0;
    weights[2] = f32::EPSILON / 2.0;
    weights[31] = f32::EPSILON / 2.0;
    let mut cdf = super::Cdf::<3>::empty();
    cdf.build(&weights);
    assert_eq!(cdf.len, 3);
    assert_eq!(cdf.total.to_bits(), 1.0_f32.to_bits());
    assert_eq!(cdf.entries[..cdf.len], [(0, 1.0), (2, 1.0), (31, 1.0)]);
}

#[test]
fn procs_for_hit_matches_direct_ordinary_generation_on_default_types() {
    use crate::rules::damage::{DamageType, DamageVector};
    let damage = DamageVector::new().with(DamageType::Slash, 60.0).with(DamageType::Heat, 40.0);
    let mut rng_a = NativeRng::new(99);
    let mut rng_b = NativeRng::new(99);
    let raw = super::super::procs_for_hit(&[], 2.5, &damage, super::super::SceneProcHandlers::all(), &mut rng_a);
    let counts = ProcCounters::from_types(raw);
    assert!(counts.types().count() >= 2 && counts.types().count() <= 3);
    let raw_repeat = super::super::procs_for_hit(&[], 2.5, &damage, super::super::SceneProcHandlers::all(), &mut rng_b);
    assert_eq!(ProcCounters::from_types(raw_repeat), counts);
    assert_eq!(rng_a.state(), rng_b.state());
}

#[test]
fn origin_veto_runs_after_draws_and_clears_all_matching_counts() {
    let electric = ProcType::new(5).unwrap();
    let gas = ProcType::new(9).unwrap();
    let evaluator = |id: ProcType| ProcEvaluator {
        DamageTypes: 1 << id.id(), WeightMultiplier: 1.0, CanActivateFromOwnProc: false,
    };
    let mut graph: [Vec<ProcEvaluator>; 33] = std::array::from_fn(|_| Vec::new());
    graph[5].push(evaluator(electric));
    graph[9].push(evaluator(gas));
    for (origin, bypass, chance, forced, retained, draws) in [
        (5, false, 2.0, 0, (0, 1), 4),
        (9, false, 2.0, 0, (1, 0), 4),
        (33, false, 2.0, 0, (1, 1), 4),
        (5, false, 0.0, 2, (0, 0), 0),
        (10, false, 0.0, 2, (2, 0), 0),
        (5, true, 2.0, 2, (2, 0), 0),
        (5, false, 0.1, 0, (0, 0), 1),
    ] {
        let mut rng = NativeRng::new(1);
        let mut control = NativeRng::new(1);
        for _ in 0..draws { control.unit(); }
        let handlers = std::array::from_fn(|i| graph[i].as_slice());
        let mut components = [0.0; 23];
        components[5] = 50.0;
        components[9] = 50.0;
        let mut counts = ProcCounters::default();
        counts.add(electric, forced);
        generate_with_origin(chance, bypass, &components, &handlers, &mut counts, ProcType::new(origin), &mut rng);
        assert_eq!((counts.count(electric), counts.count(gas)), retained);
        assert_eq!(rng.state(), control.state());
    }
    graph[5].push(ProcEvaluator { CanActivateFromOwnProc: true, ..evaluator(electric) });
    for empty in [false, true] {
        if empty { graph[5].clear(); }
        let mut counts = ProcCounters::default();
        counts.set_forced(electric);
        generate_with_origin(0.0, false, &[0.0; 23], &std::array::from_fn(|i| graph[i].as_slice()),
            &mut counts, Some(electric), &mut NativeRng::new(1));
        assert_eq!(counts.count(electric), 1);
    }
}
