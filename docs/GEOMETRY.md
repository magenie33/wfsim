# Explicit 3D combat

Player simulations and the optimizer use `scene_3d` with player and enemy models.
Diagnostic requests can omit it to exercise the planar control in MECHANICS §11.
Live pose, emission, world-query and explosion providers have the calibration
limits described below.

## Aim and actors

The `source_standard` preset uses 10 m horizontal controller-center distance
for standing firearms and controller contact for standing melee. Formation
offsets are preserved. The arena draws the projected controller radii from
the source profiles.

Official rulers select a ranged or melee scene with explicit placement.
The arena remains a top-down view. The ranged scene starts at 10 m center
distance. The melee scene starts at controller contact. A companion without
a qualified carrier uses the standing reference emitter for the standard
preset. Its weapon damage and companion rules still apply. Standard geometry
uses the Heavy Gunner's posed collision volumes when the selected target has
no model. Movement flags retain the standing geometry in this preset.
Additional wielders use the shared reference pose and a reference emitter.
Ability placement uses each ability's existing rules on the projected arena.

The floor map supplies `aim_at` in ground-plane coordinates. A point inside
a target's controller selects that actor's weak-point or body anchor. A
point elsewhere uses its own horizontal coordinates and the corresponding
anchor height of the nearest actor. Contacts are resolved in 3D along the
posed muzzle ray, including intervening enemies. The standing melee arc
faces the indicated floor-map direction.

In 3D, `weakpoint_aim_pct` weights the selected weak-point center against
the ordinary body anchor. `miss_pct` assigns deliberate misses per physical
round, including its multishot copies. A deliberate miss spends the firing
action and settles no contacts. Scatter and intervening geometry can produce
additional misses. Existing scenes can still supply `headshot_pct`.

Set `scene_3d` to `{"preset":"source_default","placement":{"kind":"center_distance","distance":5}}`
to use the standing open-arena preset. The simulator's geometry picker offers
the preset for the weapon and target profiles in `/api/meta.scene_3d_source_default`.
The preset uses the fight's `player_at`, `target_at` and `formation` roots,
then applies the requested placement. Omitted placement uses physical
controller contact. Each actor in the formation resolves its own enemy
profile. The standing Excalibur, from the same source data as explicit
scenes, faces the aimed actor. The formation faces the shooter along that
axis with the optional shared `enemy_yaw_deg` angle relative to frontal.

The preset supports primary, secondary, Archgun and robotic companion firearm
collision routes and approximate standing melee. It loads the weapon attachment
models from `geometry/weapon-attachments.yaml`, including atmospheric Archgun
mounts and modular Kitgun barrel mounts. Each catalog model projects an
unambiguous named mount and its usable declared firing position into a
source-default pose, honouring Warframe-specific weapon-hand bone overrides
(`chroma_prime`, `narin`). A gun without a bound standing attachment uses the
wielder's right-hand reference mount. The picker labels that reference,
and the combat record reports `emitter: player_mount` or `attachment`.
`/api/meta.scene_3d_source_default.reference_weapons` lists the guns that use
the reference mount. The preset includes Thrax Centurion, Corrupted Heavy
Gunner, Crewman, Demolisher Devourer, Legacyte, Techrot Babau, the five
Hokra Brothers and the six Acolytes (Angst, Malice, Mania, Misery, Torment
and Violence). Box hitboxes (`Shape::Box`) and normal-hit weak-point
overrides (`mTreatHeadshotAsNormalHit`) are preserved per slot. The Demolisher
has its mine slots disabled in this pose. The Acolytes use their separate posed
damage proxies and the controller declared by StalkerWalk. Their head capsule
supplies the standing aim anchor and their posed hip supplies the steering
center. The radial and kinematic reverse-ray paths use `radial_proxy` when
present.

The standing Hokra profiles preserve proxy order. Hokra-Zef, Hokra-Sten,
Hokra-Skoth, Hokra-Ruuv and Hokra-Vekk have 31, 32, 28, 24 and 30 proxies
respectively. Magnetic break selects weakpoint slot 0 on each. A frontal
level ray from 10 m aimed at that slot's center first reaches slots 25,
25, 24, 18 and 0 respectively. Only Hokra-Vekk exposes that center along
this ray. The struck proxy determines the damage and critical bonuses.

A robotic companion firearm uses its default autonomous hovering or ground
carrier profile from `geometry/source-default.yaml` when `scene_3d.carrier` is
omitted, including companion seats in `also_acting`. Requests may still supply
an explicit `scene_3d.carrier` with a complete `player` model, `camera` mount
and world-space `reference_point`. `/api/meta.scene_3d_source_default.carrier_weapons`
lists applicable entries. The weapon's AI and aim policies retain their catalog
conventions. Installed follower offsets and live poses remain separate inputs.

Weapon 3D firing profiles in `data/geometry/source-default.yaml` define hand
mounts, model-bone poses, cycling sockets and per-form firing positions. A
transforming weapon can reuse one origin when both forms share the same mount
and firing position (for example Torid), or use `round_order_by_form` when the
transformed form uses a distinct attachment. Alternating dual-wield weapons
select main-hand and off-hand attachment transforms in round order, starting on
the main hand. `scripts/check_scene_coverage.py --url <dev-url> --out <file>`
records the one-target trace and admission outcome for every advertised mode
and fixed gauge-transformed form.

`headshot_pct` is reticle intent in this scene. At 100 the player keeps aiming
at the selected head proxy and completely compensates recoil. The standing
preset converges the muzzle on the center of a visible selected head. When a
target is displaced by a grouping pull, harpoon, launch or lifted drift, or its
hitboxes shift into the Lifted or Knockdown-prone reaction pose, the reticle
tracks the active posed proxy center (frozen in place while at 10 Cold stacks).
Under `InstantRespawn`, a dying target emits its death effects (such as the
composite Tau-Impact tether, Melee Vortex, lingering Gas clouds, Blast
detonations and corpse explosions) from its live death coordinates, while its
replacement respawns at the original formation slot. An earlier camera
obstruction supplies the convergence point if it intercepts that aim. Explicit
supplied scenes use their camera surface intersection. Intrinsic spread, muzzle
position, homing and intervening bodies still determine contact. Only an actual
head contact receives head damage, head triggers and weakpoint charge.
`gauge_charging_headshots` selects head intent while charging; it does not
bypass collision. Saved field names retain their wire spelling.

An explicit 3D request defaults to the Excalibur standing controller and
default bones in `data/geometry/excalibur-standing.yaml` when it omits
`player` or supplies only `player.equipped_fire`. The player root uses
`player_at` on the ground plane. The default camera at `(0,1.8,-3)` relative to
the root and the Excalibur head reference furnish the omitted aim inputs.
Weapon-specific firing geometry comes from `equipped_fire`; the right-hand
mount provides the fallback origin.

A complete player model supplies its world transform and controller
dimensions, current avatar-local bone transforms, camera and muzzle mounts,
and the independent reference point used by eye projection. Each mount is
`world * posed bone * local attachment`. Physical-controller height does not
stand in for head or muzzle height. Enemy models supply their world transform,
posed bone/attachment proxies, acquisition anchor and steering center. Enemy
order matches the arena: aimed enemy first, then `formation`.

The scene supplies its camera-ray result to the player eye projection. The
projection uses binary32, extends the target by camera forward when the
reference projects beyond the target, and uses avatar forward for the
coincident fallback. The eye basis and the actual firing origin are separate
outputs. The scene builds its launch basis from that muzzle to the resolved
reticle point. A coincident point or a point behind the muzzle's forward plane
uses the eye basis. Each physical round applies intrinsic spread around the
launch basis, then queries the scene from the muzzle. Different hand positions
can produce different directions toward one reticle point. Geometry along the
muzzle ray can intercept that round.

The optional `player.equipped_fire` describes installed weapon attachments
and their round order. Each attachment supplies its player-bone `mount`,
weapon-local posed `bones`, starting `initial_cursor` and ordered firing
`profiles`. Each profile contains a list of firing positions with a weapon
bone index and local transform. The fire origin combines the mounted weapon
transform, the current weapon bone and the local firing transform. A missing
bone uses identity. A missing mode selects profile zero. An empty profile
array uses the mounted weapon transform.

The supplied `round_order` repeats across ammo rounds. Each entry selects an
`attachment` and `mode`. Optional `round_order_by_form` entries use the
active weapon form id, such as `incarnon`. Each form-specific order retains
its own ammo-round position across switches. Other forms use the default
`round_order`. Attachment firing-position cursors belong to the attachment:
reads leave the cursor unchanged, and advances wrap the cursor when the
profile has at least two positions. On a mode change the scene indexes the
retained cursor modulo the number of positions in that profile.
`refresh_per_iteration` advances before each additional physical round in the
same emission. `advance_after_round` advances after the last physical round.
Additional hit instances that ride the same physical round share its origin.
Each simulation starts from the supplied cursor values. Omit equipment to
use the single muzzle mount. Live hand order, pose installation, cursor reset
and spread-state transitions remain calibration inputs.

An explicit request supplies all enemy models. Scene preparation checks for nonfinite, singular or
nonuniformly scaled transforms, controller/world scale disagreement and
missing selected mounts/proxies. The resolved faction bracket currently requires
one combat faction per scene. The prepared scene is immutable. The shared `parse_fight`
projects its actor roots into the arena for existing target/status consumers;
a search's replay retains the complete original scene.

`placement.kind` is `supplied`, `contact` or `center_distance` with `distance`.
Automatic placement translates the entire formation along its horizontal aim
axis. Contact supports upright controllers on one floor with overlapping inner
segments: the float32 installed radii sum plus the **moving player's** skin.
Height enters the capsule-segment overlap check. Other contact arrangements
need supplied positions; this is not a general character-controller solver.

## Collision and settlement

Standing melee uses the resolved controller capsules for reach and the
existing forward cone or full-circle swing rule. The scene precomputes
distance, cone membership, and the nearest-first order once. Per-swing range
buffs still choose contacts from that order. Contact, slam and Melee Influence
areas query the posed volumes. Spectral Daggers use the nearest 3D
controller distance for acquisition and retain their attack clock.
Melee keeps its existing action clock and
settlement. Stance animation sweeps, the airborne pose during a slam, and
glaive bounce/homing continue to use the existing approximations.

Collinear zero-spread rounds share one physical ray and roll their multishot
share per pierced body. Whenever effective spread is positive or a non-beam
multishot pattern applies (`extra_floor`, `multishot_cone`, `fan`,
`extra_spread`, `first_pellet_pinpoint`), each physical projectile samples its
own 3D trajectory and settles independent direct and radial hits without
cross-projectile victim deduplication. The path is queried against every
enemy's posed sphere/capsule/box proxies, ordered by nearest contact. Range,
part, flight length and arrival time belong to that contact. Every receiving
body uses the ordinary pellet damage, critical, status, buff and ledger code
with its own state. A penetrated body independently resolves its part.

The analytic query uses binary64 geometry. Y is up; transforms are row-major
3x4 matrices applied to column vectors. Capsule height describes its inner
local-Y segment and excludes its caps. The supplied world scale is applied
once. AABB pruning encloses the posed primitives. Ray enable and part exclusion
are respected by the component query; contact is strictly before the ray limit.
The posed scene prepares the ordered camera intersections for both aim anchors.
At emission it selects the first currently eligible actor. Larger formations
traverse a bounding hierarchy, then use the same per-actor tests. Nearest-only
queries retain entry distance and actor order without collecting the full list.
Spatial damage settlement reuses the acting mode's configuration and updates
the recipient's target fields when the body changes.

The ordinary-gun adapter supplies the body's nearest entry and farthest proxy
exit to the trace-gun fragment. Laetum base fire selects `projectile_reverse_query`
and uses the kinematic reverse-ray route. In straight flight, the entry point
is the reverse anchor. The ray starts ahead of it by `f32(remaining * 1.1)`.
The scene intersects that segment with the matching posed collider, selects the
last matching handle, and subtracts the binary32 distance from the remaining
budget. Equality permits continuation. A zero-length crossing advances the shot
by 0.01 units without spending budget. A stopped shot retains its entry as the
end and its remaining budget. Forward sweep width, reverse world filtering and
terrain remain calibration boundaries. The pierced enemy settles its own contact
through the ordinary damage path.

Guided impact uses the published projectile translation for the blast origin.
The arming accumulator in the first-impact route includes the attempted
substep's flight distance. It must exceed 0.25 for radial dispatch. The direct
impact still resolves at equality. On an armed impact, candidate membership
uses sphere overlap against the supplied `radial_proxy` or the detailed posed
shapes when that field is omitted. `radial_proxy.local` is relative to the
avatar and can supply the collision scale independently of the visible mesh.
Recipients are processed by nearest point of their candidate AABB, keeping the
scene order for equal distances. Each owner is processed once, and the nearest
detailed attachment gives its radial contact part and falloff distance. Other
radial projectiles use the impact point and distance to the closest detailed
surface.

The damage path retains the measured weak-point conditions, per-instance
settlement and independent weak-point triggers across pierced bodies.
[M60](measurements/M60-headshot-bonuses-add.md),
[M62](measurements/M62-volley-settles-per-pellet.md),
[M103](measurements/M103-latron-bounces-punch-through-and-the-gauge.md),
[M123](measurements/M123-acuity-is-three-point-four-nine-eight.md).
Radial damage follows the existing area damage rules. Live filter enrollment,
cover and damage acceptance are open. Status areas retain their planar policy.

Continuous fire traces posed contacts per tick. Beams with positive spread,
child-beam quaternions (`Phantasma`), converging or oscillating fans (`Phage`,
`Convectrix`) or per-ray smoothed wandering emit independent rays per rolled
multishot iteration, deduplicating ray tags per victim so multi-collider
piercings never double-count. Beams with a positive endpoint `damage_radius_m`
spend zero punch-through unless `infinite_body_punch_through` is set, anchor
missed rays on floor contact before range limit, deduplicate sphere origins
within `1e-4` per axis, and enforce batch exclusion so overlapping spheres and
direct hits cap each sphere-only bystander at one hit while each distinct
primary or sphere recipient seeds its own sequential chain tree.
Acquisition checks the angle to posed body centers and the reach from the
player's root. Acquired beams and live tendrils select distinct bodies outside
the primary contacts. A tendril's direct kill cannot earn another tendril.

All chain seeds are marked before the first hop. Each sequential path picks
the nearest fresh root in 3D and considers repeats only after fresh
candidates run out. A path cannot return to one of its own recipients.
Vermisplicer primary fans out from its final direct contact and excludes
the bodies already struck by the ray. Torid's single initial sphere and
per-target ramp use [M15](measurements/M15-torid-incarnon-chain-nodes.md).
The path preference uses [M52](measurements/M52-chain-path-is-fixed.md) and
[M86](measurements/M86-a-chain-prefers-a-body-nobody-has-reached.md).
The ordinary damage pipeline resolves links through their seed and each
recipient's state. A per-target ramp advances once per tick and follows
the target generation. Broadphase tie order, first-tick activation and
world-cover filters remain uncalibrated. The combat trace reports
`beam_endpoint` and `beam_contacts` alongside primary impacts.

Lingering fields spawned by a projectile contact stay at that contact
and test posed bodies for every tick. They keep the spawning form's
damage and the existing lifetime and stack rules.
[M13](measurements/M13-torid-field-tick-clock.md) fixes Torid's first tick
to the impact. Reload grenades use the configured fan and posed 3D contact and
falloff at the reticle reach for the modeled throw. Release-to-impact
timing, gravity and installed release pose are still open.

Stug piles retain the struck actor, proxy and contact point. Merge, fuse,
tick and explosion damage retain [M127](measurements/M127-stug-base-blob-ticks-and-multishot.md).
Grimoire orbs launch along the posed reticle, travel in 3D and slow when
their segment reaches a body. Each strike tests the current extent and its
links use the 3D distance between roots. The blast measures from the fuse
position. The projectile's collision width and target order are open.

Scourge throws plant the 14 m, five-second pulse around the actual contact.
The next throw cancels future pulses and each applied debuff keeps its
lifetime. Bullet attraction and floor attachment remain open. Ballistica counts
qualifying ghosts at the struck actor's range from the wielder. Ghost attack
simulation is outside the combat model. Haalvu distributes locked rounds among
eligible posed candidates ordered by angle. The lock retains the declared miss
and head estimates, and the round's physical segment resolves the struck part.
Installed lock order and shot poses remain open.

Hitscan auto-ricochet Incarnon forms (`Bronco`, `Bronco Prime`, `Dual Toxocyst`,
`Lato`, `Lato Prime`, `Lato Vandal`, `Sicarus`, `Sicarus Prime`, `Soma`) roll
their per-form `chance` on direct avatar contact, gather live enemies whose
radial body overlaps the declared `range_m` sphere, pick one candidate
uniformly at random, aim at a uniformly chosen hitbox proxy center (AABB
midpoint fallback), and trace the redirected segment. Dual Toxocyst retains the
observed head-aim share from M111 in planar mode. Projectile and hitscan
ballistics parameters in `data/geometry/ballistics-runtime.yaml` supply
kinematic flight stepping, expanding-wave dimensions, arming distance, mid-air
expiry fuses (`Corinth` airburst), decomposed `(e_n, e_t)` bounce restitution,
cone-gated `dist / cos(theta)` bounce target seeking, cluster submunitions
capped at `min(K, 20)` per detonating parent, and infinite punch-through depth
(`Zenith`). Kuva Drakgoon uses reflection at posed blocking surfaces and the
open-arena floor with launch speed 130 and equal normal/tangent restitution.

Latron, Prime and Wraith Incarnon launch the physical projectile along the
reticle ray from the eye basis in their eye-based firing regime. The muzzle
locates the visual emission. Each 3D surface contact has its own explosion
and recipient falloff. The parsed projectile profile permits five reflections
(six eligible contacts), with a launch speed of 120 m/s and 0.5 restitution.
First contact arms the 2.4 s timer; later contacts keep the same expiry. An
unarmed flight reaching the scene trace limit produces no timed explosion.
These controls come from W3D-EMIT-01, W3D-ROUTES-01 and the unified 3D aim
controls. [M103](measurements/M103-latron-bounces-punch-through-and-the-gauge.md)
records three observed reflections. Missing walls and live collider changes
on death limit which trajectories the arena can reproduce.

Secondary Irradiate uses the original victim's entity root and a 3D overlap of
eligible recipients within its declared radius, reading the root independently
of visual and avatar-anchor transforms. Settlement retains the
[M59](measurements/M59-laetum-incarnon-irradiate-echo.md) calibration. Damage
packet grouping and resumption timing remain open.

The scene refuses unsupported melee, corpse explosion, dagger and ability
routes. Guided-projectile penetration and speed modifiers require dedicated
support. The production and board presets retain their scene.

## Homing

The Akarius entries carry homing steering inputs: initial speed 40, maximum
80, acceleration 40, turn duration 0.08, seek range 30, cone 10 degrees,
strict flight-distance-greater-than-zero acquisition gate, and blade radius
0.02. These fields are consumed by the explicit scene. The planar debugging
scene retains its declared projectile-flight convention.

The numerical step retains the quaternion, three angular velocities and bank
state. It uses deterministic look-at, Euler/quaternion conversions, angle
wrapping, binary32 polynomial sine/cosine, arcsine and table-reduced arctangent
helpers (`engine/src/rules/geometry/rotation.rs` and `rotation_tables.rs`).
Turning duration is multiplied by five without a retained target and floored at
binary32(1e-6). Bank steering uses the supplied world quaternion separately
from the retained rotation. Flight distance accumulates bounded speed times the
time step, independently of rounded position.

The ordinary update refreshes acquisition once before its fixed-substep loop.
It retains an eligible installed target. The empty-history branch tests
candidate-root range and ranks eligible candidates by candidate-anchor distance
divided by cone dot. A smaller visible score can replace the current winner.
Equal scores keep the earlier enumerated actor. The scene supplies the ordered
list, eligibility and separate steering center. Acquisition visibility uses
posed geometry by default; `clear_homing_visibility` bypasses occlusion checks
for open-grid tests. Flight still collides with bodies.

`frame_seconds` is the fixed substep duration. Each `guided_updates` entry
specifies `substeps` and whether to `publish_transform` after that update.
Subsequent updates have one substep and publish their completed translation.
An impact during an update uses the previous published translation, initially
the supplied muzzle position. A projectile without an impact ends without a
radial event. Live update cadence, launch state and alternate ownership
predicates remain inputs for calibration.

The non-sweep movement branch queries the center, positive side and negative
side segments in order. They share the retained start; the center endpoint uses
1.2 times the physical displacement, and side endpoints add or subtract blade
radius along the supplied world quaternion's right axis. Empty movement
advances by the physical displacement. A back-facing contact normal advances to
another segment. For modeled combat the posed-body adapter supplies
nearest-actor ordering, an opposing normal and settlement at the supplied step
boundary. Real physics engine records, world surfaces, impact continuation,
contact timing and dynamic poses remain outside the model.

## Verification

```sh
cargo test -p wfsim-engine --lib rules::geometry
cargo test -p wfsim-engine --lib scene::tests
cargo test -p wfsim-webapi --lib scene_tests
cargo run --release -p wfsim-webapi --example scene_fights -- fights.json
cargo run --release -p wfsim-webapi --example scene_fights -- equipped-fights.json --equipped
cargo run --release -p wfsim-webapi --example scene_fights -- standing-head.json --standing-head
cargo run --release -p wfsim-webapi --example geometry_builds -- calls.json builds.json
cargo run --release -p wfsim-webapi --example scene_controls -- calls.json controls.json
```

`scene_fights` runs 5x5 supplied models at 3-unit spacing for both enemy
scales, contact and named center separation 5, with real intrinsic spread.
It retains every request, simulation and combat record. Two explicit muzzle
controls are used: `(0,1.5,0.3)` and a muzzle placed on the camera ray. The
latter isolates homing from parallax; neither is a claim about an equipped
Akarius/Laetum animation. The `--equipped` control composes the default
Excalibur weapon-hand bones with each weapon's firing positions. It supplies
right then left for the Akarius Prime burst and advances only the hand used.
The `--standing-head` control uses the default player through the shared API
parser. It places 25 Corrupted Heavy Gunners at 3-unit spacing with the
front-middle root 5 units from the player. It tracks that actor's head proxy
center, samples intrinsic spread over 48 fixed seeds per loadout and uses
1/64-second guided substeps. It retains the first actor and part, ordered direct
contacts, homing acquisition and the recipient count of each armed blast for
Akarius Prime, stock Laetum and Laetum with Seeker.

The `/api/log` response carries `scene_3d.flights`: shot/round, camera, muzzle,
aim anchor, the eye projection's basis origin and target, launch direction,
selected homing target and contacts with part, entry/exit, travel time,
thickness and remaining budget. When equipped, the trace includes the chosen
attachment, profile and cursor in `fire_origin`.
Guided flights include the submitted `blast_center` and `radial_impacts` when
present. Each radial point is the recipient's selected attachment.
This diagnostic is bounded separately by the requested record limit and reports
its dropped count. Damage stays in the existing combat stream and ledger.

The build harness exhausts each declared scope with two reference seeds, reports
settling/rank/list recall separately and asserts ranked replay score, DPS and
kills exactly. Existing `build-calls.json` without a scene is an aim-weight
sensitivity experiment; it does not measure geometric headshot probability.
Full gameplay calibration still needs live equipped poses/origins, world-query
bindings and independent in-game measurements. No golden value is changed by
these supplied-state experiments.

`scene_controls` projects every actor root from the prepared engine scene into
a planar control request. It preserves the complete formation, including bodies
that took zero damage. A simulation report lists damaged bodies and cannot
serve as the formation source. The explicit scene remains the authority.

## Repeated rays from a fixed origin

Each firing seat can index two origins in a posed scene, one per aim choice.
The index is built on a repeated origin and width, matched by their exact
bits. On a forward face it projects each enabled round proxy into two ranges
of slopes. Looking up a ray intersects the two sets of candidate slots. A
candidate still passes the original actor and proxy bounds and the exact
primitive query, in slot order. Projection uses infinite forward rays because
a proxy beyond the weapon's reach can extend the exit of a nearer contact on
the same body.

The projected box encloses the transformed capsule stem, expanded by
`(17/16) * (scale * radius + ray_width) + 0.02` on each axis. A sphere uses
a zero-length stem. The existing inverse-transform check bounds world stretch
by 17/16. The screen additionally checks both stem endpoints against the
stored inverse, limits local half-height and radius to 16, scale to [0.5, 2],
and endpoint offsets from the origin to 128 per axis. The 2 cm guard covers
roundoff at tangencies in this range. Both directions near a capsule axis
always remain candidates, including the reference quadratic's subnormal
roots. Boxes and unsupported poses keep all their slots. Rays outside the
indexed face and formations above 64 actors or 32 slots per actor use the
ordinary query.

For independent direct beam rays with infinite body punch-through, the first
contact on a body and its first upgrade to a head hit supply the retained
impact. Later hits add one tag each. With a zero metre budget, an already
retained head only requires an existence query. A retained body hit can use
the same query when the candidate slots contain no heads. Positive metre
budgets still accumulate crossings in entry order. Recording, guided and
secondary paths keep the individual flight records they consume.

### Projectile walls

A supplied scene or standing preset may set `projectile_wall_half_extents_m`
to the positive X and Z distances from the player root to the walls. The
default arena is open on both horizontal axes. Straight firearm rays end at
the nearest wall. A surface-reflecting round spends its remaining reach along
each reflected leg. A wall reflection can carry a wave through a previously
struck body again. The player projectile profiles supply the reflection
budgets for Drakgoon flak, Panthera blades and the Tenet Arca Plasmor wave.

For a gravity-driven contact blast, `ballistic_target_velocities_mps` can
supply one XYZ velocity per posed enemy. The supplied pose is the sight
picture at release for each shot. Each physics step sweeps the projectile
relative to that enemy. Each explosion queries the victim at the elapsed
flight time. This models repeating the same shot against a crossing target.
Omitting velocities leaves the targets stationary. Spore sacs use the
projectile profile's separate normal and tangential bounce restitution.

A timed airburst is an alternate-fire input after each release. Every live
arrow uses the earliest scheduled input following its release. Contact
before the scheduled input detonates it once. Beam chains with corpse
conduction use a 15 s stationary conductor. An occupied respawn position
has one routing node. A corpse takes a hop and its attenuation but receives
no damage. The conductor lifetime uses the ordinary Grineer/Corpus corpse
duration from [Desecrate](https://wiki.warframe.com/w/Desecrate).

`incoming_fire` supplies enemy shot segments (`at`, `from`, `to`,
`radius_m`) on the engagement clock. A vulnerable rocket crossing the segment
before its normal contact detonates at the intersection. Ogris variants use
a 0.15 m interception radius as a collision-size assumption. The reticle-guided
launcher uses optional `reticle_updates` (ordered release-relative times and
world-space points). Its aimed speed transitions after 0.1 s, with a 0.3 s
blend and a 720°/s turn limit. Both firing stances detonate a surviving rocket
at six seconds.
