use crate::build::loadout::resolve;
use crate::data::weapons::kitguns::{self, Assembly};
use crate::model::{StackPolicy, WeaponBase};

#[test]
fn golden_m132_vermisplicer_status_is_shared_by_five_tendrils() {
    let reading: serde_json::Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"), "/../tests/golden/M132-vermisplicer-secondary-status.json"
    ))).unwrap();
    let id = reading["weapon"].as_str().unwrap();
    let per_tendril = reading["per_tendril_status_chance"].as_f64().unwrap();
    let combined = reading["combined_status_chance"].as_f64().unwrap();
    let count = reading["tendrils"].as_f64().unwrap();
    for loader in ["flutterfire", "ramflare"] {
        for grip in kitguns::grips().iter().filter(|g| g.slot == "secondary") {
            let assembly = Assembly { chamber: "vermisplicer".into(),
                grip: grip.id.clone(), loader: loader.into() };
            let base = WeaponBase::from_data_assembled(id, false, &[], Some(&assembly.into()));
            let panel = resolve(&base, &[], StackPolicy::Emergent);
            assert_eq!(panel.multishot, count);
            assert!((base.base_status_chance - per_tendril).abs() < 1e-12);
            assert!((base.base_status_chance * count - combined).abs() < 1e-12);
            assert_eq!(panel.status_chance, f64::from(per_tendril as f32), "{loader}/{}", grip.id);
        }
    }
}

#[test]
fn kitgun_status_mods_scale_per_tendril_status_chance() {
    let assembly = Assembly { chamber: "vermisplicer".into(),
        grip: "haymaker".into(), loader: "ramflare".into() };
    let base = WeaponBase::from_data_assembled("vermisplicer_secondary", false,
        &[], Some(&assembly.into()));
    let pool = crate::data::mods::pool_for_build("vermisplicer_secondary", &[]);
    let cards: Vec<_> = ["sure_shot", "barrel_diffusion"].iter()
        .map(|id| pool.iter().find(|m| m.id == *id).unwrap()).collect();
    let panel = resolve(&base, &cards, StackPolicy::Emergent);
    assert!((panel.multishot - 11.0).abs() < 1e-12);
    assert_eq!(panel.status_chance, f64::from(0.078_f32 * (1.0_f32 + 0.9_f32)));
}

#[test]
fn every_beam_assembly_distributes_loader_status_across_tendrils() {
    let beam_chambers = ["gaze_primary", "gaze_secondary", "vermisplicer_primary", "vermisplicer_secondary"];
    let mut checked = 0;
    for id in beam_chambers {
        let chamber = kitguns::chamber(id).unwrap();
        let count = chamber.multishot;
        assert!(count >= 1.0, "{id}");
        for loader in kitguns::loaders() {
            let mut combined_for_loader: Option<f64> = None;
            for grip in kitguns::grips().iter().filter(|g| g.slot == chamber.slot) {
                let assembly = Assembly { chamber: chamber.chamber.clone(),
                    grip: grip.id.clone(), loader: loader.id.clone() };
                let base = WeaponBase::from_data_assembled(id, false, &[], Some(&assembly.into()));
                let combined = base.base_status_chance * count;
                assert!(combined > 0.0 && combined <= 1.0, "{id}/{}/{}", loader.id, grip.id);
                if let Some(prev) = combined_for_loader {
                    assert!((combined - prev).abs() < 1e-9, "{id}/{}/{}", loader.id, grip.id);
                } else {
                    combined_for_loader = Some(combined);
                }
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 400, "four beam chambers, twenty loaders, five grips");
}
