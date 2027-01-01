// SPDX-License-Identifier: AGPL-3.0-or-later
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

// Keep the simulator's original JSON numbers, including integral work above 2^53.
#[derive(Serialize, Deserialize)]
pub enum FinalScore {
    Measured(Box<[Value; 18]>),
    Refused(Value),
}

const FIELDS: [(&str, &str); 18] = [
    ("kill_progress", "score"),
    ("kill_progress_se", "score_se"),
    ("kills", "kills"),
    ("kills_min", "kills_min"),
    ("kills_max", "kills_max"),
    ("dps", "dps"),
    ("work", "work"),
    ("dps_se", "dps_se"),
    ("ttk_mean", "ttk_mean"),
    ("ttk_p90", "ttk_p90"),
    ("ttk_mean_se", "ttk_mean_se"),
    ("first_shot", "first_shot"),
    ("first_shot_se", "first_shot_se"),
    ("clear_time_mean", "clear_time_mean"),
    ("clear_time_mean_se", "clear_time_mean_se"),
    ("ttk_rate", "ttk_rate"),
    ("clear_time_rate", "clear_time_rate"),
    ("ttk_p90_se", "ttk_p90_se"),
];

impl FinalScore {
    pub fn simulate(replay: &Value, progress: &mut impl FnMut(u32, u32)) -> Self {
        match crate::simulate::simulate_score_json_reporting(replay, progress) {
            Ok(mut fields) => {
                Self::Measured(Box::new(FIELDS.map(|(_, from)| fields.remove(from).unwrap_or(Value::Null))))
            }
            Err(error) => Self::Refused(error["error"].clone()),
        }
    }

    pub(super) fn can_rank(&self) -> bool {
        match self {
            Self::Measured(values) => values[0].is_number() && values[5].is_number(),
            Self::Refused(_) => true,
        }
    }

    fn apply(self, row: &mut Value, metric: &wfsim_engine::rules::metrics::MetricDef, duration: f64) {
        match self {
            Self::Refused(reason) => {
                row["simulator_error"] = reason;
                for (key, _) in FIELDS { row[key] = Value::Null; }
                for key in ["rank_pair", "score", "score_se"] {
                    row[key] = Value::Null;
                }
            }
            Self::Measured(values) => {
                for ((to, _), value) in FIELDS.into_iter().zip(*values) {
                    row[to] = value;
                }
                row["score"] = row["kill_progress"].clone();
                row["score_se"] = row["kill_progress_se"].clone();
                row["rank_pair"] = json!(metric.rank_pair(
                    row["score"].as_f64().expect("measured kill progress"),
                    row["dps"].as_f64().expect("measured DPS"),
                    row[metric.field].as_f64().unwrap_or_default(),
                    row[if metric.id == "clear_time" { "clear_time_rate" } else { "ttk_rate" }].as_f64().unwrap_or_default(),
                    duration,
                ));
            }
        }
    }
}

/// The leader owns the rows in screen order. A worker only needs one whole replay.
pub struct FinalRound {
    pub(super) metric: &'static wfsim_engine::rules::metrics::MetricDef,
    pub(super) report: Value,
    pub(super) rows: Vec<Value>,
    pub(super) pilot_work: Vec<u64>,
    pub(super) row_board_keys: Vec<Option<String>>,
    pub(super) board_candidates: Vec<(String, Value)>,
}

impl FinalRound {
    pub fn replays(&self) -> impl ExactSizeIterator<Item = &Value> {
        self.rows.iter().map(|r| &r["replay"])
    }

    /// Every descent pilot used the same run count. Start the estimated
    /// longest replays first and retain screen order for equal estimates.
    pub fn dispatch_order(&self) -> Vec<usize> {
        let mut order: Vec<_> = (0..self.rows.len()).collect();
        if self.pilot_work.len() == order.len() && !self.pilot_work.contains(&0) {
            order.sort_by_key(|&i| std::cmp::Reverse(self.pilot_work[i]));
        }
        order
    }

    pub fn measured(mut self, scores: Vec<FinalScore>) -> Value {
        if scores.len() != self.rows.len() {
            return crate::err_json("incomplete finalist measurements");
        }
        for (row, score) in self.rows.iter_mut().zip(scores) {
            score.apply(row, self.metric, self.report["duration"].as_f64().unwrap_or(1.0));
        }
        let work = self.rows.iter().fold(0u64, |a, r| {
            a.saturating_add(r["work"].as_u64().unwrap_or(0))
        });
        let at = |r: &Value, i: usize| r["rank_pair"][i].as_f64().unwrap_or(f64::NEG_INFINITY);
        let mut order: Vec<usize> = (0..self.rows.len()).collect();
        order.sort_by(|&a, &b| {
            at(&self.rows[b], 0)
                .total_cmp(&at(&self.rows[a], 0))
                .then(at(&self.rows[b], 1).total_cmp(&at(&self.rows[a], 1)))
        });
        let mut rows: Vec<Option<Value>> = self.rows.into_iter().map(Some).collect();
        self.rows = order.iter().map(|&i| rows[i].take().unwrap()).collect();
        if self.row_board_keys.len() == order.len() {
            let mut keys: Vec<Option<Option<String>>> = self.row_board_keys.into_iter().map(Some).collect();
            self.row_board_keys = order.iter().map(|&i| keys[i].take().unwrap()).collect();
        }
        for (i, row) in self.rows.iter_mut().enumerate() {
            row["rank"] = json!(i + 1);
        }
        self.report(work)
    }

    pub(super) fn report(mut self, work: u64) -> Value {
        self.report["best"] = self.rows.first().map_or(Value::Null, |r| r[self.metric.field].clone());
        let mut by_start = std::collections::BTreeMap::new();
        for row in &self.rows {
            for lane in row["from_starts"].as_array().into_iter().flatten() {
                if let Some(i) = lane["start"].as_u64() {
                    by_start.entry(i).or_insert(row);
                }
            }
        }
        self.report["start_results"] = Value::Array(
            by_start
                .into_iter()
                .map(|(start, row)| json!({"start":start,"result":row}))
                .collect(),
        );
        let keep = self.report["finalists"].as_u64().expect("plan finalists") as usize;
        self.rows.truncate(keep);
        self.row_board_keys.truncate(keep);
        let finalist_keys: std::collections::HashSet<&str> = self
            .row_board_keys
            .iter()
            .flatten()
            .map(String::as_str)
            .collect();
        let extra: Vec<Value> = self
            .board_candidates
            .into_iter()
            .filter(|(key, _)| !finalist_keys.contains(key.as_str()))
            .take(super::builds::BOARD_CANDIDATES_MAX)
            .map(|(_, record)| record)
            .collect();
        if !extra.is_empty() {
            self.report["board_candidates"] = Value::Array(extra);
        }
        self.report["results"] = Value::Array(self.rows);
        self.report["final_work"] = json!(work);
        self.report
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finalist_receipt_matches_all_simulator_fields_and_progress() {
        use crate::simulate::simulate_json_reporting;

        let mut replay = json!({
            "weapon": "braton", "mods": ["serration", "split_chamber"],
            "enemy": "thrax_centurion", "level": 100, "duration": 4.5,
            "headshot_pct": 50, "runs": 5, "seed": 0xC0FFEE, "run_series": true,
        });
        for refused in [false, true] {
            if refused {
                replay["mods"] = json!(["not_a_mod"]);
            }
            let mut ticks = Vec::new();
            let full = simulate_json_reporting(&replay, &mut |done, total| ticks.push((done, total)));
            assert_eq!(full["ok"], !refused);
            let mut final_ticks = Vec::new();
            let actual = FinalScore::simulate(&replay, &mut |done, total| final_ticks.push((done, total)));
            let expected = if refused {
                FinalScore::Refused(full["error"].clone())
            } else {
                FinalScore::Measured(Box::new(FIELDS.map(|(_, from)| full[from].clone())))
            };
            assert_eq!(serde_json::to_string(&actual).unwrap(), serde_json::to_string(&expected).unwrap());
            assert_eq!(final_ticks, ticks);
        }
    }

    #[test]
    fn each_metric_ranks_by_the_simulator_field_it_declares() {
        for metric in wfsim_engine::rules::metrics::ALL {
            let score = |progress, dps| FinalScore::Measured(Box::new([
                json!(progress), json!(0), json!(0), json!(0), json!(0), json!(dps), json!(0), json!(0),
                json!(progress), json!(progress), json!(0), json!(progress), json!(0),
                json!(progress), json!(0), json!(1), json!(1), json!(0),
            ]));
            let round = FinalRound {
                metric,
                report: json!({"finalists": 2, "metric": metric.id, "duration": 5.0}),
                rows: vec![json!({}), json!({})],
                pilot_work: vec![],
                row_board_keys: vec![],
                board_candidates: vec![],
            };
            let result = round.measured(vec![score(1, 1000), score(2, 100)]);
            let rows = result["results"].as_array().unwrap();
            if metric.lower_is_better {
                assert_eq!(rows[0][metric.field], 1);
                continue;
            }
            assert!(rows[0][metric.field].as_f64().unwrap() > rows[1][metric.field].as_f64().unwrap());
            assert_eq!(rows[0]["rank_pair"][0], rows[0][metric.field].as_f64().unwrap());
        }
    }

    #[test]
    fn ties_keep_screen_order_and_unlisted_contenders_still_count() {
        let round = || FinalRound {
            metric: wfsim_engine::rules::metrics::get("kpm").unwrap(),
            report: json!({"finalists":1, "metric":"kpm"}),
            rows: vec![
                json!({"mod":"a","from_starts":[{"start":0}]}),
                json!({"mod":"b","from_starts":[{"start":1}]}),
                json!({"mod":"c"}),
            ],
            pilot_work: vec![2, 5, 5],
            row_board_keys: vec![],
            board_candidates: vec![],
        };
        let score = |work| {
            FinalScore::Measured(Box::new([
                json!(1.5),
                json!(0.1),
                json!(3),
                json!(2),
                json!(4),
                json!(10),
                json!(work),
                json!(0),
                json!(0), json!(0), json!(0), json!(0), json!(0), json!(0), json!(0), json!(0), json!(0), json!(0),
            ]))
        };
        let big = (1_u64 << 53) + 1;
        assert_eq!(round().dispatch_order(), vec![1, 2, 0]);
        let mut missing_pilot = round();
        missing_pilot.pilot_work[2] = 0;
        assert_eq!(missing_pilot.dispatch_order(), vec![0, 1, 2]);
        let result = round().measured(vec![
            score(big),
            score(4),
            FinalScore::Refused(json!("not legal")),
        ]);
        assert_eq!(result["results"][0]["mod"], "a");
        assert_eq!(result["start_results"][1]["result"]["rank"], 2);
        assert_eq!(result["final_work"], big + 4);
        assert_eq!(round().measured(vec![])["ok"], false);
    }
}
