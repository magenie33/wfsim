// SPDX-License-Identifier: AGPL-3.0-or-later
//! A SHOT IN THE AIR — what a trigger pull resolved, held until it arrives.
//!
//! The pull and the hit are two moments. The pull spends the round, rolls the
//! shot's numbers and sets the clock to the next pull; the HIT is everything
//! that keys off contact — damage, procs, on-hit and on-kill buffs, the spread
//! to the bodies around it. Immediate contact lands inside its own turn;
//! projectile flight and timed melee animation contacts become a [`Landing`]
//! the scheduler settles at its own time (docs/MECHANICS.md §"Projectile
//! flight").

use super::*;

/// EVERYTHING THE HIT NEEDS that the pull decided, owned so it can outlive the
/// turn that fired it. The rest — the build, the bodies, the live buffs — is
/// read when it lands, which is when the game reads it.
#[derive(Clone)]
pub(super) struct Landing {
    pub(super) marked_body: Option<(usize, u32)>,
    /// Shared by all impacts from this pull, even without a combat record.
    pub(super) shot_seq: u32,
    pub(super) magazine: u32,
    pub(super) sampled_sweep: Option<Box<crate::scene::Melee3dOutcome>>,
    pub(super) falloff_scale: f64,
    pub(super) spread: Option<crate::model::Spread>,
    /// The collision already settled; only its delayed explosion remains.
    pub(super) radial_only: bool,
    pub(super) pellet_aims: Vec<RoundAim>,
    /// WHEN IT ARRIVES.
    pub(super) t: f64,
    /// THE FORM THAT FIRED IT. A transform while it flies does not turn a base
    /// form round into an Incarnon one.
    pub(super) base_form: bool,
    pub(super) special_heavy: bool,
    pub(super) profile: Option<String>,
    pub(super) combo_spent_at_release: bool,
    /// The record's id for the pull, so what it deals points back at it.
    pub(super) shot: Option<u32>,
    pub(super) flash: bool,
    pub(super) qvec: DamageVector,
    /// Raw composition travels with the projectile alongside its damage snap.
    pub(super) direct_pre_snap: DamageVector,
    pub(super) modded_base: f64,
    pub(super) co_base: crate::model::CoBase,
    pub(super) combo_now: f64,
    pub(super) combo_multiplier: f64,
    pub(super) swing: Option<crate::model::ComboHit>,
    pub(super) swing_mult: f64,
    pub(super) throw_factor: f64,
    pub(super) swing_forced_types: Vec<DamageType>,
    pub(super) swing_forced_independent: Vec<&'static str>,
    pub(super) tennokai: bool,
    pub(super) tennokai_heavy: bool,
    pub(super) tennokai_chained: bool,
    pub(super) tennokai_kill_mark: u32,
    /// Is this throw detonated where it arrives — see `MeleeState::detonating`.
    pub(super) detonates: bool,
    pub(super) recalls: bool,
    pub(super) melee_struck: Vec<usize>,
    /// THE PUNCH THROUGH A LIVE GRANT GAVE THE ROUND AS IT LEFT THE MUZZLE
    /// (Ripper Rounds' kill window): a property of the projectile, so a kill
    /// that lands while it flies does not lengthen it.
    pub(super) pierce_live_m: f64,
    pub(super) flight_speed_multiplier: f64,
    pub(super) frenzy_down: bool,
    pub(super) piled_element_count: u32,
    pub(super) crit_chance_relative: f64,
    pub(super) flat_crit: f64,
    pub(super) cc_mult: f64,
    pub(super) sc_mult: f64,
    pub(super) sc_arc_shot: f64,
    pub(super) weakpoint_cd: f64,
    pub(super) weakpoint_sc: f64,
    pub(super) power_shot_crit_damage: f64,
    pub(super) bd_reload_add: f64,
    pub(super) bd_eximus_add: f64,
    pub(super) dt_mult: f64,
    pub(super) ms_damage: f64,
    pub(super) live_rate: f64,
    pub(super) beam_ramp: f64,
    pub(super) next_shot_bonus: f64,
    pub(super) n_pellets: u32,
    pub(super) beam_merge: f64,
    pub(super) blob_stacks: u32,
    pub(super) link_cap: u32,
    /// Which of the `n_pellets` instances ride the round before them.
    pub(super) rounds: super::resolve::Rounds,
    pub(super) shot_head_landing: f64,
    /// The run's counters as the hit begins — the marks the gauge and the
    /// next-shot bonus measure THIS shot's weak points against.
    pub(super) pellets_before: u32,
    pub(super) headshots_before: u32,
    /// See `after_the_landing`.
    pub(super) burst_completed: Option<bool>,
    /// THE FIRST ROUND OF ITS BURST (every round of a weapon that has none).
    /// A burst is one round as far as a kill goes (M119: a Burston's three
    /// take three rounds of ammunition and do not reach the body behind the one
    /// the first killed), so `Body::fallen` lasts the burst.
    pub(super) burst_starts: bool,
    pub(super) fired_form: crate::model::FormKind,
    pub(super) pellet_spool_sc_scale: f64,
    pub(super) passthrough_crit_damage_multiplier: f64,
    pub(super) spend_this_shot: f64,
    pub(super) orb_pos: super::interactive_orbs::OrbCentre,
}

#[wfsim_gas_macro::metered]
impl Landing {
    /// The panel of the form that fired it — `run_once_traced`'s own rule.
    pub(super) fn active<'p>(&self, params: &'p FightParams) -> &'p FightParams {
        let active = match &params.cycle {
            Some(cy) if self.base_form => &cy.base_form,
            _ => params,
        };
        let active = if self.special_heavy { active.melee_heavy.as_deref().expect("ranged heavy needs its profile") }
        else { active };
        self.profile.as_ref().map_or(active, |id| active.melee_profiles.get(id).expect("melee event needs its attack profile"))
    }

    pub(super) fn params_for<'a>(
        &self,
        params: &'a FightParams,
        other: &Option<super::open::OtherMode<'a>>,
    ) -> &'a FightParams {
        match other {
            Some(o) if params.form != self.fired_form && o.params.form == self.fired_form => {
                o.params
            }
            _ => params,
        }
    }

    pub(super) fn mode_for<'a, 'b>(
        &self,
        params: &'a FightParams,
        fixed: &'b super::open::Fixed<'a>,
        other: &'b Option<super::open::OtherMode<'a>>,
    ) -> (&'a FightParams, &'b super::open::Fixed<'a>) {
        match other {
            Some(o) if params.form != self.fired_form && o.params.form == self.fired_form => {
                (o.params, &o.fixed)
            }
            _ => (params, fixed),
        }
    }
}

#[wfsim_gas_macro::metered]
fn additional_projectile_damage(projectile: &FightParams, landing: &Landing) -> DamageVector {
    if let Some(index) = landing.piled_element_count.checked_sub(1) {
        if let Some(pile) = &projectile.per_hit_element {
            return pile.damage[index as usize];
        }
    }
    if let Some(resting) = projectile.resting.as_ref().filter(|_| landing.frenzy_down) {
        return resting.damage;
    }
    projectile.damage
}

/// THE EARLIEST SHOT STILL IN THE AIR that arrives inside the engagement and no
/// later than `by` — a seat's next turn, which a landing at the same instant
/// precedes. Ties go to the lower seat, then to the earlier pull.
#[wfsim_gas_macro::metered]
pub(super) fn next_landing(seats: &[Combatant], by: Option<f64>, end: f64) -> Option<(usize, usize)> {
    let mut best = None;
    let mut best_t = None;
    for (si, c) in seats.iter().enumerate() {
        if let Some((k, t)) = c.in_flight.peek_best(by, end, best_t) {
            best = Some((si, k));
            best_t = Some(t);
        }
    }
    best
}

/// THE WORLD A HIT LANDS IN — the fight's shared state, which a turn borrows
/// beside the acting combatant.
pub(super) struct Ground<'w> {
    pub(super) r: &'w mut RunResult,
    pub(super) rec: &'w mut crate::record::Record,
    pub(super) rng: &'w mut Rng,
    pub(super) bodies: &'w mut [Body],
    pub(super) entities: &'w mut Vec<Entity>,
    pub(super) body_at: &'w [crate::rules::space::Vec2],
    pub(super) bounce_bodies: &'w [crate::rules::space::Vec2],
    pub(super) area_procs: &'w mut AreaProcs,
}

type CachedChainPair<'a> = (&'a [crate::rules::chain::Instance], &'a [crate::rules::chain::Instance]);

/// SETTLE ONE ARRIVAL: every pellet, what they spread, and what the hit
/// owes afterwards. Returns the clock, which a transform the gauge fills here
/// moves on.
#[inline]
#[wfsim_gas_macro::metered]
pub(super) fn land_the_shot(
    l: &Landing,
    arrival: Option<&spatial::SpatialArrival>,
    me: &mut Combatant,
    g: &mut Ground,
) -> f64 {
    let t = arrival.map_or(l.t, |a| a.t);
    let spatial = arrival.map(|a| &a.spatial);
    let radial_only = arrival.map_or(l.radial_only, |a| a.radial_only);
    let n_pellets = spatial.map_or(l.n_pellets, |s| u32::from(!s.miss));
    let first = spatial.is_none_or(|s| s.first);
    let finalizes = spatial.is_none_or(|s| s.last);
    let pellets_before = if spatial.is_some() { g.r.pellets } else { l.pellets_before };
    let headshots_before = if spatial.is_some() { g.r.weakpoint_hits + g.r.headshots_on_others } else { l.headshots_before };
    let (firing_params, firing_fixed) = l.mode_for(me.params, &me.fixed, &me.other);
    let active = l.active(firing_params);
    let melee_before = g.r.sources.direct + g.r.sources.radial;
    let dt_mult = arrival.map_or(l.dt_mult, |a| {
        a.combo_factor(
            active,
            &mut me.double_tap,
            firing_params.cycle.is_some() && me.incarnon.in_base_form != l.base_form,
        )
    });
    let kills_before = g.r.kills;
    let landed_before = g.r.hits;
    let rifle_heads_before = g.r.headshots + g.r.headshots_on_others;
    let paired = active.bespoke.as_deref().filter(|b| b.paired_charge_cap > 0);
    if paired.is_some_and(|b| b.melee_precision_bonus > 0.) && me.bespoke.precision_swing != Some(l.t) {
        me.bespoke.precision_live = me.bespoke.precision > 0;
    }
    // …AND WHO IS ON THE LINE IS THE FIRING FORM'S ANSWER TOO: a form's punch
    // through is its own (`open`). A live grant's metres walk the line again
    // for this shot; with none, the engagement's list stands.
    let struck_live: Vec<usize>;
    let (struck, cached_chains): (&[usize], Option<CachedChainPair<'_>>) = match &firing_fixed.base_struck {
        _ if l.pierce_live_m > 0.0 || l.special_heavy || l.profile.is_some() => {
            struck_live = active.struck_bodies_with(l.pierce_live_m);
            (&struck_live, None)
        }
        Some(b) if l.base_form => (
            b,
            match (&firing_fixed.base_chain_multishot, &firing_fixed.base_chain_splash) {
                (Some(ms), Some(sp)) => Some((ms.as_slice(), sp.as_slice())),
                _ => None,
            },
        ),
        _ => (
            &firing_fixed.struck,
            if firing_fixed.chain_layout.is_some() {
                Some((firing_fixed.chain_multishot.as_slice(), firing_fixed.chain_splash.as_slice()))
            } else {
                None
            },
        ),
    };
    // The per-projectile vectors belong to the form that fired. A cycle whose
    // base form has them and whose Incarnon form does not reads an empty slice.
    let (variants, variant_rad): (&[_], &[_]) = if l.base_form && firing_params.cycle.is_some() {
        (&firing_fixed.base_variants, &firing_fixed.base_variant_rad)
    } else {
        (&firing_fixed.main_variants, &firing_fixed.main_variant_rad)
    };
    let d = &mut me.d;
    // A SHOT STARTS WITH EVERY BODY STANDING: a kill between shots — a cloud's
    // tick, an orb — is no part of this one (`Body::fallen`). A burst's later
    // rounds are the same shot.
    if l.burst_starts && first {
        for b in g.bodies.iter_mut() {
            b.fallen = false;
        }
        if !radial_only {
            me.bespoke.burst_rounds_fired = 0;
            me.bespoke.burst_all_hit = true;
            me.bespoke.burst_all_headshots = true;
        }
    }
    // ONE INSTANCE for a per-instance arcane cap: the whole pull, pellets and
    // radial included.
    if first { me.arc.next_instance(); }
    // Spatial contacts share the pull's landing even when arrival times differ.
    me.arc.packet_fire_rate = Some(l.live_rate);
    me.arc.packet_status_bonus = l.sc_arc_shot;
    me.arc.shot_key = l.t.to_bits().wrapping_add(1);
    // Secondary Encumber: at most ONE extra proc per instant — pellets of one
    // pull land simultaneously, so one roll per pull.
    // DID THIS SHOT HIT ANYTHING AT ALL — the question the SHOT COMBO COUNTER
    // asks, and it is the shot's rather than the pellet's.
    let mut landed_this_shot = false;
    let mut blob_contact = None;
    // THE SHOT'S FACTORS, filled by its first landing pellet — see
    // `SpreadStrike`. `None` when nothing landed, and then nothing spreads.
    let mut strike_spread: Option<SpreadStrike> = None;
    let (mut any_head, mut any_big) = (false, false);
    let mut beam_merge = arrival.and_then(|a| a.beam_merge).unwrap_or(l.beam_merge);
    let ramp_spec = active.beam_ramp.or_else(|| active.beam.and_then(|b| b.ramp));
    let per_target_ramp = active.continuous && ramp_spec.is_none_or(|r| r.per_target);
    let tick = 1.0 / l.live_rate.max(1e-9);
    let mut beam_ramp = l.beam_ramp;
    let radial_delay = if radial_only || spatial.is_some() {
        0.
    } else if let Some(rule) = active.bespoke.as_ref().and_then(|b| b.turret_disc) {
        carriers::lifetime(rule, l.spend_this_shot, active.flight_seconds(me.params.gap()) / l.flight_speed_multiplier)
    } else {
        active.radial.map_or(0., |rad| rad.contact_delay(&mut d.extra))
    };
    let mut direct_proc_draw = crate::rules::status::SceneProcDraw::new(&l.qvec);
    let mut pellet_aims = Vec::new();
    let melee_3d = if let Some(scene) = me.params.scene_3d.as_ref().filter(|_| spatial.is_none() && !radial_only) {
        let (posed, _) = super::displacement::posed_aimed(
            scene.clone(),
            g.bodies,
            t,
            (me.params.respawn_cooldown_seconds > 0.0).then_some(me.aimed_body),
            &mut me.bespoke.moved_scene,
            &mut me.aimed_scene_cache,
        );
        let decorated = me.shard_scene.as_mut().and_then(|cache| cache.for_shot(&posed, g.bodies, t));
        let scene = decorated.as_ref().unwrap_or(&posed);
        let eligible: Vec<bool> = g.bodies.iter().map(|b| b.state.phase == Phase::Physical).collect();
        let has_reaction = g.bodies.iter().any(|b| super::displacement::active_pose(b, t) != 0);
        let reaction_poses: Option<Vec<u8>> = has_reaction.then(|| {
            g.bodies
                .iter()
                .map(|b| super::displacement::active_pose(b, t))
                .collect()
        });
        if active.form.is_throw() || (active.thrown_bounce.is_some() && active.glaive_3d.is_some()) {
            let loc = me
                .melee
                .locomotion_3d
                .get_or_insert_with(|| scene.init_melee_locomotion());
            let gspec = active.glaive_3d.unwrap_or(crate::rules::geometry::GlaiveProj3d {
                blade_r: 0.4,
                sweep_r: 0.25,
                speed: active.projectile_speed_mps.unwrap_or(30.0) as f32,
                max_speed: active.projectile_speed_mps.unwrap_or(40.0) as f32,
                return_accel: 40.0,
                recall_seconds: 0.6,
                min_dist: active.range_m.min(30.0) as f32,
                bounces: active.thrown_bounce.map_or(3, |tb| tb.bounces),
                bounce_cone: 60.0,
                seek_cone: 45.0,
                seek_dist: 10.0,
                turn_speed: 360.0,
                avatar_punch_through: active.punch_through_m > 0.5,
                catch_r: 1.5,
                orvius: false,
            });
            let pierce_avatars = active.infinite_body_punch_through
                || (active.punch_through_m + l.pierce_live_m > 0.5
                    && active.thrown_bounce.is_none_or(|tb| tb.explosion_chance <= 0.0));
            let max_bounces = if l.detonates || l.recalls {
                0
            } else {
                active
                    .thrown_bounce
                    .map_or(gspec.bounces.saturating_sub(1), |tb| tb.bounces.saturating_sub(1))
            };
            let speed_multiplier = active
                .projectile_speed_mps
                .map_or(1.0, |v| v / f64::from(gspec.speed).max(1.0));
            let blast_r = if l.detonates {
                active.radial.map_or(0.0, |r| r.radius_m)
            } else {
                0.0
            };
            let head_weight: f64 = me.params.body_parts.iter().filter(|p| p.is_head).map(|p| p.aim_weight).sum();
            let all_weight: f64 = me.params.body_parts.iter().map(|p| p.aim_weight).sum();
            let head_aim = scene.weakpoint_aim.unwrap_or(head_weight / all_weight.max(1e-20)) >= 0.5;
            let (flight, best_blast, _) = scene.trace_thrown_glaive(
                gspec,
                speed_multiplier,
                max_bounces,
                pierce_avatars,
                blast_r,
                head_aim,
                loc.pos,
                &eligible,
            );
            let hits: Vec<crate::rules::geometry::MeleeSweepHit> = flight
                .impacts
                .iter()
                .enumerate()
                .map(|(ord, imp)| crate::rules::geometry::MeleeSweepHit {
                    body: imp.body,
                    proxy: imp.proxy,
                    part: imp.part,
                    point: imp.point,
                    distance: imp.travel,
                    time_norm: imp.seconds as f32,
                    step_order: ord as u32,
                })
                .collect();
            g.rec.trace_spatial(t, l.shot, 0, flight);
            if l.detonates && blast_r > 0.0 {
                let player_pos = loc.pos;
                if let Some(tiers) = active.radial_impulse.map(|c| c.self_tiers.as_ref()).filter(|t| !t.is_empty()) {
                    super::displacement::eval_player_self_stagger_parts(
                        &mut me.arc,
                        &mut me.bespoke,
                        d,
                        active,
                        player_pos,
                        best_blast,
                        blast_r,
                        tiers,
                        t,
                    );
                }
            }
            if hits.is_empty() && !l.detonates && g.rec.is_on() {
                g.rec.push(
                    t,
                    None,
                    crate::record::Kind::Miss {
                        reason: "outside the thrown trajectory",
                    },
                );
            }
            Some(super::pellet::Melee3dStrike {
                hits,
                ignore_headshot_bonus: active.wave_ignore_headshot,
                player_pos: loc.pos,
                is_projectile: false,
                glaive_blast: l.detonates.then_some(best_blast),
                glaive_pierced: pierce_avatars,
                shot_id: l.shot,
            })
        } else if let (Some(profile), Some(swing)) = (active.melee_sweep, l.swing.as_ref()) {
            let is_projectile = swing.event_timing.is_some_and(|e| {
                matches!(
                    e.kind,
                    crate::model::MeleeEventKind::Ranged | crate::model::MeleeEventKind::Throw
                )
            });
            let loc = me
                .melee
                .locomotion_3d
                .get_or_insert_with(|| scene.init_melee_locomotion());
            let mut outcome = l.sampled_sweep.as_deref().cloned().unwrap_or_else(|| scene.sweep_melee_event_with_poses(
                profile,
                swing.event_timing.and_then(|e| e.sweep_3d),
                is_projectile,
                active.range_m + if l.tennokai && !is_projectile { active.tennokai.range_m } else { 0.0 },
                swing.all_around,
                &eligible,
                reaction_poses.as_deref(),
                None,
                false,
                loc,
            ));
            if swing.event_timing.is_some_and(|e| e.ground_finisher) {
                outcome.hits.retain(|hit| hit.body == 0);
            }
            if !is_projectile {
                g.rec.trace_spatial(t, l.shot, 0, outcome.flight);
                if outcome.hits.is_empty()
                    && swing.multiplier > 0.0
                    && swing.slam_multiplier.is_none()
                    && g.rec.is_on()
                {
                    g.rec.push(
                        t,
                        None,
                        crate::record::Kind::Miss {
                            reason: "outside the melee sweep",
                        },
                    );
                }
            }
            Some(super::pellet::Melee3dStrike {
                hits: outcome.hits,
                ignore_headshot_bonus: profile.ignore_headshot_bonus || active.wave_ignore_headshot,
                player_pos: outcome.player_pos,
                is_projectile,
                glaive_blast: None,
                glaive_pierced: false,
                shot_id: l.shot,
            })
        } else if let Some(bspec) = active.beast_melee_3d.filter(|_| l.swing.is_none()) {
            let loc = me
                .melee
                .locomotion_3d
                .get_or_insert_with(|| scene.init_melee_locomotion());
            let preferred = l.melee_struck.first().copied();
            let bonus_r = active.melee_radius.map_or(0.0, |mr| (mr.radius_m - 1.0).max(0.0));
            let max_targets = active.melee_radius.map_or(1, |mr| mr.max_targets);
            let outcome = scene.sweep_beast_melee(
                bspec,
                preferred,
                &mut loc.pet_clip_cursor,
                bonus_r,
                max_targets,
                &eligible,
            );
            g.rec.trace_spatial(t, l.shot, 0, outcome.flight);
            Some(super::pellet::Melee3dStrike {
                hits: outcome.hits,
                ignore_headshot_bonus: false,
                player_pos: outcome.player_pos,
                is_projectile: false,
                glaive_blast: None,
                glaive_pierced: false,
                shot_id: l.shot,
            })
        } else {
            None
        }
    } else {
        None
    };
    let target_ramp_ctx;
    {
        let m3d_first_body = melee_3d
            .as_ref()
            .filter(|m| !m.is_projectile)
            .and_then(|m| m.hits.first().map(|h| h.body));
        let recipient = spatial
            .map_or_else(|| l.marked_body.map(|m| m.0).or(m3d_first_body).unwrap_or(0), |s| s.impact.body);
        if per_target_ramp
            && !g.bodies[recipient].fallen
            && spatial.is_none_or(|s| !s.miss)
        {
            me.target_ramps.resize(g.bodies.len(), TargetRamp::default());
            beam_ramp = me.target_ramps[recipient].hit(
                g.bodies[recipient].state.generation, t, tick, active.beam_ramp_floor, ramp_spec,
            );
        }
        target_ramp_ctx = per_target_ramp.then_some(TargetRampCtx {
            base_ramp: beam_ramp,
            tick,
            floor: active.beam_ramp_floor,
            spec: ramp_spec,
        });
        let params = if spatial.is_some() || recipient != 0 {
            spatial::Recipient::params(firing_params, &mut me.spatial_recipient, recipient)
        } else {
            firing_params
        };
        let prepared = if l.special_heavy || l.profile.is_some() {
            None
        } else if l.base_form && firing_params.cycle.is_some() {
            firing_fixed.base_pre.as_ref()
        } else {
            Some(&firing_fixed.main_pre)
        };
        let shot_damage = if radial_only || spatial.is_some_and(|s| s.impact.radial || s.miss) {
            None
        } else {
            Some(me.direct_damage.get(&l.qvec, prepared.map(|p| (&p.0, p.1))))
        };
        let shot = Strike {
            paid_ammo: l.spend_this_shot,
            falloff_scale: l.falloff_scale,
            trace_range: {
                let live_range_add = if active.unmodded_range_m.is_finite() {
                    active.unmodded_range_m
                        * super::run::buff_total(
                            active,
                            crate::model::BuffGrant::BeamRangePercent,
                            &mut me.buff_stacks,
                            t,
                        )
                } else {
                    0.0
                };
                if firing_params.scene_3d.is_none() {
                    me.bespoke.deployed_range(active, t, l.live_rate) + live_range_add
                } else {
                    active.range_m + live_range_add
                }
            },
            spread: l.spread,
            body_index: recipient,
            spatial,
            melee_3d: melee_3d.as_ref(),
            radial_only,
            skip_radial: radial_delay > 0.0
                || active.max_live_projectiles.is_some()
                || spatial.is_some_and(|s| !s.impact.radial),
            ordinary_projectile_count: active.additional_projectile.as_ref()
                .map(|_| active.base_multishot as u32),
            // Continuous beams already merge multishot into `beam_merge`;
            // punch-through must never roll extra copies on top of it.
            round_multishot: if active.continuous {
                1.0
            } else if let Some(a) = arrival.filter(|a| !a.spatial.miss) {
                a.round_multishot
            } else {
                l.rounds.per_round(n_pellets)
            },
            seat: me.seat,
            arena: firing_params,
            active,
            qvec: &l.qvec,
            shot_damage,
            direct_pre_snap: &l.direct_pre_snap,
            variants,
            variant_rad,
            modded_base: l.modded_base,
            co_base: l.co_base,
            combo_multiplier: l.combo_multiplier,
            melee_combo: l.combo_now,
            planar_position: me.melee.planar_position,
            combo_spec: firing_fixed.combo_spec,
            swing: &l.swing,
            swing_mult: l.swing_mult,
            throw_factor: l.throw_factor,
            swing_forced_types: &l.swing_forced_types,
            swing_forced_independent: &l.swing_forced_independent,
            tennokai: l.tennokai,
            tennokai_heavy: l.tennokai_heavy,
            tennokai_chained: l.tennokai_chained,
            detonates: l.detonates,
            recalls: l.recalls,
            melee_struck: &l.melee_struck,
            struck,
            pierce_live_m: l.pierce_live_m,
            body_at: g.body_at,
            spread_geometry: &firing_fixed.spread_geometry,
            bounce_bodies: g.bounce_bodies,
            chain_layout: if l.base_form && active.beam != firing_params.beam { &None } else { &firing_fixed.chain_layout },
            chain_multishot: cached_chains.map(|(ms, _)| ms),
            ricochet_layout: &firing_fixed.ricochet_layout,
            aim_off_axis: if l.marked_body.is_some() { 0. } else { firing_fixed.aim_off_axis },
            crit_chance_relative: l.crit_chance_relative,
            flat_crit: l.flat_crit,
            cc_mult: l.cc_mult,
            sc_mult: l.sc_mult,
            shot_seq: l.shot_seq,
            link_cap: l.link_cap,
            sc_arc_shot: l.sc_arc_shot,
            weakpoint_cd: l.weakpoint_cd,
            weakpoint_sc: l.weakpoint_sc,
            power_shot_crit_damage: l.power_shot_crit_damage,
            bd_reload_add: l.bd_reload_add,
            bd_eximus_add: l.bd_eximus_add,
            dt_mult,
            ms_damage: l.ms_damage,
            pellet_spool_sc_scale: l.pellet_spool_sc_scale,
            passthrough_crit_damage_multiplier: l.passthrough_crit_damage_multiplier,
            status_damage: firing_fixed.status_damage,
            live_rate: l.live_rate,
            beam_ramp,
            target_ramp_ctx,
            next_shot_bonus: l.next_shot_bonus,
            t,
            bar: &me.bar,
            rec_roster: &firing_fixed.rec_roster,
            rec_buff_index: &firing_fixed.rec_buff_index,
            params,
        };
        if let Some(bs) = active.bespoke.as_deref() {
            if bs.shard_damage_cycle {
                me.bespoke.current_shard = (me.bespoke.shard_cycle_idx % 3) as u8;
                me.bespoke.shard_cycle_idx = me.bespoke.shard_cycle_idx.wrapping_add(1);
            }
            if let Some(pm) = bs.peacemaker_ramp {
                me.bespoke.peacemaker_shots = (me.bespoke.peacemaker_shots + 1).min(pm.max_shots);
            }
        }
        if let Some(parts) = active.simulor_parts.as_ref().filter(|_| !radial_only) {
            if spatial.is_none_or(|s| !s.miss) {
                let orb_count = if spatial.is_some() { 1 } else { n_pellets };
                land_simulor_shot(
                    l.shot_seq,
                    orb_count,
                    t,
                    spatial.map_or(l.orb_pos, |s| super::interactive_orbs::OrbCentre::Spatial(s.impact.point)),
                    parts,
                    me.seat,
                    &mut me.bespoke,
                    &mut me.windows,
                    &me.field_ctx,
                    &mut me.bar,
                    &mut me.enervate,
                    &mut me.gal,
                    &mut me.arc,
                    firing_params,
                    active,
                    g.r,
                    g.rec,
                    d,
                    g.bodies,
                );
                landed_this_shot = true;
            }
        } else if let Some(parts) = active.mutalist_parts.as_ref().filter(|_| !radial_only) {
            if spatial.is_none_or(|s| !s.miss) {
                let orb_count = if spatial.is_some() { 1 } else { n_pellets };
                land_mutalist_orb_shot(
                    orb_count,
                    t,
                    l.orb_pos,
                    parts,
                    me.seat,
                    &mut me.bespoke,
                    &mut me.windows,
                    &me.field_ctx,
                    &mut me.bar,
                    &mut me.enervate,
                    &mut me.gal,
                    &mut me.arc,
                    firing_params,
                    active,
                    g.r,
                    g.rec,
                    d,
                    g.bodies,
                );
                landed_this_shot = true;
            }
        } else if let Some((sc, rad)) = active
            .bespoke
            .as_deref()
            .and_then(|b| b.shootable_cube)
            .zip(active.radial)
            .filter(|_| !radial_only && me.other.is_some() && spatial.is_none())
        {
            let cube_at = crate::rules::space::detonation_point(
                firing_params.aim_point(),
                firing_params.player_at,
            );
            spawn_quanta_cubes(
                n_pellets,
                t,
                sc,
                rad,
                active.compression_keeps,
                super::interactive_orbs::OrbCentre::Planar(cube_at),
                active.compression_multiplier != 1.0,
                &mut me.bespoke,
            );
            landed_this_shot = true;
        } else {
            let contact_generation = g.bodies[recipient].state.generation;
            let mut round_aim = RoundAim::default();
            let mut live = Live {
                r: g.r,
                rec: g.rec,
                d,
                bodies: g.bodies,
                gal: &mut me.gal,
                arc: &mut me.arc,
                buff_stacks: &mut me.buff_stacks,
                windows: &mut me.windows,
                ammo: &mut me.ammo,
                incarnon: &mut me.incarnon,
                meter: &mut me.meter,
                tendril: &mut me.tendril,
                crit_per_hit: &mut me.crit_per_hit,
                sniper_combo: &mut me.sniper_combo,
                weakpoint_pile: &mut me.weakpoint_pile,
                strike_spread: &mut strike_spread,
                entities: g.entities,
                any_big: &mut any_big,
                any_head: &mut any_head,
                beam_merge: &mut beam_merge,
                field_duration_boost: &mut me.field_duration_boost,
                influence_until: &mut me.influence_until,
                landed_this_shot: &mut landed_this_shot,
                blob_contact: &mut blob_contact,
                super_crit_armed: &mut me.super_crit_armed,
                bespoke: &mut me.bespoke,
                round_aim: &mut round_aim,
                target_ramps: &mut me.target_ramps,
                radial_damage: &mut me.radial_damage,
                variant_damage: &mut me.variant_damage,
            };
            if let Some(s) = spatial {
                // A spatial arrival carries zero or one instance of its own.
                if !s.miss {
                    settle_pellet(s.instance, s.follows, s.follows, &shot, &mut live, &mut direct_proc_draw);
                }
            } else if let Some(additional) = active.additional_projectile.as_deref()
                .filter(|_| l.rounds.has_additional(n_pellets))
            {
                let damage = additional_projectile_damage(additional, l);
                let modded_base = additional.dot_modified_base.unwrap_or_else(|| damage.total());
                let qvec = damage.quantized_against(modded_base);
                let damage_summary = DamageSummary::new(&qvec, qvec.total());
                let mut extra_proc_draw = crate::rules::status::SceneProcDraw::new(&qvec);
                let extra = Strike {
                    active: additional,
                    trace_range: additional.range_m,
                    qvec: &qvec,
                    shot_damage: Some(&damage_summary),
                    direct_pre_snap: &damage,
                    modded_base,
                    co_base: additional.co_base,
                    ..shot
                };
                let mut aims = [RoundAim::default(); super::resolve::Rounds::MAX];
                for (pellet_idx, (round, follows)) in (0..n_pellets).zip(l.rounds.ordinary_first()) {
                    if radial_only {
                        *live.round_aim = l.pellet_aims[pellet_idx as usize];
                    } else if follows {
                        *live.round_aim = aims[round];
                    }
                    let (projectile, proc_draw) = if follows {
                        (&extra, &mut extra_proc_draw)
                    } else {
                        (&shot, &mut direct_proc_draw)
                    };
                    let reuse_aim = follows || radial_only;
                    settle_pellet(pellet_idx, reuse_aim, follows, projectile, &mut live, proc_draw);
                    if !reuse_aim { aims[round] = *live.round_aim; }
                    if radial_delay > 0.0 { pellet_aims.push(*live.round_aim); }
                }
            } else {
                for (pellet_idx, follows) in (0..n_pellets).zip(l.rounds.follows(n_pellets)) {
                    if radial_only {
                        *live.round_aim = l.pellet_aims[pellet_idx as usize];
                    }
                    settle_pellet(pellet_idx, follows || radial_only, follows, &shot, &mut live, &mut direct_proc_draw);
                    if radial_delay > 0.0 { pellet_aims.push(*live.round_aim); }
                }
            }
            if let Some((cap, rad)) = active
                .max_live_projectiles
                .zip(active.radial)
                .filter(|_| !radial_only && spatial.is_none_or(|s| {
                    s.planted_contact || (!s.miss && !active.bespoke.as_ref().is_some_and(|b| b.sticky_mine))
                }))
            {
                let det_at = crate::rules::space::detonation_point(
                    firing_params.aim_point(),
                    firing_params.player_at,
                );
                let planted = spatial.filter(|s| s.planted_contact);
                if let Some(s) = planted.filter(|s| {
                    !s.miss
                        && matches!(
                            active.bespoke.as_ref().and_then(|b| b.grenade_payload),
                            Some(crate::model::GrenadePayload::Napalm)
                        )
                }) {
                    let index = s.impact.body;
                    if !g.bodies[index].fallen {
                        let mut contact = lingering_of(&rad, None);
                        contact.damage = DamageVector::new().with(DamageType::Heat, 100.);
                        contact.modified_base = 100.;
                        contact.critical_inputs = None;
                        contact.crit_chance = 0.;
                        contact.base_crit_chance = 0.;
                        contact.status_chance = 0.;
                        contact.base_status_chance = 0.;
                        contact.forced_procs = crate::rules::damage::ForcedProcs::from_types([DamageType::Heat]);
                        let foe = firing_params.body(index).expect("grenade contact body").params;
                        if field_tick(
                            &me.windows,
                            me.seat,
                            &contact,
                            1.,
                            t,
                            &me.field_ctx,
                            &mut g.bodies[index],
                            index,
                            &mut me.gal,
                            &mut me.arc,
                            firing_params,
                            active,
                            g.r,
                            g.rec,
                            d,
                            foe,
                            crate::record::Origin::Own,
                            None,
                            false,
                        ) {
                            g.bodies[index].debuffs.on_death(t, me.seat, active.acid_shells, foe);
                        }
                    }
                }
                let centre = planted.map_or(super::interactive_orbs::OrbCentre::Planar(det_at),
                    |s| super::interactive_orbs::OrbCentre::Spatial(s.impact.point));
                let mut mine = super::interactive_orbs::PlantedMine::new(rad, centre, active.compression_multiplier != 1.0,
                    t, planted.and_then(|s| s.grenade_fuse), active.bespoke.as_ref().and_then(|b| b.grenade_payload));
                if let (Some(hit), Some(scene)) = (planted.filter(|s| !s.miss), &firing_params.scene_3d) {
                    let body = &g.bodies[recipient];
                    if body.state.generation == contact_generation && body.state.phase == Phase::Physical {
                        mine.attach(scene, &hit.impact, body, t);
                    }
                }
                plant_mines(if planted.is_some() { 1 } else { n_pellets }, cap, mine, &mut me.bespoke);
            }
            if active
                .bespoke
                .as_deref()
                .is_some_and(|b| b.detonates_live_cubes)
                && !radial_only
            {
                detonate_quanta_cubes(
                    t,
                    me.seat,
                    &mut me.bespoke,
                    &mut me.windows,
                    &me.field_ctx,
                    &mut me.bar,
                    &mut me.enervate,
                    &mut me.gal,
                    &mut me.arc,
                    firing_params,
                    active,
                    g.r,
                    g.rec,
                    d,
                    g.bodies,
                );
            }
        }
    }
    if radial_delay > 0.0 {
        me.in_flight.push_back(Landing {
            t: t + radial_delay,
            radial_only: true,
            pellet_aims,
            ..l.clone()
        });
    }
    if active.wait_for_lingering
        || (active.lingering.is_some()
            && me.params.bespoke.as_deref().is_some_and(|b| b.deployed_fire_rate_bonus > 0.0))
    {
        let mut until = t;
        for e in g.entities.iter() {
            if let Entity::Cloud(f) = e {
                if f.owner == me.seat {
                    if let Some(exp) = f.expires_at {
                        until = until.max(exp);
                    }
                }
            }
        }
        me.melee.deployed_until = until;
        me.bespoke.deployed_until = until;
    }
    let planting = spatial.filter(|s| s.last).zip(active.attractor_seconds);
    if let Some((s, seconds)) = planting {
        if let Some(scene) = &me.params.scene_3d {
            let until_attr = t + seconds;
            for (body, actor) in g.bodies.iter_mut().enumerate() {
                if actor.state.phase == Phase::Physical && scene.distance_to_body(s.impact.point, body) <= 14. {
                    DebuffState::push_capped(&mut actor.debuffs.attractor, until_attr, 1, t);
                    actor.debuffs.head_attractor_until = Some(
                        actor.debuffs.head_attractor_until.map_or(until_attr, |u| u.max(until_attr)),
                    );
                }
            }
        }
        g.entities.push(Entity::Attractor(AttractorField {
            owner: me.seat, at: s.impact.point, pulse: t + 5., expires: t + 20., debuff_seconds: seconds,
        }));
    }

    // THE BLOB EMBEDS in the body the shot struck, and a pile this shot takes
    // to its cap goes off now (`fight::blobs`).
    if let Some((part, (spot, head, weakpoint, critical_head))) = active.blob.zip(blob_contact) {
        let hit = spatial.map(|s| s.impact);
        let body = hit.map_or(0, |h| h.body);
        let contact = BlobContact {
            body, spot: hit.map_or(spot, |h| h.proxy), head, weakpoint, critical_head, base_form: l.base_form,
            generation: g.bodies[body].state.generation,
            head_bracket: l.shot_head_landing,
            center: hit.map(|h| h.point),
        };
        if let Some(pile) = embed_blob(g.entities, part, me.seat, contact, l.blob_stacks, t) {
            detonate_blob(
                g.entities, &mut me.windows, pile, t, &mut me.gal, &mut me.arc,
                me.params, active, &me.field_ctx, g.r, g.rec, d, g.bodies, &mut me.incarnon,
                &mut BlobEvents { stacks: &mut me.buff_stacks, weakpoint_pile: &mut me.weakpoint_pile,
                    rec_index: &me.fixed.rec_buff_index, bar: &mut me.bar, enervate: &mut me.enervate },
            );
        }
        process_entities(g.entities, t + 1e-9, &mut turn!(me, active, d), g.r, g.rec, g.bodies);
    }

    if let (Some(spatial_hit), Some(seed), Some(strike)) = (
        spatial,
        spatial.and_then(|s| s.beam.as_ref()),
        &strike_spread,
    ) {
        let seed_norm = me
            .params
            .body(spatial_hit.impact.body)
            .filter(|sb| {
                sb.params.faction != me.params.foe.faction
                    || (sb.params.faction_bracket_multiplier - me.params.foe.faction_bracket_multiplier).abs() > 1e-12
            })
            .map_or(1.0, |sb| {
                me.params.faction_at_time(t) / me.params.faction_at_time_for(t, sb.params).max(1e-12)
            });
        for link in &seed.links {
            let body = link.impact.body;
            if g.bodies[body].fallen { continue; }
            let Some(spec) = me.params.body(body) else { continue };
            let inst = crate::rules::chain::Instance {
                target: body,
                share: link.share,
                multishot: seed.multishot,
                headshot: false,
                part_factor: 1.0,
                status_part_factor: 1.0,
                status_landing: 1.0,
            };
            let (raw, mb) = match target_ramp_ctx {
                Some(ctx) => {
                    let ratio = ctx.ratio(
                        &mut me.target_ramps, g.bodies.len(), body, g.bodies[body].state.generation, t,
                    );
                    (strike.raw_per_bucket * seed_norm * ratio, strike.modded_base * ratio)
                }
                None => (strike.raw_per_bucket * seed_norm, strike.modded_base),
            };
            spread_hit(
                me.seat, &mut me.windows, &inst, &mut g.bodies[body], &spec,
                raw, strike.shares, strike.crit_multiplier, strike.crit_tier,
                strike.attrition, mb, strike.status_chance, &strike.forced,
                &strike.status_vector, me.params, active, &mut me.gal, &mut me.arc, g.r, g.rec,
                d, t, SpreadBy::Chain, false, true, active.co_base, None,
            );
        }
    }
    // NO FORMATION, NOTHING TO REACH — see [`spread_beyond_the_target`].
    if g.bodies.len() > 1 && spatial.is_none() {
        // Only a swing reads the final body count. A delayed radial leaves
        // its mask in place for the next landing.
        let mut storage;
        let snapshot: &[(u32, f64)] = if l.swing.is_some() || radial_only {
            storage = [(0, 0.0); 64];
            let n = g.bodies.len().min(storage.len());
            let slots = &mut storage[..n];
            for (slot, body) in slots.iter_mut().zip(g.bodies.iter()).skip(1) {
                let st = &body.state;
                *slot = (st.generation, st.health + st.shield + st.overguard);
            }
            slots
        } else {
            &[]
        };
        let layout = if l.base_form && active.beam != me.params.beam { None } else { me.fixed.chain_layout.as_ref() };
        spread_beyond_the_target(
            me.seat,
            &mut me.windows,
            me.params,
            active,
            g.rec,
            d,
            t,
            &strike_spread,
            beam_merge,
            l.weakpoint_sc,
            g.bodies,
            &mut me.gal,
            &mut me.arc,
            g.r,
            me.tendril.count,
            layout,
            cached_chains.map(|(_, sp)| sp),
            &me.fixed.spread_geometry,
            struck,
            target_ramp_ctx,
            &mut me.target_ramps,
        );
        for (bi, &(gen0, pool0)) in snapshot.iter().enumerate().skip(1) {
            let st = &g.bodies[bi].state;
            if st.generation != gen0 || (st.health + st.shield + st.overguard - pool0).abs() > 1e-12 {
                me.bespoke.shot_hit_bodies_mask |= 1u64 << bi;
            }
        }
    }
    if spatial.is_some() && me.params.arcane.echo_share > 0.0 {
        irradiate::drain_echoes(me.seat, &mut me.windows, g.bodies, me.params, active,
            &me.fixed.spread_geometry, &mut me.gal, &mut me.arc, g.r, g.rec, d, t);
    }
    // Settle non-aimed bodies' due status ticks once per spatial shot before area procs drain.
    if g.bodies.len() > 1 && (spatial.is_some() || me.params.has_any_contagious_bond()) && finalizes {
        settle_crowd_ticks(
            &mut me.windows, g.bodies, &mut me.gal, &mut me.arc, t + 1e-9,
            me.params, active, g.r, g.rec, &mut d.status,
        );
    }
    // …AND ENDS THAT WAY, for whatever settles before the next one — once
    // its burst is done.
    let burst_len = match active.burst {
        Some(b) => b.count.max(1),
        None => 1,
    };
    let burst_done = match l.burst_completed {
        Some(done) => done,
        None => me.ammo.rounds_this_mag.is_multiple_of(burst_len),
    };
    if burst_done && finalizes {
        for b in g.bodies.iter_mut() {
            b.fallen = false;
        }
    }

    if active.form.is_melee() && active.tenno.carried_life_steal > 0. {
        let damage = g.r.sources.direct + g.r.sources.radial - melee_before;
        g.r.incoming.melee_health_restored += me
            .arc
            .wielder_at(&active.tenno, t)
            .life_steal(damage, active.tenno.carried_life_steal, &mut g.r.incoming);
    }
    let landed_heads = (g.r.headshots + g.r.headshots_on_others).saturating_sub(rifle_heads_before);
    if let Some(rule) = active.bespoke.as_ref().filter(|b| b.burst_head_critical > 0.) {
        me.bespoke.burst_connected |= g.r.hits > landed_before;
        me.bespoke.burst_critical =
            (me.bespoke.burst_critical + f64::from(landed_heads) * rule.burst_head_critical).min(5.);
        if finalizes && burst_done {
            if !me.bespoke.burst_connected {
                me.bespoke.burst_critical = (me.bespoke.burst_critical - 1.).max(0.);
            }
            me.bespoke.burst_connected = false;
        }
    }
    if landed_heads > 0 && arrival.map_or(landed_heads >= 5, |a| a.five_head_pellets(landed_heads)) {
        bump_buffs!(
            me.params,
            me.buff_stacks,
            me.fixed.rec_buff_index,
            g.rec,
            crate::model::BuffTrigger::FiveHeadPellets,
            t,
            d.extra
        );
    }
    if let Some(rule) = paired {
        let heads = (g.r.headshots + g.r.headshots_on_others).saturating_sub(rifle_heads_before);
        me.bespoke.precision = (me.bespoke.precision + heads * rule.precision_on_headshot).min(rule.paired_charge_cap);
        me.bespoke.ferocity = (me.bespoke.ferocity + (g.r.kills - kills_before) * rule.ferocity_on_melee_kill)
            .min(rule.paired_charge_cap);
        if rule.melee_precision_bonus > 0.
            && me.bespoke.precision_live
            && g.r.hits > landed_before
            && me.bespoke.precision_swing != Some(l.t)
        {
            me.bespoke.precision -= 1;
            me.bespoke.precision_swing = Some(l.t);
        }
    }
    // THE NEXT SHOT IS ARMED BY THIS ONE, pellets and spread included, and a
    // shot that found no weak point leaves it unarmed.
    me.weakpoint_next_shot_armed = g.r.weakpoint_hits + g.r.headshots_on_others > headshots_before;

    // …AND THE RADIAL TICKS AND AREA HITS THIS SHOT LEFT reach the bodies
    // standing in them (`DebuffState::radial_ticks` and `area_hit`).
    drain_area_procs(
        &mut me.windows,
        g.bodies,
        me.params,
        active,
        g.area_procs,
        &mut me.gal,
        &mut me.arc,
        g.r,
        g.rec,
        t,
        &mut d.status,
    );

    // A KILL THIS SWING OR ANYTHING BEFORE IT MADE is a spectral dagger, if the
    // form that makes them was up when it swung.
    make_daggers(
        me.seat, me.params, active, t, g.r,
        &mut me.dagger_kill_mark, &mut me.bespoke.dagger_last_spawn_at, g.bodies, g.entities,
    );
    make_toxin_bursts(me.seat, me.params, active, t, d, g.bodies, g.entities);

    // All arrivals from one trigger share its sequence, including split radial packets.
    if l.shot_seq == 1 {
        g.r.first_shot_damage += g.r.sources.direct + g.r.sources.radial - melee_before;
    }
    if spatial.is_none() && radial_only { return t; }
    let arrival_hit = landed_this_shot.then_some(Hit { big_crit: any_big, headshot: any_head, target_alive: true });
    if let Some(a) = arrival {
        a.aggregate(&mut landed_this_shot, &mut any_big, &mut any_head);
        me.weakpoint_next_shot_armed=any_head;
    }
    if landed_this_shot && !radial_only && l.magazine == me.ammo.refills
        && me.ammo.landed_shots_this_magazine.len() < me.ammo.landed_shot_cap
        && !me.ammo.landed_shots_this_magazine.contains(&l.shot_seq)
    {
        me.ammo.landed_shots_this_magazine.push(l.shot_seq);
    }
    if active.consume_ammo_only_on_hit
        && !landed_this_shot
        && !radial_only
        && finalizes
    {
        if active.uses_reserve_arrows() {
            if !firing_params.infinite_reserve {
                me.ammo.reserve += l.spend_this_shot;
            }
        } else if l.base_form && firing_params.cycle.is_some() {
            me.incarnon.base_magazine += l.spend_this_shot;
        } else {
            me.ammo.loaded += l.spend_this_shot;
        }
        if active.spends_ammo_pool() {
            g.r.ammo_spent = (g.r.ammo_spent - l.spend_this_shot).max(0.0);
        }
        me.ammo.rounds_this_mag = me.ammo.rounds_this_mag.saturating_sub(1);
    }
    if finalizes && !radial_only {
        me.bespoke.burst_rounds_fired += 1;
        if !landed_this_shot {
            me.bespoke.burst_all_hit = false;
        }
        if !any_head {
            me.bespoke.burst_all_headshots = false;
        }
    }

    let enemies_hit = if finalizes {
        std::mem::take(&mut me.bespoke.shot_hit_bodies_mask).count_ones()
    } else {
        0
    };
    let ability_hits = if active
        .bespoke
        .as_ref()
        .is_some_and(|b| b.recharge_critical > 0.)
    {
        arrival.map_or(enemies_hit, |a| a.unique_contacts(g.r.hits > landed_before))
    } else {
        enemies_hit
    };
    let conceal_hits = if active
        .bespoke
        .as_ref()
        .is_some_and(|b| b.conceal_seconds > 0.)
    {
        arrival.map_or(enemies_hit, |a| a.max_instance_unique_contacts(g.r.hits > landed_before))
    } else {
        0
    };
    if let Some(rule) = active.bespoke.as_ref() {
        let kills = g.r.kills.saturating_sub(kills_before);
        if let Some((_, fraction)) = rule.buckshot_exchange.filter(|_| kills > 0) {
            if active.form == crate::model::FormKind::AltFire {
                let refund = (me.ammo.cap * fraction).round();
                let before = me.ammo.loaded;
                me.ammo.loaded = (me.ammo.loaded + refund * f64::from(kills)).min(me.ammo.cap);
                if active.spends_ammo_pool() {
                    g.r.ammo_spent = (g.r.ammo_spent - (me.ammo.loaded - before)).max(0.0);
                }
            } else {
                me.bespoke.buckshot_ready = true;
            }
        }
        if let Some((_, refund)) = rule.magazine_burst.filter(|_| me.bespoke.dump_left > 0) {
            me.bespoke.dump_kills += kills;
            if finalizes {
                me.bespoke.dump_left -= 1;
                me.bespoke.dump_spent += l.spend_this_shot;
                if me.bespoke.dump_left == 0 && me.bespoke.dump_kills >= 2 {
                    let refunded = (me.bespoke.dump_spent * refund).round();
                    let actual = if me.params.infinite_reserve {
                        refunded
                    } else {
                        (me.ammo.reserve + refunded).min(me.params.reserve_ammo) - me.ammo.reserve
                    };
                    me.ammo.reserve = (me.ammo.reserve + refunded).min(me.params.reserve_ammo);
                    if active.spends_ammo_pool() {
                        g.r.ammo_spent = (g.r.ammo_spent - actual).max(0.0);
                    }
                }
            }
        }
        if finalizes && !l.base_form && rule.recharge_critical > 0. {
            let n = match me.params.cycle.as_ref().map(|c| c.arms) {
                Some(Arms::Gauge { charges_to_fill, .. }) => charges_to_fill,
                _ => 3,
            };
            me.incarnon.charges = (me.incarnon.charges + ability_hits).min(n);
            if me.incarnon.charges >= n {
                me.bespoke.recharge_armed = true;
            }
        }
    }
    if finalizes && conceal_hits >= 3 {
        if let Some(rule) = active.bespoke.as_ref().filter(|b| b.conceal_seconds > 0.) {
            me.bespoke.invisible_until = t + rule.conceal_seconds;
        }
    }

    let mut t = t;
    after_the_landing(
        finalizes,
        arrival_hit,
        l.base_form,
        firing_params,
        &me.apl,
        l.flash,
        active,
        g.rec,
        g.rng,
        d,
        &mut t,
        landed_this_shot,
        any_big,
        any_head,
        pellets_before,
        headshots_before,
        enemies_hit,
        l.burst_completed,
        &l.swing,
        l.combo_now,
        l.combo_multiplier,
        l.combo_spent_at_release,
        l.tennokai,
        l.tennokai_heavy,
        l.tennokai_kill_mark,
        g.r,
        &mut me.bar,
        &mut me.arc,
        &mut me.enervate,
        &mut me.frenzy,
        &mut me.buff_stacks,
        &me.fixed.rec_buff_index,
        g.bodies,
        &mut me.ammo,
        &mut me.incarnon,
        &mut me.double_tap,
        &mut me.melee,
        &mut me.sniper_combo,
        &mut me.rs_armed,
        &mut me.opening_closed,
        &mut me.field_duration_boost,
        &mut me.beam,
        &mut me.target_ramps,
        &mut me.windows,
        &mut me.bespoke,
    );
    t
}
