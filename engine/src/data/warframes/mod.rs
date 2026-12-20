// SPDX-License-Identifier: AGPL-3.0-or-later
//! WARFRAMES — the builder's frame, and everything a build seats on it.
//!
//! A Warframe build is eight mods, an exilus, an aura, two arcanes, five archon
//! shards and at most one Helminth infusion. [`resolve`] turns one into the
//! numbers the arsenal shows and the four abilities at those numbers. Nothing
//! here reaches a fight; the rules and their sources are `docs/WARFRAMES.md`.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::data::auras::AuraEffect;
use crate::data::shards::ShardPick;

mod stats;
mod options;
mod focus;
mod artifacts;
mod cards;
mod abilities;
mod cast;
mod frames;
mod resolve;
mod describe;
#[cfg(test)]
mod tests;

pub use stats::*;
pub use options::*;
pub use focus::*;
pub use artifacts::*;
pub use cards::*;
pub use abilities::*;
pub use cast::*;
pub use frames::*;
pub use resolve::*;
