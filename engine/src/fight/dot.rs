use super::*;

pub(super) const DEPTH_NON_WEAPON: u32 = u32::MAX;

/// A status tick's own landing, separate from its applying hit's seed (M100).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ProcLanding {
    pub(super) factor: f64,
    pub(super) head: bool,
    pub(super) weak_point: bool,
}

#[wfsim_gas_macro::metered]
impl Default for ProcLanding {
    fn default() -> Self {
        Self { factor: 1.0, head: false, weak_point: false }
    }
}

#[wfsim_gas_macro::metered]
impl ProcLanding {
    pub(super) fn at(factor: f64, part: &BodyPart) -> Self {
        Self { factor, head: part.is_head, weak_point: part.is_weak_point }
    }
}

/// A live DoT instance retaining the applying hit's seed and coefficient.
/// Bleed (Cinematic ticks) ignores armor;
/// elemental DoTs (Toxin/Electricity/Gas, Disrupt's break-proc Tesla) take
/// live armor mitigation. `dtype` is the STATUS type (for CO counting).
///
/// COPY, because an AREA proc hands the same tick to every body near the one it
/// landed on — a gas cloud is ONE entity and its neighbours take its number.
#[derive(Debug, Clone, Copy)]
pub(super) struct Dot {
    pub(super) vip_slot: u32,
    pub(super) expiry: f64,
    /// WHO APPLIED IT. A status pile is the BODY's and its ticks pay out long
    /// after the shot that seeded them, so without this the damage is credited
    /// to whoever is firing WHEN IT TICKS — which with one seat is always
    /// right and with two is a coin toss. `cause` names the shot for a reader;
    /// this names the seat for the ledger, and it is there in every run rather
    /// than only the ones being recorded.
    pub(super) owner: Seat,
    pub(super) native_part: Option<crate::model::HitPart>,
    /// Index into delayed_groups for Slash/Toxin, native_groups for radial statuses.
    pub(super) native_group: Option<std::num::NonZeroU16>,
    pub(super) next_tick: f64,
    pub(super) ticks_left: u32,
    /// WHICH SHOT SEEDED THIS, by combat-record event id (`record::Event::id`).
    ///
    /// A bleed that settles four seconds after the round that applied it is the
    /// one damage in this engine whose origin nothing could name: by the time
    /// it pays, the shot is long gone. Carrying the id is what lets a reader
    /// ask what a trigger pull was ACTUALLY worth — its pellets, its explosion
    /// AND the burns it left — which is a number no aggregate here can produce.
    ///
    /// `u32::MAX` is "nobody recorded it", which is every run that is not being
    /// read and every DoT applied before recording began.
    pub(super) cause: u32,
    /// THE INSTANCE'S OWN HALF of the tick — coefficient, ModifiedBase, status
    /// damage, and the crit and body part of the hit that applied it. Frozen,
    /// because those are facts about a hit that has already happened.
    ///
    /// The SOURCE's half is not here: see [`Dot::live`].
    pub(super) retained: crate::model::StoredStatusSeed,
    pub(super) proc_base: f64,
    /// This application's tick landing: 1.0 on a body, headshot brackets over
    /// a 1x base on a head. The pile keeps its latest one in `proc_landings`
    /// for the whole tick and accumulator; `retained` keeps the hit's part.
    /// MEASUREMENTS M100.
    pub(super) landing: ProcLanding,
    /// The MOD-side element bracket, `1 + Σ this element's bonuses` — frozen
    /// because mods do not change mid-fight, and carried rather than re-read
    /// because a transform weapon's ACTIVE form is not always the form that
    /// applied the status.
    pub(super) bracket: f64,
    /// Which DERIVATION STEP the faction bonus is re-applied at for this tick
    /// (2 for a status a hit applied). See `faction_at`.
    pub(super) depth: u32,
    /// WHAT THE ACCUMULATOR'S INITIAL `1` IS WORTH here — `C x` the multipliers
    /// that are NOT re-read live, and 0.0 for a tick the rule does not cover.
    /// See [`Dot::accumulator_unit`].
    pub(super) unit: f64,
    pub(super) dtype: DamageType,
    pub(super) ignores_armor: bool,
    /// Retained input provenance, as an index into the record's seeds
    /// ([`crate::record::Record::seed`]); `u32::MAX` when nothing records.
    pub(super) seed: u32,
}

/// WHAT THE SOURCE HOLDS FOR ONE TYPE AT ONE INSTANT — the element bracket's
/// live share and the faction bracket, the two factors a DoT re-reads. Equal
/// for every stack of that type at that instant, so a consolidated tick reads
/// them once: each read locks the cast plan and walks the ability list.
pub(super) struct Source {
    pub(super) element: f64,
    pub(super) faction: f64,
}

#[wfsim_gas_macro::metered]
impl Source {
    pub(super) fn at(params: &FightParams, dtype: DamageType, now: f64, w: &CardWindows) -> Self {
        Source { element: params.element_at(dtype, now, w), faction: params.faction_at_time(now) }
    }

    pub(super) fn at_for(
        params: &FightParams,
        foe: &crate::target::Foe,
        dtype: DamageType,
        now: f64,
        w: &CardWindows,
    ) -> Self {
        Source {
            element: params.element_at(dtype, now, w),
            faction: params.faction_at_time_for(now, foe),
        }
    }
}

#[wfsim_gas_macro::metered]
impl Dot {
    pub(super) fn snapshot_damage(&self) -> f64 { self.retained.snapshot_damage() }

    /// WHAT THIS TICK IS WORTH RIGHT NOW.
    ///
    /// A DoT TRACKS ITS SOURCE: a buff the shooter gains while it is burning
    /// strengthens it immediately, measured on an elemental bonus (Lavos) and
    /// on a faction bonus. It leaves the INSTANCE's own facts alone — the crit
    /// and the body part belong to a hit that is over, and no later buff can
    /// change where a bullet landed.
    ///
    /// WHICH FACTORS: the element and faction brackets are re-read, the FINAL
    /// multiplier is not, and Eclipse draws that line. Both are abilities with
    /// a duration, so it is about the BRACKET rather than where the buff came
    /// from — the same split the wiki states for another reason: *"Unlike
    /// faction damage, which double dips for status effects, the one from
    /// Eclipse is applied once."* Eclipse lives in `frozen`, applied once at
    /// the moment the proc landed.
    ///
    /// `s` is the source read at the tick ([`Source::at`]) — once for every
    /// stack of one type at one instant, not once per stack.
    pub(super) fn live(&self, s: &Source) -> f64 {
        if self.depth == DEPTH_NON_WEAPON {
            return self.snapshot_damage() * self.bracket;
        }
        self.snapshot_damage() * (self.bracket + s.element) * faction_at(s.faction, self.depth)
    }

    /// **THE ACCUMULATOR STARTS AT 1, NOT AT 0** (wiki `Damage/Calculation`
    /// §Damage Over Time): *"the temporary damage accumulator for each tick
    /// group starts at 1 rather than 0"*, giving
    ///
    /// ```text
    /// Unrounded Tick Damage = (Σ Sᵢ + 1) × C × M
    /// ```
    ///
    /// `Sᵢ` each stored seed, `C` 0.5 (Heat, Electricity, Toxin, Gas) or 0.35
    /// (Slash), `M` the elemental, faction and status-damage bonuses. So the `1`
    /// is worth `C × M` — this method — rather than a flat +1 of damage.
    ///
    /// IT IS PER TICK GROUP, ONCE: *"If several seeds are consolidated into a
    /// single tick … its initial value of 1 is included only once."* Heat,
    /// Electricity and Gas consolidate; Slash and Toxin group by bucket and source.
    /// ONLY ONE FACTION LAYER, since the seed already holds the hit's own, so a
    /// payload at `depth` puts `depth − 1` in the seed and one here. M56.
    pub(super) fn accumulator_unit(&self, s: &Source) -> f64 {
        if self.unit == 0.0 {
            return 0.0;
        }
        if self.depth == DEPTH_NON_WEAPON {
            return self.unit * self.bracket;
        }
        self.unit * (self.bracket + s.element) * s.faction
    }

    /// THE MULTIPLIERS OVER EACH HALF, for the ledger and nothing else:
    /// `(over the seeds, over the accumulator)`. They differ in one place and
    /// that is the point of drawing them — the seed carries the payload's own
    /// faction depth and the accumulator carries one layer, so one tick holds
    /// x2.4025 and x1.55 side by side.
    pub(super) fn explain(
        &self,
        params: &FightParams,
        now: f64,
        w: &CardWindows,
    ) -> (Vec<crate::record::Scale>, Vec<crate::record::Scale>) {
        use crate::record::{Factor, Scale};
        if self.depth == DEPTH_NON_WEAPON {
            let v = vec![Scale { factor: Factor::ElementBracket, value: self.bracket }];
            return (v.clone(), v);
        }
        let elem = self.bracket + params.element_at(self.dtype, now, w);
        let f = params.faction_bracket_at(now);
        let m = params.foe.faction_bracket_multiplier;
        let at = |depth: u32| {
            vec![
                Scale { factor: Factor::ElementBracket, value: elem },
                Scale { factor: Factor::Faction, value: faction_at(f, depth) },
                Scale { factor: Factor::TargetMultiplier, value: faction_at(m, depth) },
            ]
        };
        (at(self.depth), at(DEPTH_HIT))
    }
    /// ONE STACK'S SEED AS THE LEDGER DRAWS IT: the hit's modified base and
    /// every multiplier over it, from the seed the record kept at the proc —
    /// or the frozen number alone where it kept none, never a product that
    /// does not reach `amount`. `over` is what the tick re-read live
    /// ([`Dot::explain`]); `landing` is drawn when the tick took it.
    pub(super) fn seed_part(
        &self,
        rec: &crate::record::Record,
        amount: f64,
        over: Vec<crate::record::Scale>,
        landing: bool,
    ) -> crate::record::Part {
        use crate::record::{Factor, Part, Scale};
        let mut tail = drop_ones(over);
        if landing && (self.landing.factor - 1.0).abs() > 1e-12 {
            tail.push(Scale { factor: Factor::TickLanding, value: self.landing.factor });
        }
        let kept = rec.seed_at(self.seed)
            .filter(|s| (s.value() - self.snapshot_damage()).abs() <= 1e-9 * self.snapshot_damage().abs().max(1.0));
        match kept {
            Some(s) => Part {
                factor: Factor::StatusSeeds,
                amount,
                head: s.base,
                head_factor: Some(Factor::ModifiedBase),
                of: s.scales().into_iter().chain(tail).collect(),
            },
            None => Part { factor: Factor::StatusSeeds, amount, head: self.snapshot_damage(), head_factor: None, of: tail },
        }
    }

    /// THE ACCUMULATOR'S PART — the tick group's own `1`, worth `unit`.
    pub(super) fn accumulator_part(
        &self,
        amount: f64,
        over: Vec<crate::record::Scale>,
        landing: bool,
    ) -> crate::record::Part {
        use crate::record::{Factor, Part, Scale};
        let mut of = drop_ones(over);
        if landing && (self.landing.factor - 1.0).abs() > 1e-12 {
            of.push(Scale { factor: Factor::TickLanding, value: self.landing.factor });
        }
        Part { factor: Factor::StatusAccumulator, amount, head: self.unit, head_factor: None, of }
    }
}

/// Source multipliers for a Heat record. Capped handlers retain one origin per hit.
#[derive(Clone, Copy)]
pub(super) struct HeatOrigin {
    pub(super) source: Option<HeatSource>,
    pub(super) proc_base: f64,
    /// The mod-side element bracket, as [`Dot::bracket`].
    pub(super) bracket: f64,
    /// The faction derivation step, as [`Dot::depth`].
    pub(super) depth: u32,
    /// What the accumulator's initial `1` is worth, as
    /// [`Dot::accumulator_unit`].
    pub(super) unit: f64,
}

#[derive(Clone, Copy)]
pub(super) struct HeatSource {
    pub(super) group: crate::rules::status::radial::GroupKey,
    pub(super) owner: Seat,
    pub(super) panel: usize,
    pub(super) faction: f64,
    pub(super) first_delay: f64,
}

#[derive(Clone, Copy)]
pub(super) struct HeatContribution {
    pub(super) origin: HeatOrigin,
    pub(super) next_tick: f64,
    pub(super) value: f64,
    pub(super) proc_base: f64,
    pub(super) expiry: f64,
}

pub(super) struct HeatEntity {
    pub(super) proc_base: f64,
    pub(super) born: f64,
    pub(super) expiry: f64,
    pub(super) next_tick: f64,
    /// Current consolidated tick value (sum of the live contributions).
    pub(super) value: f64,
    /// THE MOD-SIDE ELEMENT BRACKET these contributions were frozen WITHOUT.
    /// Heat is one entity per target with one clock, so it carries one — taken
    /// from the first proc, which on every build in this roster is the only
    /// answer there is (one form, one set of mods).
    pub(super) bracket: f64,
    /// The faction derivation step, as [`Dot::depth`].
    pub(super) depth: u32,
    /// What the accumulator's initial `1` is worth for this entity, set by the
    /// FIRST proc for the same reason `bracket` is. Heat is the archetype of a
    /// consolidated tick group, so it is counted ONCE however many stacks fold
    /// into `value` — see [`Dot::accumulator_unit`].
    pub(super) unit: f64,
    /// Individual contributions, oldest first — only tracked when a per-unit
    /// stack cap applies, so a capped Heat can drop its OLDEST contribution
    /// (FIFO) when a new proc lands, exactly like every other capped status.
    /// Empty when uncapped (contributions just fold into `value`).
    pub(super) recent: Vec<HeatContribution>,
    /// HOW MANY PROCS ARE IN `value`, which is the number a reader wants and
    /// the one thing an accumulator has no other way to report.
    ///
    /// Heat is the only status DoT that CONSOLIDATES: every proc folds into one
    /// entity whose tick grows linearly and whose single clock is refreshed
    /// (data/debuffs/ignite.yaml, `dot_model: singleton_accumulator`). The
    /// damage is right either way; without this the debuff table can only say
    /// `heat.is_some()` — 0 or 1 — so a player watching a ten-stack burn is
    /// told it is one stack, with no way to see the ramp that is most of what
    /// Heat does.
    ///
    /// UNCAPPED, because the spec says so: `max_stacks: null`, *"indefinite
    /// ramp while kept refreshed"*. Under a per-unit cap it holds at the cap,
    /// since the oldest contribution is dropped as the new one lands.
    pub(super) stacks: u32,
}

#[wfsim_gas_macro::metered]
impl HeatEntity {
    pub(super) fn due_source(&self, now: f64) -> Option<(HeatSource, HeatOrigin)> {
        self.recent.iter()
            .filter(|entry| entry.next_tick <= now)
            .filter_map(|entry| entry.origin.source.map(|source| (source, entry.origin)))
            .min_by_key(|(source, _)| source.group)
    }
}

#[wfsim_gas_macro::metered]
impl HeatSource {
    pub(super) fn live(self, p: &FightParams, foe: &Foe, now: f64, w: &CardWindows) -> (f64, f64) {
        if self.panel == p as *const FightParams as usize {
            (p.element_at(DamageType::Heat, now, w), p.faction_at_time_for(now, foe))
        } else if let Some(source) = p.also_acting.iter().find(|s| self.panel == *s as *const FightParams as usize) {
            (source.scheduled_element_at(DamageType::Heat, now), source.faction_at_time_for(now, foe))
        } else {
            (0., self.faction)
        }
    }
}

/// A Blast (Detonate) stack: the fuse fires a single-target hit; the 10th
/// stack detonates everything early. The radial is ignored — single-target
/// sim, and the host is excluded from the radial anyway.
pub(super) struct BlastStack {
    pub(super) form: crate::model::FormKind,
    pub(super) owner: Seat,
    pub(super) proc_base: f64,
    /// Only primary-fire Blast hits feed a weighted gauge; death bursts never do.
    pub(super) charges_gauge: bool,
    pub(super) fuse: f64,
    pub(super) value: f64,
    /// The applying weapon's [`InstanceScale::xh_bracket`], carried so that the
    /// EXTRA HIT this detonation triggers can be scaled by an elemental bracket
    /// the detonation itself never gets. The one thing a Blast stack has to
    /// remember about the gun that made it.
    pub(super) xh_bracket: f64,
    /// What `value` was made of — see [`Dot::seed`].
    pub(super) seed: u32,
}

/// A `x1` changes nothing, and a ledger that prints one is noise.
#[wfsim_gas_macro::metered]
pub(super) fn drop_ones(v: Vec<crate::record::Scale>) -> Vec<crate::record::Scale> {
    v.into_iter().filter(|g| (g.value - 1.0).abs() > 1e-12).collect()
}

#[wfsim_gas_macro::metered]
impl BlastStack {
    /// THE STACK'S ONE PART — the hit's modified base and every multiplier
    /// over it, faction frozen in; the value alone where no seed was kept.
    pub(super) fn seed_part(&self, rec: &crate::record::Record) -> crate::record::Part {
        use crate::record::{Factor, Part};
        let kept = rec.seed_at(self.seed)
            .filter(|s| (s.value() - self.value).abs() <= 1e-9 * self.value.abs().max(1.0));
        match kept {
            Some(s) => Part { factor: Factor::StatusSeeds, amount: self.value, head: s.base,
                head_factor: Some(Factor::ModifiedBase), of: s.scales() },
            None => Part { factor: Factor::StatusSeeds, amount: self.value, head: self.value,
                head_factor: None, of: Vec::new() },
        }
    }
}

/// AN INSTANT AREA HIT queued on one body and paid out to its neighbours.
///
/// Two mechanisms produce these and they are not the same shape, which is why
/// this is a struct and not the `(damage, radius)` pair it was: a Blast
/// detonation reaches everyone inside its sphere for the same number, while
/// Acid Shells' corpse explosion has "linear damage falloff from 100% to 0%
/// from the central enemy" and carries two damage types at once.
#[derive(Debug, Clone, Copy)]
pub(super) struct AreaHit {
    pub(super) at: f64,
    pub(super) blast_and_stagger: bool,
    /// WHOSE CLOUD OR ARC IT IS. It is left by a proc and pays out to whoever
    /// stands near the body, so it carries its applier for the same reason a
    /// DoT does — by the time it lands, the shot is long gone.
    pub(super) owner: Seat,
    pub(super) damage: f64,
    pub(super) radius_m: f64,
    /// What it is made of — Blast for a detonation, and Acid Shells' own
    /// Corrosive/Blast split for the augment.
    pub(super) shares: TypeShares,
    /// Does the share fall off with distance? A Blast detonation does not; the
    /// corpse explosion falls linearly to nothing at the rim.
    pub(super) linear_falloff: bool,
    /// Non-zero for Blast 10-stack / on-death radial detonations: carries the
    /// triggering weapon's elemental bracket so Xata's Whisper fires on each
    /// surviving neighbor inside the 5 m detonation sphere.
    pub(super) blast_xh_bracket: f64,
    /// True for Acid Shells corpse explosions (which scale by Faction `F^1` and
    /// trigger all active Extra Hits, whose status kills do not retrigger the
    /// corpse explosion).
    pub(super) corpse_explosion: bool,
    pub(super) origin_offset: crate::rules::geometry::Vec3,
}

/// ONE HOST-EMITTED RADIAL STATUS PULSE (Electricity 3 m arc or Gas 3.3–6.0 m cloud tick).
///
/// Emitted by the host when its consolidated Electricity or Gas tick fires, rather
/// than copying full multi-tick DoTs into neighbours at proc time:
/// - When an Electricity host dies, its DoTs are cleared so neighbours immediately
///   stop taking arc ticks;
/// - When a Gas host dies, its lingering Gas cloud stays at the host's position
///   and continues emitting pulses until expiry;
/// - Neighbours never gain phantom status bits in `live_dot_types` or suffer
///   cross-cloud stack cap evictions.
#[derive(Debug, Clone, Copy)]
pub(super) struct RadialTick {
    pub(super) owner: Seat,
    pub(super) dtype: DamageType,
    pub(super) at: f64,
    /// Pre-recipient-faction, pre-landing tick damage; each neighbour multiplies
    /// by its own live faction factor and resolved body-part landing.
    pub(super) base_damage: f64,
    pub(super) radius_m: f64,
    /// Merged host origin part (`0 = TORSO`, `1 = HEAD`, `6 = ANY_PART`).
    pub(super) origin_part: u8,
    /// Headshot multiplier bracket `(1 + hb) * (1 + hi)` for neighbours whose
    /// nearest hit proxy is a head/weakpoint.
    pub(super) head_landing: f64,
    pub(super) cause: u32,
    /// True when every contributing DoT stack on the host came solely from an
    /// Acid Shells Extra Hit, so neighbour kills from this pulse do not
    /// recursively trigger another Acid Shells corpse explosion.
    pub(super) no_corpse_explosion: bool,
    pub(super) non_weapon: bool,
    pub(super) origin_offset: Option<crate::rules::geometry::Vec3>,
    /// Live host generation that already received this tick directly; `None` for
    /// dead-host corpse clouds so respawned bodies in the same slot take damage.
    pub(super) host_generation: Option<u32>,
}
