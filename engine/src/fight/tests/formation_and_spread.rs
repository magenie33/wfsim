// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;

/// A FORMATION TAKES MORE THAN A LONE TARGET, and the whole difference is
/// the chain — the end-to-end assertion that the layer, the mechanic and
/// the run loop are joined up. The Torid Incarnon is the roster's only
/// chaining beam, so it is the weapon this is asked of, over eight more
/// bodies at 3 m with the front row's middle one aimed at (MECHANICS §12).
/// THE DAMAGE METER ACCOUNTS FOR EVERY BODY.
///
/// `effective_damage`, the score and the DPS count the whole formation, so
/// a METER written on the aimed body's path alone reports 5304 of damage by
/// source against 15980 actually dealt — and a reader comparing the
/// headline with the breakdown correctly concludes one of them is invented.
///
/// Asserted as a SHARE rather than a number: the roll call records per-body
/// damage only once there is more than one body, so the two totals are
/// comparable only in a crowd.
#[test]
fn the_damage_meter_accounts_for_the_whole_formation() {
    let base = crate::model::WeaponBase::from_data("akarius", false, &[]);
    let refs: Vec<&crate::model::ModDef> = Vec::new();
    let panel = crate::build::loadout::resolve(&base, &refs, crate::model::StackPolicy::Emergent);
    let mut arena = crate::arena::Arena::training(3.0);
    arena.target_at = crate::rules::space::Vec2::new(0.0, 5.4);
    let at = |x: f64, y: f64| crate::formation::FoeSpec {
        id: String::new(),
        params: Foe::training_dummy(),
        body_parts: BodyPart::humanoid(),
        at: crate::rules::space::Vec2::new(x, y),
    };
    arena.others = vec![at(2.0, 5.2), at(-2.0, 5.2), at(0.0, 7.2)];
    let p = FightParams::from_panel(&panel, &arena, &crate::data::arcanes::ArcaneFx::none());
    let r = run_once(&p, &mut Rng::new(0x5EED));

    let bodies: f64 = r.taken.by_body().0.iter().sum();
    let meter = r.sources.direct + r.sources.radial + r.sources.field
        + r.sources.arcane_on_status + r.sources.extra_hit + r.sources.syndicate
        + r.sources.magnetic_break
        + r.sources.status.iter().sum::<f64>();
    assert!(bodies > 0.0, "the crowd took nothing at all");
    assert!(
        meter >= bodies * 0.95,
        "the meter must account for what the bodies took: {meter} against {bodies}"
    );
    // …and the EXPLOSION is where the crowd's damage is filed, not some
    // new row: one blast reaching four bodies is the radial part four
    // times over.
    assert!(
        r.sources.radial > r.sources.direct * 3.0,
        "radial {} against direct {}", r.sources.radial, r.sources.direct
    );
}

/// ONE NUMBERING, AND THE AIMED BODY IS IN IT.
///
/// Every mechanism that reaches a body reaches it by an INDEX, and four
/// things have to agree about what that index means: `FightParams::body`,
/// `Fight::bodies`, `RunResult::damage_by_body` and `Replay::tracked`. A
/// mechanism that reaches the wrong one of them deals its damage to another
/// body's armour and fails nothing else, so the agreement is asserted here
/// rather than left to each of them to keep.
///
/// SAID AS AN IDENTITY, not as a damage figure: the body at index `i` is the
/// body `FightParams::body(i)` names, at the place it says it stands, and
/// `body_count` covers every one of them.
#[test]
fn one_numbering_runs_from_the_aimed_body_through_the_whole_formation() {
    let base = crate::model::WeaponBase::from_data("akarius", false, &[]);
    let refs: Vec<&crate::model::ModDef> = Vec::new();
    let panel = crate::build::loadout::resolve(&base, &refs, crate::model::StackPolicy::Emergent);
    let mut arena = crate::arena::Arena::training(3.0);
    arena.target_id = "aimed".into();
    arena.target_at = crate::rules::space::Vec2::new(0.0, 5.4);
    let at = |id: &str, x: f64, y: f64| crate::formation::FoeSpec {
        id: id.into(),
        params: Foe::training_dummy(),
        body_parts: BodyPart::humanoid(),
        at: crate::rules::space::Vec2::new(x, y),
    };
    arena.others = vec![at("left", -2.0, 5.2), at("right", 2.0, 5.2), at("back", 0.0, 7.2)];
    let p = FightParams::from_panel(&panel, &arena, &crate::data::arcanes::ArcaneFx::none());

    // 0 IS THE AIMED ONE, and the formation follows it in its own order.
    assert_eq!(p.body_count(), 4);
    let names: Vec<&str> = (0..p.body_count())
        .map(|i| p.body(i).expect("every index under the count is a body").id)
        .collect();
    assert_eq!(names, ["aimed", "left", "right", "back"]);
    let places: Vec<f64> = (0..p.body_count()).map(|i| p.body(i).expect("named").at.y).collect();
    assert_eq!(places, [5.4, 5.2, 5.2, 7.2]);
    assert!(p.body(p.body_count()).is_none(), "the count is the end of the list");

    // …AND THE RUN FILES DAMAGE UNDER IT. The replay ranks by these indices
    // and names each series through the same lookup, so a body that took
    // something is a body the reader can be shown.
    let r = run_once(&p, &mut Rng::new(0x5EED));
    let taken = r.taken.by_body().0;
    assert!(taken[0] > 0.0, "the aimed body is index 0 and it was shot");
    let rep = crate::fight::replay::replay(&p, 0x5EED, 8);
    assert_eq!(rep.tracked.first().map(String::as_str), Some("aimed"));
    for (slot, &bi) in rep.follow.iter().enumerate() {
        assert_eq!(
            rep.tracked[slot].as_str(),
            p.body(bi).expect("a followed body is a body").id,
            "the replay's name for slot {slot} must be body {bi}'s own"
        );
    }
}

/// A RANGE IS A WALL, NOT A RAMP.
///
/// The Phantasma's page states the two facts side by side — *"Limited range
/// of 20 meters"* as a disadvantage and *"No Damage Falloff"* — and only
/// the second was modelled, so the beam reached whatever it was aimed at
/// however far away it stood. The number had been sitting in the weapon's
/// own comment since the entry was written, unread, and wrong: BOTH
/// Phantasma files said 25 m, which is the Prime's.
///
/// FULL DAMAGE TO THE END AND ZERO PAST IT, with no taper in between —
/// asserted on both sides of the wall and one metre either way, because a
/// ramp would pass a test that only looked at 5 m and 50 m.
#[test]
fn a_weapon_deals_nothing_past_its_range() {
    let at = |weapon: &str, gap: f64| {
        let base = crate::model::WeaponBase::from_data(weapon, false, &[]);
        let refs: Vec<&crate::model::ModDef> = Vec::new();
        let panel = crate::build::loadout::resolve(&base, &refs, crate::model::StackPolicy::Emergent);
        let mut arena = crate::arena::Arena::training(10.0);
        // `gap` is surface to surface — what the shot flies and what the
        // arena shows, so "20 m" means the number the reader is looking at.
        arena.target_at = crate::rules::space::Vec2::new(
            0.0,
            gap + crate::rules::space::CONTACT_RANGE_M,
        );
        let p = FightParams::from_panel(&panel, &arena, &crate::data::arcanes::ArcaneFx::none());
        run_once(&p, &mut Rng::new(0x5EED)).effective_damage()
    };

    // Parsed trace reaches are 19 m and 23 m. The wall includes its endpoint.
    for (id, reach) in [("phantasma", 19.0), ("phantasma_prime", 23.0)] {
        assert!(at(id, reach - 1.0) > 0.0, "{id}: inside the wall");
        assert!(at(id, reach) > 0.0, "{id}: the wall is inclusive");
        assert_eq!(at(id, reach + 1.0), 0.0, "{id}: past the wall");
        assert!((at(id, 1.0) - at(id, reach)).abs() < 1e-9, "{id}: no taper before the wall");
    }
    // THE NEGATIVE CONTROL. A weapon that declares no range is unlimited,
    // which is what every weapon in this engine was until today — so this
    // must not have quietly become a cap on the whole roster.
    assert!(at("braton", 60.0) > 0.0, "a weapon with no declared range still reaches");
}

/// A SHOT THAT WENT WIDE DOES NOT BLAST A BYSTANDER.
///
/// Reported by a player, found on the wire: the explosion had TWO
/// epicentres. The aimed body read its falloff from how far the pellet
/// passed it — correctly — while every other body read its distance from
/// the AIMED BODY'S SURFACE, so a shot nine metres wide dropped the aimed
/// body's damage 61% and left the body two metres behind it taking a direct
/// hit's blast (7120 against 7115 on target).
///
/// It is asserted as a MONOTONICITY rather than as a number: the further
/// the weapon points from the crowd, the less the crowd takes. Under the
/// old code the bystander's damage was flat in this parameter and then fell
/// off a cliff to zero, which is what a single number could easily have
/// been picked to miss.
#[test]
fn a_shot_that_went_wide_does_not_blast_the_bystanders() {
    let target_at = crate::rules::space::Vec2::new(0.0, 10.0);
    let bystander = crate::rules::space::Vec2::new(0.0, 12.0);
    // The Akarius is a rocket pistol: a real radial, 7.2 m, with spread.
    let bystander_damage = |aim_x: f64| {
        let base = crate::model::WeaponBase::from_data("akarius", false, &[]);
        let refs: Vec<&crate::model::ModDef> = Vec::new();
        let panel = crate::build::loadout::resolve(&base, &refs, crate::model::StackPolicy::Emergent);
        let mut arena = crate::arena::Arena::training(10.0);
        arena.target_at = target_at;
        arena.others = vec![crate::formation::FoeSpec {
            id: "e2".into(),
            params: Foe::training_dummy(),
            body_parts: BodyPart::humanoid(),
            at: bystander,
        }];
        arena.aim_at = Some(crate::rules::space::Vec2::new(aim_x, 10.0));
        let p = FightParams::from_panel(&panel, &arena, &crate::data::arcanes::ArcaneFx::none());
        let r = run_once(&p, &mut Rng::new(0x5EED));
        r.taken.by_body().0.get(1).copied().unwrap_or(0.0)
    };

    let on_target = bystander_damage(0.0);
    let a_little = bystander_damage(4.0);
    let wide = bystander_damage(9.0);
    assert!(on_target > 0.0, "the bystander must take the blast at all: {on_target}");
    assert!(
        a_little < on_target && wide < a_little,
        "pointing further from the crowd must cost the crowd damage:              on target {on_target}, 4 m off {a_little}, 9 m off {wide}"
    );
}

#[test]
fn a_formation_takes_the_damage_a_chain_spreads_into_it() {
    let build = |others: Vec<crate::formation::FoeSpec>| {
        let base = crate::model::WeaponBase::from_data(
            "torid_incarnon",
            false,
            &["torid_evo1_incarnon_form"],
        );
        let refs: Vec<&crate::model::ModDef> = Vec::new();
        let panel = crate::build::loadout::resolve(&base, &refs, crate::model::StackPolicy::Emergent);
        let mut arena = crate::arena::Arena::training(10.0);
        arena.others = others;
        FightParams::from_panel(&panel, &arena, &crate::data::arcanes::ArcaneFx::none())
    };

    let alone = build(Vec::new());
    assert!(alone.beam.is_some(), "the Incarnon form is a beam and must say so");
    let lone = run_once(&alone, &mut Rng::new(0x5EED)).effective_damage();

    // …AND THE SAME SHOT INTO A FORMATION. The grid is built around where
    // the aimed body already stands, so the fight it opens with is the one
    // every golden value uses and only the neighbours are new.
    let grid = crate::formation::Formation::grid(
        Foe::training_dummy(),
        BodyPart::humanoid(),
        3,
        3,
        3.0,
        alone.target_at,
    );
    let others: Vec<crate::formation::FoeSpec> = grid
        .foes
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != grid.aimed)
        .map(|(_, f)| f.clone())
        .collect();
    assert_eq!(others.len(), 8);
    let crowd = run_once(&build(others.clone()), &mut Rng::new(0x5EED)).effective_damage();

    assert!(
        crowd > lone * 1.5,
        "a formation must take substantially more than one body: {crowd} against {lone}"
    );

    // …AND THE RADIUS IS WHAT DECIDES HOW MUCH. Widen it by hand the way
    // Primed Firestorm does and the seeds go from one to four, which is the
    // finding `formation_value` prints and the reason the mod is worth a
    // slot at all.
    let mut primed = build(others);
    if let Some(b) = primed.beam.as_mut() {
        b.damage_radius_m *= 1.44;
    }
    let wide = run_once(&primed, &mut Rng::new(0x5EED)).effective_damage();
    assert!(
        wide > crowd * 1.5,
        "a wider radius seeds more chains: {wide} against {crowd}"
    );

    // …AND A LONE TARGET NOTICES NEITHER. The mod that quadruples the shot
    // in a crowd is worth exactly nothing against one body, which is the
    // asymmetry this whole layer exists to show.
    let mut primed_alone = build(Vec::new());
    if let Some(b) = primed_alone.beam.as_mut() {
        b.damage_radius_m *= 1.44;
    }
    assert_eq!(
        run_once(&primed_alone, &mut Rng::new(0x5EED)).effective_damage(),
        lone,
        "a damage radius has nothing to act on against one target"
    );
}

/// ONLY THE DIRECT TARGET'S PATH TAKES A BEAM'S MULTISHOT. *"As a continuous
/// weapon, the spherical damage radius does not benefit from Multishot; only
/// targets directly hit by the beam benefit"* (wiki, Torid Incarnon Genesis).
/// On a 1.5 m 3x3 grid one path reaches six bodies, so Split Chamber must
/// leave at least three of the nine well short of its own x1.9.
#[test]
fn a_beams_multishot_stays_on_the_directly_struck_path() {
    let by_body = |cards: &[&str]| {
        let base = crate::model::WeaponBase::from_data("torid_incarnon", false, &["torid_evo1_incarnon_form"]);
        let pool = crate::data::mods::pool_for_weapon("torid_incarnon");
        let refs: Vec<&crate::model::ModDef> = cards
            .iter()
            .map(|m| pool.iter().find(|d| d.id == *m).unwrap_or_else(|| panic!("{m}")))
            .collect();
        let panel = crate::build::loadout::resolve(&base, &refs, crate::model::StackPolicy::Emergent);
        let mut arena = crate::arena::Arena::training(10.0);
        let grid = crate::formation::Formation::grid(Foe::training_dummy(), BodyPart::humanoid(), 3, 3, 1.5, arena.target_at);
        arena.others = grid.foes.iter().enumerate().filter(|(i, _)| *i != grid.aimed).map(|(_, f)| f.clone()).collect();
        let p = FightParams::from_panel(&panel, &arena, &crate::data::arcanes::ArcaneFx::none());
        run_once(&p, &mut Rng::new(0x5EED)).taken.by_body().0[..9].to_vec()
    };
    let (bare, split) = (by_body(&[]), by_body(&["split_chamber"]));
    let ratios: Vec<f64> = bare.iter().zip(&split).map(|(b, s)| s / b).collect();
    assert!(ratios[0] > 1.8, "the aimed body takes the multishot: {ratios:?}");
    assert!(
        ratios.iter().filter(|r| **r < 1.8).count() >= 3,
        "bodies off the direct path must not take it all: {ratios:?}"
    );
}

/// THE BASE FORM REACHES A FORMATION TOO, and by a different mechanism —
/// its AoE is a lingering CLOUD, not a chain. Which is
/// what makes a full Incarnon CYCLE simulable against a crowd: the grenade
/// half spreads through an area and the beam half through a chain, and both
/// halves now have somewhere to go.
#[test]
fn a_lingering_cloud_burns_everyone_standing_in_it() {
    let build = |others: Vec<crate::formation::FoeSpec>, radius_mult: f64| {
        let base = crate::model::WeaponBase::from_data("torid", false, &[]);
        let refs: Vec<&crate::model::ModDef> = Vec::new();
        let mut panel =
            crate::build::loadout::resolve(&base, &refs, crate::model::StackPolicy::Emergent);
        // FIRESTORM, applied by hand so the test states the mechanic rather
        // than depending on a mod id: the cloud's radius is what the mod
        // scales, and `resolve` already multiplies it by `1 + br`.
        if let Some(f) = panel.lingering.as_mut() {
            f.radius_m *= radius_mult;
        }
        let mut arena = crate::arena::Arena::training(10.0);
        arena.others = others;
        FightParams::from_panel(&panel, &arena, &crate::data::arcanes::ArcaneFx::none())
    };
    let alone = build(Vec::new(), 1.0);
    assert!(alone.lingering.is_some(), "the base form leaves a cloud");
    let lone = run_once(&alone, &mut Rng::new(0x5EED)).sources.field;
    assert!(lone > 0.0, "the cloud must burn the body it is stuck to");

    // Four bodies in a line at 1.5 m — the near two inside a 3 m cloud,
    // the third only once a radius mod widens it. Their falloff differs, so
    // this also asserts that each takes its OWN number rather than a share.
    let others: Vec<crate::formation::FoeSpec> = (1..=4)
        .map(|i| crate::formation::FoeSpec {
            id: String::new(),
            params: Foe::training_dummy(),
            body_parts: BodyPart::humanoid(),
            at: crate::rules::space::Vec2::new(i as f64 * 1.5, alone.target_at.y),
        })
        .collect();
    let crowd = run_once(&build(others.clone(), 1.0), &mut Rng::new(0x5EED)).sources.field;
    assert!(crowd > lone * 1.5, "a cloud burns everyone in it: {crowd} against {lone}");

    // …AND A WIDER CLOUD CATCHES MORE OF THEM, which is the base form's
    // half of what a radius mod buys. At 3 m the body at 4.5 m is outside;
    // at 3 m x 1.44 it is not.
    let wide = run_once(&build(others, 1.44), &mut Rng::new(0x5EED)).sources.field;
    assert!(wide > crowd, "a wider cloud reaches further: {wide} against {crowd}");

    // …AND A LONE BODY NOTICES NEITHER. The radius is worth exactly nothing
    // against one target, which is the asymmetry the whole layer exists to
    // show — the same assertion the beam half makes.
    assert_eq!(run_once(&build(Vec::new(), 1.44), &mut Rng::new(0x5EED)).sources.field, lone);
}

/// THE OCUCOR'S TENDRILS ARE WORTH NOTHING AGAINST ONE BODY AND FOUR MORE
/// BEAMS AGAINST A CROWD — which is what its own weapon file has said since
/// the day it landed, with nowhere to put it.
///
/// *"Tendrils homing in on the main beam's target are only COSMETIC, and
/// don't deal any additional damage or status effects"* — so with one
/// target every tendril is worth zero, and modelling them would have
/// invented up to five beams the wiki says do not exist. A second body is
/// what makes them real, at *"base damage equal to the primary beam's"*.
#[test]
fn ocucor_tendrils_pay_only_once_there_is_a_second_body() {
    let build = |others: Vec<crate::formation::FoeSpec>, tendrils: u32| {
        let base = crate::model::WeaponBase::from_data("ocucor", false, &[]);
        let refs: Vec<&crate::model::ModDef> = Vec::new();
        let panel =
            crate::build::loadout::resolve(&base, &refs, crate::model::StackPolicy::Emergent);
        let mut arena = crate::arena::Arena::training(10.0);
        arena.others = others;
        let mut p =
            FightParams::from_panel(&panel, &arena, &crate::data::arcanes::ArcaneFx::none());
        // The tendrils a run OPENS with — a tendril costs a kill, and this
        // fixture's dummy does not die, so seeding is the only way to have
        // any (the same knob Sentient Surge's card sets).
        p.tendrils_initial = tendrils;
        p.tendrils_held = true;
        p
    };
    assert!(build(Vec::new(), 0).tendril_max > 0, "the Ocucor has tendrils");
    assert!(build(Vec::new(), 0).tendril_range_m > 0.0, "…and they have a reach");

    // ONE BODY: four tendrils are worth exactly nothing, asserted as
    // equality, because they all home on the body the beam is already on.
    let lone0 = run_once(&build(Vec::new(), 0), &mut Rng::new(0x5EED)).effective_damage();
    let lone4 = run_once(&build(Vec::new(), 4), &mut Rng::new(0x5EED)).effective_damage();
    assert_eq!(lone4, lone0, "a tendril on the main beam's own target is cosmetic");

    // FOUR MORE BODIES, inside the reticle cone and the reach.
    let others: Vec<crate::formation::FoeSpec> = (1..=4)
        .map(|i| crate::formation::FoeSpec {
            id: String::new(),
            params: Foe::training_dummy(),
            body_parts: BodyPart::humanoid(),
            at: crate::rules::space::Vec2::new(i as f64 * 0.6, 4.0),
        })
        .collect();
    let crowd0 = run_once(&build(others.clone(), 0), &mut Rng::new(0x5EED)).effective_damage();
    let crowd4 = run_once(&build(others.clone(), 4), &mut Rng::new(0x5EED)).effective_damage();
    assert!(
        crowd4 > crowd0 * 1.5,
        "four tendrils are four more beams: {crowd4} against {crowd0}"
    );

    // …AND THEY REACH ONLY WHAT IS IN FRONT OF YOU. The same four bodies
    // walked out past the tendrils' 20 m and they are worth nothing again.
    let far: Vec<crate::formation::FoeSpec> = others
        .iter()
        .map(|f| crate::formation::FoeSpec {
            at: crate::rules::space::Vec2::new(f.at.x, 400.0),
            ..f.clone()
        })
        .collect();
    assert_eq!(
        run_once(&build(far.clone(), 4), &mut Rng::new(0x5EED)).effective_damage(),
        run_once(&build(far, 0), &mut Rng::new(0x5EED)).effective_damage(),
        "past their reach a tendril takes nobody"
    );
}

/// SECONDARY IRRADIATE ECHOES INTO A FORMATION, and only off a target
/// that is actually IRRADIATED.
///
/// Two claims, and each one was a bug on its own day.
///
/// It needs somebody to echo to — *"deal X% of the hit damage to enemies
/// within Xm"* — which is why `data::arcanes` filed it with the TEAM buffs,
/// correctly, until there was a formation (group report via the owner,
/// 2026-08-17).
///
/// AND IT NEEDS THE TARGET AT 10 STACKS OF RADIATION, which is the other
/// half of its own card and was not read at all: the loader took
/// `trigger`/`grants` and the per-rank values and never `condition:`, so
/// the echo fired off a target with no Radiation on it (player report via
/// the owner). This test measured the bug for as long as it
/// existed, because a bare Dual Toxocyst makes no Radiation and the echo
/// landed anyway.
#[test]
fn secondary_irradiate_echoes_only_off_an_irradiated_target() {
    // RADIATION IS HEAT + ELECTRICITY, and reaching 10 stacks needs the
    // status chance to get there inside the engagement — so the build that
    // is supposed to trigger it is a real one rather than a flag.
    let build = |others: Vec<crate::formation::FoeSpec>, with: bool, rad: bool| {
        let base = crate::model::WeaponBase::from_data("dual_toxocyst", false, &[]);
        // TEN STACKS IS THE CAP, so the build has to actually get there and
        // stay there: the two elements that make Radiation, the multishot
        // and fire rate that pay for the ROLLS, and the status chance that
        // wins them. Reaching it is the test.
        let want = [
            "primed_heated_charge", "primed_convulsion", "lethal_torrent",
            "barrel_diffusion", "gunslinger", "stunning_speed", "sure_shot",
        ];
        let pool = crate::data::mods::pistol_pool();
        let mods: Vec<crate::model::ModDef> = if rad {
            want
                .iter()
                .filter_map(|m| pool.iter().find(|d| d.id == *m).cloned())
                .collect()
        } else {
            Vec::new()
        };
        if rad {
            assert_eq!(mods.len(), want.len(), "the Radiation build is complete");
        }
        let refs: Vec<&crate::model::ModDef> = mods.iter().collect();
        let panel =
            crate::build::loadout::resolve(&base, &refs, crate::model::StackPolicy::Emergent);
        let fx = if with {
            crate::data::arcanes::secondary("secondary_irradiate")
                .expect("the arcane is in the roster")
                .fx(5, crate::model::StackPolicy::AssumedMax, &[], crate::data::tenno::default_tenno())
        } else {
            crate::data::arcanes::ArcaneFx::none()
        };
        // A LONGER ENGAGEMENT, because stacks have to ACCUMULATE: a proc
        // lasts a few seconds and ten of them have to be alive at once.
        let mut arena = crate::arena::Arena::training(60.0);
        arena.others = others;
        FightParams::from_panel(&panel, &arena, &fx)
    };
    let p = build(Vec::new(), true, false);
    assert!(p.arcane.echo_share > 0.0, "the echo has a payload");
    assert_eq!(
        p.arcane.echo_needs_radiation_stacks, 10,
        "…and the card's own price, read from `condition:` rather than dropped"
    );

    // FOUR MORE BODIES inside its radius, which is 4.5 m to 7 m.
    let others: Vec<crate::formation::FoeSpec> = (1..=4)
        .map(|i| crate::formation::FoeSpec {
            id: String::new(),
            params: Foe::training_dummy(),
            body_parts: BodyPart::humanoid(),
            at: crate::rules::space::Vec2::new(i as f64 * 0.9, 0.4),
        })
        .collect();

    // ONE BODY: worth exactly nothing, as an equality — there is nobody to
    // echo TO however irradiated the target is.
    let a = run_once(&build(Vec::new(), false, true), &mut Rng::new(0x5EED)).effective_damage();
    let b = run_once(&build(Vec::new(), true, true), &mut Rng::new(0x5EED)).effective_damage();
    assert_eq!(b, a, "an echo with nobody to echo to is worth nothing");

    // A CROWD AND NO RADIATION: also exactly nothing, and this is the one
    // that was wrong. An equality rather than a bound, because a gate that
    // is read either holds or does not.
    let c0 = run_once(&build(others.clone(), false, false), &mut Rng::new(0x5EED)).effective_damage();
    let c1 = run_once(&build(others.clone(), true, false), &mut Rng::new(0x5EED)).effective_damage();
    assert_eq!(
        c1, c0,
        "no Radiation on the target, no echo — the arcane's own condition"
    );

    // A CROWD AND A RADIATION BUILD: it lands.
    let d0 = run_once(&build(others.clone(), false, true), &mut Rng::new(0x5EED)).effective_damage();
    let d1 = run_once(&build(others, true, true), &mut Rng::new(0x5EED)).effective_damage();
    assert!(d1 > d0, "irradiated and in a crowd, the echo lands: {d1} against {d0}");
}

#[test]
fn cortege_two_arcanes_echo_after_radiation_qualifies() {
    let base = crate::model::WeaponBase::from_data("cortege", false, &[]);
    let panel = crate::build::loadout::resolve(&base, &[], crate::model::StackPolicy::Emergent);
    let tenno = crate::data::tenno::default_tenno();
    let resolve = |slot: &str, id: &str| {
        crate::data::arcanes::for_slot(slot, id).unwrap()
            .fx(5, crate::model::StackPolicy::AssumedMax, &[], tenno)
    };
    let secondary = resolve("secondary", "secondary_irradiate");
    let both = crate::data::arcanes::ArcaneFx::merged(&[
        resolve("primary", "primary_merciless"), secondary.clone(),
    ]);
    let mut arena = crate::arena::Arena::training(2.0);
    arena.others = vec![crate::formation::FoeSpec {
        id: String::new(),
        params: Foe::training_dummy(),
        body_parts: BodyPart::humanoid(),
        at: crate::rules::space::Vec2::new(2.0, 0.0),
    }];
    for fx in [&secondary, &both] {
        for qualify in [false, true] {
            let mut p = FightParams::from_panel(&panel, &arena, fx);
            // Supply a reliable stack source to test the gate and merge, not mod RNG.
            p.forced_procs = if qualify { vec![DamageType::Radiation] } else { Vec::new() };
            let result = run_once(&p, &mut Rng::new(0x5EED));
            let neighbour = result.taken.by_body().0[1];
            if qualify {
                assert!(neighbour > 0.0, "the qualified target must emit an echo");
            } else {
                assert_eq!(neighbour, 0.0, "the Radiation gate must survive the merge");
            }
        }
    }
}

/// A TENDRIL'S OWN KILL SPAWNS NOTHING, which is the one kind of kill in
/// this engine worth less than another.
///
/// Verbatim from the rule list the Ocucor's file transcribes: *"a kill by
/// the primary beam, or by a status effect from any source (including one a
/// tendril applied), spawns a tendril; a DIRECT kill by a tendril does NOT
/// spawn another."* Until a tendril could kill anyone the distinction had
/// nothing to bite on.
#[test]
fn a_tendrils_own_kill_spawns_no_tendril() {
    let base = crate::model::WeaponBase::from_data("ocucor", false, &[]);
    let refs: Vec<&crate::model::ModDef> = Vec::new();
    let panel = crate::build::loadout::resolve(&base, &refs, crate::model::StackPolicy::Emergent);
    let mut arena = crate::arena::Arena::training(20.0);
    // FRAIL bodies inside the tendrils' reach, so the tendrils really do
    // the killing rather than the beam. A REAL unit at level 1, because
    // the training dummy has infinite health and cannot die at all — which
    // is the right fixture for measuring a weapon and the wrong one for
    // measuring a kill.
    let specs = crate::data::enemies::all();
    let unit = specs
        .iter()
        .find(|e| e.id == "corrupted_heavy_gunner")
        .expect("the roster has one");
    let frail = unit
        .target_params(1, false, false, TargetMode::InstantRespawn)
        .expect("a level 1 ordinary unit is legal");
    arena.target = frail.clone();
    arena.others = (1..=4)
        .map(|i| crate::formation::FoeSpec {
            id: String::new(),
            params: frail.clone(),
            body_parts: BodyPart::humanoid(),
            at: crate::rules::space::Vec2::new(i as f64 * 0.6, 4.0),
        })
        .collect();
    let mut p = FightParams::from_panel(&panel, &arena, &crate::data::arcanes::ArcaneFx::none());
    p.tendrils_initial = 4;
    p.tendrils_held = true;
    let r = run_once(&p, &mut Rng::new(0x5EED));
    assert!(r.kills > 0, "the frail bodies must actually die");
    assert!(
        r.kills_by_tendril > 0,
        "and the tendrils must be the ones taking some of them: {r:?}",
    );
    assert!(r.kills_by_tendril <= r.kills);
}

/// THE BENCHMARK FIGHT IS THE MIDDLE RUN BY THE FIGHT'S OWN METRIC: the
/// exact middle of an odd count, the upper of the two middles of an even one.
#[test]
fn the_benchmark_fight_is_the_upper_middle_run_by_the_metric() {
    const SEED: u64 = 0x5EED;
    let mut p = FightParams::default();
    for runs in [7u32, 8] {
        for stat in crate::rules::metrics::ALL.iter().map(|m| m.run) {
            p.sample_by = stat;
            let mut ranked: Vec<(f64, u64)> = (0..runs)
                .map(|i| {
                    let state = SEED ^ u64::from(i).wrapping_mul(GOLDEN_GAP);
                    (stat.of(&run_once(&p, &mut Rng::new(state))), state)
                })
                .collect();
            ranked.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let s = monte_carlo(&p, runs, SEED);
            assert_eq!(s.median_run.rng_state, ranked[runs as usize / 2].1, "{runs} runs by {stat:?}");
        }
    }
}

/// EIGHT SHARDS ARE ONE RUN.
///
/// The assertion the whole fleet rests on: sharding is worth nothing if
/// the answer depends on how many workers were free, and a board row is a
/// public claim anyone can reproduce. It works because every run's dice are
/// a pure function of `(seed, index)` and every field of `Shard` merges by
/// addition, a min, a max or a concatenation — none of which depends on the
/// ORDER the shards arrive in.
///
/// COMPARED ON THE WHOLE SUMMARY, field by field: a merge that lost the
/// standard deviation or the ttk percentile would pass any assertion about
/// the mean. TO A PART IN 10^12 rather than bit for bit, because
/// floating-point addition is not associative — anything the merge actually
/// lost would be off by far more. The two exact things, which run is the
/// benchmark fight and the integer counts, use `assert_eq!`.
#[test]
fn eight_shards_are_one_run() {
    let base = crate::model::WeaponBase::from_data("torid", false, &[]);
    let refs: Vec<&crate::model::ModDef> = Vec::new();
    let panel = crate::build::loadout::resolve(&base, &refs, crate::model::StackPolicy::Emergent);
    let specs = crate::data::enemies::all();
    let unit = specs.iter().find(|e| e.id == "corrupted_heavy_gunner").unwrap();
    let mut arena = crate::arena::Arena::training(20.0);
    arena.target = unit
        .target_params(30, false, false, TargetMode::InstantRespawn)
        .expect("a level 30 unit is legal");
    // A CROWD, because the per-body means are part of what has to survive
    // a merge and a single target cannot test them.
    arena.others = (1..=4)
        .map(|i| crate::formation::FoeSpec {
            id: format!("e{}", i + 1),
            params: arena.target.clone(),
            body_parts: BodyPart::humanoid(),
            at: crate::rules::space::Vec2::new(f64::from(i) * 0.7, 1.2),
        })
        .collect();
    let p = FightParams::from_panel(&panel, &arena, &crate::data::arcanes::ArcaneFx::none());

    // 42, not 40: it does NOT divide by eight, so the last shards are
    // short — which is the fleet that actually runs.
    const RUNS: u32 = 42;
    const SEED: u64 = 0xBEEF_CAFE;
    let whole = monte_carlo(&p, RUNS, SEED);

    // EIGHT SLICES, and a ragged one on purpose: 40 does not divide into 8
    // evenly once a shard is allowed to be short, and a fleet whose last
    // worker gets the remainder is the fleet that actually runs.
    let mut merged = Shard::default();
    let mut at = 0u32;
    for k in 0..8u32 {
        let count = RUNS / 8 + u32::from(k < RUNS % 8);
        merged.merge(&shard(&p, at, count, SEED, false, &mut |_| {}));
        at += count;
    }
    assert_eq!(at, RUNS, "the slices must cover the whole range exactly");
    let (part, _) = merged.finish(&p, RUNS);

    // FIELD BY FIELD.
    assert_eq!(part.runs, whole.runs);
    for (name, a, b) in [
        ("mean_damage", part.mean_damage, whole.mean_damage),
        ("std_damage", part.std_damage, whole.std_damage),
        ("min_damage", part.min_damage, whole.min_damage),
        ("max_damage", part.max_damage, whole.max_damage),
        ("mean_effective", part.mean_effective_damage, whole.mean_effective_damage),
        ("std_effective", part.std_effective_damage, whole.std_effective_damage),
        ("mean_kill_progress", part.mean_kill_progress, whole.mean_kill_progress),
        ("std_kill_progress", part.std_kill_progress, whole.std_kill_progress),
        ("mean_kills", part.mean_kills, whole.mean_kills),
        ("std_kills", part.std_kills, whole.std_kills),
        ("mean_procs", part.mean_procs, whole.mean_procs),
        // A RATIO AND ITS DENOMINATOR, the same pairing and for the same
        // reason as the two lines below: the fleet merges shards, and a
        // ratio recomputed from a lost denominator agrees with nothing.
        ("mean_virus_stacks", part.mean_virus_stacks, whole.mean_virus_stacks),
        ("mean_armor_left", part.mean_armor_left, whole.mean_armor_left),
        ("mean_health_damage", part.mean_health_damage, whole.mean_health_damage),
        // …AND WHAT IT IS DIVIDED BY. `procs`/`pellets` reach a
        // caller as a RATE (`check_custom_enemies` asks whether a damage x0
        // column moves the proc draw), and the page runs every simulation on
        // a worker fleet — so a denominator lost in the merge would move
        // that rate with the numerator intact and nothing else disagreeing.
        ("mean_pellets", part.mean_pellets, whole.mean_pellets),
        // COVERAGE TRAVELS TOO. `one_fight` fails when the suite burns
        // nothing, and a fleet that lost this field would report zero
        // burns for a fight full of them — the guard turning on a working
        // engine, which is worse than no guard.
        ("mean_dot_ticks", part.mean_dot_ticks, whole.mean_dot_ticks),
        ("mean_crit_rate", part.mean_crit_rate, whole.mean_crit_rate),
        ("mean_headshot_rate", part.mean_headshot_rate, whole.mean_headshot_rate),
        ("burst_dps", part.burst_dps, whole.burst_dps),
        ("ttk_mean", part.ttk_mean, whole.ttk_mean),
        ("ttk_median", part.ttk_median, whole.ttk_median),
        ("ttk_p90", part.ttk_p90, whole.ttk_p90),
        ("max_hit", part.max_hit, whole.max_hit),
        ("mean_max_hit", part.mean_max_hit, whole.mean_max_hit),
        ("damage_per_pellet", part.damage_per_pellet, whole.damage_per_pellet),
        ("mean_downtime_seconds", part.mean_downtime_seconds, whole.mean_downtime_seconds),
        ("source.direct", part.source_damage.direct, whole.source_damage.direct),
        ("source.field", part.source_damage.field, whole.source_damage.field),
    ] {
        assert!((a - b).abs() <= b.abs() * 1e-12 + 1e-12, "{name}: {a} vs {b}");
    }
    assert_eq!(part.min_kills, whole.min_kills);
    assert_eq!(part.max_kills, whole.max_kills);
    assert_eq!(part.ttk_std, whole.ttk_std);
    assert_eq!(part.first_shot_mean, whole.first_shot_mean);
    assert_eq!(part.first_shot_std, whole.first_shot_std);
    assert_eq!(part.clear_time_mean, whole.clear_time_mean);
    assert_eq!(part.clear_time_runs, whole.clear_time_runs);
    assert_eq!(part.clear_time_std, whole.clear_time_std);
    assert_eq!(part.ttk_runs, whole.ttk_runs);
    assert_eq!(part.ttk_p90_se, whole.ttk_p90_se);
    assert_eq!(part.ttk_mean, whole.ttk_mean);
    assert_eq!(part.ttk_p90, whole.ttk_p90);
    // …AND THE MEDIAN ENGAGEMENT, which the shard finds by ranking one
    // number per run and REPLAYING the winner.
    assert_eq!(
        part.median_run.rng_state, whole.median_run.rng_state,
        "the same run must be the median either way"
    );
    assert!((part.median_run.effective_damage() - whole.median_run.effective_damage()).abs() < 1e-9);
    // …AND WHO TOOK WHAT, which only a crowd can test.
    assert!(part.mean_damage_by_body.0[1] > 0.0, "the fixture must reach a neighbour");
    for i in 0..6 {
        let (a, b) = (part.mean_damage_by_body.0[i], whole.mean_damage_by_body.0[i]);
        assert!((a - b).abs() <= b.abs() * 1e-12 + 1e-12, "body {i}: {a} vs {b}");
    }
}

/// AN EXPLOSION'S OWN DAMAGE FALLOFF IS READ, from its EPICENTRE.
///
/// Nineteen entries carry a `falloff_reduction` on their radial and their
/// `unmodeled:` lines said it was not modelled — "this arena has no
/// distance, so every shot lands at point blank", written before the arena
/// had one. It does, and this is the proof: a body further
/// from the blast takes strictly less than one standing on it.
///
/// THE AIMED BODY STILL TAKES THE FULL SHARE, which is not the exception it
/// looks like — the bomb detonates ON it, so its epicentre distance is
/// zero. That is why the gap was invisible with one target.
#[test]
fn an_explosions_falloff_is_read_from_its_epicentre() {
    let base = crate::model::WeaponBase::from_data("phantasma_prime_charged", false, &[]);
    let refs: Vec<&crate::model::ModDef> = Vec::new();
    let panel = crate::build::loadout::resolve(&base, &refs, crate::model::StackPolicy::Emergent);
    assert!(
        panel.radial.as_ref().is_some_and(|r| r.falloff_reduction > 0.0),
        "the fixture must be a weapon whose explosion falls off"
    );
    // TWO BODIES BEHIND THE TARGET, one close to the blast and one at its
    // rim — both inside the 4.8 m radius, so the only thing between them is
    // the falloff.
    let mut arena = crate::arena::Arena::training(10.0);
    arena.others = [1.0_f64, 4.5]
        .into_iter()
        .map(|d| crate::formation::FoeSpec {
            id: String::new(),
            params: Foe::training_dummy(),
            body_parts: BodyPart::humanoid(),
            at: crate::rules::space::Vec2::new(0.0, arena.target_at.y + d),
        })
        .collect();
    let p = FightParams::from_panel(&panel, &arena, &crate::data::arcanes::ArcaneFx::none());
    let r = run_once(&p, &mut Rng::new(0x5EED));
    let d = &r.taken.by_body().0;
    assert!(d[1] > 0.0 && d[2] > 0.0, "both are inside the radius: {:?}", &d[..3]);
    assert!(
        d[2] < d[1] * 0.9,
        "the body at the rim must take clearly less: {:?}",
        &d[..3]
    );
}

/// A SIMULTANEOUS BLAST DETONATION REACHES 5 m, AND NOT THE HOST.
///
/// The third element whose proc is an area, and the one whose two halves
/// differ most: "all stacks are dealt simultaneously as enemies within 5
/// meters are dealt 300% of base damage per proc" against the 30% the host
/// takes, and "the initial target of the blast procs is not dealt this AoE
/// damage, only the single target damage".
#[test]
fn a_simultaneous_blast_detonation_reaches_five_metres() {
    let build = |forced: Vec<DamageType>| {
        let base = crate::model::WeaponBase::from_data("braton_prime", false, &[]);
        let refs: Vec<&crate::model::ModDef> = Vec::new();
        let panel =
            crate::build::loadout::resolve(&base, &refs, crate::model::StackPolicy::Emergent);
        let mut arena = crate::arena::Arena::training(12.0);
        // ONE INSIDE the 5 m and one OUTSIDE, on the same line, so the
        // radius is what is being tested and not the geometry.
        arena.others = [3.0_f64, 20.0]
            .into_iter()
            .map(|x| crate::formation::FoeSpec {
                id: String::new(),
                params: Foe::training_dummy(),
                body_parts: BodyPart::humanoid(),
                at: crate::rules::space::Vec2::new(x, arena.target_at.y),
            })
            .collect();
        let mut p =
            FightParams::from_panel(&panel, &arena, &crate::data::arcanes::ArcaneFx::none());
        p.status_chance = 1.0;
        p.forced_procs = forced;
        p
    };
    let r = run_once(&build(vec![DamageType::Blast]), &mut Rng::new(0x5EED));
    let d = &r.taken.by_body().0;
    assert!(d[0] > 0.0, "the host takes the single-target half");
    assert!(d[1] > 0.0, "the body 3 m away takes the detonation: {:?}", &d[..3]);
    assert_eq!(d[2], 0.0, "20 m is outside the 5 m radius: {:?}", &d[..3]);

    // THE CONTROL: Impact stacks the same way and reaches nobody, so this
    // is Blast's own mechanic rather than any full stack bar detonating.
    let imp = run_once(&build(vec![DamageType::Impact]), &mut Rng::new(0x5EED));
    assert_eq!(imp.taken.touched(), 1, "{:?}", &imp.taken.by_body().0[..3]);
}

/// A FULL PILE PAYS THE HOST AS TEN NUMBERS, NOT ONE — MEASUREMENTS M91.
///
/// The total is the same either way, so this asserts the COUNT: an instance
/// is the unit attenuation clamps, a shield gate multiplies and overkill is
/// measured against, and ten small ones are a different fight from one
/// large one on any target that has those.
///
/// THE ARCANE STILL SEES ONE, which is the trap this pairs with. What an
/// arcane counting hits reads is `blast_pops`, fed per MOMENT (M76) — so
/// splitting the damage must not split the count, and the assertion below
/// is what says it did not.
#[test]
fn a_full_blast_pile_pays_the_host_as_ten_numbers_and_the_arcane_as_one() {
    let mut p = FightParams {
        forced_procs: vec![DamageType::Blast],
        body_parts: mono_body(1.0),
        crit_multiplier: 1.0,
        // A PILE FILLS AND NOBODY DIES: ten shots inside the fuse, and a
        // target the pile cannot finish, so the loop pays every stack.
        fire_rate: 20.0,
        duration_seconds: 2.0,
        magazine_size: 1e9,
        ..no_status()
    };
    p.foe.base_health = 1e15;
    let rec = record(&p, 0, 0.0, f64::INFINITY, 10_000, 0);
    // THE DETONATION IS THE INSTANT THAT HOLDS MORE THAN ONE BLAST NUMBER.
    let mut by_t: std::collections::BTreeMap<u64, Vec<f64>> = Default::default();
    for e in rec.events() {
        if let crate::record::Kind::Damage(d) = &e.kind {
            if d.dtype == DamageType::Blast && d.origin == crate::record::Origin::Status {
                by_t.entry((e.t * 1e6) as u64).or_default().push(d.base);
            }
        }
    }
    let pile = by_t.values().find(|v| v.len() > 1).expect("a pile detonates");
    assert_eq!(pile.len(), TEN_STACK_CAP, "ten stacks are ten numbers: {pile:?}");
    // …AND THEY ARE THE STACKS, not a tenth of a sum: every one is equal,
    // because this fixture applies the same stack ten times.
    let first = pile[0];
    assert!(
        pile.iter().all(|v| (v - first).abs() < 1e-9),
        "each number is one stack's own: {pile:?}"
    );

    let run = run_once(&p, &mut Rng::new(0));
    assert_eq!(
        run.blast_pops, 0,
        "a pile that reached the cap is not a fuse paying out, so it feeds no ramp"
    );
}

/// A BLAST GOING OFF IS ONE HIT PER MOMENT, NOT PER STACK.
///
/// What an arcane counting hits sees is the damage NUMBER at a moment. Two
/// stacks applied by the same shot carry the same fuse and go off together,
/// so they are one — the same rule that makes a shotgun's pellets one hit.
/// Measured in game: nine stacks left to expire on their own build nine,
/// two applied at once build one, and reaching ten builds one.
///
/// AND THE TENTH IS NOT A FUSE AT ALL. A full pile detonates where the
/// stack lands rather than on its clock, so it is not one of these — which
/// is what the wiki says of it, and why the fast case below counts fewer.
#[test]
fn a_blast_is_one_hit_per_moment_however_many_stacks_share_it() {
    let build = |forced: Vec<DamageType>, rate: f64| {
        let base = crate::model::WeaponBase::from_data("braton_prime", false, &[]);
        let refs: Vec<&crate::model::ModDef> = Vec::new();
        let panel = crate::build::loadout::resolve(&base, &refs, crate::model::StackPolicy::Emergent);
        let arena = crate::arena::Arena::training(10.0);
        let mut p = FightParams::from_panel(&panel, &arena, &crate::data::arcanes::ArcaneFx::none());
        p.status_chance = 1.0;
        p.forced_procs = forced;
        p.fire_rate = rate;
        p
    };
    let pops = |forced: Vec<DamageType>, rate: f64| {
        run_once(&build(forced, rate), &mut Rng::new(0x5EED)).blast_pops
    };
    // SLOW ENOUGH THAT NOTHING REACHES TEN, so every detonation is a fuse.
    let one = pops(vec![DamageType::Blast], 0.2);
    assert!(one > 0, "the fixture has to detonate something");
    for n in 2..=3 {
        let many = pops(vec![DamageType::Blast; n], 0.2);
        assert_eq!(
            many, one,
            "{n} stacks a shot are {n} times the stacks and the SAME moments"
        );
    }
    // …AND A PILE THAT REACHES TEN COUNTS FEWER, because the detonation it
    // fires is not a fuse. Same weapon, same procs, only the rate moved.
    assert!(
        pops(vec![DamageType::Blast, DamageType::Blast], 10.0) < one,
        "a max-stack detonation is not a moment a hit is counted in"
    );
}

/// A GAS CLOUD OUTLIVES ITS HOST; EVERY OTHER DoT DIES WITH IT.
///
/// Verbatim: "If the host target dies, Gas will continue to tick damage on
/// all enemies caught in the host's radius for its remaining duration" —
/// and the respawned individual stands where the dead one did.
///
/// A UNIT TEST OF THE RULE, and asserted in BOTH directions: a version that
/// kept everything would pass an assertion about gas alone.
#[test]
fn a_gas_cloud_survives_the_death_and_nothing_else_does() {
    let dot = |dtype| Dot {
        vip_slot: 0, expiry: f64::INFINITY, proc_base: 0.0, native_part: None,
        native_group: None,
        owner: Seat::WIELDER,
        cause: u32::MAX,
        next_tick: 5.0, ticks_left: 4, retained: crate::model::StoredStatusSeed::supplied(100.0), landing: ProcLanding::default(), bracket: 1.0, depth: 0,
        unit: 0.0, dtype, ignores_armor: false, seed: u32::MAX,
    };
    let mut d = DebuffState::default();
    d.push_dot(dot(DamageType::Gas));
    d.push_dot(dot(DamageType::Toxin));
    d.push_dot(dot(DamageType::Electricity));
    d.blast.push(BlastStack { form: crate::model::FormKind::Base, owner: Seat::WIELDER, proc_base: 100.0, charges_gauge: false, fuse: 9.0, value: 30.0, xh_bracket: 1.0, seed: u32::MAX });
    d.microwave_until = Some(6.);

    d.on_death(0.0, Seat::WIELDER, None, &frail_target(TargetMode::InstantRespawn, 0.0, 0.0));

    assert!(d.dots.is_empty());
    assert_eq!(d.corpse_clouds.len(), 1);
    assert_eq!(d.corpse_clouds[0].1, 4.0);
    assert!(d.blast.is_empty(), "the stacks detonated on the way out");
    assert!(d.microwave_until.is_none(), "everything else was the dead individual's");
    // …AND THE DETONATION IS OWED TO THE NEIGHBOURS: 300% a stack against
    // the 30% the host carried, so ten times what it held.
    assert_eq!(d.area_hit.len(), 1);
    assert!((d.area_hit[0].damage - 300.0).abs() < 1e-9, "{:?}", d.area_hit);
    assert!((d.area_hit[0].radius_m - BLAST_AOE_RADIUS_M).abs() < 1e-9);
}

/// GAS AND ELECTRICITY REACH PAST THE BODY THEY LANDED ON.
///
/// The two elements whose proc is an AREA, and both were an ordinary
/// single-body DoT until 2026-08-17 — right while the arena held one body,
/// and half the mechanic once it held 361. Verbatim: gas leaves "a gas
/// cloud that deals a tick of damage each second to all enemies within a
/// 3-meter radius"; electricity "chains between nearby enemies", hitting
/// "all enemies in a 3-meter radius".
///
/// A COUNT, not a total: the claim is that the proc reaches bodies the shot
/// never touched, and only a per-body count can say that. The neighbours
/// stand 2 m from the aimed body — inside both radii — and the far pair at
/// 12 m, outside them, which is the control that stops this passing on a
/// weapon that simply hits everything.
#[test]
fn a_gas_or_electric_proc_reaches_the_bodies_standing_around_it() {
    let build = |element: &str| {
        // A FORCED PROC EVERY SHOT, so the test measures the spread and not
        // the status roll — and a weapon with NO AoE of its own, so the
        // only thing that can reach a neighbour is the proc under test.
        // The Torid was the first fixture and its lingering cloud reached
        // them by itself, which the Toxin control caught.
        let base = crate::model::WeaponBase::from_data("braton_prime", false, &[]);
        let refs: Vec<&crate::model::ModDef> = Vec::new();
        let panel =
            crate::build::loadout::resolve(&base, &refs, crate::model::StackPolicy::Emergent);
        let mut arena = crate::arena::Arena::training(12.0);
        arena.others = [
            crate::rules::space::Vec2::new(2.0, arena.target_at.y),
            crate::rules::space::Vec2::new(-2.0, arena.target_at.y),
            crate::rules::space::Vec2::new(12.0, arena.target_at.y),
            crate::rules::space::Vec2::new(-12.0, arena.target_at.y),
        ]
        .into_iter()
        .map(|at| crate::formation::FoeSpec {
            id: String::new(),
            params: Foe::training_dummy(),
            body_parts: BodyPart::humanoid(),
            at,
        })
        .collect();
        let mut p =
            FightParams::from_panel(&panel, &arena, &crate::data::arcanes::ArcaneFx::none());
        p.status_chance = 1.0;
        p.forced_procs = vec![match element {
            "gas" => DamageType::Gas,
            "electricity" => DamageType::Electricity,
            _ => DamageType::Toxin,
        }];
        p
    };
    for element in ["gas", "electricity"] {
        let r = run_once(&build(element), &mut Rng::new(0x5EED));
        let d = &r.taken.by_body().0;
        assert!(d[0] > 0.0, "{element}: the aimed body");
        assert!(
            d[1] > 0.0 && d[2] > 0.0,
            "{element}: the two bodies 2 m away must take the cloud: {:?}",
            &d[..5]
        );
        assert!(
            d[3] == 0.0 && d[4] == 0.0,
            "{element}: 12 m is outside every radius on the page: {:?}",
            &d[..5]
        );
    }
    // …AND TOXIN, WHICH IS NOT AN AREA, reaches nobody. The control that
    // says this is the ELEMENT's mechanic and not the engine spreading
    // every DoT it has.
    let r = run_once(&build("toxin"), &mut Rng::new(0x5EED));
    assert_eq!(r.taken.touched(), 1, "{:?}", &r.taken.by_body().0[..5]);
}

/// WHAT THE WARFRAME BRINGS REACHES THE NUMBER — both halves, and they are
/// different kinds of thing.
///
/// CORROSIVE PROJECTION is a bonus: a multiplier on the target's armour
/// that is up from the first shot and owes nothing to a proc. The engine's
/// armour formula named the term the day it was written and was never fed a
/// value (data/debuffs/ignite.yaml).
///
/// THE EMERALD SHARD IS A CEILING, and that is the sharp one. `+2 (+3) max
/// stacks of Corrosion`, and `corrosive_strip` is `0.20 + 0.06 x stacks`
/// capped at 1.0 — so ten stacks take 80% of armour and fourteen take all
/// of it. It is the only thing in this family that changes what a build CAN
/// DO rather than how much it does.
#[test]
fn auras_and_shards_reach_the_damage() {
    use crate::data::auras::AuraPick;
    use crate::data::shards::ShardPick;
    let build = |tenno: crate::data::tenno::Tenno| {
        let base = crate::model::WeaponBase::from_data("braton_prime", false, &[]);
        // CORROSIVE, AND ENOUGH STATUS TO STACK IT. A ceiling cannot be
        // measured by a build that never reaches the old one: the first
        // version of this test ran an unmodded rifle, which procs no
        // Corrosive at all, and both sides came back 16,296.
        let pool = crate::data::mods::pool_for_weapon("braton_prime");
        let refs: Vec<&crate::model::ModDef> = ["infected_clip", "stormbringer",
            "rifle_aptitude", "high_voltage", "malignant_force"]
            .iter()
            .filter_map(|id| pool.iter().find(|m| m.id == *id))
            .collect();
        let panel =
            crate::build::loadout::resolve(&base, &refs, crate::model::StackPolicy::Emergent);
        let mut arena = crate::arena::Arena::training(20.0);
        // AN ARMOURED TARGET, because every effect here is about armour.
        arena.target.base_armor = 500.0;
        arena.tenno = tenno;
        FightParams::from_panel(&panel, &arena, &crate::data::arcanes::ArcaneFx::none())
    };
    let neutral = crate::data::tenno::default_tenno().clone();
    let dmg = |t: crate::data::tenno::Tenno| {
        monte_carlo(&build(t), 40, 0x5EED).mean_effective_damage
    };
    let plain = dmg(neutral.clone());

    // ONE Corrosive Projection is -18% armour; FOUR is -72%, which the
    // aura's own page states as the squad maximum.
    let mut solo = neutral.clone();
    solo.auras = vec![AuraPick { id: "corrosive_projection".into(), count: 1 }];
    let mut squad = neutral.clone();
    squad.auras = vec![AuraPick { id: "corrosive_projection".into(), count: 4 }];
    let (one, four) = (dmg(solo), dmg(squad));
    assert!(one > plain, "one projection helps: {plain:.0} -> {one:.0}");
    assert!(four > one, "four help more: {one:.0} -> {four:.0}");

    // …AND THE CEILING. Five Tauforged Emeralds are +15 stacks, which takes
    // the cap from 10 to 25 — past the 14 that strips all of the armour.
    let mut shards = neutral.clone();
    shards.shards = (0..5)
        .map(|_| ShardPick {
            shard: "emerald_archon_shard".into(),
            effect: "corrosion_stack_cap".into(),
            tauforged: true,
        })
        .collect();
    let capped = dmg(shards);
    assert!(capped > plain,
        "a raised corrosion ceiling strips more armour: {plain:.0} -> {capped:.0}");

    // THE NEGATIVE CONTROL, and it is the one that matters: the NEUTRAL
    // player brings none of this, which is the fight the board is scored
    // under. A default that quietly carried an aura would move every stored
    // row and nothing would say so.
    assert!(neutral.auras.is_empty() && neutral.shards.is_empty(),
        "the neutral player brings no Warframe");
}

/// A PUNCHED HEADSHOT IS CARRIED; A BOUNCE'S IS ROLLED.
///
/// The two are different mechanics and this is where they differ most. Punch through is the SAME round still flying in a
/// STRAIGHT LINE, and this plane holds it at one height — so a round that
/// entered a head enters the head of whatever is behind it, and one that
/// entered a body enters bodies. A BOUNCE leaves at a new angle, so where
/// it lands next is independent and gets its own roll.
///
/// It read `headshot: true, part_factor: 1.0`, wrong in both directions at
/// once: every punched body counted as a headshot for the conditions that
/// read one even when the shot was a body hit, and none of them took the
/// head's MULTIPLIER when it was.
#[test]
fn a_punched_body_inherits_the_headshot_and_a_bounce_does_not() {
    let build = |head: bool| {
        let base = crate::model::WeaponBase::from_data("braton_prime", false, &[]);
        let refs: Vec<&crate::model::ModDef> = Vec::new();
        let panel =
            crate::build::loadout::resolve(&base, &refs, crate::model::StackPolicy::Emergent);
        let mut arena = crate::arena::Arena::training(10.0);
        arena.others = (1..=3)
            .map(|i| crate::formation::FoeSpec {
                id: String::new(),
                params: Foe::training_dummy(),
                body_parts: BodyPart::humanoid(),
                at: crate::rules::space::Vec2::new(
                    0.0,
                    crate::rules::space::CONTACT_RANGE_M * (1.0 + i as f64),
                ),
            })
            .collect();
        let mut p =
            FightParams::from_panel(&panel, &arena, &crate::data::arcanes::ArcaneFx::none());
        p.punch_through_m = 2.0;
        // THE AIMED PELLET, pinned: one part, head or body, so the only
        // thing moving between the two runs is what the round entered.
        p.body_parts = vec![BodyPart {
            name: if head { "head".into() } else { "body".into() },
            aim_weight: 1.0,
            multiplier: if head { 3.0 } else { 1.0 },
            is_head: head,
            is_weak_point: head,
            crit_bonus: false,
            ..Default::default()
        }];
        p
    };
    let dmg = |head: bool| {
        let r = run_once(&build(head), &mut Rng::new(0x5EED));
        // EVERY BODY BUT THE AIMED ONE: the aimed body's own multiplier is
        // the thing being pinned, so counting it would measure the pin.
        (r.taken.by_body().0[1..4].iter().sum::<f64>(), r.taken.touched())
    };
    let (body, nb) = dmg(false);
    let (heads, nh) = dmg(true);
    assert_eq!((nb, nh), (4, 4), "the same four bodies either way");
    // A 3x HEAD, CARRIED. Not exactly 3x — the punched bodies also take
    // their own falloff and their own mitigation — but far past the noise,
    // and it must be a RISE rather than the 1.0 the old code pinned them to.
    assert!(heads > body * 2.0,
        "a punched body inherits the head: {body:.0} -> {heads:.0}");
    // THE OTHER HALF IS NOT COVERED HERE, and saying so is the point. The
    // instance also carries a headshot FLAG, and the only thing it decides
    // is whether the hit passes a gated SHIELD — which needs a shielded
    // target, and varying the aimed part changes `raw` at the same time, so
    // one engagement cannot separate the two. The flag was `true`
    // unconditionally until 2026-08-21; it is `head_direct` now on the same
    // reasoning as the multiplier above.
}

/// PUNCH THROUGH REACHES THE BODY BEHIND, and the budget decides how many.
///
/// A COUNT, not a total, for the reason the Ocucor test gives: two bodies
/// and three bodies can deal the same damage and only one of them is the
/// weapon. The arrangement is a COLUMN — bodies stacked along the aim line,
/// which is the only place punch-through reaches anybody — at contact
/// spacing, so the thresholds are the wiki table's own.
#[test]
fn punch_through_reaches_the_body_behind_and_the_budget_says_how_many() {
    let build = |n: usize, pt: f64| {
        let base = crate::model::WeaponBase::from_data("braton_prime", false, &[]);
        let refs: Vec<&crate::model::ModDef> = Vec::new();
        let panel =
            crate::build::loadout::resolve(&base, &refs, crate::model::StackPolicy::Emergent);
        let mut arena = crate::arena::Arena::training(10.0);
        // A COLUMN BEHIND THE TARGET, each one contact-spaced from the last
        // — `Arena::training` puts the aimed body on the y axis, so these
        // stand directly behind it.
        arena.others = (1..=n)
            .map(|i| crate::formation::FoeSpec {
                id: String::new(),
                params: Foe::training_dummy(),
                body_parts: BodyPart::humanoid(),
                at: crate::rules::space::Vec2::new(
                    0.0,
                    crate::rules::space::CONTACT_RANGE_M * (1.0 + i as f64),
                ),
            })
            .collect();
        let mut p =
            FightParams::from_panel(&panel, &arena, &crate::data::arcanes::ArcaneFx::none());
        p.punch_through_m = pt;
        p
    };
    // THE TABLE, on a real engagement: 0.4 m reaches nobody behind, 0.5
    // reaches one, 1.0 reaches two.
    for (pt, want) in [(0.0, 1), (0.4, 1), (0.5, 2), (1.0, 3), (2.0, 5)] {
        let r = run_once(&build(4, pt), &mut Rng::new(0x5EED));
        assert_eq!(
            r.taken.touched(), want,
            "{pt} m of punch through: {:?}", &r.taken.by_body().0[..5]
        );
    }
    // …AND ONLY ALONG THE LINE. Punch through penetrates what is in FRONT
    // of the shot; it does not widen it.
    let mut side = build(0, 9.0);
    side.others = vec![crate::formation::FoeSpec {
        id: String::new(),
        params: Foe::training_dummy(),
        body_parts: BodyPart::humanoid(),
        at: crate::rules::space::Vec2::new(6.0, 4.0),
    }];
    assert_eq!(run_once(&side, &mut Rng::new(0x5EED)).taken.touched(), 1);
}

/// ARDENT TRIGGER PAYS OFF A COLUMN AND NOTHING OFF A LONE TARGET.
///
/// *"On Punch Through Hit: +40% Fire Rate for 6 seconds."* The trigger asks
/// for a body BEHIND the one you hit, so a one-target ruler is where this
/// perk is worth exactly zero — and the Paris Prime carries 3 m of innate
/// punch through, which is what makes the column reachable with no mod in.
///
/// ON A BOW THE RATE IS THE DRAW, so the whole of what the buff buys is
/// shorter charge time. That is why this is a SHOT COUNT and not a damage
/// total: the perk moves how often the weapon fires and nothing about what
/// a shot is worth, and a damage assertion would be reading the wrong
/// number for the right reason.
#[test]
fn ardent_trigger_buys_draw_speed_and_only_against_a_column() {
    let shots = |evo: &[&str], behind: usize| {
        let base = crate::model::WeaponBase::from_data("paris_prime", true, evo);
        let refs: Vec<&crate::model::ModDef> = Vec::new();
        let panel =
            crate::build::loadout::resolve(&base, &refs, crate::model::StackPolicy::Emergent);
        let mut arena = crate::arena::Arena::training(10.0);
        arena.others = (1..=behind)
            .map(|i| crate::formation::FoeSpec {
                id: String::new(),
                params: Foe::training_dummy(),
                body_parts: BodyPart::humanoid(),
                at: crate::rules::space::Vec2::new(
                    0.0,
                    crate::rules::space::CONTACT_RANGE_M * (1.0 + i as f64),
                ),
            })
            .collect();
        let p = FightParams::from_panel(&panel, &arena, &crate::data::arcanes::ArcaneFx::none());
        monte_carlo(&p, 8, 0x5017).mean_shots
    };
    let perk = ["paris_prime_ardent_trigger"];

    // A LONE TARGET EARNS IT NOTHING — the mechanic, not an admission.
    let alone = shots(&perk, 0);
    assert!(
        (alone - shots(&[], 0)).abs() / alone < 1e-6,
        "nothing behind the target, so nothing to punch through: {alone} against {}",
        shots(&[], 0)
    );

    // …AND A COLUMN EARNS IT EVERY SHOT. 40% off a 0.5 s draw is the whole
    // gain, so the count rises by less than 40% — the reload and the
    // between-shot time it does not touch are the rest of the cycle.
    let (with, without) = (shots(&perk, 2), shots(&[], 2));
    assert!(
        with > without * 1.02,
        "a column arms it every shot: {with} against {without}"
    );
    assert!(
        with < without * 1.40,
        "…and it can only buy the DRAW, not the whole cycle: {with} against {without}"
    );
}

/// A RANGE IS A WALL FOR THE BODIES A SHOT PUNCHES THROUGH TOO.
///
/// The gate was computed ONCE, off the aimed body's gap, and every body
/// behind it was punched through at whatever distance it stood — so a 25 m
/// beam reached the whole of the multi-target ruler's column, the last rank
/// 54.4 m away, and a beam-range card bought nothing in a crowd.
///
/// A COUNT, not a total, for the reason the test above it gives: the
/// question is who the beam REACHED.
#[test]
fn a_beams_range_is_a_wall_for_the_bodies_behind_as_well() {
    let touched = |mods: &[&str]| {
        let base = crate::model::WeaponBase::from_data("phantasma_prime", false, &[]);
        let pool = crate::data::mods::pool_for_weapon("phantasma_prime");
        let refs: Vec<&crate::model::ModDef> = mods
            .iter()
            .map(|m| pool.iter().find(|d| d.id == *m).unwrap_or_else(|| panic!("{m}")))
            .collect();
        let panel =
            crate::build::loadout::resolve(&base, &refs, crate::model::StackPolicy::Emergent);
        let mut arena = crate::arena::Arena::training(10.0);
        // THE RULER'S OWN COLUMN — a body every 3 m, out to 36 m, which is
        // half again the weapon's 25 m reach.
        arena.others = (1..=12)
            .map(|i| crate::formation::FoeSpec {
                id: String::new(),
                params: Foe::training_dummy(),
                body_parts: BodyPart::humanoid(),
                at: crate::rules::space::Vec2::new(0.0, 3.0 * f64::from(i)),
            })
            .collect();
        let p = FightParams::from_panel(&panel, &arena, &crate::data::arcanes::ArcaneFx::none());
        assert!(p.range_m.is_finite(), "the wall is a number: {}", p.range_m);
        run_once(&p, &mut Rng::new(0x5EED)).taken.touched()
    };
    let bare = touched(&[]);
    assert!(
        bare < 13,
        "a 25 m beam cannot reach a body 36 m away: {bare} of 13 bodies"
    );
    // …AND THE CARD THAT MOVES THE WALL IS WORTH A BODY. Sinister Reach is
    // the one mod in the pool that buys beam range, and a crowd is the only
    // place it can be worth anything at all.
    let reaching = touched(&["sinister_reach"]);
    assert!(
        reaching > bare,
        "beam range buys bodies in a column: {reaching} against {bare}"
    );
}

/// ONE ROUND, ONE ANSWER, ALL THE WAY DOWN THE COLUMN.
///
/// Punch through is the same round still flying at one height, so a round
/// that entered a head enters the head of whatever is behind it and one
/// that entered a body stays a body shot the whole way. The DAMAGE has said
/// so since the head factor started travelling inside `raw_per_bucket`; the
/// RECORD did not, because a spread row was built as Head-or-Direct and
/// never Crit — so a body a shot punched through took the crit and popped a
/// white number for it.
///
/// ASSERTED ON THE STREAM, not on a total: the question is whether the rows
/// one tick writes agree, and a sum cannot be asked that. THE PART agrees; the
/// CRIT need not, since every body the round reaches rolls its own (M119: two
/// bodies punched read five numbers, each its own crit).
#[test]
fn one_round_pops_the_same_kind_of_number_on_every_body_it_crosses() {
    let base = crate::model::WeaponBase::from_data("phantasma_prime", false, &[]);
    let panel = crate::build::loadout::resolve(&base, &[], crate::model::StackPolicy::Emergent);
    let mut arena = crate::arena::Arena::training(6.0);
    arena.others = (1..=4)
        .map(|i| crate::formation::FoeSpec {
            id: String::new(),
            params: Foe::training_dummy(),
            body_parts: BodyPart::humanoid(),
            at: crate::rules::space::Vec2::new(0.0, 3.0 * f64::from(i)),
        })
        .collect();
    let p = FightParams::from_panel(&panel, &arena, &crate::data::arcanes::ArcaneFx::none());
    let rec = record(&p, 0x5EED, 0.0, 6.0, 60_000, 0);
    // WHAT EACH INSTANT POPPED — the round's own rows only, since a status
    // tick is on its own clock and not on this one.
    let mut per_tick: std::collections::BTreeMap<u64, std::collections::BTreeSet<String>> =
        std::collections::BTreeMap::new();
    let mut crits = 0;
    for e in rec.events() {
        let crate::record::Kind::Damage(d) = &e.kind else { continue };
        if !matches!(
            d.origin,
            crate::record::Origin::Own | crate::record::Origin::PunchThrough
        ) {
            continue;
        }
        if d.origin == crate::record::Origin::PunchThrough && d.crit_tier > 0 {
            crits += 1;
        }
        let part = match d.kind {
            crate::record::PopKind::Head | crate::record::PopKind::HeadCrit => "head",
            _ => "body",
        };
        per_tick.entry((e.t * 1000.0).round() as u64).or_default().insert(part.to_string());
    }
    assert!(per_tick.len() > 20, "the fight ran: {} ticks", per_tick.len());
    let split: Vec<_> = per_tick.iter().filter(|(_, k)| k.len() > 1).collect();
    assert!(
        split.is_empty(),
        "one round, one answer — these instants disagreed: {split:?}"
    );
    // …AND THE CRIT IS ON THE ROW, not merely inside the number. Without
    // this the assertion above passes on a stream that calls every punched
    // hit a plain one.
    assert!(crits > 0, "a punched body's crit is drawn as a crit");
}

/// A PUNCHED BODY'S BURN IS THE SAME SIZE AS THE AIMED BODY'S.
///
/// Heat and Blast read the hit's weak point — measured, MEASUREMENTS M54 —
/// and their payloads are built from the MODDED BASE, which carries no head
/// factor. Punch through reads 1.0 for its hit on purpose (the multiplier
/// is already inside the raw it was handed), and that 1.0 reached the
/// payloads too: a punched body burned for a third of the aimed body's on a
/// ruler whose own rule is that a punched body IS a weak-point hit.
///
/// TOXIN IS THE SECOND READING OF THE SAME CLAIM. It reads the weak point
/// too (M91), so it must land symmetric for the same reason Heat does —
/// where it was once the control that could not move at all.
#[test]
fn a_punched_bodys_burn_is_the_size_the_aimed_bodys_is() {
    let burn = |element: &str| {
        let base = crate::model::WeaponBase::from_data("phantasma_prime", false, &[]);
        let pool = crate::data::mods::pool_for_weapon("phantasma_prime");
        let refs: Vec<&crate::model::ModDef> = [element]
            .iter()
            .map(|m| pool.iter().find(|d| d.id == *m).unwrap_or_else(|| panic!("{m}")))
            .collect();
        let panel =
            crate::build::loadout::resolve(&base, &refs, crate::model::StackPolicy::Emergent);
        // LONG ENOUGH that the two bodies' own crit rolls average out.
        let mut arena = crate::arena::Arena::training(120.0);
        arena.others = vec![crate::formation::FoeSpec {
            id: String::new(),
            params: Foe::training_dummy(),
            body_parts: BodyPart::humanoid(),
            at: crate::rules::space::Vec2::new(0.0, crate::rules::space::CONTACT_RANGE_M * 2.0),
        }];
        let mut p =
            FightParams::from_panel(&panel, &arena, &crate::data::arcanes::ArcaneFx::none());
        // EVERY SHOT ON THE HEAD, which is the rulers' own rule and the only
        // aim under which this question has an answer at all.
        p.body_parts = vec![BodyPart {
            name: "head".into(),
            aim_weight: 1.0,
            multiplier: 3.0,
            is_head: true,
            is_weak_point: true,
            crit_bonus: true,
            ..Default::default()
        }];
        let r = run_once(&p, &mut Rng::new(0x5EED));
        let (aimed, behind) = (r.taken.by_body().0[0], r.taken.by_body().0[1]);
        assert!(behind > 0.0, "{element}: the beam reaches the body behind");
        aimed / behind
    };
    // Heat is the one that moved: 1.88 before, and the burn is most of the
    // damage on a build whose only element is one.
    let heat = burn("incendiary_coat");
    assert!(
        (heat - 1.0).abs() < 0.15,
        "the same round, so the same burn: aimed/behind = {heat}"
    );
    let toxin = burn("toxic_barrage");
    assert!(
        (toxin - 1.0).abs() < 0.15,
        "…and the other family member lands the same, for the same reason: {toxin}"
    );
}

/// A MERGED BEAM'S STATUSES ARE THE SAME SIZE ON THE BODY BEHIND.
///
/// Multishot on a continuous weapon merges into ONE bigger tick and its
/// ModifiedBase carries the merge, which is what makes a damaging status
/// *"affected twice by multishot"*. Every spread was handed the UNMERGED
/// base, so a body a beam punched through took the same HIT and a DoT
/// `beam_merge` times smaller — on the multi-target ruler the aimed Thrax
/// read twice the damage of the one standing behind it, out of a Toxin tick
/// of 1778 against 32.6.
///
/// A RATIO OF TOTALS, and a training dummy so the two bodies differ in
/// nothing else: same target, no armour, neither of them dies.
#[test]
fn a_merged_beams_statuses_are_the_same_size_on_the_body_behind() {
    let base = crate::model::WeaponBase::from_data("phantasma_prime", false, &[]);
    let pool = crate::data::mods::pool_for_weapon("phantasma_prime");
    // MULTISHOT AND SOMETHING THAT BURNS: the weapon's own Radiation leaves
    // no DoT, so the merge has nothing to be read off without a Toxin card.
    let refs: Vec<&crate::model::ModDef> = ["hells_chamber", "toxic_barrage"]
        .iter()
        .map(|m| pool.iter().find(|d| d.id == *m).unwrap_or_else(|| panic!("{m}")))
        .collect();
    let panel = crate::build::loadout::resolve(&base, &refs, crate::model::StackPolicy::Emergent);
    let mut arena = crate::arena::Arena::training(10.0);
    arena.others = vec![crate::formation::FoeSpec {
        id: String::new(),
        params: Foe::training_dummy(),
        body_parts: BodyPart::humanoid(),
        at: crate::rules::space::Vec2::new(0.0, crate::rules::space::CONTACT_RANGE_M * 2.0),
    }];
    let mut p = FightParams::from_panel(&panel, &arena, &crate::data::arcanes::ArcaneFx::none());
    p.body_parts = mono_body(1.0);
    p.others[0].body_parts = mono_body(1.0);
    p.base_crit_chance = 0.0;
    if let Some(inputs) = p.critical_inputs.as_mut() { inputs.set_supplied_chance(p.base_crit_chance, p.unmodded_crit_chance); }
    p.status_chance = 0.0;
    p.forced_procs = vec![DamageType::Toxin];
    assert!(p.infinite_body_punch_through, "the innate body punch through reaches it");
    let r = run_once(&p, &mut Rng::new(0x5EED));
    let (aimed, behind) = (r.taken.by_body().0[0], r.taken.by_body().0[1]);
    assert!(behind > 0.0, "the beam reaches the body behind at all");
    assert!(
        (behind / aimed - 1.0).abs() < 0.15,
        "the same round, so the same damage: {aimed} aimed against {behind} behind"
    );
}

/// AN AoE ATTACK TAKES NO PUNCH THROUGH, from its weapon or from a mod.
///
/// The punch-through page's own catalog rule, both halves: *"weapon
/// projectiles with an area of effect (AoE) component will not Punch
/// Through enemies or level geometry at all"*, and *"Projectile AoE weapons
/// cannot have their Punch Through stat modified"*. So a Shred on a grenade
/// launcher is worth literally nothing — which is a thing to SAY, not a
/// number to quietly add up.
#[test]
fn an_aoe_attack_takes_no_punch_through_from_a_mod() {
    // The MOD POOL is the parent weapon's — an Incarnon form is a form of a
    // gun, not a gun of its own (AGENTS.md: "a form inherits its weapon").
    let panel = |w: &str, pool_of: &str, mods: &[&str]| {
        let base = crate::model::WeaponBase::from_data(w, false, &[]);
        let pool = crate::data::mods::pool_for_weapon(pool_of);
        let refs: Vec<&crate::model::ModDef> = mods
            .iter()
            .map(|m| pool.iter().find(|d| d.id == *m).unwrap_or_else(|| panic!("{m}")))
            .collect();
        crate::build::loadout::resolve(&base, &refs, crate::model::StackPolicy::Emergent)
    };
    // A RIFLE TAKES IT: Primed Shred is +2.2 m at max rank.
    let bare = panel("braton_prime", "braton_prime", &[]);
    let shred = panel("braton_prime", "braton_prime", &["primed_shred"]);
    assert!((bare.punch_through_m - 0.0).abs() < 1e-9);
    assert!(shred.punch_through_m > 2.0, "{}", shred.punch_through_m);

    // A BEAM WITH AN AoE COMPONENT DOES NOT EITHER, and only its own page
    // says so: the Torid's Incarnon form carries no `radial:` and no
    // `lingering:`, so the class rule about AoE PROJECTILES does not reach
    // it — *"Punch Through mods have no effect on the behavior of the
    // beam"* is a declaration in the entry (`punch_through_mods: false`).
    // It is the case that proves the shape cannot be the whole rule.
    let inc_bare = panel("torid_incarnon", "torid", &[]);
    let inc_shred = panel("torid_incarnon", "torid", &["primed_shred"]);
    assert!(inc_bare.radial.is_none() && inc_bare.lingering.is_none(),
        "the fixture must be the case the class rule would get wrong");
    assert!((inc_shred.punch_through_m - 0.0).abs() < 1e-9,
        "the Incarnon beam takes no punch through: {}", inc_shred.punch_through_m);

    // NOR THE VECTIS INCARNON'S ROUND: no `radial:` either, and its page
    // locks its punch through to 0 — a mod, or the evolution's channeled +2,
    // reaches only the base form.
    for (inc, pool) in [("vectis_incarnon", "vectis"), ("vectis_prime_incarnon", "vectis_prime")] {
        let shred = panel(inc, pool, &["primed_shred"]);
        assert!(shred.radial.is_none(), "the fixture must be the case the class rule would get wrong");
        assert!((shred.punch_through_m - 0.0).abs() < 1e-9,
            "{inc} takes no punch through: {}", shred.punch_through_m);
    }

    // NOR A PROJECTILE WHOSE EXPLOSION IS UNMODELLED: the rule is the game's,
    // and an entry that carries the blast as its own damage, or not at all,
    // still holds the lock.
    {
        let w = "riot_848";
        let shred = panel(w, w, &["seeker"]);
        assert!(shred.radial.is_none(), "the fixture must be the case the class rule would get wrong");
        assert!((shred.punch_through_m - 0.0).abs() < 1e-9, "{w} takes no punch through: {}", shred.punch_through_m);
    }
    for w in ["angstrum", "prisma_angstrum", "castanas", "sancti_castanas", "talons"] {
        let shred = panel(w, w, &["seeker"]);
        assert!(shred.radial.is_some(), "{w} models its radial detonation");
        assert!((shred.punch_through_m - 0.0).abs() < 1e-9, "{w} takes no punch through: {}", shred.punch_through_m);
    }

    // …AND A HITSCAN ROUND THAT EXPLODES TAKES THEM: the lock is for
    // projectiles, and the Trumna's page says its primary fire's explosion
    // stays on the first object hit while the round goes on.
    for w in ["trumna", "trumna_prime"] {
        let shred = panel(w, w, &["primed_shred"]);
        assert!(shred.radial.is_some(), "the fixture must be the case the class rule would get wrong");
        assert!((shred.punch_through_m - 2.2).abs() < 1e-9, "{w} takes punch through: {}", shred.punch_through_m);
    }

    // THE TORID'S BASE FORM DOES NOT — it explodes on first contact.
    let torid_bare = panel("torid", "torid", &[]);
    let torid_shred = panel("torid", "torid", &["primed_shred"]);
    assert!(torid_bare.lingering.is_some(), "the fixture must be an AoE weapon");
    assert!((torid_shred.punch_through_m - torid_bare.punch_through_m).abs() < 1e-9,
        "an AoE attack's punch through cannot be modified: {} vs {}",
        torid_shred.punch_through_m, torid_bare.punch_through_m);
}

/// THE OCUCOR REACHES FIVE BODIES AND NO MORE — one beam and four tendrils. The COUNT is the claim a formation exists to make,
/// and a total cannot make it: five bodies and six bodies can deal the same
/// damage and only one of them is the weapon.
#[test]
fn the_ocucor_reaches_exactly_five_bodies() {
    let build = |n: usize, tendrils: u32| {
        let base = crate::model::WeaponBase::from_data("ocucor", false, &[]);
        let refs: Vec<&crate::model::ModDef> = Vec::new();
        let panel =
            crate::build::loadout::resolve(&base, &refs, crate::model::StackPolicy::Emergent);
        let mut arena = crate::arena::Arena::training(10.0);
        // A LINE ACROSS THE FRONT, all inside the tendrils' 20 m and their
        // 40 degree cone off the reticle.
        arena.others = (1..=n)
            .map(|i| crate::formation::FoeSpec {
                id: String::new(),
                params: Foe::training_dummy(),
                body_parts: BodyPart::humanoid(),
                at: crate::rules::space::Vec2::new(i as f64 * 0.7, 4.0),
            })
            .collect();
        let mut p =
            FightParams::from_panel(&panel, &arena, &crate::data::arcanes::ArcaneFx::none());
        p.tendrils_initial = tendrils;
        p.tendrils_held = true;
        p
    };
    // EIGHT BODIES ON THE FLOOR, four tendrils up: five take damage.
    let r = run_once(&build(8, 4), &mut Rng::new(0x5EED));
    assert_eq!(r.taken.touched(), 5, "{:?}", &r.taken.by_body().0[..9]);
    // …and it is the AIMED one plus the four nearest the reticle, in order.
    assert!(r.taken.by_body().0[0] > 0.0, "the beam's own body");
    assert!(r.taken.by_body().0[1..=4].iter().all(|d| *d > 0.0), "the four tendrils");
    assert!(r.taken.by_body().0[5..=8].iter().all(|d| *d == 0.0), "and nobody else");

    // FEWER TENDRILS REACH FEWER BODIES, one for one — which is what says
    // the count is the tendrils' and not the formation's.
    for up in 0..=4u32 {
        assert_eq!(
            run_once(&build(8, up), &mut Rng::new(0x5EED)).taken.touched(),
            1 + up as usize,
            "{up} tendrils"
        );
    }
    // …AND A SHORT FORMATION IS NOT PADDED: two bodies is two, however many
    // tendrils are up.
    assert_eq!(run_once(&build(1, 4), &mut Rng::new(0x5EED)).taken.touched(), 2);
}

/// A CONE IS SPELLED ONE WAY. Ten entries carried BOTH a parsed
/// `spread: {min_deg, max_deg}` and a flat `spread_min_deg`/`spread_max_deg`
/// that no code read — the second spelling arrived with the intake on
/// 2026-08-15 beside a hand-transcribed one nobody had removed.
///
/// Two of the ten DISAGREED, and the unparsed one was wrong in the way this
/// repo has on the record: `furis_incarnon` and `mk1_furis_incarnon` had
/// their BASE form's 1/8 written on them, where the wiki module gives the
/// Incarnon attack 5/15. That is the Larkspur error again (AGENTS.md §"A
/// FORM INHERITS ITS WEAPON"), and it survived because nothing could see
/// the field — which is the whole argument for one spelling.
#[test]
fn a_cone_is_spelled_one_way() {
    for path in crate::data::files_under("weapons/") {
        let text = path.1;
        assert!(
            !text.contains("spread_min_deg") && !text.contains("spread_max_deg"),
            "{}: carries a second, unparsed spelling of its cone — `spread:` is the one",
            path.0
        );
    }
}

/// THE CHILL LADDER, AGAINST THE MEASURED TABLE.
///
/// Laetum base form (crit multiplier 2.2), Lavos's +200% Cold, every shot
/// on a Demolisher's torso — a target that cannot freeze, so the ladder can
/// be walked one stack at a time all the way to ten. Non-crit held at 192
/// (192.3 before the display rounded it) and the crit read:
///
/// | stacks | crit | crit/192.3 | ladder |
/// |---|---|---|---|
/// | 0  | 423 | 2.20 | 0.00 |
/// | 1  | 442 | 2.30 | 0.10 |
/// | 2  | 452 | 2.35 | 0.15 |
/// | 3  | 462 | 2.40 | 0.20 |
/// | 5  | 481 | 2.50 | 0.30 |
/// | 10 | 529 | 2.75 | 0.55 |
///
/// Every row lands within half a point of `2.2 + 0.10 + 0.05 x (n - 1)`,
/// including the TENTH rung — which is one past the published table and was
/// briefly capped away on a wiki inference. MEASUREMENTS M46.
#[test]
fn the_chill_ladder_matches_the_measured_table() {
    for (stacks, want) in [(0, 0.00), (1, 0.10), (2, 0.15), (3, 0.20), (5, 0.30), (10, 0.55)] {
        let d = chill(stacks, None, true, false); // cannot freeze: walk to ten
        assert!(
            (d.chill_cd_bonus() - want).abs() < 1e-9,
            "{stacks} stacks: {} against a measured {want}",
            d.chill_cd_bonus()
        );
    }
}

/// …AND A HIT IS SCALED BY THE STACKS THAT WERE ALREADY THERE, not by the
/// one it is about to apply.
///
/// It is the rule that reads the measured table straight: the shot fired
/// into a target at 0 stacks — the one that takes it to 1 — came back 423,
/// which is the bare 2.2 multiplier. Its own Cold proc did not pay it.
///
/// It also explains a reading that looked like a fault: the same weapon on
/// the same target alternated between 423 and 529 with an unchanged
/// non-crit, which is not a bonus flickering but the first shot into a
/// fresh target (0 stacks) beside a shot once the ladder was full (10).
///
/// THE ENGINE ALREADY DID THIS and now knows why: `cd_abs` is read at the
/// top of the pellet body, before `settle_procs` applies that pellet's own
/// status. Earlier pellets of the SAME pull do count — they landed first.
#[test]
fn a_hit_reads_the_stacks_that_were_already_on_the_target() {
    let mut d = DebuffState::default();
    // The shot that takes a fresh target from 0 to 1 is scaled by 0.
    let before = d.chill_cd_bonus();
    d.apply_cold_proc(0.0, 1.0, false, None, true);
    let after = d.chill_cd_bonus();
    assert!((before - 0.00).abs() < 1e-9, "the 0 -> 1 shot sees nothing");
    assert!((after - 0.10).abs() < 1e-9, "and the NEXT one sees one stack");
}

/// THE END OF THE ENGAGEMENT DRAINS EVERY BODY, not just the aimed one.
///
/// Firing stops the moment a finite reserve runs dry, and the engagement runs
/// on to its clock — the tail. The aimed body was drained over it and nobody
/// else was, so a neighbour a beam punched through kept whatever was burning on
/// it at the last shot: pushed, recorded, and never paid.
///
/// A DRY RESERVE IS WHAT MAKES IT MEASURABLE. Between the last shot and the end
/// of a normal fight there is one shot's gap, and a DoT's share of it is inside
/// the noise; out of ammo at a fraction of the clock, the tail is most of the
/// engagement and the shortfall is the whole burn.
///
/// The ratio is the ruler `a_punched_bodys_burn_is_the_size_the_aimed_bodys_is`
/// already uses: a training dummy on both, so the two bodies differ in nothing
/// but which of them the shot was aimed at.
#[test]
fn the_tail_drains_the_crowd_and_not_only_the_aimed_body() {
    let base = crate::model::WeaponBase::from_data("phantasma_prime", false, &[]);
    let pool = crate::data::mods::pool_for_weapon("phantasma_prime");
    let refs: Vec<&crate::model::ModDef> = ["incendiary_coat"]
        .iter()
        .map(|m| pool.iter().find(|d| d.id == *m).unwrap_or_else(|| panic!("{m}")))
        .collect();
    let panel = crate::build::loadout::resolve(&base, &refs, crate::model::StackPolicy::Emergent);
    let mut arena = crate::arena::Arena::training(10.0);
    arena.others = vec![crate::formation::FoeSpec {
        id: String::new(),
        params: Foe::training_dummy(),
        body_parts: BodyPart::humanoid(),
        at: crate::rules::space::Vec2::new(0.0, crate::rules::space::CONTACT_RANGE_M * 2.0),
    }];
    let mut p = FightParams::from_panel(&panel, &arena, &crate::data::arcanes::ArcaneFx::none());
    p.body_parts = vec![BodyPart {
        name: "head".into(),
        aim_weight: 1.0,
        multiplier: 3.0,
        is_head: true,
        is_weak_point: true,
        crit_bonus: true,
        ..Default::default()
    }];
    // OUT OF AMMO EARLY, AND A LONG CLOCK AFTER IT.
    p.infinite_reserve = false;
    p.reserve_ammo = 60.0;
    p.duration_seconds = 30.0;
    // A guaranteed burn isolates tail drainage from random proc distribution.
    p.status_chance = 0.0;
    p.forced_procs = vec![DamageType::Heat];
    p.base_crit_chance = 0.0;
    if let Some(inputs) = p.critical_inputs.as_mut() { inputs.set_supplied_chance(p.base_crit_chance, p.unmodded_crit_chance); }

    let r = run_once(&p, &mut Rng::new(0x5EED));
    let (aimed, behind) = (r.taken.by_body().0[0], r.taken.by_body().0[1]);
    assert!(behind > 0.0, "the beam reaches the body behind");
    let ratio = aimed / behind;
    assert!(
        (ratio - 1.0).abs() < 0.15,
        "the same round leaves the same burn, and the tail owes both of them: \
         aimed {aimed} against {behind} behind (ratio {ratio})",
    );
}

/// A SHORT MEASUREMENT CONTINUED IS THE LONG ONE, to the bit: the optimizer's
/// screen fights the first runs of a candidate's stream and its full
/// measurement keeps them (`shard_onto`) rather than fighting them again.
#[test]
fn a_shard_continued_is_the_whole_run_to_the_bit() {
    let base = crate::model::WeaponBase::from_data("torid", false, &[]);
    let panel = crate::build::loadout::resolve(&base, &[], crate::model::StackPolicy::Emergent);
    let specs = crate::data::enemies::all();
    let unit = specs.iter().find(|e| e.id == "corrupted_heavy_gunner").unwrap();
    let mut arena = crate::arena::Arena::training(20.0);
    arena.target = unit
        .target_params(30, false, false, TargetMode::InstantRespawn)
        .expect("a level 30 unit is legal");
    let p = FightParams::from_panel(&panel, &arena, &crate::data::arcanes::ArcaneFx::none());
    const SEED: u64 = 0xBEEF_CAFE;
    let whole = monte_carlo(&p, 10, SEED);
    let short = shard(&p, 0, 2, SEED, false, &mut |_| {});
    let (cont, _) = shard_onto(&p, short, 2, 8, SEED, false, &mut |_| {}).finish(&p, 10);
    assert_eq!(format!("{cont:?}"), format!("{whole:?}"));
}

#[test]
fn planar_incarnon_base_form_does_not_chain_from_incarnon_beam() {
    let base_w = crate::model::WeaponBase::from_data("torid", false, &["torid_evo1_incarnon_form"]);
    let inc_w = crate::model::WeaponBase::from_data("torid_incarnon", false, &["torid_evo1_incarnon_form"]);
    let base_panel = crate::build::loadout::resolve(&base_w, &[], crate::model::StackPolicy::Emergent);
    let inc_panel = crate::build::loadout::resolve(&inc_w, &[], crate::model::StackPolicy::Emergent);
    let mut arena = crate::arena::Arena::training(6.0);
    let grid = crate::formation::Formation::grid(
        Foe::training_dummy(),
        BodyPart::humanoid(),
        3,
        3,
        3.0,
        arena.target_at,
    );
    arena.others = grid.foes.into_iter().skip(1).collect();
    let p = FightParams::incarnon_cycle_from_panels(
        &inc_panel,
        &base_panel,
        false,
        crate::fight::LockMode::Initial(0),
        &arena,
        &crate::data::arcanes::ArcaneFx::none(),
    );
    let rec = record(&p, 0x5EED, 0.0, 6.0, 20_000, 0);
    let transform_t = rec
        .events()
        .iter()
        .find(|e| matches!(e.kind, crate::record::Kind::TransformEnd { transmuted: true }))
        .map(|e| e.t)
        .expect("Torid must transform during a 6 s fight");
    let base_chains = rec
        .events()
        .iter()
        .filter(|e| {
            e.t < transform_t
                && matches!(&e.kind, crate::record::Kind::Damage(d) if d.origin == crate::record::Origin::Chain)
        })
        .count();
    let inc_chains = rec
        .events()
        .iter()
        .filter(|e| {
            e.t >= transform_t
                && matches!(&e.kind, crate::record::Kind::Damage(d) if d.origin == crate::record::Origin::Chain)
        })
        .count();
    assert_eq!(base_chains, 0, "base-form grenade shots must not fire Incarnon beam chains");
    assert!(inc_chains > 0, "Incarnon beam ticks must chain");
}

#[test]
fn planar_beam_chains_use_body_crit_not_headshot_crit_doubling() {
    let base = crate::model::WeaponBase::from_data("torid_incarnon", false, &["torid_evo1_incarnon_form"]);
    let pool = crate::data::mods::pool_for_weapon("torid_incarnon");
    let acuity = pool.iter().find(|d| d.id == "primary_acuity").expect("primary_acuity");
    let panel = crate::build::loadout::resolve(&base, &[acuity], crate::model::StackPolicy::Emergent);
    let mut arena = crate::arena::Arena::training(1.0);
    arena.body_parts = vec![BodyPart {
        name: "head".into(),
        multiplier: 3.0,
        aim_weight: 1.0,
        is_head: true,
        is_weak_point: true,
        crit_bonus: true,
        ..Default::default()
    }];
    arena.others = vec![crate::formation::FoeSpec {
        id: "e2".into(),
        params: Foe::training_dummy(),
        body_parts: arena.body_parts.clone(),
        at: crate::rules::space::Vec2::new(3.0, arena.target_at.y),
    }];
    let mut p = FightParams::from_panel(&panel, &arena, &crate::data::arcanes::ArcaneFx::none());
    let body_cd = p.crit_multiplier;
    p.base_crit_chance = 1.0;
    p.unmodded_crit_chance = 1.0;
    if let Some(inputs) = p.critical_inputs.as_mut() {
        inputs.set_supplied_chance(1.0, 1.0);
    }
    let rec = record(&p, 0x5EED, 0.0, 0.5, 5_000, 0);
    let own: Vec<_> = rec.events().iter().filter_map(|e| match &e.kind {
        crate::record::Kind::Damage(d) if d.origin == crate::record::Origin::Own => Some(d),
        _ => None,
    }).collect();
    let chains: Vec<_> = rec.events().iter().filter_map(|e| match &e.kind {
        crate::record::Kind::Damage(d) if d.origin == crate::record::Origin::Chain => Some(d),
        _ => None,
    }).collect();
    assert!(!own.is_empty() && !chains.is_empty());
    assert!(own.iter().all(|d| d.head && d.crit_damage > body_cd * 1.5));
    assert!(
        chains.iter().all(|d| !d.head && (d.crit_damage - body_cd).abs() < 1e-6),
        "planar chains must take body crit ({body_cd}) without 2x headshot crit or Acuity CC"
    );
}

#[test]
fn electricity_arc_stops_immediately_when_host_dies_while_gas_cloud_lingers() {
    let run_case = |dtype: DamageType| -> Vec<f64> {
        let mut p = FightParams {
            damage: DamageVector::new().with(dtype, 400.0),
            fire_rate: 2.0, // shot 1 at t = 0.0, shot 2 at t = 0.5
            magazine_size: 2.0,
            reload_seconds: 20.0, // no shots after t = 0.5
            status_chance: 0.0,
            forced_procs: vec![dtype],
            base_crit_chance: 0.0,
            unmodded_crit_chance: 0.0,
            crit_multiplier: 1.0,
            multishot: 1.0,
            duration_seconds: 6.0,
            body_parts: mono_body(1.0),
            // Host A survives shot 1 (400) + tick 0 (200) = 600 < 900, then dies on shot 2 at t = 0.5.
            foe: Foe {
                base_health: 900.0,
                mode: TargetMode::InstantRespawn,
                ..Foe::training_dummy()
            },
            others: vec![crate::formation::FoeSpec {
                id: "neighbour_b".into(),
                params: Foe {
                    base_health: 1e9,
                    mode: TargetMode::InfiniteHealth,
                    ..Foe::training_dummy()
                },
                body_parts: mono_body(1.0),
                at: crate::rules::space::Vec2::new(2.0, 0.0),
            }],
            target_at: crate::rules::space::Vec2::new(0.0, 0.0),
            ..bare(dtype)
        };
        p.dot_modified_base = Some(400.0);
        let rec = record(&p, 0x5EED, 0.0, 6.5, 5_000, 0);
        rec.events()
            .iter()
            .filter_map(|e| match &e.kind {
                crate::record::Kind::Damage(d)
                    if e.subject == Some(1)
                        && d.origin == crate::record::Origin::Status
                        && d.dtype == dtype =>
                {
                    Some(e.t)
                }
                _ => None,
            })
            .collect()
    };

    // Electricity: host A dies at t = 0.5 -> neighbour B gets tick 0 at t = 0.0 and ZERO ticks at t = 1..5.
    let elec_times = run_case(DamageType::Electricity);
    assert_eq!(
        elec_times.len(),
        1,
        "electricity arc must stop when host dies at t = 0.5; got ticks at {elec_times:?}"
    );
    assert!(elec_times[0].abs() < 1e-6, "only tick 0 at t = 0.0: {elec_times:?}");

    // Gas (contrast): host A dies at t = 0.5 -> lingering cloud continues pulsing on B at t = 1..5.
    let gas_times = run_case(DamageType::Gas);
    assert_eq!(
        gas_times.len(),
        6,
        "gas cloud must outlive host death and deliver all 6 ticks to B; got {gas_times:?}"
    );
    assert!(
        gas_times.iter().filter(|&&t| t > 0.5).count() == 5,
        "expected 5 lingering gas ticks after host died at t = 0.5: {gas_times:?}"
    );
}

#[test]
fn magnetic_break_electricity_dies_with_host_and_never_leaks_on_lethal_break() {
    use crate::fight::debuffs::DebuffState;
    use crate::fight::pools::BrokenPool;
    use crate::fight::procs::drain_area_procs;
    use crate::fight::stacks::push_break_proc;
    use crate::fight::target_state::{Body, TargetState};
    use crate::fight::ticks::process_ticks;

    let run_break = |host_health: f64, kill_at_half: bool| -> Vec<f64> {
        let mut p = FightParams {
            damage: DamageVector::new().with(DamageType::Impact, 100.0),
            body_parts: mono_body(1.0),
            foe: Foe {
                base_health: host_health,
                base_overguard: 100_000.0,
                mode: TargetMode::InstantRespawn,
                ..Foe::training_dummy()
            },
            others: vec![crate::formation::FoeSpec {
                id: "neighbour_b".into(),
                params: Foe {
                    base_health: 1e9,
                    mode: TargetMode::InfiniteHealth,
                    ..Foe::training_dummy()
                },
                body_parts: mono_body(1.0),
                at: crate::rules::space::Vec2::new(2.0, 0.0),
            }],
            target_at: crate::rules::space::Vec2::new(0.0, 0.0),
            ..bare(DamageType::Impact)
        };
        p.dot_modified_base = Some(100.0);
        let mut bodies = vec![
            Body {
                irradiate: Default::default(),
                state: TargetState::spawn(&p.foe, p.target_at),
                debuffs: DebuffState::default(),
                fallen: false,
            },
            Body {
                irradiate: Default::default(),
                state: TargetState::spawn(&p.others[0].params, p.others[0].at),
                debuffs: DebuffState::default(),
                fallen: false,
            },
        ];
        bodies[0].state.overguard = 0.0;
        bodies[0].debuffs.disrupt = vec![6.0; 10];
        let mut area = AreaProcs::new(crate::rules::space::Neighbours::build(&p.body_positions()));
        let mut w = windows_for(&p);
        let mut gal = GalStacks::default();
        let mut arc = ArcRuntime::init(&p);
        let mut r = RunResult::default();
        let mut rec = crate::record::Record::window(0.0, 10.0, 1000, 0);
        let mut rng_s = Rng::new(1);

        let b0 = &mut bodies[0];
        let _ = push_break_proc(
            &mut b0.debuffs, Seat::WIELDER, &p, 0.0, BrokenPool::Overguard,
            &p, &p.foe, &mut b0.state, &mut gal, &mut arc, &mut r, &mut rec,
            &mut rng_s, 0.0, 0,
        );
        // Settle tick 0 at t = 0.01 and drain to neighbour B.
        process_ticks(
            &mut w, &mut bodies[0], &mut gal, &mut arc, 0.01,
            &p, &p, &mut r, &mut rec, &mut rng_s, &p.foe, 0,
        );
        drain_area_procs(
            &mut w, &mut bodies, &p, &p, &mut area,
            &mut gal, &mut arc, &mut r, &mut rec, 0.01, &mut rng_s,
        );
        if kill_at_half {
            bodies[0].debuffs.on_death(0.0, Seat::WIELDER, None, &p.foe);
        }
        // Settle remaining window through t = 6.0 and drain.
        process_ticks(
            &mut w, &mut bodies[0], &mut gal, &mut arc, 6.0,
            &p, &p, &mut r, &mut rec, &mut rng_s, &p.foe, 0,
        );
        drain_area_procs(
            &mut w, &mut bodies, &p, &p, &mut area,
            &mut gal, &mut arc, &mut r, &mut rec, 6.0, &mut rng_s,
        );
        rec.events()
            .iter()
            .filter_map(|e| match &e.kind {
                crate::record::Kind::Damage(d)
                    if e.subject == Some(1)
                        && d.origin == crate::record::Origin::Status
                        && d.dtype == DamageType::Electricity =>
                {
                    Some(e.t)
                }
                _ => None,
            })
            .collect()
    };

    // Case A: Host survives the 3% Overguard break hit (3000 < 50_000), dies at t = 0.5 -> B takes only tick 0.
    let survived_then_died = run_break(50_000.0, true);
    assert_eq!(
        survived_then_died.len(),
        1,
        "magnetic break electricity arc must stop once host dies: {survived_then_died:?}"
    );

    // Case B: Host dies on the same instant from the 3% Overguard break hit (3000 > 100) -> B takes ZERO ticks.
    let lethal_break = run_break(100.0, false);
    assert!(
        lethal_break.is_empty(),
        "lethal magnetic break must not leak electricity ticks to neighbours: {lethal_break:?}"
    );
}

#[test]
fn radial_status_pulses_do_not_pollute_neighbour_co_or_evict_other_gas_clouds() {
    use crate::fight::debuffs::DebuffState;
    use crate::fight::procs::{drain_area_procs, settle_procs, DEPTH_PROC};
    use crate::fight::scale::InstanceScale;
    use crate::fight::target_state::{Body, TargetState};
    use crate::fight::ticks::process_ticks;

    // 1. CO isolation + dual 10-stack Gas clouds without cross-cloud eviction on B.
    let mut p = FightParams {
        damage: DamageVector::new().with(DamageType::Gas, 200.0),
        body_parts: mono_body(1.0),
        foe: Foe { base_health: 1e9, mode: TargetMode::InfiniteHealth, ..Foe::training_dummy() },
        others: vec![
            // Body 1: neighbour B sitting between host A1 (body 0 at x=-2) and host A2 (body 2 at x=+2).
            crate::formation::FoeSpec {
                id: "b_centre".into(),
                params: Foe {
                    base_health: 1e9, mode: TargetMode::InfiniteHealth,
                    stack_caps: Some(crate::target::StackCaps { general: 4, impact: 3, puncture: 3 }),
                    ..Foe::training_dummy()
                },
                body_parts: mono_body(1.0),
                at: crate::rules::space::Vec2::new(0.0, 0.0),
            },
            // Body 2: second Gas host A2 at x=+2 (2 m from B, 4 m from A1).
            crate::formation::FoeSpec {
                id: "a2_host".into(),
                params: Foe { base_health: 1e9, mode: TargetMode::InfiniteHealth, ..Foe::training_dummy() },
                body_parts: mono_body(1.0),
                at: crate::rules::space::Vec2::new(2.0, 0.0),
            },
            // Body 3: bystander at 3.40 m from A1 (reach = 3.40 - 0.2 = 3.20 <= 3.3 m -> IN 1-stack Gas).
            crate::formation::FoeSpec {
                id: "edge_in".into(),
                params: Foe { base_health: 1e9, mode: TargetMode::InfiniteHealth, ..Foe::training_dummy() },
                body_parts: mono_body(1.0),
                at: crate::rules::space::Vec2::new(-5.40, 0.0),
            },
            // Body 4: bystander at 3.65 m from A1 (reach = 3.65 - 0.2 = 3.45 > 3.3 m -> OUT of 1-stack Gas, IN 2-stack Gas 3.6 m).
            crate::formation::FoeSpec {
                id: "edge_step".into(),
                params: Foe { base_health: 1e9, mode: TargetMode::InfiniteHealth, ..Foe::training_dummy() },
                body_parts: mono_body(1.0),
                at: crate::rules::space::Vec2::new(-5.65, 0.0),
            },
        ],
        target_at: crate::rules::space::Vec2::new(-2.0, 0.0),
        ..bare(DamageType::Gas)
    };
    p.dot_modified_base = Some(200.0);
    let make_bodies = |p: &FightParams| -> Vec<Body> {
        let mut v = vec![Body {
            irradiate: Default::default(),
            state: TargetState::spawn(&p.foe, p.target_at),
            debuffs: DebuffState::default(),
            fallen: false,
        }];
        for o in &p.others {
            v.push(Body {
                irradiate: Default::default(),
                state: TargetState::spawn(&o.params, o.at),
                debuffs: DebuffState::default(),
                fallen: false,
            });
        }
        v
    };
    let mut area = AreaProcs::new(crate::rules::space::Neighbours::build(&p.body_positions()));
    let scale = InstanceScale { extra_proc_seconds: 0.0,
        native_source: None, native_part: None, mb_live: 200.0, crit_multiplier: 1.0,
        part_factor: 1.0, landing: ProcLanding::default(), attrition: 1.0,
        xh_bracket: 1.0, status_damage_live: 0.0,
    };

    // Part (a): 1-stack Gas radius is 3.3 m (reaches 3.40 m, misses 3.65 m); 2-stack Gas radius is 3.6 m (reaches 3.65 m).
    for (stacks, expect_step_hit) in [(1usize, false), (2usize, true)] {
        let mut bodies = make_bodies(&p);
        let mut w = windows_for(&p);
        let mut gal = GalStacks::default();
        let mut arc = ArcRuntime::init(&p);
        let mut r = RunResult::default();
        let mut rec = crate::record::Record::off();
        let mut rng_s = Rng::new(7);
        let mit = bodies[0].debuffs.mitigation(0.0, 1.0, 0.0, 1.0);
        let procs = vec![DamageType::Gas; stacks];
        let b0 = &mut bodies[0];
        settle_procs(
            &procs, Seat::WIELDER, 0.0, 0, scale, &mut b0.debuffs,
            &mut gal, &mut arc, &mut b0.state, &p, &p, &mit,
            &mut r, &mut rec, &mut rng_s, &p.foe, DEPTH_PROC,
        );
        process_ticks(&mut w, &mut bodies[0], &mut gal, &mut arc, 0.01, &p, &p, &mut r, &mut rec, &mut rng_s, &p.foe, 0);
        drain_area_procs(&mut w, &mut bodies, &p, &p, &mut area, &mut gal, &mut arc, &mut r, &mut rec, 0.01, &mut rng_s);
        let by = &r.taken.by_body().0;
        assert!(by[3] > 0.0, "stacks={stacks}: body at 3.40 m (3.20 m reach) must be hit");
        assert_eq!(by[4] > 0.0, expect_step_hit, "stacks={stacks}: body at 3.65 m (3.45 m reach) mismatch: {:?}", &by[..5]);
    }

    // Part (b): CO isolation + two independent 10-stack Gas clouds on A1 and A2 both land full damage on B.
    let mut bodies = make_bodies(&p);
    let mut w = windows_for(&p);
    let mut gal = GalStacks::default();
    let mut arc = ArcRuntime::init(&p);
    let mut r = RunResult::default();
    let mut rec = crate::record::Record::window(0.0, 2.0, 1000, 0);
    let mut rng_s = Rng::new(11);
    for host in [0usize, 2usize] {
        let mit = bodies[host].debuffs.mitigation(0.0, 1.0, 0.0, 1.0);
        let mut procs = vec![DamageType::Gas; 10];
        if host == 0 {
            procs.push(DamageType::Electricity);
        }
        let fp = p.body(host).unwrap().params;
        let bh = &mut bodies[host];
        settle_procs(
            &procs, Seat::WIELDER, 0.0, host, scale, &mut bh.debuffs,
            &mut gal, &mut arc, &mut bh.state, &p, &p, &mit,
            &mut r, &mut rec, &mut rng_s, fp, DEPTH_PROC,
        );
        process_ticks(&mut w, &mut bodies[host], &mut gal, &mut arc, 0.01, &p, &p, &mut r, &mut rec, &mut rng_s, fp, host);
    }
    drain_area_procs(&mut w, &mut bodies, &p, &p, &mut area, &mut gal, &mut arc, &mut r, &mut rec, 0.01, &mut rng_s);

    // B took both 10-stack Gas clouds AND A1's Electricity arc, yet has ZERO DoTs and ZERO CO types.
    assert!(bodies[1].debuffs.dots.is_empty(), "radial pulses must not copy DoTs into neighbour");
    assert_eq!(bodies[1].debuffs.distinct_statuses(), 0, "radial pulses must not add CO types to neighbour");
    let gas_hits_on_b: Vec<f64> = rec.events().iter().filter_map(|e| match &e.kind {
        crate::record::Kind::Damage(d)
            if e.subject == Some(1)
                && d.origin == crate::record::Origin::Status
                && d.dtype == DamageType::Gas => Some(d.effective),
        _ => None,
    }).collect();
    assert_eq!(gas_hits_on_b.len(), 2, "B must receive both independent 10-stack Gas clouds: {gas_hits_on_b:?}");
    let expected_10_stack = (10.0 * 100.0 + 0.5_f64).round();
    assert!(
        gas_hits_on_b.iter().all(|&dmg| (dmg - expected_10_stack).abs() <= 1.0),
        "each cloud must land full 10-stack damage (~{expected_10_stack}) without eviction: {gas_hits_on_b:?}"
    );

    // Fill the receiver before the two hosts emit their next pulse.
    let receiver = &mut bodies[1];
    let foe = p.body(1).unwrap().params;
    let mit = receiver.debuffs.mitigation(0.5, 1.0, 0.0, 1.0);
    settle_procs(
        &[DamageType::Gas; 5], Seat::WIELDER, 0.5, 1, scale, &mut receiver.debuffs,
        &mut gal, &mut arc, &mut receiver.state, &p, &p, &mit, &mut r, &mut rec,
        &mut rng_s, foe, DEPTH_PROC,
    );
    assert_eq!(receiver.debuffs.live_dot_count(DamageType::Gas), 4);
    let before = r.taken.by_body().0[1];
    for host in [0, 2] {
        process_ticks(&mut w, &mut bodies[host], &mut gal, &mut arc, 1.01, &p, &p,
            &mut r, &mut rec, &mut rng_s, p.body(host).unwrap().params, host);
    }
    drain_area_procs(&mut w, &mut bodies, &p, &p, &mut area, &mut gal, &mut arc,
        &mut r, &mut rec, 1.01, &mut rng_s);
    assert!(r.taken.by_body().0[1] - before >= 2.0 * (expected_10_stack - 1.0));
    assert_eq!(bodies[1].debuffs.live_dot_count(DamageType::Gas), 4);
}

#[test]
fn first_shot_counts_every_pellet_only_on_the_opening_trigger() {
    let mut p = FightParams { multishot: 5.0, duration_seconds: 0.1, ..Default::default() };
    let single = run_once(&p, &mut Rng::new(17));
    assert_eq!(single.shots, 1);
    assert!(single.pellets >= 5 && single.first_shot_damage > 0.0);
    assert_eq!(single.first_shot_damage, single.sources.direct + single.sources.radial);
    p.duration_seconds = 5.0;
    let longer = run_once(&p, &mut Rng::new(17));
    assert!(longer.shots > 1);
    assert_eq!(longer.first_shot_damage, single.first_shot_damage);
    assert_eq!(longer.clear_time_at, longer.first_kill_at);
}
