// SPDX-License-Identifier: AGPL-3.0-or-later
use std::collections::BTreeMap;

use super::{uniform_scale, Affine, Scene, Vec3};
use crate::model::{EquippedFire, FireRound, FormKind, Mount, WeaponAttachment};

#[derive(Debug, Clone)]
pub(super) struct PreparedFire {
    attachments: Vec<PreparedAttachment>,
    round_order: Vec<FireRound>,
    round_order_by_form: BTreeMap<String, Vec<FireRound>>,
}

#[derive(Debug, Clone)]
pub(super) struct PreparedAttachment {
    world: Affine,
    profiles: Vec<Vec<Affine>>,
    initial_cursor: usize,
}

#[derive(Default)]
pub(crate) struct FireState {
    round: usize,
    round_by_form: BTreeMap<&'static str, usize>,
    cursors: Vec<usize>,
}

#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct FireOrigin {
    #[serde(skip)]
    pub(super) position: Vec3,
    attachment: usize,
    profile: Option<usize>,
    cursor: usize,
}

#[wfsim_gas_macro::metered]
impl FireOrigin {
    pub(crate) fn identity(self) -> ([u64; 3], usize, Option<usize>, usize) {
        (self.position.0.map(f64::to_bits), self.attachment, self.profile, self.cursor)
    }
}

#[wfsim_gas_macro::metered]
impl PreparedAttachment {
    pub(super) fn new(world: Affine, pose: &WeaponAttachment) -> Result<Self, String> {
        uniform_scale(world)?;
        let profiles = pose
            .profiles
            .iter()
            .map(|profile| {
                profile
                    .iter()
                    .map(|p| {
                        let bone = p
                            .bone
                            .and_then(|i| pose.bones.get(i).copied())
                            .unwrap_or(Affine::IDENTITY);
                        uniform_scale(bone)?;
                        uniform_scale(p.local)?;
                        let firing_transform = world.compose(bone).compose(p.local);
                        uniform_scale(firing_transform)?;
                        Ok(firing_transform)
                    })
                    .collect::<Result<Vec<_>, String>>()
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(Self {
            world,
            profiles,
            initial_cursor: pose.initial_cursor,
        })
    }

    // Falls back to profile zero; an empty array uses the attachment world transform.
    pub(super) fn profile(&self, mode: usize) -> Option<usize> {
        (!self.profiles.is_empty()).then_some(if mode < self.profiles.len() { mode } else { 0 })
    }

    pub(super) fn read(&self, profile: Option<usize>, cursor: usize) -> Affine {
        let Some(points) = profile.map(|i| &self.profiles[i]).filter(|p| !p.is_empty()) else {
            return self.world;
        };
        points[cursor % points.len()]
    }

    // Advances only when a profile has two or more cycling entries.
    pub(super) fn advance(&self, profile: Option<usize>, cursor: &mut usize) {
        if let Some(points) = profile.map(|i| &self.profiles[i]).filter(|p| p.len() > 1) {
            *cursor = (*cursor % points.len() + 1) % points.len();
        }
    }
}

#[wfsim_gas_macro::metered]
impl PreparedFire {
    pub(super) fn new(
        equipped: &EquippedFire,
        mount: impl Fn(&Mount) -> Result<Affine, String>,
    ) -> Result<Self, String> {
        let valid_order = |order: &[FireRound]| {
            !order.is_empty()
                && order.iter().all(|round| round.attachment < equipped.attachments.len())
        };
        if !valid_order(&equipped.round_order) {
            return Err("scene_3d firing order needs valid equipped attachments".into());
        }
        for (form, order) in &equipped.round_order_by_form {
            if FormKind::from_id(form).is_none() || !valid_order(order) {
                return Err(format!("scene_3d invalid equipped firing order for form {form}"));
            }
        }
        let attachments = equipped
            .attachments
            .iter()
            .map(|a| {
                uniform_scale(a.mount.local)?;
                PreparedAttachment::new(mount(&a.mount)?, a)
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(Self {
            attachments,
            round_order: equipped.round_order.clone(),
            round_order_by_form: equipped.round_order_by_form.clone(),
        })
    }

    pub(super) fn primary_position(&self) -> Option<Vec3> {
        let round = *self.round_order.first()?;
        let att = self.attachments.get(round.attachment)?;
        Some(att.read(att.profile(round.mode), att.initial_cursor).point(Vec3([0.; 3])))
    }

    pub(super) fn rotated_yaw(&self, yaw: Affine) -> Self {
        Self {
            attachments: self
                .attachments
                .iter()
                .map(|a| PreparedAttachment {
                    world: yaw.compose(a.world),
                    profiles: a
                        .profiles
                        .iter()
                        .map(|prof| prof.iter().map(|m| yaw.compose(*m)).collect())
                        .collect(),
                    initial_cursor: a.initial_cursor,
                })
                .collect(),
            round_order: self.round_order.clone(),
            round_order_by_form: self.round_order_by_form.clone(),
        }
    }
}

#[wfsim_gas_macro::metered]
impl Scene {
    pub(crate) fn fire_origins(
        &self,
        state: &mut FireState,
        form: FormKind,
        groups: &[u32],
    ) -> Option<Vec<Option<FireOrigin>>> {
        let equipped = self.equipped_fire.as_ref()?;
        if state.cursors.is_empty() {
            state.cursors = equipped
                .attachments
                .iter()
                .map(|a| a.initial_cursor)
                .collect();
        }
        let (order, next_round) = match equipped.round_order_by_form.get(form.id()) {
            Some(order) => (order, state.round_by_form.entry(form.id()).or_default()),
            None => (&equipped.round_order, &mut state.round),
        };
        let round = order[*next_round];
        *next_round = (*next_round + 1) % order.len();
        let attachment = &equipped.attachments[round.attachment];
        let cursor = &mut state.cursors[round.attachment];
        let profile = attachment.profile(round.mode);
        let mut emitted = false;
        let origins = groups
            .iter()
            .map(|&copies| {
                if copies == 0 {
                    return None;
                }
                if emitted && round.refresh_per_iteration {
                    attachment.advance(profile, cursor);
                }
                emitted = true;
                Some(FireOrigin {
                    position: attachment.read(profile, *cursor).point(Vec3([0.; 3])),
                    attachment: round.attachment,
                    profile,
                    cursor: *cursor,
                })
            })
            .collect();
        if emitted && round.advance_after_round {
            attachment.advance(profile, cursor);
        }
        Some(origins)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::FirePosition;

    #[test]
    fn weapon_attachment_reads_and_advances_cursor_across_profile_entries() {
        let pose = WeaponAttachment {
            mount: Mount { bone: 0, local: Affine::IDENTITY },
            bones: vec![
                Affine([1., 0., 0., 0.1, 0., 1., 0., 0.2, 0., 0., 1., 0.3]),
                Affine([1., 0., 0., -0.1, 0., 1., 0., 0.2, 0., 0., 1., 0.4]),
            ],
            profiles: vec![vec![
                FirePosition { bone: Some(0), local: Affine::IDENTITY },
                FirePosition { bone: Some(1), local: Affine::IDENTITY },
            ]],
            initial_cursor: 0,
        };
        let attachment = PreparedAttachment::new(Affine::IDENTITY, &pose).unwrap();
        let profile = attachment.profile(0);
        assert_eq!(profile, Some(0));
        let mut cursor = 0;
        let first = attachment.read(profile, cursor);
        assert!((first.0[3] - 0.1).abs() < 1e-6);
        attachment.advance(profile, &mut cursor);
        assert_eq!(cursor, 1);
        let second = attachment.read(profile, cursor);
        assert!((second.0[3] + 0.1).abs() < 1e-6);
        attachment.advance(profile, &mut cursor);
        assert_eq!(cursor, 0);
    }
}
