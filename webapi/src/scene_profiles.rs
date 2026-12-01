// SPDX-License-Identifier: AGPL-3.0-or-later
pub(crate) use wfsim_engine::scene::profiles::{companion_seat_scene, explicit, source_default};
use serde_json::Value;

pub(crate) fn source_default_choices() -> Value {
    wfsim_engine::scene::profiles::source_default_choices(
        crate::registry::weapons().iter().map(|w| (w.id.as_str(), w.sentinel))
    )
}
