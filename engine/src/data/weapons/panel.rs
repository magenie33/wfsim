use super::*;

/// Build the RAW (no evolutions, no mods) [`WeaponBase`] panel for a weapon
/// entry. `frenzy_active` folds passive-granted element injections in
/// (resolved from the transform group's base entry, where passives live).
/// THE SPEC A BUILD ACTUALLY FIRES, with a KITGUN's assembly composed into it.
///
/// Everything that is not modular comes back untouched. A modular weapon with
/// no assembly named is composed with its DEFAULT assembly.
///
/// WHY IT REWRITES THE SPEC RATHER THAN THE PANEL: `base_panel` derives a
/// great deal from `s.attack` on the way past — the cone, the falloff, the CO
/// class, the punch-through budget, the radial's crit and status defaults — so
/// a panel patched afterwards would have to re-derive every one, and the ones
/// nobody remembered would keep the preview's answer. Composing one layer
/// earlier means nothing downstream has to learn what a Kitgun is.
///
/// `None` when the assembly names parts that do not compose — a grip from the
/// other slot, a loader that does not exist. A Kitgun that is not assembled has
/// no numbers, and inventing some would be worse than saying so.
pub fn spec_assembled<'a>(
    s: &'a WeaponSpec,
    a: Option<&super::assembly::Assembly>,
) -> Option<std::borrow::Cow<'a, WeaponSpec>> {
    if s.zaw.is_some() {
        let owned;
        let a = match a {
            Some(a) => a,
            None => { owned = super::assembly::default_for(s)?; &owned }
        };
        let super::assembly::Assembly::Zaw(parts) = a else { return None; };
        return super::zaws::compose(s, parts).map(std::borrow::Cow::Owned);
    }
    let Some(chamber_id) = s.kitgun.as_deref() else {
        return Some(std::borrow::Cow::Borrowed(s));
    };
    // A MODULAR WEAPON IS NEVER FIRED AS ITS PREVIEW. The `base` row is the
    // module's no-grip preview and is a stat line no player can reproduce, so
    // a caller that names no assembly gets the DEFAULT one rather than that —
    // which means no path anywhere can produce a preview-based panel by
    // forgetting to pass parts. Six call sites in `webapi` build a base for a
    // request and every one of them would otherwise have had to remember;
    // a shared helper is not enough when the DECISION around it is the thing
    // that goes missing (AGENTS.md, `parse_fight`).
    let owned;
    let a = match a {
        Some(a) => a,
        None => {
            owned = super::assembly::default_for(s)?;
            &owned
        }
    };
    let super::assembly::Assembly::Kitgun(a) = a else { return None; };
    let built = crate::data::weapons::kitguns::assemble(a)?;
    // THE ASSEMBLY MUST BE THIS ENTRY'S. The grip picks the slot and the slot
    // picks the chamber record, so a secondary grip on the primary entry
    // composes a real weapon that is the WRONG one — which is exactly the kind
    // of mismatch that reads as a working build.
    if built.chamber_record_id != chamber_id {
        return None;
    }

    let mut out = s.clone();
    let chamber = a.chamber_record()?;
    if let Some(rule) = &chamber.seeker {
        let preview = chamber.damage.get("base")?.values().sum::<f64>();
        let total = chamber.damage.get(&a.grip)?.values().sum::<f64>();
        // Q95 GetTotalDamage and ApplyModularModifiers. Only hitscan includes
        // the grip inside the scaled amount. Both add the rounded delta flat.
        let grip = if rule.direct.is_some() {
            (rule.grip_delta.get(&a.grip)? + 0.5).floor()
        } else { total - preview };
        let direct = rule.direct.unwrap_or(preview);
        let amount = if rule.include_grip { (direct + grip).max(0.) } else { direct };
        out.seeker = Some(crate::model::SeekerBase {
            scaled: rule.multiplier * amount * chamber.multishot,
            grip, head: rule.head,
        });
    }
    // THE FORM DECIDES WHICH EXPLOSION. A Tombfinger primary explodes
    // differently on a quick shot and on a full charge, and this entry is one
    // of the two; the chamber keys its blasts by the same form ids.
    let blast = built.blasts.get(&s.form);
    if built.blasts.is_empty() != out.attack.radial.is_none() {
        // A chamber that explodes on an entry with no `radial:` (or the other
        // way round) is a roster entry and a parts file that disagree about
        // what the weapon IS, and neither one can be the answer.
        return None;
    }

    // THE DIRECT HIT IS WHAT THE EXPLOSION LEAVES — the whole shot where the
    // explosion is ADDED beside it, and short of it by the carve where it is
    // taken out of it. One field either way, so the two shapes need no branch.
    out.attack.damage = match blast {
        Some(b) => b.direct.clone(),
        None => built.damage.clone(),
    };
    if let (Some(r), Some(b)) = (out.attack.radial.as_mut(), blast) {
        r.damage = b.damage.clone();
        r.radius_m = b.radius_m;
        r.falloff_start_m = Some(0.0);
        r.falloff_reduction = Some(1.0 - b.falloff_to);
        r.falloff_exponent = b.falloff_exponent;
    }

    // BuildHitInfo clamps the unmodified packet before damage upgrades.
    if let Some(minimum) = built.falloff.and_then(|f| f.minimum_damage) {
        let f = out.attack.falloff.as_mut()?;
        let keep = (minimum / out.attack.damage.values().sum::<f64>()).min(1.0);
        f.reduction = 1.0 - keep;
        f.points = vec![crate::model::FalloffPoint {
            distance_m: f.start_m + (f.end_m - f.start_m) * f.reduction,
            damage_multiplier: 1.0 - f.reduction,
        }];
    }
    out.attack.fire_rate = built.fire_rate;
    // A CHARGE ONLY WHERE THE CHAMBER HAS ONE, and it is the GRIP's — the one
    // trigger in the roster whose charge belongs to a part rather than to the
    // weapon.
    if built.charge_seconds.is_some() && s.attack.trigger == "charge" {
        out.attack.charge_seconds = built.charge_seconds;
    }
    out.attack.crit_chance = built.crit_chance;
    out.attack.crit_multiplier = built.crit_multiplier;
    out.attack.status_chance = built.status_chance;
    out.attack.multishot = built.multishot;
    out.attack.ammo_cost = built.ammo_cost;
    // ONLY WHERE THE MODULE STATES A DEPTH. Catchmoon's page states infinite
    // body punch through and its module states none; a zero composed over the
    // entry would erase the page's number with the module's silence.
    if let Some(p) = built.punch_through_m {
        out.attack.punch_through_m = p;
    }
    // THE GRIP'S REACH, where the chamber publishes one. A beam carries its
    // reach in `beam:` (the radius and the chain read it too); anything else on
    // the attack.
    if let Some(r) = built.range_m {
        match out.attack.beam.as_mut() {
            Some(b) => b.range_m = r,
            None => out.attack.range_m = Some(RangeSpec::Metres(r)),
        }
    }
    out.attack.spread = Some(SpreadSpec {
        min_deg: built.spread.min_deg,
        max_deg: built.spread.max_deg,
        sampling: None,
    });
    out.recharge_per_second = built.recharge_per_second;
    out.magazine = Some(built.magazine);
    out.reload_seconds = Some(built.reload_seconds);
    out.ammo_max = Some(built.ammo_max);
    out.ammo_pickup = Some(built.ammo_pickup);
    out.innate_recoil = built.recoil;
    // THE DISPOSITION IS THE ENTRY'S, not the assembly's: restating it from the
    // parts would be the same number written twice.
    Some(std::borrow::Cow::Owned(out))
}

/// ONE HEAVY ATTACK'S SWING, seconds at 1.0x attack speed: the animation the
/// weapon's own HEAVY form plays after each charge, its script's delays over the
/// heavies in it (a row with a charge opens one). Zero where the group has no
/// heavy form — a weapon whose heavy is not a swing.
pub fn heavy_swing_seconds(s: &WeaponSpec) -> f64 {
    let Some(heavy) = s.group_entries().find(|e| e.form_kind() == crate::model::FormKind::Heavy)
    else {
        return 0.0;
    };
    let script = &heavy.attack.combo_script;
    let charges = script.iter().filter(|h| {
        if h.event_timing.is_some() { h.ends_input() } else { h.windup_seconds > 0.0 }
    }).count();
    if charges == 0 {
        return 0.0;
    }
    script.iter().map(|h| h.delay_seconds).sum::<f64>() / charges as f64
}

pub fn base_panel(id: &str, frenzy_active: bool) -> WeaponBase {
    base_panel_assembled(id, frenzy_active, None)
}

/// [`base_panel`], for a MODULAR weapon whose numbers are its assembly's.
///
/// Panics on an assembly that does not compose, the way this function already
/// panics on an unknown weapon id: both are a caller handing over a weapon that
/// does not exist, and a panel invented for one is a build nobody can reproduce.
pub fn base_panel_assembled(
    id: &str,
    frenzy_active: bool,
    assembly: Option<&super::assembly::Assembly>,
) -> WeaponBase {
    let raw = spec(id).unwrap_or_else(|| panic!("unknown weapon id: {id}"));
    let composed = spec_assembled(raw, assembly).unwrap_or_else(|| {
        panic!("weapon {id}: the assembly {assembly:?} does not compose into it")
    });
    panel_for_spec(&composed, raw, frenzy_active, assembly, false)
}

fn panel_for_spec(
    s: &WeaponSpec,
    metadata: &'static WeaponSpec,
    frenzy_active: bool,
    assembly: Option<&super::assembly::Assembly>,
    is_profile: bool,
) -> WeaponBase {
    // Assemblies and attack profiles change attacks; catalog metadata stays
    // borrowed. Pool views are keyed only by this finite catalog's ids.
    static MOD_POOLS: crate::data::Memo<[&'static str]> = crate::data::Memo::new();
    let id = s.id.as_str();

    let vector = super::attack::projectile_damage(&s.attack.damage);

    let injected_elements = if frenzy_active {
        s.perks
            .iter()
            .filter_map(|p| p.resolve().grants.as_ref())
            .filter_map(|g| g.injected_element.as_ref())
            .map(|inj| (damage_type(&inj.element), inj.amount))
            .collect()
    } else {
        Vec::new()
    };

    // EVERY spelling is named, and anything else is a LOAD ERROR.
    //
    // A `_ => Independent` arm swallows both a typo and an omission: a
    // misspelled `co_behavior` silently becomes Independent — the wiki's
    // "Multiplying", the EXCEPTION class — on a weapon the CO catalog does not
    // list at all, and the correct spelling works only by falling through to
    // the same arm.
    //
    // The default it implied is also backwards. The catalog "lists only
    // discrepant attacks. Anything not listed should be assumed to be Additive"
    // (docs/MECHANICS.md §Condition Overload), so the class an unlisted weapon
    // takes is ADDITIVE — there is no defensible default that is the exception.
    // Hence: state it, or fail.
    let co_behavior = match s.co_behavior.as_deref().and_then(CoBehavior::from_id) {
        Some(b) => b,
        None => panic!(
            "weapon {}: co_behavior must be additive_with_base_damage / independent / inert, got {:?}.              The wiki CO catalog lists only DISCREPANT attacks — a weapon it does not list is              additive_with_base_damage, never independent.",
            s.id, s.co_behavior
        ),
    };

    // An Incarnon form's rounds are charge-backed; the locked-gauge
    // pseudo-reload supplies the sim's magazine/reload reduction.
    let (magazine_size, base_reload) = match &s.pseudo_reload {
        Some(pr) => {
            let gauge = s.gauge_form.as_ref().expect("pseudo_reload requires gauge_form");
            (pr.magazine, gauge.transmute_in_seconds + gauge.transmute_out_seconds)
        }
        // A WEAPON WITH NO MAGAZINE IS NOT ASKED FOR ONE.
        //
        // `no_magazine` is a flag an entry can carry while stating a magazine
        // anyway (the Grimoire's 1); melee is the family where the field is not
        // merely unused but has no value to state: a swing spends
        // nothing and there is no reload to time. Requiring the number would
        // mean writing a fiction into the data — which is the one thing
        // data/README.md forbids — so the requirement reads the declaration.
        //
        // The loop tops the magazine up silently on such an entry, so the value
        // is only ever the size of a batch it never runs out of; 1 is the
        // smallest honest one.
        None if s.attack.no_magazine => (s.magazine.unwrap_or(1.0), s.reload_seconds.unwrap_or(0.0)),
        None => (
            s.magazine.unwrap_or_else(|| panic!("{id}: magazine missing")),
            s.reload_seconds.unwrap_or_else(|| panic!("{id}: reload_seconds missing")),
        ),
    };

    // A BY-ROUND RELOAD, resolved into (start, per shell, end).
    //
    // Where the weapon's page states the three parts, they are used. Where it
    // does not, the per-shell time is DERIVED from the published total and the
    // base magazine with the fixed parts at zero: that reproduces the
    // published number exactly at a full magazine and scales correctly with
    // capacity, which is the behaviour that was missing. It understates a
    // PARTIAL reload by the fixed part, and this sim reloads from empty.
    //
    // A pseudo-reload (an Incarnon form's charge pool) is never by-round: it
    // is not a magazine, it is a resource that runs out.
    let by_round_reload = (s.reload_style.as_deref() == Some("by_round")
        && s.pseudo_reload.is_none())
        .then(|| {
            let start = s.reload_start_seconds.unwrap_or(0.0);
            let end = s.reload_end_seconds.unwrap_or(0.0);
            let per = s.reload_per_shell_seconds.unwrap_or_else(|| {
                ((base_reload - start - end) / magazine_size.max(1.0)).max(0.0)
            });
            (start, per, end)
        });

    let gauge_form = s.gauge_form.as_ref().map(|inc| GaugeForm {
        single_shot: inc.single_shot,
        max_charges: inc.gauge.max_rounds,
        charge_on: match inc.gauge.charge_on.as_str() {
            "weakpoint_hits" => ChargeOn::WeakpointHits,
            "direct_hits" => ChargeOn::DirectHits,
            "hits_and_weakpoints" => ChargeOn::HitsAndWeakpoints,
            "kills" => ChargeOn::Kills,
            other => panic!("{id}: unknown gauge charge_on: {other}"),
        },
        charges_to_fill: inc.gauge.charges_to_fill,
        transmute_in: inc.transmute_in_seconds,
        transmute_out: inc.transmute_out_seconds,
        charge_rate: 0.0, // raised by evolutions (Incarnon Efficiency)
    });

    // The radial (AoE) attack part, when the weapon data declares one — and the
    // weapon's own SLAM, which is the same shape and a different attack: three
    // of Crushing Ruin's four combos end on one, and it is the only thing a
    // light combo has that reaches past the weapon's own reach.
    let a_radial = |r: &RadialSpec| {
        assert!(r.delay_seconds.is_finite() && r.delay_seconds >= 0.0, "radial delay must be finite and non-negative");
        assert!(r.delay_max_seconds.is_none_or(|max| max.is_finite() && max >= r.delay_seconds as f32),
            "radial delay endpoints must be ordered");
        let mut v = DamageVector::new();
        for (t, val) in &r.damage {
            v.add(damage_type(t), *val);
        }
        RadialBase {
            delay_seconds: r.delay_seconds,
            delay_max_seconds: r.delay_max_seconds,
            falloff_exponent: r.falloff_exponent,
            base_vector: v,
            blast_kind: r.blast_kind,
            // Each stat falls back to the direct part's when unstated.
            base_crit_chance: r.crit_chance.unwrap_or(s.attack.crit_chance),
            base_crit_damage: r.crit_multiplier.unwrap_or(s.attack.crit_multiplier),
            base_status_chance: r.status_chance.unwrap_or(s.attack.status_chance),
            radius_m: r.radius_m,
            takes_blast_radius_mods: r.takes_blast_radius_mods,
            takes_melee_range_mods: r.takes_melee_range_mods,
            falloff_start_m: r.falloff_start_m.unwrap_or(0.0),
            falloff_reduction: r.falloff_reduction.unwrap_or(0.0),
            forced_procs: crate::rules::damage::ForcedProcs::from_names(
                r.forced_procs.iter().map(String::as_str),
            ),
            co_from_direct_hit: r.co_from_direct_hit,
            co_direct_target_only: r.co_direct_target_only,
            takes_condition_overload: r.takes_condition_overload || r.co_from_direct_hit,
            takes_multishot: r.takes_multishot,
            on_direct_hit: r.on_direct_hit,
            combo_scales: r.combo_scales,
            takes_melee_damage_mods: r.takes_melee_damage_mods,
            extra_hit_reads: r.extra_hit_reads.map(|x| x.0),
            // AN EXPLOSION STARTS WITH ITS OWN BASE as the CO base, and stays
            // there — see `WeaponBase::add_flat_base_damage`, where the radial's
            // never grows.
            co_base: if r.co_from_direct_hit { vector.total() } else { v.total() },
        }
    };
    let radial = s.attack.radial.as_deref().map(&a_radial);
    let sticky_radial = s.attack.sticky_radial.as_deref().map(&a_radial);
    // THE WEAPON'S SLAM IS WRITTEN ONCE, on its default entry, and every form
    // reads it from there: a form states its `attack:` whole and `inherits:`
    // fills top-level keys only, so a stance slam in any other mode fired
    // nothing. A form that states its own still wins.
    let slam = s
        .attack
        .slam
        .as_deref()
        .or_else(|| {
            s.group_default().and_then(|e| e.attack.slam.as_deref())
        })
        .map(&a_radial);
    let secondary_slam = s
        .attack
        .secondary_slam
        .as_deref()
        .or_else(|| {
            s.group_default().and_then(|e| e.attack.secondary_slam.as_deref())
        })
        .map(&a_radial);
    let heavy_radial = s
        .attack
        .heavy_radial
        .as_deref()
        .or_else(|| {
            s.group_default().and_then(|e| e.attack.heavy_radial.as_deref())
        })
        .map(&a_radial);
    // THE BLOB'S EXPLOSION is one stack's, and a pile is a count of them —
    // multishot buys stacks, never a second explosion.
    let blob = s.attack.blob.as_ref().map(|b| crate::model::BlobBase {
        explosion_direct_events: b.explosion_direct_events,
        hit: a_radial(&RadialSpec {
            damage: s.attack.damage.clone(),
            radius_m: b.embed_radius_m,
            falloff_reduction: Some(b.embed_falloff_reduction),
            takes_multishot: false,
            ..b.explosion.clone()
        }),
        flat_base_damage: 0.0,
        cap: b.cap,
        lifespan_seconds: b.lifespan_seconds,
        explosion: a_radial(&RadialSpec { takes_multishot: false, ..b.explosion.clone() }),
        radius_at_cap_m: b.radius_at_cap_m,
    });
    // THE EMBEDDED ORB, both parts through the same builder. One orb per landed
    // projectile, so neither part takes multishot again.
    let empty_embed_radial = || RadialSpec {
        co_from_direct_hit: false,
        co_direct_target_only: false,
        delay_max_seconds: None,
        falloff_exponent: None,
        delay_seconds: 0.0,
        damage: BTreeMap::new(),
        radius_m: 0.0,
        blast_kind: BlastKind::default(),
        extra_hit_reads: None,
        takes_blast_radius_mods: false,
        takes_melee_range_mods: false,
        crit_chance: None,
        crit_multiplier: None,
        status_chance: None,
        falloff_start_m: None,
        falloff_reduction: None,
        forced_procs: Vec::new(),
        takes_condition_overload: false,
        takes_multishot: false,
        on_direct_hit: true,
        combo_scales: false,
        takes_melee_damage_mods: false,
    };
    let embed = s.attack.embed.as_ref().map(|e| crate::model::EmbedBase {
        hit: a_radial(&match &e.hit {
            Some(h) => RadialSpec { takes_multishot: false, ..h.clone() },
            None => empty_embed_radial(),
        }),
        body_every_seconds: e.body_every_seconds,
        body_more_hits: e.body_more_hits,
        hover_seconds: e.hover_seconds,
        head_only: e.head_only,
        hit_takes_co: e.hit_takes_co,
        head_after_seconds: e.head_after_seconds,
        head_explosion_hits: e.head_explosion_hits,
        head_explosion_uses_head_bracket: e.head_explosion_uses_head_bracket,
        detonate_on_host_death: e.detonate_on_host_death,
        explosion: a_radial(&match &e.explosion {
            Some(ex) => RadialSpec { takes_multishot: false, ..ex.clone() },
            None => empty_embed_radial(),
        }),
        spores: e.spores.as_ref().map(|sp| crate::model::EmbedSporeBase {
            count: sp.count,
            flight_seconds: sp.flight_seconds,
            compounds_crit: sp.compounds_crit,
            blast: a_radial(&RadialSpec { takes_multishot: false, ..sp.blast.clone() }),
        }),
    });

    // THE BOMBLETS, both halves through the same builder — see `ClusterSpec`.
    // The CONTACT hit is a radial of one BODY RADIUS: the smallest sphere that
    // means "the body this bomblet touched and nobody else", since `falloff_at`
    // is exclusive at the edge and a zero would reach nobody at all.
    let cluster = s.attack.cluster.as_ref().map(|c| {
        let contact = a_radial(&RadialSpec {
            co_from_direct_hit: false,
            co_direct_target_only: false,
            delay_max_seconds: None,
            falloff_exponent: None,
            delay_seconds: 0.0,
            damage: c.damage.clone(),
            radius_m: crate::rules::space::BODY_RADIUS_M,
            blast_kind: BlastKind::default(),
            extra_hit_reads: None,
            // A CONTACT HIT HAS NO RADIUS TO GROW. Firestorm pays on the
            // bomblet's explosion below and on nothing else here.
            takes_blast_radius_mods: false,
            takes_melee_range_mods: false,
            crit_chance: c.crit_chance,
            crit_multiplier: c.crit_multiplier,
            status_chance: c.status_chance,
            falloff_start_m: None,
            falloff_reduction: None,
            forced_procs: c.forced_procs.clone(),
            takes_condition_overload: false,
            takes_multishot: false,
            on_direct_hit: true,
            combo_scales: true,
            takes_melee_damage_mods: true,
        });
        crate::model::ClusterBase {
            count: c.count,
            contact,
            // MULTISHOT DOES NOT RAISE THE COUNT, and two pages say so in
            // words: *"each main projectile will always produce 6 cluster
            // bombs"* (Zarr) and *"the number of bomblets generated per rocket
            // will always be 3"* (Kulstar). The module's `Multishot` on a
            // cluster attack IS that per-parent count, not a mod interaction —
            // so both halves read `false` and the count comes from `count:`.
            blast: a_radial(&RadialSpec {
                takes_multishot: false,
                takes_condition_overload: false,
                ..c.radial.clone()
            }),
            contact_co_behavior: c.contact_co_behavior.as_deref().map(|beh| {
                CoBehavior::from_id(beh).unwrap_or_else(|| panic!("weapon {}: contact_co_behavior {beh:?}", s.id))
            }),
            contact_co_base_fraction: c.contact_co_base_fraction,
        }
    });

    // THE RELOAD GRENADES, both halves through the same builder as a bomblet's.
    // Multishot raises neither: the wiki lists it as a bug that "Multishot does
    // not affect the reload grenade", and the throw's count is the weapon's.
    let a_throw = |t: &crate::data::weapons::GrenadeThrowSpec| crate::model::GrenadeThrowBase {
        contact: a_radial(&RadialSpec {
            co_from_direct_hit: false,
            co_direct_target_only: false,
            delay_max_seconds: None,
            falloff_exponent: None,
            delay_seconds: 0.0,
            damage: t.damage.clone(),
            radius_m: crate::rules::space::BODY_RADIUS_M,
            blast_kind: BlastKind::default(),
            extra_hit_reads: None,
            takes_blast_radius_mods: false,
            takes_melee_range_mods: false,
            crit_chance: t.crit_chance,
            crit_multiplier: t.crit_multiplier,
            status_chance: t.status_chance,
            falloff_start_m: None,
            falloff_reduction: None,
            forced_procs: Vec::new(),
            takes_condition_overload: false,
            takes_multishot: false,
            on_direct_hit: true,
            combo_scales: true,
            takes_melee_damage_mods: true,
        }),
        blast: a_radial(&RadialSpec { takes_multishot: false, ..t.radial.clone() }),
    };
    let reload_grenade = s.attack.reload_grenade.as_ref().map(|g| Box::new(crate::model::ReloadGrenadeBase {
        count: g.count,
        fan_deg: g.fan_deg,
        from_empty_release_share: g.from_empty_release_share,
        partial_release_share: g.partial_release_share,
        speed_mps: g.speed_mps,
        gravity_multiplier: g.gravity_multiplier,
        from_empty: a_throw(&g.from_empty),
        partial: a_throw(&g.partial),
        contact_co: g.contact_co_behavior.as_deref().map(|id| {
            CoBehavior::from_id(id).unwrap_or_else(|| panic!("weapon {}: contact_co_behavior {id:?}", s.id))
        }),
    }));

    // THE SPECTRAL DAGGER, both halves through the bomblet's builder. Its
    // strike is a DIRECT hit — Condition Overload reaches it and not the
    // explosion (W`Okina_Incarnon_Genesis`) — and multishot raises neither:
    // a kill makes one dagger.
    let spectral_dagger = s.attack.spectral_dagger.as_ref().map(|g| crate::model::SpectralDaggerBase {
        strike: a_radial(&RadialSpec {
            co_from_direct_hit: false,
            co_direct_target_only: false,
            delay_max_seconds: None,
            falloff_exponent: None,
            delay_seconds: 0.0,
            damage: g.damage.clone(),
            radius_m: crate::rules::space::BODY_RADIUS_M,
            blast_kind: BlastKind::default(),
            extra_hit_reads: None,
            takes_blast_radius_mods: false,
            takes_melee_range_mods: false,
            crit_chance: None,
            crit_multiplier: None,
            status_chance: None,
            falloff_start_m: None,
            falloff_reduction: None,
            forced_procs: Vec::new(),
            takes_condition_overload: true,
            takes_multishot: false,
            on_direct_hit: true,
            combo_scales: true,
            takes_melee_damage_mods: true,
        }),
        blast: a_radial(&RadialSpec { takes_multishot: false, takes_condition_overload: false, ..g.blast.clone() }),
        speed_mps: g.speed_mps,
    });

    // The lingering FIELD (Torid's Toxin cloud). Each stat falls back to the
    // direct part's when unstated, same rule as the radial.
    let lingering = s.attack.lingering.as_ref().map(|f| {
        let mut v = DamageVector::new();
        for (t, val) in &f.damage {
            v.add(damage_type(t), *val);
        }
        LingeringBase {
            co_from_parent: f.co_from_parent,
            melee_scaling: f.melee_scaling,
            base_vector: v,
            base_crit_chance: f.crit_chance.unwrap_or(s.attack.crit_chance),
            base_crit_damage: f.crit_multiplier.unwrap_or(s.attack.crit_multiplier),
            base_status_chance: f.status_chance.unwrap_or(s.attack.status_chance),
            tick_rate: f.tick_rate,
            duration_seconds: f.duration_seconds,
            first_tick_delay_seconds: f.first_tick_delay_seconds,
            forced_procs: crate::rules::damage::ForcedProcs::from_types(
                f.forced_procs.iter().map(|t| damage_type(t)),
            ),
            radius_m: f.radius_m,
            falloff_start_m: f.falloff_start_m.unwrap_or(0.0),
            falloff_reduction: f.falloff_reduction.unwrap_or(0.0),
            takes_condition_overload: f.takes_condition_overload,
            elemental_mods_apply: f.elemental_mods_apply,
            can_crit: f.can_crit,
            status_mods_apply: f.status_mods_apply,
            takes_compression: f.takes_compression,
            stacking: match f.stacking.as_str() {
                "stack" => FieldStacking::Stack,
                "refresh" => FieldStacking::Refresh,
                other => panic!("{id}: unknown lingering stacking: {other}"),
            },
        }
    });

    let accuracy = super::accuracy::profile(id);
    let recoil_runtime = super::recoil::profile(id);
    let ballistics = super::ballistics::profile(id)
        .filter(|b| s.attack.shot_type == Some(super::ShotType::Projectile) || b.infinite_puncture_depth);
    let mut base = WeaponBase {
        seeker: s.seeker,
        weapon_id: metadata.id.as_str(),
        group_id: metadata.transform_group.as_deref().unwrap_or(metadata.id.as_str()),
        additional_projectile: None,
        weakness_bonus: s.weakness_bonus.or_else(|| s.transforms_from.as_deref()
            .and_then(spec).and_then(|base| base.weakness_bonus)),
        tennokai_can_convert: s.group_entries().find(|e| e.form_kind() == crate::model::FormKind::Heavy)
            .map_or(s.attack.tennokai_can_convert, |e| e.attack.tennokai_can_convert),
        heavy_damage_mods_apply: s.attack.heavy_damage_mods_apply,
        combo_damage_applies: s.attack.combo_damage_applies,
        wait_for_lingering: s.attack.wait_for_lingering,
        damage_loss_per_body: s.attack.damage_loss_per_body,
        melee_damage_mods_apply: s.attack.melee_damage_mods_apply,
        universal_damage_mods_apply: s.attack.universal_damage_mods_apply,
        evolution_damage_mods_apply: s.attack.evolution_damage_mods_apply,
        // FILLED IN BY THE EVOLUTIONS, and by nothing else: a melee Incarnon is
        // a Genesis tier rather than a weapon stat.
        melee_incarnon: None,
        class: metadata.class.as_str(),
        slot: metadata.rules_slot(),
        // Filled in by `apply_valence`; zero until then, and zero forever on a
        // weapon that never came out of a Lich.
        valence_bonus: 0.0,
        exalted: s.exalted,
        summoned_by: metadata.summoned_by.as_deref(),
        // Zero until an evolution's flat add writes into it
        // (`add_flat_base_damage`), which is the only thing that does.
        unswung_base: 0.0,
        recharge_per_second: s.recharge_per_second,
        echo_multiplier: s.echo_multiplier,
        mod_pools: MOD_POOLS.get_or(&metadata.id, || Box::leak(
            metadata.mod_pools.iter().map(String::as_str).collect::<Vec<_>>().into_boxed_slice(),
        )),
        form: FormKind::parse(&s.form),
        alt_fire_toggles: s.alt_fire_toggles,
        indirect: [
            (crate::model::IndirectStat::AmmoConversion, s.innate_ammo_conversion),
            (crate::model::IndirectStat::HolsteredReload, s.holstered_reload_fraction),
            (crate::model::IndirectStat::Recoil, s.innate_recoil),
        ]
        .into_iter()
        .filter(|(_, amount)| *amount != 0.0)
        .collect(),
        recoil_runtime,
        base_vector: vector,
        extra_hit_reads: s.attack.extra_hit_reads.as_deref().map(|x| x.0),
        base_crit_chance: s.attack.crit_chance,
        base_crit_damage: s.attack.crit_multiplier,
        base_status_chance: s.attack.status_chance,
        base_fire_rate: s.attack.fire_rate,
        refire: s.attack.refire,
        headshot_bonus_multiplicative: s.headshot_bonus_multiplicative,
        // Straight through: what a shot COSTS is a weapon constant, and no mod
        // in the roster changes it (ammo EFFICIENCY is its own, separate term).
        ammo_cost: s.attack.ammo_cost,
        charge_ammo_per_second: s.attack.charge_ammo_per_second,
        // Wiki Bow / Fire Rate: nocking belongs to every arrow, including
        // Incarnon arrows. The charge pool's pseudo-reload is a transformation.
        bow_cycle: (s.class == "bow").then(|| {
            let source = if s.gauge_form.as_ref().is_some_and(|g| !g.single_shot) {
                s.transforms_from.as_deref().and_then(spec).expect("an Incarnon bow's base form")
            } else { s };
            crate::model::BowCycle {
                nock_seconds: source.reload_seconds.expect("a bow states its nocking time"),
                uses_reserve: s.gauge_form.as_ref().is_none_or(|g| g.single_shot),
            }
        }),
        sustained_fire_rate: s.attack.sustained_fire_rate.as_deref().copied(),
        // A BOW paces on draw + nock, every form of it (wiki Fire Rate's
        // bow-specific formula — see `AttackSpec::charge_seconds`), so a bow
        // states the draw even when it is 0.0 and anything else must not.
        // Silence here would mean falling back to the `1 / fire_rate` cadence,
        // which for a bow is the one reading the wiki rules out.
        post_charge_hold_seconds: s.attack.post_charge_hold_seconds,
        held_charge_blast: None,
        charge_seconds: match (s.class.as_str(), s.attack.charge_seconds) {
            ("bow", Some(c)) => {
                // A zero draw makes the nock the whole cycle, which only reads
                // as a cadence while the magazine is the one nocked arrow.
                assert!(
                    c > 0.0 || s.magazine == Some(1.0),
                    "{id}: a 0.0 draw paces on the reload, so the magazine must be 1"
                );
                Some(c)
            }
            ("bow", None) => panic!("{id}: a bow's cadence is draw + nock — state charge_seconds"),
            // Every OTHER charge weapon uses the wiki's general formula,
            // which is a different sentence: "Effective Fire Rate =
            // 1 / (Modded Charge Time + 1 / Modded Fire Rate)". The listed
            // rate is not the whole cycle there — it is what happens AFTER
            // the charge completes — so the two are added, and the guard
            // guard routes this case rather than refusing it (Larkspur
            // Prime's alt-fire: 0.5 s draw + 1/2.0 s = 1.0 s per shot).
            (_, Some(c)) => {
                assert!(c > 0.0, "{id}: a 0.0 charge outside a bow is just a fire rate");
                Some(c)
            }
            (_, None) => None,
        },
        // WHICH of the wiki's two charge formulas paces this weapon. A bow's
        // draw IS its cycle; everything else pays the draw and then the
        // listed rate's interval. Carried as a fact about the weapon rather
        // than re-derived from the class in the sim, which has no business
        // knowing what a bow is.
        burst: s.attack.burst.as_deref().copied(),
        charge_cadence: s.attack.charge_cadence.unwrap_or(if s.class == "bow" {
            ChargeCadence::DrawOnly
        } else {
            ChargeCadence::DrawThenRate
        }),
        // Does a FIRE-RATE bonus shorten the draw as well as the interval?
        //
        // The wiki's general charge formula says yes — "Charge Time = Base
        // Charge Time / (1 + Mod Bonus)". An ARCH-GUN is the exception: its fire rate governs only the interval between shots,
        // and the draw answers to a stat of its own. The mod cards are the
        // visible half of that split — Shell Rush is "+50% Charge Rate" where
        // Automatic Trigger is "+X% Fire Rate", and Archgun Ace grants
        // "Fire/Charge Rate", naming two things a single card would not.
        //
        // CHARGE-rate bonuses shorten the draw on every weapon; this flag is
        // only about fire rate. Kept beside `charge_cadence` because it is the
        // same kind of fact — how a weapon's draw and its rate compose — and
        // the sim has no business knowing what an Arch-Gun is.
        fire_rate_shortens_draw: s.class != "archgun",
        // "(x2 for Bows)" — the clause every fire-rate mod card carries
        // (Shred, Primed Shred, Speed Trigger, Vile Acceleration, Vigilante
        // Fervor, and the two DRAWBACK mods Critical Delay / Vile Precision,
        // so it doubles a penalty just as literally). It is keyed on the
        // weapon CLASS, not on a per-weapon flag: the cards say "for Bows",
        // and the wiki's rank tables carry a whole "Fire Rate (Bows)" column
        // at exactly twice the rifle one.
        //
        // A CROSSBOW IS A BOW FOR THIS ONE RULE. DE files it as its own class
        // and the Attica's and the Zhuge's pages both say, word for word,
        // "Counts as a bow in regards to fire rate mods, doubling the fire rate
        // bonus" — so the match is a SET rather than an equality, and the rest
        // of what `class == "bow"` decides (the draw-only charge cadence) stays
        // the bows' alone, since a crossbow does not charge.
        independent_procs: independent_procs_for(s),
        fire_rate_mod_multiplier: match s.class.as_str() {
            "bow" | "crossbow" => 2.0,
            _ => 1.0,
        },
        base_multishot: s.attack.multishot,
        takes_multishot: s.attack.takes_multishot,
        has_central_beam: s.attack.has_central_beam,
        evo_base_multishot: 0.0,
        magazine_size,
        // The reserve the sim may spend, and the two facts about it. HAVING
        // one is `ammo_max` — derived, because a weapon that states a reserve
        // has a reserve and there is nothing to declare twice. Being able to
        // REFILL it is the weapon's own business and is declared.
        ammo_reserve: s.ammo_max.unwrap_or(0.0),
        has_reserve: s.ammo_max.is_some_and(|a| a > 0.0),
        ammo_pickup: s.ammo_pickup.unwrap_or(0.0),
        super_crit_on_status: s.super_crit_on_status.as_deref().copied(),
        bespoke: {
            let mut rules = s.bespoke.clone();
            if let Some(links) = &s.tendrils {
                rules.get_or_insert_with(Default::default).tendril_hold_deg = links.hold_deg;
            }
            rules
        },
        empty_reload_radial: s.attack.empty_reload_radial.as_deref()
            .or_else(|| s.group_default().and_then(|w| w.attack.empty_reload_radial.as_deref()))
            .map(|r| Box::new(a_radial(r))),
        heavy_status: s.heavy_status.as_deref().copied(),
        physical_mods: s.physical_mods.as_deref().copied().map(|rules| {
            assert!(rules.multiplier.is_finite() && rules.multiplier >= 0.0, "invalid physical mod potency");
            let mut owner = spec(id).expect("melee profile belongs to a weapon");
            while let Some(parent) = owner.inherits.as_deref() {
                owner = spec(parent).expect("physical mod owner");
            }
            let total = owner.attack.damage.values().sum::<f64>();
            Box::new(crate::model::PhysicalModBase {
                spec: rules,
                shares: ["impact", "puncture", "slash"].map(|t| (owner.attack.damage.get(t).copied().unwrap_or(0.0) / total) as f32),
            })
        }),
        weakpoint_stacks: s.weakpoint_stacks.as_deref().copied(),
        spawn_on_kill: s.spawn_on_kill.as_deref().copied(),
        kill_streak_summon: s.kill_streak_summon.as_deref().copied(),
        tendril_max: s.tendrils.as_deref().map_or(0, |t| t.max),
        tendril_range_m: s.tendrils.as_ref().map_or(0.0, |t| t.range_m),
        tendril_acquire_deg: s.tendrils.as_ref().map_or(0.0, |t| t.acquire_deg),
        sniper_combo: s.sniper_combo.as_deref().copied().or_else(|| {
            s.bespoke.as_ref().and_then(|b| b.scoped_combo.map(|c| SniperCombo {
                min: c.min,
                seconds: c.duration_seconds,
            }))
        }),
        // Every zoom level rides HERE and `resolve` spends one, the only layer
        // that knows whether the Tenno is aiming, at which level — and that a
        // form cannot zoom.
        scope: s
            .scope
            .iter()
            .map(|z| crate::model::ZoomLevel {
                magnification: z.magnification,
                attack: z.attack,
                headshot_damage: z.headshot_damage,
                crit_chance: z.crit_chance,
                crit_multiplier: z.crit_multiplier,
                crit_chance_post_mod: z.crit_chance_post_mod,
            })
            .collect(),
        // The DEFAULT lives with the ramp it belongs to, so "most weapons"
        // is stated once rather than copied into a second file that is free
        // to drift from it.
        beam_ramp_floor: s.beam_ramp_floor.unwrap_or(crate::model::BEAM_RAMP_FLOOR),
        beam_ramp: s.attack.beam_ramp.as_deref().copied().or_else(|| s.attack.beam.as_ref().and_then(|b| b.ramp)),
        applies_microwave: s.applies_microwave,
        battery: s.battery.as_deref().copied(),
        pins_corpses: s.attack.pins_corpses,
        glass_cast: s.attack.glass_cast.as_deref().copied().map(|mut cast| {
            if let Some(r) = &s.attack.radial {
                let base = super::attack::projectile_damage(&r.damage);
                if base.total() > 0.0 { cast.outer_weights = base.scale(1.0 / base.total()); }
            }
            cast
        }),
        stun_on_contact_seconds: s.attack.stun_on_contact_seconds.unwrap_or(0.0),
            knockdown_on_contact: s.attack.knockdown_on_contact,
            forced_impact_range: s.attack.forced_impact_range,
        separate_innate_element: s.attack.separate_innate_element.as_deref().map(damage_type),
        conversion_sets_element_priority: s.attack.conversion_sets_element_priority,
        forced_procs: s.attack.forced_procs.iter().filter(|t| *t != "big_stagger").map(|t| damage_type(t)).collect(),
        pellet_elements: s.attack.pellet_elements.iter().map(|t| damage_type(t)).collect(),
        multishot_adds_damage: s.attack.multishot_adds_damage,
        attractor_seconds: s.attack.attractor_seconds,
        lock_on: s.attack.lock_on.as_deref().copied(),
        no_resupply: s.no_resupply,
        base_reload,
        by_round_reload,
        innate_co_per_type: s.innate_co_per_type,
        gated: Vec::new(),
        tenno_scaled: Vec::new(),
        cannot_zoom: s.cannot_zoom,
        consecutive_hit_damage: None,
        consecutive_hit_radial_only: s.attack.consecutive_hit_radial_only,
        bodyshot_crit_chance_multiplier: 1.0,
        round_restore_on_status: None,
        instant_reload_on_kill: None,
        magazine_growth_on_empty_reload: None,
        evo_weakpoint_crit_chance_relative: s.innate_weakpoint_crit_chance,
        base_status_from_crit: None,
        base_crit_from_status: None,
        base_damage_below_half_health: 0.0,
        crit_chance_on_undamaged: 0.0,
        crit_damage_on_undamaged: 0.0,
        co_behavior,
        // THE ORIGINAL BASE, absolute. A weapon may DECLARE a fraction of its
        // own base here (0.5 on a bow's charged entry) and that is the only
        // place a fraction is written down, because it is how the catalog
        // prints it — everything downstream carries the absolute.
        co_base: vector.total() * s.co_base_fraction.unwrap_or(1.0),
        injected_elements,
        traits: traits_for(s),
        excludes_pistoleer: s.group_default().unwrap_or(s).excludes_pistoleer,
        gauge_form,
        radial,
        sticky_radial,
        cluster,
        reload_grenade,
        reload_cold_radius_per_round_m: s.attack.reload_cold_radius_per_round_m,
        cold_trail: s.attack.cold_trail.as_deref().copied(),
        blob,
        embed,
        reload_from_empty_speed: s.reload_from_empty_speed.unwrap_or(0.0),
        slam,
        secondary_slam,
        heavy_radial,
        shockwave: s.attack.shockwave.as_deref().copied().or_else(|| {
            (!is_profile && !s.attack.spends_combo && s.slot == "melee")
                .then(|| s.group_default().and_then(|e| e.attack.shockwave.as_deref().copied()).filter(|sw| sw.all_slams))
                .flatten()
        }),
        spread: s.attack.spread.filter(|spread| spread.sampling.is_some())
            .or_else(|| accuracy.and_then(|profile| profile.resting)).or(s.attack.spread),
        spread_runtime: accuracy.map_or(Default::default(), |profile| profile.runtime),
        // Only an EVOLUTION grants one (Lone Enforcer); no weapon declares it.
        multishot_beyond_range: None,
        falloff: s.attack.falloff.clone(),
        punch_through_m: s.attack.punch_through_m,
        infinite_body_punch_through: s.attack.infinite_body_punch_through,
        projectile_width_m: s.attack.projectile_width_m,
        // A HIT-SCAN OR BEAM ATTACK HAS NO FLIGHT whatever it states, and an
        // ORB attack's trigger deploys the orb, which flies at its own
        // `OrbSpec::speed_mps`.
        homing: s.attack.homing.as_deref().copied(),
        projectile_reverse_query: s.attack.projectile_reverse_query,
        projectile_speed_mps: s
            .attack
            .projectile_speed_mps
            .filter(|_| s.attack.shot_type.is_some_and(ShotType::flies) && s.attack.orb.is_none()),
        // ONE FACT, TWO SPELLINGS, resolved here rather than left to a reader
        // to notice. `beam.range_m` has carried a beam's reach since the block
        // existed — the Torid Incarnon's 37 m is asserted in this file's own
        // tests — and was read by nothing, so it recorded the number and
        // changed no answer. `attack.range_m` is the general form, for the
        // weapons that have a range and no `beam:` block (the Phantasma says
        // so in its own comment: *"What is lost by omitting it is the RANGE"*).
        // The explicit one wins; a beam's own is the fallback.
        range_m: s
            .attack
            .range_m
            .as_ref()
            .map(RangeSpec::metres)
            .or_else(|| s.attack.beam.as_ref().map(|b| b.range_m))
            .unwrap_or(f64::INFINITY),
        punch_through_mods: s.attack.punch_through_mods,
        compression: s.attack.compression.as_deref().cloned(),
        lingering,
        // The data module's Trigger for a beam. Not cosmetic: it decides
        // whether `fire_rate` means shots or TICKS and whether multishot merges.
        continuous: s.attack.trigger == "held",
        // A BOUNCE IS NOT SCALED BY ANYTHING, so it comes across as written.
        unaimed_headshot_chance: s.attack.unaimed_headshot_chance,
        windup_seconds: s.attack.windup_seconds,
        no_magazine: s.attack.no_magazine,
        consume_ammo_only_on_hit: s.attack.consume_ammo_only_on_hit,
        impact_radial: s.attack.impact_radial.as_deref().map(&a_radial),
        max_live_projectiles: s.attack.max_live_projectiles,
        keep_own_combo: s.attack.keep_own_combo,
        combo_hits_per_enemy: s.attack.combo_hits_per_enemy,
        profile_burst: None,
        is_battery_or_tome: s.battery.is_some()
            || s.compatibility_tags.iter().any(|t| t == "battery")
            || s.mod_pools.iter().any(|p| p == "tome"),
        combo_script: s.attack.combo_script.to_vec(),
        aerial_script: if !is_profile && s.form_kind() == crate::model::FormKind::HeavySlam && s.attack.shockwave.as_deref().is_some_and(|w| w.shatters_glass) {
            s.group_default().map_or_else(Default::default, |e| e.attack.combo_script.aerial.clone())
        } else { s.attack.combo_script.aerial.clone() },
        downed_script: s.attack.combo_script.downed.clone(),
        throw_charge_seconds: s.attack.throw_charge_seconds,
        melee_profiles: {
            let prof_map = if !is_profile && s.attack.profiles.is_empty() && !s.attack.spends_combo && s.slot == "melee" {
                s.group_default()
                    .map(|e| &e.attack.profiles)
                    .filter(|m| m.values().all(|p| p.evolution_damage_mods_apply))
                    .unwrap_or(&s.attack.profiles)
            } else {
                &s.attack.profiles
            };
            let opener = (!is_profile && s.form_kind() == crate::model::FormKind::HeavySlam
                && s.attack.shockwave.as_deref().is_some_and(|w| w.shatters_glass))
                .then(|| s.group_default()).flatten().and_then(|root|
                    root.attack.profiles.iter().find(|(_, profile)| profile.glass_cast.is_some()));
            prof_map.iter().chain(opener).map(|(name, attack)| {
                let mut child = s.clone();
                child.attack = attack.clone();
                let profile_burst = child.attack.burst.take().map(|b| *b);
                child.attack.combo_script = s.attack.combo_script.clone();
                child.attack.spends_combo = s.attack.spends_combo && attack.glass_cast.is_none();
                if s.slot == "melee" {
                    child.attack.fire_rate = s.attack.fire_rate;
                }
                child.attack.heavy = s.attack.heavy;
                child.attack.wait_for_lingering = attack.wait_for_lingering || s.attack.wait_for_lingering;
                if let Some(co) = &attack.co_behavior { child.co_behavior = Some(co.clone()); }
                if let Some(fraction) = attack.co_base_fraction { child.co_base_fraction = Some(fraction); }
                if let Some(head) = attack.headshot_multiplier { child.headshot_multiplier = Some(head); }
                let mut panel = panel_for_spec(&child, metadata, frenzy_active, assembly, true);
                panel.profile_burst = profile_burst;
                (name.clone(), panel)
            }).collect()
        },
        melee_heavy: (!is_profile && s.form_kind() != crate::model::FormKind::Heavy).then(|| s.group_entries()
            .find(|e| e.form_kind() == crate::model::FormKind::Heavy
                && e.attack.tennokai_can_convert
                && (e.attack.keep_own_combo
                    || e.attack.combo_script.iter().any(|h| h.profile.is_some()
                        || h.event_timing.is_some_and(|t|
                            matches!(t.kind, crate::model::MeleeEventKind::Ranged)))))
            .map(|e| Box::new(base_panel_assembled(&e.id, frenzy_active, assembly))))
            .flatten(),
        heavy_script: s.group_entries()
            .find(|e| e.form_kind() == crate::model::FormKind::Heavy)
            .filter(|e| e.attack.tennokai_can_convert)
            .map(|e| &e.attack.combo_script)
            .filter(|h| !h.is_empty() && h.iter().all(|r| r.event_timing.is_some()))
            .map_or_else(Vec::new, |h| h.to_vec()),
        heavy: s.attack.heavy.map(|h| crate::model::HeavyAttack {
            swing_seconds: heavy_swing_seconds(s),
            ..h
        }),
        // A GENESIS FILLS THESE IN, and an entry states none of them.
        evo_base_damage_bonus: 0.0,
        evo_combo_count_on_slam_hit: 0.0,
        spectral_dagger,
        spectral_dagger_rules: None,
        evo_combo_count_on_status_hit: None,
        evo_status_duration_bonus: 0.0,
        evo_magazine_capacity_bonus: 0.0,
        evo_initial_combo: 0.0,
        evo_melee_combo_duration: 0.0,
        evo_combo_count_chance: 0.0,
        melee_perks: Default::default(),
        evo_finisher_damage: 0.0,
        evo_heavy_attack_efficiency: 0.0,
        evo_melee_range_m: 0.0,
        evo_follow_through_bonus: 0.0,
        evo_slam_radius_bonus: 0.0,
        evo_heavy_windup_speed: 0.0,
        evo_proc_conversion: None,
        power_shot_crit_per_hit: None,
        follow_through: s.attack.follow_through,
        melee_radius: s.attack.melee_radius,
        spends_combo: s.attack.spends_combo,
        combo_multiplies_damage: s.attack.combo_multiplies_damage,
        paced_by_casting: s.attack.paced_by_casting,
        combo_duration_seconds: s.combo_duration_seconds,
        orb: s.attack.orb.as_deref().copied(),
        meter: s.attack.meter.as_deref().copied(),
        ricochet: s.attack.ricochet.as_ref().map(|r| crate::model::Ricochet {
            reflects_from_surfaces: r.reflects_from_surfaces,
            walls_only: r.walls_only,
            weakpoint_only: r.weakpoint_only,
            chance: r.chance,
            bounces: r.bounces,
            headshot_chance: r.headshot_chance,
            damage_scale: r.damage_scale,
            // NO RANGE IS NOT ZERO RANGE — it is the page stating no limit but
            // the count, so an absent field means "the nearest body it has not
            // hit yet, however far".
            range_m: r.range_m.unwrap_or(f64::INFINITY),
        }),
        rebound_blast: s.attack.rebound_blast.as_deref().copied().map(|mut model| {
            // The runtime profile already converts the native contact limit to reflections.
            if let Some(profile) = ballistics.filter(|b| model.reflections == 0 && model.start_life_on_impact && b.can_bounce) {
                model.reflections = u32::from(profile.max_bounces);
            }
            model
        }).or_else(|| {
            let profile = super::ballistics::profile(id).filter(|_| s.attack.ballistic_contact_blasts)?;
            Some(crate::model::ReboundBlast {
                reflections: if profile.can_bounce { u32::from(profile.max_bounces) } else { 0 },
                lifetime_seconds: f64::from(profile.max_life_seconds),
                restitution: f64::from(profile.restitution_normal), start_life_on_impact: false,
            })
        }),
        ballistics,
        melee_sweep: (s.rules_slot() == "melee")
            .then(|| {
                crate::data::melee_3d::profile(id, false)
                    .or_else(|| crate::data::melee_3d::profile(s.group(), false))
            })
            .flatten(),
        melee_sweep_dual: (s.rules_slot() == "melee").then(|| {
            let single = crate::data::melee_3d::profile(id, false)
                .or_else(|| crate::data::melee_3d::profile(s.group(), false));
            let dual = crate::data::melee_3d::profile(id, true)
                .or_else(|| crate::data::melee_3d::profile(s.group(), true));
            match (single, dual) {
                (Some(a), Some(b)) if !std::ptr::eq(a, b) => Some(b),
                _ => None,
            }
        }).flatten(),
        glaive_3d: (s.form_kind().is_throw() || (s.slot == "sentinel" && s.weapon_type.as_str() == "melee")).then(|| {
            crate::data::unified_3d::glaive_spec(id, s.form_kind() == crate::model::FormKind::ChargedThrow || s.attack.spends_combo)
                .map(|(_, _, p)| p)
        }).flatten(),
        ranged_melee_3d: (s.weapon_type.as_str() == "melee").then(|| crate::data::unified_3d::ranged_melee_spec(id)).flatten(),
        beast_melee_3d: (s.weapon_type.as_str() == "melee").then(|| crate::data::unified_3d::beast_melee_spec(id)).flatten(),
        ignore_headshot_bonus: s.attack.ignore_headshot_bonus,
        radial_first: s.attack.radial_first,
        wave_ignore_headshot: s.attack.wave_ignore_headshot.unwrap_or_else(|| {
            let rm_spec = (s.weapon_type.as_str() == "melee")
                .then(|| crate::data::unified_3d::ranged_melee_spec(id))
                .flatten();
            let has_wave = s.attack.projectile_width_m > 0.0
                || (s.attack.shot_type == Some(super::ShotType::Projectile)
                    && super::ballistics::profile(id).is_some_and(|b| b.wave_resize.is_some()))
                || rm_spec.is_some_and(|rm| rm.wave_r > 0.0 || rm.wave_w > 0.0);
            has_wave
                && (crate::data::unified_3d::wave_ignores_headshot(id)
                    || rm_spec.is_some_and(|rm| rm.ignore_hs))
        }),
        thrown_bounce: s.attack.thrown_bounce.as_ref().map(|b| crate::model::ThrownBounceBase {
            bounces: b.bounces,
            explosion_chance: b.explosion_chance,
            explosion: a_radial(&b.explosion),
        }),
        beam: s.attack.beam.as_ref().map(|b| crate::model::BeamGeometry {
            ramp: b.ramp,
            range_m: b.range_m,
            damage_radius_m: b.damage_radius_m,
            radius_takes_multishot: b.radius_takes_multishot,
            chain_hops: b.chain.hops,
            chain_range_m: b.chain.range_m,
            chain_damage_per_hop: b.chain.damage_per_hop,
            chain_compounds: b.chain.compounds,
            chain_branching: match (b.chain.fanout, b.chain.origin.as_str()) {
                (false, _) => crate::rules::chain::Branching::Serial,
                (true, "beam_target") => crate::rules::chain::Branching::LastContact,
                (true, _) => crate::rules::chain::Branching::EachContact,
            },
            chain_takes_multishot: b.chain.takes_multishot,
            chain_nodes_have_radius: b.chain.nodes_have_radius,
            // ABSENT MEANS ONE, which is every weapon that fires where it is
            // pointed. A default of zero would read as "no beams at all".
            beams_count: b.beams.as_ref().map_or(1, |x| x.count.max(1)),
            beams_acquire_deg: b.beams.as_ref().map_or(0.0, |x| x.acquire_deg),
            beams_range_m: b.beams.as_ref().map_or(0.0, |x| x.range_m),
        }),
        field_duration_on_empty_reload: 1.0, // raised by Renewed Horror
        multishot_on_last_round: 0.0,
        base_multishot_on_last_round: 0.0,        // raised by Final Fusillade
        multishot_ammo_bonus: 0.0,           // raised by Plentiful Mayhem
        // Raised by evolutions, never by the raw weapon data.
        evo_fire_rate_bonus: 0.0,
        evo_reload_bonus: 0.0,
        rs_on_empty_reload: 0.0,
        armor_strip_per_puncture: 0.0,
        instant_reload_on_headshot: None,
        headshot_streak: None,
        crit_damage_below_status_count: None,
        // Set by Prelude of Might at `data::evolutions::apply`, read in `resolve`.
        crit_multiplier_below_crit_chance: None,
        // Set by Headcracker at `data::evolutions::apply`.
        // Filled by `data::evolutions::apply`; see `StackingBuff`.
        stacking_buffs: s
            .bespoke
            .as_ref()
            .map_or_else(Vec::new, |b| b.stacking_buffs.iter().filter_map(|sb| sb.to_stacking_buff()).collect()),
        post_mod_crit_chance: 0.0,
        post_mod_status_chance: 0.0,
        // Evolutions ADD to this (Caput Mortuum); a weapon's innate share is
        // the module's `ExtraHeadshotDmg`.
        headshot_damage_bonus: s.headshot_damage_bonus.unwrap_or(0.0),
        headshot_multiplier: s.headshot_multiplier,
        noncrit_bonus: None,
    };
    if base.post_charge_hold_seconds > 0.0 {
        if let (Some(blast), Some(rebounds)) = (base.radial.take(), base.rebound_blast.take()) {
            base.held_charge_blast = Some(Box::new((blast, rebounds)));
        }
    }
    if let Some(spec) = &s.attack.additional_projectile {
        base.additional_projectile = Some(Box::new(spec.apply_to(&base)));
    }
    base
}
