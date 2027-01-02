// SPDX-License-Identifier: AGPL-3.0-or-later
//! **WHAT THE FRAME AND ITS OPERATOR DO, DECIDED AS THE FIGHT RUNS** —
//! docs/BUFFS.md §"Cast, or assumed up".
//!
//! Every planned rule of the action list (`Apl::planned`) is asked BETWEEN
//! SHOTS, top down, whether it acts now ([`FrameRuntime::act`]): a cast, the
//! summoning of an Exalted weapon, an Operator trip. Asked in the fight rather
//! than laid out before it, because what decides them happens in it — a melee
//! kill that lengthens Warcry (Eternal War) moves the moment it lapses, and a
//! kill that adds a Molt Augmented stack moves what the next cast snapshots.
//!
//! **A WARFRAME BUFF IS A SNAPSHOT** (M105). A cast reads Ability Strength at
//! the instant it is cast and keeps that number for its whole window; a buff
//! that lapses later does not reach back into it. So each cast is its own entry,
//! resolved at its own strength, and an Exalted weapon's damage is the strength
//! its summoning cast read.

use std::sync::{Arc, Mutex};

use crate::data::abilities::{self, AbilityPick, ActiveAbility, Caster, CAST_SECONDS_UNMEASURED};
use crate::data::apl::{Action, Apl, When};
use crate::data::warframes::{focus_school, FrameEffect, FrameStat, NodeTrigger};
use crate::model::CastArcanes;

/// Verified Operator animation clip durations (seconds).
pub const TRANSFERENCE_OUT_SECONDS: f64 = 0.200;
pub const TRANSFERENCE_BACK_SECONDS: f64 = 0.233_333;
pub const TRANSFERENCE_SECONDS: f64 = TRANSFERENCE_OUT_SECONDS + TRANSFERENCE_BACK_SECONDS;
pub const VOID_SLING_SECONDS: f64 = 0.566_667;
pub const CHAINED_SLING_SECONDS: f64 = 2.0 * VOID_SLING_SECONDS;

/// Per-school Operator Ability 1 cast clip duration (seconds).
pub fn operator_ability_1_seconds(school: &str) -> f64 {
    match school {
        "madurai" => 0.633_333,
        "naramon" => 0.400,
        "unairu" | "vazarin" => 0.256_410,
        "zenurik" => 1.100, // Hardened Wellspring re-cast clip
        _ => 0.350,
    }
}

/// Per-school Operator Ability 2 cast clip duration (seconds).
pub fn operator_ability_2_seconds(school: &str) -> f64 {
    match school {
        "madurai" | "vazarin" => 0.358_974,
        "naramon" => 0.366_667,
        "unairu" | "zenurik" => 0.333_333,
        _ => 0.350,
    }
}

/// Per-school Tauron Strike cast duration (seconds).
pub fn tauron_strike_seconds(school: &str) -> f64 {
    match school {
        "madurai" => 5.333_333,
        "naramon" => 6.033_333,
        "unairu" => 5.966_667,
        "vazarin" => 6.000,
        "zenurik" => 7.600,
        _ => 5.500,
    }
}

/// Target-side or wielder-side effects emitted by an Operator turn for the
/// fight loop to apply immediately (`FrameRuntime::take_operator_events`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OperatorEvent {
    /// Unairu Caustic Strike: permanent armor strip fraction within `radius` m.
    ArmorStrip { fraction: f64, radius: f64 },
    /// Unairu Magnetic Flare: strips current enemy shields to 0 within `radius` m
    /// (gated by `overguard <= 0`).
    ShieldStrip { radius: f64 },
    /// Zid-an Osbok: strips a fraction of CURRENT Overguard directly (no
    /// Magnetic break trigger).
    OverguardStrip { current_fraction: f64 },
    /// Zid-an Sek-eel: grants Warframe invisibility until `until` seconds.
    Cloak { until: f64 },
    /// Unairu Poise: grants stagger and knockdown immunity until `until` seconds.
    Poise { until: f64 },
}

/// A stretch of time Ability Strength is raised, and what raised it.
#[derive(Debug, Clone, PartialEq)]
pub struct StrengthWindow {
    /// The Focus node's id.
    pub from: String,
    pub starts_at_seconds: f64,
    pub ends_at_seconds: f64,
    /// A fraction, added to the frame's strength (1.0 = 100%).
    pub bonus: f64,
}

impl StrengthWindow {
    fn live_at(&self, t: f64) -> bool {
        self.starts_at_seconds <= t && t < self.ends_at_seconds
    }
}

/// When the Exalted weapon came out, and the strength its cast snapshotted.
/// `at_seconds` is `f64::NEG_INFINITY` for one assumed out before the fight.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Summon {
    pub at_seconds: f64,
    pub strength: f64,
}

/// An ability pick that owns its strings, so a spec can outlive the request.
#[derive(Debug, Clone, PartialEq)]
pub struct Pick {
    pub id: String,
    pub duration_seconds: Option<f64>,
    pub element: Option<String>,
    pub strength: Option<f64>,
}

/// **WHO IS DOING IT** — the frame's stats, its picks, its Operator and its
/// arcanes, and the rules it acts on. Built once per fight; every run opens a
/// [`FrameRuntime`] on it.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameSpec {
    /// The planned rules, in list order.
    pub rules: Vec<(Action, When)>,
    /// The frame's own Ability Strength, before anything the fight earns.
    pub strength: f64,
    /// Per-slot additive Ability Strength bonuses (slots 1..=4, 0-indexed).
    pub slot_strength_bonus: [f64; 4],
    /// Equipped ability id per slot `(ability_id, slot_1_to_4)` on the frame.
    pub ability_slots: Vec<(String, u8)>,
    pub duration: f64,
    pub efficiency: f64,
    pub casting_speed_bonus: f64,
    pub augments: Vec<String>,
    pub picks: Vec<Pick>,
    /// The picks resolved at the frame's own strength — the family contest
    /// already settled.
    pub assumed: Vec<ActiveAbility>,
    /// The linked Operator's active Focus school.
    pub school: String,
    /// The linked Operator's Tektolyst Artifact arcane (`data/artifact_arcanes/`).
    pub artifact_arcane: Option<String>,
    /// Number of enemies in the arena (caps multi-hit Tauron Strike buffs).
    pub enemies_in_arena: u32,
    /// The ability that summons the weapon being fought with, if it is Exalted.
    pub summoned_by: Option<String>,
    pub weapon_class: &'static str,
    pub weapon_slot: &'static str,
    pub arcanes: CastArcanes,
}

impl FrameSpec {
    /// Additive per-slot Ability Strength bonus for an ability id (matching
    /// both native ids and `<id>_helminth` fight buff ids).
    pub fn slot_bonus_for(&self, ability_id: &str) -> f64 {
        let base_id = ability_id.strip_suffix("_helminth").unwrap_or(ability_id);
        self.ability_slots
            .iter()
            .find(|(id, _)| id == base_id)
            .and_then(|(_, slot)| slot.checked_sub(1))
            .and_then(|i| self.slot_strength_bonus.get(i as usize))
            .copied()
            .unwrap_or(0.0)
    }

    /// Attach Operator artifact arcane and arena target count to a `FrameSpec`.
    pub fn with_operator_context(mut self, artifact_arcane: Option<&str>, enemies_in_arena: u32) -> Self {
        self.artifact_arcane = artifact_arcane.map(str::to_string);
        self.enemies_in_arena = enemies_in_arena.max(1);
        self
    }
    /// A named ability with a stated price — the only kind the list casts.
    fn castable(&self, id: &str) -> Option<&ActiveAbility> {
        self.assumed.iter().find(|a| a.id == id && a.energy_cost.is_some())
    }

    /// **THE FIGHT'S OPENING SET**: every pick the list does not cast, assumed
    /// up as it always was. What it casts opens down and is cast in the fight.
    pub fn opening(&self) -> Vec<ActiveAbility> {
        let named = |a: &ActiveAbility| {
            self.rules.iter().any(|(act, _)| matches!(act, Action::Cast { ability } if ability == a.id))
        };
        self.assumed.iter().filter(|a| !(named(a) && a.energy_cost.is_some())).cloned().collect()
    }

    /// Does a fight under this spec need the frame at all? Only when the list
    /// plans something, or an assumed window can grow (Eternal War).
    pub fn needed(&self) -> bool {
        !self.rules.is_empty() || self.assumed.iter().any(|a| a.extend_per_melee_kill_seconds > 0.0)
    }

    /// **THE SUMMON, BEFORE THE FIGHT**: the opening burst run with nothing
    /// killed, because the weapon it summons has not attacked yet. It is the
    /// WEAPON's number and so has to be known before its build is resolved.
    pub fn summon(self: &Arc<Self>) -> Summon {
        let mut rt = FrameRuntime::new(self.clone(), Arc::new(Mutex::new(self.opening())));
        let mut t = 0.0;
        for _ in 0..(self.rules.len() * 2 + 1) {
            match rt.act(t, 0) {
                Some(s) => t += s,
                None => break,
            }
        }
        rt.summon
    }
}

/// The school's nodes an action earns for a given `FrameStat`, as `(id, seconds, bonus)`.
fn earned_stat_by(school: &str, trigger: NodeTrigger, stat: FrameStat) -> Vec<(String, f64, f64)> {
    focus_school(school).map_or_else(Vec::new, |s| {
        s.nodes
            .iter()
            .filter_map(|n| {
                let (tr, secs) = n.trigger?;
                (tr == trigger).then(|| {
                    let bonus: f64 = n
                        .effects
                        .iter()
                        .filter_map(|e| match e {
                            FrameEffect::Bonus(st, v) if *st == stat => Some(*v),
                            _ => None,
                        })
                        .sum();
                    (bonus > 0.0).then(|| (n.id.clone(), secs, bonus))
                })?
            })
            .collect()
    })
}

/// **ONE RUN'S FRAME**: the windows it has opened, what the next cast gains,
/// and which once-only rules are spent. `live` is shared with the run's params,
/// which is how every reader of an ability window sees a cast made mid-fight.
pub struct FrameRuntime {
    spec: Arc<FrameSpec>,
    live: Arc<Mutex<Vec<ActiveAbility>>>,
    strength: Vec<StrengthWindow>,
    casting_speed: Vec<StrengthWindow>,
    /// Zenurik Lorak Spectral Pages remaining (consumed sequentially, 1 per cast).
    spectral_pages: u32,
    /// Cooldown ready-time for Operator Ability 1 (e.g., Madurai Void Strike 40 s).
    op_ability1_ready: f64,
    /// Accumulated Zid-an Uskos uncombined Heat bonus (Secondary weapons, max +2.50).
    uskos_heat: f64,
    /// Pending enemy/wielder Operator events drained by the fight loop.
    op_events: Vec<OperatorEvent>,
    /// Molt Vigor, held from an Operator ability until the next cast spends it.
    vigor: f64,
    /// Power Ramp's stacks, and the ability that earned the last one.
    ramp: (u32, Option<String>),
    once_done: Vec<bool>,
    recast_ready: std::collections::BTreeMap<&'static str, f64>,
    kill_mark: u32,
    pub summon: Summon,
    weapon_strength: f64,
    energy_spent: Vec<(f64, f64)>,
    /// Ability casts made since the fight last asked (`Self::take_casts`).
    casts: u32,
}

/// HOW OFTEN ONE TURN MAY ACT — a guard, so a rule whose action does not clear
/// its own condition cannot hold the clock still.
const ACTS_PER_CALL: usize = 16;

impl FrameRuntime {
    pub fn new(spec: Arc<FrameSpec>, live: Arc<Mutex<Vec<ActiveAbility>>>) -> Self {
        let n = spec.rules.len();
        let summon_strength = spec
            .summoned_by
            .as_deref()
            .map_or(spec.strength, |id| spec.strength + spec.slot_bonus_for(id));
        let summon = Summon { at_seconds: f64::NEG_INFINITY, strength: summon_strength };
        FrameRuntime {
            spec,
            live,
            strength: Vec::new(),
            casting_speed: Vec::new(),
            spectral_pages: 0,
            op_ability1_ready: 0.0,
            uskos_heat: 0.0,
            op_events: Vec::new(),
            vigor: 0.0,
            ramp: (0, None),
            once_done: vec![false; n],
            recast_ready: Default::default(),
            kill_mark: 0,
            summon,
            weapon_strength: 0.,
            energy_spent: Vec::new(),
            casts: 0,
        }
    }

    /// Casting speed bonus at `t`, including Power Transfer (+50% for 20 s).
    pub fn casting_speed_now(&self, t: f64) -> f64 {
        let mut by_source: Vec<(&str, f64)> = Vec::new();
        for w in self.casting_speed.iter().filter(|w| w.live_at(t)) {
            match by_source.iter_mut().find(|(f, _)| *f == w.from) {
                Some(slot) => slot.1 = slot.1.max(w.bonus),
                None => by_source.push((&w.from, w.bonus)),
            }
        }
        self.spec.casting_speed_bonus + by_source.iter().map(|(_, b)| b).sum::<f64>()
    }

    /// The frame's Ability Strength at `t` with `kills` made so far: its own,
    /// every strength window live then — a source counts ONCE however many of
    /// its windows overlap — and the Molt Augmented stacks the fight has added.
    pub fn strength_now(&self, t: f64, kills: u32) -> f64 {
        let mut by_source: Vec<(&str, f64)> = Vec::new();
        for w in self.strength.iter().filter(|w| w.live_at(t)) {
            match by_source.iter_mut().find(|(f, _)| *f == w.from) {
                Some(slot) => slot.1 = slot.1.max(w.bonus),
                None => by_source.push((&w.from, w.bonus)),
            }
        }
        let molt = self.spec.arcanes.per_kill.map_or(0.0, |(per, max, open)| {
            per * f64::from((open + kills).min(max) - open.min(max))
        });
        self.spec.strength + by_source.iter().map(|(_, b)| b).sum::<f64>() + molt
    }

    /// Power Ramp's share of a cast of `id` now, without spending it.
    fn ramp_bonus(&self, id: &str) -> f64 {
        match self.spec.arcanes.per_cast_stack {
            Some((per, _)) if self.ramp.1.as_deref() != Some(id) => per * f64::from(self.ramp.0),
            _ => 0.0,
        }
    }

    pub(crate) fn bank_weapon_strength(&mut self, amount: f64, cap: f64) {
        self.weapon_strength = (self.weapon_strength + amount).min(cap);
    }

    pub(crate) fn spent_energy(&mut self) -> impl Iterator<Item = (f64, f64)> + '_ {
        self.energy_spent.drain(..)
    }

    /// Spend what the next cast gains: Molt Vigor, and Power Ramp — THE SAME
    /// ABILITY TWICE RUNNING DROPS IT TO ZERO AT ONCE, arming nothing (M105).
    fn spend_cast_bonus(&mut self, id: &str) -> f64 {
        let b = std::mem::take(&mut self.weapon_strength) + std::mem::take(&mut self.vigor) + self.ramp_bonus(id);
        if let Some((_, max)) = self.spec.arcanes.per_cast_stack {
            self.ramp.0 = if self.ramp.1.as_deref() == Some(id) { 0 } else { (self.ramp.0 + 1).min(max) };
            self.ramp.1 = Some(id.to_string());
        }
        b
    }

    /// **EVERY STACKING SOURCE IS FULL** — the gate on recasting for strength:
    /// a cast one stack in would throw away a window for nothing. False when
    /// the frame carries none, so the gate never opens on a plain frame.
    fn stacks_full(&self, id: &str, kills: u32) -> bool {
        let molt = self.spec.arcanes.per_kill.map(|(_, max, open)| open + kills >= max);
        let ramp = self.spec.arcanes.per_cast_stack.map(|(_, max)| self.ramp.1.as_deref() != Some(id) && self.ramp.0 >= max);
        match (molt, ramp) {
            (None, None) => false,
            (m, r) => m.unwrap_or(true) && r.unwrap_or(true),
        }
    }

    /// The live window of `id` — the one the latest cast opened — if any.
    fn window(&self, id: &str, t: f64) -> Option<(f64, f64)> {
        let live = self.live.lock().expect("one run, one thread");
        live.iter()
            .filter(|a| a.id == id && a.live_at(t))
            .max_by(|a, b| a.starts_at_seconds.total_cmp(&b.starts_at_seconds))
            .map(|a| (a.ends_at_seconds - t, a.snapshot_strength))
    }

    /// Remaining duration of whichever buff window this Operator trip maintains,
    /// or `None` when the trip earns no refreshable timed window.
    fn operator_remains(&self, t: f64, action: &Action) -> Option<f64> {
        let Action::Operator { sling, ability, ability2, slam, finisher, tauron } = *action else {
            return None;
        };
        let mut tracked: Vec<f64> = Vec::new();
        let live_id = |id: &str| {
            let live = self.live.lock().expect("one run, one thread");
            live.iter()
                .filter(|a| a.id == id && a.live_at(t))
                .map(|a| a.ends_at_seconds - t)
                .fold(0.0, f64::max)
        };
        let str_remains = |tr: NodeTrigger| {
            let earned = earned_stat_by(&self.spec.school, tr, FrameStat::AbilityStrength);
            (!earned.is_empty()).then(|| {
                self.strength
                    .iter()
                    .filter(|w| earned.iter().any(|(id, _, _)| *id == w.from) && w.live_at(t))
                    .map(|w| w.ends_at_seconds - t)
                    .fold(0.0, f64::max)
            })
        };
        if sling {
            if let Some(r) = str_remains(NodeTrigger::OperatorSling) {
                tracked.push(r);
            }
        }
        if ability {
            if self.spec.school == "madurai" {
                tracked.push(live_id("void_strike"));
            } else if let Some(r) = str_remains(NodeTrigger::OperatorAbility1) {
                tracked.push(r);
            }
        }
        if ability2 {
            match self.spec.school.as_str() {
                "naramon" => tracked.push(live_id("lethal_levitation")),
                "zenurik" => tracked.push(live_id("temporal_shot")),
                _ => {}
            }
        }
        if slam && self.spec.school == "naramon" {
            tracked.push(live_id("opening_slam"));
        }
        if finisher && self.spec.school == "naramon" {
            tracked.push(live_id("killers_rush"));
        }
        if tauron {
            if let Some(r) = str_remains(NodeTrigger::TauronStrike) {
                tracked.push(r);
            }
        }
        if tracked.is_empty() {
            let ret = earned_stat_by(&self.spec.school, NodeTrigger::OperatorReturn, FrameStat::CastingSpeed);
            if !ret.is_empty() {
                let rem = self
                    .casting_speed
                    .iter()
                    .filter(|w| ret.iter().any(|(id, _, _)| *id == w.from) && w.live_at(t))
                    .map(|w| w.ends_at_seconds - t)
                    .fold(0.0, f64::max);
                tracked.push(rem);
            }
        }
        if tracked.is_empty() {
            None
        } else {
            tracked.into_iter().reduce(f64::min)
        }
    }

    fn push_live_buff(&mut self, id: &'static str, starts: f64, ends: f64, effects: Vec<abilities::AbilityEffect>) {
        let mut live = self.live.lock().expect("one run, one thread");
        for old in live.iter_mut().filter(|a| a.id == id && a.ends_at_seconds > starts) {
            old.ends_at_seconds = starts;
        }
        live.push(ActiveAbility {
            id,
            starts_at_seconds: starts,
            ends_at_seconds: ends,
            effects,
            extend_per_melee_kill_seconds: 0.0,
            extend_cap_seconds: 0.0,
            snapshot_strength: 1.0,
            energy_cost: None,
            cast_seconds: 0.0,
            interrupts_fire: false,
            window_seconds: ends - starts,
        });
    }

    /// **DOES RULE `k` ACT NOW?**
    fn wants(&self, k: usize, t: f64, kills: u32) -> bool {
        let (action, when) = &self.spec.rules[k];
        let once = !self.once_done[k];
        let kept = |remains: f64| match when {
            When::Once => once,
            When::Always | When::StrengthGain => remains <= 0.0,
            // DOWN, OR THIS MANY SECONDS BEFORE — a lead of 0 is "when down".
            When::BuffRemainsUnder { seconds, .. } => remains <= 0.0 || remains < *seconds,
            _ => false,
        };
        match action {
            Action::Operator { ability, .. } => {
                if *ability && self.spec.school == "madurai" && t < self.op_ability1_ready {
                    return false;
                }
                match self.operator_remains(t, action) {
                    Some(r) => kept(r),
                    _ => once,
                }
            }
            Action::Cast { ability } if self.spec.summoned_by.as_deref() == Some(ability.as_str()) => once,
            Action::Cast { ability } => {
                if self.spec.castable(ability).is_none() || self.recast_ready.get(ability.as_str()).is_some_and(|ready| t < *ready) {
                    return false;
                }
                let (remains, snapshot) = self.window(ability, t).unwrap_or((0.0, f64::NEG_INFINITY));
                // A STRONGER CAST, ONCE EVERY STACK IS IN — a recast one stack
                // in would throw away a window for nothing.
                let stronger = matches!(when, When::StrengthGain)
                    && self.stacks_full(ability, kills)
                    && self.strength_now(t, kills) + self.spec.slot_bonus_for(ability) + self.vigor + self.weapon_strength + self.ramp_bonus(ability) > snapshot + 1e-9;
                kept(remains) || stronger
            }
            _ => false,
        }
    }

    /// Do rule `k` at `t`; the seconds it keeps the weapon from attacking.
    fn perform(&mut self, k: usize, t: f64, kills: u32) -> f64 {
        self.once_done[k] = true;
        let action = self.spec.rules[k].0.clone();
        match action {
            Action::Operator { sling, ability, ability2, slam, finisher, tauron } => {
                let school = self.spec.school.clone();
                let secs = if tauron {
                    tauron_strike_seconds(&school)
                } else {
                    TRANSFERENCE_SECONDS
                        + if sling { CHAINED_SLING_SECONDS } else { 0.0 }
                        + if ability { operator_ability_1_seconds(&school) } else { 0.0 }
                        + if ability2 { operator_ability_2_seconds(&school) } else { 0.0 }
                };
                let back = t + secs;
                // Any Operator trip returning to the Warframe triggers OperatorReturn
                // (Madurai Power Transfer: +50% Warframe Casting Speed for 20 s).
                for (from, s, bonus) in earned_stat_by(&school, NodeTrigger::OperatorReturn, FrameStat::CastingSpeed) {
                    self.casting_speed.push(StrengthWindow { from, starts_at_seconds: back, ends_at_seconds: back + s, bonus });
                }
                if school == "unairu" {
                    self.op_events.push(OperatorEvent::Poise { until: back + 40.0 });
                }
                if ability || ability2 {
                    self.vigor = self.spec.arcanes.after_operator_ability;
                }
                if sling {
                    for (from, s, bonus) in earned_stat_by(&school, NodeTrigger::OperatorSling, FrameStat::AbilityStrength) {
                        self.strength.push(StrengthWindow { from, starts_at_seconds: back, ends_at_seconds: back + s, bonus });
                    }
                    if self.spec.artifact_arcane.as_deref() == Some("zid_an_osbok") {
                        self.op_events.push(OperatorEvent::OverguardStrip { current_fraction: 0.30 });
                    }
                }
                if ability {
                    for (from, s, bonus) in earned_stat_by(&school, NodeTrigger::OperatorAbility1, FrameStat::AbilityStrength) {
                        self.strength.push(StrengthWindow { from, starts_at_seconds: back, ends_at_seconds: back + s, bonus });
                    }
                    match school.as_str() {
                        "madurai" => {
                            self.op_ability1_ready = t + 40.0;
                            self.push_live_buff(
                                "void_strike",
                                back,
                                back + 8.0,
                                vec![
                                    abilities::AbilityEffect::BaseDamage(10.0),
                                    abilities::AbilityEffect::AdditiveAmmoEfficiency(0.40),
                                ],
                            );
                        }
                        "unairu" => {
                            self.op_events.push(OperatorEvent::ShieldStrip { radius: 16.0 });
                        }
                        _ => {}
                    }
                }
                if ability2 {
                    match school.as_str() {
                        "naramon" => {
                            self.push_live_buff(
                                "lethal_levitation",
                                back,
                                back + 60.0,
                                vec![abilities::AbilityEffect::BaseDamage(2.0)],
                            );
                        }
                        "unairu" => {
                            self.op_events.push(OperatorEvent::ArmorStrip { fraction: 1.0, radius: 8.0 });
                        }
                        "zenurik" => {
                            self.push_live_buff(
                                "temporal_shot",
                                back,
                                back + 10.0,
                                vec![abilities::AbilityEffect::MarkedHeadshotMultiplier(1.0)],
                            );
                        }
                        _ => {}
                    }
                }
                if slam && school == "naramon" && self.spec.weapon_slot == "melee" {
                    self.push_live_buff(
                        "opening_slam",
                        back,
                        back + 20.0,
                        vec![abilities::AbilityEffect::ComboCountChance(1.0)],
                    );
                }
                if finisher && school == "naramon" && self.spec.weapon_slot == "melee" {
                    self.push_live_buff(
                        "killers_rush",
                        back,
                        back + 40.0,
                        vec![abilities::AbilityEffect::ModdedCritChance(0.50)],
                    );
                }
                if tauron {
                    if school == "zenurik" {
                        // Four pages consumed sequentially (1 per cast, never stacked).
                        self.spectral_pages = 4;
                    } else {
                        for (from, s, bonus) in earned_stat_by(&school, NodeTrigger::TauronStrike, FrameStat::AbilityStrength) {
                            let scaled = if from == "overwhelming_power" {
                                (0.05 * f64::from(self.spec.enemies_in_arena)).min(bonus)
                            } else {
                                bonus
                            };
                            self.strength.push(StrengthWindow { from, starts_at_seconds: back, ends_at_seconds: back + s, bonus: scaled });
                        }
                    }
                    match self.spec.artifact_arcane.as_deref() {
                        Some("zid_an_asheir") => {
                            let sc = (0.06 * f64::from(self.spec.enemies_in_arena)).min(3.0);
                            self.push_live_buff(
                                "zid_an_asheir",
                                back,
                                back + 30.0,
                                vec![abilities::AbilityEffect::ModdedStatusChance(sc)],
                            );
                        }
                        Some("zid_an_haras") => {
                            self.push_live_buff(
                                "zid_an_haras",
                                t + 5.0,
                                t + 35.0,
                                vec![abilities::AbilityEffect::AdditiveAmmoEfficiency(0.48)],
                            );
                        }
                        Some("zid_an_sek_eel") => {
                            self.op_events.push(OperatorEvent::Cloak { until: back + 30.0 });
                        }
                        Some("zid_an_uskos") if self.spec.weapon_slot == "secondary" => {
                            self.uskos_heat = (self.uskos_heat + 0.024 * f64::from(self.spec.enemies_in_arena)).min(2.50);
                            self.push_live_buff(
                                "zid_an_uskos",
                                back,
                                f64::INFINITY,
                                vec![abilities::AbilityEffect::AddElement(
                                    crate::rules::damage::DamageType::Heat,
                                    self.uskos_heat,
                                    false,
                                )],
                            );
                        }
                        _ => {}
                    }
                }
                secs
            }
            Action::Cast { ability } if self.spec.summoned_by.as_deref() == Some(ability.as_str()) => {
                let page_bonus = if self.spectral_pages > 0 {
                    self.spectral_pages -= 1;
                    0.50
                } else {
                    0.0
                };
                let extra = self.spend_cast_bonus(&ability) + page_bonus;
                let slot_bonus = self.spec.slot_bonus_for(&ability);
                self.summon = Summon { at_seconds: t, strength: self.strength_now(t, kills) + slot_bonus + extra };
                if let Some(def) = crate::data::warframes::ability(&ability).filter(|a| a.cost_type.is_none()) {
                    self.energy_spent.push((t, def.energy_cost * (2. - self.spec.efficiency).max(0.25)));
                }
                self.casts += 1;
                CAST_SECONDS_UNMEASURED / crate::rules::sim::time_divisor(1.0 + self.casting_speed_now(t) + page_bonus)
            }
            Action::Cast { ability } => self.cast(&ability, t, kills),
            _ => 0.0,
        }
    }

    /// CAST A BUFF: resolved at the strength of this instant, for the ability's
    /// own duration times the frame's, replacing the window it had.
    fn cast(&mut self, id: &str, t: f64, kills: u32) -> f64 {
        let spec = self.spec.clone();
        let Some(def) = abilities::get(id) else { return 0.0 };
        let Some(pick) = spec
            .picks
            .iter()
            .filter(|p| p.id == id)
            .max_by(|a, b| {
                a.strength
                    .unwrap_or(spec.strength)
                    .total_cmp(&b.strength.unwrap_or(spec.strength))
            })
        else {
            return 0.0;
        };
        let page_bonus = if self.spectral_pages > 0 {
            self.spectral_pages -= 1;
            0.50
        } else {
            0.0
        };
        let strength = pick
            .strength
            .unwrap_or_else(|| self.strength_now(t, kills) + spec.slot_bonus_for(id))
            + self.spend_cast_bonus(id)
            + page_bonus;
        let duration = spec.duration + page_bonus;
        let casting_speed = self.casting_speed_now(t) + page_bonus;
        // THE WINDOW IS THE CARD'S DURATION × THE FRAME'S, not a typed one:
        // a cast lasts what the build makes it last.
        let window = def.duration_seconds.map(|d| d * duration).or(pick.duration_seconds).unwrap_or(f64::INFINITY);
        let augments: Vec<&str> = spec.augments.iter().map(String::as_str).collect();
        let caster = Caster {
            strength,
            duration,
            efficiency: spec.efficiency,
            casting_speed_bonus: casting_speed,
            augments: &augments,
            slot_strength_bonus: [0.0; 4],
            ability_slots: &[],
        };
        let one = AbilityPick { id: def.id, duration_seconds: Some(window), element: pick.element.as_deref(), strength: None };
        let Some(mut cast) = abilities::resolve(&[one], &caster, spec.weapon_class, spec.weapon_slot).into_iter().next()
        else {
            return 0.0;
        };
        if let Some(delay) = def.recast_delay_seconds {
            self.recast_ready.insert(def.id, t + delay);
        }
        cast.starts_at_seconds = t;
        cast.ends_at_seconds = t + window;
        // THE CAP IS THIS CAST'S: "up to a maximum of double the ability's
        // duration after mods" (W`Eternal_War`), counted from when it opened.
        cast.extend_cap_seconds += t;
        let busy = if cast.interrupts_fire { cast.cast_seconds } else { 0.0 };
        let mut live = self.live.lock().expect("one run, one thread");
        for old in live.iter_mut().filter(|a| a.id == id && a.ends_at_seconds > t) {
            old.ends_at_seconds = t;
        }
        if let Some(cost) = cast.energy_cost.filter(|&c| c > 0.) {
            self.energy_spent.push((t, cost));
        }
        live.push(cast);
        self.casts += 1;
        busy
    }

    /// **A MELEE KILL LENGTHENS THE WINDOW IT LANDS IN** (Eternal War): every
    /// window with an augment that grows, live now, by the kills since the last
    /// call, up to its cap. A kill while it is down lengthens nothing.
    fn grow(&mut self, t: f64, kills: u32) {
        let fresh = kills.saturating_sub(self.kill_mark);
        self.kill_mark = kills;
        if fresh == 0 || self.spec.weapon_slot != "melee" {
            return;
        }
        let mut live = self.live.lock().expect("one run, one thread");
        for a in live.iter_mut().filter(|a| a.extend_per_melee_kill_seconds > 0.0 && a.live_at(t)) {
            a.ends_at_seconds =
                (a.ends_at_seconds + f64::from(fresh) * a.extend_per_melee_kill_seconds).min(a.extend_cap_seconds);
        }
    }

    /// **THE FRAME'S TURN, between shots**: grow what the kills grew, then the
    /// first rule that acts now acts. Returns the seconds the weapon waits, or
    /// `None` when nothing acted; the caller asks again until it is `None`.
    pub fn act(&mut self, t: f64, kills: u32) -> Option<f64> {
        self.grow(t, kills);
        (0..self.spec.rules.len()).find(|&k| self.wants(k, t, kills)).map(|k| self.perform(k, t, kills))
    }

    /// **THE CASTS MADE SINCE THE LAST ASK** — what the fight pays an "On
    /// Ability Cast" pile (`BuffTrigger::AbilityCast`) for.
    pub fn take_casts(&mut self) -> u32 {
        std::mem::take(&mut self.casts)
    }

    /// Enemy/wielder events emitted by Operator turns since the last drain.
    pub fn take_operator_events(&mut self) -> Vec<OperatorEvent> {
        std::mem::take(&mut self.op_events)
    }

    /// Every act due at `t`, back to back; the time the weapon is free again.
    pub fn act_all(&mut self, mut t: f64, kills: u32) -> f64 {
        for _ in 0..ACTS_PER_CALL {
            match self.act(t, kills) {
                Some(s) => t += s,
                None => break,
            }
        }
        t
    }
}

/// THE SPEC A REQUEST'S LIST AND FRAME MAKE, with the planned rules pulled out.
#[allow(clippy::too_many_arguments)]
pub fn spec(
    apl: &Apl,
    caster: &Caster<'_>,
    picks: &[AbilityPick<'_>],
    assumed: &[ActiveAbility],
    school: &str,
    summoned_by: Option<&str>,
    weapon_class: &'static str,
    weapon_slot: &'static str,
    arcanes: &CastArcanes,
) -> FrameSpec {
    FrameSpec {
        rules: apl.0.iter().filter(|r| r.action.is_planned()).map(|r| (r.action.clone(), r.when.clone())).collect(),
        strength: caster.strength,
        slot_strength_bonus: caster.slot_strength_bonus,
        ability_slots: caster.ability_slots.to_vec(),
        duration: caster.duration,
        efficiency: caster.efficiency,
        casting_speed_bonus: caster.casting_speed_bonus,
        augments: caster.augments.iter().map(|a| (*a).to_string()).collect(),
        picks: picks
            .iter()
            .map(|p| Pick {
                id: p.id.to_string(),
                duration_seconds: p.duration_seconds,
                element: p.element.map(str::to_string),
                strength: p.strength,
            })
            .collect(),
        assumed: assumed.to_vec(),
        school: school.to_string(),
        artifact_arcane: None,
        enemies_in_arena: 1,
        summoned_by: summoned_by.map(str::to_string),
        weapon_class,
        weapon_slot,
        arcanes: arcanes.clone(),
    }
}

#[cfg(test)]
mod tests;
