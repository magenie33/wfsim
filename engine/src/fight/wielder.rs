// SPDX-License-Identifier: AGPL-3.0-or-later
//! Per-seat health costs, recovery and timed syndicate attributes.
use super::*;
use crate::data::{
    syndicates::{Attribute, SyndicateDef},
    tenno::Tenno,
};

pub(super) struct Wielder {
    base_health: f64,
    base_shield: f64,
    brave_energy: f64,
    brave: Option<(u32, f64, f64)>,
    base_energy: f64,
    base_armor: f64,
    unmodded: [f64; 4],
    rank_zero_energy: f64,
    updated_at: f64,
    regen: Option<HealthRegen>,
    ability_restored: f64,
    regen_fraction: f32,
    regen_restored: f64,
    regen_overheal: f64,
    incarnon_motion: Option<(f64, f64, f64)>,
    sprint_extra: f64,
    movement_extra: f64,
    parkour_extra: f64,
    health: f64,
    declared_overshields: bool,
    shield: f64,
    energy: f64,
    overguard: f64,
    bonus: Option<(Attribute, f64, f64)>,
}

struct HealthRegen {
    rate: f32,
    ability_fraction: f32,
    ability_end: f64,
    timers: [f32; 2],
    frame_seconds: f64,
    next_frame: u64,
}

#[wfsim_gas_macro::metered]
impl ArcRuntime {
    pub(super) fn ability_slash_hit(&mut self, active: &FightParams, at: f64) {
        if active.summoned_by.is_none() { return; }
        if let Some((fraction, duration)) = active.tenno.hit_arcanes.ability_regen {
            let dt = active.scene_3d.as_ref().map_or(1. / 60., |s| s.input().frame_seconds);
            self.wielder_at(&active.tenno, at).start_ability_regen(fraction, duration, dt);
        }
    }

    pub(super) fn wielder_at(&mut self, tenno: &Tenno, at: f64) -> &mut Wielder {
        let state = self.wielder.get_or_insert_with(|| {
            let frame = crate::data::warframes::warframe(&tenno.id);
            let roster = crate::data::tenno::frame(&tenno.id);
            Wielder {
                unmodded: frame
                    .filter(|f| f.id != crate::data::warframes::PROTOTYPE)
                    .map_or([tenno.health, tenno.shield, tenno.energy, tenno.armor], |f| {
                        [f.health, f.shield, f.energy, f.armor]
                    }),
                updated_at: 0.,
                regen: None,
                ability_restored: 0.,
                regen_fraction: 0.,
                regen_restored: 0.,
                regen_overheal: 0.,
                incarnon_motion: None,
                sprint_extra: 0.,
                movement_extra: 0.,
                parkour_extra: 0.,
                rank_zero_energy: roster.map_or(tenno.energy, |f| f.rank_zero_energy),
                base_health: tenno.health,
                base_shield: tenno.shield,
                brave_energy: 0.,
                brave: None,
                base_energy: tenno.energy,
                base_armor: tenno.armor,
                health: tenno.health,
                shield: tenno.shield + tenno.state.overshield_points,
                declared_overshields: tenno.state.overshields && tenno.state.overshield_points == 0.,
                energy: tenno.energy * tenno.state.energy_pct,
                overguard: tenno.overguard,
                bonus: None,
            }
        });
        state.expire(at);
        state
    }
}

#[wfsim_gas_macro::metered]
impl Wielder {
    fn capacity(&self, attr: Attribute) -> f64 {
        let (current, base) = match attr {
            Attribute::Health => (self.base_health, self.unmodded[0]),
            Attribute::Shield => (self.base_shield, self.unmodded[1]),
            Attribute::Energy => (self.base_energy, self.unmodded[2]),
            Attribute::Armor => (self.base_armor, self.unmodded[3]),
            _ => unreachable!("resource capacity or armor"),
        };
        current + base * self.bonus.filter(|(s, _, _)| *s == attr).map_or(0.0, |(_, v, _)| v)
    }

    /// ChannelKillEnergyRate groups the stacks. The cap blocks refresh (wiki Exodia Brave).
    pub(super) fn brave_kill(&mut self, rate: f64, at: f64) {
        self.expire(at);
        let stacks = self.brave.map_or(0, |(n, _, _)| n);
        if stacks < 3 {
            self.brave = Some((stacks + 1, rate, at + 4.));
        }
    }

    pub(super) fn expire(&mut self, at: f64) {
        if let Some((n, rate, end)) = self.brave {
            self.brave_energy += self.gain_energy((end.min(at) - self.updated_at).max(0.) * rate * n as f64);
            if at >= end { self.brave = None; }
        }
        if let Some(mut regen) = self.regen.take() {
            let last = (at / regen.frame_seconds + 1e-9).floor() as u64;
            let dt = regen.frame_seconds as f32;
            while regen.next_frame <= last {
                let frame = regen.next_frame as f64 * regen.frame_seconds;
                let ability = frame <= regen.ability_end && regen.ability_fraction > 0.;
                if !ability && !regen.timers.iter().any(|&t| t > 0.) { break; }
                let mut rate = 0.;
                for timer in &mut regen.timers {
                    if *timer > 0. {
                        rate += regen.rate;
                        *timer -= dt;
                    }
                }
                // R83 regen.json: multiply the f32 maximum and rate before the frame step.
                let ability_rate = if ability {
                    self.capacity(Attribute::Health) as f32 * regen.ability_fraction
                } else { 0. };
                rate += ability_rate;
                let missing = self.missing_health();
                if missing > 0. {
                    self.regen_fraction += rate * dt;
                    let whole = self.regen_fraction.floor();
                    self.regen_fraction -= whole;
                    let applied = f64::from(whole).min(missing);
                    self.health += applied;
                    let from_ability = if rate > 0. { applied * f64::from(ability_rate / rate) } else { 0. };
                    self.ability_restored += from_ability;
                    self.regen_restored += applied - from_ability;
                    self.regen_overheal += f64::from(whole) - applied;
                } else {
                    self.regen_overheal += f64::from(rate) * regen.frame_seconds;
                }
                regen.next_frame += 1;
            }
            if regen.ability_end > at || regen.timers.iter().any(|&t| t > 0.) {
                self.regen = Some(regen);
            }
        }
        if let Some((sprint, parkour, until)) = self.incarnon_motion {
            let elapsed = (at.min(until) - self.updated_at).max(0.);
            self.sprint_extra += elapsed * sprint;
            self.parkour_extra += elapsed * parkour;
            if at >= until { self.incarnon_motion = None; }
        }
        if let Some((attribute, fraction, until)) = self.bonus {
            let extra = (at.min(until) - self.updated_at).max(0.) * fraction;
            match attribute {
                Attribute::MovementSpeed => self.movement_extra += extra,
                Attribute::ParkourVelocity => self.parkour_extra += extra,
                _ => {}
            }
        }
        self.updated_at = self.updated_at.max(at);
        if self.bonus.is_some_and(|(_, _, expiry)| expiry <= at) {
            self.bonus = None;
            self.health = self.health.min(self.base_health);
            self.shield = self.shield.min(self.base_shield);
            self.energy = self.energy.min(self.base_energy);
        }
    }

    pub(super) fn travel_offset(&self, travel: crate::model::PlayerTravel) -> crate::rules::geometry::Vec3 {
        let elapsed = self.updated_at
            + if travel.parkour {
                self.parkour_extra
            } else {
                self.movement_extra + if travel.sprinting { self.sprint_extra } else { 0. }
            };
        crate::rules::geometry::Vec3(travel.velocity_mps.0.map(|v| v * elapsed))
    }

    fn regen_at(&mut self, dt: f64) -> &mut HealthRegen {
        let next_frame = (self.updated_at / dt + 1e-9).floor() as u64 + 1;
        self.regen.get_or_insert(HealthRegen {
            rate: 0., timers: [0.; 2], frame_seconds: dt, next_frame,
            ability_fraction: 0., ability_end: 0.,
        })
    }

    pub(super) fn start_melee_regen(&mut self, rate: f64, duration: f64, dt: f64, condition: usize) {
        let regen = self.regen_at(dt);
        regen.rate = rate as f32;
        regen.timers[condition] = duration as f32;
    }

    fn start_ability_regen(&mut self, fraction: f32, duration: f64, dt: f64) {
        let end = self.updated_at + duration;
        let regen = self.regen_at(dt);
        regen.ability_fraction = fraction;
        regen.ability_end = end;
    }

    pub(super) fn start_incarnon_motion(&mut self, sprint: f64, parkour: f64, until: f64) {
        self.incarnon_motion = Some((sprint, parkour, until));
    }

    pub(super) fn settle_regen(&mut self, totals: &mut IncomingDamage) {
        totals.brave_energy += std::mem::take(&mut self.brave_energy);
        totals.ability_health_restored += std::mem::take(&mut self.ability_restored);
        totals.melee_health_restored += std::mem::take(&mut self.regen_restored);
        totals.overhealing += std::mem::take(&mut self.regen_overheal);
    }

    pub(super) fn energy_fraction(&self) -> f64 {
        self.energy / (self.capacity(Attribute::Energy)).max(1.0)
    }

    pub(super) fn stat(&self, stat: crate::model::TennoStat) -> f64 {
        use crate::model::TennoStat as S;
        match stat {
            S::Armor => self.capacity(Attribute::Armor),
            S::MaxEnergy => self.capacity(Attribute::Energy),
            S::Health => self.health,
            S::Shields => self.shield,
        }
    }

    pub(super) fn has_overshields(&self) -> bool {
        self.declared_overshields || self.shield > self.capacity(Attribute::Shield)
    }

    pub(super) fn restore_shields(&mut self, amount: f64) {
        // Wiki Overshield, ordinary Warframe cap.
        let cap = self.capacity(Attribute::Shield);
        if cap > 0. {
            self.shield += amount.min((cap + 1200. - self.shield).max(0.));
        }
    }

    pub(super) fn incoming_damage(&mut self, damage: f64) -> (f64, bool, bool) {
        let (shield, guard) = (self.shield, self.overguard);
        let loss = self.take_damage(damage);
        (loss, shield > 0. && self.shield == 0., guard > 0. && self.overguard == 0.)
    }

    pub(super) fn take_damage(&mut self, damage: f64) -> f64 {
        let guard = self.overguard.min(damage);
        self.overguard -= guard;
        let shields = self.shield.min(damage - guard);
        if shields > 0. { self.declared_overshields = false; }
        self.shield -= shields;
        let amount = ((damage - guard - shields).max(0.0)
            * (1.0 - crate::rules::scaling::armor_damage_reduction(self.stat(crate::model::TennoStat::Armor))))
        .min(self.health);
        self.health -= amount;
        amount
    }

    pub(super) fn missing_health(&self) -> f64 {
        (self.capacity(Attribute::Health) - self.health).max(0.0)
    }

    pub(super) fn life_steal(&mut self, damage: f64, fraction: f64, totals: &mut IncomingDamage) -> f64 {
        self.heal(damage * fraction, totals)
    }

    pub(super) fn heal(&mut self, by: f64, totals: &mut IncomingDamage) -> f64 {
        let by = by.max(0.0);
        let amount = by.min(self.missing_health());
        totals.overhealing += by - amount;
        self.health += amount;
        amount
    }

    pub(super) fn gain_energy(&mut self, by: f64) -> f64 {
        let amount = by.min((self.capacity(Attribute::Energy) - self.energy).max(0.));
        self.energy += amount;
        amount
    }

    pub(super) fn reload_health(&mut self, loaded: f64, cap: f64, want: f64) -> (f64, f64) {
        let (rounds, paid) = health_reload(self.capacity(Attribute::Health), self.health, loaded, cap, want);
        self.health -= paid;
        (rounds, paid)
    }

    pub(super) fn reload_health_infinite(&mut self, loaded: f64, cap: f64, want: f64) -> (f64, f64) {
        let max_hp = self.capacity(Attribute::Health);
        let (rounds, paid) = health_reload(max_hp, max_hp, loaded, cap, want);
        self.health -= paid.min((self.health - 1.0).max(0.0));
        (rounds, paid)
    }

    pub(super) fn pay_health(&mut self, fraction: f64) -> f64 {
        let amount = (self.capacity(Attribute::Health) * fraction).min((self.health - 1.0).max(0.0));
        self.health -= amount;
        amount
    }

    pub(super) fn pay_health_infinite(&mut self, fraction: f64) -> f64 {
        let cost = self.capacity(Attribute::Health) * fraction;
        self.health -= cost.min((self.health - 1.0).max(0.0));
        cost
    }

    pub(super) fn try_consume_overguard(&mut self, cost: f64) -> bool {
        if cost > 0.0 && self.overguard + 1e-9 >= cost {
            self.overguard = (self.overguard - cost).max(0.0);
            true
        } else {
            false
        }
    }

    #[inline]
    pub(super) fn overguard(&self) -> f64 {
        self.overguard
    }

    pub(super) fn surge(&mut self, effect: SyndicateDef, at: f64, totals: &mut IncomingDamage) {
        self.bonus = Some((
            effect.enhancement,
            effect.enhancement_amount,
            at + effect.enhancement_seconds,
        ));
        match effect.restore {
            Attribute::Health => {
                totals.syndicate_health += self.heal(self.capacity(Attribute::Health) * effect.restore_fraction, totals)
            }
            Attribute::Shield => {
                let cap = self.capacity(Attribute::Shield);
                let amount = (cap * effect.restore_fraction).min((cap - self.shield).max(0.0));
                self.shield += amount;
                totals.syndicate_shield += amount;
            }
            Attribute::Energy => {
                let cap = self.capacity(Attribute::Energy);
                let amount = (self.rank_zero_energy * effect.restore_fraction).min((cap - self.energy).max(0.0));
                self.energy += amount;
                totals.syndicate_energy += amount;
            }
            _ => unreachable!("restorable syndicate resource"),
        }
    }
}

// NightwaveHemaAugmentModScript awards whole 20-health steps.
#[wfsim_gas_macro::metered]
pub(super) fn reload_critical(paid: f64, per_step: f64) -> f64 {
    f64::from(((paid as f32 / 20.).floor() * per_step as f32).min(3.6))
}

// CalcReloadHealthCost and ReloadAmmo (0x009f5990, 0x013df74d).
#[wfsim_gas_macro::metered]
pub(super) fn health_reload(max_hp: f64, hp: f64, loaded: f64, cap: f64, missing: f64) -> (f64, f64) {
    let cost = ((1. - loaded as f32 / cap.max(1.) as f32) * (0.5 * max_hp as f32)).ceil();
    let rounds = if hp as f32 <= cost && cost > 0. {
        f64::from((hp as f32 / cost * missing as f32).ceil())
    } else { missing };
    (rounds, hp.min(f64::from(cost.max(0.))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{syndicates, tenno::default_tenno};
    use crate::model::TennoStat;

    #[test]
    fn ability_regen_tracks_all_rank_and_frame_controls() {
        // R83 regen.json uses six seconds of updates with space for every whole unit.
        for (maximum, hz, expected) in [
            (100., 4., [12, 24, 36, 48, 59, 71]),
            (100., 30., [12, 24, 36, 48, 59, 71]),
            (100., 60., [12, 24, 36, 48, 59, 71]),
            (300., 4., [36, 72, 108, 144, 179, 215]),
            (300., 30., [36, 72, 108, 144, 180, 215]),
            (300., 60., [36, 72, 108, 144, 180, 215]),
            (1000., 4., [120, 240, 360, 480, 599, 719]),
            (1000., 30., [120, 240, 360, 480, 599, 720]),
            (1000., 60., [120, 240, 360, 480, 599, 720]),
        ] {
            for (rank, units) in expected.into_iter().enumerate() {
                let mut runtime = ArcRuntime::default();
                let state = runtime.wielder_at(default_tenno(), 0.);
                state.base_health = maximum;
                state.health = 1.;
                let fraction = crate::fight::tests::frame_hit_arcanes(rank as u32)
                    .ability_regen.unwrap().0;
                state.start_ability_regen(fraction, 6., 1. / hz);
                state.expire(7.);
                assert_eq!(state.ability_restored, f64::from(units), "{maximum} {hz} {rank}");
            }
        }
    }

    #[test]
    fn finisher_regen_frame_thresholds_and_independent_refresh() {
        for (hz, offset, repeat, expected) in [(60., 0., false, 400.), (40., 0., false, 401.),
            (60., 0., true, 580.), (60., 0.8, true, 580.)] {
            let mut runtime = ArcRuntime::default();
            let state = runtime.wielder_at(default_tenno(), 0.);
            state.base_health = 1000.;
            state.health = 100.;
            let dt = 1. / hz;
            state.start_melee_regen(20., 10., dt, 0);
            state.expire(offset);
            state.start_melee_regen(20., 10., dt, 1);
            if offset == 0. && hz == 60. {
                state.expire(dt);
                assert_eq!(state.health, 100.);
                state.expire(2. * dt);
                assert_eq!(state.health, 101.);
            }
            if repeat {
                state.expire(4.5);
                state.start_melee_regen(20., 10., dt, 0);
                state.expire(4.5 + offset);
                state.start_melee_regen(20., 10., dt, 1);
            }
            state.expire(20.);
            assert_eq!(state.health - 100., expected);
        }
    }

    #[test]
    fn finisher_regen_earns_health_only_during_the_window() {
        let mut runtime = ArcRuntime::default();
        let state = runtime.wielder_at(default_tenno(), 2.);
        let mut totals = IncomingDamage::default();
        state.start_melee_regen(40., 10., 1./60., 0);
        state.expire(4.);
        let cost = state.pay_health(0.8);
        state.expire(5.);
        assert!((state.missing_health() - (cost - 40.).max(0.)).abs() < 1e-9);
        state.start_melee_regen(40., 10., 1./60., 0);
        state.expire(25.);
        state.settle_regen(&mut totals);
        assert_eq!(totals.melee_health_restored, cost.min(440.));
        assert!((totals.overhealing - (520. - cost.min(440.))).abs() < 1.);
    }

    #[test]
    fn incarnon_travel_integrates_sprint_and_parkour_only_while_armed() {
        use crate::{model::PlayerTravel, rules::geometry::Vec3};
        let mut runtime = ArcRuntime::default();
        let state = runtime.wielder_at(default_tenno(), 10.);
        state.start_incarnon_motion(0.2, 0.2, 190.);
        state.expire(200.);
        for (sprinting, parkour, expected) in [(false, false, 200.), (true, false, 236.),
            (false, true, 236.), (true, true, 236.)] {
            let travel = PlayerTravel { velocity_mps: Vec3([1., 0., 0.]), sprinting, parkour };
            assert_eq!(state.travel_offset(travel).0[0], expected);
        }
    }

    #[test]
    fn entropy_restores_rank_zero_energy_and_adds_unmodded_capacity() {
        let mut frame = default_tenno().clone();
        frame.id = "volt_prime".into();
        frame.energy = 950.;
        frame.state.energy_pct = 0.0;
        let mut runtime = ArcRuntime::default();
        let wielder = runtime.wielder_at(&frame, 0.);
        let mut totals = IncomingDamage::default();
        wielder.surge(*syndicates::get("entropy").unwrap(), 1., &mut totals);
        assert_eq!(totals.syndicate_energy, 50.);
        assert_eq!(wielder.stat(TennoStat::MaxEnergy), 1012.5);
        wielder.expire(31.);
        assert_eq!(wielder.stat(TennoStat::MaxEnergy), 950.);
        assert_eq!(wielder.energy, 50.);
    }

    #[test]
    fn travel_integrates_only_the_active_mobility_bonus() {
        use crate::model::PlayerTravel;
        use crate::rules::geometry::Vec3;
        for (id, parkour, expected) in [("blight", false, 83.), ("truth", true, 87.5)] {
            let mut runtime = ArcRuntime::default();
            let frame = default_tenno();
            let mut totals = IncomingDamage::default();
            let travel = PlayerTravel {
                sprinting: false,
                velocity_mps: Vec3([1., 0., 0.]),
                parkour,
            };
            let state = runtime.wielder_at(frame, 10.);
            state.surge(*syndicates::get(id).unwrap(), 10., &mut totals);
            assert_eq!(runtime.wielder_at(frame, 80.).travel_offset(travel).0[0], expected);
            assert_eq!(
                runtime
                    .wielder_at(frame, 80.)
                    .travel_offset(PlayerTravel {
                        parkour: !parkour,
                        ..travel
                    })
                    .0[0],
                80.
            );
        }
    }

    #[test]
    fn purity_and_sequence_expire_and_justice_mitigates_incoming_damage() {
        let mut frame = default_tenno().clone();
        frame.health = 1000.;
        frame.shield = 100.;
        frame.armor = 300.;
        let mut runtime = ArcRuntime::default();
        let wielder = runtime.wielder_at(&frame, 0.);
        let mut totals = IncomingDamage::default();
        wielder.surge(*syndicates::get("purity").unwrap(), 0., &mut totals);
        assert_eq!(totals.syndicate_health, 250.);
        assert_eq!(totals.overhealing, 62.5);
        wielder.expire(30.);
        assert_eq!(wielder.health, 1000.);
        wielder.take_damage(50.);
        wielder.surge(*syndicates::get("sequence").unwrap(), 30., &mut totals);
        assert_eq!(totals.syndicate_shield, 37.5);
        let before = wielder.take_damage(wielder.shield + 100.);
        wielder.surge(*syndicates::get("justice").unwrap(), 60., &mut totals);
        assert!(wielder.take_damage(100.) < before);
        wielder.expire(90.);
        assert_eq!(wielder.take_damage(100.), before);
    }
}
