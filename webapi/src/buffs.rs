// SPDX-License-Identifier: AGPL-3.0-or-later
//! The configurable buffs of a build, and the per-buff policy a request sets.

use serde_json::{json, Value};
use wfsim_engine::fight::{BuffLock, LockMode, LockedBuff};
use wfsim_engine::model::WeaponBase;
use wfsim_engine::model::{ModDef, ModEffect, StackPolicy};
use crate::registry::{WeaponInfo, has_frenzy};
use crate::request::prettify;
use crate::tenno::tenno_from;

// ---- buff enumeration --------------------------------------------------
//
// The configurable buffs of a build (weapon-scoped; shared across forms), for
// the Sim panel's per-buff cards and for `simulate_json` to map config → spec.
// Enumerated from the SOURCE vocabulary (mod effects + arcane buffs + the
// weapon passive), NOT from resolved Option fields — `panel_json` runs
// AssumedMax where those are empty. `default_*` encode today's behavior so the
// UI pre-fills sensibly. Each buff-type appears at most once in a legal build.
pub(crate) struct BuffMeta {
    pub(crate) id: String,
    name: String,
    /// What this one stack count buys, when the source grants more than one
    /// thing off the same trigger ("Critical Damage + Multishot"). Empty for
    /// a single-grant buff, where the name already says it.
    grants: String,
    max_stacks: u32,
    kind: &'static str, // "stacking" | "toggle"
    default_stacks: u32,
    default_locked: bool,
    /// PERMANENT stacks (no in-sim trigger, no decay — Fevered Frenzy): the
    /// count is a static choice, so the lock control is meaningless and the
    /// UI greys it out with a hint.
    permanent: bool,
    /// NO CEILING. Secondary Enervate gains a stack per hit until a big crit
    /// wipes the pile, so `max_stacks` has nothing honest to hold — the card
    /// shows `∞` and the input takes no maximum.
    uncapped: bool,
    /// WHAT FIRES THIS CARD (`engine::buff_events`), so the page can grey it
    /// under a fight that switches that trigger off. EMPTY means nothing
    /// grants it and no switch can reach it.
    trigger: Option<&'static str>,
    lifetime: wfsim_engine::data::buff_events::BuffLifetime,
    duration_seconds: Option<f64>,
    /// Atomic effect clause IDs (`"ef:mod:..."`, `"ef:arc:..."`, etc.) that
    /// feed this card. Empty only for cards no scenario switch can disable
    /// (`melee_combo`, `melee_incarnon`).
    effect_ids: Vec<String>,
}

/// What one CARD asks of the fight, by the same tables the run reads.
///
/// `None` = the id resolves to no trigger at all — a test failure, never a
/// silent empty list, because those are opposite claims.
fn card_trigger(
    id: &str,
    refs: &[&ModDef],
    arcane: &wfsim_engine::data::arcanes::ArcaneFx,
) -> Option<Option<&'static str>> {
    use wfsim_engine::data::buff_events::of_builtin;
    if let Some(t) = of_builtin(id) {
        return Some(t);
    }
    if let Some(owner) = id.strip_prefix("arcane:") {
        let arcane_id = arcane.id.as_str();
        return arcane
            .buffs
            .iter()
            .find(|b| if b.owner.is_empty() { arcane_id } else { &b.owner } == owner)
            .map(|b| b.trigger.id());
    }
    // A MOD-DECLARED BUFF, named by the trigger its data states. Condition
    // Overload is the id that NEEDS this: melee's card is unconditional and the
    // Galvanized family earns the same payload on a kill, so the mod answers
    // and no table here does.
    let declared = |e: &ModEffect| match e {
        ModEffect::GrantsStackingBuff(b) if b.id == id => Some(Some(wfsim_engine::data::buff_events::switch_of_trigger(b.trigger))),
        ModEffect::ConditionOverload { earned_on, .. } if id == "condition_overload" => {
            Some(*earned_on)
        }
        _ => None,
    };
    refs.iter().flat_map(|m| m.effects.iter()).find_map(|e| match e {
        ModEffect::WhileTenno(_, inner) => declared(inner),
        _ => declared(e),
    })
}

fn grant_label(g: wfsim_engine::model::ArcGrant) -> &'static str {
    use wfsim_engine::model::ArcGrant::*;
    match g {
        BaseDamage => "Base Damage",
        Multishot => "Multishot",
        ReloadSpeed => "Reload Speed",
        CritDamage => "Critical Damage",
        CritChance => "Critical Chance",
        StatusChance => "Status Chance",
        AmmoEfficiency => "Ammo Efficiency",
    }
}

pub(crate) fn enumerate_buffs(
    refs: &[&ModDef],
    // `always`: the mods in EVERY build this call describes, and therefore the
    // only ones whose `disables:` may suppress a buff card. For a real build
    // that is all of them; for a SCOPE it is the REQUIRED ones only.
    //
    // `fetchAllBuffs` marks the whole pool "search" to ask what buffs a weapon
    // could ever produce, and one candidate's lock is not a fact about the
    // others. Primary Acuity disables multishot, so under the old rule its mere
    // presence in a rifle's pool deleted Galvanized Chamber's on-kill multishot
    // from the list — a build nobody would ever assemble (eighty mods at once)
    // silently removing a card from a build they would.
    always: &[&ModDef],
    arcane: &wfsim_engine::data::arcanes::ArcaneFx,
    info: &WeaponInfo,
    tenno: &wfsim_engine::data::tenno::Tenno,
) -> Vec<BuffMeta> {
    // Sentinels resolve under BaseOnly — conditional buffs never fire, so
    // there is nothing to configure.
    if info.sentinel {
        return Vec::new();
    }
    let mut adjusted_tenno = None;
    if tenno.state.aiming {
        let forms = wfsim_engine::data::weapons::forms_of(&info.id);
        if !forms.is_empty()
            && forms.iter().all(|f| {
                wfsim_engine::data::weapons::spec(f.weapon_id).is_some_and(|s| s.cannot_zoom)
            })
        {
            let mut t = tenno.clone();
            t.state.aiming = false;
            adjusted_tenno = Some(t);
        }
    }
    let tenno = adjusted_tenno.as_ref().unwrap_or(tenno);
    // A stat an equipped mod has LOCKED has nothing to configure. `resolve` has
    // already emptied every bucket feeding it — "set to its default ignoring
    // other bonuses" — so a card for one would be a control that moves no
    // number: Frenzy under a Cannonade, Galvanized Diffusion under an Acuity.
    let forms_for_locks = wfsim_engine::data::weapons::forms_of(&info.id);
    let paced_by_casting = !forms_for_locks.is_empty()
        && forms_for_locks.iter().all(|f| {
            wfsim_engine::data::weapons::spec(f.weapon_id).is_some_and(|w| w.attack.paced_by_casting)
        });
    let locked = |s: &'static str| {
        (s == "fire_rate" && paced_by_casting) || always.iter().any(|m| m.disables.contains(&s))
    };
    let mut out: Vec<BuffMeta> = Vec::new();
    let mut push = |b: BuffMeta| {
        if let Some(existing) = out.iter_mut().find(|x| x.id == b.id) {
            for eid in b.effect_ids {
                if !existing.effect_ids.contains(&eid) {
                    existing.effect_ids.push(eid);
                }
            }
        } else {
            out.push(b);
        }
    };
    // Weapon passive: Frenzy (Dual Toxocyst); a single on/off "stack".
    // EARNED like every other timed buff: it lasts 3 s off
    // a headshot, so a fight that has not started has not got it. Cheap to
    // earn — the first headshot turns it on — which is exactly why seeding it
    // bought nothing and cost the truth.
    if let Some(s) = wfsim_engine::data::weapons::spec(&info.id).and_then(|w| w.heavy_status.as_deref())
        .filter(|s| s.duration_bonus > 0.0) {
        push(BuffMeta {
            id: "heavy_status_duration".into(),
            name: "Heavy Kill Status Duration".into(),
            grants: String::new(),
            max_stacks: 1, kind: "toggle", default_stacks: 0,
            default_locked: false, permanent: false, uncapped: false, trigger: None,
            lifetime: wfsim_engine::data::buff_events::BuffLifetime::Timed,
            duration_seconds: Some(s.duration_seconds),
            effect_ids: vec!["ef:pas:heavy_status_duration#0".into()],
        });
    }
    if has_frenzy(info) && !locked("fire_rate") {
        push(BuffMeta {
            id: "frenzy".into(),
            name: "Frenzy".into(),
            grants: String::new(),
            max_stacks: 1,
            kind: "toggle",
            default_stacks: 0,
            default_locked: false,
            permanent: false,
            uncapped: false,
            trigger: None,
            lifetime: wfsim_engine::data::buff_events::BuffLifetime::Timed,
            duration_seconds: Some(3.0),
            effect_ids: vec!["ef:pas:frenzy#0".into()],
        });
    }
    // PYRANA PRIME'S SECOND GUN and the streak that buys it: both earned, so
    // both open empty. The streak's last kill is the gun, hence `kills - 1`.
    //
    // BOTH SAY WHAT THEY ARE WORTH, because neither pays anything a reader can
    // see on the panel: the streak buys a gun and the gun moves two stats the
    // stat block never shows moving. The gun's NAME is the weapon's, so it is
    // read off the entry rather than written here.
    if let Some(s) = wfsim_engine::data::weapons::spec(&info.id).and_then(|w| w.kill_streak_summon.as_deref()) {
        push(BuffMeta {
            id: wfsim_engine::model::KillStreakSummonSpec::STREAK_BUFF_ID.into(),
            name: "Kill Streak".into(),
            grants: format!(
                "{} kills within {:.0} s of each other summon the second gun",
                s.kills, s.kill_window_seconds
            ),
            max_stacks: s.kills.saturating_sub(1),
            kind: "stacking",
            default_stacks: 0,
            default_locked: false,
            permanent: false,
            uncapped: false,
            trigger: None,
            lifetime: wfsim_engine::data::buff_events::BuffLifetime::Timed,
            duration_seconds: Some(s.kill_window_seconds),
            effect_ids: vec!["ef:pas:kill_streak_summon#0".into()],
        });
        push(BuffMeta {
            id: wfsim_engine::model::KillStreakSummonSpec::BUFF_ID.into(),
            name: format!("Second {}", info.name),
            grants: format!(
                "Magazine ×{}, Fire Rate ×{}, for {:.0} s",
                s.magazine_multiplier, s.fire_rate_multiplier, s.duration_seconds
            ),
            max_stacks: 1,
            kind: "toggle",
            default_stacks: 0,
            default_locked: false,
            permanent: false,
            uncapped: false,
            trigger: None,
            lifetime: wfsim_engine::data::buff_events::BuffLifetime::Timed,
            duration_seconds: Some(s.duration_seconds),
            effect_ids: vec!["ef:pas:kill_streak_summon#0".into()],
        });
    }
    // THE SHOT COMBO COUNTER, the second weapon passive with a card — and the
    // one that needs it most. A stack costs a LANDING HIT and a sniper fires
    // once or twice a magazine, so a 60 s engagement ends around the third
    // tier while the player walked in at the fourth. Without a knob the app
    // would report every sniper at a multiplier nobody plays at.
    //
    // Gated on AIMING, which is the mechanic's own condition ("building combo
    // and benefiting from its multiplier requires being scoped in") and which
    // `resolve` answers the same way for the fight itself — so a hip-fired
    // scenario shows no card AND scores no combo, rather than showing a
    // control that moves nothing.
    if tenno.state.aiming {
        let combo_spec = wfsim_engine::data::weapons::spec(&info.id).and_then(|w| {
            w.sniper_combo
                .as_deref()
                .map(|c| (c.min, c.seconds))
                .or_else(|| {
                    w.bespoke
                        .as_deref()
                        .and_then(|b| b.scoped_combo.map(|sc| (sc.min, sc.duration_seconds)))
                })
        });
        if let Some((min, dur)) = combo_spec {
            push(BuffMeta {
                id: "sniper_combo".into(),
                name: "Shot Combo Counter".into(),
                // The count alone would not say what it buys, and the tiers
                // are not linear — so the card states the first one and the
                // rule that generates the rest.
                grants: format!("Damage ×1.5 at {min} hits, +0.5 every ×3"),
                max_stacks: 0,
                kind: "stacking",
                // NOTHING IN HAND, like every other earned buff. A sniper
                // walking into a room has whatever the last room left them,
                // and this app does not get to assume it was a good one.
                default_stacks: 0,
                default_locked: false,
                permanent: false,
                // No ceiling: the wiki's tiers keep climbing (the eighth is
                // 11025 hits) and inventing a maximum would be inventing data.
                uncapped: true,
                trigger: None,
                lifetime: wfsim_engine::data::buff_events::BuffLifetime::Timed,
                duration_seconds: Some(dur),
                effect_ids: vec!["ef:pas:sniper_combo#0".into()],
            });
        }
    }
    if let Some(bespoke) = wfsim_engine::data::weapons::spec(&info.id).and_then(|w| w.bespoke.as_deref()) {
        let mut seen_bespoke_ids: Vec<&'static str> = Vec::new();
        for sb in &bespoke.stacking_buffs {
            let Some(b) = sb.to_stacking_buff() else { continue };
            let dedup_idx = match seen_bespoke_ids.iter().position(|x| *x == b.id) {
                Some(i) => i,
                None => {
                    seen_bespoke_ids.push(b.id);
                    seen_bespoke_ids.len() - 1
                }
            };
            if locked(b.grant.locked_stat()) {
                continue;
            }
            let grants = if matches!(b.grant, wfsim_engine::model::BuffGrant::MeleeRange | wfsim_engine::model::BuffGrant::PunchThrough) {
                format!("{:+.1} m {}, {:.0} s", b.per_stack, b.grant.label(), b.duration)
            } else {
                format!("{:+.0}% {}, {:.0} s", b.per_stack * 100.0, b.grant.label(), b.duration)
            };
            push(BuffMeta {
                id: b.id.into(),
                name: format!("{} ({})", info.name, b.grant.label()),
                grants,
                max_stacks: b.max_stacks,
                kind: if b.max_stacks > 1 { "stacking" } else { "toggle" },
                default_stacks: b.initial_stacks,
                default_locked: false,
                permanent: false,
                uncapped: false,
                trigger: None,
                lifetime: b.lifetime(),
                duration_seconds: (b.duration < wfsim_engine::model::NO_TIMEOUT).then_some(b.duration),
                effect_ids: vec![format!("ef:pas:{}#{dedup_idx}", info.id)],
            });
        }
    }
    // Mod-granted buffs.
    for m in refs {
        let nm = m.name.to_string();
        let base_mod_id = wfsim_engine::data::mods::split_rank(m.id).0;
        for (idx, e) in m.effects.iter().enumerate() {
            use ModEffect::*;
            // UNWRAP the player condition, and DROP the effect when the
            // condition does not hold. Argon Scope's on-headshot crit is
            // `WhileTenno(Aiming, OnHeadshotCritChance)`: matching the outer
            // value meant it never produced a card at all, so the sim ran a
            // buff the panel offered no way to set. Unwrapping it
            // unconditionally then made the opposite mistake — a card for a
            // buff that cannot arm, in a fight where the player is not aiming.
            // The resolver already drops it; this is the same question, asked
            // of the same Tenno.
            let e = match e {
                WhileTenno(c, inner) if c.holds(tenno) => &**inner,
                WhileTenno(..) => continue,
                other => other,
            };
            let ef_ids = || vec![format!("ef:mod:{base_mod_id}#{idx}")];
            match *e {
                // A MOD-GRANTED STACKING BUFF, carded by the SAME rule the
                // weapon's own take: the id is the buff's, which is the key the
                // replay, the config and the sampler already share, and the
                // name is the MOD's, which is what a reader is looking for on
                // the panel. A locked stat takes its buffs with it — the same
                // filter `resolve` applies to the sim's copy, so the card and
                // the number cannot disagree.
                GrantsStackingBuff(b) if !locked(b.grant.locked_stat()) => push(BuffMeta {
                    id: b.id.into(),
                    name: nm.clone(),
                    grants: String::new(),
                    max_stacks: b.max_stacks,
                    kind: "stacking",
                    default_stacks: b.initial_stacks,
                    default_locked: false,
                    permanent: false,
                    uncapped: false,
                    trigger: None,
                    lifetime: b.lifetime(),
                    duration_seconds: (b.duration < wfsim_engine::model::NO_TIMEOUT).then_some(b.duration),
                    effect_ids: ef_ids(),
                }),
                OnKillMultishot { max_stacks, duration, .. } if !locked("multishot") => push(BuffMeta {
                    id: "on_kill_multishot".into(),
                    name: nm.clone(),
                    grants: String::new(),
                    max_stacks,
                    kind: "stacking",
                    default_stacks: 0,
                    default_locked: false,
                    permanent: false,
                    uncapped: false,
                    trigger: None,
                    lifetime: wfsim_engine::data::buff_events::BuffLifetime::Timed,
                    duration_seconds: Some(duration),
                    effect_ids: ef_ids(),
                }),
                ConditionOverload { max_stacks, earned_on, duration, .. } => push(BuffMeta {
                    id: "condition_overload".into(),
                    name: nm.clone(),
                    grants: String::new(),
                    max_stacks,
                    kind: "stacking",
                    default_stacks: if earned_on.is_none() { max_stacks } else { 0 },
                    default_locked: false,
                    permanent: earned_on.is_none(),
                    uncapped: false,
                    trigger: None,
                    lifetime: if earned_on.is_none() {
                        wfsim_engine::data::buff_events::BuffLifetime::Persistent
                    } else {
                        wfsim_engine::data::buff_events::BuffLifetime::Timed
                    },
                    duration_seconds: earned_on.is_some().then_some(duration),
                    effect_ids: if earned_on.is_some() { ef_ids() } else { Vec::new() },
                }),
                OnWeakpointElementAndStatus { duration, .. } => push(BuffMeta {
                    id: "on_weakpoint_element".into(),
                    name: nm.clone(),
                    grants: String::new(),
                    max_stacks: 1,
                    kind: "toggle",
                    default_stacks: 0,
                    default_locked: false,
                    permanent: false,
                    uncapped: false,
                    trigger: None,
                    lifetime: wfsim_engine::data::buff_events::BuffLifetime::Timed,
                    duration_seconds: Some(duration),
                    effect_ids: ef_ids(),
                }),
                OnHeadshotCritChance { duration, .. } => push(BuffMeta {
                    id: "on_headshot_cc".into(),
                    name: nm.clone(),
                    grants: String::new(),
                    max_stacks: 1,
                    kind: "toggle",
                    default_stacks: 0,
                    default_locked: false,
                    permanent: false,
                    uncapped: false,
                    trigger: None,
                    lifetime: wfsim_engine::data::buff_events::BuffLifetime::Timed,
                    duration_seconds: Some(duration),
                    effect_ids: ef_ids(),
                }),
                OnHeadshotKillCritChance { max_stacks, duration, .. } => push(BuffMeta {
                    id: "on_headshot_kill_cc".into(),
                    name: nm.clone(),
                    grants: String::new(),
                    max_stacks,
                    kind: "stacking",
                    default_stacks: 0,
                    default_locked: false,
                    permanent: false,
                    uncapped: false,
                    trigger: None,
                    lifetime: wfsim_engine::data::buff_events::BuffLifetime::Timed,
                    duration_seconds: Some(duration),
                    effect_ids: ef_ids(),
                }),
                OnKillCritDamage { duration, .. } => push(BuffMeta {
                    id: "on_kill_cd".into(),
                    name: nm.clone(),
                    grants: String::new(),
                    max_stacks: 1,
                    kind: "toggle",
                    default_stacks: 0,
                    default_locked: false,
                    permanent: false,
                    uncapped: false,
                    trigger: None,
                    lifetime: wfsim_engine::data::buff_events::BuffLifetime::Timed,
                    duration_seconds: Some(duration),
                    effect_ids: ef_ids(),
                }),
                OnEximusWeakpointDamage { duration, .. } => push(BuffMeta {
                    id: "on_eximus_weakpoint_bd".into(),
                    name: nm.clone(),
                    grants: String::new(),
                    max_stacks: 1,
                    kind: "toggle",
                    default_stacks: 0,
                    default_locked: false,
                    permanent: false,
                    uncapped: false,
                    trigger: None,
                    lifetime: wfsim_engine::data::buff_events::BuffLifetime::Timed,
                    duration_seconds: Some(duration),
                    effect_ids: ef_ids(),
                }),
                CritChancePerHit(c) if !locked("crit_chance") => push(BuffMeta {
                    id: "crit_per_hit".into(),
                    name: nm.clone(),
                    grants: "Critical Chance".into(),
                    max_stacks: c.max_stacks(),
                    kind: "stacking",
                    default_stacks: 0,
                    default_locked: false,
                    permanent: false,
                    uncapped: false,
                    trigger: None,
                    lifetime: wfsim_engine::data::buff_events::BuffLifetime::Magazine,
                    duration_seconds: None,
                    effect_ids: ef_ids(),
                }),
                OnReloadDamage { duration, .. } => push(BuffMeta {
                    id: "on_reload_bd".into(),
                    name: nm.clone(),
                    grants: String::new(),
                    max_stacks: 1,
                    kind: "toggle",
                    default_stacks: 0,
                    default_locked: false,
                    permanent: false,
                    uncapped: false,
                    trigger: None,
                    lifetime: wfsim_engine::data::buff_events::BuffLifetime::Timed,
                    duration_seconds: Some(duration),
                    effect_ids: ef_ids(),
                }),
                PerTendril { .. } => {
                    let cap = wfsim_engine::data::weapons::spec(&info.id)
                        .and_then(|w| w.tendrils.as_deref())
                        .map_or(0, |t| t.max);
                    if cap > 0 {
                        push(BuffMeta {
                            id: "tendrils".into(),
                            name: format!("{nm} (Tendrils)"),
                            grants: "Critical Chance + Status Chance".into(),
                            max_stacks: cap,
                            kind: "stacking",
                            default_stacks: 0,
                            default_locked: false,
                            permanent: false,
                            uncapped: false,
                            trigger: None,
                            lifetime: wfsim_engine::data::buff_events::BuffLifetime::Magazine,
                            duration_seconds: None,
                            effect_ids: ef_ids(),
                        });
                    }
                }
                CritPerKill(per_kill, cap) if per_kill > 0.0 => {
                    if wfsim_engine::data::weapons::spec(&info.id)
                        .is_some_and(|w| w.attack.reload_grenade.is_some())
                    {
                        push(BuffMeta {
                            id: "critical_mutation".into(),
                            name: nm.clone(),
                            grants: "Critical Chance + Critical Damage".into(),
                            max_stacks: (cap / per_kill).round() as u32,
                            kind: "stacking",
                            default_stacks: 0,
                            default_locked: false,
                            permanent: false,
                            uncapped: false,
                            trigger: None,
                            lifetime: wfsim_engine::data::buff_events::BuffLifetime::Persistent,
                            duration_seconds: None,
                            effect_ids: ef_ids(),
                        });
                    }
                }
                OnReloadFireRate { duration, .. } if !locked("fire_rate") => push(BuffMeta {
                    id: "on_reload_fr".into(),
                    name: nm.clone(),
                    grants: String::new(),
                    max_stacks: 1,
                    kind: "toggle",
                    default_stacks: 0,
                    default_locked: false,
                    permanent: false,
                    uncapped: false,
                    trigger: None,
                    lifetime: wfsim_engine::data::buff_events::BuffLifetime::Timed,
                    duration_seconds: Some(duration),
                    effect_ids: ef_ids(),
                }),
                _ => {}
            }
        }
    }
    // Secondary Enervate is a PERK, not an `ArcBuffSpec`, so the arcane loop
    // below never saw it and the one arcane whose whole point is a stack count
    // had no card. Untimed, UNCAPPED, and consumed by a big crit — which is
    // why it starts at 0 like everything else that can be spent.
    if arcane.enervate_rank.is_some() {
        push(BuffMeta {
            id: "arcane:secondary_enervate".into(),
            name: wfsim_engine::data::arcanes::secondary("secondary_enervate")
                .map(|d| d.name.clone())
                .unwrap_or_else(|| prettify("secondary_enervate")),
            grants: String::new(),
            max_stacks: 0,
            kind: "stacking",
            default_stacks: 0,
            default_locked: false,
            permanent: false,
            uncapped: true,
            trigger: None,
            lifetime: wfsim_engine::data::buff_events::BuffLifetime::Magazine,
            duration_seconds: None,
            effect_ids: vec!["ef:arc:secondary_enervate#0".into()],
        });
    }
    if arcane.influence_chance > 0.0 {
        let inf_ids: Vec<String> = wfsim_engine::data::arcanes::secondary("melee_influence")
            .map(|d| {
                d.effects()
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| matches!(e, wfsim_engine::model::ArcEffect::StatusSpread { .. }))
                    .map(|(i, _)| format!("ef:arc:melee_influence#{i}"))
                    .collect()
            })
            .unwrap_or_else(|| vec!["ef:arc:melee_influence#0".into()]);
        push(BuffMeta {
            id: "arcane:melee_influence".into(),
            name: wfsim_engine::data::arcanes::secondary("melee_influence")
                .map(|d| d.name.clone())
                .unwrap_or_else(|| prettify("melee_influence")),
            grants: String::new(),
            max_stacks: 1,
            kind: "toggle",
            default_stacks: 0,
            default_locked: false,
            permanent: false,
            uncapped: false,
            trigger: None,
            lifetime: wfsim_engine::data::buff_events::BuffLifetime::Timed,
            duration_seconds: Some(arcane.influence_seconds),
            effect_ids: inf_ids,
        });
    }
    let melee_spec = wfsim_engine::data::weapons::spec(&info.id).filter(|s| s.rules_slot() == "melee");
    let melee = melee_spec.is_some();
    if let Some(ms) = melee_spec {
        push(BuffMeta {
            id: "melee_combo".into(),
            name: "Melee Combo Counter".into(),
            grants: "2x at 20 points, +1x every 20, up to 12x".into(),
            max_stacks: wfsim_engine::fight::MELEE_COMBO_MAX_POINTS,
            kind: "stacking",
            default_stacks: 0,
            default_locked: false,
            permanent: false,
            uncapped: false,
            trigger: None,
            lifetime: wfsim_engine::data::buff_events::BuffLifetime::Timed,
            duration_seconds: Some(ms.combo_duration_seconds),
            effect_ids: Vec::new(),
        });
    }
    if let Some(s) = wfsim_engine::data::warframes::warframe(&tenno.id).and_then(|f| f.rage).filter(|_| melee) {
        push(BuffMeta {
            id: wfsim_engine::data::rage::BUFF_ID.into(),
            name: "Rage".into(),
            grants: String::new(),
            max_stacks: (s.cap * 100.0).round() as u32,
            kind: "stacking",
            default_stacks: 0,
            default_locked: false,
            permanent: false,
            uncapped: false,
            trigger: None,
            lifetime: wfsim_engine::data::buff_events::BuffLifetime::Timed,
            duration_seconds: None,
            effect_ids: vec!["ef:pas:valkyr_rage#0".into()],
        });
    }
    // Arcane buffs — ONE CARD PER ARCANE, not per grant.
    //
    // Frostbite grants crit damage AND multishot off the same Cold proc, and
    // they are the same stack count by construction: there is no state of the
    // game where one is at 1 and the other at 10. Two cards invited a setting
    // that cannot exist, and the sim had to pick one of them anyway.
    if !arcane.buffs.is_empty() {
        // The buff's OWN arcane names it, not the merged `arcane.id`. A weapon
        // that seats two folds them into one `ArcaneFx` whose id is
        // "primary_deadhead+secondary_deadhead", and every card read that —
        // two identically-named cards the player could not tell apart, which
        // is the whole reason `ArcBuffSpec::owner` exists.
        let named = |id: &str| {
            wfsim_engine::data::arcanes::secondary(id)
                .map(|d| d.name.clone())
                .unwrap_or_else(|| prettify(id))
        };
        let mut seen: Vec<String> = Vec::new();
        for b in arcane.buffs.iter() {
            // A `tenno_scaled` arcane is NOT a card. Primary Bulwark's value
            // is a WARFRAME STAT — not a stack anybody earns or loses — and a
            // "0/1" knob for it would invite switching off a number the frame
            // simply has. It rides the buff machinery to reach its bucket;
            // that is an implementation detail and it stops here. Its own control is WF Armor, in the Tenno block.
            if b.trigger == wfsim_engine::model::ArcTrigger::Passive {
                continue;
            }
            let owner = if b.owner.is_empty() { arcane.id.clone() } else { b.owner.clone() };
            if seen.contains(&owner) {
                continue;
            }
            seen.push(owner.clone());
            // Every grant this arcane makes, so the card can say what the one
            // stack count is buying.
            let grants: Vec<&'static str> = arcane
                .buffs
                .iter()
                .filter(|x| {
                    let o = if x.owner.is_empty() { &arcane.id } else { &x.owner };
                    *o == owner
                })
                .map(|x| grant_label(x.grant))
                .collect();
            let max_stacks = arcane
                .buffs
                .iter()
                .filter(|x| {
                    let o = if x.owner.is_empty() { &arcane.id } else { &x.owner };
                    *o == owner
                })
                .map(|x| x.max_stacks)
                .max()
                .unwrap_or(1);
            let combo_swap = b.trigger == wfsim_engine::model::ArcTrigger::ComboSwap;
            let timed = combo_swap || b.duration < wfsim_engine::model::NO_TIMEOUT;
            let arc_effect_ids: Vec<String> = wfsim_engine::data::arcanes::secondary(&owner)
                .map(|d| {
                    d.effects()
                        .iter()
                        .enumerate()
                        .filter(|(_, e)| {
                            matches!(
                                e,
                                wfsim_engine::model::ArcEffect::Buff { trigger, .. }
                                    if *trigger != wfsim_engine::model::ArcTrigger::Passive
                            )
                        })
                        .map(|(i, _)| format!("ef:arc:{owner}#{i}"))
                        .collect()
                })
                .unwrap_or_else(|| vec![format!("ef:arc:{owner}#0")]);
            push(BuffMeta {
                id: format!("arcane:{owner}"),
                name: named(&owner),
                grants: grants.join(" + "),
                max_stacks,
                kind: if max_stacks > 1 { "stacking" } else { "toggle" },
                default_stacks: 0,
                default_locked: false,
                permanent: false,
                uncapped: false,
                trigger: None,
                lifetime: if timed {
                    wfsim_engine::data::buff_events::BuffLifetime::Timed
                } else {
                    wfsim_engine::data::buff_events::BuffLifetime::Persistent
                },
                duration_seconds: if combo_swap { Some(30.0) } else { timed.then_some(b.duration) },
                effect_ids: arc_effect_ids,
            });
        }
    }
    for b in out.iter_mut() {
        b.trigger = card_trigger(&b.id, refs, arcane).unwrap_or_default();
    }
    let slot = wfsim_engine::data::weapons::spec(&info.id).map_or("", |s| s.rules_slot());
    for w in tenno.weapon_buffs.iter().filter(|w| w.slot == slot) {
        if !locked(w.buff.grant.locked_stat()) && !out.iter().any(|x| x.id == w.buff.id) {
            out.push(BuffMeta {
                id: w.buff.id.into(),
                name: wfsim_engine::data::warframes::arcane_by_id(w.buff.id).map_or(w.buff.id.into(), |a| a.name.clone()),
                grants: String::new(),
                max_stacks: w.buff.max_stacks,
                kind: "toggle",
                default_stacks: 0,
                default_locked: false,
                permanent: false,
                uncapped: false,
                trigger: Some(w.buff.trigger.id()),
                lifetime: w.buff.lifetime(),
                duration_seconds: (w.buff.duration < wfsim_engine::model::NO_TIMEOUT).then_some(w.buff.duration),
                effect_ids: vec![format!("ef:wfarc:{}#0", w.buff.id)],
            });
        }
    }
    out
}

/// Evolution-granted configurable buffs (Fevered Frenzy's permanent stacked
/// multishot): one card per evolution with an `ms_buff`. PERMANENT — no
/// in-sim trigger and no decay, so the stack count is a static choice (full
/// by default) and the lock is display-only.
pub(crate) fn evo_buffs(evo_ids: &[String]) -> Vec<BuffMeta> {
    evo_ids
        .iter()
        .filter_map(|id| wfsim_engine::data::evolutions::get(id))
        .flat_map(|def| {
            def.buff_cards().into_iter().map(move |c| {
                let effect_ids: Vec<String> = def
                    .effects()
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| {
                        wfsim_engine::data::buff_events::evo_effect_clause(e)
                            .and_then(|tc| tc.card_id)
                            .as_deref()
                            == Some(c.id)
                    })
                    .map(|(i, _)| format!("ef:evo:{}#{i}", def.id))
                    .collect();
                BuffMeta {
                    id: c.id.into(),
                    name: def.name.clone(),
                    grants: String::new(),
                    max_stacks: c.max_stacks,
                    kind: "stacking",
                    default_stacks: match c.opens_at {
                        wfsim_engine::data::evolutions::CardOpens::Full => c.max_stacks,
                        wfsim_engine::data::evolutions::CardOpens::Zero => 0,
                    },
                    default_locked: false,
                    permanent: c.permanent,
                    uncapped: false,
                    trigger: card_trigger(c.id, &[], &wfsim_engine::data::arcanes::ArcaneFx::none())
                        .unwrap_or_default(),
                    lifetime: c.lifetime,
                    duration_seconds: c.duration_seconds,
                    effect_ids,
                }
            })
        })
        .collect()
}

pub(crate) fn buffs_json(list: &[BuffMeta]) -> Vec<Value> {
    list.iter()
        .map(|b| {
            json!({
                "id": b.id, "name": b.name, "grants": b.grants, "max_stacks": b.max_stacks,
                "kind": b.kind,
                "default_stacks": b.default_stacks, "default_locked": b.default_locked,
                "permanent": b.permanent,
                "uncapped": b.uncapped,
                "trigger": b.trigger,
                "lifetime": b.lifetime.id(),
                "duration_seconds": b.duration_seconds,
                "effect_ids": b.effect_ids,
            })
        })
        .collect()
}

/// WHAT FIRES EACH PART, per board axis (`mods`, `arcanes`, `evolutions`),
/// keyed by id, in the trigger vocabulary of `engine::buff_events`. A part asks
/// for a trigger when one of its buff cards does (`card_trigger`, the panel's
/// own reading), when its data names it as a `trigger:` or `condition:`, or
/// when its effect is one of [`EVENT_KINDS`].
///
/// A PART, NOT A BUILD: a card held behind a player condition (Argon Scope's
/// aiming) still names its trigger and no stat is locked — the finder asks
/// "could this card ask for a weak-point kill", not "does it in this fight".
/// A part nothing fires is absent, which is a claim, not a gap.
type PartTriggerMap = std::collections::BTreeMap<
    &'static str,
    std::collections::BTreeMap<String, std::collections::BTreeSet<(&'static str, wfsim_engine::data::buff_events::BuffLifetime)>>,
>;

/// One atomic triggered effect clause across Mods, Weapon Arcanes, Evolutions,
/// Warframe Weapon-Buff Arcanes, and Weapon/Warframe Passives.
pub(crate) struct TriggeredEffectEntry {
    pub(crate) id: String,
    pub(crate) kind: &'static str,
    pub(crate) source_id: String,
    pub(crate) source_name: String,
    pub(crate) effect_index: usize,
    pub(crate) effect_total: usize,
    pub(crate) clause: wfsim_engine::prose::Prose,
    pub(crate) trigger: &'static str,
    pub(crate) lifetime: wfsim_engine::data::buff_events::BuffLifetime,
    pub(crate) duration_seconds: Option<f64>,
    pub(crate) card_id: Option<String>,
    pub(crate) weapons: Vec<String>,
    pub(crate) slots: Vec<String>,
    pub(crate) tier: Option<u32>,
    pub(crate) scope_tag: Option<String>,
}

/// YAML fallback for `kind: buff` mod clauses whose grant is an [`IndirectStat`]
/// without a live [`wfsim_engine::model::BuffGrant`] (such as
/// `galvanized_acceleration`), which parse into [`ModEffect::Indirect`]
/// alongside unconditional handling mods.
fn yaml_indirect_mod_clauses(
) -> &'static std::collections::HashMap<(String, usize), wfsim_engine::data::buff_events::TriggerClause>
{
    static MEMO: std::sync::OnceLock<
        std::collections::HashMap<(String, usize), wfsim_engine::data::buff_events::TriggerClause>,
    > = std::sync::OnceLock::new();
    MEMO.get_or_init(|| {
        use serde_norway::Value as Y;
        use wfsim_engine::data::buff_events::{BuffLifetime, TriggerClause, ALL};
        let word = |w: &str| ALL.iter().map(|(id, _)| *id).find(|id| *id == w);
        let mut map = std::collections::HashMap::new();
        for (_, text) in wfsim_engine::data::files_under("mods/") {
            let Ok(doc) = serde_norway::from_str::<Y>(text) else { continue };
            let Some(id) = doc.get("id").and_then(Y::as_str) else { continue };
            let Some(seq) = doc.get("effects").and_then(Y::as_sequence) else { continue };
            for (idx, item) in seq.iter().enumerate() {
                if item.get("kind").and_then(Y::as_str) != Some("buff") {
                    continue;
                }
                let Some(trig) = item.get("trigger").and_then(Y::as_str).and_then(word) else {
                    continue;
                };
                let dur = item
                    .get("duration")
                    .or_else(|| item.get("duration_seconds"))
                    .and_then(Y::as_f64);
                map.insert(
                    (id.to_string(), idx),
                    TriggerClause {
                        trigger: trig,
                        lifetime: if dur.is_some_and(|d| d > 0.0) {
                            BuffLifetime::Timed
                        } else {
                            BuffLifetime::Magazine
                        },
                        duration_seconds: dur.filter(|d| *d > 0.0),
                        card_id: None,
                    },
                );
            }
        }
        map
    })
}

pub(crate) fn mod_clause_of(
    base_mod_id: &str,
    idx: usize,
    e: &ModEffect,
) -> Option<wfsim_engine::data::buff_events::TriggerClause> {
    wfsim_engine::data::buff_events::mod_effect_clause(e)
        .or_else(|| yaml_indirect_mod_clauses().get(&(base_mod_id.to_string(), idx)).cloned())
}

pub(crate) fn filter_mod_pool_denied(
    pool: &mut wfsim_engine::data::mods::NamedPool,
    denied: &[String],
) {
    if denied.is_empty() {
        return;
    }
    pool.retain_effects(|base_id, idx, e| {
        let Some(tc) = mod_clause_of(base_id, idx, e) else {
            return true;
        };
        let ef_id = format!("ef:mod:{base_id}#{idx}");
        !wfsim_engine::data::buff_events::is_effect_denied(
            denied,
            &ef_id,
            Some(tc.trigger),
            tc.lifetime,
        )
    });
}

pub(crate) fn keep_evo_clause(
    denied: &[String],
    evo_id: &str,
    idx: usize,
    e: &wfsim_engine::model::EvoEffect,
) -> bool {
    if denied.is_empty() {
        return true;
    }
    let Some(tc) = wfsim_engine::data::buff_events::evo_effect_clause(e) else {
        return true;
    };
    let ef_id = format!("ef:evo:{evo_id}#{idx}");
    !wfsim_engine::data::buff_events::is_effect_denied(
        denied,
        &ef_id,
        Some(tc.trigger),
        tc.lifetime,
    )
}

pub(crate) fn triggered_effects_catalog() -> &'static [TriggeredEffectEntry] {
    static MEMO: std::sync::OnceLock<Vec<TriggeredEffectEntry>> = std::sync::OnceLock::new();
    MEMO.get_or_init(|| {
        use std::collections::{BTreeMap, BTreeSet};
        use crate::registry::{evo_group, weapons};
        use wfsim_engine::data::buff_events::{
            arc_effect_clause, evo_effect_clause, switch_of_trigger, BuffLifetime,
        };
        let mut out: Vec<TriggeredEffectEntry> = Vec::new();

        // 1. Mods (`ef:mod:<id>#<idx>`)
        let mut mod_weapons: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        let mut arc_weapons: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for w in weapons().iter().filter(|w| !w.sentinel) {
            for m in wfsim_engine::data::mods::pool_for_weapon(&w.id) {
                let list = mod_weapons.entry(m.id).or_default();
                if !list.contains(&w.id) {
                    list.push(w.id.clone());
                }
            }
            for pool in &w.arcane_pools {
                for a in wfsim_engine::data::arcanes::pool_for_weapon(&w.id, pool) {
                    let list = arc_weapons.entry(a.id.clone()).or_default();
                    if !list.contains(&w.id) {
                        list.push(w.id.clone());
                    }
                }
            }
        }
        let mut all_mods: BTreeMap<&str, (ModDef, &'static str)> = BTreeMap::new();
        for class in wfsim_engine::data::mods::classes() {
            for m in wfsim_engine::data::mods::load_class(class) {
                all_mods
                    .entry(m.id)
                    .and_modify(|(_, prev_c)| {
                        if matches!(*prev_c, "primary" | "secondary") && !matches!(class, "primary" | "secondary") {
                            *prev_c = class;
                        }
                    })
                    .or_insert((m, class));
            }
        }
        for (_, (m, class)) in all_mods {
            let total = m.effects.len();
            let compat = mod_weapons.get(m.id).cloned().unwrap_or_default();
            let exclusive_ws = if !compat.is_empty() && compat.len() <= 4 {
                compat
            } else {
                Vec::new()
            };
            for (idx, e) in m.effects.iter().enumerate() {
                let Some(tc) = mod_clause_of(m.id, idx, e) else { continue };
                out.push(TriggeredEffectEntry {
                    id: format!("ef:mod:{}#{idx}", m.id),
                    kind: "mod",
                    source_id: m.id.to_string(),
                    source_name: m.name.to_string(),
                    effect_index: idx,
                    effect_total: total,
                    clause: e.describe().into(),
                    trigger: tc.trigger,
                    lifetime: tc.lifetime,
                    duration_seconds: tc.duration_seconds,
                    card_id: tc.card_id,
                    weapons: exclusive_ws.clone(),
                    slots: Vec::new(),
                    tier: None,
                    scope_tag: Some(class.to_string()),
                });
            }
        }

        // 2. Weapon Arcanes (`ef:arc:<id>#<idx>`)
        let mut seen_arc = BTreeSet::new();
        let mut all_arcs = Vec::new();
        for pool in ["primary", "secondary", "melee"] {
            for a in wfsim_engine::data::arcanes::slot_pool(pool) {
                if seen_arc.insert(a.id.as_str()) {
                    all_arcs.push(a);
                }
            }
        }
        all_arcs.sort_by(|a, b| a.id.cmp(&b.id));
        for a in all_arcs {
            let total = a
                .effects()
                .iter()
                .enumerate()
                .filter(|(i, _)| a.describe_effect_at(*i, a.max_rank).is_some())
                .count()
                .max(1);
            let compat = arc_weapons.get(&a.id).cloned().unwrap_or_default();
            let exclusive_ws = if !compat.is_empty() && compat.len() <= 4 {
                compat
            } else {
                Vec::new()
            };
            let arc_scope = if a.equip_traits.iter().any(|t| matches!(*t, "kitgun" | "modular")) {
                "kitgun"
            } else if let Some(c) = a.equip_classes.first() {
                c
            } else if a.seats.len() == 1 {
                a.seats[0]
            } else {
                "weapon"
            };
            for (idx, e) in a.effects().iter().enumerate() {
                let Some(tc) = arc_effect_clause(&a.id, a.max_rank, e) else { continue };
                let clause = a
                    .describe_effect_at(idx, a.max_rank)
                    .unwrap_or_else(|| a.desc_at(a.max_rank));
                out.push(TriggeredEffectEntry {
                    id: format!("ef:arc:{}#{idx}", a.id),
                    kind: "arc",
                    source_id: a.id.clone(),
                    source_name: a.name.clone(),
                    effect_index: idx,
                    effect_total: total,
                    clause: clause.into(),
                    trigger: tc.trigger,
                    lifetime: tc.lifetime,
                    duration_seconds: tc.duration_seconds,
                    card_id: tc.card_id,
                    weapons: exclusive_ws.clone(),
                    slots: Vec::new(),
                    tier: None,
                    scope_tag: Some(arc_scope.to_string()),
                });
            }
        }

        // 3. Incarnon Evolutions (`ef:evo:<id>#<idx>`)
        let mut group_weapons: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for w in weapons().iter().filter(|w| !w.sentinel) {
            group_weapons
                .entry(evo_group(w).to_string())
                .or_default()
                .push(w.id.clone());
        }
        let mut evo_ids: Vec<String> = wfsim_engine::data::files_under("evolutions/")
            .filter_map(|(p, _)| {
                p.strip_prefix("evolutions/")
                    .and_then(|s| s.strip_suffix(".yaml"))
                    .map(str::to_string)
            })
            .collect();
        evo_ids.sort();
        for eid in evo_ids {
            let Some(d) = wfsim_engine::data::evolutions::get(&eid) else { continue };
            let descs = d.describe();
            let total = d.effects().len();
            let ws = group_weapons
                .get(&d.weapon)
                .cloned()
                .unwrap_or_else(|| vec![d.weapon.clone()]);
            for (idx, e) in d.effects().iter().enumerate() {
                let Some(tc) = evo_effect_clause(e) else { continue };
                out.push(TriggeredEffectEntry {
                    id: format!("ef:evo:{}#{idx}", d.id),
                    kind: "evo",
                    source_id: d.id.clone(),
                    source_name: d.name.clone(),
                    effect_index: idx,
                    effect_total: total,
                    clause: descs.get(idx).cloned().unwrap_or_default().into(),
                    trigger: tc.trigger,
                    lifetime: tc.lifetime,
                    duration_seconds: tc.duration_seconds,
                    card_id: tc.card_id,
                    weapons: ws.clone(),
                    slots: Vec::new(),
                    tier: Some(d.tier),
                    scope_tag: None,
                });
            }
        }

        // 4. Warframe Weapon-Buff Arcanes (`ef:wfarc:<id>#0`)
        let mut wfarcs: Vec<_> = wfsim_engine::data::warframes::arcanes().iter().collect();
        wfarcs.sort_by(|a, b| a.id.cmp(&b.id));
        for a in wfarcs {
            let mut slots: Vec<String> = Vec::new();
            let mut first = None;
            for fe in &a.effects {
                if let wfsim_engine::data::warframes::FrameEffect::Arcane(
                    wfsim_engine::data::warframes::ArcaneRule::WeaponBuff {
                        slot,
                        trigger,
                        grant,
                        chance,
                        duration,
                        per_stack,
                    },
                ) = fe
                {
                    if !slots.contains(slot) {
                        slots.push(slot.clone());
                    }
                    if first.is_none() {
                        first = Some((*trigger, *grant, *chance, *duration, per_stack.last().copied().unwrap_or(0.0)));
                    }
                }
            }
            if let Some((trigger, grant, chance, duration, max_val)) = first {
                let life = BuffLifetime::from_clock_and_clear(
                    duration,
                    wfsim_engine::model::ClearedBy::Nothing,
                );
                let dur = (duration < wfsim_engine::model::NO_TIMEOUT).then_some(duration);
                let clause = format!(
                    "{:.0}% chance: {:+.0}% {} for {:.0}s",
                    chance * 100.0,
                    max_val * 100.0,
                    grant.label(),
                    duration,
                );
                out.push(TriggeredEffectEntry {
                    id: format!("ef:wfarc:{}#0", a.id),
                    kind: "wfarc",
                    source_id: a.id.clone(),
                    source_name: a.name.clone(),
                    effect_index: 0,
                    effect_total: 1,
                    clause: clause.into(),
                    trigger: switch_of_trigger(trigger),
                    lifetime: life,
                    duration_seconds: dur,
                    card_id: Some(a.id.clone()),
                    weapons: Vec::new(),
                    slots,
                    tier: None,
                    scope_tag: None,
                });
            }
        }

        // 5. Weapon & Warframe Triggered Passives (`ef:pas:<key>#0`, `ef:pas:<fid>#<idx>`)
        let weapons_with = |pred: fn(&wfsim_engine::data::weapons::WeaponSpec) -> bool| -> Vec<String> {
            weapons()
                .iter()
                .filter(|w| !w.sentinel)
                .filter(|w| {
                    wfsim_engine::data::weapons::forms_of(&w.id)
                        .iter()
                        .filter_map(|f| wfsim_engine::data::weapons::spec(f.weapon_id))
                        .any(pred)
                })
                .map(|w| w.id.clone())
                .collect()
        };
        let frenzy_ws: Vec<String> = weapons()
            .iter()
            .filter(|w| !w.sentinel && has_frenzy(w))
            .map(|w| w.id.clone())
            .collect();
        if !frenzy_ws.is_empty() {
            out.push(TriggeredEffectEntry {
                id: "ef:pas:frenzy#0".into(),
                kind: "pas",
                source_id: "frenzy".into(),
                source_name: "Frenzy".into(),
                effect_index: 0,
                effect_total: 1,
                clause: "On Weak Point Hit: +150% Fire Rate, +100% Ammo Efficiency, +100% Toxin for 3s".into(),
                trigger: "headshot",
                lifetime: BuffLifetime::Timed,
                duration_seconds: Some(3.0),
                card_id: Some("frenzy".into()),
                weapons: frenzy_ws,
                slots: Vec::new(),
                tier: None,
                scope_tag: None,
            });
        }
        let sniper_ws = weapons_with(|s| {
            s.sniper_combo.is_some()
                || s.bespoke.as_deref().is_some_and(|b| b.scoped_combo.is_some())
        });
        if !sniper_ws.is_empty() {
            out.push(TriggeredEffectEntry {
                id: "ef:pas:sniper_combo#0".into(),
                kind: "pas",
                source_id: "sniper_combo".into(),
                source_name: "Shot Combo Counter".into(),
                effect_index: 0,
                effect_total: 1,
                clause: "Scoped hits build the Shot Combo damage multiplier".into(),
                trigger: "hit",
                lifetime: BuffLifetime::Timed,
                duration_seconds: None,
                card_id: Some("sniper_combo".into()),
                weapons: sniper_ws,
                slots: Vec::new(),
                tier: None,
                scope_tag: Some("sniper".into()),
            });
        }
        let pyrana_ws = weapons_with(|s| s.kill_streak_summon.is_some());
        if !pyrana_ws.is_empty() {
            out.push(TriggeredEffectEntry {
                id: "ef:pas:kill_streak_summon#0".into(),
                kind: "pas",
                source_id: "kill_streak_summon".into(),
                source_name: "Ethereal Second Pistol".into(),
                effect_index: 0,
                effect_total: 1,
                clause: "3 rapid kills summon a second spectral pistol (2x Magazine & Fire Rate)".into(),
                trigger: "kill",
                lifetime: BuffLifetime::Timed,
                duration_seconds: Some(12.0),
                card_id: Some(wfsim_engine::model::KillStreakSummonSpec::BUFF_ID.into()),
                weapons: pyrana_ws,
                slots: Vec::new(),
                tier: None,
                scope_tag: None,
            });
        }
        let heavy_status_ws = weapons_with(|s| {
            s.heavy_status.as_deref().is_some_and(|h| h.duration_bonus > 0.0)
        });
        if !heavy_status_ws.is_empty() {
            out.push(TriggeredEffectEntry {
                id: "ef:pas:heavy_status_duration#0".into(),
                kind: "pas",
                source_id: "heavy_status_duration".into(),
                source_name: "Heavy Kill Status Duration".into(),
                effect_index: 0,
                effect_total: 1,
                clause: "Heavy melee kill grants bonus Status Duration".into(),
                trigger: "melee_kill",
                lifetime: BuffLifetime::Timed,
                duration_seconds: None,
                card_id: Some("heavy_status_duration".into()),
                weapons: heavy_status_ws,
                slots: Vec::new(),
                tier: None,
                scope_tag: None,
            });
        }
        out.push(TriggeredEffectEntry {
            id: "ef:pas:valkyr_rage#0".into(),
            kind: "pas",
            source_id: "valkyr_rage".into(),
            source_name: "Valkyr · Rage".into(),
            effect_index: 0,
            effect_total: 1,
            clause: "Melee hits and kills build up to +300% Melee Damage".into(),
            trigger: "hit",
            lifetime: BuffLifetime::Timed,
            duration_seconds: None,
            card_id: Some(wfsim_engine::data::rage::BUFF_ID.into()),
            weapons: Vec::new(),
            slots: vec!["melee".into()],
            tier: None,
            scope_tag: Some("valkyr".into()),
        });

        type PassiveClauseSpec = (
            &'static str,
            &'static str,
            &'static str,
            &'static str,
            BuffLifetime,
            fn(&wfsim_engine::data::weapons::WeaponSpec) -> bool,
        );
        let passive_specs: &[PassiveClauseSpec] = &[
            ("tendrils_passive", "Energy Tendrils", "Kills spawn up to 4 seeking energy tendrils until reload or empty magazine", "kill", BuffLifetime::Magazine, |s| s.tendrils.as_deref().is_some_and(|t| t.max > 0)),
            ("weakpoint_stacks", "Weak Point Stacks", "Weak-point hits build temporary crit/damage stacks", "headshot", BuffLifetime::Timed, |s| s.weakpoint_stacks.is_some()),
            ("spawn_on_kill", "On-Kill Spawn", "Kills spawn temporary seeking projectiles or drones", "kill", BuffLifetime::Timed, |s| s.spawn_on_kill.is_some()),
            ("spore_on_kill", "On-Kill Spore Burst", "Kills burst corrosive/viral spores onto nearby enemies", "kill", BuffLifetime::Instant, |s| s.bespoke.as_deref().is_some_and(|b| b.spore_on_kill.is_some())),
            ("status_frenzy", "Status Frenzy", "Applying statuses builds fire rate and status stacks", "status_applied", BuffLifetime::Timed, |s| s.bespoke.as_deref().is_some_and(|b| b.status_frenzy.is_some())),
            ("vendetta", "Vendetta Magazine Buff", "Kills arm bonus damage/reload on the next magazine", "kill", BuffLifetime::Magazine, |s| s.bespoke.as_deref().is_some_and(|b| b.vendetta.is_some())),
            ("heavy_kill_speed", "Heavy Kill Attack Speed", "Kills grant temporary heavy/melee speed", "kill", BuffLifetime::Timed, |s| s.bespoke.as_deref().is_some_and(|b| b.heavy_kill_speed.is_some())),
            ("slam_capacitor", "Slam Capacitor", "Kills charge bonus slam radius/damage until spent", "kill", BuffLifetime::Magazine, |s| s.bespoke.as_deref().is_some_and(|b| b.slam_capacitor.is_some())),
            ("soul_swarm", "Soul Swarm", "Kills store spectral soul charges until spent", "kill", BuffLifetime::Magazine, |s| s.bespoke.as_deref().is_some_and(|b| b.soul_swarm.is_some())),
            ("free_ammo_on_hit", "On-Hit Ammo Efficiency", "Hits grant temporary ammo efficiency", "hit", BuffLifetime::Timed, |s| s.bespoke.as_deref().is_some_and(|b| b.free_ammo_on_hit.is_some())),
            ("free_ammo_on_headshots", "Headshot Ammo Efficiency", "Headshots grant temporary ammo efficiency", "headshot", BuffLifetime::Timed, |s| s.bespoke.as_deref().is_some_and(|b| b.free_ammo_on_headshots.is_some())),
            ("overdrive_on_weakpoint_kill", "Weak-Point Kill Overdrive", "Weak-point kills trigger temporary overdrive", "headshot_kill", BuffLifetime::Timed, |s| s.bespoke.as_deref().is_some_and(|b| b.overdrive_on_weakpoint_kill.is_some())),
        ];
        for (key, name, clause, trig, life, pred) in passive_specs {
            let ws = weapons_with(*pred);
            if !ws.is_empty() {
                out.push(TriggeredEffectEntry {
                    id: format!("ef:pas:{key}#0"),
                    kind: "pas",
                    source_id: (*key).to_string(),
                    source_name: (*name).to_string(),
                    effect_index: 0,
                    effect_total: 1,
                    clause: (*clause).into(),
                    trigger: trig,
                    lifetime: *life,
                    duration_seconds: None,
                    card_id: None,
                    weapons: ws,
                    slots: Vec::new(),
                    tier: None,
                    scope_tag: None,
                });
            }
        }

        // Per-weapon bespoke stacking buffs (`ef:pas:<weapon_id>#<idx>`),
        // deduplicated across forms of the same roster weapon by `b.id`.
        for w in weapons().iter().filter(|w| !w.sentinel) {
            let mut form_ids = vec![w.id.as_str()];
            for f in wfsim_engine::data::weapons::forms_of(&w.id) {
                if !form_ids.contains(&f.weapon_id) {
                    form_ids.push(f.weapon_id);
                }
            }
            let mut unique_buffs: Vec<wfsim_engine::model::StackingBuff> = Vec::new();
            for fid in form_ids {
                let Some(bespoke) = wfsim_engine::data::weapons::spec(fid).and_then(|s| s.bespoke.as_deref()) else {
                    continue;
                };
                for sb in &bespoke.stacking_buffs {
                    let Some(b) = sb.to_stacking_buff() else { continue };
                    if !unique_buffs.iter().any(|x| x.id == b.id) {
                        unique_buffs.push(b);
                    }
                }
            }
            let total = unique_buffs.len();
            for (idx, b) in unique_buffs.into_iter().enumerate() {
                let ef_id = format!("ef:pas:{}#{idx}", w.id);
                let dur = (b.duration < wfsim_engine::model::NO_TIMEOUT).then_some(b.duration);
                let clause = if matches!(b.grant, wfsim_engine::model::BuffGrant::MeleeRange | wfsim_engine::model::BuffGrant::PunchThrough) {
                    format!("{:+.1} m {} per stack x{}", b.per_stack, b.grant.label(), b.max_stacks)
                } else {
                    format!("{:+.0}% {} per stack x{}", b.per_stack * 100.0, b.grant.label(), b.max_stacks)
                };
                out.push(TriggeredEffectEntry {
                    id: ef_id,
                    kind: "pas",
                    source_id: w.id.clone(),
                    source_name: b.grant.label().to_string(),
                    effect_index: idx,
                    effect_total: total,
                    clause: clause.into(),
                    trigger: switch_of_trigger(b.trigger),
                    lifetime: b.lifetime(),
                    duration_seconds: dur,
                    card_id: Some(b.id.to_string()),
                    weapons: vec![w.id.clone()],
                    slots: Vec::new(),
                    tier: None,
                    scope_tag: None,
                });
            }
        }

        out
    })
}

pub(crate) fn triggered_effects_json() -> &'static Value {
    static MEMO: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    MEMO.get_or_init(|| {
        let arr: Vec<Value> = triggered_effects_catalog()
            .iter()
            .map(|e| {
                let mut obj = json!({
                    "id": e.id,
                    "kind": e.kind,
                    "source_id": e.source_id,
                    "source_name": e.source_name,
                    "effect_index": e.effect_index,
                    "effect_total": e.effect_total,
                    "clause": e.clause,
                    "trigger": e.trigger,
                    "lifetime": e.lifetime.id(),
                });
                let m = obj.as_object_mut().unwrap();
                if let Some(d) = e.duration_seconds {
                    m.insert("duration_seconds".into(), json!(d));
                }
                if let Some(cid) = &e.card_id {
                    m.insert("card_id".into(), json!(cid));
                }
                if !e.weapons.is_empty() {
                    m.insert("weapons".into(), json!(e.weapons));
                }
                if !e.slots.is_empty() {
                    m.insert("slots".into(), json!(e.slots));
                }
                if let Some(tier) = e.tier {
                    m.insert("tier".into(), json!(tier));
                }
                if let Some(tag) = &e.scope_tag {
                    m.insert("scope_tag".into(), json!(tag));
                }
                obj
            })
            .collect();
        json!(arr)
    })
}

fn part_trigger_entries() -> &'static PartTriggerMap {
    static MEMO: std::sync::OnceLock<PartTriggerMap> = std::sync::OnceLock::new();
    MEMO.get_or_init(|| {
        use std::collections::BTreeMap;
        let mut axes: PartTriggerMap = ["mods", "arcanes", "evolutions"]
            .into_iter()
            .map(|a| (a, BTreeMap::new()))
            .collect();
        let mut put = |axis: &str, id: &str, t: &'static str, life: wfsim_engine::data::buff_events::BuffLifetime| {
            axes.get_mut(axis).unwrap().entry(id.to_string()).or_default().insert((t, life));
        };
        for e in triggered_effects_catalog() {
            let axis = match e.kind {
                "mod" => Some("mods"),
                "arc" => Some("arcanes"),
                "evo" => Some("evolutions"),
                _ => None,
            };
            if let Some(ax) = axis {
                put(ax, &e.source_id, e.trigger, e.lifetime);
            }
        }
        for (axis, id, t, life) in declared_triggers() {
            put(axis, &id, t, life);
        }
        axes
    })
}

pub(crate) fn part_triggers() -> &'static Value {
    static MEMO: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    MEMO.get_or_init(|| {
        use std::collections::{BTreeMap, BTreeSet};
        let mut axes: BTreeMap<&str, BTreeMap<&str, BTreeSet<&str>>> = BTreeMap::new();
        for (axis, map) in part_trigger_entries() {
            let out = axes.entry(axis).or_default();
            for (id, pairs) in map {
                out.insert(id.as_str(), pairs.iter().map(|(t, _)| *t).collect());
            }
        }
        json!(axes)
    })
}

pub(crate) fn part_trigger_lifetimes() -> &'static Value {
    static MEMO: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    MEMO.get_or_init(|| {
        use std::collections::{BTreeMap, BTreeSet};
        let mut axes: BTreeMap<&str, BTreeMap<&str, BTreeSet<String>>> = BTreeMap::new();
        for (axis, map) in part_trigger_entries() {
            let out = axes.entry(axis).or_default();
            for (id, pairs) in map {
                out.insert(
                    id.as_str(),
                    pairs.iter().map(|(t, life)| format!("{t}:{}", life.id())).collect(),
                );
            }
        }
        json!(axes)
    })
}

/// EFFECTS THAT WAIT FOR AN EVENT AND DRAW NO CARD, with their trigger and
/// retention class. A field on the effect (`condition: headshot_kill` on the
/// Phenmor's reload) overrides the kind's trigger while keeping its retention.
const EVENT_KINDS: &[(&str, &str, wfsim_engine::data::buff_events::BuffLifetime)] = &[
    ("airborne_kill_trap", "kill", wfsim_engine::data::buff_events::BuffLifetime::Instant),
    ("weakpoint_element_window", "headshot_kill", wfsim_engine::data::buff_events::BuffLifetime::Timed),
    ("weakpoint_kill_energy", "headshot_kill", wfsim_engine::data::buff_events::BuffLifetime::Instant),
    ("disarm_on_hit", "hit", wfsim_engine::data::buff_events::BuffLifetime::Instant),
    ("energy_orb_per_cold", "kill", wfsim_engine::data::buff_events::BuffLifetime::Instant),
    ("conceal_on_three_hits", "hit", wfsim_engine::data::buff_events::BuffLifetime::Timed),
    ("instant_reload_on_kill", "kill", wfsim_engine::data::buff_events::BuffLifetime::Instant),
    ("instant_reload_on_headshot", "headshot", wfsim_engine::data::buff_events::BuffLifetime::Instant),
    ("acid_shells_flat_damage", "kill", wfsim_engine::data::buff_events::BuffLifetime::Instant),
    ("blast_and_stagger_on_kill", "kill", wfsim_engine::data::buff_events::BuffLifetime::Instant),
    ("ground_finisher_explosion_radius", "kill", wfsim_engine::data::buff_events::BuffLifetime::Instant),
    ("strip_on_kill_in_range", "kill", wfsim_engine::data::buff_events::BuffLifetime::Instant),
    ("crit_per_kill", "kill", wfsim_engine::data::buff_events::BuffLifetime::Persistent),
    ("round_restore_on_status_hit", "hit_enemy_with_status", wfsim_engine::data::buff_events::BuffLifetime::Instant),
    ("combo_count_on_status_hit", "hit_enemy_with_status", wfsim_engine::data::buff_events::BuffLifetime::Instant),
    ("magazine_growth_on_empty_reload", "reload_from_empty", wfsim_engine::data::buff_events::BuffLifetime::Persistent),
    ("field_duration_on_empty_reload", "reload_from_empty", wfsim_engine::data::buff_events::BuffLifetime::Magazine),
    ("flat_damage_on_status", "status_applied", wfsim_engine::data::buff_events::BuffLifetime::Instant),
    ("heal_every_status_hits", "status_applied", wfsim_engine::data::buff_events::BuffLifetime::Instant),
    ("petrify_hits", "hit", wfsim_engine::data::buff_events::BuffLifetime::Instant),
    ("discharge_random_status", "hit", wfsim_engine::data::buff_events::BuffLifetime::Instant),
    ("reload_critical_per_step", "reload_complete", wfsim_engine::data::buff_events::BuffLifetime::Magazine),
    ("burst_head_critical", "headshot", wfsim_engine::data::buff_events::BuffLifetime::Magazine),
    ("consecutive_hit_damage", "hit", wfsim_engine::data::buff_events::BuffLifetime::Timed),
];

/// Every `(axis, id, trigger, lifetime)` a part's DATA states: a `trigger:` or
/// `condition:` naming a word of `buff_events::ALL`, or an [`EVENT_KINDS`] kind.
fn declared_triggers() -> Vec<(&'static str, String, &'static str, wfsim_engine::data::buff_events::BuffLifetime)> {
    use serde_norway::Value as Y;
    use wfsim_engine::data::buff_events::BuffLifetime;
    let word = |w: &str| wfsim_engine::data::buff_events::ALL.iter().map(|(id, _)| *id).find(|id| *id == w);
    let mut out = Vec::new();
    for (axis, dir) in [("mods", "mods/"), ("arcanes", "arcanes/"), ("evolutions", "evolutions/")] {
        for (_, text) in wfsim_engine::data::files_under(dir) {
            let Ok(doc) = serde_norway::from_str::<Y>(text) else { continue };
            let Some(id) = doc.get("id").and_then(Y::as_str) else { continue };
            let mut stack: Vec<&Y> = doc.get("effects").into_iter().collect();
            while let Some(v) = stack.pop() {
                match v {
                    Y::Mapping(m) => {
                        let field = |k: &str| m.get(k).and_then(Y::as_str);
                        let named = field("trigger").and_then(|t| {
                            word(t).or_else(|| wfsim_engine::model::BuffTrigger::from_id(t)
                                .map(wfsim_engine::data::buff_events::switch_of_trigger)
                                .and_then(word))
                        }).or_else(|| field("condition").and_then(word));
                        let kind_entry = field("kind").and_then(|k| {
                            EVENT_KINDS.iter().find(|(x, _, _)| *x == k).map(|(_, t, life)| (*t, *life))
                        });
                        if let Some((kt, kl)) = kind_entry {
                            out.push((axis, id.to_string(), named.unwrap_or(kt), kl));
                        } else if let Some(t) = named {
                            let life = if m.get("duration").is_some() || m.get("duration_seconds").is_some() {
                                BuffLifetime::Timed
                            } else if field("kind") == Some("stacking_buff") {
                                if field("trigger") == Some("full_burst") && field("grants") == Some("base_damage") {
                                    BuffLifetime::Magazine
                                } else {
                                    BuffLifetime::from_clock_and_clear(
                                        wfsim_engine::model::NO_TIMEOUT,
                                        wfsim_engine::model::ClearedBy::from_id(field("cleared_by")),
                                    )
                                }
                            } else if field("grants") == Some("magazine_refill")
                                || matches!(field("kind"), Some("proc_burst" | "reload_speed_bonus" | "unmodelled"))
                            {
                                BuffLifetime::Instant
                            } else {
                                BuffLifetime::Magazine
                            };
                            out.push((axis, id.to_string(), t, life));
                        }
                        stack.extend(m.values());
                    }
                    Y::Sequence(s) => stack.extend(s.iter()),
                    _ => {}
                }
            }
        }
    }
    out
}

// The build's resolved arcane fx (buff specs are policy-independent in shape);
// used for buff enumeration. `none` when the weapon can't equip arcanes.
/// THE WEAPON AN ARCANE READS: the Incarnon form where there is one, since an
/// arcane meets the weapon through its TRAITS and those are the spec's — no
/// evolution moves them. One construction for `simulate` and the optimizer.
pub(crate) fn arcane_base(info: &WeaponInfo) -> WeaponBase {
    WeaponBase::from_data(crate::registry::incarnon_id(info).unwrap_or(&info.id), true, &[])
}

pub(crate) fn arcane_fx_for(
    v: &Value,
    info: &WeaponInfo,
    base: &WeaponBase,
    policy: StackPolicy,
) -> wfsim_engine::data::arcanes::ArcaneFx {
    arcane_fx_for_denied(v, info, base, policy, &[])
}

pub(crate) fn arcane_fx_for_denied(
    v: &Value,
    info: &WeaponInfo,
    base: &WeaponBase,
    policy: StackPolicy,
    denied: &[String],
) -> wfsim_engine::data::arcanes::ArcaneFx {
    if !info.uses_arcane {
        return wfsim_engine::data::arcanes::ArcaneFx::none();
    }
    // The same player the sim and the optimizer fight as: an arcane that
    // scales off Warframe armor or energy reads it from here.
    let tenno = tenno_from(v, info);
    let parts: Vec<wfsim_engine::data::arcanes::ArcaneFx> = arcane_choices(v, info)
        .into_iter()
        .filter_map(|(pool, aid, rank)| {
            // POOL-scoped: an arcane from another pool is not equippable in
            // that slot, so it resolves to nothing rather than being applied.
            let def = wfsim_engine::data::arcanes::for_slot(&pool, &aid)?;
            let rank = rank.unwrap_or(def.max_rank).min(def.max_rank);
            if denied.is_empty() {
                return Some(def.fx(rank, policy, base.traits, &tenno));
            }
            Some(def.fx_filtered(rank, policy, base.traits, &tenno, |idx, e| {
                let Some(tc) = wfsim_engine::data::buff_events::arc_effect_clause(&def.id, def.max_rank, e) else {
                    return true;
                };
                let ef_id = format!("ef:arc:{}#{idx}", def.id);
                !wfsim_engine::data::buff_events::is_effect_denied(
                    denied,
                    &ef_id,
                    Some(tc.trigger),
                    tc.lifetime,
                )
            }))
        })
        .collect();
    // Two arcanes are one effect set — see `ArcaneFx::merged`.
    wfsim_engine::data::arcanes::ArcaneFx::merged(&parts)
}

/// An arcane by id, in ANY pool this weapon seats. The optimizer's scope is a
/// flat list of ids rather than one per slot, so it asks this question
/// instead of "is it in THE pool" — an Arch-Gun's scope legitimately mixes
/// Primary and Secondary arcanes.
pub(crate) fn arcane_in_pools(
    info: &WeaponInfo,
    id: &str,
) -> Option<&'static wfsim_engine::data::arcanes::ArcaneDef> {
    info.arcane_pools
        .iter()
        .find_map(|p| wfsim_engine::data::arcanes::for_slot(p, id))
}

/// The arcane a scope mark names in `pool`, and the rank it names: `<id>` is
/// max rank, `<id>@<rank>` a lower one (the mods' [`RANK_MARK`] spelling).
///
/// [`RANK_MARK`]: wfsim_engine::data::mods::RANK_MARK
pub(crate) fn arcane_at_rank(
    pool: &str,
    mark: &str,
) -> Option<(&'static wfsim_engine::data::arcanes::ArcaneDef, u32)> {
    let (id, rank) = wfsim_engine::data::mods::split_rank(mark);
    let d = wfsim_engine::data::arcanes::for_slot(pool, id)?;
    match rank {
        None => Some((d, d.max_rank)),
        Some(r) if r < d.max_rank => Some((d, r)),
        Some(_) => None,
    }
}

/// The arcane chosen for each of the weapon's pools: `(pool, id, rank)`.
///
/// ONE wire shape — a LIST, one entry per pool, in the weapon's pool order:
///
/// ```text
/// "arcane": ["primary_deadhead", "secondary_merciless"]
/// "arcane_rank": [5, 5]
/// ```
///
/// A build saved before a weapon could seat two held a bare value under a
/// pre-data short name ("deadhead"). Both are rewritten ONCE, in the client's
/// storage (`migrateArcaneShape`), so nothing here has to know there was ever
/// another shape — the alternative is two ways of saying the same thing, kept
/// alive forever by the code that reads both.
///
/// Entries past the weapon's pool count are dropped: what a weapon can seat is
/// the weapon's business, not the caller's.
pub(crate) fn arcane_choices(v: &Value, info: &WeaponInfo) -> Vec<(String, String, Option<u32>)> {
    let ids: Vec<String> = v
        .get("arcane")
        .and_then(|x| x.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str()).map(String::from).collect())
        .unwrap_or_default();
    let ranks: Vec<Option<u32>> = v
        .get("arcane_rank")
        .and_then(|x| x.as_array())
        .map(|a| a.iter().map(|x| x.as_u64().map(|n| n as u32)).collect())
        .unwrap_or_default();
    info.arcane_pools
        .iter()
        .enumerate()
        .filter_map(|(i, pool)| {
            let id = ids.get(i)?;
            (id != "none").then(|| (pool.clone(), id.clone(), ranks.get(i).copied().flatten()))
        })
        .collect()
}

// ---- per-buff configured policy ----------------------------------------
//
// The Sim panel's section 2: `buffs: { "<id>": { stacks, locked } }`. Present
// ⇒ the sim runs Emergent and each buff carries its own initial stacks + lock;
// absent ⇒ the legacy `assume_max`/`frenzy` knobs apply (byte-for-byte).
pub(crate) type BuffCfg = std::collections::HashMap<String, (u32, bool)>;

pub(crate) fn parse_buff_config(v: &Value) -> Option<BuffCfg> {
    let obj = v.get("buffs")?.as_object()?;
    let mut m = BuffCfg::new();
    for (id, cfg) in obj {
        let stacks = cfg.get("stacks").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
        let locked = cfg.get("locked").and_then(|x| x.as_bool()).unwrap_or(false);
        m.insert(id.clone(), (stacks, locked));
    }
    Some(m)
}

/// Frenzy config → (passive active?, the buff-lock vector for a single form).
/// Locked = Permanent (100% uptime); unlocked+stacks = seed once then natural;
/// unlocked+0 = pure natural (no t=0 seed). The passive is always "present".
pub(crate) fn frenzy_apply(cfg: Option<&(u32, bool)>) -> (bool, Vec<BuffLock>) {
    match cfg {
        Some(&(_, true)) => (true, vec![BuffLock::permanent(LockedBuff::Frenzy)]),
        Some(&(stacks, false)) if stacks > 0 => {
            (true, vec![BuffLock::initial(LockedBuff::Frenzy, stacks)])
        }
        Some(&(_, false)) => (true, Vec::new()),
        None => (true, Vec::new()),
    }
}

/// The Frenzy lock mode for the incarnon cycle (baked at construction).
/// UNCONFIGURED IS EARNED, as on the page's card: a ruler sends no buff map, and
/// a Permanent default scored every Dual Toxocyst row above the page's own run.
pub(crate) fn frenzy_lock_mode(cfg: Option<&(u32, bool)>) -> LockMode {
    match cfg {
        Some(&(_, true)) => LockMode::Permanent,
        Some(&(stacks, false)) => LockMode::Initial(stacks),
        None => LockMode::Initial(0),
    }
}

// The per-buff config application lives in the engine (shared with the
// optimizer); `BuffCfg` is its `BuffConfig`.

#[cfg(test)]
mod frenzy_default_tests {
    use super::*;

    /// A RULER SENDS NO BUFF MAP, THE PAGE SENDS THE CARD'S DEFAULT, and the two
    /// must be one fight — or the board ranks above what its own page reproduces.
    #[test]
    fn unconfigured_frenzy_is_the_cards_default() {
        assert_eq!(frenzy_lock_mode(None), frenzy_lock_mode(Some(&(0, false))));
        assert_eq!(frenzy_apply(None), frenzy_apply(Some(&(0, false))));
    }
}

#[cfg(test)]
mod arcane_slot_tests {
    use super::*;
    use crate::registry::weapon;

    /// An Arch-Gun seats TWO arcanes, one from each pool — "Archguns possess
    /// two Arcane Enhancement slots to equip one Primary Arcane and one
    /// Secondary Arcane" (wiki Arch-Gun) — and it is neither a Primary nor a
    /// Secondary weapon itself.
    #[test]
    fn an_archgun_seats_one_arcane_from_each_pool() {
        let lark = weapon("larkspur_prime");
        assert_eq!(lark.slot, "archgun", "its own equipment slot");
        assert_eq!(lark.arcane_pools, vec!["primary", "secondary"]);

        // Every other weapon still seats exactly one, named after its slot.
        assert_eq!(weapon("torid").arcane_pools, vec!["primary"]);
        assert_eq!(weapon("laetum").arcane_pools, vec!["secondary"]);
        // And a sentinel weapon seats none.
        assert!(weapon("verglas_prime").arcane_pools.is_empty());
    }

    /// Both chosen arcanes reach the sim, folded into one effect set. The
    /// pools are ORDERED, so entry i is the arcane for pool i and an id from
    /// the wrong pool resolves to nothing rather than being applied anyway.
    #[test]
    fn both_arcanes_apply_and_the_pools_stay_ordered() {
        let lark = weapon("larkspur_prime");
        let base = WeaponBase::from_data("larkspur_prime", true, &[]);
        let fx = |v: Value| arcane_fx_for(&v, lark, &base, StackPolicy::AssumedMax);

        let one = fx(json!({ "arcane": ["primary_deadhead"] }));
        let two = fx(json!({ "arcane": ["primary_deadhead", "cascadia_overcharge"] }));
        assert!(!one.id.is_empty(), "the primary alone resolves");
        assert!(two.id.contains('+'), "two folded: {}", two.id);
        assert!(
            two.crit_chance_relative > one.crit_chance_relative,
            "the secondary's crit chance joined: {} vs {}",
            two.crit_chance_relative,
            one.crit_chance_relative
        );

        // SWAPPED: each id is now in the other's slot, so neither is
        // equippable and nothing applies.
        let swapped = fx(json!({ "arcane": ["cascadia_overcharge", "primary_deadhead"] }));
        assert!(swapped.id.is_empty(), "wrong pool, wrong slot: {}", swapped.id);
    }

    #[test]
    fn cortege_keeps_irradiate_when_a_primary_arcane_is_equipped() {
        let info = weapon("cortege");
        let base = WeaponBase::from_data("cortege", true, &[]);
        for request in [
            json!({ "arcane": ["none", "secondary_irradiate"] }),
            json!({ "arcane": ["primary_merciless", "secondary_irradiate"] }),
        ] {
            let fx = arcane_fx_for(&request, info, &base, StackPolicy::AssumedMax);
            assert_eq!(
                (fx.echo_share, fx.echo_radius_m, fx.echo_needs_radiation_stacks),
                (1.8, 7.0, 10),
            );
        }
    }

    /// ONE wire shape: a list, one entry per pool. A bare value is not a
    /// second spelling the server understands — the client rewrites storage
    /// to the list shape once, so nothing here reads two formats.
    #[test]
    fn the_wire_shape_is_a_list_and_only_a_list() {
        let torid = weapon("torid");
        let base = WeaponBase::from_data("torid", true, &[]);
        let fx = |v: Value| arcane_fx_for(&v, torid, &base, StackPolicy::AssumedMax);

        let listed = fx(json!({ "arcane": ["primary_deadhead"], "arcane_rank": [5] }));
        assert_eq!(listed.id, "primary_deadhead");
        assert!(listed.headshot_multiplier_bonus > 0.0);

        // A bare value is not a shape: it resolves to nothing rather than
        // being quietly accepted as a second way to say the same thing.
        assert!(fx(json!({ "arcane": "primary_deadhead" })).id.is_empty());

        // A weapon with one pool ignores a second entry: what it can seat is
        // the weapon's business, not the caller's.
        let extra = fx(json!({ "arcane": ["primary_deadhead", "cascadia_overcharge"] }));
        assert_eq!(extra.id, "primary_deadhead");
    }
}

/// EVERY BUFF CARD MUST HAVE A SIM ARM, AND EVERY SIM BUFF MUST HAVE A CARD.
///
/// `enumerate_buffs` (what is drawn) and `FightParams::buff_roster` (what the
/// fight runs) are two independent enumerations over the same data — one
/// matches `ModEffect` arms, the other reads resolved fields — so nothing but
/// a check makes them the same list. Both failure directions are silent on
/// screen: a card with no arm is a control that moves no number, and an armed
/// buff with no card cannot be configured or seen on the replay.
///
/// Written derived rather than listed (memory: derive triggers, don't list
/// them). It walks the whole roster and the whole mod pool, so a weapon, mod
/// or effect added later is covered without anyone remembering to come back.
#[cfg(test)]
mod card_and_sim_agree {
    use super::*;
    use crate::registry::weapon;
    use wfsim_engine::fight::FightParams;
    use wfsim_engine::build::loadout::resolve;
    use wfsim_engine::model::WeaponBase;
    use wfsim_engine::model::StackPolicy;

    /// Buffs the params do not own. `frenzy` is a weapon passive the api
    /// applies (`frenzy_apply`) rather than a field of the build; `arcane:*`
    /// ids come from the arcane and are checked by their own test below.
    fn theirs(id: &str) -> bool {
        id == "frenzy" || id.starts_with("arcane:")
    }

    fn roster_of(weapon: &str, refs: &[&ModDef]) -> Vec<String> {
        let base = WeaponBase::from_data(weapon, false, &[]);
        // EMERGENT, because that is the policy the fight runs under: a buff
        // rostered only at AssumedMax would be a card for a number the sim
        // never earns.
        let p = resolve(&base, refs, StackPolicy::Emergent);
        let params = FightParams::from_panel(
            &p,
            &wfsim_engine::arena::Arena::training(30.0),
            &wfsim_engine::data::arcanes::ArcaneFx::none(),
        );
        params.buff_roster().into_iter().map(|b| b.id).collect()
    }

    #[test]
    fn every_mod_that_draws_a_card_arms_the_sim() {
        let tenno = wfsim_engine::data::tenno::default_tenno().clone();
        let none = wfsim_engine::data::arcanes::ArcaneFx::none();
        let mut pairs = 0;
        for w in wfsim_engine::data::weapons::roster() {
            let info = weapon(&w.id);
            // A sentinel resolves BaseOnly: no conditional ever fires, so
            // `enumerate_buffs` returns nothing by design.
            if info.sentinel {
                continue;
            }
            for m in wfsim_engine::data::mods::pool_for_build(&w.id, &[]) {
                let refs = vec![&m];
                let cards: Vec<String> = enumerate_buffs(&refs, &refs, &none, info, &tenno)
                    .into_iter()
                    .map(|b| b.id)
                    .collect();
                let roster = roster_of(&w.id, &refs);
                pairs += 1;
                for c in cards.iter().filter(|c| !theirs(c)) {
                    assert!(
                        roster.contains(c),
                        "{}+{} draws a card `{c}` the sim never rosters: a control that moves no number",
                        w.id, m.id
                    );
                }
                for r in roster.iter().filter(|r| !theirs(r)) {
                    assert!(
                        cards.contains(r),
                        "{}+{} arms `{r}` in the sim with no card: unconfigurable, and absent from the replay",
                        w.id, m.id
                    );
                }
            }
        }
        assert!(pairs > 500, "the walk collapsed: only {pairs} weapon-mod pairs");
    }

    /// The same rule for ARCANES, whose cards come from a third enumeration.
    #[test]
    fn every_arcane_that_draws_a_card_arms_the_sim() {
        let tenno = wfsim_engine::data::tenno::default_tenno().clone();
        let mut seen = 0;
        for w in wfsim_engine::data::weapons::roster() {
            let info = weapon(&w.id);
            if info.sentinel {
                continue;
            }
            let base = WeaponBase::from_data(&info.id, true, &[]);
            for a in info
                .arcane_pools
                .iter()
                .flat_map(|p| wfsim_engine::data::arcanes::pool_for_weapon(&info.id, p))
            {
                let fx = a.fx(a.max_rank, StackPolicy::Emergent, base.traits, &tenno);
                let cards: Vec<String> = enumerate_buffs(&[], &[], &fx, info, &tenno)
                    .into_iter()
                    .map(|b| b.id)
                    .filter(|id| id.starts_with("arcane:"))
                    .collect();
                let params = FightParams::from_panel(
                    &resolve(&base, &[], StackPolicy::Emergent),
                    &wfsim_engine::arena::Arena::training(30.0),
                    &fx,
                );
                // A `tenno_scaled` arcane ARMS THE SIM AND DRAWS NO CARD, on
                // purpose: its value is a Warframe STAT
                // rather than a stack anybody earns, so a "0/1" knob for it
                // would invite switching off a number the frame simply has. Its
                // control is the Tenno block. So it is excluded from this
                // direction of the check rather than being a violation of it.
                //
                // IT ONLY SURFACED WHEN THE NEUTRAL FRAME GOT REAL STATS. While the default Tenno had 0 armor and
                // 0 energy, every passive arcane scaled to nothing and armed
                // nothing, so the two sides agreed by both being empty.
                let passive: Vec<String> = a
                    .fx(a.max_rank, StackPolicy::Emergent, base.traits, &tenno)
                    .buffs
                    .iter()
                    .filter(|b| b.trigger == wfsim_engine::model::ArcTrigger::Passive)
                    .map(|b| {
                        format!(
                            "arcane:{}",
                            if b.owner.is_empty() { a.id.clone() } else { b.owner.clone() }
                        )
                    })
                    .collect();
                let roster: Vec<String> = params
                    .buff_roster()
                    .into_iter()
                    .map(|b| b.id)
                    .filter(|id| id.starts_with("arcane:"))
                    .filter(|id| !passive.contains(id))
                    .collect();
                seen += 1;
                for c in &cards {
                    assert!(
                        roster.contains(c),
                        "{} on {} draws `{c}` with no sim arm",
                        a.id, w.id
                    );
                }
                for r in &roster {
                    assert!(
                        cards.contains(r),
                        "{} on {} arms `{r}` with no card",
                        a.id, w.id
                    );
                }
            }
        }
        assert!(seen > 50, "the walk collapsed: only {seen} weapon-arcane pairs");
    }
}

#[cfg(test)]
mod buff_event_cards {
    use super::*;
    use crate::registry::{evo_group, weapons};
    use crate::simulate::simulate_json;

    /// EVERY BUFF CARD SAYS WHAT TRIGGERS IT. The page greys a card
    /// whose events a scenario denies and the RUN drops the buff by the same
    /// tables, so a card resolving to NO trigger would be greyed by nothing and
    /// denied by nothing — indistinguishable from outside. An EMPTY list is a
    /// different claim and is allowed; what is asserted is that the id
    /// RESOLVED. Swept over the whole roster, which is where all three
    /// sources of a card live.
    #[test]
    fn every_buff_card_says_what_triggers_it() {
        let tenno = wfsim_engine::data::tenno::default_tenno().clone();
        let mut checked = 0usize;
        let mut orphans: Vec<String> = Vec::new();
        for info in weapons() {
            let pool = wfsim_engine::data::mods::pool_for_weapon(&info.id);
            let refs: Vec<&ModDef> = pool.iter().collect();
            let base = WeaponBase::from_data(&info.id, true, &[]);
            // ONE ARCANE AT A TIME: a card is keyed by its own arcane.
            let mut fxs = vec![wfsim_engine::data::arcanes::ArcaneFx::none()];
            for pool_id in &info.arcane_pools {
                for def in wfsim_engine::data::arcanes::slot_pool(pool_id) {
                    fxs.push(def.fx(def.max_rank, StackPolicy::Emergent, base.traits, &tenno));
                }
            }
            for fx in &fxs {
                for b in enumerate_buffs(&refs, &[], fx, info, &tenno) {
                    checked += 1;
                    if card_trigger(&b.id, &refs, fx).is_none() {
                        orphans.push(format!("{} on {}", b.id, info.id));
                    }
                }
            }
            // …AND THE EVOLUTIONS, whose cards never touch the mod pool.
            let group = evo_group(info);
            let evo_ids: Vec<String> = (1..=wfsim_engine::data::evolutions::tier_count(group))
                .flat_map(|t| wfsim_engine::data::evolutions::options(group, t))
                .map(|d| d.id.clone())
                .collect();
            for b in evo_buffs(&evo_ids) {
                checked += 1;
                if card_trigger(&b.id, &[], &wfsim_engine::data::arcanes::ArcaneFx::none())
                    .is_none()
                {
                    orphans.push(format!("{} on {}", b.id, info.id));
                }
            }
        }
        assert!(checked > 200, "the sweep found almost no cards: {checked}");
        orphans.sort();
        orphans.dedup();
        assert!(
            orphans.is_empty(),
            "these cards resolve to no trigger — add them to \
             `engine::buff_events::of_builtin`, or give the data a trigger:\n  {}",
            orphans.join("\n  ")
        );
    }

    /// …AND THE ONE ID THAT ANSWERS TWICE. `condition_overload` is a card on a
    /// pistol carrying Galvanized Strike and a card on a melee carrying the
    /// original, and the page has to grey the first under a kill-less fight
    /// and never grey the second — which is exactly what the run does.
    #[test]
    fn condition_overloads_card_says_what_that_weapons_mod_says() {
        let of = |weapon: &str| {
            let pool = wfsim_engine::data::mods::pool_for_weapon(weapon);
            let refs: Vec<&ModDef> = pool.iter().collect();
            card_trigger(
                "condition_overload",
                &refs,
                &wfsim_engine::data::arcanes::ArcaneFx::none(),
            )
        };
        assert_eq!(of("lex_prime"), Some(Some("kill")), "Galvanized Strike earns it on a kill");
        assert_eq!(of("magistar"), Some(None), "melee's Condition Overload earns it by nothing");
    }

    #[test]
    fn melee_condition_overload_card_opens_full_and_permanent_while_galvanized_opens_at_zero() {
        let card_for = |weapon: &str, mod_id: &str| {
            let info = weapons().iter().find(|w| w.id == weapon).expect("weapon");
            let pool = wfsim_engine::data::mods::pool_for_weapon(weapon);
            let m = pool.iter().find(|m| m.id == mod_id).expect("mod");
            let refs = [m];
            let tenno = wfsim_engine::data::tenno::default_tenno();
            let none = wfsim_engine::data::arcanes::ArcaneFx::none();
            enumerate_buffs(&refs, &refs, &none, info, tenno)
                .into_iter()
                .find(|b| b.id == "condition_overload")
                .expect("condition_overload buff card")
        };
        let melee = card_for("magistar", "condition_overload");
        assert_eq!(melee.default_stacks, 1);
        assert_eq!(melee.max_stacks, 1);
        assert!(melee.permanent);
        assert!(!melee.default_locked);
        assert_eq!(melee.trigger, None);

        let gun = card_for("lex_prime", "galvanized_shot");
        assert_eq!(gun.default_stacks, 0);
        assert_eq!(gun.max_stacks, 3);
        assert!(!gun.permanent);
        assert!(!gun.default_locked);
        assert_eq!(gun.trigger, Some("kill"));
    }

    /// ONE CARD, ONE ANSWER: an arcane's specs must all want the same thing.
    ///
    /// A card is one per ARCANE — Primary Frostbite's crit damage and multishot
    /// come off the same Cold proc and are one count by construction — so its
    /// events are read off one spec. An arcane whose parts wanted DIFFERENT
    /// things would break that: the run drops each part on its own trigger,
    /// while the card can only be greyed or not, so half of it would keep
    /// working under a badge saying it does not.
    ///
    /// No arcane is shaped that way today. This is what makes that a fact
    /// rather than a coincidence — and the fix, when it fails, is a second card
    /// rather than a wider event list, because a wider list would grey a card
    /// whose other half still fires.
    #[test]
    fn an_arcanes_buffs_all_want_the_same_thing() {
        let tenno = wfsim_engine::data::tenno::default_tenno().clone();
        let mut split: Vec<String> = Vec::new();
        for info in weapons() {
            let base = WeaponBase::from_data(&info.id, true, &[]);
            for pool_id in &info.arcane_pools {
                for def in wfsim_engine::data::arcanes::slot_pool(pool_id) {
                    let fx = def.fx(def.max_rank, StackPolicy::Emergent, base.traits, &tenno);
                    let mut by_owner: std::collections::BTreeMap<&str, Vec<_>> = Default::default();
                    for b in &fx.buffs {
                        let owner = if b.owner.is_empty() { fx.id.as_str() } else { &b.owner };
                        by_owner.entry(owner).or_default().push(b.trigger);
                    }
                    for (arcane_id, trigs) in by_owner {
                        if trigs.windows(2).any(|w| w[0] != w[1]) {
                            split.push(format!("{arcane_id}: {trigs:?}"));
                        }
                    }
                }
            }
        }
        split.sort();
        split.dedup();
        assert!(
            split.is_empty(),
            "these arcanes grant buffs on different triggers under one card —              give each trigger its own card:
  {}",
            split.join("
  ")
        );
    }

    /// A DENIED TRIGGER REACHES THE NUMBER, through the ONE parse the simulator
    /// and the optimizer share. Asserted end to end, because "the field parsed"
    /// and "the run obeyed it" are the two halves that keep coming apart here.
    /// A NAME THE SERVER DOES NOT KNOW CHANGES NOTHING: this list travels in
    /// share links, so a newer vocabulary stays openable.
    #[test]
    fn denying_a_trigger_moves_the_number() {
        let fight = |off: Value| {
            simulate_json(&json!({
                "weapon": "laetum",
                "mode": "base",
                // AN ON-KILL BUILD, so the class under test is most of it, on a
                // target a shot does not always kill: one that dies to any hit
                // dies once a shot whatever the build earned (M119).
                "mods": ["galvanized_diffusion", "galvanized_shot", "primed_pistol_gambit"],
                "arcane": ["secondary_merciless"],
                "enemy": "crewman", "level": 60, "steel_path": false,
                "duration": 30, "runs": 12, "seed": 7, "metric": "kpm",
                "headshot_pct": 100, "aiming": true, "infinite_ammo": true,
                // The map PRESENT means the emergent sim, the path a player is
                // on; empty means every card at its default.
                "buffs": {},
                "buff_triggers_off": off,
            }))
        };
        let score = |v: &Value| v.get("score").and_then(Value::as_f64).unwrap_or(-1.0);

        let open = fight(json!([]));
        assert!(score(&open) > 0.0, "the control fight did not run: {open}");

        // …AND IT KILLED ENOUGH TO EARN THEM: a target that never dies denies
        // on-kill buffs by itself, and this would pass on an engine that
        // ignored the switch.
        let no_kills = fight(json!(["kill"]));
        assert!(
            score(&no_kills) > 0.0 && score(&no_kills) < score(&open) * 0.95,
            "denying kills moved the number by less than 5%, so either the switch              is ignored or this fight earns no kills to deny: {} vs {}",
            score(&no_kills),
            score(&open)
        );

        let unknown = fight(json!(["a_class_this_build_never_heard_of"]));
        assert_eq!(
            score(&unknown),
            score(&open),
            "an unknown trigger must be dropped, not obeyed and not refused"
        );
    }
}

#[cfg(test)]
mod secondary_outburst {
    use crate::panel::panel_json;
    use crate::simulate::simulate_json;
    use serde_json::{json, Value};

    fn req(extra: Value) -> Value {
        let mut v = json!({
            "weapon": "lex_prime", "mods": [],
            "enemy": "corrupted_heavy_gunner", "level": 100,
            "runs": 20, "seed": 7, "duration": 10,
        });
        for (k, x) in extra.as_object().expect("a mapping") {
            v[k] = x.clone();
        }
        v
    }

    fn crit_rate(v: Value) -> f64 {
        let r = simulate_json(&v);
        assert!(r.get("error").is_none(), "{r}");
        r["crit_rate"].as_f64().expect("a crit rate")
    }

    /// THE COUNT IS THE CARD'S: a card left at its default pays nothing, which
    /// is what every ruler runs, and a count set on it is held for the whole
    /// fight up to the 13x no melee exceeds.
    #[test]
    fn outburst_pays_the_combo_the_card_is_set_to_and_nothing_unset() {
        let worn = json!({"arcane": ["secondary_outburst"]});
        let card = panel_json(&req(worn.clone()))["buffs"]
            .as_array()
            .and_then(|a| a.iter().find(|b| b["id"] == "arcane:secondary_outburst").cloned())
            .expect("the arcane has a card");
        assert_eq!((card["max_stacks"].as_u64(), card["default_stacks"].as_u64()), (Some(13), Some(0)));

        let bare = crit_rate(req(json!({})));
        assert_eq!(crit_rate(req(worn)), bare, "an unset card must pay nothing");

        let set = |n: u32| {
            crit_rate(req(json!({
                "arcane": ["secondary_outburst"],
                "buffs": {"arcane:secondary_outburst": {"stacks": n, "locked": false}},
            })))
        };
        let (six, thirteen) = (set(6), set(13));
        assert!(bare < six && six < thirteen, "{bare} -> {six} -> {thirteen}");
        assert_eq!(set(20), thirteen, "13x is the cap");
    }
}

#[cfg(test)]
mod melee_combo_scenario {
    use serde_json::json;

    #[test]
    fn melee_combo_is_settable_without_mods_and_moves_the_shared_fight() {
        let request = json!({"weapon":"nikana_prime", "mods":[], "mode":"heavy",
            "duration":10, "runs":4, "seed":7});
        let panel = crate::panel::panel_json(&request);
        let card = panel["buffs"].as_array().unwrap().iter().find(|b| b["id"] == "melee_combo").unwrap();
        assert_eq!(card["default_stacks"], 0);
        assert_eq!(card["default_locked"], false);
        assert!(card["trigger"].is_null(), "buff trigger switches do not disable the counter");
        let damage = |points: u32, held: bool| {
            let mut v = request.clone();
            v["buffs"] = json!({"melee_combo":{"stacks":points,"locked":held}});
            let r = crate::simulate::simulate_json(&v);
            assert!(r.get("error").is_none(), "{r}");
            r["dps"].as_f64().unwrap()
        };
        let (cold, opening, held) = (damage(0, false), damage(220, false), damage(220, true));
        assert!(cold < opening && opening < held, "{cold} < {opening} < {held}");
        let mut gun = request;
        gun["weapon"] = json!("braton");
        gun["mode"] = json!("base");
        assert!(!crate::panel::panel_json(&gun)["buffs"].as_array().unwrap().iter().any(|b| b["id"] == "melee_combo"));
    }
}

#[cfg(test)]
mod part_trigger_tests {
    fn of(axis: &str, id: &str) -> Vec<String> {
        super::part_triggers()[axis][id].as_array()
            .map(|a| a.iter().map(|x| x.as_str().unwrap().to_string()).collect())
            .unwrap_or_default()
    }

    /// A WEAK-POINT KILL IS NOT A KILL, on a part as in a fight: refusing one
    /// must leave the other's cards standing, so each is answered on its own.
    #[test]
    fn each_part_names_its_own_trigger() {
        assert_eq!(of("arcanes", "primary_deadhead"), ["headshot_kill"]);
        assert_eq!(of("arcanes", "primary_merciless"), ["kill"]);
        assert_eq!(of("arcanes", "primary_crux"), ["weakpoint_hit"]);
        // Held behind AIMING, and still a weak-point hit.
        assert_eq!(of("mods", "argon_scope"), ["headshot"]);
        assert_eq!(of("mods", "galvanized_scope"), ["headshot", "headshot_kill"]);
        // No card at all: an instant reload. The Phenmor's copy states a
        // KILL, which overrides what its kind fires on for the Furis.
        assert_eq!(of("evolutions", "lato_exact_penance"), ["kill"]);
        assert_eq!(of("evolutions", "furis_executioners_fortune"), ["headshot"]);
        assert_eq!(of("evolutions", "phenmor_executioners_fortune"), ["headshot_kill"]);
        assert!(super::part_triggers()["mods"].get("serration").is_none());
    }

    #[test]
    fn part_trigger_lifetimes_distinguish_timed_magazine_persistent_and_instant() {
        let scoped = |axis: &str, id: &str| -> Vec<String> {
            super::part_trigger_lifetimes()[axis][id]
                .as_array()
                .map(|a| a.iter().map(|x| x.as_str().unwrap().to_string()).collect())
                .unwrap_or_default()
        };
        assert_eq!(scoped("mods", "critical_mutation"), ["kill:persistent"]);
        assert_eq!(scoped("mods", "galvanized_diffusion"), ["kill:timed"]);
        assert_eq!(scoped("mods", "galvanized_crosshairs"), ["headshot:timed", "headshot_kill:timed"]);
        assert_eq!(scoped("mods", "sentient_surge"), ["kill:instant", "kill:magazine"]);
        assert_eq!(scoped("mods", "hata_satya"), ["hit:magazine"]);
        assert_eq!(scoped("mods", "clip_delegation"), ["reload_complete:magazine"]);
        assert_eq!(scoped("mods", "biotic_rounds"), ["headshot_kill:timed"]);
        assert_eq!(scoped("mods", "jahu_canticle"), ["kill:instant"]);
        assert_eq!(scoped("arcanes", "secondary_merciless"), ["kill:timed"]);
        assert_eq!(scoped("arcanes", "secondary_deadhead"), ["headshot_kill:timed"]);
        assert_eq!(scoped("arcanes", "secondary_enervate"), ["hit:magazine"]);
        assert_eq!(scoped("arcanes", "longbow_sharpshot"), ["weakpoint_hit:magazine"]);
        assert_eq!(scoped("evolutions", "boar_prime_reified_bane"), ["reload_from_empty:persistent"]);
        assert_eq!(scoped("evolutions", "zylok_prime_maulers_magazine"), ["reload_from_empty:persistent"]);
        assert_eq!(scoped("evolutions", "onos_sequential_skullbuster"), ["consecutive_headshot:persistent"]);
        assert_eq!(scoped("evolutions", "sybaris_prime_reavers_rapture"), ["full_burst:magazine"]);
        assert_eq!(scoped("evolutions", "lato_exact_penance"), ["kill:instant"]);
    }

    #[test]
    fn scoped_kill_timed_denies_merciless_and_keeps_critical_mutation_in_simulate() {
        use serde_json::json;
        let run = |off: serde_json::Value| {
            crate::simulate::simulate_json(&json!({
                "weapon": "coda_catabolyst",
                "mode": "base",
                "mods": ["critical_mutation", "galvanized_diffusion"],
                "arcane": ["secondary_merciless"],
                "enemy": "crewman", "level": 80, "steel_path": false,
                "duration": 20, "runs": 16, "seed": 11, "metric": "dps",
                "headshot_pct": 100, "aiming": true, "infinite_ammo": true,
                "buffs": { "critical_mutation": { "stacks": 10, "locked": false } },
                "buff_triggers_off": off,
            }))
        };
        let dps = |v: &serde_json::Value| v["dps"].as_f64().expect("dps");
        let full = dps(&run(json!([])));
        let timed_off = dps(&run(json!(["kill:timed", "headshot_kill:timed"])));
        let all_kill_off = dps(&run(json!(["kill"])));
        assert!(
            full > timed_off && timed_off > all_kill_off,
            "expected full ({full}) > kill:timed off ({timed_off}) > all kill off ({all_kill_off})"
        );
    }

    /// AN EFFECT NAMED FOR AN EVENT HAS ONE. A new kind that fires on a kill,
    /// a weak point, a status or a reload and is neither a card nor in
    /// `EVENT_KINDS` would let a refused trigger through the finder unseen.
    #[test]
    fn every_event_kind_is_read() {
        use serde_norway::Value as Y;
        let marks = ["on_kill", "per_kill", "on_headshot", "headshot_kill", "on_status", "status_hit", "empty_reload", "on_reload"];
        let mut missed = Vec::new();
        for (axis, dir) in [("mods", "mods/"), ("arcanes", "arcanes/"), ("evolutions", "evolutions/")] {
            for (path, text) in wfsim_engine::data::files_under(dir) {
                let Ok(doc) = serde_norway::from_str::<Y>(text) else { continue };
                let Some(id) = doc.get("id").and_then(Y::as_str) else { continue };
                let kinds: Vec<String> = serde_norway::to_string(doc.get("effects").unwrap_or(&Y::Null)).unwrap()
                    .lines().filter_map(|l| l.trim_start_matches(['-', ' ']).strip_prefix("kind: ").map(str::to_string)).collect();
                for k in kinds.iter().filter(|k| !k.starts_with("unmodelled") && marks.iter().any(|m| k.contains(m))) {
                    if of(axis, id).is_empty() {
                        missed.push(format!("{path}: {k}"));
                    }
                }
            }
        }
        assert!(missed.is_empty(), "event kinds that name no trigger:\n{}", missed.join("\n"));
    }

    #[test]
    fn atomic_mod_clause_denial_and_allow_exceptions_work_end_to_end() {
        use serde_json::json;

        // 1. Galvanized Crosshairs: #0 is On Headshot +120% CC, #1 is On Headshot Kill +40%x5 CC.
        let lex = |off: serde_json::Value| -> f64 {
            let r = crate::simulate::simulate_json(&json!({
                "weapon": "lex_prime",
                "mode": "base",
                "mods": ["galvanized_crosshairs", "hornet_strike"],
                "enemy": "crewman", "level": 20, "steel_path": false,
                "duration": 25, "runs": 16, "seed": 7, "metric": "dps",
                "headshot_pct": 100, "aiming": true, "infinite_ammo": true,
                "buffs": {},
                "buff_triggers_off": off,
            }));
            assert!(r.get("error").is_none(), "{r}");
            r["dps"].as_f64().expect("dps")
        };
        let both_on = lex(json!([]));
        let only_headshot_cc = lex(json!(["ef:mod:galvanized_crosshairs#1"]));
        let both_off = lex(json!(["ef:mod:galvanized_crosshairs#0", "ef:mod:galvanized_crosshairs#1"]));
        assert!(
            both_on > only_headshot_cc && only_headshot_cc > both_off,
            "expected both_on ({both_on}) > #1 denied ({only_headshot_cc}) > both denied ({both_off})"
        );

        // 2. Sentient Surge on Ocucor: #0 is 20% magazine refill on kill, #1 is +60%/tendril CC & SC.
        let ocucor = |off: serde_json::Value| -> (f64, f64) {
            let r = crate::simulate::simulate_json(&json!({
                "weapon": "ocucor",
                "mode": "base",
                "mods": ["sentient_surge", "hornet_strike"],
                "enemy": "crewman", "level": 10, "steel_path": false,
                "duration": 25, "runs": 12, "seed": 19, "metric": "dps",
                "headshot_pct": 100, "aiming": true, "infinite_ammo": true,
                "buffs": {},
                "buff_triggers_off": off,
            }));
            assert!(r.get("error").is_none(), "{r}");
            (r["dps"].as_f64().expect("dps"), r["crit_rate"].as_f64().expect("crit_rate"))
        };
        let (dps_full, cc_full) = ocucor(json!([]));
        let (dps_no_refill, cc_no_refill) = ocucor(json!(["ef:mod:sentient_surge#0"]));
        let (_dps_neither, cc_neither) = ocucor(json!(["ef:mod:sentient_surge#0", "ef:mod:sentient_surge#1"]));
        assert!(
            dps_full > dps_no_refill,
            "denying Sentient Surge #0 must stop magazine refill on kill: {dps_full} vs {dps_no_refill}"
        );
        assert!(
            cc_no_refill > cc_neither && cc_full > cc_neither,
            "Sentient Surge #1 tendril crit bonus must stay active when only #0 is denied: {cc_no_refill} vs {cc_neither}"
        );

        // 3. Broad `kill:timed` rule with `!ef:mod:galvanized_diffusion#1` allow exception:
        // Secondary Merciless stays denied while Galvanized Diffusion's kill stacks stay active.
        let exception_run = |off: serde_json::Value| -> f64 {
            let r = crate::simulate::simulate_json(&json!({
                "weapon": "laetum",
                "mode": "base",
                "mods": ["galvanized_diffusion", "primed_pistol_gambit"],
                "arcane": ["secondary_merciless"],
                "enemy": "crewman", "level": 55, "steel_path": false,
                "duration": 25, "runs": 16, "seed": 7, "metric": "dps",
                "headshot_pct": 100, "aiming": true, "infinite_ammo": true,
                "buffs": {},
                "buff_triggers_off": off,
            }));
            assert!(r.get("error").is_none(), "{r}");
            r["dps"].as_f64().expect("dps")
        };
        let open = exception_run(json!([]));
        let with_allow = exception_run(json!(["kill:timed", "!ef:mod:galvanized_diffusion#1"]));
        let all_timed_off = exception_run(json!(["kill:timed"]));
        assert!(
            open > with_allow && with_allow > all_timed_off,
            "expected open ({open}) > allow exception ({with_allow}) > all kill:timed off ({all_timed_off})"
        );
    }

    #[test]
    fn on_equip_handling_mods_only_fire_for_eight_seconds_after_weapon_swap() {
        use serde_json::json;

        for (weapon, mod_id) in [
            ("akstiletto_prime", "reflex_draw"),
            ("prisma_grakata", "twitch"),
            ("boar_prime", "soft_hands"),
        ] {
            // 1. Static `/api/panel`: On Equip cards must NOT apply permanent
            // all-fight recoil or accuracy bonuses on the un-swapped panel,
            // and must draw one timed 8 s buff card referencing both clauses.
            let unmodded_panel = crate::panel::panel_json(&json!({ "weapon": weapon, "mods": [] }));
            let modded_panel = crate::panel::panel_json(&json!({ "weapon": weapon, "mods": [mod_id] }));
            let stat_final = |p: &serde_json::Value, key: &str| {
                p["forms"][0]["stats"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|r| r["key"] == key)
                    .map(|r| r["final"].clone())
            };
            assert_eq!(
                stat_final(&modded_panel, "recoil_kick"),
                stat_final(&unmodded_panel, "recoil_kick"),
                "{weapon}+{mod_id} must not permanently reduce static Camera Recoil"
            );
            assert_eq!(
                stat_final(&modded_panel, "accuracy"),
                stat_final(&unmodded_panel, "accuracy"),
                "{weapon}+{mod_id} must not permanently raise static Accuracy"
            );
            assert!(
                stat_final(&modded_panel, "recoil").is_none(),
                "{weapon}+{mod_id} must not add a permanent Recoil indirect stat row"
            );
            let cards: Vec<_> = modded_panel["buffs"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|b| b["id"] == mod_id)
                .collect();
            assert_eq!(cards.len(), 1, "{weapon}+{mod_id} should draw exactly one buff card");
            assert_eq!(cards[0]["default_stacks"], 0);
            assert_eq!(cards[0]["trigger"], "equip");
            assert_eq!(cards[0]["lifetime"], "timed");
            assert_eq!(cards[0]["duration_seconds"], 8.0);
            assert_eq!(
                cards[0]["effect_ids"],
                json!([format!("ef:mod:{mod_id}#0"), format!("ef:mod:{mod_id}#1")])
            );

            // 2. `/api/simulate` WITHOUT weapon swaps: 0 stacks all fight and
            // identical recoil to the unmodded run.
            let run_sim = |mods: serde_json::Value,
                           holsters: serde_json::Value,
                           holster_refill: bool,
                           buffs: serde_json::Value,
                           off: serde_json::Value| {
                let r = crate::simulate::simulate_json(&json!({
                    "weapon": weapon,
                    "mode": "base",
                    "mods": mods,
                    "enemy": "corrupted_heavy_gunner",
                    "level": 9999,
                    "steel_path": true,
                    "duration": 20.0,
                    "runs": 1,
                    "seed": 11,
                    "replay": true,
                    "infinite_ammo": true,
                    "holster_to_refill": holster_refill,
                    "melee_holsters": holsters,
                    "buffs": buffs,
                    "buff_triggers_off": off,
                    "scene_3d": { "preset": "source_standard" }
                }));
                assert!(r.get("error").is_none(), "{r}");
                r
            };
            let base_no_swap = run_sim(json!([]), json!([]), false, json!({}), json!([]));
            let mod_no_swap = run_sim(json!([mod_id]), json!([]), false, json!({}), json!([]));
            assert!(
                base_no_swap["recoil"]["deg_per_s"].as_f64().unwrap() > 0.0,
                "fixture weapon `{weapon}` must have positive camera recoil"
            );
            assert_eq!(
                mod_no_swap["recoil"]["deg_per_s"],
                base_no_swap["recoil"]["deg_per_s"],
                "{weapon}+{mod_id} without weapon swaps must not reduce recoil"
            );
            let roster = mod_no_swap["replay"]["buffs"][0].as_array().unwrap();
            let matching_series: Vec<usize> = roster
                .iter()
                .enumerate()
                .filter(|(_, b)| b["id"] == mod_id)
                .map(|(i, _)| i)
                .collect();
            assert_eq!(
                matching_series.len(),
                1,
                "replay buff_roster must deduplicate multi-clause stacking buff `{mod_id}`"
            );
            let series_no_swap = mod_no_swap["replay"]["stacks"][0][matching_series[0]]
                .as_array()
                .unwrap();
            assert!(
                series_no_swap.iter().all(|v| v.as_u64() == Some(0)),
                "{weapon}+{mod_id} without weapon swaps must stay at 0 stacks all fight"
            );
        }

        // 3. `/api/simulate` WITH a weapon swap (`melee_holsters: [[2.0, 2.5]]`):
        // Reflex Draw activates at t = 2.5 s and expires at t = 10.5 s (8 s window).
        let run_pistol = |mods: serde_json::Value,
                          holsters: serde_json::Value,
                          holster_refill: bool,
                          buffs: serde_json::Value,
                          off: serde_json::Value| {
            let r = crate::simulate::simulate_json(&json!({
                "weapon": "akstiletto_prime",
                "mode": "base",
                "mods": mods,
                "enemy": "corrupted_heavy_gunner",
                "level": 9999,
                "steel_path": true,
                "duration": 20.0,
                "runs": 1,
                "seed": 11,
                "replay": true,
                "infinite_ammo": true,
                "holster_to_refill": holster_refill,
                "melee_holsters": holsters,
                "buffs": buffs,
                "buff_triggers_off": off,
                "scene_3d": { "preset": "source_standard" }
            }));
            assert!(r.get("error").is_none(), "{r}");
            r
        };
        let base_swap = run_pistol(json!([]), json!([[2.0, 2.5]]), false, json!({}), json!([]));
        let reflex_swap = run_pistol(json!(["reflex_draw"]), json!([[2.0, 2.5]]), false, json!({}), json!([]));
        let reflex_locked = run_pistol(
            json!(["reflex_draw"]),
            json!([[2.0, 2.5]]),
            false,
            json!({ "reflex_draw": { "stacks": 1, "locked": true } }),
            json!([]),
        );
        let rec_base = base_swap["recoil"]["deg_per_s"].as_f64().unwrap();
        let rec_swap = reflex_swap["recoil"]["deg_per_s"].as_f64().unwrap();
        let rec_locked = reflex_locked["recoil"]["deg_per_s"].as_f64().unwrap();
        assert!(
            rec_base > rec_swap && rec_swap > rec_locked,
            "8 s on-equip window must reduce recoil after swap without acting all fight: base={rec_base}, 8s_swap={rec_swap}, all_fight={rec_locked}"
        );
        let buff_idx = reflex_swap["replay"]["buffs"][0]
            .as_array()
            .unwrap()
            .iter()
            .position(|b| b["id"] == "reflex_draw")
            .unwrap();
        let times = reflex_swap["replay"]["t"].as_array().unwrap();
        let stacks = reflex_swap["replay"]["stacks"][0][buff_idx].as_array().unwrap();
        let mut saw_active_in_window = false;
        for (tv, sv) in times.iter().zip(stacks.iter()) {
            let t = tv.as_f64().unwrap();
            let s = sv.as_u64().unwrap();
            if t < 1.9 {
                assert_eq!(s, 0, "reflex_draw must be 0 before the weapon swap at t={t}");
            } else if (2.6..10.4).contains(&t) {
                if s == 1 {
                    saw_active_in_window = true;
                }
            } else if t > 10.7 {
                assert_eq!(s, 0, "reflex_draw must expire 8 s after the 2.5 s draw (t={t})");
            }
        }
        assert!(saw_active_in_window, "reflex_draw must reach 1 stack inside the 2.5..10.5 s window");

        // 4. Holster-to-refill (`eject_magazine` + `reflex_draw`) also fires On Equip on redraw.
        let base_holster_refill = run_pistol(json!(["eject_magazine"]), json!([]), true, json!({}), json!([]));
        let reflex_holster_refill = run_pistol(
            json!(["eject_magazine", "reflex_draw"]),
            json!([]),
            true,
            json!({}),
            json!([]),
        );
        assert!(
            reflex_holster_refill["recoil"]["deg_per_s"].as_f64().unwrap()
                < base_holster_refill["recoil"]["deg_per_s"].as_f64().unwrap(),
            "holster_to_refill redraw must arm Reflex Draw's 8 s recoil reduction"
        );

        // 5. Atomic denial of `ef:mod:reflex_draw#0` blocks only `-40% Recoil`
        // while keeping `ef:mod:reflex_draw#1` (`+40% Accuracy`) armed on swap.
        let recoil_clause_denied = run_pistol(
            json!(["reflex_draw"]),
            json!([[2.0, 2.5]]),
            false,
            json!({}),
            json!(["ef:mod:reflex_draw#0"]),
        );
        assert_eq!(
            recoil_clause_denied["recoil"]["deg_per_s"],
            base_swap["recoil"]["deg_per_s"],
            "denying ef:mod:reflex_draw#0 must disable the recoil grant on swap"
        );
        let acc_still_rostered = recoil_clause_denied["replay"]["buffs"][0]
            .as_array()
            .unwrap()
            .iter()
            .any(|b| b["id"] == "reflex_draw");
        assert!(
            acc_still_rostered,
            "ef:mod:reflex_draw#1 (+40% Accuracy) must remain armed when only #0 is denied"
        );
    }

    #[test]
    fn every_triggered_buff_card_resolves_to_catalog_effect_ids() {
        use std::collections::HashSet;
        use crate::registry::{evo_group, weapons};
        let catalog = super::triggered_effects_catalog();
        assert!(catalog.len() > 150, "unexpectedly small triggered_effects catalog: {}", catalog.len());
        let known: HashSet<&str> = catalog.iter().map(|e| e.id.as_str()).collect();
        for e in catalog {
            assert!(
                wfsim_engine::data::buff_events::valid_switch(&e.id),
                "invalid catalog switch id: {}",
                e.id
            );
            assert!(!e.clause.is_empty(), "empty clause on {}", e.id);
        }

        let mut tenno = wfsim_engine::data::tenno::default_tenno().clone();
        tenno.id = "valkyr_prime".into();
        for a in wfsim_engine::data::warframes::arcanes() {
            for fe in &a.effects {
                if let wfsim_engine::data::warframes::FrameEffect::Arcane(
                    wfsim_engine::data::warframes::ArcaneRule::WeaponBuff {
                        slot,
                        trigger,
                        grant,
                        chance,
                        duration,
                        per_stack,
                    },
                ) = fe
                {
                    tenno.weapon_buffs.push(wfsim_engine::model::WielderBuff {
                        slot: slot.clone(),
                        buff: wfsim_engine::model::StackingBuff {
                            id: a.id.as_str(),
                            trigger: *trigger,
                            grant: *grant,
                            per_stack: per_stack.last().copied().unwrap_or(0.0),
                            max_stacks: 1,
                            duration: *duration,
                            chance: *chance,
                            decay: wfsim_engine::model::BuffDecay::LoseOneAndReset,
                            initial_stacks: 0,
                            stacks_per_trigger: 1,
                            per_shell: false,
                            per_landed_shot: false,
                            cleared_by: wfsim_engine::model::ClearedBy::Nothing,
                            precombat: false,
                        },
                    });
                }
            }
        }
        for info in weapons().iter().filter(|w| !w.sentinel) {
            let mods = wfsim_engine::data::mods::pool_for_weapon(&info.id);
            let refs: Vec<&_> = mods.iter().collect();
            let base = super::arcane_base(info);
            let mut fx_parts = Vec::new();
            for p in &info.arcane_pools {
                for a in wfsim_engine::data::arcanes::pool_for_weapon(&info.id, p) {
                    fx_parts.push(a.fx(a.max_rank, wfsim_engine::model::StackPolicy::Emergent, base.traits, &tenno));
                }
            }
            let fx = wfsim_engine::data::arcanes::ArcaneFx::merged(&fx_parts);
            for b in super::enumerate_buffs(&refs, &[], &fx, info, &tenno) {
                if b.trigger.is_some() {
                    assert!(
                        !b.effect_ids.is_empty(),
                        "{}: buff card `{}` has trigger {:?} but empty effect_ids",
                        info.id,
                        b.id,
                        b.trigger
                    );
                    for eid in &b.effect_ids {
                        assert!(
                            known.contains(eid.as_str()),
                            "{}: buff card `{}` references unknown effect_id `{eid}`",
                            info.id,
                            b.id
                        );
                    }
                }
            }
            let group = evo_group(info);
            let evo_ids: Vec<String> = (1..=wfsim_engine::data::evolutions::tier_count(group))
                .flat_map(|t| wfsim_engine::data::evolutions::options(group, t))
                .map(|d| d.id.clone())
                .collect();
            for b in super::evo_buffs(&evo_ids) {
                if b.trigger.is_some() {
                    assert!(
                        !b.effect_ids.is_empty(),
                        "{}: evo buff card `{}` has trigger {:?} but empty effect_ids",
                        info.id,
                        b.id,
                        b.trigger
                    );
                    for eid in &b.effect_ids {
                        assert!(
                            known.contains(eid.as_str()),
                            "{}: evo buff card `{}` references unknown effect_id `{eid}`",
                            info.id,
                            b.id
                        );
                    }
                }
            }
        }
    }
}
