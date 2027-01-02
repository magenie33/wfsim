// SPDX-License-Identifier: AGPL-3.0-or-later
//! The player who holds the weapon: the wielder a build links, and the Tenno a
//! fight adds to it.

use serde_json::{json, Value};
use crate::registry::WeaponInfo;
use crate::request::{get_bool, get_f64};

/// THE WIELDER, before anything the fight adds: the Warframe build the weapon's
/// build links (`wielder`), the first frame a weapon is locked to when that link
/// names no frame it allows (`WeaponSpec::wielders`), or the Prototype. Its stats
/// are the Warframe module's resolve of that build, and its archon shards and
/// own aura come with it.
///
/// THE WARFRAME A REQUEST NAMES, as the board's door wants it: the build
/// itself, not the Tenno it resolves to.
///
/// ONE READING OF ONE FIELD. `wielder_from` resolves this into stats for the
/// fight and the door records it as part of the build, and the two must be
/// looking at the same object — a door that read a different `wielder` than
/// the scorer would admit one build and measure another.
pub(crate) fn wielder_build_of(v: &Value) -> Option<wfsim_engine::data::warframes::Build> {
    v.get("wielder").and_then(|x| serde_json::from_value(x.clone()).ok())
}

/// Active emissive-element option on the request's wielder that applies to this weapon.
pub(crate) fn weapon_emissive_option(
    v: &Value,
    info: &WeaponInfo,
) -> Option<wfsim_engine::data::warframes::ActiveOption> {
    use wfsim_engine::data::warframes as wf;
    if info.sentinel || !crate::registry::wspec(&info.id).wielder_modelled {
        return None;
    }
    let spec = wfsim_engine::data::weapons::spec(&info.id)?;
    let allowed: &[String] = spec.wielders.as_slice();
    let asked = wielder_build_of(v);
    let build = match asked {
        Some(b) if allowed.is_empty() || allowed.contains(&b.frame) => b,
        _ => return None,
    };
    let resolved = wf::resolve(&build).ok()?;
    let group_id = spec.transform_group.as_deref().unwrap_or(&spec.id);
    resolved.weapon_emissive_option(group_id).cloned()
}

/// Set `wielder.options.emissive_element` on a request object in place.
pub(crate) fn with_wielder_emissive(req: &mut Value, element: &str) {
    let Some(wielder) = req.get_mut("wielder").and_then(Value::as_object_mut) else { return };
    let opts = wielder
        .entry("options")
        .or_insert_with(|| json!({}));
    if let Some(map) = opts.as_object_mut() {
        map.insert(wfsim_engine::data::warframes::EMISSIVE_ELEMENT_OPTION.into(), json!(element));
    }
}

/// Borrow `tenno` unchanged unless a variant specifies a different emissive element.
pub(crate) fn tenno_with_emissive<'a>(
    tenno: &'a wfsim_engine::data::tenno::Tenno,
    emissive: Option<&str>,
) -> std::borrow::Cow<'a, wfsim_engine::data::tenno::Tenno> {
    let Some(el) = emissive.filter(|s| !s.is_empty()).and_then(wfsim_engine::data::warframes::emissive_damage_type) else {
        return std::borrow::Cow::Borrowed(tenno);
    };
    if tenno.emissive_element == Some(el) {
        return std::borrow::Cow::Borrowed(tenno);
    }
    let mut t = tenno.clone();
    t.emissive_element = Some(el);
    std::borrow::Cow::Owned(t)
}

pub(crate) fn wielder_from(v: &Value, info: &WeaponInfo) -> wfsim_engine::data::tenno::Tenno {
    use wfsim_engine::data::warframes as wf;
    use wfsim_engine::data::companions as comp;
    if let Some(build) = comp::weapon_build(&info.id, v.get("wielder")
        .and_then(|x| serde_json::from_value(x.clone()).ok())) {
        let resolved = comp::resolve(&build).or_else(|_| {
            comp::resolve(&comp::weapon_build(&info.id, None).expect("companion weapon"))
        }).expect("valid default companion");
        let mut t = wfsim_engine::data::tenno::default_tenno().clone();
        t.id = resolved.companion;
        t.name = resolved.name;
        t.health = resolved.stats.health;
        t.shield = resolved.stats.shield;
        t.armor = resolved.stats.armor;
        t.energy = 0.0;
        t.sprint = 0.0;
        t.element_per_hit = resolved.element_per_hit;
        t.contagious_bond = resolved.contagious_bond;
        t.mod_sets = resolved.mod_sets;
        t.mod_set_members = resolved.mod_set_members;
        t.companion_ability_duration = resolved.ability_duration_multiplier;
        t.strain_fever_per_cyst = resolved.strain_fever_per_cyst;
        t.strain_eruption = resolved.strain_eruption;
        t.companion_kind = Some(resolved.kind);
        return t;
    }
    let mut t = if info.sentinel {
        wfsim_engine::data::companions::sentinel_wielder().clone()
    } else {
        wfsim_engine::data::tenno::default_tenno().clone()
    };
    // Companion carrier scopes resolve before the Warframe path.
    if !crate::registry::wspec(&info.id).wielder_modelled {
        return t;
    }
    if info.sentinel {
        if let Some(cb) = v
            .get("wielder")
            .and_then(|x| serde_json::from_value::<wfsim_engine::data::companions::CompanionBuild>(x.clone()).ok())
        {
            t.element_per_hit = cb.element_per_hit();
            t.contagious_bond = cb.contagious_bond();
            if let Ok(rc) = comp::resolve(&cb) {
                t.mod_sets = rc.mod_sets;
                t.mod_set_members = rc.mod_set_members;
                t.companion_ability_duration = rc.ability_duration_multiplier;
                t.strain_fever_per_cyst = rc.strain_fever_per_cyst;
                t.strain_eruption = rc.strain_eruption;
                t.companion_kind = Some(rc.kind);
            }
        }
    }
    let allowed: &[String] = wfsim_engine::data::weapons::spec(&info.id).map_or(&[], |s| s.wielders.as_slice());
    let asked: Option<wf::Build> = v.get("wielder").and_then(|x| serde_json::from_value(x.clone()).ok());
    let build = match asked {
        Some(b) if allowed.is_empty() || allowed.contains(&b.frame) => Some(b),
        _ => allowed.first().map(|f| wf::Build { frame: f.clone(), ..Default::default() }),
    };
    let Some(build) = build else { return t };
    let school = build.operator.as_ref().map_or(wf::FLOOR_SCHOOL, |o| o.school.as_str()).to_string();
    t.operator_school = school;
    t.operator_artifact_arcane = build.operator.as_ref().and_then(|o| o.artifact.arcane.clone());
    let Ok(r) = wf::resolve(&build) else { return t };
    // THE WIELDER'S ABILITY STRENGTH COMES WITH THE BUILD, whatever is holding
    // the gun: an EXALTED weapon is summoned by the Warframe behind the
    // companion too, and its damage is that ability's.
    t.ability_strength = r.stat(wf::FrameStat::AbilityStrength).value;
    t.ability_slot_strength_bonus = r.ability_slot_strength_bonus;
    t.ability_slots = r.abilities.iter().map(|a| (a.ability.id.clone(), a.slot)).collect();
    t.ability_duration = r.stat(wf::FrameStat::AbilityDuration).value;
    t.ability_range = r.stat(wf::FrameStat::AbilityRange).value;
    t.augments = r.augments.iter().map(|a| (*a).to_string()).collect();
    t.cast_arcanes = r.cast_arcanes.clone();
    t.weapon_buffs = r.weapon_buffs.clone();
    t.mod_sets = r.mod_sets.clone();
    t.mod_set_members = r.mod_set_members.clone();
    t.tek_collateral = r.tek_collateral;
    t.knockdown_resistance = r.knockdown_resistance;
    t.knockdown_recovery_bonus = r.knockdown_recovery_bonus;
    t.stagger_recovery_bonus = r.stagger_recovery_bonus;
    t.biting_frost = r.biting_frost;
    t.emissive_element = r.emissive_element();
    t.chromatic_blade_status = r.chromatic_blade_status;
    t.ability_efficiency = r.stat(wf::FrameStat::AbilityEfficiency).value;
    t.casting_speed_bonus = r.stat(wf::FrameStat::CastingSpeed).value - 1.0;
    if !info.sentinel {
        t.hit_arcanes = r.hit_arcanes;
        let stat = |s: wf::FrameStat| r.stat(s).value;
        t.id = r.frame.id.clone();
        t.name = r.frame.name.clone();
        t.health = stat(wf::FrameStat::Health);
        t.shield = stat(wf::FrameStat::Shield);
        t.armor = stat(wf::FrameStat::Armor);
        t.energy = stat(wf::FrameStat::Energy);
        t.sprint = stat(wf::FrameStat::SprintSpeed);
    }
    // FIVE SOCKETS, and a sixth is a typo rather than a build.
    t.shards = build.shards.iter().take(5).cloned().collect();
    if let Some(a) = build.aura.as_ref().filter(|a| wfsim_engine::data::auras::by_id(&a.id).is_some_and(|d| !d.exilus)) {
        t.auras.push(wfsim_engine::data::auras::AuraPick {
            id: a.id.clone(),
            count: 1,
            rank: a.rank,
            self_equipped: true,
        });
    }
    if let Some(ex) = build.exilus.as_ref().filter(|ex| wfsim_engine::data::auras::by_id(&ex.id).is_some_and(|d| d.exilus)) {
        if !t.auras.iter().any(|w| w.id == ex.id) {
            t.auras.push(wfsim_engine::data::auras::AuraPick {
                id: ex.id.clone(),
                count: 1,
                rank: ex.rank,
                self_equipped: true,
            });
        }
    }
    t
}

/// Both panel and fight reject invalid companion parts or cards before deriving stats.
pub(crate) fn validate_companion_wielder(v: &Value, info: &WeaponInfo) -> Result<(), Value> {
    use wfsim_engine::data::companions as comp;
    let Some(scope) = comp::weapon_scope(&info.id) else { return Ok(()) };
    let Some(asked) = v.get("wielder").filter(|x| !x.is_null()) else { return Ok(()) };
    let build: comp::CompanionBuild = serde_json::from_value(asked.clone())
        .map_err(|e| crate::request::err_json(format!("bad companion wielder: {e}")))?;
    if !comp::companion(&build.companion).is_some_and(|h| comp::can_carry(scope, h)) {
        return Err(crate::request::err_json("this companion cannot carry the weapon"));
    }
    let resolved = comp::resolve(&build).map_err(crate::request::err_json)?;
    if !resolved.refused.is_empty() { return Err(crate::request::err_json(resolved.refused.join("; "))); }
    Ok(())
}

/// The fight's TENNO — the wielder ([`wielder_from`]), then what the fight adds:
/// the state, its own stat bonuses, the squad's auras, and last the ticked
/// overrides, which win over every one of them.
///
/// ONE builder for both the simulator and the optimizer, on purpose: the
/// optimizer must score builds under the player the sim will replay them with,
/// and two readers of the same JSON is how that drifts a field at a time.
///
/// A SENTINEL WEAPON IS ALWAYS AIMING. What it cannot do is trigger the
/// on-HEADSHOT half of an aiming mod: `default_headshot_pct` is 0 for a
/// sentinel, so no headshot lands and no on-headshot buff fires. So the state is
/// on, the triggers stay dead, and the request cannot say otherwise.
pub(crate) fn tenno_from(v: &Value, info: &WeaponInfo) -> wfsim_engine::data::tenno::Tenno {
    let mut t = wielder_from(v, info);
    t.state.aiming = info.sentinel || get_bool(v, "aiming", true);
    // Zoom magnification comes from the chosen play mode on multi-zoom snipers;
    // a legacy `scope_zoom` on the request stays respected when no explicit
    // zoom mode id is named, and `resolve` ignores scope while hip-firing.
    let legacy_zoom = get_f64(v, "scope_zoom", 0.0).clamp(0.0, 20.0);
    let modes = wfsim_engine::data::weapons::play_modes(&info.id);
    let exact_zoom = v.get("mode").and_then(Value::as_str).and_then(|want| {
        modes.iter().find(|m| m.id == want).and_then(|m| m.scope_zoom)
    });
    t.state.scope_zoom = match exact_zoom {
        Some(z) => z,
        None if legacy_zoom > 0.0 => legacy_zoom,
        None => modes.first().and_then(|m| m.scope_zoom).unwrap_or(0.0),
    };
    t.state.invisible = get_bool(v, "invisible", t.state.invisible);
    t.state.airborne = get_bool(v, "airborne", t.state.airborne);
    t.state.airborne_detonation_seconds = get_f64(v, "airborne_detonation_seconds", 0.0).clamp(0.0, 10.0);
    t.state.charge_release_ratio = v.get("charge_release_pct").and_then(Value::as_f64).filter(|p| *p >= 0.0).map(|p| p.min(100.0) / 100.0);
    t.state.trigger_release_seconds = get_f64(v, "trigger_release_seconds", 0.0).clamp(0.0, 10.0);
    t.state.holster_to_refill = get_bool(v, "holster_to_refill", false);
    t.state.sprint_on_reload = get_bool(v, "sprint_on_reload", false);
    t.state.sliding = get_bool(v, "sliding", t.state.sliding);
    t.state.aim_gliding = get_bool(v, "aim_gliding", t.state.aim_gliding);
    // Haven Foray / Guardian's Might: "With Overshields". Nothing here takes
    // them away, so it is a declaration and not something the fight tracks.
    t.state.ground_finishers = get_bool(v, "ground_finishers", false);
    t.state.overshield_points = get_f64(v, "overshield_points", 0.0).clamp(0.0, 100_000.0);
    t.state.overshields = t.state.overshield_points > 0.0 || get_bool(v, "overshields", t.state.overshields);
    // Daring Reverie, Hunter's Mantra: "With Channeled Ability active". The
    // card's note defines it — the ability must be DRAINING ENERGY over time.
    t.state.channeling = get_bool(v, "channeling", t.state.channeling);
    // DRAWN unless the scenario says otherwise: *"With Melee Weapon Equipped"*
    // is not satisfied by a quick-melee swing, and every ruler runs it drawn.
    t.state.melee_equipped = get_bool(v, "melee_equipped", t.state.melee_equipped);
    // THE LOADOUT — the Vasto's Lone Gun, "With No Primary Equipped". FALSE by
    // default, which is the fight every stored scenario and every board row was
    // measured under: the Tenno walks in carrying everything. A SENTINEL weapon
    // is not the Tenno's loadout at all, and nothing in the roster asks a
    // companion about its other slots, so it takes the same field.
    t.state.solo_weapon = get_bool(v, "solo_weapon", t.state.solo_weapon);
    // THE FIGHT'S OWN STAT BONUSES — "the effect equals stuffing in another
    // mod". One flat object, every key a bucket the mods
    // already feed, and every key optional: a fight that says nothing gets the
    // neutral player's zeroes, which is what the board is scored under.
    //
    // Read HERE rather than in `parse_fight` for the reason every other player
    // field is: the panel endpoint has no Fight and needs the same answer, and
    // two readers of one JSON is how a field drifts.
    if let Some(o) = v.get("extra_stats").and_then(|x| x.as_object()) {
        let g = |k: &str| o.get(k).and_then(Value::as_f64).unwrap_or(0.0);
        t.bonuses = wfsim_engine::data::tenno::StatBonuses {
            base_damage: g("base_damage"),
            multishot: g("multishot"),
            crit_chance: g("crit_chance"),
            crit_damage: g("crit_damage"),
            status_chance: g("status_chance"),
            status_damage: g("status_damage"),
            fire_rate: g("fire_rate"),
            reload_speed: g("reload_speed"),
            magazine: g("magazine"),
            // THE BUCKET THE PANEL HAD NO BOX FOR. The engine has always had
            // the quantity — several arcanes grant it — so this is the reader
            // finally able to say it.
            ammo_efficiency: g("ammo_efficiency"),
            status_duration: g("status_duration"),
            flat_crit_chance: g("flat_crit_chance"),
            final_crit_damage: g("final_crit_damage"),
            flat_base_damage: g("flat_base_damage"),
            flat_base_damage_co: g("flat_base_damage_co"),
        };
    }
    // THE SQUAD'S AURAS, beside the wielder's own. On the fight rather than the
    // build for the reason `data/abilities/` is: two players with the same gun
    // and different squads are two fights — and it is what keeps them off the
    // BOARD. An aura the wielder already wears is not counted twice.
    if let Some(a) = v.get("auras").and_then(Value::as_array) {
        for p in a.iter().filter_map(|x| serde_json::from_value::<wfsim_engine::data::auras::AuraPick>(x.clone()).ok()) {
            if let Some(existing) = t.auras.iter_mut().find(|w| w.id == p.id) {
                existing.count = existing.count.max(p.count.clamp(1, 4));
            } else {
                t.auras.push(p);
            }
        }
    }
    // THE OVERRIDES: a ticked stat replaces the wielder's, whatever built it —
    // the one gate no frame can open ("With Energy Max Over 700") is only
    // askable by typing. The Basmu's Dreadful Killshot reads health.
    if !t.state.solo_weapon && info.slot == "melee" {
        if let Some(build) = v.get("carried_primary") {
            if let Ok(source) = crate::registry::weapon_of(build) {
                if source.slot == "primary" {
                    use wfsim_engine::model::{IndirectStat, ModEffect};
                    let ids = crate::simulate::mod_ids(build);
                    let pool = wfsim_engine::data::mods::pool_naming(&source.id, &ids);
                    for effect in ids.iter().filter_map(|id| pool.get(id)).flat_map(|card| &card.effects) {
                        match effect {
                            ModEffect::Indirect(IndirectStat::NikanaLifeSteal, value)
                                if info.mod_pools.iter().any(|p| p == "nikana") =>
                            {
                                t.carried_life_steal = t.carried_life_steal.max(*value)
                            }
                            ModEffect::Indirect(IndirectStat::DaggerArmorStrip, value)
                                if info.mod_pools.iter().any(|p| p == "dagger") =>
                            {
                                t.carried_dagger_strip = t.carried_dagger_strip.max(*value)
                            }
                            ModEffect::Indirect(IndirectStat::ShieldBlockCombo, value)
                                if info.mod_pools.iter().any(|p| p == "sword_and_shield") =>
                            {
                                t.carried_block_combo = t.carried_block_combo.max(*value)
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }
    let paired = wfsim_engine::data::weapons::spec(&info.id).and_then(|s| s.paired_melee.as_deref());
    if paired.is_some() {
        t.state.melee_equipped = true;
    }
    if !info.sentinel && info.slot != "melee" && !t.state.solo_weapon {
        if let Some(carried) = v.get("carried_melee") {
            if paired.is_none_or(|id| carried.get("weapon").and_then(Value::as_str) == Some(id)) {
                apply_carried_melee(carried, info, &mut t);
            }
        }
    }
    t.health = get_f64(v, "wf_health", t.health).clamp(0.0, 100_000.0);
    t.shield = get_f64(v, "wf_shield", t.shield).clamp(0.0, 100_000.0);
    t.armor = get_f64(v, "wf_armor", t.armor).clamp(0.0, 100_000.0);
    t.energy = get_f64(v, "wf_energy", t.energy).clamp(0.0, 100_000.0);
    t.sprint = get_f64(v, "wf_sprint", t.sprint).clamp(0.0, 10.0);
    t.state.energy_pct = get_f64(v, "wf_energy_pct", t.state.energy_pct).clamp(0.0, 1.0);
    // …AND ABILITY STRENGTH IS AN OVERRIDE LIKE THE REST: the linked build's,
    // until a fight types one. Same field the ability buffs read, because there
    // is one such number and a fight that disagreed with its own wielder about
    // it would scale Roar by one strength and the claws by another.
    if let Some(ov) = v.get("ability_strength").and_then(Value::as_f64) {
        t.ability_strength = ov.clamp(0.0, 10.0);
        t.ability_slot_strength_bonus = [0.0; 4];
    }
    t
}

/// The five numbers a wielder floor is, for `/api/meta` — and its Ability
/// Strength, which the fight reads unless one is typed over it.
pub(crate) fn floor_json(t: &wfsim_engine::data::tenno::Tenno) -> Value {
    let mut o = json!({
        "name": t.name, "health": t.health, "shield": t.shield,
        "armor": t.armor, "energy": t.energy, "sprint": t.sprint,
        "ability_strength": t.ability_strength,
    });
    if let Some(el) = t.emissive_element.and_then(wfsim_engine::data::warframes::emissive_element_id) {
        o["emissive_element"] = json!(el);
    }
    o
}

fn apply_carried_melee(build: &Value, recipient: &WeaponInfo, t: &mut wfsim_engine::data::tenno::Tenno) {
    use wfsim_engine::model::ModEffect;
    let Ok(weapon) = crate::registry::weapon_of(build) else { return };
    if weapon.slot != "melee" { return; }
    let Some(mods) = build.get("mods").and_then(Value::as_array) else { return };
    let ids: Vec<&str> = mods.iter().filter_map(Value::as_str).collect();
    let pool = wfsim_engine::data::mods::pool_naming(&weapon.id, &ids);
    let mut seen = std::collections::HashSet::new();
    for id in ids {
        let Some(card) = pool.get(id) else { continue };
        if !seen.insert(wfsim_engine::data::mods::split_rank(id).0) { continue; }
        for effect in &card.effects {
            match effect {
                ModEffect::GoreChance(value) => t.carried_gore_chance += value,
                ModEffect::EquippedSecondaryFireRate(value) if recipient.slot == "secondary" => t.bonuses.fire_rate += value,
                ModEffect::EquippedShotgunReload(value) if recipient.mod_pools.iter().any(|p| p == "shotgun") => t.bonuses.reload_speed += value,
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod wielder_tests {
    use super::*;
    use crate::panel::panel_json;
    use crate::registry::weapon;
    use crate::simulate::simulate_json;

    fn resolved(frame: &str) -> wfsim_engine::data::warframes::Resolved {
        let b = wfsim_engine::data::warframes::Build { frame: frame.into(), ..Default::default() };
        wfsim_engine::data::warframes::resolve(&b).expect("a modelled frame")
    }

    /// THE WIELDER IS THE LINKED BUILD, THE LOCKED FRAME, OR THE PROTOTYPE — and
    /// a ticked override still wins over whichever it is.
    #[test]
    fn carried_melee_grants_only_compatible_gun_bonuses_once() {
        let furax = json!({"carried_melee":{"weapon":"furax","mods":["amalgam_furax_body_count","amalgam_furax_body_count"]}});
        let ripkas = json!({"carried_melee":{"weapon":"ripkas","mods":["amalgam_ripkas_true_steel@0"]}});
        let paired = tenno_from(&ripkas, crate::registry::weapon("vinquibus"));
        assert_eq!(paired.carried_gore_chance, 0.);
        assert!(paired.state.melee_equipped);
        let pistol = crate::registry::weapon("lex");
        let shotgun = crate::registry::weapon("sobek");
        assert!((tenno_from(&furax, pistol).bonuses.fire_rate - 0.45).abs() < 1e-9);
        assert_eq!(tenno_from(&furax, shotgun).bonuses.fire_rate, 0.0);
        assert!((tenno_from(&ripkas, shotgun).bonuses.reload_speed - 0.033).abs() < 1e-9);
        assert_eq!(tenno_from(&ripkas, pistol).bonuses.reload_speed, 0.0);
    }

    #[test]
    fn the_wielder_is_the_linked_build_the_locked_frame_or_the_prototype() {
        use wfsim_engine::data::warframes::FrameStat;
        let praedos = weapon("praedos");
        let bare = tenno_from(&json!({}), praedos);
        assert_eq!((bare.name.as_str(), bare.health, bare.armor), ("Prototype", 250.0, 105.0));

        let valkyr = wielder_from(&json!({"wielder": {"frame": "valkyr"}}), praedos);
        let r = resolved("valkyr");
        assert_eq!(valkyr.name, "Valkyr");
        assert_eq!(valkyr.health, r.stat(FrameStat::Health).value);
        assert_eq!(valkyr.armor, r.stat(FrameStat::Armor).value);
        assert_eq!(valkyr.sprint, r.stat(FrameStat::SprintSpeed).value);

        // A LOCKED WEAPON: its own frame when nothing is linked, and when the link
        // names a frame that cannot hold it; the other allowed frame when asked.
        let talons = weapon("valkyr_talons");
        assert_eq!(wielder_from(&json!({}), talons).name, "Valkyr Prime");
        assert_eq!(wielder_from(&json!({"wielder": {"frame": "nobody"}}), talons).name, "Valkyr Prime");
        assert_eq!(wielder_from(&json!({"wielder": {"frame": "valkyr"}}), talons).name, "Valkyr");

        let ticked = tenno_from(&json!({"wielder": {"frame": "valkyr"}, "wf_armor": 2000.0}), praedos);
        assert_eq!(ticked.armor, 2000.0, "an override beats the wielder");
    }

    /// THE SHARDS AND THE OWN AURA COME WITH THE WIELDER, and a squad naming the
    /// same aura does not count it twice.
    #[test]
    fn a_melee_weapon_in_valkyrs_hands_builds_rage_and_it_pays() {
        let req = |extra: serde_json::Value| {
            let b = wfsim_engine::board::benchmarks::get("standard_multi_target").expect("the ruler");
            let mut m = serde_json::to_value(&b.scenario).expect("a scenario is json");
            let o = m.as_object_mut().expect("a mapping");
            o.insert("weapon".into(), json!("praedos"));
            o.insert("mods".into(), json!(["primed_pressure_point", "organ_shatter", "sovereign_outcast"]));
            o.insert("runs".into(), json!(6));
            for (k, v) in extra.as_object().expect("a mapping") {
                o.insert(k.clone(), v.clone());
            }
            m
        };
        let cards = |v: &serde_json::Value| -> Vec<String> {
            panel_json(v)["buffs"].as_array().map_or(Vec::new(), |a| {
                a.iter().filter_map(|b| b["id"].as_str().map(String::from)).collect()
            })
        };
        let valkyr = json!({"wielder": {"frame": "valkyr"}});
        assert!(cards(&req(valkyr.clone())).iter().any(|c| c == "valkyr_rage"));
        assert!(!cards(&req(json!({}))).iter().any(|c| c == "valkyr_rage"), "the Prototype has no Rage");

        let score = |v: serde_json::Value| {
            let r = simulate_json(&v);
            assert!(r.get("error").is_none(), "{r}");
            r["score"].as_f64().expect("a score")
        };
        let prototype = score(req(json!({})));
        let earned = score(req(valkyr));
        let held = score(req(json!({
            "wielder": {"frame": "valkyr"},
            "buffs": {"valkyr_rage": {"stacks": 300, "locked": true}},
        })));
        assert!(earned > prototype, "Rage bought nothing: {earned} against {prototype}");
        assert!(held > earned, "a full meter held bought nothing: {held} against {earned}");
    }

    /// A ROBOTIC WEAPON'S COMPANION BUILD REACHES THE FIGHT: a Sentinel seating
    /// Fired Up piles heat on a Verglas and the score moves; the floor host,
    /// which cannot seat the card, and no wielder at all are the floor.
    #[test]
    fn a_sentinel_seating_fired_up_reaches_a_verglas_fight() {
        let verglas = weapon("verglas");
        let link = |host: &str| json!({"wielder": {"companion": host, "mods": [{"id": "fired_up", "rank": 5}]}});
        let piled = tenno_from(&link("sentinel"), verglas).element_per_hit.expect("Fired Up");
        assert!((piled.max_bonus - 1.0).abs() < 1e-12);
        assert_eq!(tenno_from(&link("prototype_moa"), verglas).element_per_hit, None);
        assert_eq!(tenno_from(&json!({}), verglas).element_per_hit, None);
        // …ON A ROBOTIC WEAPON ONLY: a Warframe's gun is not the companion's.
        assert_eq!(tenno_from(&link("sentinel"), weapon("praedos")).element_per_hit, None);
        // THE SIMULATOR AND THE OPTIMIZER READ ONE FIGHT (`parse_fight`).
        let mut v = link("sentinel");
        v["weapon"] = json!("verglas");
        let f = crate::fight::parse_fight(&v).expect("a fight");
        assert_eq!(f.arena.tenno.element_per_hit, Some(piled));

        let score = |mut v: serde_json::Value| {
            v["weapon"] = json!("verglas");
            v["runs"] = json!(4);
            let r = simulate_json(&v);
            assert!(r.get("error").is_none(), "{r}");
            r["score"].as_f64().expect("a score")
        };
        let floor = score(json!({}));
        let mut invalid = link("prototype_moa");
        invalid["weapon"] = json!("verglas");
        assert!(simulate_json(&invalid)["error"].as_str().unwrap().contains("cannot seat fired_up"));
        let fired = score(link("sentinel"));
        assert!(fired > floor, "Fired Up bought nothing: {fired} against {floor}");
    }

    #[test]
    fn a_companion_seating_contagious_bond_reaches_both_robotic_and_beast_fights() {
        let verglas = weapon("verglas");
        let claws = weapon("adarza_claws");
        let sentinel_cb = json!({"wielder": {"companion": "sentinel", "mods": [{"id": "contagious_bond", "rank": 5}]}});
        let kavat_cb = json!({"wielder": {"companion": "adarza_kavat", "mods": [{"id": "contagious_bond", "rank": 2}]}});

        let cb5 = tenno_from(&sentinel_cb, verglas).contagious_bond.expect("Sentinel Contagious Bond");
        assert!((cb5.radius_m - 9.0).abs() < 1e-12 && cb5.max_stacks == 100);
        let cb2 = tenno_from(&kavat_cb, claws).contagious_bond.expect("Beast Contagious Bond");
        assert!((cb2.radius_m - 4.5).abs() < 1e-12);
        assert_eq!(tenno_from(&sentinel_cb, weapon("praedos")).contagious_bond, None);
    }

    #[test]
    fn the_wielder_brings_its_shards_and_its_aura_once() {
        let praedos = weapon("praedos");
        let v = json!({
            "wielder": {
                "frame": "valkyr",
                "aura": {"id": "steel_charge"},
                "shards": [{"shard": "crimson_archon_shard", "effect": "melee_critical_damage"}],
            },
            "auras": [{"id": "steel_charge"}, {"id": "rifle_amp"}],
        });
        let t = tenno_from(&v, praedos);
        assert_eq!(t.shards.len(), 1);
        assert_eq!(t.auras.iter().filter(|a| a.id == "steel_charge").count(), 1);
        assert!(t.auras.iter().any(|a| a.id == "rifle_amp"));
        // …AND THE FIGHT NO LONGER NAMES A FRAME OR SHARDS OF ITS OWN.
        let old = tenno_from(&json!({"frame": "valkyr", "shards": [{"shard": "x", "effect": "y"}]}), praedos);
        assert_eq!((old.name.as_str(), old.shards.len()), ("Prototype", 0));
    }

    /// **THE CLAWS ARE THE STRENGTH THEIR SUMMONING READ.** Sling first and
    /// Hysteria inside Sling Strength's window takes +40% for the whole fight;
    /// Hysteria first takes the frame's own, however often the sling follows.
    /// Legacy `assumed` entries on the Operator pick are ignored.
    #[test]
    fn the_claws_are_the_strength_their_summoning_read() {
        let summoned = |apl: serde_json::Value, assumed: &[&str]| {
            let v = json!({
                "weapon": "valkyr_talons",
                "wielder": {"frame": "valkyr", "operator": {"school": "madurai", "assumed": assumed}},
                "apl": apl,
            });
            let f = crate::fight::parse_fight(&v).expect("a fight");
            (f.arena.tenno.ability_strength, f.arena.tenno.summon_strength.expect("an exalted weapon"))
        };
        let sling = json!({"action": {"do": "operator", "sling": true}, "when": {"if": "buff_remains_under", "ability": "sling_strength", "seconds": 0.0}});
        let hysteria = json!({"action": {"do": "cast", "ability": "hysteria"}, "when": {"if": "always"}});
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;

        let (own, first) = summoned(json!([sling.clone(), hysteria.clone()]), &[]);
        assert!(near(own, 1.0) && near(first, 1.4), "sling, then summon: {own} {first}");
        let (_, late) = summoned(json!([hysteria.clone(), sling.clone()]), &[]);
        assert!(near(late, 1.0), "summoned before the sling: {late}");

        // Legacy `assumed` without a sling action pays nothing.
        let (legacy, out) = summoned(json!([]), &["sling_strength"]);
        assert!(near(legacy, 1.0) && near(out, 1.0), "{legacy} {out}");
        // Naming the sling in the list still earns +40% cleanly once.
        let (both, both_claws) = summoned(json!([sling, hysteria]), &["sling_strength"]);
        assert!(near(both, 1.0) && near(both_claws, 1.4), "{both} {both_claws}");
    }

    #[test]
    fn sniper_zoom_mode_sets_scope_zoom_and_respects_aiming() {
        let komorex = weapon("komorex");
        assert!((tenno_from(&json!({"mode": "zoom_2"}), komorex).state.scope_zoom - 3.5).abs() < 1e-9);
        assert!((tenno_from(&json!({"mode": "zoom_1"}), komorex).state.scope_zoom - 2.0).abs() < 1e-9);
        // Retired `base` falls back to default top zoom (3.5x) unless legacy scope_zoom overrides.
        assert!((tenno_from(&json!({"mode": "base"}), komorex).state.scope_zoom - 3.5).abs() < 1e-9);
        assert!((tenno_from(&json!({"mode": "base", "scope_zoom": 2.0}), komorex).state.scope_zoom - 2.0).abs() < 1e-9);
        assert!((tenno_from(&json!({"mode": "zoom_1", "scope_zoom": 3.5}), komorex).state.scope_zoom - 2.0).abs() < 1e-9);

        let p35 = crate::panel::panel_json(&json!({"weapon": "komorex", "mode": "zoom_2", "aiming": true, "mods": []}));
        let p20 = crate::panel::panel_json(&json!({"weapon": "komorex", "mode": "zoom_1", "aiming": true, "mods": []}));
        let phip = crate::panel::panel_json(&json!({"weapon": "komorex", "mode": "zoom_2", "aiming": false, "mods": []}));
        let fr = |p: &Value| p["forms"][0]["stats"].as_array().unwrap().iter().find(|s| s["key"] == "fire_rate").unwrap()["final"].as_str().unwrap().trim_end_matches("/s").parse::<f64>().unwrap();
        let has_radial = |p: &Value| p["forms"][0]["parts"].as_array().unwrap().iter().any(|x| x["id"] == "radial");
        assert!(fr(&p20) > fr(&p35) * 3.0, "2.0x={} vs 3.5x={}", fr(&p20), fr(&p35));
        assert!(has_radial(&p35) && !has_radial(&p20) && !has_radial(&phip));
    }

    #[test]
    fn precision_intensify_scales_slot_four_exalted_and_helminth_only() {
        let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
        // 1. Excalibur's Exalted Blade (slot 4) receives +90% on panel, summon snapshot, and sim.
        let eb_base = json!({
            "weapon": "exalted_blade",
            "wielder": {"frame": "excalibur", "mods": []},
            "mods": [],
        });
        let eb_pi = json!({
            "weapon": "exalted_blade",
            "wielder": {"frame": "excalibur", "mods": [{"id": "precision_intensify"}]},
            "mods": [],
        });
        let eb_pi_pd = json!({
            "weapon": "exalted_blade",
            "wielder": {
                "frame": "excalibur",
                "mods": [{"id": "precision_intensify"}],
                "exilus": {"id": "power_drift"},
            },
            "mods": [],
        });
        let panel_base_dmg = |req: &Value| -> f64 {
            let p = panel_json(req);
            p["forms"][0]["parts"][0]["stats"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["key"] == "base_damage")
                .unwrap()["final"]
                .as_str()
                .unwrap()
                .replace(',', "")
                .parse::<f64>()
                .unwrap()
        };
        let d_base = panel_base_dmg(&eb_base);
        let d_pi = panel_base_dmg(&eb_pi);
        let d_pi_pd = panel_base_dmg(&eb_pi_pd);
        assert!(near(d_base, 250.0), "base: {d_base}");
        assert!(near(d_pi, 475.0), "panel with Precision Intensify: {d_pi}");
        assert!((d_pi_pd - 512.5).abs() <= 0.5, "panel with Power Drift (rounded): {d_pi_pd}");
        let exact_pi_pd = wfsim_engine::build::loadout::resolve_for(
            &wfsim_engine::model::WeaponBase::from_data("exalted_blade", false, &[]),
            &[],
            wfsim_engine::model::StackPolicy::AssumedMax,
            &tenno_from(&eb_pi_pd, weapon("exalted_blade")),
        );
        assert!(near(exact_pi_pd.modified_base, 250.0 * 2.05));

        let f_pi = crate::fight::parse_fight(&eb_pi).expect("fight");
        assert!(near(f_pi.arena.tenno.ability_strength, 1.0));
        assert!(near(f_pi.arena.tenno.summon_strength.unwrap(), 1.9));

        let mut sim_base = eb_base.clone();
        sim_base["runs"] = json!(4);
        let mut sim_pi = eb_pi.clone();
        sim_pi["runs"] = json!(4);
        let r_base = simulate_json(&sim_base);
        let r_pi = simulate_json(&sim_pi);
        assert!(near(r_pi["frame"]["ability_strength"].as_f64().unwrap(), 1.0));
        assert!(near(r_pi["frame"]["summon_strength"].as_f64().unwrap(), 1.9));
        assert!(r_pi["score"].as_f64().unwrap() > r_base["score"].as_f64().unwrap() * 1.5);

        // 2. Explicit typed ability_strength override replaces slot-4 strength cleanly.
        let mut eb_override = eb_pi.clone();
        eb_override["ability_strength"] = json!(2.5);
        let f_ov = crate::fight::parse_fight(&eb_override).expect("override fight");
        assert!(near(f_ov.arena.tenno.ability_strength, 2.5));
        assert!(near(f_ov.arena.tenno.summon_strength.unwrap(), 2.5));

        // 3. Hildryn's Balefire Charger (slot 1) receives +0% from Precision Intensify.
        let bf_base = json!({
            "weapon": "balefire_charger",
            "wielder": {"frame": "hildryn", "mods": []},
            "mods": [],
        });
        let bf_pi = json!({
            "weapon": "balefire_charger",
            "wielder": {"frame": "hildryn", "mods": [{"id": "precision_intensify"}]},
            "mods": [],
        });
        assert!(near(panel_base_dmg(&bf_pi), panel_base_dmg(&bf_base)));
        let f_bf = crate::fight::parse_fight(&bf_pi).expect("balefire fight");
        assert!(near(f_bf.arena.tenno.summon_strength.unwrap(), 1.0));

        // 4. Helminth Roar in slot 4 scales with 190% in weapon fights; slot 1 stays 100%.
        let roar_val = |slot: u8| -> f64 {
            let req = json!({
                "weapon": "braton_prime",
                "wielder": {
                    "frame": "valkyr",
                    "mods": [{"id": "precision_intensify"}],
                    "helminth": {"slot": slot, "ability": "roar"},
                },
                "abilities": [{"id": "roar_helminth", "secs": null}],
            });
            let f = crate::fight::parse_fight(&req).expect("roar fight");
            f.arena.abilities.iter().find(|a| a.id == "roar_helminth").unwrap().snapshot_strength
        };
        assert!(near(roar_val(4), 1.9));
        assert!(near(roar_val(1), 1.0));

        // 5. Warframe panel exposes global 1.0 and slot-4 1.9.
        let wf = crate::warframe::warframe_panel_json(&json!({
            "frame": "excalibur",
            "mods": [{"id": "precision_intensify"}],
        }));
        let global = wf["stats"].as_array().unwrap().iter().find(|s| s["id"] == "ability_strength").unwrap()["value"].as_f64().unwrap();
        assert!(near(global, 1.0));
        let abs = wf["abilities"].as_array().unwrap();
        assert!(near(abs[0]["ability_strength"].as_f64().unwrap(), 1.0));
        assert!(near(abs[3]["ability_strength"].as_f64().unwrap(), 1.9));
    }

    #[test]
    fn steel_charge_stacks_additively_with_pressure_point_and_appears_in_meta() {
        let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
        let meta = crate::meta::meta_json();
        let aura_ids: Vec<&str> = meta["auras"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|a| a["id"].as_str())
            .collect();
        for id in ["steel_charge", "ready_steel", "swift_momentum"] {
            assert!(aura_ids.contains(&id), "{id} missing from /api/meta auras");
        }

        // Steel Charge (+60%) stacks additively with Primed Pressure Point (+165%):
        // 1 + 1.65 + 0.60 = 3.25 vs 1 + 1.65 = 2.65.
        let praedos = wfsim_engine::model::WeaponBase::from_data("praedos", false, &[]);
        let pool = wfsim_engine::data::mods::pool_for_weapon("praedos");
        let ppp = pool.iter().find(|m| m.id == "primed_pressure_point").unwrap();
        let t_none = tenno_from(&json!({}), weapon("praedos"));
        let t_sc = tenno_from(&json!({"wielder": {"frame": "excalibur", "aura": {"id": "steel_charge"}}}), weapon("praedos"));
        let t_sc4 = tenno_from(&json!({"auras": [{"id": "steel_charge", "count": 4}]}), weapon("praedos"));

        let p_none = wfsim_engine::build::loadout::resolve_for(&praedos, &[ppp], wfsim_engine::model::StackPolicy::AssumedMax, &t_none);
        let p_sc = wfsim_engine::build::loadout::resolve_for(&praedos, &[ppp], wfsim_engine::model::StackPolicy::AssumedMax, &t_sc);
        let p_sc4 = wfsim_engine::build::loadout::resolve_for(&praedos, &[ppp], wfsim_engine::model::StackPolicy::AssumedMax, &t_sc4);
        assert!(near(p_sc.modified_base / p_none.modified_base, 3.25 / 2.65));
        assert!(near(p_sc4.modified_base / p_none.modified_base, 5.05 / 2.65));

        // Does not affect firearms.
        let braton = wfsim_engine::model::WeaponBase::from_data("braton_prime", false, &[]);
        let tb_none = tenno_from(&json!({}), weapon("braton_prime"));
        let tb_sc = tenno_from(&json!({"auras": [{"id": "steel_charge", "count": 4}]}), weapon("braton_prime"));
        let pb_none = wfsim_engine::build::loadout::resolve_for(&braton, &[], wfsim_engine::model::StackPolicy::AssumedMax, &tb_none);
        let pb_sc = wfsim_engine::build::loadout::resolve_for(&braton, &[], wfsim_engine::model::StackPolicy::AssumedMax, &tb_sc);
        assert!(near(pb_sc.modified_base, pb_none.modified_base));
    }

    #[test]
    fn coaction_drift_exilus_wires_dedups_scales_rank_and_splits_effectiveness() {
        let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
        let praedos = weapon("praedos");
        let base = wfsim_engine::model::WeaponBase::from_data("praedos", false, &[]);

        // 1. Wielder Exilus Coaction Drift wires into Tenno and boosts Steel Charge by 1.15^2 = 79.35%.
        let t_ex = tenno_from(
            &json!({
                "wielder": {
                    "frame": "excalibur",
                    "aura": {"id": "steel_charge"},
                    "exilus": {"id": "coaction_drift"},
                },
            }),
            praedos,
        );
        assert!(near(t_ex.aura_damage_bonus(base.class, base.mod_pools), 0.60 * 1.15 * 1.15));

        // 2. Non-max rank Exilus Coaction Drift (rank 2 -> +7.5% strength & effectiveness).
        let t_r2 = tenno_from(
            &json!({
                "wielder": {
                    "frame": "excalibur",
                    "aura": {"id": "steel_charge"},
                    "exilus": {"id": "coaction_drift", "rank": 2},
                },
            }),
            praedos,
        );
        assert!(near(t_r2.aura_damage_bonus(base.class, base.mod_pools), 0.60 * 1.075 * 1.075));

        // 3. Dedup with squad auras: count 1 does not double-count; count 4 upgrades count to 4 once.
        let t_dedup1 = tenno_from(
            &json!({
                "wielder": {
                    "frame": "excalibur",
                    "aura": {"id": "steel_charge"},
                    "exilus": {"id": "coaction_drift"},
                },
                "auras": [
                    {"id": "steel_charge", "count": 1},
                    {"id": "coaction_drift", "count": 1},
                ],
            }),
            praedos,
        );
        assert_eq!(t_dedup1.auras.iter().filter(|a| a.id == "coaction_drift").count(), 1);
        assert_eq!(t_dedup1.auras.iter().filter(|a| a.id == "steel_charge").count(), 1);
        assert!(near(t_dedup1.aura_damage_bonus(base.class, base.mod_pools), 0.7935));

        let t_dedup4 = tenno_from(
            &json!({
                "wielder": {
                    "frame": "excalibur",
                    "aura": {"id": "steel_charge"},
                    "exilus": {"id": "coaction_drift"},
                },
                "auras": [
                    {"id": "steel_charge", "count": 4},
                    {"id": "coaction_drift", "count": 4},
                ],
            }),
            praedos,
        );
        assert_eq!(t_dedup4.auras.iter().filter(|a| a.id == "coaction_drift").count(), 1);
        assert_eq!(t_dedup4.auras.iter().filter(|a| a.id == "steel_charge").count(), 1);
        assert!(near(t_dedup4.aura_damage_bonus(base.class, base.mod_pools), 3.174));

        // 4. Enemy-only Corrosive Projection with Exilus Coaction Drift: -20.7% (Aura Strength only).
        let t_cp = tenno_from(
            &json!({
                "wielder": {
                    "frame": "excalibur",
                    "aura": {"id": "corrosive_projection"},
                    "exilus": {"id": "coaction_drift"},
                },
            }),
            weapon("braton_prime"),
        );
        assert!(near(t_cp.squad("rifle").enemy_armor_multiplier, -0.207));

        // 5. Exalted weapon reads Coaction Drift from wielder.exilus on /api/panel and parse_fight.
        let eb_req = json!({
            "weapon": "exalted_blade",
            "wielder": {
                "frame": "excalibur",
                "aura": {"id": "steel_charge"},
                "exilus": {"id": "coaction_drift"},
            },
            "mods": [],
        });
        let eb_base = wfsim_engine::model::WeaponBase::from_data("exalted_blade", false, &[]);
        let eb_tenno = tenno_from(&eb_req, weapon("exalted_blade"));
        let eb_panel = wfsim_engine::build::loadout::resolve_for(
            &eb_base,
            &[],
            wfsim_engine::model::StackPolicy::AssumedMax,
            &eb_tenno,
        );
        assert!(near(eb_panel.modified_base, 250.0 * (1.0 + 0.7935)));

        // 6. Warframe panel seats Coaction Drift in Exilus cleanly with zero refusals and unchanged frame stats.
        let wf_bare = crate::warframe::warframe_panel_json(&json!({"frame": "excalibur"}));
        let wf_cd = crate::warframe::warframe_panel_json(&json!({
            "frame": "excalibur",
            "exilus": {"id": "coaction_drift"},
        }));
        assert!(wf_cd["refused"].as_array().unwrap().is_empty());
        assert_eq!(wf_cd["stats"], wf_bare["stats"]);
    }
}
