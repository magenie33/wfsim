// SPDX-License-Identifier: AGPL-3.0-or-later
//! `one_fight` — WHAT AN ENGAGEMENT COSTS, and whether your change to the
//! engine made it cheaper WITHOUT making it wrong.
//!
//! [`wfsim-truth`] grades the search's ACCURACY; this is the other half, and
//! without both "it feels faster" and "it got dumber" are the same sentence.
//!
//! ```text
//! cargo run --release --bin one_fight -- save     # remember where you started
//! …edit the engine…
//! cargo run --release --bin one_fight             # cost, and what it changed
//! cargo run --release --bin one_fight -- weapon=torid runs=2000 duration=60
//! cargo run --release --bin one_fight -- enemy=training   # no mitigation
//! ```
//!
//! `save` keeps the BINARY as well as its numbers, and a later run measures
//! both in one session — the saved one, this one, the saved one again. That is
//! the only method that survives a machine which holds a performance state for
//! minutes, and this one does: the same binary measured 2.4x apart between
//! states, and measuring straight after a build is always the fast one.
//!
//! It prints a delta against the saved baseline AND whether the answer moved.
//! **An optimisation that changes a number is not an optimisation, it is a
//! bug**, so a moved answer is a non-zero exit code.
//!
//! A SUITE RATHER THAN ONE WEAPON, because a change to the inner loop rarely
//! moves every weapon the same way: `-C target-cpu=native` is −23% on the
//! Torid, −36% on the Scourge and **+31% on the Gotva Prime**. Read ACROSS.
//! `enemy=training` is the bare dummy, isolating the weapon's own arithmetic
//! from armour and shields — the right fixture for "what did I do to the
//! damage pipeline" and the wrong one for "what does a search pay", since the
//! dummy cannot be killed and the answer column catches nothing.
//!
//! Repeats are separate `monte_carlo` calls at the same seed, so they differ
//! only by the machine: the tool takes the MINIMUM and prints the spread, and a
//! delta smaller than that spread is not a result. Native rather than wasm.

use std::time::Instant;

use wfsim_engine::data::arcanes::ArcaneFx;
use wfsim_engine::arena::Arena;
use wfsim_engine::fight::{monte_carlo, FightParams};
use wfsim_engine::target::TargetMode;
use wfsim_engine::build::loadout::resolve;
use wfsim_engine::model::WeaponBase;
use wfsim_engine::model::StackPolicy;

/// The default build: eight mods a real rifle build carries, so the fight
/// exercises the elemental hierarchy, crit and status rather than a bare
/// weapon's arithmetic.
///
/// **IT COMBINES AWAY ALL FOUR OF ITS ELEMENTS**: Hellfire + Cryo Rounds is
/// BLAST and Infected Clip + Stormbringer is CORROSIVE, so the two things this
/// build can proc are a detonation and an armour strip — neither of them one
/// of the five damaging burns. For as long as this tool existed the suite
/// therefore ticked NO status DoT at all, and nothing said so: a change to DoT
/// tick damage left all three shapes unmoved to fifteen digits, and so did the
/// same change scaled by a thousand.
///
/// The mod list is NOT the fix and is deliberately unchanged — it is what every
/// saved baseline was measured under, and moving it makes this tool's whole
/// history incomparable. The fix is a fourth weapon that carries innate SLASH,
/// because a PHYSICAL type is the one thing an elemental mod cannot combine
/// away, plus a coverage guard that fails when the suite burns nothing.
const DEFAULT_MODS: &str = "serration,split_chamber,point_strike,vital_sense,\
                            hellfire,cryo_rounds,infected_clip,stormbringer";

/// THE SUITE, and each entry is here because it stresses something the others
/// do not. A change that helps one and hurts another is the normal case, not
/// the exception, so the default measurement has to be able to say so.
const SUITE: &[(&str, &str)] = &[
    // A launcher with a LINGERING FIELD: few shots, ~900 procs, and the field
    // bookkeeping dominates. Its damage is pure Toxin, which the default
    // build's Stormbringer combines into Corrosive — so it burns nothing.
    ("torid", "the field shape — 180 shots, ~900 procs"),
    // A high fire-rate rifle: ~1800 shots, and the per-shot path dominates.
    // Pure Puncture.
    ("gotva_prime", "the per-shot shape — ~1800 shots"),
    // A projectile with a RADIAL on every shot: two damage instances a trigger
    // pull, each with its own crit and status roll. Innate Corrosive.
    ("scourge", "the radial shape — an explosion on every shot"),
    ("braton_prime", "the bleed shape — the only one that ticks a status DoT"),
    // THE ONLY SHAPE THAT BURNS, and it is here because the other three do not
    // — see `DEFAULT_MODS`. 60% of its base is SLASH, and a physical type
    // survives any elemental mod, so its bleeds tick under the unchanged
    // default build and the DoT path is finally on the table. It is also the
    // gun the accumulator was measured on (M58), which is not a coincidence:
    // the shape that would have caught the gap is the one that found it.
];

/// Where a baseline lives: under `target/`, which is machine-local and already
/// ignored. A baseline is a property of THIS machine on THIS day — committing
/// one would be publishing somebody else's CPU.
const BASELINE: &str = "target/one_fight.baseline";

/// …AND THE BINARY THAT PRODUCED THEM.
///
/// THE NUMBERS ALONE CANNOT BE COMPARED ACROSS SESSIONS on a machine that
/// holds a performance state for minutes, and this one does: the suite
/// measured 2.4x apart with the SAME binary, proven by interleaving two of
/// them. Measuring right after a build is the fast state, which is exactly
/// when anybody measures.
///
/// So `save` keeps the executable, and a later run measures BOTH — the saved
/// one, then this one, then the saved one again — and compares against the
/// mean of the two outer readings. A drift that runs one way through the
/// session cancels; nothing else does.
///
/// WHAT IT LEAVES. Measured by heating the machine with a full build and
/// reading immediately: the across-session method said −40%, this says −7.8%,
/// and a minute later both say the same. The residual is the decay not being
/// linear across the three suites, so a delta under about 10% taken straight
/// after a build is still not a result — let it settle, or run it twice.
const BASELINE_EXE: &str = "target/one_fight.baseline.exe";

struct Shape {
    weapon: String,
    milliseconds_per_run: f64,
    ns_per_shot: f64,
    /// The spread across repeats, as a fraction of the best. The noise floor
    /// this machine is offering today.
    spread: f64,
    shots: f64,
    procs: f64,
    /// STATUS DoT ticks this shape paid. Not an answer and not a cost — it is
    /// COVERAGE, and it is here because its being zero is invisible in every
    /// other column. See the guard at the end of `main`.
    dot_ticks: f64,
    /// The ANSWER. Two means over every run, so they are stable to many digits
    /// and a real change is unmissable.
    kill_progress: f64,
    damage: f64,
}

fn arg<'a>(args: &'a [String], key: &str) -> Option<&'a str> {
    args.iter().find_map(|a| a.strip_prefix(&format!("{key}=")))
}

/// THE FIGHT, as one value. Ten positional arguments is a call nobody can read
/// and two of them are `u32` next to each other — `runs` and `level` — which is
/// a swap the compiler would never catch.
struct Cfg<'a> {
    mod_ids: &'a [&'a str],
    runs: u32,
    duration: f64,
    seed: u64,
    repeats: u32,
    enemy: &'a str,
    level: u32,
    steel_path: bool,
    verbose: bool,
    /// HOW MANY BODIES STAND THERE. One is the fixture every golden value was
    /// measured under; the multi-target ruler's crowd is 25, and the rows that
    /// cost this board its makespan are all in it. A cost table that can only
    /// be taken against one body cannot see where their time goes.
    bodies: usize,
    /// Centre to centre, in metres. The ruler's 3 m is the single most
    /// consequential number in its file (docs/BOARD.md): a 5 m Blast sphere
    /// holds 35 bodies at 1.5 m and 5 at 4 m, so a profile taken at the wrong
    /// spacing is a profile of a different weapon.
    spacing: f64,
    arcanes: &'a [&'a str],
}

/// A saved row: the shape's name, its two costs, and its two answers.
type BaseRow = (String, f64, f64, f64, f64);

/// Stand `bodies` of them in the ruler's own grid, all of them unkillable.
///
/// A CROWD THAT CANNOT DIE, and that is the whole reason this is separate from
/// the scenario the board runs: against a killable formation, removing work
/// also removes damage and an ablation profiles nothing (`ablate`'s own
/// −71.8%). `Arena::training`'s dummy has infinite health, and every body here
/// is a clone of it.
fn crowd(mut arena: Arena, bodies: usize, spacing: f64) -> Arena {
    if bodies <= 1 {
        return arena;
    }
    let side = (bodies as f64).sqrt().round().max(1.0) as usize;
    let at = wfsim_engine::formation::Formation::grid_around(
        arena.target_at,
        wfsim_engine::rules::space::Vec2::new(0.0, 1.0),
        side,
        side,
        spacing,
    );
    // INDEX 0 IS THE AIMED BODY and stays `target`, which is the shape every
    // scenario has: `target_at` plus the rest.
    arena.others = at
        .iter()
        .skip(1)
        .enumerate()
        .map(|(i, p)| wfsim_engine::formation::FoeSpec {
            id: format!("e{}", i + 2),
            params: arena.target.clone(),
            body_parts: wfsim_engine::target::BodyPart::humanoid(),
            at: *p,
        })
        .collect();
    arena
}

/// The arcanes a shape wears, merged. Empty is `ArcaneFx::none`, which is what
/// every saved baseline was measured under.
fn arcanes_for(weapon: &str, ids: &[&str]) -> ArcaneFx {
    let seats: Vec<_> = ids
        .iter()
        .filter(|id| !id.is_empty())
        .map(|id| {
            // EVERY SEAT THE WEAPON HAS — a melee arcane sits in a melee seat.
            let card = wfsim_engine::data::weapons::arcane_pools(weapon)
                .into_iter()
                .flat_map(|seat| wfsim_engine::data::arcanes::pool_for_weapon(weapon, seat))
                .find(|a| a.id == *id)
                .unwrap_or_else(|| panic!("no arcane seat for {id} on {weapon}"));
            card.fx(
                card.max_rank,
                StackPolicy::Emergent,
                &[],
                wfsim_engine::data::tenno::default_tenno(),
            )
        })
        .collect();
    if seats.is_empty() {
        ArcaneFx::none()
    } else {
        ArcaneFx::merged(&seats)
    }
}

/// THE FIGHT, built once. `measure` and `ablate` both need it, and when they
/// each built their own one of them was against a training dummy while the
/// other was against the ruler's Thrax — a profile and a cost table describing
/// two different fights, printed as if they described one.
///
/// `enemy=training` is the bare dummy, kept because it isolates the weapon's
/// own arithmetic from every mitigation layer: the right fixture for "what did
/// I do to the damage pipeline", the wrong one for "what does a search pay".
fn arena_for(c: &Cfg) -> Arena {
    if c.enemy == "training" {
        return crowd(Arena::training(c.duration), c.bodies, c.spacing);
    }
    let e = wfsim_engine::data::enemies::all()
        .into_iter()
        .find(|e| e.id == c.enemy)
        .unwrap_or_else(|| panic!("unknown enemy: {}", c.enemy));
    // A KILLABLE CROWD IS THE RULER'S OWN FIGHT, and it is what an optimisation
    // has to be measured against: the unkillable one exists so an ABLATION has a
    // fixed length, and it reaches a state — every body at its cap for the whole
    // engagement — that a build killing 537 bodies a run never sees.
    crowd(Arena {
        scene_3d: None,
        apl: Default::default(),
        squad_size: 1,
        target_id: "e1".to_string(),
        tenno: wfsim_engine::data::tenno::default_tenno().clone(),
        target: e
            .target_params(c.level, c.steel_path, e.can_be_eximus, TargetMode::InstantRespawn)
            .expect("the target this fight names"),
        body_parts: e.aim_parts(&[("body", 1.0)]).expect("a body to hit"),
        gauge_charging_body_parts: Vec::new(),
        // POINT BLANK. This harness measures the COST of the engine and asserts
        // the ANSWER did not move, so its fight has to be the one every saved
        // baseline was taken under — a range would move a falloff weapon's
        // number and report an optimisation as a bug.
        player_at: wfsim_engine::rules::space::Vec2::ORIGIN,
        target_at: wfsim_engine::rules::space::Vec2::new(0.0, wfsim_engine::rules::space::CONTACT_RANGE_M),
        duration_seconds: c.duration,
        abilities: Vec::new(),
        ability_picks: Vec::new(),
        ability_strength: 1.0,
        respawn_cooldown_seconds: 0.0,
        retarget_delay_seconds: 0.0,
        recoil_mode: wfsim_engine::model::RecoilMode::Off,
        infinite_health: true,
        // The crowd is added below; one body stays the default, and is the
        // fixture every golden value was measured under.
        others: Vec::new(),
        // …and the weapon points AT it.
        aim_at: None,
    }, c.bodies, c.spacing)
}

fn measure(weapon: &str, c: &Cfg) -> Shape {
    let Cfg { mod_ids, runs, seed, repeats, verbose, .. } = *c;
    let base = WeaponBase::from_data(weapon, true, &[]);
    let pool = wfsim_engine::data::mods::pool_for_weapon(weapon);
    let mut refs = Vec::new();
    for id in mod_ids {
        match pool.iter().find(|m| m.id == *id) {
            Some(d) => refs.push(d),
            // NAMED, not counted. A mod this weapon cannot hold is a different
            // build from the one you asked for, and dropping it silently is how
            // two runs of "the same" benchmark stop being comparable.
            None => println!("  ! {weapon} cannot equip {id} — dropped"),
        }
    }
    let panel = resolve(&base, &refs, StackPolicy::Emergent);
    let arena = arena_for(c);
    // THE SAME SEATS `ablate` FILLS. They were `none` here while `ablate` read
    // `arcanes=`, so the two halves of this tool measured different builds and
    // printed them as one — the mistake `arena_for` already carries a paragraph
    // about, arrived at through a second door.
    let params = FightParams::from_panel(&panel, &arena, &arcanes_for(weapon, c.arcanes));

    // Warm: the first call pays for whatever the allocator and the branch
    // predictors have not seen, which is not what a search pays per candidate.
    monte_carlo(&params, 20.min(runs), seed);

    let (mut best, mut worst) = (f64::INFINITY, 0.0f64);
    let mut last = None;
    for i in 0..repeats.max(1) {
        let t = Instant::now();
        let s = monte_carlo(&params, runs, seed);
        let el = t.elapsed().as_secs_f64();
        best = best.min(el);
        worst = worst.max(el);
        if verbose {
            println!("    repeat {}  {el:>7.3} s", i + 1);
        }
        last = Some(s);
    }
    let s = last.expect("at least one repeat");
    Shape {
        weapon: weapon.to_string(),
        milliseconds_per_run: best / f64::from(runs) * 1e3,
        ns_per_shot: best / f64::from(runs) / s.mean_shots.max(1.0) * 1e9,
        spread: if best > 0.0 { (worst - best) / best } else { 0.0 },
        shots: s.mean_shots,
        procs: s.mean_procs,
        dot_ticks: s.mean_dot_ticks,
        kill_progress: s.mean_kill_progress,
        damage: s.mean_effective_damage,
    }
}

/// WHERE THE TIME GOES, measured by TAKING WORK AWAY.
///
/// The harness validates a candidate; it could not help you find one, and
/// "read the code and guess" is not a method you can hand to somebody else. A
/// sampling profiler is the proper tool and is platform-specific — `perf` on
/// Linux, dtrace on macOS, and on Windows neither is installed by default —
/// so this is the one that works on every contributor's machine and needs
/// nothing but the repo.
///
/// It answers a coarser question than a profiler, and the right one to start
/// from: which SUBSYSTEM is worth attacking. Each row disables one and reports
/// what the fight then costs; the share it names is an upper bound on what
/// optimising that subsystem can ever return.
///
/// THE NUMBERS IT PRINTS ARE NOT SIMULATIONS OF ANYTHING. A fight with its
/// status turned off is not a fight anyone plays — it is this fight minus one
/// subsystem, which is exactly what a profile is.
fn ablate(weapon: &str, c: &Cfg) {
    let base = WeaponBase::from_data(weapon, true, &[]);
    let pool = wfsim_engine::data::mods::pool_for_weapon(weapon);
    let refs: Vec<_> = c
        .mod_ids
        .iter()
        .filter_map(|id| pool.iter().find(|m| m.id == *id))
        .collect();
    let panel = resolve(&base, &refs, StackPolicy::Emergent);
    // A FIXED-LENGTH FIGHT, always — `Arena::training` has infinite health, so
    // no variant can kill faster and change how much work there is to do.
    //
    // That is the methodological problem with ablation in a simulation whose
    // LENGTH depends on its damage, and it is not hypothetical: against the
    // ruler's Thrax, truncating the body-part list reported **−71.8%**. Removing
    // work made the fight SLOWER, because a build that stops headshotting takes
    // longer to kill and therefore does more. It profiled nothing.
    //
    // THE CROWD IS PART OF THE FIXTURE, not of the variants: the rows that set
    // this board's makespan are 361-body ones, and their cost is 141x what the
    // same build pays against one. A profile taken against one body is a
    // profile of the cheap 0.7%.
    let arena = crowd(Arena::training(c.duration), c.bodies, c.spacing);
    let fx = arcanes_for(weapon, c.arcanes);
    let full = FightParams::from_panel(&panel, &arena, &fx);

    // …and a fixed length is necessary, not sufficient: the SHOT COUNT has to
    // come out identical too, or the variant changed the fight rather than
    // removing work from it.
    let time = |p: &FightParams| -> (f64, f64) {
        monte_carlo(p, 20.min(c.runs), c.seed);
        let (mut best, mut shots) = (f64::INFINITY, 0.0);
        for _ in 0..c.repeats.max(1) {
            let t0 = Instant::now();
            let s = monte_carlo(p, c.runs, c.seed);
            best = best.min(t0.elapsed().as_secs_f64());
            shots = s.mean_shots;
        }
        (best / f64::from(c.runs) * 1e3, shots)
    };

    // Each entry removes ONE thing. They are not additive — turning off status
    // also removes the DoTs it would have started — so the shares overlap and
    // the table is read as "at most this much", never summed.
    let (whole, whole_shots) = time(&full);
    let mut no_status = full.clone();
    no_status.status_chance = 0.0;
    no_status.base_status_chance = 0.0;
    no_status.forced_procs.clear();
    let mut no_crit = full.clone();
    no_crit.base_crit_chance = 0.0;
    if let Some(inputs) = no_crit.critical_inputs.as_mut() { inputs.set_supplied_chance(no_crit.base_crit_chance, no_crit.unmodded_crit_chance); }
    let mut no_radial = full.clone();
    no_radial.radial = None;
    // NOT "one body part": truncating the list does not REMOVE work, it makes
    // every hit a headshot, which adds it — it reported −77% with an identical
    // shot count, which is the shape of a variant that is doing MORE. An
    // ablation axis has to take something away.
    let mut no_buffs = full.clone();
    no_buffs.stacking_buffs.clear();
    // THE LINGERING FIELD (the Torid'''s cloud). Its own axis because it is the
    // Torid'''s dominant cost and no other axis touches it: turning STATUS off
    // leaves the field ticking, which is why the status row reads ~0% there
    // while the fight is plainly doing something.
    let mut no_field = full.clone();
    no_field.lingering = None;
    // THE CROWD ITSELF, which no other axis touches. The shot count is the
    // weapon's and does not know how many bodies stand there, so this removes
    // work without changing the fight — the two refusals below still check it.
    let alone = FightParams::from_panel(&panel, &Arena::training(c.duration), &fx);
    // …AND THE ARCANE, when the shape wears one. Debilitate splits a combined
    // element's proc into a component once a target is at ten stacks, so on a
    // crowd it is a multiplier on the proc count rather than a flat cost.
    let no_arcane = FightParams::from_panel(&panel, &arena, &ArcaneFx::none());

    println!(
        "{weapon} · {:.0} s · {} runs · {} bod{} · fixed-length fight — where the time goes",
        c.duration,
        c.runs,
        c.bodies,
        if c.bodies == 1 { "y" } else { "ies" }
    );
    println!("  whole fight                        {whole:>8.3} multishot/run");
    for (name, p) in [
        ("status and everything it starts", &no_status),
        ("critical hits", &no_crit),
        ("the explosion", &no_radial),
        ("the stacking buffs", &no_buffs),
        ("the lingering field", &no_field),
        ("the crowd — every body but the one aimed at", &alone),
        ("the arcane", &no_arcane),
    ] {
        let (t, shots) = time(p);
        let share = (whole - t) / whole * 100.0;
        // TWO WAYS A ROW IS NOT AN ABLATION, and both have happened here.
        //
        // A different SHOT COUNT means the variant is a different fight, and
        // the time difference is the two mixed together. A NEGATIVE share means
        // the variant costs more — so it did not remove work, it changed which
        // work happens (truncating the body-part list made every hit a
        // headshot: −77%, with the shot count unmoved). Neither is a profile,
        // and printing a percentage for either would be worse than printing
        // nothing.
        if (shots - whole_shots).abs() > 1e-9 {
            println!(
                "  without {name:<32} — not an ablation: {shots:.0} shots against {whole_shots:.0}"
            );
        } else if share < -1.0 {
            println!("  without {name:<32} — not an ablation: it costs MORE ({t:.3} multishot/run)");
        } else {
            println!(
                "  without {name:<32} {t:>8.3}   at most {share:>5.1}% is here{}",
                if share < 1.0 { "  (nothing to win)" } else { "" }
            );
        }
    }
    println!(
        "\n  Shares OVERLAP — removing status also removes the DoTs it starts — so\n\
        \x20 read each as a ceiling on what optimising that part can return, and\n\
        \x20 never add them up. A row near 0% is a part this fight does not use.\n"
    );
}

/// RUN THE SAVED BINARY, once, and read its costs back.
///
/// It is an OLDER BUILD OF THIS FILE, so the only thing that may be assumed
/// about it is the `raw` contract — one `RAW` line a shape. A build from
/// before `raw` existed prints its ordinary table instead and parses to
/// nothing, which is the honest answer: no interleaved comparison, and the
/// caller says so rather than mixing the two methods.
fn run_baseline_exe(args: &[String]) -> Vec<(String, f64)> {
    let mut cmd = std::process::Command::new(BASELINE_EXE);
    cmd.arg("raw");
    for a in args {
        if a != "save" && a != "raw" {
            cmd.arg(a);
        }
    }
    let Ok(out) = cmd.output() else { return Vec::new() };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| l.strip_prefix("RAW\t"))
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            Some((f.first()?.to_string(), f.get(1)?.parse().ok()?))
        })
        .collect()
}

/// HOW FAST THIS MACHINE IS RIGHT NOW, in nanoseconds an iteration.
///
/// EVIDENCE, NOT A CORRECTION. Dividing the costs by it was tried and
/// measured: a full build left the suite 40% faster and this 9%, so the
/// division took a tenth of the error out and left a number that READ as
/// corrected. It is printed when it moves, and the interleaved comparison
/// (`BASELINE_EXE`) is what the delta actually rests on.
///
/// A dependency chain rather than a throughput loop, so it tracks the clock
/// rather than how wide the machine can run.
fn reference_ns() -> f64 {
    const ITERS: u64 = 20_000_000;
    let mut best = f64::INFINITY;
    for _ in 0..3 {
        let t0 = Instant::now();
        let mut x = 1.000_000_1f64;
        for _ in 0..ITERS {
            x = x * 1.000_000_000_1 + 1e-12;
        }
        let ns = t0.elapsed().as_secs_f64() * 1e9 / ITERS as f64;
        // Keep the result alive so the chain cannot be folded away.
        if x == 0.0 {
            println!("unreachable");
        }
        best = best.min(ns);
    }
    best
}

/// A baseline is a CONFIG line and then four numbers a shape: the two costs
/// and the two answers. Plain text on purpose — the workspace has no JSON
/// dependency and this file is meant to be readable when it disagrees with you.
fn write_baseline(cfg: &str, shapes: &[Shape], reference: f64) -> std::io::Result<()> {
    let mut body = format!("#{cfg}\n#reference\t{reference:?}\n");
    for s in shapes {
        // `{:?}` on an f64 is Rust's shortest ROUND-TRIPPING form; `{:.6}` was
        // not, so the baseline lost the last digits of the damage and the
        // answer column fired on the tool's own writing.
        body.push_str(&format!(
            "{}\t{:.6}\t{:.3}\t{:?}\t{:?}\n",
            s.weapon, s.milliseconds_per_run, s.ns_per_shot, s.kill_progress, s.damage
        ));
    }
    std::fs::write(BASELINE, body)
}

/// The saved rows AND the config they were taken under.
///
/// A baseline at 300 runs diffed against a measurement at 200 reads as a 10%
/// win and is nothing of the kind. The tool caught its own author out that way
/// within an hour of being written, so the guard is not hypothetical — and a
/// contributor comparing two engines is exactly who would hit it.
fn read_baseline() -> (String, f64, Vec<BaseRow>) {
    let text = std::fs::read_to_string(BASELINE).unwrap_or_default();
    let cfg = text
        .lines()
        .find_map(|l| l.strip_prefix('#'))
        .filter(|l| !l.starts_with("reference"))
        .unwrap_or_default()
        .to_string();
    // A BASELINE FROM BEFORE THIS EXISTED has no reference, and 0 says so: the
    // comparison falls back to raw costs and the drift line states that it did.
    let reference = text
        .lines()
        .find_map(|l| l.strip_prefix("#reference	"))
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.0);
    let rows = text
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            if f.len() < 5 {
                return None;
            }
            Some((
                f[0].to_string(),
                f[1].parse().ok()?,
                f[2].parse().ok()?,
                f[3].parse().ok()?,
                f[4].parse().ok()?,
            ))
        })
        .collect();
    (cfg, reference, rows)
}


fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "one_fight — what an engagement costs, and whether your change made it wrong.\n\n\
             \x20 cargo run --release --bin one_fight -- save    remember where you started\n\
             \x20 cargo run --release --bin one_fight            measure, and diff the baseline\n\n\
             Knobs (any of them, in any order):\n\
             \x20 weapon=torid          one shape instead of the suite\n\
             \x20 mods=a,b,c            default is eight a real rifle build carries\n\
             \x20 runs=1000  duration=180  seed=24301  repeats=3\n\
             \x20 enemy=thrax_centurion  level=9999  steel_path=1\n\
             \x20 enemy=training        no mitigation — the weapon's own arithmetic\n\
             \x20 bodies=25 spacing=3   the ruler's crowd, and it cannot die\n\
             \x20 arcanes=primary_debilitate\n\
             \x20 -v                    print every repeat\n\
             \x20 ablate                where the time goes, by subsystem\n\n\
             Exit code is non-zero when an ANSWER moved: that is not a speed-up."
        );
        return std::process::ExitCode::SUCCESS;
    }
    // ONE LINE A SHAPE AND NOTHING ELSE, for the parent that spawned this: an
    // interleaved comparison runs the SAVED binary, and the saved binary is an
    // older build of this file, so the format it prints has to be one the
    // parent can read without knowing which version wrote it.
    let raw = args.iter().any(|a| a == "raw");
    let save = args.iter().any(|a| a == "save");
    let ablate_mode = args.iter().any(|a| a == "ablate");
    let verbose = args.iter().any(|a| a == "-v");
    let mod_ids: Vec<&str> = arg(&args, "mods").unwrap_or(DEFAULT_MODS).split(',').collect();
    let runs: u32 = arg(&args, "runs").and_then(|s| s.parse().ok()).unwrap_or(1000);
    let duration: f64 = arg(&args, "duration").and_then(|s| s.parse().ok()).unwrap_or(180.0);
    let seed: u64 = arg(&args, "seed").and_then(|s| s.parse().ok()).unwrap_or(0x5EED);
    let repeats: u32 = arg(&args, "repeats").and_then(|s| s.parse().ok()).unwrap_or(3);
    let enemy = arg(&args, "enemy").unwrap_or("thrax_centurion");
    let level: u32 = arg(&args, "level").and_then(|s| s.parse().ok()).unwrap_or(9999);
    let steel_path = arg(&args, "steel_path").is_none_or(|s| s != "0");
    // THE CROWD IS OFF BY DEFAULT. Every saved baseline and every golden value
    // was measured against one body, and a harness that quietly stood 360 more
    // there would make the whole history incomparable.
    let bodies: usize = arg(&args, "bodies").and_then(|s| s.parse().ok()).unwrap_or(1);
    let spacing: f64 = arg(&args, "spacing").and_then(|s| s.parse().ok()).unwrap_or(3.0);
    let arcanes: Vec<&str> =
        arg(&args, "arcanes").map(|s| s.split(',').collect()).unwrap_or_default();

    let shapes: Vec<(&str, &str)> = match arg(&args, "weapon") {
        Some(w) => vec![(w, "")],
        None => SUITE.to_vec(),
    };
    // ONE STRING FOR BOTH: what the header prints is what the baseline
    // stores and what the guard compares, so the three can never describe
    // different fights.
    let cfg = format!(
        "{} mods · {enemy} lv {level}{} · {duration:.0} s · {runs} runs × {repeats} · seed {seed:#x}",
        mod_ids.len(),
        if steel_path { " SP" } else { "" }
    );
    println!("{cfg}
");

    let cfg_v0 = Cfg {
        mod_ids: &mod_ids, runs, duration, seed, repeats, enemy, level, steel_path, verbose,
        bodies, spacing, arcanes: &arcanes,
    };
    if ablate_mode {
        for (w, _) in &shapes {
            ablate(w, &cfg_v0);
        }
        return std::process::ExitCode::SUCCESS;
    }
    let cfg_v = cfg_v0;
    let measured: Vec<Shape> = shapes
        .iter()
        .map(|(w, note)| {
            if verbose && !note.is_empty() {
                println!("  {w} — {note}");
            }
            measure(w, &cfg_v)
        })
        .collect();

    if raw {
        for s in &measured {
            println!("RAW\t{}\t{:?}\t{:?}", s.weapon, s.milliseconds_per_run, s.ns_per_shot);
        }
        return std::process::ExitCode::SUCCESS;
    }

    // HOW FAST THE MACHINE IS RIGHT NOW, measured beside the suite rather than
    // assumed constant — see `reference_ns`.
    let reference = reference_ns();

    if save {
        match write_baseline(&cfg, &measured, reference) {
            Ok(()) => {
                // THE BINARY, NOT ONLY ITS NUMBERS. Copy failing is not fatal:
                // the numbers still compare, and the run says the cost column
                // fell back to the weaker method.
                let exe = std::env::current_exe().ok();
                let copied = exe
                    .as_ref()
                    .and_then(|e| std::fs::copy(e, BASELINE_EXE).ok())
                    .is_some();
                println!("baseline saved to {BASELINE} — edit the engine, then run again");
                if !copied {
                    println!("  ! the binary could not be kept, so a later cost delta is the");
                    println!("    across-session kind this machine cannot support");
                }
            }
            Err(e) => println!("could not save the baseline: {e}"),
        }
    }

    let (base_cfg, base_reference, base) = read_baseline();
    // A DIFFERENT FIGHT IS NOT A COMPARISON. Refused rather than silently
    // diffed, and it says what to do about it.
    let same_fight = base_cfg == cfg;
    if !base.is_empty() && !save && !same_fight {
        println!("  ! the baseline was taken under a different fight, so no delta is shown");
        println!("      baseline: {base_cfg}");
        println!("      now:      {cfg}");
        println!("    re-run with those settings, or `save` a new baseline.
");
    }
    let has_base = !base.is_empty() && !save && same_fight;
    // THE SAVED BINARY, MEASURED IN THIS SESSION AND AROUND OURS. `measured`
    // was taken between these two, so a drift that runs one way through the
    // session sits on both sides of the comparison and cancels. This is the
    // only method that survived the 2.4x — see `BASELINE_EXE`.
    let interleaved: Vec<(String, f64)> = if has_base && std::path::Path::new(BASELINE_EXE).exists()
    {
        let before = run_baseline_exe(&args);
        let after = run_baseline_exe(&args);
        before
            .iter()
            .filter_map(|(w, b)| {
                let a = after.iter().find(|(w2, _)| w2 == w)?.1;
                Some((w.clone(), (b + a) / 2.0))
            })
            .collect()
    } else {
        Vec::new()
    };

    // DID THE MACHINE HOLD STILL? Anything past a few per cent and the cost
    // column is comparing two machines, not two engines — so it is refused,
    // exactly as a different fight is. The answer column is unaffected and
    // still prints: a moved answer is a bug whatever the clock was doing.
    let machine_moved = has_base
        && interleaved.is_empty()
        && base_reference > 0.0
        && (reference / base_reference - 1.0).abs() > 0.03;
    if has_base && base_reference <= 0.0 {
        println!("  ! this baseline predates the machine check — `save` a new one.
");
    }
    if machine_moved {
        println!("  ! THE MACHINE MOVED {:+.0}% between the two measurements ({:.3} → {:.3} ns",
            (reference / base_reference - 1.0) * 100.0, base_reference, reference);
        println!("    an iteration), so no cost delta is shown: it would be the difference");
        println!("    between two machines. Measured here: a full build leaves this one 40%");
        println!("    faster for minutes, and the reference catches a tenth of that — enough");
        println!("    to KNOW, not enough to correct. `save` a fresh baseline in this session");
        println!("    and re-run, or compare the two binaries interleaved.
");
    }
    let has_cost_base = has_base && !machine_moved;
    let col = if has_cost_base { "vs base" } else { "noise" };
    // WHAT THE COLUMN IS. It prints `milliseconds_per_run` and said
    // "multishot/run", which is a different quantity entirely — a header that
    // names the wrong thing in the tool that decides whether a change is a
    // regression is the one place a label costs something.
    println!("{:<14} {:>9} {:>10} {col:>9}  answer", "shape", "ms/run", "ns/shot");

    let mut moved = 0usize;
    let (mut sum_now, mut sum_was) = (0.0f64, 0.0f64);
    for s in &measured {
        let prior = base.iter().find(|b| b.0 == s.weapon);
        // THE ANSWER FIRST, because it decides whether the cost column means
        // anything at all. Compared EXACTLY: both are means over the same runs
        // from the same seed, so a correct change reproduces them bit for bit
        // and a tolerance here would only hide the thing this is for.
        let answer = match prior.filter(|_| has_base) {
            None => "—".to_string(),
            Some(b) => {
                if b.3 == s.kill_progress && b.4 == s.damage {
                    "same".to_string()
                } else {
                    moved += 1;
                    // NAME THE ONE THAT MOVED, and print it round-trippably.
                    // Reporting "MOVED 0.185849125 → 0.185849125" because the
                    // OTHER number changed is a message that reads as a bug in
                    // the tool, and the reader stops trusting the column.
                    let (what, was, now) = if b.3 != s.kill_progress {
                        ("kill progress", b.3, s.kill_progress)
                    } else {
                        ("damage", b.4, s.damage)
                    };
                    format!("MOVED  {what} {was:?} → {now:?}")
                }
            }
        };
        let delta = match prior {
            Some(b) if has_cost_base => {
                sum_now += s.milliseconds_per_run;
                sum_was += interleaved
                    .iter()
                    .find(|(w, _)| *w == s.weapon)
                    .map_or(b.1, |(_, v)| *v);
                // THE INTERLEAVED READING FIRST, because it was taken in
                // this session; the saved number is the fallback and it is the
                // one the machine can defeat.
                let was = interleaved
                    .iter()
                    .find(|(w, _)| *w == s.weapon)
                    .map_or(b.1, |(_, v)| *v);
                let d = (s.milliseconds_per_run - was) / was;
                // A DELTA UNDER THE MACHINE'S OWN SPREAD IS NOT A RESULT, and
                // saying "−1.8%" for it invites a conclusion the measurement
                // cannot support.
                if d.abs() < s.spread.max(0.01) {
                    "  ~same".to_string()
                } else {
                    format!("{:>+7.1}%", d * 100.0)
                }
            }
            _ => format!("±{:.1}%", s.spread * 100.0),
        };
        println!(
            "{:<14} {:>9.3} {:>10.0} {:>9}  {}",
            s.weapon, s.milliseconds_per_run, s.ns_per_shot, delta, answer
        );
    }
    if verbose {
        println!();
        for s in &measured {
            println!(
                "  {:<14} shots {:>7.1}  procs {:>7.1}  burn ticks {:>7.1}  kill progress {:.9}",
                s.weapon, s.shots, s.procs, s.dot_ticks, s.kill_progress
            );
        }
    }

    println!();
    // COVERAGE, AND IT IS DERIVED RATHER THAN REMEMBERED.
    //
    // The answer column can only catch a change in something the suite
    // actually does. For as long as this tool existed the suite burned
    // NOTHING — every element in `DEFAULT_MODS` combines into Blast or
    // Corrosive — so a broken DoT tick would have been reported as "3 of 3
    // answers unchanged, 40% faster: ship it". That is the exact failure this
    // tool is for, arriving through the one door it was not watching.
    //
    // Adding a burning shape fixes it once; this fixes it for good, because
    // the next person to edit the mod list or the weapon list cannot silently
    // undo it. It runs on the SUITE only — asking one weapon named on the
    // command line to burn would be a false alarm, since plenty do not.
    if arg(&args, "weapon").is_none() && measured.iter().all(|s| s.dot_ticks == 0.0) {
        println!("  ! the suite ticked NO status DoT — the answer column is blind to every burn.");
        println!("    Every element in this build combines into Blast or Corrosive, so nothing");
        println!("    burns. Restore a shape with innate Slash, or a mono-element build.
");
        return std::process::ExitCode::FAILURE;
    }
    if moved > 0 {
        // NON-ZERO EXIT, so a script cannot ignore it and a person cannot
        // scroll past it. A faster engine that computes something else is the
        // one failure this tool exists to catch.
        println!(
            "{moved} of {} answers MOVED. This is not a speed-up — the engine now computes\n\
             something else. Find out what before reading the cost column.",
            measured.len()
        );
        return std::process::ExitCode::FAILURE;
    }
    if has_base && sum_was > 0.0 {
        let d = (sum_now - sum_was) / sum_was;
        println!(
            "every answer unchanged · suite total {:+.1}%{}",
            d * 100.0,
            if d.abs() < 0.02 { "  (inside the noise — not a result)" } else { "" }
        );
    } else if machine_moved {
        println!("every answer unchanged · no cost delta: the machine moved between the two");
    } else if !save {
        println!("no baseline yet — `cargo run --release --bin one_fight -- save` to make one");
    }
    std::process::ExitCode::SUCCESS
}
