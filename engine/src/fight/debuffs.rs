use super::*;

/// Shared by the targets of one fight. A false bit proves every queue in
/// that group empty. A true bit asks the normal drain to inspect the queues.
#[derive(Default)]
pub(super) struct PendingEvents {
    area: std::cell::Cell<bool>,
    toxin: std::cell::Cell<bool>,
}

#[wfsim_gas_macro::metered]
impl PendingEvents {
    pub(super) fn bind(bodies: &mut [Body]) -> std::rc::Rc<Self> {
        let pending = std::rc::Rc::new(Self::default());
        // Initial conditions may already have queued work.
        pending.area.set(true);
        pending.toxin.set(true);
        for body in bodies {
            body.debuffs.pending_events = Some(pending.clone());
        }
        pending
    }

    #[inline]
    pub(super) fn area_flag(&self) -> bool {
        self.area.get()
    }

    #[inline]
    pub(super) fn area_due(&self, bodies: &[Body], at: f64) -> bool {
        if !self.area.get() {
            Self::check_area(false, bodies);
            return false;
        }
        bodies.iter().any(|body| body.debuffs.has_area_pending(at))
    }

    #[inline]
    fn check_area(pending: bool, bodies: &[Body]) {
        // Debug checks read storage directly so they never charge a metered query.
        debug_assert!(pending || bodies.iter().all(|body| {
            let db = &body.debuffs;
            db.radial_ticks.is_empty() && db.area_hit.is_empty()
                && db.pending_proliferations.is_empty() && db.pending_saxum.is_empty()
                && db.transfers.is_empty() && db.pending_mecha.is_empty() && db.pending_cold_spreads.is_empty()
                && db.pending_pulls.is_empty() && db.magnetic_wielder_kill_offset.is_none()
                && db.corpse_clouds.is_empty()
        }));
    }

    /// Clear before draining. Work produced by the drain itself sets the bit again.
    #[inline]
    pub(super) fn take_area(bodies: &[Body]) -> bool {
        let Some(flags) = bodies.first().and_then(|b| b.debuffs.pending_events.as_ref()) else { return true };
        let pending = flags.area.replace(false);
        Self::check_area(pending, bodies);
        pending
    }

    #[inline]
    pub(super) fn take_toxin(bodies: &[Body]) -> bool {
        let Some(flags) = bodies.first().and_then(|b| b.debuffs.pending_events.as_ref()) else { return true };
        let pending = flags.toxin.replace(false);
        debug_assert!(pending || bodies.iter().all(|b| b.debuffs.pending_toxin_bursts.is_empty()));
        pending
    }
}

/// Target-side debuff state — the payloads of all proc types a combined
/// vector can produce (data/debuffs/*.yaml; simplifications noted inline).
#[derive(Default)]
pub(super) struct DebuffState {
    pub(super) pending_events: Option<std::rc::Rc<PendingEvents>>,
    pub(super) external: Vec<super::starting_conditions::ExternalProc>,
    pub(super) fixed_types: Option<u8>,
    pub(super) extra_types: u8,
    pub(super) vip_slots: Vec<(DamageType, u32, f64)>,
    pub(super) vip_serial: u32,
    pub(super) vip_duration_cache: Option<(f64, f64, f64)>,
    pub(super) affinity_award: f64,
    pub(super) displacement: Option<super::displacement::Motion>,
    pub(super) pending_pulls: Vec<super::displacement::PendingPull>,
    pub(super) magnetic_wielder_kill_offset: Option<crate::rules::geometry::Vec3>,
    pub(super) frozen_at: Option<f64>,
    pub(super) frozen_pose: u8,
    pub(super) petrified_until: f64,
    pub(super) anim_clock: f64,
    pub(super) anim_clock_at: f64,
    pub(super) anim_slow_cached: f64,
    pub(super) stagger_until: f64,
    pub(super) stagger_start_anim: f64,
    pub(super) stagger_end_anim: f64,
    pub(super) big_stagger_until: f64,
    pub(super) big_stagger_start_anim: f64,
    pub(super) big_stagger_end_anim: f64,
    pub(super) stagger_dir_quadrant: u8,
    pub(super) stun_panic_until: f64,
    pub(super) elec_stun_start_anim: f64,
    pub(super) elec_stun_end_anim: f64,
    pub(super) heat_panic_window: Option<(f64, f64)>,
    pub(super) heat_panic_start_anim: f64,
    pub(super) heat_panic_end_anim: f64,
    pub(super) kd_start_anim: f64,
    pub(super) kd_end_anim: f64,
    pub(super) kd_phases: (f64, f64, f64),
    pub(super) kd_failsafe_wall_end: f64,
    pub(super) stagger_cooldown_until: f64,
    pub(super) reaction_pose_idx: Option<u8>,
    pub(super) cold_slow_base: f64,
    pub(super) sleep_wake_health: Option<f64>,
    pub(super) ragdoll_until: f64,
    pub(super) ragdoll_start_anim: f64,
    pub(super) lift_bounce_anim: f64,
    pub(super) lift_bounces: u8,
    pub(super) petrify_hits: [u32; crate::formation::MAX_COMBATANTS],
    pub(super) inkblot_until: f64,
    pub(super) trap_mark: Option<(Seat, f64)>,
    pub(super) pending_traps: Vec<(Seat, f64)>,
    pub(super) disarmed: bool,
    pub(super) orb_contributors: [f64; crate::formation::MAX_COMBATANTS],
    pub(super) pending_orbs: Vec<(Seat, f64)>,
    pub(super) ink_until: f64,
    /// THE TICK SCHEDULER'S SCRATCH, reused across calls.
    ///
    /// `process_ticks` runs once per SHOT per BODY — a 19x19 ruler is ~300,000
    /// calls a run — so building a fresh heap each time cost more than the scan
    /// it replaced (measured: 444 multishot a run -> 772). It lives here rather than in
    /// a local because the capacity is what is worth keeping, and a body's
    /// schedule is the same size from one shot to the next.
    ///
    /// SCRATCH, not state: it holds nothing between calls and is refilled from
    /// `dots`/`heat`/`blast` every time. Taken out and put back around the loop,
    /// which is what lets the loop hold `&mut self` for everything else.
    pub(super) tick_q: std::collections::BinaryHeap<std::cmp::Reverse<TickKey>>,
    /// The clock reading this state was last pruned at — see [`Self::prune`].
    ///
    /// An OPTION rather than a sentinel float: the derived default of an `f64`
    /// is 0.0, which is a real instant here — the first shot of every
    /// engagement is fired at it — so a bare number would have skipped the one
    /// prune it must never skip. `None` cannot collide with a clock reading.
    pub(super) pruned_at: Option<f64>,
    /// Lower bound on the next expiry across the piles in `prune_proc_piles`.
    /// Add through `push_proc_stack`, `apply_cold_proc`, or the thaw path.
    /// Eviction and local pruning may leave the bound stale-low.
    pub(super) proc_piles_due: Option<f64>,
    /// GAS CLOUDS AND TESLA ARCS THIS BODY IS THE ORIGIN OF, waiting to be
    /// handed to everybody standing near it.
    ///
    /// Gas and Electricity are the only two elements whose proc is an AREA:
    /// gas leaves "a gas cloud that deals a tick of damage each second to all
    /// enemies within a 3-meter radius", and an Electricity proc "chains
    /// between nearby enemies" where "only the original target will be
    /// stunned". SO ONLY THE DoT TRAVELS — the stun, the arcane triggers and
    /// the stack counts stay on the body that was hit.
    /// Host-emitted Electricity / Gas radial pulses produced when this body's
    /// consolidated tick fired, waiting for `drain_area_procs` to deliver to
    /// neighbours within radius.
    pub(super) radial_ticks: Vec<RadialTick>,
    pub(super) corpse_clouds: Vec<(RadialTick, f64)>,
    /// INSTANT area damage this body owes its neighbours — Blast detonations
    /// and Acid Shells corpse explosions.
    pub(super) area_hit: Vec<AreaHit>,
    pub(super) spinnerex_hit_at: Option<(Seat, f64)>,
    pub(super) pending_toxin_bursts: Vec<(Seat, f64, u32)>,
    pub(super) contagious_bond_seats: u8,
    pub(super) pending_proliferations: Vec<ProliferationPending>,
    pub(super) saxum_set: Option<crate::model::SaxumSet>,
    pub(super) pending_saxum: Vec<PendingSaxumExplosion>,
    pub(super) mecha_set: Option<crate::model::MechaSet>,
    pub(super) mecha_marked_until: f64,
    pub(super) pending_mecha: Vec<MechaSpreadPending>,
    pub(super) aero_sleep_until: f64,
    pub(super) aero_sleep_damage: f64,
    pub(super) aero_wake_threshold: f64,
    pub(super) pending_cold_spreads: Vec<(f64, f64, f64, usize)>,
    pub(super) heat_owner: Option<Seat>,
    pub(super) heat_form: Option<crate::model::FormKind>,
    pub(super) heat_proliferated: f64,
    /// True while settling status procs of an Extra Hit triggered by an Acid
    /// Shells corpse explosion, so resulting status kills do not recursively
    /// trigger another corpse explosion (Update 44.1.3).
    pub(super) in_corpse_explosion_extra_hit: bool,
    /// Bitmask by `DamageType as u32` of live damaging status families that
    /// include at least one non-corpse-explosion application.
    pub(super) weapon_status_mask: u32,
    /// Bitmask by `DamageType as u32` of live damaging status families that
    /// received an Acid-Shells-Extra-Hit application.
    pub(super) corpse_extra_status_mask: u32,
    /// One six-second Microwave stack shared with starting conditions.
    pub(super) microwave_until: Option<f64>,
    pub(super) slow_fields: Vec<(Seat, u64, f64, f64)>,
    pub(super) last_interrupt: Option<f64>,
    pub(super) shard_proxies: Vec<melee_shards::AttachedProxy>,
    pub(super) sleep_until: f64,
    pub(super) stunned_until: f64,
    pub(super) finisher_until: f64,
    pub(super) suspended_until: f64,
    pub(super) impaled_until: f64,
    pub(super) impale_vulnerability: f64,
    pub(super) charge_shock_until: [f64; MAX_COMBATANTS],
    pub(super) status_damage_vulnerability: f64,
    /// LIFTED expiry — a crowd-control state, and the second status in this
    /// struct whose whole payload is that it COUNTS.
    ///
    /// The wiki files it under `Status_Effect` §"Independent from Damage": it
    /// comes from a specific weapon rather than from the type draw, so it never
    /// competes for the roll and never renormalises anyone else's. Its
    /// combat effect is to suspend the target, which this arena has no concept
    /// of (docs/UNMODELLED.md §"no movement") — what it does have is Condition
    /// Overload, which counts Lifted (MECHANICS §"Condition Overload").
    ///
    /// ONE EXPIRY, not a stack list: it is a STATE, so a second application
    /// refreshes it rather than adding to it. 1 s.
    pub(super) lifted: Option<f64>,
    /// KNOCKED DOWN — the third invisible status, and the one melee cannot
    /// avoid: *"Universal: Players and enemies fall to the ground. Counts as
    /// an individual status for Condition Overload, Galvanized Aptitude,
    /// Galvanized Savvy, and Galvanized Strike"* (wiki, Status Effect
    /// §"Independent from Damage", verbatim).
    ///
    /// EVERY SLAM FORCES IT, so on a slam build it is a permanent Condition
    /// Overload stack and worth +80% — which is why it could not be left out
    /// and why its duration matters. Its CC half is not modelled and cannot be:
    /// this arena has no movement (docs/UNMODELLED.md).
    ///
    /// ONE EXPIRY, not a stack list, for the same reason `lifted` is: it is a
    /// STATE, so a second application refreshes it.
    pub(super) knockdown: Option<f64>,
    /// Stagger stack expiries (6 s, FIFO). No combat payload on a dummy.
    pub(super) stagger: Vec<f64>,
    /// Weakened stacks (10 s): +5% flat crit chance received per stack.
    pub(super) weakened: Vec<f64>,
    /// FLENSING SPIKES' count: BULLETS that have landed a Puncture proc on this
    /// body, and it never goes down (MEASUREMENTS M102). Not a stack count —
    /// one bullet proccing Puncture twice still counts once — and not a
    /// window: the armour does not come back when the Puncture lapses.
    pub(super) flensed: u32,
    /// The bullet (`RunResult::pellets` at its landing) that last counted
    /// above, so a second proc off the same bullet — its explosion, a
    /// multi-proc — is the same bullet and not another.
    pub(super) flensed_by: Option<u32>,
    /// Freeze (Cold) stacks: +0.10/+0.05 flat crit DAMAGE received; cap 4
    /// while overguard holds (never Frozen). The 10th proc consumes all
    /// stacks and enters the Frozen state (`frozen_until`).
    pub(super) freeze: Vec<f64>,
    /// The Frozen state (data/debuffs/frozen.yaml): mutually exclusive
    /// with Freeze — the 10th Cold proc consumes the 9 stacks; while
    /// active, Cold procs are inert and crit damage received is +1.00
    /// flat; on expiry Freeze is SET to exactly 3 fresh 6 s stacks.
    pub(super) frozen_until: Option<f64>,
    /// Disrupt (Magnetic) stacks: shield/overguard damage taken
    /// × (2 + 0.25·(stacks−1)), live.
    pub(super) disrupt: Vec<f64>,
    /// Virus (Viral) stacks: HEALTH damage taken × (2 + 0.25·(stacks−1)),
    /// live per tick (the official live-evaluation example).
    pub(super) virus: Vec<f64>,
    /// Corrosion stacks (8 s): armor × (1 − (0.20 + 0.06·stacks)).
    pub(super) corrosion: Vec<f64>,
    /// JAHU CANTICLE'S accumulated armour strip on THIS body — see
    /// [`DebuffState::canticle_strip`]. A fraction, never a count, and it never
    /// expires: the card states no duration.
    pub(super) canticle_armor_strip: f64,
    /// Confusion (Radiation): no single-target combat payload; tracked for
    /// CO type counting.
    pub(super) confusion: Vec<f64>,
    /// Void status (`RadiantBulletAttractor`) CO-stack expiry (one active instance,
    /// `max(old, incoming)` duration). The live 3D bubble's lifetime and initial
    /// `AutoTargetPart` (`HEAD`, `TORSO`, or `ANY_PART`) live alongside this on
    /// `radiant_attractor_until` / `radiant_attractor_part` so Scourge's separate
    /// 1 m head bubble (`head_attractor_until`) never aliases a 2 m Void bubble.
    pub(super) attractor: Vec<f64>,
    /// Status Chance Vulnerability (Tau), one expiry a stack — see
    /// [`DebuffState::received_proc_chance`].
    pub(super) tau: Vec<f64>,
    pub(super) tau_impact: Vec<f64>,
    pub(super) tau_puncture: Vec<f64>,
    pub(super) tau_slash: Vec<f64>,
    pub(super) blast: Vec<BlastStack>,
    /// THE SHOT THAT FILLED THE PILE, as `(RunResult::shots, instant)`. A Blast
    /// proc from that same shot after the pile went off is LOST, not the first
    /// stack of the next pile: a Boar Prime at 8 procs a shot detonates on its
    /// second shot and keeps nothing, at 17 pellets once a shot (MEASUREMENTS M108).
    pub(super) blast_spent_by: Option<(u32, f64)>,
    /// APPEND THROUGH [`Self::push_dot`], never `dots.push`: it keeps
    /// the due bound, radial provenance and shared clock in sync with the list.
    pub(super) dots: Vec<Dot>,
    /// Slash and Toxin rotate independently on updates containing applications.
    pub(super) delayed_cursor: [Option<(f64, u8)>; 2],
    /// One weapon per seat. The source derivation distinguishes a weapon
    /// application, its extra hit and transferred status damage.
    pub(super) delayed_groups: Vec<(u8, u32, crate::rules::status::radial::GroupKey)>,
    /// Caller-supplied radial group keys interned by 1-based `NonZeroU16`.
    pub(super) native_groups: Vec<crate::rules::status::radial::GroupKey>,
    /// First radial group key applied on this body (`native_group = None` fast path).
    pub(super) default_radial_source: Option<crate::rules::status::radial::GroupKey>,
    /// Latest active Magnetic stack's `(group_key, instigator)`.
    pub(super) last_disrupt_source: Option<(crate::rules::status::radial::GroupKey, Seat)>,
    /// Transient group override while `push_break_proc` applies forced Electricity.
    pub(super) pending_break_group: Option<crate::rules::status::radial::GroupKey>,
    /// Sub-tick (`< 1.0 s` or `FLT_EPSILON` at `<= -100%`) active expiries for Slash/Electricity/Toxin/Gas.
    pub(super) subtick_dot_until: [Option<f64>; 4],
    /// Zero-duration (`FLT_EPSILON` at `<= -100%`) Heat active expiry for same-batch CO.
    pub(super) subtick_heat_until: Option<f64>,
    /// One bit per live type; `u32::MAX` requests a live scan after explicit invalidation.
    pub(super) live_dot_types: u32,
    /// Live (`ticks_left > 0`, un-evicted) stack counts for Slash, Electricity, Toxin and Gas.
    pub(super) live_dot_counts: [u32; 4],
    /// FIFO un-evicted slot indices per DoT family while its count stays within `DOT_CAP_RING_MAX`.
    pub(super) dot_rings: [DotCapRing; 4],
    /// Per-family shared-clock state and monotonic first-live cursor for Electricity and Gas.
    pub(super) consolidated_clocks: [ConsolidatedClock; 2],
    /// Native `DamageProc` radial timer state `(active_until, next_tick)` for
    /// Electricity (`[0]`) and Gas (`[1]`): resets only on inactive -> active
    /// (`0x140864e3f..0x140864eba`) and steps by `1.0 s` on each pulse
    /// (`0x14131216d..0x1413121c0`).
    pub(super) radial_clock: [Option<(f64, f64)>; 2],
    /// Evicted tombstone slots currently sitting in `dots` awaiting compaction.
    pub(super) dot_tombstones: u32,
    /// Incremented whenever `dots` or `heat` mutates so `process_ticks` detects callback changes.
    pub(super) dots_gen: u32,
    pub(super) heat_gen: u32,
    /// All live slots share one finite clock, one consolidated type and no group key.
    /// Advancing the group or removing slots preserves this; appends must recheck it.
    pub(super) dots_share_clock: bool,
    /// A conservative history of Gas and non-native seeds in the two radial families.
    /// Removal may leave a bit set. An unset bit proves absence.
    pub(super) radial_history: u8,
    /// Electricity/Gas use the latest application's landing for the whole tick
    /// and its lethal weak-point flag; each Dot still owns its hit seed (M100).
    pub(super) proc_landings: [ProcLanding; 2],
    /// NO DoT TICKS BEFORE THIS — a LOWER bound on the earliest `next_tick` in
    /// `dots`, `None` when nothing is known. Set exactly at the end of every
    /// tick pass and lowered by every append; a removal only raises the truth,
    /// so the bound holds through it. A body under Melee Influence carries
    /// ~340 DoTs and is asked at every shot, and more than half of those asks
    /// find nothing due: this is what lets them answer at once.
    pub(super) dots_due: Option<f64>,
    pub(super) heat: Option<HeatEntity>,
    /// Heat armor-strip ramp-DOWN (ignite.yaml): after the entity dies at
    /// `.0` with strip `.1`, armor returns 50→40→30→15→0% in 1.5 s steps.
    pub(super) heat_decay: Option<(f64, f64)>,
    pub(super) spore_hit: Option<(f64, crate::model::SporeOnKillSpec)>,
    pub(super) spore_buff_until: Option<f64>,
    pub(super) transfers: Vec<super::procs::Transfer>,
    pub(super) spore_until: Option<f64>,
    pub(super) spore_damage_multiplier: f64,
    pub(super) head_attractor_until: Option<f64>,
    pub(super) radiant_attractor_until: Option<f64>,
    pub(super) radiant_attractor_part: crate::scene::AttractorPart,
}

pub(super) const STAGGER_DURATION: f64 = 6.0;
pub(super) const STAGGER_CAP: usize = 5;
pub(super) const WEAKENED_DURATION: f64 = 10.0;
pub(super) const WEAKENED_CAP: usize = 5;
pub(super) const WEAKENED_FLAT_CC_PER_STACK: f64 = 0.05;
pub(super) const BLEED_COEFFICIENT: f64 = 0.35;
pub(super) const BLEED_DELAY: f64 = 1.0;
pub(super) const BLEED_TICKS: u32 = 6;
pub(super) const DOT_COEFFICIENT: f64 = 0.5; // Toxin/Electricity/Heat/Gas ticks

const HAD_GAS: u8 = 1;
const HAD_ELECTRIC_FALLBACK: u8 = 2;
const HAD_GAS_FALLBACK: u8 = 4;

/// Cinematic damage never appears as a stored DoT's status `dtype` (Bleed stores
/// `DamageType::Slash` with `ignores_armor: true`), so it marks evicted slots in place.
pub(super) const EVICTED_DOT_TYPE: DamageType = DamageType::Cinematic;
pub(super) const DOT_CAP_RING_MAX: usize = 16;

#[inline]
pub(super) const fn dot_family_slot(dtype: DamageType) -> Option<usize> {
    match dtype {
        DamageType::Slash => Some(0),
        DamageType::Electricity => Some(1),
        DamageType::Toxin => Some(2),
        DamageType::Gas => Some(3),
        _ => None,
    }
}

#[inline]
pub(super) const fn consolidated_slot(dtype: DamageType) -> Option<usize> {
    match dtype {
        DamageType::Electricity => Some(0),
        DamageType::Gas => Some(1),
        _ => None,
    }
}

#[derive(Clone, Copy)]
pub(super) struct DotCapRing {
    pub(super) slots: [u32; DOT_CAP_RING_MAX],
    pub(super) head: u8,
    pub(super) len: u8,
    pub(super) exact: bool,
}

#[wfsim_gas_macro::metered]
impl Default for DotCapRing {
    #[inline]
    fn default() -> Self {
        Self { slots: [0; DOT_CAP_RING_MAX], head: 0, len: 0, exact: true }
    }
}

pub(super) const MAX_CONSOLIDATED_PHASES: usize = 8;
const PHASE_MIN_SEPARATION: f64 = 1e-6;

#[derive(Clone, Copy, Default)]
pub(super) struct ClockPhase {
    pub(super) next_tick: f64,
    pub(super) head: u32,
    pub(super) tail: u32,
}

#[derive(Clone, Copy, Default)]
pub(super) struct ConsolidatedClock {
    pub(super) shared: bool,
    pub(super) phases_invalid: bool,
    pub(super) phases_len: u8,
    pub(super) last_phase: u8,
    pub(super) head: u32,
    pub(super) tail: u32,
    pub(super) next_tick: f64,
    pub(super) phases: [ClockPhase; MAX_CONSOLIDATED_PHASES],
}

#[wfsim_gas_macro::metered]
impl ConsolidatedClock {
    #[cold]
    pub(super) fn split_from_shared(&mut self, first_idx: u32, last_idx: u32, dot: &Dot) {
        if dot.native_group.is_none()
            && dot.next_tick.is_finite()
            && (self.next_tick - dot.next_tick).abs() >= PHASE_MIN_SEPARATION
        {
            self.phases[0] = ClockPhase { next_tick: self.next_tick, head: self.head, tail: self.tail };
            self.phases[1] = ClockPhase { next_tick: dot.next_tick, head: first_idx, tail: last_idx };
            self.phases_len = 2;
            self.last_phase = 1;
            self.phases_invalid = false;
        } else {
            self.phases_invalid = true;
            self.phases_len = 0;
        }
    }

    #[cold]
    pub(super) fn seed_from_ring(&mut self, ring: &DotCapRing, dots: &[Dot], dtype: DamageType) {
        self.phases_len = 0;
        self.last_phase = 0;
        self.phases_invalid = false;
        for k in 0..ring.len as usize {
            let idx = ring.slots[(ring.head as usize + k) & (DOT_CAP_RING_MAX - 1)];
            let d = &dots[idx as usize];
            if d.dtype == dtype && d.ticks_left > 0 {
                self.observe_phase_miss(idx, idx, d);
                if self.phases_invalid {
                    return;
                }
            }
        }
    }

    #[cold]
    pub(super) fn observe_phase_miss(&mut self, first_idx: u32, last_idx: u32, dot: &Dot) {
        if self.phases_invalid {
            return;
        }
        if dot.native_group.is_none() && dot.next_tick.is_finite() {
            let nt = dot.next_tick;
            let bits = nt.to_bits();
            let len = self.phases_len as usize;
            for p in 0..len {
                let p_nt = self.phases[p].next_tick;
                if p_nt.to_bits() == bits {
                    self.phases[p].tail = last_idx;
                    self.last_phase = p as u8;
                    return;
                }
                if (p_nt - nt).abs() < PHASE_MIN_SEPARATION {
                    self.phases_invalid = true;
                    return;
                }
            }
            if len < MAX_CONSOLIDATED_PHASES {
                self.phases[len] = ClockPhase { next_tick: nt, head: first_idx, tail: last_idx };
                self.phases_len = (len + 1) as u8;
                self.last_phase = len as u8;
                return;
            }
        }
        self.phases_invalid = true;
    }

    #[inline]
    pub(super) fn active_phase_for(&self, now: f64, key_idx: usize) -> Option<(usize, usize, usize)> {
        // Previously split clocks can coincide when the ring overflows. Advance
        // that lone phase too, or the next stack will split off at a stale time.
        if self.phases_invalid {
            return None;
        }
        let len = self.phases_len as usize;
        for p in 0..len {
            if (self.phases[p].next_tick - now).abs() < 1e-9 {
                let start = (self.phases[p].head as usize).min(key_idx);
                let end_incl = (self.phases[p].tail as usize).max(key_idx);
                return Some((p, start, end_incl));
            }
        }
        None
    }

    #[inline]
    pub(super) fn finish_phase_tick(
        &mut self,
        p_idx: usize,
        surviving: Option<(u32, u32, f64)>,
        dots_len: u32,
    ) {
        if self.phases_invalid {
            return;
        }
        let len = self.phases_len as usize;
        if p_idx >= len {
            self.phases_invalid = true;
            return;
        }
        match surviving {
            Some((first, last, new_nt)) => {
                if !new_nt.is_finite() {
                    self.phases_invalid = true;
                    return;
                }
                self.phases[p_idx] = ClockPhase { next_tick: new_nt, head: first, tail: last };
                for q in 0..len {
                    if q != p_idx && (self.phases[q].next_tick - new_nt).abs() < PHASE_MIN_SEPARATION {
                        self.phases_invalid = true;
                        return;
                    }
                }
                let mut min_head = self.phases[0].head;
                for q in 1..len {
                    min_head = min_head.min(self.phases[q].head);
                }
                self.head = min_head;
            }
            None => {
                for q in p_idx + 1..len {
                    self.phases[q - 1] = self.phases[q];
                }
                let new_len = len - 1;
                self.phases_len = new_len as u8;
                if self.last_phase as usize >= new_len {
                    self.last_phase = 0;
                }
                if new_len == 0 {
                    self.shared = false;
                    self.phases_invalid = false;
                    self.head = dots_len;
                    self.tail = dots_len;
                    self.next_tick = 0.0;
                } else if new_len == 1 {
                    self.shared = true;
                    self.head = self.phases[0].head;
                    self.tail = self.phases[0].tail;
                    self.next_tick = self.phases[0].next_tick;
                    self.phases_len = 0;
                } else {
                    let mut min_head = self.phases[0].head;
                    for q in 1..new_len {
                        min_head = min_head.min(self.phases[q].head);
                    }
                    self.head = min_head;
                }
            }
        }
    }
}

#[wfsim_gas_macro::metered]
impl Dot {
    #[inline]
    pub(super) fn has_native_radial_seed(&self) -> bool {
        matches!(self.retained, crate::model::StoredStatusSeed::Radial { coefficient: 0.5, .. })
    }
}

/// Does this status's DoT inherit the WEAK-POINT multiplier of the hit that
/// applied it?
///
/// EVERY ONE OF THEM DOES, and all five are now measured (M91): one weapon,
/// one base, four rows apiece, and Heat, Toxin, Electricity and Gas produce the
/// same four numbers. Toxin stood alone here on a reading of M54's that the
/// cleaner fixture does not reproduce — so the exception is gone rather than
/// moved, and the wiki's sentence holds for the whole family.
///
/// THE SEAM STAYS. It is what makes the next status that turns out not to a
/// one-line change, and it is the only place the question is asked; a bare
/// `part_factor` at the call site would put it back into the arithmetic where
/// nobody can see it. Heat and Blast do not come through here — Heat is a
/// singleton accumulator with its own arm (M90) and a blast is not a DoT.
#[wfsim_gas_macro::metered]
pub(super) fn dot_takes_weakpoint(_t: DamageType) -> bool {
    true
}

/// Does this status's TICK land on a body part of its own, beside the part the
/// hit struck? Electricity and Gas, and no other (M100): wiki `Enemy_Body_Parts`
/// lists "Electricity and Gas status procs" as "always defaulting to the 1x
/// multiplier, unaffected by acuity-like bonuses but affected by deadhead-like
/// bonuses", and Heat, Toxin and Blast measure at the hit's part alone.
#[wfsim_gas_macro::metered]
pub(super) fn lands_on_a_part(t: DamageType) -> bool {
    matches!(t, DamageType::Electricity | DamageType::Gas)
}

pub(super) const STATUS_DURATION: f64 = 6.0; // the standard proc duration
/// Timed proc durations clamp to `f32::EPSILON` minimum.
pub(super) const MIN_PROC_DURATION: f64 = f32::EPSILON as f64;

#[inline]
#[wfsim_gas_macro::metered]
pub(super) fn proc_duration(base: f64, status_damage: f64) -> f64 {
    (base * status_damage).max(MIN_PROC_DURATION)
}
/// `LotusLiftHitProc` base anti-gravity suspension duration (1.5 s before modded duration / heavy combo bonus).
pub(super) const LIFTED_SECONDS: f64 = 1.5;
pub(super) const CORROSION_DURATION: f64 = 8.0;
/// Bullet Attractor (Void): "a small 2.5 metre radius field ... for 3 seconds"
/// (wiki Damage/Void_Damage). Shorter than the standard 6 s, which is why it is
/// its own constant rather than `STATUS_DURATION`.
pub(super) const ATTRACTOR_DURATION: f64 = 3.0;
/// Status Chance Vulnerability (Tau): "increases Status Chance received from
/// all other status sources by 10% per stack for up to 10 stacks and lasts
/// for 8 seconds, with each stack having its own duration" (wiki
/// Damage/Tau_Damage).
pub(super) const TAU_DURATION: f64 = 8.0;
pub(super) const TAU_STATUS_CHANCE_PER_STACK: f64 = 0.10;
pub(super) const TEN_STACK_CAP: usize = 10;
pub(super) const BLAST_COEFFICIENT: f64 = 0.3;
pub(super) const BLAST_FUSE: f64 = 1.5;
/// THE OTHER HALF OF A BLAST STACK, and it is the bigger half.
///
/// Verbatim: "all stacks are dealt simultaneously as enemies within **5**
/// meters are dealt **300%** of base damage per proc", against the 30% the host
/// takes — so a stack is worth TEN TIMES as much to a neighbour as to the body
/// carrying it. "The initial target of the blast procs is not dealt this AoE
/// damage, only the single target damage."
///
/// SIMULTANEOUS IS THE TRIGGER, not the fuse: a stack that simply burns down
/// its own 1.5 s deals the single-target hit and nothing else. The two
/// simultaneous triggers are "reaching 10 blast stacks" and "the target dying".
pub(super) const BLAST_AOE_COEFFICIENT: f64 = 3.0;
pub(super) const BLAST_AOE_RADIUS_M: f64 = 5.0;
pub(super) const FREEZE_CAP_UNDER_OVERGUARD: usize = 4;
pub(super) const FROZEN_DURATION: f64 = 3.0;
pub(super) const FROZEN_CRIT_DAMAGE_RECEIVED: f64 = 1.00;
pub(super) const FROZEN_RESET_STACKS: usize = 3;
pub(super) const HEAT_STRIP_DECAY: [f64; 5] = [0.50, 0.40, 0.30, 0.15, 0.0];
pub(super) const HEAT_STRIP_DECAY_INTERVAL: f64 = 1.5;

/// Whole Heat strip steps taken after `elapsed` seconds. AN INSTANT ON A STEP
/// HAS TAKEN IT: the +1 s tick lands on a boundary, and a bare floor put
/// `born + 1.0 - born` at 1.9999… for ~1% of ignitions, a step short.
#[wfsim_gas_macro::metered]
pub(super) fn heat_strip_steps(elapsed: f64, interval: f64) -> f64 {
    (elapsed / interval + 1e-9).floor()
}

/// Live target-side damage-taken modifiers at one instant (the tick-time
/// mitigation pipeline — defender-side, evaluated per hit/tick).
pub(super) struct Mitigation {
    pub(super) disrupt_amp: f64,
    pub(super) virus_amp: f64,
    /// THE LADDER BEHIND `virus_amp`, carried because an AVERAGED amp cannot
    /// be read back into an average stack count: `ten_stack_amp` steps 1.0 →
    /// 2.0 at its foot and by 0.25 everywhere above, so the inverse of a mean
    /// is not the mean of the inverse.
    pub(super) virus_stacks: u32,
    /// (1 − heat strip) × (1 − corrosive strip), applied to armor VALUE.
    pub(super) armor_multiplier: f64,
}

/// WHAT REACHES HEALTH THROUGH A BROKEN ENEMY SHIELD — five per cent of the
/// overflow.
///
/// wiki `Shield`: *"Enemies have a shield gate that lasts 0.1 seconds, during
/// which only 5% of the damage dealt will damage their health"*. Both halves of
/// that sentence are real and they are different: the 0.1 s WINDOW applies to
/// instances that arrive AFTER the break, and this applies to the excess of the
/// instance that broke it. This engine had only the window until 2026-08-27,
/// and threw the excess away entirely.
///
/// Confirmed exactly against four measured body shots (MEASUREMENTS M61).
pub(super) const ENEMY_SHIELD_GATE_LEAK: f64 = 0.05;

/// The +100%/+25% ten-stack amp curve shared by Disrupt and Virus.
#[wfsim_gas_macro::metered]
pub(super) fn ten_stack_amp(stacks: usize) -> f64 {
    if stacks == 0 {
        1.0
    } else {
        2.0 + 0.25 * (stacks as f64 - 1.0)
    }
}

/// THE DEBUFF ROSTER — what the target can be carrying, and how much of each.
///
/// The mirror of [`FightParams::buff_roster`], and deliberately the same shape:
/// `(id, cap)` pairs whose order the frames index into. The two tables on the
/// page are the same component fed from opposite sides of the fight.
///
/// It is a CONSTANT rather than a function of the build, because a debuff is
/// the TARGET's: the roster is every status this engine models, and a run that
/// never applies one draws a flat line at zero — which is the honest answer to
/// "was Corrosive ever up" and the same answer the buff table gives for a buff
/// nothing triggered.
///
/// A DEATH IS NOT A NEW ROW. The arena replaces the body it kills, and every
/// stack goes with it — so a respawn shows as the series dropping to zero and
/// climbing again, and `uptime` counts that gap against you. That is the point.
/// `None` is UNCAPPED and the chart draws it as `∞`, scaling to whatever the
/// run reached. Four rows changed to it on 2026-08-21: a stated cap the fight
/// routinely exceeds is worse than no cap, because the chart pins at the
/// stated one and the reader is told a pile of 22 is a pile of 10.
pub const DEBUFF_ROSTER: [(&str, Option<u32>); 25] = [
    // The 10-stack families, and the three that are not.
    ("virus", Some(TEN_STACK_CAP as u32)),
    ("corrosion", Some(TEN_STACK_CAP as u32)),
    ("disrupt", Some(TEN_STACK_CAP as u32)),
    ("confusion", Some(TEN_STACK_CAP as u32)),
    ("blast", Some(TEN_STACK_CAP as u32)),
    // Cold is ONE STATUS in two rows: `freeze` is the stack ladder and counts
    // for Condition Overload, `frozen` is the STATE its tenth stack trips and
    // counts for nothing. They are LIVE AT THE SAME TIME — the chill stays,
    // pinned at ten, which is what the game shows — so the two series rising
    // together is the mechanic.
    ("freeze", Some(TEN_STACK_CAP as u32)),
    ("frozen", Some(1)),
    ("stagger", Some(STAGGER_CAP as u32)),
    ("weakened", Some(WEAKENED_CAP as u32)),
    // The Bullet Attractor is a FIELD, not a pile: a re-proc moves it rather
    // than adding a second one.
    ("attractor", Some(1)),
    // The DoT families, counted as live instances of that type — and all four
    // of them are UNCAPPED, which is the wiki's own answer for three of them
    // and the reason `dot_family_cap` exists. Heat is the odd one: it is a
    // singleton accumulator rather than a list, so its count is the number of
    // procs folded into the one entity (`HeatEntity::stacks`). Its row read 0
    // or 1 until 2026-08-21 and a ten-stack burn was drawn as one stack.
    ("bleed", None),
    ("poison", None),
    ("ignite", None),
    // …AND THE OTHER TWO DoT FAMILIES. FOUR damage types reach `push_dot` —
    // Slash, Toxin, Electricity, Gas — and a chart listing only the first two
    // lets a build running either of the others see the damage in the meter and
    // never see WHEN it was up. Both are independent per-instance piles like
    // bleed and poison, and both are AREA: a tesla arc and a gas cloud hand
    // their tick to the neighbours too, which is the other reason a reader
    // wants them drawn.

    // On or off, and off only because the target died. It is drawn like every
    // other row so the replay can show WHEN this weapon's invisible status
    // landed — which is the only place a reader can see it at all.
    ("microwave", Some(1)),
    // ...and the other invisible one, which unlike Microwave ENDS. A row of
    // its own for the same reason: it is a status the target is carrying that
    // no damage type explains, so a reader comparing a Condition Overload
    // number against the vector has to be able to see it.
    ("lifted", Some(1)),
    // …AND THE OTHER TWO DoT FAMILIES. FOUR damage types reach `push_dot` —
    // Slash, Toxin, Electricity, Gas — and a chart listing only the first two
    // lets a build running either of the others see the damage in the meter and
    // never see WHEN it was up.
    //
    // APPENDED, NOT INSERTED beside the other DoTs: a series is read by INDEX,
    // so a row added in the middle relabels every chart drawn from a replay
    // stored before it.
    ("tesla", None),
    // …AND THE ONE DoT FAMILY THAT REALLY IS CAPPED. The Gas page states a
    // STACK cap where the other three state a DISPLAY one — see
    // `dot_family_cap` for all four sentences.
    ("gas", Some(TEN_STACK_CAP as u32)),
    // …AND THE THIRD INVISIBLE ONE, appended for the reason the two DoT
    // families above were: a series is read by INDEX. Melee is what brought it
    // — every slam forces a knockdown — and like Lifted it is a status the
    // target carries that no damage type explains, so a reader checking a
    // Condition Overload bracket against the vector has to be able to see it.
    ("knockdown", Some(1)),
    ("tau", Some(TEN_STACK_CAP as u32)),
    ("stunned", Some(1)),
    ("impaled", Some(1)),
    ("slow_field", Some(1)),
    ("tau_impact", Some(TEN_STACK_CAP as u32)),
    ("tau_puncture", Some(8)),
    ("tau_slash", Some(TEN_STACK_CAP as u32)),
];

#[wfsim_gas_macro::metered]
impl DebuffState {
    /// Aero Mod Set sleep (`PM_STUN`): sleeps the target and enables the 8x
    /// melee stealth multiplier until `wake_damage_threshold` damage is dealt.
    pub(super) fn apply_aero_sleep(&mut self, at: f64, aero: crate::model::AeroSet, overguard: f64) {
        if overguard > 0.0 || aero.sleep_duration_seconds <= 0.0 {
            return;
        }
        let end = at + aero.sleep_duration_seconds.max(2.0);
        self.aero_sleep_until = self.aero_sleep_until.max(end);
        self.aero_sleep_damage = 0.0;
        self.aero_wake_threshold = aero.wake_damage_threshold;
        self.sleep_until = self.sleep_until.max(end);
        self.stunned_until = self.stunned_until.max(end);
    }

    #[inline]
    pub(super) fn is_aero_slept(&self, at: f64) -> bool {
        at < self.aero_sleep_until && self.aero_sleep_damage < self.aero_wake_threshold
    }

    #[inline]
    pub(super) fn note_aero_sleep_damage(&mut self, dmg: f64, at: f64) {
        if at < self.aero_sleep_until && dmg > 0.0 {
            self.aero_sleep_damage += dmg;
            if self.aero_sleep_damage >= self.aero_wake_threshold {
                self.aero_sleep_until = at;
                if self.sleep_until > at && self.sleep_wake_health.is_none() {
                    self.sleep_until = at;
                }
                if self.stunned_until > at {
                    self.stunned_until = at;
                }
            }
        }
    }

    /// Wakes sleeping targets (`HawkSetPassive`, `YinYangTarget`, `RangerQuiver`,
    /// `PacifistWave`) when direct, radial, or DoT damage crosses the wake threshold.
    #[inline]
    pub(super) fn note_sleep_damage(&mut self, eff_dmg: f64, current_health: f64, at: f64) {
        self.note_aero_sleep_damage(eff_dmg, at);
        if at < self.sleep_until {
            if let Some(thresh) = self.sleep_wake_health {
                if current_health <= thresh + 1e-9 {
                    self.sleep_until = at;
                    self.sleep_wake_health = None;
                }
            }
        }
    }

    #[inline]
    pub(super) fn has_live_bleed(&self, at: f64) -> bool {
        self.subtick_dot_until[0].is_some_and(|e| e > at)
            || self.dots.iter().any(|d| d.dtype == DamageType::Slash && d.ticks_left > 0 && d.expiry >= at)
    }

    /// WeaponWeakpointVoidStatus.lua P2 retains an equal or longer Void window;
    /// otherwise it removes slot 13 and dispatches a fresh `SetHitPart(1)`
    /// (`HEAD`) `Avatar::DamageDD` proc (`0x019e8c80` -> `0x00f2c0a0` -> `0x00fd72b0`).
    pub(super) fn point_attraction(&mut self, foe: &Foe, at: f64, duration: f64) -> bool {
        if duration <= 0.
            || foe.suppress_void_attractor
            || foe.status_immunities.contains(&DamageType::Void)
        {
            return false;
        }
        let end = at + duration;
        if self.attractor.iter().any(|&expiry| expiry >= end) { return false; }
        self.replace_radiant_attractor(end, crate::scene::AttractorPart::Head);
        self.attractor.clear();
        self.attractor.push(end);
        true
    }

    /// Burning Hate snapshots vulnerability on future status applications.
    /// Source: https://wiki.warframe.com/w/Burning_Hate
    pub(super) fn mark_heated_target(&mut self, bonus: f64, t: f64) {
        if self.heat.as_ref().is_some_and(|h| h.expiry > t) || self.subtick_heat_until.is_some_and(|end| end > t) {
            self.status_damage_vulnerability = self.status_damage_vulnerability.max(bonus);
        }
    }

    /// The roster's live counts at `now`, positionally matching
    /// [`DEBUFF_ROSTER`]. Expired entries are excluded rather than pruned —
    /// sampling must not change the fight it is sampling.
    /// WHAT IS ON THE TARGET, as `(stacks, expires at)` — the same shape the
    /// shooter's own side answers in, because they are one question asked from
    /// two ends and a reader should not have to learn two vocabularies for it.
    ///
    /// The expiry is ABSOLUTE for the reason the buff side's is: it moves only
    /// when something is actually applied or refreshed, so the wire drops the
    /// repeat. `NAN` is one this loop does not track.
    pub(super) fn sample(&self, now: f64) -> Vec<(u16, f64)> {
        let unknown = f64::NAN;
        // THE SOONEST ONE TO FALL DUE, which is what a reader is watching: the
        // count drops when THAT one goes, not when the last one does.
        let soonest = |v: &Vec<f64>| {
            v.iter().copied().filter(|&e| e > now)
                .fold(unknown, |a: f64, e| if a.is_nan() { e } else { a.min(e) })
        };
        let live = |v: &Vec<f64>| (v.iter().filter(|&&e| e > now).count() as u16, soonest(v));
        let dots_of = |t: DamageType| {
            let slots = self.vip_slots.iter().filter(|s| s.0 == t && s.2 > now);
            if let Some(next) = slots.clone().map(|s| s.2).reduce(f64::min) {
                return (slots.count() as u16, next);
            }
            let live: Vec<&Dot> = self
                .dots
                .iter()
                .filter(|d| d.dtype == t && d.ticks_left > 0)
                .collect();
            let next = live.iter().map(|d| d.next_tick).fold(unknown, |a: f64, e| {
                if a.is_nan() { e } else { a.min(e) }
            });
            (live.len() as u16, next)
        };
        let one = |on: bool, e: f64| (u16::from(on), if on { e } else { unknown });
        let mut rows = vec![
            live(&self.virus),
            live(&self.corrosion),
            live(&self.disrupt),
            live(&self.confusion),
            // A Blast stack is a FUSE rather than an expiry: it is waiting to go
            // off, not waiting to wear off.
            (
                self.blast.iter().filter(|b| b.fuse > now).count() as u16,
                self.blast.iter().map(|b| b.fuse).filter(|&f| f > now)
                    .fold(unknown, |a: f64, e| if a.is_nan() { e } else { a.min(e) }),
            ),
            live(&self.freeze),
            one(self.frozen_until.is_some_and(|e| e > now), self.frozen_until.unwrap_or(unknown)),
            live(&self.stagger),
            live(&self.weakened),
            live(&self.attractor),
            dots_of(DamageType::Slash),
            dots_of(DamageType::Toxin),
            // THE COUNT, not "is it burning". See `HeatEntity::stacks`.
            (
                self.heat.as_ref().map_or(0, |h| h.stacks.min(u32::from(u16::MAX)) as u16),
                self.heat.as_ref().map_or(unknown, |h| h.expiry),
            ),

            one(self.microwave_until.is_some_and(|t| t > now), self.microwave_until.unwrap_or(unknown)),
            one(self.lifted.is_some_and(|e| e > now), self.lifted.unwrap_or(f64::NAN)),
            // POSITIONALLY MATCHING `DEBUFF_ROSTER`, which is why these two sit
            // at the END rather than beside the other DoTs: the series are
            // read by index, so inserting a row in the middle would silently
            // relabel every chart drawn from a stored replay.
            dots_of(DamageType::Electricity),
            dots_of(DamageType::Gas),
            one(self.knockdown.is_some_and(|e| e > now), self.knockdown.unwrap_or(f64::NAN)),
            live(&self.tau),
            one(self.stunned_until > now, self.stunned_until),
            one(self.impaled_until > now, self.impaled_until),
            one(self.slow_fields.iter().any(|f| f.2 > now), self.slow_fields.iter().map(|f| f.2).fold(0.0, f64::max)),
            live(&self.tau_impact),
            live(&self.tau_puncture),
            live(&self.tau_slash),
        ];
        for proc in self.external.iter().filter(|p| p.expiry > now) {
            let index = match proc.ty {
                DamageType::Blast => 4, DamageType::Slash => 10, DamageType::Toxin => 11,
                DamageType::Heat => 12, DamageType::Electricity => 15, DamageType::Gas => 16,
                _ => continue,
            };
            let (count, expiry) = &mut rows[index];
            *count = count.saturating_add(proc.stacks as u16);
            *expiry = expiry.min(proc.expiry);
        }
        rows
    }
}

#[derive(Clone, Copy)]
pub(super) enum ProcStackKind {
    Stagger,
    Weakened,
    Disrupt,
    Virus,
    Corrosion,
    Confusion,
    Attractor,
    Tau,
    TauImpact,
    TauPuncture,
    TauSlash,
}

#[inline]
#[wfsim_gas_macro::metered]
pub(super) fn retain_gt(list: &mut Vec<f64>, now: f64) {
    let len = list.len();
    let mut write = 0;
    while write < len && list[write] > now {
        write += 1;
    }
    if write == len {
        return;
    }
    for read in write + 1..len {
        let e = list[read];
        if e > now {
            list[write] = e;
            write += 1;
        }
    }
    list.truncate(write);
}

#[wfsim_gas_macro::metered]
impl DebuffState {
    #[inline]
    pub(super) fn spore_contact(&mut self, sp: crate::model::SporeOnKillSpec, at: f64, killed: bool) {
        self.spore_hit = Some((at, sp));
        if !killed && self.spore_until.is_some_and(|end| end > at) {
            self.spore_buff_until = Some(at + 10.);
            self.spore_until = Some(at + sp.duration_seconds);
            self.spore_damage_multiplier = sp.damage_multiplier;
        }
    }

    pub(super) fn microwave_contact(&mut self, foe: &Foe, overguard: f64, at: f64) {
        if foe.proc_handlers().ordinary_mask != 0 && !(overguard > 0. && foe.overguard_blocks_microwave) {
            self.microwave_until = Some(self.microwave_until.unwrap_or(0.).max(at + 6.));
        }
    }

    pub(super) fn mark_area_pending(&self) {
        if let Some(events) = &self.pending_events { events.area.set(true); }
    }

    #[inline]
    pub(super) fn mark_toxin_pending(&self) {
        if let Some(events) = &self.pending_events { events.toxin.set(true); }
    }

    #[inline]
    pub(super) fn queue_area_hit(&mut self, hit: AreaHit) {
        self.mark_area_pending();
        self.area_hit.push(hit);
    }

    #[inline]
    pub(super) fn queue_radial_tick(&mut self, tick: RadialTick) {
        self.mark_area_pending();
        self.radial_ticks.push(tick);
    }

    #[inline]
    pub(super) fn queue_cold_spread(&mut self, spread: (f64, f64, f64, usize)) {
        self.mark_area_pending();
        self.pending_cold_spreads.push(spread);
    }

    #[inline]
    pub(super) fn queue_toxin_burst(&mut self, burst: (Seat, f64, u32)) {
        self.mark_toxin_pending();
        self.pending_toxin_bursts.push(burst);
    }

    #[inline]
    fn proc_piles_live(&self, now: f64) -> bool {
        matches!(self.proc_piles_due, Some(due) if now < due)
    }

    #[inline]
    pub(super) fn note_proc_pile_expiry(&mut self, expiry: f64) {
        // A NaN entry survives insertion but must be removed on the next prune.
        if let Some(due) = &mut self.proc_piles_due {
            *due = if expiry.is_nan() { f64::NEG_INFINITY } else { due.min(expiry) };
        }
    }

    #[cold]
    fn prune_proc_piles(&mut self, now: f64) {
        let mut due = f64::INFINITY;
        for pile in [
            &mut self.stagger, &mut self.weakened, &mut self.freeze, &mut self.virus,
            &mut self.corrosion, &mut self.confusion, &mut self.tau,
            &mut self.tau_impact, &mut self.tau_puncture, &mut self.tau_slash,
        ] {
            let mut write = 0;
            for read in 0..pile.len() {
                let expiry = pile[read];
                if expiry > now {
                    due = due.min(expiry);
                    if write != read {
                        pile[write] = expiry;
                    }
                    write += 1;
                }
            }
            pile.truncate(write);
        }
        self.proc_piles_due = Some(due);
    }

    /// Scene-selected Tau entries enter the late target proc-vulnerability query.
    #[inline]
    pub(super) fn received_proc_chance(&self, packet_chance: f64, now: f64) -> f64 {
        let packet_chance = packet_chance + if now < self.impaled_until { self.impale_vulnerability } else { 0.0 };
        if self.tau.is_empty() {
            return packet_chance as f32 as f64;
        }
        use crate::rules::upgrades::{OperationType, UpgradeEntry, UpgradeType};
        let stacks = if self.proc_piles_live(now) {
            self.tau.len()
        } else {
            let mut stacks = 0usize;
            for &expiry in &self.tau {
                if expiry > now {
                    stacks += 1;
                }
            }
            stacks
        };
        if stacks == 0 { return packet_chance as f32 as f64; }
        let entry = UpgradeEntry { UpgradeType: UpgradeType::AVATAR_PROC_CHANCE_VULNERABILITY,
            OperationType: OperationType::STACKING_MULTIPLY,
            Value: TAU_STATUS_CHANCE_PER_STACK as f32 * stacks as f32 };
        crate::rules::upgrades::target_proc_chance(packet_chance as f32, [entry]) as f64
    }

    /// FIFO push with the universal replace-oldest rule (application-time
    /// order; uniform durations make the front the oldest).
    #[inline]
    pub(super) fn push_capped(list: &mut Vec<f64>, expiry: f64, cap: usize, now: f64) {
        Self::push_timed(list, expiry, cap, now, false);
    }

    #[inline]
    fn push_timed(list: &mut Vec<f64>, expiry: f64, cap: usize, now: f64, pruned: bool) {
        // A non-finite duration may have appended NaN since the last prune.
        let tail_nan = match list.last() {
            Some(last) => last.is_nan(),
            None => false,
        };
        if !pruned || tail_nan {
            retain_gt(list, now);
        }
        // A STACK THAT IS ALREADY DEAD IS NOT APPLIED — a fight's status
        // duration of -100% or less gives `STATUS_DURATION * status_damage <= 0`,
        // and an expired entry is one `prune` has been told it may skip.
        if expiry <= now {
            return;
        }
        if list.len() >= cap {
            list.remove(0); // replace the oldest APPLIED stack
        }
        list.push(expiry);
    }

    #[inline]
    pub(super) fn push_proc_stack(
        &mut self, kind: ProcStackKind, expiry: f64, cap: usize, now: f64,
    ) {
        let tracked = !matches!(kind, ProcStackKind::Attractor | ProcStackKind::Disrupt);
        let pruned = self.pruned_at == Some(now) || (tracked && self.proc_piles_live(now));
        let pile = match kind {
            ProcStackKind::Stagger => &mut self.stagger,
            ProcStackKind::Weakened => &mut self.weakened,
            ProcStackKind::Disrupt => &mut self.disrupt,
            ProcStackKind::Virus => &mut self.virus,
            ProcStackKind::Corrosion => &mut self.corrosion,
            ProcStackKind::Confusion => &mut self.confusion,
            ProcStackKind::Attractor => &mut self.attractor,
            ProcStackKind::Tau => &mut self.tau,
            ProcStackKind::TauImpact => &mut self.tau_impact,
            ProcStackKind::TauPuncture => &mut self.tau_puncture,
            ProcStackKind::TauSlash => &mut self.tau_slash,
        };
        Self::push_timed(pile, expiry, cap, now, pruned);
        if tracked && (expiry > now || expiry.is_nan()) {
            self.note_proc_pile_expiry(expiry);
        }
    }

    /// Push an independent DoT (Slash/Toxin/Electricity/Gas). These have no
    /// natural cap; under a per-unit cap the count of THIS TYPE is limited,
    /// FIFO replace-oldest (the oldest same-type instance drops).
    /// THE BODY DIED and a fresh individual takes its place with none of its
    /// statuses. THREE THINGS SURVIVE, which is what makes this a method: the
    /// OUTBOXES, because a cloud this body produced belongs to its NEIGHBOURS
    /// and is not delivered yet; a GAS CLOUD, because a cloud is a PLACE ("If
    /// the host target dies, Gas will continue to tick damage on all enemies
    /// caught in the host's radius") and the page says that of gas alone; and
    /// the BLAST STACKS, which "detonate simultaneously when … the target
    /// dying" — the detonation that reaches 5 m.
    /// POST A CLOUD OR AN ARC for the neighbours, keeping at most `cap`. NOT
    /// ONLY AN OPTIMISATION: a cloud evicted before its next tick never ticked
    /// anybody, so keeping every one of twenty hands the neighbours DoTs that
    /// do not exist. It is also most of the COST, since the drain reaches every
    /// body in radius.
    /// IS THERE ANYTHING TO TICK? Asked of 361 bodies once per shot on a crowd
    /// ruler, while the shot reaches thirteen.
    #[inline]
    pub(super) fn idle(&self) -> bool {
        self.dots.is_empty() && self.heat.is_none() && self.blast.is_empty() && self.external.is_empty()
    }

    #[inline]
    pub(super) fn has_area_pending(&self, at: f64) -> bool {
        self.radial_ticks.iter().any(|p| p.at <= at)
            || self.area_hit.iter().any(|h| h.at <= at)
            || !self.pending_proliferations.is_empty()
            || !self.pending_saxum.is_empty()
            || !self.pending_mecha.is_empty()
            || !self.transfers.is_empty()
            || !self.pending_cold_spreads.is_empty()
            || !self.pending_pulls.is_empty()
            || self.magnetic_wielder_kill_offset.is_some()
            || self.corpse_clouds.iter().any(|(p, _)| p.at <= at)
    }

    #[inline]
    pub(super) fn note_status_corpse_origin(&mut self, dtype: DamageType, had_live_before: bool) {
        let bit = 1u32 << (dtype as u32);
        if !had_live_before {
            self.weapon_status_mask &= !bit;
            self.corpse_extra_status_mask &= !bit;
        }
        if self.in_corpse_explosion_extra_hit {
            self.corpse_extra_status_mask |= bit;
        } else {
            self.weapon_status_mask |= bit;
        }
    }

    #[inline]
    pub(super) fn allows_corpse_explosion_from_status(&self, dtype: DamageType) -> bool {
        let bit = 1u32 << (dtype as u32);
        (self.weapon_status_mask & bit != 0) || (self.corpse_extra_status_mask & bit == 0)
    }

    /// THE ONE PLACE A BODY DIES, and everything a death sets off is set off
    /// here — the DoT clouds it leaves, the Blast stacks it was carrying, and
    /// now the corpse explosion an augment turns it into.
    ///
    /// The victim is handed IN rather than remembered: this state resets itself
    /// to default on the next line, so anything the build knows would have to
    /// be restored afterwards, and a field that must be restored is a field
    /// somebody eventually forgets. It also forces a new death site to say
    /// whose death it is, which is the only reason this stays a funnel.
    // WHOSE DEATH EXPLOSION. Acid Shells is a mod the KILLER carries, so the
    // blast belongs to whoever finished the body.
    pub(super) fn on_death(
        &mut self,
        now: f64,
        owner: Seat,
        acid: Option<crate::model::AcidShells>,
        victim: &Foe,
    ) {
        let mut proliferations = std::mem::take(&mut self.pending_proliferations);
        let mut saxum_queue = std::mem::take(&mut self.pending_saxum);
        let mut mecha_queue = std::mem::take(&mut self.pending_mecha);
        let mut transfers = std::mem::take(&mut self.transfers);
        if let Some((_, sp)) = self.spore_hit.filter(|(hit, _)| now - hit <= 5.) {
            let unbuffed = self.spore_until.is_some_and(|end| end > now)
                && self.spore_buff_until.is_none_or(|end| end <= now);
            transfers.push(super::procs::Transfer::Spores {
                at: now, spec: sp, count: if unbuffed { 1 } else { sp.targets },
            });
        }
        let cold_spreads = std::mem::take(&mut self.pending_cold_spreads);
        let mut pulls = std::mem::take(&mut self.pending_pulls);
        let death_clock = super::displacement::effective_clock(self, now);
        let death_offset = self
            .displacement
            .map_or(crate::rules::geometry::Vec3([0.; 3]), |m| m.offset(death_clock));
        let tau_impact_stacks = self.tau_impact.iter().filter(|&&exp| exp > now).count();
        if tau_impact_stacks > 0 {
            let cap = victim.stack_caps.map_or(10usize, |c| c.general);
            pulls.push(super::displacement::PendingPull {
                origin_offset: death_offset,
                kind: super::displacement::PullKind::TauImpactTether {
                    stacks: tau_impact_stacks.min(cap).min(12) as u8,
                },
            });
        }
        let prev_mag = self.magnetic_wielder_kill_offset.take();
        let mag_kill_off = (owner == Seat::WIELDER && self.disrupt.iter().any(|&exp| exp > now))
            .then_some(death_offset)
            .or(prev_mag);
        if owner.0 < 8 && (self.contagious_bond_seats & (1u8 << owner.0)) != 0 {
            if let Some(snap) = ProliferationPending::snapshot(self, now, owner) {
                proliferations.push(snap);
            }
        }
        if let Some(saxum) = self.saxum_set {
            if self.lifted.is_some_and(|exp| exp > now) {
                let raw = ((victim.max_health_before_steel_path() as f32) * saxum.health_pct) as i32 as f64;
                saxum_queue.push(PendingSaxumExplosion {
                    at: now,
                    owner,
                    raw_damage: raw.max(0.0),
                    origin_offset: death_offset,
                });
            }
        }
        if let Some(mecha) = self.mecha_set {
            if self.mecha_marked_until > now {
                if let Some(snap) = MechaSpreadPending::snapshot(self, now, owner, mecha.spread_radius_m, death_offset) {
                    mecha_queue.push(snap);
                }
            }
        }
        let mut traps=std::mem::take(&mut self.pending_traps);
        if let Some(mark)=self.trap_mark.filter(|mark|mark.0==owner){traps.push(mark);}
        let mut orbs = std::mem::take(&mut self.pending_orbs);
        let cold = if self.frozen_until.is_some() {
            10
        } else {
            self.freeze.len()
        };
        if cold > 0 {
            for (seat, chance) in self
                .orb_contributors
                .iter()
                .copied()
                .enumerate()
                .filter(|(_, v)| *v > 0.)
            {
                orbs.push((Seat(seat), (chance * cold as f64).min(1.)));
            }
        }
        let slow_fields = std::mem::take(&mut self.slow_fields);
        let mut tick_q = std::mem::take(&mut self.tick_q);
        tick_q.clear();
        let next_dots_gen = self.dots_gen.wrapping_add(1);
        let mut radial_ticks = std::mem::take(&mut self.radial_ticks);
        radial_ticks.retain(|pulse| pulse.dtype != DamageType::Electricity || pulse.at <= now);
        let mut hits = std::mem::take(&mut self.area_hit);
        let mut toxin_bursts = std::mem::take(&mut self.pending_toxin_bursts);
        if let Some((mark_owner, marked_at)) = self.spinnerex_hit_at {
            let toxin_stacks = self.live_dot_count(DamageType::Toxin) as u32
                + u32::from(self.subtick_dot_until[2].is_some());
            if toxin_stacks > 0 {
                toxin_bursts.push((mark_owner, marked_at, toxin_stacks));
            }
        }
        // ACID SHELLS: "enemies killed by the Sobek explode, dealing a flat
        // amount of Corrosive damage, plus a percentage of the enemy's maximum
        // Health as Blast damage, to all enemies within 15m".
        //
        // THE HEALTH IT READS IS THE BASE ONE. "The Blast damage bonus does not
        // account for the bonus Health given to enemies in The Steel Path,
        // Archon Hunt, Deep Archimedea, and similar modes" — so it is the
        // unit's own maximum before the mode's multiplier, which is exactly
        // what `Foe::base_max_health` holds.
        if let Some(a) = acid {
            let mut v = DamageVector::new();
            v.add(a.flat_element, a.flat_damage);
            v.add(if a.single_pulse { a.flat_element } else { DamageType::Blast }, a.health_fraction * victim.max_health_before_steel_path());
            if v.total() > 0.0 || a.blast_and_stagger {
                hits.push(AreaHit {
                    at: now,
                    blast_and_stagger: a.blast_and_stagger,
                    owner,
                    damage: v.total(),
                    radius_m: a.radius_m,
                    shares: TypeShares::of(&v),
                    linear_falloff: true,
                    blast_xh_bracket: 0.0,
                    corpse_explosion: true,
                    origin_offset: death_offset,
                });
            }
        }
        let mut clouds = std::mem::take(&mut self.corpse_clouds);
        clouds.retain(|(_, expiry)| *expiry > now);
        if self.radial_history & HAD_GAS != 0 {
            // S3: the world cloud keeps the group damage, phase, radius and mean remaining duration.
            let mut groups = Vec::new();
            for d in self.dots.iter().filter(|d| d.dtype == DamageType::Gas && d.expiry > now) {
                let key = (d.owner, d.native_group);
                if !groups.contains(&key) { groups.push(key); }
            }
            for (seat, group) in groups {
                let mut base_damage = 0.;
                let mut unit_added = false;
                let mut count = 0u32;
                let mut total_remaining = 0.;
                let mut next_tick = f64::INFINITY;
                let mut pulse = None;
                let mut all_non_weapon = true;
                for d in self.dots.iter().filter(|d| d.dtype == DamageType::Gas && d.owner == seat
                    && d.native_group == group && d.expiry > now) {
                    all_non_weapon &= d.depth == 0;
                    let remaining = if d.expiry.is_finite() { d.expiry - now } else { f64::from(d.ticks_left) };
                    total_remaining += remaining;
                    count += 1;
                    base_damage += d.snapshot_damage() * d.bracket;
                    if !unit_added && d.unit != 0.0 {
                        base_damage += d.unit * d.bracket;
                        unit_added = true;
                    }
                    if d.next_tick < next_tick {
                        next_tick = d.next_tick;
                    }
                    let origin_part = d.native_part.map_or(u8::from(d.landing.head), |part| part.0);
                    pulse = Some(RadialTick {
                        owner: seat, dtype: DamageType::Gas, at: next_tick.max(now),
                        base_damage,
                        radius_m: (GAS_RADIUS_M + GAS_RADIUS_STEP_M * f64::from(count)).min(GAS_RADIUS_MAX_M),
                        origin_part,
                        head_landing: d.landing.factor, cause: d.cause,
                        no_corpse_explosion: !self.allows_corpse_explosion_from_status(DamageType::Gas),
                        non_weapon: all_non_weapon,
                        origin_offset: Some(death_offset),
                        host_generation: None,
                    });
                }
                if let Some(pulse) = pulse {
                    clouds.push((pulse, now + total_remaining / f64::from(count)));
                }
            }
        }
        if !self.blast.is_empty() {
            let mut single = 0.0;
            let mut xh_sum = 0.0;
            let blast_owner = self.blast.last().map_or(Seat::WIELDER, |b| b.owner);
            for b in &self.blast {
                single += b.value;
                xh_sum += b.value * b.xh_bracket;
            }
            hits.push(AreaHit {
                at: now,
                owner: blast_owner,
                damage: single / BLAST_COEFFICIENT * BLAST_AOE_COEFFICIENT,
                radius_m: BLAST_AOE_RADIUS_M,
                shares: TypeShares::single(DamageType::Blast),
                linear_falloff: false,
                blast_xh_bracket: if single > 0.0 { xh_sum / single } else { 0.0 },
                blast_and_stagger: false, corpse_explosion: false,
                origin_offset: death_offset,
            });
        }
        let affinity_award = self.affinity_award;
        let cb_seats = self.contagious_bond_seats;
        let saxum_set = self.saxum_set;
        let mecha_set = self.mecha_set;
        *self = DebuffState {
            pending_events: self.pending_events.take(),
            contagious_bond_seats: cb_seats,
            saxum_set,
            mecha_set,
            fixed_types: self.fixed_types,
            extra_types: self.extra_types,
            ..Default::default()
        };
        self.affinity_award = affinity_award;
        self.tick_q = tick_q;
        self.dots_gen = next_dots_gen;
        self.radial_ticks = radial_ticks;
        self.area_hit = hits;
        self.slow_fields = slow_fields;
        self.pending_orbs = orbs;
        self.pending_traps = traps;
        self.pending_toxin_bursts = toxin_bursts;
        self.pending_proliferations = proliferations;
        self.pending_saxum = saxum_queue;
        self.pending_mecha = mecha_queue;
        self.transfers = transfers;
        self.pending_cold_spreads = cold_spreads;
        self.pending_pulls = pulls;
        self.magnetic_wielder_kill_offset = mag_kill_off;
        self.corpse_clouds = clouds;
        self.mark_area_pending();
        if !self.pending_toxin_bursts.is_empty() { self.mark_toxin_pending(); }
    }

    #[inline]
    pub(super) fn active_dot_count(&self) -> usize {
        self.dots.len() - self.dot_tombstones as usize
    }

    #[cfg(test)]
    pub(super) fn active_dots(&self) -> impl Iterator<Item = &Dot> {
        self.dots.iter().filter(|d| d.dtype != EVICTED_DOT_TYPE)
    }

    // DamageProc::AddStack / Tick, U45-FLOOR-ROUNDING-DOT-BATCH-01.
    // Advance lazily at the next distinct application instant. A reused bucket
    // keeps its running phase even when the new source needs a separate packet.
    pub(super) fn delayed_group(
        &mut self, dot: &mut Dot, at: f64, key: crate::rules::status::radial::GroupKey,
    ) {
        let family = match dot.dtype {
            DamageType::Slash => 0,
            DamageType::Toxin => 1,
            _ => return,
        };
        let cursor = &mut self.delayed_cursor[family];
        let bucket = match *cursor {
            Some((last, b)) if last == at => b,
            Some((_, b)) => (b + 1) % 10,
            None => 0,
        };
        *cursor = Some((at, bucket));
        let group = (bucket, dot.depth, key);
        let groups = &mut self.delayed_groups;
        let index = groups.iter().position(|g| *g == group).unwrap_or_else(|| {
            groups.push(group);
            groups.len() - 1
        });
        dot.native_group = std::num::NonZeroU16::new((index + 1) as u16);
        if let Some(active) = self.dots.iter().rev().find(|d| {
            d.dtype == dot.dtype && d.ticks_left > 0 && d.next_tick >= at
                && d.native_group.and_then(|id| groups.get(usize::from(id.get()) - 1)).is_some_and(|g| g.0 == bucket)
        }) {
            dot.next_tick = active.next_tick;
            dot.ticks_left = ((dot.expiry - dot.next_tick + 1e-9).floor() + 1.).max(0.) as u32;
        }
    }

    pub(super) fn intern_group(
        &mut self,
        key: crate::rules::status::radial::GroupKey,
    ) -> Option<std::num::NonZeroU16> {
        let pos = self.native_groups.iter().position(|k| *k == key).unwrap_or_else(|| {
            let p = self.native_groups.len();
            self.native_groups.push(key);
            p
        });
        std::num::NonZeroU16::new((pos + 1) as u16)
    }

    #[inline]
    pub(super) fn resolve_radial_group(
        &mut self,
        key: crate::rules::status::radial::GroupKey,
    ) -> Option<std::num::NonZeroU16> {
        match self.default_radial_source {
            None => {
                self.default_radial_source = Some(key);
                None
            }
            Some(first) if first == key => None,
            Some(_) => self.intern_group(key),
        }
    }

    pub(super) fn group_key(
        &self,
        id: Option<std::num::NonZeroU16>,
    ) -> Option<crate::rules::status::radial::GroupKey> {
        id.and_then(|n| self.native_groups.get(usize::from(n.get()) - 1).copied())
    }

    #[inline]
    pub(super) fn live_dot_count(&self, dtype: DamageType) -> usize {
        let Some(f) = dot_family_slot(dtype) else { return 0 };
        if self.live_dot_types == u32::MAX {
            let mut n = 0usize;
            for d in &self.dots {
                if d.dtype == dtype && d.ticks_left > 0 {
                    n += 1;
                }
            }
            return n;
        }
        self.live_dot_counts[f] as usize
    }

    #[inline]
    pub(super) fn first_live_consolidated_clock(&mut self, dtype: DamageType) -> Option<f64> {
        let c = consolidated_slot(dtype)?;
        if self.live_dot_types != u32::MAX && (self.live_dot_types & (1 << dtype as u32)) == 0 {
            return None;
        }
        let h = self.consolidated_clocks[c].head as usize;
        if let Some(d) = self.dots.get(h) {
            if d.dtype == dtype && d.ticks_left > 0 {
                return Some(d.next_tick);
            }
        }
        self.scan_first_live_consolidated_clock(c, dtype)
    }

    #[cold]
    fn scan_first_live_consolidated_clock(&mut self, c: usize, dtype: DamageType) -> Option<f64> {
        let f = if c == 0 { 1 } else { 3 };
        if self.dot_rings[f].exact {
            let ring = self.dot_rings[f];
            for k in 0..ring.len as usize {
                let idx = ring.slots[(ring.head as usize + k) & (DOT_CAP_RING_MAX - 1)] as usize;
                if let Some(d) = self.dots.get(idx) {
                    if d.dtype == dtype && d.ticks_left > 0 {
                        self.consolidated_clocks[c].head = idx as u32;
                        return Some(d.next_tick);
                    }
                }
            }
            self.consolidated_clocks[c].head = self.dots.len() as u32;
            return None;
        }
        let start = (self.consolidated_clocks[c].head as usize).min(self.dots.len());
        for (offset, d) in self.dots[start..].iter().enumerate() {
            if d.dtype == dtype && d.ticks_left > 0 {
                let idx = start + offset;
                self.consolidated_clocks[c].head = idx as u32;
                return Some(d.next_tick);
            }
        }
        self.consolidated_clocks[c].head = self.dots.len() as u32;
        None
    }

    /// Active native `DamageProc` radial tick time for Electricity/Gas while
    /// at least one stack remains unexpired (`active_until > now`).
    pub(super) fn active_radial_clock(&mut self, dtype: DamageType, now: f64) -> Option<f64> {
        let c = consolidated_slot(dtype)?;
        if let Some(live) = self.first_live_consolidated_clock(dtype) {
            return (live >= now - 1e-12).then_some(live);
        }
        if let Some((until, mut next)) = self.radial_clock[c] {
            if until > now {
                if next < now - 1e-12 {
                    next += (now - next + 1e-12).floor() + 1.0;
                    self.radial_clock[c] = Some((until, next));
                }
                return Some(next);
            }
            self.radial_clock[c] = None;
        }
        None
    }

    /// Record a live Electricity/Gas stack's expiry against the handler's
    /// radial clock (`0x140864e3f`: sets `next_tick` only when inactive).
    pub(super) fn note_radial_application(
        &mut self,
        dtype: DamageType,
        now: f64,
        first_tick: f64,
        expiry: f64,
    ) {
        let Some(c) = consolidated_slot(dtype) else { return };
        if expiry <= now {
            return;
        }
        match self.radial_clock[c] {
            Some((old_until, old_next)) if old_until > now => {
                self.radial_clock[c] = Some((old_until.max(expiry), old_next));
            }
            _ => {
                self.radial_clock[c] = Some((expiry, first_tick));
            }
        }
    }

    #[inline]
    fn evict_dot_at(&mut self, idx: usize) {
        let old = &mut self.dots[idx];
        let was_type = old.dtype;
        let was_live = old.ticks_left > 0;
        old.dtype = EVICTED_DOT_TYPE;
        old.ticks_left = 0;
        self.dot_tombstones += 1;
        self.dots_gen = self.dots_gen.wrapping_add(1);
        if was_live {
            if let Some(c) = consolidated_slot(was_type) {
                self.consolidated_clocks[c].phases_invalid = true;
            }
            self.note_expired_dots(was_type, 1);
        }
    }

    #[inline]
    pub(super) fn note_expired_dots(&mut self, dtype: DamageType, expired: u32) {
        let Some(f) = dot_family_slot(dtype) else { return };
        let next = self.live_dot_counts[f].saturating_sub(expired);
        self.live_dot_counts[f] = next;
        if next == 0 {
            if self.live_dot_types != u32::MAX {
                self.live_dot_types &= !(1 << dtype as u32);
            }
            if let Some(c) = consolidated_slot(dtype) {
                let slot = &mut self.consolidated_clocks[c];
                slot.shared = false;
                slot.phases_invalid = false;
                slot.phases_len = 0;
                slot.head = self.dots.len() as u32;
            }
        }
    }

    fn clear_all_dots(&mut self) {
        self.dots.clear();
        self.live_dot_counts = [0; 4];
        self.dot_rings = [DotCapRing::default(); 4];
        self.consolidated_clocks = [ConsolidatedClock::default(); 2];
        self.dot_tombstones = 0;
        self.radial_history = 0;
        self.dots_share_clock = false;
        self.default_radial_source = None;
        self.delayed_cursor = [None; 2];
        self.dots_due = Some(f64::INFINITY);
        if self.live_dot_types != u32::MAX {
            self.live_dot_types = 0;
        }
    }

    // S1: the handler advances a float32 elapsed time once per frame.
    pub(super) fn vip_lifetime(&mut self, duration: f64, params: &FightParams) -> f64 {
        let dt = params.scene_3d.as_ref().map_or(1. / 60., |s| s.input().frame_seconds);
        if let Some((d, step, lifetime)) = self.vip_duration_cache {
            if d == duration && dt == step { return lifetime; }
        }
        if duration > params.duration_seconds + 1. { return duration; }
        let mut elapsed = 0.0f32;
        let mut frames = 0u64;
        while elapsed < duration as f32 {
            let next = elapsed + dt as f32;
            if next == elapsed { return f64::INFINITY; }
            elapsed = next;
            frames += 1;
        }
        let lifetime = frames as f64 * dt;
        self.vip_duration_cache = Some((duration, dt, lifetime));
        lifetime
    }

    pub(super) fn push_vip_dot(&mut self, mut dot: Dot, cap: usize, at: f64) -> Dot {
        self.vip_slots.retain(|slot| slot.2 > at);
        if cap == 0 { return dot; }
        if self.vip_slots.iter().filter(|slot| slot.0 == dot.dtype).count() >= cap {
            let index = self.vip_slots.iter().position(|slot| slot.0 == dot.dtype).unwrap();
            let (_, evicted, _) = self.vip_slots.remove(index);
            self.retain_dots(|d| d.vip_slot != evicted);
        }
        self.vip_serial = self.vip_serial.wrapping_add(1).max(1);
        dot.vip_slot = self.vip_serial;
        self.vip_slots.push((dot.dtype, dot.vip_slot, dot.expiry));
        if dot.ticks_left > 0 { self.push_dot(dot); }
        dot
    }

    pub(super) fn vip_status_count(&self, dtype: DamageType) -> usize {
        self.vip_slots.iter().filter(|slot| slot.0 == dtype).count()
    }

    pub(super) fn clear_vip_slots(&mut self) { self.vip_slots.clear(); }

    pub(super) fn push_dot_capped(&mut self, mut dot: Dot, cap: Option<usize>) {
        // A CONSOLIDATED FAMILY TICKS ON ONE CLOCK PER BODY, anchored to the
        // instance that started it — a THIRD model beside the rotating buckets
        // (Slash, Toxin) and Heat's singleton. Wiki `Damage/Electricity
        // Damage`, Update 33.6, verbatim:
        //
        //   "multiple procs on an enemy no longer deal their respective damage
        //    separately, like current Slash statuses, but once per second,
        //    similar to Heat status. However, they still maintain each own
        //    timer and will not refresh, unlike Heat."
        //
        // So the CLOCK is shared and the TIMER is not, which is why this moves
        // `next_tick` and leaves `ticks_left` alone. Gas is the same shape,
        // confirmed in game. IT IS TICK-COUNT NEUTRAL by arithmetic: `k` ticks
        // joining a clock `phi < 1` ahead fires `ceil(k - phi) = k` times, so
        // what moves is WHEN the damage lands.
        // The first live clock belongs to the pre-eviction list, including an evicted stack.
        if let Some(shared) = self.first_live_consolidated_clock(dot.dtype) {
            if shared > dot.next_tick { dot.next_tick = shared; }
        }
        let Some(cap) = cap else {
            self.push_dot(dot);
            return;
        };
        let keep_at_most = cap.saturating_sub(1);
        let mut removed_any = false;
        if let Some(f) = dot_family_slot(dot.dtype) {
            if self.dot_rings[f].exact {
                let count = self.dot_rings[f].len as usize;
                let remove = count.saturating_sub(keep_at_most);
                for _ in 0..remove {
                    let ring = &mut self.dot_rings[f];
                    let old_idx = ring.slots[ring.head as usize] as usize;
                    ring.head = ((ring.head as usize + 1) & (DOT_CAP_RING_MAX - 1)) as u8;
                    ring.len -= 1;
                    self.evict_dot_at(old_idx);
                    removed_any = true;
                }
                if removed_any {
                    if let Some(c) = consolidated_slot(dot.dtype) {
                        let ring = &self.dot_rings[f];
                        self.consolidated_clocks[c].head = if ring.len > 0 {
                            ring.slots[ring.head as usize]
                        } else {
                            self.dots.len() as u32
                        };
                    }
                }
            } else {
                let mut count = 0usize;
                for d in &self.dots {
                    if d.dtype == dot.dtype {
                        count += 1;
                    }
                }
                let mut remove = count.saturating_sub(keep_at_most);
                let mut rebuilt = DotCapRing::default();
                let can_rebuild = keep_at_most < DOT_CAP_RING_MAX;
                for idx in 0..self.dots.len() {
                    if self.dots[idx].dtype != dot.dtype {
                        continue;
                    }
                    if remove > 0 {
                        remove -= 1;
                        self.evict_dot_at(idx);
                        removed_any = true;
                    } else if can_rebuild {
                        let pos = rebuilt.len as usize;
                        rebuilt.slots[pos] = idx as u32;
                        rebuilt.len += 1;
                    }
                }
                if can_rebuild {
                    if let Some(c) = consolidated_slot(dot.dtype) {
                        self.consolidated_clocks[c].head = if rebuilt.len > 0 {
                            rebuilt.slots[0]
                        } else {
                            self.dots.len() as u32
                        };
                    }
                    self.dot_rings[f] = rebuilt;
                }
            }
        }
        if removed_any && dot.ticks_left == 0 {
            self.invalidate_dot_types();
        }
        if self.active_dot_count() == 0 {
            self.clear_all_dots();
        } else if self.dot_tombstones >= 64 && (self.dot_tombstones as usize) * 2 >= self.dots.len() {
            self.compact_evicted_dots();
        }
        self.push_dot(dot);
    }

    fn compact_evicted_dots(&mut self) {
        let mut rings = [DotCapRing::default(); 4];
        self.consolidated_clocks = [ConsolidatedClock::default(); 2];
        let mut counts = [0u32; 4];
        let len = self.dots.len();
        let mut write = 0usize;
        for read in 0..len {
            let dot = self.dots[read];
            if dot.dtype == EVICTED_DOT_TYPE {
                continue;
            }
            let idx = write as u32;
            if write != read {
                self.dots[write] = dot;
            }
            write += 1;
            if let Some(f) = dot_family_slot(dot.dtype) {
                if rings[f].exact {
                    if (rings[f].len as usize) < DOT_CAP_RING_MAX {
                        let pos = rings[f].len as usize;
                        rings[f].slots[pos] = idx;
                        rings[f].len += 1;
                    } else {
                        rings[f].exact = false;
                        if let Some(c) = consolidated_slot(dot.dtype) {
                            if counts[f] > 0
                                && !self.consolidated_clocks[c].shared
                                && !self.consolidated_clocks[c].phases_invalid
                            {
                                self.consolidated_clocks[c].seed_from_ring(&rings[f], &self.dots[..write], dot.dtype);
                            }
                        }
                    }
                }
                if dot.ticks_left > 0 {
                    counts[f] += 1;
                    if let Some(c) = consolidated_slot(dot.dtype) {
                        let slot = &mut self.consolidated_clocks[c];
                        if counts[f] == 1 {
                            let clean = dot.native_group.is_none() && dot.next_tick.is_finite();
                            slot.shared = clean;
                            slot.phases_invalid = !clean;
                            slot.next_tick = dot.next_tick;
                            slot.head = idx;
                            slot.tail = idx;
                        } else if slot.shared {
                            if dot.native_group.is_none() && slot.next_tick.to_bits() == dot.next_tick.to_bits() {
                                slot.tail = idx;
                            } else {
                                slot.shared = false;
                                if !rings[f].exact {
                                    slot.split_from_shared(idx, idx, &dot);
                                }
                            }
                        } else if !rings[f].exact && !slot.phases_invalid {
                            let lp = slot.last_phase as usize;
                            if lp < slot.phases_len as usize
                                && dot.native_group.is_none()
                                && slot.phases[lp].next_tick.to_bits() == dot.next_tick.to_bits()
                            {
                                slot.phases[lp].tail = idx;
                            } else {
                                slot.observe_phase_miss(idx, idx, &dot);
                            }
                        }
                    }
                }
            }
        }
        self.dots.truncate(write);
        self.dot_rings = rings;
        self.dot_tombstones = 0;
        self.dots_gen = self.dots_gen.wrapping_add(1);
    }

    pub(super) fn invalidate_dot_types(&mut self) {
        self.live_dot_types = u32::MAX;
        self.consolidated_clocks[0].phases_invalid = true;
        self.consolidated_clocks[1].phases_invalid = true;
    }

    fn rebuild_dot_indices(&mut self) -> f64 {
        let mut types = 0u32;
        let mut counts = [0u32; 4];
        let mut rings = [DotCapRing::default(); 4];
        self.consolidated_clocks = [ConsolidatedClock::default(); 2];
        let mut due = f64::INFINITY;
        let len = self.dots.len();
        let mut write = 0usize;
        for read in 0..len {
            let dot = self.dots[read];
            if dot.dtype == EVICTED_DOT_TYPE {
                continue;
            }
            let idx = write as u32;
            if write != read {
                self.dots[write] = dot;
            }
            write += 1;
            if let Some(f) = dot_family_slot(dot.dtype) {
                if rings[f].exact {
                    if (rings[f].len as usize) < DOT_CAP_RING_MAX {
                        let pos = rings[f].len as usize;
                        rings[f].slots[pos] = idx;
                        rings[f].len += 1;
                    } else {
                        rings[f].exact = false;
                        if let Some(c) = consolidated_slot(dot.dtype) {
                            if counts[f] > 0
                                && !self.consolidated_clocks[c].shared
                                && !self.consolidated_clocks[c].phases_invalid
                            {
                                self.consolidated_clocks[c].seed_from_ring(&rings[f], &self.dots[..write], dot.dtype);
                            }
                        }
                    }
                }
                if dot.ticks_left > 0 {
                    counts[f] += 1;
                }
            }
            if dot.ticks_left > 0 {
                if dot.next_tick < due {
                    due = dot.next_tick;
                }
                types |= 1 << dot.dtype as u32;
                if let Some(c) = consolidated_slot(dot.dtype) {
                    let f = if c == 0 { 1 } else { 3 };
                    let slot = &mut self.consolidated_clocks[c];
                    if counts[f] == 1 {
                        let clean = dot.native_group.is_none() && dot.next_tick.is_finite();
                        slot.shared = clean;
                        slot.phases_invalid = !clean;
                        slot.next_tick = dot.next_tick;
                        slot.head = idx;
                        slot.tail = idx;
                    } else if slot.shared {
                        if dot.native_group.is_none() && slot.next_tick.to_bits() == dot.next_tick.to_bits() {
                            slot.tail = idx;
                        } else {
                            slot.shared = false;
                            if !rings[f].exact {
                                slot.split_from_shared(idx, idx, &dot);
                            }
                        }
                    } else if !rings[f].exact && !slot.phases_invalid {
                        let lp = slot.last_phase as usize;
                        if lp < slot.phases_len as usize
                            && dot.native_group.is_none()
                            && slot.phases[lp].next_tick.to_bits() == dot.next_tick.to_bits()
                        {
                            slot.phases[lp].tail = idx;
                        } else {
                            slot.observe_phase_miss(idx, idx, &dot);
                        }
                    }
                }
            }
        }
        self.dots.truncate(write);
        self.live_dot_types = types;
        self.live_dot_counts = counts;
        self.dot_rings = rings;
        self.dot_tombstones = 0;
        self.dots_gen = self.dots_gen.wrapping_add(1);
        if self.dots.is_empty() {
            self.radial_history = 0;
            self.dots_share_clock = false;
            self.dots_due = Some(f64::INFINITY);
        }
        due
    }

    pub(super) fn sweep_expired_dots(&mut self) -> f64 {
        let mut types = 0u32;
        let mut counts = [0u32; 4];
        let mut rings = [DotCapRing::default(); 4];
        self.consolidated_clocks = [ConsolidatedClock::default(); 2];
        let mut due = f64::INFINITY;
        let len = self.dots.len();
        let mut write = 0usize;
        for read in 0..len {
            let dot = self.dots[read];
            if dot.ticks_left == 0 || dot.dtype == EVICTED_DOT_TYPE {
                continue;
            }
            let idx = write as u32;
            if write != read {
                self.dots[write] = dot;
            }
            write += 1;
            if dot.next_tick < due {
                due = dot.next_tick;
            }
            types |= 1 << dot.dtype as u32;
            if let Some(f) = dot_family_slot(dot.dtype) {
                if rings[f].exact {
                    if (rings[f].len as usize) < DOT_CAP_RING_MAX {
                        let pos = rings[f].len as usize;
                        rings[f].slots[pos] = idx;
                        rings[f].len += 1;
                    } else {
                        rings[f].exact = false;
                        if let Some(c) = consolidated_slot(dot.dtype) {
                            if !self.consolidated_clocks[c].shared && !self.consolidated_clocks[c].phases_invalid {
                                self.consolidated_clocks[c].seed_from_ring(&rings[f], &self.dots[..write], dot.dtype);
                            }
                        }
                    }
                }
                counts[f] += 1;
                if let Some(c) = consolidated_slot(dot.dtype) {
                    let slot = &mut self.consolidated_clocks[c];
                    if counts[f] == 1 {
                        let clean = dot.native_group.is_none() && dot.next_tick.is_finite();
                        slot.shared = clean;
                        slot.phases_invalid = !clean;
                        slot.next_tick = dot.next_tick;
                        slot.head = idx;
                        slot.tail = idx;
                    } else if slot.shared {
                        if dot.native_group.is_none() && slot.next_tick.to_bits() == dot.next_tick.to_bits() {
                            slot.tail = idx;
                        } else {
                            slot.shared = false;
                            if !rings[f].exact {
                                slot.split_from_shared(idx, idx, &dot);
                            }
                        }
                    } else if !rings[f].exact && !slot.phases_invalid {
                        let lp = slot.last_phase as usize;
                        if lp < slot.phases_len as usize
                            && dot.native_group.is_none()
                            && slot.phases[lp].next_tick.to_bits() == dot.next_tick.to_bits()
                        {
                            slot.phases[lp].tail = idx;
                        } else {
                            slot.observe_phase_miss(idx, idx, &dot);
                        }
                    }
                }
            }
        }
        self.dots.truncate(write);
        self.live_dot_types = types;
        self.live_dot_counts = counts;
        self.dot_rings = rings;
        self.dot_tombstones = 0;
        self.dots_gen = self.dots_gen.wrapping_add(1);
        if self.dots.is_empty() {
            self.radial_history = 0;
            self.dots_share_clock = false;
            self.dots_due = Some(f64::INFINITY);
        }
        due
    }

    pub(super) fn retain_dots(&mut self, mut keep: impl FnMut(&Dot) -> bool) {
        let len = self.dots.len();
        let mut write = 0usize;
        for read in 0..len {
            let dot = self.dots[read];
            if dot.dtype == EVICTED_DOT_TYPE || !keep(&dot) {
                continue;
            }
            if write != read {
                self.dots[write] = dot;
            }
            write += 1;
        }
        self.dots.truncate(write);
        self.dot_tombstones = 0;
        let _ = self.rebuild_dot_indices();
    }

    #[inline]
    pub(super) fn has_only_native_radial_seeds(&self, family: DamageType) -> bool {
        match family {
            DamageType::Electricity => self.radial_history & HAD_ELECTRIC_FALLBACK == 0,
            DamageType::Gas => self.radial_history & HAD_GAS_FALLBACK == 0,
            _ => false,
        }
    }

    #[cold]
    fn first_active_dot_slow(&self, dtype: DamageType) -> Option<&Dot> {
        let start = match consolidated_slot(dtype) {
            Some(c) => (self.consolidated_clocks[c].head as usize).min(self.dots.len()),
            None => 0,
        };
        for d in &self.dots[start..] {
            if d.dtype != EVICTED_DOT_TYPE {
                return Some(d);
            }
        }
        None
    }

    /// Append one DoT and update the due bound and provenance.
    #[inline]
    pub(super) fn push_dot(&mut self, dot: Dot) {
        debug_assert_ne!(dot.dtype, EVICTED_DOT_TYPE);
        let was_empty = self.active_dot_count() == 0;
        let idx = self.dots.len() as u32;
        if was_empty && self.live_dot_types != u32::MAX {
            self.live_dot_types = 0;
        }
        let fam = dot_family_slot(dot.dtype);
        let single_clock_candidate = dot.ticks_left > 0
            && consolidated(dot.dtype)
            && dot.native_group.is_none()
            && dot.next_tick.is_finite();
        let shares_clock = if was_empty {
            single_clock_candidate
        } else if self.dots_share_clock && single_clock_candidate {
            let first_active = if self.dot_tombstones == 0 {
                self.dots.first()
            } else if let Some(f) = fam {
                if self.dot_rings[f].exact && self.dot_rings[f].len > 0 {
                    let ring = &self.dot_rings[f];
                    self.dots.get(ring.slots[ring.head as usize] as usize)
                } else {
                    self.first_active_dot_slow(dot.dtype)
                }
            } else {
                None
            };
            match first_active {
                Some(first) => {
                    first.ticks_left > 0
                        && first.dtype == dot.dtype
                        && first.next_tick.to_bits() == dot.next_tick.to_bits()
                }
                None => true,
            }
        } else {
            false
        };
        self.dots_share_clock = shares_clock;
        if let Some(f) = fam {
            let prev_live = self.live_dot_counts[f];
            if self.dot_rings[f].exact {
                if (self.dot_rings[f].len as usize) < DOT_CAP_RING_MAX {
                    let ring = &mut self.dot_rings[f];
                    let pos = (ring.head as usize + ring.len as usize) & (DOT_CAP_RING_MAX - 1);
                    ring.slots[pos] = idx;
                    ring.len += 1;
                } else {
                    self.dot_rings[f].exact = false;
                    if let Some(c) = consolidated_slot(dot.dtype) {
                        if prev_live > 0 && !self.consolidated_clocks[c].shared && !self.consolidated_clocks[c].phases_invalid {
                            let ring_copy = self.dot_rings[f];
                            self.consolidated_clocks[c].seed_from_ring(&ring_copy, &self.dots, dot.dtype);
                        }
                    }
                }
            }
            if dot.ticks_left > 0 {
                self.live_dot_counts[f] = prev_live + 1;
            }
        }
        if dot.ticks_left > 0 {
            if self.live_dot_types != u32::MAX {
                self.live_dot_types |= 1 << dot.dtype as u32;
            }
            if let Some(c) = consolidated_slot(dot.dtype) {
                let f = if c == 0 { 1 } else { 3 };
                let ring_exact = self.dot_rings[f].exact;
                let slot = &mut self.consolidated_clocks[c];
                if self.live_dot_counts[f] == 1 {
                    let clean = dot.native_group.is_none() && dot.next_tick.is_finite();
                    slot.shared = clean;
                    slot.phases_invalid = !clean;
                    slot.next_tick = dot.next_tick;
                    slot.head = idx;
                    slot.tail = idx;
                } else if slot.shared {
                    if dot.native_group.is_none() && slot.next_tick.to_bits() == dot.next_tick.to_bits() {
                        slot.tail = idx;
                    } else {
                        slot.shared = false;
                        if !ring_exact {
                            slot.split_from_shared(idx, idx, &dot);
                        }
                    }
                } else if !ring_exact && !slot.phases_invalid {
                    let lp = slot.last_phase as usize;
                    if lp < slot.phases_len as usize
                        && dot.native_group.is_none()
                        && slot.phases[lp].next_tick.to_bits() == dot.next_tick.to_bits()
                    {
                        slot.phases[lp].tail = idx;
                    } else {
                        slot.observe_phase_miss(idx, idx, &dot);
                    }
                }
            }
        }
        match dot.dtype {
            DamageType::Electricity => {
                if dot.ticks_left > 0 { self.proc_landings[0] = dot.landing; }
                if !dot.has_native_radial_seed() { self.radial_history |= HAD_ELECTRIC_FALLBACK; }
            }
            DamageType::Gas => {
                if dot.ticks_left > 0 { self.proc_landings[1] = dot.landing; }
                self.radial_history |= HAD_GAS;
                if !dot.has_native_radial_seed() { self.radial_history |= HAD_GAS_FALLBACK; }
            }
            _ => {}
        }
        if dot.ticks_left > 0 {
            match self.dots_due {
                Some(due) if due <= dot.next_tick => {}
                _ => self.dots_due = Some(dot.next_tick),
            }
        }
        self.dots_gen = self.dots_gen.wrapping_add(1);
        self.dots.push(dot);
    }

    #[inline]
    pub(super) fn proc_landing(&self, dot: &Dot) -> ProcLanding {
        if dot.vip_slot != 0 && consolidated(dot.dtype) {
            return self.dots.iter().rev().find(|d| d.dtype == dot.dtype && d.native_group == dot.native_group
                && d.ticks_left > 0 && d.expiry > dot.next_tick).map_or(dot.landing, |d| d.landing);
        }
        match dot.dtype {
            DamageType::Electricity => self.proc_landings[0],
            DamageType::Gas => self.proc_landings[1],
            _ => ProcLanding::default(),
        }
    }

    /// Apply a Heat proc to the singleton accumulator: add its contribution to
    /// the consolidated tick value and refresh the shared expiry (ticks stay
    /// anchored to the first proc). Under a per-unit cap, hold at most `cap`
    /// contributions FIFO — a new proc drops the OLDEST contribution instead
    /// of being ignored (the universal replace-oldest rule;).
    pub(super) fn apply_heat(
        &mut self,
        t: f64,
        contrib: f64,
        expiry: f64,
        cap: Option<usize>,
        origin: HeatOrigin,
    ) {
        let HeatOrigin { bracket, depth, unit, proc_base, source } = origin;
        // A BURN BORN DEAD IS NOT APPLIED — status duration at or below -100%
        // nullifies Ignite (wiki, Status Effect). Letting it in handed the
        // ramp-down a negative interval, which never steps: a permanent 50%.
        if expiry <= t || cap == Some(0) {
            return;
        }
        if cap.is_some() {
            if let Some(h) = &mut self.heat {
                // Ticks due at this instant have already settled before the next application.
                h.recent.retain(|record| record.expiry > t);
                if h.recent.is_empty() {
                    self.heat = None;
                } else {
                    h.value = h.recent.iter().map(|entry| entry.value).sum();
                    h.proc_base = h.recent.iter().map(|entry| entry.proc_base).sum();
                }
            }
        }
        self.heat_gen = self.heat_gen.wrapping_add(1);
        match &mut self.heat {
            Some(h) => {
                h.proc_base += proc_base;
                match cap {
                    Some(c) => {
                        if h.recent.len() >= c {
                            let oldest = h.recent.remove(0);
                            h.value -= oldest.value;
                            h.proc_base -= oldest.proc_base;
                        }
                        h.recent.push(super::dot::HeatContribution { origin, next_tick: h.next_tick, value: contrib, proc_base, expiry });
                        h.value += contrib;
                        // The list IS the count under a cap, so it cannot drift
                        // from `value` however many procs are dropped.
                        h.stacks = h.recent.len() as u32;
                        h.expiry = h.recent.iter().map(|entry| entry.expiry).fold(expiry, f64::max);
                    }
                    None => {
                        h.value = f64::from(h.value as f32 + contrib as f32);
                        h.stacks += 1;
                        h.expiry = expiry.max(h.expiry);
                    }
                }
            }
            None => {
                let next_tick = t + source.map_or(1.0, |s| s.first_delay);
                let mut recent = Vec::new();
                if cap.is_some() {
                    recent.push(super::dot::HeatContribution { origin, next_tick, value: contrib, proc_base, expiry });
                }
                self.heat = Some(HeatEntity {
                    // THE FIRST PROC SETS THE LINK. One entity, one clock, one
                    // bracket — and every later contribution on this target is
                    // the same weapon in the same fight.
                    bracket,
                    depth,
                    unit,
                    born: t,
                    expiry,
                    next_tick,
                    value: contrib,
                    proc_base,
                    recent,
                    stacks: 1,
                });
            }
        }
    }

    #[inline]
    pub(super) fn weakened_active(&mut self, now: f64) -> usize {
        if !self.proc_piles_live(now) {
            retain_gt(&mut self.weakened, now);
        }
        self.weakened.len()
    }

    pub(super) fn prune(&mut self, now: f64, status_damage: f64) {
        // ONCE PER INSTANT. `mitigation` prunes, and mitigation is asked once
        // per DAMAGE INSTANCE — so a shot that lands nine procs pruned ten
        // times at the same clock reading. Measured on the build that started
        // this (Phantasma Prime, eight status mods, Primary Debilitate): 62,091
        // prunes a run of which 45,107 were repeats of one already done.
        //
        // IT IS EXACT, not an approximation, and the invariant is what makes it
        // so: after a prune at `now` every list holds only expiries past `now`,
        // and the ONE way a list grows is `push_capped`, which prunes as it goes
        // and refuses a stack that is already dead. So a second prune at the
        // same reading has nothing to find. The clock only ever moves forward,
        // which is what makes an equality test the whole of the check.
        if self.pruned_at == Some(now) {
            return;
        }
        self.pruned_at = Some(now);
        // Integrate the Cold-slowed animation clock across every Cold stack expiry,
        // Freeze thaw, Petrify unlock, and Heat Panic onset before dropping expired stacks.
        self.advance_anim_clock_piecewise(now, status_damage);
        self.vip_slots.retain(|slot| slot.2 > now);
        if let Some(e) = self.lifted {
            if e <= now { self.lifted = None; }
        }
        if let Some(e) = self.knockdown {
            if e <= now { self.knockdown = None; }
        }
        if !self.proc_piles_live(now) {
            self.prune_proc_piles(now);
        }
        retain_gt(&mut self.disrupt, now);
        retain_gt(&mut self.attractor, now);
        if self.radiant_attractor_until.is_some_and(|e| e <= now) {
            self.radiant_attractor_until = None;
            self.radiant_attractor_part = crate::scene::AttractorPart::AnyPart;
        }
        if self.head_attractor_until.is_some_and(|e| e <= now) {
            self.head_attractor_until = None;
        }
        if self.disrupt.is_empty() {
            self.last_disrupt_source = None;
        }
        for slot in &mut self.subtick_dot_until {
            if slot.is_some_and(|e| e <= now) {
                *slot = None;
            }
        }
        for slot in &mut self.radial_clock {
            if slot.is_some_and(|(until, _)| until <= now) {
                *slot = None;
            }
        }
        if self.subtick_heat_until.is_some_and(|e| e <= now) {
            self.subtick_heat_until = None;
        }
        if let Some(h) = &self.heat {
            // Strict: a tick scheduled at EXACTLY the expiry still lands
            // (the +6 s tick of an unrefreshed proc).
            if h.expiry < now {
                // Begin the armor-strip ramp-down from the strip level the
                // entity had reached when it died.
                self.heat_decay = Some((h.expiry, self.heat_ramp_up(h.expiry, status_damage)));
                self.heat = None;
                self.heat_owner = None;
                self.heat_form = None;
                self.heat_proliferated = 0.0;
                self.heat_gen = self.heat_gen.wrapping_add(1);
            }
        }
        if let Some(h) = &mut self.heat {
            if h.recent.iter().any(|entry| entry.expiry < now) {
                h.recent.retain(|entry| entry.expiry >= now);
                h.stacks = h.recent.len() as u32;
                h.value = h.recent.iter().map(|entry| entry.value).sum();
                h.proc_base = h.recent.iter().map(|entry| entry.proc_base).sum();
            }
        }
        if let Some((t0, s0)) = self.heat_decay {
            let steps = heat_strip_steps(now - t0, HEAT_STRIP_DECAY_INTERVAL * status_damage) as usize;
            let mut start = HEAT_STRIP_DECAY.len() - 1;
            for (i, &s) in HEAT_STRIP_DECAY.iter().enumerate() {
                if s <= s0 + 1e-9 {
                    start = i;
                    break;
                }
            }
            if start + steps >= HEAT_STRIP_DECAY.len() - 1 {
                self.heat_decay = None; // fully returned
            }
        }
    }

    /// ACTIVE Cold statuses on the target for per-Cold-stack bonuses
    /// (Secondary Shiver): the live Freeze stack count; the Frozen state
    /// counts as the full 10 (it consumed 9 stacks + the trigger proc).
    #[inline]
    pub(super) fn cold_status_count(&mut self, now: f64) -> u32 {
        if let Some(f) = self.frozen_until {
            if f > now {
                return 10;
            }
        }
        if !self.proc_piles_live(now) {
            retain_gt(&mut self.freeze, now);
        }
        self.freeze.len() as u32
    }

    /// The CHILL LADDER's own crit-damage-received bonus. Wiki
    /// (`Damage/Cold_Damage`), verbatim: *"+0.1x increased Critical Damage
    /// multiplier with 1 stack, and +0.05x per subsequent stack, adding up to
    /// +0.50x at 9 stacks"*.
    ///
    /// THE LADDER HAS TEN RUNGS, measured (MEASUREMENTS M46) against a wiki
    /// sentence that says otherwise about the SLOW.
    ///
    /// `0.10 + 0.05 x (n - 1)`, so +0.50x at nine and **+0.55x at ten**. The
    /// tenth is one past the published table because the page stops at nine: on
    /// everything it describes the tenth stack IS Frozen, whose own +1.0x
    /// replaces the ladder. Only a target that reaches ten WITHOUT freezing can
    /// show the tenth rung, which is why it took a Demolisher.
    ///
    /// The `Demolisher` line — "will not freeze at 10 procs, instead their
    /// movement will be Slowed by 90%" — is the SLOW table's ninth rung and
    /// says nothing about this one. A measurement beats a reading of a
    /// neighbouring table.
    pub(super) fn chill_speed(stacks: usize) -> f64 {
        if stacks == 0 { 1.0 } else { 0.5 - 0.05 * stacks.saturating_sub(1).min(8) as f64 }
    }

    pub(super) fn chill_cd_bonus(&self) -> f64 {
        match self.freeze.len() {
            0 => 0.0,
            n => 0.10 + 0.05 * (n as f64 - 1.0),
        }
    }

    /// What the target's COLD STATE adds to crit damage received, into
    /// `cd_total` BEFORE the tier formula.
    ///
    /// FROZEN REPLACES THE LADDER, it does not add to it — wiki, of the +1.0x:
    /// *"doubled from the per-stack bonus"*, i.e. it stands in for the +0.50x
    /// rather than stacking on top. Written as a REPLACEMENT here rather than
    /// as an early return, because the two are live at the same time now: the chill is still there, pinned at ten, and this
    /// is the one place that has to say which of the two the target feels.
    pub(super) fn cold_cd_bonus(&self, now: f64) -> f64 {
        if self.frozen_until.is_some_and(|f| f > now) {
            FROZEN_CRIT_DAMAGE_RECEIVED
        } else {
            self.chill_cd_bonus()
        }
    }

    pub(super) fn apply_cold_to_target(&mut self, target: &mut TargetState, foe: &Foe,
        at: f64, duration: f64) -> bool {
        self.apply_cold_to_target_extra(target, foe, at, duration, 0.0)
    }

    pub(super) fn apply_cold_to_target_extra(&mut self, target: &mut TargetState, foe: &Foe,
        at: f64, duration: f64, extra: f64) -> bool {
        let applied = self.apply_cold_proc_extra(at, duration, target.overguard > 0.0, foe.stack_caps, foe.cannot_be_frozen, extra);
        if applied && self.frozen_until.is_some_and(|until| until > at) {
            target.sync_shield_block(foe, at, self);
        }
        applied
    }

    /// Apply one Cold proc (data/debuffs/freeze.yaml + frozen.yaml):
    /// inert while Frozen; the 10th stack CONSUMES all Freeze stacks and
    /// enters Frozen; overguard holders cap at 4 (never Frozen).
    ///
    /// Returns whether a Cold status was actually APPLIED. `false` only while
    /// Frozen, where `frozen.yaml` is explicit — `refreshable: false`, "cannot
    /// be extended: Cold procs are inert". Anything that keys on "this weapon
    /// applied a Cold status" must read this rather than the attempt: no
    /// status landed, so Primary Frostbite has nothing to stack off. A CAPPED stack list still returns true — pushing past a
    /// cap replaces the oldest, which is an application.
    #[cfg(test)]
    pub(super) fn apply_cold_proc(
        &mut self,
        t: f64,
        status_damage: f64,
        under_overguard: bool,
        caps: Option<StackCaps>,
        no_frozen: bool,
    ) -> bool {
        self.apply_cold_proc_extra(t, status_damage, under_overguard, caps, no_frozen, 0.0)
    }

    fn apply_cold_proc_extra(&mut self, t: f64, status_damage: f64, under_overguard: bool,
        caps: Option<StackCaps>, no_frozen: bool, extra: f64) -> bool {
        if self.frozen_until.is_some_and(|f| f > t) {
            return false; // inert
        }
        // ONE PUSH PATH, ALWAYS FIFO. Chill is an ordinary
        // capped stack list on every target there is; what differs between
        // targets is only whether reaching the top ALSO trips a state.
        //
        // It replaces a model in which the tenth proc CONSUMED the nine stacks
        // and there was no chill entity while Frozen — which needed the game's
        // own "10 stacks" display to be called Frozen's cosmetic, and needed
        // three separate push paths (an overguard cap, a per-unit cap, and a
        // target that cannot freeze at all). The evidence against it is a
        // target that cannot be frozen: its chill really does reach ten and
        // really does cycle FIFO there, so ten chill stacks are a state the
        // game has, not a label on a different one.
        let cap = match (under_overguard, caps) {
            (true, Some(c)) => FREEZE_CAP_UNDER_OVERGUARD.min(c.general),
            (true, None) => FREEZE_CAP_UNDER_OVERGUARD,
            (false, Some(c)) => c.general,
            (false, None) => TEN_STACK_CAP,
        };
        self.advance_anim_clock_piecewise(t, status_damage);
        let expiry = t + proc_duration(STATUS_DURATION + extra, status_damage);
        let pruned = self.proc_piles_live(t);
        Self::push_timed(&mut self.freeze, expiry, cap, t, pruned);
        if expiry > t || expiry.is_nan() {
            self.note_proc_pile_expiry(expiry);
        }
        // FROZEN IS A STATE, NOT A STACK. It is tripped by the tenth chill and
        // it suppresses further chill for its 3 s (the early return above);
        // the chill itself stays, pinned at ten, which is what the game shows.
        //
        // EVERY TARGET THAT CANNOT FREEZE NOW FALLS OUT OF ONE CONDITION
        // rather than having a branch: a cap below ten — an Overguard holder's
        // four, an Acolyte's four — makes `len() >= TEN_STACK_CAP` unreachable
        // by arithmetic, and a unit that is simply immune says so once.
        if !no_frozen && self.freeze.len() >= TEN_STACK_CAP {
            self.frozen_pose = self.live_unfrozen_pose(t);
            self.frozen_until = Some(t + proc_duration(FROZEN_DURATION, status_damage));
            self.frozen_at = Some(t);
        }
        self.sync_anim_clock(t);
        true
    }

    /// Multiplicative entity `animSpeed` (`Entity::UpdateAnimSpeed` `0x182aae0`):
    /// product of Cold stack slow (`base + 0.05*(n-1)`, capped at 90% normal / 65% VIP /
    /// 35% Legacyte) and active ability `slow_fields`, or `0.0` while FrozenSolid or Petrified.
    #[inline]
    pub(super) fn anim_speed(&self, t: f64) -> f64 {
        if self.frozen_until.is_some_and(|f| f > t) || self.petrified_until > t {
            return 0.0;
        }
        let n = self.freeze.iter().filter(|&&e| e > t).count();
        let cold_mult = if n == 0 {
            1.0
        } else {
            let base = if self.cold_slow_base > 0.0 {
                self.cold_slow_base
            } else {
                0.50
            };
            (1.0 - (base + 0.05 * ((n - 1) as f64)).min(0.90)).max(0.0)
        };
        let mut speed = cold_mult;
        for &(_, _, until, mult) in &self.slow_fields {
            if until > t {
                speed *= mult.clamp(0.0, 1.0);
            }
        }
        speed
    }

    /// Combined animation slow fraction (`1.0 - anim_speed(t)`).
    #[inline]
    pub(super) fn cold_slow_fraction(&self, t: f64) -> f64 {
        1.0 - self.anim_speed(t)
    }

    /// Piecewise-exact accumulated animation-clock seconds at wall-clock `t`.
    #[inline]
    pub(super) fn anim_time(&self, t: f64) -> f64 {
        if t <= self.anim_clock_at {
            self.anim_clock
        } else {
            self.anim_clock + (t - self.anim_clock_at) * (1.0 - self.anim_slow_cached).max(0.0)
        }
    }

    /// Advances the piecewise animation clock across every Cold stack expiry, Freeze thaw,
    /// Petrify unlock, and Heat Panic onset in `(anim_clock_at, now]`.
    pub(super) fn advance_anim_clock_piecewise(&mut self, now: f64, status_damage: f64) {
        let has_freeze_or_petrify = self.frozen_until.is_some()
            || self.petrified_until > 0.0
            || !self.freeze.is_empty()
            || !self.slow_fields.is_empty()
            || self.anim_slow_cached > 0.0;
        let has_panic_onset = self
            .heat_panic_window
            .is_some_and(|(hs, _)| hs > self.anim_clock_at && hs <= now);
        if !has_freeze_or_petrify && !has_panic_onset {
            return;
        }
        loop {
            let prev_t = self.anim_clock_at;
            let mut next_t = now;
            if let Some(f) = self.frozen_until {
                if f <= next_t && f >= prev_t {
                    next_t = f;
                }
            }
            if self.petrified_until > 0.0 && self.petrified_until <= next_t && self.petrified_until >= prev_t {
                next_t = self.petrified_until;
            }
            if let Some((hs, _)) = self.heat_panic_window {
                if hs > prev_t && hs < next_t {
                    next_t = hs;
                }
            }
            for &e in &self.freeze {
                if e > prev_t && e < next_t {
                    next_t = e;
                }
            }
            for &(_, _, until, _) in &self.slow_fields {
                if until > prev_t && until < next_t {
                    next_t = until;
                }
            }
            if next_t > self.anim_clock_at {
                let prev_speed = (1.0 - self.anim_slow_cached).max(0.0);
                self.anim_clock += (next_t - self.anim_clock_at) * prev_speed;
                self.anim_clock_at = next_t;
            }
            let mut state_changed = false;
            if let Some(f) = self.frozen_until {
                if f <= next_t + 1e-12 {
                    if let (Some(t_freeze), Some(m)) = (self.frozen_at.take(), self.displacement) {
                        let held = m.offset(t_freeze.min(f));
                        self.displacement = Some(super::displacement::Motion::stationary(held, f));
                    }
                    self.frozen_pose = 0;
                    self.frozen_until = None;
                    let reset_exp = f + STATUS_DURATION * status_damage;
                    self.freeze.clear();
                    if reset_exp > f {
                        self.freeze.resize(FROZEN_RESET_STACKS, reset_exp);
                        self.note_proc_pile_expiry(reset_exp);
                    }
                    state_changed = true;
                }
            }
            if self.petrified_until > 0.0 && self.petrified_until <= next_t + 1e-12 {
                let p_end = self.petrified_until;
                self.petrified_until = 0.0;
                if self.frozen_until.is_none_or(|f| f <= next_t + 1e-12) {
                    if let (Some(t_freeze), Some(m)) = (self.frozen_at.take(), self.displacement) {
                        let held = m.offset(t_freeze.min(p_end));
                        self.displacement = Some(super::displacement::Motion::stationary(held, p_end));
                    }
                    self.frozen_pose = 0;
                }
                state_changed = true;
            }
            let before_len = self.freeze.len();
            retain_gt(&mut self.freeze, next_t);
            if self.freeze.len() != before_len {
                state_changed = true;
            }
            self.sync_anim_clock(next_t);
            if next_t >= now {
                break;
            }
            if next_t <= prev_t && !state_changed {
                self.sync_anim_clock(now);
                break;
            }
        }
    }

    /// Advances the piecewise animation clock to `t`, updates the cached Cold/Freeze/Petrify
    /// slow factor, and rescales active animation-bound reaction wall-clock expiries.
    pub(super) fn sync_anim_clock(&mut self, t: f64) {
        if t > self.anim_clock_at {
            let prev_speed = (1.0 - self.anim_slow_cached).max(0.0);
            self.anim_clock += (t - self.anim_clock_at) * prev_speed;
            self.anim_clock_at = t;
        }
        let new_slow = self.cold_slow_fraction(t);
        self.anim_slow_cached = new_slow;
        let speed = (1.0 - new_slow).max(0.0);
        let at = self.anim_clock;
        let wall_end = |anim_end: f64, cur_wall: f64| -> f64 {
            if anim_end <= at {
                t
            } else if speed <= 1e-6 {
                cur_wall.max(t + 30.0)
            } else {
                t + (anim_end - at) / speed
            }
        };
        if self.kd_end_anim > 0.0 && self.knockdown.is_some() {
            let failsafe = if self.kd_failsafe_wall_end > 0.0 {
                self.kd_failsafe_wall_end
            } else {
                f64::INFINITY
            };
            if self.kd_end_anim <= at || t >= failsafe {
                self.knockdown = None;
                self.kd_end_anim = 0.0;
                self.kd_failsafe_wall_end = 0.0;
            } else {
                let prev = self.knockdown.unwrap_or(t);
                self.knockdown = Some(wall_end(self.kd_end_anim, prev).min(failsafe));
            }
        }
        if self.stagger_end_anim > 0.0 {
            self.stagger_until = wall_end(self.stagger_end_anim, self.stagger_until);
            if self.stagger_end_anim <= at {
                self.stagger_end_anim = 0.0;
            }
        }
        if self.big_stagger_end_anim > 0.0 {
            self.big_stagger_until = wall_end(self.big_stagger_end_anim, self.big_stagger_until);
            if self.big_stagger_end_anim <= at {
                self.big_stagger_end_anim = 0.0;
            }
        }
        if self.elec_stun_end_anim > 0.0 {
            self.stun_panic_until = wall_end(self.elec_stun_end_anim, self.stun_panic_until);
            if self.elec_stun_end_anim <= at {
                self.elec_stun_end_anim = 0.0;
            }
        }
        if self.heat_panic_end_anim > 0.0 {
            if let Some((hs, he)) = self.heat_panic_window {
                if self.heat_panic_end_anim <= at {
                    self.heat_panic_window = None;
                    self.heat_panic_end_anim = 0.0;
                } else if t < hs {
                    let dur = (self.heat_panic_end_anim - self.heat_panic_start_anim).max(0.0);
                    let start_anim = at + (hs - t) * speed;
                    self.heat_panic_start_anim = start_anim;
                    self.heat_panic_end_anim = start_anim + dur;
                    let wall_he = if speed <= 1e-6 { hs + 30.0 } else { hs + dur / speed };
                    self.heat_panic_window = Some((hs, wall_he));
                } else {
                    self.heat_panic_window = Some((hs, wall_end(self.heat_panic_end_anim, he)));
                }
            }
        }
    }

    /// Locks the enemy in stone (`animSpeed = 0.0`, preserving current pose) for `duration` seconds.
    pub(super) fn apply_petrify(&mut self, t: f64, duration: f64) {
        if duration <= 0.0 {
            return;
        }
        self.advance_anim_clock_piecewise(t, 1.0);
        self.sync_anim_clock(t);
        if self.frozen_until.is_none_or(|f| f <= t) && self.petrified_until <= t {
            self.frozen_pose = self.live_unfrozen_pose(t);
            self.frozen_at = Some(t);
        }
        self.petrified_until = self.petrified_until.max(t + duration);
        self.stunned_until = self.stunned_until.max(t + duration);
        self.sync_anim_clock(t);
    }

    /// Starts 3-phase `KnockdownHandlerEx` (`Fall -> Prone -> GetUp`) scaled by `animSpeed`
    /// with wall-clock `ActiveFailsafeTime = 10.0 s`. Blocked while `FrozenSolid`, `Petrified`,
    /// `Ragdoll`, or `PM_KNOCKDOWN` is already active; preempts `BigStagger` and `Lifted`.
    pub(super) fn apply_knockdown(
        &mut self,
        t: f64,
        pose_idx: Option<u8>,
        status_duration_multiplier: f64,
    ) {
        self.advance_anim_clock_piecewise(t, status_duration_multiplier);
        self.sync_anim_clock(t);
        if self.frozen_until.is_some_and(|f| f > t)
            || self.petrified_until > t
            || self.ragdoll_until > t
        {
            return;
        }
        let at = self.anim_clock;
        let failsafe_ok = self.kd_failsafe_wall_end <= 0.0 || t < self.kd_failsafe_wall_end;
        let already_kd = self.knockdown.is_some_and(|e| e > t) && failsafe_ok && (self.kd_end_anim == 0.0 || self.kd_end_anim > at);
        if already_kd {
            return;
        }
        if pose_idx.is_some() {
            self.reaction_pose_idx = pose_idx;
        }
        let (fall, prone_base, getup) = crate::data::unified_3d::knockdown_phase_durations(pose_idx);
        let prone = proc_duration(prone_base, status_duration_multiplier);
        let total = fall + prone + getup;
        self.kd_start_anim = at;
        self.kd_phases = (fall, prone, getup);
        self.kd_end_anim = at + total;
        self.kd_failsafe_wall_end = t + 10.0;
        self.last_interrupt = Some(t);
        let speed = (1.0 - self.anim_slow_cached).max(0.0);
        let wall = if speed <= 1e-6 {
            self.kd_failsafe_wall_end
        } else {
            (t + (self.kd_end_anim - at) / speed).min(self.kd_failsafe_wall_end)
        };
        self.knockdown = Some(wall);
        self.lifted = None;
    }

    /// Launches into airborne ragdoll tumble for `flight_seconds`, then enters 3-phase Knockdown.
    /// `DefaultRagdollEvaluator::CanBeInjuredWhileFrozenSolid = 1` allows ragdoll while frozen.
    pub(super) fn apply_ragdoll(
        &mut self,
        t: f64,
        flight_seconds: f64,
        pose_idx: Option<u8>,
        status_duration_multiplier: f64,
    ) {
        self.advance_anim_clock_piecewise(t, status_duration_multiplier);
        self.sync_anim_clock(t);
        if self.petrified_until > t {
            return;
        }
        let at = self.anim_clock;
        let flight = flight_seconds.max(0.0);
        self.lifted = None;
        if flight > 0.05 {
            self.ragdoll_start_anim = at;
            self.ragdoll_until = self.ragdoll_until.max(t + flight);
        }
        if self.frozen_until.is_none_or(|f| f <= t) {
            // Clear transient ragdoll guard so the follow-on Knockdown landing is scheduled.
            let saved_rag = self.ragdoll_until;
            self.ragdoll_until = 0.0;
            self.apply_knockdown(t, pose_idx, status_duration_multiplier);
            self.ragdoll_until = saved_rag;
        }
    }

    /// Enters or restarts `Lifted` (`PT_LIFT_HIT`, wall-clock `AntiGravDuration`, Cold-scaled
    /// `LiftLoop` animation playback, `EndOnReproc = 1`). Blocked by `FrozenSolid`/`Petrified`/`Ragdoll`
    /// (and by `Knockdown` in 3D via caller `lift_interrupted`).
    pub(super) fn apply_lifted(&mut self, t: f64, duration_seconds: f64, is_bounce: bool) {
        self.sync_anim_clock(t);
        if self.frozen_until.is_some_and(|f| f > t)
            || self.petrified_until > t
            || self.ragdoll_until > t
        {
            return;
        }
        let was_lifted = self.lifted.is_some_and(|e| e > t);
        let until = t + duration_seconds.max(MIN_PROC_DURATION);
        self.lifted = Some(self.lifted.map_or(until, |e| e.max(until)));
        if !was_lifted {
            self.lift_bounces = 0;
            self.lift_bounce_anim = self.anim_clock;
            self.last_interrupt = Some(t);
        } else if is_bounce {
            self.lift_bounce_anim = self.anim_clock;
        }
    }

    /// Applies Stagger or BigStagger enforcing `InjuryHandlerEx::CanApply` (`0x15753d0`),
    /// `InjuryEvaluator::Evaluate` (`0x1243130`), `LotusAvatar::TriggerInjury` (`0x6bd700`),
    /// wall-clock re-trigger cooldown `[min_s, max_s]`, and client `format132` clip duration.
    pub(super) fn apply_stagger_checked(
        &mut self,
        t: f64,
        heavy: bool,
        dir_quadrant: u8,
        pose_idx: Option<u8>,
        cooldown_range: [f64; 2],
        cooldown_u01: f64,
    ) -> bool {
        self.sync_anim_clock(t);
        if self.frozen_until.is_some_and(|f| f > t)
            || self.petrified_until > t
            || self.ragdoll_until > t
            || self.knockdown.is_some_and(|e| e > t)
            || self.lifted.is_some_and(|e| e > t)
        {
            return false;
        }
        if t < self.stagger_cooldown_until {
            return false;
        }
        let blocking_anim = self.big_stagger_until > t
            || self.stagger_until > t
            || self.heat_panic_window.is_some_and(|(s, e)| t >= s && t < e)
            || self.stun_panic_until > t;
        if heavy {
            // BigStagger is blocked while already in BigStagger, but preempts Stagger/HeatPanic/ElecStun.
            if self.big_stagger_until > t {
                return false;
            }
        } else if blocking_anim {
            return false;
        }
        if pose_idx.is_some() {
            self.reaction_pose_idx = pose_idx;
        }
        let q = dir_quadrant & 3;
        let at = self.anim_clock;
        let dur = crate::data::unified_3d::reaction_clip_duration(
            self.reaction_pose_idx,
            if heavy { 4 } else { 3 },
            q,
        );
        let speed = (1.0 - self.anim_slow_cached).max(0.0);
        self.last_interrupt = Some(t);
        self.stagger_dir_quadrant = q;
        if heavy {
            self.big_stagger_start_anim = at;
            self.big_stagger_end_anim = at + dur;
            let wall_b = if speed <= 1e-6 { t + 30.0 } else { t + dur / speed };
            self.big_stagger_until = wall_b;
        } else {
            self.stagger_start_anim = at;
        }
        self.stagger_end_anim = self.stagger_end_anim.max(at + dur);
        let wall_s = if speed <= 1e-6 { t + 30.0 } else { t + (self.stagger_end_anim - at) / speed };
        self.stagger_until = self.stagger_until.max(wall_s);
        let cooldown_lo = cooldown_range[0].max(0.0);
        let cooldown_hi = cooldown_range[1].max(cooldown_lo);
        if cooldown_hi > 0.0 {
            let lockout = cooldown_lo + cooldown_u01.clamp(0.0, 1.0) * (cooldown_hi - cooldown_lo);
            self.stagger_cooldown_until = t + lockout;
        }
        true
    }

    /// Applies Stagger or BigStagger with zero cooldown and default rig duration.
    pub(super) fn apply_stagger(&mut self, t: f64, heavy: bool, dir_quadrant: u8) -> bool {
        self.apply_stagger_checked(t, heavy, dir_quadrant, self.reaction_pose_idx, [0.0, 0.0], 0.0)
    }

    /// Applies Electricity Stun convulsion (`DefaultStunEvaluator` gated by `PM_BLOCKING_ANIM`).
    pub(super) fn apply_elec_stun(&mut self, t: f64, dur: f64) {
        if dur <= 0.0 {
            return;
        }
        self.sync_anim_clock(t);
        if self.frozen_until.is_some_and(|f| f > t)
            || self.petrified_until > t
            || self.ragdoll_until > t
            || self.knockdown.is_some_and(|e| e > t)
            || self.lifted.is_some_and(|e| e > t)
            || self.big_stagger_until > t
            || self.heat_panic_window.is_some_and(|(s, e)| t >= s && t < e)
            || self.stun_panic_until > t
        {
            return;
        }
        let at = self.anim_clock;
        self.elec_stun_start_anim = at;
        self.last_interrupt = Some(t);
        self.elec_stun_end_anim = at + dur;
        let speed = (1.0 - self.anim_slow_cached).max(0.0);
        let wall = if speed <= 1e-6 { t + 30.0 } else { t + dur / speed };
        self.stun_panic_until = wall;
    }

    /// Schedules a Heat Panic window (`DefaultStunEvaluator` gated by `PM_BLOCKING_ANIM`).
    pub(super) fn apply_heat_panic(&mut self, t: f64, panic_start: f64, panic_end: f64) {
        if panic_end <= panic_start {
            return;
        }
        self.sync_anim_clock(t);
        if self.frozen_until.is_some_and(|f| f > t)
            || self.petrified_until > t
            || self.ragdoll_until > t
            || self.knockdown.is_some_and(|e| e > t)
            || self.lifted.is_some_and(|e| e > t)
            || self.big_stagger_until > t
            || self.heat_panic_window.is_some_and(|(_, e)| e > t)
            || self.stun_panic_until > t
        {
            return;
        }
        let speed = (1.0 - self.anim_slow_cached).max(0.0);
        let start_anim = self.anim_clock + (panic_start - t).max(0.0) * speed;
        let dur = panic_end - panic_start;
        self.heat_panic_start_anim = start_anim;
        self.heat_panic_end_anim = start_anim + dur;
        let wall_end = if speed <= 1e-6 {
            panic_start + 30.0
        } else {
            panic_start + dur / speed
        };
        self.last_interrupt = Some(panic_start);
        self.heat_panic_window = Some((panic_start, wall_end));
    }

    /// Strict DE CC pose priority chain (evaluated on the Cold-slowed animation clock):
    /// `RagdollAirborne > Knockdown 3-phase > LiftedBounce > Sleep > BigStagger > HeatPanic > ElecStun > Blind/Stun > Stagger > Standing`.
    #[inline]
    pub(super) fn live_unfrozen_pose(&self, t: f64) -> u8 {
        let anim_t = self.anim_time(t);
        let kd_live = self.knockdown.is_some_and(|end| end > t)
            && (self.kd_failsafe_wall_end <= 0.0 || t < self.kd_failsafe_wall_end);
        if self.ragdoll_until > t {
            crate::data::unified_3d::ragdoll_phase_code(anim_t - self.ragdoll_start_anim)
        } else if kd_live {
            if self.kd_phases.0 > 0.0 {
                crate::data::unified_3d::knockdown_phase_code(anim_t - self.kd_start_anim, self.kd_phases)
            } else {
                2
            }
        } else if self.lifted.is_some_and(|end| end > t) {
            if self.lift_bounce_anim > 0.0 || self.last_interrupt.is_some() {
                crate::data::unified_3d::lifted_bounce_phase_code(anim_t - self.lift_bounce_anim)
            } else {
                1
            }
        } else if self.sleep_until > t || self.aero_sleep_until > t {
            6
        } else if self.big_stagger_until > t {
            let started = if self.big_stagger_end_anim > 0.0 {
                self.big_stagger_start_anim
            } else {
                self.last_interrupt.unwrap_or(t)
            };
            crate::data::unified_3d::reaction_phase_code_for(
                self.reaction_pose_idx,
                4,
                anim_t - started,
                self.stagger_dir_quadrant,
            )
        } else if self.heat_panic_window.is_some_and(|(start, end)| t >= start && t < end) {
            let started = if self.heat_panic_end_anim > 0.0 {
                self.heat_panic_start_anim
            } else {
                self.heat_panic_window.map_or(t, |(s, _)| s)
            };
            crate::data::unified_3d::reaction_phase_code_for(
                self.reaction_pose_idx,
                5,
                anim_t - started,
                0,
            )
        } else if self.stun_panic_until > t {
            let started = if self.elec_stun_end_anim > 0.0 {
                self.elec_stun_start_anim
            } else {
                self.last_interrupt.unwrap_or(t)
            };
            crate::data::unified_3d::reaction_phase_code_for(
                self.reaction_pose_idx,
                8,
                anim_t - started,
                0,
            )
        } else if self.stunned_until > t {
            7
        } else if self.stagger_until > t {
            let started = if self.stagger_end_anim > 0.0 {
                self.stagger_start_anim
            } else {
                self.last_interrupt.unwrap_or(t)
            };
            crate::data::unified_3d::reaction_phase_code_for(
                self.reaction_pose_idx,
                3,
                anim_t - started,
                self.stagger_dir_quadrant,
            )
        } else {
            0
        }
    }

    /// Heat armor-strip ramp-UP: 15/30/40/50% at 0.5 s steps after the
    /// FIRST proc (steps scaled by status duration).
    pub(super) fn heat_ramp_up(&self, now: f64, status_damage: f64) -> f64 {
        let Some(h) = &self.heat else { return 0.0 };
        let steps = heat_strip_steps(now - h.born, 0.5 * status_damage);
        match steps as i64 {
            i64::MIN..=0 => 0.0,
            1 => 0.15,
            2 => 0.30,
            3 => 0.40,
            _ => 0.50,
        }
    }

    /// Total Heat armor strip: the live entity's ramp-up, or the dead
    /// entity's ramp-down tail (whichever strips more if both exist).
    pub(super) fn heat_strip(&self, now: f64, status_damage: f64) -> f64 {
        let up = self.heat_ramp_up(now, status_damage).max(self.external_heat_strip(now));
        let down = match self.heat_decay {
            Some((t0, s0)) if now >= t0 => {
                let steps = heat_strip_steps(now - t0, HEAT_STRIP_DECAY_INTERVAL * status_damage) as usize;
                let start = HEAT_STRIP_DECAY
                    .iter()
                    .position(|&s| s <= s0 + 1e-9)
                    .unwrap_or(HEAT_STRIP_DECAY.len() - 1);
                HEAT_STRIP_DECAY[(start + steps).min(HEAT_STRIP_DECAY.len() - 1)]
            }
            _ => 0.0,
        };
        up.max(down)
    }

    pub(super) fn corrosive_strip(&self) -> f64 {
        match self.corrosion.len() {
            0 => 0.0,
            n => (0.20 + 0.06 * n as f64).min(1.0),
        }
    }

    /// JAHU CANTICLE: armour this body has lost to KILLS rather than to a
    /// status — *"Killing enemies reduces the Armor and Shields of other
    /// enemies within Affinity Range by X%"*.
    ///
    /// Stored as the accumulated FRACTION rather than as a count, because that
    /// is what it is: each kill removes a share of what is LEFT, which is the
    /// rule every other strip in this engine composes by and the only reading
    /// under which repeated kills cannot take armour below zero.
    pub(super) fn canticle_strip(&self) -> f64 {
        self.canticle_armor_strip
    }

    /// FLENSING SPIKES: a WEAPON removing armour off a status that strips
    /// none by itself. `per` is the perk's rate per BULLET that has procced
    /// Puncture on this body — not per live stack, and never restored
    /// (MEASUREMENTS M102): five such bullets take the whole of the armour,
    /// while five stacks off fewer bullets leave some of it standing.
    pub(super) fn puncture_strip(&self, per: f64) -> f64 {
        if per <= 0.0 {
            return 0.0;
        }
        (per * f64::from(self.flensed)).min(1.0)
    }

    /// Prune and compute the live mitigation snapshot for `now`.
    /// `aura_armor` is Corrosive Projection's term — a multiplier on the
    /// target's armour that the SQUAD brings, negative and additive across up
    /// to four teammates. It multiplies with the strips rather than adding to
    /// them, which is the formula this engine has documented since it was
    /// written: `x (1 - 0.18 x corrosive_projections)` in
    /// data/debuffs/ignite.yaml, named and never fed a value until 2026-08-21.
    pub(super) fn mitigation(
        &mut self,
        now: f64,
        status_damage: f64,
        puncture_strip_per: f64,
        aura_armor: f64,
    ) -> Mitigation {
        self.prune(now, status_damage);
        self.amps(now, status_damage, puncture_strip_per, aura_armor)
    }

    /// THE AMPS ALONE, of a target already pruned at this instant.
    ///
    /// Split out because the pellet loop reads them ONCE PER INSTANCE and
    /// prunes once per pellet: an explosion settles against the state its own
    /// collision left, but the two are at the same instant `t`, so pruning
    /// again could only be a no-op — an O(stacks) walk per instance, measured
    /// at +4.6% on `one_fight` when `mitigation` was called instead.
    pub(super) fn amps(
        &self,
        now: f64,
        status_damage: f64,
        puncture_strip_per: f64,
        aura_armor: f64,
    ) -> Mitigation {
        Mitigation {
            disrupt_amp: ten_stack_amp(self.disrupt.len()),
            virus_amp: ten_stack_amp(self.virus.len()),
            virus_stacks: self.virus.len() as u32,
            // THREE SOURCES, MULTIPLIED — the two the game strips with and the
            // one a perk grants. They compose the way the first two already
            // did, rather than sharing a bucket: each removes a share of what
            // is LEFT, which is what "remove 20% of enemy Armor" means when
            // something else already removed some.
            armor_multiplier: (1.0 - self.heat_strip(now, status_damage))
                * (1.0 - self.corrosive_strip())
                * (1.0 - self.puncture_strip(puncture_strip_per))
                // …AND WHAT THE KILLS TOOK. A fourth source, composed the same
                // way the three above are: each removes a share of what is
                // left. It owes nothing to a proc and never expires — the card
                // states no duration, and a strip with no clock is permanent.
                * (1.0 - self.canticle_strip())
                // …AND THE SQUAD'S, which is not a strip: an aura is up from
                // the first shot and owes nothing to a proc.
                * (1.0 + aura_armor).max(0.0),
        }
    }

    /// Distinct status TYPES currently on the target (Condition Overload's
    /// multiplier input). Assumes `prune` ran at this instant.
    pub(super) fn distinct_statuses(&self) -> usize {
        let mut n = 0;
        // MICROWAVE counts, and counting is the whole of what it does.
        n += usize::from(self.microwave_until.is_some_and(|t| t > self.pruned_at.unwrap_or(0.)));
        // ...and so does LIFTED (`PT_LIFT_HIT`, active while lifted unguarded).
        n += usize::from(self.lifted.is_some());
        // Native `EvalConditionOverload` (`0x56e330`): `PT_KNOCKED_DOWN` (22),
        // `PT_RAGDOLL` (23), and standard-enemy `PT_BIG_STAGGER` (20) never set
        // `mIsActive = 1` and therefore contribute 0 CO stacks.
        n += usize::from(!self.stagger.is_empty());
        n += usize::from(!self.weakened.is_empty());
        n += usize::from(!self.freeze.is_empty());
        n += usize::from(!self.disrupt.is_empty());
        n += usize::from(!self.virus.is_empty());
        n += usize::from(!self.corrosion.is_empty());
        n += usize::from(!self.confusion.is_empty());
        // Void counts. The mod's own list says so in full — "Impact, Puncture,
        // Slash, Cold, Electricity, Heat, Toxin, Blast, Corrosive, Gas,
        // Magnetic, Radiation, Viral, Void and Tau procs all count for the
        // damage bonus" — and it is the only damage a Bullet Attractor is worth
        // in this arena.
        n += usize::from(!self.attractor.is_empty());
        n += usize::from(!self.tau.is_empty());
        n += usize::from(!self.tau_impact.is_empty());
        n += usize::from(!self.tau_puncture.is_empty());
        n += usize::from(!self.tau_slash.is_empty());
        n += usize::from(!self.blast.is_empty());
        n += usize::from(self.heat.is_some() || self.subtick_heat_until.is_some());
        // NO `frozen` LINE. COLD IS ONE STATUS and its stacks are `freeze`,
        // counted above; Frozen is a STATE the tenth of them trips, with its
        // own crowd control and its own crit-damage bonus, and it is not a
        // second type on the target. Counting it here as well would count Cold
        // twice on a frozen target — the chill STAYS while Frozen — and inflate
        // every Condition Overload bracket. `has_status` answers the other
        // reading of the same question, "is this target cold-statused" for a
        // perk rather than "how many TYPES are on it".
        let mut dot_types = if self.live_dot_types == u32::MAX {
            self.dots.iter().filter(|d| d.ticks_left > 0)
                .fold(0, |types, d| types | (1 << d.dtype as u32))
        } else { self.live_dot_types };
        for (slot, dtype) in [
            (0, DamageType::Slash),
            (1, DamageType::Electricity),
            (2, DamageType::Toxin),
            (3, DamageType::Gas),
        ] {
            if self.subtick_dot_until[slot].is_some() {
                dot_types |= 1 << dtype as u32;
            }
        }
        for slot in &self.vip_slots { dot_types |= 1 << slot.0 as u32; }
        for s in &self.external {
            if s.expiry > self.pruned_at.unwrap_or(0.) && !matches!(s.ty, DamageType::Heat | DamageType::Blast) {
                dot_types |= 1 << s.ty as u32;
            }
        }
        n += usize::from(self.heat.is_none() && self.subtick_heat_until.is_none() && self.external_stacks(DamageType::Heat) > 0);
        n += usize::from(self.blast.is_empty() && self.external_stacks(DamageType::Blast) > 0);
        self.fixed_types.map_or(n + dot_types.count_ones() as usize + usize::from(self.extra_types), usize::from)
    }

    /// Spawn or refresh the single active `RadiantBulletAttractor` on this body.
    /// First spawn sets `AutoTargetPart`; reapplication retains the existing
    /// part and extends the expiry to `max(old, expiry)` (`0x6e8830`, `0x96e3e0`).
    pub(super) fn apply_radiant_attractor(
        &mut self,
        now: f64,
        expiry: f64,
        part: crate::scene::AttractorPart,
    ) {
        if expiry <= now {
            return;
        }
        match self.radiant_attractor_until {
            Some(old) if old > now => {
                self.radiant_attractor_until = Some(old.max(expiry));
            }
            _ => {
                self.radiant_attractor_until = Some(expiry);
                self.radiant_attractor_part = part;
            }
        }
    }

    /// Replace the active `RadiantBulletAttractor` after `DC::RemoveProc(13)`,
    /// spawning a fresh attractor with `part` and `expiry`.
    pub(super) fn replace_radiant_attractor(
        &mut self,
        expiry: f64,
        part: crate::scene::AttractorPart,
    ) {
        self.radiant_attractor_until = Some(expiry);
        self.radiant_attractor_part = part;
    }
}

#[cfg(test)]
mod anim_clock_and_knockdown_tests {
    use super::*;

    #[test]
    fn cold_expiry_and_frozen_thaw_integrate_anim_clock_piecewise() {
        // 9 Cold stacks applied at t = 0 expire at t = 6.0 (0.10x animSpeed on [0, 6], 1.0x on [6, 10]).
        let mut db = DebuffState::default();
        for _ in 0..9 {
            assert!(db.apply_cold_proc(0.0, 1.0, false, None, false));
        }
        db.prune(10.0, 1.0);
        let expected = 6.0 * 0.10 + 4.0 * 1.0;
        assert!(
            (db.anim_time(10.0) - expected).abs() < 1e-6,
            "piecewise Cold expiry must yield {expected}, got {}",
            db.anim_time(10.0)
        );

        // 10th Cold stack freezes for 3.0 s (0.0x), thaws to 3 stacks (0.40x) for 6.0 s, then 1.0x.
        let mut frozen = DebuffState::default();
        for _ in 0..10 {
            assert!(frozen.apply_cold_proc(0.0, 1.0, false, None, false));
        }
        frozen.prune(11.0, 1.0);
        let expected_thaw = 3.0 * 0.0 + 6.0 * 0.40 + 2.0 * 1.0;
        assert!(
            (frozen.anim_time(11.0) - expected_thaw).abs() < 1e-6,
            "Frozen thaw + 3-stack reset must yield {expected_thaw}, got {}",
            frozen.anim_time(11.0)
        );
    }

    #[test]
    fn repeated_knockdown_blocked_while_active_and_capped_by_10s_failsafe() {
        let mut db = DebuffState::default();
        // Grineer rig (pose_idx = Some(0)): Fall 1.50 s, Prone 2.00 s, GetUp 2.667 s (total 6.167 s).
        db.apply_knockdown(0.0, Some(0), 1.0);
        // KnockdownHandlerEx blocks repeat knockdown while PM_KNOCKDOWN is active.
        db.apply_knockdown(2.5, Some(0), 1.0);
        assert!(
            db.knockdown.unwrap() < 6.20,
            "repeat knockdown while PM_KNOCKDOWN is active must not extend duration: {:?}",
            db.knockdown
        );
        assert_eq!(db.live_unfrozen_pose(6.5), 0);

        // Under 90% Cold slow (0.10x animSpeed), Knockdown would take 61.67 s but wall-clock
        // ActiveFailsafeTime = 10.0 s forces EndInjury at t = 10.0 s.
        let mut cold_kd = DebuffState::default();
        for _ in 0..9 {
            assert!(cold_kd.apply_cold_proc(0.0, 10.0, false, None, false));
        }
        cold_kd.apply_knockdown(0.0, Some(0), 1.0);
        assert!((cold_kd.knockdown.unwrap() - 10.0).abs() < 1e-6);
        assert_ne!(cold_kd.live_unfrozen_pose(9.5), 0);
        assert_eq!(cold_kd.live_unfrozen_pose(10.05), 0);
    }

    #[test]
    fn multiplicative_anim_speed_preemption_cooldown_and_sleep_wakeup_hold() {
        // 1. Multiplicative animSpeed across Cold tiers and ability slow_fields (no floor clamp).
        let mut norm = DebuffState::default();
        for _ in 0..9 {
            assert!(norm.apply_cold_proc(0.0, 1.0, false, None, false));
        }
        assert!((norm.anim_speed(1.0) - 0.10).abs() < 1e-6);
        norm.slow_fields.push((Seat::EXTERNAL, 0, 10.0, 0.05)); // 95% slow (Gloom)
        assert!((norm.anim_speed(1.0) - 0.005).abs() < 1e-6);
        norm.slow_fields.push((Seat::EXTERNAL, 1, 10.0, 0.25)); // 75% slow (Molecular Prime)
        assert!((norm.anim_speed(1.0) - 0.00125).abs() < 1e-6);

        let mut legacyte = DebuffState {
            cold_slow_base: 0.20,
            ..Default::default()
        };
        for _ in 0..4 {
            assert!(legacyte.apply_cold_proc(0.0, 1.0, false, None, true));
        }
        assert!((legacyte.anim_speed(1.0) - 0.65).abs() < 1e-6);

        // 2. Cooldown lockout + PM_BLOCKING_ANIM + BigStagger preempting Stagger + Knockdown preempting BigStagger.
        let mut cc = DebuffState::default();
        assert!(cc.apply_stagger_checked(0.0, false, 0, Some(0), [1.5, 2.0], 0.5));
        assert!(!cc.apply_stagger_checked(0.5, false, 0, Some(0), [1.5, 2.0], 0.5));
        assert!(!cc.apply_stagger_checked(1.2, true, 0, Some(0), [1.5, 2.0], 0.5)); // locked by 1.75 s cooldown
        // After cooldown expires, BigStagger preempts active Stagger.
        let mut pre = DebuffState::default();
        assert!(pre.apply_stagger_checked(0.0, false, 0, Some(0), [0.0, 0.0], 0.0));
        assert!(!pre.apply_stagger_checked(0.2, false, 0, Some(0), [0.0, 0.0], 0.0));
        assert!(pre.apply_stagger_checked(0.2, true, 0, Some(0), [0.0, 0.0], 0.0));
        assert!((24..=31).contains(&pre.live_unfrozen_pose(0.3)));
        // Knockdown preempts BigStagger.
        pre.apply_knockdown(0.4, Some(0), 1.0);
        assert!((48..=55).contains(&pre.live_unfrozen_pose(0.5)));

        // 3. FrozenSolid blocks Knockdown, but DefaultRagdollEvaluator allows Ragdoll while frozen.
        let mut fr = DebuffState::default();
        for _ in 0..10 {
            assert!(fr.apply_cold_proc(0.0, 1.0, false, None, false));
        }
        fr.apply_knockdown(0.5, Some(0), 1.0);
        assert!(fr.knockdown.is_none());
        fr.apply_ragdoll(0.5, 0.6, Some(0), 1.0);
        assert!(fr.ragdoll_until > 0.5);

        // 4. Sleep wakes once HP drops to <= 50% threshold (including from DoTs).
        let mut sl = DebuffState {
            sleep_until: 10.0,
            sleep_wake_health: Some(500.0),
            ..Default::default()
        };
        sl.note_sleep_damage(200.0, 800.0, 1.0);
        assert!(sl.sleep_until > 1.0);
        sl.note_sleep_damage(350.0, 450.0, 2.0);
        assert!(sl.sleep_until <= 2.0);
    }
}
