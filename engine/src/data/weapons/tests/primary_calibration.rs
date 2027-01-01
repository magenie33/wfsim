use super::*;

#[test]
fn primary_forms_load_with_valid_fire_rates_and_resources() {
    let primaries: Vec<_> = all().iter().filter(|s| s.weapon_type.as_str() == "primary").collect();
    assert!(primaries.len() >= 300);
    for s in primaries {
        assert!(s.attack.fire_rate > 0.0 && s.attack.fire_rate.is_finite(), "{}", s.id);
        if let Some(crate::model::SustainedFireRate::Native(native)) = s.attack.sustained_fire_rate.as_deref().copied() {
            let (start, end, span) = crate::model::SustainedFireRate::Native(native).display_span();
            assert!(
                start > 0.0 && end > 0.0 && (native.ReverseFireRateAtten || end >= start) && span > 0.0,
                "{}",
                s.id
            );
        }
    }
}

#[test]
fn charge_only_refire_and_looped_reload_reach_the_combat_model() {
    use crate::model::ChargeCadence;
    for (id, draw) in [("lanka", 1.0), ("lanka_uncharged", 0.333333)] {
        let p = base_panel(id, false);
        assert_eq!(p.charge_cadence, ChargeCadence::DrawOnly);
        assert!((p.charge_seconds.unwrap() - draw).abs() < 1e-6, "{id}");
    }
    for (id, parts) in [("strun_prime", (0.4, 0.4, 0.2)), ("corinth", (0.8, 0.22, 0.4)),
        ("kuva_zarr", (0.5, 0.75, 0.55))] {
        let p = base_panel(id, false);
        assert_eq!(p.by_round_reload, Some(parts), "{id}: reload loop reaches scheduling");
    }
    let p = base_panel("flux_rifle", false);
    assert_eq!(p.battery.unwrap().delay_empty_seconds, 0.5);
    assert_eq!(p.base_reload, 1.75);
}

#[test]
fn central_beam_multi_tendril_forms_declare_has_central_beam() {
    assert!(spec("phantasma").unwrap().attack.has_central_beam);
    assert!(spec("phantasma_prime").unwrap().attack.has_central_beam);
    assert!(!spec("torid_incarnon").unwrap().attack.has_central_beam);
}
