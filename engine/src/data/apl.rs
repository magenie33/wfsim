// SPDX-License-Identifier: AGPL-3.0-or-later
//! **THE ACTION PRIORITY LIST — what the player is DOING, as an ordered list.**
//!
//! This simulator has always executed a priority list; the list was written in
//! Rust and there were four of them. A weapon's MODE says it out loud —
//! *"a policy over its forms … what you do with those forms for three hundred
//! seconds"* (`data::weapons::play_modes`) — and `PlayMode::Cycle` is a rule
//! list in prose: fill the gauge in the form you can hold, spend it in the
//! other, come back.
//!
//! So a mode IS an APL, and this is that concept made first-class, on SimC's
//! shape: **scan top down, the first rule whose condition holds is what you do,
//! and the last rule is the one that always holds.**
//!
//! **THE LIST IS SCANNED BETWEEN SHOTS, NEVER INSIDE ONE.** A shot resolves
//! whole — every pellet of its multishot — and only then is the next action
//! chosen. That is what makes the gauge OVERSHOOT, which is the real thing: a
//! 7-pellet shot into a 30-charge gauge arrives at 35, and the shot that
//! crossed the line was fired in the form you were already in.
//!
//! **THE FIGHT EXECUTES THIS.** Every reload, every transmute and every shot is
//! the list's call: the loop scans the list at each point it acts, so a rule
//! inserted above `reload` stops the reload from happening.
//!
//! **A HEAVY ATTACK IS PRESSED EITHER ALWAYS OR ON THE FLASH, AND THERE IS NO
//! THIRD WAY.** `heavy` as the list's last rule is the build that presses it all
//! engagement; `heavy,if=tennokai` is the one swing the window converts. A rule
//! that pressed it on a combo count is not a build anyone plays, so the
//! vocabulary has no such condition and `an_unknown_action_or_condition_is_refused`
//! keeps it out. Arming a melee Incarnon is therefore not the list's: its gauge
//! reads 0, so no rule can take the swing that arms it away.
//!
//! NOT A TEXT EXPRESSION, deliberately. SimC's conditions are strings parsed at
//! load, and a typo there reads as a rule that simply never fires. Every
//! condition here is a TYPED field, refused at load when it names something
//! this engine does not have — and it is still printed the way SimC writes it,
//! `warcry,if=buff.warcry.remains<2`, because that is the form a reader knows.

use serde::Deserialize;

/// What a rule does when its condition holds.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    // ---- ONE PRESS OF ONE INPUT, and the list ends with whichever of these
    // the mode is played on -------------------------------------------------
    //
    // NAMED FOR THE INPUT AND NOT FOR WHAT IT PRODUCES, the same rule
    // `model::FormKind` states for its melee half: a stance names its neutral
    // combo (Crushing Ruin calls it Raging Whirlwind) and the next stance names
    // it something else, while the button does not change. One action per form
    // kind, which `every_form_kind_is_one_input` pins.
    /// The ordinary trigger. Also what a TRANSFORMED weapon is fired on — an
    /// Incarnon form is a state you are in, not a button you press.
    Shoot,
    /// A drawn shot, where holding is a different press from tapping.
    Charged,
    /// The second trigger, and the two further pulls a weapon that CYCLES
    /// triggers has (`FormKind::SemiAuto`).
    AltFire,
    AttemptAltFire,
    MagazineBurst,
    SemiAuto,
    Auto,
    /// The trigger pulled while aiming, on a weapon whose aim picks the mode
    /// (`FormKind::Aimed`).
    Aimed,
    /// The stance's four ground combos, by the input that starts them. The
    /// fight plays the whole combo out; the list names the press.
    Neutral,
    Forward,
    Block,
    BlockForward,
    /// Slide attack, heavy attack, heavy slam — each its own press.
    Slide,
    Heavy,
    HeavySlam,
    /// A glaive's throw, quick or held to the full charge — each its own press.
    Throw,
    ChargedThrow,
    /// An ability's weapon swung by its cast, the key tapped or held
    /// (`FormKind::TapCast`, Shattered Lash).
    TapCast,
    HoldCast,
    /// THE HEAVY ATTACK WHILE THE GLAIVE IS IN FLIGHT: *"it can be activated
    /// while the thrown weapon is in flight, resulting in an explosion that
    /// deals Heavy Attack damage and returns the weapon to the user's hand"*
    /// (wiki, Melee). Possible only then — `Now::glaive_in_flight` — so it sits
    /// ABOVE the throw and is passed over between throws.
    Detonate,
    /// Recall a flying glaive without detonating it (M129).
    Recall,
    /// Put a magazine in.
    Reload,
    /// Finish a reload inside its active reload window (Reconifex).
    PerfectReload,
    /// PUT THE WEAPON IN ANOTHER MODE ITS ALTERNATE FIRE TOGGLES, inside the
    /// fight: the weapon's `mode_switch_seconds` on the reload clock, no shot
    /// while it runs. The same word the precombat list uses, where it is free.
    SwitchMode { form: String },
    /// STOP FIRING AND LET THE BATTERY REFILL, all the way: a battery waits
    /// out its delay whatever the gap, so the longest refill buys the most
    /// firing for the wait, and a full one is the longest there is. Not a
    /// reload — nothing keyed to one fires.
    Recharge,
    /// Go into the other form, and come back out of it. TWO ACTIONS AND NOT
    /// ONE: the record logs a transmute's two ends separately, and a list that
    /// said only "transform" would mean different things on different lines —
    /// which is also what makes leaving EARLY expressible, since a rule can
    /// name the way out without naming the way in.
    TransformIn,
    TransformOut,
    /// Cast a Warframe ability (`data/abilities/<id>.yaml`), or the one that
    /// summons this weapon (`summoned_by`). It costs the time it roots the frame.
    Cast { ability: String },
    /// ONE TRIP TO THE OPERATOR AND BACK — Transference out, one or more
    /// Operator actions (Chained Sling, Ability 1/2, Slam, Finisher, or Tauron
    /// Strike), and Transference back.
    Operator {
        #[serde(default)]
        sling: bool,
        #[serde(default)]
        ability: bool,
        #[serde(default)]
        ability2: bool,
        #[serde(default)]
        slam: bool,
        #[serde(default)]
        finisher: bool,
        #[serde(default)]
        tauron: bool,
    },
}

impl Action {
    /// **THE FRAME'S, NEVER THE WEAPON'S.** What the frame and its Operator do
    /// is decided by the frame's own turn (`data::casting::FrameRuntime`), so the
    /// shot loop's scan skips these rules; a held condition on one must not stop
    /// a reload.
    pub fn is_planned(&self) -> bool {
        matches!(self, Action::Cast { .. } | Action::Operator { .. })
    }

    /// A MELEE PRESS — a swing has no magazine, so a list played on one has
    /// no reload line to print.
    pub fn is_swing(&self) -> bool {
        matches!(
            self,
            Action::Neutral
                | Action::Forward
                | Action::Block
                | Action::BlockForward
                | Action::Slide
                | Action::Heavy
                | Action::HeavySlam
                | Action::Throw
                | Action::ChargedThrow
                | Action::TapCast
                | Action::HoldCast
                | Action::Detonate
                | Action::Recall
        )
    }
}

impl Action {
    /// **THE PRESS THAT FIRES THIS FORM.** One per form kind and no choices:
    /// the vocabulary and `model::FormKind` are the same set of inputs said
    /// twice, and `every_form_kind_is_one_input` refuses a drift between them.
    ///
    /// `Incarnon` answers `Shoot` because it is the one kind that is not an
    /// input at all — you are IN the form, and what you press is the trigger.
    pub fn firing(form: crate::model::FormKind) -> Self {
        use crate::model::FormKind as F;
        match form {
            // …AND A MODE THE TOGGLE SELECTS, fired on the same trigger.
            F::Base | F::Incarnon | F::Heat | F::Electricity | F::Cold => Action::Shoot,
            F::Charged | F::FullDraw | F::PerfectRelease => Action::Charged,
            F::AltFire => Action::AltFire,
            F::SemiAuto => Action::SemiAuto,
            F::Auto => Action::Auto,
            F::Aimed => Action::Aimed,
            F::Neutral => Action::Neutral,
            F::Forward => Action::Forward,
            F::Block => Action::Block,
            F::BlockForward => Action::BlockForward,
            F::Slide => Action::Slide,
            F::Heavy => Action::Heavy,
            F::HeavySlam => Action::HeavySlam,
            F::Throw => Action::Throw,
            F::ChargedThrow => Action::ChargedThrow,
            F::TapCast => Action::TapCast,
            F::HoldCast => Action::HoldCast,
        }
    }
}

/// When a rule applies.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "if", rename_all = "snake_case", deny_unknown_fields)]
pub enum When {
    /// `if=always` — the fallback every list ends with.
    Always,
    /// `if=!can_fire` — the magazine is empty, or the weapon otherwise cannot
    /// fire this instant.
    CannotFire,
    /// `if=gauge.pct>=N` — the Incarnon gauge, as a share. `>=` and not `==`
    /// because the gauge arrives PAST the line it crossed, never on it.
    GaugeAtLeast { pct: f64 },
    /// `if=gauge.pct<=N` — spent, which is what ends a cycle's other half.
    GaugeAtMost { pct: f64 },
    /// `if=magazine.pct<=N` — the magazine is down to this share or less. What
    /// makes a reload BEFORE empty expressible, and on a weapon whose reload
    /// does something (the Catabolyst's grenade) that is a different attack.
    MagazineAtMost { pct: f64 },
    /// `if=buff.<ability>.remains<N` — the buff is down, or has less than this
    /// long to run. Zero means "only once it is actually down".
    BuffRemainsUnder { ability: String, seconds: f64 },
    /// `if=strength_gain` — a PLANNED cast done when its buff is down, and
    /// again when a cast NOW would snapshot more strength than the running one
    /// — but only once every stacking source the frame carries is full, since a
    /// recast one stack in throws a window away. Never holds between shots.
    StrengthGain,
    /// `if=once` — a PLANNED action done once, at its turn, and never again:
    /// a sling whose strength only the summoning cast reads. Never holds
    /// between shots.
    Once,
    /// `if=battery.next_shot_empties` — the next shot would leave the battery
    /// at nothing, and an EMPTY battery is the long reload, not the refill.
    /// Read off the next shot's live cost, so ammo efficiency moves it and
    /// infinite ammo never makes it hold.
    BatteryWouldEmpty,
    /// `if=tennokai` — the Tennokai flash is up, and what it buys is ONE swing
    /// turned into a heavy attack that spends no combo. A condition and not a
    /// property of the heavy action, because on a form that already spends
    /// combo the flash pays the other way and no rule fires.
    Tennokai,
    /// `if=beacon.needed` — no homing beacon is active or in flight, and the magazine can pay for one.
    BeaconNeeded,
    /// `if=beacon.sent` — a homing beacon is active or already in flight.
    BeaconSent,
    /// `if=detonate.ready` — planted mines or stacked orbs are ready to detonate.
    DetonateReady,
    /// `if=orb.needed` — secondary orb/cube/disc is needed and magazine can pay for it.
    OrbNeeded,
    /// `if=orb.active` — secondary orb/cube/disc is deployed or magazine cannot pay for another.
    OrbActive,
    PrecisionAtLeast {
        stacks: u32,
    },
    FerocityAtLeast {
        stacks: u32,
    },
}

/// One line of the list.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub action: Action,
    /// Tagged `if` inside, because that is SimC's word for a condition.
    pub when: When,
}

impl Rule {
    /// The line as SimC would write it, which is what the page shows and what a
    /// reader can paste into a report.
    pub fn to_simc(&self) -> String {
        let act = match &self.action {
            Action::Cast { ability } => ability.clone(),
            Action::Operator { sling, ability, ability2, slam, finisher, tauron } => {
                let mut parts: Vec<&str> = Vec::new();
                if *sling { parts.push("sling"); }
                if *ability { parts.push("ability"); }
                if *ability2 { parts.push("ability2"); }
                if *slam { parts.push("slam"); }
                if *finisher { parts.push("finisher"); }
                if *tauron { parts.push("tauron"); }
                if parts.is_empty() {
                    "operator".into()
                } else {
                    format!("operator_{}", parts.join("_"))
                }
            }
            Action::Shoot => "shoot".into(),
            Action::Charged => "charged".into(),
            Action::AltFire => "alt_fire".into(),
            Action::AttemptAltFire => "attempt_alt_fire".into(),
            Action::MagazineBurst => "magazine_burst".into(),
            Action::SemiAuto => "semi_auto".into(),
            Action::Auto => "auto".into(),
            Action::Aimed => "aimed".into(),
            Action::Neutral => "neutral".into(),
            Action::Forward => "forward".into(),
            Action::Block => "block".into(),
            Action::BlockForward => "block_forward".into(),
            Action::Slide => "slide".into(),
            Action::Heavy => "heavy".into(),
            Action::HeavySlam => "heavy_slam".into(),
            Action::Throw => "throw".into(),
            Action::ChargedThrow => "charged_throw".into(),
            Action::TapCast => "tap_cast".into(),
            Action::HoldCast => "hold_cast".into(),
            Action::Detonate => "detonate".into(),
            Action::Recall => "recall".into(),
            Action::Reload => "reload".into(),
            Action::PerfectReload => "perfect_reload".into(),
            Action::Recharge => "recharge".into(),
            Action::SwitchMode { form } => format!("switch_mode,form={form}"),
            Action::TransformIn => "transform_in".into(),
            Action::TransformOut => "transform_out".into(),
        };
        match &self.when {
            When::Always => act,
            When::CannotFire => format!("{act},if=!can_fire"),
            When::GaugeAtLeast { pct } => format!("{act},if=gauge.pct>={pct}"),
            When::GaugeAtMost { pct } => format!("{act},if=gauge.pct<={pct}"),
            When::MagazineAtMost { pct } => format!("{act},if=magazine.pct<={pct}"),
            When::BuffRemainsUnder { ability, seconds } => {
                format!("{act},if=buff.{ability}.remains<{seconds}")
            }
            When::Tennokai => format!("{act},if=tennokai"),
            When::BeaconNeeded => format!("{act},if=beacon.needed"),
            When::BeaconSent => format!("{act},if=beacon.sent"),
            When::DetonateReady => format!("{act},if=detonate.ready"),
            When::OrbNeeded => format!("{act},if=orb.needed"),
            When::PrecisionAtLeast { stacks } => format!("{act},if=precision>={stacks}"),
            When::FerocityAtLeast { stacks } => format!("{act},if=ferocity>={stacks}"),
            When::OrbActive => format!("{act},if=orb.active"),
            When::BatteryWouldEmpty => format!("{act},if=battery.next_shot_empties"),
            When::Once => format!("{act},if=once"),
            When::StrengthGain => format!("{act},if=strength_gain"),
        }
    }
}

/// THE LIST, in priority order. Empty is every fight this app has ever run.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(transparent)]
pub struct Apl(pub Vec<Rule>);

impl Apl {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Every ability this list can cast, in the order it first names them.
    pub fn abilities(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for r in &self.0 {
            if let Action::Cast { ability } = &r.action {
                if !out.contains(&ability.as_str()) {
                    out.push(ability);
                }
            }
        }
        out
    }

    /// **WHAT THE FRAME AND ITS OPERATOR DO** — every planned action, in list
    /// order (`data::casting` decides when each acts).
    pub fn planned(&self) -> Vec<&Action> {
        self.0.iter().filter(|r| r.action.is_planned()).map(|r| &r.action).collect()
    }

    /// The list the shot loop scans: everything but [`Self::planned`].
    pub fn between_shots(&self) -> Apl {
        Apl(self.0.iter().filter(|r| !r.action.is_planned()).cloned().collect())
    }

    /// The list as SimC writes one.
    pub fn to_simc(&self) -> String {
        self.0.iter().map(Rule::to_simc).collect::<Vec<_>>().join("\n")
    }

    /// **WHAT THE PLAYER DOES NOW** — the first rule that holds, and `Shoot`
    /// when none does, which is also what an empty list answers.
    ///
    /// A RULE WHOSE ACTION IS NOT POSSIBLE IS SKIPPED, not taken and refused:
    /// you cannot go into a form you are already in, and the scan has to carry
    /// on to the rule that says what you do instead. Without it every fight
    /// would open on `transform_out,if=gauge.pct<=0`, the base form's gauge
    /// being empty at the start of every engagement.
    pub fn pick(&self, now: &Now<'_>) -> Action {
        self.pick_rule(now).map_or(Action::Shoot, |r| r.action.clone())
    }

    /// **THE RULE ITSELF**, for a caller that has to tell two lines with the
    /// same action apart — `heavy,if=tennokai` on a light combo is a different
    /// swing from the `heavy` a heavy-attack build presses all engagement.
    pub fn pick_rule(&self, now: &Now<'_>) -> Option<&Rule> {
        for r in &self.0 {
            let possible = match &r.action {
                Action::AltFire => now.can_alt_fire,
                Action::MagazineBurst => now.can_fire,
                Action::AttemptAltFire => now.gauge_pct > 0.0 && now.in_base_form,
                Action::TransformIn => now.in_base_form,
                Action::TransformOut => !now.in_base_form,
                // A FULL MAGAZINE CANNOT BE RELOADED, so a rule that would is
                // passed over like a transmute into a form already held.
                Action::Reload => now.magazine_pct < 1.0 - 1e-9,
                Action::PerfectReload => now.can_perfect_reload && now.magazine_pct < 1.0 - 1e-9,
                // …AND A GLAIVE IN THE HAND CANNOT BE DETONATED.
                Action::Detonate | Action::Recall => now.glaive_in_flight,
                // …AND A MODE CAN BE SWITCHED TO ONLY FROM THE OTHER ONE.
                Action::SwitchMode { form } => now.switch_to == Some(form.as_str()),
                _ => true,
            };
            if !possible {
                continue;
            }
            let holds = match &r.when {
                When::Always => true,
                When::CannotFire => !now.can_fire,
                When::GaugeAtLeast { pct } => now.gauge_pct >= *pct,
                When::GaugeAtMost { pct } => now.gauge_pct <= *pct,
                When::MagazineAtMost { pct } => now.magazine_pct <= *pct,
                When::BuffRemainsUnder { ability, seconds } => (now.remaining)(ability) < *seconds,
                When::Tennokai => now.tennokai,
                When::BeaconNeeded => now.beacon_needed,
                When::BeaconSent => now.beacon_sent,
                When::DetonateReady => now.detonate_ready,
                When::OrbNeeded => now.orb_needed,
                When::OrbActive => now.orb_active,
                When::PrecisionAtLeast { stacks } => now.paired_charges[0] >= *stacks,
                When::FerocityAtLeast { stacks } => now.paired_charges[1] >= *stacks,
                When::BatteryWouldEmpty => now.battery_would_empty,
                When::Once | When::StrengthGain => false,
            };
            if holds {
                return Some(r);
            }
        }
        None
    }

    /// **IS THIS THE ACTION THE LIST CALLS FOR?** — what the fight asks at each
    /// point it acts.
    ///
    /// Through [`Self::pick`] and never by looking for the rule, so the LIST'S
    /// ORDER decides: a rule inserted above `reload` stops the reload from
    /// happening that instant, which is the whole of what a priority list is.
    pub fn wants(&self, action: &Action, now: &Now<'_>) -> bool {
        self.pick(now) == *action
    }
}

/// **THE FACTS A CONDITION MAY READ**, and nothing else.
///
/// A closed set on purpose: it is what stops a rule asking a question the fight
/// cannot answer, and it is the list that grows when a new condition is worth
/// having. The fight fills it; this module never learns how a gauge is kept.
pub struct Now<'a> {
    pub can_fire: bool,
    /// An earned alternate is unavailable until its gauge is full; a free one is ready.
    pub can_alt_fire: bool,
    /// **HOW MUCH OF THE EARNED FORM YOU HAVE LEFT, OR HOW MUCH OF THE NEXT ONE
    /// YOU HAVE EARNED** — one number, because a cycle only ever asks one
    /// question. In the form you can HOLD it fills 0 → 1; in the earned form it
    /// drains 1 → 0, whether what drains is a charge magazine or a clock.
    ///
    /// NOT CAPPED AT 1: the shot that fills it pays in whole pellets, so 35
    /// charges into a 30-charge gauge is 1.17, and a rule reading a clamped
    /// value could not tell a full gauge from an overfilled one.
    pub gauge_pct: f64,
    /// THE ACTIVE MAGAZINE'S SHARE LEFT, 0 to 1 — 1 on anything with no magazine,
    /// which is also what makes a reload impossible there.
    pub magazine_pct: f64,
    /// Is the Tennokai flash up — a melee-only fact, and `false` on every
    /// weapon and every instant that has no window open.
    pub tennokai: bool,
    /// The form a `switch_mode` can go to from here — `None` on a fight that
    /// holds one form.
    pub switch_to: Option<&'a str>,
    /// Would the next shot empty a BATTERY — `false` on every magazine that is
    /// not one, where nothing refills on its own.
    pub battery_would_empty: bool,
    /// Is a thrown glaive in the air — what makes `detonate` possible at all.
    /// `false` everywhere but the instant a throw arrives.
    pub glaive_in_flight: bool,
    /// Which half of a cycle the player is in — `true` on a weapon with no
    /// other form at all. A transmute's two ends are each possible from exactly
    /// one of them, which is what [`Apl::pick`] reads it for.
    pub in_base_form: bool,
    pub can_perfect_reload: bool,
    pub beacon_needed: bool,
    pub beacon_sent: bool,
    pub detonate_ready: bool,
    pub orb_needed: bool,
    pub orb_active: bool,
    pub paired_charges: [u32; 2],
    /// How long a named ability's buff has left, 0 when it is down.
    pub remaining: &'a dyn Fn(&str) -> f64,
}

/// **WHAT THE FIGHT ITSELF CONTRIBUTES TO THE LIST** — the three facts that
/// decide its own half, and nothing a rule reads at run time.
pub struct Shape {
    /// The press this mode is played on (`Action::firing`).
    pub attack: Action,
    /// Is there a transmute to decide? The only mode with two forms in it.
    pub has_cycle: bool,
    /// Can the Tennokai flash turn a swing into a heavy attack? False on a gun
    /// and on a form that already SPENDS combo, where the flash pays the other
    /// way round and no rule of this shape fires.
    pub tennokai_heavy: bool,
    /// Whether this weapon lays manual-detonation mines or grenades that alt-fire sets off.
    pub manual_detonate: bool,
}

/// **THE LIST A FIGHT RUNS**: what the player inserted, then the fight's own.
///
/// INSERTED RULES GO ON TOP, and that is what makes them do anything: the
/// fight's last rule is its attack, which always holds, so a cast written
/// below it is a cast that never happens. It is also what a cast MEANS — you
/// cast INSTEAD of attacking this instant, and pay the attack for it.
///
/// **THE FIGHT'S OWN HALF IS BUILT FROM WHAT IT IS, NOT FROM A MODE NAME.**
/// Which press, whether there is a transmute, whether a flash can convert a
/// swing: a name could disagree with any of them, and these cannot.
pub fn for_fight(inserted: &Apl, shape: &Shape) -> Apl {
    // A declared list with its primary fallback already states the complete priority.
    if inserted.0.iter().any(|r| r.action == shape.attack && r.when == When::Always) {
        return inserted.clone();
    }
    let rule = |action: Action, when: When| Rule { action, when };
    let mut out = inserted.0.clone();
    // FILL THE GAUGE IN THE FORM YOU CAN HOLD, SPEND IT IN THE OTHER, COME
    // BACK — `PlayMode::Cycle`'s own sentence, as two rules.
    if shape.has_cycle {
        out.push(rule(Action::TransformIn, When::GaugeAtLeast { pct: 1.0 }));
        out.push(rule(Action::TransformOut, When::GaugeAtMost { pct: 0.0 }));
    }
    // *"Performing a Heavy Attack or Heavy Slam during this flash"* — one swing
    // converted, and it outranks the combo because it REPLACES it.
    if shape.tennokai_heavy {
        let conv = if matches!(shape.attack, Action::Throw | Action::ChargedThrow) {
            Action::Detonate
        } else {
            Action::Heavy
        };
        if !out.iter().any(|r| r.action == conv) {
            let r = rule(conv, When::Tennokai);
            if let Some(idx) = out.iter().position(|x| x.action == Action::Recall) {
                out.insert(idx, r);
            } else {
                out.push(r);
            }
        }
    }
    if shape.manual_detonate && !out.iter().any(|r| r.action == Action::AltFire) {
        out.push(rule(Action::AltFire, When::DetonateReady));
    }
    if !shape.attack.is_swing() {
        out.push(rule(Action::Reload, When::CannotFire));
    }
    out.push(rule(shape.attack.clone(), When::Always));
    Apl(out)
}

/// **WHAT THE PLAYER DOES BEFORE THE FIGHT** — SimC's `actions.precombat`.
///
/// The list runs once, top to bottom, before the first shot, and every line of
/// it is free: no time passes and no enemy is in reach. So only what a player
/// does alone can be on it — switching the weapon's mode, casting, emptying a
/// magazine and reloading it — and a pile earned by hits or kills never is
/// (`BuffTrigger::is_precombat`). What it leaves standing is what the fight
/// opens on, which is the whole reason a buff opens anywhere but at zero.
#[derive(Debug, Clone, PartialEq)]
pub struct Precombat {
    pub action: PreAction,
    /// The buff the action is repeated for, and the count that ends it.
    pub until: Option<(String, u32)>,
}

/// One thing a player does before the fight.
#[derive(Debug, Clone, PartialEq)]
pub enum PreAction {
    Equip,
    /// Put the weapon in the form the fight is played in, by its Alternate
    /// Fire toggle.
    SwitchMode { form: &'static str },
    /// Any ability, cast once.
    Cast,
    /// Empty the magazine and reload it.
    ReloadFromEmpty,
    /// Reload a magazine that is not empty.
    Reload,
}

impl Precombat {
    /// The line as SimC writes one.
    pub fn to_simc(&self) -> String {
        let act = match &self.action {
            PreAction::SwitchMode { form } => format!("switch_mode,form={form}"),
            PreAction::Equip => "equip".into(),
            PreAction::Cast => "cast".into(),
            PreAction::ReloadFromEmpty => "reload_from_empty".into(),
            PreAction::Reload => "reload".into(),
        };
        match &self.until {
            Some((buff, n)) => format!("{act},until=buff.{buff}.stack>={n}"),
            None => act,
        }
    }

    /// The press that earns a trigger, for the triggers a player performs alone.
    pub fn earning(trigger: crate::model::BuffTrigger) -> Option<PreAction> {
        use crate::model::BuffTrigger as T;
        match trigger {
            T::Equip => Some(PreAction::Equip),
            T::ReloadFromEmpty => Some(PreAction::ReloadFromEmpty),
            T::ReloadComplete => Some(PreAction::Reload),
            T::AbilityCast => Some(PreAction::Cast),
            _ => None,
        }
    }
}

/// **THE FOUR MODE KINDS AS THE LISTS THEY ARE**, for a reader who has a mode
/// name and not a fight — the page, before a run has answered.
///
/// It is [`for_fight`] with the ordinary trigger and no flash, so the two
/// cannot drift: a mode kind says only whether there is a transmute.
pub fn preset(mode: &str) -> Option<Apl> {
    let has_cycle = match mode {
        "base" | "alternate" | "transformed" => false,
        "cycle" => true,
        _ => return None,
    };
    Some(for_fight(
        &Apl::default(),
        &Shape { attack: Action::Shoot, has_cycle, tennokai_heavy: false, manual_detonate: false },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now<'a>(remaining: &'a dyn Fn(&str) -> f64) -> Now<'a> {
        Now {
            can_alt_fire: true,
            can_fire: true,
            gauge_pct: 0.0,
            magazine_pct: 1.0,
            tennokai: false,
            battery_would_empty: false,
            switch_to: None,
            glaive_in_flight: false,
            in_base_form: true,
            can_perfect_reload: false,
            beacon_needed: false,
            beacon_sent: false,
            detonate_ready: false,
            orb_needed: false,
            orb_active: false,
            paired_charges: [0; 2],
            remaining,
        }
    }

    /// An ordinary gun: the trigger, and no flash to convert a swing.
    fn gun(has_cycle: bool) -> Shape {
        Shape { attack: Action::Shoot, has_cycle, tennokai_heavy: false, manual_detonate: false }
    }

    fn cast(id: &str, under: f64) -> Rule {
        Rule {
            action: Action::Cast { ability: id.into() },
            when: When::BuffRemainsUnder { ability: id.into(), seconds: under },
        }
    }

    /// **TOP DOWN, FIRST MATCH WINS, AND SHOOTING IS THE FALLBACK** — SimC's
    /// rule and the one the reader picked.
    #[test]
    fn the_first_rule_that_holds_is_what_the_player_does() {
        let apl = Apl(vec![cast("warcry", 2.0), cast("roar", 2.0)]);
        // Both down: the one nearer the top wins.
        assert_eq!(apl.pick(&now(&|_| 0.0)), Action::Cast { ability: "warcry".into() });
        // Warcry up, Roar down: the second rule.
        let up_warcry = |id: &str| if id == "warcry" { 30.0 } else { 0.0 };
        assert_eq!(apl.pick(&now(&up_warcry)), Action::Cast { ability: "roar".into() });
        // Both up: nothing to do but shoot, which no rule had to say.
        assert_eq!(apl.pick(&now(&|_| 30.0)), Action::Shoot);
        // …and an empty list is every fight this app has ever run.
        assert_eq!(Apl::default().pick(&now(&|_| 0.0)), Action::Shoot);
    }

    /// A LIST READS AS SimC WRITES ONE, because that is the form a reader knows.
    #[test]
    fn a_list_prints_the_way_simc_writes_one() {
        let apl = Apl(vec![
            cast("warcry", 2.0),
            Rule { action: Action::Shoot, when: When::Always },
        ]);
        assert_eq!(apl.to_simc(), "warcry,if=buff.warcry.remains<2\nshoot");
        assert_eq!(apl.abilities(), vec!["warcry"]);
    }

    /// A RULE NAMING SOMETHING THIS ENGINE DOES NOT HAVE IS REFUSED AT LOAD, so
    /// a typo cannot read as a rule that never fires — SimC's own failure.
    #[test]
    fn an_unknown_action_or_condition_is_refused() {
        let of = |y: &str| serde_norway::from_str::<Rule>(y);
        assert!(of("action: {do: cast, ability: warcry}
when: {if: always}
").is_ok());
        assert!(of("action: {do: shoot}
when: {if: always}
").is_ok());
        // An action nothing implements, a condition NOBODY WANTS, and a field
        // the rule does not have: each is a typo SimC would read as a rule that
        // never fires, and each is refused here instead.
        //
        // `combo_at_least` is the deliberate one: a heavy attack is pressed
        // either all engagement or on the Tennokai flash, so a rule gating it
        // on a combo count describes no build and stays out of the vocabulary.
        assert!(of("action: {do: channel, ability: warcry}
when: {if: always}
").is_err());
        assert!(of("action: {do: shoot}
when: {if: combo_at_least, n: 12}
").is_err());
        assert!(of("action: {do: shoot}
when: {if: always}
prio: 3
").is_err());
    }

    /// **THE FOUR MODES READ AS THE LISTS THEY ARE**, in the record's own
    /// vocabulary. This is the translation a reader checks BEFORE the fight is
    /// made to execute it — `mode` is a board axis, so being wrong here is
    /// every published row on that weapon moving.
    #[test]
    fn every_mode_is_a_list_and_it_reads_like_one() {
        assert_eq!(preset("base").unwrap().to_simc(), "reload,if=!can_fire\nshoot");
        // THE INCARNON CYCLE, which is the one that was never just "shoot":
        // go in when the gauge is full, come back out when it is spent.
        assert_eq!(
            preset("cycle").unwrap().to_simc(),
            "transform_in,if=gauge.pct>=1\ntransform_out,if=gauge.pct<=0\nreload,if=!can_fire\nshoot"
        );
        // EVERY MODE THE WEAPONS DECLARE HAS ONE, or the translation is partial
        // and the day the fight reads these a weapon plays as a bare shoot.
        for m in ["base", "alternate", "transformed", "cycle"] {
            let apl = preset(m).unwrap_or_else(|| panic!("{m}"));
            assert!(matches!(apl.0.last().map(|r| &r.when), Some(When::Always)), "{m} ends with a fallback");
        }
        assert!(preset("no_such_mode").is_none());
    }

    /// **WHAT THE PLAYER INSERTS GOES ABOVE WHAT THE MODE ALREADY DOES**, or it
    /// does nothing: the mode ends in `shoot`, which always holds.
    #[test]
    fn an_inserted_rule_outranks_the_mode_and_an_empty_insert_changes_nothing() {
        let mine = Apl(vec![cast("warcry", 0.0)]);
        assert_eq!(
            for_fight(&mine, &gun(false)).to_simc(),
            "warcry,if=buff.warcry.remains<0\nreload,if=!can_fire\nshoot"
        );
        // NOTHING INSERTED IS THE FIGHT EVERY BOARD ROW WAS MEASURED UNDER, and
        // it has to be the mode's own list to the line.
        for m in ["base", "alternate", "transformed", "cycle"] {
            let cycles = m == "cycle";
            assert_eq!(for_fight(&Apl::default(), &gun(cycles)), preset(m).unwrap(), "{m}");
            assert!(for_fight(&Apl::default(), &gun(cycles)).abilities().is_empty(), "{m} casts nothing");
        }
        // …and the ability the fight casts is the one the inserted rule names.
        assert_eq!(for_fight(&mine, &gun(true)).abilities(), vec!["warcry"]);
    }

    #[test]
    fn alternate_readiness_is_an_execution_constraint_and_free_alternates_keep_priority() {
        let own = Apl(vec![
            Rule { action: Action::Reload, when: When::CannotFire },
            Rule { action: Action::AltFire, when: When::Always },
            Rule { action: Action::Shoot, when: When::Always },
        ]);
        assert_eq!(for_fight(&own, &gun(false)), own, "a complete list gains no duplicate fallback");
        let remains = |_: &str| 0.0;
        let mut current = now(&remains);
        assert_eq!(current.gauge_pct, 0.0);
        assert_eq!(own.pick(&current), Action::AltFire, "a free alternate needs no gauge");
        current.can_alt_fire = false;
        assert_eq!(own.pick(&current), Action::Shoot, "an unavailable alternate falls through");
    }

    /// **EVERY FORM KIND IS ONE INPUT, AND THE WORDS DO NOT COLLIDE.** The
    /// vocabulary and `model::FormKind` are the same set of presses said twice,
    /// so a kind that answered the wrong word would put a Magistar's slide
    /// attack on the list as a block combo. `Action::firing` matches
    /// exhaustively, which is what makes a NEW kind a compile error here.
    #[test]
    fn every_form_kind_is_one_input() {
        use crate::model::FormKind as F;
        let word = |f: F| Rule { action: Action::firing(f), when: When::Always }.to_simc();
        // The melee half is named for the BUTTON, and each button is its own.
        let melee = [F::Neutral, F::Forward, F::Block, F::BlockForward, F::Slide,
                     F::Heavy, F::HeavySlam, F::Throw, F::ChargedThrow, F::TapCast, F::HoldCast];
        let mut seen: Vec<String> = melee.iter().map(|f| word(*f)).collect();
        assert_eq!(seen, ["neutral", "forward", "block", "block_forward", "slide",
                          "heavy", "heavy_slam", "throw", "charged_throw", "tap_cast", "hold_cast"]);
        // …and a melee form's mode id IS that button (`play_modes::free_form_id`),
        // so the list a reader sees names the mode they picked.
        for f in melee {
            assert_eq!(word(f), f.id(), "{f:?}");
        }
        // THE TRIGGERS, and the one kind that is not a press at all: you are IN
        // the Incarnon form, and what you pull there is the ordinary trigger.
        assert_eq!(word(F::Base), "shoot");
        assert_eq!(word(F::Incarnon), "shoot");
        // A MODE THE TOGGLE SELECTS is no press of its own: it is the trigger.
        for f in [F::Heat, F::Electricity, F::Cold] {
            assert_eq!(word(f), "shoot", "{f:?}");
        }
        for f in [F::Charged, F::AltFire, F::SemiAuto, F::Auto, F::Aimed] {
            assert_eq!(word(f), f.id(), "{f:?}");
        }
        seen.extend(["shoot".into(), "charged".into(), "alt_fire".into(),
                     "semi_auto".into(), "auto".into(), "aimed".into(), "detonate".into(), "recall".into(), "perfect_reload".into()]);
        let mut sorted = seen.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), seen.len(), "two inputs share a word: {seen:?}");
    }

    /// **A MELEE LIST NAMES THE PRESS, AND THE FLASH OUTRANKS IT.** One swing
    /// converted into a heavy attack is what the Tennokai window buys, so the
    /// rule sits above the combo it replaces — and on a form that already
    /// spends combo there is no rule, because the flash pays the other way.
    #[test]
    fn a_melee_list_is_the_button_with_the_flash_above_it() {
        // NO RELOAD LINE: a swing has no magazine, and a line that can never
        // hold reads as a step the player takes.
        let neutral = Shape { attack: Action::Neutral, has_cycle: false, tennokai_heavy: true, manual_detonate: false };
        assert_eq!(for_fight(&Apl::default(), &neutral).to_simc(), "heavy,if=tennokai\nneutral");
        let light = Shape { attack: Action::Slide, has_cycle: false, tennokai_heavy: true, manual_detonate: false };
        assert_eq!(for_fight(&Apl::default(), &light).to_simc(), "heavy,if=tennokai\nslide");
        let heavy = Shape { attack: Action::Heavy, has_cycle: false, tennokai_heavy: false, manual_detonate: false };
        assert_eq!(for_fight(&Apl::default(), &heavy).to_simc(), "heavy");
        // AND THE TWO `heavy` LINES ARE TOLD APART BY THEIR CONDITION, which is
        // the only thing that distinguishes a converted swing from the press a
        // heavy build makes all engagement.
        let none = |_: &str| 0.0;
        let flash = Now { can_alt_fire: true, can_fire: true, gauge_pct: 0.0, magazine_pct: 1.0, tennokai: true, battery_would_empty: false, switch_to: None, glaive_in_flight: false,
                          in_base_form: true, can_perfect_reload: false, beacon_needed: false, beacon_sent: false, detonate_ready: false, orb_needed: false, orb_active: false, paired_charges: [0; 2], remaining: &none };
        let converted = |a: &Apl| a.pick_rule(&flash)
            .is_some_and(|r| r.action == Action::Heavy && r.when == When::Tennokai);
        assert!(converted(&for_fight(&Apl::default(), &light)), "the light combo converts");
        assert!(!converted(&for_fight(&Apl::default(), &heavy)), "a heavy build converts nothing");
    }

    /// A GAUGE CONDITION READS THE GAUGE, which is the fact the cycle turns on.
    #[test]
    fn the_cycle_turns_on_the_gauge() {
        let apl = preset("cycle").unwrap();
        let none = |_: &str| 0.0;
        // IN THE FORM THE GAUGE FILLS IN, which is where `transform_in` is the
        // question; the way back is asked from the other half, below.
        let at = |pct: f64| Now {
            can_alt_fire: true,
            can_fire: true,
            gauge_pct: pct,
            magazine_pct: 1.0,
            tennokai: false,
            battery_would_empty: false,
            switch_to: None,
            glaive_in_flight: false,
            in_base_form: true,
            can_perfect_reload: false,
            beacon_needed: false,
            beacon_sent: false,
            detonate_ready: false,
            orb_needed: false,
            orb_active: false,
            paired_charges: [0; 2],
            remaining: &none,
        };
        assert_eq!(apl.pick(&at(1.0)), Action::TransformIn, "full: go in");
        let spent = Now {
            can_alt_fire: true,
            can_fire: true,
            gauge_pct: 0.0,
            magazine_pct: 1.0,
            tennokai: false,
            battery_would_empty: false,
            switch_to: None,
            glaive_in_flight: false,
            in_base_form: false,
            can_perfect_reload: false,
            beacon_needed: false,
            beacon_sent: false,
            detonate_ready: false,
            orb_needed: false,
            orb_active: false,
            paired_charges: [0; 2],
            remaining: &none,
        };
        assert_eq!(apl.pick(&spent), Action::TransformOut, "spent: come back");
        // …AND THE WAY OUT IS NOT OFFERED IN THE FORM YOU WOULD BE LEAVING FROM
        // ANYWAY: a fight opens in the base form with an empty gauge, which is
        // `gauge.pct<=0` to the letter, and it must not read as "revert".
        assert_eq!(apl.pick(&at(0.0)), Action::Shoot, "empty gauge in base form: just shoot");
        assert_eq!(apl.pick(&at(0.5)), Action::Shoot, "filling: keep shooting");
        // AN OVERFILLED GAUGE IS THE ORDINARY CASE, not an edge one: the shot
        // that crossed the line paid in whole pellets and was fired in the form
        // the player was already in. 35 charges into a 30-charge gauge.
        assert_eq!(apl.pick(&at(35.0 / 30.0)), Action::TransformIn, "overfilled: still go in");
        // …AND THE OVERSHOOT REACHES THE RULE rather than being flattened to a
        // full gauge, which is the difference a capped value could not tell: a
        // rule asking for more than full fires at 35 charges and not at 30.
        let past_full = Apl(vec![Rule {
            action: Action::TransformIn,
            when: When::GaugeAtLeast { pct: 1.1 },
        }]);
        assert_eq!(past_full.pick(&at(35.0 / 30.0)), Action::TransformIn);
        assert_eq!(past_full.pick(&at(1.0)), Action::Shoot, "exactly full is not past full");
        // …AND AN EMPTY MAGAZINE IS A RELOAD WHATEVER THE GAUGE SAYS.
        let dry = Now {
            can_alt_fire: true,
            can_fire: false,
            gauge_pct: 0.5,
            magazine_pct: 0.0,
            tennokai: false,
            battery_would_empty: false,
            switch_to: None,
            glaive_in_flight: false,
            in_base_form: true,
            can_perfect_reload: false,
            beacon_needed: false,
            beacon_sent: false,
            detonate_ready: false,
            orb_needed: false,
            orb_active: false,
            paired_charges: [0; 2],
            remaining: &none,
        };
        assert_eq!(apl.pick(&dry), Action::Reload);
    }

    /// `magazine.pct<=N` reads the magazine, and a FULL magazine cannot be
    /// reloaded whatever the rule says — the scan passes over it to the next.
    #[test]
    fn a_reload_rule_reads_the_magazine_and_passes_over_a_full_one() {
        let apl = Apl(vec![
            Rule { action: Action::Reload, when: When::MagazineAtMost { pct: 0.5 } },
            Rule { action: Action::Reload, when: When::Always },
        ]);
        let none = |_: &str| 0.0;
        let at = |pct: f64| Now { can_alt_fire: true, can_fire: true, gauge_pct: 0.0, magazine_pct: pct, tennokai: false, battery_would_empty: false, switch_to: None, glaive_in_flight: false, in_base_form: true, can_perfect_reload: false, beacon_needed: false, beacon_sent: false, detonate_ready: false, orb_needed: false, orb_active: false, paired_charges: [0; 2], remaining: &none };
        assert_eq!(apl.pick_rule(&at(0.4)).map(|r| &r.when), Some(&When::MagazineAtMost { pct: 0.5 }));
        assert_eq!(apl.pick_rule(&at(0.8)).map(|r| &r.when), Some(&When::Always), "only the second holds");
        assert_eq!(apl.pick(&at(1.0)), Action::Shoot, "a full magazine reloads nothing");
        assert_eq!(apl.0[0].to_simc(), "reload,if=magazine.pct<=0.5");
    }

    /// **`detonate` IS PASSED OVER BETWEEN THROWS AND TAKEN IN FLIGHT** — the
    /// glaive in the hand has nothing to set off, so the list throws.
    #[test]
    fn detonate_waits_for_the_glaive_in_the_air() {
        let apl = for_fight(
            &Apl(vec![Rule { action: Action::Detonate, when: When::Always }]),
            &Shape { attack: Action::ChargedThrow, has_cycle: false, tennokai_heavy: false, manual_detonate: false },
        );
        assert_eq!(apl.to_simc(), "detonate
charged_throw");
        let none = |_: &str| 0.0;
        let now = |flying: bool| Now { can_alt_fire: true, can_fire: true, gauge_pct: 0.0, magazine_pct: 1.0, tennokai: false,
                                       battery_would_empty: false, switch_to: None, glaive_in_flight: flying, in_base_form: true, can_perfect_reload: false, beacon_needed: false, beacon_sent: false, detonate_ready: false, orb_needed: false, orb_active: false, paired_charges: [0; 2], remaining: &none };
        assert_eq!(apl.pick(&now(false)), Action::ChargedThrow);
        assert_eq!(apl.pick(&now(true)), Action::Detonate);
    }

    /// **THE LIST READS AS SIMC WRITES A PRECOMBAT LIST.**
    #[test]
    fn a_precombat_line_reads_like_simc() {
        let line = |action, until: Option<(&str, u32)>| Precombat { action, until: until.map(|(b, n)| (b.to_string(), n)) };
        assert_eq!(line(PreAction::Cast, Some(("evo_multishot", 20))).to_simc(), "cast,until=buff.evo_multishot.stack>=20");
        assert_eq!(line(PreAction::ReloadFromEmpty, Some(("evo_reload_damage", 1))).to_simc(),
            "reload_from_empty,until=buff.evo_reload_damage.stack>=1");
        assert_eq!(line(PreAction::SwitchMode { form: "alt_fire" }, None).to_simc(), "switch_mode,form=alt_fire");
    }
}
