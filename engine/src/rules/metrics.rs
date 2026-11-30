// SPDX-License-Identifier: AGPL-3.0-or-later
//! WHAT A RUN IS JUDGED BY — declared once, for every surface that ranks.
//!
//! A metric is a term of the SCENARIO, not of the code that reads one. Two are
//! shipped and there will be more, so the shape that matters is that adding one
//! is an entry in [`ALL`] and nothing else: the scorer, the board, the headline
//! number, the picker's gain scan and the Measure control all resolve an id
//! against this table rather than asking "is it dps".
//!
//! THAT QUESTION IS THE FAILURE MODE. `metric === "dps" ? … : KPM` reads a
//! third metric as kills per minute — silently, in the units of a different
//! question — and it was written eight times across the engine, the scorer and
//! the page. [`get`] returns `None` instead, so an unknown id is a refusal
//! somebody has to answer rather than a number nobody can trust.

use serde::Serialize;


/// WHAT ONE RUN SCORES under a metric, so the benchmark fight is picked in the
/// units the scenario is judged in. A metric that named none would pick its
/// fight by some other question's ranking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunStat {
    KillProgress,
    /// Ranks exactly as DPS does: every run lasts the same engagement.
    EffectiveDamage,
}


/// One way of judging a run.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct MetricDef {
    pub id: &'static str,
    /// The field of a simulate response the value is read from — the MEAN over
    /// the runs, which is what every surface ranks and shows.
    pub field: &'static str,
    /// The same quantity on ONE run, for picking the benchmark fight.
    #[serde(skip)]
    pub run: RunStat,
    /// Is that field a TOTAL over the engagement, to be turned into a rate?
    /// `score` is kill progress over the whole fight; `dps` is already a rate.
    pub per_minute: bool,
    /// The unit, beside the number. Translated on the page.
    pub label: &'static str,
    /// What it means, for the control that offers it.
    pub hint: &'static str,
}

/// EVERY METRIC, and the order the Measure control offers them in.
///
/// KPM IS FIRST BECAUSE IT IS WHAT A BUILD IS FOR. DPS is the other honest
/// answer and the only one left when a target cannot be killed at all.
pub const ALL: &[MetricDef] = &[
    MetricDef {
        id: "kpm",
        field: "score",
        run: RunStat::KillProgress,
        per_minute: true,
        label: "KPM",
        hint: "kills per minute",
    },
    MetricDef {
        id: "dps",
        field: "dps",
        run: RunStat::EffectiveDamage,
        per_minute: false,
        label: "DPS",
        hint: "damage per second",
    },
];

/// The metric with this id, or `None` — which every caller must answer for.
#[wfsim_gas_macro::metered]
pub fn get(id: &str) -> Option<&'static MetricDef> {
    ALL.iter().find(|m| m.id == id)
}

/// The default when a scenario names none.
pub const DEFAULT: &str = "kpm";

#[wfsim_gas_macro::metered]
impl MetricDef {
    /// Primary simulator field and deterministic tie breaker for a search.
    pub fn rank_pair(&self, progress: f64, dps: f64) -> (f64, f64) {
        match self.run {
            RunStat::KillProgress => (progress, dps),
            RunStat::EffectiveDamage => (dps, progress),
        }
    }

    /// The run's number IN THIS METRIC, given the raw field and the engagement.
    ///
    /// A rate over an engagement of zero length is zero rather than an
    /// infinity: no time passed, so nothing happened per minute of it.
    pub fn of(&self, raw: f64, duration: f64) -> f64 {
        if !self.per_minute {
            return raw;
        }
        if duration > 0.0 {
            raw * 60.0 / duration
        } else {
            0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_metric_is_looked_up_and_an_unknown_one_is_refused() {
        assert_eq!(get("kpm").map(|m| m.field), Some("score"));
        assert_eq!(get("dps").map(|m| m.field), Some("dps"));
        // THE POINT OF THE TABLE. A caller that asked "is it dps" would read
        // this as kills per minute and publish it in the wrong units.
        assert!(get("hits_per_magazine").is_none());
        assert!(get("").is_none());
    }

    #[test]
    fn a_total_becomes_a_rate_and_a_rate_is_left_alone() {
        let kpm = get("kpm").unwrap();
        // 33 kills over 180 s is 11 a minute.
        assert!((kpm.of(33.0, 180.0) - 11.0).abs() < 1e-12);
        // NO TIME, NO RATE — never an infinity in a published number.
        assert_eq!(kpm.of(33.0, 0.0), 0.0);
        let dps = get("dps").unwrap();
        assert_eq!(dps.of(41_774.0, 180.0), 41_774.0);
    }

    #[test]
    fn every_metric_is_distinct_and_states_a_unit() {
        for (i, m) in ALL.iter().enumerate() {
            assert!(!m.id.is_empty() && !m.label.is_empty() && !m.hint.is_empty(), "{m:?}");
            assert!(ALL[..i].iter().all(|o| o.id != m.id), "duplicate id {}", m.id);
        }
        assert_eq!(get(DEFAULT).map(|m| m.id), Some(DEFAULT));
    }
}
