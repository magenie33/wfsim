//! Stance timeline durations, input boundaries and attack events stay consistent.
#[test]
fn every_stance_timeline_has_valid_durations_and_event_ordering() {
    let mut checked = 0;
    for (_, text) in crate::data::files_under("mods/") {
        let source: serde_norway::Value = serde_norway::from_str(text).unwrap();
        let Some(combos) = source.get("combos").and_then(|v| v.as_mapping()) else { continue };
        let id = source["id"].as_str().unwrap();
        let m = crate::data::mods::classes().into_iter()
            .flat_map(crate::data::mods::class_pool).find(|m| m.id == id).unwrap();
        for (form, binding) in combos {
            if let Some(tree) = binding.get("tree").and_then(|v| v.as_str()) {
                assert_eq!(tree, source["internal_name"].as_str().unwrap(), "{id}: wrong stance tree");
                let context = binding["context"].as_str().unwrap();
                let expected_context = match form.as_str().unwrap() {
                    "neutral" => "CC_GROUND", "forward" => "CC_GROUND_BRANCH_A",
                    "block_forward" => "CC_GROUND_BRANCH_B", "block" => "CC_GROUND_BRANCH_C",
                    "heavy" => "CC_GROUND_HEAVY", "slide" => "CC_SLIDING", _ => panic!("unknown stance input"),
                };
                assert_eq!(context, expected_context, "{id}: wrong input context");
            } else if binding.get("inputs").is_none() {
                continue;
            }
            let script = m.stance.unwrap().iter().find(|(f, _)| *f == form.as_str().unwrap()).unwrap().1;
            assert!(!script.is_empty(), "{id}/{form:?}: empty stance script");
            let clock: f64 = script.iter().map(|h| h.delay_seconds).sum();
            let dealt: f64 = script.iter().map(|h| h.multiplier * f64::from(h.hits)).sum();
            assert!(clock > 0.0 && clock.is_finite(), "{id}/{form:?}: invalid duration {clock}");
            assert!(dealt > 0.0 && dealt.is_finite(), "{id}/{form:?}: invalid damage sum {dealt}");
            assert!(script.iter().filter(|h| h.ends_input()).count() >= 1, "{id}/{form:?}: missing input boundary");
            for h in script {
                let delay = h.hit_delay_seconds.unwrap();
                assert!(delay >= 0.0 && delay <= h.delay_seconds + 1e-9, "{id}/{form:?}: event outside step");
            }
            checked += 1;
        }
    }
    assert!(checked >= 303, "only {checked} stance modes were checked");
}
