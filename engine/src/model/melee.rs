// SPDX-License-Identifier: AGPL-3.0-or-later
//! Authored melee inputs and their animation events (docs/MELEE.md).

use super::ComboHit;
use serde::Deserialize;

#[wfsim_gas_macro::metered]
fn one_instance() -> u32 { 1 }

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum MeleeCombo {
    Hits(Vec<ComboHit>),
    Timeline(MeleeTimeline),
    Alias { reuse: String },
    Package { tree: String, context: String },
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeleeTimeline {
    pub inputs: Vec<MeleeInput>,
    #[serde(default)]
    pub repeat_from_input: usize,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeleeInput {
    pub actions: Vec<MeleeAction>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeleeAction {
    #[serde(default)]
    pub stationary_frame_sweep: bool,
    pub source: String,
    pub animation: String,
    pub duration_seconds: f64,
    #[serde(default)]
    pub charge: Option<MeleeCharge>,
    pub events: Vec<MeleeEvent>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeleeCharge {
    #[serde(default)]
    pub animation: Option<String>,
    #[serde(default)]
    pub duration_seconds: Option<f64>,
    #[serde(default)]
    pub weapon_heavy: bool,
    #[serde(default)]
    pub weapon_throw: bool,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeleeEventKind { Sweep, Slam, Ranged, Throw, Idle }

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeleeEvent {
    #[serde(default)]
    pub innate_channel_weights: std::collections::BTreeMap<String, f64>,
    #[serde(default)]
    pub profile: Option<String>,
    #[serde(default)]
    pub incarnon_only: bool,
    pub at_seconds: f64,
    pub kind: MeleeEventKind,
    #[serde(default)]
    pub hand: Option<u32>,
    pub multiplier: f64,
    /// Additive CO reference on this contact, in units of unswung weapon damage.
    #[serde(default)]
    pub co_multiplier: Option<f64>,
    pub combo_points: f64,
    #[serde(default = "one_instance")]
    pub hits: u32,
    #[serde(default)]
    pub forced_procs: Vec<String>,
    #[serde(default)]
    pub all_around: bool,
    #[serde(default = "super::one")]
    pub slash_multiplier: f64,
    #[serde(default = "super::one")]
    pub impact_multiplier: f64,
    #[serde(default = "super::one")]
    pub puncture_multiplier: f64,
    #[serde(default = "super::one")]
    pub status_multiplier: f64,
    #[serde(default)]
    pub damage_type_multipliers: std::collections::BTreeMap<String, f64>,
}

/// Derived execution metadata; the authored timeline is the source.
#[derive(Debug, Clone, Copy)]
pub struct MeleeEventTiming {
    /// Local window start and clip duration for frame-sampled stationary sweeps.
    pub stationary_clock: Option<(f64, f64)>,
    pub additive_co_scale: f64,
    pub ground_finisher: bool,
    pub input: usize,
    pub action: usize,
    pub starts_input: bool,
    pub ends_action: bool,
    pub kind: MeleeEventKind,
    pub sweep_ordinal: u16,
    pub sweep_3d: Option<crate::rules::geometry::MeleeClipBinding>,
    pub weapon_charge: bool,
    pub throw_charge: bool,
}

#[wfsim_gas_macro::metered]
impl MeleeCombo {
    pub fn compile(&self) -> Vec<ComboHit> {
        match self {
            Self::Hits(hits) => hits.clone(),
            Self::Timeline(timeline) => timeline.compile(),
            Self::Alias { .. } | Self::Package { .. } => panic!("melee reference needs its catalog context"),
        }
    }

}

#[wfsim_gas_macro::metered]
impl MeleeTimeline {
    /// Lower event gaps onto the scheduler without losing input boundaries.
    pub fn compile(&self) -> Vec<ComboHit> {
        assert!(!self.inputs.is_empty(), "melee timeline needs inputs");
        assert!(self.repeat_from_input < self.inputs.len(), "melee repeat input is out of range");
        let mut script = Vec::new();
        let mut repeat_row = 0;
        for (input, i) in self.inputs.iter().enumerate() {
            if input == self.repeat_from_input { repeat_row = script.len(); }
            let first = script.len();
            assert!(!i.actions.is_empty(), "melee input needs actions");
            for (action, a) in i.actions.iter().enumerate() {
                assert!(!a.source.is_empty() && !a.animation.is_empty(), "melee action needs its source and animation");
                assert!(a.duration_seconds.is_finite() && a.duration_seconds > 0.0, "invalid melee animation duration");
                let charge = a.charge.as_ref().map_or(0.0, |c| {
                    assert!(c.animation.as_ref().is_none_or(|a| !a.is_empty())
                        && (usize::from(c.weapon_heavy) + usize::from(c.weapon_throw) + usize::from(c.duration_seconds.is_some()) == 1)
                        && c.duration_seconds.is_none_or(|t| t.is_finite() && t >= 0.0),
                        "invalid melee charge");
                    c.duration_seconds.unwrap_or(0.0)
                });
                let mut previous = 0.0;
                let idle = MeleeEvent {
                    innate_channel_weights: Default::default(),
                    co_multiplier: None,
                    profile: None,
                    incarnon_only: false,
                    at_seconds: a.duration_seconds, kind: MeleeEventKind::Idle,
                    hand: None, multiplier: 0.0, combo_points: 0.0, hits: 1, forced_procs: Vec::new(),
                    all_around: false, slash_multiplier: 1.0, impact_multiplier: 1.0,
                    puncture_multiplier: 1.0, status_multiplier: 1.0,
                    damage_type_multipliers: Default::default(),
                };
                let events: &[MeleeEvent] = if a.events.is_empty() { std::slice::from_ref(&idle) } else { &a.events };
                let mut sweep_ordinal = 0u16;
                for (event, e) in events.iter().enumerate() {
                    let at = e.at_seconds;
                    assert!(at.is_finite() && at >= previous && at <= a.duration_seconds,
                        "melee events must be ordered inside their animation");
                    assert!(e.multiplier.is_finite() && e.multiplier >= 0.0 && e.combo_points.is_finite() && e.combo_points >= 0.0,
                        "invalid melee event damage or combo points");
                    let additive_co_scale = e.co_multiplier.map_or(1.0, |reference| {
                        assert!(matches!(e.kind, MeleeEventKind::Sweep) && e.multiplier > 0.0
                            && reference.is_finite() && reference >= 0.0, "invalid melee CO reference");
                        reference / e.multiplier
                    });
                    let delta = at - previous;
                    let ends_action = event + 1 == events.len();
                    let recovery = if ends_action { a.duration_seconds - at } else { 0.0 };
                    let slam = matches!(e.kind, MeleeEventKind::Slam);
                    let current_sweep = sweep_ordinal;
                    if matches!(e.kind, MeleeEventKind::Sweep) {
                        sweep_ordinal = sweep_ordinal.saturating_add(1);
                    }
                    script.push(ComboHit {
                        innate_channel_weights: e.innate_channel_weights.clone(),
                        channel_damage: None,
                        profile: e.profile.clone(),
                        incarnon_only: e.incarnon_only,
                        multiplier: if slam { 0.0 } else { e.multiplier },
                        delay_seconds: delta + recovery,
                        hit_delay_seconds: Some(delta),
                        input_end: Some(false),
                        next_swing_index: None,
                        windup_seconds: if event == 0 { charge } else { 0.0 },
                        all_around: e.all_around,
                        hits: e.hits,
                        impact_multiplier: e.impact_multiplier,
                        puncture_multiplier: e.puncture_multiplier,
                        slash_multiplier: e.slash_multiplier,
                        status_multiplier: e.status_multiplier,
                        damage_type_multipliers: e.damage_type_multipliers.clone(),
                        slam_multiplier: slam.then_some(e.multiplier),
                        forced_procs: e.forced_procs.clone(),
                        forced_hits: None,
                        combo_points: e.combo_points,
                        combo_points_base: e.combo_points,
                        sends_shockwave: false,
                        event_timing: Some(MeleeEventTiming {
                            stationary_clock: a.stationary_frame_sweep.then_some((at, a.duration_seconds)),
                            additive_co_scale,
                            ground_finisher: false,
                            input, action, starts_input: script.len() == first, ends_action, kind: e.kind,
                            sweep_ordinal: current_sweep, sweep_3d: None,
                            weapon_charge: event == 0 && a.charge.as_ref().is_some_and(|c| c.weapon_heavy),
                            throw_charge: event == 0 && a.charge.as_ref().is_some_and(|c| c.weapon_throw),
                        }),
                    });
                    previous = at;
                }
            }
            script.last_mut().unwrap().input_end = Some(true);
        }
        script.last_mut().unwrap().next_swing_index = Some(repeat_row);
        script
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeleeDamageField {
    pub heavy_slam: bool,
    pub damage: f64,
    pub radius_m: f64,
    pub seconds: f64,
    pub status_chance: f64,
    pub first_tick: f64,
}

/// Collision geometry of a shard attached to an enemy.
#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize)]
pub struct ShardProxy {
    pub crit_chance: f64,
    pub dimensions: [f64; 3],
    pub offset: [f64; 3],
    pub local_rotation: [f32; 4],
    pub attachment_offset: [f64; 3],
    pub rotation_limits: [f32; 3],
}

/// Conditional melee evolution terms that use the action, recipient or fight clock.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MeleePerks {
    pub slam_slow: Option<(f64, f64, f64)>,
    pub aim_glide_projectile: bool,
    pub aerial_reach: f64,
    pub heavy_kill_puncture: Option<(f64, usize)>,
    pub rapiers: Option<(f64, f64, f64, f64)>,
    pub shard_proxy: Option<ShardProxy>,
    pub shard_weakspot: Option<(f64, f64)>,
    pub shard_blast: Option<(f64, f64, f64)>,
    pub shard_growth: Option<(usize, f64, f64)>,
    pub combo_on_shard: f64,
    pub shard_echo: Option<(f64, f64)>,
    pub finisher_kill_regen: Option<(f64, f64)>,
    pub incarnon_mobility: Option<(f64, f64)>,
    pub finisher_radius: f64,
    pub stance_slam_flat_fraction: f64,
    pub neutral_stun_chance: f64,
    pub finisher_stun_radius: f64,
    pub finisher_knockdown_radius_m: f64,
    pub field: Option<MeleeDamageField>,
    pub slide_slash: Option<(f64, f64)>,
    pub impale_efficiency: Option<(f64, f64, usize)>,
    pub impale_vulnerability: f64,
    pub impale_puncture: usize,
    pub impale: Option<(f64, f64, f64)>,
    pub slide_combo: f64,
    pub finisher_combo: f64,
    pub undamaged_combo: f64,
    pub block_combo_chance: f64,
    pub near_enemy_speed: Option<(f64, f64, usize)>,
    pub final_speed_bonus: f64,
    pub finisher_efficiency: Option<(f64, f64)>,
    pub slide_kill_efficiency: Option<(f64, f64)>,
    pub finisher_combo_chance: Option<(f64, f64)>,
    pub heavy_kill_windup: Option<(f64, f64)>,
}
