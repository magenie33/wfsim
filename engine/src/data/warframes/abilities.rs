use super::*;

/// Which build stat moves an ability's number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scaling {
    Strength,
    Duration,
    Range,
    /// A TIME divided by `1 + casting speed bonus` (W`Abilities#Casting Speed`).
    CastingSpeed,
    CastCost,
    ChannelCost,
    ArmoredStrength,
    CandidateStrength,
    Unverified,
    None,
}

#[derive(Debug, Clone)]
pub struct AbilityStat {
    pub id: String,
    pub label: String,
    pub label_zh: Option<String>,
    pub scaling_offset: f64,
    pub base_by_rank: Vec<f64>,
    pub armor_coefficient: f64,
    pub sirius_orion_value: Option<f64>,
    pub ordinary_only: bool,
    pub infused_base_only: bool,
    pub scaling_assumed: bool,
    /// At max rank and 100% of every stat.
    pub value: f64,
    /// `pct`, `flat`, `m`, `seconds` or `multiplier`.
    pub unit: String,
    pub scales_with: Scaling,
    /// The subsumed version's number, where the page prints a different one.
    pub helminth_value: Option<f64>,
    pub min: Option<f64>,
    pub cap: Option<f64>,
    /// A share of the frame's BASE stat, additive with that stat's mods.
    pub adds_to_base: Option<FrameStat>,
    /// (ability, multiplier) — this bonus is multiplied while that one runs.
    pub channel_multiplier: Option<(String, f64)>,
}

#[derive(Debug, Clone)]
pub struct Ability {
    pub id: String,
    pub name: String,
    /// The Warframe it comes from, or `helminth` for the Helminth's own.
    pub frame: String,
    /// 1-4 on its own frame; `None` for a Helminth ability.
    pub slot: Option<u8>,
    pub energy_cost: f64,
    /// When the cost is not energy (shields, health …), what it is.
    pub cost_type: Option<String>,
    pub subsumable: bool,
    /// Infused, it may replace only the frame's `helminth_damage_buff_slot`.
    pub helminth_damage_buff: bool,
    pub augments: Vec<String>,
    pub icon: String,
    pub description: crate::prose::Prose,
    pub drain_per_second: Option<f64>,
    pub stats: Vec<AbilityStat>,
    pub unmodelled: Vec<String>,
    pub tags: Vec<TagGrant>,
    /// The infused version's cost, where its page states a different one.
    pub infused_energy_cost: Option<f64>,
    /// What the infused version does differently, verbatim.
    pub infused_notes: Vec<String>,
    pub internal_name: Option<String>,
    pub url: Option<String>,
    pub client_stat_source: Option<String>,
}

impl Ability {
    pub fn stat_gap(&self) -> Option<(&'static str, &'static str)> {
        if self.stats.is_empty() {
            return Some(("missing_ability_stats", "Its numbers are not entered."));
        }
        if self.stats.iter().any(|s| s.scales_with == Scaling::Unverified || s.infused_base_only) {
            return Some(("partial_ability_scaling", "Some values are shown at their unmodified base; build scaling is unresolved."));
        }
        None
    }
}

#[derive(Debug, Deserialize)]
pub(super) struct RawChannel {
    pub(super) ability: String,
    pub(super) value: f64,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum BuffField { Value, DurationSeconds }

#[derive(Deserialize)]
struct CombatBuffValues {
    value: f64,
    duration_seconds: Option<f64>,
}

impl CombatBuffValues {
    fn read(id: &str) -> Option<Self> {
        let text = crate::data::file(&format!("abilities/{id}.yaml"))?;
        Some(serde_norway::from_str(text).expect("combat buff stat source"))
    }

    fn field(&self, which: BuffField) -> f64 {
        match which {
            BuffField::Value => self.value,
            BuffField::DurationSeconds => self.duration_seconds.expect("combat buff duration"),
        }
    }
}

#[derive(Debug, Deserialize)]
pub(super) struct RawStat {
    pub(super) id: String,
    pub(super) label: String,
    pub(super) label_zh: Option<String>,
    pub(super) value: Option<f64>,
    pub(super) buff_field: Option<BuffField>,
    #[serde(default)]
    pub(super) scaling_offset: f64,
    #[serde(default)]
    pub(super) base_by_rank: Vec<f64>,
    #[serde(default)]
    pub(super) armor_coefficient: f64,
    pub(super) sirius_orion_value: Option<f64>,
    #[serde(default)]
    pub(super) ordinary_only: bool,
    #[serde(default)]
    pub(super) infused_base_only: bool,
    #[serde(default)]
    pub(super) scaling_assumed: bool,
    pub(super) unit: String,
    pub(super) scales_with: String,
    #[serde(default)]
    pub(super) helminth_value: Option<f64>,
    #[serde(default)]
    pub(super) min: Option<f64>,
    #[serde(default)]
    pub(super) cap: Option<f64>,
    #[serde(default)]
    pub(super) adds_to_base: Option<String>,
    #[serde(default)]
    pub(super) channel_multiplier: Option<RawChannel>,
}

#[derive(Debug, Deserialize)]
pub(super) struct RawAbility {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) frame: String,
    #[serde(default)]
    pub(super) slot: Option<u8>,
    pub(super) energy_cost: f64,
    #[serde(default)]
    pub(super) cost_type: Option<String>,
    #[serde(default)]
    pub(super) subsumable: bool,
    #[serde(default)]
    pub(super) helminth_damage_buff: bool,
    #[serde(default)]
    pub(super) augments: Vec<String>,
    #[serde(default)]
    pub(super) icon: String,
    #[serde(default)]
    pub(super) description: crate::prose::Prose,
    #[serde(default)]
    pub(super) drain_per_second: Option<f64>,
    #[serde(default)]
    pub(super) stats: Vec<RawStat>,
    #[serde(default)]
    pub(super) unmodelled: Vec<String>,
    #[serde(default)]
    pub(super) tags: Vec<RawTag>,
    #[serde(default)]
    pub(super) infused_energy_cost: Option<f64>,
    #[serde(default)]
    pub(super) infused_notes: Vec<String>,
    #[serde(default)]
    pub(super) internal_name: Option<String>,
    #[serde(default)]
    pub(super) source: SourceFile,
}

pub(super) fn scaling(path: &str, s: &str) -> Scaling {
    match s {
        "strength" => Scaling::Strength,
        "duration" => Scaling::Duration,
        "range" => Scaling::Range,
        "cast_cost" => Scaling::CastCost,
        "channel_cost" => Scaling::ChannelCost,
        "armored_strength" => Scaling::ArmoredStrength,
        "candidate_strength" => Scaling::CandidateStrength,
        "casting_speed" => Scaling::CastingSpeed,
        "none" => Scaling::None,
        "unverified" => Scaling::Unverified,
        other => panic!("{path}: unknown scaling `{other}`"),
    }
}

pub fn abilities() -> &'static [Ability] {
    static A: OnceLock<Vec<Ability>> = OnceLock::new();
    A.get_or_init(|| {
        leak_all("warframe_abilities/")
            .map(|(p, text)| {
                let r: RawAbility = serde_norway::from_str(text).unwrap_or_else(|e| panic!("{p}: {e}"));
                let linked = r.stats.iter().any(|s| s.buff_field.is_some());
                let buff = linked.then(|| CombatBuffValues::read(&r.id).expect("linked combat buff"));
                let infused = if linked { CombatBuffValues::read(&format!("{}_helminth", r.id)) } else { None };
                Ability {
                    stats: r
                        .stats
                        .iter()
                        .map(|s| AbilityStat {
                            id: s.id.clone(),
                            label: s.label.clone(),
                            label_zh: s.label_zh.clone(),
                            scaling_offset: s.scaling_offset,
                            armor_coefficient: s.armor_coefficient,
                            sirius_orion_value: s.sirius_orion_value,
                            base_by_rank: s.base_by_rank.clone(),
                            ordinary_only: s.ordinary_only,
                            infused_base_only: s.infused_base_only,
                            scaling_assumed: s.scaling_assumed,
                            value: match (s.value, s.buff_field) {
                                (Some(value), None) if s.base_by_rank.is_empty() => value,
                                (None, None) => *s.base_by_rank.last().expect("missing ability base value"),
                                (None, Some(field)) => buff.as_ref().expect("linked combat buff").field(field),
                                _ => panic!("{p}: a stat must state one value source"),
                            },
                            unit: s.unit.clone(),
                            scales_with: scaling(p, &s.scales_with),
                            helminth_value: s.buff_field.and_then(|field| infused.as_ref().map(|b| b.field(field))).or(s.helminth_value),
                            min: s.min,
                            cap: s.cap,
                            adds_to_base: s.adds_to_base.as_deref().map(FrameStat::parse),
                            channel_multiplier: s
                                .channel_multiplier
                                .as_ref()
                                .map(|c| (c.ability.clone(), c.value)),
                        })
                        .collect(),
                    id: r.id,
                    name: r.name,
                    frame: r.frame,
                    slot: r.slot,
                    energy_cost: r.energy_cost,
                    cost_type: r.cost_type,
                    subsumable: r.subsumable,
                    helminth_damage_buff: r.helminth_damage_buff,
                    augments: r.augments,
                    icon: r.icon,
                    description: r.description,
                    drain_per_second: r.drain_per_second,
                    tags: tags_of(p, &r.tags),
                    infused_energy_cost: r.infused_energy_cost,
                    infused_notes: r.infused_notes,
                    unmodelled: r.unmodelled,
                    internal_name: r.internal_name,
                    url: r.source.url,
                    client_stat_source: r.source.client_stat_source,
                }
            })
            .collect()
    })
}

pub fn ability(id: &str) -> Option<&'static Ability> {
    abilities().iter().find(|a| a.id == id)
}

/// Every ability the Helminth can infuse.
pub fn helminth_pool() -> impl Iterator<Item = &'static Ability> {
    abilities().iter().filter(|a| a.subsumable)
}

// ---- frames ---------------------------------------------------------------
