use super::*;

/// A grenade part whose crit changes nothing, so a throw's damage is exact
/// arithmetic — the fixture carries flat crit chance of its own (Secondary
/// Enervate), and a x1 multiplier is what keeps that out of the sum.
fn part(total: f64, radius_m: f64, falloff_reduction: f64) -> crate::build::loadout::ResolvedRadial {
    crate::build::loadout::ResolvedRadial {
        damage: DamageVector::new().with(DamageType::Corrosive, total),
        modified_base: total,
        crit_damage: 1.0,
        base_crit_damage: 1.0,
        radius_m,
        falloff_reduction,
        ..Default::default()
    }
}

/// A throw pair: the from-empty grenade as given, and a partial one a tenth
/// its size in a smaller blast — distinct enough that a sum names which flew.
fn grenade(count: u32, fan_deg: f64, blast: f64, radius_m: f64) -> crate::build::loadout::ResolvedReloadGrenade {
    let throw = |contact: f64, blast: f64, radius_m: f64| crate::build::loadout::ResolvedGrenadeThrow {
        contact: part(contact, crate::rules::space::BODY_RADIUS_M, 0.0),
        blast: part(blast, radius_m, 0.5),
    };
    crate::build::loadout::ResolvedReloadGrenade {
        count,
        fan_deg,
        from_empty_release_share: 0.5,
        partial_release_share: 0.5,
        speed_mps: 0.0,
        gravity_multiplier: 0.0,
        from_empty: throw(11.0, blast, radius_m),
        partial: throw(1.0, blast / 10.0, radius_m),
        contact_co: None,
        last_round_factor: 1.0,
        crit_per_kill: None,
        mutation_initial_stacks: 0,
        mutation_held: false,
    }
}

/// The fixture reloading every three shots at a target that never dies, with
/// the weapon's own damage taken out so what is left is the throw.
fn thrower(g: crate::build::loadout::ResolvedReloadGrenade, gap_m: f64) -> FightParams {
    let mut p = FightParams {
        damage: DamageVector::new(),
        magazine_size: 3.0,
        reload_seconds: 1.0,
        target_at: crate::rules::space::Vec2::new(gap_m, 0.0),
        reload_grenade: Some(Box::new(g)),
        ..FightParams::default()
    };
    p.foe.base_health = 1e15;
    p
}

/// EVERY RELOAD THROWS THE MAGAZINE, and one grenade that lands on the reticle
/// deals its contact and its whole explosion to the body standing there.
#[test]
fn every_reload_throws_one_grenade_onto_the_reticle() {
    let p = thrower(grenade(1, 0.0, 1000.0, 7.0), crate::rules::space::CONTACT_RANGE_M);
    let r = run_once(&p, &mut crate::rules::rng::Rng::new(3));
    assert!(r.reloads >= 2, "the fixture reloads: {}", r.reloads);
    assert!(
        (r.sources.radial - f64::from(r.reloads) * 1011.0).abs() < 1e-6,
        "{} reloads, {} of grenade damage",
        r.reloads,
        r.sources.radial
    );
    // A THROW THE ENGAGEMENT ENDS INSIDE still lands: the reload starts at 3 s
    // and outlasts the 3.75 s clock, so no shot follows to settle it — and the
    // grenade left halfway through, at 3.5 s, before the clock ran out.
    let cut = FightParams { duration_seconds: 3.75, ..p.clone() };
    let r = run_once(&cut, &mut crate::rules::rng::Rng::new(3));
    assert_eq!(r.reloads, 1);
    assert!((r.sources.radial - 1011.0).abs() < 1e-6, "{}", r.sources.radial);
    // …and a weapon that throws nothing deals none of it.
    let none = FightParams { reload_grenade: None, ..p };
    assert_eq!(run_once(&none, &mut crate::rules::rng::Rng::new(3)).sources.radial, 0.0);
}

/// THE CODA'S FAN, and it is the geometry that decides what the outer two are
/// worth. Each lands at the reticle's distance, 22.5 degrees off the aim, so it
/// comes down a CHORD away from the aimed body — and the blast falls off from
/// where it landed, "from 100% to 50% from central impact".
#[test]
fn the_codas_outer_grenades_reach_the_target_only_where_their_blast_does() {
    use crate::rules::space::BODY_RADIUS_M;
    let per_throw = |gap_m: f64| {
        let p = thrower(grenade(3, 45.0, 1000.0, 5.0), gap_m);
        let r = run_once(&p, &mut crate::rules::rng::Rng::new(3));
        r.sources.radial / f64::from(r.reloads)
    };
    // The muzzle is a body radius in front of the shooter, so the grenades fly
    // `gap - radius` and land that far out on a 22.5 degree offset.
    let outer = |gap_m: f64| {
        let reach = gap_m - BODY_RADIUS_M;
        let chord = 2.0 * reach * (22.5_f64 / 2.0).to_radians().sin();
        let into = (chord - BODY_RADIUS_M).max(0.0);
        if chord <= 5.0 + BODY_RADIUS_M { 1.0 - 0.5 * into / 5.0 } else { 0.0 }
    };
    let near = per_throw(8.0);
    let want = 1011.0 + 2.0 * pool_loss(1000. * outer(8.0));
    assert!(outer(8.0) > 0.5 && outer(8.0) < 1.0, "the fixture puts the outer two inside: {}", outer(8.0));
    assert!((near - want).abs() < 1e-6, "at 8 m: {near} against {want}");
    // Far enough out, the chord is wider than the blast and only the middle
    // grenade finds the body.
    assert_eq!(outer(30.0), 0.0);
    let far = per_throw(30.0);
    assert!((far - 1011.0).abs() < 1e-6, "at 30 m: {far}");
}

/// CRITICAL MUTATION'S PILE: every kill pays in at once, capped on the way in,
/// and a throw that strikes fewer than three enemies takes one step back —
/// never below nothing (M107).
#[test]
fn critical_mutation_pays_per_kill_caps_and_charges_a_lonely_throw() {
    let mut m = crate::fight::grenades::Mutation::default();
    for _ in 0..4 {
        m.on_kill(0.3, 3.0);
    }
    assert!((m.bonus - 1.2).abs() < 1e-9, "four kills");
    m.charge(1, 0.3);
    assert!((m.bonus - 0.9).abs() < 1e-9, "one enemy struck costs one step");
    m.charge(3, 0.3);
    assert!((m.bonus - 0.9).abs() < 1e-9, "three struck costs nothing");
    for _ in 0..40 {
        m.on_kill(0.3, 3.0);
    }
    assert!((m.bonus - 3.0).abs() < 1e-9, "the 300% cap");
    for _ in 0..20 {
        m.charge(0, 0.3);
    }
    assert_eq!(m.bonus, 0.0, "never below nothing");
}

/// THE CARDS AS THE DATA STATES THEM: the throw each weapon resolves, the
/// innate -20% on its reload, and Critical Mutation resolving on
/// the two weapons it fits and no other.
#[test]
fn the_catabolyst_family_resolves_its_throw_and_its_augment() {
    let resolved = |id: &str, mods: &[&str]| {
        let pool = crate::data::mods::pool_for_build(id, &[]);
        let refs: Vec<&crate::model::ModDef> = mods
            .iter()
            .map(|m| pool.iter().find(|x| x.id == *m).unwrap_or_else(|| panic!("{m} not on {id}")))
            .collect();
        let base = crate::model::WeaponBase::from_data(id, true, &[]);
        crate::build::loadout::resolve(&base, &refs, crate::model::StackPolicy::Emergent)
    };
    let one = resolved("catabolyst", &[]);
    let g = one.reload_grenade.expect("the Catabolyst throws");
    assert_eq!(g.count, 1);
    let e = g.from_empty;
    assert!(crate::rules::upgrades::near_f32(e.blast.damage.total(), 1997.0) && crate::rules::upgrades::near_f32(e.blast.radius_m, 7.0));
    assert!(crate::rules::upgrades::near_f32(e.contact.damage.total(), 11.0) && crate::rules::upgrades::near_f32(e.contact.crit_chance, 0.31));
    let p = g.partial;
    assert!(crate::rules::upgrades::near_f32(p.blast.damage.total(), 203.0) && crate::rules::upgrades::near_f32(p.blast.radius_m, 5.0));
    assert!(crate::rules::upgrades::near_f32(p.blast.crit_chance, 0.11) && crate::rules::upgrades::near_f32(p.blast.status_chance, 0.43));
    // The arsenal's 1.7 s, with the -20% held for a reload from empty.
    assert!(crate::rules::upgrades::near_f32(one.reload_seconds, 1.7), "{}", one.reload_seconds);
    assert!(crate::rules::upgrades::near_f32(one.reload_from_empty_speed, -(0.2)));

    let three = resolved("coda_catabolyst", &["critical_mutation"]);
    let g = three.reload_grenade.expect("the Coda throws");
    assert_eq!((g.count, g.fan_deg), (3, 30.0));
    assert!((g.from_empty_release_share - 0.50275803).abs() < 1e-8);
    assert!((g.partial_release_share - 0.34999999).abs() < 1e-8);
    assert!((g.speed_mps - 33.0).abs() < 1e-9 && (g.gravity_multiplier - 1.0).abs() < 1e-6);
    assert!(crate::data::weapons::spec("catabolyst").unwrap().unmodeled.is_empty());
    assert!(crate::data::weapons::spec("coda_catabolyst").unwrap().unmodeled.is_empty());
    assert!(crate::rules::upgrades::near_f32(g.from_empty.blast.damage.total(), 658.0) && crate::rules::upgrades::near_f32(g.from_empty.blast.radius_m, 5.0));
    assert!(crate::rules::upgrades::near_f32(g.partial.blast.damage.total(), 74.0) && crate::rules::upgrades::near_f32(g.partial.blast.radius_m, 3.0));
    assert_eq!(g.crit_per_kill, Some((0.3, 3.0, 0.3)));
    // The PANEL carries none of it: the pile is earned in the fight (M107).
    assert!(crate::rules::upgrades::near_f32(three.crit_chance, 0.11), "{}", three.crit_chance);
    // "Radius is not affected by Fulmination" — the beam's 0.7 m is.
    let fulminated = resolved("coda_catabolyst", &["fulmination"]);
    assert!(crate::rules::upgrades::near_f32(fulminated.reload_grenade.expect("throws").from_empty.blast.radius_m, 5.0));

    assert!(
        !crate::data::mods::pool_for_build("ocucor", &[]).iter().any(|m| m.id == "critical_mutation"),
        "an augment fits the weapons it names"
    );
}


/// …AND THE PILE LANDS IN THE CRIT MODS' OWN BUCKETS, scaled by the GRENADE'S
/// base: "additive with mods such as Pistol Gambit" and "such as Target
/// Cracker" — and a GLOBAL buff: the BEAM takes it, fed by kills as they land
/// (M107). The same fight against a target that dies every few shots rolls
/// more and bigger crits with the pile than without, on the direct part alone;
/// the grenade here deals nothing, so the difference is the beam's.
#[test]
fn critical_mutation_is_a_global_buff_the_beam_takes() {
    let run = |pile: bool| {
        let g = crate::build::loadout::ResolvedReloadGrenade {
            crit_per_kill: pile.then_some((0.3, 3.0, 0.0)),
            ..grenade(1, 0.0, 0.0, 1.0)
        };
        let mut p = FightParams {
            damage: DamageVector::new().with(DamageType::Impact, 100.0),
            base_crit_chance: 0.1,
            unmodded_crit_chance: 0.1,
            crit_multiplier: 2.0,
            unmodded_crit_damage: 2.0,
            ..thrower(g, crate::rules::space::CONTACT_RANGE_M)
        };
        p.magazine_size = 30.0;
        // A target that dies every other shot and comes straight back.
        p.foe.mode = TargetMode::InstantRespawn;
        p.foe.base_health = 150.0;
        p.foe.base_shield = 0.0;
        p.foe.base_armor = 0.0;
        p.foe.level = 1;
        p.foe.base_level = 1;
        let trials: Vec<_> = (0..32).map(|seed| run_once(&p, &mut crate::rules::rng::Rng::new(seed))).collect();
        (trials.iter().map(|r| r.kills).sum::<u32>(),
         trials.iter().map(|r| r.crit_tier_sum).sum::<u32>(),
         trials.iter().map(|r| r.sources.direct).sum::<f64>())
    };
    let (off, on) = (run(false), run(true));
    assert!(off.0 >= 5 * 32, "the fixture kills: {}", off.0);
    assert!(on.1 > off.1, "crits: {} with, {} without", on.1, off.1);
    assert!(on.2 > off.2, "beam damage: {} with, {} without", on.2, off.2);
}

/// A BLAST ON A NEIGHBOUR IS BOOKED TO THE NEIGHBOUR. The explosion reaches
/// every body inside it at that body's own falloff, and the ledger files each
/// share under the body that took it — not under the aimed one.
#[test]
fn a_neighbour_in_the_blast_takes_its_share_under_its_own_number() {
    use crate::rules::space::{Vec2, BODY_RADIUS_M, CONTACT_RANGE_M};
    let mut p = thrower(grenade(1, 0.0, 1000.0, 7.0), CONTACT_RANGE_M);
    let beside = Vec2::new(CONTACT_RANGE_M, 3.0);
    let mut foe = p.foe.clone();
    foe.base_health = 1e15;
    p.others = vec![crate::formation::FoeSpec {
        id: String::new(),
        params: foe,
        body_parts: BodyPart::humanoid(),
        at: beside,
    }];
    let r = run_once(&p, &mut crate::rules::rng::Rng::new(3));
    let throws = f64::from(r.reloads);
    let by_body = r.taken.by_body().0;
    // The grenade lands on the aimed body, so the neighbour stands 3 m from the
    // centre: 1 - 0.5 x (3 - radius) / 7 of the blast, and no contact.
    let share = 1.0 - 0.5 * (3.0 - BODY_RADIUS_M) / 7.0;
    assert!((by_body[0] - throws * 1011.0).abs() < 1e-6, "aimed: {by_body:?}");
    assert!((by_body[1] - throws * pool_loss(1000.0 * share)).abs() < 1e-6, "beside: {by_body:?}");
}

/// A RELOAD BEFORE EMPTY THROWS THE OTHER GRENADE, and pays nothing a reload
/// from empty pays. The list reloads at a third of a magazine, so every throw is
/// the partial one, every reload is the arsenal's time, and a card that grows the
/// magazine on a reload from empty never grows it.
#[test]
fn a_reload_before_empty_throws_the_partial_grenade_and_nothing_from_empty_pays() {
    use crate::data::apl::{Action, Apl, Rule, When};
    let empty = FightParams {
        reload_from_empty_speed: -0.2,
        magazine_growth_on_empty_reload: Some((3.0, 3)),
        ..thrower(grenade(1, 0.0, 1000.0, 7.0), crate::rules::space::CONTACT_RANGE_M)
    };
    let early = FightParams {
        apl_inserted: Apl(vec![Rule { action: Action::Reload, when: When::MagazineAtMost { pct: 0.5 } }]),
        ..empty.clone()
    };
    let run = |p: &FightParams| run_once(p, &mut crate::rules::rng::Rng::new(3));
    let (e, a) = (run(&empty), run(&early));
    // Which grenade flew — 1011 a throw from empty, 101 from a partial reload.
    assert!((e.sources.radial - f64::from(e.reloads) * 1011.0).abs() < 1e-6, "from empty: {}", e.sources.radial);
    assert!((a.sources.radial - f64::from(a.reloads) * 101.0).abs() < 1e-6, "partial: {}", a.sources.radial);
    // THE -20% is a reload from empty's alone: 1 s becomes 1.25 s there.
    assert!((e.downtime_seconds / f64::from(e.reloads) - 1.25).abs() < 1e-9, "{}", e.downtime_seconds);
    assert!((a.downtime_seconds / f64::from(a.reloads) - 1.0).abs() < 1e-9, "{}", a.downtime_seconds);
    // RESONANT RESTORE grows the magazine only when it was empty, so it buys
    // shots under the first list and not one under the second.
    let shots = |p: &FightParams, on: bool| {
        // Long enough for a grown magazine to be loaded: the growth lands after
        // the refill, so it pays from the reload after the one that earned it.
        run(&FightParams { magazine_growth_on_empty_reload: on.then_some((3.0, 3)), duration_seconds: 30.0, ..p.clone() }).shots
    };
    assert!(shots(&empty, true) > shots(&empty, false), "a reload from empty grows it");
    assert_eq!(shots(&early, true), shots(&early, false), "a partial reload does not");
}

/// A PARTIAL RELOAD TAKES A PILE THAT SAYS SO — Mauler's Magazine: *"lost when
/// reloading from a partial magazine"*. A pile that grows on every reload
/// completing keeps one stack when each reload clears it first, and keeps
/// growing under a list that only ever reloads from empty.
#[test]
fn a_partial_reload_clears_a_pile_lost_to_one() {
    use crate::data::apl::{Action, Apl, Rule, When};
    let piled = |cleared_by: crate::model::ClearedBy, early: bool| {
        let mut p = thrower(grenade(1, 0.0, 0.0, 1.0), crate::rules::space::CONTACT_RANGE_M);
        p.reload_grenade = None;
        p.duration_seconds = 30.0;
        p.stacking_buffs = vec![crate::model::StackingBuff {
            id: "reload_fire_rate",
            trigger: crate::model::BuffTrigger::ReloadComplete,
            grant: crate::model::BuffGrant::FireRate,
            per_stack: 0.5,
            max_stacks: 99,
            duration: crate::model::NO_TIMEOUT,
            chance: 1.0,
            decay: crate::model::BuffDecay::LoseOneAndReset,
            initial_stacks: 0,
            stacks_per_trigger: 1,
            per_shell: false,
            per_landed_shot: false,
            cleared_by,
            precombat: false,
        }];
        if early {
            p.apl_inserted = Apl(vec![Rule { action: Action::Reload, when: When::MagazineAtMost { pct: 0.5 } }]);
        }
        run_once(&p, &mut crate::rules::rng::Rng::new(3)).shots
    };
    use crate::model::ClearedBy::{Nothing, PartialReload};
    assert!(piled(PartialReload, true) < piled(Nothing, true), "partial reloads take the pile");
    assert_eq!(piled(PartialReload, false), piled(Nothing, false), "reloads from empty do not");
}

/// CONDITION OVERLOAD REACHES THE CONTACT AND NOT THE EXPLOSION — the catalog's
/// rows name the "Reload Impact" and nothing else. The beam keeps one Toxin on
/// the target, so at +100% a type the contact is worth x2 under its own
/// Multiplying class and the blast is untouched.
#[test]
fn condition_overload_reaches_the_grenades_contact_and_not_its_blast() {
    let throw_sum = |co: Option<crate::model::CoBehavior>| {
        let mut g = grenade(1, 0.0, 1000.0, 7.0);
        g.contact_co = co;
        let mut p = thrower(g, crate::rules::space::CONTACT_RANGE_M);
        p.damage = DamageVector::new().with(DamageType::Toxin, 1.0);
        p.status_chance = 1.0;
        p.base_status_chance = 1.0;
        p.co_per_type = 1.0;
        let r = run_once(&p, &mut crate::rules::rng::Rng::new(3));
        r.sources.radial / f64::from(r.reloads)
    };
    assert!((throw_sum(None) - 1011.0).abs() < 1e-6, "no class, no CO: {}", throw_sum(None));
    let multiplying = throw_sum(Some(crate::model::CoBehavior::Independent));
    assert!((multiplying - (1000.0 + 11.0 * 2.0)).abs() < 1e-6, "the contact doubles: {multiplying}");
}

/// Separate release marker and kinematic flight clocks: a grenade leaves at its
/// reload marker and arrives only after flying the distance at 33 m/s.
#[test]
fn reload_grenade_waits_for_release_marker_and_flight_clock() {
    let mut g = grenade(1, 0.0, 1000.0, 7.0);
    g.from_empty_release_share = 0.50275803;
    g.speed_mps = 33.0;
    g.gravity_multiplier = 1.0;
    // Reload begins at 3.0 s, releases at ~3.5028 s, and flies 16.5 m (~0.5 s)
    // to land at ~4.003 s.
    let gap_m = 16.5 + crate::rules::space::BODY_RADIUS_M;
    let p = thrower(g, gap_m);
    let mid_flight = run_once(&FightParams { duration_seconds: 3.75, ..p.clone() }, &mut crate::rules::rng::Rng::new(3));
    assert_eq!(mid_flight.sources.radial, 0.0, "still in flight at 3.75 s");
    let landed = run_once(&FightParams { duration_seconds: 4.10, ..p }, &mut crate::rules::rng::Rng::new(3));
    assert!((landed.sources.radial - 1011.0).abs() < 1e-6, "landed by 4.10 s: {}", landed.sources.radial);
}

/// 3D ballistic throw: the center grenade hits a lone target earlier than the
/// outer fanned grenades drop under gravity onto the floor.
#[test]
fn reload_grenade_3d_ballistic_arc_staggers_outer_fan_impacts() {
    let input: crate::model::Scene3d =
        serde_json::from_value(crate::scene::fixture::scene(1, 1, false, false, false)).unwrap();
    let scene = crate::scene::Scene::new_standing(input, 1).expect("3D scene");
    let (_, center_pt, center_t) = scene.reload_throw(false, 0.0, 33.0, 1.0, &[true]);
    let (_, outer_pt, outer_t) = scene.reload_throw(false, 15.0, 33.0, 1.0, &[true]);
    assert!(center_t > 0.05 && center_t < 0.6, "center hit at 33 m/s: {center_t}");
    assert!(outer_t > center_t + 0.05, "outer grenade misses body and arcs to floor later: {outer_t} vs {center_t}");
    assert!(outer_pt.0[1] < center_pt.0[1], "outer grenade drops onto the floor: {outer_pt:?} vs {center_pt:?}");
}

#[test]
fn critical_mutation_counts_unique_avatars_at_resume_and_charges_one_step() {
    let mut m = crate::fight::grenades::Mutation::default();
    for _ in 0..10 { m.on_kill(0.3, 3.0); }
    m.on_fire();
    m.record_radial_hit(0, 0);
    assert!(m.should_schedule_check());
    m.record_radial_hit(0, 0);
    m.record_radial_hit(0, 0);
    assert!(!m.should_schedule_check());
    m.settle_check(0.3);
    assert!((m.bonus - 2.7).abs() < 1e-9);

    // A late radial hit cannot repeat the previous check. The per-owner list
    // starts accumulating again as soon as the previous check clears it.
    m.record_radial_hit(0, 0);
    assert!(!m.should_schedule_check());
    m.on_fire();
    assert!(m.should_schedule_check());
    m.record_radial_hit(1, 0);
    m.record_radial_hit(2, 0);
    m.settle_check(0.3);
    assert!((m.bonus - 2.7).abs() < 1e-9);
}

/// R65 beam and reload controls. Remove random crits and force a grenade proc so the
/// recorded base can be inspected independently of status selection and armour.
#[test]
fn coda_synth_charge_reaches_only_tick_74_and_empty_grenade_status_seeds() {
    use crate::data::apl::{Action, Apl, Rule, When};
    use crate::record::{Kind, Origin};

    for early in [false, true] {
        let run = |synth: bool| {
            let mut base = crate::model::WeaponBase::from_data("coda_catabolyst", false, &[]);
            crate::data::weapons::apply_valence(&mut base, "coda_catabolyst", "impact", 0.60);
            let pool = crate::data::mods::pool_for_weapon("coda_catabolyst");
            let mut ids = vec!["heated_charge"];
            if synth { ids.push("synth_charge"); }
            let mods: Vec<_> = ids.iter().map(|id| pool.iter().find(|m| m.id == *id).unwrap()).collect();
            let panel = crate::build::loadout::resolve(&base, &mods, crate::model::StackPolicy::Emergent);
            let mut p = FightParams::from_panel(&panel, &crate::arena::Arena::training(10.), &ArcaneFx::none());
            p.body_parts = mono_body(1.);
            p.foe.base_health = 1e12;
            p.base_crit_chance = 0.;
            p.critical_inputs = None;
            p.status_chance = 0.;
            p.base_status_chance = 0.;
            let g = p.reload_grenade.as_mut().unwrap();
            assert_eq!(g.count, 3);
            assert!((g.from_empty.blast.modified_base - 1052.8).abs() < 1e-3);
            assert!((g.partial.blast.modified_base - 118.4).abs() < 1e-3);
            for throw in [&mut g.from_empty, &mut g.partial] {
                for part in [&mut throw.contact, &mut throw.blast] {
                    part.critical_inputs = None;
                    part.crit_chance = 0.;
                    part.status_chance = 0.;
                }
                throw.blast.forced_procs = crate::rules::damage::ForcedProcs::from_types([DamageType::Toxin]);
            }
            if early {
                p.apl_inserted = Apl(vec![Rule { action: Action::Reload, when: When::MagazineAtMost { pct: 0.5 } }]);
            }
            let rec = record(&p, 7, 0., 10., 10000, 0);
            let mut beam = Vec::new();
            let mut grenade = Vec::new();
            let mut toxin = Vec::new();
            for event in rec.events() {
                if let Kind::Damage(dmg) = &event.kind {
                    match dmg.origin {
                        Origin::Own if !dmg.radial => beam.push(dmg.raw),
                        Origin::ReloadGrenade => grenade.push(dmg.raw),
                        Origin::Status if dmg.dtype == DamageType::Toxin => toxin.push(dmg.raw),
                        _ => {}
                    }
                }
            }
            let expected_seed = if early { 118.4 } else if synth { 3158.4 } else { 1052.8 };
            assert!((0..).map_while(|id| rec.seed_at(id)).any(|s| (s.base - expected_seed).abs() < 0.001),
                "recorded grenade status base {expected_seed}");
            (beam, grenade, toxin)
        };
        let (bare, grenades, ticks) = run(false);
        let (modded, boosted, proc_ticks) = run(true);
        let factor = if early { 1. } else { 3. };
        assert!(!grenades.is_empty() && !ticks.is_empty());
        assert_eq!(grenades.len(), boosted.len());
        for (off, on) in grenades.iter().zip(boosted) {
            assert!((on - off * factor).abs() < 0.01, "early={early}, grenade {off} -> {on}");
        }
        assert_eq!(ticks.len(), proc_ticks.len());
        for (off, on) in ticks.iter().zip(proc_ticks) {
            // The independent tick accumulator contributes 0.5 once per tick.
            assert!(((on - 0.5) - (off - 0.5) * factor).abs() < 0.01, "early={early}, tick {off} -> {on}");
        }
        if early { assert_eq!(bare, modded); } else {
            assert!(bare.len() >= 74);
            assert_eq!(bare[..73], modded[..73]);
            assert!((modded[73] - 3. * bare[73]).abs() < 0.01);
        }
    }
}

#[test]
fn mutation_check_is_due_at_the_next_frame_after_detonation() {
    let mut grenade_spec = grenade(3, 30., 1000., 5.);
    grenade_spec.crit_per_kill = Some((0.3, 3., 0.3));
    let p = thrower(grenade_spec, 10.);
    let mut gal = GalStacks::default();
    gal.mutation.on_kill(0.3, 3.);
    let mut entities = Vec::new();
    let mut bodies = [Body { state: TargetState::spawn(&p.foe, p.target_at),
        debuffs: DebuffState::default(), fallen: false, irradiate: Default::default() }];
    let mut w = windows_for(&p);
    let mut arc = ArcRuntime::init(&p);
    let mut rec = crate::record::Record::off();
    let mut result = RunResult::default();
    let mut draws = crate::rules::rng::Draws::new(3);
    // Two grenade deaths in frame 6 (60 Hz), both missing every body.
    for at in [0.102, 0.115] {
        super::super::grenades::impact_reload_grenade(
            super::super::grenades::ReloadGrenadeImpact {
                owner: Seat::WIELDER, at, from_empty: true, contact_body: None,
                center_3d: None, center_2d: crate::rules::space::Vec2::new(50., 50.),
            }, &mut w, &FieldCtx::default(), &mut gal, &mut arc, &p, &p, &mut result,
            &mut rec, &mut draws, &mut bodies, &mut entities,
        );
    }
    assert_eq!(gal.mutation.bonus, 0.3, "detonation itself leaves the stack intact");
    let [Entity::MutationCheck(check)] = &entities[..] else { panic!("expected one deferred check") };
    assert!((check.at - 7. / 60.).abs() < 1e-12);
    gal.mutation.settle_check(check.loss);
    assert_eq!(gal.mutation.bonus, 0.);
}

#[test]
fn critical_mutation_survives_timed_kill_denial_and_obeys_card_seed() {
    let base = crate::model::WeaponBase::from_data("coda_catabolyst", false, &[]);
    let pool = crate::data::mods::pool_for_weapon("coda_catabolyst");
    let cm = pool.iter().find(|m| m.id == "critical_mutation").unwrap();
    let gd = pool.iter().find(|m| m.id == "galvanized_diffusion").unwrap();
    let panel = crate::build::loadout::resolve(&base, &[cm, gd], crate::model::StackPolicy::Emergent);
    let mut p = FightParams::from_panel(&panel, &crate::arena::Arena::training(10.0), &ArcaneFx::none());

    assert!(p.buff_roster().iter().any(|b| b.id == "critical_mutation" && b.max_stacks == 10));
    assert!(p.buff_roster().iter().any(|b| b.id == "on_kill_multishot"));

    // Denying only timed kill buffs strips Galvanized Diffusion's kill stacks
    // while leaving Critical Mutation's persistent stacks active.
    p.deny_buff_triggers(&["kill:timed".to_string(), "headshot_kill:timed".to_string()]);
    assert!(p.multishot_stack.is_none());
    assert!(p.buff_roster().iter().any(|b| b.id == "critical_mutation"));

    let mut cfg = BuffConfig::new();
    cfg.insert("critical_mutation".into(), (10, false));
    p.apply_buff_config(&cfg);
    let rep = replay(&p, 7, 2);
    let idx = rep.buffs_of(0).iter().position(|b| b.id == "critical_mutation").unwrap();
    assert_eq!(rep.frames[0].stacks_of(0)[idx], 10);

    // Denying bare `kill` or `kill:persistent` strips Critical Mutation too.
    let mut full_deny = p.clone();
    full_deny.deny_buff_triggers(&["kill".to_string()]);
    assert!(!full_deny.buff_roster().iter().any(|b| b.id == "critical_mutation"));

    let mut persistent_deny = p;
    persistent_deny.deny_buff_triggers(&["kill:persistent".to_string()]);
    assert!(!persistent_deny.buff_roster().iter().any(|b| b.id == "critical_mutation"));
}
