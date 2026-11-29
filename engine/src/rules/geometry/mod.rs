// SPDX-License-Identifier: AGPL-3.0-or-later
//! Explicit-pose body queries. Native bindings and adoption scope: docs/GEOMETRY.md.
pub mod penetration;
pub mod guided;
pub mod glaive;
pub mod ballistics;
pub mod melee_sweep;
pub mod eye;
pub mod rotation;
mod rotation_tables;
mod query;
mod shape;
mod vector;

pub use melee_sweep::*;
pub use query::*;
pub use shape::*;
pub use vector::*;

#[cfg(test)]
mod tests;
