/// Every stacking buff key in the catalog must have a parser.
#[test]
fn stacking_buff_keys_are_all_read() {
    use serde_norway::Value;
    let mut unread = Vec::new();
    for (path, text) in crate::data::files_under("mods/") {
        let Ok(doc) = serde_norway::from_str::<Value>(text) else { continue };
        for e in doc.get("effects").and_then(Value::as_sequence).into_iter().flatten() {
            if e.get("kind").and_then(Value::as_str) != Some("stacking_buff") {
                continue;
            }
            for k in e.as_mapping().into_iter().flat_map(|m| m.keys()).filter_map(Value::as_str) {
                if !crate::data::mods::parse::STACKING_BUFF_KEYS.contains(&k) {
                    unread.push(format!("{path}: {k}"));
                }
            }
        }
    }
    assert!(unread.is_empty(), "keys the parser never reads: {unread:?}");
}

#[test]
fn clip_delegation_is_one_stack_per_landed_shot_until_the_next_refill() {
    use crate::build::loadout::resolve;
    use crate::model::{BuffTrigger, ClearedBy, StackPolicy, WeaponBase};
    let pool = crate::data::mods::class_pool("shotgun");
    let cd = pool.iter().find(|m| m.id == "clip_delegation").expect("clip delegation");
    let base = WeaponBase::from_data("sobek", true, &[]);
    let panel = resolve(&base, &[cd], StackPolicy::Emergent);
    let buffs: Vec<_> = panel.stacking_buffs.iter().filter(|b| b.id == "clip_delegation").collect();
    assert_eq!(buffs.len(), 2, "status chance and multishot");
    for b in buffs {
        assert!(b.per_landed_shot && !b.per_shell);
        assert_eq!(b.lifetime(), crate::model::BuffLifetime::Magazine);
        assert_eq!(b.trigger, BuffTrigger::ReloadComplete, "{:?}", b.grant);
        assert_eq!(b.cleared_by, ClearedBy::MagazineRefilled, "{:?}", b.grant);
        assert!(b.duration.is_infinite(), "{:?}: a clock the card does not state", b.grant);
        assert_eq!(b.max_stacks, 15, "{:?}", b.grant);
        assert!((b.per_stack - 0.15).abs() < 1e-12, "{:?}: {}", b.grant, b.per_stack);
    }
}
