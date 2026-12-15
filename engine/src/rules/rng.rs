// SPDX-License-Identifier: AGPL-3.0-or-later
//! Deterministic pseudo-random number generator.
//!
//! One seeded RNG threaded through the whole simulation keeps Monte Carlo runs
//! and golden tests reproducible (the determinism rule in `docs/BUFFS.md`).
//! Native LCG arithmetic; independent stream installation belongs to the scene.

/// Audited native global generator; stream installation is owned by the scene.
#[derive(Debug, Clone, Copy, Default)]
pub struct NativeRng {
    state: u64,
}

#[wfsim_gas_macro::metered]
impl NativeRng {
    const MULTIPLIER: u64 = 0x5851f42d4c957f2d;
    const INCREMENT: u64 = 0x14057b7ef767814f;

    pub fn new(state: u64) -> Self { Self { state } }
    pub fn state(&self) -> u64 { self.state }
    fn advance(&mut self) -> u64 {
        self.state = self.state.wrapping_mul(Self::MULTIPLIER).wrapping_add(Self::INCREMENT);
        self.state
    }
    pub fn unit(&mut self) -> f32 {
        ((self.advance() >> 38) & 0xffffff) as f32 * (1.0_f32 / 16777216.0_f32)
    }
    /// Consume two consecutive draws and return the second one.
    #[inline]
    pub(crate) fn unit_pair(&mut self) -> f32 {
        // Apply x -> a*x + b twice modulo 2^64, skipping the unused first conversion.
        const MUL: u64 = NativeRng::MULTIPLIER.wrapping_mul(NativeRng::MULTIPLIER);
        const ADD: u64 = NativeRng::INCREMENT.wrapping_mul(NativeRng::MULTIPLIER.wrapping_add(1));
        self.state = self.state.wrapping_mul(MUL).wrapping_add(ADD);
        ((self.state >> 38) & 0xffffff) as f32 * (1.0_f32 / 16777216.0_f32)
    }
    pub fn index(&mut self, length: usize) -> usize {
        assert!(length > 0);
        (((self.advance() >> 32) & 0x3fffffff) % length as u64) as usize
    }
    /// Native discrete sample, widened only at the existing calculator boundary.
    pub fn next_f64(&mut self) -> f64 {
        self.unit() as f64
    }

    /// Return true with probability `p` (clamped to `[0, 1]`).
    pub fn chance(&mut self, p: f64) -> bool {
        self.next_f64() < p.clamp(0.0, 1.0)
    }
}

pub type Rng = NativeRng;

/// ONE ENGAGEMENT'S RANDOMNESS, SPLIT SO THAT UNRELATED DECISIONS DO NOT MOVE
/// EACH OTHER.
///
/// Every roll off ONE stream makes the answer to "what does this mod change?"
/// noisier than the mod: a status chance high enough to land a second proc
/// draws one more number to pick its element, and every crit roll, body part
/// and fractional multishot after it is a DIFFERENT number. The fight is
/// re-rolled rather than adjusted, which reads on the page as a lie — a
/// Cold-only build's status chance moved the reported DPS +0.73% where the same
/// build re-seeded eight times spread 2.16%.
///
/// So the streams are split by WHAT IS BEING DECIDED, each derived from the
/// run's own seed:
///
/// * `spine` — what the shot does: fractional multishot, crit tier and
///   promotion, body part, the non-crit multiplier. Nothing else may perturb
///   these.
/// * `status` — whether a hit procs, which element, and the proc-derived rolls.
/// * `extra` — everything conditional on the two above, kept off the spine
///   because it fires a different number of times as the build changes.
///
/// That is common random numbers done where it belongs: not re-using one seed
/// between two builds, which the caller already did, but making the seed mean
/// the same thing in both.
#[derive(Debug, Clone)]
pub struct Draws {
    pub spine: Rng,
    pub status: Rng,
    pub extra: Rng,
    /// WHERE THE PELLET WENT — the spread roll, on a stream of its own.
    ///
    /// Same reason the other three are split: a build that changes only its
    /// accuracy must not re-roll this engagement's crits, and a fight moved
    /// from 0 m to 30 m must not either. It is drawn from ONLY when a shot can
    /// actually miss (a transcribed accuracy, a spread above zero, and a range
    /// above zero), so a point-blank fight advances it never and every number
    /// this engine reported before the arena had a distance is byte-identical.
    pub aim: Rng,
    /// WHICH WAY the pellet went, as against how far — the direction around
    /// the spread cone, on a stream of its own.
    ///
    /// It is separate from `aim` for the ordinary reason (a build that changes
    /// only its accuracy must not re-roll anything else) and for one specific
    /// to it: the direction was drawn from `aim` and only when the weapon was
    /// pointed AWAY from the target, because against ONE body only the
    /// magnitude of a miss decides anything. That stopped being true when a
    /// fight could hold a crowd — which side a grenade landed on decides who is
    /// in the blast — and a fight with a crowd must now draw it always. Off
    /// `aim` that would have shifted every subsequent spread roll; off a stream
    /// of its own it shifts nothing, which is what this split is for.
    pub blast_dir: Rng,
    /// WHAT A BODY LEFT BEHIND — the per-kill ammo drop roll. A meter that
    /// reads drops and a reserve that spends them are two readers of ONE roll,
    /// and a stream of its own is what keeps that roll the same for both.
    pub drops: Rng,
}

#[wfsim_gas_macro::metered]
impl Draws {
    /// Derive the streams from one engagement seed.
    ///
    /// WFSim installs independently mixed streams using the SplitMix seed
    /// avalanche; each installed stream advances with the native LCG.
    /// Game-global installation and cross-consumer stream ownership remain
    /// separate bindings from this deterministic scene policy.
    pub fn new(seed: u64) -> Self {
        let at = |k: u64| {
            let mut z = seed.wrapping_add(k.wrapping_mul(0x9E37_79B9_7F4A_7C15));
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            Rng::new(z ^ (z >> 31))
        };
        Self {
            spine: at(1),
            status: at(2),
            extra: at(3),
            aim: at(4),
            blast_dir: at(5),
            drops: at(6),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_for_a_seed() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..1000 {
            assert_eq!(a.unit(), b.unit());
        }
    }

    #[test]
    fn f64_in_unit_interval() {
        let mut r = Rng::new(1);
        for _ in 0..10_000 {
            let x = r.next_f64();
            assert!((0.0..1.0).contains(&x));
        }
    }

    #[test]
    fn chance_bounds_are_total() {
        let mut r = Rng::new(7);
        assert!(!r.chance(0.0)); // never
        assert!(r.chance(1.0)); // always
    }

    #[test]
    fn chance_frequency_is_roughly_right() {
        let mut r = Rng::new(123);
        let n = 100_000;
        let hits = (0..n).filter(|_| r.chance(0.3)).count();
        let freq = hits as f64 / n as f64;
        assert!((freq - 0.3).abs() < 0.01, "freq was {freq}");
    }
}
