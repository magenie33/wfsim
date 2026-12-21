use super::*;
use crate::build::loadout::resolve_for;
use crate::model::{IndirectStat, ModDef, StackPolicy};

fn equipped(weapon: &str, id: &str) -> ModDef {
    crate::data::mods::pool_for_weapon(weapon).into_iter()
        .find(|m| m.id == id).unwrap_or_else(|| panic!("{weapon} must admit {id}"))
}

#[test]
fn grounded_proton_jet_counts_toward_the_set_without_crit() {
    let base = WeaponBase::from_data("braton", false, &[]);
    let jet = equipped("braton", "proton_jet");
    assert!(jet.out_of_scope);
    let t = crate::data::tenno::default_tenno();
    let bare = resolve_for(&base, &[], StackPolicy::Emergent, t);
    let fitted = resolve_for(&base, &[&jet], StackPolicy::Emergent, t);
    assert_eq!(fitted.crit_chance, bare.crit_chance);
    assert_eq!(crate::data::mod_sets::count_set("proton", &[&jet], t, false), 1);
}

#[test]
fn sliding_controls_accuracy_and_recoil() {
    for (weapon, id) in [("braton", "gun_glide"), ("hek", "double_barrel_drift")] {
        let base = WeaponBase::from_data(weapon, false, &[]);
        let card = equipped(weapon, id);
        let mut t = crate::data::tenno::default_tenno().clone();
        for sliding in [false, true] {
            t.state.sliding = sliding;
            let panel = resolve_for(&base, &[&card], StackPolicy::Emergent, &t);
            for (stat, value) in [(IndirectStat::Recoil, -0.2), (IndirectStat::Accuracy, 0.2)] {
                let actual = panel.indirect.iter().find(|(s, _)| *s == stat).map_or(0.0, |x| x.1);
                assert_eq!(actual, if sliding { value } else { 0.0 }, "{id} {stat:?}");
            }
        }
    }
}

#[test]
fn exclusive_mod_slots_and_forms() {
    assert!(equipped("paris_prime", "bhisaj_bal").exilus);
    for weapon in ["ferrox", "ferrox_thrown"] {
        equipped(weapon, "adhesive_blast");
    }
    assert_eq!(equipped("argonak", "amalgam_argonak_metal_auger").polarity, Polarity::Naramon);
    assert_eq!(equipped("javlok", "amalgam_javlok_magazine_warp").polarity, Polarity::Naramon);
}

#[test]
fn primary_innate_and_exilus_slots() {
    use Polarity::{Madurai, Naramon};
    for (id, slots, exilus) in [
        ("alternox_prime", &[Naramon, Madurai, Madurai][..], Madurai),
        ("enkaus", &[Madurai], Naramon),
        ("javlok", &[Madurai, Madurai], Madurai),
        ("nunchasa", &[Madurai, Madurai], Naramon),
        ("vondar", &[Naramon], Madurai),
    ] {
        assert_eq!(innate_slots(id).into_iter().flatten().collect::<Vec<_>>(), slots, "{id}");
        assert_eq!(exilus_polarity(id), Some(exilus), "{id}");
    }
}

#[test]
fn primary_form_damage_magazine_and_falloff() {
    let radial = spec("gorgon_incarnon").unwrap().attack.radial.as_ref().unwrap();
    assert_eq!(radial.damage["heat"], 725.0);
    assert_eq!(kitguns::chamber("rattleguts_primary").unwrap().magazine["high"], 67.0);
    let falloff = spec("kuva_zarr_barrage").unwrap().attack.falloff.as_ref().unwrap();
    assert_eq!((falloff.start_m, falloff.end_m), (19.0, 37.0));
}
