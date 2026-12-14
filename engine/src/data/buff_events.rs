// SPDX-License-Identifier: AGPL-3.0-or-later
//! WHICH TRIGGER A FIGHT SWITCHES OFF. The subject is `docs/BUFFS.md`
//! §"…AND A FIGHT CAN SWITCH OFF A TRIGGER" — the events still happen and
//! still score, the buff does not.
//!
//! THE VOCABULARY IS THE DATA'S OWN. A buff already declares what fires it, so
//! a switch per trigger needs no classification and cannot conflate two things
//! the data tells apart — a weak-point KILL is not a kill, and the coarse
//! vocabulary this replaced collapsed exactly those.

pub use crate::model::BuffLifetime;

/// EVERY TRIGGER, IN THE ORDER THE PAGE DRAWS THEM, with the group each sits
/// under. The order is the wire's and the panel's, so it lives in one place.
///
/// A GROUP IS PRESENTATION AND THE SWITCHES ARE THE TRUTH: a ruler says `kill`,
/// or names `headshot_kill` on its own, and the group header is a way to tick
/// several at once rather than a value anything stores.
pub const ALL: &[(&str, &str)] = &[
    ("kill", "kill"),
    ("headshot_kill", "kill"),
    ("melee_kill", "kill"),
    ("airborne_kill", "kill"),
    ("cold_kill", "kill"),
    ("hit", "hit"),
    ("crit", "hit"),
    ("final_neutral_hit", "hit"),
    ("plain_hit", "hit"),
    ("headshot", "hit"),
    ("weakpoint_hit", "hit"),
    ("consecutive_headshot", "hit"),
    ("punch_through", "hit"),
    ("pierce_three_targets", "hit"),
    ("reel_target", "hit"),
    ("five_head_pellets", "hit"),
    ("status_applied", "status"),
    ("hit_enemy_with_status", "status"),
    ("puncture_status", "status"),
    ("heat_status", "status"),
    ("electricity_status", "status"),
    ("toxin_status", "status"),
    ("cold_status", "status"),
    ("equip", "equip"),
    ("reload_complete", "reload"),
    ("reload_from_empty", "reload"),
    ("firing", "firing"),
    ("full_burst", "firing"),
];

/// The buffs whose trigger is baked into their IDENTITY: a named field on
/// `FightParams`, or a card id `data::evolutions::stacking_card_id` derives FROM
/// a trigger the card itself does not carry.
///
/// CONDITION OVERLOAD IS NOT HERE, because its id is not one mechanic: it is
/// unconditional on a melee mod and earned on a KILL on a Galvanized one, so a
/// single hand-written answer is wrong for one of them whichever it names.
/// `StackSpec::earned_on` carries what that mod declared, and the page reads
/// the same field.
///
/// `Some(None)` is a buff nothing can deny — permanent stacks, no in-sim
/// trigger. `None` is an id this table has never heard of, which is a failing
/// test (`every_buff_card_says_what_triggers_it`) and never a silent pass.
pub fn of_builtin(id: &str) -> Option<Option<&'static str>> {
    Some(Some(match id {
        // Dual Toxocyst's passive: 3 s off a weak-point hit.
        "frenzy" => "headshot",
        // An evolution's CO-shaped multishot counts the statuses ON THE TARGET.
        "on_status_multishot" => "hit_enemy_with_status",
        "on_kill_multishot" | "on_kill_cd" | "on_kill_damage" | "on_kill_punch_through" | "on_kill_fire_rate"
        | "on_kill_ammo_efficiency" | "tendrils" | "critical_mutation"
        | "kill_streak" | "kill_streak_summon" => "kill",
        "on_headshot_kill_cc" => "headshot_kill",
        "heavy_status_duration" => "melee_kill",
        // An Eximus weak point is a weak point.
        "on_headshot_cc" | "on_eximus_weakpoint_bd" | "on_headshot_fire_rate"
        | "on_headshot_damage" | "on_headshot_reload_speed" | "on_burst_headshot_damage"
        | "on_headshot_accuracy" | "on_headshot_recoil" | "on_headshot_ammo_efficiency"
        | "on_headshot_infinite_ammo"
        // Leaded Gas, whose one window carries an element and a status bonus.
        | "on_weakpoint_element" => "headshot",
        "evo_headshot_streak" | "on_weakpoint_streak_damage"
        | "on_weakpoint_streak_headshot_damage" => "consecutive_headshot",
        // A landing hit, whatever it lands on: the shot combo counter,
        // Hata-Satya's pile, Secondary Enervate's.
        "sniper_combo" | "crit_per_hit" | "arcane:secondary_enervate" | "on_hit_damage"
        | "on_hit_accuracy" | "on_hit_recoil" => "hit",
        // Valkyr's Rage: melee hits and kills.
        "valkyr_rage" => "hit",
        "on_plain_hit_damage" => "plain_hit",
        "on_crit_status_damage" => "crit",
        "on_pierce_three_ammo_efficiency" => "pierce_three_targets",
        "on_punch_through_crit_chance" | "on_punch_through_fire_rate"
        | "on_punch_through_damage" => "punch_through",
        "on_reload_fr" | "on_reload_bd" | "on_reload_damage" | "on_reload_fire_rate"
        | "per_shell_fire_rate" => "reload_complete",
        "evo_reload_damage" | "on_empty_reload_damage"
        | "on_empty_reload_crit_damage" => "reload_from_empty",
        "on_firing_fire_rate" | "on_firing_damage" | "on_firing_multishot" => "firing",
        "full_burst_damage" => "full_burst",
        "on_puncture_status_chance" => "puncture_status",
        "on_equip_fire_rate" => "equip",
        "on_final_neutral_hit_fire_rate" => "final_neutral_hit",
        "on_airborne_kill_damage" => "airborne_kill",
        "on_cold_kill_initial_combo" => "cold_kill",
        "on_status_range" | "on_status_fire_rate" | "on_status_damage" => "status_applied",
        // MELEE INFLUENCE OPENS ON AN ELECTRICITY STATUS, and it is the
        // narrowest trigger on this list: the roll is only taken while the
        // window is SHUT, which is the card's "cannot refresh while active".
        "arcane:melee_influence" => "status_applied",
        // Fevered Frenzy, earned on an ability cast: a trigger no scenario
        // switches off, so nothing may take it away.
        "evo_multishot" => return Some(None),
        // A MELEE INCARNON IS ARMED BY A HEAVY ATTACK, and that is the MODE's
        // business rather than the fight's: whether the loop contains one is a
        // build axis already, so there is no scenario switch that could take it
        // away. A ruler cannot say "no heavy attacks happen" the way it can say
        // "nothing dies".
        "melee_incarnon" | "melee_combo" => return Some(None),
        _ if id.starts_with("bespoke_headshot_kill_") => "headshot_kill",
        _ if id.starts_with("bespoke_headshot_") => "headshot",
        _ if id.starts_with("bespoke_kill_") => "kill",
        _ if id.starts_with("bespoke_firing_") => "firing",
        _ if id.starts_with("bespoke_hit_") => "hit",
        _ if id.starts_with("bespoke_crit_") => "crit",
        _ if id.starts_with("bespoke_status_applied_") => "status_applied",
        _ if id.starts_with("bespoke_gas_status_") => "hit_enemy_with_status",
        _ if id.starts_with("bespoke_reload_complete_") => "reload_complete",
        _ if id.starts_with("bespoke_reload_from_empty_") => "reload_from_empty",
        _ => return None,
    }))
}

/// Intrinsic retention class for every named builtin buff id in [`of_builtin`].
///
/// Self-declaring [`crate::model::StackingBuff`] and [`crate::model::StackSpec`]
/// entries derive their own [`BuffLifetime`] from their spec fields; this table
/// classifies the fixed built-in ids (`frenzy`, `tendrils`, `critical_mutation`,
/// `crit_per_hit`, `arcane:secondary_enervate`, etc.).
#[wfsim_gas_macro::metered]
pub fn lifetime_of_builtin(id: &str) -> Option<BuffLifetime> {
    of_builtin(id)?;
    Some(match id {
        "critical_mutation"
        | "evo_multishot"
        | "evo_reload_damage"
        | "on_empty_reload_damage"
        | "on_empty_reload_crit_damage"
        | "on_weakpoint_streak_headshot_damage" => BuffLifetime::Persistent,
        "tendrils"
        | "crit_per_hit"
        | "arcane:secondary_enervate"
        | "per_shell_fire_rate"
        | "on_firing_multishot"
        | "full_burst_damage"
        | "on_burst_headshot_damage" => BuffLifetime::Magazine,
        _ => BuffLifetime::Timed,
    })
}

/// True when `token` is either a bare trigger in [`ALL`] (`"kill"`) or a
/// lifetime-scoped switch (`"kill:timed"`, `"kill:magazine"`,
/// `"kill:persistent"`, `"kill:instant"`).
pub fn valid_switch(token: &str) -> bool {
    match token.split_once(':') {
        None => ALL.iter().any(|(id, _)| *id == token),
        Some((trig, life)) => {
            ALL.iter().any(|(id, _)| *id == trig) && BuffLifetime::from_id(life).is_some()
        }
    }
}

/// True when `denied` disables `(trigger, lifetime)`.
///
/// Bare `"kill"` denies every lifetime class under `"kill"`; `"kill:timed"`
/// denies only [`BuffLifetime::Timed`].
#[wfsim_gas_macro::metered]
pub fn is_denied(denied: &[String], trigger: Option<&str>, lifetime: BuffLifetime) -> bool {
    let Some(t) = trigger else { return false };
    let life = lifetime.id();
    denied.iter().any(|d| {
        d == t
            || d.strip_prefix(t)
                .and_then(|rest| rest.strip_prefix(':'))
                .is_some_and(|l| l == life)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ArcTrigger, BuffTrigger};

    /// EVERY TRIGGER THE ENUMS SPELL HAS A SWITCH, AND EVERY SWITCH IS SPELLED.
    /// A trigger with no entry in [`ALL`] is a buff no scenario can reach; an
    /// entry nothing produces is a control that moves no number.
    #[test]
    fn the_switch_list_and_the_triggers_agree() {
        let mut spelled: Vec<&str> = Vec::new();
        for t in [
            BuffTrigger::AirborneKill, BuffTrigger::ColdKill, BuffTrigger::FinalNeutralHit, BuffTrigger::PunctureStatus,
            BuffTrigger::Kill, BuffTrigger::Hit, BuffTrigger::Crit, BuffTrigger::PlainHit,
            BuffTrigger::Headshot, BuffTrigger::HeadshotKill, BuffTrigger::ConsecutiveHeadshot,
            BuffTrigger::ReelTarget, BuffTrigger::FiveHeadPellets, BuffTrigger::PunchThrough, BuffTrigger::PierceThreeTargets, BuffTrigger::StatusApplied,
            BuffTrigger::HitEnemyWithStatus(crate::rules::damage::DamageType::Heat),
            BuffTrigger::Equip,
            BuffTrigger::ReloadComplete, BuffTrigger::ReloadFromEmpty,
            BuffTrigger::FullBurst, BuffTrigger::Firing,
        ] {
            spelled.push(t.id());
        }
        for t in [
            ArcTrigger::Kill, ArcTrigger::HeadshotKill, ArcTrigger::MeleeKill,
            ArcTrigger::WeakpointHit, ArcTrigger::HeatStatus,
            ArcTrigger::ElectricityStatus, ArcTrigger::ToxinStatus, ArcTrigger::ColdStatus,
        ] {
            spelled.push(t.id().expect("only Passive has none"));
        }
        assert_eq!(ArcTrigger::Passive.id(), None);
        assert_eq!(ArcTrigger::ComboSwap.id(), None);
        spelled.sort_unstable();
        spelled.dedup();
        let mut listed: Vec<&str> = ALL.iter().map(|(id, _)| *id).collect();
        listed.sort_unstable();
        assert_eq!(spelled, listed, "the switch list and the trigger enums disagree");
    }

    /// A GROUP IS A GROUP OF SOMETHING, and the groups are CONTIGUOUS — the
    /// page draws [`ALL`] in order and a group appearing twice would be two
    /// headers over one set.
    #[test]
    fn every_group_is_contiguous_and_holds_a_switch() {
        let mut groups: Vec<&str> = ALL.iter().map(|(_, g)| *g).collect();
        groups.dedup();
        assert_eq!(groups, ["kill", "hit", "status", "equip", "reload", "firing"]);
    }

    /// A BUILTIN NAMES A TRIGGER THE LIST KNOWS, so the card the page greys and
    /// the buff the run drops are the same claim.
    #[test]
    fn every_builtin_names_a_listed_trigger() {
        for id in ["frenzy", "on_status_multishot", "on_kill_multishot", "tendrils", "critical_mutation",
                   "kill_streak_summon", "on_headshot_kill_cc", "sniper_combo", "evo_reload_damage", "full_burst_damage"] {
            let t = of_builtin(id).unwrap_or_else(|| panic!("{id} is not in the table"));
            let t = t.unwrap_or_else(|| panic!("{id} claims no trigger"));
            assert!(ALL.iter().any(|(x, _)| *x == t), "{id} names `{t}`, not a switch");
            assert!(lifetime_of_builtin(id).is_some(), "{id} names no lifetime");
        }
        assert_eq!(of_builtin("evo_multishot"), Some(None));
        assert_eq!(lifetime_of_builtin("evo_multishot"), Some(BuffLifetime::Persistent));
        assert_eq!(lifetime_of_builtin("critical_mutation"), Some(BuffLifetime::Persistent));
        assert_eq!(lifetime_of_builtin("tendrils"), Some(BuffLifetime::Magazine));
        assert_eq!(lifetime_of_builtin("on_kill_multishot"), Some(BuffLifetime::Timed));
        assert_eq!(of_builtin("nothing_of_the_sort"), None);
    }

    #[test]
    fn scoped_switches_validate_and_match_only_their_lifetime() {
        assert!(valid_switch("kill"));
        assert!(valid_switch("kill:timed"));
        assert!(valid_switch("kill:magazine"));
        assert!(valid_switch("kill:persistent"));
        assert!(valid_switch("kill:instant"));
        assert!(!valid_switch("kill:unknown"));
        assert!(!valid_switch("unknown:timed"));

        let timed_only = vec!["kill:timed".to_string(), "headshot_kill:timed".to_string()];
        assert!(is_denied(&timed_only, Some("kill"), BuffLifetime::Timed));
        assert!(!is_denied(&timed_only, Some("kill"), BuffLifetime::Persistent));
        assert!(!is_denied(&timed_only, Some("kill"), BuffLifetime::Magazine));
        assert!(!is_denied(&timed_only, Some("kill"), BuffLifetime::Instant));

        let all_kills = vec!["kill".to_string()];
        for life in BuffLifetime::ALL {
            assert!(is_denied(&all_kills, Some("kill"), *life));
        }
    }
}
