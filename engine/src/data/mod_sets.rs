// SPDX-License-Identifier: AGPL-3.0-or-later
//! Declarative MOD SET loader: `data/mod_sets/<id>.yaml` -> the set bonuses.
//!
//! A set bonus is not a property of any one mod — it is what a GROUP of them
//! grants together — so it is defined once here and every member just names
//! its set (`set: vigilante`), the same define-once/reference-anywhere rule
//! `data/README.md` states for perks.
//!
//! Bonuses scale per unique equipped member across Warframe, Primary,
//! Secondary, Melee, Companion and Companion Weapon slots (duplicate member
//! identities count at most once). Mods slotted on an Exalted weapon never
//! contribute to Warframe or normal weapons, and sets carrying
//! `POWER_WEAPON` exclusion (`blocks_exalted`) do not install onto Exalted
//! weapons.

use std::collections::BTreeSet;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::model::{AeroSet, CarnisSet, JugulusSet, MechaSet, SaxumSet, StrainSet, TekSet};

/// What a set grants per equipped member.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetBonusKind {
    /// Chance to raise a critical hit's tier by one (Vigilante).
    CritTierUpgrade,
    /// Crit chance per combo multiplier for melee (Gladiator).
    CritChancePerCombo,
    /// Enhances all members when the set is complete (Sacrificial, Kinbound).
    SelfScaling,
    /// Lifted enemies explode on death (Saxum).
    LiftedDeathExplosion,
    /// Ground Slam radial shockwave damage bonus (Nira).
    SlamShockwaveDamage,
    /// Ground Slam tentacles dealing Puncture damage and Stunned (Jugulus).
    SlamTentacles,
    /// Holstered weapon auto-reload rate per second (Synth).
    HolsterReload,
    /// Marked target on-death status proliferation (Mecha).
    MarkedStatusSpread,
    /// Beast companion melee multiplier against Slash-procced enemies (Hunter).
    CompanionSlashDamage,
    /// Companion marked zone dealing Slash DPS and enabling Tek Collateral (Tek).
    CompanionZone,
    /// Helminth Charger cyst growth and maggot pop cycle (Strain).
    CystMaggots,
    /// Aim-glide marked enemies sleep on landing with `PM_STUN` (Aero).
    AimGlideSleep,
    /// Heavy Attack teleport range (Amar).
    HeavyAttackTeleport,
    /// Airborne knockdown/stagger block chance (Motus).
    AirborneKnockdownBlock,
    /// Passive airborne damage reduction (Boreal).
    AirborneDamageReduction,
    /// Heavy Attack kill evasion, injury block and status cleanse/immunity (Carnis).
    HeavyKillDefense,
    /// Wall-latch multiplicative damage reduction (Proton).
    WallLatchDamageReduction,
    /// Warframe-layer set bonus (Augur).
    WarframeLayer,
    /// Parsed but not modeled — the mod set still loads.
    Unmodeled,
}

#[derive(Debug, Clone)]
pub struct ModSetDef {
    pub id: &'static str,
    pub name: &'static str,
    pub members: u32,
    pub kind: SetBonusKind,
    pub per_mod: f64,
    pub blocks_exalted: bool,
    pub health_pct: Vec<f32>,
    pub damage_radius_m: Vec<f64>,
    pub knockback_radius_m: Vec<f64>,
    pub knockback_impulse: f64,
    pub cooldown_seconds: Vec<f64>,
    pub single_cooldown_seconds: f64,
    pub spawn_radius_m: Vec<f64>,
    pub puncture_damage: Vec<f64>,
    pub stun_extension_seconds: Vec<f64>,
    pub mark_range_m: f64,
    pub duration_seconds: Vec<f64>,
    pub spread_radius_m: Vec<f64>,
    pub radius_m: Vec<f64>,
    pub dps: Vec<f64>,
    pub max_cysts: Vec<u32>,
    pub cyst_interval_seconds: f64,
    pub pop_cycle_seconds: f64,
    pub maggot_duration_seconds: Vec<f64>,
    pub max_marked: u32,
    pub wake_damage_threshold: f64,
    pub evasion: Vec<f64>,
    pub multiply_factor: Vec<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum CooldownField {
    One(f64),
    Many(Vec<f64>),
}

#[derive(Debug, Deserialize)]
struct BonusFile {
    kind: String,
    #[serde(default)]
    per_mod: f64,
    #[serde(default)]
    blocks_exalted: bool,
    #[serde(default)]
    health_pct: Vec<f32>,
    #[serde(default)]
    damage_radius_m: Vec<f64>,
    #[serde(default)]
    knockback_radius_m: Vec<f64>,
    #[serde(default)]
    knockback_impulse: f64,
    #[serde(default)]
    cooldown_seconds: Option<CooldownField>,
    #[serde(default)]
    spawn_radius_m: Vec<f64>,
    #[serde(default)]
    puncture_damage: Vec<f64>,
    #[serde(default)]
    stun_extension_seconds: Vec<f64>,
    #[serde(default)]
    mark_range_m: f64,
    #[serde(default)]
    duration_seconds: Vec<f64>,
    #[serde(default)]
    spread_radius_m: Vec<f64>,
    #[serde(default)]
    radius_m: Vec<f64>,
    #[serde(default)]
    dps: Vec<f64>,
    #[serde(default)]
    max_cysts: Vec<u32>,
    #[serde(default)]
    cyst_interval_seconds: f64,
    #[serde(default)]
    pop_cycle_seconds: f64,
    #[serde(default)]
    maggot_duration_seconds: Vec<f64>,
    #[serde(default)]
    max_marked: u32,
    #[serde(default)]
    wake_damage_threshold: f64,
    #[serde(default)]
    evasion: Vec<f64>,
    #[serde(default)]
    multiply_factor: Vec<f64>,
}

#[derive(Debug, Deserialize)]
struct SetFile {
    id: String,
    name: String,
    #[serde(default)]
    members: u32,
    bonus: BonusFile,
}

fn pick_f64(arr: &[f64], count: usize) -> f64 {
    arr.get(count.saturating_sub(1)).or_else(|| arr.last()).copied().unwrap_or(0.0)
}

fn pick_f32(arr: &[f32], count: usize) -> f32 {
    arr.get(count.saturating_sub(1)).or_else(|| arr.last()).copied().unwrap_or(0.0)
}

fn pick_u32(arr: &[u32], count: usize) -> u32 {
    arr.get(count.saturating_sub(1)).or_else(|| arr.last()).copied().unwrap_or(0)
}

fn all() -> &'static [ModSetDef] {
    static S: OnceLock<Vec<ModSetDef>> = OnceLock::new();
    S.get_or_init(|| {
        let mut out: Vec<ModSetDef> = crate::data::files_under("mod_sets/")
            .map(|(path, text)| {
                serde_norway::from_str::<SetFile>(text).unwrap_or_else(|e| panic!("{path}: {e}"))
            })
            .map(|f| {
                let (cooldown_seconds, single_cooldown_seconds) = match f.bonus.cooldown_seconds {
                    Some(CooldownField::One(v)) => (Vec::new(), v),
                    Some(CooldownField::Many(vs)) => (vs, 0.0),
                    None => (Vec::new(), 0.0),
                };
                ModSetDef {
                    id: Box::leak(f.id.into_boxed_str()),
                    name: Box::leak(f.name.into_boxed_str()),
                    members: f.members,
                    kind: match f.bonus.kind.as_str() {
                        "crit_tier_upgrade_chance" => SetBonusKind::CritTierUpgrade,
                        "crit_chance_per_combo" => SetBonusKind::CritChancePerCombo,
                        "enhances_own_mods" => SetBonusKind::SelfScaling,
                        "lifted_death_explosion" => SetBonusKind::LiftedDeathExplosion,
                        "slam_shockwave_damage" => SetBonusKind::SlamShockwaveDamage,
                        "slam_tentacles" => SetBonusKind::SlamTentacles,
                        "holster_reload" => SetBonusKind::HolsterReload,
                        "marked_status_spread" => SetBonusKind::MarkedStatusSpread,
                        "companion_slash_damage" => SetBonusKind::CompanionSlashDamage,
                        "companion_zone" => SetBonusKind::CompanionZone,
                        "cyst_maggots" => SetBonusKind::CystMaggots,
                        "aim_glide_sleep" => SetBonusKind::AimGlideSleep,
                        "heavy_attack_teleport" => SetBonusKind::HeavyAttackTeleport,
                        "airborne_knockdown_block" => SetBonusKind::AirborneKnockdownBlock,
                        "airborne_damage_reduction" => SetBonusKind::AirborneDamageReduction,
                        "heavy_kill_defense" => SetBonusKind::HeavyKillDefense,
                        "wall_latch_damage_reduction" => SetBonusKind::WallLatchDamageReduction,
                        "warframe_layer" => SetBonusKind::WarframeLayer,
                        _ => SetBonusKind::Unmodeled,
                    },
                    per_mod: f.bonus.per_mod,
                    blocks_exalted: f.bonus.blocks_exalted,
                    health_pct: f.bonus.health_pct,
                    damage_radius_m: f.bonus.damage_radius_m,
                    knockback_radius_m: f.bonus.knockback_radius_m,
                    knockback_impulse: f.bonus.knockback_impulse,
                    cooldown_seconds,
                    single_cooldown_seconds,
                    spawn_radius_m: f.bonus.spawn_radius_m,
                    puncture_damage: f.bonus.puncture_damage,
                    stun_extension_seconds: f.bonus.stun_extension_seconds,
                    mark_range_m: f.bonus.mark_range_m,
                    duration_seconds: f.bonus.duration_seconds,
                    spread_radius_m: f.bonus.spread_radius_m,
                    radius_m: f.bonus.radius_m,
                    dps: f.bonus.dps,
                    max_cysts: f.bonus.max_cysts,
                    cyst_interval_seconds: f.bonus.cyst_interval_seconds,
                    pop_cycle_seconds: f.bonus.pop_cycle_seconds,
                    maggot_duration_seconds: f.bonus.maggot_duration_seconds,
                    max_marked: f.bonus.max_marked,
                    wake_damage_threshold: f.bonus.wake_damage_threshold,
                    evasion: f.bonus.evasion,
                    multiply_factor: f.bonus.multiply_factor,
                }
            })
            .collect();
        out.sort_by_key(|s| s.id);
        out
    })
}

/// The factor a self-scaling set applies to one of its own members when complete.
pub fn self_scale_for(m: &crate::model::ModDef, equipped: &[&crate::model::ModDef]) -> f64 {
    let Some(set) = m.set.and_then(set_def) else { return 1.0 };
    if set.kind != SetBonusKind::SelfScaling {
        return 1.0;
    }
    let have = equipped.iter().filter(|x| x.set == Some(set.id)).count();
    if have >= set.members as usize { 1.0 + set.per_mod } else { 1.0 }
}

/// Every set in the data, by id.
pub fn sets() -> &'static [ModSetDef] {
    all()
}

/// Count unique equipped members of `set_id` across the active weapon, linked
/// Warframe, companion and holstered slots. Duplicate member identities count
/// at most once (`0x10e5f9d..0x10e631b`). Sets marked `blocks_exalted`
/// (`POWER_WEAPON` exclusion) return 0 on Exalted weapons.
pub fn count_set(
    set_id: &str,
    weapon_mods: &[&crate::model::ModDef],
    tenno: &crate::data::tenno::Tenno,
    is_exalted: bool,
) -> usize {
    let Some(def) = set_def(set_id) else { return 0 };
    if is_exalted && def.blocks_exalted {
        return 0;
    }
    let mut unique_ids: BTreeSet<&str> = BTreeSet::new();
    for m in weapon_mods {
        if m.set == Some(set_id) {
            unique_ids.insert(m.id);
        }
    }
    let mut extra_named = 0usize;
    for (s, mid) in &tenno.mod_set_members {
        if s == set_id && unique_ids.insert(mid.as_str()) {
            extra_named += 1;
        }
    }
    let mut aura_named = 0usize;
    for pick in &tenno.auras {
        if let Some(a) = crate::data::auras::by_id(&pick.id) {
            if a.set.as_deref() == Some(set_id) && unique_ids.insert(a.id.as_str()) {
                aura_named += 1;
            }
        }
    }
    let weapon_unique = unique_ids.len() - extra_named - aura_named;
    let total = if !tenno.mod_set_members.is_empty() && tenno.mod_set_members.iter().any(|(s, _)| s == set_id) {
        weapon_unique + extra_named + aura_named
    } else {
        let tenno_plain = tenno.mod_sets.iter().filter(|id| id.as_str() == set_id).count();
        weapon_unique + tenno_plain + aura_named
    };
    total.min(def.members as usize)
}

/// Count the members carried by weapon mod pools, excluding Warframe cards.
pub fn members_carried(set_id: &str) -> u32 {
    static COUNTS: OnceLock<Vec<(String, u32)>> = OnceLock::new();
    let counts = COUNTS.get_or_init(|| {
        let mut out: Vec<(String, u32)> = Vec::new();
        for (_path, text) in crate::data::files_under("mods/") {
            let Some(set) = text.lines().find_map(|l| l.strip_prefix("set:")) else { continue };
            let set = set.split('#').next().unwrap_or("").trim().to_string();
            if set.is_empty() {
                continue;
            }
            match out.iter_mut().find(|(s, _)| *s == set) {
                Some(e) => e.1 += 1,
                None => out.push((set, 1)),
            }
        }
        out
    });
    counts.iter().find(|(s, _)| s == set_id).map_or(0, |(_, n)| *n)
}

/// Count the weapon and linked Warframe members of a combo-crit set.
pub fn combo_crit_sets<'a>(
    mods: &'a [&'a crate::model::ModDef],
    tenno: &'a crate::data::tenno::Tenno,
) -> impl Iterator<Item = (&'static ModSetDef, usize)> + 'a {
    sets().iter().filter(|s| s.kind == SetBonusKind::CritChancePerCombo).filter_map(move |s| {
        let count = count_set(s.id, mods, tenno, false);
        (count > 0).then_some((s, count))
    })
}

pub fn set_def(id: &str) -> Option<&'static ModSetDef> {
    all().iter().find(|s| s.id == id)
}

pub fn saxum_at(count: usize) -> Option<SaxumSet> {
    let def = set_def("saxum")?;
    (count > 0).then(|| SaxumSet {
        health_pct: pick_f32(&def.health_pct, count),
        damage_radius_m: pick_f64(&def.damage_radius_m, count),
        knockback_radius_m: pick_f64(&def.knockback_radius_m, count),
        knockback_impulse: def.knockback_impulse,
        cooldown_seconds: def.single_cooldown_seconds,
    })
}

pub fn jugulus_at(count: usize) -> Option<JugulusSet> {
    let def = set_def("jugulus")?;
    (count > 0).then(|| JugulusSet {
        spawn_radius_m: pick_f64(&def.spawn_radius_m, count),
        puncture_damage: pick_f64(&def.puncture_damage, count),
        stun_extension_seconds: pick_f64(&def.stun_extension_seconds, count),
        cooldown_seconds: pick_f64(&def.cooldown_seconds, count),
    })
}

pub fn mecha_at(count: usize) -> Option<MechaSet> {
    let def = set_def("mecha")?;
    (count > 0).then(|| MechaSet {
        mark_range_m: def.mark_range_m,
        cooldown_seconds: pick_f64(&def.cooldown_seconds, count),
        duration_seconds: pick_f64(&def.duration_seconds, count),
        spread_radius_m: pick_f64(&def.spread_radius_m, count),
    })
}

pub fn tek_at(count: usize, duration_mult: f64, collateral_crit_damage: f64) -> Option<TekSet> {
    let def = set_def("tek")?;
    (count > 0).then(|| TekSet {
        cooldown_seconds: pick_f64(&def.cooldown_seconds, count),
        duration_seconds: pick_f64(&def.duration_seconds, count) * duration_mult.max(0.0),
        radius_m: pick_f64(&def.radius_m, count),
        dps: pick_f64(&def.dps, count),
        collateral_crit_damage,
    })
}

pub fn strain_at(
    count: usize,
    fever_per_cyst: f64,
    eruption: Option<(f64, f64)>,
) -> Option<StrainSet> {
    let def = set_def("strain")?;
    (count > 0).then(|| {
        let (eruption_radius_m, eruption_health_ratio) = eruption.unwrap_or((0.0, 0.0));
        StrainSet {
            max_cysts: pick_u32(&def.max_cysts, count),
            cyst_interval_seconds: def.cyst_interval_seconds,
            pop_cycle_seconds: def.pop_cycle_seconds,
            maggot_duration_seconds: pick_f64(&def.maggot_duration_seconds, count),
            fever_per_cyst,
            eruption_radius_m,
            eruption_health_ratio,
        }
    })
}

pub fn aero_at(count: usize) -> Option<AeroSet> {
    let def = set_def("aero")?;
    (count > 0).then(|| AeroSet {
        sleep_duration_seconds: pick_f64(&def.duration_seconds, count),
        max_marked: def.max_marked,
        wake_damage_threshold: def.wake_damage_threshold,
    })
}

pub fn carnis_at(count: usize) -> Option<CarnisSet> {
    let def = set_def("carnis")?;
    (count > 0).then(|| CarnisSet {
        duration_seconds: pick_f64(&def.duration_seconds, count),
        evasion: pick_f64(&def.evasion, count),
    })
}

/// Proton wall-latch damage multiplier (`0.833 / 0.666 / 0.499`), `1.0` at 0 pieces.
pub fn proton_damage_multiplier(count: usize) -> f64 {
    let Some(def) = set_def("proton") else { return 1.0 };
    if count == 0 {
        1.0
    } else {
        pick_f64(&def.multiply_factor, count)
    }
}

/// Boreal passive airborne damage reduction (`0.2 / 0.4 / 0.6`), `0.0` at 0 pieces.
pub fn boreal_airborne_dr(count: usize) -> f64 {
    let Some(def) = set_def("boreal") else { return 0.0 };
    (def.per_mod * count.min(def.members as usize) as f64).min(1.0)
}

/// Motus airborne injury block chance (`0.334 / 0.668 / 1.002` for one posture,
/// doubled when both `PM_IN_AIR` and `PM_AIRBORNE` are active).
pub fn motus_airborne_block(count: usize, both_postures: bool) -> f64 {
    let Some(def) = set_def("motus") else { return 0.0 };
    let base = def.per_mod * count.min(def.members as usize) as f64;
    if both_postures { base * 2.0 } else { base }
}

/// Combined incoming-damage multiplier for airborne `Boreal` + `Aviator`/`Aerodynamic`
/// (`STACKING_MULTIPLY`) and wall-latch `Proton` (`MULTIPLY` independent stage).
pub fn airborne_wall_latch_damage_taken(
    boreal_count: usize,
    other_airborne_dr: f64,
    airborne: bool,
    proton_count: usize,
    wall_latching: bool,
) -> f64 {
    let stacking = if airborne {
        (1.0 - (boreal_airborne_dr(boreal_count) + other_airborne_dr)).max(0.0)
    } else {
        1.0
    };
    let mult = if wall_latching {
        proton_damage_multiplier(proton_count)
    } else {
        1.0
    };
    stacking * mult
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_set_member_names_its_set_and_every_named_set_exists() {
        let mut members = 0;
        for (path, text) in crate::data::files_under("mods/") {
            let field = |k: &str| {
                text.lines()
                    .find_map(|l| l.strip_prefix(k))
                    .map(|v| v.split('#').next().unwrap_or("").trim().to_string())
            };
            let Some(internal) = field("internal_name:") else { continue };
            if !internal.contains("/Sets/") {
                continue;
            }
            members += 1;
            let set = field("set:").unwrap_or_else(|| {
                panic!("{path} is a set member ({internal}) and declares no `set:`")
            });
            assert!(
                set_def(&set).is_some(),
                "{path} names the set `{set}`, and data/mod_sets/{set}.yaml does not exist"
            );
        }
        assert!(members >= 15, "only {members} set members found — data empty?");
    }

    #[test]
    fn the_vigilante_set_loads_its_bonus() {
        let v = set_def("vigilante").expect("data/mod_sets/vigilante.yaml");
        assert_eq!(v.kind, SetBonusKind::CritTierUpgrade);
        assert!((v.per_mod - 0.05).abs() < 1e-12);
        assert_eq!(v.members, 6);
        assert!((v.per_mod * 4.0 - 0.20).abs() < 1e-12);
    }

    #[test]
    fn every_mod_set_named_by_a_mod_is_defined() {
        for class in crate::data::mods::classes() {
            for m in crate::data::mods::class_pool(class) {
                if let Some(s) = m.set {
                    assert!(set_def(s).is_some(), "{} names undefined set {s}", m.id);
                }
            }
        }
    }

    #[test]
    fn all_nineteen_data_mod_sets_load_with_typed_kinds() {
        for id in [
            "aero", "amar", "augur", "boreal", "carnis", "gladiator", "hunter",
            "jugulus", "kinbound", "mecha", "motus", "nira", "proton",
            "sacrifice", "saxum", "strain", "synth", "tek", "vigilante",
        ] {
            let def = set_def(id).unwrap_or_else(|| panic!("missing mod set {id}"));
            assert_ne!(def.kind, SetBonusKind::Unmodeled, "set {id} should be modeled");
        }
    }
}
