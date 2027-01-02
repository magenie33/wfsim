// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;
use crate::rules::space::MELEE_ARC_DEG;

#[wfsim_gas_macro::metered]
impl FightParams {
    pub fn scene_3d_error(&self) -> Option<&'static str> {
        let scene = self.scene_3d.as_ref()?;
        if scene.input().enemies.len() != self.others.len() + 1 {
            return Some("scene_3d needs one model per arena enemy");
        }
        if let Some(h) = self.homing {
            if ![
                h.initial_speed,
                h.maximum_speed,
                h.acceleration,
                h.turning_seconds,
                h.seek_distance,
                h.seek_cone_deg,
                h.minimum_flight_before_seek,
                h.collision_radius,
            ]
            .iter()
            .all(|v| v.is_finite())
                || h.initial_speed <= 0.
                || h.maximum_speed < h.initial_speed
                || h.acceleration < 0.
                || h.turning_seconds <= 0.
                || h.seek_distance < 0.
                || !(0.0..=180.0).contains(&h.seek_cone_deg)
                || h.minimum_flight_before_seek < 0.
                || h.collision_radius < 0.
            {
                return Some("invalid scene_3d homing inputs");
            }
        }
        if self.rebound_blast.is_some_and(|r| {
            !r.lifetime_seconds.is_finite()
                || r.lifetime_seconds < 0.
                || (r.lifetime_seconds == 0. && self.ballistics.is_none_or(|b| b.gravity_multiplier <= 0.))
                || !(0. ..=1.).contains(&r.restitution)
                || r.reflections > 64
                || self.projectile_speed_mps.is_none_or(|s| !s.is_finite() || s <= 0.)
                || self.radial.is_none()
        }) {
            return Some("scene_3d needs a valid rebound speed, lifetime and radial attack");
        }
        for seat in &self.also_acting {
            if let Some(error) = seat.scene_3d_error() {
                return Some(error);
            }
        }
        if let Some(cycle) = &self.cycle {
            if let Some(error) = cycle.base_form.scene_3d_error() {
                return Some(error);
            }
        }
        if let Some(toggle) = &self.toggle {
            if let Some(error) = toggle.other.scene_3d_error() {
                return Some(error);
            }
        }
        None
    }

    pub fn uses_melee_volume(&self) -> bool {
        self.form.is_melee()
            || self.follow_through.is_some()
            || self.melee_radius.is_some()
            || self.target_preference.is_some()
    }
    /// CAN WHAT THIS BODY DROPPED BE COLLECTED? In 3D scenes, pickup collection
    /// checks the three-dimensional Euclidean distance from the Warframe's hip
    /// bone (`GAME_C1_HIP1`) to the enemy's 3D drop origin; in planar scenes, it
    /// checks the surface-to-surface gap.
    pub fn drop_is_in_reach(&self, body_at: crate::rules::space::Vec2) -> bool {
        if !self.pickup_range_m.is_finite() {
            return true;
        }
        if let Some(scene) = &self.scene_3d {
            let wielder = scene.input().player.world.point(crate::rules::geometry::Vec3([0.; 3]));
            let scale = f64::from(scene.input().player.controller.scale);
            let hip = crate::rules::geometry::Vec3([
                wielder.0[0],
                wielder.0[1] + 1.09 * scale,
                wielder.0[2],
            ]);
            let drop_3d = if (self.target_at.x - body_at.x).abs() < 1e-6
                && (self.target_at.y - body_at.y).abs() < 1e-6
            {
                scene.root(0)
            } else if let Some((idx, _)) = self.others.iter().enumerate().find(|(_, o)| {
                (o.at.x - body_at.x).abs() < 1e-6 && (o.at.y - body_at.y).abs() < 1e-6
            }) {
                scene.root(idx + 1)
            } else {
                crate::rules::geometry::Vec3([body_at.x, wielder.0[1], body_at.y])
            };
            return hip.minus(drop_3d).length() <= self.pickup_range_m;
        }
        crate::rules::space::gap(self.player_at, body_at) <= self.pickup_range_m
    }

    /// Centre-to-centre distance in metres from the player to a body: 3D root
    /// distance when a 3D scene is bound, planar coordinate distance otherwise.
    pub(super) fn player_distance_m(&self, body_index: usize, body_at: crate::rules::space::Vec2) -> f64 {
        if let Some(scene) = self.scene_3d.as_ref().filter(|s| body_index < s.input().enemies.len()) {
            let wielder = scene.input().player.world.point(crate::rules::geometry::Vec3([0.; 3]));
            scene.root(body_index).minus(wielder).length()
        } else {
            self.player_at.distance(body_at)
        }
    }

    /// WHO FIRES IN THIS FIGHT, seat for seat with [`RunResult::dealt`] and
    /// with the record's `combatant` — the combatant roster, the exact
    /// counterpart of the body roster a formation names.
    ///
    /// ONE WRITER, like [`Self::buff_roster`]. Every reader — the report, the
    /// replay's frames, the record's rows — joins on these ids, so a seat that
    /// starts firing and is not named here is damage nobody can attribute.
    ///
    /// Stable English slugs, never translated: the same rule every id in
    /// `data/` follows, and the page resolves them to names of its own.
    pub fn combatant_ids(&self) -> Vec<String> {
        // A SEAT IS NAMED BY WHERE IT SITS, because the engine does not know
        // what is in it. The page resolves these to names of its own, exactly
        // as it does for a body — which it can only do while each one is
        // DISTINCT, so they are numbered rather than sharing a word.
        let mut out = vec!["wielder".to_string()];
        out.extend((2..=self.also_acting.len() + 1).map(|n| format!("seat{n}")));
        out.truncate(crate::fight::MAX_COMBATANTS);
        out
    }

    /// THE SAME FIGHT WITH ONE MORE THING ACTING IN IT. Its params are
    /// resolved from the SAME arena, so every fight-level term — the foe, the
    /// level, the duration, the faction clock — agrees by construction rather
    /// than by a caller remembering to copy it.
    pub fn and_also(mut self, other: FightParams) -> Self {
        self.also_acting.push(other);
        self
    }

    /// Is this stat LOCKED at the weapon's default by an equipped mod?
    ///
    /// One reader for every live source, so "even negative effects" cannot end
    /// up meaning "every source the resolver happened to see".
    pub fn locks(&self, stat: &str) -> bool {
        self.locked_stats.contains(&stat)
    }

    /// EVERY configurable buff this build carries, as a [`BuffSeries`].
    ///
    /// Deliberately adjacent to [`Self::apply_buff_config`] and written in the
    /// same order off the same fields: the ids are one vocabulary shared by
    /// the config, the web's cards and the replay, and the way to keep three
    /// readers in step is to give them one writer. A buff that gains a config
    /// knob and not a roster entry would be configurable and invisible.
    pub fn buff_roster(&self) -> Vec<BuffSeries> {
        let mut out: Vec<BuffSeries> = Vec::new();
        // Every entry but one is a count out of a count; the exception says so
        // where it is pushed, beside the field it reads. A macro rather than a
        // closure so the one arm that pushes a whole `BuffSeries` can still
        // reach `out`.
        macro_rules! push {
            ($id:expr, $max:expr) => {
                out.push(BuffSeries::stacked($id.into(), $max))
            };
        }
        if self.frenzy {
            push!("frenzy", 1);
        }
        // UNCAPPED — 0 means "no ceiling", which the api and the UI both read
        // as such rather than as a maximum of zero.
        if self.arcane.enervate_rank.is_some() {
            push!("arcane:secondary_enervate", 0);
        }
        // MELEE INFLUENCE'S WINDOW, as a control. It is EARNED — a roll on an
        // Electricity status opens a clock — so a reader who wants to see what
        // the arcane is worth while it is open has to be able to say so, the
        // way every other earned buff on this bar can be said.
        if self.arcane.influence_chance > 0.0 {
            push!("arcane:melee_influence", 1);
        }
        if let Some(s) = &self.co_stack {
            push!("condition_overload", s.max_stacks);
        }
        if let Some(s) = &self.multishot_stack {
            push!("on_kill_multishot", s.max_stacks);
        }
        // READY RETALIATION HAS NO CARD any more. It was one while it was a
        // 6 s window that could be up or down; now it lasts exactly as long as
        // the reload that triggers it, which is not a state a player can be
        // caught without and not a stack count anyone can configure. A card
        // reading 0/1 for a perk that works every time would be a lie.
        // LINGERING JUDGEMENT, the same shape: a window that is open or not.
        if self.headshot_streak.is_some() {
            push!("evo_headshot_streak", 1);
        }
        if let Some(s) = &self.crit_chance_stack {
            push!("on_headshot_kill_cc", s.max_stacks);
        }
        // THE SHOT COMBO COUNTER — a buff by the same three tests: it is
        // gained on a trigger (a landing hit), it is lost on one (two seconds
        // without), and its count is a number a player can read off their own
        // reticle. UNCAPPED (0), because the tiers keep climbing and the wiki
        // gives no ceiling — the eighth is 11025 hits, which no fight reaches
        // and which is not a reason to invent a maximum.
        //
        // A hip-fired fight shows it too: the counter pays from the hip and
        // only an aimed hit builds it (M117), so a seeded count is still worth
        // its multiplier there while it decays.
        // BOTH FORMS ARE ASKED. In an Incarnon cycle the OUTER params are the
        // Incarnon panel's — `incarnon_cycle_from_panels` builds it that way —
        // so a counter declared on the base form is invisible from here, and
        // the Vectis Prime's card was missing for exactly that reason.
        // A MELEE INCARNON IS A BUFF AND IS DRAWN AS ONE — docs/MELEE.md §7.
        // Told apart by how it ENDS, which is what makes it one: a clock is a
        // buff's way out and a charge magazine is a form's.
        if self.cycle.as_ref().is_some_and(|c| matches!(c.ends, Ends::After(_))) {
            push!("melee_incarnon", 1);
        }
        // RAGE, in whole percent out of its cap — the gauge the game draws.
        if !self.combo_script.is_empty() && self.rage_open != Some((-1.0, false)) {
            if let Some(s) = crate::data::warframes::warframe(&self.tenno.id).and_then(|f| f.rage) {
                push!(crate::data::rage::BUFF_ID, (s.cap * 100.0).round() as u32);
            }
        }
        if self.sniper_combo.is_some()
            || self.cycle.as_ref().is_some_and(|c| c.base_form.sniper_combo.is_some())
        {
            push!("sniper_combo", 0);
        }
        if self.form.is_melee() {
            push!("melee_combo", MELEE_COMBO_MAX_POINTS);
        }
        // TENDRILS — the Ocucor's passive, and a buff by every test that
        // matters: it is gained on a trigger (a kill), it is lost on one (a
        // magazine event), and it has a cap. It is rostered only when a mod
        // READS it, because the count buys nothing on its own (the tendrils'
        // own damage is cosmetic on the beam's target) — a card for it with
        // no Sentient Surge equipped would move no number.
        if self.tendril_max > 0 && (self.crit_chance_per_tendril > 0.0 || self.sc_per_tendril > 0.0) {
            push!("tendrils", self.tendril_max);
        }
        if let Some(g) = &self.reload_grenade {
            let max = g.mutation_max_stacks();
            if max > 0 {
                push!("critical_mutation", max);
            }
        }
        // PYRANA PRIME'S SECOND GUN and the streak that buys it. The streak
        // never shows its last kill: that one turns into the gun.
        if let Some(s) = self.kill_streak_summon {
            push!(crate::model::KillStreakSummonSpec::STREAK_BUFF_ID, s.kills.saturating_sub(1));
            push!(crate::model::KillStreakSummonSpec::BUFF_ID, 1);
        }
        // EVERY stacking buff, by construction, deduplicated by id when one
        // card grants two brackets off the same stack count (Clip Delegation,
        // Reflex Draw, Twitch, Soft Hands).
        for b in &self.stacking_buffs {
            if !out.iter().any(|x| x.id == b.id) {
                push!(b.id, b.max_stacks);
            }
        }
        if self.crit_chance_on_headshot.is_some() {
            push!("on_headshot_cc", 1);
        }
        if self.on_weakpoint.is_some() {
            push!("on_weakpoint_element", 1);
        }
        if self.crit_damage_on_kill.is_some() {
            push!("on_kill_cd", 1);
        }
        if self.heavy_status.is_some_and(|s| s.duration_bonus > 0.0) {
            push!("heavy_status_duration", 1);
        }
        if self.base_damage_on_reload.is_some() {
            push!("on_reload_bd", 1);
        }
        if self.base_damage_on_eximus_weakpoint.is_some() {
            push!("on_eximus_weakpoint_bd", 1);
        }
        // HATA-SATYA's pile — a buff by the same three tests the tendrils pass
        // (gained on a trigger, lost on one, capped), with the trigger being a
        // hit rather than a kill. Its cap is the MOD's, not the weapon's, which
        // is why it rides the rate rather than being looked up.
        // …AND THE ONE ROW THAT IS DRAWN AS A NUMBER. Its ceiling is a value
        // DE published (500%) rather than a stack count, so the chart is of the
        // value — see [`StackValue`]. The scale is read off the same field the
        // ceiling came from, which is what stops the two from describing
        // different mods.
        if let Some(c) = self.crit_chance_per_hit {
            out.push(BuffSeries {
                id: "crit_per_hit".into(),
                max_stacks: c.max_stacks(),
                value: Some(StackValue { per_stack: c.per_stack, max: c.max_bonus, unit: "%" }),
            });
        }
        if self.fire_rate_on_reload.is_some() {
            push!("on_reload_fr", 1);
        }
        // One entry per ARCANE, not per grant — the same rule the cards
        // follow, and for the same reason: Frostbite's crit damage and
        // multishot are one stack count by construction.
        let arcane_id = self.arcane.id.clone();
        for spec in self.arcane.buffs.iter() {
            let owner = if spec.owner.is_empty() { &arcane_id } else { &spec.owner };
            let id = format!("arcane:{owner}");
            if !out.iter().any(|x| x.id == id) {
                push!(id, spec.max_stacks);
            }
        }
        out
    }

    /// Apply a per-buff configured policy onto the live specs: the card's
    /// stack count becomes the seed, and a LOCKED card OVERWRITES the buff's
    /// duration with [`crate::model::NO_TIMEOUT`].
    ///
    /// This function is the whole implementation of locking. Nothing downstream knows the concept: every clock in the
    /// sim is `expiry = now + duration`, so an infinite duration is a buff
    /// that earns normally and never falls off. The flag this replaced had to
    /// be re-read at every site that touched a stack count, and was missed at
    /// enough of them that "no timeout" could mean its own opposite.
    ///
    /// Weapon-scoped: recurses into the incarnon cycle's base form.
    pub fn apply_buff_config(&mut self, cfg: &BuffConfig) {
        if let Some(heavy) = self.melee_heavy.as_mut() { heavy.apply_buff_config(cfg); }
        for profile in self.melee_profiles.values_mut() { profile.apply_buff_config(cfg); }
        /// The buff's own duration, or none at all when the card is locked.
        fn clock(duration: f64, locked: bool) -> f64 {
            if locked {
                crate::model::NO_TIMEOUT
            } else {
                duration
            }
        }
        fn set_stack(s: &mut crate::model::StackSpec, cfg: &BuffConfig, id: &str) {
            if let Some(&(stacks, locked)) = cfg.get(id) {
                s.initial_stacks = stacks.min(s.max_stacks);
                s.duration = clock(s.duration, locked);
            }
        }
        fn set_timed(b: &mut crate::model::TimedBuff, cfg: &BuffConfig, id: &str) {
            if let Some(&(stacks, locked)) = cfg.get(id) {
                b.initial_active = stacks > 0;
                b.duration = clock(b.duration, locked);
            }
        }
        // Fevered Frenzy-style permanent stacks: no in-sim trigger, no
        // decay — the configured count is a STATIC multishot choice for the
        // whole run. `locked` is meaningless here (the stacks cannot move
        // either way) and is deliberately ignored.
        // Secondary Enervate: untimed and UNCAPPED, but CONSUMABLE — a big
        // crit resets the pile — so it starts at 0 by the same rule as every
        // timed buff, and the card can say otherwise.
        if self.arcane.enervate_rank.is_some() {
            if let Some(&(stacks, _)) = cfg.get("arcane:secondary_enervate") {
                self.enervate_stacks = stacks;
            }
        }
        if self.arcane.influence_chance > 0.0 {
            if let Some(&(stacks, locked)) = cfg.get("arcane:melee_influence") {
                // OPEN AT THE START, and LOCKED means it never shuts — which is
                // the arcane's ceiling rather than its average, and the reader
                // asked for it by locking it.
                self.influence_open = if locked {
                    Some(f64::INFINITY)
                } else if stacks > 0 {
                    Some(self.arcane.influence_seconds)
                } else {
                    None
                };
            }
        }
        if let Some(s) = self.co_stack.as_mut() {
            set_stack(s, cfg, "condition_overload");
        }
        if let Some(s) = self.multishot_stack.as_mut() {
            set_stack(s, cfg, "on_kill_multishot");
        }
        if let Some(s) = self.crit_chance_stack.as_mut() {
            set_stack(s, cfg, "on_headshot_kill_cc");
        }
        // The combo the run opens with. `locked` is the same reading the
        // tendrils give it: not a duration, but the statement that the thing
        // which ENDS this buff no longer does — here, the decay.
        if let Some(&(stacks, locked)) = cfg.get("sniper_combo") {
            self.combo_initial = stacks;
            self.combo_held = locked;
        }
        if self.form.is_melee() {
            if let Some(&(points, held)) = cfg.get("melee_combo") {
                self.melee_combo_initial = points.min(MELEE_COMBO_MAX_POINTS);
                self.melee_combo_held = held;
            }
        }
        // The tendril count, seeded like any stack count. `locked` cannot be a
        // duration here — a tendril has no clock, it is cleared by a magazine
        // event — so it lands on the thing that ENDS this buff instead, which
        // is the same statement everywhere else makes: nothing takes it away.
        if let Some(&(stacks, locked)) = cfg.get("tendrils") {
            self.tendrils_initial = stacks.min(self.tendril_max);
            self.tendrils_held = locked;
        }
        if let Some(s) = self.kill_streak_summon.as_mut() {
            use crate::model::KillStreakSummonSpec as K;
            if let Some(&(stacks, locked)) = cfg.get(K::BUFF_ID) {
                self.kill_streak_summon_opens_active = stacks > 0;
                s.duration_seconds = clock(s.duration_seconds, locked);
            }
            // A LOCKED STREAK never lapses: its clock is the window.
            if let Some(&(stacks, locked)) = cfg.get(K::STREAK_BUFF_ID) {
                self.kill_streak_opens_at = stacks.min(s.kills.saturating_sub(1));
                s.kill_window_seconds = clock(s.kill_window_seconds, locked);
            }
        }
        // Every stacking buff takes the same two knobs the Galvanized family
        // does, and takes them by ID — so a buff the data adds is configurable
        // without a line here.
        for b in self.stacking_buffs.iter_mut() {
            if let Some(&(stacks, locked)) = cfg.get(b.id) {
                b.initial_stacks = stacks.min(b.max_stacks);
                b.duration = clock(b.duration, locked);
            }
        }
        // A MELEE INCARNON TAKES THE SAME TWO KNOBS, and they land where the
        // rule says they land (docs/BUFFS.md): STACKS is what the run opens
        // with — you walked in with it up, which the game allows because the
        // window survives holstering — and NO TIMEOUT is the DURATION, so a
        // locked window simply never closes.
        if let Some(cy) = self.cycle.as_mut() {
            if let Ends::After(seconds) = cy.ends {
                if let Some(&(stacks, locked)) = cfg.get("melee_incarnon") {
                    cy.starts_primed = stacks >= 1;
                    cy.ends = Ends::After(clock(seconds, locked));
                }
            }
        }
        // RAGE TAKES THEM AS PERCENT: what the fight opens at, and a lock that
        // stops the decay.
        if let Some(&(stacks, locked)) = cfg.get(crate::data::rage::BUFF_ID) {
            self.rage_open = Some((f64::from(stacks) / 100.0, locked));
        }
        if let Some(b) = self.crit_chance_on_headshot.as_mut() {
            set_timed(b, cfg, "on_headshot_cc");
        }
        // LEADED GAS is one clock and both stats, so one card switches both.
        if let Some(&(stacks, locked)) = cfg.get("on_weakpoint_element") {
            self.weakpoint_open = Some((stacks > 0, locked));
        }
        if let Some(b) = self.crit_damage_on_kill.as_mut() {
            set_timed(b, cfg, "on_kill_cd");
        }
        if let Some(s) = self.heavy_status.as_mut() {
            if let Some(&(stacks, locked)) = cfg.get("heavy_status_duration") {
                s.initial_active = stacks > 0;
                s.duration_seconds = clock(s.duration_seconds, locked);
            }
        }
        if let Some(b) = self.fire_rate_on_reload.as_mut() {
            set_timed(b, cfg, "on_reload_fr");
        }
        // Deadly Efficiency. It is in `buff_roster` and it gets a card, so
        // this arm is what makes that card mean anything — without it both
        // knobs were read, drawn, and dropped.
        if let Some(b) = self.base_damage_on_reload.as_mut() {
            set_timed(b, cfg, "on_reload_bd");
        }
        if let Some(b) = self.base_damage_on_eximus_weakpoint.as_mut() {
            set_timed(b, cfg, "on_eximus_weakpoint_bd");
        }
        // The pile's opening count, seeded like the tendrils' — `locked` cannot
        // be a duration here either, because this buff has no clock: what ends
        // it is the reload.
        if let Some(c) = self.crit_chance_per_hit {
            if let Some(&(stacks, locked)) = cfg.get("crit_per_hit") {
                self.crit_chance_per_hit_initial_stacks = stacks.min(c.max_stacks());
                self.crit_chance_per_hit_held = locked;
            }
        }
        if let Some(g) = self.reload_grenade.as_mut() {
            let max = g.mutation_max_stacks();
            if max > 0 {
                if let Some(&(stacks, locked)) = cfg.get("critical_mutation") {
                    g.mutation_initial_stacks = stacks.min(max);
                    g.mutation_held = locked;
                }
            }
        }
        // Keyed off the buff's OWN arcane — not the merged set's id, because a
        // weapon may seat two (an Arch-Gun) and every buff would be renamed the
        // moment a second joined; and not by index either, because ONE ARCANE
        // IS ONE CARD. Frostbite's crit damage and multishot
        // come off the same Cold proc and are the same count by construction,
        // so one setting drives every spec that arcane owns.
        let arcane_id = self.arcane.id.clone();
        for spec in self.arcane.buffs.iter_mut() {
            let owner = if spec.owner.is_empty() { &arcane_id } else { &spec.owner };
            if let Some(&(stacks, locked)) = cfg.get(&format!("arcane:{owner}")) {
                spec.initial_stacks = stacks.min(spec.max_stacks);
                spec.duration = clock(spec.duration, locked);
            }
        }
        if let Some(cy) = self.cycle.as_mut() {
            cy.base_form.apply_buff_config(cfg);
        }
        // …and the other mode a switching list holds, which is the same weapon.
        if let Some(tg) = self.toggle.as_mut() {
            tg.other.apply_buff_config(cfg);
        }
    }

    /// NONE OF THESE TRIGGERS FIRES A BUFF HERE — `crate::data::buff_events`, and
    /// `docs/BUFFS.md` for why. The events still happen and still score.
    ///
    /// **A DENIED BUFF IS REMOVED, NOT ZEROED**, by the argument `NO_TIMEOUT`
    /// makes: a flag has to be honoured at every read site, an `Option`'s zero
    /// is `None`, and nothing downstream learns the concept exists.
    /// Weapon-scoped: recurses into the cycle's base form.
    pub fn deny_buff_triggers(&mut self, denied: &[String]) {
        if let Some(heavy) = self.melee_heavy.as_mut() { heavy.deny_buff_triggers(denied); }
        for profile in self.melee_profiles.values_mut() { profile.deny_buff_triggers(denied); }
        use crate::data::buff_events::{is_denied, lifetime_of_builtin, of_builtin, BuffLifetime};
        if denied.is_empty() {
            return;
        }
        let hit = |t: Option<&str>, life: BuffLifetime| is_denied(denied, t, life);
        // A ROSTERED ID WITH NO ENTRY IS A PANIC, not a buff nothing can deny:
        // the two look identical from outside.
        let by_id = |id: &str| {
            let trig = of_builtin(id)
                .unwrap_or_else(|| panic!("buff `{id}` names no trigger — add it to buff_events::of_builtin"));
            let life = lifetime_of_builtin(id)
                .unwrap_or_else(|| panic!("buff `{id}` names no lifetime — add it to buff_events::lifetime_of_builtin"));
            hit(trig, life)
        };
        if self.frenzy && by_id("frenzy") {
            self.frenzy = false;
        }
        if self.headshot_streak.is_some() && by_id("evo_headshot_streak") {
            self.headshot_streak = None;
        }
        if self.crit_chance_on_headshot.is_some() && by_id("on_headshot_cc") {
            self.crit_chance_on_headshot = None;
        }
        if self.on_weakpoint.is_some() && by_id("on_weakpoint_element") {
            self.on_weakpoint = None;
            self.weakpoint_open = None;
        }
        if self.crit_damage_on_kill.is_some() && by_id("on_kill_cd") {
            self.crit_damage_on_kill = None;
        }
        if self.heavy_status.is_some() && by_id("heavy_status_duration") {
            if let Some(s) = self.heavy_status.as_mut() { s.duration_bonus = 0.0; }
        }
        if self.fire_rate_on_reload.is_some() && by_id("on_reload_fr") {
            self.fire_rate_on_reload = None;
        }
        if self.base_damage_on_reload.is_some() && by_id("on_reload_bd") {
            self.base_damage_on_reload = None;
        }
        if self.base_damage_on_eximus_weakpoint.is_some() && by_id("on_eximus_weakpoint_bd") {
            self.base_damage_on_eximus_weakpoint = None;
        }
        if self.crit_chance_per_hit.is_some() && by_id("crit_per_hit") {
            self.crit_chance_per_hit = None;
            self.crit_chance_per_hit_initial_stacks = 0;
        }
        if self.sniper_combo.is_some() && by_id("sniper_combo") {
            self.sniper_combo = None;
            self.combo_initial = 0;
        }
        if self.tendril_max > 0 && by_id("tendrils") {
            self.tendril_max = 0;
            self.tendrils_initial = 0;
        }
        if let Some(g) = self.reload_grenade.as_mut() {
            if g.crit_per_kill.is_some() && by_id("critical_mutation") {
                g.crit_per_kill = None;
                g.mutation_initial_stacks = 0;
                g.mutation_held = false;
            }
        }
        if self.kill_streak_summon.is_some()
            && by_id(crate::model::KillStreakSummonSpec::BUFF_ID)
        {
            self.kill_streak_summon = None;
            self.kill_streak_summon_opens_active = false;
            self.kill_streak_opens_at = 0;
        }
        if self.arcane.enervate_rank.is_some() && by_id("arcane:secondary_enervate") {
            self.arcane.enervate_rank = None;
            self.enervate_stacks = 0;
        }
        if self.arcane.influence_chance > 0.0 && by_id("arcane:melee_influence") {
            self.arcane.influence_chance = 0.0;
            self.influence_open = None;
        }
        if !self.combo_script.is_empty()
            && crate::data::warframes::warframe(&self.tenno.id).and_then(|f| f.rage).is_some()
            && by_id(crate::data::rage::BUFF_ID)
        {
            self.rage_open = Some((-1.0, false));
        }
        if hit(Some("status_applied"), BuffLifetime::Instant) { self.arcane.force = 0.; }
        if hit(Some("melee_kill"), BuffLifetime::Timed) { self.arcane.brave = 0.; }
        if hit(Some("headshot_kill"), BuffLifetime::Instant) { self.arcane.seeker_count = 0; }
        if hit(Some("kill"), BuffLifetime::Instant) { self.arcane.residual = None; }
        // NON-CARD EVENT PAYLOADS, classified by the same four retention regimes.
        if hit(Some("kill"), BuffLifetime::Instant) {
            self.magazine_refill_on_kill = 0.0;
            self.instant_reload_on_kill = None;
            self.strip_on_kill_in_range = None;
            self.acid_shells = None;
            self.ground_finisher_explosion = None;
            if let Some(b) = self.bespoke.as_mut() {
                b.reserve_on_kill = None;
                b.slash_kill_shields = None;
                b.spore_on_kill = None;
                b.energy_orb_per_cold = 0.0;
                b.airborne_trap_seconds = 0.0;
            }
        }
        if hit(Some("kill"), BuffLifetime::Timed) {
            self.spawn_on_kill = None;
            if let Some(b) = self.bespoke.as_mut() {
                b.toxin_kill_regen = None;
                b.heavy_kill_speed = None;
            }
        }
        if hit(Some("kill"), BuffLifetime::Magazine) {
            if let Some(b) = self.bespoke.as_mut() {
                b.vendetta = None;
                b.slam_capacitor = None;
                b.soul_swarm = None;
            }
        }
        if hit(Some("headshot_kill"), BuffLifetime::Timed) {
            if let Some(b) = self.bespoke.as_mut() {
                b.weakpoint_element_window = 0.0;
                b.overdrive_on_weakpoint_kill = None;
            }
        }
        if hit(Some("headshot_kill"), BuffLifetime::Instant) {
            if self.instant_reload.is_some_and(|r| r.needs_kill) {
                self.instant_reload = None;
            }
            if let Some(b) = self.bespoke.as_mut() {
                b.weakpoint_kill_energy = 0.0;
            }
        }
        if hit(Some("headshot"), BuffLifetime::Instant)
            && self.instant_reload.is_some_and(|r| !r.needs_kill)
        {
            self.instant_reload = None;
        }
        if hit(Some("headshot"), BuffLifetime::Timed) {
            self.weakpoint_stacks = None;
            if let Some(b) = self.bespoke.as_mut() {
                b.free_ammo_on_headshots = None;
            }
        }
        if hit(Some("headshot"), BuffLifetime::Magazine) {
            if let Some(b) = self.bespoke.as_mut() {
                b.burst_head_critical = 0.0;
            }
        }
        if hit(Some("weakpoint_hit"), BuffLifetime::Magazine) {
            self.arcane.weakpoint_next_shot_damage = 0.0;
        }
        if hit(Some("hit"), BuffLifetime::Timed) {
            self.consecutive_hit_damage = None;
            self.arcane.chipflip_bonus = 0.0;
            self.arcane.chipflip_threshold = 0;
            self.arcane.darkshot_crit_chance = 0.0;
            if let Some(b) = self.bespoke.as_mut() {
                b.free_ammo_on_hit = None;
                b.conceal_seconds = 0.0;
            }
        }
        if hit(Some("hit"), BuffLifetime::Magazine) {
            self.consecutive_throw_damage = None;
            self.power_shot_crit_per_hit = None;
        }
        if hit(Some("hit"), BuffLifetime::Instant) {
            if let Some(b) = self.bespoke.as_mut() {
                b.next_cast_strength = None;
                b.disarm_on_hit = 0.0;
                b.petrify_hits = None;
                b.discharge_random_status = false;
            }
        }
        if hit(Some("status_applied"), BuffLifetime::Timed) {
            if let Some(b) = self.bespoke.as_mut() {
                b.status_frenzy = None;
            }
        }
        if hit(Some("status_applied"), BuffLifetime::Instant) {
            self.arcane.flat_damage_on_status = 0.0;
            self.arcane.encumber_chance = 0.0;
            if let Some(b) = self.bespoke.as_mut() {
                b.heal_every_status_hits = None;
            }
        }
        if hit(Some("puncture_status"), BuffLifetime::Instant) {
            self.arcane.cold_bursts_on_puncture = 0;
        }
        if hit(Some("hit_enemy_with_status"), BuffLifetime::Instant) {
            self.round_restore_on_status = None;
            self.combo_count_on_status_hit = None;
        }
        if hit(Some("reload_complete"), BuffLifetime::Timed) {
            self.arcane.plated_round_per_stack = 0.0;
        }
        if hit(Some("reload_complete"), BuffLifetime::Magazine) {
            if let Some(b) = self.bespoke.as_mut() {
                b.reload_critical_per_step = 0.0;
            }
        }
        if hit(Some("reload_from_empty"), BuffLifetime::Persistent) {
            self.magazine_growth_on_empty_reload = None;
        }
        if hit(Some("reload_from_empty"), BuffLifetime::Magazine) {
            self.field_duration_on_empty_reload = 1.0;
        }
        if hit(Some("reload_from_empty"), BuffLifetime::Instant) {
            self.rs_on_reload = 0.0;
            self.empty_reload_radial = None;
        }
        if hit(Some("ability_cast"), BuffLifetime::Timed) {
            if let Some(b) = self.bespoke.as_mut() { b.energy_damage = None; }
            self.arcane.added_elements.clear();
        }
        if hit(Some("ability_cast"), BuffLifetime::Magazine) {
            self.arcane.final_multiplier = 1.0;
        }
        if hit(Some("roll"), BuffLifetime::Timed) {
            self.arcane.weakpoint_crit_chance_relative = 0.0;
        }
        // …AND THE THREE FAMILIES THAT DECLARE THEIR OWN TRIGGER AND LIFETIME.
        for spec in [&mut self.co_stack, &mut self.multishot_stack, &mut self.crit_chance_stack] {
            if spec.as_ref().is_some_and(|s| hit(s.earned_on, s.lifetime())) {
                *spec = None;
            }
        }
        self.stacking_buffs.retain(|b| {
            let switch = match b.trigger {
                crate::model::BuffTrigger::DirectHit => "hit",
                crate::model::BuffTrigger::BurstHeadshot => "headshot",
                other => other.id(),
            };
            !hit(Some(switch), b.lifetime())
        });
        self.arcane.buffs.retain(|b| {
            let life = if b.trigger == crate::model::ArcTrigger::Passive {
                BuffLifetime::Persistent
            } else {
                BuffLifetime::Timed
            };
            !hit(b.trigger.id(), life)
        });
        if let Some(cy) = self.cycle.as_mut() {
            cy.base_form.deny_buff_triggers(denied);
        }
        if let Some(tg) = self.toggle.as_mut() {
            tg.other.deny_buff_triggers(denied);
        }
    }

    /// Deny only weapon- and Warframe-owned triggered passives (`ef:pas:...`),
    /// used after Mod, Arcane, Evolution, and Wielder-arcane clauses have been
    /// filtered per effect clause (so `"!ef:mod:..."` allow exceptions survive).
    pub fn deny_weapon_passives(&mut self, weapon_id: &str, denied: &[String]) {
        if denied.is_empty() {
            return;
        }
        if let Some(heavy) = self.melee_heavy.as_mut() {
            heavy.deny_weapon_passives(weapon_id, denied);
        }
        for profile in self.melee_profiles.values_mut() {
            profile.deny_weapon_passives(weapon_id, denied);
        }
        use crate::data::buff_events::{is_effect_denied, switch_of_trigger, BuffLifetime};
        let pas = |key: &str, trig: &'static str, life: BuffLifetime| {
            is_effect_denied(denied, &format!("ef:pas:{key}#0"), Some(trig), life)
        };
        if self.frenzy && pas("frenzy", "headshot", BuffLifetime::Timed) {
            self.frenzy = false;
        }
        if self.sniper_combo.is_some() && pas("sniper_combo", "hit", BuffLifetime::Timed) {
            self.sniper_combo = None;
            self.combo_initial = 0;
        }
        if self.tendril_max > 0 && pas("tendrils_passive", "kill", BuffLifetime::Magazine) {
            self.tendril_max = 0;
            self.tendrils_initial = 0;
        }
        if self.kill_streak_summon.is_some() && pas("kill_streak_summon", "kill", BuffLifetime::Timed) {
            self.kill_streak_summon = None;
            self.kill_streak_summon_opens_active = false;
            self.kill_streak_opens_at = 0;
        }
        if self.heavy_status.is_some() && pas("heavy_status_duration", "melee_kill", BuffLifetime::Timed) {
            if let Some(s) = self.heavy_status.as_mut() {
                s.duration_bonus = 0.0;
            }
        }
        if !self.combo_script.is_empty()
            && crate::data::warframes::warframe(&self.tenno.id).and_then(|f| f.rage).is_some()
            && pas("valkyr_rage", "hit", BuffLifetime::Timed)
        {
            self.rage_open = Some((-1.0, false));
        }
        if self.weakpoint_stacks.is_some() && pas("weakpoint_stacks", "headshot", BuffLifetime::Timed) {
            self.weakpoint_stacks = None;
        }
        if self.spawn_on_kill.is_some() && pas("spawn_on_kill", "kill", BuffLifetime::Timed) {
            self.spawn_on_kill = None;
        }
        if let Some(b) = self.bespoke.as_mut() {
            if b.spore_on_kill.is_some() && pas("spore_on_kill", "kill", BuffLifetime::Instant) {
                b.spore_on_kill = None;
            }
            if b.status_frenzy.is_some() && pas("status_frenzy", "status_applied", BuffLifetime::Timed) {
                b.status_frenzy = None;
            }
            if b.vendetta.is_some() && pas("vendetta", "kill", BuffLifetime::Magazine) {
                b.vendetta = None;
            }
            if b.heavy_kill_speed.is_some() && pas("heavy_kill_speed", "kill", BuffLifetime::Timed) {
                b.heavy_kill_speed = None;
            }
            if b.slam_capacitor.is_some() && pas("slam_capacitor", "kill", BuffLifetime::Magazine) {
                b.slam_capacitor = None;
            }
            if b.soul_swarm.is_some() && pas("soul_swarm", "kill", BuffLifetime::Magazine) {
                b.soul_swarm = None;
            }
            if b.free_ammo_on_hit.is_some() && pas("free_ammo_on_hit", "hit", BuffLifetime::Timed) {
                b.free_ammo_on_hit = None;
            }
            if b.free_ammo_on_headshots.is_some() && pas("free_ammo_on_headshots", "headshot", BuffLifetime::Timed) {
                b.free_ammo_on_headshots = None;
            }
            if b.overdrive_on_weakpoint_kill.is_some() && pas("overdrive_on_weakpoint_kill", "headshot_kill", BuffLifetime::Timed) {
                b.overdrive_on_weakpoint_kill = None;
            }
        }
        // Weapon-declared bespoke stacking buffs (`bespoke_*`), deduplicated in
        // form order across `weapon_id` so canonical `ef:pas:<weapon_id>#<idx>`
        // (and any legacy form-scoped `ef:pas:<form_id>#<form_idx>`) denies the
        // matching buff across every stance/form of the weapon.
        let mut form_ids: Vec<&str> = vec![weapon_id];
        for f in crate::data::weapons::forms_of(weapon_id) {
            if !form_ids.contains(&f.weapon_id) {
                form_ids.push(f.weapon_id);
            }
        }
        let mut seen_buff_ids: Vec<&'static str> = Vec::new();
        let mut denied_bespoke_ids: Vec<&'static str> = Vec::new();
        for fid in form_ids {
            if let Some(w) = crate::data::weapons::spec(fid).and_then(|s| s.bespoke.as_deref()) {
                for (form_idx, sb) in w.stacking_buffs.iter().enumerate() {
                    if let Some(b) = sb.to_stacking_buff() {
                        let dedup_idx = match seen_buff_ids.iter().position(|x| *x == b.id) {
                            Some(i) => i,
                            None => {
                                seen_buff_ids.push(b.id);
                                seen_buff_ids.len() - 1
                            }
                        };
                        let canonical_ef = format!("ef:pas:{weapon_id}#{dedup_idx}");
                        let form_ef = format!("ef:pas:{fid}#{form_idx}");
                        let trig = Some(switch_of_trigger(b.trigger));
                        if !denied_bespoke_ids.contains(&b.id)
                            && (is_effect_denied(denied, &canonical_ef, trig, b.lifetime())
                                || (form_ef != canonical_ef
                                    && is_effect_denied(denied, &form_ef, trig, b.lifetime())))
                        {
                            denied_bespoke_ids.push(b.id);
                        }
                    }
                }
            }
        }
        if !denied_bespoke_ids.is_empty() {
            self.stacking_buffs.retain(|b| !denied_bespoke_ids.contains(&b.id));
        }
        if let Some(cy) = self.cycle.as_mut() {
            cy.base_form.deny_weapon_passives(weapon_id, denied);
        }
        if let Some(tg) = self.toggle.as_mut() {
            tg.other.deny_weapon_passives(weapon_id, denied);
        }
    }

    /// Dual Toxocyst base form damage vector — TEST FIXTURE (the engine
    /// proper knows no specific weapon; production callers build params via
    /// `from_panel` on a data-resolved panel).
    #[cfg(test)]
    pub fn dual_toxocyst_base_vector() -> DamageVector {
        DamageVector::new()
            .with(DamageType::Impact, 7.5)
            .with(DamageType::Puncture, 60.0)
            .with(DamageType::Slash, 7.5)
    }

    /// Dual Toxocyst **base form** as played: Frenzy passive + the chosen
    /// build (Commodore's Fortune + Evolved Autoloader + Fevered Frenzy):
    /// +50 base damage scales the vector pro-rata (75 -> 125, x5/3) and
    /// Commodore's Fortune sets base crit to 25%. Evolution layers apply
    /// to BOTH guns of the transform group.
    #[cfg(test)]
    pub fn dual_toxocyst_base() -> Self {
        Self {
            damage: Self::dual_toxocyst_base_vector().scale(125.0 / 75.0),
            base_crit_chance: 0.25,
            frenzy: true,
            // Sim settings: Frenzy locked at 100% uptime
            // and Fevered Frenzy pre-stacked to 20 (+100% multishot).
            locked_buffs: vec![BuffLock::permanent(LockedBuff::Frenzy)],
            multishot: 2.0,
            ..Self::default()
        }
    }

    /// Dual Toxocyst **Incarnon Form** (data module: 15 I / 37.5 P / 22.5 S,
    /// 11% crit, 3.0x, 43% status, 4.5 fire rate, full-auto). Frenzy WORKS
    /// while transformed — natural headshot
    /// trigger wired here; its Toxin injection needs the loadout layer, so
    /// this bare profile omits it.
    /// The gauge/ammo economy (9 weakpoint charges, 30 rounds each, max 270)
    /// is not cycled here: this profile measures the form in isolation.
    #[cfg(test)]
    pub fn dual_toxocyst_incarnon() -> Self {
        let timing = crate::model::WeaponBase::from_data("dual_toxocyst_incarnon", true, &[])
            .gauge_form.expect("Incarnon timing");
        Self {
            // 15/37.5/22.5 x 5/3 (Fevered Frenzy +50 base, pro-rata).
            damage: DamageVector::new()
                .with(DamageType::Impact, 25.0)
                .with(DamageType::Puncture, 62.5)
                .with(DamageType::Slash, 37.5),
            base_crit_chance: 0.31, // 11% + Commodore's Fortune +20 (build)
            crit_multiplier: 3.0,
            status_chance: 0.43,
            fire_rate: 4.5,
            unmodded_fire_rate: 4.5,
            frenzy: true,
            // Locked-gauge downtime comes from both package state timers.
            magazine_size: 270.0,
            reload_seconds: timing.transmute_in + timing.transmute_out,
            by_round_reload: None,
            ammo_efficiency_applies: false,
            // Fevered Frenzy pre-stacked to 20 (+100% multishot) - the
            // evolution buff applies to both guns of the group.
            multishot: 2.0,
            ..Self::default()
        }
    }

    /// THE FACTION BRACKET AT `t`, Roar included.
    ///
    /// `faction_multiplier` is `1 + Σ bonuses`, and Roar is a bonus in that same
    /// bucket ("considered Faction Damage Bonus, additive with other sources of
    /// Faction Damage" — wiki), so it ADDS to the sum rather than multiplying
    /// the result. Everything the bracket already does then happens to it for
    /// free, the status double-dip included.
    ///
    /// THE TARGET'S OWN MULTIPLIER MULTIPLIES THE FINISHED SUM, and the
    /// position is the whole of it: inside the sum it would be one more Bane
    /// and Roar would land on the wrong side of it; outside `faction_at`'s
    /// power it would be applied once whatever the payload's depth. Here it is
    /// raised with the bracket, which is what was measured
    /// (`faction_bracket_multiplier`).
    #[inline]
    pub fn faction_multiplier_for(&self, faction: crate::model::Faction) -> f64 {
        if faction == self.foe.faction {
            return self.faction_multiplier;
        }
        1.0 + self
            .faction_damage
            .iter()
            .filter(|(f, _)| *f == faction)
            .map(|(_, v)| *v)
            .sum::<f64>()
    }

    #[inline]
    pub fn faction_bracket_at_for(&self, t: f64, faction: crate::model::Faction) -> f64 {
        let base = self.faction_multiplier_for(faction);
        if !self.has_any_abilities() {
            return base;
        }
        base + crate::data::abilities::faction_bonus_at(&self.abilities_now(), t)
    }

    /// PowerSuit-owned universal faction multiplier (`1.0 + Roar`), excluding
    /// equipped weapon `Bane` mods (used by `Saxum` and `Jugulus` packets).
    #[inline]
    pub fn roar_factor_at(&self, t: f64) -> f64 {
        if !self.has_any_abilities() {
            return 1.0;
        }
        1.0 + crate::data::abilities::faction_bonus_at(&self.abilities_now(), t)
    }

    #[inline]
    pub fn faction_at_time_for(&self, t: f64, foe: &crate::target::Foe) -> f64 {
        self.faction_bracket_at_for(t, foe.faction) * foe.faction_bracket_multiplier
    }

    #[inline]
    pub fn faction_at_time(&self, t: f64) -> f64 {
        self.faction_bracket_at(t) * self.foe.faction_bracket_multiplier
    }

    /// …AND THE SHOOTER'S HALF OF IT ALONE, which is what a Bane's card says.
    /// The product above is what the damage takes; this is what a reader can
    /// CHECK against a mod, and the two are told apart nowhere else.
    #[inline(always)]
    pub fn faction_bracket_at(&self, t: f64) -> f64 {
        if !self.has_any_abilities() {
            return self.faction_multiplier;
        }
        self.faction_multiplier + crate::data::abilities::faction_bonus_at(&self.abilities_now(), t)
    }

    /// ECLIPSE'S OWN MULTIPLIER at `t`, or 1.0. Applied ONCE wherever it is
    /// applied — the wiki draws the contrast itself: "Unlike faction damage,
    /// which double dips for status effects, the one from Eclipse is applied
    /// once."
    #[inline(always)]
    pub fn ability_final_at(&self, t: f64) -> f64 {
        if !self.has_any_abilities() {
            return 1.0;
        }
        crate::data::abilities::final_mult_at(&self.abilities_now(), t)
    }

    pub(super) fn weapon_final_at(&self, active: &FightParams, t: f64) -> f64 {
        if !self.has_any_abilities() { return 1.0; }
        let family = active.bespoke.as_ref().and_then(|b| b.excluded_final_damage_family.as_deref());
        crate::data::abilities::final_mult_except(&self.abilities_now(), t, family)
    }

    /// ONE ELEMENT'S LIVE BONUS AT `t` — every source of it, and there is no
    /// second path.
    ///
    /// AN ELEMENT BUFF IS A MOD WITH A CLOCK ON IT. Volt's Shock Trooper and
    /// Lavos's imbue are "+X% Electricity", worded and bracketed exactly as
    /// Stormbringer is — "additive with elemental mods" on every one of those
    /// pages — and a weapon augment that grants one (Leaded Gas) is the same
    /// sentence again. So they are read the same way, at the same instant, in
    /// this one function: what differs between them is only WHEN the term is
    /// non-zero.
    ///
    /// AND IT IS READ AT EVERY TICK, which is what being live means: a cloud
    /// burning when the buff lands starts hitting harder, and stops the moment
    /// it lapses. A mod's own share is in the Dot's frozen `bracket` because a
    /// mod is never not equipped — the same number either way.
    #[inline]
    pub(super) fn element_at(&self, ty: DamageType, t: f64, w: &CardWindows) -> f64 {
        let weakpoint = match self.on_weakpoint {
            Some(b) if b.element == ty && t < w.weakpoint_buff => b.bonus,
            _ => 0.0,
        };
        let frenzy = match &self.resting {
            Some(r) if t < w.frenzy => {
                let mut s = 0.0;
                for &(e, v) in &r.injected {
                    if e == ty {
                        s += v;
                    }
                }
                s
            }
            _ => 0.0,
        };
        let piled = match &self.per_hit_element {
            Some(p) if p.spec.element == ty => w.element_pile.bonus_at(&p.spec, t),
            _ => 0.0,
        };
        let combo_heat = match &self.combo_tier_heat {
            Some(cth) if ty == DamageType::Heat && t < w.combo_heat_until && w.combo_heat_stacks > 0 => {
                cth.spec.heat_per_stack * f64::from(w.combo_heat_stacks)
            }
            _ => 0.0,
        };
        weakpoint + frenzy + piled + combo_heat + self.scheduled_element_at(ty, t)
    }

    /// THE RADIAL PART AT THE PILE'S COUNT — [`Self::per_hit_element`].
    pub(super) fn piled_radial(
        &self,
        r: crate::build::loadout::ResolvedRadial,
        w: &CardWindows,
        t: f64,
    ) -> crate::build::loadout::ResolvedRadial {
        if let Some(p) = &self.per_hit_element {
            if !p.radial.is_empty() {
                return match w.element_pile.stacks_at(&p.spec, t) {
                    0 => r,
                    k => crate::build::loadout::ResolvedRadial { damage: p.radial[k as usize - 1], ..r },
                };
            }
        }
        if let Some(cth) = &self.combo_tier_heat {
            if !cth.radial.is_empty() && t < w.combo_heat_until && w.combo_heat_stacks > 0 {
                let k = w.combo_heat_stacks.min(cth.radial.len() as u32) as usize;
                return crate::build::loadout::ResolvedRadial { damage: cth.radial[k - 1], ..r };
            }
        }
        r
    }

    /// The share the ABILITIES and the arcane add, which is a pure function of
    /// time — [`Self::element_at`] is what everything reads.
    #[inline]
    pub(super) fn scheduled_element_at(&self, ty: DamageType, t: f64) -> f64 {
        let mut arcane = 0.0;
        for &(e, v) in &self.arcane.added_elements {
            if e == ty {
                arcane += v;
            }
        }
        if !self.has_any_abilities() {
            return arcane;
        }
        let mut abil = 0.0;
        for (e, v) in crate::data::abilities::added_elements_at(&self.abilities_now(), t) {
            if e == ty {
                abil += v;
            }
        }
        arcane + abil
    }

    /// The finished vector with the ability elements ON TOP — never through
    /// [`crate::rules::elements::combine`], because they do not combine. A weapon whose mods make Radiation and whose squad
    /// has Volt deals Radiation AND pure Electricity.
    ///
    /// `stage_mb` is THAT attack part's ModifiedBase: an explosion's elemental
    /// mods are a percentage of the explosion's own base (MECHANICS §7), and
    /// an ability sized "additive with elemental mods" is sized the same way.
    #[inline(always)]
    pub(super) fn with_live_elements(
        &self,
        qvec: DamageVector,
        stage_mb: f64,
        t: f64,
        w: &CardWindows,
    ) -> DamageVector {
        if !self.has_live_elements(t, w) {
            return qvec;
        }
        let out = self.with_live_elements_unquantized(qvec, stage_mb, t, w);
        if out == qvec { out } else { out.quantized_against(stage_mb) }
    }

    /// Target-dependent damage joins the finished vector without combining.
    /// Keep it outside `element_at`: this augment does not scale elemental DoTs.
    pub(super) fn with_adaptive_element(
        &self,
        mut vector: DamageVector,
        stage_mb: f64,
        foe: &Foe,
        state: &TargetState,
        enabled: bool,
    ) -> DamageVector {
        if !enabled { return vector; }
        let Some(spec) = &self.adaptive_element else { return vector; };
        // AbilitiesLib.GetElementalWeakness compares the thirteen ordinary types
        // in native order and selects the last tied minimum resistance.
        let ty = spec.element_for(&foe.damage_column, state.overguard > 0.0).unwrap_or_else(|| {
            let column = state.incoming_column(foe);
            crate::rules::status::ORDINARY_DAMAGE_TYPES.into_iter()
                .max_by(|a, b| column.get(*a).total_cmp(&column.get(*b))).unwrap()
        });
        vector.add(ty, stage_mb * spec.bonus);
        vector.quantized_against(stage_mb)
    }

    /// [`Self::with_live_elements`] before the snap, for Extra Hit brackets.
    #[inline(always)]
    pub(super) fn with_live_elements_unquantized(
        &self,
        qvec: DamageVector,
        stage_mb: f64,
        t: f64,
        w: &CardWindows,
    ) -> DamageVector {
        let mut added = crate::data::abilities::added_elements_at(&self.abilities_now(), t);
        for &(ty, v) in &self.arcane.added_elements {
            match added.iter_mut().find(|(t2, _)| *t2 == ty) {
                Some(slot) => slot.1 += v,
                None => added.push((ty, v)),
            }
        }
        // …AND THE WEAPON'S OWN WINDOW, through the same list: one path, so a
        // card that turns an element on cannot be worth a different number on
        // the hit than in the cloud it seeds.
        if let Some(b) = self.on_weakpoint.filter(|_| t < w.weakpoint_buff) {
            match added.iter_mut().find(|(t2, _)| *t2 == b.element) {
                Some(slot) => slot.1 += b.bonus,
                None => added.push((b.element, b.bonus)),
            }
        }
        if added.is_empty() {
            return qvec;
        }
        let mut out = qvec;
        for (ty, fraction) in added {
            out.add(ty, stage_mb * fraction);
        }
        out
    }

    /// Build engagement params from a resolved mod loadout (pipeline
    /// [1]+[2] output). Bare-frame scenario: no arcanes, no Frenzy passive
    /// (Incarnon Form), infinite reserve.
    /// A BUILD MEETS AN ARCANE HERE, and only here.
    ///
    /// The arcane is an ARGUMENT rather than something the caller assigns
    /// afterwards, because two of its answers are not the arcane's alone:
    /// Primary Compression is worth what THIS build's blast radius is worth,
    /// and a stat LOCK silences an arcane's buff as it silences a mod's.
    /// Metres from the muzzle to a point on the floor.
    ///
    /// THE SEAM: every distance a damage instance needs is asked this way —
    /// "how far to where this went off" — rather than read off a scenario
    /// field, because the point stops being the target's the moment an
    /// explosion has an epicentre of its own. FROM THE MUZZLE, a point on the
    /// player's own circumference (`rules::space::muzzle`), so every range here is one
    /// radius shorter than the distance between the two bodies.
    pub fn range_to(&self, p: crate::rules::space::Vec2) -> f64 {
        crate::rules::space::muzzle(self.player_at, self.target_at).distance(p)
    }

    /// The ray-versus-circle test's own leg — muzzle to the target's CENTRE,
    /// and not a flight (`rules::space::range_to_centre`). What a shot flies is
    /// [`Self::gap`].
    pub fn range_to_centre(&self) -> f64 {
        crate::rules::space::range_to_centre(self.player_at, self.target_at)
    }

    /// WHERE THE WEAPON POINTS, resolved — the aim point when one is set, and
    /// the target itself when none is, which is the fight this engine ran until
    /// aim became a place you choose. Spelled out here because three callers
    /// were writing `self.aim_at.unwrap_or(self.target_at)` by hand.
    pub fn aim_point(&self) -> crate::rules::space::Vec2 {
        self.aim_at.unwrap_or(self.target_at)
    }

    /// Overguard damage bonuses share one additive bucket.
    #[inline]
    pub(crate) fn weapon_damage_rules(&self) -> WeaponDamageRules {
        WeaponDamageRules {
            overguard: self.overguard_multiplier(),
            strip_armor: self.tenno.carried_dagger_strip,
            frame_seconds: self.scene_3d.as_ref().map_or(1. / 60., |s| s.input().frame_seconds),
            ..1.0.into()
        }
    }

    pub(super) fn ranged_rules(&self, owner: Seat, rate: f64) -> WeaponDamageRules {
        WeaponDamageRules {
            kind: if self.form.is_melee() { super::target_state::HitKind::Melee }
                else if self.projectile_speed_mps.is_some() { super::target_state::HitKind::Projectile }
                else { super::target_state::HitKind::Trace },
            owner,
            rate: if self.form.is_melee() { 1. } else { rate as f32 },
            resets_sentient_adaptation: self.resets_sentient_adaptation,
            native_multishot: !self.form.is_melee() && self.base_multishot > 1.,
            ..self.weapon_damage_rules()
        }
    }

    pub fn overguard_multiplier(&self) -> f64 {
        (self.arcane.overguard_multiplier + self.overguard_damage_bonus).max(0.0)
    }

    /// HOW FAR THE TARGET SITS OFF THE AIM LINE, in degrees — 0 whenever the
    /// weapon points at it (`rules::space::off_axis_deg`).
    pub fn off_axis_deg(&self) -> f64 {
        match self.aim_at {
            None => 0.0,
            Some(a) => crate::rules::space::off_axis_deg(
                crate::rules::space::muzzle(self.player_at, a),
                a,
                self.target_at,
            ),
        }
    }

    /// EVERY BODY THIS SHOT PASSES THROUGH, in the order the ray meets them —
    /// index 0 being the aimed body and 1.. lining up with [`Self::others`].
    ///
    /// With no punch-through it is exactly the one body this engine has always
    /// fired at, which is what keeps every existing fight byte-identical.
    ///
    /// STATIC FOR THE ENGAGEMENT: nothing moves, so this is computed once and
    /// hoisted out of the pellet loop rather than asked per shot.
    /// THE FORMATION, IN THE FIGHT'S NUMBERING — 0 is the aimed body and `i`
    /// is `others[i - 1]`, which is the numbering `RunResult::damage_by_body`,
    /// `Fight::bodies` and every spread mechanism already use.
    ///
    /// THE ONLY PLACE THAT ARITHMETIC IS WRITTEN. It was at a dozen call sites,
    /// each pairing a runtime body with the spec beside it by hand, and a
    /// mechanism that reached body 0 through the wrong arm dealt its damage to
    /// the wrong enemy's armour without failing anything.
    pub(crate) fn body(&self, i: usize) -> Option<BodySpec<'_>> {
        match i.checked_sub(1) {
            None => Some(BodySpec {
                id: &self.target_id,
                params: &self.foe,
                body_parts: &self.body_parts,
                at: self.target_at,
            }),
            Some(j) => self.others.get(j).map(|f| BodySpec {
                id: &f.id,
                params: &f.params,
                body_parts: &f.body_parts,
                at: f.at,
            }),
        }
    }

    /// How many bodies the formation holds — never zero.
    pub(crate) fn body_count(&self) -> usize {
        self.others.len() + 1
    }

    /// WHERE THEY ALL STAND, in that same numbering. Built rather than
    /// borrowed because the aimed body's position is a field and the rest live
    /// in a `Vec`; every caller hoists it out of its hot loop.
    pub(crate) fn body_positions(&self) -> Vec<crate::rules::space::Vec2> {
        let mut v = Vec::with_capacity(self.body_count());
        v.push(self.target_at);
        v.extend(self.others.iter().map(|f| f.at));
        v
    }

    /// What this attack's shot may pass through — see `rules::space::Pierce`.
    pub fn pierce(&self) -> crate::rules::space::Pierce {
        self.pierce_with(0.0)
    }

    /// …with `extra_m` on top: the metres a live buff adds at this shot
    /// (`BuffGrant::PunchThrough`), the way `melee_struck` takes its reach.
    pub fn pierce_with(&self, extra_m: f64) -> crate::rules::space::Pierce {
        crate::rules::space::Pierce {
            metres: self.punch_through_m + extra_m,
            every_body: self.infinite_body_punch_through,
        }
    }

    pub fn struck_bodies(&self) -> Vec<usize> {
        self.struck_bodies_with(0.0)
    }

    /// WHO IS ON THE LINE with `extra_m` of live punch through — the
    /// engagement's list when no buff adds any, walked again per shot while
    /// one does.
    pub fn struck_bodies_with(&self, extra_m: f64) -> Vec<usize> {
        let pierce = self.pierce_with(extra_m);
        if !pierce.passes_a_body() || self.others.is_empty() {
            return vec![0];
        }
        let aim = self.aim_point();
        let muzzle = crate::rules::space::muzzle(self.player_at, aim);
        let mut bodies = Vec::with_capacity(self.others.len() + 1);
        bodies.push(self.target_at);
        bodies.extend(self.others.iter().map(|f| f.at));
        let dir = crate::rules::space::Vec2::new(aim.x - muzzle.x, aim.y - muzzle.y);
        let hit = crate::rules::space::struck_along(
            muzzle, dir, &bodies, pierce, self.projectile_width_m,
        );
        // THE AIMED BODY IS STRUCK BY DEFINITION. The ray is cast at the aim
        // point, and `webapi` has already resolved which body that is — so a
        // walk that somehow disagrees (an aim point past everything, a body
        // moved onto the line behind it) must not silently drop the target the
        // rest of the engagement is scored against.
        if hit.first() == Some(&0) { hit } else { vec![0] }
    }

    /// WHO A MELEE SWING REACHES, nearest first, the aimed body always first.
    ///
    /// A swing has a REACH and an ARC: a body inside both takes the hit, with
    /// Follow Through's geometric decay in the order the swing got to them.
    ///
    /// TWO SHAPES, because a stance's own table marks them. A `360deg` swing is
    /// a spin and reaches everything within range; an ordinary one sweeps in
    /// FRONT of the wielder, across [`MELEE_ARC_DEG`].
    ///
    /// STATIC FOR THE ENGAGEMENT like `struck_bodies`, and computed per swing
    /// anyway because a combo alternates the two shapes and the list is short.
    ///
    /// `extra_reach_m` is the reach a live buff adds at this swing
    /// (Spring-Loaded Blade's stacks), on top of the resolved range.
    pub fn melee_struck(&self, all_around: bool, extra_reach_m: f64) -> Vec<usize> {
        self.melee_struck_from(all_around, extra_reach_m, self.player_at)
    }

    pub(super) fn melee_struck_from(&self, all_around: bool, extra_reach_m: f64, origin: crate::rules::space::Vec2) -> Vec<usize> {
        let reach = match self.range_m {
            r if r.is_finite() && r > 0.0 => r + extra_reach_m,
            _ => return vec![0],
        };
        if self.others.is_empty() {
            return vec![0];
        }
        if let Some(scene) = &self.scene_3d {
            return scene.melee_contacts(reach, all_around);
        }
        // WHICH WAY THE SWING FACES — the same line the shot leaves on.
        let aim = self.aim_point();
        let mut out: Vec<(usize, f64)> = vec![(0, crate::rules::space::gap(origin, self.target_at))];
        for (i, f) in self.others.iter().enumerate() {
            let gap = crate::rules::space::gap(origin, f.at);
            if !crate::rules::space::within(gap, reach) {
                continue;
            }
            if !all_around
                && !crate::rules::space::within(
                    crate::rules::space::off_axis_deg(origin, aim, f.at),
                    MELEE_ARC_DEG / 2.0,
                )
            {
                continue;
            }
            out.push((i + 1, gap));
        }
        // NEAREST FIRST, because Follow Through decays in the order the swing
        // reached them and a swing reaches what is closest to it first.
        out.sort_by(|a, b| a.1.total_cmp(&b.1));
        out.into_iter().map(|(i, _)| i).collect()
    }

    /// The contact sphere is centered on the host's body.
    pub fn melee_radius_struck(&self, extra_reach_m: f64) -> Vec<usize> {
        let Some(area) = self.melee_radius else { return Vec::new() };
        let radius = (area.radius_m + extra_reach_m).max(0.0);
        let mut neighbours: Vec<(usize, f64)> = self.others.iter().enumerate()
            .filter_map(|(i, f)| {
                let floor_distance = self.target_at.distance(f.at);
                self.melee_area_distance(0, i + 1, floor_distance, radius).map(|d| (i + 1, d))
            }).collect();
        neighbours.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        std::iter::once(0).chain(neighbours.into_iter().map(|(i, _)| i)).collect()
    }

    pub(crate) fn melee_area_distance(&self, from: usize, to: usize, floor_distance: f64, radius: f64) -> Option<f64> {
        self.scene_3d.as_ref().map_or_else(
            || crate::rules::space::caught_by_blast(floor_distance, radius).then_some(floor_distance),
            |scene| {
                let distance = scene.distance_to_radial_body(scene.beam_center(from), to);
                crate::rules::space::within(distance, radius).then_some(distance)
            },
        )
    }

    /// THE GAP between the two bodies — surface to surface, zero at contact,
    /// and THE DISTANCE A SHOT FLIES.
    ///
    /// WHAT DAMAGE FALLOFF READS, and there is nothing to reconcile: a bullet
    /// vanishes at the target's SURFACE rather than carrying on to its centre,
    /// so the flight, the number on screen and the key a published window is
    /// quoted in are one quantity. `range_to_centre` is one
    /// radius longer and is not a flight — it is the leg the ray-circle test
    /// measures its perpendicular from.
    pub fn gap(&self) -> f64 {
        crate::rules::space::gap(self.player_at, self.target_at)
    }

    /// HOW FAR A THROWN GLAIVE LEFT TO RETURN FLIES before it turns for home:
    /// to the first body it cannot pass, which is its first bounce, or its whole
    /// range when it passes them all, since this arena has no wall to turn it
    /// (docs/MELEE.md §10). The bounces after the first add no flight here.
    pub fn throw_turn_m(&self) -> f64 {
        let aim = self.aim_point();
        let muzzle = crate::rules::space::muzzle(self.player_at, aim);
        let bodies = self.body_positions();
        let walk = crate::rules::space::traverse(
            muzzle,
            crate::rules::space::Vec2::new(aim.x - muzzle.x, aim.y - muzzle.y),
            &bodies,
            self.pierce(),
            self.projectile_width_m,
        );
        match walk.stopped_in {
            Some(i) => crate::rules::space::gap(self.player_at, bodies[i]),
            None => self.range_m,
        }
    }

    /// HOW LONG THIS ATTACK'S SHOT IS IN THE AIR over `gap_m` — the aimed
    /// body's [`Self::gap`] — at its bonused speed, and 0 for a shot that does
    /// not fly. Everything behind the aimed body (punch through, an
    /// explosion's neighbours) lands with it (docs/MECHANICS.md §"Projectile
    /// flight"). The gap is an argument because a cycle's two forms share the
    /// outer panel's arena and each flies at its own speed.
    pub fn flight_seconds(&self, gap_m: f64) -> f64 {
        self.flight_seconds_with_step(gap_m, 1.0 / 60.0)
    }

    pub(crate) fn flight_seconds_with_step(&self, gap_m: f64, frame_seconds: f64) -> f64 {
        self.scaled_flight_seconds(gap_m, frame_seconds, 1.)
    }

    pub(super) fn scaled_flight_seconds(&self, gap_m: f64, frame_seconds: f64, multiplier: f64) -> f64 {
        let gap_m = self.range_fuse().map_or(gap_m, |limit| gap_m.min(limit));
        match self.projectile_speed_mps {
            Some(v) if gap_m > 0.0 => {
                let v = v * multiplier;
                if v <= 0.0 {
                    return f64::INFINITY;
                }
                if let Some(b) = self.ballistics.filter(|b| (b.velocity_acceleration > 0.0 || self.range_fuse().is_some()) && b.initial_speed_mps > 0.0) {
                    let base = f64::from(if self.range_fuse().is_some() { b.initial_speed_mps } else { b.max_speed_mps.max(b.initial_speed_mps) }).max(1e-6);
                    let scale = (v / base) as f32;
                    let init = crate::rules::geometry::ballistics::spawn_speed_mps(b.initial_speed_mps, scale);
                    let max_v = if b.max_speed_mps > 0.0 { b.max_speed_mps * scale.max(0.1) } else { 0.0 };
                    let min_v = if b.min_speed_mps > 0.0 { b.min_speed_mps * scale.max(0.1) } else { 0.0 };
                    return crate::rules::geometry::ballistics::accelerating_flight_seconds(
                        gap_m, init, min_v, max_v, b.accel_mps2, b.velocity_acceleration, frame_seconds,
                    );
                }
                gap_m / v
            }
            _ => 0.0,
        }
    }

    pub(super) fn range_fuse(&self) -> Option<f64> {
        self.bespoke.as_ref().filter(|b| b.explode_at_range).map(|_| self.range_m)
    }

    pub(super) fn direct_crit_chance(&self, relative: f64, flat: f64) -> f64 {
        self.critical_inputs.map_or_else(
            || self.base_crit_chance + self.unmodded_crit_chance * relative + flat,
            |inputs| inputs.chance(relative, flat),
        )
    }

    pub fn from_panel(
        panel: &crate::build::loadout::ResolvedPanel,
        arena: &crate::arena::Arena,
        arcane: &ArcaneFx,
    ) -> Self {
        // PRIMARY COMPRESSION: the panel brings the metres, the arcane brings
        // what a metre is worth. `adds` joins the live base-damage bracket
        // (diluted by Serration, and it reaches status payloads through
        // ModifiedBase); `multiplies` is a final multiplier on the instance
        // that an adding CO's term does not see (`scale::beside_adding_co`).
        let additional_projectile = panel.additional_projectile.as_ref()
            .map(|p| Box::new(Self::from_panel(p, arena, arcane)));
        let melee_heavy = panel.melee_heavy.as_ref().map(|p| Box::new(Self::from_panel(p, arena, arcane)));
        let melee_profiles = panel.melee_profiles.iter().map(|(id, p)|
            (id.clone(), Self::from_panel(p, arena, arcane))).collect();
        let (compression_multiplier, mut compression_base_damage) = match panel.compression {
            Some(c) => {
                let bonus = arcane.compression_damage_per_m * c.radius_lost_m;
                if c.adds { (1.0, bonus) } else { (1.0 + bonus, arcane.compression_damage_per_m * c.primary_radius_lost_m) }
            }
            None => (1.0, 0.0),
        };
        let target_distance = arena.player_distance_to_body_m(0, arena.target_at);
        let no_enemy_within = |metres: f64| {
            !crate::rules::space::within(target_distance, metres)
                && arena.others.iter().enumerate().all(|(i, foe)| {
                    !crate::rules::space::within(arena.player_distance_to_body_m(i + 1, foe.at), metres)
                })
        };
        compression_base_damage += panel.base_damage_beyond_target_range.iter()
            .filter(|(_, metres)| !crate::rules::space::within(target_distance, *metres))
            .map(|(bonus, _)| bonus)
            .sum::<f64>();
        compression_base_damage += panel.base_damage_if_no_enemy_within.iter()
            .filter(|(_, metres)| no_enemy_within(*metres))
            .map(|(bonus, _)| bonus)
            .sum::<f64>();
        // …AND THE SPHERE IT BOUGHT THAT WITH IS ACTUALLY GONE: *"x0.2 explosion
        // radius"*. The metres charged for are the metres taken, so what is left
        // of the blast is a fifth of it — and the fight is where this can be
        // asked at all, the panel not knowing whether the arcane is equipped.
        //
        // TWO CONDITIONS, one for each way the trade does not happen: the card
        // has to be ON (a weapon's row is data, the arcane is a choice), and the
        // row has to take metres — `radius_lost_m` is 0 on the rows the table
        // marks `doesnt_work`, which pay nothing and shrink nothing.
        //
        // IT CHANGES NO SINGLE-TARGET NUMBER, which is why it went unread for as
        // long as it did: the blast detonates ON the aimed body, at the centre
        // of whatever sphere is left. In a crowd it is the whole cost of the
        // arcane — a 4 m sphere that reached a formation becomes 0.8 m.
        let compression_keeps = match panel.compression {
            Some(c) if c.radius_lost_m > 0.0 && arcane.compression_damage_per_m > 0.0 => {
                crate::build::loadout::COMPRESSION_RADIUS_KEPT
            }
            _ => 1.0,
        };
        let compressed_radial = panel.radial.map(|mut r| {
            r.radius_m *= compression_keeps;
            r.falloff_start_m *= compression_keeps;
            r
        });
        let compressed_impact_radial = panel.impact_radial.map(|mut r| {
            r.radius_m *= compression_keeps;
            r.falloff_start_m *= compression_keeps;
            r
        });
        // THE FIELD ONLY WHERE THERE IS NO RADIAL, because that is how the
        // metres were counted (`resolve_for`): a weapon with both pays for its
        // explosion, so its explosion is what shrinks.
        let compressed_lingering = panel.lingering.map(|mut f| {
            if panel.radial.is_none() {
                f.radius_m *= compression_keeps;
                f.falloff_start_m *= compression_keeps;
            }
            f
        });
        let arcane = {
            let mut fx = arcane.clone().without_locked(&panel.locked);
            fx.ammo_efficiency += panel
                .compression
                .map_or(0.0, |c| arcane.compression_effectiveness_per_m * c.radius_lost_m);
            // …AND THE PLAYER'S OWN. The engine has always had the quantity and
            // the panel had no box for it, so a reader who wanted to try an
            // ammo-efficiency source could not say so. It
            // joins the arcane's in the same additive bucket, which is where a
            // second source of one quantity belongs.
            fx.ammo_efficiency += arena.tenno.bonuses.ammo_efficiency;
            fx.ammo_efficiency += panel.ammo_efficiency;
            fx
        };
        // READ BEFORE `arcane` IS MOVED into the struct below. Both halves of
        // Pax Charge, kept as plain numbers so the battery can be built in the
        // initializer without borrowing a field that has already been given
        // away.
        let recharging = arcane.rechargeable_magazine;
        let crate::arena::Arena {
            scene_3d,
            apl: apl_inserted,
            target_id,
            mut tenno,
            mut target,
            body_parts,
            gauge_charging_body_parts,
            duration_seconds,
            squad_size,
            abilities,
            ability_picks,
            ability_strength,
            respawn_cooldown_seconds,
            retarget_delay_seconds,
            recoil_mode,
            infinite_health,
            player_at,
            target_at,
            mut others,
            aim_at,
        } = arena.clone();
        tenno.state.aiming = panel.effective_aiming;
        let mut combo_script = panel.combo_script.clone();
        let mut heavy_script = panel.heavy_script.clone();
        if tenno.state.sliding {
            if let Some(input) = panel.bespoke.as_ref().and_then(|b| b.sliding_heavy_input) {
                combo_script.retain(|h| h.event_timing.is_some_and(|e| e.input == input));
                combo_script.last_mut().expect("sliding heavy input must exist").next_swing_index = Some(0);
            }
            if let Some(heavy) = melee_heavy.as_ref().filter(|p| p.bespoke.as_ref().is_some_and(|b| b.sliding_heavy_input.is_some())) {
                heavy_script.clone_from(&heavy.combo_script);
            }
        }
        let squad = tenno.squad(panel.class);
        target.shield_aura_bonus = squad.enemy_shield_multiplier;
        for other in &mut others {
            other.params.shield_aura_bonus = squad.enemy_shield_multiplier;
        }
        // THE INVOCATIONS MEET THE ABILITIES HERE, and here is the only place
        // they can: a mod belongs to the BUILD and an ability to the FIGHT, and
        // this function is the one that holds both. RE-RESOLVED rather than
        // rescaled, because `resolve` settles the same-family contest BY the
        // resolved value. Nothing re-resolves without a card asking.
        let bonus_duration = 1.0 + panel.ability_duration_bonus;
        let picks: Vec<crate::data::abilities::AbilityPick<'_>> = ability_picks
            .iter()
            .map(|p| crate::data::abilities::AbilityPick {
                id: p.id.as_str(),
                // DURATION IS A MULTIPLIER ON WHAT WAS ASKED FOR. "The whole
                // fight" is already the whole fight, so `None` stays.
                duration_seconds: p.duration_seconds.map(|d| d * bonus_duration),
                element: p.element.as_deref(),
                strength: p.strength,
            })
            .collect();
        let seated: Vec<&str> = tenno.augments.iter().map(String::as_str).collect();
        let caster = crate::data::abilities::Caster {
            strength: ability_strength + panel.ability_strength_bonus,
            duration: tenno.ability_duration + panel.ability_duration_bonus,
            efficiency: tenno.ability_efficiency,
            casting_speed_bonus: tenno.casting_speed_bonus,
            augments: &seated,
            slot_strength_bonus: tenno.ability_slot_strength_bonus,
            ability_slots: &tenno.ability_slots,
        };
        let assumed = if panel.ability_strength_bonus > 0.0 || panel.ability_duration_bonus > 0.0 {
            crate::data::abilities::resolve(&picks, &caster, panel.class, panel.slot)
        } else {
            abilities
        };
        // …AND THE FRAME THAT ACTS WITH THEM, in the fight (`data::casting`).
        // What the list casts opens down; everything else is assumed up, and
        // a fight with nothing to cast and nothing to grow has no frame at all.
        let spec = crate::data::casting::spec(
            &apl_inserted,
            &caster,
            &picks,
            &assumed,
            &tenno.operator_school,
            panel.summoned_by,
            panel.class,
            panel.slot,
            &tenno.cast_arcanes,
        )
        .with_operator_context(
            tenno.operator_artifact_arcane.as_deref(),
            1 + others.len() as u32,
        );
        let (abilities, frame) = if spec.needed() {
            (spec.opening(), Some(std::sync::Arc::new(spec)))
        } else {
            (assumed, None)
        };
        // LONE ENFORCER: "+25% Multishot if no enemies are within 5m".
        // Settled against every body in the arena (aimed target and formation),
        // using 3D root distance when a 3D scene is bound.
        let lone_bonus = match panel.multishot_beyond_range {
            Some((v, m)) if no_enemy_within(m) => v * panel.base_multishot,
            _ => 0.0,
        };
        // Resolve the faction bucket against THIS target's faction (additive
        // within the matching faction; 1.0 vs a non-match / Unknown).
        let faction_multiplier = 1.0
            + panel
                .faction_damage
                .iter()
                .filter(|(f, _)| *f == target.faction)
                .map(|(_, v)| v)
                .sum::<f64>();
        let recoil_bonus = arcane.recoil_bonus;
        let accuracy_bonus = arcane.accuracy_bonus;
        let live_accuracy = panel.stacking_buffs.iter().any(|b| b.grant == crate::model::BuffGrant::Accuracy);
        let scaled_spread = panel.spread_scaling.map(|mut s| {
            s.accuracy_bonus += accuracy_bonus;
            s
        });
        let spread = match (panel.spread, scaled_spread) {
            (Some(_), Some(s)) if accuracy_bonus != 0.0 => Some(s.resolved(0.0)),
            (sp, _) => sp,
        };
        Self {
            // NOBODY ELSE ACTS UNLESS A CALLER SAYS SO. Another seat is another
            // BUILD, and this constructor was handed one.
            also_acting: Vec::new(),
            sample_by: crate::rules::metrics::RunStat::KillProgress,
            faction_multiplier,
            // RESOLVED ONCE. The picks are the state and this is a view of them,
            // so a pick can never disagree with its effect. The weapon's CLASS
            // is passed because the Amp family pays one class and nothing to
            // any other.
            squad,
            // Straight off the ARENA — the one place a fight is described.
            abilities: abilities.clone(),
            frame,
            abilities_live: None,
            apl_inserted,
            form: panel.form,
            alt_fire_toggles: panel.alt_fire_toggles,
            damage: panel.damage,
            resting: panel.resting.clone(),
            per_hit_element: panel.per_hit_element.clone(),
            adaptive_element: panel.adaptive_element.clone(),
            radial: compressed_radial,
            additional_projectile,
            cluster: panel.cluster,
            reload_grenade: panel.reload_grenade.clone(),
            reload_cold_radius_per_round_m: panel.reload_cold_radius_per_round_m,
            cold_trail: panel.cold_trail,
            blob: panel.blob,
            embed: panel.embed,
            falloff: panel.falloff,
            spread,
            spread_scaling: scaled_spread.filter(|s| {
                (arena.scene_3d.is_some() && s.runtime != crate::model::SpreadRuntime::default())
                    || s.runtime.stacked_spread.is_some()
                    || s.runtime.charge_attenuation.is_some()
                    || live_accuracy
            }),
            live_accuracy,
            // Straight off the ARENA, like `abilities` and `duration_seconds`.
            player_at,
            target_at,
            // …AND SO IS THE REST OF THE FORMATION. A fight's bodies are the
            // fight's, which is what makes the optimizer search the same
            // formation the replay will run.
            others,
            aim_at,
            // The beam's own geometry, when the resolved panel has one — the
            // damage radius here is already the MODDED value, so Firestorm has
            // been applied and what seeds the chains is what the player built.
            beam: panel.beam,
            ricochet: panel.ricochet,
            rebound_blast: panel.rebound_blast,
            ballistics: panel.ballistics,
            melee_sweep: if panel.melee_sweep_dual.is_some()
                && crate::data::melee_3d::is_dual_sword_script(&panel.combo_script)
            {
                panel.melee_sweep_dual
            } else {
                panel.melee_sweep
            },
            glaive_3d: panel.glaive_3d,
            ranged_melee_3d: panel.ranged_melee_3d,
            radial_impulse: panel.radial_impulse,
            self_stagger_reduction: panel.self_stagger_reduction,
            retarget_delay_seconds,
            respawn_cooldown_seconds,
            recoil_mode,
            infinite_health,
            beast_melee_3d: panel.beast_melee_3d,
            ignore_headshot_bonus: panel.ignore_headshot_bonus,
            radial_first: panel.radial_first,
            wave_ignore_headshot: panel.wave_ignore_headshot,
            faction_damage: panel.faction_damage.clone(),
            thrown_bounce: panel.thrown_bounce,
            unaimed_headshot_chance: panel.unaimed_headshot_chance,
            windup_seconds: panel.windup_seconds,
            no_magazine: panel.no_magazine,
            is_battery_or_tome: panel.is_battery_or_tome || recharging,
            orb: panel.orb,
            // NO METER ON A SINGLE FORM, and that is the `transformed` mode's
            // own definition rather than an omission: it is the form "all
            // engagement", what this thing is worth while you are in it, which
            // is exactly the question a gate must not answer. An Incarnon's
            // transformed mode fires continuously and ignores its gauge for the
            // same reason.
            //
            // The meter binds in the CYCLE, where you have to earn the throw —
            // `tome_cycle_from_panels`.
            meter: None,
            // THE ARENA'S, because the squad is a property of the FIGHT — and
            // the ammo drop table is a function of the squad rather than of the
            // enemy, so this is the one place that answer comes from.
            squad_size,
            // THE TWO PARTS AN ORB DELIVERS, derived from the attack rather
            // than declared beside it. A strike is the attack's own hit and the
            // detonation is its own explosion; the `orb:` block in the data is
            // geometry and a clock, which is the same division `beam:` makes.
            //
            // Both arrive as the resolved TIMED-PART shape, because the
            // arithmetic of a damage instance on a clock of its own is the same
            // whichever mechanism produced it. What is NOT shared is who it
            // lands on, and that is the whole difference between an orb and a
            // field — decided where the orb strikes (`fight::entities`), not here.
            orb_strike: panel.orb.map(|_| crate::build::loadout::ResolvedLingering {
                heavy_damage_mods_apply: true,
                melee_scaling: None,
                damage: panel.damage,
                modified_base: panel.modified_base,
                critical_inputs: panel.critical_inputs,
                crit_chance: panel.crit_chance,
                crit_damage: panel.crit_damage,
                status_chance: panel.status_chance,
                base_crit_chance: panel.base_crit_chance,
                base_crit_damage: panel.base_crit_damage,
                base_status_chance: panel.base_status_chance,
                // The CLOCK belongs to the orb, not to the part; these two are
                // read only by the field walk, which never sees this value.
                tick_rate: 1.0,
                duration_seconds: 0.0,
                first_tick_delay_seconds: 0.0,
                forced_procs: crate::rules::damage::ForcedProcs::from_types(
                    panel.forced_procs.iter().copied(),
                ),
                // A STRIKE HAS NO FALLOFF. It reaches one body, at full damage,
                // wherever inside the orb's reach that body stands — the reach
                // itself is the orb's and lives on `orb` above.
                radius_m: f64::INFINITY,
                falloff_start_m: f64::INFINITY,
                falloff_reduction: 0.0,
                falloff_exponent: None,
                stacking: crate::model::FieldStacking::Stack,
                takes_condition_overload: false,
                co_behavior: None,
                forced_proc_count: 1,
                excludes_live_base_damage: false,
                co_base: None,
                co_status_types: None,
                takes_compression: false,
            }),
            orb_blast: panel.orb.and(panel.radial).map(|r| crate::build::loadout::ResolvedLingering {
                heavy_damage_mods_apply: true,
                melee_scaling: None,
                damage: r.damage,
                modified_base: r.modified_base,
                critical_inputs: r.critical_inputs,
                crit_chance: r.crit_chance,
                crit_damage: r.crit_damage,
                status_chance: r.status_chance,
                base_crit_chance: r.base_crit_chance,
                base_crit_damage: r.base_crit_damage,
                base_status_chance: r.base_status_chance,
                tick_rate: 1.0,
                duration_seconds: 0.0,
                first_tick_delay_seconds: 0.0,
                forced_procs: r.forced_procs,
                radius_m: r.radius_m,
                falloff_start_m: r.falloff_start_m,
                falloff_reduction: r.falloff_reduction,
                falloff_exponent: r.falloff_exponent,
                stacking: crate::model::FieldStacking::Stack,
                takes_condition_overload: r.takes_condition_overload,
                co_behavior: None,
                forced_proc_count: 1,
                excludes_live_base_damage: false,
                co_base: None,
                co_status_types: None,
                takes_compression: false,
            }),
            // THE SPECTRAL DAGGER, in the same timed-instance shape the orb's two
            // parts take: an entity acting on its own clock is settled the way
            // a cloud's tick is. `notes: okina_spectral_dagger`.
            spectral_dagger: panel.spectral_dagger.map(|g| {
                let part = |r: crate::build::loadout::ResolvedRadial,
                            strike: bool| crate::build::loadout::ResolvedLingering {
                    heavy_damage_mods_apply: true,
                    melee_scaling: None,
                    damage: r.damage,
                    modified_base: r.modified_base,
                    critical_inputs: r.critical_inputs,
                    crit_chance: r.crit_chance,
                    crit_damage: r.crit_damage,
                    status_chance: r.status_chance,
                    base_crit_chance: r.base_crit_chance,
                    base_crit_damage: r.base_crit_damage,
                    base_status_chance: r.base_status_chance,
                    tick_rate: 1.0,
                    duration_seconds: 0.0,
                    first_tick_delay_seconds: 0.0,
                    // THE STRIKE FORCES TEN COLD STACKS, which is the Genesis's
                    // number; the explosion forces its own one.
                    forced_procs: if strike {
                        crate::rules::damage::ForcedProcs::from_types([DamageType::Cold])
                    } else {
                        r.forced_procs
                    },
                    forced_proc_count: if strike { g.rules.forced_cold_stacks.max(1) } else { 1 },
                    // A STRIKE REACHES ONE BODY at full damage; the explosion
                    // is a 4 m sphere with no falloff.
                    radius_m: if strike { f64::INFINITY } else { r.radius_m },
                    falloff_start_m: if strike { f64::INFINITY } else { r.falloff_start_m },
                    falloff_reduction: if strike { 0.0 } else { r.falloff_reduction },
                    falloff_exponent: if strike { None } else { r.falloff_exponent },
                    stacking: crate::model::FieldStacking::Stack,
                    takes_condition_overload: r.takes_condition_overload,
                    // *"Condition Overload effects are multiplicative to sources
                    // of universal base damage"* — a bracket of its own.
                    co_behavior: Some(crate::model::CoBehavior::Independent),
                    excludes_live_base_damage: true,
                    co_base: None,
                    co_status_types: None,
                    takes_compression: false,
                };
                SpectralDaggerParams {
                    strike: part(g.strike, true),
                    blast: part(g.blast, false),
                    speed_mps: g.speed_mps,
                    rules: g.rules,
                }
            }),
            lingering: compressed_lingering,
            continuous: panel.continuous,
            field_duration_on_empty_reload: panel.field_duration_on_empty_reload,
            multishot_on_last_round: panel.multishot_on_last_round,
            base_multishot_on_last_round: panel.base_multishot_on_last_round,
            multishot_ammo_bonus: panel.multishot_ammo_bonus,
            compression_multiplier,
            compression_base_damage,
            base_damage_below_half_health: panel.base_damage_below_half_health,
            crit_chance_on_undamaged: panel.crit_chance_on_undamaged,
            crit_damage_on_undamaged: panel.crit_damage_on_undamaged,
            combo_count_chance: panel.combo_count_chance + arcane.combo_count_chance,
            combo_count_chance_on_lifted: panel.combo_count_chance_on_lifted + arcane.combo_count_chance_on_lifted,
            arcane,
            headshot_damage_bonus: panel.headshot_damage_bonus,
            weakness_bonus: panel.weakness_bonus,
            headshot_bonus_multiplicative: panel.headshot_bonus_multiplicative,
            noncrit_bonus: panel.noncrit_bonus,
            stacking_buffs: panel.stacking_buffs.clone(),
            critical_inputs: panel.critical_inputs,
            base_crit_chance: panel.crit_chance,
            crit_multiplier: panel.crit_damage,
            crit_multiplier_below_crit_chance: panel.crit_multiplier_below_crit_chance,
            unmodded_crit_chance: panel.base_crit_chance,
            unmodded_crit_damage: panel.base_crit_damage,
            status_chance: panel.status_chance,
            base_status_chance: panel.base_status_chance,
            fire_rate: panel.fire_rate + panel.melee_perks.near_enemy_speed.map_or(0.0, |(per, radius, cap)| {
                let near = std::iter::once(target_distance).chain(arena.others.iter().enumerate()
                    .map(|(i, f)| arena.player_distance_to_body_m(i + 1, f.at)))
                    .filter(|d| *d <= radius).take(cap).count();
                per * near as f64 * panel.base_fire_rate
            }),
            unmodded_fire_rate: panel.base_fire_rate,
            refire: panel.refire,
            charge_seconds: panel.charge_seconds,
            charges_from_magazine: panel.charge_ammo_per_second.is_some(),
            charge_speed: panel.charge_speed,
            bow_cycle: panel.bow_cycle,
            charge_cadence: panel.charge_cadence,
            sustained_fire_rate: panel.sustained_fire_rate,
            // PAX CHARGE turns the magazine into a battery, and this is the
            // one place both halves of it are in hand: the WEAPON states the
            // rate (per chamber, "**not** affected by mods or abilities") and
            // the ARCANE states the delay, as a reload-speed bonus that
            // "stacks additively" with the reload mods.
            //
            // BOTH DELAYS ARE THE SAME, where the Shedu's differ. Its page
            // states two — 1.0 s empty, 0.4 s with rounds left — and Pax
            // Charge's states one, so a split here would be a number nobody
            // published.
            //
            // AN ARCANE THAT CANNOT PAY LEAVES THE WEAPON ALONE rather than
            // taking its own battery away: a chamber whose Pax Charge row
            // nobody has read gets the ordinary reload, which is honest, where
            // a zero rate would be a weapon that never reloads at all.
            echo_multiplier: panel.echo_multiplier,
            battery: match (panel.battery, recharging, panel.recharge_per_second) {
                (_, true, Some(rate)) if rate > 0.0 => {
                    let base_delay =
                        panel.reload_seconds * crate::rules::sim::reload_divisor(1.0 + panel.reload_bonus);
                    Some(crate::model::Battery {
                        regen_per_second: rate,
                        delay_empty_seconds: base_delay,
                        delay_partial_seconds: base_delay,
                        empty_animation_seconds: None,
                        lock_until_full: false,
                    })
                }
                (b, _, _) => b,
            },
            burst: panel.burst,
            frenzy: false,
            magazine_size: panel.magazine_size,
            reload_seconds: panel.reload_seconds,
            by_round_reload: panel.by_round_reload,
            // A CHARGE-BACKED form is "not affected by Ammo Efficiency" (wiki,
            // Torid Incarnon) and every other weapon is. `incarnon.is_some()`
            // is the same marker the magazine rule reads, so the two cannot
            // disagree about which pool is outside the ammo economy.
            //
            // This was hardcoded `false`, which switched ammo efficiency off
            // for EVERY weapon the API simulates — Primary Crux's +60% did
            // nothing, and neither did Frenzy's or a Deadly-Efficiency build.
            // Nothing caught it because every test here builds `FightParams`
            // by hand, where the field defaults to `true`.
            ammo_efficiency_applies: panel.gauge_form.is_none_or(|f| f.single_shot),
            multishot: panel.multishot + lone_bonus,
            base_multishot: panel.base_multishot,
            has_central_beam: panel.has_central_beam,
            seeker: panel.seeker.clone(),
            base_damage_bonus: panel.base_damage_bonus,
            heavy_damage_mods_apply: panel.heavy_damage_mods_apply,
            combo_damage_applies: panel.combo_damage_applies,
            wait_for_lingering: panel.wait_for_lingering,
            damage_loss_per_body: panel.damage_loss_per_body,
            melee_damage_mods_apply: panel.melee_damage_mods_apply,
            universal_damage_mods_apply: panel.universal_damage_mods_apply,
            summoned_by: panel.summoned_by,
            triggers_pistol_ammo: panel.triggers_pistol_ammo,
            co_per_type: panel.co_per_type,
            co_behavior: panel.co_behavior,
            co_base: panel.co_base,
            unswung_fraction: panel.unswung_fraction,
            co_stack: panel.co_stack,
            multishot_stack: panel.multishot_stack,
            crit_chance_on_headshot: panel.crit_chance_on_headshot,
            on_weakpoint: panel.on_weakpoint,
            weakpoint_open: None,
            crit_chance_stack: panel.crit_chance_stack,
            status_damage_multiplier: panel.status_damage_multiplier,
            native_status_damage_bonus: Some(panel.native_status_damage_bonus),
            status_damage_of_type: panel.status_damage_of_type.clone(),
            status_duration_multiplier: panel.status_duration_multiplier,
            elem_dot_bonus: panel.elem_dot_bonus.clone(),
            dot_modified_base: Some(panel.modified_base),
            extra_hit_reads_shift: panel.extra_hit_reads_shift,
            reload_bonus: panel.reload_bonus,
            reload_from_empty_speed: panel.reload_from_empty_speed,
            weakpoint_damage: panel.weakpoint_damage,
            mercy_weakpoint_damage: panel.mercy_weakpoint_damage,
            puncture_max_stacks_bonus: panel.puncture_max_stacks_bonus,
            weakpoint_void_proc_seconds: panel.weakpoint_void_proc_seconds,
            status_spread_chance: panel
                .indirect
                .iter()
                .filter(|(s, _)| *s == crate::model::IndirectStat::StatusSpread)
                .map(|(_, v)| *v)
                .sum(),
            headshot_multiplier: panel.headshot_multiplier,
            crit_tier_upgrade_chance: panel.crit_tier_upgrade_chance,
            slash_on_crit: panel.slash_on_crit,
            weakpoint_crit_chance_relative: panel.weakpoint_crit_chance_relative,
            bodyshot_crit_chance_multiplier: panel.bodyshot_crit_chance_multiplier,
            derived_status_from_crit: panel.derived_status_from_crit,
            derived_crit_from_status: panel.derived_crit_from_status,
            consecutive_hit_damage: panel.consecutive_hit_damage,
            consecutive_hit_radial_only: panel.consecutive_hit_radial_only,
            consecutive_throw_damage: panel.consecutive_throw_damage,
            last_round_damage: panel.last_round_damage,
            first_round_damage: panel.first_round_damage,
            round_restore_on_status: panel.round_restore_on_status,
            instant_reload_on_kill: panel.instant_reload_on_kill,
            magazine_growth_on_empty_reload: panel.magazine_growth_on_empty_reload,
            crit_damage_on_kill: panel.crit_damage_on_kill,
            fire_rate_on_reload: panel.fire_rate_on_reload,
            base_damage_on_reload: panel.base_damage_on_reload,
            base_damage_on_eximus_weakpoint: panel.base_damage_on_eximus_weakpoint,
            acid_shells: panel.acid_shells,
            ground_finisher_explosion: panel.ground_finisher_explosion,
            consume_ammo_only_on_hit: panel.consume_ammo_only_on_hit,
            impact_radial: compressed_impact_radial,
            max_live_projectiles: panel.max_live_projectiles,
            clip_charge_modded_magazine: panel.clip_charge_modded_magazine,
            compression_keeps,
            radial_on_every_pierced_body: panel.radial_on_every_pierced_body,
            spontaneous_singularity: panel.spontaneous_singularity,
            bursting_mass: panel.bursting_mass,
            simulor_parts: panel.simulor_parts.clone(),
            mutalist_parts: panel.mutalist_parts.clone(),
            crit_chance_per_hit: panel.crit_chance_per_hit,
            power_shot_crit_per_hit: panel.power_shot_crit_per_hit,
            combo_script,
            downed_script: panel.downed_script.clone(),
            heavy_script,
            melee_heavy,
            melee_profiles,
            combo_hits_per_enemy: panel.combo_hits_per_enemy,
            follow_through: panel.follow_through,
            melee_radius: panel.melee_radius,
            target_preference: panel.target_preference,
            overguard_damage_bonus: panel.overguard_damage_bonus,
            slam: panel.slam,
            stance_slam_combo_scales: panel.class == "heavy_blade",
            secondary_slam: panel.secondary_slam,
            heavy_radial: panel.heavy_radial,
            combo_tier_heat: panel.combo_tier_heat.clone(),
            glaive_pods: panel.glaive_pods,
            reload_return: panel.reload_return,
            sticky_grenade_chance: panel.sticky_grenade_chance,
            impact_explosion: panel.impact_explosion,
            toxin_death_burst_part: panel.bespoke.as_deref().and_then(|b| b.toxin_death_burst).map(|tb| {
                let mut dv = DamageVector::new();
                dv.add(DamageType::Toxin, tb.damage);
                crate::build::loadout::ResolvedLingering {
                    critical_inputs: None,
                    heavy_damage_mods_apply: false,
                    melee_scaling: None,
                    damage: dv,
                    modified_base: tb.damage,
                    crit_chance: 0.0,
                    crit_damage: 1.0,
                    status_chance: 0.0,
                    base_crit_chance: 0.0,
                    base_crit_damage: 1.0,
                    base_status_chance: 0.0,
                    tick_rate: 1.0,
                    duration_seconds: tb.delay_seconds,
                    first_tick_delay_seconds: 0.0,
                    forced_procs: crate::rules::damage::ForcedProcs::from_types([DamageType::Toxin]),
                    radius_m: tb.radius_m,
                    falloff_start_m: 0.0,
                    falloff_reduction: 0.0,
                    falloff_exponent: None,
                    stacking: crate::model::FieldStacking::Stack,
                    takes_condition_overload: false,
                    co_behavior: None,
                    forced_proc_count: 1,
                    excludes_live_base_damage: true,
                    co_base: None,
                    co_status_types: None,
                    takes_compression: false,
                }
            }),
            shockwave: panel.shockwave,
            heavy: panel.heavy,
            tennokai: if panel.bespoke.as_ref().is_some_and(|b| b.excludes_tennokai_damage) {
                crate::model::Tennokai { damage: 0., ..panel.tennokai }
            } else { panel.tennokai },
            spends_combo: panel.spends_combo,
            combo_multiplies_damage: panel.combo_multiplies_damage,
            combo_duration_seconds: panel.combo_duration_seconds,
            power_spike_decay: (tenno.operator_school == "naramon").then_some(5.0),
            combo_frozen: panel.combo_frozen,
            initial_combo: panel.initial_combo,
            melee_combo_initial: 0,
            melee_combo_held: false,
            heavy_attack_efficiency: panel.heavy_attack_efficiency,
            crit_chance_per_combo: panel.crit_chance_per_combo,
            status_chance_per_combo: panel.status_chance_per_combo,
            combo_gain_chance: panel.combo_gain_chance,
            combo_count_on_slam_hit: panel.combo_count_on_slam_hit,
            combo_count_on_status_hit: panel.combo_count_on_status_hit,
            base_armor_strip_on_impact: panel.base_armor_strip_on_impact,
            status_vulnerability_on_heated_hit: panel.status_vulnerability_on_heated_hit,
            heavy_random_status_at_combo: panel.heavy_random_status_at_combo,
            combo_chance_on_bleed: panel.combo_chance_on_bleed,
            blocked_damage_storage: panel.blocked_damage_storage,
            blocking_ally_transfer: panel.blocking_ally_transfer,
            ally_transfer_radius: panel.ally_transfer_radius,
            gore_chance: panel.gore_chance,
            heavy_teleport_range: panel.heavy_teleport_range,
            evolution_field: panel.evolution_field,
            melee_perks: panel.melee_perks,
            windup_bonus: panel.windup_bonus,
            unmodded_puncture: panel.unmodded_puncture,
            ground_finisher_damage: panel.ground_finisher_damage,
            heavy_shock_fraction: panel.heavy_shock_fraction,
            status_chance_on_lifted: panel.status_chance_on_lifted,
            heavy_attack_damage: panel.heavy_attack_damage,
            slam_damage: panel.slam_damage,
            slam_pull_radius_m: panel.slam_pull_radius_m,
            saxum_set: panel.saxum_set,
            jugulus_set: panel.jugulus_set,
            mecha_set: panel.mecha_set,
            mecha_empowered_bonus: panel.mecha_empowered_bonus,
            hunter_slash_damage_bonus: panel.hunter_slash_damage_bonus,
            tek_set: panel.tek_set,
            strain_set: panel.strain_set,
            strain_infection_crit_damage_per_cyst: panel.strain_infection_crit_damage_per_cyst,
            aero_set: panel.aero_set,
            carnis_set: panel.carnis_set,
            motus_airborne_block: panel.motus_airborne_block,
            boreal_airborne_dr: panel.boreal_airborne_dr,
            proton_wall_latch_multiplier: panel.proton_wall_latch_multiplier,
            // A fight in contact has not built a pile; the card moves it.
            crit_chance_per_hit_initial_stacks: 0,
            crit_chance_per_hit_held: false,
            rs_on_reload: panel.rs_on_reload,
            armor_strip_per_puncture: panel.armor_strip_per_puncture,
            strip_on_kill_in_range: panel.strip_on_kill_in_range,
            instant_reload: panel.instant_reload,
            headshot_streak: panel.headshot_streak,
            crit_damage_below_status_count: panel.crit_damage_below_status_count,
            super_crit_on_status: panel.super_crit_on_status,
            bespoke: panel.bespoke.clone(),
            is_melee_weapon: panel.slot == "melee",
            resets_sentient_adaptation: panel.bespoke.as_ref().is_some_and(|b| b.resets_sentient_adaptation),
            empty_reload_radial: panel.empty_reload_radial,
            heavy_status: panel.heavy_status,
            weakpoint_stacks: panel.weakpoint_stacks,
            spawn_on_kill: panel.spawn_on_kill,
            kill_streak_summon: panel.kill_streak_summon,
            // EARNED, like every other timed buff; the cards move them.
            kill_streak_summon_opens_active: false,
            kill_streak_opens_at: 0,
            beam_ramp_floor: panel.beam_ramp_floor,
            beam_ramp: panel.beam_ramp,
            applies_microwave: panel.applies_microwave,
            independent_procs: panel.independent_procs,
            syndicate_radial: panel.syndicate_radial,
            weapon_life_steal: panel.weapon_life_steal,
            forced_procs: panel.forced_procs.clone(),
            pins_corpses: panel.pins_corpses,
            glass_cast: panel.glass_cast,
            stun_on_contact_seconds: panel.stun_on_contact_seconds,
            knockdown_on_contact: panel.knockdown_on_contact,
            forced_impact_range: panel.forced_impact_range,
            attractor_seconds: panel.attractor_seconds,
            lock_on: panel.lock_on,
            toggle: None,
            pellet_damage: panel.pellet_damage.clone(),
            multishot_adds_damage: panel.multishot_adds_damage,
            sniper_combo: panel.sniper_combo,
            // NOTHING IN HAND. A fight starts with the counter at zero for the
            // same reason it starts with no tendrils up — the card moves it.
            combo_initial: 0,
            combo_held: false,
            combo_builds: panel.sniper_combo_builds,
            tendril_max: panel.tendril_max,
            target_id,
            punch_through_m: panel.punch_through_m,
            infinite_body_punch_through: panel.infinite_body_punch_through,
            projectile_width_m: panel.projectile_width_m,
            projectile_speed_mps: panel.projectile_speed_mps,
            homing: panel.homing,
            projectile_reverse_query: panel.projectile_reverse_query,
            scene_3d,
            range_m: panel.range_m,
            unmodded_range_m: panel.unmodded_range_m,
            base_projectile_speed_scale: panel.base_projectile_speed_scale,
            tendril_range_m: panel.tendril_range_m,
            tendril_acquire_deg: panel.tendril_acquire_deg,
            crit_chance_per_tendril: panel.crit_chance_per_tendril,
            sc_per_tendril: panel.sc_per_tendril,
            // EARNED, like every other timed buff: a fight that has not been
            // in contact has no tendrils up. The card moves it.
            tendrils_initial: 0,
            tendrils_held: false,
            magazine_refill_on_kill: panel.magazine_refill_on_kill,
            proc_conversion: panel.proc_conversion,
            independent_status_proc: panel.independent_status_proc,
            enervate_stacks: 0,
            influence_open: None,
            rage_open: None,
            body_parts,
            gauge_charging_body_parts,
            foe: target,
            duration_seconds,
            locked_stats: panel.locked.clone(),
            locked_buffs: Vec::new(),
            cycle: None,
            // A weapon runs dry only where the game gives no way to resupply
            // (a ground Arch-Gun). Everywhere else the reserve is a panel
            // figure and the sim keeps firing — we do not model pickups, so
            // stopping would be an artefact of the model, not the game.
            // THE WEAPON-ONLY ANSWER: no reserve at all, or one the game
            // refills. A scenario's Infinite-ammo setting is applied on top of
            // this by the caller — see `parse_fight` — and cannot give ammo
            // back to a weapon that has no way to get any.
            infinite_reserve: !panel.has_reserve || !panel.no_resupply,
            has_reserve: panel.has_reserve,
            recoil_runtime: panel.recoil_runtime,
            ammo_cost: panel.ammo_cost,
            reserve_ammo: panel.ammo_reserve,
            unmodded_reserve: panel.unmodded_reserve,
            recoil_reduction: panel.indirect.iter().filter(|(s,_)|*s==crate::model::IndirectStat::Recoil).map(|(_,v)|v).sum::<f64>() + recoil_bonus,
            bodyshot_damage_bonus: panel.indirect.iter().filter(|(stat, _)| *stat == crate::model::IndirectStat::BodyshotDamage).map(|(_, v)| v).sum(),
            arrow_recovery: panel.indirect.iter().filter(|(stat, _)| *stat == crate::model::IndirectStat::ArrowRecovery).map(|(_, v)| v).sum(),
            holstered_reload_fraction: panel.indirect.iter().filter(|(stat, _)| *stat == crate::model::IndirectStat::HolsteredReload).map(|(_, v)| v).sum(),
            // Melee pickup events require an explicit finite-ammo scenario.
            ammo_drops: panel.has_reserve,
            ammo_pickup: panel.ammo_pickup,
            ammo_conversion: panel.ammo_conversion,
            pickup_range_m: f64::INFINITY,
            landscape: false,
            // THE SLOT IS THE CLASS. `ammo_type` states the same thing in 373
            // weapon files and never disagrees with `slot`, so it is derived
            // here rather than read twice.
            ammo_class: match panel.slot {
                "primary" => Some(crate::rules::ammo::Pickup::Primary),
                "secondary" => Some(crate::rules::ammo::Pickup::Secondary),
                _ => None,
            },
            tenno,
        }
    }

    /// THE FIGHT THIS PANEL DESCRIBES, un-armed half included.
    ///
    /// **THE DECISION LIVES HERE AND NOWHERE ELSE.** "Does a stated window mean
    /// a two-panel fight?" has exactly one answer, and a caller that asked
    /// `from_panel` directly would silently run a melee Incarnon as if it were
    /// on for the whole engagement — which is what every surface did before the
    /// window was simulated, and is a build no player can produce.
    ///
    /// `unarmed` is a closure because building it means RESOLVING THE SAME
    /// WEAPON AGAIN without the tiers that state the window, and only the
    /// caller knows how to resolve. It is never called on a gun.
    pub fn for_panel(
        panel: &crate::build::loadout::ResolvedPanel,
        arena: &crate::arena::Arena,
        arcane: &ArcaneFx,
        unarmed: impl FnOnce() -> crate::build::loadout::ResolvedPanel,
    ) -> Self {
        match panel.melee_incarnon {
            Some(window) => {
                Self::melee_incarnon_from_panels(panel, &unarmed(), window, arena, arcane)
            }
            None => Self::from_panel(panel, arena, arcane),
        }
    }

    /// THE ENTRANT'S FIGHT, from the panels it fires and the fight's terms —
    /// the ONE construction the simulator and the optimizer both call, so a
    /// build is scored in the search exactly as it is replayed.
    ///
    /// `cycle_from` is the form a cycle returns to (`fire` is the form it fires);
    /// without one, `unarmed` is a melee Incarnon's other half, asked for only
    /// when the panel states a window (see [`Self::for_panel`]). A Tome's cycle
    /// is told apart by the METER: it fires its primary form throughout and
    /// throws the other one's orb, so its params are the base form's.
    pub fn for_entrant(
        fire: &crate::build::loadout::ResolvedPanel,
        cycle_from: Option<&crate::build::loadout::ResolvedPanel>,
        unarmed: impl FnOnce() -> crate::build::loadout::ResolvedPanel,
        arena: &crate::arena::Arena,
        arcane: &ArcaneFx,
        t: &EntrantTerms,
    ) -> Self {
        let mut p = match cycle_from {
            Some(from) if fire.meter.is_some() => {
                let mut p = Self::tome_cycle_from_panels(from, fire, arena, arcane);
                p.infinite_reserve = from.reserve_is_infinite(t.infinite_ammo);
                p.frenzy = t.frenzy;
                p.locked_buffs = t.frenzy_locks.clone();
                p
            }
            Some(from) => {
                let mut p =
                    Self::incarnon_cycle_from_panels(fire, from, t.frenzy, t.cycle_frenzy_lock, arena, arcane);
                p.infinite_reserve = fire.reserve_is_infinite(t.infinite_ammo);
                p
            }
            None => {
                let mut p = Self::for_panel(fire, arena, arcane, unarmed);
                p.infinite_reserve = fire.reserve_is_infinite(t.infinite_ammo);
                // Frenzy is the WEAPON's passive: it rides whichever form is fired.
                p.frenzy = t.frenzy;
                p.locked_buffs = t.frenzy_locks.clone();
                p
            }
        };
        // Melee has no reserve. Its pickups follow the scenario economy.
        p.ammo_drops = t.ammo_drops && (fire.has_reserve || !t.infinite_ammo);
        p.pickup_range_m = t.pickup_range_m;
        p.landscape = t.landscape;
        p
    }

    /// A MELEE INCARNON, from the same weapon resolved twice: once with the
    /// Genesis tier that states the window and once without it.
    ///
    /// It is the same machinery the gun cycle uses and that is the point — one
    /// concept for "the numbers change part-way through the fight", with the
    /// two things that actually differ said as data. No stat needs a live
    /// bucket of its own to be part of it, which is what a buff-shaped answer
    /// would have cost: the next Genesis grants something nobody made live, and
    /// the card pays nothing while the panel shows it paying.
    ///
    /// NO ANIMATION AND NO MAGAZINE. A melee Incarnon changes numbers, not
    /// attacks, so both transitions are instant and there is no charge
    /// magazine to spend — [`Ends::After`] is the clock instead.
    pub fn melee_incarnon_from_panels(
        armed: &crate::build::loadout::ResolvedPanel,
        unarmed: &crate::build::loadout::ResolvedPanel,
        window: crate::model::MeleeIncarnon,
        arena: &crate::arena::Arena,
        arcane: &ArcaneFx,
    ) -> Self {
        Self {
            cycle: Some(IncarnonCycle {
                // EARNED, like every other consumable here: the fight opens
                // un-armed and buys the window with a heavy attack.
                starts_primed: false,
                base_form: Box::new(Self::from_panel(unarmed, arena, arcane)),
                arms: Arms::HeavyAtCombo {
                    at: window.arm_at_combo,
                    slam_arms: window.slam_arms,
                },
                ends: Ends::After(window.seconds),
                transmute_out_seconds: 0.0,
                transmute_seconds: 0.0,
                reload_bucket: 0.0,
            }),
            ..Self::from_panel(armed, arena, arcane)
        }
        .with_cycle_buffs_aligned()
    }

    /// The REAL Incarnon cycle engagement from both forms' resolved panels. It
    /// OPENS IN THE BASE FORM WITH AN EMPTY GAUGE (`starts_primed: false`, and
    /// the rule is on that field), rebuilds the gauge on weakpoint hits (Frenzy
    /// per `frenzy_lock`), transmutes, dumps the charge magazine and reverts.
    /// Both package state timers scale by the reload-speed bucket.
    ///
    /// `frenzy` is the WEAPON's passive, not a constant: it belongs to
    /// whichever weapon lists the perk (Dual Toxocyst does, the Laetum does
    /// not). Hardcoding it here handed DT's ×2.5-on-headshot fire rate to
    /// every transform weapon and made the caller's on/off knob dead in
    /// cycle mode.
    /// THE CYCLE ARMS BOTH FORMS. One arcane, two answers: the Torid's cloud
    /// pays Primary Compression +240% and its Incarnon beam pays nothing, so
    /// each form spends the arcane against its OWN radius.
    pub fn incarnon_cycle_from_panels(
        incarnon: &crate::build::loadout::ResolvedPanel,
        base: &crate::build::loadout::ResolvedPanel,
        frenzy: bool,
        frenzy_lock: LockMode,
        arena: &crate::arena::Arena,
        arcane: &ArcaneFx,
    ) -> Self {
        let rl = 1.0 + incarnon.reload_bonus;
        let inc_form = incarnon.gauge_form.expect("a gauge cycle requires its transition data");
        let base_form = FightParams {
            frenzy,
            // No ammo-efficiency override here any more: `from_panel` derives
            // it from the panel, and a hardcoded `true` would outrank the data
            // the day a base form became charge-backed. That override existed
            // only to compensate for the broken default it sat next to.
            ..Self::from_panel(base, arena, arcane)
        };
        Self {
            // Frenzy exists in BOTH forms — when
            // the weapon HAS it.
            frenzy,
            locked_buffs: vec![BuffLock {
                buff: LockedBuff::Frenzy,
                mode: frenzy_lock,
            }],
            cycle: Some(IncarnonCycle {
                // The standard reading: earn the first transmute like every
                // other consumable in this sim.
                starts_primed: false,
                base_form: Box::new(base_form),
                // Charge-rate evolutions reduce the required hit count;
                // transitions use their own per-profile package times.
                arms: Arms::Gauge {
                    charge_on: inc_form.charge_on,
                    charges_to_fill: (inc_form.charges_to_fill / (1.0 + inc_form.charge_rate)).ceil() as u32,
                },
                ends: if inc_form.single_shot { Ends::SingleShot } else { Ends::ChargeMagazine },
                transmute_out_seconds: inc_form.transmute_out / crate::rules::sim::time_divisor(rl),
                transmute_seconds: inc_form.transmute_in / crate::rules::sim::time_divisor(rl),
                reload_bucket: rl - 1.0,
            }),
            ..Self::from_panel(incarnon, arena, arcane)
        }
        .with_cycle_buffs_aligned()
    }

    /// Both forms index one stack array by the union of their buff IDs.
    /// Missing grants retain the clock and identity for sampling and configuration.
    fn align_buffs(outer: &mut Vec<crate::model::StackingBuff>, inner: &mut Vec<crate::model::StackingBuff>) {
        let absent = |b: &crate::model::StackingBuff| crate::model::StackingBuff { per_stack: 0.0, ..*b };
        for b in inner.iter() {
            if !outer.iter().any(|o| o.id == b.id) {
                outer.push(absent(b));
            }
        }
        *inner = outer.iter().map(|o| inner.iter().find(|b| b.id == o.id).copied()
            .unwrap_or_else(|| absent(o))).collect();
    }

    /// Mode switching scales with reload speed and shares the weapon's live stacks.
    pub fn with_toggle(mut self, mut other: FightParams, seconds: f64, reload_bonus: f64) -> Self {
        Self::align_buffs(&mut self.stacking_buffs, &mut other.stacking_buffs);
        let rl = 1.0 + reload_bonus;
        self.toggle = Some(super::params::Toggle { other: Box::new(other), switch_seconds: seconds / crate::rules::sim::time_divisor(rl), reload_bucket: rl - 1.0 });
        self
    }

    fn with_cycle_buffs_aligned(mut self) -> Self {
        if let Some(c) = self.cycle.as_mut() {
            Self::align_buffs(&mut self.stacking_buffs, &mut c.base_form.stacking_buffs);
        }
        self
    }

    /// The EXTRA HIT bracket of this form's BASE ATTACK:
    /// `1 + Σ elemental bonuses + Σ (unmodded IPS share × that IPS bonus)`.
    ///
    /// The wiki's `Weapon Hit Damage` term `Unmodded Impact Distribution ×
    /// Impact Bonuses` is why this reads the BASE ATTACK rather than whichever
    /// instance triggered the extra hit, so a slam whose own damage is 100%
    /// Blast still scales its extra hit by the gun's Impact and Puncture mods.
    ///
    /// A RATIO, so the base-damage bucket needs no special handling: `damage`
    /// is `base × (1 + damage mods)` expanded by the element hierarchy and
    /// `dot_modified_base` is the same number before it, so dividing cancels
    /// everything but the bracket. READ AT `t`, because an ability-granted
    /// element is additive with elemental mods and so inside this bracket.
    ///
    /// UNQUANTIZED: an extra hit copies the hit before the snap (M40: 135 and 63
    /// on screen; the snapped vector pops 134 and 62).
    #[inline]
    pub(super) fn extra_hit_bracket(&self, t: f64, w: &CardWindows) -> f64 {
        let mb = match self.dot_modified_base {
            Some(mb) => mb,
            None => self.damage.total(),
        };
        if mb <= 0.0 {
            return 1.0;
        }
        if !self.has_live_elements(t, w) {
            return self.damage.total() / mb;
        }
        self.with_live_elements_unquantized(self.damage, mb, t, w).total() / mb
    }

    /// The (1 + element bonuses) bracket a MOD gives this element's DoT ticks.
    /// Everything with a clock on it is read per tick instead
    /// ([`Self::element_at`]), which is the same number for a mod and the only
    /// right one for a buff.
    #[inline]
    pub(super) fn elem_bracket(&self, t: DamageType) -> f64 {
        // Frenzy DOWN: its injection has a clock, so `element_at` adds it.
        let list = match &self.resting {
            Some(r) => &r.elem_dot_bonus,
            None => &self.elem_dot_bonus,
        };
        for &(x, v) in list {
            if x == t {
                return v;
            }
        }
        1.0
    }
}

/// THE FIRST KILL IS A TIME, and it is recorded wherever a kill is counted —
/// seven places, because damage lands from seven kinds of source. One method so
/// the two can never disagree: a site that counts a kill and forgets the clock
/// would leave `first_kill_at` reading like a weapon that never killed.
#[wfsim_gas_macro::metered]
impl RunResult {
    /// …and how many of them a TENDRIL took DIRECTLY, which is the one kind
    /// that spawns nothing.
    ///
    /// Verbatim from the Ocucor's page, in the rule list its weapon file
    /// transcribes: *"a kill by the primary beam, or by a status effect from
    /// any source (including one a tendril applied), spawns a tendril; a DIRECT
    /// kill by a tendril does NOT spawn another."* So a DoT a tendril left
    /// still pays — it is a status kill — and only the tendril's own hit does
    /// not. The counter is the difference between the two.
    pub(super) fn note_tendril_kills(&mut self, killed: u32, at: f64, in_reach: bool) {
        self.kills_by_tendril += killed;
        self.note_kills(killed, at, in_reach);
    }

    /// A KILL, AND WHETHER WHAT IT DROPPED CAN BE REACHED.
    ///
    /// A pickup lands on the BODY (`FightParams::drop_is_in_reach`) and the
    /// Tenno does not walk, so a body that fell outside the pickup radius
    /// leaves a pack nobody collects. Counting kills without that question
    /// could only ever model an infinite reach.
    pub(super) fn note_kills(&mut self, killed: u32, at: f64, in_reach: bool) {
        if killed > 0 {
            if self.first_kill_at.is_none() {
                self.first_kill_at = Some(at);
            }
            self.kill_timeline.0[(at.max(0.0) as usize).min(TIMELINE_BUCKETS - 1)] += killed;
        }
        self.kills += killed;
        if self.kill_clock_on && !self.kill_clock_paused {
            for _ in 0..killed {
                if self.kill_clock_len < KILL_CLOCK_LEN {
                    self.kill_clock[self.kill_clock_len] = at;
                    self.kill_clock_len += 1;
                }
            }
        }
        if in_reach {
            self.kills_in_reach += killed;
        }
    }
}
