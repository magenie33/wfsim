// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;

/// Player ability resource fields before rank, script and augment overrides.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CastDeclaration {
    pub activation_energy: Option<f64>,
    pub energy_per_second: Option<f64>,
    pub cooldown_seconds: Option<f64>,
    pub allow_reactivate: Option<bool>,
    pub allow_toggle: Option<bool>,
    pub allow_during_override: Option<bool>,
    pub allow_on_zip_lines: Option<bool>,
    pub allow_while_dodging: Option<bool>,
    pub allow_while_ragdolled: Option<bool>,
    #[serde(default)]
    pub inputs: Vec<CastInput>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CastInput {
    pub input: String,
    pub edge: InputEdge,
    pub event: String,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum InputEdge {
    Press,
    Release,
}

pub fn cast_declaration(resource: &str) -> Option<&'static CastDeclaration> {
    static CASTS: OnceLock<BTreeMap<String, CastDeclaration>> = OnceLock::new();
    CASTS
        .get_or_init(|| {
            let data = crate::data::file("warframe_casts.yaml").expect("warframe_casts.yaml");
            serde_norway::from_str(data).expect("valid Warframe cast declarations")
        })
        .get(resource)
}
