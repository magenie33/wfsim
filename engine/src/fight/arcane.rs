use super::*;

/// One live arcane stacking-buff state, driven by its [`ArcBuffSpec`]
/// (data/arcanes/secondary; all stacking arcane buffs start FULL — user
/// setting — and then run on their own mechanics).
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct ArcState {
    pub(super) stacks: u32,
    pub(super) expiry: f64,
    /// The damage instance that last granted this buff a stack, for the specs
    /// capped at one per instance. 0 = none yet; `ArcRuntime::pull` counts from
    /// 1, so a fresh state can never collide with it.
    pub(super) last_instance: u64,
}

#[wfsim_gas_macro::metered]
impl ArcState {
    /// Apply pending decay per the spec's family and return live stacks.
    ///
    /// A LOCKED buff needs no branch here: its duration is
    /// [`crate::model::NO_TIMEOUT`], so every expiry it computes is infinite
    /// and neither family below can ever fall due.
    pub(super) fn current(&mut self, spec: &ArcBuffSpec, now: f64) -> u32 {
        if spec.all_drop {
            // On-status family (Cascadia Flare, Conjunction Voltage): one
            // shared timer; on timeout ALL stacks drop at once.
            if now >= self.expiry {
                self.stacks = 0;
            }
        } else {
            // Kill family (Merciless/Deadhead/Dexterity): lose ONE stack
            // and reset the timer — the Galvanized-style graceful decay.
            while self.stacks > 0 && self.expiry <= now {
                self.stacks -= 1;
                self.expiry += spec.duration;
            }
        }
        self.stacks
    }

    /// A trigger fired: grant one stack and refresh the timer.
    pub(super) fn bump(&mut self, spec: &ArcBuffSpec, now: f64) {
        self.current(spec, now);
        self.stacks = (self.stacks + 1).min(spec.max_stacks);
        self.expiry = now + spec.duration;
    }
}

#[derive(Default)]
pub(super) struct BleedCombo {
    pub(super) chance: f64,
    pub(super) points: Vec<(f64, f64)>,
}

#[derive(Default)]
struct ChipflipVictim {
    generation: u32,
    start: [f64; 2],
    hits: [u32; 2],
}

/// The run's live arcane runtime: one state per spec in
/// `params.arcane.buffs` (weapon-scoped: shared by both transform forms,
/// like [`GalStacks`]), plus the Sharpened Bullets on-kill CD buff clock.
#[derive(Default)]
pub(super) struct ArcRuntime {
    pub(super) reload_rolls: Vec<f64>,
    pub(super) recall_hits: u32,
    pub(super) recall_bonus_until: f64,
    pub(super) evolution: super::evolution::EvolutionState,
    pub(super) picked_health_orbs: std::collections::BTreeSet<usize>,
    pub(super) support: super::support_spear::Boon,
    pub(super) wielder: Option<super::wielder::Wielder>,
    pub(super) wielder_scaling: Vec<crate::data::arcanes::WielderScaling>,
    pub(super) irradiate: crate::rules::perks::secondary_irradiate::SecondaryIrradiate,
    pub(super) banked_damage: f64,
    pub(super) irradiate_slot: Option<(u64, usize)>,
    pub(super) heavy_puncture_stacks: usize,
    pub(super) owner_seat: Seat,
    pub(super) shards: Vec<melee_shards::Shard>,
    pub(super) shard_hits: Vec<melee_shards::ShardHit>,
    pub(super) slide_orbs: [f64; 3],
    pub(super) pending_fields: Vec<FieldState>,
    pub(super) ready_echoes: Vec<irradiate::ReadyEcho>,
    pub(super) native_random: crate::rules::rng::NativeRng,
    pub(super) bleed_combo: Option<std::rc::Rc<std::cell::RefCell<Vec<BleedCombo>>>>,
    pub(super) shared_native_random: Option<std::rc::Rc<std::cell::RefCell<crate::rules::rng::NativeRng>>>,
    pub(super) encumber_state: crate::model::ConditionalState,
    encumber_updated_at: f64,
    pub(super) heavy_status_duration_until: f64,
    pub(super) states: Vec<ArcState>,
    /// Sharpened Bullets' single refreshable on-kill buff expiry.
    pub(super) crit_damage_kill_expiry_seconds: f64,
    /// A pull, field tick or syndicate blast opens one instance.
    pub(super) instance: u64,
    pub(super) shot_rate: Option<f64>,
    /// WHEN A BLAST WENT OFF, and ONCE PER MOMENT however many stacks did.
    ///
    /// A Blast fuse pays out a damage number, and what an arcane counting
    /// "hits" sees is the MOMENT, not the pile: nine stacks expiring one at a
    /// time are nine, and any number expiring together are one. Kept here
    /// because the three functions that fire fuses already carry this and the
    /// perk that reads them lives a level up.
    ///
    /// A MAX-STACK DETONATION IS NOT IN HERE. It is fired where the tenth stack
    /// is applied rather than by a fuse, so it never reaches this — which is
    /// also what the wiki says of it.
    pub(super) blast_pops: Vec<f64>,
    /// THE WIELDER'S RAGE, when the wielder has one. Here because every path
    /// that reads the live base-damage bucket already carries this runtime.
    pub(super) rage: Option<crate::data::rage::Rage>,
    pub(super) confusion_crit: Option<f64>,
    /// Primary Darkshot active expiry timestamp.
    pub(super) darkshot_until: f64,
    pub(super) pistol_ammo_until: f64,
    /// Shotgun Chipflip per-shot victim windows, shared Stage 2 pass counter
    /// (`TennoAvatar.WeakpointMultiHitCount`), and independent 5 s buff windows.
    pub(super) chipflip_instance: u64,
    chipflip_victims: Vec<ChipflipVictim>,
    pub(super) chipflip_passes: u32,
    pub(super) chipflip_cc_until: f64,
    pub(super) chipflip_cd_until: f64,
    pub(super) plated_round_bonus: f64,
    pub(super) plated_round_until: f64,
    pub(super) shot_key: u64,
    pub(super) packet_fire_rate: Option<f64>,
    pub(super) packet_status_bonus: f64,
    pub(super) multishot_aura_event: Option<(f64, f64, f64)>,
    pub(super) multishot_aura: (f64, f64),
    pub(super) shot_invisible: bool,
    pub(super) shot_combo_multiplier: f64,
    pub(super) heavy_damage_until: f64,
}

#[wfsim_gas_macro::metered]
impl ArcRuntime {
    #[inline]
    pub(super) fn heal_weapon_hit(&mut self, active: &FightParams, t: f64, damage: f64, r: &mut RunResult) {
        if active.weapon_life_steal > 0.0 && damage > 0.0 {
            r.incoming.weapon_health_restored += self.wielder_at(&active.tenno, t)
                .life_steal(damage, active.weapon_life_steal, &mut r.incoming);
        }
    }

    /// A melee bleed retains its owner's combo credit when another seat advances its ticks.
    /// Source: https://wiki.warframe.com/w/Relentless_Combination
    pub(super) fn bleed_combo_point(&self, owner: Seat, at: f64, rng: &mut Rng) {
        if let Some(seats) = &self.bleed_combo {
            let mut seats = seats.borrow_mut();
            let seat = &mut seats[owner.0];
            if seat.chance >= 1.0 || (seat.chance > 0.0 && rng.chance(seat.chance)) {
                seat.points.push((at, 1.0));
            }
        }
    }

    pub(super) fn extra_combo(&self, owner: Seat, at: f64, amount: f64) {
        if let Some(seats) = &self.bleed_combo { seats.borrow_mut()[owner.0].points.push((at, amount)); }
    }

    pub(super) fn collect_bleed_combo(&self, owner: Seat, active: &FightParams, melee: &mut MeleeState, until: f64) {
        if let Some(seats) = &self.bleed_combo {
            let mut seats = seats.borrow_mut();
            let events = &mut seats[owner.0].points;
            events.sort_by(|a,b| a.0.total_cmp(&b.0));
            let due = events.partition_point(|(at, _)| *at <= until);
            for (at, amount) in events.drain(..due) {
                melee.decay_at(active, at);
                if !active.combo_frozen {
                    melee.combo_points += amount;
                    melee.combo_expiry = melee.combo_expiry.max(at + active.combo_duration_seconds);
                }
            }
        }
    }

    pub(super) fn split_packet(&mut self, incoming: &crate::model::ProcCounters, qualified: u32)
        -> crate::model::ProcCounters
    {
        match &self.shared_native_random {
            Some(stream) => incoming.split_combined(qualified, &mut stream.borrow_mut()),
            None => incoming.split_combined(qualified, &mut self.native_random),
        }
    }

    pub(super) fn encumber(&mut self, params: &FightParams, at: f64, foe: &Foe,
        procs: &mut impl crate::rules::status::ProcSink)
    {
        if params.arcane.encumber_chance <= 0.0 { return; }
        // Event-time adapter: simultaneous submissions share an active condition.
        // Positive elapsed simulation time supplies the next effective update.
        if at > self.encumber_updated_at {
            self.encumber_state.update((at - self.encumber_updated_at) as f32);
            self.encumber_updated_at = at;
        }
        use crate::rules::upgrades::{query, OperationType, UpgradeEntry, UpgradeType};
        let kind = UpgradeType::WEAPON_PROC_ON_PROC_CHANCE;
        let root = UpgradeEntry { UpgradeType: kind, OperationType: OperationType::ADD,
            Value: params.arcane.encumber_chance as f32 };
        let suppression = self.encumber_state.active.then_some(UpgradeEntry {
            UpgradeType: kind, OperationType: OperationType::SET, Value: 0.0 });
        let chance = query(kind, 0.0, std::iter::once(root).chain(suppression), false);
        let before = crate::model::ProcCounters::from_types(procs.iter().copied());
        let mut packet = before;
        let selected = match &self.shared_native_random {
            Some(stream) => packet.encumber(chance, foe.valid_double_procs, &mut stream.borrow_mut()),
            None => packet.encumber(chance, foe.valid_double_procs, &mut self.native_random),
        };
        if selected {
            self.encumber_state.activate(params.arcane.encumber_condition);
            for kind in packet.present() {
                if let Some(dtype) = kind.damage_type() {
                    for _ in before.count(kind)..packet.count(kind) { procs.push_proc(dtype); }
                }
            }
        }
    }

    pub(super) fn init(params: &FightParams) -> Self {
        let frame = crate::data::warframes::warframe(&params.tenno.id);
        let (plated_round_bonus, plated_round_until) =
            if params.arcane.plated_round_duration == crate::model::NO_TIMEOUT {
                let mag = match params.cycle.as_ref() {
                    Some(cy) if cy.base_form.battery.is_none() => cy.base_form.magazine_size,
                    None if params.battery.is_none() && !params.uses_reserve_arrows() => {
                        params.magazine_size
                    }
                    _ => 0.0,
                };
                let bonus = params.arcane.plated_round_bonus(mag, mag);
                if bonus > 0.0 {
                    (bonus, crate::model::NO_TIMEOUT)
                } else {
                    (0.0, 0.0)
                }
            } else {
                (0.0, 0.0)
            };
        Self {
            reload_rolls: Vec::new(),
            recall_hits: 0, recall_bonus_until: 0.,
            evolution: Default::default(),
            picked_health_orbs: Default::default(),
            support: Default::default(),
            wielder: None,
            wielder_scaling: if params.arcane.brave > 0. || params.syndicate_radial.is_some()
                || params
                    .bespoke
                    .as_ref()
                    .is_some_and(|b| b.energy_orb_per_cold > 0. || b.weakpoint_kill_energy > 0. || b.slash_kill_shields.is_some() || b.toxin_kill_regen.is_some())
            {
                params.arcane.wielder_scaling.clone()
            } else {
                Vec::new()
            },
            irradiate: crate::rules::perks::secondary_irradiate::SecondaryIrradiate::default(),
            banked_damage: 0.,
            irradiate_slot: None,
            ready_echoes: Vec::new(),
            owner_seat: Seat::WIELDER,
            heavy_puncture_stacks: 0,
            slide_orbs: [0.; 3],
            pending_fields: Vec::new(),
            shards: Vec::new(), shard_hits: Vec::new(),
            native_random: crate::rules::rng::NativeRng::new(0),
            shared_native_random: None,
            bleed_combo: None,
            encumber_state: crate::model::ConditionalState::default(),
            encumber_updated_at: 0.0,
            heavy_status_duration_until: params.heavy_status.map_or(0.0, |s| if s.initial_active { s.duration_seconds } else { 0.0 }),
            states: params
                .arcane
                .buffs
                .iter()
                .map(|s| ArcState {
                    stacks: s.initial_stacks.min(s.max_stacks),
                    expiry: s.duration,
                    last_instance: 0,
                })
                .collect(),
            // Seed active only if configured so (Sharpened Bullets defaults
            // inactive). "Active" is ONE question with one answer everywhere —
            // is `now` before the window's end — and a locked buff simply has
            // no end, so a locked buff that has not fired yet is still off,
            // which is what the label promises.
            crit_damage_kill_expiry_seconds: params
                .crit_damage_on_kill
                .map_or(0.0, |b| if b.initial_active { b.duration } else { 0.0 }),
            instance: 0,
            shot_rate: None,
            blast_pops: Vec::new(),
            rage: (params.rage_open != Some((-1.0, false)))
                .then(|| frame.and_then(|f| f.rage))
                .flatten()
                .map(|s| {
                    let (start, held) = params.rage_open.unwrap_or((0.0, false));
                crate::data::rage::Rage::new(s, start, held)
            }),
            confusion_crit: frame.is_some_and(|f| f.confusion_crit).then_some(0.0),
            darkshot_until: if params.arcane.darkshot_duration == crate::model::NO_TIMEOUT {
                crate::model::NO_TIMEOUT
            } else {
                0.0
            },
            pistol_ammo_until: 0.,
            chipflip_instance: 0,
            chipflip_victims: Vec::new(),
            chipflip_passes: 0,
            chipflip_cc_until: 0.0,
            chipflip_cd_until: 0.0,
            plated_round_bonus,
            plated_round_until,
            shot_key: 0,
            packet_fire_rate: None,
            packet_status_bonus: 0.,
            multishot_aura_event: None,
            multishot_aura: (0., 0.),
            shot_invisible: params.tenno.state.invisible,
            shot_combo_multiplier: 1.0,
            heavy_damage_until: 0.,
        }
    }

    pub(super) fn sample_scourge_procs(
        params: &FightParams,
        combo_multiplier: f64,
        rng: &mut crate::rules::rng::Rng,
        out: &mut [DamageType; 13],
    ) -> usize {
        let count = params.arcane.scourge_count;
        if count == 0
            || combo_multiplier >= 5.0
            || !rng.chance(params.arcane.scourge_chance)
        {
            return 0;
        }
        *out = crate::rules::status::ORDINARY_DAMAGE_TYPES;
        let k = (count as usize).min(out.len());
        for i in 0..k {
            let j = i + rng.index(out.len() - i);
            out.swap(i, j);
        }
        k
    }

    #[inline]
    pub(super) fn try_consume_dauntless(
        &mut self,
        params: &FightParams,
        active: &FightParams,
        t: f64,
        stage_orig_base: f64,
    ) -> f64 {
        let cost = params.arcane.dauntless_overguard_cost;
        if cost <= 0.0 || stage_orig_base <= 0.0 {
            return 1.0;
        }
        if self.wielder_at(&active.tenno, t).try_consume_overguard(cost) {
            (stage_orig_base + params.arcane.dauntless_flat_base_damage) / stage_orig_base
        } else {
            1.0
        }
    }

    #[inline]
    pub(super) fn note_darkshot_hit(
        &mut self,
        params: &FightParams,
        invisible: bool,
        target_had_overguard: bool,
        effective: f64,
        t: f64,
    ) {
        if params.arcane.darkshot_crit_chance > 0.0
            && invisible
            && target_had_overguard
            && effective > 0.0
        {
            self.darkshot_until = self.darkshot_until.max(t + params.arcane.darkshot_duration);
        }
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn note_chipflip_pellet(
        &mut self, params: &FightParams, shot: u64, victim: (usize, u32),
        weak: bool, killed: bool, t: f64, count: u32,
    ) {
        let n = params.arcane.chipflip_threshold;
        if n == 0 || count == 0 { return; }
        // ShotgunMultiPelletHit.lua keys the fixed windows by victim. FIRE_WEAPON
        // clears these tables, leaving the upgrade's pass counter intact.
        if self.chipflip_instance != shot {
            self.chipflip_instance = shot;
            self.chipflip_victims.clear();
        }
        let (body, generation) = victim;
        if self.chipflip_victims.len() <= body {
            self.chipflip_victims.resize_with(body + 1, ChipflipVictim::default);
        }
        let v = &mut self.chipflip_victims[body];
        if v.generation != generation {
            *v = ChipflipVictim { generation, ..Default::default() };
        }
        let i = usize::from(weak);
        if v.hits[i] == 0 || t - v.start[i] > 0.25 {
            v.start[i] = t;
            v.hits[i] = 0;
        }
        v.hits[i] += count;
        // IsDeathInjury lets lethal sub-threshold hits pass Stage 1 immediately.
        if !killed && v.hits[i] < n { return; }
        // UpgradeOnMultiHitThreshold.lua shares `TennoAvatar.WeakpointMultiHitCount`
        // across both body and weakpoint Stage 1 passes, refreshing whichever
        // lane completed the N-pass cycle.
        self.chipflip_passes += count;
        if self.chipflip_passes >= n {
            self.chipflip_passes %= n;
            if weak {
                self.chipflip_cc_until = t + params.arcane.chipflip_duration;
            } else {
                self.chipflip_cd_until = t + params.arcane.chipflip_duration;
            }
        }
    }

    #[inline]
    pub(super) fn chipflip_cc(&self, params: &FightParams, t: f64) -> f64 {
        if t < self.chipflip_cc_until { params.arcane.chipflip_bonus } else { 0.0 }
    }

    #[inline]
    pub(super) fn chipflip_cd(&self, params: &FightParams, t: f64) -> f64 {
        if t < self.chipflip_cd_until { params.arcane.chipflip_bonus } else { 0.0 }
    }

    // OnPistolWeakPointKillNoJetPistolCondition. CanReproc=0 also skips the roll.
    pub(super) fn pistol_weakpoint_kill(&mut self, active: &FightParams, at: f64, rng: &mut Rng) {
        if active.triggers_pistol_ammo && at >= self.pistol_ammo_until {
            if let Some((chance, duration)) = active.tenno.hit_arcanes.pistol_ammo {
                if rng.chance(f64::from(chance)) {
                    self.pistol_ammo_until = at + duration;
                }
            }
        }
    }

    pub(super) fn heavy_kill(&mut self, active: &FightParams, now: f64) {
        if active.arcane.brave > 0. {
            self.wielder_at(&active.tenno, now).brave_kill(active.arcane.brave, now);
        }
        if let Some((_, cap)) = active.melee_perks.heavy_kill_puncture { self.heavy_puncture_stacks = (self.heavy_puncture_stacks + 1).min(cap); }
        if let Some(s) = active.heavy_status {
            self.heavy_status_duration_until = now + s.duration_seconds;
        }
    }

    pub(super) fn status_duration(&self, params: &FightParams, now: f64) -> f64 {
        let bonus = params.heavy_status.filter(|_| now < self.heavy_status_duration_until)
            .map_or(0.0, |s| s.duration_bonus);
        (params.status_duration_multiplier + bonus).max(0.0)
    }

    /// Rage's share of the base-damage bucket at `now`; 0 without one.
    pub(super) fn rage_bonus(&self, now: f64) -> f64 {
        self.rage.map_or(0.0, |g| g.bonus(now))
    }

    /// Sharpened Bullets' on-kill window end — the replay reads it to say
    /// whether that buff is up.
    pub(super) fn crit_damage_kill_expiry_seconds(&self) -> f64 {
        self.crit_damage_kill_expiry_seconds
    }

    /// Live stacks of whichever specs belong to `owner`. They share one count
    /// by construction (one arcane is one card), so the first answers for all.
    pub(super) fn owner_stacks(&mut self, fx: &ArcaneFx, owner: &str, now: f64) -> u32 {
        for (s, st) in fx.buffs.iter().zip(self.states.iter_mut()) {
            let o = if s.owner.is_empty() { fx.id.as_str() } else { s.owner.as_str() };
            if o == owner {
                return st.current(s, now);
            }
        }
        0
    }

    #[inline]
    pub(super) fn note_plated_round(
        &mut self,
        fx: &crate::data::arcanes::ArcaneFx,
        loaded: f64,
        max_magazine: f64,
        now: f64,
    ) {
        if fx.plated_round_duration > 0.0
            && fx.plated_round_duration < crate::model::NO_TIMEOUT
            && loaded > 0.0
            && max_magazine > 0.0
        {
            self.plated_round_bonus = fx.plated_round_bonus(loaded, max_magazine);
            self.plated_round_until = now + fx.plated_round_duration;
        }
    }

    /// Σ per_stack × live stacks over every buff granting `grant`.
    #[inline]
    pub(super) fn total(&mut self, specs: &[ArcBuffSpec], grant: ArcGrant, now: f64) -> f64 {
        let mut sum = if grant == ArcGrant::ReloadSpeed && now < self.support.until {
            0.5
        } else if grant == ArcGrant::BaseDamage && now < self.plated_round_until {
            self.plated_round_bonus
        } else {
            0.
        };
        if let Some(wielder) = self.wielder.as_mut().filter(|_| !self.wielder_scaling.is_empty()) {
            wielder.expire(now);
            for rule in self.wielder_scaling.iter().filter(|r| r.grant == grant) {
                let bonus = if wielder.energy_fraction() + 1e-12 < rule.min_energy_pct {
                    0.0
                } else {
                    ((wielder.stat(rule.stat) - rule.above).max(0.0) * rule.per_unit).min(rule.cap)
                };
                sum += bonus - rule.initial_bonus;
            }
        }
        for (s, st) in specs.iter().zip(self.states.iter_mut()) {
            if s.grant == grant {
                sum += s.per_stack * st.current(s, now) as f64;
            }
        }
        sum
    }

    /// Open the next damage instance. Called once per trigger pull, and once
    /// per off-pull instance (a field tick, a syndicate blast) — never per
    /// pellet and never per proc, which is exactly what the cap below means.
    pub(super) fn next_instance(&mut self) {
        self.instance += 1;
    }

    /// Fire `trigger`: every matching buff gains a stack.
    ///
    /// Only specs with an explicit instance gate coalesce simultaneous procs.
    pub(super) fn bump_trigger(&mut self, specs: &[ArcBuffSpec], trigger: ArcTrigger, now: f64) {
        self.bump_trigger_at(specs, trigger, now, None);
    }

    fn bump_trigger_at(
        &mut self,
        specs: &[ArcBuffSpec],
        trigger: ArcTrigger,
        now: f64,
        distance_m: Option<f64>,
    ) {
        let instance = self.instance;
        for (s, st) in specs.iter().zip(self.states.iter_mut()) {
            if s.trigger != trigger {
                continue;
            }
            if let Some(limit) = s.max_distance_m {
                if !distance_m.is_some_and(|d| crate::rules::space::within(d, limit)) {
                    continue;
                }
            }
            if s.one_per_instance {
                if st.last_instance == instance {
                    continue;
                }
                st.last_instance = instance;
            }
            st.bump(s, now);
        }
    }

    pub(super) fn shatter_glass(&mut self, owner: Seat, body: &mut Body, index: usize, params: &FightParams, t: f64) {
        let Some(glass) = body.state.glass.take() else { return };
        if glass.expires <= t { return; }
        let pos = body.state.at;
        let center = params.scene_3d.as_ref().map_or(crate::rules::geometry::Vec3([pos.x, 0.0, pos.y]), |s| s.beam_center(index));
        for host in [true, false] {
            let mut part = lingering_of(&glass.burst, None);
            if host {
                part.status_chance = 1.0;
                part.base_status_chance = 0.0;
            } else {
                part.damage = glass.outer;
            }
            self.pending_fields.push(FieldState { attack: modular::Attack::Ordinary, disc: None, carrier: None, corpse_motion: None, attraction: None, attached_host: None,
                evolution: true, co_host: None, glass_recipient: Some((index, host)), owner, part, center: Some(center),
                damage_multiplier: 1.0, expires_at: None, ticks_left: 1, next_tick: t,
            });
        }
    }

    pub(super) fn queue_evolution_field(&mut self, owner: Seat, active: &FightParams, heavy_slam: bool,
        center: crate::rules::geometry::Vec3, at: f64) {
        if let Some(part) = active.evolution_field.filter(|_| active.melee_perks.field.is_some_and(|f| f.heavy_slam == heavy_slam)) {
            self.pending_fields.push(FieldState { attack: modular::Attack::Ordinary, disc: None, carrier: None, corpse_motion: None, attraction: None, attached_host: None,
                evolution: true, co_host: None, glass_recipient: None, owner, part, center: Some(center),
                damage_multiplier: if heavy_slam { 1.0 + active.slam_damage } else { 1.0 },
                expires_at: None, ticks_left: (part.duration_seconds * part.tick_rate).round() as u32,
                next_tick: at + part.first_tick_delay_seconds,
            });
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn body_kill(&mut self, owner: Seat, params: &FightParams, active: &FightParams, now: f64,
        index: usize, at: crate::rules::space::Vec2, debuffs: &DebuffState) {
        if owner == self.owner_seat {
            if let Some(chance) = active.instant_reload_on_kill {
                self.reload_rolls.push(chance);
            }
            self.evolution_kill(params, active, now, debuffs);
        }
        if now < self.support.inside_until { self.support.earned = true; }
        if active.evolution_field.is_some() {
            let center = params.scene_3d.as_ref().map_or(crate::rules::geometry::Vec3([at.x, 0.0, at.y]), |s| s.root(index));
            self.queue_evolution_field(owner, active, false, center, now);
        }
        self.on_kill(params, now, params.player_distance_m(index, at));
    }

    /// ANY kill: arcane on-kill buffs stack when within any per-spec distance
    /// gate; Sharpened Bullets refreshes.
    pub(super) fn on_kill(&mut self, params: &FightParams, now: f64, kill_distance_m: f64) {
        if let Some((value, duration, range)) = params.bespoke.as_ref().and_then(|b| b.kill_multishot_aura) {
            self.multishot_aura_event = Some((value, now + duration, range));
        }
        self.bump_trigger_at(&params.arcane.buffs, ArcTrigger::Kill, now, Some(kill_distance_m));
        if let Some(b) = params.crit_damage_on_kill {
            self.crit_damage_kill_expiry_seconds = now + b.duration;
        }
    }

    /// Sharpened Bullets' live RELATIVE crit-damage addition (it joins the
    /// crit-damage bucket, so each attack part scales its own base by it).
    pub(super) fn cd_bonus(&self, params: &FightParams, now: f64) -> f64 {
        match params.crit_damage_on_kill {
            Some(b) if now < self.crit_damage_kill_expiry_seconds => b.value,
            _ => 0.0,
        }
    }
}

#[cfg(test)]
mod rank_and_expiry {
    use super::ArcState;
    use crate::data::{arcanes::for_slot, tenno::default_tenno};
    use crate::model::{NO_TIMEOUT, StackPolicy};

    #[test]
    fn combo_swap_expires_both_grants_together_unless_locked() {
        let card = for_slot("secondary", "secondary_outburst").unwrap();
        let fx = card.fx(5, StackPolicy::Emergent, &[], default_tenno());
        assert_eq!(fx.buffs.len(), 2);
        for mut spec in fx.buffs {
            assert_eq!(spec.initial_stacks, 0);
            assert_eq!(spec.duration, 30.0);
            let mut state = ArcState { stacks: 12, expiry: spec.duration, last_instance: 0 };
            assert_eq!(state.current(&spec, 29.99), 12);
            assert_eq!(state.current(&spec, 30.0), 0);
            spec.duration = NO_TIMEOUT;
            state.stacks = 12;
            state.expiry = spec.duration;
            assert_eq!(state.current(&spec, 60.0), 12);
        }
    }

    #[test]
    fn armor_bonus_scales_both_slope_and_cap_with_rank() {
        let card = for_slot("primary", "primary_bulwark").unwrap();
        let mut frame = default_tenno().clone();
        for rank in 0..=5 {
            let slope = 0.005 + 0.001 * f64::from(rank);
            for armor in [1000.0, 1100.0, 1500.0, 1600.0] {
                frame.armor = armor;
                let fx = card.fx(rank, StackPolicy::Emergent, &[], &frame);
                let rule = &fx.wielder_scaling[0];
                assert!((rule.per_unit - slope).abs() < 1e-12);
                assert!((rule.initial_bonus - slope * (armor - 1000.0).min(500.0)).abs() < 1e-12);
            }
        }
    }
}
