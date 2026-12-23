use super::*;

pub(super) struct DamageSummary {
    pub(super) total: f64,
    pub(super) shares: TypeShares,
}

#[wfsim_gas_macro::metered]
impl DamageSummary {
    #[inline]
    pub(super) fn new(vector: &DamageVector, total: f64) -> Self {
        Self { total, shares: TypeShares::of_total(vector, total) }
    }
}

#[inline]
#[wfsim_gas_macro::metered]
fn same_damage_bits(a: &DamageVector, b: &DamageVector) -> bool {
    let mut different = 0;
    for ty in DamageType::ALL {
        different |= a.get(ty).to_bits() ^ b.get(ty).to_bits();
    }
    different == 0
}

// One recent entry per seat. The landed vector remains authoritative across
// frenzy, form changes, and projectiles that arrive out of firing order.
#[derive(Default)]
pub(super) struct DamageSummaryCache(Option<(DamageVector, DamageSummary)>);

#[wfsim_gas_macro::metered]
impl DamageSummaryCache {
    #[inline]
    pub(super) fn get(
        &mut self,
        vector: &DamageVector,
        prepared: Option<(&DamageVector, f64)>,
    ) -> &DamageSummary {
        if matches!(&self.0, Some((key, _)) if same_damage_bits(key, vector)) {
            return &self.0.as_ref().unwrap().1;
        }
        let total = match prepared {
            Some((key, total)) if std::ptr::eq(key, vector) || same_damage_bits(key, vector) => total,
            _ => vector.total(),
        };
        &self.0.insert((*vector, DamageSummary::new(vector, total))).1
    }
}

pub(super) struct RadialDamage {
    input: DamageVector,
    snap: Option<u64>,
    pub(super) vector: DamageVector,
    pub(super) summary: DamageSummary,
}

#[derive(Default)]
pub(super) struct RadialDamageCache(Option<RadialDamage>);

#[wfsim_gas_macro::metered]
impl RadialDamageCache {
    #[inline]
    pub(super) fn get(&mut self, input: &DamageVector, snap: Option<f64>) -> &RadialDamage {
        let snap_bits = snap.map(f64::to_bits);
        if matches!(&self.0, Some(entry) if entry.snap == snap_bits && same_damage_bits(&entry.input, input)) {
            return self.0.as_ref().unwrap();
        }
        let vector = match snap {
            Some(base) => input.quantized_against(base),
            None => *input,
        };
        self.0.insert(RadialDamage {
            input: *input,
            snap: snap_bits,
            vector,
            summary: DamageSummary::new(&vector, vector.total()),
        })
    }
}

#[cfg(test)]
mod damage_cache_tests {
    use super::*;

    #[test]
    fn cached_damage_keys_preserve_float_bits() {
        use DamageType::{Impact, Toxin};
        let base = DamageVector::new().with(Impact, 11.0);
        let signed = base.with(Toxin, -0.0);
        let nan = base.with(Toxin, f64::from_bits(0x7ff8_0000_0000_0001));
        let other_nan = base.with(Toxin, f64::from_bits(0x7ff8_0000_0000_0002));
        assert!(same_damage_bits(&nan, &nan));
        assert!(!same_damage_bits(&nan, &other_nan));
        assert!(!same_damage_bits(&base, &signed));

        let mut cache = DamageSummaryCache::default();
        for vector in [base, signed, nan, other_nan, base, signed, signed] {
            let got = cache.get(&vector, Some((&base, base.total())));
            let expected = DamageSummary::new(&vector, vector.total());
            if expected.total.is_nan() {
                assert!(got.total.is_nan());
            } else {
                assert_eq!(got.total.to_bits(), expected.total.to_bits());
            }
            for ty in DamageType::ALL {
                assert_eq!(got.shares.share(ty).to_bits(), expected.shares.share(ty).to_bits());
            }
        }
    }

    #[test]
    fn radial_cache_keys_use_selected_input_and_snap_denominator() {
        use DamageType::Impact;
        let base = DamageVector::new().with(Impact, 11.0);
        let scaled = base.scale(1.5);
        let mut cache = RadialDamageCache::default();
        for (vector, snap) in [
            (base, Some(32.0)), (base, Some(64.0)), (base, Some(64.0)),
            (scaled, Some(64.0)), (scaled, None), (base, Some(32.0)),
        ] {
            let expected = snap.map_or(vector, |base| vector.quantized_against(base));
            let got = cache.get(&vector, snap);
            assert!(same_damage_bits(&got.vector, &expected));
            assert_eq!(got.summary.total.to_bits(), expected.total().to_bits());
        }
    }
}

/// One instance's damage scaling, as the status payloads need it.
#[derive(Debug, Clone, Copy)]
pub(super) struct InstanceScale {
    pub(super) extra_proc_seconds: f64,
    pub(super) native_source: Option<crate::rules::upgrades::NativeScalar>,
    pub(super) native_part: Option<crate::model::HitPart>,
    /// Live ModifiedBase (base-damage bucket applied).
    pub(super) mb_live: f64,
    /// The instance's crit multiplier (1.0 when it did not crit).
    pub(super) crit_multiplier: f64,
    /// Body-part multiplier — always 1.0 for a radial or a field.
    pub(super) part_factor: f64,
    /// What an Electricity or Gas tick is worth where THIS instance struck —
    /// [`Dot::landing`]. 1.0 off a head.
    pub(super) landing: ProcLanding,
    /// DEVOURING/DEVASTATING ATTRITION on THIS instance, or 1.0.
    ///
    /// 1.0 everywhere but the Primary Debilitate split, and that is the whole
    /// claim: an ordinary status DoT is a tick of an effect, while the arcane's
    /// split is a damage INSTANCE the wiki names as one — so it rolls the
    /// per-instance multipliers a hit rolls, this one included.
    /// MEASUREMENTS M37.
    pub(super) attrition: f64,
    /// The EXTRA HIT bracket of the weapon that fired this instance —
    /// `1 + Σ elemental bonuses + Σ (base-attack IPS share × that IPS bonus)`,
    /// read off the ACTIVE FORM's base attack (`FightParams::extra_hit_bracket`).
    ///
    /// It travels with the instance for ONE reason: a Blast stack detonates
    /// 1.5 s later, in `process_ticks`, where nothing about the weapon is in
    /// scope any more — and the extra hit that fires off that detonation is
    /// multiplied by this bracket even though the detonation itself takes no
    /// elemental bonus at all. Snapshotting it at application time is also what
    /// makes an ability-granted element (Nourish) that has since EXPIRED still
    /// count for a stack applied while it was up, the same rule `value`
    /// already follows.
    pub(super) xh_bracket: f64,
    /// STATUS DAMAGE A LIVE BUFF ADDS as of the hit (Synergist Surety's
    /// on-crit stacks) — the same bucket `status_damage_multiplier` sums the
    /// cards into, snapshotted like everything else a status takes from its hit.
    pub(super) status_damage_live: f64,
}

/// The GunCO-family bracket for one damage instance — MECHANICS §6. Every
/// source contributes rate × its TARGET counter, is scaled by the
/// original-base fraction, and combines per the weapon's [`CoBehavior`].
///
/// Shared by the direct hit and the lingering FIELD, because the CO catalog
/// puts the cloud on the SAME rate and behavior as the main fire — the Torid's
/// two rows are both 100%, Multiplying.
///
/// The counter is read HERE rather than snapshotted when the field spawned —
/// WHAT THE CONDITION OVERLOAD BRACKET IS, and what it is MADE OF.
///
/// THE QUOTIENT ALONE IS A FICTION AS A FACTOR: on an `Adding` weapon the
/// bracket is `(1 + base + arcane + co + half-health) / (1 + base)`, a ratio of
/// the base bracket to itself — exactly right as arithmetic and the reason a
/// panel showing it printed `x5.706 Condition Overload`, a number the game does
/// not have. The terms travel with it, so the ledger shows the sum.
#[derive(Debug, Clone, Copy)]
pub(super) struct Gunco {
    pub(super) behavior: crate::model::CoBehavior,
    /// What the engine multiplies by — unchanged, and still a quotient.
    pub(super) bucket: f64,
    /// Condition Overload's own contribution to the base bracket.
    pub(super) co: f64,
    /// …and the two numbers behind it, for a reader checking a card.
    pub(super) rate: f64,
    pub(super) types: f64,
    /// The below-half-health bonus, which shares this bracket.
    pub(super) half_hp: f64,
    /// WHAT SHARE OF [`Self::bucket`] CONDITION OVERLOAD PUT THERE — 0 with no
    /// source equipped, and the whole of what ECLIPSE must not multiply
    /// (MEASUREMENTS M79). Computed here because this is the one place that
    /// holds both the term and the bracket it went into.
    pub(super) co_share: f64,
}

#[wfsim_gas_macro::metered]
impl Default for Gunco {
    fn default() -> Self {
        Self { behavior: crate::model::CoBehavior::Inert, bucket: 0.0,
            co: 0.0, rate: 0.0, types: 0.0, half_hp: 0.0, co_share: 0.0 }
    }
}

/// ECLIPSE, AS THE FACTOR IT ACTUALLY IS — its bonus on everything the hit is
/// made of EXCEPT the share Condition Overload put in the base bracket.
///
/// MEASURED (M79): a Magistar reading 1644 under a 30% Eclipse with one CO
/// stack only comes out at `weapon x swing x (1 + 0.3 + 0.8) + flat x 1.3`.
/// Eclipse multiplying the whole bracket reads 1808.
///
/// The reading cannot tell "a multiplier the CO term does not see" apart from
/// "a term in the same bracket as CO" — they are the same arithmetic — so this
/// keeps the page's own word for it ("an unique multiplier") and takes the CO
/// share out of it, which is the smaller of the two claims.
#[wfsim_gas_macro::metered]
pub(super) fn eclipse_at(mult: f64, co_share: f64) -> f64 {
    1.0 + (mult - 1.0) * (1.0 - co_share.clamp(0.0, 1.0))
}

/// FINAL MULTIPLIERS THAT AN ADDING CONDITION OVERLOAD DOES NOT SEE. Its term is
/// "an additive recalculation of all effects" that ignores Longbow Sharpshot,
/// Primary Compression on projectile weapons and range-based falloff (wiki
/// `Condition_Overload_(Mechanic)`), so `mult` — their product — reaches
/// everything but the CO share: "[(1 + Serration) x (1 + Longbow Sharpshot)] +
/// Galvanized Aptitude" (wiki `Longbow_Sharpshot`). A Multiplying CO is a factor
/// of its own and takes it whole.
#[wfsim_gas_macro::metered]
pub(super) fn beside_adding_co(mult: f64, co_share: f64, behavior: crate::model::CoBehavior) -> f64 {
    match behavior {
        crate::model::CoBehavior::AdditiveWithBaseDamage => eclipse_at(mult, co_share),
        _ => mult,
    }
}

/// Pox's row in the same catalog: "Damage recalculates on every tick".
#[allow(clippy::too_many_arguments)]
#[wfsim_gas_macro::metered]
pub(super) fn gunco_bucket(
    params: &FightParams,
    active: &FightParams,
    debuffs: &mut DebuffState,
    gal: &mut GalStacks,
    at: f64,
    base_damage: f64,
    arcane_base_damage: f64,
    arc_ratio: f64,
    // The below-half-health bonus, routed HERE rather than into `arcane_base_damage`
    // because its bracket is the weapon's CO bracket — see the call site.
    half_hp: f64,
    // What CO reads, PAIRED with the base it is a share of. The direct hit's
    // lives on `active`; an explosion carries its own, because an evolution can
    // raise what the explosion deals without raising what CO reads — and the
    // pair is what keeps one stage's absolute off another stage's denominator.
    co_base: crate::model::CoBase,
    // WHICH PART IS BEING RESOLVED. Checked against the tag the base carries,
    // so a new stage cannot inherit another's denominator by being written next
    // to it: the assertion fires until the author either builds that stage its
    // own pair or says `borrowed_for` and means it.
    stage: crate::model::CoStage,
    // THE CLASS it combines under — the weapon's own everywhere but a part the
    // catalog gives a row of its own.
    behavior: crate::model::CoBehavior,
    // THE STATUS COUNT, where it is not the target's live one (an embedded
    // orb's first hit, `ResolvedLingering::co_status_types`).
    types: Option<u32>,
) -> Gunco {
    debug_assert_eq!(
        co_base.stage(),
        stage,
        "a {stage:?} stage was handed a {:?} CO base — build its own pair, or say borrowed_for",
        co_base.stage(),
    );
    let co_rate = active.co_per_type
        + params
            .co_stack
            .as_ref()
            .map_or(0.0, |s| s.per_stack * gal.co.current(at, s.duration) as f64);
    let raw_cold = debuffs.cold_status_count(at);
    let cold = raw_cold.min(params.arcane.cold_cap);
    let glacier_co = if raw_cold > 0 && params.has_any_abilities() {
        crate::data::abilities::cold_victim_co_at(&params.abilities_now(), at)
    } else {
        0.0
    };
    // Cold-derived CO can display the count in its ledger term. An embedded
    // round also carries the count forward to its first pulse (M118).
    let types = types.unwrap_or_else(|| {
        if co_rate != 0.0
            || params.arcane.per_cold_base_damage != 0.0
            || glacier_co != 0.0
            || active.embed.is_some()
        {
            debuffs.distinct_statuses() as u32
        } else {
            0
        }
    });
    let gunco_total = ([
        (co_rate, types),
        (params.arcane.per_cold_base_damage, cold),
    ]
    .iter()
    .map(|(rate, count)| rate * *count as f64)
    .sum::<f64>()
        + glacier_co)
        * co_base.fraction();
    // THE HALF-HEALTH BONUS SHARES THIS BRACKET, so it shares its base fraction
    // too. The Dread's page spells out all three halves of that: its conditional
    // bonus "ignores the base damage increase from the same perk, the 2x damage
    // from the charged shot (Primary Fire only) and Galvanized Aptitude's damage
    // bonus" — the second is `co_base_fraction` (0.5 on a bow's charged entry),
    // and the third falls out of being CO's SIBLING here rather than nested
    // inside it.
    let half_hp = half_hp * co_base.fraction();
    let terms = |bucket: f64, numerator: f64| Gunco {
        behavior,
        bucket,
        co: if behavior == crate::model::CoBehavior::Inert { 0.0 } else { gunco_total },
        rate: co_rate,
        types: f64::from(types),
        half_hp,
        co_share: if numerator > 0.0 { (gunco_total / numerator).clamp(0.0, 1.0) } else { 0.0 },
    };
    match behavior {
        // Joins the base-damage bucket: diluted by Hornet Strike, sharing the
        // bracket with the arcane's bonus.
        crate::model::CoBehavior::AdditiveWithBaseDamage => {
            let numerator = 1.0 + base_damage + arcane_base_damage + gunco_total + half_hp;
            terms(numerator / (1.0 + base_damage), numerator)
        }
        crate::model::CoBehavior::Independent => {
            let numerator = 1.0 + gunco_total + half_hp;
            terms(arc_ratio * numerator, numerator)
        }
        // No CO bracket to join, so the ordinary one: the base-damage bucket.
        crate::model::CoBehavior::Inert => terms(
            arc_ratio * (1.0 + base_damage + half_hp) / (1.0 + base_damage),
            0.0,
        ),
    }
}

/// MELEE CAREEN — *"The damage multiplier only affects enemies that are fully
/// frozen, i.e. 10 Cold stacks"* (W`Melee_Careen`), on every body a melee hit
/// or a spectral dagger reaches. 1.0 without the card or below ten.
#[wfsim_gas_macro::metered]
pub(super) fn careen_factor(params: &FightParams, debuffs: &mut DebuffState, t: f64) -> f64 {
    if params.arcane.frozen_multiplier != 1.0 && debuffs.cold_status_count(t) >= 10 {
        params.arcane.frozen_multiplier
    } else {
        1.0
    }
}

/// Weapon-owned base-damage buffs shared by hits and weapon-applied status triggers.
#[wfsim_gas_macro::metered]
pub(super) fn live_base_damage_additions(
    params: &FightParams,
    active: &FightParams,
    arc: &mut ArcRuntime,
    stacks: &mut [LiveStacks],
    timed: f64,
    at: f64,
    heavy: bool,
) -> f64 {
    (if active.melee_damage_mods_apply { arc.total(&params.arcane.buffs, ArcGrant::BaseDamage, at) } else { 0.0 })
        + timed
        + active.compression_base_damage
        + arc.evolution_damage(active, at)
        + buff_total(active, crate::model::BuffGrant::BaseDamage, stacks, at)
        + buff_total(active, crate::model::BuffGrant::FlatBaseDamage, stacks, at)
        + crate::data::abilities::base_damage_at(&params.abilities_now(), at)
        + heavy_attack_base_damage(active, heavy, arc, at)
        + arc.rage_bonus(at)
}

/// The scene supplies selected grants; proc masks are evaluated at each query.
#[wfsim_gas_macro::metered]
pub(super) fn proc_damage_entries(params: &FightParams, live: f64)
    -> impl Iterator<Item = crate::rules::upgrades::ProcFilteredUpgrade> + '_
{
    use crate::rules::upgrades::{UpgradeEntry, UpgradeType, OperationType, ProcFilteredUpgrade};
    let entry = |value: f64, proc_mask: u32| ProcFilteredUpgrade {
        entry: UpgradeEntry { UpgradeType: UpgradeType::WEAPON_PROC_DAMAGE,
            OperationType: OperationType::STACKING_MULTIPLY, Value: value as f32 }, proc_mask,
    };
    [entry(params.native_status_damage_bonus.map_or(params.status_damage_multiplier - 1.0, f64::from), 0), entry(live, 0)].into_iter()
        .chain(params.status_damage_of_type.iter().filter_map(move |(dtype, value)|
            crate::model::ProcType::from_damage_type(*dtype).map(|kind| entry(*value, 1 << kind.id()))))
}
