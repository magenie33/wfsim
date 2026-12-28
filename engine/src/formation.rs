// SPDX-License-Identifier: AGPL-3.0-or-later
//! THE FORMATION — more than one body on the floor, and which one is being shot.
//!
//! Deliberately SMALL: a formation is a list of bodies plus the index of the
//! one being aimed at, and the whole of what it decides is WHO. What each body
//! then is — its pools, its armor, its hitboxes, its debuffs — stays exactly
//! what it was for a single target.
//!
//! **ONE TARGET AT A TIME, AND YOU SWITCH ONLY WHEN IT DIES.** "Who do you
//! shoot at" is a PLAY PATTERN, the same class of decision as reload
//! interruption, and docs/UNMODELLED.md is explicit that this repo refuses to
//! invent one. It buys two things: the fight stays CONTINUOUS with the
//! single-target behaviour every golden value rests on, since with one body the
//! policy never fires; and punch-through, explosions and chaining stay pure
//! upside rather than something a re-targeting rule is quietly optimising
//! around. WHICH ONE NEXT is the model's own choice — the NEAREST LIVE body,
//! the only rule that needs no state — and `retarget` is where it lives.
//!
//! A formation does NOT MOVE. Bodies stand where they are put, which is what
//! makes a chain's path fixed (M52) and what the 2D arena assumes.

use crate::rules::math::Portable;
use crate::rules::space::Vec2;

/// HOW MANY BODIES A FORMATION MAY HOLD — fifty.
///
/// DECLARED HERE and read by everyone: the api refuses a longer list and
/// `RunResult::damage_by_body` is sized off it. It is the SIM that pays, which
/// is why the number belongs to the engine — every body is a full target with
/// its own pools, procs and DoTs, and a chain resolves against all of them.
/// FOUR HUNDRED, MEASURED rather than chosen. A cap must clear the size a CROWD
/// RULER needs or the ARENA becomes the thing being measured: the roster's
/// largest blast (the Morgha alt's 12 m) stops growing at 110 bodies on a 19x19
/// and stays there through 21x21 and 23x23, so 361 is where the measurement
/// settles and past it only an infinite-punch-through column keeps growing.
///
/// RAISING IT IS FREE, which had to be checked rather than assumed: `RunResult`
/// is `Copy` and carries a `[f64; MAX_BODIES + 1]`, so the worry was a fixed
/// cost on every single-target fight. At 400 against 50 a one-body engagement
/// costs 0.538 multishot against 0.533 — inside the machine's noise, on a
/// 3.2 KB array a run produces one of.
pub const MAX_BODIES: usize = 650;

/// HOW MANY THINGS MAY ACT IN ONE FIGHT. A squad of four, each with a
/// companion. `RunResult` is `Copy`, so this is 64 bytes on the hot path and
/// the ceiling is stated rather than grown by accident.
pub const MAX_COMBATANTS: usize = 8;

/// One body in the formation, as the caller declares it — everything that
/// makes it a target, and where it stands.
#[derive(Debug, Clone)]
pub struct FoeSpec {
    /// WHO THIS ONE IS, and it is a name rather than a position.
    ///
    /// A formation body was identified only by its index in the list until
    /// 2026-08-17, which is enough for the ENGINE — it reads bodies by index
    /// and always will — and not enough for anything that has to talk ABOUT
    /// one. Every debuff, every pool and every DoT is already this body's own
    /// (`fight::Body`); what was missing was a way to say WHOSE, so a
    /// damage figure, a canvas label and a replay could name the same enemy.
    ///
    /// STABLE ACROSS EDITS: it travels in the scenario, so deleting the body in
    /// front does not rename the one behind. A blank id is filled in by
    /// position at parse time, which is what every scenario written before this
    /// existed means and what keeps them all readable.
    pub id: String,
    pub params: crate::target::Foe,
    /// Where a pellet can land on it and what each spot multiplies.
    pub body_parts: Vec<crate::target::BodyPart>,
    pub at: Vec2,
}

/// ONE BODY'S SPEC, however it is stored — a borrowed view, because the aimed
/// body's fields sit directly on `FightParams` and the rest sit in a `FoeSpec`.
///
/// It exists so that a mechanism reaching body `i` asks ONE question and gets
/// the same shape back whichever of those two it was.
pub(crate) struct BodySpec<'a> {
    /// Who this one is — `FoeSpec::id`, and the aimed body's own name.
    pub(crate) id: &'a str,
    pub(crate) params: &'a crate::target::Foe,
    pub(crate) body_parts: &'a [crate::target::BodyPart],
    pub(crate) at: Vec2,
}

/// The formation as the sim holds it: who is where, and who is being shot.
#[derive(Debug, Clone)]
pub struct Formation {
    pub foes: Vec<FoeSpec>,
    /// Index into `foes` — the body the beam is on. Every other body is
    /// reached only by what SPREADS: a damage radius, a chain, an explosion.
    pub aimed: usize,
}

#[wfsim_gas_macro::metered]
impl Formation {
    /// The single-target arena, which is what this engine has always run.
    /// `Formation::one(..).len() == 1` and the aim policy can never fire.
    pub fn one(params: crate::target::Foe, body_parts: Vec<crate::target::BodyPart>, at: Vec2) -> Self {
        Self { foes: vec![FoeSpec { id: "e1".into(), params, body_parts, at }], aimed: 0 }
    }

    pub fn len(&self) -> usize {
        self.foes.len()
    }
    pub fn is_empty(&self) -> bool {
        self.foes.is_empty()
    }
    /// Where every body stands, in index order — what [`crate::rules::chain::resolve`]
    /// takes.
    pub fn positions(&self) -> Vec<Vec2> {
        self.foes.iter().map(|f| f.at).collect()
    }

    /// WHO TO SHOOT NEXT once the aimed body is down: the nearest LIVE one to
    /// the player, or `None` when the formation is spent.
    ///
    /// `alive` is asked rather than stored because liveness belongs to the run,
    /// not to the layout — the same formation is fought a thousand times in a
    /// Monte Carlo and its bodies stand in the same places every time.
    pub fn retarget(&self, player_at: Vec2, alive: impl Fn(usize) -> bool) -> Option<usize> {
        (0..self.foes.len())
            .filter(|&i| alive(i))
            .min_by(|&a, &b| {
                // Ties by INDEX, for the same reason `rules::chain::resolve` breaks
                // them that way: arbitrary is fine, unstable is not.
                self.foes[a]
                    .at
                    .distance(player_at)
                    .partial_cmp(&self.foes[b].at.distance(player_at))
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then(a.cmp(&b))
            })
    }

    /// A GRID, which is the shape a formation is measured in — `cols x rows` at
    /// `spacing` metres, all of one kind, the front row nearest the player.
    ///
    /// The front row's MIDDLE body is the one aimed at, because that is the one
    /// a player can put a beam on — the centre of a formation is behind it. It
    /// is the fixture MECHANICS §12's numbers are computed against.
    /// THE POSITIONS OF A GRID BUILT AROUND THE BODY BEING AIMED AT, index 0
    /// being that body — the shape a SCENARIO describes.
    ///
    /// [`Self::grid`] takes a front-row corner and makes a whole formation;
    /// this takes the aimed body's own place and lays the rest out around it,
    /// because a fight already knows where its target stands. The front row is
    /// centred on it and every other row is one spacing further along
    /// `forward`, which is the direction the shot travels — so "the shooter is
    /// at the middle of an edge" is not a special case, it is what falls out of
    /// the aim line being perpendicular to the front rank.
    ///
    /// It exists so a benchmark can state a crowd in THREE NUMBERS. 361 bodies
    /// written out is 360 lines nobody can check by reading, and a ruler whose
    /// terms cannot be argued with is not a ruler.
    pub fn grid_around(front_middle: Vec2, forward: Vec2, cols: usize, rows: usize, spacing: f64)
        -> Vec<Vec2>
    {
        let len = forward.x.hypot_portable(forward.y);
        // A zero direction has no grid to build; one row deep is the same
        // arrangement whatever it points at.
        let (fx, fy) = if len > 0.0 { (forward.x / len, forward.y / len) } else { (0.0, 1.0) };
        // ACROSS is the perpendicular, so the front rank faces the shooter.
        let (ax, ay) = (fy, -fx);
        let mut out = Vec::with_capacity(cols * rows);
        for r in 0..rows {
            for c in 0..cols {
                let across = (c as f64 - (cols as f64 - 1.0) / 2.0) * spacing;
                let along = r as f64 * spacing;
                out.push(Vec2::new(
                    front_middle.x + ax * across + fx * along,
                    front_middle.y + ay * across + fy * along,
                ));
            }
        }
        // THE AIMED BODY FIRST, which is the order a scenario wants: its
        // `target_at` is index 0 and `formation` is the rest.
        let aimed = cols / 2;
        out.swap(0, aimed);
        out
    }

    /// A FRONT 180° GOLDEN-ANGLE HALF-RING AROUND THE PLAYER, index 0 being
    /// the aimed body at `player + forward_unit * min_distance`.
    ///
    /// Places `count` bodies total (aimed body plus `count - 1` neighbours) in
    /// the forward half-plane at radial distance `r >= min_distance`, using
    /// `r = (spacing / sqrt(pi)) * sqrt(k)` and skipping any point within
    /// `clearance` metres of the aimed body. Rounding to 1 mm keeps YAML
    /// expansion, JSON payloads and the arena canvas identical.
    pub fn half_ring_around(
        player: Vec2,
        forward: Vec2,
        count: usize,
        spacing: f64,
        min_distance: f64,
        clearance: f64,
    ) -> Vec<Vec2> {
        let len = forward.x.hypot_portable(forward.y);
        let (fx, fy) = if len > 0.0 { (forward.x / len, forward.y / len) } else { (0.0, 1.0) };
        let (rx, ry) = (fy, -fx);
        let round_mm = |v: f64| (v * 1000.0).round() / 1000.0;
        let mut out = Vec::with_capacity(count);
        if count == 0 {
            return out;
        }
        out.push(Vec2::new(
            round_mm(player.x + fx * min_distance),
            round_mm(player.y + fy * min_distance),
        ));
        if count == 1 || spacing <= 0.0 {
            return out;
        }
        let golden = std::f64::consts::PI * (3.0 - 5.0_f64.sqrt());
        let scale = spacing / std::f64::consts::PI.sqrt();
        let mut k: usize = 1;
        while out.len() < count {
            let r = scale * (k as f64).sqrt();
            if r >= min_distance {
                let (s, c) = ((k as f64) * golden).sin_cos_portable();
                let lx = r * s;
                let ly = r * c;
                if ly >= 0.0 && lx.hypot_portable(ly - min_distance) >= clearance {
                    out.push(Vec2::new(
                        round_mm(player.x + rx * lx + fx * ly),
                        round_mm(player.y + ry * lx + fy * ly),
                    ));
                }
            }
            k += 1;
        }
        out
    }

    pub fn grid(
        params: crate::target::Foe,
        body_parts: Vec<crate::target::BodyPart>,
        cols: usize,
        rows: usize,
        spacing: f64,
        front_at: Vec2,
    ) -> Self {
        let mut foes = Vec::with_capacity(cols * rows);
        for r in 0..rows {
            for c in 0..cols {
                foes.push(FoeSpec {
                    id: format!("e{}", r * cols + c + 1),
                    params: params.clone(),
                    body_parts: body_parts.clone(),
                    // x across the front, y away from the player.
                    at: Vec2::new(
                        front_at.x + (c as f64 - (cols as f64 - 1.0) / 2.0) * spacing,
                        front_at.y + r as f64 * spacing,
                    ),
                });
            }
        }
        let aimed = cols / 2;
        Self { foes, aimed }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> (crate::target::Foe, Vec<crate::target::BodyPart>) {
        (
            crate::target::Foe::training_dummy(),
            crate::target::BodyPart::humanoid(),
        )
    }

    /// ONE BODY IS STILL THE FIGHT THIS ENGINE RUNS, and the aim policy cannot
    /// fire in it — which is what keeps every golden value where it is.
    #[test]
    fn a_formation_of_one_is_the_arena_this_engine_has_always_had() {
        let (p, b) = spec();
        let f = Formation::one(p, b, Vec2::new(0.0, 0.4));
        assert_eq!(f.len(), 1);
        assert_eq!(f.aimed, 0);
        assert_eq!(f.positions(), vec![Vec2::new(0.0, 0.4)]);
        // Nobody left once it is down.
        assert_eq!(f.retarget(Vec2::ORIGIN, |_| false), None);
        assert_eq!(f.retarget(Vec2::ORIGIN, |_| true), Some(0));
    }

    /// THE NEAREST LIVE BODY, and it never picks a corpse.
    #[test]
    fn retargeting_takes_the_nearest_body_still_standing() {
        let (p, b) = spec();
        let f = Formation {
            foes: vec![
                FoeSpec { id: String::new(), params: p.clone(), body_parts: b.clone(), at: Vec2::new(0.0, 10.0) },
                FoeSpec { id: String::new(), params: p.clone(), body_parts: b.clone(), at: Vec2::new(0.0, 3.0) },
                FoeSpec { id: String::new(), params: p, body_parts: b, at: Vec2::new(0.0, 6.0) },
            ],
            aimed: 0,
        };
        assert_eq!(f.retarget(Vec2::ORIGIN, |_| true), Some(1));
        // …and with the nearest one down, the next nearest.
        assert_eq!(f.retarget(Vec2::ORIGIN, |i| i != 1), Some(2));
        assert_eq!(f.retarget(Vec2::ORIGIN, |i| i == 0), Some(0));
    }

    /// A GRID PUTS THE AIM ON THE FRONT ROW'S MIDDLE, because the centre of a
    /// formation is behind it and cannot be shot at.
    #[test]
    fn a_grid_is_aimed_at_the_front_rows_middle_body() {
        let (p, b) = spec();
        let f = Formation::grid(p, b, 3, 3, 3.0, Vec2::new(0.0, 5.0));
        assert_eq!(f.len(), 9);
        // Front row is y = 5, and the aimed body is its middle one.
        assert_eq!(f.foes[f.aimed].at, Vec2::new(0.0, 5.0));
        assert_eq!(f.foes[0].at, Vec2::new(-3.0, 5.0));
        assert_eq!(f.foes[2].at, Vec2::new(3.0, 5.0));
        // …and rows go AWAY from the player.
        assert_eq!(f.foes[4].at, Vec2::new(0.0, 8.0));
        assert_eq!(f.foes[8].at, Vec2::new(3.0, 11.0));
    }

    /// …AND THE GRID FEEDS THE CHAIN THE NUMBERS MECHANICS §12 STATES. A 3 x 3
    /// at 3 m under Primed Firestorm is four seeds and 13.15 damage; bare it is
    /// one seed and 3.29. The fixture and the mechanic are asserted together so
    /// neither can drift from the documented figure alone.
    #[test]
    fn the_grid_fixture_reproduces_the_documented_chain_totals() {
        let (p, b) = spec();
        let f = Formation::grid(p, b, 3, 3, 3.0, Vec2::new(0.0, 5.0));
        let torid = crate::rules::chain::Spec { hops: 5, range_m: 7.0, falloff: 0.75, compounds: true, branching: crate::rules::chain::Branching::Serial };
        let at = f.foes[f.aimed].at;
        let total = |radius_m: f64| -> f64 {
            crate::rules::chain::resolve(
                &f.positions(),
                &[f.aimed],
                crate::rules::chain::Splash { at, radius_m },
                torid,
            )
            .iter()
            .map(|i| i.share)
            .sum()
        };
        assert!((total(2.3) - 3.2881).abs() < 1e-3, "{}", total(2.3));
        assert!((total(2.3 * 1.44) - 13.1524).abs() < 1e-3, "{}", total(2.3 * 1.44));
    }

    #[test]
    fn half_ring_around_lays_deterministic_front_golden_angle_crowd() {
        let pts = Formation::half_ring_around(
            Vec2::ORIGIN,
            Vec2::new(0.0, 10.0),
            100,
            3.15,
            10.0,
            2.8,
        );
        assert_eq!(pts.len(), 100);
        assert_eq!(pts[0], Vec2::new(0.0, 10.0));
        for p in &pts[1..] {
            assert!(p.y >= 0.0, "behind player: {p:?}");
            assert!(p.distance(Vec2::ORIGIN) >= 9.999, "inside min distance: {p:?}");
            assert!(p.distance(pts[0]) >= 2.799, "inside aimed clearance: {p:?}");
        }
    }
}
