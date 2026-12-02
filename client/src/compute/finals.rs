// SPDX-License-Identifier: AGPL-3.0-or-later
use crate::{budget::Budget, state::Result};
use serde_json::{json, Value};
use std::{sync::atomic::Ordering, thread};

pub(super) fn complete(
    budget: &Budget,
    response: &Value,
    spent: &mut f64,
    call: impl Fn(&Value) -> Result<Value> + Sync,
) -> Result<Value> {
    let generation = u32_field(response, "generation")
        .filter(|&generation| generation != 0)
        .ok_or("invalid finalist generation")?;
    let result = measure(budget, response, generation, spent, &call);
    if result.is_err() {
        // An empty finish consumes the matching round even after cancellation.
        let _ = call(&finish_request(generation, &[]));
    }
    result
}

fn measure(
    budget: &Budget,
    response: &Value,
    generation: u32,
    spent: &mut f64,
    call: &(impl Fn(&Value) -> Result<Value> + Sync),
) -> Result<Value> {
    u32_field(response, "runs")
        .filter(|&runs| runs > 0)
        .ok_or("invalid finalist run count")?;
    let replays = response["verify"]
        .as_array()
        .filter(|replays| !replays.is_empty())
        .ok_or("missing finalist replays")?
        .iter()
        .map(|replay| {
            replay
                .as_str()
                .filter(|s| !s.is_empty())
                .ok_or("invalid finalist replay")
        })
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let total = replays.len();
    let order =
        dispatch_order(&response["order"], total).ok_or("invalid finalist dispatch order")?;
    let mut receipts = vec![String::new(); total];
    let mut next = 0;
    while next < total {
        check_cancelled(budget)?;
        let end = next + budget.lanes().min(total - next);
        let results = thread::scope(|scope| {
            let handles: Vec<_> = order[next..end].iter().map(|&index| {
                let replay = replays[index];
                scope.spawn(move || {
                    budget.call(|| call(&json!({
                        "quick_fleet":{"verify_final":{"generation":generation,"index":index,"replay":replay}}
                    })))
                })
            }).collect();
            handles
                .into_iter()
                .map(|handle| {
                    handle
                        .join()
                        .unwrap_or_else(|_| Err("finalist lane panicked".into()))
                })
                .collect::<Vec<_>>()
        });
        for (&index, result) in order[next..end].iter().zip(results) {
            let (response, ms) = result?;
            receipts[index] = response["receipt"]
                .as_str()
                .filter(|s| !s.is_empty())
                .ok_or("missing finalist receipt")?
                .to_owned();
            *spent += ms;
        }
        next = end;
    }

    // The pending finalist round belongs to the thread that made the leader call.
    let (report, ms) = budget.call(|| call(&finish_request(generation, &receipts)))?;
    *spent += ms;
    check_cancelled(budget)?;
    if report.get("pending").is_some() || report.get("verify").is_some() {
        return Err("expected a finished finalist report".into());
    }
    Ok(report)
}

fn finish_request(generation: u32, receipts: &[String]) -> Value {
    json!({"quick_fleet":{"finish_finals":{"generation":generation,"receipts":receipts}}})
}

fn u32_field(response: &Value, field: &str) -> Option<u32> {
    response[field].as_u64().and_then(|n| u32::try_from(n).ok())
}

fn check_cancelled(budget: &Budget) -> Result<()> {
    if budget.cancelled.load(Ordering::Relaxed) {
        return Err("computation cancelled".into());
    }
    Ok(())
}

fn dispatch_order(order: &Value, total: usize) -> Option<Vec<usize>> {
    let order = order.as_array().filter(|order| order.len() == total)?;
    let mut seen = vec![false; total];
    let mut indices = Vec::with_capacity(total);
    for value in order {
        let index = usize::try_from(value.as_u64()?).ok()?;
        if std::mem::replace(seen.get_mut(index)?, true) {
            return None;
        }
        indices.push(index);
    }
    Some(indices)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    fn round() -> Value {
        json!({"verify":["zero","one","two","three"],"generation":7,"runs":32,"order":[2,0,3,1]})
    }

    #[test]
    fn invalid_generations_never_call_the_engine() {
        for value in [
            Value::Null,
            json!(0),
            json!(1.5),
            json!(u64::from(u32::MAX) + 1),
        ] {
            let mut response = round();
            response["generation"] = value;
            let result = complete(&Budget::new(2), &response, &mut 0.0, |_| {
                panic!("invalid generation reached the engine")
            });
            assert_eq!(
                result.unwrap_err().to_string(),
                "invalid finalist generation"
            );
        }
    }

    #[test]
    fn malformed_rounds_only_call_cleanup() {
        for (field, value) in [
            ("order", Value::Null),
            ("order", json!([2, 0, 3])),
            ("order", json!([2, 0, 3, 3])),
            ("order", json!([2, 0, 3, 4])),
            ("order", json!([2, 0, 3, 1.5])),
            ("runs", json!(0)),
            ("verify", json!([{}])),
        ] {
            let mut response = round();
            response[field] = value;
            let calls = Mutex::new(Vec::new());
            let result = complete(&Budget::new(2), &response, &mut 0.0, |body| {
                calls.lock().unwrap().push(body.clone());
                Err("cleanup failed".into())
            });
            assert_eq!(
                result.unwrap_err().to_string(),
                match field {
                    "runs" => "invalid finalist run count",
                    "verify" => "invalid finalist replay",
                    _ => "invalid finalist dispatch order",
                }
            );
            assert_eq!(calls.into_inner().unwrap(), [finish_request(7, &[])]);
        }
    }

    #[test]
    fn dispatch_uses_current_lanes_and_finishes_on_the_leader_in_original_order() -> Result<()> {
        let budget = Budget::new(2);
        budget.set(100.0);
        let seen = Mutex::new(Vec::new());
        let leader = thread::current().id();
        let response = round();
        let result = complete(&budget, &response, &mut 0.0, |body| {
            let fleet = &body["quick_fleet"];
            if let Some(verify) = fleet.get("verify_final") {
                assert_ne!(thread::current().id(), leader);
                let index = verify["index"].as_u64().unwrap() as usize;
                assert_eq!(verify["replay"], response["verify"][index]);
                assert_eq!(verify["generation"], 7);
                seen.lock().unwrap().push(index);
                if index == 2 {
                    budget.set(50.0);
                }
                return Ok(json!({"ok":true,"receipt":format!("r{index}")}));
            }
            assert_eq!(thread::current().id(), leader);
            assert_eq!(
                fleet["finish_finals"],
                json!({"generation":7,"receipts":["r0","r1","r2","r3"]})
            );
            Ok(json!({"final_work":98}))
        })?;
        let mut seen = seen.into_inner().unwrap();
        seen[..2].sort_unstable();
        assert_eq!(seen, [0, 2, 3, 1]);
        assert_eq!(result["final_work"], 98);
        Ok(())
    }

    #[test]
    fn cancellation_cleans_up_on_the_leader_without_budget() {
        let leader = thread::current().id();
        for cancelled_at_start in [true, false] {
            let budget = Budget::new(1);
            budget.set(if cancelled_at_start { 0.0 } else { 100.0 });
            budget
                .cancelled
                .store(cancelled_at_start, Ordering::Relaxed);
            let calls = Mutex::new(Vec::new());
            let result = complete(&budget, &round(), &mut 0.0, |body| {
                let cleanup = body == &finish_request(7, &[]);
                calls.lock().unwrap().push(cleanup);
                if cleanup {
                    assert_eq!(thread::current().id(), leader);
                    return Err("incomplete receipts".into());
                }
                assert_eq!(body["quick_fleet"]["verify_final"]["index"], 2);
                budget.cancelled.store(true, Ordering::Relaxed);
                Ok(json!({"ok":true,"receipt":"r2"}))
            });
            assert_eq!(result.unwrap_err().to_string(), "computation cancelled");
            let expected = if cancelled_at_start {
                vec![true]
            } else {
                vec![false, true]
            };
            assert_eq!(calls.into_inner().unwrap(), expected);
        }
    }

    #[test]
    fn lane_and_finish_errors_preserve_the_original_error_after_cleanup() {
        let budget = Budget::new(2);
        budget.set(100.0);
        let leader = thread::current().id();
        for expected in [
            "missing finalist receipt",
            "worker rejected replay",
            "stale finalist round",
        ] {
            let cleanup_count = Mutex::new(0);
            let result = complete(&budget, &round(), &mut 0.0, |body| {
                if body == &finish_request(7, &[]) {
                    assert_eq!(thread::current().id(), leader);
                    *cleanup_count.lock().unwrap() += 1;
                    return Err("cleanup failed".into());
                }
                if body["quick_fleet"]["finish_finals"].is_object() {
                    return Err("stale finalist round".into());
                }
                match expected {
                    "missing finalist receipt" => Ok(json!({"ok":true,"receipt":""})),
                    "worker rejected replay" => Err("worker rejected replay".into()),
                    _ => Ok(json!({"ok":true,"receipt":"opaque"})),
                }
            });
            assert_eq!(result.unwrap_err().to_string(), expected);
            assert_eq!(cleanup_count.into_inner().unwrap(), 1);
        }
    }
}
