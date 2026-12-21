use super::*;
use crate::data::abilities::{resolve, AbilityPick, Caster};
use crate::rules::damage::DamageVector;

/// THE FOUR READINGS OF M79, and the arithmetic that lands on all of them.
///
/// A Magistar carrying a `+100 Base Damage` Incarnon perk was measured four
/// ways, and one formula fits every one:
/// **`mods x (weapon base x attack multiplier + flat)`**, with Condition
/// Overload reading the weapon's half only and Eclipse not reaching the
/// term CO put in the bracket.
///
/// Every number below the weapon comes from data — the base, the perk,
/// Primed Pressure Point — so the four readings are what this test adds.
#[test]
fn the_magistars_measured_flat_base_damage_ladder() {
    let evos = ["magistar_evo1_incarnon_form", "magistar_edge_of_justice"];
    let base = crate::model::WeaponBase::from_data("magistar", true, &evos);
    assert!((base.base_vector.total() - 310.0).abs() < 1e-9, "the fixture moved");
    assert!((base.unswung_base - 100.0).abs() < 1e-9, "the perk is the flat add");
    let f = base.unswung_fraction();

    // READING 1 — the stance's forward combo at x2, nothing else on the
    // build, measured **536** on a Deimos Runner (every physical type x1.0
    // there, so no faction column to read past).
    let swung = base.base_vector.scale((1.0 - f) * 2.0 + f);
    let mb = base.base_vector.total() * ((1.0 - f) * 2.0 + f);
    assert!((mb - 520.0).abs() < 1e-9, "the attack's base is {mb}");
    let hit = swung.quantized_against(mb).total();
    assert!((hit - 536.25).abs() < 0.01, "computed {hit:.2} against a measured 536");
    // …and the flat INSIDE the multiplier — what this engine did — reads
    // 639, which is the reading this test exists to refuse.
    let inside = base.base_vector.scale(2.0).quantized_against(620.0).total();
    assert!((inside - 639.375).abs() < 0.01, "{inside}");

    // READING 3 — the HEAVY SLAM at x3 under Primed Pressure Point's +165%,
    // measured **2902** against Deimos' x1.5 Blast column: 2902 / 1.5 is
    // 1934.7 and the formula says 1934.5. The explosion has carried the add
    // as an absolute since M69, so this half asserts the base it lands on.
    let slam = crate::model::WeaponBase::from_data("magistar_heavy_slam", true, &evos);
    let r = slam.radial.as_ref().expect("the heavy slam explodes");
    assert!((r.base_vector.total() - 730.0).abs() < 1e-9,
        "the explosion's base is {}", r.base_vector.total());
    assert!(((r.base_vector.total() * 2.65) - 1934.5).abs() < 0.01);
    // …and READING 2, the ordinary slam at x2 on the same build: 1378.
    assert!((2.65_f64 * (210.0 * 2.0 + 100.0) - 1378.0).abs() < 0.01);

    // READING 4 — the same forward swing under a 60% Heat mod, one
    // Condition Overload stack (+80% on one status type) and a 30%
    // Eclipse, measured **1644**. The bracket is the weapon's half only,
    // so CO reads 420 of the attack's 520; the grid is that 520 and never
    // the elements, which ride on top of it.
    let mut hot = base.base_vector;
    hot.add(DamageType::Heat, base.base_vector.total() * 0.6);
    let swung = hot.scale((1.0 - f) * 2.0 + f);
    let co_fraction = base.co_base_fraction() * 2.0 / ((1.0 - f) * 2.0 + f);
    let bracket = 1.0 + 0.8 * co_fraction;
    let at = mb * bracket;
    let snap = swung.scale(bracket).quantized_against(at).total();
    assert!((snap - 1391.0).abs() < 0.01, "{snap}");
    // ECLIPSE MISSES THE CO SHARE, which is the whole of M79's fourth
    // reading: multiplying the finished bracket reads 1808 instead.
    let co_share = (0.8 * co_fraction) / bracket;
    let out = snap * eclipse_at(1.3, co_share);
    assert!((out - 1644.5).abs() < 0.6, "computed {out:.1} against a measured 1644");
    assert!((snap * 1.3 - 1808.3).abs() < 0.6, "{}", snap * 1.3);
}

/// A fixed weapon and a fixed fight, so the only thing moving is the buff.
fn params(abilities: &[(&'static str, Option<f64>)], strength: f64) -> FightParams {
    let picks: Vec<AbilityPick<'static>> = abilities
        .iter()
        .map(|(id, secs)| AbilityPick { id, duration_seconds: *secs, element: None, strength: None })
        .collect();
    FightParams {
        damage: DamageVector::new().with(DamageType::Impact, 100.0),
        dot_modified_base: Some(100.0),
        fire_rate: 1.0,
        magazine_size: 1e9,
        duration_seconds: 10.0,
        base_crit_chance: 0.0,
        unmodded_crit_chance: 0.0,
        body_parts: vec![BodyPart {
            name: "body".into(),
            aim_weight: 1.0,
            multiplier: 1.0,
            is_head: false,
            is_weak_point: false,
            crit_bonus: false,
            ..Default::default()
        }],
        abilities: resolve(&picks, &Caster { strength, ..Default::default() }, "", "primary"),
        ..FightParams::default()
    }
}

fn direct(p: &FightParams) -> f64 {
    run_once(p, &mut crate::rules::rng::Rng::new(3)).sources.direct
}

/// MICROWAVE IS A STATUS TYPE AND NOTHING ELSE, which is exactly what makes
/// it worth modelling: it is invisible in game and invisible in a damage
/// vector, and the only place it shows up is the COUNT a Condition-Overload
/// bonus multiplies.
///
/// VERBATIM (wiki `Microwave`): *"not listed in the game UI, however is
/// counted towards the damage calculation bonus with Condition-Overload
/// type equipment"*, naming Condition Overload, Galvanized Aptitude,
/// Galvanized Savvy, Galvanized Strike, Secondary Shiver and the Cedo.
///
/// Asserted as an EXACT step of one type's worth, not as a direction: at
/// +50% a type, one more type is x1.5 on the CO bucket, and a fixture that
/// merely went up would pass with it counted twice.
#[test]
fn microwave_is_one_more_status_type_and_nothing_else() {
    let fixture = |on: bool| {
        let mut p = params(&[], 1.0);
        p.applies_microwave = on;
        // ONE status type from the vector — Toxin — plus Microwave when it
        // is on. A forced proc so the count is not a coin flip.
        p.damage = DamageVector::new().with(DamageType::Toxin, 100.0);
        p.dot_modified_base = Some(100.0);
        p.status_chance = 1.0;
        p.co_per_type = 0.5;
        p.co_base = crate::model::CoBase::whole();
        p.magazine_size = 1e9;
        p.duration_seconds = 20.0;
        run_once(&p, &mut crate::rules::rng::Rng::new(17))
    };
    let off = fixture(false).sources.direct;
    let on = fixture(true).sources.direct;
    assert!(off > 0.0, "the fixture must deal damage");
    // 1 type -> x1.5, 2 types -> x2.0. The RATIO of those is 4/3, and it
    // is that rather than "more" because a double count would read 5/3.
    let ratio = on / off;
    assert!((ratio - 4.0 / 3.0).abs() < 0.02,
        "one more status type at +50% each: expected x1.333, got x{ratio:.4}");

    // …AND A WEAPON THAT DOES NOT APPLY IT CANNOT BE HANDED ONE. Two
    // weapons in the game have it and the data says which.
    assert!(crate::data::weapons::spec("kuva_nukor").is_some_and(|s| s.applies_microwave));
    assert!(crate::data::weapons::spec("torid").is_some_and(|s| !s.applies_microwave));
}

/// ENERGIZED MUNITIONS BUYS RELOADS, not damage — the first ability buff in
/// this file that moves no damage bracket at all.
///
/// VERBATIM (Energized_Munitions): "improve all equipped weapons' Ammo
/// Efficiency by 75%", and "This ability reduces ammo usage to 1 after
/// every 4 shots. The way this works is by dividing the ammo cost so each
/// shot consumes a quarter of the original, and keeps track of the
/// fractions as well."
///
/// So a 4-round magazine fires SIXTEEN shots per reload, and the number
/// this test reads is the reload count. Asserted as an exact ratio rather
/// than a direction: 75% is the one figure the whole ability is, and a
/// wrong bracket (adding where it multiplies, or landing on the reserve
/// instead of the magazine) moves it off 4x immediately.
#[test]
fn energized_munitions_quarters_what_a_shot_costs_the_magazine() {
    let fixture = |abilities: &[(&'static str, Option<f64>)]| {
        let mut p = params(abilities, 1.0);
        // A SMALL magazine and a long fight, so reloads are the thing being
        // counted; `params` gives 1e9 rounds, which never reloads at all.
        p.magazine_size = 4.0;
        p.reload_seconds = 1.0;
        p.duration_seconds = 120.0;
        p.infinite_reserve = true;
        run_once(&p, &mut crate::rules::rng::Rng::new(5))
    };
    let plain = fixture(&[]);
    let buffed = fixture(&[("energized_munitions", None)]);
    assert!(plain.reloads > 10, "the fixture must actually reload: {}", plain.reloads);
    // SHOTS PER RELOAD is the invariant, not the reload COUNT: a buffed run
    // spends less of the 120 s reloading, so it fires more shots and the
    // counts move by less than four. A 4-round magazine at quarter cost is
    // 16 shots before it runs dry, and that is exactly the ability.
    let per = |r: &RunResult| f64::from(r.shots) / f64::from(r.reloads.max(1));
    let ratio = per(&buffed) / per(&plain);
    assert!((ratio - 4.0).abs() < 0.25,
        "75% efficiency should quarter what a shot costs: {:.1} -> {:.1} shots a magazine (x{ratio:.2})",
        per(&plain), per(&buffed));
    // …AND THAT IS WHERE THE DPS COMES FROM: the same 120 seconds, fewer of
    // them spent reloading, so more shots leave the barrel. This is the
    // whole reason an ammo buff belongs in a damage calculator.
    assert!(buffed.shots > plain.shots,
        "fewer reloads must buy shots: {} -> {}", plain.shots, buffed.shots);

    // …AND ABILITY STRENGTH DOES NOT MOVE IT. The page's row carries no
    // Strength icon, so a 300%-strength frame gets the same 75% — a card
    // that scaled it would promise 225% efficiency, i.e. free shooting.
    let strong = {
        let mut p = params(&[("energized_munitions", None)], 3.0);
        p.magazine_size = 4.0;
        p.reload_seconds = 1.0;
        p.duration_seconds = 120.0;
        p.infinite_reserve = true;
        run_once(&p, &mut crate::rules::rng::Rng::new(5))
    };
    assert_eq!(strong.reloads, buffed.reloads,
        "ammo efficiency is not affected by ability strength");
}

/// ROAR IS A BANE MOD, and this asserts exactly that and nothing more: it
/// lands in the bracket `faction_multiplier` already is, so a +50% Roar is x1.5
/// on the hit — and the bracket's own squaring on status follows without a
/// line of code, which the DoT test below is for.
#[test]
fn roar_multiplies_the_hit_by_its_faction_bracket() {
    let none = direct(&params(&[], 1.0));
    let roar = direct(&params(&[("roar", None)], 1.0));
    assert!(none > 0.0);
    assert!((roar / none - 1.5).abs() < 1e-9, "x{:.4}", roar / none);

    // …and STRENGTH is linear, so 200% strength is +100%.
    let strong = direct(&params(&[("roar", None)], 2.0));
    assert!((strong / none - 2.0).abs() < 1e-9, "x{:.4}", strong / none);
}

/// A TARGET'S OWN MULTIPLIER RIDES THE FACTION BRACKET, and this pins the
/// POSITION rather than the size — the size is one yaml field and moves
/// with a measurement, the position is the claim (MEASUREMENTS M89).
///
/// Roar is the instrument because it is the only bracket member that can be
/// on the WRONG SIDE and still look right on a hit: at x0.8 and +50%,
/// "inside" is `(1 + 0.5) * 0.8 = 1.2` and "outside" is `1 * 0.8 + 0.5 =
/// 1.3`. Both are "Roar helps"; only one is the bracket.
#[test]
fn a_targets_multiplier_rides_the_faction_bracket_with_roar_inside_it() {
    let plain = direct(&params(&[], 1.0));
    assert!(plain > 0.0);

    let cut = direct(&{
        let mut p = params(&[], 1.0);
        p.foe.faction_bracket_multiplier = 0.8;
        p
    });
    assert!((cut / plain - 0.8).abs() < 1e-9, "x{:.4}", cut / plain);

    let roared = direct(&{
        let mut p = params(&[("roar", None)], 1.0);
        p.foe.faction_bracket_multiplier = 0.8;
        p
    });
    assert!(
        (roared / plain - 1.2).abs() < 1e-9,
        "Roar left the bracket: x{:.4}, and x1.3 is the multiplier applied outside it",
        roared / plain
    );
}

/// …AND IT IS RAISED WITH THE BRACKET, which is the half a direct hit
/// cannot show. MEASUREMENTS M89's two readings, as the arithmetic that
/// forces them: an Aklex Prime with nothing equipped, base 150, into a
/// Demolisher's head, read off the Slash bleed.
#[test]
fn the_targets_multiplier_is_squared_on_a_status_exactly_as_a_bane_is() {
    let bleed = |f: f64| BLEED_COEFFICIENT * 150.0 * 3.0 * faction_at(f, DEPTH_PROC);
    assert!((bleed(0.8) - 100.8).abs() < 0.5, "{}", bleed(0.8));
    assert!((bleed(1.55 * 0.8) - 242.2).abs() < 0.5, "{}", bleed(1.55 * 0.8));

    // THE TWO READINGS THAT WERE NOT THOSE, so the test fails on either
    // wrong answer rather than only on a missing one: absent, and applied
    // once whatever the depth.
    assert!((bleed(1.0) - 157.5).abs() < 0.5);
    assert!((0.8 * bleed(1.0) - 126.0).abs() < 0.5);
    assert!((bleed(1.55) - 378.4).abs() < 0.5);
    assert!((0.8 * bleed(1.55) - 302.7).abs() < 0.5);
}

/// A DoT TRACKS ITS SOURCE, so a buff that ENDS mid-burn stops paying for
/// the rest of it — and one that is up for the whole burn pays throughout.
///
/// Measured in game: a buff the shooter gains while a DoT is burning
/// strengthens the burn IMMEDIATELY, on an elemental bonus (Lavos) and on a
/// faction bonus. So a tick reads its source LIVE; snapshotting every
/// factor at the moment the proc landed is the reading the measurement
/// rules out.
///
/// THE TEST GOES THE OTHER WAY ROUND because it is the same claim and it is
/// the one this harness can stage: abilities here start at zero, so a SHORT
/// Roar is a source buff that disappears under a burn already running. If
/// the tick were still a snapshot, every tick would carry Roar and the two
/// numbers below would be equal.
#[test]
fn a_dot_follows_its_source_and_a_buff_that_ends_stops_paying() {
    let bleed = |seconds: Option<f64>| {
        let mut p = params(&[("roar", seconds)], 1.0);
        p.damage = DamageVector::new().with(DamageType::Slash, 100.0);
        p.status_chance = 1.0;
        p.base_status_chance = 1.0;
        p.foe.base_health = 1e15;
        // ONE SHOT, so every tick after it belongs to one burn and there is
        // no second proc landing under a different buff state to confuse
        // the reading.
        p.fire_rate = 0.02;
        p.duration_seconds = 30.0;
        run_once(&p, &mut crate::rules::rng::Rng::new(3)).tally.dot()
    };
    let none = bleed(Some(0.0));
    let whole = bleed(None);
    let brief = bleed(Some(2.0));

    assert!(none > 0.0 && whole > none, "roar must pay: {none} -> {whole}");
    // A ROAR THAT ENDS PAYS LESS THAN ONE THAT DOES NOT, which is the
    // whole claim — and it cannot be true of a snapshot.
    assert!(
        brief < whole * 0.999,
        "a Roar that ended mid-burn still paid for the whole burn:              {brief} against {whole} — the tick is still a snapshot"
    );
    // …AND MORE THAN NO ROAR AT ALL, or the early ticks were lost too and
    // the reading says nothing about WHEN it stopped.
    assert!(
        brief > none * 1.001,
        "the ticks under Roar were not paid either: {brief} against {none}"
    );

    // ECLIPSE GOES THE OTHER WAY, and it is the control that makes the
    // reading above mean something. Both are abilities with a duration, so
    // if the split were "abilities are live" they would behave alike — they
    // do not, because the split is about the BRACKET: the faction bonus is
    // part of what a status inherits and the FINAL multiplier is applied
    // once, at the proc (owner measured both; the wiki draws
    // the same line for its own reason).
    let ebleed = |seconds: Option<f64>| {
        let mut p = params(&[("eclipse", seconds)], 1.0);
        p.damage = DamageVector::new().with(DamageType::Slash, 100.0);
        p.status_chance = 1.0;
        p.base_status_chance = 1.0;
        p.foe.base_health = 1e15;
        p.fire_rate = 0.02;
        p.duration_seconds = 30.0;
        run_once(&p, &mut crate::rules::rng::Rng::new(3)).tally.dot()
    };
    let e_whole = ebleed(None);
    let e_brief = ebleed(Some(2.0));
    assert!(e_whole > none, "eclipse must pay something: {none} -> {e_whole}");
    assert!(
        (e_brief - e_whole).abs() < e_whole * 1e-9,
        "an Eclipse that ended mid-burn changed the burn: {e_brief} against              {e_whole} — the final multiplier is being re-read and should be frozen"
    );
}

/// AND IT DOUBLE-DIPS ON STATUS, which is the difference from Eclipse.
/// A Slash DoT applied under +50% Roar ticks for 1.5^2 = 2.25x — the wiki's
/// "the bonus is used twice in the calculation of status damage".
///
/// **THE DOUBLE DIP IS ON THE SEED, AND THE ACCUMULATOR'S `1` IS NOT PART
/// OF IT.** The page's own Toxin example is
/// `(40 × 1.55 + 1) × 0.5 × 3.25 × 1.55` — the faction bonus inside the
/// seed AND in `M`, with the `1` added between them, so it takes exactly
/// one of the two layers (`Dot::accumulator_unit`). The ratio is therefore
/// `f²` only in the limit where the seed dwarfs the 1: at a base of 100 it
/// reads 2.2446, and the test asserts the LIMIT so that what is being
/// pinned stays the mechanic rather than one fixture's base damage.
///
/// Eclipse is unaffected either way, and that is not a coincidence: it is a
/// FINAL multiplier, so it multiplies the accumulator and the seed alike
/// and stays exactly x3 at any base.
#[test]
fn roar_is_used_twice_on_a_status_tick_and_eclipse_once() {
    let bleed = |abilities: &[(&'static str, Option<f64>)], base: f64| {
        let mut p = params(abilities, 1.0);
        p.damage = DamageVector::new().with(DamageType::Slash, base);
        p.dot_modified_base = Some(base);
        p.status_chance = 1.0;
        p.base_status_chance = 1.0;
        p.foe.base_health = 1e15;
        run_once(&p, &mut crate::rules::rng::Rng::new(3)).tally.dot()
    };
    // A base large enough that the accumulator is below the tolerance.
    let big = 1e9;
    let plain = bleed(&[], big);
    assert!(plain > 0.0);
    let roar = bleed(&[("roar", None)], big) / plain;
    assert!((roar - 2.25).abs() < 1e-6, "roar on a DoT: x{roar:.4}");
    // …and at an ordinary base it is strictly BETWEEN one layer and two,
    // which is the accumulator's signature and the only shape that can be.
    let small = bleed(&[], 100.0);
    let roar_small = bleed(&[("roar", None)], 100.0) / small;
    assert!(
        (1.5..2.25).contains(&roar_small),
        "the accumulator takes one faction layer, not two or none: x{roar_small:.4}"
    );
    // Eclipse (+200%) is x3 on the hit and x3 on the tick — "Unlike faction
    // damage, which double dips for status effects, the one from Eclipse is
    // applied once". Nine would be the wrong answer. Exact at BOTH bases,
    // because a final multiplier scales the accumulator too.
    for base in [big, 100.0] {
        let ecl = bleed(&[("eclipse", None)], base) / bleed(&[], base);
        assert!((ecl - 3.0).abs() < 1e-6, "eclipse on a DoT at {base}: x{ecl:.4}");
    }
}

/// THE ADDED ELEMENT DOES NOT COMBINE. A weapon whose
/// vector is pure Heat, under Shock Trooper, deals Heat AND Electricity —
/// never Radiation, which is what an elemental MOD would have made of the
/// same two.
#[test]
fn an_ability_element_lands_beside_the_weapons_own_instead_of_combining() {
    let mut p = params(&[("shock_trooper", None)], 1.0);
    p.damage = DamageVector::new().with(DamageType::Heat, 100.0);
    p.dot_modified_base = Some(100.0);
    let r = run_once(&p, &mut crate::rules::rng::Rng::new(3));
    let by = &r.sources.direct_by_type;
    let at = |t: DamageType| by[t as usize];
    assert!(at(DamageType::Heat) > 0.0, "the weapon keeps its own element");
    assert!(at(DamageType::Electricity) > 0.0, "the ability adds its own");
    assert_eq!(at(DamageType::Radiation), 0.0, "and they DO NOT combine");
    // +100% of ModifiedBase, so the two halves are equal.
    let ratio = at(DamageType::Electricity) / at(DamageType::Heat);
    assert!((ratio - 1.0).abs() < 1e-6, "x{ratio:.4}");
}

/// A DURATION ENDS IT. Half a fight of Roar is worth less than all of it
/// and more than none — asserted as an ORDERING rather than a number,
/// because where the shots fall inside the window is the sim's business.
#[test]
fn a_duration_ends_the_buff_mid_fight() {
    let none = direct(&params(&[], 1.0));
    let half = direct(&params(&[("roar", Some(5.0))], 1.0));
    let all = direct(&params(&[("roar", None)], 1.0));
    assert!(none < half && half < all, "{none:.0} / {half:.0} / {all:.0}");
    // The whole-fight run is exactly the 1.5x of the test above, so the
    // partial one is a real fraction of it rather than a rounding.
    assert!((all / none - 1.5).abs() < 1e-9);
}

/// THE MEASURED FIGHT (MEASUREMENTS M40) — a Magnus at 98 base with two
/// 60/60s making Blast (+120%) and a Primed Bane of Grineer (+55%), which
/// is the capture the owner supplied on 2026-08-09. Every extra-hit test
/// below runs on it, so the numbers in them are the numbers on the video.
fn measured() -> FightParams {
    let mut p = params(&[("xatas_whisper", None)], 1.0);
    // 98 IPS + 98 x 1.2 as Blast, and ModifiedBase is the 98: an elemental
    // mod's damage is not part of the base a status burns off.
    p.damage = DamageVector::new()
        .with(DamageType::Impact, 98.0)
        .with(DamageType::Blast, 98.0 * 1.2);
    p.dot_modified_base = Some(98.0);
    p.faction_multiplier = 1.55;
    // NO STATUS unless a test asks for it. The fixture behind `params` is a
    // real weapon and procs; a stray Blast would fold a detonation's extra
    // hit into the ratio the first two tests are about, which is exactly
    // the confusion the last two exist to tell apart.
    p.status_chance = 0.0;
    p.base_status_chance = 0.0;
    p.forced_procs = Vec::new();
    // Nothing may die: these are per-instance numbers, and a respawn would
    // put a fresh bar under half of them.
    p.foe.base_health = 1e15;
    p
}

/// THE WIKI'S OWN WORKED EXAMPLE, to the digit — the strongest citation
/// this interaction has.
///
/// > A gun deals 100 damage per bullet, and we have Thermite Rounds, Rime
/// > Rounds, Stormbringer, Primed Bane of Grineer, and Xata's whisper at
/// > base strength: The initial hit will deal
/// > `100 × (1 + 0.6 + 0.6 + 0.9) × (1 + 0.55) = 480.5`, and Xata's whisper
/// > will deal `0.26 × 480.5 × (1 + 0.55) = 193.6415` (the Faction Damage
/// > Bonus is applied again). If the hit proc'd Blast, then the detonation
/// > damage will be `0.3 × 100 × (1 + 0.55)^2 = 72.075` (Elemental Damage
/// > doesn't apply to Blast detonations and the Faction Damage Bonus is
/// > applied again). Then, Xata's whisper will trigger off said detonation,
/// > dealing `0.26 × 72.075 × (1 + 0.55) × (1 + 0.6 + 0.6 + 0.9) = 90.0433`.
///
/// The four lines check each other: the elemental bracket is INSIDE the
/// hit and OUTSIDE the detonation's extra hit, and the faction bonus lands
/// once more at every step — `f¹` on the hit, `f²` on its extra hit and on
/// the detonation, `f³` on the extra hit off the detonation. Thermite and
/// Rime Rounds COMBINE, so the vector is 100 Impact + 120 Blast + 90
/// Electricity — which is why there is a Blast proc to detonate.
fn wiki_example() -> FightParams {
    let mut p = params(&[("xatas_whisper", None)], 1.0);
    p.damage = DamageVector::new()
        .with(DamageType::Impact, 100.0)
        .with(DamageType::Blast, 120.0)
        .with(DamageType::Electricity, 90.0);
    // THE BASE A STATUS BURNS OFF is the 100, not the 310: an elemental
    // mod's damage is not part of it. That is the whole reason the
    // detonation is 30 and not 93.
    p.dot_modified_base = Some(100.0);
    p.faction_multiplier = 1.55;
    p.status_chance = 0.0;
    p.base_status_chance = 0.0;
    p.forced_procs = Vec::new();
    p.foe.base_health = 1e15;
    p
}

#[test]
fn the_wiki_worked_example_reproduces_to_the_digit() {
    // ONE SHOT, so every figure below is one instance rather than a mean.
    let one = |p: &FightParams| {
        let mut q = p.clone();
        q.duration_seconds = 0.001;
        run_once(&q, &mut crate::rules::rng::Rng::new(3))
    };

    // THE HIT IS QUANTIZED AND ITS EXTRA HITS ARE NOT: the example's 310 is
    // 300.3125 on the hit, while both extra hits read the vector before the
    // snap and land on the example's own 193.6415 and 90.0433.
    let q = wiki_example().damage.quantized_against(100.0).total();
    assert!(q < 310.0 && q > 295.0, "quantised vector {q}");
    let u = wiki_example().damage.total();
    assert!((u - 310.0).abs() < 1e-9, "unquantized vector {u}");
    let f = 1.55;
    let mb = 100.0;
    // The bracket the extra hit off a detonation picks up: the example's
    // `1 + 0.6 + 0.6 + 0.9`.
    let bracket = u / mb;

    // 1 + 2. THE HIT AND ITS EXTRA HIT.
    let r = one(&wiki_example());
    assert!((r.sources.direct - q * f).abs() < 1e-6, "hit {}", r.sources.direct);
    assert!((r.sources.extra_hit - 193.6415).abs() < 1e-4, "extra hit {}", r.sources.extra_hit);

    // 3 + 4. THE DETONATION AND THE EXTRA HIT OFF IT. Forced, because the
    // example says "if the hit proc'd Blast" — and long enough for the fuse.
    let mut p = wiki_example();
    p.forced_procs = vec![DamageType::Blast];
    p.duration_seconds = 30.0;
    let r = one_shot_with_fuse(&p);
    // The detonation is a status payload: 30% of the 100 ModifiedBase,
    // faction squared, and NO elemental bracket.
    let want_det = 0.3 * mb * f * f;
    assert!(
        (r.blast - want_det).abs() < 1e-4,
        "detonation {} wanted {want_det}",
        r.blast
    );
    // …and the extra hit off it takes faction a THIRD time and the whole
    // elemental bracket the detonation itself was denied.
    let want_xh_det = 0.26 * want_det * f * bracket;
    assert!((want_xh_det - 90.0433).abs() < 1e-4, "{want_xh_det}");
    let off_det = r.extra_hit - 193.6415;
    assert!(
        (off_det - want_xh_det).abs() < 1e-3,
        "extra hit off the detonation {off_det}, wanted {want_xh_det}"
    );
    // …AND IT IS NEITHER OF THE TWO NUMBERS IT WOULD BE IF EITHER ODDITY
    // WERE MISSING. Both alternatives are what a careful reader would
    // expect — a detonation takes no elemental bonus, so why would the hit
    // off it; and two faction layers is what every other status gets — so
    // ruling them out is the whole of the claim.
    let without_bracket = 0.26 * want_det * f;
    let without_third_faction = 0.26 * want_det * bracket;
    assert!((off_det - without_bracket).abs() > 1.0, "the bracket is missing");
    assert!(
        (off_det - without_third_faction).abs() > 1.0,
        "the third faction layer is missing"
    );
}

/// One shot, then the clock run out so the Blast fuse expires — the
/// detonation and its extra hit are what this returns.
struct FusedRun {
    blast: f64,
    extra_hit: f64,
}
fn one_shot_with_fuse(p: &FightParams) -> FusedRun {
    let mut q = p.clone();
    // One pull, then nothing but time: `magazine_size` of 1 with a reload
    // longer than the run leaves the fuse alone to expire.
    q.magazine_size = 1.0;
    q.reload_seconds = 1e6;
    let r = run_once(&q, &mut crate::rules::rng::Rng::new(3));
    FusedRun {
        blast: r.sources.status[DamageType::Blast as usize],
        extra_hit: r.sources.extra_hit,
    }
}

/// FACTION, TWICE — the whole of the ordinary case. The extra hit is 26% of
/// a hit that already carried the bonus, and it carries it again:
/// `0.26 x 1.55 = 0.403` of the hit, against the 0.26 a reading of the card
/// would predict — of the hit BEFORE quantization, `98 x 2.2 x 1.55`, which
/// is the capture's 135 (M40); the quantized hit would make it 133.91.
#[test]
fn the_extra_hit_takes_the_faction_bonus_a_second_time() {
    let r = run_once(&measured(), &mut crate::rules::rng::Rng::new(3));
    let ratio = r.sources.extra_hit / r.sources.direct;
    // 117.6 Blast is 38.4 steps of 98/32 and the hit snaps it to 38.
    let snap = (98.0 * 2.2) / (98.0 + 38.0 * 98.0 / crate::rules::damage::QUANTIZATION_DENOMINATOR);
    let want = 0.26 * 1.55 * snap;
    assert!((ratio - want).abs() < 1e-9, "extra/direct = {ratio:.6}, wanted {want:.6}");
    assert_eq!((98.0 * 2.2 * 1.55 * 0.26 * 1.55_f64).round(), 135.0, "the capture's number");
    // …and it is VOID, whatever the weapon deals: a separate instance, not
    // a share of the vector ("does not dilute weapon elements").
    let by = &r.sources.extra_hit_by_type;
    assert!(by[DamageType::Void as usize] > 0.0);
    assert_eq!(by[DamageType::Impact as usize], 0.0);
    assert_eq!(by[DamageType::Blast as usize], 0.0);
}

/// …AND THE BODY PART, TWICE, for the same reason and stated in the same
/// breath (wiki `Xata's Whisper`: "double dips on faction damage, and body
/// part weaknesses"). On a 3x head the
/// hit is tripled once and the extra hit off it is tripled again, so the
/// RATIO between them moves — which is the only way to see a double dip
/// without trusting an absolute number.
#[test]
fn the_extra_hit_takes_the_body_part_multiplier_a_second_time() {
    let head = |mult: f64| {
        let mut p = measured();
        p.body_parts = vec![BodyPart {
            name: "head".into(),
            aim_weight: 1.0,
            multiplier: mult,
            is_head: true,
            is_weak_point: true,
            crit_bonus: false,
            ..Default::default()
        }];
        let r = run_once(&p, &mut crate::rules::rng::Rng::new(3));
        r.sources.extra_hit / r.sources.direct
    };
    let body = head(1.0);
    let three_x = head(3.0);
    assert!((three_x / body - 3.0).abs() < 1e-9, "x{:.4}", three_x / body);
}

/// …AND ONLY XATA'S WHISPER. "the only extra hit that does not have a forced
/// 1x weakpoint multiplier" (wiki `Extra_Hit`): Toxic Lash's and Resupply's
/// instances are a 1x weak point, so a 3x head moves the hit and not the ratio.
#[test]
fn only_xatas_whisper_takes_the_body_part_a_second_time() {
    for (id, again) in [("xatas_whisper", 3.0), ("toxic_lash", 1.0), ("resupply", 1.0)] {
        let head = |mult: f64| {
            let mut p = measured();
            p.abilities = params(&[(id, None)], 1.0).abilities;
            p.body_parts = vec![BodyPart {
                name: "head".into(),
                aim_weight: 1.0,
                multiplier: mult,
                is_head: true,
                is_weak_point: true,
                crit_bonus: false,
                ..Default::default()
            }];
            let r = run_once(&p, &mut crate::rules::rng::Rng::new(3));
            r.sources.extra_hit / r.sources.direct
        };
        let moved = head(3.0) / head(1.0);
        assert!((moved - again).abs() < 1e-9, "{id}: x{moved:.4}");
    }
}

/// "Only Xata's Whisper will be triggered by blast Detonations, no other extra
/// hit will." One shot, one forced Blast stack, the fuse run out: Toxic Lash's
/// extra hits are the hit's alone.
#[test]
fn a_blast_detonation_fires_no_extra_hit_but_xatas() {
    let mut p = measured();
    p.abilities = params(&[("toxic_lash", None)], 1.0).abilities;
    p.fire_rate = 0.5;
    p.duration_seconds = 1.9;
    p.status_chance = 0.0;
    p.forced_procs = vec![DamageType::Blast];
    let r = run_once(&p, &mut crate::rules::rng::Rng::new(3));
    assert!(r.sources.status[DamageType::Blast as usize] > 0.0, "the fuse has to fire");
    let from_hit = 98.0 * 2.2 * 1.55 * 0.30 * 1.55;
    assert!((r.sources.extra_hit - from_hit).abs() < 1e-6, "extra {:.3} vs {from_hit:.3}", r.sources.extra_hit);
}

/// THE BLAST CHAIN, decoded number by number against the capture: one
/// shot, one forced Blast stack, and 1.5 s later the fuse fires.
///
/// | payload | formula | measured |
/// | --- | --- | --- |
/// | the hit | `98 x 2.2 x 1.55` | 334.18 (read as 323 through the target) |
/// | its extra hit | `x 0.26 x 1.55` | 135 |
/// | the detonation | `0.3 x 98 x 1.55^2` | 71 |
/// | ITS extra hit | `x 0.26 x 1.55 x 2.2` | 63 |
///
/// The last row is the one worth having a test for: the faction bonus lands
/// a THIRD time, and the elemental bracket lands on a payload that is
/// explicitly denied elemental bonuses.
///
/// THE HIT IS QUANTIZED, ITS EXTRA HITS ARE NOT: the Blast half is
/// `98 x 1.2 = 117.6`, 38.4 steps of the `98/32` scale, which snaps to 38 on
/// the hit — but both extra hits read the `2.2`, and only that reading pops
/// the capture's 135 and 63 (the snapped one pops 134 and 62).
#[test]
fn an_extra_hit_fires_off_a_blast_detonation_at_the_third_faction_layer() {
    let mut p = measured();
    // Exactly one shot, and long enough after it for the 1.5 s fuse.
    p.fire_rate = 0.5;
    p.duration_seconds = 1.9;
    p.status_chance = 0.0;
    p.forced_procs = vec![DamageType::Blast];
    let r = run_once(&p, &mut crate::rules::rng::Rng::new(3));

    // 117.6 Blast is 38.4 steps of 98/32 and snaps to 38.
    let qtotal = 98.0 + 38.0 * (98.0 / crate::rules::damage::QUANTIZATION_DENOMINATOR);
    let bracket = 2.2;
    let hit = qtotal * 1.55;
    // The detonation reads ModifiedBase — 98 — which quantization never
    // touches, so this half is unmoved.
    let deto = BLAST_COEFFICIENT * 98.0 * 1.55 * 1.55;
    assert!((r.sources.direct - hit).abs() < 1e-6, "hit {:.3}", r.sources.direct);
    assert!(
        (r.sources.status[DamageType::Blast as usize] - deto).abs() < 1e-6,
        "detonation {:.3} vs {deto:.3}",
        r.sources.status[DamageType::Blast as usize]
    );
    // The hit's own extra hit, plus the detonation's.
    let from_hit = 98.0 * bracket * 1.55 * 0.26 * 1.55;
    let from_deto = deto * 0.26 * 1.55 * bracket;
    assert_eq!((from_hit.round(), from_deto.round()), (135.0, 63.0), "the capture's numbers");
    assert!(
        (r.sources.extra_hit - (from_hit + from_deto)).abs() < 1e-6,
        "extra {:.3} vs {:.3} + {:.3}",
        r.sources.extra_hit,
        from_hit,
        from_deto
    );
    // The extra hit off a Blast proc is worth about 89% of the proc, which
    // is only possible with both of the layers above.
    //
    // THE BAND IS THE CAPTURE'S OWN. It read 63 and 71, each a whole
    // number popped in game, so the ratio it pins is `[62.5/71.5,
    // 63.5/70.5]` — 0.874 to 0.901, and nothing tighter is in the video. A
    // tighter band claims a precision two integers cannot carry.
    let ratio = from_deto / deto;
    assert!((0.874..=0.901).contains(&ratio), "{ratio:.4} outside the capture's 63/71");
}

/// NO OTHER STATUS PAYLOAD TRIGGERS ONE — the negative control, and the
/// reason the Blast case is filed as a bug rather than as a rule. A Slash
/// bleed ticks six times under the same buff and pays no extra hit at all.
#[test]
fn a_dot_tick_triggers_no_extra_hit() {
    let mut p = measured();
    p.damage = DamageVector::new().with(DamageType::Slash, 98.0);
    p.status_chance = 0.0;
    p.forced_procs = vec![DamageType::Slash];
    let r = run_once(&p, &mut crate::rules::rng::Rng::new(3));
    assert!(r.tally.dot() > 0.0, "the bleed has to be ticking for this to mean anything");
    // Only the hits paid one, so the ratio is the plain 0.26 x faction —
    // exactly as if the DoT were not there.
    let ratio = r.sources.extra_hit / r.sources.direct;
    assert!((ratio - 0.26 * 1.55).abs() < 1e-9, "{ratio:.6}");
}

/// THE VOID PROC IS WORTH A CONDITION OVERLOAD STACK AND NOTHING ELSE. It
/// deals no damage — a Bullet Attractor is a field, not a payload — so the
/// only way to see it at all is to put a CO weapon behind it and watch the
/// counter move.
#[test]
fn the_void_proc_pays_condition_overload_and_no_damage() {
    let co = |on: bool| {
        let mut p = measured();
        p.status_chance = if on { 4.0 } else { 0.0 };
        p.base_status_chance = p.status_chance;
        p.co_per_type = 0.8;
        p.co_behavior = crate::model::CoBehavior::Independent;
        // Pure Impact: its own proc is a Stagger, which pays no damage
        // either, so any movement in the hit is the CO counter and not a
        // second damage source.
        p.damage = DamageVector::new().with(DamageType::Impact, 98.0);
        let r = run_once(&p, &mut crate::rules::rng::Rng::new(7));
        (r.sources.direct, r.sources.status[DamageType::Void as usize])
    };
    let (quiet, _) = co(false);
    let (loud, void_damage) = co(true);
    assert!(loud > quiet, "CO never moved: {quiet:.0} -> {loud:.0}");
    assert_eq!(void_damage, 0.0, "a Bullet Attractor deals no damage");
}

/// AND A FIGHT WITH NO ABILITIES IS THE FIGHT WE ALWAYS HAD. The board
/// sends none of these, so this is the assertion that the feature costs a
/// board row nothing.
#[test]
fn no_ability_changes_no_number() {
    let bare = FightParams {
        damage: DamageVector::new().with(DamageType::Impact, 100.0),
        ..params(&[], 1.0)
    };
    let mut with_empty = bare.clone();
    with_empty.abilities = resolve(&[], &Caster { strength: 3.0, ..Default::default() }, "", "melee");
    assert_eq!(direct(&bare), direct(&with_empty));
}

/// **WARCRY BUYS ATTACKS, IN THE SAME SUM A FIRE-RATE MOD IS IN.** The page
/// states the bracket and works the example: *"Attack Speed bonus is additive
/// to mods (e.g., Fury)"*, `Attack Speed Mods + Warcry Modifier x (1 + Strength
/// Mods)` = `0.3 + 0.5 x (1 + 0.3)`.
///
/// ASSERTED AS THE BRACKET, not as a shot count: what is claimed is that the
/// ability's share lands in the mods' own sum, so the test is that a build with
/// Warcry fires exactly as often as one whose MODS alone came to the same sum —
/// and not as often as the multiplicative reading of the same two numbers.
/// Counted as SHOTS because attack speed buys no damage at all.
#[test]
fn warcry_is_attack_speed_additive_with_the_mods_and_scaled_by_strength() {
    let shots = |strength: f64, mods: f64, warcry: bool| {
        let picks: &[(&'static str, Option<f64>)] = if warcry { &[("warcry", None)] } else { &[] };
        let mut p = params(picks, strength);
        p.fire_rate = 1.0 + mods;
        run_once(&p, &mut crate::rules::rng::Rng::new(3)).shots
    };
    let with = |strength: f64, mods: f64| shots(strength, mods, true);
    let mods_only = |mods: f64| shots(1.0, mods, false);

    // IT BUYS ATTACKS AT ALL, and at 100% strength it is the card's own 50%.
    assert!(with(1.0, 0.0) > mods_only(0.0));
    assert_eq!(with(1.0, 0.0), mods_only(0.5));
    // THE PAGE'S OWN EXAMPLE — 0.3 + 0.5 x (1 + 0.3) = 0.95.
    assert_eq!(with(1.3, 0.3), mods_only(0.95));
    // …AND NOT THE MULTIPLICATIVE READING of the same two, (1.3 x 1.65) - 1.
    assert_ne!(with(1.3, 0.3), mods_only(1.3 * 1.65 - 1.0));
    // STRENGTH SCALES WARCRY'S SHARE AND NOTHING ELSE: at 0% it buys nothing.
    assert_eq!(with(0.0, 0.3), mods_only(0.3));
}

/// **ETERNAL WAR GROWS WARCRY'S WINDOW AS MELEE KILLS LAND** — *"extends
/// Warcry's duration for each melee kill"*, +2s a kill, *"up to a maximum of
/// double the ability's duration after mods"* — and it pays only on a frame
/// carrying the card.
///
/// The assertion is that the window OUTLIVES its own seconds: a 4 s Warcry
/// still buying attacks at 8 s is the augment, and nothing else here can do that.
#[test]
fn eternal_war_extends_warcry_while_melee_kills_land() {
    let shots = |augments: &[&str], secs: f64| {
        let picks = [AbilityPick { id: "warcry", duration_seconds: Some(secs), element: None, strength: None }];
        let mut p = params(&[], 1.0);
        let caster = Caster { strength: 1.0, augments, ..Default::default() };
        let assumed = resolve(&picks, &caster, "", "melee");
        // THE FRAME IS WHAT GROWS IT (`data::casting`), so the fight has one
        // whenever a window can grow, casting or not.
        let spec = crate::data::casting::spec(
            &crate::data::apl::Apl::default(), &caster, &picks, &assumed, "", None, "", "melee",
            &crate::model::CastArcanes::NONE,
        );
        p.abilities = spec.opening();
        p.frame = spec.needed().then(|| std::sync::Arc::new(spec));
        // A TARGET THAT DIES TO EVERY SWING AND COMES BACK, so kills land at the
        // swing rate. The default fixture target is `InfiniteHealth` and a 1 HP
        // version of it still never dies — which is what a kill-gated mechanic
        // reads as broken.
        p.foe = super::frail_target(super::TargetMode::InstantRespawn, 0.0, 0.0);
        run_once(&p, &mut crate::rules::rng::Rng::new(3)).shots
    };
    // A SHORT WARCRY, with and without the card: the augment can only add.
    let plain = shots(&[], 4.0);
    let augmented = shots(&["eternal_war"], 4.0);
    assert!(augmented > plain, "{augmented} against {plain}");
    // …AND IT IS THE CARD DOING IT: a frame carrying some OTHER augment gets
    // exactly the unaugmented fight.
    assert_eq!(shots(&["eternal_war_but_not"], 4.0), plain);
    // THE CEILING IS THE ABILITY'S OWN: twice the window, so a 4 s Warcry can
    // reach 8 s and no further — which is the 8 s one's fight.
    assert_eq!(augmented, shots(&[], 8.0));
}

/// **CASTING IS PAID FOR IN TIME, AND THE FIGHT SHOWS IT.**
///
/// The default reading is that a ticked ability is up and nobody paid — which
/// is what every board row was measured under. Casting it instead opens it at
/// the first cast and roots the frame at every one, so the same Warcry cast
/// fires fewer shots than the same Warcry assumed up the whole fight.
#[test]
fn casting_costs_shots_an_assumed_buff_does_not() {
    use crate::data::apl::{Action, Apl, Rule, When};
    let run = |cast: bool| {
        let picks = [AbilityPick { id: "warcry", duration_seconds: None, element: None, strength: None }];
        let mut p = params(&[], 1.0);
        p.duration_seconds = 60.0;
        let assumed = resolve(&picks, &Caster::default(), "", "melee");
        let rules = if cast { vec![Rule { action: Action::Cast { ability: "warcry".into() }, when: When::Always }] } else { vec![] };
        let spec = crate::data::casting::spec(
            &Apl(rules), &Caster::default(), &picks, &assumed, "", None, "", "melee",
            &crate::model::CastArcanes::NONE,
        );
        p.abilities = spec.opening();
        p.frame = spec.needed().then(|| std::sync::Arc::new(spec));
        run_once(&p, &mut crate::rules::rng::Rng::new(3)).shots
    };
    let (assumed, cast) = (run(false), run(true));
    assert!(assumed > cast, "{assumed} against {cast}");
    // …AND THE PARAMS A CALLER HOLDS ARE NEVER WRITTEN: a second run casts
    // from scratch and fires the same.
    assert_eq!(run(true), cast);
}

/// A FLAT CRITICAL DAMAGE LANDS AFTER THE MODS AND BEFORE THE TIER — the wiki's
/// own worked example:
///
///   "Braton with Vital Sense (relative) and Tenacious Bond (absolute) has a
///    critical damage multiplier of: 1.6 × (1 + 120%) + 1.2" (wiki `Critical_Hit`)
///
/// So the card is worth EXACTLY a finished multiplier 1.2 higher, at every crit
/// chance and so at every tier, which adding it after the tier would break.
#[test]
fn a_flat_crit_damage_lands_after_the_mods_and_before_the_tier() {
    let braton = |abilities: &[(&'static str, Option<f64>)], cc: f64, cd: f64, strength: f64| {
        let mut p = params(abilities, strength);
        p.base_crit_chance = cc;
        if let Some(inputs) = p.critical_inputs.as_mut() { inputs.set_supplied_chance(p.base_crit_chance, p.unmodded_crit_chance); }
        p.unmodded_crit_damage = 1.6;
        if let Some(inputs) = p.critical_inputs.as_mut() { inputs.set_supplied_damage(p.crit_multiplier, p.unmodded_crit_damage, p.crit_multiplier_below_crit_chance); }
        p.crit_multiplier = cd;
        if let Some(inputs) = p.critical_inputs.as_mut() { inputs.set_supplied_damage(p.crit_multiplier, p.unmodded_crit_damage, p.crit_multiplier_below_crit_chance); }
        // No kill, so no overkill trimmed off the number being compared.
        p.foe.base_health = 1e15;
        direct(&p)
    };
    let vital = 1.6 * (1.0 + 1.2);
    for cc in [0.0, 1.0, 2.0] {
        let bond = braton(&[("tenacious_bond", None)], cc, vital, 1.0);
        let want = braton(&[], cc, vital + 1.2, 1.0);
        assert!((bond - want).abs() < 1e-6, "at {cc} crit chance: {bond} against {want}");
        // Two sources ADD: +3 and +1.2 is +4.2 on the same multiplier.
        let both = braton(&[("tenacious_bond", None), ("arcane_crepuscular", None)], cc, vital, 1.0);
        let want = braton(&[], cc, vital + 4.2, 1.0);
        assert!((both - want).abs() < 1e-6, "at {cc} crit chance: {both} against {want}");
        // …and Ability Strength moves neither card.
        let strong = braton(&[("tenacious_bond", None)], cc, vital, 3.0);
        assert!((strong - bond).abs() < 1e-6, "strength moved a precept");
    }
}

/// A HIDDEN SPLIT MOVES THE EXTRA HIT AND NOT THE HIT (MEASUREMENTS M115). 100
/// Impact with +120% Impact is a 2.2 bracket, snapped to 70 steps of 100/32;
/// a 10% Impact reading takes the Extra Hit to 1.12 of the base while the hit
/// it copies keeps every point.
#[test]
fn a_hidden_split_moves_the_extra_hit_and_not_the_hit() {
    let run = |shift: f64| {
        let mut p = params(&[("toxic_lash", None)], 1.0);
        p.damage = DamageVector::new().with(DamageType::Impact, 220.0);
        p.dot_modified_base = Some(100.0);
        p.extra_hit_reads_shift = shift;
        p.status_chance = 0.0;
        p.base_status_chance = 0.0;
        p.forced_procs = Vec::new();
        p.foe.base_health = 1e15;
        let r = run_once(&p, &mut crate::rules::rng::Rng::new(3));
        (r.sources.direct, r.sources.extra_hit / r.sources.direct)
    };
    let snapped = 70.0 * 100.0 / crate::rules::damage::QUANTIZATION_DENOMINATOR / 100.0;
    let (own_hit, own) = run(0.0);
    let (read_hit, read) = run((0.1 - 1.0) * 1.2);
    assert_eq!(own_hit, read_hit, "the hit itself does not move");
    assert!((own - 0.3 * 2.2 / snapped).abs() < 1e-9, "{own}");
    assert!((read - 0.3 * 1.12 / snapped).abs() < 1e-9, "{read}");

    let run_xata = |shift: f64| {
        let mut p = params(&[("xatas_whisper", None)], 1.0);
        p.damage = DamageVector::new().with(DamageType::Impact, 220.0);
        p.dot_modified_base = Some(100.0);
        p.extra_hit_reads_shift = shift;
        p.status_chance = 0.0;
        p.base_status_chance = 0.0;
        p.forced_procs = Vec::new();
        p.foe.base_health = 1e15;
        let r = run_once(&p, &mut crate::rules::rng::Rng::new(3));
        r.sources.extra_hit / r.sources.direct
    };
    assert!((run_xata(0.0) - 0.26 * 2.2 / snapped).abs() < 1e-9);
    assert!((run_xata((0.1 - 1.0) * 1.2) - 0.26 * 2.2 / snapped).abs() < 1e-9);
}

/// RESUPPLY COPIES THE HIT AS DEALT (MEASUREMENTS M115): a 787 headshot pops
/// 197, which is 0.25 of the quantized hit with no bracket put back, while
/// Toxic Lash off the same hit is re-weighed by the unquantized bracket.
#[test]
fn resupply_copies_the_hit_as_dealt() {
    let ratio = |id: &'static str| {
        let mut p = params(&[(id, None)], 1.0);
        p.damage = DamageVector::new().with(DamageType::Impact, 220.0);
        p.dot_modified_base = Some(100.0);
        p.status_chance = 0.0;
        p.base_status_chance = 0.0;
        p.forced_procs = Vec::new();
        p.foe.base_health = 1e15;
        let r = run_once(&p, &mut crate::rules::rng::Rng::new(3));
        r.sources.extra_hit / r.sources.direct
    };
    let snapped = 70.0 / crate::rules::damage::QUANTIZATION_DENOMINATOR;
    assert!((ratio("resupply") - 0.25).abs() < 1e-9, "{}", ratio("resupply"));
    assert!((ratio("toxic_lash") - 0.3 * 2.2 / snapped).abs() < 1e-9, "{}", ratio("toxic_lash"));
}

/// AN EXTRA HIT TAKES SECONDARY FORTIFIER ONCE, AS IT LANDS (MEASUREMENTS
/// M120). Xata's Whisper at 40% strength (10.4%), 160 Impact: 160 → 17 on a
/// body with no Overguard, 1280 → 200 on one with it — `160 × 0.104 × 1.5`
/// (Void's Overguard column) `× 8`. Copied off the fortified 1280 AND
/// fortified again it would read 1600.
#[test]
fn m120_xatas_whisper_takes_fortifier_once() {
    let one = |overguard: f64| {
        let mut p = params(&[("xatas_whisper", None)], 0.4);
        p.damage = DamageVector::new().with(DamageType::Impact, 160.0);
        p.dot_modified_base = Some(160.0);
        p.status_chance = 0.0;
        p.base_status_chance = 0.0;
        p.forced_procs = Vec::new();
        p.foe.base_health = 1e15;
        p.foe.base_overguard = overguard;
        p.foe.type_mods.overguard = crate::data::factions::overguard_column();
        p.arcane.overguard_multiplier = 8.0;
        p.duration_seconds = 0.001;
        run_once(&p, &mut crate::rules::rng::Rng::new(3))
    };
    let bare = one(0.0);
    assert!((bare.sources.direct - 160.0).abs() < 1e-6, "hit {}", bare.sources.direct);
    assert!((bare.sources.extra_hit - 16.64).abs() < 1e-6, "extra hit {}", bare.sources.extra_hit);
    let og = one(1e12);
    assert!((og.sources.direct - 1280.0).abs() < 1e-6, "hit {}", og.sources.direct);
    assert!((og.sources.extra_hit - 199.68).abs() < 1e-6, "extra hit {}", og.sources.extra_hit);
}

#[test]
fn toxic_lash_doubles_on_melee_slot() {
    let run = |slot: &str| {
        let mut p = params(&[], 1.0);
        p.abilities = resolve(
            &[AbilityPick { id: "toxic_lash", duration_seconds: None, element: None, strength: None }],
            &Caster { strength: 1.0, ..Default::default() },
            if slot == "melee" { "sword" } else { "rifle" },
            slot,
        );
        p.status_chance = 0.0;
        p.base_status_chance = 0.0;
        p.forced_procs = Vec::new();
        p.foe.base_health = 1e15;
        p.duration_seconds = 0.001;
        let r = run_once(&p, &mut crate::rules::rng::Rng::new(3));
        r.sources.extra_hit / r.sources.direct
    };
    assert!((run("primary") - 0.30).abs() < 1e-9);
    assert!((run("melee") - 0.60).abs() < 1e-9);
}

#[test]
fn spread_hit_fires_extra_hits_on_non_aimed_bodies_with_their_body_index() {
    let run = |rows: usize| {
        let mut p = params(&[("toxic_lash", None)], 1.0);
        p.target_at = crate::rules::space::Vec2::new(0.0, 10.0);
        p.punch_through_m = 5.0;
        p.status_chance = 0.0;
        p.base_status_chance = 0.0;
        p.forced_procs = Vec::new();
        p.foe.base_health = 1e15;
        p.duration_seconds = 0.001;
        let mut foe = p.foe.clone();
        foe.base_health = 1e15;
        // 1 col x `rows` rows places body 1 directly behind body 0 along +y.
        let grid = crate::formation::Formation::grid(
            foe, p.body_parts.clone(), 1, rows, 1.5, p.target_at,
        );
        p.others = grid.foes.iter().enumerate().filter(|(i, _)| *i != grid.aimed).map(|(_, f)| f.clone()).collect();
        let r = run_once(&p, &mut crate::rules::rng::Rng::new(3));
        let rec = record(&p, r.rng_state, 0.0, 1.0, 1000, 0);
        (r, rec)
    };
    let (solo, _) = run(1);
    let (pair, rec) = run(2);
    assert!(solo.sources.extra_hit > 0.0);
    assert!(
        (pair.sources.extra_hit - 2.0 * solo.sources.extra_hit).abs() < 1e-6,
        "expected both punched bodies to fire extra hits: pair={} vs 2*solo={}",
        pair.sources.extra_hit,
        2.0 * solo.sources.extra_hit,
    );
    let extra_bodies: Vec<Option<u16>> = rec
        .events()
        .iter()
        .filter_map(|e| match &e.kind {
            crate::record::Kind::Damage(d) if d.origin == crate::record::Origin::ExtraHit => e.subject,
            _ => None,
        })
        .map(Some)
        .collect();
    assert!(extra_bodies.contains(&Some(0)), "missing body 0 extra hit: {extra_bodies:?}");
    assert!(extra_bodies.contains(&Some(1)), "missing body 1 extra hit: {extra_bodies:?}");
}

#[test]
fn non_xata_extra_hits_respect_shield_gate_and_body_part_on_headshots() {
    let run = |id: &'static str| {
        let mut p = params(&[(id, None)], 1.0);
        p.damage = DamageVector::new().with(DamageType::Impact, 100.0);
        p.dot_modified_base = Some(100.0);
        p.status_chance = 0.0;
        p.base_status_chance = 0.0;
        p.forced_procs = Vec::new();
        p.body_parts = vec![BodyPart {
            name: "head".into(),
            aim_weight: 1.0,
            multiplier: 2.0,
            is_head: true,
            is_weak_point: true,
            crit_bonus: false,
            ..Default::default()
        }];
        // Level 1 non-SP InstantRespawn so shields drain (InfiniteHealth freezes
        // shields). Direct headshot deals 200 Impact to shields, leaving 10
        // shields so the Extra Hit breaks the shield gate.
        p.foe.mode = TargetMode::InstantRespawn;
        p.foe.level = 1;
        p.foe.base_level = 1;
        p.foe.steel_path = false;
        p.foe.base_shield = 210.0;
        p.foe.base_health = 1e15;
        p.duration_seconds = 0.001;
        let r = run_once(&p, &mut crate::rules::rng::Rng::new(3));
        let rec = record(&p, r.rng_state, 0.0, 1.0, 1000, 0);
        let head_flag = rec.events().iter().find_map(|e| match &e.kind {
            crate::record::Kind::Damage(d) if d.origin == crate::record::Origin::ExtraHit => Some(d.head),
            _ => None,
        }).expect("extra hit recorded");
        (r.sources.extra_hit, head_flag)
    };
    // Resupply (Heat, 25% of 200 = 50) hits 10 remaining shield: Lua AddDamage
    // leaves mHitProxy == NULL (0% overflow gate on non-Toxin), so effective = 10.0.
    let (resupply_eff, resupply_head) = run("resupply");
    assert!(!resupply_head, "Resupply extra hit must not mark head=true");
    assert!((resupply_eff - 10.0).abs() < 1e-6, "Resupply should be shield-gated to 10.0 (NULL HitProxy), got {resupply_eff}");

    // Xata's Whisper (Void, 26% of 200 x 2.0 head = 104) keeps the headshot
    // flag and bypasses the shield gate: full 104 effective damage, head=true.
    let (xata_eff, xata_head) = run("xatas_whisper");
    assert!(xata_head, "Xata extra hit preserves head=true");
    assert!((xata_eff - 104.0).abs() < 1e-6, "Xata should bypass shield gate for 104.0, got {xata_eff}");
}

#[test]
fn xatas_whisper_caps_void_procs_at_one_above_100_percent_status_chance() {
    let mut p = params(&[("xatas_whisper", None)], 1.0);
    p.damage = DamageVector::new().with(DamageType::Impact, 100.0);
    p.dot_modified_base = Some(100.0);
    p.status_chance = 4.0;
    p.base_status_chance = 4.0;
    p.forced_procs = Vec::new();
    p.foe.base_health = 1e15;
    // Immune to Impact so every applied proc on this single shot comes from
    // Xata's Whisper rolling Void.
    p.foe.status_immunities = vec![DamageType::Impact];
    p.duration_seconds = 0.001;
    let r = run_once(&p, &mut crate::rules::rng::Rng::new(3));
    assert_eq!(r.procs, 1, "Xata rolls at most one Void proc per hit, got {}", r.procs);
}

#[test]
fn extra_hit_headshot_kills_do_not_arm_weakpoint_kill_arcanes() {
    let run = |id: &'static str| {
        let mut p = params(&[(id, None)], 1.0);
        p.damage = DamageVector::new().with(DamageType::Impact, 100.0);
        p.dot_modified_base = Some(100.0);
        p.status_chance = 0.0;
        p.base_status_chance = 0.0;
        p.forced_procs = Vec::new();
        p.body_parts = vec![BodyPart {
            name: "head".into(),
            aim_weight: 1.0,
            multiplier: 2.0,
            is_head: true,
            is_weak_point: true,
            crit_bonus: false,
            ..Default::default()
        }];
        // Level 1 non-SP so max_health == 300. Primary Deadhead adds +30%
        // headshot multiplier so shot 1 direct headshot deals 260 (survives
        // 300 HP); Extra Hit kills (Xata = 175.76, Toxic Lash = 78, Resupply = 65).
        // Because script Extra Hits carry no weakpoint hit proxy, Deadhead must
        // NOT arm on shot 1 for any of them (shot 2 stays 260 -> total 520).
        p.foe.level = 1;
        p.foe.base_level = 1;
        p.foe.steel_path = false;
        p.foe.mode = TargetMode::InstantRespawn;
        p.foe.base_health = 300.0;
        p.arcane = arc("primary_deadhead");
        p.fire_rate = 1.0;
        p.duration_seconds = 1.5;
        run_once(&p, &mut crate::rules::rng::Rng::new(3))
    };
    for id in ["xatas_whisper", "toxic_lash", "resupply"] {
        let r = run(id);
        assert!(
            (r.sources.direct - 520.0).abs() < 1e-6,
            "{id} extra hit kill must not arm Deadhead (260 + 260 = 520): direct={}",
            r.sources.direct
        );
    }
}

#[test]
fn blast_ten_stack_aoe_triggers_xatas_whisper_on_neighbors() {
    let run = |id: &'static str, cols: usize| {
        let mut p = params(&[(id, None)], 1.0);
        p.target_at = crate::rules::space::Vec2::new(0.0, 10.0);
        p.damage = DamageVector::new()
            .with(DamageType::Impact, 100.0)
            .with(DamageType::Blast, 120.0);
        p.dot_modified_base = Some(100.0);
        p.faction_multiplier = 1.55;
        p.status_chance = 0.0;
        p.base_status_chance = 0.0;
        // 10 forced Blast stacks in one shot trigger the 5 m radial detonation.
        p.forced_procs = vec![DamageType::Blast; 10];
        p.foe.base_health = 1e15;
        p.duration_seconds = 0.001;
        let mut foe = p.foe.clone();
        foe.base_health = 1e15;
        // 2 columns side by side at 2 m spacing (< 5 m Blast AoE, not punched).
        let grid = crate::formation::Formation::grid(
            foe, p.body_parts.clone(), cols, 1, 2.0, p.target_at,
        );
        p.others = grid.foes.iter().enumerate().filter(|(i, _)| *i != grid.aimed).map(|(_, f)| f.clone()).collect();
        let r = run_once(&p, &mut crate::rules::rng::Rng::new(3));
        let rec = record(&p, r.rng_state, 0.0, 1.0, 1000, 0);
        (r, rec)
    };
    let (solo_xata, _) = run("xatas_whisper", 1);
    let (pair_xata, rec_xata) = run("xatas_whisper", 2);
    // 10 stacks x 3.0 x 100 x 1.55^2 = 7207.5 Blast AoE on neighbor ->
    // Xata extra hit = 7207.5 x 0.26 x 2.2 x 1.55 = 6390.60195.
    let expected_neighbor_xata = 3.0 * 10.0 * 100.0 * 1.55 * 1.55 * 0.26 * 2.2 * 1.55;
    let delta = pair_xata.sources.extra_hit - solo_xata.sources.extra_hit;
    assert!(
        (delta - expected_neighbor_xata).abs() < 1e-3,
        "neighbor Blast AoE Xata delta={delta:.4} vs expected={expected_neighbor_xata:.4}"
    );
    assert!(
        rec_xata.events().iter().any(|e| matches!(
            &e.kind,
            crate::record::Kind::Damage(d) if d.origin == crate::record::Origin::ExtraHit && e.subject == Some(1)
        )),
        "expected ExtraHit recorded on neighbor body 1"
    );
    // Toxic Lash must NOT fire off the neighbor Blast AoE.
    let (solo_lash, _) = run("toxic_lash", 1);
    let (pair_lash, _) = run("toxic_lash", 2);
    assert!(
        (pair_lash.sources.extra_hit - solo_lash.sources.extra_hit).abs() < 1e-6,
        "Toxic Lash must not trigger on Blast AoE: pair={} vs solo={}",
        pair_lash.sources.extra_hit,
        solo_lash.sources.extra_hit
    );
}

#[test]
fn thrown_glaive_toxic_lash_uses_ranged_1x_share() {
    let run = |thrown: bool| {
        let mut p = params(&[], 1.0);
        p.abilities = resolve(
            &[AbilityPick { id: "toxic_lash", duration_seconds: None, element: None, strength: None }],
            &Caster { strength: 1.0, ..Default::default() },
            "glaive",
            "melee",
        );
        if thrown {
            let base = crate::model::WeaponBase::from_data("glaive_prime_throw", false, &[]);
            let panel = crate::build::loadout::resolve(&base, &[], crate::model::StackPolicy::Emergent);
            p.thrown_bounce = panel.thrown_bounce;
            assert!(p.thrown_bounce.is_some(), "glaive_prime_throw must carry thrown_bounce");
        }
        p.status_chance = 0.0;
        p.base_status_chance = 0.0;
        p.forced_procs = Vec::new();
        p.foe.base_health = 1e15;
        p.duration_seconds = 0.001;
        let r = run_once(&p, &mut crate::rules::rng::Rng::new(3));
        r.sources.extra_hit / r.sources.direct
    };
    assert!((run(false) - 0.60).abs() < 1e-9, "regular melee swing gets 2x (60%)");
    assert!((run(true) - 0.30).abs() < 1e-9, "thrown glaive gets 1x ranged (30%)");
}

#[test]
fn melee_duplicate_hit2_drops_condition_overload_and_blocks_extra_hits() {
    let mut p = params(&[], 1.0);
    p.abilities = resolve(
        &[AbilityPick { id: "toxic_lash", duration_seconds: None, element: None, strength: None }],
        &Caster { strength: 1.0, ..Default::default() },
        "sword",
        "melee",
    );
    p.damage = DamageVector::new().with(DamageType::Impact, 100.0);
    p.dot_modified_base = Some(100.0);
    // Exact 100% crit chance guarantees Tier-1 yellow crit on both Hit 1 and Hit 2.
    p.base_crit_chance = 1.0;
    p.unmodded_crit_chance = 1.0;
    p.crit_multiplier = 2.0;
    p.unmodded_crit_damage = 2.0;
    p.status_chance = 0.0;
    p.base_status_chance = 0.0;
    p.forced_procs = vec![DamageType::Impact, DamageType::Slash];
    p.co_per_type = 0.80;
    p.co_behavior = crate::model::CoBehavior::AdditiveWithBaseDamage;
    p.arcane.duplicate_chance = 1.0;
    p.foe.base_health = 1e15;
    // Two shots: shot 1 seeds Impact + Puncture + Toxic Lash Toxin (3 types);
    // on shot 2 Hit 1 takes +240% CO (3.4x) while Hit 2 drops CO (1.0x), and
    // Toxic Lash fires ONLY off Hit 1 (never Hit 2).
    p.fire_rate = 1.0;
    p.duration_seconds = 1.5;
    let r = run_once(&p, &mut crate::rules::rng::Rng::new(3));
    // Shot 1: Hit 1 = 200 (0 statuses before shot 1), Hit 2 = 200, Toxic Lash = 200 * 0.6 = 120.
    // Shot 2: 3 statuses active (Impact, Puncture, Toxin from shot 1) ->
    //   Hit 1 = 200 * (1 + 3*0.8) = 680, Hit 2 = 200 (0% CO!), Toxic Lash = 680 * 0.6 = 408.
    let expected_direct = (200.0 + 200.0) + (680.0 + 200.0);
    let expected_extra = 120.0 + 408.0;
    assert!(
        (r.sources.direct - expected_direct).abs() < 1e-6,
        "Hit 2 must drop CO (expected direct {expected_direct}, got {})",
        r.sources.direct
    );
    assert!(
        (r.sources.extra_hit - expected_extra).abs() < 1e-6,
        "Hit 2 must not trigger Toxic Lash (expected extra {expected_extra}, got {})",
        r.sources.extra_hit
    );
}

#[test]
fn melee_influence_spreads_zero_share_forced_elemental_proc() {
    let mut p = params(&[], 1.0);
    p.target_at = crate::rules::space::Vec2::new(0.0, 10.0);
    // Pure Impact weapon (0% Heat share, 0% Electricity share) with forced
    // Electricity + Heat procs: Electricity opens Influence on shot 1, and on
    // shot 2 Influence spreads both forced procs to neighbor body 1 at 5 m
    // even though both have 0% share in the weapon's damage vector.
    p.damage = DamageVector::new().with(DamageType::Impact, 100.0);
    p.dot_modified_base = Some(100.0);
    p.status_chance = 0.0;
    p.base_status_chance = 0.0;
    p.forced_procs = vec![DamageType::Electricity, DamageType::Heat];
    p.arcane.influence_chance = 1.0;
    p.arcane.influence_radius_m = 20.0;
    p.arcane.influence_seconds = 18.0;
    p.foe.base_health = 1e15;
    p.fire_rate = 1.0;
    p.duration_seconds = 3.5;
    let mut foe = p.foe.clone();
    foe.base_health = 1e15;
    let grid = crate::formation::Formation::grid(
        foe, p.body_parts.clone(), 2, 1, 5.0, p.target_at,
    );
    p.others = grid.foes.iter().enumerate().filter(|(i, _)| *i != grid.aimed).map(|(_, f)| f.clone()).collect();
    let r = run_once(&p, &mut crate::rules::rng::Rng::new(3));
    assert_eq!(r.sources.extra_hit, 0.0, "0%-share forced procs deal 0 direct spread damage");
    assert!(
        r.taken.by_body().0[1] > 0.0,
        "neighbor body 1 must still receive full spread Heat/Electricity DoT ticks: taken={:?}",
        &r.taken.by_body().0[..2]
    );
}

#[test]
fn demonium_rune_grants_heat_extra_hit_and_strength_scaled_fire_rate_in_mod_sum() {
    let run_form = |picks: &[(&'static str, Option<f64>)], strength: f64, form: crate::model::FormKind| {
        let mut p = params(picks, strength);
        p.form = form;
        p.damage = DamageVector::new().with(DamageType::Impact, 100.0);
        p.dot_modified_base = Some(100.0);
        p.fire_rate = 10.0;
        p.unmodded_fire_rate = 10.0;
        p.status_chance = 0.0;
        p.base_status_chance = 0.0;
        p.foe.base_health = 1e15;
        p.duration_seconds = 10.0;
        run_once(&p, &mut crate::rules::rng::Rng::new(7))
    };

    let plain = run_form(&[], 2.0, crate::model::FormKind::Base);
    let rune_base = run_form(&[("demonium_rune", None)], 2.0, crate::model::FormKind::Base);
    // At 200% Ability Strength: +60% Fire Rate on unmodded_fire_rate 10.0 -> 16.0 shots/s
    // (160 shots in 10 s vs 100 shots plain), plus 60% Heat Extra Hit on every shot.
    assert!(
        rune_base.shots >= 159 && plain.shots <= 101,
        "200% Demonium Rune must scale unmodded_fire_rate 10.0 -> 16.0: got {} vs {}",
        rune_base.shots,
        plain.shots
    );
    let heat_xh = rune_base.sources.extra_hit_by_type[DamageType::Heat as usize];
    assert!(
        (heat_xh / rune_base.sources.direct - 0.60).abs() < 1e-9,
        "200% Demonium Rune deals 60% Heat Extra Hit in Base form: got {}",
        heat_xh / rune_base.sources.direct
    );
    assert!(rune_base.procs >= rune_base.shots, "Demonium Rune forces Heat status on every hit");

    // In Incarnon Form: Elemental Ammo Heat Extra Hit stops, while +60% Fire Rate stays active.
    let rune_incarnon = run_form(&[("demonium_rune", None)], 2.0, crate::model::FormKind::Incarnon);
    assert_eq!(rune_incarnon.sources.extra_hit, 0.0, "Elemental Ammo stops in Incarnon Form");
    assert_eq!(
        rune_incarnon.shots, rune_base.shots,
        "Demonium Rune Fire Rate bonus stays active in Incarnon Form"
    );

    // Alongside Silken Stride (Max priority): Toxin overrides Heat Extra Hit, while Demonium Rune keeps its Fire Rate.
    let stride_plus_rune = run_form(
        &[("silken_stride", None), ("demonium_rune", None)],
        1.0,
        crate::model::FormKind::Base,
    );
    assert_eq!(
        stride_plus_rune.sources.extra_hit_by_type[DamageType::Heat as usize],
        0.0,
        "Silken Stride (Max) overrides Demonium Rune's Heat Elemental Ammo slot"
    );
    assert!(
        (stride_plus_rune.sources.extra_hit_by_type[DamageType::Toxin as usize]
            / stride_plus_rune.sources.direct
            - 0.40)
            .abs()
            < 1e-9,
        "Silken Stride 40% Toxin Extra Hit wins the Elemental Ammo slot"
    );
    assert!(
        stride_plus_rune.shots >= 129,
        "Demonium Rune +30% Fire Rate still applies while Silken Stride overrides Elemental Ammo: shots={}",
        stride_plus_rune.shots
    );
}

#[test]
fn sangodae_and_gastroparesis_ignore_strength_and_force_status() {
    for (id, expected_frac, expected_ty) in [
        ("sangodae", 0.50, DamageType::Cold),
        ("gastroparesis", 0.75, DamageType::Gas),
    ] {
        for strength in [1.0, 3.0] {
            let mut p = params(&[(id, None)], strength);
            p.damage = DamageVector::new().with(DamageType::Impact, 100.0);
            p.dot_modified_base = Some(100.0);
            p.status_chance = 0.0;
            p.base_status_chance = 0.0;
            p.foe.base_health = 1e15;
            p.duration_seconds = 0.001;
            let r = run_once(&p, &mut crate::rules::rng::Rng::new(11));
            let frac = r.sources.extra_hit_by_type[expected_ty as usize] / r.sources.direct;
            assert!(
                (frac - expected_frac).abs() < 1e-9,
                "{id} at {strength}x strength expected {expected_frac}, got {frac}"
            );
            assert!(r.procs >= 1, "{id} must force its elemental status at 0% weapon status chance");
        }
    }
}

#[test]
fn elemental_ammo_priority_stack_picks_one_slot_while_xata_and_lash_stack() {
    // 1. Silken Stride (Max, 40% Toxin at 100% Str) overrides 300%-Strength Resupply (75% Heat),
    // Gastroparesis (75% Gas), and Sangodae (50% Cold), while Xata's Whisper and Toxic Lash still stack.
    let picks = [
        AbilityPick { id: "resupply", duration_seconds: None, element: Some("heat"), strength: Some(3.0) },
        AbilityPick { id: "gastroparesis", duration_seconds: None, element: None, strength: None },
        AbilityPick { id: "sangodae", duration_seconds: None, element: None, strength: None },
        AbilityPick { id: "silken_stride", duration_seconds: None, element: None, strength: Some(1.0) },
        AbilityPick { id: "xatas_whisper", duration_seconds: None, element: None, strength: Some(1.0) },
        AbilityPick { id: "toxic_lash", duration_seconds: None, element: None, strength: Some(1.0) },
    ];
    let mut p = params(&[], 1.0);
    p.abilities = resolve(&picks, &Caster::default(), "rifle", "primary");
    p.damage = DamageVector::new().with(DamageType::Impact, 100.0);
    p.dot_modified_base = Some(100.0);
    p.status_chance = 0.0;
    p.base_status_chance = 0.0;
    p.foe.base_health = 1e15;
    p.duration_seconds = 0.001;
    let r = run_once(&p, &mut crate::rules::rng::Rng::new(5));
    assert_eq!(r.sources.extra_hit_by_type[DamageType::Heat as usize], 0.0);
    assert_eq!(r.sources.extra_hit_by_type[DamageType::Gas as usize], 0.0);
    assert_eq!(r.sources.extra_hit_by_type[DamageType::Cold as usize], 0.0);
    // Toxin = Silken Stride (40%) + Toxic Lash (30%) = 70%; Void = Xata's Whisper (26%).
    assert!(
        (r.sources.extra_hit_by_type[DamageType::Toxin as usize] / r.sources.direct - 0.70).abs() < 1e-9,
        "Silken Stride (40%) + Toxic Lash (30%) should deal 70% Toxin"
    );
    assert!(
        (r.sources.extra_hit_by_type[DamageType::Void as usize] / r.sources.direct - 0.26).abs() < 1e-9,
        "Xata's Whisper (26% Void) runs in parallel with Elemental Ammo"
    );

    // 2. Timed Medium fallback: Sangodae (50% Cold for 1.5 s) overrides Resupply (25% Electricity),
    // and once Sangodae expires at t = 1.5 s, Resupply resumes for the remaining shots.
    let timed_picks = [
        AbilityPick { id: "resupply", duration_seconds: None, element: Some("electricity"), strength: Some(1.0) },
        AbilityPick { id: "sangodae", duration_seconds: Some(1.5), element: None, strength: None },
    ];
    let mut p2 = params(&[], 1.0);
    p2.abilities = resolve(&timed_picks, &Caster::default(), "rifle", "primary");
    p2.damage = DamageVector::new().with(DamageType::Impact, 100.0);
    p2.dot_modified_base = Some(100.0);
    p2.fire_rate = 1.0;
    p2.unmodded_fire_rate = 1.0;
    p2.status_chance = 0.0;
    p2.base_status_chance = 0.0;
    p2.foe.base_health = 1e15;
    p2.duration_seconds = 2.5;
    let r2 = run_once(&p2, &mut crate::rules::rng::Rng::new(5));
    // Shots at t = 0.0, 1.0 use Sangodae (2 x 50 Cold = 100); shot at t = 2.0 uses Resupply (25 Electricity).
    assert!(
        (r2.sources.extra_hit_by_type[DamageType::Cold as usize] - 100.0).abs() < 1e-6,
        "expected 100 Cold Extra Hit before expiry, got {}",
        r2.sources.extra_hit_by_type[DamageType::Cold as usize]
    );
    assert!(
        (r2.sources.extra_hit_by_type[DamageType::Electricity as usize] > 0.0),
        "Resupply Electricity Extra Hit must resume once Sangodae expires"
    );
}

#[test]
fn resupply_excludes_battery_and_tome_weapons_while_other_elemental_ammo_buffs_apply() {
    let check_panel = |weapon_id: &str| {
        let base = crate::model::WeaponBase::from_data(weapon_id, false, &[]);
        let panel = crate::build::loadout::resolve(&base, &[], crate::model::StackPolicy::Emergent);
        let arena = crate::arena::Arena::training(1.0);
        FightParams::from_panel(&panel, &arena, &crate::data::arcanes::ArcaneFx::none())
    };

    for battery_or_tome in ["fulmin", "shedu", "bubonico", "cycron", "plinx", "basmu", "nataruk", "grimoire"] {
        let fp = check_panel(battery_or_tome);
        assert!(fp.is_battery_or_tome, "{battery_or_tome} should be flagged is_battery_or_tome");
        let resupply = resolve(
            &[AbilityPick { id: "resupply", duration_seconds: None, element: Some("heat"), strength: None }],
            &Caster::default(),
            "rifle",
            "primary",
        );
        assert!(
            crate::data::abilities::extra_hits_for_weapon(&resupply, 0.0, false, fp.is_battery_or_tome, None).is_empty(),
            "Resupply must exclude {battery_or_tome}"
        );
        for other in ["silken_stride", "demonium_rune", "sangodae", "gastroparesis"] {
            let other_ab = resolve(
                &[AbilityPick { id: other, duration_seconds: None, element: None, strength: None }],
                &Caster::default(),
                "rifle",
                "primary",
            );
            assert_eq!(
                crate::data::abilities::extra_hits_for_weapon(&other_ab, 0.0, false, fp.is_battery_or_tome, None).len(),
                1,
                "{other} must apply to {battery_or_tome} in Base form"
            );
            assert!(
                crate::data::abilities::extra_hits_for_weapon(&other_ab, 0.0, true, fp.is_battery_or_tome, None).is_empty(),
                "{other} must be suppressed in Incarnon Form"
            );
        }
    }

    for regular in ["cinta", "dread", "epitaph", "sobek", "reconifex"] {
        let fp = check_panel(regular);
        assert!(!fp.is_battery_or_tome, "{regular} must NOT be flagged is_battery_or_tome");
    }

    // Kitgun + Pax Charge converts the magazine to a battery and excludes Resupply.
    let kitgun_base = crate::model::WeaponBase::from_data("tombfinger_secondary", false, &[]);
    let tenno = crate::data::tenno::default_tenno();
    let kitgun_panel = crate::build::loadout::resolve_for(&kitgun_base, &[], crate::model::StackPolicy::Emergent, tenno);
    let pax_arc = crate::data::arcanes::for_slot("kitgun", "pax_charge").expect("pax_charge");
    let pax_fx = pax_arc.fx(pax_arc.max_rank, crate::model::StackPolicy::Emergent, &["modular"], tenno);
    let kitgun_plain = FightParams::from_panel(&kitgun_panel, &crate::arena::Arena::training(1.0), &crate::data::arcanes::ArcaneFx::none());
    let kitgun_pax = FightParams::from_panel(&kitgun_panel, &crate::arena::Arena::training(1.0), &pax_fx);
    assert!(!kitgun_plain.is_battery_or_tome, "unmodified Kitgun accepts Resupply");
    assert!(kitgun_pax.is_battery_or_tome, "Kitgun with Pax Charge is a battery weapon and excludes Resupply");
}

#[test]
fn reconifex_perfect_reload_is_low_priority_elemental_ammo_extra_hit() {
    let modes = crate::data::weapons::play_modes("reconifex");
    let pr_mode = modes.iter().find(|m| m.id == "perfect_reload").expect("perfect_reload mode");
    let base = crate::model::WeaponBase::from_data("reconifex", false, &[]);
    let panel = crate::build::loadout::resolve(&base, &[], crate::model::StackPolicy::Emergent);
    let mut arena = crate::arena::Arena::training(6.0);
    arena.target.base_health = 1e15;
    arena.target.base_armor = 0.0;
    arena.target.base_shield = 0.0;

    let mut p = FightParams::from_panel(&panel, &arena, &crate::data::arcanes::ArcaneFx::none());
    p.magazine_size = 2.0;
    p.status_chance = 0.0;
    p.base_status_chance = 0.0;
    p.faction_multiplier = 1.5;
    p.apl_inserted = pr_mode.rules();

    let solo = run_once(&p, &mut crate::rules::rng::Rng::new(13));
    assert!(
        solo.sources.extra_hit_by_type[DamageType::Heat as usize] > 0.0,
        "Reconifex perfect_reload must deal its 25% Heat bonus as an ExtraHit instance"
    );

    // With Silken Stride (Max, Toxin) active, Reconifex's Low-priority Heat Extra Hit is suppressed.
    let mut with_stride = p.clone();
    with_stride.abilities = resolve(
        &[AbilityPick { id: "silken_stride", duration_seconds: None, element: None, strength: Some(1.0) }],
        &Caster::default(),
        "rifle",
        "primary",
    );
    let stride_run = run_once(&with_stride, &mut crate::rules::rng::Rng::new(13));
    assert_eq!(
        stride_run.sources.extra_hit_by_type[DamageType::Heat as usize],
        0.0,
        "Silken Stride must override Reconifex's Low-priority Heat Extra Hit"
    );
    assert!(
        stride_run.sources.extra_hit_by_type[DamageType::Toxin as usize] > 0.0,
        "Silken Stride Toxin Extra Hit fires instead"
    );
}

#[test]
fn acid_shells_takes_faction_triggers_extra_hits_chains_on_direct_kill_and_blocks_status_kill_recursion() {
    let pool = crate::data::mods::pool_for_build("sobek", &[]);
    let acid = pool.iter().find(|m| m.id == "acid_shells").expect("acid_shells");
    let base = crate::model::WeaponBase::from_data("sobek", false, &[]);
    let panel = crate::build::loadout::resolve(&base, &[acid], crate::model::StackPolicy::Emergent);

    // 1. Direct Extra Hit kill on neighbour B (at 2 m) chains Acid Shells to neighbour C (at 11 m,
    // outside A's 10 m Acid Shells radius, inside B's 10 m Acid Shells radius).
    // Give A 10 HP (dies to shot; Acid Shells base = 450 + 4.5 = 454.5, x1.5 Faction = 681.75; at 2 m
    // linear falloff share ~0.85 -> ~580 Splash on B). Give B 750 HP so Splash (~580) leaves B alive,
    // and Toxic Lash (30% * 1.5 Faction = 45% of 580 ~ 261 direct Toxin Extra Hit) kills B immediately,
    // chaining B's Acid Shells to C (at 11 m from A, 9 m from B)!
    let mut arena = crate::arena::Arena::training(0.5);
    arena.target = frail_target(TargetMode::InstantRespawn, 0.0, 0.0);
    let mut b_foe = frail_target(TargetMode::InstantRespawn, 0.0, 0.0);
    b_foe.base_health = 750.0;
    b_foe.faction = crate::model::Faction::Grineer;
    let mut c_foe = frail_target(TargetMode::InstantRespawn, 0.0, 0.0);
    c_foe.faction = crate::model::Faction::Grineer;
    arena.target.faction = crate::model::Faction::Grineer;
    let y0 = crate::rules::space::CONTACT_RANGE_M;
    arena.others = vec![
        crate::formation::FoeSpec {
            id: "b".into(),
            params: b_foe,
            body_parts: arena.body_parts.clone(),
            at: crate::rules::space::Vec2::new(0.0, y0 + 2.0),
        },
        crate::formation::FoeSpec {
            id: "c".into(),
            params: c_foe,
            body_parts: arena.body_parts.clone(),
            at: crate::rules::space::Vec2::new(0.0, y0 + 11.5),
        },
    ];
    let mut p_chain = FightParams::from_panel(&panel, &arena, &crate::data::arcanes::ArcaneFx::none());
    p_chain.multishot = 1.0;
    p_chain.base_multishot = 1.0;
    p_chain.spread = None;
    p_chain.faction_damage = vec![(crate::model::Faction::Grineer, 0.50)];
    p_chain.faction_multiplier = 1.50;
    p_chain.fire_rate = 0.2;
    p_chain.abilities = resolve(
        &[AbilityPick { id: "toxic_lash", duration_seconds: None, element: None, strength: Some(1.0) }],
        &Caster::default(),
        "shotgun",
        "primary",
    );
    let r_without_lash = {
        let mut p0 = p_chain.clone();
        p0.abilities.clear();
        run_once(&p0, &mut crate::rules::rng::Rng::new(19))
    };
    let r_with_lash = run_once(&p_chain, &mut crate::rules::rng::Rng::new(19));
    assert_eq!(
        r_without_lash.taken.by_body().0[2],
        0.0,
        "without Toxic Lash, B (750 HP) survives A's Acid Shells and C is out of A's range: {:?}",
        &r_without_lash.taken.by_body().0[..3]
    );
    assert!(
        r_with_lash.taken.by_body().0[2] > 0.0,
        "Toxic Lash direct Extra Hit kills B and chains B's Acid Shells onto C: without={:?}, with={:?}",
        &r_without_lash.taken.by_body().0[..3],
        &r_with_lash.taken.by_body().0[..3]
    );

    // 2. Non-recursion (Update 44.1.3): give B 950 HP so B survives BOTH A's Acid Shells (~602) AND
    // Toxic Lash's direct Extra Hit (~271, total ~873 < 950), then dies at t = 1.0 s to Toxic Lash's
    // forced Toxin DoT (~203 at F^3). B's status-caused death must NOT trigger B's Acid Shells onto C!
    let mut arena_dot = arena.clone();
    arena_dot.duration_seconds = 2.5;
    arena_dot.others[0].params.base_health = 950.0;
    let mut p_dot = FightParams::from_panel(&panel, &arena_dot, &crate::data::arcanes::ArcaneFx::none());
    p_dot.multishot = 1.0;
    p_dot.base_multishot = 1.0;
    p_dot.spread = None;
    p_dot.faction_damage = vec![(crate::model::Faction::Grineer, 0.50)];
    p_dot.faction_multiplier = 1.50;
    p_dot.fire_rate = 0.2;
    p_dot.abilities = p_chain.abilities.clone();
    let r_dot = run_once(&p_dot, &mut crate::rules::rng::Rng::new(19));
    assert!(
        r_dot.taken.by_body().0[1] >= 950.0,
        "B must die to Toxic Lash's Toxin DoT: taken={:?}",
        &r_dot.taken.by_body().0[..3]
    );
    assert_eq!(
        r_dot.taken.by_body().0[2], 0.0,
        "C must take 0 damage when B dies to a status applied by an Acid Shells Extra Hit"
    );
}

#[test]
fn chamber_ignores_either_eclipse_variant_and_keeps_roar() {
    let chamber = crate::model::WeaponBase::from_data("catchmoon_primary", false, &[]);
    for eclipse in ["eclipse", "eclipse_helminth"] {
        let mut p = params(&[(eclipse, None), ("roar", None)], 1.0);
        let boosted = p.weapon_final_at(&p, 0.);
        assert!(boosted > 1.);
        p.bespoke = chamber.bespoke.clone();
        assert_eq!(p.weapon_final_at(&p, 0.), 1.);
        assert_eq!(p.ability_final_at(0.), boosted);
        assert!(p.faction_at_time(0.) > 1.);
    }
}
