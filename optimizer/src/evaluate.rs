// SPDX-License-Identifier: AGPL-3.0-or-later
//! One build under one arcane, scored by the engine's Monte Carlo — and a
//! batch of them across the worker threads.

use std::sync::atomic::Ordering;

use wfsim_engine::arena::Arena;
use wfsim_engine::fight::{monte_carlo, shard_onto, FightParams, RankingStats, Shard, Summary};
use wfsim_engine::model::StackPolicy;

use crate::{Candidate, FunnelState, RoundBoardFn};
#[cfg(not(target_arch = "wasm32"))]
use crate::threads::{deprioritize_current_thread, worker_threads};
#[cfg(target_arch = "wasm32")]
use crate::{tick, BOARD_TOP};

/// HOW A CANDIDATE BECOMES A FIGHT: a candidate and an arcane INDEX in, the
/// fight's params out — `None` when the simulator refuses the build.
pub type ParamsFn = dyn Fn(&Candidate, usize) -> Option<FightParams> + Send + Sync;

/// What a search scores in. THE OPTIMIZER BUILDS NO FIGHT: `params` is the
/// simulator's own construction, handed in by the caller (`webapi::simulate::
/// ready`, on the candidate's `replay`), so a build is scored exactly as it is
/// replayed. A fixture with no simulator states its own (`from_panels`).
#[derive(Clone)]
pub struct Scenario {
    pub metric: &'static wfsim_engine::rules::metrics::MetricDef,
    pub params: std::sync::Arc<ParamsFn>,
    /// The fight's arena, for what is read off it beside the score: the Tenno a
    /// candidate's panel is resolved for, and how long the fight lasts.
    pub arena: Arena,
    /// How conditional buffs are valued when a candidate's panel is resolved
    /// for the enumeration — the fight's, never a constant.
    pub policy: StackPolicy,
}

impl Scenario {
    /// Raw simulator field, its tie breaker and its spread in the same units.
    pub fn objective(&self, stats: RankingStats) -> ((f64, f64), f64) {
        let duration = self.arena.duration_seconds.max(1e-9);
        use wfsim_engine::rules::metrics::RunStat;
        let progress = stats.mean_kill_progress.max(0.0);
        let dps = stats.mean_effective_damage / duration;
        let (raw, successes, mut spread) = match self.metric.run {
            RunStat::KillProgress => (progress, stats.runs, stats.std_kill_progress),
            RunStat::EffectiveDamage => (dps, stats.runs, stats.std_effective_damage / duration),
            RunStat::FirstShotDamage => (stats.first_shot_mean, stats.runs, stats.first_shot_std),
            RunStat::FirstKillTime => (if self.metric.id == "ttk_p90" { stats.ttk_p90 } else { stats.ttk_mean }, stats.ttk_runs, stats.ttk_std),
            RunStat::ClearTime => (stats.clear_time_mean, stats.clear_time_runs, stats.clear_time_std),
        };
        let rate = f64::from(successes) / f64::from(stats.runs.max(1));
        if self.metric.id == "ttk_p90" {
            spread = stats.ttk_p90_se * f64::from(stats.runs).sqrt();
        }
        if self.metric.lower_is_better && rate < 1.0 {
            spread = if successes == 0 {
                duration * stats.std_kill_progress / (1.0 + progress).powi(2)
            } else {
                duration * (rate * (1.0 - rate)).sqrt()
            };
        }
        let order = self.metric.rank_pair(progress, dps, raw, rate, duration);
        (order, spread)
    }

    pub fn measured(&self, s: &Summary) -> ((f64, f64), f64) {
        self.objective(RankingStats {
            ttk_std: s.ttk_std,
            first_shot_mean: s.first_shot_mean,
            first_shot_std: s.first_shot_std,
            clear_time_mean: s.clear_time_mean,
            clear_time_runs: s.clear_time_runs,
            clear_time_std: s.clear_time_std,
            ttk_mean: s.ttk_mean,
            ttk_median: s.ttk_median,
            ttk_p90_se: s.ttk_p90_se,
            ttk_p90: s.ttk_p90,
            ttk_runs: s.ttk_runs,
            runs: s.runs,

            mean_kill_progress: s.mean_kill_progress, mean_effective_damage: s.mean_effective_damage,
            std_kill_progress: s.std_kill_progress, std_effective_damage: s.std_effective_damage, work: s.work,
        })
    }

    /// A FIXTURE'S FIGHT: the candidate's own panel under `arena`, with no
    /// roster and no fight terms — for a test or the CLI, which have no
    /// simulator to call. Never the product's.
    pub fn from_panels(arena: Arena, policy: StackPolicy, arcanes: Vec<wfsim_engine::data::arcanes::ArcaneFx>) -> Self {
        let fight = arena.clone();
        let params = move |c: &Candidate, ai: usize| -> Option<FightParams> {
            let mut p = FightParams::from_panel(&c.panel, &fight, arcanes.get(ai)?);
            p.infinite_reserve = c.panel.reserve_is_infinite(true);
            Some(p)
        };
        Self { metric: wfsim_engine::rules::metrics::get(wfsim_engine::rules::metrics::DEFAULT).unwrap(), params: std::sync::Arc::new(params), arena, policy }
    }
}

/// Score one candidate under one arcane: the simulator's fight, the engine's
/// Monte Carlo. A refused build scores nothing.
pub fn evaluate(c: &Candidate, ai: usize, s: &Scenario, runs: u32, seed: u64) -> Summary {
    match (s.params)(c, ai) {
        Some(p) => monte_carlo(&p, runs, seed),
        None => Summary::refused(s.arena.duration_seconds),
    }
}

/// [`evaluate`] to `runs`, keeping the runs `prior` already fought — the first
/// `prior.runs` of the same stream — and handing back the shard, so a longer
/// measurement can keep these in turn. The ranking statistics are
/// [`evaluate`]'s to the bit, without its report's median replay. A refused
/// build has no shard.
pub fn evaluate_onto(
    c: &Candidate,
    ai: usize,
    s: &Scenario,
    runs: u32,
    seed: u64,
    prior: Option<&Shard>,
) -> (RankingStats, Option<Shard>) {
    let Some(p) = (s.params)(c, ai) else { return (RankingStats::default(), None) };
    let acc = prior.filter(|x| x.runs <= runs).cloned().unwrap_or_default();
    let from = acc.runs;
    let sh = shard_onto(&p, acc, from, runs - from, seed, false, &mut |_| {});
    (sh.ranking(), Some(sh))
}

/// One evaluation job: a candidate paired with an arcane INDEX into the
/// search's resolved arcane list (the arcane is a search dimension like
/// the mod choice; data-driven `ArcaneFx` is not `Copy`, so jobs carry
/// the index).
pub type Job = (usize, usize);

/// Deterministic per-job seed, mixed per round. One definition for both
/// evaluation strategies: the seed depends only on (candidate, arcane), never
/// on thread count or chunking, so serial wasm evaluation reproduces native
/// results bit-for-bit.
pub(crate) fn job_seed(seed: u64, ci: usize, ai: usize) -> u64 {
    seed ^ (ci as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ ((ai as u64) << 56)
}

/// Checkpoints retain the build identity and rebuild a compact candidate table.
fn candidate_seed(seed: u64, candidate: &Candidate, arcane: usize) -> u64 {
    let mut key = (u64::from(candidate.variant) << 32) | u64::from(candidate.exilus);
    for &card in &candidate.ordered {
        key = key.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(card as u64 + 1);
    }
    job_seed(seed ^ key, 0, arcane)
}

/// Evaluate jobs concurrently across all cores (single-threaded on wasm32 —
/// same seeds, same order, identical results, just serial). Returns summaries
/// index-aligned with `jobs`; entries are `None` only when a cancel
/// request stopped the batch before that job ran.
#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::too_many_arguments)] // search-config surface, like run_funnel
pub fn evaluate_batch(
    cands: &[Candidate],
    jobs: &[Job],
    scenario: &Scenario,
    runs: u32,
    seed: u64,
    state: Option<&FunnelState>,
    // Never fired here: native cancel is cooperative, so `run_funnel` returns
    // the mid-round best-so-far itself, and the status endpoint polls `state`.
    // The browser can do neither — cancel there is a worker kill.
    _on_board: Option<&RoundBoardFn<'_>>,
) -> Vec<Option<Summary>> {
    evaluate_batch_native(cands, jobs, scenario, runs, seed, state, worker_threads())
}

#[cfg(not(target_arch = "wasm32"))]
fn evaluate_batch_native(
    cands: &[Candidate],
    jobs: &[Job],
    scenario: &Scenario,
    runs: u32,
    seed: u64,
    state: Option<&FunnelState>,
    threads: usize,
) -> Vec<Option<Summary>> {
    let mut results: Vec<Option<Summary>> = vec![None; jobs.len()];
    let evaluate_chunk = |ids: &[Job], res: &mut [Option<Summary>]| {
        for (&(ci, ai), slot) in ids.iter().zip(res) {
            if state.is_some_and(|st| st.cancel.load(Ordering::Relaxed)) {
                break;
            }
            *slot = Some(evaluate(&cands[ci], ai, scenario, runs, candidate_seed(seed, &cands[ci], ai)));
            if let Some(st) = state {
                st.sims_done.fetch_add(runs as u64, Ordering::Relaxed);
            }
        }
    };
    let chunk = jobs.len().div_ceil(threads).max(1);
    if chunk >= jobs.len() {
        evaluate_chunk(jobs, &mut results);
        return results;
    }
    std::thread::scope(|scope| {
        for (ids, res) in jobs.chunks(chunk).zip(results.chunks_mut(chunk)) {
            scope.spawn(move || {
                deprioritize_current_thread();
                evaluate_chunk(ids, res);
            });
        }
    });
    results
}

/// wasm32 (docs/WASM.md phase 3): no threads in a Web Worker — evaluate the
/// jobs sequentially with the identical per-job seeds.
#[cfg(target_arch = "wasm32")]
#[allow(clippy::too_many_arguments)] // search-config surface, like run_funnel
pub fn evaluate_batch(
    cands: &[Candidate],
    jobs: &[Job],
    scenario: &Scenario,
    runs: u32,
    seed: u64,
    state: Option<&FunnelState>,
    on_board: Option<&RoundBoardFn<'_>>,
) -> Vec<Option<Summary>> {
    let mut results: Vec<Option<Summary>> = vec![None; jobs.len()];
    // The round's leaders so far, best-first. Ranked the way THIS round ranks,
    // so the snapshot a cancel shows agrees with the cut the round would make.
    let mut best: Vec<(Job, Summary)> = Vec::new();
    let score = |s: &Summary| scenario.measured(s).0;
    for (k, &(ci, ai)) in jobs.iter().enumerate() {
        if state.is_some_and(|st| st.cancel.load(Ordering::Relaxed)) {
            break;
        }
        let s = evaluate(
            &cands[ci],
            ai,
            scenario,
            runs,
            candidate_seed(seed, &cands[ci], ai),
        );
        results[k] = Some(s);
        if let Some(st) = state {
            st.sims_done.fetch_add(runs as u64, Ordering::Relaxed);
        }
        if let Some(b) = on_board {
            if best.len() < BOARD_TOP || score(&s) > score(&best[best.len() - 1].1) {
                let at = best.partition_point(|(_, o)| score(o) >= score(&s));
                best.insert(at, ((ci, ai), s));
                best.truncate(BOARD_TOP);
            }
            if (k + 1).is_multiple_of(BOARD_EVERY) {
                b(&best);
            }
        }
        tick(); // wasm heartbeat: intra-round progress leaves the worker
    }
    results
}

/// How often the SERIAL (wasm) batch publishes one. Native evaluates a round
/// across threads and reports at its boundaries; the browser has one thread and
/// a round can be the whole field, so it publishes mid-round or not at all.
///
/// Native `cargo clippy` cannot see this constant used — the only reader is
/// behind `cfg(target_arch = "wasm32")` — so it reads as dead code there and
/// was deleted once on that advice. Only `scripts/build_site_app.py` (which
/// compiles the wasm target) caught it.
#[cfg(target_arch = "wasm32")]
const BOARD_EVERY: usize = 4096;

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (Candidate, Scenario) {
        let base = wfsim_engine::model::WeaponBase::from_data("braton_prime", false, &[]);
        let mut builds = Vec::new();
        crate::expand_one(&[], &base, None, 0, 60, &[], &[None], &[],
            wfsim_engine::data::tenno::default_tenno(), StackPolicy::Emergent, &mut builds);
        let candidate = builds.remove(0);
        let arena = Arena::training(2.0);
        let params = FightParams::from_panel(&candidate.panel, &arena, &wfsim_engine::data::arcanes::ArcaneFx::none());
        let scenario = Scenario {
            metric: wfsim_engine::rules::metrics::get(wfsim_engine::rules::metrics::DEFAULT).unwrap(),
            params: std::sync::Arc::new(move |_, _| Some(params.clone())),
            arena,
            policy: StackPolicy::Emergent,
        };
        (candidate, scenario)
    }

    #[test]
    fn candidate_scores_and_uncertainty_follow_the_simulator_field() {
        let (_, mut scenario) = fixture();
        let stats = RankingStats { mean_kill_progress: 2.0, mean_effective_damage: 200.0,
            std_kill_progress: 0.5, std_effective_damage: 20.0, ..Default::default() };
        for metric in wfsim_engine::rules::metrics::ALL {
            scenario.metric = metric;
            let ((primary, _), spread) = scenario.objective(stats);
            let fields = std::collections::BTreeMap::from([("score", (2.0, 0.5)), ("dps", (100.0, 10.0)), ("first_shot", (0., 0.)),
                ("ttk_mean", (4./3., 1./9.)), ("ttk_p90", (4./3., 1./9.)), ("clear_time_mean", (4./3., 1./9.))]);
            assert_eq!((primary, spread), fields[metric.field]);
        }
    }

    #[test]
    fn opening_damage_and_time_reward_alpha_over_sustained_damage() {
        let (_, mut scenario) = fixture();
        let alpha = RankingStats {
            runs: 10, ttk_runs: 10, ttk_mean: 0.4, ttk_p90: 0.5,
            first_shot_mean: 100., mean_effective_damage: 110., ..Default::default()
        };
        let ramp = RankingStats {
            ttk_mean: 1., ttk_p90: 1.5, first_shot_mean: 5., mean_effective_damage: 500., ..alpha
        };
        for id in ["ttk", "ttk_p90", "first_shot"] {
            scenario.metric = wfsim_engine::rules::metrics::get(id).unwrap();
            assert!(scenario.objective(alpha).0 > scenario.objective(ramp).0);
        }
    }

    #[test]
    fn formation_clear_requires_a_kill_in_each_slot() {
        use wfsim_engine::{formation::FoeSpec, rules::space::Vec2, target::TargetMode};
        let (_, mut scenario) = fixture();
        scenario.metric = wfsim_engine::rules::metrics::get("clear_time").unwrap();
        let weapon = wfsim_engine::model::WeaponBase::from_data("akarius", false, &[]);
        let panel = wfsim_engine::build::loadout::resolve(&weapon, &[], scenario.policy);
        let measure = |x| {
            let mut arena = scenario.arena.clone();
            arena.target.mode = TargetMode::InstantRespawn;
            arena.target_at = Vec2::new(0., 5.4);
            arena.others.push(FoeSpec {
                id: "e2".into(), params: arena.target.clone(), body_parts: arena.body_parts.clone(),
                at: Vec2::new(x, 5.2),
            });
            let p = FightParams::from_panel(&panel, &arena, &wfsim_engine::data::arcanes::ArcaneFx::none());
            monte_carlo(&p, 4, 17)
        };
        let nearby = measure(2.);
        let distant = measure(100.);
        assert!(nearby.clear_time_runs > 0 && nearby.clear_time_mean >= nearby.ttk_mean);
        assert!(distant.mean_kills > 1. && distant.clear_time_runs == 0);
        assert!(scenario.measured(&nearby).0 > scenario.measured(&distant).0);
    }

    #[test]
    fn clearing_every_slot_outranks_repeated_kills_on_one_body() {
        let (_, mut scenario) = fixture();
        scenario.metric = wfsim_engine::rules::metrics::get("clear_time").unwrap();
        let score = |progress, clears, seconds| {
            let (key, spread) = scenario.objective(RankingStats {
                runs: 10, ttk_runs: 10, mean_kill_progress: progress,
                clear_time_runs: clears, clear_time_mean: seconds, ..Default::default()
            });
            assert!(key.0.is_finite() && spread.is_finite());
            key
        };
        let scores = [score(0., 0, 0.), score(99., 0, 0.), score(2., 1, 0.1),
            score(2., 9, 0.1), score(2., 10, 2.), score(2., 10, 1.)];
        assert!(scores.windows(2).all(|pair| pair[1] > pair[0]));
    }

    #[test]
    fn a_ranking_evaluation_fights_only_its_measured_runs() {
        let (candidate, scenario) = fixture();
        let mut prior: Option<Shard> = None;
        for runs in [2, 10] {
            let previous_gas = prior.as_ref().map_or(0, |s| s.gas);
            let before = wfsim_engine::fight::gas::gas_now();
            let (_, measured) = evaluate_onto(&candidate, 0, &scenario, runs, 0xBEEF_CAFE, prior.as_ref());
            let spent = wfsim_engine::fight::gas::gas_now() - before;
            let measured = measured.expect("the fixture is a legal fight");
            assert_eq!(spent, measured.gas - previous_gas, "a ranking must not replay an unmeasured run");
            if option_env!("WFSIM_GAS_OFF").is_none() {
                assert!(spent > 0, "the fixture must exercise the gas meter");
            }
            prior = Some(measured);
        }
    }

    #[test]
    fn a_refused_ranking_has_no_score_or_shard() {
        let (candidate, mut scenario) = fixture();
        scenario.params = std::sync::Arc::new(|_, _| None);
        let (ranking, measured) = evaluate_onto(&candidate, 0, &scenario, 2, 0xBEEF_CAFE, None);
        assert_eq!(ranking, RankingStats::default());
        assert!(measured.is_none());
    }

    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn the_native_inline_batch_keeps_order_streams_and_work() {
        let (candidate, scenario) = fixture();
        let cands = [candidate];
        let jobs = [(0, 3), (0, 0), (0, 2), (0, 1)];
        let runs = 4;
        let seed = 0xBEEF_CAFE;
        let state = FunnelState::default();
        let inline = evaluate_batch_native(&cands, &jobs, &scenario, runs, seed, Some(&state), 1);
        let parallel = evaluate_batch_native(&cands, &jobs, &scenario, runs, seed, None, 3);
        assert_eq!(state.sims_done.load(Ordering::Relaxed), u64::from(runs) * jobs.len() as u64);
        assert_eq!(inline.len(), jobs.len());
        for ((a, b), (ci, ai)) in inline.into_iter().zip(parallel).zip(jobs) {
            let expected = evaluate(&cands[ci], ai, &scenario, runs, candidate_seed(seed, &cands[ci], ai));
            for got in [a.unwrap(), b.unwrap()] {
                assert_eq!(got.runs, expected.runs);
                assert_eq!(got.work, expected.work);
                assert_eq!(got.mean_kill_progress.to_bits(), expected.mean_kill_progress.to_bits());
                assert_eq!(got.mean_effective_damage.to_bits(), expected.mean_effective_damage.to_bits());
            }
        }
    }

    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn the_inline_worker_observes_cancellation_between_jobs() {
        let (candidate, mut scenario) = fixture();
        let params = scenario.params.clone();
        let state = std::sync::Arc::new(FunnelState::default());
        let observed = state.clone();
        let caller = std::thread::current().id();
        scenario.params = std::sync::Arc::new(move |c, ai| {
            assert_eq!(std::thread::current().id(), caller);
            observed.cancel.store(true, Ordering::Relaxed);
            params(c, ai)
        });
        let result = evaluate_batch_native(&[candidate], &[(0, 0), (0, 1)], &scenario, 2, 7, Some(&state), 1);
        assert!(result[0].is_some());
        assert!(result[1].is_none());
        assert_eq!(state.sims_done.load(Ordering::Relaxed), 2);
    }
}
