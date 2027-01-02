// SPDX-License-Identifier: AGPL-3.0-or-later
//! DATA-DRIVEN WEAPON PASSIVE AND SIGNATURE RULES (`WeaponSpec::bespoke`).

use crate::model::{BuffDecay, BuffGrant, BuffTrigger, ClearedBy, StackingBuff};
use crate::rules::damage::DamageType;
use serde::Deserialize;

/// Consecutive-shot pellet and ammo spool (Kohm family).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PelletSpoolSpec {
    pub initial_pellets: u32,
    pub max_pellets: u32,
    pub ammo_divisor: u32,
}

#[wfsim_gas_macro::metered]
impl PelletSpoolSpec {
    pub fn pellets_at(self, consecutive_shots: f64) -> u32 {
        let step = consecutive_shots.floor().max(0.0) as u32;
        self.initial_pellets.saturating_add(step).min(self.max_pellets.max(1))
    }

    /// Preview the whole debit and the remainder to commit on firing (MEASUREMENTS,
    /// U45-PELLET-SPOOL-AMMO-01). Keep both operations in f32. At five pellets
    /// the eighth shot can land just below two, so rounding up loses a shot.
    pub fn ammo_debit(self, pellets: u32, carry: f32) -> (f64, f32) {
        let per_shot = (pellets as f32 / self.ammo_divisor.max(1) as f32).max(1.0);
        let total = carry + per_shot;
        let whole = total as u32;
        (f64::from(whole), total - whole as f32)
    }
}

/// Active reload window granting elemental Heat rounds for the fresh magazine.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PerfectReloadSpec {
    pub window_pct: f64,
    pub heat_damage_bonus: f64,
    #[serde(default)]
    pub forces_heat_proc: bool,
}

/// Scoped shot-combo counter declared on a non-sniper weapon (Buzlok).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScopedComboSpec {
    pub min: u32,
    pub duration_seconds: f64,
    #[serde(default)]
    pub resets_completely: bool,
}

/// Critical hit roll that sets the next landing pellet's status chance.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SuperStatusSpec {
    pub chance: f64,
    pub status_chance: f64,
}

/// Spores spread to nearby bodies when a hit enemy dies.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SporeOnKillSpec {
    pub targets: u32,
    pub range_m: f64,
    pub duration_seconds: f64,
    pub damage_multiplier: f64,
}

/// Non-refreshing frenzy granted on inflicting any status effect (Lesion).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatusFrenzySpec {
    pub duration_seconds: f64,
    pub attack_speed_multiplier: f64,
    pub flat_status_chance: f64,
    pub toxin_damage_bonus: f64,
}

/// Kill-streak charge granting follow-through and flat status to the next hits.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VendettaSpec {
    pub kills_required: u32,
    pub enhanced_attacks: u32,
    pub follow_through_bonus: f64,
    pub flat_status_chance: f64,
}

/// Heavy-attack kill buff whose duration scales with spent combo tier.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeavyKillSpeedSpec {
    pub fire_rate_bonus: f64,
    pub base_duration_seconds: f64,
    pub duration_per_combo_tier_seconds: f64,
}

/// Non-slam kills charge the next slam's damage and blast radius.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlamCapacitorSpec {
    pub max_stacks: u32,
    pub damage_bonus_per_stack: f64,
    pub radius_per_stack_m: f64,
}

/// Kill-charged homing soul projectiles released on a slide attack (Tatsu family).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoulSwarmSpec {
    pub max_charges: u32,
    #[serde(default)]
    pub signature_max_charges: u32,
    #[serde(default)]
    pub signature_warframes: Vec<String>,
    pub profile: String,
}

#[wfsim_gas_macro::metered]
impl SoulSwarmSpec {
    pub fn cap_for(&self, tenno_id: &str) -> u32 {
        if self.signature_max_charges > 0 && self.signature_warframes.iter().any(|w| w == tenno_id) {
            self.signature_max_charges
        } else {
            self.max_charges
        }
    }
}

/// Two-stage slide vortex and lift wave with cooldown (Telos Boltace).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StormpathSpec {
    pub radius_m: f64,
    pub window_seconds: f64,
    pub cooldown_seconds: f64,
}

/// Periodic six-sided roll granted every N landed melee hits (Amanata).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiceRollSpec {
    pub hits_per_roll: u32,
    pub crit_chance_bonus: f64,
    pub status_chance_bonus: f64,
    pub status_damage_bonus: f64,
    pub melee_range_m: f64,
    pub fire_rate_bonus: f64,
    #[serde(default)]
    pub signature_warframe: Option<String>,
}

/// Warframe-gated signature weapon bonus.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SignatureSpec {
    pub warframes: Vec<String>,
    pub mode_switch_seconds: Option<f64>,
    pub projectile_speed_bonus: f64,
    pub heavy_windup_speed_bonus: f64,
    pub heavy_attack_efficiency_bonus: f64,
    pub flat_base_status_chance: f64,
    pub slam_radial_damage_bonus: f64,
    pub flat_base_magazine: f64,
    pub flat_ammo_max: f64,
    pub inkblot_seconds: f64,
    pub ammo_max_bonus: f64,
    pub reload_speed_bonus: f64,
    pub sprint_reload_speed_bonus: f64,
    pub multishot_bonus: f64,
    pub punch_through_m: f64,
    pub combo_duration_seconds: f64,
    pub extra_combo_point_chance: f64,
    pub headshot_instant_reload_chance: f64,
    pub opening_sleep_seconds: f64,
}

#[wfsim_gas_macro::metered]
impl SignatureSpec {
    pub fn matches(&self, tenno_id: &str) -> bool {
        self.warframes.iter().any(|w| w == tenno_id)
    }
}

/// Weapon-declared trigger for a stacking combat buff.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeaponBuffTrigger {
    Headshot,
    HeadshotKill,
    Kill,
    Firing,
    DirectHit,
    Crit,
    StatusApplied,
    GasStatusOnTarget,
    ReloadComplete,
    ReloadFromEmpty,
}

/// Weapon-declared grant for a stacking combat buff.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeaponBuffGrant {
    BaseDamage,
    MeleeDamage,
    FireRate,
    ReloadSpeed,
    Multishot,
    AmmoEfficiency,
    CritChance,
    FlatCritChance,
    StatusChance,
    FlatStatusChance,
    MeleeRange,
    StatusDamage,
}

/// Stack expiry rule for a weapon-declared stacking combat buff.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeaponBuffDecay {
    LoseOneAndReset,
    PerStackExpiry,
    AllAtOnce,
}

/// Weapon-declared stacking combat buff converted into [`StackingBuff`].
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponStackingBuffSpec {
    pub trigger: WeaponBuffTrigger,
    pub grant: WeaponBuffGrant,
    pub per_stack: f64,
    pub max_stacks: u32,
    pub duration_seconds: f64,
    #[serde(default = "crate::model::one")]
    pub chance: f64,
    #[serde(default)]
    pub decay: Option<WeaponBuffDecay>,
}

#[wfsim_gas_macro::metered]
impl WeaponStackingBuffSpec {
    pub fn to_stacking_buff(&self) -> Option<StackingBuff> {
        macro_rules! bespoke_table {
            ($(($tv:ident, $tp:literal, $te:expr)),* $(,)?; $(($gv:ident, $gp:literal, $ge:expr)),* $(,)?) => {{
                bespoke_table!(@outer [$(($tv, $tp, $te)),*] [$(($gv, $gp, $ge)),*])
            }};
            (@outer [$(($tv:ident, $tp:literal, $te:expr)),*] $grants:tt) => {
                match self.trigger {
                    $(WeaponBuffTrigger::$tv => bespoke_table!(@inner $tp, $te, $grants),)*
                }
            };
            (@inner $tp:literal, $te:expr, [$(($gv:ident, $gp:literal, $ge:expr)),*]) => {
                match self.grant {
                    $(WeaponBuffGrant::$gv => (concat!("bespoke_", $tp, "_", $gp), $te, $ge),)*
                }
            };
        }
        let (id, trigger, grant) = bespoke_table!(
            (Headshot, "headshot", BuffTrigger::Headshot),
            (HeadshotKill, "headshot_kill", BuffTrigger::HeadshotKill),
            (Kill, "kill", BuffTrigger::Kill),
            (Firing, "firing", BuffTrigger::Firing),
            (DirectHit, "hit", BuffTrigger::Hit),
            (Crit, "crit", BuffTrigger::Crit),
            (StatusApplied, "status_applied", BuffTrigger::StatusApplied),
            (GasStatusOnTarget, "gas_status", BuffTrigger::HitEnemyWithStatus(DamageType::Gas)),
            (ReloadComplete, "reload_complete", BuffTrigger::ReloadComplete),
            (ReloadFromEmpty, "reload_from_empty", BuffTrigger::ReloadFromEmpty);
            (BaseDamage, "base_damage", BuffGrant::BaseDamage),
            (MeleeDamage, "melee_damage", BuffGrant::MeleeDamage),
            (FireRate, "fire_rate", BuffGrant::FireRate),
            (ReloadSpeed, "reload_speed", BuffGrant::ReloadSpeed),
            (Multishot, "multishot", BuffGrant::Multishot),
            (AmmoEfficiency, "ammo_efficiency", BuffGrant::AmmoEfficiency),
            (CritChance, "crit_chance", BuffGrant::CritChance),
            (FlatCritChance, "flat_crit_chance", BuffGrant::FlatCritChance),
            (StatusChance, "status_chance", BuffGrant::StatusChance),
            (FlatStatusChance, "flat_status_chance", BuffGrant::FlatStatusChance),
            (MeleeRange, "melee_range", BuffGrant::MeleeRange),
            (StatusDamage, "status_damage", BuffGrant::StatusDamage),
        );
        let decay = match self.decay {
            Some(WeaponBuffDecay::LoseOneAndReset) => BuffDecay::LoseOneAndReset,
            Some(WeaponBuffDecay::PerStackExpiry) => BuffDecay::PerStackExpiry,
            Some(WeaponBuffDecay::AllAtOnce) | None => BuffDecay::AllAtOnce,
        };
        Some(StackingBuff {
            id,
            trigger,
            grant,
            per_stack: self.per_stack,
            max_stacks: self.max_stacks,
            duration: self.duration_seconds,
            chance: self.chance,
            decay,
            initial_stacks: 0,
            stacks_per_trigger: 1,
            per_shell: false,
            per_landed_shot: false,
            cleared_by: ClearedBy::Nothing,
            precombat: false,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClipChargeSpec {
    pub base_magazine: f64,
    pub empty_delay_seconds: f64,
    pub regen_per_second: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TurretDiscSpec {
    pub rotation_deg_per_second: [f64; 2],
    pub hover_height_m: f64,
    pub hover_seconds: f64,
    pub start_rate: f64,
    pub end_rate: f64,
    pub traces_per_volley: u32,
    pub max_duration_seconds: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SimulorOrbSpec {
    pub max_stacks: u32,
    pub max_live_orbs: u32,
    pub initial_speed_mps: f64,
    pub drag_per_second: f64,
    pub unmerged_life_seconds: f64,
    pub merged_life_seconds: f64,
    pub merge_magnetic_damage: [f64; 3],
    pub merge_max_radius_m: f64,
    pub merge_falloff_reduction: f64,
    pub vortex_damage: f64,
    pub vortex_interval_seconds: f64,
    pub vortex_radius_m: f64,
    pub detonate_damage: f64,
    pub detonate_min_radius_m: f64,
    pub detonate_max_radius_m: f64,
    pub detonate_falloff_reduction: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MutalistOrbSpec {
    pub max_stacks: u32,
    pub initial_speed_mps: f64,
    pub drag_per_second: f64,
    pub life_seconds: f64,
    pub contact_radiation_dps: f64,
    pub contact_radius_m: f64,
    pub merge_electricity_damage: f64,
    pub merge_radius_m: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShootableCubeSpec {
    pub damage_multiplier: f64,
    pub radius_multiplier: f64,
    pub life_seconds: f64,
}

/// Slam-hit stacking buff granted per enemy reached by a slam (Pride, Wrath).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlamHitStackSpec {
    pub grant: WeaponBuffGrant,
    pub per_stack: f64,
    pub max_stacks: u32,
    pub duration_seconds: f64,
}

/// Heat elemental mod bonus earned on each combo-tier increase (Tonkkatt).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComboTierHeatSpec {
    pub heat_per_stack: f64,
    pub max_stacks: u32,
    pub duration_seconds: f64,
}

/// Delayed Toxin corpse explosion rolled per active Toxin stack (Spinnerex).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToxinDeathBurstSpec {
    pub mark_window_seconds: f64,
    pub chance_per_toxin_stack: f64,
    pub delay_seconds: f64,
    pub damage: f64,
    pub radius_m: f64,
}

/// Viral pod explosions released on thrown-glaive contact and detonation (Pathocyst family).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GlaivePodSpec {
    pub damage: f64,
    pub radius_m: f64,
    pub status_chance: f64,
    pub on_hit_chance: f64,
    pub on_detonate_count: u32,
}

/// Hit-triggered true free-ammo window bypassing the 75% efficiency cap (Magnus Prime family).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FreeAmmoOnHitSpec {
    pub chance: f64,
    pub duration_seconds: f64,
}

/// The native headshot challenge counts head contacts within its time limit.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FreeAmmoOnHeadshots {
    pub hits: usize,
    pub within_seconds: f64,
    pub duration_seconds: f64,
}

/// Weak-point kill Overdrive buff granting fire rate and true free ammo (Athodai family).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OverdriveSpec {
    pub fire_rate_bonus: f64,
    pub duration_seconds: f64,
    #[serde(default)]
    pub can_reproc: bool,
}

/// Returning-ammo recall damage triggered on reload (Cantare, Riot-848).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ReloadReturnSpec {
    /// Recalls lodged blades with fixed critical chance and grants reload speed on threshold hits.
    ReturningBlades {
        speed_mps: f64,
        forced_crit_chance: f64,
        buff_hits_required: u32,
        reload_speed_bonus: f64,
        buff_duration_seconds: f64,
    },
    /// Detonates embedded darts up to `max_embedded` as Blast explosions on reload.
    EmbeddedBlast {
        max_embedded: u32,
        blast_damage: f64,
        radius_m: f64,
        falloff_reduction: f64,
        crit_chance: f64,
        crit_multiplier: f64,
        status_chance: f64,
    },
}

/// Consecutive-shot damage ramp (Peacemaker GunFu focus ring).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PeacemakerRampSpec {
    pub bonus_per_shot: f64,
    pub max_shots: u32,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChargeInput {
    pub minimum_ratio: f64,
    pub full_seconds: f64,
    pub partial_form: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SnareSpec {
    pub targets: f64,
    pub radius_m: f64,
    pub toxin: f64,
    pub status: f64,
    pub pull_seconds: f64,
    pub speed_mps: f64,
    pub bind_seconds: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarkedVolley {
    #[serde(default)]
    pub relock_seconds: f64,
    pub targets: usize,
    pub range_m: f64,
    pub cone_deg: f64,
    pub interval_seconds: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReticleGuidance {
    pub speed_fraction: f64,
    pub delay_seconds: f64,
    pub blend_seconds: f64,
    pub degrees_per_second: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LightningChain {
    pub chance: f64,
    pub max_failures: u32,
    pub chain_chance: f64,
    pub delays: [f64; 3],
    pub range_m: f64,
    pub distance_weight: f64,
    pub initial_victim_weight: f64,
    pub combo_zoom: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AimedGuard {
    pub break_damage: f64,
    pub recharge_seconds: f64,
    pub fill_fraction_per_second: f64,
    pub fill_seconds: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Harpoon {
    pub pull_limit_m: f64,
    pub reel_mps: f64,
    pub hold_seconds: f64,
    pub contact_ticks: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttractionField {
    pub radius_m: f64,
    pub pull_mps: f64,
    /// A pull-only field ending with the delayed blast.
    pub pulse_seconds: Option<f64>,
    pub replace_previous: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MiteLauncher {
    pub targets: usize,
    pub cone_deg: f64,
    pub ticks: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrenadePayload {
    Napalm,
    Tether { targets: u32, radius_m: f64 },
}

#[wfsim_gas_macro::metered]
fn default_cluster_gravity() -> f64 { 1.0 }

/// ClusterBombProjectile launch data (`ClusterBombProjectile::Die 0x0136e180`).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClusterFlight {
    /// Local emission axis for reflected Gaussian cones (Q98 P3).
    #[serde(default)]
    pub cluster_direction: Option<[f64; 3]>,
    pub speed: f64,
    pub lifetime: f64,
    pub vertical: f64,
    pub arc_deg: f64,
    pub shift_deg: f64,
    #[serde(default)]
    pub lifetime_variance: f64,
    #[serde(default = "default_cluster_gravity")]
    pub gravity_multiplier: f64,
    #[serde(default)]
    pub embed_time: f64,
}

/// StackableProjectile child launch and impact script (GUN-3D-PHYSICS-CLOSURE-01).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlobChildren {
    pub cap: usize,
    pub launch_cap: usize,
    pub speed: [f64; 2],
    pub pitch_deg: [f64; 2],
    pub gravity: f32,
    pub restitution: f32,
    pub lifetime: f64,
    pub impacts: u32,
    pub radius: f64,
    pub terminal_multiplier: f64,
}

/// Weapon-declared bespoke combat mechanics, boxed so ordinary weapons pay one pointer.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BespokeSpec {
    /// Radius, enemy threshold, finisher damage bonus and stun probability.
    pub crowd_finisher: Option<(f64, u32, f64, f64)>,
    pub slide_orb: bool,
    pub sticky_mine: bool,
    pub multi_lock_deg: Option<f64>,
    pub reverse_blast: bool,
    #[serde(skip)]
    pub discharge_bank: Option<(f64, f64, f64)>,
    pub excludes_tennokai_damage: bool,
    pub heavy_damage_window: Option<HeavyDamageWindow>,
    pub sliding_heavy_input: Option<usize>,
    #[serde(skip)]
    pub finisher_resilience: Option<(f64, u32)>,
    #[serde(skip)]
    pub finisher_stun: Option<f64>,
    #[serde(skip)]
    pub break_block_combo: Option<(f64, f64)>,
    #[serde(skip)]
    pub toxin_kill_regen: Option<(u32, f64, f64)>,
    #[serde(skip)]
    pub slash_kill_shields: Option<f64>,
    #[serde(skip)]
    pub break_crit: Option<(f64, f64)>,
    #[serde(skip)]
    pub shield_break_damage: Option<(f64, f64)>,
    #[serde(skip)]
    pub energy_damage: Option<crate::model::EnergyDamage>,
    #[serde(skip)]
    pub pickup_combo: Option<f64>,
    #[serde(skip)]
    pub reserve_on_kill: Option<(f64, f64)>,
    #[serde(skip)]
    pub crowd_efficiency: Option<(f64, f64, u32)>,
    pub beam_radius_hits_nearest_part: bool,
    pub reload_on_exit: bool,
    pub direct_extra_proc_seconds: f64,
    pub radial_extra_proc_seconds: f64,
    pub granted_field_heat_seconds: Option<f64>,
    pub heal_every_status_hits: Option<(u32, f64)>,
    pub petrify_hits: Option<(u32, f64)>,
    pub replace_puncture_stacks: usize,
    /// Relative multishot, duration, affinity range.
    pub kill_multishot_aura: Option<(f64, f64, f64)>,
    pub exclude_direct_from_blast: bool,
    pub discharge_random_status: bool,
    pub weakpoint_element_window: f64,
    pub magazine_burst: Option<(f64, f64)>,
    pub recharge_critical: f64,
    pub buckshot_exchange: Option<(f64, f64)>,
    pub airborne_trap_seconds: f64,
    pub destroy_shield_projector: f64,
    pub orb_shot_bonus: f64,
    pub weakpoint_kill_energy: f64,
    #[serde(skip)]
    pub next_cast_strength: Option<(f64, f64)>,
    #[serde(skip)]
    pub flat_damage_scale: f64,
    #[serde(skip)]
    pub overshield_damage: f64,
    pub disarm_on_hit: f64,
    pub energy_orb_per_cold: f64,
    pub conceal_seconds: f64,
    pub concealed_crit: f64,
    pub concealed_damage: f64,
    pub reload_critical_per_step: f64,
    pub burst_head_critical: f64,
    pub flux_status_range: Option<(f64, f64)>,
    pub excluded_final_damage_family: Option<String>,
    pub harpoon: Option<Harpoon>,
    pub support_spear_radius: f64,
    pub radial_launch_velocity: Option<(f64, f64)>,
    pub mite_launcher: Option<MiteLauncher>,
    pub mercy_boon_seconds: f64,
    pub attraction_field: Option<AttractionField>,
    pub precision_on_headshot: u32,
    pub melee_precision_bonus: f64,
    pub ferocity_on_melee_kill: u32,
    pub paired_charge_cap: u32,
    pub ink_cull_fraction: f64,
    pub ink_on_blast_seconds: f64,
    pub ink_puddle_seconds: f64,
    pub ink_ammo_hits_per_round: u32,
    pub innate_syndicate: Option<String>,
    pub reload_health_fraction: f64,
    pub headshot_health_steal: f64,
    pub ignores_dissolving_blast: bool,
    pub reticle_guidance: Option<ReticleGuidance>,
    pub magazine_deployment_seconds: f64,
    pub intercept_radius_m: f64,
    pub aimed_guard: Option<AimedGuard>,
    pub marked_volley: Option<MarkedVolley>,
    pub charge_input: Option<ChargeInput>,
    pub lightning_chain: Option<LightningChain>,
    /// A projectile that reaches its range limit detonates there.
    pub explode_at_range: bool,
    /// PunchThroughDealsEmbedDamage pays only the first tick on exit.
    pub pierce_embed_once: bool,
    /// Keep the direct base vector independent of damage and elemental mods.
    pub fixed_direct_vector: bool,
    pub snare: Option<SnareSpec>,
    #[serde(skip)]
    pub tendril_hold_deg: f64,
    pub airborne_detonation: bool,
    /// `RemoteMineStateBehavior` manual airburst (Corinth Prime alt-fire):
    /// never detonates on direct contact; all multishot rounds from one pull
    /// share a single mid-air detonation trigger before collision.
    pub remote_airburst: bool,
    /// `GlaiveAlternateGrenadeStateBehavior` returning projectile (Cedo / Cedo
    /// Prime alt-fire): bounces live hop-by-hop across alive targets and locks
    /// the next throw until every projectile in the volley returns to hand.
    pub returning_projectile: bool,
    pub corpse_speed_fraction: f64,
    pub corpse_head_rebound: bool,
    pub corpse_conduction_seconds: f64,
    /// Seconds to extend and retract, then the optional acquisition cone in degrees.
    pub extending_beam: Option<(f64, f64, f64)>,
    pub gas_on_direct_kill: bool,
    pub reload_chamber: Option<(f64, f64)>,
    pub reserve_on_pierce: Option<(f64, f64)>,
    pub sprint_reload_speed_bonus: f64,
    pub spindown_seconds: f64,
    pub burst_empties_magazine: bool,
    /// Charging consumes up to the loaded magazine and fires one projectile per round.
    pub charge_volley: bool,
    pub cluster_flight: Option<ClusterFlight>,
    pub blob_children: Option<BlobChildren>,
    pub fixed_burst_delay: bool,
    pub shard_damage_cycle: bool,
    pub radial_random_nonrepeating_primary_proc: bool,
    pub pellet_spool: Option<PelletSpoolSpec>,
    pub clip_charge: Option<ClipChargeSpec>,
    pub ignore_headshot_bonus: bool,
    pub turret_disc: Option<TurretDiscSpec>,
    pub simulor_orb: Option<SimulorOrbSpec>,
    pub mutalist_orb: Option<MutalistOrbSpec>,
    pub mutalist_passthrough: bool,
    pub grenade_payload: Option<GrenadePayload>,
    pub shootable_cube: Option<ShootableCubeSpec>,
    pub detonates_live_cubes: bool,
    pub deploys_turret_mode: bool,
    pub perfect_reload: Option<PerfectReloadSpec>,
    pub scoped_combo: Option<ScopedComboSpec>,
    pub beacon_duration_seconds: Option<f64>,
    pub beacon_crit_chance_bonus: f64,
    pub deployed_fire_rate_bonus: f64,
    pub innate_initial_combo: f64,
    pub combo_points_per_tier: f64,
    pub combo_max_multiplier: f64,
    pub slash_duration_multiplier: f64,
    pub sentient_damage_bonus: f64,
    #[serde(default)]
    pub resets_sentient_adaptation: bool,
    pub aimed_headshot_crit_chance_bonus: f64,
    pub hip_ammo_efficiency_bonus: f64,
    pub magazine_fraction_damage: bool,
    pub clip_explosion_bonus_per_round: f64,
    pub flat_crit_chance_per_status_type: f64,
    pub extra_tau_on_status_chance: f64,
    pub heavy_hit_flat_status_chance: f64,
    pub heavy_hit_flat_status_duration_seconds: f64,
    pub super_status_on_crit: Option<SuperStatusSpec>,
    pub spore_on_kill: Option<SporeOnKillSpec>,
    pub status_frenzy: Option<StatusFrenzySpec>,
    pub vendetta: Option<VendettaSpec>,
    pub heavy_kill_speed: Option<HeavyKillSpeedSpec>,
    pub slam_capacitor: Option<SlamCapacitorSpec>,
    pub soul_swarm: Option<SoulSwarmSpec>,
    pub stormpath: Option<StormpathSpec>,
    pub slam_hit_buff: Option<SlamHitStackSpec>,
    pub combo_tier_heat: Option<ComboTierHeatSpec>,
    pub toxin_death_burst: Option<ToxinDeathBurstSpec>,
    pub glaive_pods: Option<GlaivePodSpec>,
    pub free_ammo_on_hit: Option<FreeAmmoOnHitSpec>,
    pub free_ammo_on_headshots: Option<FreeAmmoOnHeadshots>,
    pub overdrive_on_weakpoint_kill: Option<OverdriveSpec>,
    pub reload_return: Option<ReloadReturnSpec>,
    pub peacemaker_ramp: Option<PeacemakerRampSpec>,
    pub combo_once_per_cast: bool,
    pub kill_oversphere: bool,
    pub max_projectile_contacts: Option<u32>,
    pub homing_return: Option<HomingReturnSpec>,
    pub exalted_additive_damage_multiplier: Option<f64>,
    pub dice_roll: Option<DiceRollSpec>,
    pub signature: Option<SignatureSpec>,
    pub stacking_buffs: Vec<WeaponStackingBuffSpec>,
}

/// Guided projectile turnaround after contact (`BryskoShotgun.lua::OnProjectileContact`).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct HomingReturnSpec {
    pub turn_speed_mps: f64,
    pub turn_duration_seconds: f64,
    pub seek_range_m: f64,
    pub max_life_seconds: f64,
}

/// Which player animation must still be active when the projectile lands.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeavyDamageWindow {
    Windup,
    HeavyAttack,
}
