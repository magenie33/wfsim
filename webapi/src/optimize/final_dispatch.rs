// SPDX-License-Identifier: AGPL-3.0-or-later
//! The leader's finalist round and the replay receipts shared by compute hosts.

use std::cell::RefCell;
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::{json, Value};

use super::{FinalRound, FinalScore};
use crate::err_json;

// Each WASM worker owns its instance. Native leader threads share a DLL and
// must issue distinct IDs, even when their rounds are active at the same time.
static GENERATION: AtomicU32 = AtomicU32::new(0);
thread_local! {
    static ROUND: RefCell<Option<(u32, FinalRound)>> = const { RefCell::new(None) };
}

pub fn clear() {
    ROUND.with(|slot| slot.borrow_mut().take());
}

fn next_generation(id: u32) -> u32 {
    id.wrapping_add(1).max(1)
}

pub fn dispatch(round: FinalRound) -> Value {
    let previous = GENERATION
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| Some(next_generation(id)))
        .expect("generation update always succeeds");
    let generation = next_generation(previous);
    let runs = round.replays().next().expect("multiple finalists")["runs"]
        .as_u64()
        .expect("replay runs");
    let requests: Vec<String> = round.replays().map(Value::to_string).collect();
    let order = round.dispatch_order();
    ROUND.with(|slot| slot.replace(Some((generation, round))));
    json!({"ok":true,"verify":requests,"generation":generation,"runs":runs,"order":order})
}

pub fn verify(
    generation: u32,
    index: u32,
    replay: &str,
    progress: &mut impl FnMut(u32, u32),
) -> Option<String> {
    let replay = serde_json::from_str(replay).ok()?;
    let score = FinalScore::simulate(&replay, progress);
    serde_json::to_string(&(generation, index, score)).ok()
}

fn collect<'a>(
    generation: u32,
    count: usize,
    receipts: impl ExactSizeIterator<Item = Option<&'a str>>,
) -> Option<Vec<FinalScore>> {
    if receipts.len() != count {
        return None;
    }
    let mut slots: Vec<_> = (0..count).map(|_| None).collect();
    for receipt in receipts {
        let (id, index, score): (u32, u32, FinalScore) = serde_json::from_str(receipt?).ok()?;
        let slot = slots.get_mut(usize::try_from(index).ok()?)?;
        if id != generation || slot.is_some() || !score.can_rank() {
            return None;
        }
        *slot = Some(score);
    }
    slots.into_iter().collect()
}

fn finish_round(generation: u32, scores: impl FnOnce(usize) -> Option<Vec<FinalScore>>) -> Value {
    let round = ROUND.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.as_ref().is_some_and(|(id, _)| *id == generation) {
            slot.take().map(|(_, round)| round)
        } else {
            None
        }
    });
    let Some(round) = round else {
        return err_json("stale finalist round");
    };
    let count = round.replays().len();
    match scores(count) {
        Some(scores) => round.measured(scores),
        None => err_json("invalid or incomplete finalist receipts"),
    }
}

pub fn finish(generation: u32, receipts: &str) -> Value {
    finish_round(generation, |count| {
        let raw: Vec<String> = serde_json::from_str(receipts).ok()?;
        collect(generation, count, raw.iter().map(|s| Some(s.as_str())))
    })
}

fn uint(value: &Value) -> Option<u32> {
    u32::try_from(value.as_u64()?).ok()
}

pub(super) fn operation(body: &Value) -> Option<Value> {
    // The compact envelope is separate from optimizer requests and score batches.
    let root = body.as_object().filter(|root| root.len() == 1)?;
    let fleet = root.get("quick_fleet")?.as_object()?;
    let verify_op = fleet.get("verify_final").filter(|op| op.is_object());
    let finish_op = fleet.get("finish_finals").filter(|op| op.is_object());
    let (op, is_verify) = match (verify_op, finish_op) {
        (Some(op), None) if fleet.len() == 1 => (op, true),
        (None, Some(op)) if fleet.len() == 1 => (op, false),
        (None, None) => return None,
        _ => return Some(err_json("invalid finalist operation")),
    };
    let Some(generation) = uint(&op["generation"]).filter(|n| *n != 0) else {
        return Some(err_json("invalid finalist generation"));
    };
    if is_verify {
        let result = uint(&op["index"])
            .zip(op["replay"].as_str())
            .and_then(|(index, replay)| verify(generation, index, replay, &mut |_, _| {}));
        return Some(match result {
            Some(receipt) => json!({"ok":true,"receipt":receipt}),
            None => err_json("invalid finalist replay or index"),
        });
    }
    Some(finish_round(generation, |count| {
        let raw = op["receipts"].as_array()?;
        collect(generation, count, raw.iter().map(Value::as_str))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PATH: &str = "/api/compute/optimize";

    fn call(body: Value) -> Value {
        serde_json::from_str(&crate::route_text(PATH, &body.to_string())).unwrap()
    }

    fn finalize(generation: u32, receipts: Value) -> Value {
        call(json!({"quick_fleet":{"finish_finals":{"generation":generation,"receipts":receipts}}}))
    }

    fn pending() -> u32 {
        let round = FinalRound {
            metric: wfsim_engine::rules::metrics::get("dps").unwrap(),
            report: json!({"ok":true,"finalists":2}),
            rows: (0..2).map(|i| json!({"replay":{"runs":4,"tag":i},"tag":i})).collect(),
            pilot_work: vec![1, 2],
            row_board_keys: vec![],
            board_candidates: vec![],
        };
        let out = dispatch(round);
        assert_eq!(out["order"], json!([1, 0]));
        assert_eq!(out["verify"], json!(["{\"runs\":4,\"tag\":0}", "{\"runs\":4,\"tag\":1}"]));
        uint(&out["generation"]).unwrap()
    }

    fn refusal(generation: u32, index: u64) -> String {
        json!([generation, index, {"Refused":"illegal"}]).to_string()
    }

    #[test]
    fn finish_consumes_only_matching_generation_and_restores_order() {
        assert_eq!(next_generation(u32::MAX), 1);
        let old = pending();
        let id = pending();
        let other_thread = std::thread::spawn(pending).join().unwrap();
        assert_ne!(id, other_thread);
        for stale in [old, other_thread] {
            assert_eq!(finalize(stale, json!([])), err_json("stale finalist round"));
        }
        let out = finalize(id, json!([refusal(id, 1), refusal(id, 0)]));
        assert_eq!(out["ok"], true);
        assert_eq!(out["results"][0]["tag"], 0);
        assert_eq!(out["results"][1]["tag"], 1);
        assert_eq!(out["results"][1]["simulator_error"], "illegal");
        assert_eq!(finish(id, "[]"), err_json("stale finalist round"));
    }

    #[test]
    fn incomplete_malformed_and_overflowing_receipts_fail_once_without_panics() {
        let invalid = err_json("invalid or incomplete finalist receipts");
        let stale = err_json("stale finalist round");
        let id = pending();
        assert_eq!(finish(id, "not JSON"), invalid);
        assert_eq!(finish(id, "[]"), stale);
        for bad in [None, Some("duplicate"), Some("stale"), Some("index"), Some("overflow"), Some("score"), Some("not a string")] {
            let id = pending();
            let a = refusal(id, 0);
            let receipts = match bad {
                None => json!([a]),
                Some("duplicate") => json!([a, a]),
                Some("stale") => json!([a, refusal(id - 1, 1)]),
                Some("index") => json!([a, refusal(id, 2)]),
                Some("overflow") => json!([a, refusal(id, u64::from(u32::MAX) + 1)]),
                Some("score") => json!([a, json!([id, 1, {"Measured":[null,0,0,0,0,1,0,0]}]).to_string()]),
                _ => json!([a, false]),
            };
            assert_eq!(finalize(id, receipts), invalid);
            assert_eq!(finalize(id, json!([])), stale);
        }
    }

    #[test]
    fn only_explicit_operations_bypass_legacy_parsing_and_fresh_clears() {
        for body in [
            json!({"verify_final":{"generation":1,"index":0,"replay":"{}"}}),
            json!({"quick_fleet":true}),
            json!({"quick_fleet":{"verify_final":false}}),
            json!({"strategy":"quick","quick_fleet":{"verify_final":{}}}),
            json!({"quick_fleet":{"score":[]}}),
        ] {
            assert!(operation(&body).is_none(), "{body}");
        }
        let legacy_only = json!({"weapon":"__no_such_weapon__","quick_fleet":{"verify_final":{}}});
        let legacy = crate::route(PATH, &legacy_only).unwrap();
        assert_eq!(legacy["ok"], false);
        assert_eq!(call(legacy_only), legacy);
        let verify_op = |generation, index, replay| {
            call(json!({"quick_fleet":{"verify_final":{"generation":generation,"index":index,"replay":replay}}}))
        };
        for generation in [json!(0), json!(-1), json!(1.0), json!("1"), json!(4294967296u64)] {
            assert_eq!(verify_op(generation, json!(0), json!("{}")), err_json("invalid finalist generation"));
        }
        for index in [json!(-1), json!(1.0), json!("1"), json!(4294967296u64)] {
            assert_eq!(verify_op(json!(1), index, json!("{}")), err_json("invalid finalist replay or index"));
        }
        assert_eq!(verify_op(json!(1), json!(0), json!("broken")), err_json("invalid finalist replay or index"));
        assert_eq!(call(json!({"quick_fleet":{"verify_final":{},"finish_finals":{}}})), err_json("invalid finalist operation"));
        let id = pending();
        let abandon = json!({"quick_fleet":{"finish_finals":{"generation":id,"receipts":[]}}});
        assert_eq!(call(abandon), err_json("invalid or incomplete finalist receipts"));
        assert_eq!(finalize(id, json!([])), err_json("stale finalist round"));
        let id = pending();
        let invalid_fresh = json!({"weapon":"__no_such_weapon__","strategy":"quick","quick_fleet":{"lead":true,"fresh":true}});
        assert_eq!(call(invalid_fresh)["ok"], false);
        assert_eq!(finalize(id, json!([])), err_json("stale finalist round"));
    }

    #[test]
    fn real_quick_finalists_match_the_serial_report_exactly() {
        let starts: Vec<_> = ["serration", "point_strike"].into_iter().map(|id| json!({
            "slots":[id], "evolutions":[], "arcane":["none"], "arcane_rank":[null],
            "fixed":[{"kind":"mods","idx":0,"placement":"slot"}]
        })).collect();
        let mut request = json!({
            "weapon":"braton", "enemy":"corrupted_heavy_gunner", "level":100, "duration":1,
            "metric":"dps", "infinite_ammo":true, "headshot_pct":0, "seed":0x5eed,
            "strategy":"quick", "build_size":1, "build_min":1, "candidate_runs":2, "runs":4,
            "finalists":2, "screen_ratio":0, "mods":{"serration":"search","point_strike":"search"},
            "arcanes":{"none":"fixed"}, "every_rank":{"mods":[],"arcanes":[]},
            "limits":{"mods":1,"exilus":false,"arcane_seats":[false]}, "starts":starts
        });

        let mut lead = |split, text| {
            let through = |body: Value| if text { call(body) } else { crate::route(PATH, &body).unwrap() };
            let mut scores = json!([]);
            for step in 0..30 {
                request["quick_fleet"] = json!({"lead":true,"fresh":step==0,"scores":scores,"split_finals":split});
                let out = through(request.clone());
                assert_ne!(out["ok"], false, "{out}");
                let Some(pending) = out.get("pending") else { return out };
                request["quick_fleet"] = json!({"score":pending});
                let scored = through(request.clone());
                assert_ne!(scored["ok"], false, "{scored}");
                scores = scored["scores"].clone();
            }
            panic!("quick leader did not settle");
        };
        let serial = lead(false, true);
        assert_eq!(lead(true, false).to_string(), serial.to_string());
        let fanout = lead(true, true);
        assert_eq!(fanout["runs"], 4);
        let id = uint(&fanout["generation"]).unwrap();
        let verify = fanout["verify"].as_array().unwrap();
        assert_eq!(verify.len(), 2);
        let receipts: Vec<_> = verify.iter().enumerate().rev().map(|(index, replay)| {
            let body = json!({"quick_fleet":{"verify_final":{"generation":id,"index":index,"replay":replay}}});
            let receipt = std::thread::spawn(move || call(body)).join().unwrap();
            assert_eq!(receipt["ok"], true, "{receipt}");
            assert!(serde_json::from_str::<Value>(receipt["receipt"].as_str().unwrap()).unwrap()[2]["Measured"].is_array());
            receipt["receipt"].clone()
        }).collect();
        assert_eq!(finalize(id, json!(receipts)).to_string(), serial.to_string());
        assert_eq!(finalize(id, json!(receipts)), err_json("stale finalist round"));
    }
}
