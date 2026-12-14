// SPDX-License-Identifier: AGPL-3.0-or-later
//! WHAT A WEAPON'S DAMAGE LOOKS LIKE IN SPACE: fields, radials, clusters,
//! ricochets, beams, gauges and the melee combo script.

use super::*;
use crate::rules::math::Portable;
use crate::rules::damage::DamageVector;
use serde::Deserialize;

/// Weapon-authored distance gate on a direct hit's forced Impact.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ImpactProcRange {
    pub beyond_m: Option<f64>,
    pub within_m: Option<f64>,
    #[serde(default)]
    pub scales_with_projectile_speed: bool,
}

#[wfsim_gas_macro::metered]
impl ImpactProcRange {
    pub fn contains(self, distance: f64) -> bool {
        self.beyond_m.is_none_or(|m| distance > m) && self.within_m.is_none_or(|m| distance <= m)
    }
}

/// A projectile leaves one Cold proc per interval along its flight path.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColdTrail {
    pub half_width_m: f64,
    pub height_m: f64,
    pub ground_probe_m: f64,
    pub duration_seconds: f64,
    pub tick_interval_seconds: f64,
}

/// What happens when a second field lands on a target that already has one.
///
/// Weapon DATA, not a global rule — the Torid STACKS (✅ measured, MEASUREMENTS
/// M13) but a future weapon may refresh, and the answer is worth up to ~5x
/// sustained single-target DPS on a 5-round magazine, so it is not a constant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FieldStacking {
    /// N concurrent tick streams, one per grenade — what the Torid does.
    #[default]
    Stack,
    /// One field, re-armed: a second grenade resets duration instead of adding
    /// a stream.
    Refresh,
}

/// A weapon's LINGERING FIELD attack part — an area that persists and TICKS
/// rather than landing once (Torid's Toxin cloud), unmodded. MECHANICS §7.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MeleeFieldScaling {
    pub duration_per_combo: bool,
    pub duration_per_combo_seconds: f64,
    pub tick_rate_from_attack_speed: bool,
    pub radius_from_melee_range: bool,
    pub damage_per_combo: bool,
}

/// A persistent field's base stats and damage rules.
#[derive(Debug, Clone, PartialEq)]
pub struct LingeringBase {
    pub co_from_parent: bool,
    pub melee_scaling: Option<MeleeFieldScaling>,
    pub base_vector: DamageVector,
    pub base_crit_chance: f64,
    pub base_crit_damage: f64,
    pub base_status_chance: f64,
    /// Ticks per second (the data module's `FireRate` for the part: Torid 1).
    pub tick_rate: f64,
    /// How long the field lives (`EffectDuration`: Torid 10 s), from its own
    /// first tick.
    pub duration_seconds: f64,
    /// See [`crate::data::weapons::LingeringSpec::first_tick_delay_seconds`].
    pub first_tick_delay_seconds: f64,
    /// See [`crate::data::weapons::LingeringSpec::forced_procs`] — the field's
    /// OWN, never the direct part's.
    pub forced_procs: crate::rules::damage::ForcedProcs,
    pub radius_m: f64,
    pub falloff_start_m: f64,
    /// Torid's cloud is `reduction 1.0` — damage falls to ZERO at the rim,
    /// unlike the Laetum radial's 0.2.
    pub falloff_reduction: f64,
    pub stacking: FieldStacking,
    /// Does this field take Condition Overload? **Default NO** — the normal
    /// rule is what the mods say on the tin: CO boosts DIRECT hits only, and an
    /// AoE part should get nothing. The Torid's cloud is an ANOMALY that the CO
    /// catalog records with a row of its own ("in theory it
    /// would not get it, but the programmer let it"), so the weapon declares it
    /// rather than the engine assuming every field behaves that way.
    pub takes_condition_overload: bool,
    /// See [`crate::data::weapons::LingeringSpec::elemental_mods_apply`].
    pub elemental_mods_apply: bool,
    /// See [`crate::data::weapons::LingeringSpec::can_crit`].
    pub can_crit: bool,
    /// See [`crate::data::weapons::LingeringSpec::status_mods_apply`].
    pub status_mods_apply: bool,
    /// Whether Primary Compression scales this field's damage.
    pub takes_compression: bool,
}

/// A weapon's radial (explosion) attack part, unmodded.
#[derive(Debug, Clone)]
pub struct RadialBase {
    /// Seconds after contact before this explosion settles.
    pub delay_seconds: f64,
    /// Upper endpoint of a projectile embed timer.
    pub delay_max_seconds: Option<f32>,
    pub base_vector: DamageVector,
    pub base_crit_chance: f64,
    pub base_crit_damage: f64,
    pub base_status_chance: f64,
    /// Where this explosion goes off — see
    /// [`crate::model::BlastKind`]. `Contact` on every weapon but the
    /// handful whose round bores on through and detonates behind what it hit.
    pub blast_kind: crate::model::BlastKind,
    /// Blast radius = the falloff `end` distance.
    pub radius_m: f64,
    /// See [`crate::data::weapons::RadialSpec::takes_blast_radius_mods`].
    pub takes_blast_radius_mods: bool,
    /// See [`crate::data::weapons::RadialSpec::takes_melee_range_mods`].
    pub takes_melee_range_mods: bool,
    /// Linear falloff window and the fraction of damage REMOVED at max
    /// distance: `mult(d) = 1 − reduction × clamp((d−start)/(end−start))`.
    /// Only bites once the sim has targets away from the epicentre.
    pub falloff_start_m: f64,
    pub falloff_reduction: f64,
    /// See [`crate::data::weapons::RadialSpec::forced_procs`] — the EXPLOSION's
    /// own, which is not the direct part's.
    pub forced_procs: crate::rules::damage::ForcedProcs,
    /// Does this explosion take Condition Overload? **Default NO** — the mods
    /// say CO boosts DIRECT hits, so an AoE part is not supposed to receive it
    /// at all. Some entries do anyway, and the CO catalog lists them one at a
    /// time: the Zylok's Incarnon radial has a row reading "Radial hit only
    /// receives CO bonus on target directly hit by bullet", which the sim's
    /// single-target arena always is. Declared per weapon because it is a
    /// per-entry quirk, never a rule (MECHANICS §6).
    pub co_from_direct_hit: bool,
    pub takes_condition_overload: bool,
    /// See [`crate::data::weapons::RadialSpec::takes_multishot`].
    pub takes_multishot: bool,
    /// See [`crate::data::weapons::ExtraHitReads`].
    pub extra_hit_reads: Option<[f64; 3]>,
    /// Whether this radial triggers when the trace or projectile hits an enemy directly.
    pub on_direct_hit: bool,
    /// Whether the melee combo multiplier scales this radial on heavy or stance slams.
    pub combo_scales: bool,
    /// Whether melee base-damage mods reach this radial.
    pub takes_melee_damage_mods: bool,
    /// THE ORIGINAL BASE of this explosion — the radial's own [`WeaponBase::co_base`],
    /// and it needs its own because an evolution can raise what the explosion
    /// DEALS without raising what its CO term reads.
    pub co_base: f64,
}

/// THE BOMBLETS AN EXPLOSION THROWS OUT, unmodded — see
/// [`crate::data::weapons::ClusterSpec`].
///
/// BOTH HALVES ARE A [`RadialBase`] so they resolve through exactly the mod
/// buckets an explosion does, and the CONTACT hit is the one that needs saying:
/// its radius is [`crate::rules::space::BODY_RADIUS_M`], the smallest sphere that
/// means "the body this bomblet touched and nobody else". A radius of ZERO
/// would mean nobody at all — `falloff_at` is exclusive at the edge.
#[derive(Debug, Clone)]
pub struct ClusterBase {
    /// How many bomblets one detonation releases.
    pub count: f64,
    /// The contact hit, per bomblet.
    pub contact: RadialBase,
    /// The bomblet's own explosion.
    pub blast: RadialBase,
    /// Condition Overload class on bomblet direct contact, when active.
    pub contact_co_behavior: Option<crate::model::CoBehavior>,
    /// Unclamped Condition Overload base fraction on bomblet direct contact.
    pub contact_co_base_fraction: Option<f64>,
}

/// THE DAGGER AN OKINA'S INCARNON FORM MAKES OF A KILL, unmodded — see
/// [`crate::data::weapons::SpectralDaggerSpec`]. Both halves are a
/// [`RadialBase`] for the reason the bomblets' are: they resolve through the
/// buckets an explosion does. The STRIKE's radius is one body's.
#[derive(Debug, Clone)]
pub struct SpectralDaggerBase {
    pub strike: RadialBase,
    pub blast: RadialBase,
    /// The infobox's `ShotSpeed` — its flight to the body is a real clock.
    pub speed_mps: f64,
}

/// WHEN A SPECTRAL DAGGER IS MADE AND WHERE IT GOES — the Genesis's half, from
/// EVO1's card (`EvoEffect::SpectralDaggers`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpectralDaggerRules {
    /// *"Up to 6 daggers can be active at once"*.
    pub max_alive: u32,
    /// *"seeks an enemy within 15 meters"*, from the wielder.
    pub seek_range_m: f64,
    /// Minimum post-spawn orbit duration before seeking a target.
    pub orbit_seconds: f64,
    /// Maximum orbit duration when no target stands inside `seek_range_m`.
    pub max_orbit_seconds: f64,
    /// Minimum interval between consecutive dagger spawns.
    pub spawn_stagger_seconds: f64,
    /// *"apply 10 forced Cold stacks to the target"* — the strike's; the
    /// explosion's one is its own `forced_procs`.
    pub forced_cold_stacks: u32,
}

/// THE GRENADES A RELOAD THROWS — see
/// [`crate::data::weapons::ReloadGrenadeSpec`]. Two throws, from empty and
/// partial, each a contact hit and an explosion per grenade.
#[derive(Debug, Clone)]
pub struct ReloadGrenadeBase {
    pub count: u32,
    pub fan_deg: f64,
    pub from_empty_release_share: f64,
    pub partial_release_share: f64,
    pub speed_mps: f64,
    pub gravity_multiplier: f32,
    pub from_empty: GrenadeThrowBase,
    pub partial: GrenadeThrowBase,
    /// The contact's own Condition Overload class, `None` when it takes none.
    pub contact_co: Option<crate::model::CoBehavior>,
}

/// THE BLOB ECONOMY — see [`crate::data::weapons::BlobSpec`].
#[derive(Debug, Clone)]
pub struct BlobBase {
    pub explosion_direct_events: bool,
    pub hit: RadialBase,
    /// Added once per instance, outside the stack multiplier (M127).
    pub flat_base_damage: f64,
    pub cap: u32,
    pub lifespan_seconds: f64,
    /// One stack's explosion, at the one-stack radius.
    pub explosion: RadialBase,
    pub radius_at_cap_m: f64,
}

/// Homing spores released by an embedded detonation, unmodded.
#[derive(Debug, Clone)]
pub struct EmbedSporeBase {
    pub count: u32,
    pub flight_seconds: f64,
    pub compounds_crit: bool,
    pub blast: RadialBase,
}

/// See [`crate::data::weapons::EmbedSpec`].
#[derive(Debug, Clone)]
pub struct EmbedBase {
    pub hit: RadialBase,
    pub body_every_seconds: f64,
    pub body_more_hits: u32,
    pub hover_seconds: Option<f64>,
    pub head_only: bool,
    pub hit_takes_co: bool,
    pub head_after_seconds: f64,
    pub head_explosion_hits: u32,
    pub head_explosion_uses_head_bracket: bool,
    pub detonate_on_host_death: bool,
    pub explosion: RadialBase,
    pub spores: Option<EmbedSporeBase>,
}

/// One throw's grenade, the bomblet's shape.
#[derive(Debug, Clone)]
pub struct GrenadeThrowBase {
    pub contact: RadialBase,
    pub blast: RadialBase,
}

/// THE CO TERM'S BASE, AND THE BASE IT IS A SHARE OF — carried together.
///
/// The FACT is `absolute`: an evolution's flat add leaves it alone, a valence
/// bonus scales it, and it never moves for any other reason. The damage math
/// wants a RATIO, and a ratio is only correct against the base it was derived
/// from — so the two travel as one value and the division happens here rather
/// than at four call sites. A stage whose base differs (a melee swing landing
/// on half the vector, an explosion an evolution raised) says so with
/// [`Self::against`] instead of recomputing a fraction of its own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoBase {
    absolute: f64,
    of: f64,
    stage: CoStage,
    clamped: bool,
}

/// WHICH PART OF AN ATTACK A CO BASE BELONGS TO.
///
/// A stage that reads its OWN base is the rule; one that reads another's is an
/// exception the catalog states per weapon, and [`CoBase::borrowed_for`] is
/// where it gets written down. The tag is checked against the stage actually
/// being resolved, so a fifth stage added by copying the line above it fires in
/// the test suite instead of shipping a silently wrong denominator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoStage {
    /// A non-thrown melee slam evaluates CO on the folded victim-side packet.
    MeleeSlam,
    /// The bullet.
    Direct,
    /// The explosion, which carries its own base — an evolution can raise what
    /// it DEALS without raising what its CO term reads.
    Radial,
    /// A lingering field. The catalog puts the Torid's cloud on the same base
    /// as its main fire, so this one borrows.
    Field,
}

#[wfsim_gas_macro::metered]
impl Default for CoBase {
    /// READS THE WHOLE BASE, which is what a weapon with no catalog row does.
    fn default() -> Self {
        Self { absolute: 1.0, of: 1.0, stage: CoStage::Direct, clamped: true }
    }
}

#[wfsim_gas_macro::metered]
impl CoBase {
    pub fn new(absolute: f64, of: f64, stage: CoStage) -> Self {
        Self { absolute, of, stage, clamped: true }
    }

    /// Build a CO base share that may exceed `1.0` when a child attack reads
    /// its parent's base damage.
    pub fn unclamped(absolute: f64, of: f64, stage: CoStage) -> Self {
        Self { absolute, of, stage, clamped: false }
    }

    /// A term that reads the whole of whatever base it lands on — the direct
    /// hit, which is what a weapon with no catalog row has.
    pub fn whole() -> Self {
        Self::default()
    }

    /// The same, for a part that is not the bullet.
    pub fn whole_for(stage: CoStage) -> Self {
        Self { stage, ..Self::default() }
    }

    /// The share of the base the CO term multiplies. 1 when there is no base
    /// to divide by, which is the same answer an unstated catalog row gives.
    pub fn fraction(self) -> f64 {
        if self.of <= 0.0 {
            1.0
        } else if self.clamped {
            (self.absolute / self.of).min(1.0)
        } else {
            self.absolute / self.of
        }
    }

    /// The base this share is taken of — for a stage that must re-aim it.
    pub fn of(self) -> f64 {
        self.of
    }

    /// THE SAME ABSOLUTE, AGAINST A DIFFERENT DENOMINATOR — for a stage whose
    /// base is not the one this was built from.
    pub fn against(self, of: f64) -> Self {
        Self { of, ..self }
    }

    /// Which stage this base belongs to.
    pub fn stage(self) -> CoStage {
        self.stage
    }

    /// DELIBERATELY READ BY ANOTHER STAGE — the catalog exception, written
    /// down. Only for a part whose row puts it on a base that is not its own;
    /// a part that has its own builds it with [`Self::new`] instead.
    pub fn borrowed_for(self, stage: CoStage) -> Self {
        Self { stage, ..self }
    }
}

#[wfsim_gas_macro::metered]
impl RadialBase {
    /// See [`WeaponBase::co_base_pair`] — paired, never stored.
    pub fn co_base_pair(&self) -> CoBase {
        if self.co_from_direct_hit {
            CoBase::unclamped(self.co_base, self.base_vector.total(), CoStage::Radial)
        } else {
            CoBase::new(self.co_base, self.base_vector.total(), CoStage::Radial)
        }
    }

    /// The share alone, for a reader with no stage to pair it with.
    pub fn co_base_fraction(&self) -> f64 {
        self.co_base_pair().fraction()
    }
}

/// Resolved spread envelope and optional emission geometry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spread {
    pub min_deg: f64,
    pub max_deg: f64,
    pub sampling: Option<crate::model::SpreadSampling>,
}

#[wfsim_gas_macro::metered]
impl Spread {
    /// Can this attack miss at all? A weapon whose AIMED cone is zero cannot —
    /// the Torid's grenade is `0 / 0` and its page says "Pinpoint accuracy" in
    /// words, and every sniper in the roster is `0 / 15`: the first shot goes
    /// exactly where the reticle is, which is what a sniper IS.
    pub fn is_pinpoint(&self) -> bool {
        self.min_deg <= 0.0
    }

    /// Legacy off-axis cone sampling; sampled profiles use `sample`.
    pub fn draw(&self, u: f64) -> f64 {
        self.min_deg * u
    }

    /// An angular bound for the displayed envelope, from the same sampler.
    pub fn max_deviation_deg(&self, envelope: f64) -> f64 {
        let Some(spec) = self.sampling else { return envelope; };
        let phase = if spec.horizontal_ratio >= 0.5 { 0.0 } else { 0.25 };
        Self { min_deg: envelope, ..*self }.sample(1.0, phase, 1.0, 0, 1).0
    }

    /// Elliptical cone sampler: random cone parameter, then an elliptical disk.
    /// RNG initialization, live envelope timing and special emitters are separate.
    pub fn sample(&self, cone: f64, azimuth: f64, radius: f64, index: u32, count: u32) -> (f64, f64) {
        let Some(spec) = self.sampling else { return (self.draw(cone), azimuth); };
        self.sample_disk(spec, cone * self.min_deg, azimuth, radius, index, count)
    }

    pub fn sample_fixed_cone(self, azimuth: f64, radius: f64, index: u32, count: u32) -> (f64, f64) {
        let spec = self.sampling.unwrap_or(crate::model::SpreadSampling {
            horizontal_ratio: 0.5,
            uniform: false,
            hip_min_deg: None,
            hip_max_deg: None,
        });
        self.sample_disk(spec, self.min_deg, azimuth, radius, index, count)
    }

    fn sample_disk(self, spec: crate::model::SpreadSampling, spread: f64, azimuth: f64,
        radius: f64, index: u32, count: u32) -> (f64, f64)
    {
        let angle = spread.clamp(0.0, 179.0).to_radians() * 0.5;
        let uniform = spec.uniform && count > 1;
        let phase = if uniform { f64::from(index) / f64::from(count) } else { azimuth };
        let phi = phase * std::f64::consts::TAU;
        let disk = angle.sin_portable() / angle.cos_portable()
            * if uniform { 1.0 } else { radius.sqrt() };
        let x = spec.horizontal_ratio * disk * phi.cos_portable();
        let y = (1.0 - spec.horizontal_ratio) * disk * phi.sin_portable();
        let deviation = x.hypot_portable(y).atan2_portable(1.0).to_degrees();
        let direction = y.atan2_portable(x).rem_euclid(std::f64::consts::TAU) / std::f64::consts::TAU;
        (deviation, direction)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize)]
pub struct SpreadTiming {
    pub rate: f32,
    pub recovery_rate: f32,
    pub recovery_delay: f32,
    pub exponential: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize)]
pub struct MultishotCone {
    pub cone_deg: f32,
    pub offset_deg: f32,
}

#[wfsim_gas_macro::metered]
impl MultishotCone {
    /// Target-pivoted yaw for multishot iterations >= 1.
    pub fn sample(self, iteration: usize, count: usize, attenuation: f32) -> (f64, f64) {
        let cone = self.cone_deg * attenuation;
        let half = cone * 0.5;
        let yaw_deg = if count <= 2 {
            f64::from(half)
        } else {
            let step = cone / (count - 2) as f32;
            f64::from((iteration - 1) as f32 * step - half + self.offset_deg)
        };
        (yaw_deg.abs(), if yaw_deg >= 0.0 { 0.0 } else { 0.5 })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExtraSpread {
    pub uniform: bool,
    pub extra_deg: f32,
    pub multiplier: f32,
    pub rotation_offset_deg: f32,
    pub rings: [(u8, u8); 4],
    pub ring_count: u8,
}

#[wfsim_gas_macro::metered]
impl ExtraSpread {
    /// Projectile extra-spread sampler when count > 1.
    pub fn sample(
        self,
        spread_deg: f64,
        horizontal_ratio: f64,
        azimuth: f64,
        radius: f64,
        index: u32,
        count: u32,
    ) -> (f64, f64) {
        let rot_phase = f64::from(self.rotation_offset_deg) / 360.0;
        let (ring_deg, phase, radial_scale) = if self.uniform {
            let mut rem_idx = index + 1;
            let mut rem_cnt = count;
            let mut chosen_ring: Option<(usize, u32)> = None;
            for r in 0..usize::from(self.ring_count) {
                let (min_c, max_c) = self.rings[r];
                let cap = if u32::from(max_c) >= rem_cnt {
                    u32::from(max_c)
                } else {
                    u32::from(min_c)
                };
                if cap >= rem_idx {
                    chosen_ring = Some((r, cap));
                    break;
                }
                rem_idx -= cap;
                rem_cnt -= cap;
            }
            let (ring_idx, ring_cap) =
                chosen_ring.unwrap_or((usize::from(self.ring_count).saturating_sub(1), 1));
            let denom = rem_cnt.min(ring_cap).max(1);
            let odd = if rem_cnt % 2 == 1 { 0.5 } else { 0.0 };
            let frac = f64::from(rem_idx) / f64::from(denom) + odd + rot_phase;
            let r_f = ring_idx as f32;
            let deg = f64::from(libm::powf(self.multiplier, r_f))
                * (spread_deg + f64::from(r_f * self.extra_deg));
            (deg, frac, 1.0)
        } else {
            (spread_deg, azimuth + rot_phase, radius.sqrt())
        };
        let angle = ring_deg.clamp(0.0, 179.0).to_radians() * 0.5;
        let phi = phase * std::f64::consts::TAU;
        let disk = angle.sin_portable() / angle.cos_portable() * radial_scale;
        let x = horizontal_ratio * disk * phi.cos_portable();
        let y = (1.0 - horizontal_ratio) * disk * phi.sin_portable();
        let deviation = x.hypot_portable(y).atan2_portable(1.0).to_degrees();
        let direction = y.atan2_portable(x).rem_euclid(std::f64::consts::TAU) / std::f64::consts::TAU;
        (deviation, direction)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BeamSpreadMode {
    Smoothed {
        smooth_time: f32,
        horizontal_ratio: f32,
    },
    ChildQuat {
        horizontal_ratio: f32,
        quats: &'static [[f32; 4]; 4],
    },
    Fan {
        base_deg: f32,
        base_rays: u8,
        atten_max: f32,
        expansion_time: f32,
        reverse: bool,
        force_loop: bool,
        focus_while_aiming: bool,
        inner_ring: bool,
        horizontal_ratio: f32,
    },
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SpreadRuntime {
    pub timing: Option<SpreadTiming>,
    pub inverse: bool,
    pub fan: Option<SpreadFan>,
    pub charge_attenuation: Option<f32>,
    pub extra_floor: Option<f32>,
    pub multishot_cone: Option<MultishotCone>,
    pub first_pellet_pinpoint: bool,
    pub extra_spread: Option<ExtraSpread>,
    pub beam_mode: Option<BeamSpreadMode>,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize)]
pub struct SpreadFan {
    pub start_deg: f32,
    pub end_deg: f32,
    pub vertical: bool,
}

#[wfsim_gas_macro::metered]
impl SpreadFan {
    /// Projectile fan sampler with zero charge rotation.
    pub fn sample(self, index: usize, count: usize, envelope: f64, u: f64) -> (f64, f64) {
        let fraction = (index + 1) as f32 / count as f32;
        let angle = f64::from(self.start_deg + (self.end_deg - self.start_deg) * fraction);
        let jitter = (2.0 * u - 1.0) * envelope;
        let (sin_yaw, cos_yaw) = libm::sincos(angle.to_radians());
        let (sin_pitch, cos_pitch) = libm::sincos(jitter.to_radians());
        let (x, y) = (sin_yaw, -sin_pitch * cos_yaw);
        let (x, y) = if self.vertical { (-y, x) } else { (x, y) };
        let deviation = x.hypot_portable(y).atan2_portable(cos_pitch * cos_yaw).to_degrees();
        let phase = y.atan2_portable(x).rem_euclid(std::f64::consts::TAU) / std::f64::consts::TAU;
        (deviation, phase)
    }
}

/// Unmodified envelope and the upgrade bracket shared by panel and emission.
#[derive(Debug, Clone, Copy)]
pub struct SpreadScaling {
    pub base: Spread,
    pub accuracy_bonus: f64,
    pub added_spread: f64,
    pub runtime: SpreadRuntime,
}

#[wfsim_gas_macro::metered]
impl SpreadScaling {
    pub fn factor(self, live_accuracy: f64) -> f64 {
        1.0 - (self.accuracy_bonus + live_accuracy)
    }

    pub fn resolved(self, live_accuracy: f64) -> Spread {
        let factor = self.factor(live_accuracy);
        Spread {
            min_deg: (self.base.min_deg * factor + self.added_spread).max(0.0),
            max_deg: (self.base.max_deg * factor + self.added_spread).max(0.0),
            ..self.base
        }
    }
}

/// DIRECT-hit damage falloff, resolved: full damage inside `start_m`, decaying
/// linearly to `keep` of it at `end_m` and flat beyond.
///
/// `keep` is the fraction KEPT, and it is the COMPLEMENT of DE's `Reduction`,
/// which is the fraction removed: Hek's 0.8 is the page's *"100% to 20%"*. The
/// data states DE's number, as every radial's `falloff_reduction` does, and this
/// is the one place it is turned round; see [`crate::model::FalloffSpec`].
///
/// THE WINDOW IS SCALED BY PROJECTILE SPEED, which is the first thing that
/// bucket has ever been worth. Wiki (`Projectile Speed`), verbatim: *"Mods
/// including Rivens that have positive or negative Projectile speeds will
/// affect a weapon's entire Damage Falloff range accordingly"* — and, from the
/// other side, *"Hitscan weapons that do not list Damage Falloff values in
/// their UI are completely unaffected by Projectile Speed modifications"*. So a
/// weapon without a falloff takes nothing from the stat, which is exactly this
/// struct being `None`.
#[derive(Debug, Clone, Copy)]
pub struct Falloff {
    pub start_m: f64,
    pub end_m: f64,
    /// Fraction of damage KEPT at `end_m` and beyond.
    pub keep: f64,
    /// Non-positive projectile speed multiplier collapses the ramp to `keep`.
    pub zero_speed: bool,
    pub points: [Option<super::FalloffPoint>; 4],
}

#[wfsim_gas_macro::metered]
impl Falloff {
    pub fn from_spec(spec: &super::FalloffSpec, projectile_speed_multiplier: f64) -> Self {
        assert!(spec.points.len() <= 4, "falloff supports at most four intermediate points");
        let zero_speed = projectile_speed_multiplier <= 0.0;
        let ps = projectile_speed_multiplier.max(0.0);
        let mut points = [None; 4];
        let mut distance = spec.start_m;
        let mut multiplier = 1.0;
        for (index, point) in spec.points.iter().enumerate() {
            assert!(point.distance_m.is_finite()
                && point.distance_m >= distance && point.distance_m <= spec.end_m
                && point.damage_multiplier.is_finite()
                && point.damage_multiplier <= multiplier
                && point.damage_multiplier >= 1.0 - spec.reduction,
                "falloff points must descend inside their endpoints");
            points[index] = Some(super::FalloffPoint {
                distance_m: point.distance_m * ps,
                damage_multiplier: point.damage_multiplier,
            });
            distance = point.distance_m;
            multiplier = point.damage_multiplier;
        }
        Self {
            start_m: spec.start_m * ps,
            end_m: spec.end_m * ps,
            keep: 1.0 - spec.reduction,
            zero_speed,
            points,
        }
    }

    /// The multiplier on a direct hit that travelled `d` metres.
    pub fn factor(&self, d: f64) -> f64 {
        if self.zero_speed {
            return self.keep;
        }
        if self.points[0].is_none() {
            if d <= self.start_m {
                return self.keep.max(1.0);
            }
            if d >= self.end_m {
                return self.keep;
            }
            if self.end_m <= self.start_m {
                return self.keep.max(1.0 - self.start_m);
            }
            let t = (d - self.start_m) / (self.end_m - self.start_m);
            return self.keep.max(1.0 - t);
        }
        if d <= self.start_m {
            return 1.0;
        }
        if d >= self.end_m || self.end_m <= self.start_m {
            return self.keep;
        }
        let mut distance = self.start_m;
        let mut multiplier = 1.0;
        for point in self.points.iter().flatten() {
            if d < point.distance_m {
                let t = (d - distance) / (point.distance_m - distance);
                return multiplier + (point.damage_multiplier - multiplier) * t;
            }
            distance = point.distance_m;
            multiplier = point.damage_multiplier;
        }
        let t = (d - distance) / (self.end_m - distance);
        multiplier + (self.keep - multiplier) * t
    }
}

/// A THROWN GLAIVE'S BOUNCES, unmodded — see `data::weapons::ThrownBounceSpec`.
#[derive(Debug, Clone)]
pub struct ThrownBounceBase {
    /// Bodies it may turn off, the one it was thrown into included.
    pub bounces: u32,
    pub explosion_chance: f64,
    /// The Bounce Explosion, unmodded.
    pub explosion: RadialBase,
}

/// A BOUNCING PROJECTILE'S GEOMETRY — shape, not a damage part, exactly like
/// [`BeamGeometry`]. What a bounce DEALS is the attack's own collision and the
/// attack's own radial arriving again; this says only how many and how far.
#[derive(Debug, Clone, Copy)]
pub struct Ricochet {
    pub reflects_from_surfaces: bool,
    pub walls_only: bool,
    pub weakpoint_only: bool,
    /// Per-hop ricochet activation probability.
    pub chance: f64,
    /// Bounces after the first collision — one on the Drakgoon, whose page
    /// gives *"Shots bounce once"*.
    pub bounces: u32,
    /// The chance a bounce lands on a head. A bounce is not aimed, so the
    /// scenario's `headshot_pct` does not decide it.
    pub headshot_chance: f64,
    pub damage_scale: f64,
    /// How far a bounce may reach. `f64::INFINITY` when the data states none —
    /// the count is then the only limit, which is the only limit the page has.
    pub range_m: f64,
}

/// Contact detonations and reflections for a finite-lived projectile.
#[derive(Debug, Clone, Copy, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReboundBlast {
    /// A resolved ballistic profile supplies the reflection limit when available.
    #[serde(default)]
    pub reflections: u32,
    pub lifetime_seconds: f64,
    pub restitution: f64,
    #[serde(default)]
    pub start_life_on_impact: bool,
}

/// A continuous beam's GEOMETRY — shape, not a damage part. Carried so
/// Firestorm has a radius to scale and the multi-target model has its inputs;
/// the single-target arena reads none of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeamGeometry {
    pub ramp: Option<crate::model::BeamRampSpec>,
    pub range_m: f64,
    /// The impact sphere. Firestorm (Primed) enlarges it.
    pub damage_radius_m: f64,
    /// The sphere does NOT take multishot; only the direct target does.
    pub radius_takes_multishot: bool,
    pub chain_hops: u32,
    pub chain_range_m: f64,
    /// Each hop deals this fraction of the hop before it — or of the MAIN beam
    /// when `chain_compounds` is false, which is the Kuva Nukor's shape.
    pub chain_damage_per_hop: f64,
    pub chain_compounds: bool,
    /// A fan starts at the last direct contact and excludes every direct hit.
    pub chain_fanout: bool,
    pub chain_takes_multishot: bool,
    /// Does every chain NODE carry a sphere too? UNVERIFIED (MEASUREMENTS
    /// M15) — one line of weapon data so a measurement flips it.
    pub chain_nodes_have_radius: bool,
    /// BEAMS THAT AIM THEMSELVES — `rules::chain::Acquire`. 1 is an ordinary weapon
    /// and the aimed body is one of the count, never extra to it.
    pub beams_count: u32,
    pub beams_acquire_deg: f64,
    pub beams_range_m: f64,
}

/// The Incarnon form's charge economy, for the panel's stat display (see
/// [`WeaponBase::incarnon`]). All times are UNMODDED bases.
#[derive(Debug, Clone, Copy)]
pub struct GaugeForm {
    /// One alternate shot per full gauge, using the ordinary magazine.
    pub single_shot: bool,
    /// Fixed charge capacity ("Max Charges") — magazine mods are inert.
    pub max_charges: f64,
    /// WHAT fills the gauge. Not cosmetic: the Zariman pistols count weak-point
    /// hits, the Torid counts plain direct hits — "Angstrum Incarnon Genesis
    /// and Torid Incarnon Genesis are instead charged through direct hits"
    /// (wiki Incarnon). Either way it is PER PELLET: "Individual Multishot
    /// bullets can build charges."
    pub charge_on: ChargeOn,
    /// Hits of `charge_on` needed to fill the gauge, UNMODIFIED by evolutions
    /// (Dual Toxocyst 9, Laetum 12, Torid 5). `charge_rate` below shortens it.
    pub charges_to_fill: f64,
    /// Unmodded entry ModeSwitchTime from the base profile.
    pub transmute_in: f64,
    /// Unmodded exit ModeSwitchTime from the transformed profile.
    pub transmute_out: f64,
    /// Extra gauge fill rate from evolutions (Incarnon Efficiency: +0.5).
    /// Weakpoint hits build `1 + charge_rate` times the charge, so the
    /// hits needed to fill the gauge divide by that factor.
    pub charge_rate: f64,
}

/// Which hits build an Incarnon gauge (weapon data, never assumed).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChargeOn {
    /// Weak-point hits only — the Zariman weapons (Dual Toxocyst, Laetum).
    /// A radial/field instance can never contribute: it has no hit location.
    #[default]
    WeakpointHits,
    /// Any direct hit on an enemy (Torid: 5 fill it). Its Toxin cloud is NOT a
    /// direct hit and does not charge — the wiki says so outright ("Torid's
    /// poison cloud does not build charges") and a 37.0 patch note fixed the
    /// case where it did.
    DirectHits,
    /// One unit per body contact, two per weak point; ten units fill five charges.
    HitsAndWeakpoints,
    /// Kills, not hits — the Mausolon and the Cortege, whose alt-fire is a
    /// thing you EARN rather than hold: "Getting 5 kills with the Mausolon's
    /// primary fire will unlock an Alternate Fire", and after firing it
    /// "additional kills are needed to recharge the laser" (wiki Mausolon;
    /// the Cortege page carries the same sentence).
    ///
    /// This is the first gauge whose source is not a hit, and it is why the
    /// count is a MARK rather than a per-shot delta: a hit lands inside the
    /// shot that caused it, a kill can land on a status tick between two.
    Kills,
}

/// WHERE AN EXPLOSION GOES OFF, which is the difference between a weapon that
/// may be given punch through and one that may not.
///
/// The owner named the problem: a Burston Prime Incarnon carries a
/// blast on the card and *"actually punches through"* in game, its round going
/// off BEHIND the enemy it passed — and its blast takes no multishot either, so
/// he called it a FAKE AoE and asked for it to be a type rather than a pile of
/// exceptions. This is that type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BlastKind {
    /// Detonates on the first thing it touches — a grenade, a rocket, a
    /// speargun's spear. This is a TRUE area-of-effect attack, so the punch
    /// through page's class rule applies to it and no mod may give it any.
    #[default]
    Contact,
    /// Bores through bodies while its punch-through budget lasts and detonates
    /// where the FLIGHT ends — so it is not an area-of-effect projectile in the
    /// sense that rule means, and punch-through mods work on it normally.
    ///
    /// TWO CONSEQUENCES, and the second is the surprising one. Punch through
    /// buys more DIRECT hits, as on any other weapon; and it moves the
    /// explosion DOWN THE LINE — onto whichever body the round cannot get out
    /// of, which in a crowd is deeper and better and against a lone enemy is
    /// past it and worse. `rules::space::dissipation_point` is the geometry.
    Terminal,
    /// A GROUND SLAM: the sphere is centred on the WIELDER'S OWN FEET, not on
    /// anything the attack touched.
    ///
    /// Its own kind rather than a flag because it answers the same question the
    /// other two do — where is the epicentre — and answering it with a third
    /// variant is what keeps `detonation` a total function of the kind. Nothing
    /// is aimed at, nothing flies, and nothing has to be hit for it to go off,
    /// which is also why a slam is the one melee mode that works at any range.
    Slam,
    /// A GLAIVE DETONATED IN FLIGHT, wherever the wielder chooses to set it off
    /// — so this fight chooses: the point on the throw's line, at or past the
    /// body it struck and inside its flight range, that catches the most living
    /// bodies (`rules::space::best_detonation`). It goes off only when the
    /// action list presses `detonate`; a throw nobody detonates explodes not at
    /// all. Not a contact blast: the throw itself takes punch-through mods.
    InFlight,
}

/// ONE SWING OF A STANCE COMBO.
///
/// A stance publishes a SEQUENCE — Crushing Ruin's neutral combo is
/// `400% -> 200% -> 300% -> 500% -> 100%` — and every gun in this roster fires
/// one identical shot on a loop, so this is the first attack in the file whose
/// damage and cadence both move from swing to swing.
///
/// TWO NUMBERS THE WIKI PUBLISHES, AND A THIRD IT IMPLIES. It gives the
/// per-swing multiplier and a per-combo "average damage per second", so the
/// combo's own DURATION is `sum(multipliers) / average` — 1500% at 466.7%/s is
/// 3.214 s for Raging Whirlwind. That is derived rather than guessed, which is
/// the only reason this can be transcribed at all: nothing published states a
/// swing's animation length directly.
#[derive(Debug, Clone, Deserialize)]
pub struct ComboHit {
    #[serde(default)]
    pub innate_channel_weights: std::collections::BTreeMap<String, f64>,
    #[serde(skip)]
    pub channel_damage: Option<std::sync::Arc<crate::rules::damage::DamageVector>>,
    #[serde(default)]
    pub profile: Option<String>,
    #[serde(default)]
    pub incarnon_only: bool,
    /// Present only on rows compiled from an input/action timeline.
    #[serde(skip)]
    pub event_timing: Option<crate::model::MeleeEventTiming>,
    /// The stance damage multiplier, as a FRACTION (400% -> 4.0).
    ///
    /// DAMAGE ONLY. What the swing earns the counter is `combo_points`, a
    /// separate number the game sets per attack.
    pub multiplier: f64,
    /// Seconds from this row's start to the next row, at 1.0x attack speed.
    ///
    /// The ANIMATION, and attack speed shortens it. It does NOT include the
    /// wind-up below, which is a separate clock scaled by a separate bucket.
    pub delay_seconds: f64,
    /// Contact within this row's animation, before attack-speed scaling.
    /// None preserves the untimed script's immediate hit.
    #[serde(default)]
    pub hit_delay_seconds: Option<f64>,
    /// Whether this hit closes an input. Untimed scripts infer it from delay.
    #[serde(default)]
    pub input_end: Option<bool>,
    /// The final row's loop target; an opener can lead into a repeating suffix.
    #[serde(default)]
    pub next_swing_index: Option<usize>,
    /// THE CHARGE BEFORE A HEAVY SWING, in seconds at 1.0x wind-up speed.
    ///
    /// A SEPARATE CLOCK, because DE says so: *"Increasing melee attack speed
    /// does not reduce the wind-up time; rather, it reduces the interval
    /// between heavy attacks"* (wiki, Melee). Four cards move it and none of
    /// them moves attack speed — Killing Blow, Amalgam Organ Shatter, and two
    /// of the Magistar's own evolutions — so a model with one delay could not
    /// pay any of them without also shortening every light swing.
    ///
    /// Zero on every light swing and on every gun.
    #[serde(default)]
    pub windup_seconds: f64,
    /// Does it reach every body in range rather than the one in front?
    ///
    /// `Types = { "360" }` in the wiki's own `Module:Stances/data`. It is a
    /// SPATIAL fact and the only thing that makes a combo mode worth anything
    /// in a crowd, since Follow Through walks a line and this does not.
    ///
    /// THE MODULE HAS FIVE TYPES AND THIS MODELS TWO OF THEM. `"360"` is here;
    /// `"Sweep"`, `"Thrust"` and the empty string all become the forward
    /// 90-degree arc (`fight::MELEE_ARC_DEG`), which is wide for a thrust and
    /// narrow for a sweep; `"Ranged"` and `"Slam"` are different mechanics and
    /// have their own fields. Declared on every melee entry.
    #[serde(default)]
    pub all_around: bool,
    /// HOW MANY TIMES THIS SWING LANDS.
    ///
    /// `Hits = { 1, 2 }` in the module: Crushing Ruin's forward combo lands its
    /// second 100% TWICE, and Shattered Village lands two 50% spins per attack.
    /// Each is a separate instance — its own crit roll, its own status roll,
    /// its own combo point — which is why this is a count rather than a
    /// multiplier on the damage.
    #[serde(default = "one_hit")]
    pub hits: u32,
    /// A BONUS TO THE IMPACT COMPONENT of this swing alone.
    ///
    /// `ImpactMultiplier = { 1.5 }` in the module — Crushing Ruin marks three
    /// of its swings — and it is a different thing from a forced Knockback
    /// proc, which several of the same swings ALSO carry. On a Magistar (168 of
    /// 210 Impact) a 1.5 takes the swing to 1.4x overall.
    ///
    /// IMPACT NEVER COMBINES, so scaling the finished vector's Impact component
    /// is exact rather than an approximation: no elemental hierarchy can have
    /// consumed it on the way.
    #[serde(default = "one")]
    pub impact_multiplier: f64,
    #[serde(default = "one")]
    pub puncture_multiplier: f64,
    /// Per-swing ProcAtten, separate from the weapon's status mod bucket.
    #[serde(default = "one")]
    pub status_multiplier: f64,
    /// DamagePctAtten on resolved damage types, including elemental damage.
    #[serde(default)]
    pub damage_type_multipliers: std::collections::BTreeMap<String, f64>,
    /// A BONUS TO THE SLASH COMPONENT of this swing alone.
    ///
    /// `SlashMultiplier = { 1.25 }` in the module — Sovereign Outcast marks one
    /// swing of Villain Rule — and it is the same mechanism as the Impact bonus
    /// above on the other physical type. Exact for the same reason: Slash never
    /// combines into an element either, so nothing can have consumed it on the
    /// way.
    #[serde(default = "one")]
    pub slash_multiplier: f64,
    /// …AND THE SLAM SOME COMBOS END ON, as a multiple of the weapon's own.
    ///
    /// `Types = { "", "Slam" }` with `Dmg = { 500, 100 }`: the last attack of
    /// three of Crushing Ruin's four combos is a swing AND a slam, and the slam
    /// is the only thing a combo mode has that reaches past the weapon's reach.
    /// `None` on an ordinary swing.
    #[serde(default)]
    pub slam_multiplier: Option<f64>,
    /// WHAT THIS SWING APPLIES WHATEVER THE ROLL SAYS.
    ///
    /// ONE LIST FOR TWO MECHANISMS, because the stance table is one column:
    /// Crushing Ruin marks its first swing forced Impact and its last forced
    /// Knockdown, and a reader transcribing the table should not have to know
    /// that one of those is a DAMAGE TYPE competing for the proc roll and the
    /// other is an INDEPENDENT proc that never does. The split is made where
    /// the swing lands (`ComboHit::split_forced`), which is the one place that
    /// has both machines in front of it.
    #[serde(default)]
    pub forced_procs: Vec<String>,
    /// HOW MANY OF `hits` CARRY `forced_procs`, when not all of them do.
    /// `Procs = { "Slash", "", "Slash", "", "Stagger" }` on Hysteria's heavy is
    /// two of five; the row lands at one moment, so which two is no question.
    #[serde(default)]
    pub forced_hits: Option<u32>,
    /// COMBO POINTS ONE INSTANCE OF THIS SWING EARNS — its own number, set beside
    /// its damage and REQUIRED, because the game sets it per attack: Hysteria's
    /// follow no rule of the multiplier (MEASUREMENTS M95). An unmeasured row is
    /// filled from the wiki's rule (see notes: combo_points_from_multiplier).
    pub combo_points: f64,
    /// HOW MANY OF THOSE POINTS ARE BASE POINTS — the unit every combo chance
    /// acts on (MEASUREMENTS M97). An ordinary weapon's stance: all of them. An
    /// Exalted stance: one per hit, the rest riding along. Zero on a row of a
    /// form that spends the counter, which earns nothing.
    pub combo_points_base: f64,
    /// Does this row's slam send the weapon's [`crate::model::Shockwave`]?
    /// Set by `resolve` on a combo's LAST row when it is a slam and the form
    /// declares one — never written in data.
    #[serde(skip)]
    pub sends_shockwave: bool,
}

#[wfsim_gas_macro::metered]
fn one_hit() -> u32 {
    1
}

#[wfsim_gas_macro::metered]
impl ComboHit {
    /// The repeating suffix, excluding any one-time opening inputs.
    pub fn repeating(script: &[Self]) -> &[Self] {
        let start = script.last().and_then(|h| h.next_swing_index).unwrap_or(0);
        &script[start..]
    }

    pub fn ends_input(&self) -> bool {
        self.input_end.unwrap_or(self.delay_seconds > 0.0)
    }

    /// The two kinds of forced proc this swing carries, told apart by name.
    ///
    /// A name the engine does not know is a LOUD failure rather than a silent
    /// drop: a stance table transcribed with a typo would otherwise ship a
    /// swing that forces nothing and reads as merely weak.
    pub fn split_forced(&self) -> (Vec<crate::rules::damage::DamageType>, Vec<&'static str>) {
        let mut types = Vec::new();
        let mut independent = Vec::new();
        for p in &self.forced_procs {
            if let Some(ty) = crate::rules::damage::DamageType::from_name(p) {
                types.push(ty);
            } else {
                match p.as_str() {
                    "lifted" => independent.push("lifted"),
                    "knockdown" => independent.push("knockdown"),
                    "ragdoll" => independent.push("ragdoll"),
                    "big_stagger" => independent.push("big_stagger"),
                    other => panic!(
                        "combo swing forces `{other}`, which is neither a damage type nor an                          independent proc the engine implements (`lifted`, `knockdown`)"
                    ),
                }
            }
        }
        (types, independent)
    }
}

/// A continuous weapon's damage RAMP — wiki Continuous_Weapon, verbatim:
/// "Initial damage starts at a lower percentage, and ramps up to 100% of its
/// damage over 0.6 seconds of hitting a target. 0.8 seconds after the weapon
/// stops hitting a target, the damage decays back to its initial point over 2
/// seconds. For most weapons, this lower percentage is 20%."
///
/// The floor is PER WEAPON — the same page lists exceptions (Convectrix 60/80%,
/// Phage 70%, Embolist 30%), and the roster now has one: Phantasma Prime ramps
/// "from 15% to 100%", not from 20%. So this constant is the DEFAULT the
/// sentence gives ("for most weapons"), and a weapon that disagrees says so in
/// its own file (`beam_ramp_floor`).
pub const BEAM_RAMP_FLOOR: f64 = 0.20;
pub const BEAM_RAMP_SECONDS: f64 = 0.6;
pub const BEAM_DECAY_DELAY: f64 = 0.8;
pub const BEAM_DECAY_SECONDS: f64 = 2.0;
