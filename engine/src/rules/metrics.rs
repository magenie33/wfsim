// SPDX-License-Identifier: AGPL-3.0-or-later
//! WHAT A RUN IS JUDGED BY — declared once, for every surface that ranks.
//!
//! A scenario selects one metric. Its definition supplies the wire field,
//! display unit, sample statistic and ranking direction.

use serde::Serialize;


/// WHAT ONE RUN SCORES under a metric, so the benchmark fight is picked in the
/// units the scenario is judged in. A metric that named none would pick its
/// fight by some other question's ranking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunStat {
    KillProgress,
    /// Ranks exactly as DPS does: every run lasts the same engagement.
    EffectiveDamage,
    FirstKillTime,
    FirstShotDamage,
    ClearTime,
}


/// One way of judging a run.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct MetricDef {
    pub id: &'static str,
    /// The field of a simulate response the value is read from.
    pub field: &'static str,
    /// The same quantity on ONE run, for picking the benchmark fight.
    #[serde(skip)]
    pub run: RunStat,
    /// Is that field a TOTAL over the engagement, to be turned into a rate?
    /// `score` is kill progress over the whole fight; `dps` is already a rate.
    pub per_minute: bool,
    pub lower_is_better: bool,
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
        lower_is_better: false,
        label: "KPM",
        hint: "kills per minute",
    },
    MetricDef {
        id: "dps",
        field: "dps",
        run: RunStat::EffectiveDamage,
        per_minute: false,
        lower_is_better: false,
        label: "DPS",
        hint: "damage per second",
    },
    MetricDef {
        id: "ttk",
        field: "ttk_mean",
        run: RunStat::FirstKillTime,
        per_minute: false,
        lower_is_better: true,
        label: "s",
        hint: "first-kill time",
    },
    MetricDef {
        id: "ttk_p90",
        field: "ttk_p90",
        run: RunStat::FirstKillTime,
        per_minute: false,
        lower_is_better: true,
        label: "s",
        hint: "p90 first-kill time",
    },
    MetricDef {
        id: "first_shot",
        field: "first_shot",
        run: RunStat::FirstShotDamage,
        per_minute: false,
        lower_is_better: false,
        label: "DMG",
        hint: "first-shot damage",
    },
    MetricDef {
        id: "clear_time",
        field: "clear_time_mean",
        run: RunStat::ClearTime,
        per_minute: false,
        lower_is_better: true,
        label: "s",
        hint: "formation clear time",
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
    pub fn rank_pair(&self, progress: f64, dps: f64, raw: f64, rate: f64, duration: f64) -> (f64, f64) {
        match self.run {
            RunStat::KillProgress => (progress, dps),
            RunStat::EffectiveDamage => (dps, progress),
            RunStat::FirstShotDamage => (raw, dps),
            RunStat::FirstKillTime | RunStat::ClearTime => {
                let span = duration.max(1e-9);
                let key = if rate >= 1.0 {
                    2.0 * span + (span - raw).max(0.0)
                } else if rate > 0.0 {
                    span * (1.0 + rate)
                } else {
                    span * progress / (1.0 + progress)
                };
                (key, dps)
            }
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
