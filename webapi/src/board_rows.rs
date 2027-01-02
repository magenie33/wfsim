// SPDX-License-Identifier: AGPL-3.0-or-later
//! The rows a build owes the board, said ONCE for every party that measures
//! one: `wfsim-intake` (what a submission becomes in the library), the scorer
//! (what a library record fights under each ruler) and the page, which runs
//! the same fights for a compute order (`/api/board/order`, `/api/board/runs`,
//! `/api/board/fold`, `/api/board/score`). A client that built its own request
//! would be measuring a second fight under the first one's name —
//! docs/BOARD.md §"Compute orders".

use serde::Deserialize;
use serde_json::{json, Value};
use wfsim_engine::board::builds::ValidBuild;
use wfsim_engine::fight::Shard;

use crate::weapon_options::board_assembly_of;
use crate::request::get_str;
use crate::simulate::{riven_request, simulate_merged_json, simulate_request, PreparedSimulation};

mod shard_value;

fn ids(rec: &Value, key: &str) -> Vec<String> {
    rec.get(key)
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).map(String::from).collect())
        .unwrap_or_default()
}

/// A CARD'S RANK IS NOT PART OF WHAT ARRIVES: every card is stored at max rank,
/// and intake's corner search asks the fight about the ones the every-rank list
/// names.
pub fn at_max_rank(id: &str) -> String {
    wfsim_engine::data::mods::split_rank(id).0.to_string()
}

/// A legal submitted build retains its declared ranks and riven rolls.
pub fn library_build(rec: &Value) -> Result<ValidBuild, String> {
    let mut record = rec.clone();
    let bonuses = ids(rec, "riven_pos");
    if let Some(raw) = rec.get("riven_rolls") {
        let rolls: Vec<f64> = raw.as_array().ok_or("riven rolls must be an array")?
            .iter().map(|v| v.as_f64().filter(|n| n.is_finite()).ok_or("invalid riven roll"))
            .collect::<Result<_, _>>()?;
        let malus = !get_str(rec, "riven_neg", "").is_empty();
        if rolls.len() != bonuses.len() + usize::from(malus) { return Err("riven roll count does not match its stats".into()); }
        let mut paired: Vec<_> = bonuses.iter().cloned().zip(rolls.iter().copied()).collect();
        paired.sort_by(|a,b| a.0.cmp(&b.0));
        record["riven_pos"] = json!(paired.iter().map(|p| &p.0).collect::<Vec<_>>());
        let mut sorted: Vec<_> = paired.iter().map(|p| p.1).collect();
        if malus { sorted.push(*rolls.last().unwrap()); }
        record["riven_rolls"] = json!(sorted);
    }
    let mut build = board_build(&record)?;
    if let Some(shape) = &build.riven {
        if build.riven_rolls.is_empty() { build.riven_rolls = wfsim_engine::build::rivens::default_rolls(shape); }
        let class = wfsim_engine::build::rivens::class_for_weapon(&build.weapon).ok_or("no riven class")?;
        let illegal = shape.at(class, &build.riven_rolls).illegal();
        if !illegal.is_empty() { return Err(illegal.join("; ")); }
    }
    Ok(build)
}

/// THE CANONICAL BUILD, as the library stores one.
///
/// WRITTEN FROM THE `ValidBuild` and not copied from the submission: the mod
/// order canonicalised to one representative per pairing, the evolution ladder
/// truncated to what the weapon has, the arcane list padded to its seats. A
/// record that kept the submitted spelling would key one way and simulate
/// another. `mode` does not survive: mods are equipped on the WEAPON and a mode
/// is how it is fired, so nothing about a build changes by being played
/// differently.
pub fn canonical_record(v: &ValidBuild) -> Value {
    let mut rec = json!({
        "weapon": v.weapon,
        "mods": v.mods,
        "evolutions": v.evolutions,
        "arcanes": v.arcanes,
    });
    let o = rec.as_object_mut().expect("object");
    if !v.valence.is_empty() {
        o.insert("valence".into(), json!(v.valence));
    }
    if let Some(x) = &v.exilus {
        o.insert("exilus".into(), json!(x));
    }
    if let Some(a) = &v.assembly {
        o.extend(a.parts().as_object().expect("parts object").clone());
    }
    if let Some(w) = &v.wielder {
        o.insert("wielder".into(), serde_json::to_value(w).unwrap_or(Value::Null));
    }
    if let Some(r) = &v.riven {
        o.insert("riven_pos".into(), json!(r.bonuses));
        if let Some(m) = &r.malus {
            o.insert("riven_neg".into(), json!(m));
        }
    }
    rec
}

/// …AND THE ROLLS THE RIVEN IS STORED WITH, bonuses first, then the malus —
/// the order `RivenShape::at` reads them back in.
pub fn with_rolls(mut rec: Value, rolls: &[f64]) -> Value {
    if let Some(o) = rec.as_object_mut() {
        o.insert("riven_rolls".into(), json!(rolls));
    }
    rec
}

/// WHAT A LIBRARY RECORD FIGHTS AS under one ruler — the board's door, not the
/// legality one: a row must be a COMPLETE build. `Err` is the scorer's printed
/// refusal.
pub fn scored_build(rec: &Value, bench_id: &str) -> Result<ValidBuild, String> {
    let v = board_build(rec)?;
    admitted(rec, bench_id, &v)?;
    Ok(v)
}

/// THE RULER-FREE HALF OF [`scored_build`]: the record read as a legal build,
/// its riven's rolls included. A caller crossing one record with every ruler
/// reads it once here and asks [`admitted`] per ruler.
pub fn board_build(rec: &Value) -> Result<ValidBuild, String> {
    let shape = {
        let bonuses = ids(rec, "riven_pos");
        (!bonuses.is_empty()).then(|| wfsim_engine::build::rivens::RivenShape {
            bonuses: {
                let mut b = bonuses;
                b.sort();
                b
            },
            malus: rec
                .get("riven_neg")
                .and_then(Value::as_str)
                .filter(|x| !x.is_empty())
                .map(String::from),
        })
    };
    let wielder: Option<wfsim_engine::data::warframes::Build> =
        rec.get("wielder").and_then(|x| serde_json::from_value(x.clone()).ok());
    let v = wfsim_engine::board::builds::validate_with(
        get_str(rec, "weapon", ""),
        &ids(rec, "mods"),
        &ids(rec, "evolutions"),
        &ids(rec, "arcanes"),
        get_str(rec, "valence", ""),
        shape.as_ref(),
        rec.get("exilus").and_then(Value::as_str).filter(|x| !x.is_empty()),
        board_assembly_of(rec).as_ref(),
    )?
    .with_wielder(wielder.as_ref())?;
    // …AND THE NUMBERS ITS RIVEN ROLLED, if the record names them. They are part
    // of the fight, so they are part of the identity every key is taken from.
    Ok(match rec.get("riven_rolls").and_then(Value::as_array) {
        Some(rolls) => v.with_riven_rolls(rolls.iter().filter_map(Value::as_f64).collect()),
        None => v,
    })
}

/// …AND THE RULER'S HALF: whether that build is the shape `bench_id` admits.
pub fn admitted(rec: &Value, bench_id: &str, v: &ValidBuild) -> Result<(), String> {
    wfsim_engine::board::builds::admit_for_board(bench_id, get_str(rec, "weapon", ""), v)
}

pub fn has_standard_riven(v: &ValidBuild) -> bool {
    v.riven.as_ref().is_none_or(|shape| {
        wfsim_engine::build::rivens::is_standard_roll(shape, &v.weapon, &v.riven_rolls)
    })
}

/// THE CARD A BUILD NAMES — its own rolls, or the god roll if it names none
/// (what the library held before intake resolved them, and what it would
/// resolve to today).
pub fn card_of(v: &ValidBuild, shape: &wfsim_engine::build::rivens::RivenShape) -> Vec<f64> {
    if !v.riven_rolls.is_empty() {
        return v.riven_rolls.clone();
    }
    let cls = wfsim_engine::build::rivens::class_for_weapon(&v.weapon).unwrap_or("");
    let g = wfsim_engine::build::rivens::god_roll(shape, cls);
    g.bonuses.iter().map(|b| b.roll).chain(g.malus.iter().map(|m| m.roll)).collect()
}

/// One fight per sustainable, supported input of this build, under one ruler.
pub fn row_requests(
    v: &ValidBuild,
    scenario: &Value,
) -> Vec<(wfsim_engine::data::weapons::WeaponPlayMode, Value)> {
    v.board_modes()
        .into_iter()
        .map(|played| {
            let mut req = simulate_request(scenario, v, played);
            if let Some(shape) = &v.riven {
                let cls = wfsim_engine::build::rivens::class_for_weapon(&v.weapon).unwrap_or("");
                let spec = shape.at(cls, &card_of(v, shape));
                if let Some(o) = req.as_object_mut() {
                    o.insert("rivens".into(), riven_request(&spec));
                }
            }
            (played, req)
        })
        .collect()
}

/// EVERY (RULER, MODE) A LIBRARY RECORD CAN BE SCORED ON — the rows a new
/// build owes, opened as compute orders the moment it arrives. A ruler that
/// refuses the build owes nothing, and so does an unsupported or unsustainable mode.
pub fn owed_rows(record: &Value) -> Vec<(String, String)> {
    let Ok(b) = board_build(record) else { return Vec::new() };
    let modes: Vec<String> = b.board_modes().iter()
        .map(|m| if m.id.is_empty() { "base" } else { m.id }.to_string()).collect();
    wfsim_engine::board::benchmarks::all()
        .iter()
        .filter(|bench| admitted(record, &bench.id, &b).is_ok())
        .flat_map(|bench| modes.iter().map(move |m| (bench.id.clone(), m.clone())))
        .collect()
}

/// FOLD RUNS `from..from+count` INTO `acc`, ONE RUN A PIECE.
///
/// A piece is one run because nothing else reproduces the number: a coarser
/// piece regroups the sums and moves the last bit of everything derived from
/// one. An `acc` carried between calls as text is the same accumulator, since
/// serde_json parses numbers exactly (`float_roundtrip`). `Err` is the shard
/// that would not parse.
pub fn fold_runs(
    req: &Value,
    acc: &mut Shard,
    from: u32,
    count: u32,
) -> Result<(), Value> {
    let range = from..from.saturating_add(count);
    if range.is_empty() {
        return Ok(());
    }
    let prepared = PreparedSimulation::cached(req)?;
    for k in range {
        merge_piece(acc, prepared.shard(k, 1, &mut |_, _| {})?)?;
    }
    Ok(())
}

fn merge_piece(acc: &mut Shard, shard: Shard) -> Result<(), Value> {
    if shard_value::lossless(&shard) {
        acc.merge(&shard);
    } else {
        // Preserve the old error payload (including nulls for non-finite fields).
        let piece = serde_json::to_value(shard)
            .map_err(|e| crate::request::err_json(format!("shard: {e}")))?;
        match Shard::deserialize(&piece) {
            Ok(s) => acc.merge(&s),
            Err(_) => return Err(piece),
        }
    }
    Ok(())
}

/// THE REPORT A FOLDED ACCUMULATOR MAKES — the scorer's `run_budgeted` ending.
pub fn measured(req: &Value, acc: &wfsim_engine::fight::Shard) -> Value {
    let shard = serde_json::to_value(acc).unwrap_or(Value::Null);
    simulate_merged_json(req, std::slice::from_ref(&shard))
}

/// THE ROW'S NUMBER IN THE RULER'S OWN UNITS. `score` off the wire is kill
/// PROGRESS over the whole engagement, so a `kpm` ruler turns it into a rate and
/// a `dps` one reads a different field entirely.
pub fn row_score(bench: &wfsim_engine::board::benchmarks::Benchmark, request: &Value, out: &Value) -> f64 {
    let metric = bench.metric();
    let duration = request.get("duration").and_then(Value::as_f64).unwrap_or(300.0);
    metric.of(out.get(metric.field).and_then(Value::as_f64).unwrap_or(0.0), duration)
}

fn bench_named(id: &str) -> Option<&'static wfsim_engine::board::benchmarks::Benchmark> {
    wfsim_engine::board::benchmarks::all().iter().find(|b| b.id == id)
}

/// `/api/board/order` — `{record, ruler, mode}` → `{request}`: the fight a
/// compute order names, read off its LIBRARY record exactly as the scorer reads
/// one (`scored_build`, `row_requests`) — a riven's rolls included.
pub fn board_order_json(v: &Value) -> Value {
    let record = v.get("record").cloned().unwrap_or(Value::Null);
    let ruler = get_str(v, "ruler", "");
    let mode = get_str(v, "mode", "");
    let Some(bench) = bench_named(ruler) else {
        return crate::request::err_json("unknown ruler");
    };
    let b = match scored_build(&record, ruler) {
        Ok(b) => b,
        Err(e) => return crate::request::err_json(e),
    };
    let scenario = serde_json::to_value(&bench.scenario).unwrap_or(Value::Null);
    match row_requests(&b, &scenario)
        .into_iter()
        .find(|(p, _)| (if p.id.is_empty() { "base" } else { p.id }) == mode)
    {
        Some((_, req)) => {
            let mut out=json!({ "ok":true,"request":req,"identity":wfsim_engine::board::builds::build_id(&b) });
            if let Some(actual)=v.get("observation") {
                out["matches_observation"]=crate::board_flow::observation(&record,Some(&json!({
                    "ruler":ruler,"mode":mode,"request":actual
                })))["valid"].clone();
            }
            out
        },
        None => crate::request::err_json("this build has no supported sustainable input for that mode"),
    }
}

/// `/api/board/runs` — `{request, from, count}` → `{shards}`: runs
/// `from..from+count`, ONE SHARD A RUN and none of them merged, so a row's runs
/// can be fought on every lane at once and still fold in the scorer's order.
pub fn board_runs_json(v: &Value) -> Value {
    let req = v.get("request").unwrap_or(&Value::Null);
    let from = v.get("from").and_then(Value::as_u64).unwrap_or(0) as u32;
    let count = v.get("count").and_then(Value::as_u64).unwrap_or(0) as u32;
    let range = from..from.saturating_add(count);
    if range.is_empty() {
        return json!({ "ok": true, "shards": [] });
    }
    let prepared = match PreparedSimulation::cached(req) {
        Ok(p) => p,
        Err(e) => return e,
    };
    let mut shards = Vec::with_capacity((range.end - range.start) as usize);
    for k in range {
        let shard = match prepared.shard(k, 1, &mut |_, _| {}) {
            Ok(s) => s,
            Err(e) => return e,
        };
        let ok = shard_value::lossless(&shard);
        let piece = match serde_json::to_value(&shard) {
            Ok(val) => val,
            Err(e) => return crate::request::err_json(format!("shard: {e}")),
        };
        if !ok && Shard::deserialize(&piece).is_err() {
            return piece;
        }
        shards.push(piece);
    }
    Value::Object(serde_json::Map::from_iter([
        ("ok".into(), Value::Bool(true)),
        ("shards".into(), Value::Array(shards)),
    ]))
}

/// `/api/board/fold` — `{request, from, count, acc?}` → `{acc}`. The page
/// carries `acc` between calls so a long row yields to the reader between
/// pieces and still folds exactly as the scorer does. With `pieces` — the
/// `/api/board/runs` shards of the runs after `acc`, IN RUN ORDER — it merges
/// those instead of fighting: the same merges in the same order, so the same bits.
pub fn board_fold_json(v: &Value) -> Value {
    let mut acc: Shard = match v.get("acc") {
        None | Some(Value::Null) => Default::default(),
        Some(a) => match Shard::deserialize(a) {
            Ok(s) => s,
            Err(e) => return crate::request::err_json(format!("acc: {e}")),
        },
    };
    if let Some(pieces) = v.get("pieces").and_then(Value::as_array) {
        for p in pieces {
            match Shard::deserialize(p) {
                Ok(s) => acc.merge(&s),
                Err(e) => return crate::request::err_json(format!("piece: {e}")),
            }
        }
        return json!({ "ok": true, "acc": acc });
    }
    let req = v.get("request").unwrap_or(&Value::Null);
    let from = v.get("from").and_then(Value::as_u64).unwrap_or(0) as u32;
    let count = v.get("count").and_then(Value::as_u64).unwrap_or(0) as u32;
    if let Err(piece) = fold_runs(req, &mut acc, from, count) {
        return piece;
    }
    json!({ "ok": true, "acc": acc })
}

/// `/api/board/score` — `{ruler, request, acc}` → `{score, metric, work, counts}`, the
/// scorer's own ending: the report, then the ruler's metric — and the WORK the
/// fold held (`Shard::work`), which a compute order's clients must agree on
/// beside the score (docs/BOARD.md §"Contribution").
pub fn board_score_json(v: &Value) -> Value {
    let req = v.get("request").unwrap_or(&Value::Null);
    let metric = if let Some(metric)=req.get("metric").and_then(Value::as_str).and_then(wfsim_engine::rules::metrics::get) {
        metric
    } else if let Some(bench)=bench_named(get_str(v,"ruler","")) { bench.metric() }
    else {return crate::request::err_json("unknown score metric");};
    let duration=req.get("duration").and_then(Value::as_f64).unwrap_or(300.0);
    let acc = match Shard::deserialize(v.get("acc").unwrap_or(&Value::Null)) {
        Ok(s) => s,
        Err(e) => return crate::request::err_json(format!("acc: {e}")),
    };
    let raw = match board_score_field(req, &acc, metric.field) {
        Ok(raw) => raw,
        Err(e) => return e,
    };
    // …AND THE COUNTS THE WORK WAS WEIGHED FROM, which the fact factory keeps
    // beside the answer to fit what a point is worth (never credited).
    let counts: serde_json::Map<String, Value> =
        wfsim_engine::fight::WORK_COUNTERS.iter().zip(acc.work_counts()).map(|(k, n)| ((*k).to_string(), json!(n))).collect();
    let mut counts = counts;
    counts.insert("gas".to_string(), json!(acc.gas));
    json!({ "ok": true, "score": metric.of(raw, duration), "metric": metric.id, "work": acc.work(), "counts": counts })
}

fn board_score_field(req: &Value, acc: &Shard, field: &str) -> Result<f64, Value> {
    let mean = match field {
        "score" => Some(acc.ranking().mean_kill_progress),
        "dps" => Some(acc.ranking().mean_effective_damage),
        _ => None,
    };
    // The full report first adds the accumulator to an empty shard. Its +0.0
    // can change a negative zero, so leave that case on the report path.
    if let Some(mean) = mean.filter(|m| m.to_bits() != (-0.0_f64).to_bits()) {
        let prepared = PreparedSimulation::cached(req)?;
        let raw = if field == "dps" { prepared.effective_dps(mean) } else { mean };
        return Ok(Value::from(raw).as_f64().unwrap_or(0.0));
    }
    let out = measured(req, acc);
    if out.get("ok").and_then(Value::as_bool).unwrap_or(false) {
        Ok(out.get(field).and_then(Value::as_f64).unwrap_or(0.0))
    } else {
        Err(out)
    }
}

/// Authoritative weapon traits, sustainable modes and benchmark admission rules
/// exported for the worker's declarative board order planner.
pub fn board_order_catalog_json() -> Value {
    use wfsim_engine::board::benchmarks::BuildRequirement as R;
    use wfsim_engine::data::weapons::ShotType;

    let mut stance_mods = std::collections::BTreeSet::new();
    let weapons: Vec<Value> = crate::registry::weapons()
        .iter()
        .map(|w| {
            for m in wfsim_engine::data::mods::pool_for_weapon(&w.id) {
                if m.stance.is_some() {
                    stance_mods.insert(m.id.to_string());
                }
            }
            let forms = wfsim_engine::data::weapons::forms_of(&w.id);
            let specs: Vec<_> = forms
                .iter()
                .filter_map(|f| wfsim_engine::data::weapons::spec(f.weapon_id))
                .collect();
            let is_beam = specs.iter().any(|s| {
                s.attack.trigger == "held" || s.attack.shot_type == Some(ShotType::Beam)
            });
            let is_aoe = specs.iter().any(|s| s.attack.radial.is_some());
            let group = crate::registry::evo_group(w);
            let evolution_tiers = wfsim_engine::data::evolutions::tier_count(group);
            let is_incarnon = evolution_tiers > 0
                || forms.iter().any(|f| f.kind == wfsim_engine::model::FormKind::Incarnon);
            let valence = wfsim_engine::data::weapons::valence_of(&w.id);
            let is_adversary = valence.is_some();
            let lacks_semi_auto_tag = wfsim_engine::data::weapons::spec(&w.id)
                .is_some_and(|s| s.lacks_semi_auto_tag);
            let arcane_seats = wfsim_engine::data::weapons::arcane_pools(&w.id).len();
            let board_calibrated = wfsim_engine::data::weapons::spec(&w.id)
                .is_none_or(|s| s.attack.refire.assumed_interval().is_none());
            let modes: Vec<&str> = wfsim_engine::data::weapons::play_modes(&w.id)
                .iter()
                .filter(|m| m.sustainable)
                .map(|m| m.id)
                .collect();
            let mut tags = Vec::new();
            if is_beam {
                tags.push("beam");
            }
            if w.continuous {
                tags.push("continuous");
            }
            if is_incarnon {
                tags.push("incarnon");
            }
            if is_adversary {
                tags.push("adversary");
            }
            if is_aoe {
                tags.push("aoe");
            }
            let mut entry = serde_json::Map::new();
            entry.insert("id".into(), json!(w.id));
            entry.insert("name".into(), json!(w.name));
            entry.insert(
                "weapon_class".into(),
                json!(wfsim_engine::build::scenario::class_of(&w.id)),
            );
            entry.insert("tags".into(), json!(tags));
            entry.insert("modes".into(), json!(modes));
            entry.insert("evolution_tiers".into(), json!(evolution_tiers));
            entry.insert("arcane_seats".into(), json!(arcane_seats));
            entry.insert("board_calibrated".into(), json!(board_calibrated));
            if let Some(v) = valence {
                entry.insert("valence_elements".into(), json!(v.elements));
            }
            if lacks_semi_auto_tag {
                entry.insert("lacks_semi_auto_tag".into(), json!(true));
            }
            Value::Object(entry)
        })
        .collect();

    let rulers: Vec<Value> = wfsim_engine::board::benchmarks::all()
        .iter()
        .map(|b| {
            json!({
                "id": b.id,
                "name": b.name,
                "base": b.base,
                "cell": b.cell,
                "primary": b.primary,
                "allows_exilus": R::allows_exilus(&b.build.exilus),
                "requires_full_mods": R::requires_full(&b.build.mods),
                "requires_full_evolutions": R::requires_full(&b.build.evolutions),
                "requires_full_arcanes": R::requires_full(&b.build.arcanes),
            })
        })
        .collect();

    json!({
        "main_slots": wfsim_engine::board::builds::MAIN_SLOTS,
        "rulers": rulers,
        "stance_mods": stance_mods.into_iter().collect::<Vec<_>>(),
        "weapons": weapons,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_fold_matches_the_legacy_fold_and_public_score() {
        let request = json!({"weapon":"strun", "mods":["point_blank"], "duration":2.5,
            "runs":5, "seed":382194, "metric":"dps", "run_series":true});
        let pieces = board_runs_json(&json!({"request":request,"from":0,"count":5}));
        assert_eq!(pieces["ok"], true, "{pieces}");
        let mut legacy = Shard::default();
        for piece in pieces["shards"].as_array().unwrap() {
            let shard: Shard = serde_json::from_value(piece.clone()).unwrap();
            assert!(shard_value::lossless(&shard), "ordinary runs must take the fast path");
            legacy.merge(&shard);
        }
        let first = board_fold_json(&json!({"request":request,"from":0,"count":2}));
        let first: Value = serde_json::from_str(&first.to_string()).unwrap();
        let folded = board_fold_json(&json!({"request":request,"from":2,"count":3,"acc":first["acc"]}));
        let expected = serde_json::to_string(&serde_json::to_value(&legacy).unwrap()).unwrap();
        assert_eq!(folded["acc"].to_string(), expected);
        let carried = board_fold_json(&json!({"request":request,"pieces":pieces["shards"]}));
        assert_eq!(carried["acc"].to_string(), expected);
        let score = |acc| board_score_json(&json!({"request":request,"acc":acc}));
        let actual = score(folded["acc"].clone());
        assert_eq!(actual["ok"], true, "{actual}");
        assert_eq!(actual.to_string(), score(serde_json::to_value(&legacy).unwrap()).to_string());
        assert_eq!(actual["work"].as_u64(), Some(legacy.work()));
    }

    #[test]
    fn a_non_finite_shard_returns_the_original_failure_payload() {
        // An empty shard contains the +/-infinity min/max sentinels.
        let shard = Shard::default();
        let expected = serde_json::to_value(&shard).unwrap();
        assert!(serde_json::from_value::<Shard>(expected.clone()).is_err());
        let mut acc = Shard::default();
        assert_eq!(merge_piece(&mut acc, shard).unwrap_err(), expected);
        assert_eq!(serde_json::to_value(acc).unwrap(), expected);
    }

    #[test]
    fn board_fold_respects_piece_order_and_keeps_exact_wire_integers() {
        let request = json!({"weapon":"strun", "duration":1.0, "seed":17});
        let runs = board_runs_json(&json!({"request":request,"from":0,"count":3}));
        let mut pieces = runs["shards"].as_array().unwrap().clone();
        let large = 1u64 << 53;
        for (piece, effective) in pieces.iter_mut().zip([large as f64, 1.0, 1.0]) {
            piece["gas"] = json!(large + 1);
            piece["effective"] = json!(effective);
        }
        let fold = |acc, pieces: &[Value]| -> Value {
            let body = json!({"request":request, "acc":acc, "pieces":pieces});
            serde_json::from_str(&crate::route_text("/api/board/fold", &body.to_string())).unwrap()
        };
        let first = fold(Value::Null, &pieces[..1]);
        let forward = fold(first["acc"].clone(), &pieces[1..]);
        let all = fold(Value::Null, &pieces);
        assert_eq!(forward.to_string(), all.to_string());
        assert_eq!(forward["acc"]["gas"].as_u64(), Some(3 * (large + 1)));
        assert_eq!(forward["acc"]["effective"].as_f64(), Some(large as f64));
        pieces.reverse();
        let reverse = fold(Value::Null, &pieces);
        assert_eq!(reverse["acc"]["effective"].as_f64(), Some((large + 2) as f64));
        pieces[0]["effective"] = Value::Null;
        assert!(fold(Value::Null, &pieces)["error"].as_str().unwrap().starts_with("piece: "));
    }

    #[test]
    fn board_score_keeps_clamping_legacy_metrics_and_shard_errors() {
        let mut request = json!({"weapon":"strun", "duration":0.25, "seed":17});
        let folded = board_fold_json(&json!({"request":request,"from":0,"count":3}));
        let mut acc = folded["acc"].clone();
        let ruler = wfsim_engine::board::benchmarks::all().first().unwrap();
        let score = |request: &Value, acc: &Value| {
            board_score_json(&json!({"request":request, "acc":acc, "ruler":ruler.id}))
        };
        let check = |request: &Value, acc: &Value, metric: &wfsim_engine::rules::metrics::MetricDef| {
            let shard = Shard::deserialize(acc).unwrap();
            let legacy = measured(request, &shard);
            assert_eq!(legacy["ok"], true);
            let raw = legacy[metric.field].as_f64().unwrap_or(0.0);
            let duration = request["duration"].as_f64().unwrap_or(300.0);
            let actual = score(request, acc);
            assert_eq!(actual["ok"], true, "{actual}");
            assert_eq!(actual["metric"], metric.id);
            assert_eq!(actual["score"].to_string(), json!(metric.of(raw, duration)).to_string());
            assert_eq!(actual["work"].as_u64(), Some(shard.work()));
        };
        check(&request, &acc, ruler.metric());
        request["metric"] = json!("unknown_metric");
        assert_eq!(score(&request, &acc), measured(&request, &Shard::deserialize(&acc).unwrap()));
        assert_eq!(score(&request, &acc)["ok"], false);
        for (id, sum) in [("kpm", "kill_progress"), ("dps", "effective")] {
            let metric = wfsim_engine::rules::metrics::get(id).unwrap();
            request["metric"] = json!(id);
            for number in [3.75, -0.0, f64::from_bits(0x8000_0000_0000_0001)] {
                acc[sum] = json!(number);
                check(&request, &acc, metric);
            }
        }
        request.as_object_mut().unwrap().remove("duration");
        check(&request, &acc, wfsim_engine::rules::metrics::get("dps").unwrap());
        request["weapon"] = json!("not_a_weapon");
        acc["effective"] = json!(3.75);
        assert_eq!(score(&request, &acc), measured(&request, &Shard::deserialize(&acc).unwrap()));
        acc["effective"] = Value::Null;
        assert!(score(&request, &acc)["error"].as_str().unwrap().starts_with("acc: "));
    }

    #[test]
    fn board_order_catalog_matches_worker_module() {
        let catalog = board_order_catalog_json();
        let body = format!(
            "// SPDX-License-Identifier: AGPL-3.0-or-later\n// GENERATED by WFSIM_WRITE_BOARD_ORDER_CATALOG=1 cargo test -p wfsim-webapi board_order_catalog_matches_worker_module — never edit.\nexport const BOARD_ORDER_CATALOG = {};\n",
            serde_json::to_string(&catalog).unwrap()
        );
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../worker/board_order_catalog.js");
        if std::env::var("WFSIM_WRITE_BOARD_ORDER_CATALOG").as_deref() == Ok("1") {
            std::fs::write(&path, &body).unwrap();
        }
        let current = std::fs::read_to_string(&path).unwrap_or_default();
        assert_eq!(
            current, body,
            "worker/board_order_catalog.js is out of date; run WFSIM_WRITE_BOARD_ORDER_CATALOG=1 cargo test -p wfsim-webapi board_order_catalog_matches_worker_module"
        );
        let torid = catalog["weapons"]
            .as_array()
            .unwrap()
            .iter()
            .find(|w| w["id"] == "torid")
            .expect("torid in catalog");
        let tags: Vec<&str> = torid["tags"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert!(tags.contains(&"beam") && tags.contains(&"incarnon"), "{torid}");
    }
}
