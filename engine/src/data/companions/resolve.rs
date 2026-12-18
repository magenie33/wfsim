use serde::{Deserialize, Serialize};

use super::*;

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct CompanionBuild {
    pub companion: String,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub assembly: CompanionAssembly,
    #[serde(default = "gilded_default", skip_serializing_if = "is_gilded")]
    pub gilded: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gild_polarity: Option<String>,
    #[serde(default)]
    pub mods: Vec<crate::data::warframes::SlotPick>,
}
fn gilded_default() -> bool { true }
fn is_gilded(value: &bool) -> bool { *value }

impl Default for CompanionBuild {
    fn default() -> Self {
        Self { companion: String::new(), assembly: CompanionAssembly::new(), gilded: true, gild_polarity: None, mods: Vec::new() }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct FloorSource {
    pub stat: String,
    pub companion: String,
    pub assembly: CompanionAssembly,
    pub value: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResolvedCompanion {
    pub companion: String,
    pub name: String,
    pub base: BodyStats,
    pub stats: BodyStats,
    pub assembly: CompanionAssembly,
    pub gild_polarity: Option<String>,
    pub polarities: Vec<String>,
    pub floor_sources: Vec<FloorSource>,
    pub unmodelled: Vec<String>,
    pub refused: Vec<String>,
    #[serde(skip)]
    pub element_per_hit: Option<crate::model::ElementPerHit>,
    #[serde(skip)]
    pub contagious_bond: Option<crate::model::ContagiousBond>,
    #[serde(skip)]
    pub mod_sets: Vec<String>,
    #[serde(skip)]
    pub mod_set_members: Vec<(String, String)>,
    #[serde(skip)]
    pub ability_duration_multiplier: f64,
    #[serde(skip)]
    pub strain_fever_per_cyst: f64,
    #[serde(skip)]
    pub strain_eruption: Option<(f64, f64)>,
    #[serde(skip)]
    pub kind: String,
}

/// Gilding grants one ordinary polarity; Umbra and universal require their own Forma.
pub const GILD_POLARITIES: [&str; 6] = ["madurai", "naramon", "vazarin", "zenurik", "unairu", "penjaga"];

impl CompanionBuild {
    pub fn element_per_hit(&self) -> Option<crate::model::ElementPerHit> {
        resolve(self).ok().and_then(|r| r.element_per_hit)
    }
    pub fn contagious_bond(&self) -> Option<crate::model::ContagiousBond> {
        resolve(self).ok().and_then(|r| r.contagious_bond)
    }
}

struct CompModOut {
    bonus: BodyStats,
    pile: Option<crate::model::ElementPerHit>,
    bond: Option<crate::model::ContagiousBond>,
    mod_sets: Vec<String>,
    mod_set_members: Vec<(String, String)>,
    ability_duration_multiplier: f64,
    strain_fever_per_cyst: f64,
    strain_eruption: Option<(f64, f64)>,
}

fn mod_bonus(build: &CompanionBuild, host: &str, refused: &mut Vec<String>) -> CompModOut {
    let mut bonus = BodyStats::default();
    let mut pile = None;
    let mut bond = None;
    let mut mod_sets = Vec::new();
    let mut mod_set_members = Vec::new();
    let mut ability_duration_bonus = 0.0;
    let mut strain_fever_per_cyst = 0.0;
    let mut strain_eruption = None;
    let mut seen = std::collections::BTreeSet::new();
    let mut families = std::collections::BTreeSet::new();
    let mut precepts = std::collections::BTreeMap::new();
    let limits = companion(host).map(host_precept_limits).unwrap_or_default();
    for (index, p) in build.mods.iter().enumerate() {
        let Some(m) = seatable_by(host).find(|m| m.id == p.id) else { refused.push(format!("cannot seat {} on {host}", p.id)); continue };
        if index >= COMPANION_MOD_SLOTS { refused.push("more than ten mods".into()); continue; }
        if !seen.insert(m.id.as_str()) { refused.push(format!("duplicate mod: {}", m.id)); continue; }
        if let Some(family) = &m.family {
            if !families.insert(family) { refused.push(format!("incompatible mod family: {family}")); continue; }
        }
        if m.precept {
            let count = precepts.entry(&m.compat).or_insert(0usize);
            *count += 1;
            if limits.get(&m.compat).is_some_and(|limit| *count > *limit) {
                refused.push(format!("too many {} precepts", m.compat)); continue;
            }
        }
        let rank = p.rank.unwrap_or(m.max_rank);
        if rank > m.max_rank { refused.push(format!("invalid rank for {}", m.id)); continue; }
        if let Some(set_id) = &m.set {
            mod_sets.push(set_id.clone());
            mod_set_members.push((set_id.clone(), m.id.clone()));
        }
        for (stat, value) in &m.stat_bonuses {
            let x = crate::data::warframes::at_rank(*value, rank, m.max_rank);
            match stat.as_str() { "health" => bonus.health += x, "shield" => bonus.shield += x, "armor" => bonus.armor += x, _ => {} }
        }
        if m.ability_duration_bonus > 0.0 {
            ability_duration_bonus += crate::data::warframes::at_rank(m.ability_duration_bonus, rank, m.max_rank);
        }
        if m.strain_fever_per_cyst > 0.0 {
            strain_fever_per_cyst += crate::data::warframes::at_rank(m.strain_fever_per_cyst, rank, m.max_rank);
        }
        strain_eruption = strain_eruption.or_else(|| m.strain_eruption_at(rank));
        pile = pile.or_else(|| m.element_per_hit_at(rank));
        bond = bond.or_else(|| m.contagious_bond_at(rank));
    }
    CompModOut {
        bonus,
        pile,
        bond,
        mod_sets,
        mod_set_members,
        ability_duration_multiplier: 1.0 + ability_duration_bonus,
        strain_fever_per_cyst,
        strain_eruption,
    }
}

struct PrototypeFloor {
    stats: BodyStats,
    polarities: Vec<String>,
    sources: Vec<FloorSource>,
}

/// A prototype has fixed minimum base stats, without an assembly or gilding state.
fn prototype_floor(scope: &CarrierScope) -> Result<PrototypeFloor, String> {
    let mut sources = Vec::new();
    let mut minimum = BodyStats { health: f64::INFINITY, shield: f64::INFINITY, armor: f64::INFINITY };
    let mut pols: Option<Vec<String>> = None;
    for id in &scope.companions {
        let member = companion(id).ok_or_else(|| format!("unknown carrier: {id}"))?;
        for assembly in assemblies(member) {
            let body = assemble(member, &assembly, true)?;
            let stats = body.base.apply(body.bonus);
            for stat in BODY_STATS {
                let min = match stat { "health" => &mut minimum.health, "shield" => &mut minimum.shield, _ => &mut minimum.armor };
                if stats.get(stat) < *min {
                    *min = stats.get(stat);
                    sources.retain(|s: &FloorSource| s.stat != stat);
                    sources.push(FloorSource { stat: stat.into(), companion: id.clone(), assembly: assembly.clone(), value: *min });
                }
            }
            if let Some(pool) = &mut pols {
                let mut available = body.polarities;
                pool.retain(|p| available.iter().position(|q| q == p).map(|i| { available.remove(i); }).is_some());
            } else { pols = Some(body.polarities); }
        }
    }
    if !minimum.health.is_finite() { return Err("empty prototype carrier scope".into()); }
    Ok(PrototypeFloor { stats: minimum, polarities: pols.unwrap_or_default(), sources })
}

pub fn resolve(build: &CompanionBuild) -> Result<ResolvedCompanion, String> {
    let host = companion(&build.companion).ok_or_else(|| format!("unknown companion: {}", build.companion))?;
    let mut refused = Vec::new();
    let cm = mod_bonus(build, &host.id, &mut refused);
    if let Some(scope) = host.prototype_scope.as_deref().and_then(carrier_scope) {
        if !build.assembly.is_empty() || build.gild_polarity.is_some() { return Err("a prototype has no selectable assembly or gilding polarity".into()); }
        let floor = prototype_floor(scope)?;
        return Ok(ResolvedCompanion { companion: host.id.clone(), name: host.name.clone(), base: floor.stats,
            stats: floor.stats.apply(cm.bonus), assembly: CompanionAssembly::new(), gild_polarity: None,
            polarities: floor.polarities, floor_sources: floor.sources,
            unmodelled: vec!["Companion movement, survival events, precept AI and owner links are not simulated.".into()],
            refused, element_per_hit: cm.pile, contagious_bond: cm.bond, mod_sets: cm.mod_sets,
            mod_set_members: cm.mod_set_members, ability_duration_multiplier: cm.ability_duration_multiplier,
            strain_fever_per_cyst: cm.strain_fever_per_cyst, strain_eruption: cm.strain_eruption,
            kind: host.kind.clone() });
    }
    let mut body = assemble(host, &build.assembly, build.gilded)?;
    let gild_polarity = if host.assembly.is_some() && build.gilded {
        let p = build.gild_polarity.as_deref().unwrap_or(GILD_POLARITIES[0]);
        if !GILD_POLARITIES.contains(&p) { return Err("invalid gilding polarity".into()); }
        body.polarities.push(p.into());
        Some(p.to_string())
    } else { None };
    let base = body.base.apply(body.bonus);
    body.bonus.add(cm.bonus);
    body.unmodelled.push("Companion movement, survival events, precept AI and owner links are not simulated.".into());
    Ok(ResolvedCompanion { companion: host.id.clone(), name: host.name.clone(), base, stats: body.base.apply(body.bonus),
        assembly: body.assembly, gild_polarity, polarities: body.polarities, floor_sources: Vec::new(), unmodelled: body.unmodelled,
        refused, element_per_hit: cm.pile, contagious_bond: cm.bond, mod_sets: cm.mod_sets,
        mod_set_members: cm.mod_set_members, ability_duration_multiplier: cm.ability_duration_multiplier,
        strain_fever_per_cyst: cm.strain_fever_per_cyst, strain_eruption: cm.strain_eruption,
        kind: host.kind.clone() })
}

/// Invalid hosts never contribute their mods to a weapon's default carrier.
pub fn weapon_build(weapon: &str, asked: Option<CompanionBuild>) -> Option<CompanionBuild> {
    let scope = weapon_scope(weapon)?;
    Some(asked.filter(|b| companion(&b.companion).is_some_and(|h| can_carry(scope, h)))
        .unwrap_or_else(|| CompanionBuild { companion: scope.default.clone(), ..Default::default() }))
}

/// Compatibility floor for ranged robotic weapons, derived from legal bodies.
pub fn sentinel_wielder() -> &'static crate::data::tenno::Tenno {
    static T: std::sync::OnceLock<crate::data::tenno::Tenno> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let r = crate::data::companions::resolve(&crate::data::companions::CompanionBuild {
            companion: carrier_scope("robotic_ranged").expect("ranged companion scope").default.clone(), ..Default::default()
        }).expect("default companion scope");
        let mut t = crate::data::tenno::default_tenno().clone();
        t.id = r.companion;
        t.name = r.name;
        t.health = r.stats.health;
        t.shield = r.stats.shield;
        t.armor = r.stats.armor;
        t.energy = 0.0;
        t.sprint = 0.0;
        t
    })
}
