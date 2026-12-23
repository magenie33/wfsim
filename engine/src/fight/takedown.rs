// SPDX-License-Identifier: AGPL-3.0-or-later
//! BryskoHound.lua, R79. OnDamaged, DoDischarge and the delayed beam receivers.
use super::*;
use crate::data::abilities::{AbilityEffect, ActiveAbility};
use crate::record::{DamageCallback, Origin};
use crate::rules::geometry::Vec3;

#[derive(Default, Clone, Copy, Debug, PartialEq)]
struct Packet {
    health: f32,
    shield: f32,
}

struct Group {
    time: f32,
    object: u32,
    point: [f32; 3],
}

#[derive(Default)]
struct Buffer {
    packet: Packet,
    history: Vec<Group>,
}

#[wfsim_gas_macro::metered]
impl Buffer {
    /// Proto 12 keeps the first accepted callback and prunes only on grouped hits.
    fn add(&mut self, hit: DamageCallback, fraction: f32, object: u32, melee: bool) {
        let health = hit.health * fraction;
        let shield = hit.shield * fraction;
        if health + shield <= 0.0 { return; }
        if melee || hit.radial {
            let now = hit.at as f32;
            let point = hit.point.unwrap_or_default();
            self.history.retain(|g| g.time + 0.5 >= now);
            for g in self.history.iter().rev() {
                if g.object != object { continue; }
                let [x, y, z] = std::array::from_fn(|i| point[i] - g.point[i]);
                if melee || (x * x + y * y + z * z).sqrt() < 0.1 { return; }
            }
            self.history.push(Group { time: now, object, point });
        }
        self.packet.health += health;
        self.packet.shield += shield;
    }
}

struct Cast {
    start: f64,
    end: f64,
    fraction: f32,
    members: Vec<Option<u32>>,
    next: f64,
    buffer: Buffer,
    shared: Packet,
    pulses: Vec<(usize, f64)>,
}

pub(super) struct Hound {
    seat: Seat,
    radius: f64,
    rng: Rng,
    cast: Option<Cast>,
}

#[wfsim_gas_macro::metered]
fn effect(a: &ActiveAbility) -> Option<f32> {
    a.effects.iter().find_map(|e| match e {
        AbilityEffect::Takedown(v) => Some(*v as f32),
        _ => None,
    })
}

// A continuing update must be strictly later than the previous reference + 1 s.
// Use the simulation's 60 Hz clock for both that update and the yielded beams.
const FRAME: f64 = 1.0 / 60.0;

#[wfsim_gas_macro::metered]
impl Cast {
    fn new(params: &FightParams, bodies: &[Body], radius: f64, start: f64, end: f64, fraction: f32) -> Self {
        let position = |i: usize| {
            let at = bodies[i].state.at;
            params.scene_3d.as_ref().map_or(Vec3([at.x, 0.0, at.y]), |scene| scene.root(i))
        };
        let center = position(0);
        let members = bodies.iter().enumerate().map(|(i, b)| {
            (b.state.phase == Phase::Physical && b.state.health > 0.0
                && crate::rules::space::within(position(i).minus(center).length(), radius))
                .then_some(b.state.generation)
        }).collect();
        Self { start, end, fraction, members, next: start + 61.0 * FRAME,
            buffer: Buffer::default(), shared: Packet::default(), pulses: Vec::new() }
    }

    fn due(&self) -> f64 {
        self.pulses.iter().fold(self.next.min(self.end), |at, &(_, t)| at.min(t))
    }

    fn live(&self, i: usize, body: &Body) -> bool {
        self.members[i] == Some(body.state.generation)
            && body.state.phase == Phase::Physical && body.state.health > 0.0
    }

    fn collect(&mut self, me: &Combatant, events: &[DamageCallback]) {
        for &hit in events {
            if hit.seat != me.seat || hit.at < self.start || hit.at >= self.end
                || self.members.get(hit.body).copied().flatten() != Some(hit.generation)
                || matches!(hit.origin, Origin::Takedown | Origin::DamageLink) { continue; }
            let melee = !hit.radial && me.params.form.is_melee() && matches!(hit.origin,
                Origin::Own | Origin::Multishot | Origin::FollowThrough | Origin::MeleeRadius);
            // The scene supplies one weapon per seat. Its radial and melee hits
            // share a source object. Detached emitters use their own identity.
            let object = match hit.origin {
                Origin::Orb => 1, Origin::Field => 2, Origin::ReloadGrenade => 3,
                Origin::Status => 4, Origin::Arcane => 5, _ => 0,
            };
            self.buffer.add(hit, self.fraction, object, melee);
        }
    }

    fn flush(&mut self, at: f64, bodies: &[Body], rng: &mut Rng) {
        self.next = at + 61.0 * FRAME;
        self.shared = std::mem::take(&mut self.buffer.packet);
        if self.shared.health + self.shared.shield <= 0.0 { return; }
        for (i, b) in bodies.iter().enumerate() {
            if self.live(i, b) {
                let delay = 0.1_f32 + rng.unit() * 0.25;
                self.pulses.push((i, at + (f64::from(delay) / FRAME).ceil() * FRAME));
            }
        }
    }
}

#[wfsim_gas_macro::metered]
impl Hound {
    pub(super) fn open(me: &Combatant, seed: u64) -> Option<Self> {
        let p = me.params;
        let list = p.frame.as_ref().map_or(p.abilities.as_slice(), |f| f.assumed.as_slice());
        let a = list.iter().find(|a| effect(a).is_some())?;
        let card = crate::data::warframes::ability(a.id)?;
        let radius = card.stats.iter().find(|s| s.id == "range")?.value * p.tenno.ability_range;
        Some(Self { seat: me.seat, radius, rng: Rng::new(seed ^ 0x79b5_37d1 ^ me.seat.0 as u64), cast: None })
    }

    pub(super) fn schedule(&mut self, seats: &[Combatant], bodies: &[Body], hits: &[DamageCallback]) -> Option<(usize, f64)> {
        let me = &seats[self.seat.0];
        let list = me.params.abilities_now();
        if let Some((a, fraction)) = list.iter().rev().find_map(|a| effect(a).map(|f| (a, f))) {
            let start = a.starts_at_seconds.max(0.0);
            if self.cast.as_ref().is_none_or(|c| c.start != start) {
                self.cast = Some(Cast::new(me.params, bodies, self.radius, start, a.ends_at_seconds, fraction));
            }
        } else {
            self.cast = None;
        }
        let cast = self.cast.as_mut()?;
        cast.collect(me, hits);
        Some((self.seat.0, cast.due()))
    }

    pub(super) fn step(&mut self, me: &mut Combatant, bodies: &mut [Body], at: f64,
        r: &mut RunResult, rec: &mut crate::record::Record)
    {
        let Some(cast) = self.cast.as_mut() else { return };
        // The shared timeline can add callbacks between scheduling and discharge.
        if let Some(events) = &rec.damage_callbacks { cast.collect(me, events); }
        if let Some(events) = &mut rec.damage_callbacks { events.retain(|e| e.seat != me.seat); }
        if at >= cast.end {
            // Cleanup clears the shared upvalue before a newly requested beam can resume.
            cast.next = f64::INFINITY;
            cast.end = f64::INFINITY;
            cast.members.fill(None);
            cast.pulses.clear();
            cast.buffer = Buffer::default();
            cast.shared = Packet::default();
            return;
        }
        if at >= cast.next { cast.flush(at, bodies, &mut self.rng); }
        while let Some(k) = cast.pulses.iter().position(|&(_, time)| time <= at) {
            let (index, _) = cast.pulses.remove(k);
            if !cast.live(index, &bodies[index]) { continue; }
            deliver(me, &mut bodies[index], index, cast.shared, at, r, rec);
        }
    }
}

#[wfsim_gas_macro::metered]
fn deliver(me: &mut Combatant, b: &mut Body, index: usize, packet: Packet, at: f64,
    r: &mut RunResult, rec: &mut crate::record::Record)
{
    let p = me.params;
    let Some(spec) = p.body(index) else { return };
    let mit = b.debuffs.mitigation(at, p.status_duration_multiplier, p.armor_strip_per_puncture, p.squad.enemy_armor_multiplier);
    let mut breakdown = watching(rec);
    let settled = b.state.apply_drain(packet.health, packet.shield, at, spec.params, &mit, me.seat, breakdown.as_mut());
    r.sources.takedown += settled.effective;
    ledger::settle(r, rec, at, me.seat, index, || DamageType::True, PopKind::Extra, breakdown.as_ref(),
        settled, Some(&b.debuffs), ledger::Clock::Hit,
        || Instance { origin: Origin::Takedown, base: settled.raw, ..Instance::default() });
    r.note_kills(u32::from(settled.killed), at, p.drop_is_in_reach(b.state.at));
    if settled.killed {
        me.gal.bump_on_kill(p, at);
        me.arc.body_kill(me.seat, p, p, at, index, b.state.at, &b.debuffs);
        b.debuffs.on_death(at, me.seat, p.acid_shells, spec.params);
    } else if let Some(pool) = settled.broken {
        push_break_proc(&mut b.debuffs, me.seat, p, at, pool, p, spec.params, &mut b.state,
            &mut me.gal, &mut me.arc, r, rec, &mut me.d.status, 0.0, index);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::abilities::{resolve, AbilityPick, Caster};
    use crate::rules::space::Vec2;

    fn event(body: usize, at: f64, point: [f32; 3]) -> DamageCallback {
        DamageCallback { body, at, point: Some(point), seat: Seat::WIELDER, generation: 0,
            origin: Origin::Own, radial: true, health: 100.0, shield: 20.0 }
    }

    #[test]
    fn grouped_hits_use_the_first_source_and_strict_float32_boundaries() {
        let first = event(0, 0.0, [0.; 3]);
        let second = DamageCallback { health: 20., shield: 0., ..event(1, 0., [0.; 3]) };
        for (a, b, expected) in [(first, second, (50., 10.)), (second, first, (10., 0.))] {
            let mut buf = Buffer::default();
            for hit in [a, b, event(2, 0., [0.; 3])] { buf.add(hit, 0.5, 0, false); }
            assert_eq!((buf.packet.health, buf.packet.shield), expected);
        }
        for (time, point, object, count) in [
            (0.49999, [0.; 3], 0, 1.), (0.5, [0.; 3], 0, 1.), (0.50001, [0.; 3], 0, 2.),
            (0., [0.09999, 0., 0.], 0, 1.), (0., [0.1, 0., 0.], 0, 2.),
            (0., [0.10001, 0., 0.], 0, 2.), (0., [0.07; 3], 0, 2.), (0., [0.; 3], 1, 2.),
        ] {
            let mut buf = Buffer::default();
            buf.add(first, 0.5, 0, false);
            buf.add(event(1, time, point), 0.5, object, false);
            assert_eq!(buf.packet.health, count * 50.);
            assert_eq!(buf.packet.shield, count * 10.);
        }
        let mut buf = Buffer::default();
        for at in [0., 0.3, 0.51] { buf.add(event(0, at, [0.; 3]), 0.5, 0, false); }
        assert_eq!(buf.packet.health, 100.);
        for first_melee in [true, false] {
            let mut buf = Buffer::default();
            buf.add(DamageCallback { radial: !first_melee, ..first }, 0.5, 0, first_melee);
            buf.add(DamageCallback { radial: first_melee, ..event(1, 0., [5.,0.,0.]) }, 0.5, 0, !first_melee);
            assert_eq!(buf.packet.health, if first_melee { 100. } else { 50. });
        }
        for origin in [Origin::Own, Origin::Multishot, Origin::Status] {
            let mut buf = Buffer::default();
            for _ in 0..3 { buf.add(DamageCallback { radial: false, origin, ..first }, 0.5, 0, false); }
            assert_eq!(buf.packet, Packet { health: 150., shield: 30. });
        }
    }

    fn params(strength: f64, duration: f64) -> FightParams {
        let picks = [AbilityPick { id: "takedown", duration_seconds: Some(duration), strength: Some(strength), element: None }];
        let abilities = resolve(&picks, &Caster::default(), "rifle", "primary");
        assert_eq!(abilities.len(), 1);
        let mut p = FightParams {
            abilities, duration_seconds: 1.6, fire_rate: 0.25, unmodded_fire_rate: 0.25,
            arcane: ArcaneFx::none(), base_crit_chance: 0., status_chance: 0.,
            damage: DamageVector::new().with(DamageType::Impact, 100.0),
            body_parts: super::super::tests::mono_body(1.0), ..FightParams::default()
        };
        for x in [2., 8., 9.] {
            p.others.push(crate::formation::FoeSpec { id: format!("body{x}"), params: Foe::training_dummy(),
                body_parts: BodyPart::humanoid(), at: Vec2::new(x, 0.0) });
        }
        p
    }

    #[test]
    fn delayed_beams_share_full_damage_include_source_and_respect_cleanup() {
        for (strength, duration, count, per_body) in [(1., 1.05, 0, 50.), (1., 2., 3, 50.), (2.6, 2., 3, 100.)] {
            let p = params(strength, duration);
            let mut rec = crate::record::Record::window(0., 2., 1000, 0);
            let r = run_once_traced(&p, &mut Rng::new(41), None, &mut rec);
            let silent = run_once(&p, &mut Rng::new(41));
            assert_eq!(r.shots, 1);
            assert_eq!(r.sources.takedown, silent.sources.takedown);
            assert_eq!(r.sources.takedown, count as f64 * per_body);
            assert_eq!(r.procs, 0);
            let mut recipients = Vec::new();
            for e in rec.events() {
                if let crate::record::Kind::Damage(d) = &e.kind {
                    if d.origin == Origin::Takedown {
                        assert!(e.t > 1.1 && e.t < 1.4);
                        assert_eq!(d.effective, per_body);
                        recipients.push(e.subject);
                    }
                }
            }
            recipients.sort();
            assert_eq!(recipients, (0..count).map(Some).collect::<Vec<_>>());
        }
    }

    #[test]
    fn discharge_uses_each_recipients_armor_and_viral() {
        // R83 matrix.json. The caster sends the rounded contributor amount to both bodies.
        for (source, target, own, other) in [
            (0., 0., 100., 100.), (0., 300., 100., 70.),
            (300., 0., 49., 70.), (300., 300., 49., 49.),
        ] {
            let mut p = params(2., 2.);
            p.others.truncate(1);
            p.foe.base_armor = source;
            p.others[0].params.base_armor = target;
            let r = run_once(&p, &mut Rng::new(41));
            assert_eq!(r.shots, 1);
            assert_eq!(r.sources.takedown, own + other);
            assert_eq!(r.taken.by_body().0[1], other);
        }
        let mut p = params(2., 2.);
        p.others.clear();
        p.foe.base_armor = 300.;
        let (mut fight, _) = open(&p, Seat::WIELDER, &mut Rng::new(11), &crate::record::Record::off(), &None);
        let b = &mut fight.bodies[0];
        let mut mit = b.debuffs.mitigation(1.2, 1.0, 0., 0.);
        mit.virus_amp = 2.;
        let hit = b.state.apply_drain(140., 0., 1.2, &p.foe, &mit, Seat::WIELDER, None);
        assert_eq!(hit.effective, 196.);
    }

    #[test]
    fn a_real_explosion_contributes_once_across_all_linked_bodies() {
        let mut p = params(1., 2.);
        p.damage = DamageVector::default();
        p.target_at = Vec2::new(0., 4.);
        p.others.truncate(2);
        for (i, row) in p.others.iter_mut().enumerate() {
            row.at = Vec2::new(i as f64 + 1., 4.);
        }
        let mut radial = super::super::tests::radial_of(0., 0.);
        radial.radius_m = 6.;
        radial.falloff_reduction = 0.;
        p.radial = Some(radial);
        let r = run_once(&p, &mut Rng::new(1));
        assert_eq!(r.sources.radial, 900.);
        assert_eq!(r.sources.takedown, 450.);
        p.tenno.ability_range = 0.125;
        let r = run_once(&p, &mut Rng::new(1));
        assert_eq!(r.sources.takedown, 300.);
    }

    #[test]
    fn drain_channels_use_receiver_layers_and_skip_replacement_bodies() {
        let p = params(1., 2.);
        let (mut fight, me) = open(&p, Seat::WIELDER, &mut Rng::new(11), &crate::record::Record::off(), &None);
        let mut cast = Cast::new(&p, &fight.bodies, 8., 0., 2., 0.5);
        let a = event(0, 0.8, [0.; 3]);
        cast.collect(&me, &[
            DamageCallback { seat: Seat(1), ..a }, DamageCallback { origin: Origin::DamageLink, ..a },
            DamageCallback { origin: Origin::Takedown, ..a }, DamageCallback { health: 0., shield: 0., ..a },
            event(3, 0.8, [0.; 3]),
        ]);
        assert_eq!(cast.buffer.packet, Packet::default());
        cast.collect(&me, &[a]);
        fight.bodies[0].state.generation += 1;
        cast.flush(1.02, &fight.bodies, &mut Rng::new(1));
        assert_eq!(cast.pulses.len(), 2);
        assert_eq!(cast.shared, Packet { health: 50., shield: 10. });
        cast.collect(&me, &[event(1, 1.1, [0.; 3])]);
        assert_eq!(cast.buffer.packet, Packet::default());
        let b = &mut fight.bodies[1];
        let mit = b.debuffs.mitigation(1.2, 1.0, 0., 0.);
        for (og, sh, expected) in [(0., 0., 50.), (0., 200., 60.), (200., 0., 60.)] {
            b.state.overguard = og;
            b.state.shield = sh;
            let settled = b.state.apply_drain(50., 10., 1.2, &p.foe, &mit, Seat::WIELDER, None);
            assert_eq!(settled.effective, expected);
        }
    }
}
