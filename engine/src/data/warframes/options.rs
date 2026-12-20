use serde::{Deserialize, Serialize};

use crate::rules::damage::DamageType;

/// Option id for the Warframe's primary elemental alignment (Emissive color).
pub const EMISSIVE_ELEMENT_OPTION: &str = "emissive_element";

/// Allowed elemental choices for [`BuildOptionKind::EmissiveElement`].
pub const EMISSIVE_ELEMENTS: [&str; 4] = ["heat", "cold", "electricity", "toxin"];

/// Default elemental alignment when a build does not state one explicitly.
pub const DEFAULT_EMISSIVE_ELEMENT: &str = "heat";

/// Map an emissive element id to its engine [`DamageType`].
pub fn emissive_damage_type(id: &str) -> Option<DamageType> {
    match id {
        "heat" => Some(DamageType::Heat),
        "cold" => Some(DamageType::Cold),
        "electricity" => Some(DamageType::Electricity),
        "toxin" => Some(DamageType::Toxin),
        _ => None,
    }
}

/// Map a primary [`DamageType`] back to its emissive element id.
pub fn emissive_element_id(dt: DamageType) -> Option<&'static str> {
    match dt {
        DamageType::Heat => Some("heat"),
        DamageType::Cold => Some("cold"),
        DamageType::Electricity => Some("electricity"),
        DamageType::Toxin => Some("toxin"),
        _ => None,
    }
}

/// Semantic Warframe build options that are activated only when a loadout
/// seats a mod, ability or frame whose mechanics read them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum BuildOptionKind {
    EmissiveElement,
}

impl BuildOptionKind {
    pub const ALL: &'static [Self] = &[Self::EmissiveElement];

    pub fn id(self) -> &'static str {
        match self {
            Self::EmissiveElement => EMISSIVE_ELEMENT_OPTION,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::EmissiveElement => "Emissive element",
        }
    }

    pub fn choices(self) -> &'static [&'static str] {
        match self {
            Self::EmissiveElement => &EMISSIVE_ELEMENTS,
        }
    }

    pub fn default_value(self) -> &'static str {
        match self {
            Self::EmissiveElement => DEFAULT_EMISSIVE_ELEMENT,
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|k| k.id() == id)
    }

    pub fn canonical_value(self, value: &str) -> Option<&'static str> {
        self.choices().iter().copied().find(|&c| c == value)
    }

    pub fn is_valid_value(self, value: &str) -> bool {
        self.canonical_value(value).is_some()
    }
}

/// Validate an option map against the known [`BuildOptionKind`] schema.
pub fn validate_options(options: &std::collections::BTreeMap<String, String>) -> Vec<String> {
    let mut errors = Vec::new();
    for (k, v) in options {
        match BuildOptionKind::from_id(k) {
            None => errors.push(format!("unknown option: {k}")),
            Some(kind) if !kind.is_valid_value(v) => {
                errors.push(format!("invalid {} value: {v}", kind.label().to_lowercase()));
            }
            Some(_) => {}
        }
    }
    errors
}

/// One semantic option active on a resolved Warframe build.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ActiveOption {
    pub kind: BuildOptionKind,
    /// Validated choice (or the option's default when unset).
    pub value: &'static str,
    /// Mod, ability or frame ids in this loadout that activate the option.
    pub sources: Vec<String>,
    /// Weapon transform groups whose combat resolution reads this option.
    pub weapons: Vec<String>,
}
