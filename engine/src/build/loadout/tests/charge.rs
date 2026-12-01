use super::*;

#[test]
fn a_magazine_mod_buys_the_phantasmas_charged_shot_more_damage() {
    let pool = crate::data::mods::pool_for_weapon("phantasma_prime_charged");
    let shot = |want: &[&str]| {
        let b = WeaponBase::from_data("phantasma_prime_charged", true, &[]);
        let multishot: Vec<_> = want
            .iter()
            .filter_map(|m| pool.iter().find(|d| d.id == *m))
            .collect();
        resolve(&b, &multishot, StackPolicy::Emergent)
    };
    let base = shot(&[]);
    assert_eq!(base.magazine_size, 11.0);
    assert!((base.charge_seconds.expect("a charge") - f64::from(11.0 * 0.090899996_f32)).abs() < 1e-9);
    assert!((base.ammo_cost - 11.0).abs() < 1e-9, "a full charge costs the magazine");
    assert!((base.damage.total() - 165.0).abs() < 1e-6);
    assert!((base.radial.as_ref().expect("the bomb").damage.total() - 803.0).abs() < 1e-6);

    // …AND A MAGAZINE MOD MOVES ALL THREE, in the same ratio.
    let big = shot(&["burdened_magazine"]);
    let k = big.magazine_size / base.magazine_size;
    assert!(k > 1.0, "the mod has to do something: {k}");
    assert!(crate::rules::upgrades::near_f32(big.charge_seconds.unwrap() / base.charge_seconds.unwrap(), k));
    assert!((big.ammo_cost / base.ammo_cost - k).abs() < 1e-9);
    assert!((big.damage.total() / base.damage.total() - k).abs() < 1e-6, "the direct hit");
    assert!(
        (big.radial.as_ref().unwrap().damage.total()
            / base.radial.as_ref().unwrap().damage.total()
            - k)
            .abs()
            < 1e-6,
        "the explosion"
    );
}

/// …AND NO OTHER WEAPON IS TOUCHED BY IT. The field is opt-in, so a charge
/// weapon that does not declare it keeps stating its own time and paying
/// its own price — a bow's draw is not a magazine.
#[test]
fn a_magazine_mod_does_not_move_an_ordinary_charge_weapon() {
    let pool = crate::data::mods::pool_for_weapon("cernos_prime");
    let shot = |want: &[&str]| {
        let b = WeaponBase::from_data("cernos_prime", true, &[]);
        let multishot: Vec<_> = want
            .iter()
            .filter_map(|m| pool.iter().find(|d| d.id == *m))
            .collect();
        resolve(&b, &multishot, StackPolicy::Emergent)
    };
    let a = shot(&[]);
    let b = shot(&["primed_fast_hands"]);
    assert_eq!(a.charge_seconds, b.charge_seconds);
    assert!((a.damage.total() - b.damage.total()).abs() < 1e-9);
}

/// AN EPITAPH NEVER RELOADS, in either form (M114): a shot draws from the
/// reserve, so the charged cycle is the draw plus the listed rate's interval
/// and the arsenal's 0.6 s reload is never paid.
#[test]
fn an_epitaph_has_no_magazine_and_pays_draw_then_rate() {
    for id in ["epitaph", "epitaph_uncharged", "epitaph_prime", "epitaph_prime_uncharged"] {
        let p = resolve(&WeaponBase::from_data(id, true, &[]), &[], StackPolicy::Emergent);
        assert!(p.no_magazine, "{id} reloads after every shot");
    }
    let p = resolve(&WeaponBase::from_data("epitaph", true, &[]), &[], StackPolicy::Emergent);
    assert_eq!(p.charge_cadence, crate::model::ChargeCadence::DrawThenRate);
    assert!(crate::rules::upgrades::near_f32(p.charge_seconds.expect("a draw"), 0.36));
}
