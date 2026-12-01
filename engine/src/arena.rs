// SPDX-License-Identifier: AGPL-3.0-or-later
//! The ARENA — a fight's two actors and how long they are at it.
//!
//! Modelling only the target leaves everything about the player absent or
//! smuggled in as a loose parameter beside the weapon's numbers — an
//! `aiming: bool` here, a Tenno the resolver reaches for itself there. This
//! states both halves once: somebody is holding the weapon, somebody is being
//! shot at, for this long.
//!
//! It is the SETUP, not the resolution. [`crate::fight::FightParams`] is what
//! you get when a build is resolved against an arena — flat, because the hot
//! loop reads it every tick. The arena is what a caller ASSEMBLES: the web api
//! builds one from the scenario JSON, the optimizer's `Scenario` embeds one so
//! its winner is scored under the fight the replay will run, and both hand the
//! same value to the same constructor. Two modules reading one scenario into
//! two lookalike shapes is how they drift a field at a time.

use crate::target::BodyPart;
use crate::target::Foe;
use crate::rules::space::Vec2;
use crate::data::tenno::Tenno;

/// One engagement: who shoots, who is shot, from where, for how long.
#[derive(Debug, Clone)]
pub struct Arena {
    pub scene_3d: Option<std::sync::Arc<crate::scene::Scene>>,
    /// WHO THE AIMED BODY IS, by name. `crate::formation::FoeSpec::id` for
    /// every OTHER body; this one is not in `others` — it is the fight's own
    /// target — so its name lives here.
    ///
    /// `e1` by default and by convention: the formation is numbered from `e2`,
    /// so the whole crowd reads as one list however it was assembled.
    pub target_id: String,
    /// The player. What they ARE (a Warframe's stat block, read by the arcanes
    /// that scale off armor or energy) and what they are DOING (the state every
    /// `condition:` on a mod card asks about).
    pub tenno: Tenno,
    /// Player and target placement on the floor map, in metres.
    ///
    /// Two POINTS rather than one distance, because the distance is what a
    /// second body cannot be described by. They belong to the arena rather than
    /// to the Tenno or the target for the same reason `duration_seconds` does: a
    /// position is a fact about this engagement, not about who is in it, and
    /// the same Tenno stands somewhere else in the next fight.
    ///
    /// When there is more than one target this becomes a position per target
    /// and `target_at` is the one being aimed at; nothing else here changes.
    pub player_at: Vec2,
    pub target_at: Vec2,
    /// The enemy: its level, its pools, its faction, its scaling curves.
    ///
    /// THE ONE BEING AIMED AT, once there is more than one. It stays its own
    /// field rather than becoming `foes[0]` because every caller, every golden
    /// value and both boards describe a fight with a target in it — and because
    /// the aim policy means this really is a distinguished body: the beam is on
    /// it and everything else is reached only by what SPREADS.
    pub target: Foe,
    /// THE REST OF THE FORMATION — empty for every fight this engine has run.
    ///
    /// Bodies that are not being aimed at, each with its own pools, its own
    /// hitboxes and its own place on the floor. They take damage only from what
    /// spreads: a damage radius, a chain, an explosion. When the aimed body
    /// dies the nearest of these is promoted (`formation::Formation::retarget`),
    /// which is the owner's aim policy and not a choice this layer makes.
    ///
    /// EMPTY IS THE OLD FIGHT EXACTLY. Nothing reads this when it is empty, so
    /// a single-target arena runs the same code it always did.
    pub others: Vec<crate::formation::FoeSpec>,
    /// WHERE THE WEAPON POINTS. `None` means "at the target", which is the
    /// fight every golden value and both boards rest on.
    ///
    /// A PLACE, not a body: it may be bare floor, and then
    /// the shot simply crosses nobody and deals nothing — the engine fires
    /// along the line it is given and what it meets is what it meets. The
    /// splash still goes off where the round lands, which is what makes aiming
    /// beside a crowd a real tactic rather than an error.
    pub aim_at: Option<Vec2>,
    /// The target's hitboxes — where a pellet can land and what each spot
    /// multiplies. They belong to the target, and travel with it.
    pub body_parts: Vec<BodyPart>,
    /// The same hitboxes weighted for the aim WHILE THE BASE FORM CHARGES THE
    /// GAUGE — all on the head when the scenario's `gauge_charging_headshots`
    /// is on. Empty = the same aim as the rest of the fight.
    pub gauge_charging_body_parts: Vec<BodyPart>,
    /// Engagement length. A property of the FIGHT, not of the measurement,
    /// which is why the optimizer needs it while needing neither run count nor
    /// metric.
    pub duration_seconds: f64,
    pub clip_hold_seconds: Option<f64>,
    /// HOW MANY PEOPLE ARE IN THE SQUAD — 1, and always was, until a ruler
    /// asked for the target a full squad meets.
    ///
    /// ONE PLAYER STILL FIRES. This is not three more guns: the arena has one
    /// shooter and this number changes what is SHOT AT — how often a body drops
    /// ammo (`crate::rules::ammo`), and the health of a unit whose health reads the
    /// squad (a Demolisher). It rides here for the reason `duration_seconds`
    /// does, and so the optimizer inherits it from the same constructor.
    pub squad_size: u32,
    /// WARFRAME ABILITY BUFFS the player brought — Roar, Eclipse, Nourish and
    /// the four elemental augments (`data/abilities/`).
    ///
    /// HERE and not on the build, because that is what they are: a thing done
    /// TO this weapon for a while, by a frame the sim does not otherwise model
    /// yet. Two builds compared under the same Roar is a comparison; one of
    /// them getting it is not — so it rides with the fight, the optimizer gets
    /// it by construction, and the BOARD sends none.
    ///
    /// Already RESOLVED (`data::abilities::resolve`): Ability Strength applied
    /// and the same-family conflicts settled, so nothing downstream can forget
    /// that two Roars do not stack.
    pub abilities: Vec<crate::data::abilities::ActiveAbility>,
    /// **THE RULES THE PLAYER INSERTED INTO THE ACTION PRIORITY LIST**, above
    /// whatever the mode already does. A property of the FIGHT, like the
    /// abilities beside it: the optimizer gets it by construction and the board
    /// sends none, so every published row is the mode's own list.
    pub apl: crate::data::apl::Apl,
    /// WHAT WAS PICKED, unresolved, and the strength it was resolved AT.
    ///
    /// Carried beside the resolved list because a MOD can raise Ability
    /// Strength — the Invocations do, +1% to +4% a stack — and a mod belongs to
    /// the BUILD while an ability belongs to the FIGHT. The two meet in
    /// `FightParams::from_panel`, which is the one place that holds both, so
    /// the picks have to survive that far to be resolved again there.
    ///
    /// `abilities` above is what a fight with no such card runs, which is every
    /// fight but one — so nothing re-resolves unless a card asks it to.
    pub ability_picks: Vec<OwnedAbilityPick>,
    pub ability_strength: f64,
}

/// An [`crate::data::abilities::AbilityPick`] that owns its strings.
///
/// The borrowed form points into the request's JSON and cannot outlive the
/// parse; this one rides on the Arena to the place where the build is known.
#[derive(Debug, Clone, Default)]
pub struct OwnedAbilityPick {
    pub id: String,
    pub duration_seconds: Option<f64>,
    pub element: Option<String>,
    pub strength: Option<f64>,
}

impl Arena {
    /// Prepare the same posed scene used by the service for a native caller.
    pub fn with_standard_scene(mut self, weapon_group: &str) -> Self {
        if self.scene_3d.is_some() { return self; }
        let scene = crate::scene::profiles::source_default(
            &serde_json::json!({"preset":"source_standard","placement":{"kind":"supplied"}}),
            weapon_group, &self.tenno.id, self.player_at, (self.target.spec_id.as_str(), self.target_at),
            self.others.iter().map(|f| (f.params.spec_id.as_str(),f.at)), self.aim_at,
            self.tenno.state.aiming,self.tenno.state.sliding,
        ).expect("valid native arena geometry");
        self.scene_3d = Some(scene);
        self
    }

    /// Metres between the two of them, CENTRE TO CENTRE. The model's own
    /// distance: it never goes below `rules::space::CONTACT_RANGE_M`, because circles
    /// do not overlap.
    pub fn engagement_range(&self) -> f64 {
        self.player_at.distance(self.target_at)
    }

    /// THE GAP — surface to surface, and what a reader is shown. Zero at
    /// contact, which is what point blank means (`rules::space::gap`).
    pub fn gap(&self) -> f64 {
        crate::rules::space::gap(self.player_at, self.target_at)
    }

    /// Centre-to-centre metres from the player to body `body_index`: 3D root
    /// distance when a 3D scene is bound, planar coordinate distance otherwise.
    pub fn player_distance_to_body_m(&self, body_index: usize, body_at: Vec2) -> f64 {
        if let Some(scene) = self.scene_3d.as_ref().filter(|s| body_index < s.input().enemies.len()) {
            let wielder = scene.input().player.world.point(crate::rules::geometry::Vec3([0.; 3]));
            scene.root(body_index).minus(wielder).length()
        } else {
            self.player_at.distance(body_at)
        }
    }

    /// The engine's own fixture: the neutral Tenno against a training dummy
    /// for 10 s. Production code never uses it — a real fight names its
    /// target — but every test that only cares about weapon numbers wants
    /// exactly this and should not have to spell it out.
    pub fn training(duration_seconds: f64) -> Self {
        Self {
            scene_3d: None,
            apl: crate::data::apl::Apl::default(),
            target_id: "e1".to_string(),
            tenno: crate::data::tenno::default_tenno().clone(),
            // SOLO, like every fight that does not say otherwise.
            squad_size: 1,
            target: Foe::training_dummy(),
            body_parts: crate::target::BodyPart::humanoid(),
            gauge_charging_body_parts: Vec::new(),
            // CONTACT — as close as two bodies can stand (`space`), which is
            // what point blank means once they have a size at all. The fixture
            // measures weapon numbers, and any more range than this would put a
            // falloff weapon's golden value at the mercy of a distance nobody
            // asked for. It is a GAP of zero: the shot leaves a muzzle one
            // radius forward, so at contact nothing can miss at any cone width
            // and no golden value depends on a weapon's spread.
            player_at: Vec2::ORIGIN,
            target_at: Vec2::new(0.0, crate::rules::space::CONTACT_RANGE_M),
            // ONE BODY. The fixture measures weapon numbers, and a second one
            // would put every golden value at the mercy of a formation nobody
            // asked for.
            others: Vec::new(),
            // …and the weapon points AT it, which is what every golden value
            // was measured under.
            aim_at: None,
            duration_seconds,
            clip_hold_seconds: None,
            // The fixture is the NEUTRAL player, and no frame is running
            // anything for them.
            abilities: Vec::new(),
            ability_picks: Vec::new(),
            // 100%, which is what a frame with no Strength mods brings and what
            // a fight that never mentions abilities is resolved at.
            ability_strength: 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The fixture is the NEUTRAL player: aiming, nothing running, and the
    /// FLOOR of every released frame rather than a blank one. A test that measures a weapon must not be measuring an
    /// invisible Tenno with 1,200 armor by accident — and the floor is the one
    /// frame that cannot be doing that, since nothing in the game is weaker.
    #[test]
    fn the_training_arena_is_a_neutral_player_against_a_bare_dummy() {
        let a = Arena::training(10.0);
        assert!(a.tenno.state.aiming);
        assert!(!a.tenno.state.invisible);
        assert_eq!(a.tenno.armor, 105.0, "the floor, and far under every gate");
        assert_eq!(a.target.base_armor, 0.0);
        assert_eq!(a.duration_seconds, 10.0);
    }

    /// …AND IT STANDS ON THE TARGET. Every golden value in this engine was
    /// measured at point blank, so the fixture's GAP is zero and a falloff
    /// weapon's fixture number cannot move when a distance is set elsewhere.
    #[test]
    fn the_training_arena_is_fought_at_contact() {
        let a = Arena::training(10.0);
        assert_eq!(a.engagement_range(), crate::rules::space::CONTACT_RANGE_M);
        assert_eq!(a.gap(), 0.0);
    }

    /// A RANGE IS TWO POINTS, and either of them may move. The web api puts the
    /// player on the origin and the target up the y axis, but nothing in the
    /// engine may depend on that — the moment there are two targets, one of
    /// them is not on an axis.
    #[test]
    fn engagement_range_is_the_distance_between_the_two_of_them() {
        let mut a = Arena::training(10.0);
        a.target_at = Vec2::new(0.0, 30.0);
        assert_eq!(a.engagement_range(), 30.0);
        a.player_at = Vec2::new(6.0, 22.0);
        assert_eq!(a.engagement_range(), 10.0);
    }
}
