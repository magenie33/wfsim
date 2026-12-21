// SPDX-License-Identifier: AGPL-3.0-or-later
//! Unit tests for Tau-physical coalescing, composite Tau status effects,
//! Event Puncture stack cap bonuses, Mercy weak-point mods, Point Attraction,
//! Shivering Contagion, Elemental Focus aura, and the Tau offensive arcanes.

use super::*;
use crate::build::loadout::{resolve, resolve_for};
use crate::data::abilities::{self, AbilityPick, Caster};
use crate::data::auras::AuraPick;
use crate::data::tenno::{default_tenno, IncomingHit};
use crate::formation::FoeSpec;
use crate::model::{StackPolicy, WeaponBase};
use crate::rules::damage::DamageType::{
    self, Cold, Impact, Puncture, Slash, Tau, TauImpact, TauPuncture, TauSlash,
};
use crate::rules::space::Vec2;
use crate::target::{StartingConditions, StartingStatus};

fn dummy_foe(hp: f64) -> Foe {
    let mut f = Foe::training_dummy();
    f.base_health = hp;
    f.base_armor = 0.0;
    f.base_shield = 0.0;
    f.mode = TargetMode::InstantRespawn;
    f
}

fn run_seed(p: &FightParams, seed: u64) -> RunResult {
    run_once(p, &mut Rng::new(seed))
}

#[test]
fn tau_physical_coalescing_obeys_first_ips_slot_priority_and_venari_conversion() {
    let braton = WeaponBase::from_data("braton_prime", false, &[]);
    let pool = crate::data::mods::pool_for_weapon("braton_prime");
    let m = |id: &str| pool.iter().find(|x| x.id == id).unwrap_or_else(|| panic!("{id}"));

    // 1. No equipped IPS mod -> Sensate Rounds stays pure Tau alongside innate IPS.
    let bare = resolve(&braton, &[], StackPolicy::Emergent);
    let pure_tau = resolve(&braton, &[m("sensate_rounds")], StackPolicy::Emergent);
    assert!(pure_tau.damage.get(Tau) > 0.0);
    assert_eq!(pure_tau.damage.get(TauImpact), 0.0);
    assert_eq!(pure_tau.damage.get(TauPuncture), 0.0);
    assert_eq!(pure_tau.damage.get(TauSlash), 0.0);
    assert!((pure_tau.damage.get(Slash) - bare.damage.get(Slash)).abs() < 1e-6);

    // 2. Equipped Fanged Fusillade (+160% Slash) + Sensate Rounds (+90% Tau):
    // coalesces Slash + Tau into TauSlash, invariant to Sensate slot order.
    let slash_then_tau = resolve(&braton, &[m("fanged_fusillade"), m("sensate_rounds")], StackPolicy::Emergent);
    let tau_then_slash = resolve(&braton, &[m("sensate_rounds"), m("fanged_fusillade")], StackPolicy::Emergent);
    assert!((slash_then_tau.damage.get(TauSlash) - tau_then_slash.damage.get(TauSlash)).abs() < 1e-6);
    assert_eq!(slash_then_tau.damage.get(Slash), 0.0);
    assert_eq!(slash_then_tau.damage.get(Tau), 0.0);
    let slash_only = resolve(&braton, &[m("fanged_fusillade")], StackPolicy::Emergent);
    let expected_tau_slash = slash_only.damage.get(Slash) + pure_tau.damage.get(Tau);
    assert!(
        (slash_then_tau.damage.get(TauSlash) - expected_tau_slash).abs() <= 2.0,
        "got {} vs expected ~{}",
        slash_then_tau.damage.get(TauSlash),
        expected_tau_slash
    );

    // 3. Two equipped IPS mods: FIRST equipped IPS mod in slot order absorbs Tau; second stays pure physical.
    let imp_first = resolve(
        &braton,
        &[m("crash_course"), m("piercing_caliber"), m("sensate_rounds")],
        StackPolicy::Emergent,
    );
    let punc_first = resolve(
        &braton,
        &[m("piercing_caliber"), m("crash_course"), m("sensate_rounds")],
        StackPolicy::Emergent,
    );
    assert!(imp_first.damage.get(TauImpact) > 0.0);
    assert_eq!(imp_first.damage.get(Impact), 0.0);
    assert!(imp_first.damage.get(Puncture) > 0.0);
    assert_eq!(imp_first.damage.get(TauPuncture), 0.0);

    assert!(punc_first.damage.get(TauPuncture) > 0.0);
    assert_eq!(punc_first.damage.get(Puncture), 0.0);
    assert!(punc_first.damage.get(Impact) > 0.0);
    assert_eq!(punc_first.damage.get(TauImpact), 0.0);

    // 4. 0-IPS weapon (Ignis Wraith) + Fanged Fusillade + Sensate Rounds:
    // Slash packet is 0, so Sensate Rounds stays pure Tau rather than coalescing.
    let ignis = WeaponBase::from_data("ignis_wraith", false, &[]);
    let ipool = crate::data::mods::pool_for_weapon("ignis_wraith");
    let im = |id: &str| ipool.iter().find(|x| x.id == id).unwrap_or_else(|| panic!("{id}"));
    let ignis_res = resolve(&ignis, &[im("fanged_fusillade"), im("sensate_rounds")], StackPolicy::Emergent);
    assert!(ignis_res.damage.get(Tau) > 0.0);
    assert_eq!(ignis_res.damage.get(TauSlash), 0.0);

    // 5. Venari Claws sets conversion_sets_element_priority = true, so Brute Conditioning
    // coalesces Sensate Claws into TauImpact, whereas Adarza Claws keeps pure Impact + pure Tau.
    let venari = WeaponBase::from_data("venari_claws", false, &[]);
    let vpool = crate::data::mods::pool_for_weapon("venari_claws");
    let vm = |id: &str| vpool.iter().find(|x| x.id == id).unwrap_or_else(|| panic!("{id}"));
    let venari_res = resolve(&venari, &[vm("brute_conditioning"), vm("sensate_claws")], StackPolicy::Emergent);
    assert!(venari_res.damage.get(TauImpact) > 0.0);
    assert_eq!(venari_res.damage.get(Impact), 0.0);
    assert_eq!(venari_res.damage.get(Tau), 0.0);

    let adarza = WeaponBase::from_data("adarza_claws", false, &[]);
    let apool = crate::data::mods::pool_for_weapon("adarza_claws");
    let am = |id: &str| apool.iter().find(|x| x.id == id).unwrap_or_else(|| panic!("{id}"));
    let adarza_res = resolve(&adarza, &[am("brute_conditioning"), am("sensate_claws")], StackPolicy::Emergent);
    assert!(adarza_res.damage.get(Impact) > 0.0);
    assert!(adarza_res.damage.get(Tau) > 0.0);
    assert_eq!(adarza_res.damage.get(TauImpact), 0.0);
}

#[test]
fn tau_composites_have_neutral_resistances_four_co_types_and_damage_link_redirection() {
    // 1. All faction vulnerability columns treat TauImpact, TauPuncture, and TauSlash as 1.0x neutral.
    for key in [
        "grineer",
        "corpus",
        "infested",
        "orokin",
        "sentient",
        "narmer",
        "murmur",
        "scaldra",
        "techrot",
        "kuva_grineer",
        "corpus_amalgam",
        "infested_deimos",
        "zariman",
    ] {
        let col = crate::data::factions::column(key);
        for dt in [TauImpact, TauPuncture, TauSlash] {
            assert_eq!(col.get(dt), 1.0, "{key} {dt:?} must be 1.0x neutral");
        }
    }

    // 2. Pure Tau + the 3 Tau composites count as 4 distinct Condition Overload status types.
    let mut d = crate::fight::debuffs::DebuffState::default();
    d.tau.push(8.0);
    d.tau_impact.push(8.0);
    d.tau_puncture.push(8.0);
    d.tau_slash.push(8.0);
    assert_eq!(d.distinct_statuses(), 4);

    // 3. TauPuncture DamageLink redirects 15% + 5%*(s-1) per linked enemy (capped at 80% total).
    let foe_with_link = |stacks: u16| -> Foe {
        let mut f = dummy_foe(100_000.0);
        if stacks > 0 {
            let mut statuses = std::collections::BTreeMap::new();
            statuses.insert(
                "tau_puncture".into(),
                StartingStatus { stacks, seconds: 8.0, damage_per_tick: 0.0, slow_pct: 0.0 },
            );
            f.starting_conditions = Some(Box::new(StartingConditions {
                armor_strip_pct: 0.0,
                shield_strip_pct: 0.0,
                fixed_types: None,
                extra_types: 0,
                statuses,
            }));
        }
        f
    };

    let run_link = |stacks_a: u16, stacks_b: Option<u16>| -> (f64, f64) {
        let mut tenno = default_tenno().clone();
        tenno.health = 10_000.0;
        tenno.shield = 0.0;
        tenno.armor = 0.0;
        tenno.incoming_hits = vec![IncomingHit {
            damage_types: None,
            projectile: false,
            at: 0.5,
            damage: 1000.0,
            blocking: false,
            ally_distance_m: None,
            source_body: None,
            windup_seconds: 0.0,
        }];
        let mut others = Vec::new();
        if let Some(sb) = stacks_b {
            others.push(FoeSpec {
                id: "b1".into(),
                params: foe_with_link(sb),
                at: Vec2::new(2.0, 0.0),
                body_parts: BodyPart::humanoid(),
            });
        }
        let p = FightParams {
            damage: DamageVector::new().with(Impact, 1.0),
            fire_rate: 0.1,
            multishot: 1.0,
            base_crit_chance: 0.0,
            status_chance: 0.0,
            duration_seconds: 1.0,
            foe: foe_with_link(stacks_a),
            others,
            tenno,
            ..FightParams::default()
        };
        let res = run_seed(&p, 42);
        (res.incoming.wielder, res.sources.extra_hit)
    };

    // 1 linked enemy with 1 stack -> 15% redirected (150 enemy, 850 player).
    let (player_1, enemy_1) = run_link(1, None);
    assert!((player_1 - 850.0).abs() < 1e-4, "player_1={player_1}");
    assert!((enemy_1 - 150.0).abs() < 1e-6, "enemy_1={enemy_1}");

    // 1 linked enemy with 8 stacks -> 50% redirected (500 enemy, 500 player).
    let (player_8, enemy_8) = run_link(8, None);
    assert!((player_8 - 500.0).abs() < 1e-6, "player_8={player_8}");
    assert!((enemy_8 - 500.0).abs() < 1e-6, "enemy_8={enemy_8}");

    // 2 linked enemies with 8 stacks each (50% + 50% = 100% -> clamped to 80% total = 400 + 400 = 800 enemy, 200 player).
    let (player_cap, enemy_cap) = run_link(8, Some(8));
    assert!((player_cap - 200.0).abs() < 1e-4, "player_cap={player_cap}");
    assert!((enemy_cap - 800.0).abs() < 1e-6, "enemy_cap={enemy_cap}");
}

#[test]
fn puncture_stack_cap_mercy_weakpoint_point_attraction_and_shivering_contagion() {
    // 1. Piercing Caliber adds +1 max Puncture stack (5 -> 6 normal; 3 -> 4 VIP).
    let braton = WeaponBase::from_data("braton_prime", false, &[]);
    let rpool = crate::data::mods::pool_for_weapon("braton_prime");
    let rm = |id: &str| rpool.iter().find(|x| x.id == id).unwrap_or_else(|| panic!("{id}"));
    let pc_panel = resolve(&braton, &[rm("piercing_caliber")], StackPolicy::Emergent);
    assert_eq!(pc_panel.puncture_max_stacks_bonus, 1);

    let max_punc_stacks = |bonus: usize, vip: bool| -> usize {
        let mut foe = dummy_foe(100_000.0);
        if vip {
            foe.stack_caps = Some(crate::target::StackCaps { general: 4, impact: 4, puncture: 3 });
        }
        let p = FightParams {
            damage: DamageVector::new().with(Puncture, 10.0),
            status_chance: 1.0,
            fire_rate: 20.0,
            multishot: 1.0,
            base_crit_chance: 0.0,
            puncture_max_stacks_bonus: bonus,
            duration_seconds: 1.0,
            foe,
            ..FightParams::default()
        };
        let rep = crate::fight::replay(&p, 7, 60);
        let punc_idx = DEBUFF_ROSTER.iter().position(|(id, _)| *id == "weakened").unwrap();
        rep.frames.iter().map(|fr| fr.debuffs[0][punc_idx] as usize).max().unwrap_or(0)
    };
    assert_eq!(max_punc_stacks(0, false), 5);
    assert_eq!(max_punc_stacks(1, false), 6);
    assert_eq!(max_punc_stacks(0, true), 3);
    assert_eq!(max_punc_stacks(1, true), 4);

    // 2. Exploitation (+300% Weak Point Damage on Mercy-eligible targets):
    // Shot 1 on a 1,000 HP heavy unit (level 50, mercy_eligible) deals 200 * 3.0 = 600, leaving 400/1000 = 40% (<= 40% Mercy threshold!).
    // Shot 2 at t = 0.5 s hits an eligible target: without Exploitation it deals 400 (capped by remaining HP unless we use 2000 HP & 3 shots);
    // with 2,500 HP: Shot 1 deals 500*3 = 1,500 (leaving 1,000/2,500 = 40%!), Shot 2 deals 100*3 = 300 without Exploitation vs 100*(3 + 1.5*3) = 750 with Exploitation!
    let exp_panel = resolve(&braton, &[rm("exploitation")], StackPolicy::Emergent);
    assert!((exp_panel.mercy_weakpoint_damage - 3.0).abs() < 1e-6);

    let run_mercy_wp = |mercy_wp: f64| -> f64 {
        let p = FightParams {
            damage: DamageVector::new().with(Impact, 200.0),
            fire_rate: 1.0,
            multishot: 1.0,
            base_crit_chance: 0.0,
            status_chance: 0.0,
            mercy_weakpoint_damage: mercy_wp,
            duration_seconds: 2.5, // 3 shots at t = 0.0, 1.0, 2.0
            foe: {
                let mut f = dummy_foe(2000.0);
                f.mercy_eligible = true;
                f
            },
            body_parts: vec![crate::target::BodyPart {
                name: "head".into(),
                multiplier: 3.0,
                is_head: true,
                is_weak_point: true,
                crit_bonus: true,
                aim_weight: 1.0,
                ..Default::default()
            }],
            ..FightParams::default()
        };
        // With 160 base & 3.0x head:
        // Shot 1 (1600/1600 = 100% > 40%): 480 dmg -> 1120 HP left (70% > 40%)
        // Shot 2 (1120/1600 = 70% > 40%):  480 dmg -> 640 HP left (40% <= 40% -> Mercy eligible!)
        // Shot 3 (640/1600 = 40% <= 40%):
        //   without Exploitation: 160 * 3.0 = 480 -> total = 1440 (target survives with 160 HP!)
        //   with Exploitation (+3.0): 160 * (3.0 + 1.5 * 3.0) = 1200, clamped to remaining 640 HP -> total = 1600!
        run_seed(&p, 1).tally.raw()
    };
    // Shot 1 (100% > 40%): 600 -> 1400 left; Shot 2 (70% > 40%): 600 -> 800/2000 = 40% left;
    // Shot 3 (40% <= 40%): 600 without Exploitation (1800) vs 200 * (3.0 + 1.5 * 3.0) = 1500 with Exploitation (2700)!
    assert!((run_mercy_wp(0.0) - 1800.0).abs() < 1e-6);
    assert!((run_mercy_wp(3.0) - 2700.0).abs() < 1e-6);

    // 3. Point Attraction: weakpoint hit applies unscaled 2.0 s Void status even under 0.5x status duration.
    let sg_pool = crate::data::mods::pool_for_weapon("boar_prime");
    let sm = |id: &str| sg_pool.iter().find(|x| x.id == id).unwrap_or_else(|| panic!("{id}"));
    let boar = WeaponBase::from_data("boar_prime", false, &[]);
    let pa_panel = resolve(&boar, &[sm("point_attraction")], StackPolicy::Emergent);
    assert!((pa_panel.weakpoint_void_proc_seconds - 2.0).abs() < 1e-6);

    let p_void = FightParams {
        damage: DamageVector::new().with(Impact, 10.0),
        fire_rate: 0.2,
        multishot: 1.0,
        base_crit_chance: 0.0,
        status_chance: 0.0,
        status_duration_multiplier: 0.5,
        weakpoint_void_proc_seconds: 2.0,
        duration_seconds: 2.5,
        foe: dummy_foe(100_000.0),
        body_parts: vec![crate::target::BodyPart {
            name: "head".into(),
            multiplier: 3.0,
            is_head: true,
            is_weak_point: true,
            crit_bonus: true,
            aim_weight: 1.0,
            ..Default::default()
        }],
        ..FightParams::default()
    };
    let rep_void = crate::fight::replay(&p_void, 3, 50);
    let void_idx = DEBUFF_ROSTER.iter().position(|(id, _)| *id == "attractor").unwrap();
    // Shot at t=0 applies 2.0 s unscaled Void (would expire at 1.0 s if scaled by 0.5): still 1 at t ~ 1.5 s!
    let frame_1_5s = rep_void.frames.iter().find(|fr| fr.t >= 1.5 && fr.t < 1.8).expect("frame near 1.5s");
    assert_eq!(frame_1_5s.debuffs[0][void_idx], 1, "Point Attraction Void proc must stay unscaled at 2.0s");

    // 4. Shivering Contagion: spreads Cold up to source target's Cold stack count within 6 m (skipping > 6 m).
    let sc_panel = resolve(&braton, &[rm("shivering_contagion")], StackPolicy::Emergent);
    assert!(sc_panel.indirect.iter().any(|&(st, v)| st == crate::model::IndirectStat::StatusSpread && (v - 1.00).abs() < 1e-6));

    let body_spec = |id: &str, x: f64| FoeSpec {
        id: id.into(),
        params: dummy_foe(100_000.0),
        at: Vec2::new(x, 0.0),
        body_parts: BodyPart::humanoid(),
    };
    let p_cold = FightParams {
        damage: DamageVector::new().with(Cold, 10.0),
        status_chance: 1.0,
        status_spread_chance: 1.0,
        fire_rate: 4.0,
        multishot: 1.0,
        base_crit_chance: 0.0,
        duration_seconds: 1.0,
        foe: dummy_foe(100_000.0),
        // Neighbour 1 at 4.0 m (inside 6 m), Neighbour 2 at 9.0 m (outside 6 m).
        others: vec![body_spec("near", 4.0), body_spec("far", 9.0)],
        ..FightParams::default()
    };
    let rep_cold = crate::fight::replay_following(&p_cold, 11, 40, &[0, 1, 2]);
    let freeze_idx = DEBUFF_ROSTER.iter().position(|(id, _)| *id == "freeze").unwrap();
    let max_cold = |enemy_i: usize| -> u16 {
        rep_cold.frames.iter().map(|fr| fr.debuffs[enemy_i][freeze_idx]).max().unwrap_or(0)
    };
    assert!(max_cold(0) >= 3);
    assert_eq!(max_cold(1), max_cold(0), "neighbour at 4 m receives equalized Cold stack count");
    assert_eq!(max_cold(2), 0, "neighbour at 9 m is outside Shivering Contagion's 6 m radius");
}

#[test]
fn elemental_focus_aura_and_six_new_arcanes_execute_exact_mechanics() {
    // 1. Elemental Focus Aura: +12% status chance x squad count (1..4) x Coaction Drift (1.15).
    let braton = WeaponBase::from_data("braton_prime", false, &[]);
    let mut t1 = default_tenno().clone();
    t1.auras = vec![AuraPick { id: "elemental_focus".into(), count: 1 }];
    let mut t4 = default_tenno().clone();
    t4.auras = vec![
        AuraPick { id: "elemental_focus".into(), count: 4 },
        AuraPick { id: "coaction_drift".into(), count: 1 },
    ];
    let bare = resolve_for(&braton, &[], StackPolicy::Emergent, default_tenno());
    let p1 = resolve_for(&braton, &[], StackPolicy::Emergent, &t1);
    let p4 = resolve_for(&braton, &[], StackPolicy::Emergent, &t4);
    assert!((p1.status_chance - bare.status_chance * 1.12).abs() < 1e-6);
    assert!((p4.status_chance - bare.status_chance * (1.0 + 0.48 * 1.15)).abs() < 1e-6);

    // 2. Secondary Dauntless: +36 flat ADD_BASE damage while Wielder.overguard >= 18, draining 18 per hit.
    let dauntless = crate::data::arcanes::for_slot("secondary", "secondary_dauntless")
        .expect("secondary_dauntless")
        .fx(5, StackPolicy::Emergent, &[], default_tenno());
    assert_eq!(dauntless.dauntless_overguard_cost, 18.0);
    assert_eq!(dauntless.dauntless_flat_base_damage, 36.0);

    let run_dauntless = |start_og: f64| -> f64 {
        let mut tenno = default_tenno().clone();
        tenno.overguard = start_og;
        let p = FightParams {
            damage: DamageVector::new().with(Impact, 100.0),
            dot_modified_base: Some(100.0),
            fire_rate: 2.0, // 2 shots in 0.8 s (at t = 0.0 and t = 0.5)
            multishot: 1.0,
            base_crit_chance: 0.0,
            status_chance: 0.0,
            arcane: dauntless.clone(),
            duration_seconds: 0.8,
            foe: dummy_foe(100_000.0),
            tenno,
            body_parts: vec![crate::target::BodyPart {
                name: "body".into(),
                multiplier: 1.0,
                is_head: false,
                is_weak_point: false,
                crit_bonus: false,
                aim_weight: 1.0,
                ..Default::default()
            }],
            ..FightParams::default()
        };
        run_seed(&p, 1).tally.effective()
    };
    assert!((run_dauntless(0.0) - 200.0).abs() < 1e-6);
    assert!((run_dauntless(20.0) - 236.0).abs() < 1e-6);
    assert!((run_dauntless(36.0) - 272.0).abs() < 1e-6);

    // 3. Primary Darkshot: damaging enemy Overguard while invisible grants +300% relative CC for 4.0 s.
    let mut invis_tenno = default_tenno().clone();
    invis_tenno.state.invisible = true;
    let darkshot = crate::data::arcanes::for_slot("primary", "primary_darkshot")
        .expect("primary_darkshot")
        .fx(5, StackPolicy::Emergent, &[], &invis_tenno);
    assert!((darkshot.darkshot_crit_chance - 3.0).abs() < 1e-6);
    assert!((darkshot.darkshot_duration - 4.0).abs() < 1e-6);

    let run_darkshot = |invisible: bool, enemy_og: f64| -> f64 {
        let mut tenno = default_tenno().clone();
        tenno.state.invisible = invisible;
        let mut foe = dummy_foe(100_000.0);
        foe.base_overguard = enemy_og;
        let p = FightParams {
            damage: DamageVector::new().with(Impact, 100.0),
            unmodded_crit_chance: 0.25,
            base_crit_chance: 0.25,
            unmodded_crit_damage: 2.0,
            crit_multiplier: 2.0,
            fire_rate: 10.0,
            multishot: 1.0,
            status_chance: 0.0,
            arcane: darkshot.clone(),
            duration_seconds: 2.0,
            foe,
            tenno,
            body_parts: vec![crate::target::BodyPart {
                name: "body".into(),
                multiplier: 1.0,
                is_head: false,
                is_weak_point: false,
                crit_bonus: false,
                aim_weight: 1.0,
                ..Default::default()
            }],
            ..FightParams::default()
        };
        run_seed(&p, 5).tally.effective()
    };
    let dmg_visible = run_darkshot(false, 500.0);
    let dmg_no_og = run_darkshot(true, 0.0);
    let dmg_invis_og = run_darkshot(true, 500.0);
    assert!((dmg_visible - dmg_no_og).abs() < 1e-6, "without invisibility or Overguard, Darkshot never arms");
    assert!(dmg_invis_og > dmg_visible * 1.3, "invisible Overguard hit arms +300% relative CC: {dmg_invis_og} vs {dmg_visible}");

    // 4. Shotgun Chipflip: shotgun-only equip rule; two-stage N=3 threshold at R5 arms crit buffs.
    assert!(crate::data::arcanes::pool_for_weapon("boar_prime", "primary").iter().any(|a| a.id == "shotgun_chipflip"));
    assert!(!crate::data::arcanes::pool_for_weapon("braton_prime", "primary").iter().any(|a| a.id == "shotgun_chipflip"));
    let chipflip = crate::data::arcanes::for_slot("primary", "shotgun_chipflip")
        .expect("shotgun_chipflip")
        .fx(5, StackPolicy::Emergent, &[], default_tenno());
    assert_eq!(chipflip.chipflip_threshold, 3);
    assert!((chipflip.chipflip_bonus - 1.5).abs() < 1e-6);

    let mut rt = crate::fight::arcane::ArcRuntime::init(&FightParams { arcane: chipflip.clone(), ..FightParams::default() });
    let fp_cf = FightParams { arcane: chipflip, ..FightParams::default() };
    for _ in 0..2 {
        rt.note_chipflip_pellet(&fp_cf, 1, (0, 0), false, false, 0.5, 1);
        assert_eq!(rt.chipflip_cd_until, 0.0);
    }
    for i in 0..3 {
        rt.note_chipflip_pellet(&fp_cf, 1, (0, 0), false, false, 0.5, 1);
        if i < 2 {
            assert_eq!(rt.chipflip_cd_until, 0.0);
        } else {
            assert!((rt.chipflip_cd_until - 5.5).abs() < 1e-6);
        }
    }

    // 5. Melee Scourge: below 5x combo, inflicts 7 distinct 0-damage statuses; >= 5x combo inflicts 0.
    let mut scourge = crate::data::arcanes::for_slot("melee", "melee_scourge")
        .expect("melee_scourge")
        .fx(5, StackPolicy::Emergent, &[], default_tenno());
    assert_eq!(scourge.scourge_count, 7);
    assert!((scourge.scourge_chance - 0.15).abs() < 1e-6);
    scourge.scourge_chance = 1.0;
    let fp_sc = FightParams { arcane: scourge, ..FightParams::default() };
    let mut rng = crate::rules::rng::Rng::new(99);
    let mut buf = crate::rules::status::ORDINARY_DAMAGE_TYPES;
    assert_eq!(crate::fight::arcane::ArcRuntime::sample_scourge_procs(&fp_sc, 5.0, &mut rng, &mut buf), 0);
    let n = crate::fight::arcane::ArcRuntime::sample_scourge_procs(&fp_sc, 4.0, &mut rng, &mut buf);
    assert_eq!(n, 7);
    let unique: std::collections::HashSet<DamageType> = buf[..n].iter().copied().collect();
    assert_eq!(unique.len(), 7, "sampled without replacement");

    // 6. Arcane Glacier (+60% weapon CO on Cold targets) & Arcane Rapport (+300% companion weapon base damage).
    let glacier_picks = [AbilityPick { id: "arcane_glacier", duration_seconds: Some(7.0), ..Default::default() }];
    let glacier_active = abilities::resolve(&glacier_picks, &Caster::default(), "rifle", "primary");
    assert_eq!(abilities::cold_victim_co_at(&glacier_active, 1.0), 0.60);
    assert_eq!(abilities::cold_victim_co_at(&glacier_active, 8.0), 0.0);

    let run_glacier = |with_cold: bool| -> f64 {
        let mut foe = dummy_foe(100_000.0);
        if with_cold {
            let mut statuses = std::collections::BTreeMap::new();
            statuses.insert("cold".into(), StartingStatus { stacks: 1, seconds: 6.0, damage_per_tick: 0.0, slow_pct: 0.0 });
            foe.starting_conditions = Some(Box::new(StartingConditions {
                armor_strip_pct: 0.0,
                shield_strip_pct: 0.0,
                fixed_types: None,
                extra_types: 0,
                statuses,
            }));
        }
        let p = FightParams {
            damage: DamageVector::new().with(Impact, 100.0),
            fire_rate: 1.0,
            multishot: 1.0,
            base_crit_chance: 0.0,
            status_chance: 0.0,
            co_behavior: crate::model::CoBehavior::Independent,
            abilities: glacier_active.clone(),
            duration_seconds: 0.5,
            foe,
            body_parts: vec![crate::target::BodyPart {
                name: "body".into(),
                multiplier: 1.0,
                is_head: false,
                is_weak_point: false,
                crit_bonus: false,
                aim_weight: 1.0,
                ..Default::default()
            }],
            ..FightParams::default()
        };
        run_seed(&p, 1).tally.effective()
    };
    assert!((run_glacier(false) - 100.0).abs() < 1e-6);
    assert!((run_glacier(true) - 160.0).abs() < 1e-6);

    let rapport_picks = [AbilityPick { id: "arcane_rapport", duration_seconds: Some(5.0), ..Default::default() }];
    let on_rifle = abilities::resolve(&rapport_picks, &Caster::default(), "rifle", "primary");
    let on_sentinel = abilities::resolve(&rapport_picks, &Caster::default(), "rifle", "sentinel");
    let on_claws = abilities::resolve(&rapport_picks, &Caster::default(), "beast_claws", "melee");
    assert!(on_rifle.is_empty(), "Arcane Rapport must not buff Warframe weapons");
    assert!((abilities::base_damage_at(&on_sentinel, 1.0) - 3.0).abs() < 1e-6);
    assert!((abilities::base_damage_at(&on_claws, 1.0) - 3.0).abs() < 1e-6);
    assert_eq!(abilities::base_damage_at(&on_sentinel, 6.0), 0.0);
}

#[test]
fn u45_thermodynamic_corecracker_blood_gambit_and_vondar_mechanics() {
    use crate::fight::DamageType::{Cold, Electricity, Heat};
    // 1. Arcane Thermodynamic: +240% Cold & +240% Heat post-coalesce uncombining (unscaled by Strength),
    // and +240% Heat scales Heat DoT ticks in the elemental Heat bonus sum.
    let thermo_picks = [AbilityPick { id: "arcane_thermodynamic", duration_seconds: Some(20.0), ..Default::default() }];
    let hi_str = Caster { strength: 2.5, ..Caster::default() };
    let thermo = abilities::resolve(&thermo_picks, &hi_str, "rifle", "primary");
    let added = abilities::added_elements_at(&thermo, 1.0);
    assert_eq!(added, vec![(Cold, 2.40), (Heat, 2.40)]);

    let body_only = vec![crate::target::BodyPart {
        name: "body".into(),
        multiplier: 1.0,
        is_head: false,
        is_weak_point: false,
        crit_bonus: false,
        aim_weight: 1.0,
        ..Default::default()
    }];
    let p_elec = FightParams {
        damage: DamageVector::new().with(Electricity, 100.0),
        dot_modified_base: Some(100.0),
        fire_rate: 1.0,
        multishot: 1.0,
        base_crit_chance: 0.0,
        status_chance: 0.0,
        arcane: ArcaneFx::none(),
        abilities: thermo.clone(),
        duration_seconds: 0.5,
        foe: dummy_foe(100_000.0),
        body_parts: body_only.clone(),
        ..FightParams::default()
    };
    // 100 Electricity (32 * 3.125) + quantized 240.625 Cold (77 * 3.125) + quantized 240.625 Heat (77 * 3.125) = 581.25
    // direct damage across three separate elements (no Blast/Radiation/Magnetic coalescing).
    let rec_elec = crate::fight::record(&p_elec, 1, 0.0, 0.5, 60, 0);
    assert!(rec_elec.events().iter().all(|e| match &e.kind {
        crate::record::Kind::Damage(d) => !d.procs.contains(&DamageType::Blast),
        _ => true,
    }));
    let got_elec = run_seed(&p_elec, 1).tally.effective();
    assert!((got_elec - 581.25).abs() < 1e-6, "got_elec={got_elec}");

    // Pure Heat single shot at t=0 with forced Heat proc (status_chance=0 so Cold weight does not compete):
    // Direct hit is 100.0 without Thermodynamic vs 581.25 (100 Heat + 240.625 Cold + 240.625 Heat) with Thermodynamic;
    // Heat DoT ticks scale by (1.0 + 2.40) = 3.40x over the unbuffed Heat DoT ticks!
    let run_heat_dot = |with_thermo: bool| -> f64 {
        let p = FightParams {
            damage: DamageVector::new().with(Heat, 100.0),
            dot_modified_base: Some(100.0),
            fire_rate: 0.2,
            multishot: 1.0,
            base_crit_chance: 0.0,
            status_chance: 0.0,
            base_status_chance: 0.0,
            forced_procs: vec![Heat],
            arcane: ArcaneFx::none(),
            abilities: if with_thermo { thermo.clone() } else { Vec::new() },
            duration_seconds: 2.5,
            foe: dummy_foe(100_000.0),
            body_parts: body_only.clone(),
            ..FightParams::default()
        };
        run_seed(&p, 1).tally.effective()
    };
    let got_base = run_heat_dot(false);
    let got_heat = run_heat_dot(true);
    let base_dots = got_base - 100.0;
    let thermo_dots = got_heat - 581.25;
    assert!((base_dots - 100.0).abs() <= 2.0, "got_base={got_base}, base_dots={base_dots}");
    assert!((thermo_dots - 340.0).abs() <= 4.0, "got_heat={got_heat}, thermo_dots={thermo_dots}");

    // 2. Corecracker exalted_additive_damage_multiplier (1.25 * Strength - 1.0 added to Hornet Strike bucket).
    let cc_base = WeaponBase::from_data("corecracker", false, &[]);
    let pistol_pool = crate::data::mods::pool_for_weapon("corecracker");
    let hornet = pistol_pool.iter().find(|m| m.id == "hornet_strike").expect("hornet_strike");

    let mut t100 = default_tenno().clone();
    t100.ability_strength = 1.0;
    let cc_100 = resolve_for(&cc_base, &[], StackPolicy::Emergent, &t100);
    // 550 * (1 + (1.25 * 1.0 - 1.0)) = 550 * 1.25 = 687.5.
    assert!((cc_100.damage.total() - 687.5).abs() < 1e-6, "got {}", cc_100.damage.total());

    let mut t200 = default_tenno().clone();
    t200.ability_strength = 2.0;
    let cc_200_hs = resolve_for(&cc_base, &[hornet], StackPolicy::Emergent, &t200);
    // 550 * (1 + 2.20 + (1.25 * 2.0 - 1.0)) = 550 * 4.70 = 2585.0 (additive with Hornet Strike, not multiplicative!).
    assert!((cc_200_hs.damage.total() - 2585.0).abs() < 1e-6, "got {}", cc_200_hs.damage.total());

    // 3. Blood Gambit: +75% Multishot * Strength on guns, excluded on melee, doubled (+150% * Strength) on Corecracker.
    let bg_picks = [AbilityPick { id: "blood_gambit", duration_seconds: Some(30.0), ..Default::default() }];
    let c200 = Caster { strength: 2.0, ..Caster::default() };
    assert!(abilities::resolve(&bg_picks, &c200, "sword", "melee").is_empty());
    let bg_gun = abilities::resolve(&bg_picks, &c200, "pistol", "exalted");
    assert!((abilities::multishot_for_weapon_at(&bg_gun, 1.0, None) - 1.50).abs() < 1e-9);
    assert!((abilities::multishot_for_weapon_at(&bg_gun, 1.0, Some("neutralize")) - 1.50).abs() < 1e-9);
    assert!((abilities::multishot_for_weapon_at(&bg_gun, 1.0, Some("corecracker")) - 3.00).abs() < 1e-9);

    // 4. Vondar multishot_adds_damage + Blood Gambit (+75% MS at 100% Strength) + Hell's Chamber (+120% MS):
    // Fixed 6-projectile volley deals 6 * 128 * (1 + 1.20 + 0.75) = 768 * 2.95 = 2265.6 on one pull.
    let vondar = WeaponBase::from_data("vondar", false, &[]);
    let sg_pool = crate::data::mods::pool_for_weapon("vondar");
    let hells = sg_pool.iter().find(|m| m.id == "hells_chamber").expect("hells_chamber");
    let v_panel = resolve(&vondar, &[hells], StackPolicy::Emergent);
    assert!(v_panel.multishot_adds_damage);
    let bg_100 = abilities::resolve(&bg_picks, &Caster::default(), "shotgun", "primary");
    let p_vondar = FightParams {
        damage: v_panel.damage,
        base_multishot: v_panel.base_multishot,
        multishot: v_panel.multishot,
        multishot_adds_damage: v_panel.multishot_adds_damage,
        fire_rate: 1.0,
        base_crit_chance: 0.0,
        status_chance: 0.0,
        arcane: ArcaneFx::none(),
        abilities: bg_100,
        duration_seconds: 0.5,
        foe: dummy_foe(100_000.0),
        body_parts: body_only,
        ..FightParams::default()
    };
    assert!((run_seed(&p_vondar, 1).tally.effective() - 2265.6).abs() < 1e-4);
}

#[test]
fn primary_plated_round_scales_on_reload_and_clears_on_incarnon() {
    use crate::fight::DamageType::Impact;
    use crate::model::StackPolicy;

    let def = crate::data::arcanes::for_slot("primary", "primary_plated_round")
        .expect("primary_plated_round");
    assert!(!def.has_unmodeled(), "Primary Plated Round is now modelled");
    assert!(def.desc_at(0).contains("Lasts for 3s."));
    assert!(def.desc_at(4).contains("Lasts for 8s."));
    assert!(def.desc_at(5).contains("Lasts for 10s."));

    let fx = def.fx(5, StackPolicy::Emergent, &[], default_tenno());
    assert!((fx.plated_round_duration - 10.0).abs() < 1e-9);
    // Formula: 0.15 * sqrt(5 * max_magazine), scaled by loaded / max_magazine.
    for (mag, expected) in [
        (1.0, 0.15 * 5.0_f64.sqrt()),
        (5.0, 0.15 * 5.0),
        (20.0, 0.15 * 10.0),
        (80.0, 0.15 * 20.0),
        (116.0, 0.15 * (580.0_f64).sqrt()),
    ] {
        assert!((fx.plated_round_bonus(mag, mag) - expected).abs() < 1e-9);
        assert!((fx.plated_round_bonus(mag * 0.5, mag) - expected * 0.5).abs() < 1e-9);
    }

    // Live fight: 20-round magazine reloads once (1.0 s) and gains +150% additive base damage for 10 s.
    let body_only = vec![crate::target::BodyPart {
        name: "body".into(),
        multiplier: 1.0,
        is_head: false,
        is_weak_point: false,
        crit_bonus: false,
        aim_weight: 1.0,
        ..Default::default()
    }];
    let mk = |with_arcane: bool| FightParams {
        damage: DamageVector::new().with(Impact, 100.0),
        magazine_size: 20.0,
        reload_seconds: 1.0,
        fire_rate: 20.0,
        multishot: 1.0,
        ammo_cost: 1.0,
        infinite_reserve: true,
        base_crit_chance: 0.0,
        status_chance: 0.0,
        arcane: if with_arcane { fx.clone() } else { ArcaneFx::none() },
        duration_seconds: 3.0,
        foe: dummy_foe(1_000_000.0),
        body_parts: body_only.clone(),
        ..FightParams::default()
    };
    let plain = run_seed(&mk(false), 1).tally.effective();
    let plated = run_seed(&mk(true), 1).tally.effective();
    // First 20 shots (0..0.95s): unbuffed (2000). Reload completes at 1.95s.
    // Next 20 shots (1.95..2.90s): +150% base damage => 250 each (5000). Total = 7000 vs 4000.
    assert!((plain - 4000.0).abs() < 1e-3, "plain={plain}");
    assert!((plated - 7000.0).abs() < 1e-1, "plated={plated}");
}

#[test]
fn tau_impact_death_tether_melee_vortex_exodia_hunt_and_spawn_slot_respawn() {
    use crate::fight::procs::{drain_area_procs, AreaProcs};

    // 1. Melee Vortex and Exodia Hunt arcane definitions resolve cleanly without unmodelled/out_of_scope flags.
    let vortex_def = crate::data::arcanes::for_slot("melee", "melee_vortex").expect("melee_vortex");
    assert!(!vortex_def.has_out_of_scope(), "Melee Vortex is now modelled");
    assert!(!vortex_def.has_unmodeled());
    let vortex_fx = vortex_def.fx(5, StackPolicy::Emergent, &[], default_tenno());
    assert!((vortex_fx.melee_vortex_chance - 0.45).abs() < 1e-9);
    assert!((vortex_fx.melee_vortex_radius_m - 18.0).abs() < 1e-9);
    assert!((vortex_fx.melee_vortex_duration_seconds - 1.5).abs() < 1e-9);

    let hunt_def = crate::data::arcanes::for_slot("zaw", "exodia_hunt").expect("exodia_hunt");
    assert!(!hunt_def.has_unmodeled(), "Exodia Hunt is now modelled");
    assert!(hunt_def.desc_at(0).contains("6m"));
    assert!(hunt_def.desc_at(3).contains("12m"));
    let hunt_fx = hunt_def.fx(3, StackPolicy::Emergent, &["zaw"], default_tenno());
    assert!((hunt_fx.slam_pull_chance - 0.50).abs() < 1e-9);
    assert!((hunt_fx.slam_pull_radius_m - 12.0).abs() < 1e-9);

    // 2. TauImpact on-death tether in a multi-target formation:
    // Body 0 at (0, 0) dies with 5 TauImpact stacks -> radius = 5 + 5 = 10 m.
    // Body 1 at (6, 0) (no Overguard) is pulled to 0.5 m equilibrium over 0.75 s.
    // Body 2 at (0, 6) WITH Overguard ignores the pull.
    // Body 3 at (12, 0) outside 10 m is untouched.
    let foe_no_og = dummy_foe(10_000.0);
    let mut foe_og = dummy_foe(10_000.0);
    foe_og.base_overguard = 5_000.0;

    let p = FightParams {
        target_at: Vec2::new(0.0, 0.0),
        foe: foe_no_og.clone(),
        others: vec![
            FoeSpec {
                id: "b1".into(),
                params: foe_no_og.clone(),
                at: Vec2::new(6.0, 0.0),
                body_parts: BodyPart::humanoid(),
            },
            FoeSpec {
                id: "b2_og".into(),
                params: foe_og.clone(),
                at: Vec2::new(0.0, 6.0),
                body_parts: BodyPart::humanoid(),
            },
            FoeSpec {
                id: "b3_far".into(),
                params: foe_no_og.clone(),
                at: Vec2::new(12.0, 0.0),
                body_parts: BodyPart::humanoid(),
            },
        ],
        ..FightParams::default()
    };

    let mut bodies = vec![
        Body {
            state: TargetState::spawn(&foe_no_og, Vec2::new(0.0, 0.0)),
            debuffs: DebuffState::default(),
            fallen: false,
            irradiate: Default::default(),
        },
        Body {
            state: TargetState::spawn(&foe_no_og, Vec2::new(6.0, 0.0)),
            debuffs: DebuffState::default(),
            fallen: false,
            irradiate: Default::default(),
        },
        Body {
            state: TargetState::spawn(&foe_og, Vec2::new(0.0, 6.0)),
            debuffs: DebuffState::default(),
            fallen: false,
            irradiate: Default::default(),
        },
        Body {
            state: TargetState::spawn(&foe_no_og, Vec2::new(12.0, 0.0)),
            debuffs: DebuffState::default(),
            fallen: false,
            irradiate: Default::default(),
        },
    ];
    for _ in 0..5 {
        bodies[0].debuffs.tau_impact.push(8.0);
    }
    bodies[0].debuffs.on_death(1.0, Seat::WIELDER, None, &foe_no_og);
    // Body 0 itself immediately respawns at its spawn slot (displacement == None).
    assert!(bodies[0].debuffs.displacement.is_none());

    let mut area = AreaProcs::new(crate::rules::space::Neighbours::build(&p.body_positions()));
    let mut w = windows_for(&p);
    let mut gal = GalStacks::default();
    let mut arc = ArcRuntime::init(&p);
    let mut r = RunResult::default();
    let mut rec = crate::record::Record::off();
    let mut rng = Rng::new(7);
    drain_area_procs(
        &mut w, &mut bodies, &p, &p, &mut area, &mut gal, &mut arc, &mut r, &mut rec, 1.0, &mut rng,
    );

    // Body 1 was pulled inward (-5.5 m along X to x = +0.5 m at t = 1.75 s); Body 2 (Overguard) and Body 3 (12 m > 10 m) stayed put.
    assert!(bodies[1].debuffs.displacement.is_some(), "b1 within 10 m without OG must be pulled");
    assert!(bodies[2].debuffs.displacement.is_none(), "b2 with Overguard must ignore pull");
    assert!(bodies[3].debuffs.displacement.is_none(), "b3 at 12 m must be outside 10 m tether");

    let live_b1 = crate::fight::displacement::live_floor_at(&bodies[1], Vec2::new(6.0, 0.0), 1.75);
    assert!((live_b1.x - 0.5).abs() < 1e-6 && live_b1.y.abs() < 1e-6, "b1 settled at 0.5 m shell: {live_b1:?}");

    // 3. Spawn-slot respawn ("原地复活"): when pulled Body 1 dies at t = 2.0 s carrying 10 TauImpact stacks
    // (radius = 15 m, centered at its pulled death coordinate x = 0.5 m -> reaches Body 3 at x = 12.0 m, dist = 11.5 m <= 15 m!),
    // Body 1's replacement immediately respawns back at its original grid slot (6.0, 0.0), while Body 3 gets pulled!
    for _ in 0..10 {
        bodies[1].debuffs.tau_impact.push(10.0);
    }
    bodies[1].debuffs.on_death(2.0, Seat::WIELDER, None, &foe_no_og);
    let respawned_b1 = crate::fight::displacement::live_floor_at(&bodies[1], Vec2::new(6.0, 0.0), 2.0);
    assert!((respawned_b1.x - 6.0).abs() < 1e-9 && respawned_b1.y.abs() < 1e-9, "respawned b1 must return to original grid slot (6, 0)");

    drain_area_procs(
        &mut w, &mut bodies, &p, &p, &mut area, &mut gal, &mut arc, &mut r, &mut rec, 2.0, &mut rng,
    );
    assert!(bodies[3].debuffs.displacement.is_some(), "b3 (11.5 m from b1's pulled death point) must be caught by 15 m death tether");
    let live_b3 = crate::fight::displacement::live_floor_at(&bodies[3], Vec2::new(12.0, 0.0), 2.75);
    assert!((live_b3.x - 1.0).abs() < 1e-6, "b3 pulled to 0.5 m from b1's death point (0.5 + 0.5 = 1.0): {live_b3:?}");
}

#[test]
fn biting_frost_bell_ringer_tek_gravity_and_devastating_mercy_cc_ecosystem() {
    // 1. Biting Frost: +200% CC and +100% CD on Frost against Frozen (10 Cold stacks) enemies.
    let bf_card = crate::data::warframes::mod_by_id("biting_frost").expect("biting_frost card");
    assert!(
        !bf_card.effects.iter().any(|e| matches!(e, crate::data::warframes::FrameEffect::Unmodelled(_))),
        "Biting Frost is fully modelled"
    );

    let frost_resolved = crate::data::warframes::resolve(&crate::data::warframes::Build {
        frame: "frost".into(),
        mods: vec![crate::data::warframes::SlotPick {
            id: "biting_frost".into(),
            ..Default::default()
        }],
        ..Default::default()
    })
    .expect("frost resolve");
    assert_eq!(frost_resolved.biting_frost, Some((2.0, 1.0)));

    let excal_resolved = crate::data::warframes::resolve(&crate::data::warframes::Build {
        frame: "excalibur".into(),
        mods: vec![crate::data::warframes::SlotPick {
            id: "biting_frost".into(),
            ..Default::default()
        }],
        ..Default::default()
    })
    .expect("excalibur resolve");
    assert_eq!(excal_resolved.biting_frost, None);

    let body_only = vec![BodyPart {
        name: "body".into(),
        multiplier: 1.0,
        is_head: false,
        crit_bonus: false,
        is_weak_point: false,
        aim_weight: 1.0,
        ..Default::default()
    }];
    let mk_frost_fight = |with_bf: bool, freeze_target: bool| {
        let mut tenno = crate::data::tenno::default_tenno().clone();
        tenno.id = "frost".into();
        if with_bf {
            tenno.biting_frost = Some((2.0, 1.0));
        }
        let mut p = FightParams {
            tenno,
            damage: DamageVector::new().with(DamageType::Cold, 100.0),
            fire_rate: 10.0,
            unmodded_fire_rate: 10.0,
            magazine_size: 200.0,
            reload_seconds: 1.0,
            multishot: 1.0,
            ammo_cost: 1.0,
            infinite_reserve: true,
            base_crit_chance: 0.50,
            unmodded_crit_chance: 0.50,
            crit_multiplier: 2.0,
            unmodded_crit_damage: 2.0,
            status_chance: if freeze_target { 2.0 } else { 0.0 },
            base_status_chance: if freeze_target { 2.0 } else { 0.0 },
            duration_seconds: 3.0,
            foe: dummy_foe(1_000_000.0),
            body_parts: body_only.clone(),
            ..FightParams::default()
        };
        if !freeze_target {
            p.foe.status_immunities.push(DamageType::Cold);
        }
        run_seed(&p, 11).tally.effective()
    };
    let frozen_no_bf = mk_frost_fight(false, true);
    let frozen_with_bf = mk_frost_fight(true, true);
    let unfrozen_no_bf = mk_frost_fight(false, false);
    let unfrozen_with_bf = mk_frost_fight(true, false);
    assert!(
        (unfrozen_with_bf - unfrozen_no_bf).abs() < 1e-6,
        "Biting Frost must pay nothing against an unfrozen target: {unfrozen_with_bf} vs {unfrozen_no_bf}"
    );
    assert!(
        frozen_with_bf > frozen_no_bf * 2.2,
        "Biting Frost must grant +200% CC & +100% CD against a Frozen target: with={frozen_with_bf} vs without={frozen_no_bf}"
    );

    // 2. Bell Ringer (beast_claws): forces knockdown on contact + +1..+4 Impact procs.
    let beast_pool = crate::data::mods::load_class("beast_claws");
    let bell = beast_pool.iter().find(|m| m.id == "bell_ringer").expect("bell_ringer in beast_claws");
    assert!(!bell.unmodeled && !bell.out_of_scope, "Bell Ringer is fully modelled");
    assert!(bell.effects.contains(&crate::model::ModEffect::KnockdownOnContact));
    assert!(bell.effects.contains(&crate::model::ModEffect::AdditionalForcedProcs(DamageType::Impact, 4)));
    let bell_desc = crate::data::mods::desc_info("bell_ringer").expect("bell_ringer desc");
    assert!(bell_desc.at(0).contains("+1 Impact"));
    assert!(bell_desc.at(3).contains("+4 Impact"));

    // 3. Tek Gravity (melee): ranked 5m..20m description and 20 m slam pull.
    let melee_pool = crate::data::mods::load_class("melee");
    let tek = melee_pool.iter().find(|m| m.id == "tek_gravity").expect("tek_gravity in melee");
    assert!(!tek.unmodeled && !tek.out_of_scope, "Tek Gravity is fully modelled");
    assert!(tek.effects.contains(&crate::model::ModEffect::SlamPullRadius(20.0)));
    let tek_desc = crate::data::mods::desc_info("tek_gravity").expect("tek_gravity desc");
    assert!(tek_desc.at(0).contains("5m."));
    assert!(tek_desc.at(3).contains("20m."));

    // 4. Thalys Devastating Mercy: 6 m radial knockdown around ground-finished target.
    let thalys_evos = crate::data::evolutions::for_weapon("thalys");
    let mercy_evo = thalys_evos
        .iter()
        .find(|e| e.id == "thalys_devastating_mercy")
        .expect("thalys_devastating_mercy");
    assert!(mercy_evo.unmodeled_effects().is_empty() && mercy_evo.out_of_scope_effects().is_empty());

    let foe_no_og = dummy_foe(10_000.0);
    let mut foe_og = dummy_foe(10_000.0);
    foe_og.base_overguard = 5_000.0;
    let p_kd = FightParams {
        target_at: Vec2::new(0.0, 0.0),
        foe: foe_no_og.clone(),
        others: vec![
            FoeSpec {
                id: "near".into(),
                params: foe_no_og.clone(),
                at: Vec2::new(4.5, 0.0),
                body_parts: BodyPart::humanoid(),
            },
            FoeSpec {
                id: "near_og".into(),
                params: foe_og.clone(),
                at: Vec2::new(0.0, 4.5),
                body_parts: BodyPart::humanoid(),
            },
            FoeSpec {
                id: "far".into(),
                params: foe_no_og.clone(),
                at: Vec2::new(9.0, 0.0),
                body_parts: BodyPart::humanoid(),
            },
        ],
        ..FightParams::default()
    };
    let mut kd_bodies = vec![
        Body {
            state: TargetState::spawn(&foe_no_og, Vec2::new(0.0, 0.0)),
            debuffs: DebuffState::default(),
            fallen: false,
            irradiate: Default::default(),
        },
        Body {
            state: TargetState::spawn(&foe_no_og, Vec2::new(4.5, 0.0)),
            debuffs: DebuffState::default(),
            fallen: false,
            irradiate: Default::default(),
        },
        Body {
            state: TargetState::spawn(&foe_og, Vec2::new(0.0, 4.5)),
            debuffs: DebuffState::default(),
            fallen: false,
            irradiate: Default::default(),
        },
        Body {
            state: TargetState::spawn(&foe_no_og, Vec2::new(9.0, 0.0)),
            debuffs: DebuffState::default(),
            fallen: false,
            irradiate: Default::default(),
        },
    ];
    crate::fight::heavy_status::finisher_knockdown(0, 6.0, &p_kd, 1.0, &mut kd_bodies);
    assert!(kd_bodies[1].debuffs.knockdown.is_some_and(|e| e > 1.0), "4.5 m un-OG neighbour knocked down");
    assert!(kd_bodies[2].debuffs.knockdown.is_none(), "Overguard blocks Devastating Mercy knockdown");
    assert!(kd_bodies[3].debuffs.knockdown.is_none(), "9.0 m neighbour outside 6 m radius");
}

fn chipflip_max_rank() -> ArcaneFx {
    crate::data::arcanes::for_slot("primary", "shotgun_chipflip").unwrap()
        .fx(5, StackPolicy::Emergent, &[], default_tenno())
}

#[test]
fn chipflip_streaks_have_separate_fixed_windows_and_share_stage2_passes() {
    let p = FightParams { arcane: chipflip_max_rank(), ..FightParams::default() };
    let mut rt = ArcRuntime::init(&p);
    for t in [0.0, 0.125, 0.25] {
        rt.note_chipflip_pellet(&p, 1, (0, 0), true, false, t, 1);
        if t > 0.0 { rt.note_chipflip_pellet(&p, 1, (0, 0), false, false, t, 1); }
    }
    assert_eq!(rt.chipflip_passes, 1);
    rt.note_chipflip_pellet(&p, 1, (0, 0), true, false, 0.251, 1);
    rt.note_chipflip_pellet(&p, 1, (0, 0), false, false, 0.251, 1);
    // Shared counter: 1 WP pass + 1 non-WP pass = 2 passes total.
    assert_eq!(rt.chipflip_passes, 2);
    for t in [0.3, 0.31] {
        rt.note_chipflip_pellet(&p, 2, (0, 0), true, false, t, 1);
    }
    assert_eq!(rt.chipflip_passes, 2);
    // 3rd WP hit of shot 2 completes the shared 3-pass cycle -> grants CC at t=0.32.
    rt.note_chipflip_pellet(&p, 2, (0, 0), true, false, 0.32, 1);
    assert_eq!(rt.chipflip_passes, 0);
    assert_eq!(rt.chipflip_cc_until, 5.32);
    assert_eq!(rt.chipflip_cc(&p, 5.319), 1.5);
    assert_eq!(rt.chipflip_cc(&p, 5.32), 0.0);
    assert_eq!(rt.chipflip_cd(&p, 0.4), 0.0);
    assert_eq!(rt.chipflip_cd_until, 0.0);
    // 4th WP hit of shot 2 rolls into the next shared cycle.
    rt.note_chipflip_pellet(&p, 2, (0, 0), true, false, 0.375, 1);
    assert_eq!(rt.chipflip_passes, 1);
}

#[test]
fn chipflip_counts_packets_per_victim_and_keeps_the_remainder() {
    let mut p = FightParams { arcane: chipflip_max_rank(), ..FightParams::default() };
    for n in [3, 8] {
        p.arcane.chipflip_threshold = n;
        let mut rt = ArcRuntime::init(&p);
        for victim in [(0, 0), (1, 0), (0, 1)] {
            rt.note_chipflip_pellet(&p, 1, victim, true, false, 0., n - 1);
        }
        assert_eq!(rt.chipflip_passes, 0);
        rt.note_chipflip_pellet(&p, 1, (0, 1), true, false, 0.25, 1);
        assert_eq!(rt.chipflip_passes, 1);
        rt.note_chipflip_pellet(&p, 2, (1, 0), true, false, 1., 2 * n + 1);
        assert_eq!(rt.chipflip_passes, 2);
        assert_eq!(rt.chipflip_cc_until, 6.);
        // Shared counter already holds 2 passes; a non-WP pass pushes to 3+ -> grants CD.
        rt.note_chipflip_pellet(&p, 3, (0, 0), false, false, 2., n);
        assert_eq!(rt.chipflip_cd_until, 7.);
    }
}

#[test]
fn chipflip_crit_bonuses_reach_ricochets() {
    let weapon = WeaponBase::from_data("boar_prime", false, &[]);
    let panel = resolve(&weapon, &[], StackPolicy::Emergent);
    let mut arena = crate::arena::Arena::training(0.1);
    arena.others.push(FoeSpec {
        id: "bounce".into(), params: Foe::training_dummy(), body_parts: BodyPart::humanoid(),
        at: Vec2::new(1.0, arena.target_at.y),
    });
    let run = |aim_head: bool, enabled: bool| {
        let mut p = FightParams::from_panel(&panel, &arena, &chipflip_max_rank());
        if !enabled { p.arcane = ArcaneFx::none(); }
        p.body_parts = if aim_head { all_head() } else { mono_body(1.0) };
        p.ricochet = Some(crate::model::Ricochet {
            reflects_from_surfaces: false, walls_only: false, weakpoint_only: false,
            bounces: 1, chance: 1.0, damage_scale: 1.0, range_m: 6.0,
            headshot_chance: if aim_head { 0.0 } else { 1.0 },
        });
        p.spread = None;
        p.critical_inputs = None;
        p.base_crit_chance = if aim_head { 0.0 } else { 1.0 };
        p.unmodded_crit_chance = 1.0;
        p.status_chance = 0.0;
        let r = run_seed(&p, 41);
        assert_eq!(r.shots, 1);
        (r.taken.by_body().0[1], r.procs)
    };
    let (base, _) = run(false, false);
    assert!(base > 0.0);
    assert!(run(false, true).0 > base);
    assert_eq!(run(true, false).1, 0);
    assert_eq!(run(true, true).1, 0);
    assert!(run(true, true).0 > run(true, false).0);
}

#[test]
fn pistol_ammo_requires_an_eligible_weakpoint_kill_and_cannot_refresh() {
    for (id, allowed) in [("lex", true), ("athodai", false), ("athodai_alt", false), ("braton", false)] {
        let base = WeaponBase::from_data(id, false, &[]);
        assert_eq!(resolve(&base, &[], StackPolicy::Emergent).triggers_pistol_ammo, allowed, "{id}");
    }
    let mut p = FightParams {
        triggers_pistol_ammo: true,
        magazine_size: 3.,
        fire_rate: 4.,
        duration_seconds: 4.,
        body_parts: all_head(),
        foe: dummy_foe(10.),
        damage: DamageVector::new().with(Impact, 100.),
        ..flat_base()
    };
    p.body_parts[0].multiplier = 3.;
    for rank in 0..=5 {
        let (chance, duration) = frame_hit_arcanes(rank).pistol_ammo.unwrap();
        assert_eq!((chance, duration), ((rank + 1) as f32 / 10., 12.));
    }
    p.tenno.hit_arcanes.pistol_ammo = Some((1., 12.));
    let mut rt = ArcRuntime::init(&p);
    let mut rng = Rng::new(7);
    for (at, until) in [(0., 12.), (11., 12.), (12., 24.)] {
        rt.pistol_weakpoint_kill(&p, at, &mut rng);
        assert_eq!(rt.pistol_ammo_until, until);
    }
    assert_eq!(monte_carlo(&p, 1, 1).mean_reloads, 0.);
    p.body_parts = mono_body(1.);
    assert!(monte_carlo(&p, 1, 1).mean_reloads > 0.);
}

#[test]
fn ability_slash_uses_native_regen_without_a_bleed_roll() {
    let mut p = FightParams {
        fire_rate: 0.1,
        duration_seconds: 6.1,
        summoned_by: Some("hysteria"),
        damage: DamageVector::new().with(Slash, 100.),
        ..flat_base()
    };
    p.tenno.health = 100.;
    p.tenno.shield = 0.;
    p.tenno.armor = 0.;
    p.tenno.overguard = 0.;
    p.tenno.hit_arcanes = frame_hit_arcanes(5);
    assert_eq!(p.tenno.hit_arcanes.ability_regen, Some((0.11999999, 6.)));
    p.tenno.incoming_hits.push(IncomingHit {
        damage_types: None,
        projectile: false, at: 0., damage: 90., blocking: false, ally_distance_m: None,
        source_body: None, windup_seconds: 0.,
    });
    let r = run_seed(&p, 41);
    assert_eq!(r.procs, 0);
    assert_eq!(r.incoming.ability_health_restored, 71.);
    assert_eq!(r.incoming.melee_health_restored, 0.);
    p.damage = DamageVector::new().with(Impact, 100.);
    assert_eq!(run_seed(&p, 41).incoming.ability_health_restored, 0.);
    p.damage = DamageVector::new().with(Slash, 100.);
    p.summoned_by = None;
    assert_eq!(run_seed(&p, 41).incoming.ability_health_restored, 0.);
}

#[test]
fn point_attraction_replaces_only_shorter_windows() {
    let mut db = DebuffState::default();
    let mut foe = Foe::training_dummy();
    for (rank, duration) in [0.5, 1., 1.5, 2.].into_iter().enumerate() {
        assert!(db.point_attraction(&foe, 1., duration), "rank {rank}");
        assert!(!db.point_attraction(&foe, 1., duration));
        assert_eq!(db.attractor, [1. + duration]);
        assert_eq!(db.radiant_attractor_until, Some(1. + duration));
        assert_eq!(db.radiant_attractor_part, crate::scene::AttractorPart::AnyPart);
    }
    assert!(!db.point_attraction(&foe, 1.5, 1.));
    foe.status_immunities.push(DamageType::Void);
    assert!(!db.point_attraction(&foe, 2., 2.));
    assert_eq!(db.attractor, [3.]);
    assert_eq!(db.radiant_attractor_until, Some(3.));
}
