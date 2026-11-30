// SPDX-License-Identifier: AGPL-3.0-or-later
//! GROUND TRUTH — what the search is graded against.
//!
//! Accuracy is not something a search strategy can assert about itself, so it
//! is MEASURED against an answer obtained another way: take a scope small
//! enough to **exhaust**, evaluate **every** job in it flat at a high run
//! count, and that ranking is the reference. Two things it does NOT assume:
//!
//! 1. **That the truth is a single build.** The objective is a Monte-Carlo
//!    mean with a standard error, and the top of a real scope is usually a
//!    CLUSTER no run count can separate, so demanding rank 1 fails a search
//!    for being unlucky rather than wrong. The target is
//!    [`Truth::indistinguishable`] and [`Verdict::within_noise`] is the
//!    pass/fail.
//! 2. **That the truth is trustworthy by construction.** A reference measured
//!    at too few runs is another noisy ranking wearing a badge, so
//!    [`Truth::agrees_with`] re-measures under a different seed and reports
//!    the overlap.

use wfsim_engine::fight::Summary;

use crate::{evaluate_batch, Candidate, Job, Scenario};

/// One job's objective, with the uncertainty that comes with a mean.
#[derive(Debug, Clone, Copy)]
pub struct Estimate {
    /// Mean of the scenario objective.
    pub mean: f64,
    /// Standard error of that mean: σ of the per-run statistic over √runs.
    pub se: f64,
}

impl Estimate {
    fn of(scenario: &Scenario, s: &Summary, runs: u32) -> Self {
        let ((mean, _), spread) = scenario.measured(s);
        Estimate {
            mean,
            se: spread / f64::from(runs.max(1)).sqrt(),
        }
    }
    /// Are two estimates separable at `sigmas`? The difference of two means has
    /// the standard error of the two combined in quadrature.
    fn separable(&self, o: &Estimate, sigmas: f64) -> bool {
        (self.mean - o.mean).abs() > sigmas * (self.se * self.se + o.se * o.se).sqrt()
    }
}

/// An exhausted scope, flat-evaluated.
#[derive(Debug, Clone)]
pub struct Truth {
    pub runs: u32,
    /// Index-aligned with the `jobs` slice it was measured from.
    pub est: Vec<Estimate>,
    /// Job indices, best mean first.
    pub order: Vec<usize>,
    /// Per job, one job standing for its TWIN group: jobs that are one build
    /// to the fight — a card or an evolution the engine does not read, swapped.
    /// Each job is its own until [`Truth::merge_twins`] says otherwise.
    pub twin: Vec<usize>,
}

impl Truth {
    /// Evaluate EVERY job flat. No funnel, no culling — that is the point:
    /// the reference must not share a strategy with what it grades.
    pub fn measure(
        cands: &[Candidate],
        jobs: &[Job],
        scenario: &Scenario,
        runs: u32,
        seed: u64,
    ) -> Truth {
        let sums = evaluate_batch(cands, jobs, scenario, runs, seed, None, None);
        let est: Vec<Estimate> = sums
            .iter()
            .map(|s| Estimate::of(scenario, s.as_ref().expect("flat evaluation is never cancelled"), runs))
            .collect();
        let mut order: Vec<usize> = (0..est.len()).collect();
        // Ties break on index so the order is a strict function of the input.
        order.sort_by(|&a, &b| est[b].mean.total_cmp(&est[a].mean).then(a.cmp(&b)));
        let twin = (0..est.len()).collect();
        Truth { runs, est, order, twin }
    }

    /// Group the jobs that are ONE BUILD TO THE FIGHT on one paired stream
    /// ([`crate::quick::one_build`], the list's own rule). The flat measurement
    /// gives every job its own seed, so two copies of one build rank apart by
    /// noise and a top `k` counts one build twice.
    pub fn merge_twins(&mut self, paired: &[Summary]) {
        let score = |j: usize| Some((paired[j].mean_kill_progress, paired[j].mean_effective_damage));
        let mut by: Vec<usize> = (0..paired.len()).collect();
        by.sort_by(|&a, &b| {
            let (sa, sb) = (score(a).unwrap_or_default(), score(b).unwrap_or_default());
            sa.0.total_cmp(&sb.0).then(sa.1.total_cmp(&sb.1)).then(a.cmp(&b))
        });
        self.twin = (0..paired.len()).collect();
        for w in 1..by.len() {
            if crate::quick::one_build(score(by[w - 1]), score(by[w])) {
                self.twin[by[w]] = self.twin[by[w - 1]];
            }
        }
    }

    /// The first `k` distinct builds of a ranking, as twin groups.
    fn distinct(&self, ranking: &[usize], k: usize) -> Vec<usize> {
        let mut seen = Vec::new();
        for &j in ranking {
            let g = self.twin[j];
            if !seen.contains(&g) {
                seen.push(g);
                if seen.len() == k {
                    break;
                }
            }
        }
        seen
    }

    pub fn best(&self) -> usize {
        self.order[0]
    }

    /// 1-based position of a job in the reference ranking.
    pub fn rank_of(&self, job: usize) -> usize {
        self.order.iter().position(|&j| j == job).expect("job in scope") + 1
    }

    /// How much objective a choice gives up, as a fraction of the best.
    pub fn regret(&self, job: usize) -> f64 {
        let best = self.est[self.best()].mean;
        if best <= 0.0 {
            return 0.0;
        }
        ((best - self.est[job].mean) / best).max(0.0)
    }

    /// Every job the measurement cannot separate from the best. This is the
    /// ANSWER SET: a search that returns any of these has not made a mistake,
    /// and one that returns something outside it has.
    pub fn indistinguishable(&self, sigmas: f64) -> Vec<usize> {
        let b = self.est[self.best()];
        self.order
            .iter()
            .copied()
            .take_while(|&j| !self.est[j].separable(&b, sigmas))
            .collect()
    }

    /// Fraction of THIS truth's top `k` that `other` also puts in its top `k`.
    /// Re-measure under a different seed and compare: a reference that does not
    /// reproduce itself is not a reference.
    pub fn agrees_with(&self, other: &Truth, k: usize) -> f64 {
        let k = k.min(self.order.len()).min(other.order.len()).max(1);
        let mine: std::collections::HashSet<usize> = self.order[..k].iter().copied().collect();
        let hits = other.order[..k].iter().filter(|j| mine.contains(j)).count();
        hits as f64 / k as f64
    }

    /// A distinct top-k that omits no build measurably better than its weakest row.
    pub fn top_within_noise(&self, leaderboard: &[usize], k: usize, sigmas: f64) -> bool {
        let needed = self.distinct(&self.order, k).len();
        if leaderboard.len() < needed || leaderboard.iter().take(needed).any(|&j| j >= self.est.len()) {
            return false;
        }
        let listed = &leaderboard[..needed];
        let groups: std::collections::HashSet<_> = listed.iter().map(|&j| self.twin[j]).collect();
        if groups.len() != needed { return false; }
        let Some(&weakest) = listed.iter().min_by(|&&a, &&b| self.est[a].mean.total_cmp(&self.est[b].mean)) else { return true; };
        self.order.iter().all(|&j| groups.contains(&self.twin[j])
            || self.est[j].mean <= self.est[weakest].mean
            || !self.est[j].separable(&self.est[weakest], sigmas))
    }
}

/// What a search strategy's leaderboard is worth against the reference.
#[derive(Debug, Clone)]
pub struct Verdict {
    /// Where the strategy's WINNER sits in the reference ranking (1-based).
    pub rank: usize,
    /// Objective it gave up, as a fraction of the best.
    pub regret: f64,
    /// The pass/fail: is the winner inside the reference's answer set?
    pub within_noise: bool,
    /// The list is distinct and omits no significantly better reference build.
    pub top_within_noise: bool,
    /// Fraction of the reference's top `k` the strategy's own top `k` contains
    /// — a strategy can find the winner and still be blind to the field. Both
    /// sides count DISTINCT builds ([`Truth::twin`]).
    pub recall: f64,
    /// Monte-Carlo runs the strategy spent to get there, against the flat
    /// reference's own cost. Accuracy is only interesting next to its price.
    pub sims: u64,
    pub reference_sims: u64,
}

/// Grade a strategy's leaderboard (job indices, best first) against `truth`.
pub fn judge(truth: &Truth, leaderboard: &[usize], k: usize, sims: u64) -> Verdict {
    let winner = *leaderboard.first().expect("a strategy returns at least one build");
    let answer: std::collections::HashSet<usize> =
        truth.indistinguishable(3.0).into_iter().collect();
    let top = truth.distinct(&truth.order, k);
    let k = top.len().max(1);
    let hits = truth.distinct(leaderboard, k).iter().filter(|g| top.contains(g)).count();
    Verdict {
        rank: truth.rank_of(winner),
        regret: truth.regret(winner),
        within_noise: answer.contains(&winner),
        top_within_noise: truth.top_within_noise(leaderboard, k, 3.0),
        recall: hits as f64 / k as f64,
        sims,
        reference_sims: truth.est.len() as u64 * u64::from(truth.runs),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_top_list_accepts_a_boundary_tie_but_rejects_missing_better_builds_and_twins() {
        let truth = Truth {
            runs: 40,
            est: [(4.0, 0.01), (3.0, 0.01), (2.0, 0.1), (1.95, 0.1), (0.2, 0.01)]
                .into_iter().map(|(mean, se)| Estimate { mean, se }).collect(),
            order: (0..5).collect(), twin: (0..5).collect(),
        };
        assert!(judge(&truth, &[0, 1, 2], 3, 0).top_within_noise);
        assert!(judge(&truth, &[0, 1, 3], 3, 0).top_within_noise);
        assert_eq!(judge(&truth, &[0, 1, 3], 3, 0).recall, 2.0 / 3.0);
        assert!(!judge(&truth, &[0, 1, 4], 3, 0).top_within_noise);
        assert!(!judge(&truth, &[0, 1, 1], 3, 0).top_within_noise);
        let mut twins = truth;
        twins.twin[3] = 1;
        assert!(!judge(&twins, &[0, 1, 3], 3, 0).top_within_noise);
    }
}
