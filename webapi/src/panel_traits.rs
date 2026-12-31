// SPDX-License-Identifier: AGPL-3.0-or-later
//! Structured weapon traits and attack-part mechanics for `/api/panel`.
//!
//! Every innate weapon passive, firing mechanic, and bespoke combat rule is
//! surfaced directly on the stats panel (`forms[*].traits` for form-scoped
//! traits and `parts[*].stats` for attack-part rules) with parameterized
//! localization templates so non-English locales render native phrasing.

use serde_json::{json, Map, Value};
use wfsim_engine::data::weapons::{ScopeSpec, WeaponSpec};
use wfsim_engine::model::{
    BlastKind, BuffGrant, ReloadReturnSpec, SignatureSpec, WeaponBase, WeaponBuffGrant,
};

fn display_number(x: f64) -> String {
    let s = format!("{x:.3}");
    let s = match s.split_once('.') {
        Some(_) => s.trim_end_matches('0').trim_end_matches('.'),
        None => s.as_str(),
    };
    if s == "-0" { "0".into() } else { s.to_string() }
}

fn signed_pct(x: f64) -> String {
    let v = x * 100.0;
    if v >= 0.0 {
        format!("+{}", display_number(v))
    } else {
        display_number(v)
    }
}

fn fill_english(tpl: &str, params: &Map<String, Value>) -> String {
    let mut out = tpl.to_string();
    for (k, v) in params {
        let rendered = render_english_param(v);
        out = out.replace(&format!("{{{k}}}"), &rendered);
    }
    out
}

fn render_english_param(v: &Value) -> String {
    if let Some(s) = v.as_str() {
        return s.to_string();
    }
    if let Some(obj) = v.as_object() {
        if let Some(dt) = obj.get("dt").and_then(Value::as_str) {
            return capitalize(dt);
        }
        if let Some(tr) = obj.get("tr").and_then(Value::as_str) {
            return tr.to_string();
        }
        if let Some(wfs) = obj.get("wf").and_then(Value::as_array) {
            return wfs
                .iter()
                .filter_map(Value::as_str)
                .map(|id| {
                    wfsim_engine::data::warframes::warframe(id)
                        .map(|w| w.name.clone())
                        .unwrap_or_else(|| pretty_id(id))
                })
                .collect::<Vec<_>>()
                .join(" / ");
        }
        if let Some(items) = obj.get("list").and_then(Value::as_array) {
            let sep = obj.get("sep").and_then(Value::as_str).unwrap_or(" · ");
            return items
                .iter()
                .map(render_english_param)
                .collect::<Vec<_>>()
                .join(sep);
        }
        if let Some(tpl) = obj.get("tpl").and_then(Value::as_str) {
            let empty = Map::new();
            let params = obj.get("params").and_then(Value::as_object).unwrap_or(&empty);
            return fill_english(tpl, params);
        }
    }
    v.to_string()
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

fn pretty_id(id: &str) -> String {
    id.split('_')
        .map(capitalize)
        .collect::<Vec<_>>()
        .join(" ")
}

struct TraitBuilder {
    key: &'static str,
    label: String,
    label_tpl: Option<&'static str>,
    label_params: Option<Map<String, Value>>,
    base_val: String,
    base_tpl: Option<&'static str>,
    base_params: Option<Map<String, Value>>,
    final_val: String,
    tpl: Option<&'static str>,
    params: Option<Map<String, Value>>,
    note: Option<String>,
    note_tpl: Option<&'static str>,
    note_params: Option<Map<String, Value>>,
    sources: Vec<Value>,
}

impl TraitBuilder {
    fn plain(key: &'static str, label: &'static str, final_val: &'static str) -> Self {
        Self {
            key,
            label: label.to_string(),
            label_tpl: None,
            label_params: None,
            base_val: "—".to_string(),
            base_tpl: None,
            base_params: None,
            final_val: final_val.to_string(),
            tpl: None,
            params: None,
            note: None,
            note_tpl: None,
            note_params: None,
            sources: Vec::new(),
        }
    }

    fn templated(key: &'static str, label: &'static str, tpl: &'static str, params: Value) -> Self {
        let map = params.as_object().cloned().unwrap_or_default();
        let final_val = fill_english(tpl, &map);
        Self {
            key,
            label: label.to_string(),
            label_tpl: None,
            label_params: None,
            base_val: "—".to_string(),
            base_tpl: None,
            base_params: None,
            final_val,
            tpl: Some(tpl),
            params: Some(map),
            note: None,
            note_tpl: None,
            note_params: None,
            sources: Vec::new(),
        }
    }

    fn with_label_tpl(mut self, tpl: &'static str, params: Value) -> Self {
        let map = params.as_object().cloned().unwrap_or_default();
        self.label = fill_english(tpl, &map);
        self.label_tpl = Some(tpl);
        self.label_params = Some(map);
        self
    }

    fn with_base_tpl(mut self, tpl: &'static str, params: Value) -> Self {
        let map = params.as_object().cloned().unwrap_or_default();
        self.base_val = fill_english(tpl, &map);
        self.base_tpl = Some(tpl);
        self.base_params = Some(map);
        self
    }

    fn with_note(mut self, note: &'static str) -> Self {
        self.note = Some(note.to_string());
        self
    }

    fn with_note_tpl(mut self, tpl: &'static str, params: Value) -> Self {
        let map = params.as_object().cloned().unwrap_or_default();
        self.note = Some(fill_english(tpl, &map));
        self.note_tpl = Some(tpl);
        self.note_params = Some(map);
        self
    }

    fn with_sources(mut self, sources: Vec<Value>) -> Self {
        self.sources = sources;
        self
    }

    fn into_json(self) -> Value {
        let mut obj = Map::new();
        obj.insert("key".into(), json!(self.key));
        obj.insert("label".into(), json!(self.label));
        if let (Some(lt), Some(lp)) = (self.label_tpl, self.label_params) {
            obj.insert("label_tpl".into(), json!(lt));
            obj.insert("label_params".into(), Value::Object(lp));
        }
        obj.insert("base".into(), json!(self.base_val));
        if let (Some(bt), Some(bp)) = (self.base_tpl, self.base_params) {
            obj.insert("base_tpl".into(), json!(bt));
            obj.insert("base_params".into(), Value::Object(bp));
        }
        obj.insert("final".into(), json!(self.final_val));
        if let (Some(t), Some(p)) = (self.tpl, self.params) {
            obj.insert("tpl".into(), json!(t));
            obj.insert("params".into(), Value::Object(p));
        }
        if let Some(n) = self.note {
            obj.insert("note".into(), json!(n));
        }
        if let (Some(nt), Some(np)) = (self.note_tpl, self.note_params) {
            obj.insert("note_tpl".into(), json!(nt));
            obj.insert("note_params".into(), Value::Object(np));
        }
        obj.insert("sources".into(), Value::Array(self.sources));
        Value::Object(obj)
    }
}

fn tpl_item(tpl: &'static str, params: Value) -> Value {
    json!({ "tpl": tpl, "params": params })
}

/// Attack-part mechanic rows belonging specifically to the `Radial explosion` part.
pub(crate) fn radial_part_mechanic_rows(spec: &WeaponSpec) -> Vec<Value> {
    let mut out = Vec::new();
    if spec.attack.radial.as_ref().map(|r| r.blast_kind) == Some(BlastKind::Terminal) {
        out.push(
            TraitBuilder::plain(
                "detonation",
                "Detonation",
                "Terminal (detonates where projectile stops)",
            )
            .with_note("Projectile takes Punch Through mods and detonates at its final stopping point.")
            .into_json(),
        );
    }
    if spec
        .bespoke
        .as_deref()
        .is_some_and(|b| b.radial_random_nonrepeating_primary_proc)
    {
        out.push(
            TraitBuilder::plain(
                "radial_forced_element",
                "Forced Elemental Status",
                "1 random primary element per blast (Heat / Cold / Electricity / Toxin)",
            )
            .with_note("Cycles without repeating the previous blast's forced primary element.")
            .into_json(),
        );
    }
    out
}

/// Form-scoped innate traits, triggered passives, and bespoke firing mechanics.
pub(crate) fn form_trait_rows(
    spec: &WeaponSpec,
    base: &WeaponBase,
    unmodded_base: &WeaponBase,
    evo_refs: &[&str],
    tenno_id: &str,
) -> Vec<Value> {
    let mut out = Vec::new();

    // 1. Named perks (`frenzy`, inline weapon perks).
    for p in &spec.perks {
        let r = p.resolve();
        out.push(perk_trait_row(r, base, unmodded_base, evo_refs));
    }

    // 2. Heavy status detonation & heavy-kill status duration (Harmony).
    if let Some(h) = spec.heavy_status.as_deref() {
        if h.detonate {
            out.push(
                TraitBuilder::plain(
                    "heavy_status_detonate",
                    "Heavy Status Detonation",
                    "Condenses remaining Slash / Heat / Toxin / Electricity / Gas DoT",
                )
                .with_note("Direct heavy hits settle remaining status damage immediately and clear those statuses.")
                .into_json(),
            );
        }
        if h.duration_bonus > 0.0 {
            out.push(
                TraitBuilder::templated(
                    "heavy_kill_status_duration",
                    "Heavy Kill Bonus",
                    "+{pct}% Status Duration ({dur} s)",
                    json!({
                        "pct": display_number(h.duration_bonus * 100.0),
                        "dur": display_number(h.duration_seconds),
                    }),
                )
                .into_json(),
            );
        }
    }

    // 3. Physical-mod potency & dominant physical wheel (Coda Motovore).
    if let Some(p) = spec.physical_mods.as_deref() {
        out.push(
            TraitBuilder::templated(
                "physical_mods_passive",
                "Physical Damage Mods",
                "{mult}× potency · Impact +{fr}% Speed / Puncture +{rng} m Range / Slash +{sc}% Status",
                json!({
                    "mult": display_number(p.multiplier),
                    "fr": display_number(p.impact.fire_rate_bonus * 100.0),
                    "rng": display_number(p.puncture.range_m),
                    "sc": display_number(p.slash.status_chance_bonus * 100.0),
                }),
            )
            .with_note("Dominant modded physical type selects the bonus; innate progenitor Impact does not.")
            .into_json(),
        );
    }

    // 4. Weak-point stacks (Knell / Knell Prime Death Knell).
    if let Some(w) = spec.weakpoint_stacks.as_deref() {
        let tpl = if w.infinite_ammo {
            "+{cd}× Final Crit Damage · +{sc}% Final Status / stack (up to {max}×, {dur} s) · Infinite Ammo"
        } else {
            "+{cd}× Final Crit Damage · +{sc}% Final Status / stack (up to {max}×, {dur} s)"
        };
        out.push(
            TraitBuilder::templated(
                "weakpoint_stacks",
                "Weak-Point Stacks",
                tpl,
                json!({
                    "cd": display_number(w.crit_multiplier),
                    "sc": display_number(w.status_chance * 100.0),
                    "max": w.max_stacks.to_string(),
                    "dur": display_number(w.duration_seconds),
                }),
            )
            .with_note("Stacks per pellet on weak-point hit.")
            .into_json(),
        );
    }

    // 5. Super-crit on status effect (Gotva Prime).
    if let Some(sc) = spec.super_crit_on_status.as_deref() {
        out.push(
            TraitBuilder::templated(
                "super_crit_on_status",
                "On Status Effect",
                "{chance}% chance → {cc}% Fixed Crit Chance (next hit)",
                json!({
                    "chance": display_number(sc.chance * 100.0),
                    "cc": display_number(sc.crit_chance * 100.0),
                }),
            )
            .with_note("Rolled per pellet; overrides other critical-chance bonuses on that hit.")
            .into_json(),
        );
    }

    // 6. Fixed body-part headshot multiplier (Arca Plasmor, Catchmoon, Fulmin Semi, Lex Incarnon, etc.).
    if let Some(m) = spec.headshot_multiplier {
        out.push(
            TraitBuilder::templated(
                "fixed_headshot_multiplier",
                "Weak-Point Multiplier",
                "{mult}× fixed (ignores enemy part multiplier & head-crit 2×)",
                json!({ "mult": display_number(m) }),
            )
            .with_note("Headshot-damage bonuses (e.g. Deadhead) still apply; weak-point damage mods (e.g. Acuity) do not.")
            .into_json(),
        );
    }

    // 7. Multiplicative innate headshot bonus (Cernos Prime).
    if spec.headshot_bonus_multiplicative {
        out.push(
            TraitBuilder::plain(
                "multiplicative_headshot_bonus",
                "Innate Headshot Bonus",
                "Multiplies the headshot-damage bracket independently",
            )
            .into_json(),
        );
    }

    // 8. Kill-streak ethereal second gun (Pyrana Prime).
    if let Some(k) = spec.kill_streak_summon.as_deref() {
        out.push(
            TraitBuilder::templated(
                "kill_streak_summon",
                "Ethereal Second Pistol",
                "{mag}× Magazine · {fr}× Fire Rate ({dur} s)",
                json!({
                    "mag": k.magazine_multiplier.to_string(),
                    "fr": k.fire_rate_multiplier.to_string(),
                    "dur": display_number(k.duration_seconds),
                }),
            )
            .with_note_tpl(
                "Triggered by {kills} kills within {win} s of each other (no refresh while active).",
                json!({
                    "kills": k.kills.to_string(),
                    "win": display_number(k.kill_window_seconds),
                }),
            )
            .into_json(),
        );
    }

    // 9. Sniper Shot Combo Counter.
    if let Some(c) = spec.sniper_combo.as_deref() {
        out.push(
            TraitBuilder::templated(
                "sniper_combo",
                "Shot Combo",
                "1.5× Damage at {min} hits (+0.5× per 3× count · {sec} s decay)",
                json!({
                    "min": c.min.to_string(),
                    "sec": display_number(c.seconds),
                }),
            )
            .with_note("Builds on scoped hits; decays by 1 on miss or timeout.")
            .into_json(),
        );
    }

    // 10. Scope zoom modes & aim bonuses.
    for level in &spec.scope {
        if let (Some(m), Some(profile)) = (level.magnification, level.attack) {
            let mut effects = Vec::new();
            if profile.damage_bonus != 0.0 {
                effects.push(tpl_item(
                    "{pct}% Damage",
                    json!({ "pct": signed_pct(profile.damage_bonus) }),
                ));
            }
            if profile.fire_rate_bonus != 0.0 {
                effects.push(tpl_item(
                    "{pct}% Fire Rate",
                    json!({ "pct": signed_pct(profile.fire_rate_bonus) }),
                ));
            }
            if profile.blast_radius_m > 0.0 {
                effects.push(tpl_item(
                    "{rad} m Blast Radius",
                    json!({ "rad": display_number(profile.blast_radius_m) }),
                ));
            }
            if profile.punch_through_m > 0.0 {
                effects.push(tpl_item(
                    "+{pt} m Punch Through",
                    json!({ "pt": display_number(profile.punch_through_m) }),
                ));
            }
            if profile.recoil_reduction != 0.0 {
                effects.push(tpl_item(
                    "{pct}% Recoil",
                    json!({ "pct": signed_pct(profile.recoil_reduction) }),
                ));
            }
            if !effects.is_empty() {
                out.push(
                    TraitBuilder::templated(
                        "zoom_profile",
                        "Zoom Profile",
                        "{effects}",
                        json!({ "effects": { "list": effects } }),
                    )
                    .with_label_tpl("{mag}× Zoom", json!({ "mag": display_number(m) }))
                    .into_json(),
                );
            }
        }
    }
    if let Some(top) = spec.scope.last().filter(|z| z.attack.is_none()) {
        let (kind, stat_label): (fn(&ScopeSpec) -> f64, &'static str) =
            if top.headshot_damage != 0.0 {
                (|z| z.headshot_damage, "Headshot Damage")
            } else if top.crit_multiplier != 0.0 {
                (|z| z.crit_multiplier, "Critical Damage")
            } else if top.crit_chance != 0.0 {
                (|z| z.crit_chance, "Crit Chance (base-relative)")
            } else {
                (|z| z.crit_chance_post_mod, "Flat Crit Chance")
            };
        match top.magnification {
            Some(m) if spec.scope.len() == 1 => {
                out.push(
                    TraitBuilder::templated(
                        "scope_bonus",
                        "Scope Bonus",
                        "+{pct}% {stat} ({mag}×)",
                        json!({
                            "pct": display_number(kind(top) * 100.0),
                            "stat": { "tr": stat_label },
                            "mag": display_number(m),
                        }),
                    )
                    .into_json(),
                );
            }
            Some(_) => {
                let tiers: Vec<Value> = spec
                    .scope
                    .iter()
                    .map(|z| {
                        tpl_item(
                            "+{pct}% ({mag}×)",
                            json!({
                                "pct": display_number(kind(z) * 100.0),
                                "mag": display_number(z.magnification.unwrap_or(0.0)),
                            }),
                        )
                    })
                    .collect();
                out.push(
                    TraitBuilder::templated(
                        "scope_bonus",
                        "Scope Bonus",
                        "{tiers} {stat}",
                        json!({
                            "tiers": { "list": tiers, "sep": " / " },
                            "stat": { "tr": stat_label },
                        }),
                    )
                    .into_json(),
                );
            }
            None => {
                out.push(
                    TraitBuilder::templated(
                        "aim_bonus",
                        "Aim Bonus",
                        "+{pct}% {stat}",
                        json!({
                            "pct": display_number(kind(top) * 100.0),
                            "stat": { "tr": stat_label },
                        }),
                    )
                    .into_json(),
                );
            }
        }
    }

    // 11. Sustained fire-rate spool-up or spool-down.
    if let Some(sp) = spec.attack.sustained_fire_rate.as_deref() {
        let (start, end, over_shots) = sp.display_span();
        if end < start {
            out.push(
                TraitBuilder::templated(
                    "fire_rate_decay",
                    "Fire Rate Decay",
                    "100% → {end}% over {shots} shots",
                    json!({
                        "end": display_number(end * 100.0),
                        "shots": display_number(over_shots),
                    }),
                )
                .with_note("Recovers when firing stops.")
                .into_json(),
            );
        } else {
            out.push(
                TraitBuilder::templated(
                    "fire_rate_spool",
                    "Fire Rate Spool",
                    "{start}% → 100% (full on shot #{shot})",
                    json!({
                        "start": display_number(start * 100.0),
                        "shot": (over_shots.ceil() as i64 + 1).to_string(),
                    }),
                )
                .with_note("Resets after reloading.")
                .into_json(),
            );
        }
    }

    // 12. Innate Condition Overload (Cedo / Cedo Prime).
    if spec.innate_co_per_type > 0.0 {
        out.push(
            TraitBuilder::templated(
                "innate_co",
                "Innate Condition Overload",
                "+{pct}% Base Damage / unique status on target",
                json!({ "pct": display_number(spec.innate_co_per_type * 100.0) }),
            )
            .into_json(),
        );
    }

    // 13. Empty-magazine reload speed & radial burst.
    if let Some(rs) = spec.reload_from_empty_speed.filter(|&v| v > 0.0) {
        out.push(
            TraitBuilder::templated(
                "empty_reload_speed",
                "Empty-Mag Reload",
                "+{pct}% Reload Speed from empty",
                json!({ "pct": display_number(rs * 100.0) }),
            )
            .into_json(),
        );
    }
    if spec.attack.empty_reload_radial.is_some() {
        out.push(
            TraitBuilder::plain(
                "empty_reload_burst",
                "Empty-Mag Burst",
                "Emits a radial burst around the wielder on reload from empty",
            )
            .into_json(),
        );
    }

    // 14. Bespoke weapon mechanics & passives.
    if let Some(b) = spec.bespoke.as_deref() {
        if let Some(ps) = b.pellet_spool {
            out.push(
                TraitBuilder::templated(
                    "pellet_spool",
                    "Pellet Spool",
                    "{init} → {max} pellets (spends ⌈pellets / {div}⌉ ammo/shot)",
                    json!({
                        "init": ps.initial_pellets.to_string(),
                        "max": ps.max_pellets.to_string(),
                        "div": ps.ammo_divisor.to_string(),
                    }),
                )
                .into_json(),
            );
        }
        if b.burst_empties_magazine {
            out.push(
                TraitBuilder::plain(
                    "burst_empties_magazine",
                    "Magazine Dump",
                    "Fires all remaining magazine rounds in one burst",
                )
                .into_json(),
            );
        }
        if b.shard_damage_cycle {
            out.push(
                TraitBuilder::plain(
                    "shard_damage_cycle",
                    "Damage Cycle",
                    "Sequential throws cycle pure Impact, Puncture, and Slash",
                )
                .into_json(),
            );
        }
        if let Some(pm) = b.peacemaker_ramp {
            out.push(
                TraitBuilder::templated(
                    "peacemaker_ramp",
                    "Focus Ring Ramp",
                    "+{pct}% Base Damage / shot (up to {max} shots)",
                    json!({
                        "pct": display_number(pm.bonus_per_shot * 100.0),
                        "max": pm.max_shots.to_string(),
                    }),
                )
                .into_json(),
            );
        }
        if let Some(m) = b.exalted_additive_damage_multiplier {
            out.push(
                TraitBuilder::templated(
                    "exalted_strength_scaling",
                    "Ability Strength Scaling",
                    "{mult}× × Ability Strength (additive base-damage bucket)",
                    json!({ "mult": display_number(m) }),
                )
                .into_json(),
            );
        }
        if let Some(pr) = b.perfect_reload {
            let tpl = if pr.forces_heat_proc {
                "Active reload at {win}% loads +{heat}% Heat with forced Heat status"
            } else {
                "Active reload at {win}% loads +{heat}% Heat rounds"
            };
            out.push(
                TraitBuilder::templated(
                    "perfect_reload",
                    "Perfect Reload",
                    tpl,
                    json!({
                        "win": display_number(pr.window_pct * 100.0),
                        "heat": display_number(pr.heat_damage_bonus * 100.0),
                    }),
                )
                .into_json(),
            );
        }
        if b.beacon_crit_chance_bonus > 0.0 {
            out.push(
                TraitBuilder::templated(
                    "tracer_beacon",
                    "Tracer Beacon",
                    "Homing rounds gain +{cc}% Flat Crit Chance on marked targets",
                    json!({ "cc": display_number(b.beacon_crit_chance_bonus * 100.0) }),
                )
                .into_json(),
            );
        }
        if b.radial_random_nonrepeating_primary_proc && spec.attack.radial.is_none() {
            out.push(
                TraitBuilder::plain(
                    "radial_forced_element",
                    "Forced Elemental Status",
                    "1 random primary element per blast (Heat / Cold / Electricity / Toxin)",
                )
                .into_json(),
            );
        }
        if b.deployed_fire_rate_bonus > 0.0 {
            out.push(
                TraitBuilder::templated(
                    "deployed_disc_bonus",
                    "Deployed Disc Bonus",
                    "+{pct}% Attack Speed while disc is deployed",
                    json!({ "pct": display_number(b.deployed_fire_rate_bonus * 100.0) }),
                )
                .into_json(),
            );
        }
        if b.innate_initial_combo > 0.0 {
            out.push(
                TraitBuilder::templated(
                    "innate_initial_combo",
                    "Innate Initial Combo",
                    "+{pts} Initial Combo",
                    json!({ "pts": display_number(b.innate_initial_combo) }),
                )
                .into_json(),
            );
        }
        if b.combo_max_multiplier > 0.0 || b.combo_points_per_tier > 0.0 {
            let max_m = if b.combo_max_multiplier > 0.0 {
                b.combo_max_multiplier
            } else {
                12.0
            };
            let step = if b.combo_points_per_tier > 0.0 {
                b.combo_points_per_tier
            } else {
                20.0
            };
            out.push(
                TraitBuilder::templated(
                    "combo_scaling",
                    "Combo Scaling",
                    "Up to {max}× ({step} points / tier)",
                    json!({
                        "max": display_number(max_m),
                        "step": display_number(step),
                    }),
                )
                .into_json(),
            );
        }
        if b.slash_duration_multiplier > 1.0 {
            out.push(
                TraitBuilder::templated(
                    "slash_duration",
                    "Slash Duration",
                    "{mult}× Slash status duration",
                    json!({ "mult": display_number(b.slash_duration_multiplier) }),
                )
                .into_json(),
            );
        }
        if b.sentient_damage_bonus > 0.0 {
            out.push(
                TraitBuilder::templated(
                    "sentient_bane",
                    "Sentient Bane",
                    "+{pct}% Faction Damage vs Sentients",
                    json!({ "pct": display_number(b.sentient_damage_bonus * 100.0) }),
                )
                .into_json(),
            );
        }
        if let Some(sh) = b.slam_hit_buff {
            let stat = match sh.grant {
                WeaponBuffGrant::CritChance => "Critical Chance",
                WeaponBuffGrant::StatusChance => "Status Chance",
                _ => "Damage",
            };
            out.push(
                TraitBuilder::templated(
                    "slam_hit_buff",
                    "On Slam Hit",
                    "+{pct}% {stat} / enemy hit (up to {max}×, {dur} s)",
                    json!({
                        "pct": display_number(sh.per_stack * 100.0),
                        "stat": { "tr": stat },
                        "max": sh.max_stacks.to_string(),
                        "dur": display_number(sh.duration_seconds),
                    }),
                )
                .into_json(),
            );
        }
        if let Some(cth) = b.combo_tier_heat {
            out.push(
                TraitBuilder::templated(
                    "combo_tier_heat",
                    "Combo-Tier Heat",
                    "+{pct}% Heat / combo tier gained (up to {max}×, {dur} s)",
                    json!({
                        "pct": display_number(cth.heat_per_stack * 100.0),
                        "max": cth.max_stacks.to_string(),
                        "dur": display_number(cth.duration_seconds),
                    }),
                )
                .into_json(),
            );
        }
        if let Some(tb) = b.toxin_death_burst {
            out.push(
                TraitBuilder::templated(
                    "toxin_death_burst",
                    "Toxin Death Burst",
                    "{chance}% / Toxin stack on death ({win} s) → {dmg} Toxin in {rad} m",
                    json!({
                        "chance": display_number(tb.chance_per_toxin_stack * 100.0),
                        "win": display_number(tb.mark_window_seconds),
                        "dmg": display_number(tb.damage),
                        "rad": display_number(tb.radius_m),
                    }),
                )
                .into_json(),
            );
        }
        if let Some(gp) = b.glaive_pods {
            out.push(
                TraitBuilder::templated(
                    "glaive_pods",
                    "Viral Pods",
                    "{chance}% on hit / {cnt} pods on detonation → {dmg} Viral in {rad} m ({sc}% Status)",
                    json!({
                        "chance": display_number(gp.on_hit_chance * 100.0),
                        "cnt": gp.on_detonate_count.to_string(),
                        "dmg": display_number(gp.damage),
                        "rad": display_number(gp.radius_m),
                        "sc": display_number(gp.status_chance * 100.0),
                    }),
                )
                .into_json(),
            );
        }
        if let Some(fa) = b.free_ammo_on_headshots {
            out.push(
                TraitBuilder::templated(
                    "headshot_free_ammo",
                    "Headshot Free Ammo",
                    "Headshot kill or {hits} headshots in {win} s → {dur} s Infinite Ammo",
                    json!({
                        "hits": fa.hits.to_string(),
                        "win": display_number(fa.within_seconds),
                        "dur": display_number(fa.duration_seconds),
                    }),
                )
                .into_json(),
            );
        }
        if let Some(fa) = b.free_ammo_on_hit {
            out.push(
                TraitBuilder::templated(
                    "chamber_cascade",
                    "Chamber Cascade",
                    "{chance}% chance on hit → {dur} s Infinite Ammo",
                    json!({
                        "chance": display_number(fa.chance * 100.0),
                        "dur": display_number(fa.duration_seconds),
                    }),
                )
                .into_json(),
            );
        }
        if let Some(od) = b.overdrive_on_weakpoint_kill {
            let tpl = if od.can_reproc {
                "Weak-point kill → +{fr}% Fire Rate & Infinite Ammo ({dur} s)"
            } else {
                "Weak-point kill → +{fr}% Fire Rate & Infinite Ammo ({dur} s, no refresh)"
            };
            out.push(
                TraitBuilder::templated(
                    "overdrive",
                    "Overdrive",
                    tpl,
                    json!({
                        "fr": display_number(od.fire_rate_bonus * 100.0),
                        "dur": display_number(od.duration_seconds),
                    }),
                )
                .into_json(),
            );
        }
        if let Some(rr) = b.reload_return {
            match rr {
                ReloadReturnSpec::ReturningBlades {
                    forced_crit_chance,
                    buff_hits_required,
                    reload_speed_bonus,
                    buff_duration_seconds,
                    ..
                } => {
                    out.push(
                        TraitBuilder::templated(
                            "returning_blades",
                            "Returning Blades",
                            "Recalls blades at {cc}% Crit Chance · {hits}+ hits grant +{rs}% Reload Speed ({dur} s)",
                            json!({
                                "cc": display_number(forced_crit_chance * 100.0),
                                "hits": buff_hits_required.to_string(),
                                "rs": display_number(reload_speed_bonus * 100.0),
                                "dur": display_number(buff_duration_seconds),
                            }),
                        )
                        .into_json(),
                    );
                }
                ReloadReturnSpec::EmbeddedBlast {
                    max_embedded,
                    blast_damage,
                    radius_m,
                    ..
                } => {
                    out.push(
                        TraitBuilder::templated(
                            "embedded_blast",
                            "Reload Detonation",
                            "Reloading detonates up to {max} embedded rounds for {dmg} Blast in {rad} m",
                            json!({
                                "max": max_embedded.to_string(),
                                "dmg": display_number(blast_damage),
                                "rad": display_number(radius_m),
                            }),
                        )
                        .into_json(),
                    );
                }
            }
        }
        if b.aimed_headshot_crit_chance_bonus > 0.0 || b.hip_ammo_efficiency_bonus > 0.0 {
            out.push(
                TraitBuilder::templated(
                    "biotic_rounds",
                    "Biotic Rounds",
                    "Aiming: +{cc}% Weak-Point Crit Chance · Hip-fire: +{ae}% Ammo Efficiency",
                    json!({
                        "cc": display_number(b.aimed_headshot_crit_chance_bonus * 100.0),
                        "ae": display_number(b.hip_ammo_efficiency_bonus * 100.0),
                    }),
                )
                .into_json(),
            );
        }
        if let Some(ss) = b.super_status_on_crit {
            out.push(
                TraitBuilder::templated(
                    "super_status_on_crit",
                    "On Critical Hit",
                    "{chance}% chance → {sc}% Fixed Status Chance (next hit)",
                    json!({
                        "chance": display_number(ss.chance * 100.0),
                        "sc": display_number(ss.status_chance * 100.0),
                    }),
                )
                .into_json(),
            );
        }
        if let Some(sp) = b.spore_on_kill {
            out.push(
                TraitBuilder::templated(
                    "spore_on_kill",
                    "Spore Spread",
                    "Spreads to {cnt} enemies within {rng} m ({dur} s) · Cold status + {mult}× damage",
                    json!({
                        "cnt": sp.targets.to_string(),
                        "rng": display_number(sp.range_m),
                        "dur": display_number(sp.duration_seconds),
                        "mult": display_number(sp.damage_multiplier),
                    }),
                )
                .into_json(),
            );
        }
        if let Some(sf) = b.status_frenzy {
            out.push(
                TraitBuilder::templated(
                    "status_frenzy",
                    "Status Frenzy",
                    "On Status Effect → {as_mult}× Attack Speed · +{sc}% Flat Status · +{tox}% Toxin ({dur} s)",
                    json!({
                        "as_mult": display_number(sf.attack_speed_multiplier),
                        "sc": display_number(sf.flat_status_chance * 100.0),
                        "tox": display_number(sf.toxin_damage_bonus * 100.0),
                        "dur": display_number(sf.duration_seconds),
                    }),
                )
                .into_json(),
            );
        }
        if let Some(v) = b.vendetta {
            out.push(
                TraitBuilder::templated(
                    "vendetta",
                    "Vendetta",
                    "{kills} kills empower next {hits} hits: +{ft} Follow Through · +{sc}% Flat Status",
                    json!({
                        "kills": v.kills_required.to_string(),
                        "hits": v.enhanced_attacks.to_string(),
                        "ft": display_number(v.follow_through_bonus),
                        "sc": display_number(v.flat_status_chance * 100.0),
                    }),
                )
                .into_json(),
            );
        }
        if b.flat_crit_chance_per_status_type > 0.0 {
            out.push(
                TraitBuilder::templated(
                    "status_crit_scaling",
                    "Status Crit Scaling",
                    "+{cc}% Flat Crit Chance / unique status on target",
                    json!({ "cc": display_number(b.flat_crit_chance_per_status_type * 100.0) }),
                )
                .into_json(),
            );
        }
        if b.extra_tau_on_status_chance > 0.0 {
            out.push(
                TraitBuilder::templated(
                    "extra_tau_status",
                    "Tau Status Proc",
                    "{chance}% chance on status hit to also inflict Tau",
                    json!({ "chance": display_number(b.extra_tau_on_status_chance * 100.0) }),
                )
                .into_json(),
            );
        }
        if let Some(hk) = b.heavy_kill_speed {
            out.push(
                TraitBuilder::templated(
                    "heavy_kill_speed",
                    "Heavy Kill Speed",
                    "+{fr}% Attack Speed ({base} s + {per} s / combo tier spent)",
                    json!({
                        "fr": display_number(hk.fire_rate_bonus * 100.0),
                        "base": display_number(hk.base_duration_seconds),
                        "per": display_number(hk.duration_per_combo_tier_seconds),
                    }),
                )
                .into_json(),
            );
        }
        if let Some(sc) = b.slam_capacitor {
            out.push(
                TraitBuilder::templated(
                    "slam_capacitor",
                    "Slam Capacitor",
                    "Non-slam kills store up to {max} charges: +{dmg}% Damage & +{rad} m Radius / charge",
                    json!({
                        "max": sc.max_stacks.to_string(),
                        "dmg": display_number(sc.damage_bonus_per_stack * 100.0),
                        "rad": display_number(sc.radius_per_stack_m),
                    }),
                )
                .into_json(),
            );
        }
        if let Some(dr) = &b.dice_roll {
            out.push(
                TraitBuilder::templated(
                    "dice_roll",
                    "Hit Roll Buff",
                    "Every {hits} melee hits rolls 1 of 6 buffs (Crit, Status, Status Dmg, Range, Speed, or all 5)",
                    json!({ "hits": dr.hits_per_roll.to_string() }),
                )
                .into_json(),
            );
        }
        if let Some(sc) = b.scoped_combo {
            let mut row = TraitBuilder::templated(
                "scoped_combo",
                "Shot Combo",
                "Starts at {min} scoped hits ({sec} s window)",
                json!({
                    "min": sc.min.to_string(),
                    "sec": display_number(sc.duration_seconds),
                }),
            );
            if sc.resets_completely {
                row = row.with_note("Resets completely on timeout or miss.");
            }
            out.push(row.into_json());
        }
        if b.sprint_reload_speed_bonus > 0.0 {
            out.push(
                TraitBuilder::templated(
                    "sprint_reload",
                    "Sprint Reload",
                    "+{pct}% Reload Speed while sprinting",
                    json!({ "pct": display_number(b.sprint_reload_speed_bonus * 100.0) }),
                )
                .into_json(),
            );
        }
        if b.clip_explosion_bonus_per_round > 0.0 {
            out.push(
                TraitBuilder::templated(
                    "clip_explosion_bonus",
                    "Magazine Payload",
                    "+{pct}% Blast Damage / round remaining in magazine",
                    json!({ "pct": display_number(b.clip_explosion_bonus_per_round * 100.0) }),
                )
                .into_json(),
            );
        }
        if b.magazine_fraction_damage {
            out.push(
                TraitBuilder::plain(
                    "magazine_fraction_damage",
                    "Magazine Payload",
                    "Scales damage proportionally with remaining magazine fraction",
                )
                .into_json(),
            );
        }
        if b.gas_on_direct_kill {
            out.push(
                TraitBuilder::plain(
                    "gas_on_direct_kill",
                    "On Direct Kill",
                    "Spawns a lingering Gas cloud at the slain target",
                )
                .into_json(),
            );
        }
        if let Some(syn) = b.innate_syndicate.as_deref() {
            let syn_name = capitalize(syn);
            out.push(
                TraitBuilder::templated(
                    "innate_syndicate",
                    "Syndicate Radial Effect",
                    "Innate {syndicate} radial burst",
                    json!({ "syndicate": { "tr": syn_name } }),
                )
                .into_json(),
            );
        }
        if let Some(ss) = &b.soul_swarm {
            let cap = ss.cap_for(tenno_id);
            out.push(
                TraitBuilder::templated(
                    "soul_swarm",
                    "Soul Swarm",
                    "Kills store up to {cap} soul projectiles released on slide attack",
                    json!({ "cap": cap.to_string() }),
                )
                .into_json(),
            );
        }
        if let Some(sp) = b.stormpath {
            out.push(
                TraitBuilder::templated(
                    "stormpath",
                    "Stormpath",
                    "Slide attacks pull and lift enemies within {rad} m ({cd} s cooldown)",
                    json!({
                        "rad": display_number(sp.radius_m),
                        "cd": display_number(sp.cooldown_seconds),
                    }),
                )
                .into_json(),
            );
        }
        for sb in &b.stacking_buffs {
            if let Some(st) = sb.to_stacking_buff() {
                if matches!(st.grant, BuffGrant::MeleeRange | BuffGrant::PunchThrough) {
                    let sign = if st.per_stack >= 0.0 { "+" } else { "" };
                    out.push(
                        TraitBuilder::templated(
                            st.id,
                            "Weapon Passive",
                            "{val} m {stat} / stack (up to {max}×, {dur} s)",
                            json!({
                                "val": format!("{sign}{}", display_number(st.per_stack)),
                                "stat": { "tr": st.grant.label() },
                                "max": st.max_stacks.to_string(),
                                "dur": display_number(st.duration),
                            }),
                        )
                        .with_label_tpl(
                            "Passive ({trig})",
                            json!({ "trig": { "tr": st.trigger.label() } }),
                        )
                        .into_json(),
                    );
                } else {
                    out.push(
                        TraitBuilder::templated(
                            st.id,
                            "Weapon Passive",
                            "{pct}% {stat} / stack (up to {max}×, {dur} s)",
                            json!({
                                "pct": signed_pct(st.per_stack),
                                "stat": { "tr": st.grant.label() },
                                "max": st.max_stacks.to_string(),
                                "dur": display_number(st.duration),
                            }),
                        )
                        .with_label_tpl(
                            "Passive ({trig})",
                            json!({ "trig": { "tr": st.trigger.label() } }),
                        )
                        .into_json(),
                    );
                }
            }
        }
        if let Some(sig) = &b.signature {
            out.push(signature_trait_row(sig, tenno_id));
        }
    }

    out
}

fn perk_trait_row(
    perk: &wfsim_engine::data::weapons::PerkSpec,
    base: &WeaponBase,
    unmodded_base: &WeaponBase,
    evo_refs: &[&str],
) -> Value {
    let label = perk
        .name
        .clone()
        .unwrap_or_else(|| pretty_id(&perk.id));
    let build_grants = |wb: &WeaponBase| -> Vec<Value> {
        let mut items = Vec::new();
        if let Some(g) = &perk.grants {
            if let Some(fr) = g.fire_rate_multiplier.filter(|&v| (v - 1.0).abs() > 1e-9) {
                items.push(tpl_item(
                    "{mult}× Fire Rate",
                    json!({ "mult": display_number(fr) }),
                ));
            }
            if let Some(inj) = &g.injected_element {
                let live_total: f64 = wb
                    .injected_elements
                    .iter()
                    .map(|(_, amt)| *amt)
                    .sum();
                let amt = if live_total > 0.0 { live_total } else { inj.amount };
                items.push(tpl_item(
                    "+{pct}% {elem}",
                    json!({
                        "pct": display_number(amt * 100.0),
                        "elem": { "dt": inj.element },
                    }),
                ));
            }
            if g.infinite_ammo {
                items.push(json!({ "tr": "Infinite Ammo" }));
            }
            if let Some(rec) = g.recoil.filter(|&v| v.abs() > 1e-9) {
                items.push(tpl_item(
                    "{pct}% Recoil",
                    json!({ "pct": signed_pct(rec) }),
                ));
            }
        }
        items
    };
    let base_grants = build_grants(unmodded_base);
    let final_grants = build_grants(base);
    let dur = perk.duration_seconds.unwrap_or(0.0);
    let (tpl, final_params, base_params) = if dur > 0.0 {
        (
            "{grants} ({dur} s)",
            json!({ "grants": { "list": final_grants }, "dur": display_number(dur) }),
            json!({ "grants": { "list": base_grants }, "dur": display_number(dur) }),
        )
    } else {
        (
            "{grants}",
            json!({ "grants": { "list": final_grants } }),
            json!({ "grants": { "list": base_grants } }),
        )
    };

    let mut sources = Vec::new();
    if base.injected_elements.len() > unmodded_base.injected_elements.len() {
        let base_len = unmodded_base.injected_elements.len();
        for eid in evo_refs {
            if let Some(evo) = wfsim_engine::data::evolutions::get(eid) {
                let single = WeaponBase::from_data(base.weapon_id, true, &[eid]);
                for &(_, amt) in single.injected_elements.iter().skip(base_len) {
                    sources.push(json!({
                        "mod": evo.name,
                        "value": format!("+{}%", display_number(amt * 100.0)),
                    }));
                }
            }
        }
    }

    let label_static: &'static str = if label == "Frenzy" { "Frenzy" } else { "Weapon Passive" };
    let mut row = TraitBuilder::templated("perk_frenzy", label_static, tpl, final_params)
        .with_sources(sources);
    if label != "Frenzy" {
        row.label = label;
    }
    if base.injected_elements != unmodded_base.injected_elements {
        row = row.with_base_tpl(tpl, base_params);
    }
    if perk.id == "frenzy" {
        let elem = perk
            .grants
            .as_ref()
            .and_then(|g| g.injected_element.as_ref())
            .map_or("toxin", |i| i.element.as_str());
        row = row.with_note_tpl(
            "On Headshot (refreshes) · Fire Rate multiplies independently; {elem} combines at end of mod order.",
            json!({ "elem": { "dt": elem } }),
        );
    }
    row.into_json()
}

fn signature_trait_row(sig: &SignatureSpec, tenno_id: &str) -> Value {
    let mut grants = Vec::new();
    if let Some(s) = sig.mode_switch_seconds {
        grants.push(tpl_item(
            "{sec} s Mode Switch",
            json!({ "sec": display_number(s) }),
        ));
    }
    if sig.projectile_speed_bonus != 0.0 {
        grants.push(tpl_item(
            "{pct}% Projectile Speed",
            json!({ "pct": signed_pct(sig.projectile_speed_bonus) }),
        ));
    }
    if sig.heavy_windup_speed_bonus != 0.0 {
        grants.push(tpl_item(
            "{pct}% Heavy Wind-Up Speed",
            json!({ "pct": signed_pct(sig.heavy_windup_speed_bonus) }),
        ));
    }
    if sig.heavy_attack_efficiency_bonus != 0.0 {
        grants.push(tpl_item(
            "{pct}% Heavy Attack Efficiency",
            json!({ "pct": signed_pct(sig.heavy_attack_efficiency_bonus) }),
        ));
    }
    if sig.flat_base_status_chance != 0.0 {
        grants.push(tpl_item(
            "{pct}% Base Status Chance",
            json!({ "pct": signed_pct(sig.flat_base_status_chance) }),
        ));
    }
    if sig.slam_radial_damage_bonus != 0.0 {
        grants.push(tpl_item(
            "{pct}% Slam Radial Damage",
            json!({ "pct": signed_pct(sig.slam_radial_damage_bonus) }),
        ));
    }
    if sig.flat_base_magazine != 0.0 {
        let sign = if sig.flat_base_magazine >= 0.0 { "+" } else { "" };
        grants.push(tpl_item(
            "{val} Base Magazine",
            json!({ "val": format!("{sign}{}", display_number(sig.flat_base_magazine)) }),
        ));
    }
    if sig.flat_ammo_max != 0.0 {
        let sign = if sig.flat_ammo_max >= 0.0 { "+" } else { "" };
        grants.push(tpl_item(
            "{val} Max Ammo",
            json!({ "val": format!("{sign}{}", display_number(sig.flat_ammo_max)) }),
        ));
    }
    if sig.ammo_max_bonus != 0.0 {
        grants.push(tpl_item(
            "{pct}% Max Ammo",
            json!({ "pct": signed_pct(sig.ammo_max_bonus) }),
        ));
    }
    if sig.reload_speed_bonus != 0.0 {
        grants.push(tpl_item(
            "{pct}% Reload Speed",
            json!({ "pct": signed_pct(sig.reload_speed_bonus) }),
        ));
    }
    if sig.sprint_reload_speed_bonus != 0.0 {
        grants.push(tpl_item(
            "{pct}% Sprint Reload Speed",
            json!({ "pct": signed_pct(sig.sprint_reload_speed_bonus) }),
        ));
    }
    if sig.multishot_bonus != 0.0 {
        grants.push(tpl_item(
            "{pct}% Multishot",
            json!({ "pct": signed_pct(sig.multishot_bonus) }),
        ));
    }
    if sig.punch_through_m != 0.0 {
        let sign = if sig.punch_through_m >= 0.0 { "+" } else { "" };
        grants.push(tpl_item(
            "{pt} m Punch Through",
            json!({ "pt": format!("{sign}{}", display_number(sig.punch_through_m)) }),
        ));
    }
    if sig.combo_duration_seconds != 0.0 {
        let sign = if sig.combo_duration_seconds >= 0.0 { "+" } else { "" };
        grants.push(tpl_item(
            "{sec} s Combo Duration",
            json!({ "sec": format!("{sign}{}", display_number(sig.combo_duration_seconds)) }),
        ));
    }
    if sig.extra_combo_point_chance != 0.0 {
        grants.push(tpl_item(
            "{pct}% Extra Combo Chance",
            json!({ "pct": signed_pct(sig.extra_combo_point_chance) }),
        ));
    }
    if sig.headshot_instant_reload_chance != 0.0 {
        grants.push(tpl_item(
            "{pct}% Headshot Instant Reload",
            json!({ "pct": display_number(sig.headshot_instant_reload_chance * 100.0) }),
        ));
    }
    if sig.opening_sleep_seconds > 0.0 {
        grants.push(tpl_item(
            "{sec} s Sleep on First Hit",
            json!({ "sec": display_number(sig.opening_sleep_seconds) }),
        ));
    }
    if sig.inkblot_seconds > 0.0 {
        grants.push(tpl_item(
            "{sec} s Inkblot Duration",
            json!({ "sec": display_number(sig.inkblot_seconds) }),
        ));
    }

    let mut row = if grants.is_empty() {
        TraitBuilder::templated(
            "signature",
            "Signature Bonus",
            "{frames}",
            json!({ "frames": { "wf": sig.warframes } }),
        )
    } else {
        TraitBuilder::templated(
            "signature",
            "Signature Bonus",
            "{grants}",
            json!({ "grants": { "list": grants } }),
        )
        .with_label_tpl(
            "Signature ({frames})",
            json!({ "frames": { "wf": sig.warframes } }),
        )
    };
    if sig.matches(tenno_id) {
        row = row.with_note("Active on current Warframe.");
    }
    row.into_json()
}

#[cfg(test)]
mod tests {
    use serde_json::Value;
    use std::collections::BTreeSet;

    fn is_passthrough_tpl(s: &str) -> bool {
        s.starts_with('{')
            && s.ends_with('}')
            && !s[1..s.len() - 1].contains(['{', '}'])
    }

    fn insert_key(keys: &mut BTreeSet<String>, s: &str) {
        if !is_passthrough_tpl(s) {
            keys.insert(s.to_string());
        }
    }

    fn collect_param_keys(v: &Value, keys: &mut BTreeSet<String>) {
        match v {
            Value::Object(obj) => {
                if let Some(tr) = obj.get("tr").and_then(Value::as_str) {
                    insert_key(keys, tr);
                }
                if let Some(tpl) = obj.get("tpl").and_then(Value::as_str) {
                    insert_key(keys, tpl);
                }
                for (k, child) in obj {
                    if k != "tr" && k != "tpl" && k != "dt" && k != "wf" && k != "sep" {
                        collect_param_keys(child, keys);
                    }
                }
            }
            Value::Array(arr) => {
                for item in arr {
                    collect_param_keys(item, keys);
                }
            }
            _ => {}
        }
    }

    fn collect_row_keys(row: &Value, keys: &mut BTreeSet<String>) {
        if let Some(lt) = row.get("label_tpl").and_then(Value::as_str) {
            insert_key(keys, lt);
            if let Some(lp) = row.get("label_params") {
                collect_param_keys(lp, keys);
            }
        } else if let Some(l) = row.get("label").and_then(Value::as_str) {
            insert_key(keys, l);
        }
        if let Some(t) = row.get("tpl").and_then(Value::as_str) {
            insert_key(keys, t);
            if let Some(p) = row.get("params") {
                collect_param_keys(p, keys);
            }
        } else if let Some(f) = row.get("final").and_then(Value::as_str) {
            insert_key(keys, f);
        }
        if let Some(nt) = row.get("note_tpl").and_then(Value::as_str) {
            insert_key(keys, nt);
            if let Some(np) = row.get("note_params") {
                collect_param_keys(np, keys);
            }
        } else if let Some(n) = row.get("note").and_then(Value::as_str) {
            insert_key(keys, n);
        }
    }

    #[test]
    fn every_emitted_weapon_trait_and_part_mechanic_is_translated() {
        let mut keys = BTreeSet::new();
        keys.insert("Weapon Traits".to_string());
        keys.insert("Active on current Warframe.".to_string());
        for spec in wfsim_engine::data::weapons::all() {
            let base = wfsim_engine::model::WeaponBase::from_data(&spec.id, true, &[]);
            for row in super::form_trait_rows(spec, &base, &base, &[], "volt_prime") {
                collect_row_keys(&row, &mut keys);
            }
            for row in super::radial_part_mechanic_rows(spec) {
                collect_row_keys(&row, &mut keys);
            }
        }
        let mut missing = Vec::new();
        for (code, locale) in wfsim_engine::data::i18n::locales() {
            for k in &keys {
                if !locale.ui.contains_key(k) {
                    missing.push(format!("i18n/{code}: \"{k}\""));
                }
            }
        }
        assert!(
            missing.is_empty(),
            "untranslated weapon trait strings ({}):\n{}",
            missing.len(),
            missing.join("\n")
        );
    }
}
