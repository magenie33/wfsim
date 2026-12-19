use super::*;
use crate::data::apl::{Action, Apl, Rule, When};
use crate::record::{Kind, Origin};

fn op_trip(sling: bool, ability: bool, ability2: bool, slam: bool, finisher: bool, tauron: bool) -> Action {
    Action::Operator { sling, ability, ability2, slam, finisher, tauron }
}

fn counter_at(points: f64, expiry: f64) -> super::super::melee::MeleeState {
    super::super::melee::MeleeState {
        last_contact_target: None,
        deployed_until: 0.0,
        combo_points: points,
        rage_kill_mark: 0,
        combo_expiry: expiry,
        combo_spent_t: f64::NEG_INFINITY,
        swing_idx: 0,
        heavy_idx: 0,
        input: None,
        tennokai_until: f64::NEG_INFINITY,
        tennokai_chained: false,
        tennokai_hits: 0,
        tennokai_input_landed: false,
        animosity_stacks: 0,
        animosity_input_landed: false,
        detonating: false,
        consecutive_throws: 0,
        recalling: false,
        locomotion_3d: None,
        slow_field_id: 0,
        impale_bonus_until: 0.0,
        slide_slash_until: 0.0,
        finisher_bonus_until: 0.0,
        finisher_combo_until: 0.0,
        slide_kill_bonus_until: 0.0,
        windup_bonus_until: 0.0,
        planar_position: None,
        downed_idx: None,
    }
}

#[test]
fn naramon_power_spike_decays_five_hits_per_combo_duration() {
    let mut p = FightParams {
        combo_duration_seconds: 5.0,
        power_spike_decay: Some(5.0),
        ..Default::default()
    };
    let mut m = counter_at(20.0, 5.0);
    assert_eq!(m.points_at(&p, 0.0, 4.9), 20.0);
    assert_eq!(m.points_at(&p, 0.0, 5.1), 15.0);
    assert_eq!(m.points_at(&p, 0.0, 10.1), 10.0);
    assert_eq!(m.points_at(&p, 0.0, 25.1), 0.0);
    m.decay_at(&p, 5.1);
    assert_eq!(m.combo_points, 15.0);
    assert_eq!(m.combo_expiry, 10.0);

    // Without Power Spike, combo resets straight to 0 after one combo duration.
    p.power_spike_decay = None;
    let mut plain = counter_at(20.0, 5.0);
    assert_eq!(plain.points_at(&p, 0.0, 4.9), 20.0);
    assert_eq!(plain.points_at(&p, 0.0, 5.1), 0.0);
    plain.decay_at(&p, 5.1);
    assert_eq!(plain.combo_points, 0.0);
}

#[test]
fn unairu_caustic_strike_and_magnetic_flare_strip_armor_and_shields() {
    let weapon = crate::model::WeaponBase::from_data("braton_prime", false, &[]);
    let panel = crate::build::loadout::resolve(&weapon, &[], crate::model::StackPolicy::Emergent);

    // Armored target: Caustic Strike strips 100% Armor within 8 m.
    let mut arena_base = crate::arena::Arena::training(8.0);
    arena_base.target.level = 1;
    arena_base.target.base_armor = 2700.0;
    arena_base.target.base_health = 500_000.0;
    arena_base.target.base_shield = 0.0;
    arena_base.target.base_overguard = 0.0;
    arena_base.target_at = crate::rules::space::Vec2::new(0.0, 5.0);

    let mut arena_caustic = arena_base.clone();
    arena_caustic.tenno.operator_school = "unairu".into();
    arena_caustic.apl = Apl(vec![Rule {
        action: op_trip(false, false, true, false, false, false),
        when: When::Once,
    }]);
    let rec_base = record(&FightParams::from_panel(&panel, &arena_base, &ArcaneFx::none()), 7, 0.0, 8.0, 200, 0);
    let rec_caustic = record(&FightParams::from_panel(&panel, &arena_caustic, &ArcaneFx::none()), 7, 0.0, 8.0, 200, 0);
    let first_base = rec_base.events().iter().find_map(|e| match &e.kind {
        Kind::Damage(d) => Some(d),
        _ => None,
    }).expect("base hit");
    let first_caustic = rec_caustic.events().iter().find_map(|e| match &e.kind {
        Kind::Damage(d) => Some(d),
        _ => None,
    }).expect("caustic hit");
    assert!((first_base.before.armor - 2700.0).abs() < 1e-6, "base armor: {}", first_base.before.armor);
    assert_eq!(first_caustic.before.armor, 0.0, "Caustic Strike must strip 100% Armor permanently");

    // Shielded target without Overguard vs with Overguard: Magnetic Flare wipes shields only when Overguard == 0.
    let mut arena_shield = crate::arena::Arena::training(6.0);
    arena_shield.target.level = 1;
    arena_shield.target.base_armor = 0.0;
    arena_shield.target.base_health = 500_000.0;
    arena_shield.target.base_shield = 100_000.0;
    arena_shield.target.base_overguard = 0.0;
    arena_shield.target_at = crate::rules::space::Vec2::new(0.0, 5.0);
    arena_shield.tenno.operator_school = "unairu".into();
    arena_shield.apl = Apl(vec![Rule {
        action: op_trip(false, true, false, false, false, false),
        when: When::Once,
    }]);
    let rec_no_og = record(&FightParams::from_panel(&panel, &arena_shield, &ArcaneFx::none()), 7, 0.0, 6.0, 200, 0);
    let first_no_og = rec_no_og.events().iter().find_map(|e| match &e.kind {
        Kind::Damage(d) => Some(d),
        _ => None,
    }).expect("a hit landed");
    assert_eq!(first_no_og.before.shield, 0.0, "Magnetic Flare wiped shields before the first shot");

    let mut arena_og = arena_shield.clone();
    arena_og.target.base_overguard = 50_000.0;
    let rec_og = record(&FightParams::from_panel(&panel, &arena_og, &ArcaneFx::none()), 7, 0.0, 6.0, 200, 0);
    let first_og = rec_og.events().iter().find_map(|e| match &e.kind {
        Kind::Damage(d) => Some(d),
        _ => None,
    }).expect("a hit landed");
    assert_eq!(first_og.before.shield, 100_000.0, "Overguard blocks Magnetic Flare shield wipe");
}

#[test]
fn zenurik_temporal_shot_multiplies_headshots_and_dots_after_deadhead() {
    let mut base_params = FightParams {
        damage: DamageVector::new().with(DamageType::Toxin, 100.0),
        dot_modified_base: Some(100.0),
        base_crit_chance: 0.0,
        unmodded_crit_chance: 0.0,
        crit_multiplier: 1.0,
        fire_rate: 1.0,
        magazine_size: 1e9,
        multishot: 1.0,
        headshot_multiplier: Some(3.0),
        headshot_damage_bonus: 0.30, // Primary Deadhead +30% headshot multiplier
        body_parts: vec![crate::target::BodyPart {
            name: "head".to_string(),
            multiplier: 3.0,
            aim_weight: 1.0,
            is_head: true,
            is_weak_point: true,
            crit_bonus: false,
            ..Default::default()
        }],
        duration_seconds: 5.0,
        arcane: ArcaneFx::none(),
        ..no_status()
    };
    base_params.status_chance = 1.0;
    base_params.base_status_chance = 1.0;
    base_params.foe.level = 1;
    base_params.foe.base_health = 1_000_000.0;
    base_params.foe.base_armor = 0.0;
    base_params.foe.base_shield = 0.0;
    base_params.foe.base_overguard = 0.0;

    let mut with_temporal = base_params.clone();
    with_temporal.abilities = vec![crate::data::abilities::ActiveAbility {
        id: "temporal_shot",
        starts_at_seconds: 0.0,
        ends_at_seconds: 10.0,
        effects: vec![crate::data::abilities::AbilityEffect::MarkedHeadshotMultiplier(1.0)],
        extend_per_melee_kill_seconds: 0.0,
        extend_cap_seconds: 0.0,
        snapshot_strength: 1.0,
        energy_cost: None,
        cast_seconds: 0.0,
        interrupts_fire: false,
        window_seconds: 10.0,
    }];

    // Headshot: Temporal Shot multiplies BOTH direct hit (390 -> 780) AND Toxin DoT
    // seed (195 -> 390, +0.5 accumulator) by exact 2.00x AFTER Deadhead (1.30 * 2.00 = 2.60x).
    let rec_base = record(&base_params, 11, 0.0, 5.0, 100, 0);
    let rec_ts = record(&with_temporal, 11, 0.0, 5.0, 100, 0);
    let first_direct = |rec: &crate::record::Record| {
        rec.events().iter().find_map(|e| match &e.kind {
            Kind::Damage(d) if matches!(d.origin, Origin::Own) => Some(d.effective),
            _ => None,
        }).expect("direct hit")
    };
    let first_dot = |rec: &crate::record::Record| {
        rec.events().iter().find_map(|e| match &e.kind {
            Kind::Damage(d) if matches!(d.origin, Origin::Status) => Some(d.effective),
            _ => None,
        }).expect("dot tick")
    };
    assert!((first_direct(&rec_base) - 390.0).abs() < 1e-6);
    assert!((first_direct(&rec_ts) - 780.0).abs() < 1e-6);
    assert!((first_dot(&rec_base) - 195.5).abs() < 1e-6);
    assert!((first_dot(&rec_ts) - 390.5).abs() < 1e-6);

    // Bodyshot: Temporal Shot does nothing (1.00x).
    base_params.body_parts = mono_body(1.0);
    with_temporal.body_parts = mono_body(1.0);
    let body_base = monte_carlo(&base_params, 1, 11).mean_damage;
    let body_ts = monte_carlo(&with_temporal, 1, 11).mean_damage;
    assert!(
        (body_ts / body_base - 1.0).abs() < 1e-6,
        "bodyshots must be untouched by Temporal Shot: {body_ts} / {body_base}"
    );
}

#[test]
fn zid_an_osbok_strips_30_percent_current_overguard_without_magnetic_break() {
    let weapon = crate::model::WeaponBase::from_data("braton_prime", false, &[]);
    let panel = crate::build::loadout::resolve(&weapon, &[], crate::model::StackPolicy::Emergent);

    let mut arena = crate::arena::Arena::training(4.0);
    arena.target.level = 1;
    arena.target.base_health = 500_000.0;
    arena.target.base_armor = 0.0;
    arena.target.base_shield = 0.0;
    arena.target.base_overguard = 100_000.0;
    arena.tenno.operator_school = "madurai".into();
    arena.tenno.operator_artifact_arcane = Some("zid_an_osbok".into());
    arena.apl = Apl(vec![Rule {
        action: op_trip(true, false, false, false, false, false),
        when: When::Once,
    }]);
    let rec = record(&FightParams::from_panel(&panel, &arena, &ArcaneFx::none()), 7, 0.0, 4.0, 200, 0);
    let first_hit = rec.events().iter().find_map(|e| match &e.kind {
        Kind::Damage(d) => Some(d),
        _ => None,
    }).expect("a hit landed");
    assert!(
        (first_hit.before.overguard - 70_000.0).abs() < 1e-6,
        "Void Sling with Zid-an Osbok strips 30% of current Overguard directly (100k -> 70k before first shot): {}",
        first_hit.before.overguard
    );
}

#[test]
fn zid_an_uskos_adds_uncombined_heat_and_scales_heat_dots_additively() {
    let mut base_params = FightParams {
        damage: DamageVector::new().with(DamageType::Cold, 100.0),
        dot_modified_base: Some(100.0),
        base_crit_chance: 0.0,
        unmodded_crit_chance: 0.0,
        crit_multiplier: 1.0,
        fire_rate: 1.0,
        magazine_size: 1e9,
        multishot: 1.0,
        body_parts: mono_body(1.0),
        duration_seconds: 5.0,
        elem_dot_bonus: vec![(DamageType::Heat, 1.90)], // +90% modded Heat
        abilities: vec![crate::data::abilities::ActiveAbility {
            id: "zid_an_uskos",
            starts_at_seconds: 0.0,
            ends_at_seconds: f64::INFINITY,
            effects: vec![crate::data::abilities::AbilityEffect::AddElement(DamageType::Heat, 2.50, false)],
            extend_per_melee_kill_seconds: 0.0,
            extend_cap_seconds: 0.0,
            snapshot_strength: 1.0,
            energy_cost: None,
            cast_seconds: 0.0,
            interrupts_fire: false,
            window_seconds: f64::INFINITY,
        }],
        arcane: ArcaneFx::none(),
        ..no_status()
    };
    base_params.status_chance = 1.0;
    base_params.base_status_chance = 1.0;
    base_params.foe.level = 1;
    base_params.foe.base_health = 1_000_000.0;
    base_params.foe.base_armor = 0.0;
    base_params.foe.base_shield = 0.0;
    base_params.foe.base_overguard = 0.0;

    let rec = record(&base_params, 13, 0.0, 5.0, 300, 0);
    // Heat stays uncombined (no Blast procs!) AND Heat DoT ticks with 1 + 0.90 + 2.50 = 4.40x.
    assert!(
        rec.events().iter().all(|e| match &e.kind {
            Kind::Damage(d) => !d.procs.contains(&DamageType::Blast),
            _ => true,
        }),
        "Zid-an Uskos Heat must remain uncombined with Cold"
    );
    let heat_tick = rec.events().iter().find_map(|e| match &e.kind {
        Kind::Damage(d) if matches!(d.origin, Origin::Status) && d.dtype == DamageType::Heat => Some(d),
        _ => None,
    }).expect("a Heat DoT tick landed");
    // Heat tick = (0.5 * modified_base (100) + 0.5 accumulator) * (1.90 + 2.50) = 50.5 * 4.40 = 222.20.
    assert!(
        (heat_tick.effective - 222.2).abs() < 1e-3,
        "Heat DoT must scale additively (+90% mod + 250% Uskos = 4.40x -> 222.2): {}",
        heat_tick.effective
    );
}
