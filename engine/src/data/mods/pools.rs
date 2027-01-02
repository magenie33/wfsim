use super::*;

/// Load a weapon class's embedded mod pool — `data/mods/<class>/*.yaml`
/// (each class gets its own subfolder so the flat pool doesn't get muddled
/// as the mod count grows). Sorted by file path, i.e. by id.
pub fn load_class(class: &str) -> Vec<ModDef> {
    crate::data::files_under(&format!("mods/{class}/"))
        .map(|(path, text)| {
            let mf: ModFile =
                serde_norway::from_str(text).unwrap_or_else(|e| panic!("parse {path}: {e}"));
            to_moddef(mf)
        })
        .collect()
}

/// Every mod CLASS present in the data — one per `data/mods/<class>/`
/// directory, sorted. The registry publishes a pool per class, so adding
/// `data/mods/rifle/` is enough to make rifle mods reachable: no code.
pub fn classes() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = crate::data::files_under("mods/")
        .filter_map(|(p, _)| p.strip_prefix("mods/")?.split('/').next())
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// The mod pool of one class — `data/mods/<class>/*.yaml`. Cached per class
/// (each entry leaks its id/family strings once); cloned so callers own it.
pub fn class_pool(class: &str) -> Vec<ModDef> {
    class_cards(class).to_vec()
}

/// [`class_pool`], as the cache holds it.
fn class_cards(class: &str) -> &'static [ModDef] {
    static POOLS: crate::data::Memo<[ModDef]> = crate::data::Memo::new();
    POOLS.get_or(class, || Box::leak(load_class(class).into_boxed_slice()))
}

/// A CARD BELOW ITS MAX RANK IS AN ID OF ITS OWN: `<card>@<rank>`.
///
/// The rank rides inside the id so every surface that already carries a mod
/// list — a request, a search's scope, a board record, a share link — carries
/// the rank with it; a parallel list would be one more axis each of them could
/// drop. Max rank is the bare id, so no stored build changes.
pub const RANK_MARK: char = '@';

/// `<card>@<rank>` → (`card`, `Some(rank)`); anything else → (`id`, `None`).
pub fn split_rank(id: &str) -> (&str, Option<u32>) {
    match id.split_once(RANK_MARK).and_then(|(c, r)| Some((c, r.parse().ok()?))) {
        Some((card, r)) => (card, Some(r)),
        None => (id, None),
    }
}

/// The id of `card` at `rank`: the bare id at (or past) max rank.
pub fn ranked_id(card: &str, rank: u32, max_rank: u32) -> String {
    if rank >= max_rank {
        card.to_string()
    } else {
        format!("{card}{RANK_MARK}{rank}")
    }
}

/// The card a ranked id names at its rank, or None: not a ranked id, an unknown
/// card, a rank at or past max (that card is the bare id), or a card whose
/// lower ranks are unmodelled. Built once per id and kept.
pub fn at_rank(id: &str) -> Option<ModDef> {
    let (card, Some(rank)) = split_rank(id) else { return None };
    static TEXTS: OnceLock<BTreeMap<String, &'static str>> = OnceLock::new();
    static BUILT: crate::data::Memo<Option<ModDef>> = crate::data::Memo::new();
    let texts = TEXTS.get_or_init(|| {
        crate::data::files_under("mods/")
            .filter_map(|(_, text)| {
                let v: Value = serde_norway::from_str(text).ok()?;
                Some((v.get("id")?.as_str()?.to_string(), text))
            })
            .collect()
    });
    BUILT
        .get_or(id, || {
            let built = (|| {
                let mf: ModFile = serde_norway::from_str(texts.get(card)?).ok()?;
                (rank < mf.max_rank && !mf.lower_ranks_unmodelled).then(|| to_moddef_at(mf, Some(rank)))
            })();
            Box::leak(Box::new(built))
        })
        .clone()
}

/// `pool` plus every ranked card `ids` names whose card is in it — the pool a
/// build or a search scope that names lower ranks resolves against. A card that
/// gains a variant gains its own id as a family too, so the two exclude each
/// other wherever a family is asked.
pub fn with_ranks<'a>(pool: &mut Vec<ModDef>, ids: impl IntoIterator<Item = &'a str>) {
    for id in ids {
        if pool.iter().any(|m| m.id == id) {
            continue;
        }
        let (card, Some(_)) = split_rank(id) else { continue };
        let Some(base) = pool.iter_mut().find(|m| m.id == card) else { continue };
        let Some(variant) = at_rank(id) else { continue };
        base.family = variant.family;
        pool.push(variant);
    }
}

/// The cards a search tries at every rank by default —
/// `data/search/every_rank.yaml`, by id.
#[derive(Debug, Clone, Default, Deserialize, serde::Serialize)]
pub struct EveryRank {
    pub mods: Vec<String>,
    pub arcanes: Vec<String>,
}

pub fn every_rank() -> &'static EveryRank {
    static LIST: OnceLock<EveryRank> = OnceLock::new();
    LIST.get_or_init(|| {
        let text = crate::data::file("search/every_rank.yaml").expect("search/every_rank.yaml");
        serde_norway::from_str(text).expect("parse search/every_rank.yaml")
    })
}

/// Built-in immutable strategies, elemental carriers and search preset terms.
#[derive(Debug, Clone, Default, Deserialize, serde::Serialize)]
pub struct SearchPresets {
    pub default_strategy: String,
    pub strategies: Vec<SearchStrategy>,
    pub element_starts: Vec<Vec<String>>,
    pub presets: Vec<SearchPreset>,
}

#[derive(Debug, Clone, Default, Deserialize, serde::Serialize)]
pub struct SearchStrategy {
    pub id: String,
    pub name: String,
    pub description: crate::prose::Prose,
}

/// One built-in search: listed in the bar or applied by its own page, with or
/// without the asker's riven in every start, and its run terms.
#[derive(Debug, Clone, Default, Deserialize, serde::Serialize)]
pub struct SearchPreset {
    pub id: String,
    pub name: String,
    pub search_strategy: String,
    pub listed: bool,
    pub riven: bool,
    pub finalists: u32,
    pub candidate_runs: u32,
}

pub fn search_presets() -> &'static SearchPresets {
    static PRESETS: OnceLock<SearchPresets> = OnceLock::new();
    PRESETS.get_or_init(|| {
        let text = crate::data::file("search/presets.yaml").expect("search/presets.yaml");
        serde_norway::from_str(text).expect("parse search/presets.yaml")
    })
}

/// [`pool_for_weapon`], plus the lower ranks `ids` name — the pool a build
/// written as a mod list resolves against, as [`with_ranks`] makes it.
///
/// A VIEW, NOT A COPY. A build's door asks the pool a handful of questions by
/// id, and copying several hundred cards to answer them was most of what the
/// door cost; the weapon's pool is built once ([`pool_cached`]) and only what
/// the named ranks add or change is owned here.
pub fn pool_naming<S: AsRef<str>>(weapon_id: &str, ids: &[S]) -> NamedPool {
    let mut pool = NamedPool::for_build(weapon_id, &[]);
    pool.with_ranks(ids.iter().map(AsRef::as_ref));
    pool
}

/// [`pool_naming`]'s answer: the weapon's pool, the cards a named rank changed,
/// and the cards added to it, in that order.
#[derive(Clone)]
pub struct NamedPool {
    base: &'static CachedPool,
    /// Base cards replaced, by position.
    changed: Vec<(usize, ModDef)>,
    added: Vec<ModDef>,
}

impl NamedPool {
    /// A build's equip-filtered base, with no request-local cards yet.
    pub fn for_build(weapon_id: &str, evolutions: &[&str]) -> Self {
        Self { base: pool_cached(weapon_id, evolutions), changed: Vec::new(), added: Vec::new() }
    }

    /// The card `id` names: the first of that id in [`NamedPool::iter`] order.
    pub fn get(&self, id: &str) -> Option<&ModDef> {
        match self.base.place(id) {
            Some(i) => Some(self.changed.iter().find(|(j, _)| *j == i).map_or(self.base.mods[i], |(_, m)| m)),
            None => self.added.iter().find(|m| m.id == id),
        }
    }

    fn get_mut(&mut self, id: &str) -> Option<&mut ModDef> {
        match self.base.place(id) {
            Some(i) => {
                if !self.changed.iter().any(|(j, _)| *j == i) {
                    self.changed.push((i, self.base.mods[i].clone()));
                }
                self.changed.iter_mut().find(|(j, _)| *j == i).map(|(_, m)| m)
            }
            None => self.added.iter_mut().find(|m| m.id == id),
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &ModDef> {
        (0..self.base.mods.len())
            .map(|i| self.changed.iter().find(|(j, _)| *j == i).map_or(self.base.mods[i], |(_, m)| m))
            .chain(self.added.iter())
    }

    /// [`with_ranks`] on the view.
    pub fn with_ranks<'a>(&mut self, ids: impl IntoIterator<Item = &'a str>) {
        for id in ids {
            let (card, Some(_)) = split_rank(id) else { continue };
            if self.get(id).is_some() {
                continue;
            }
            if self.get(card).is_none() {
                continue;
            }
            let Some(variant) = at_rank(id) else { continue };
            let family = variant.family;
            self.get_mut(card).expect("the card is in the pool").family = family;
            self.added.push(variant);
        }
    }

    /// One card more, after every other.
    pub fn push(&mut self, m: ModDef) {
        self.added.push(m);
    }

    /// Filter every card's effect clauses in place by `(base_mod_id, idx, effect)`.
    /// Base cards whose clauses all survive stay zero-copy `&'static ModDef`
    /// references; only cards with a dropped clause are cloned into `changed`.
    pub fn retain_effects(
        &mut self,
        mut keep: impl FnMut(&str, usize, &crate::model::ModEffect) -> bool,
    ) {
        for i in 0..self.base.mods.len() {
            let cur = self
                .changed
                .iter()
                .find(|(j, _)| *j == i)
                .map_or(self.base.mods[i], |(_, m)| m);
            let base_id = split_rank(cur.id).0;
            if cur.effects.iter().enumerate().all(|(idx, e)| keep(base_id, idx, e)) {
                continue;
            }
            let filtered: Vec<_> = cur
                .effects
                .iter()
                .enumerate()
                .filter(|(idx, e)| keep(base_id, *idx, e))
                .map(|(_, e)| e.clone())
                .collect();
            if let Some((_, m)) = self.changed.iter_mut().find(|(j, _)| *j == i) {
                m.effects = filtered;
            } else {
                let mut cloned = self.base.mods[i].clone();
                cloned.effects = filtered;
                self.changed.push((i, cloned));
            }
        }
        for m in &mut self.added {
            let base_id = split_rank(m.id).0;
            if m.effects.iter().enumerate().all(|(idx, e)| keep(base_id, idx, e)) {
                continue;
            }
            let old = std::mem::take(&mut m.effects);
            m.effects = old
                .into_iter()
                .enumerate()
                .filter(|(idx, e)| keep(base_id, *idx, e))
                .map(|(_, e)| e)
                .collect();
        }
    }
}

/// A pool built once: one card an id, in id order ([`pool_union`] sorts and
/// the equip rules only filter), so a card is found by its id's place.
///
/// IT HOLDS THE CLASS CACHES' CARDS, NOT COPIES, and no index beside them: a
/// compute lane keeps every pool it ever built for life (docs/WASM.md
/// §"Memory").
pub struct CachedPool {
    mods: Box<[&'static ModDef]>,
}

impl CachedPool {
    fn place(&self, id: &str) -> Option<usize> {
        self.mods.binary_search_by(|m| m.id.cmp(id)).ok()
    }
}

/// [`pool_for_build`]'s answer, built once per (weapon, evolutions) and kept:
/// it is a function of the embedded data alone.
pub fn pool_cached(weapon_id: &str, evolutions: &[&str]) -> &'static CachedPool {
    static POOLS: OnceLock<std::sync::RwLock<std::collections::HashMap<String, &'static CachedPool>>> =
        OnceLock::new();
    let pools = POOLS.get_or_init(Default::default);
    let key = format!("{weapon_id}|{}", evolutions.join(","));
    if let Some(p) = pools.read().expect("mod pools").get(&key) {
        return p;
    }
    let mods = build_pool(weapon_id, evolutions).into_boxed_slice();
    debug_assert!(mods.windows(2).all(|w| w[0].id < w[1].id), "{weapon_id}'s pool is one card an id, in id order");
    let built: &'static CachedPool = Box::leak(Box::new(CachedPool { mods }));
    pools.write().expect("mod pools").entry(key).or_insert(built)
}

/// The pool a weapon actually sees: the UNION of the named pools, in order,
/// deduplicated by mod id.
///
/// The game's compatibility is not one flat list per weapon. DE tags a mod
/// PRIMARY (fits any primary weapon), Rifle (the class), or narrower still —
/// Assault Rifle, Bow, Sniper — and a weapon draws every tag that applies to
/// it. Collapsing that into a single directory per weapon was right only
/// while every rifle-class weapon in the roster was a launcher.
pub fn pool_union(pools: &[String]) -> Vec<ModDef> {
    union_cards(pools).into_iter().cloned().collect()
}

/// [`pool_union`], as cards in the class caches rather than copies of them.
fn union_cards(pools: &[String]) -> Vec<&'static ModDef> {
    let mut out: Vec<&'static ModDef> = Vec::new();
    let mut seen: std::collections::HashSet<&'static str> = std::collections::HashSet::new();
    for p in pools {
        for m in class_cards(p) {
            if seen.insert(m.id) {
                out.push(m);
            }
        }
    }
    out.sort_by_key(|m| m.id);
    out
}

/// The pool a weapon can EQUIP WITH NOTHING INSTALLED: its pools unioned, minus
/// mods whose equip requirement the weapon does not meet. [`pool_for_build`] is
/// the same rule once evolutions are chosen.
///
/// The compat tag is not the whole rule. Sinister Reach and Combustion Beam
/// are tagged PRIMARY and still cannot go on the Torid:
/// they need a CONTINUOUS weapon. The Torid is the case that shows where the
/// line falls — its Incarnon form IS a continuous beam and it still cannot
/// take them, because its OTHER firing mode is a semi-auto grenade launcher
/// and an equip rule is asked of every mode a weapon has.
pub fn pool_for_weapon(weapon_id: &str) -> Vec<ModDef> {
    pool_for_build(weapon_id, &[])
}

/// THE WEAPON AN ENTRY BELONGS TO — itself, or the DEFAULT form of its
/// transform group. `default_form: true` is "the arsenal's form" (the module's
/// `_TooltipAttackDisplay`), the entry the weapon comparison lists.
///
/// A FORM IS NOT A WEAPON, and every weapon-level question about one is a
/// question about the weapon: the trigger a mod's rule is judged against
/// (`cernos_prime_uncharged` fires semi-auto and the bow it belongs to is
/// listed "Charge"), and the POOL that decides what may be equipped at all,
/// because modding happens on the weapon and not on a firing mode.
///
/// ONE SPELLING, because two drift silently: a form answering a mod's trigger
/// rule with its weapon's answer and then having no pool to apply it to is a
/// refusal that names no reason.
pub(super) fn weapon_of(spec: &'static crate::data::weapons::WeaponSpec)
    -> &'static crate::data::weapons::WeaponSpec
{
    spec.group_default().unwrap_or(spec)
}


/// Every trigger a BUILD can FIRE: the weapon's own, plus that of any form an
/// installed evolution UNLOCKS.
///
/// A CHARGED form is NOT a second firing mode: charged vs uncharged is chosen
/// freely on every trigger pull and the weapon comparison lists ONE trigger for
/// such a weapon (Cernos Prime is "Charge", Larkspur Prime "Held"). That is
/// exactly the line [`FormKind::is_adapter_form`] already draws, and it is why
/// only a form an EVOLUTION unlocks joins this list — the arsenal gains a second
/// trigger when the Genesis goes in, not when you hold the button down.
pub(super) fn triggers_of(weapon_id: &str, evolutions: &[&str]) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    // THE WEAPON'S OWN trigger is its DEFAULT form's, and only an Incarnon mode
    // gets a second trigger of its own — see `weapon_of`.
    if let Some(s) = crate::data::weapons::spec(weapon_id) {
        out.push(weapon_of(s).attack.trigger.as_str());
    }
    for id in evolutions {
        let Some(form) = crate::data::evolutions::get(id).and_then(|e| e.unlocks_form()) else {
            continue;
        };
        if let Some(s) = crate::data::weapons::spec(form) {
            if !out.contains(&s.attack.trigger.as_str()) {
                out.push(s.attack.trigger.as_str());
            }
        }
    }
    out
}

/// The pool a BUILD can equip: [`pool_for_weapon`]'s rules, resolved against
/// every firing mode the chosen `evolutions` give the weapon.
///
/// `evolutions` empty is the weapon as it comes out of the box — which is what
/// [`pool_for_weapon`] means and why it is this function with nothing installed.
pub fn pool_for_build(weapon_id: &str, evolutions: &[&str]) -> Vec<ModDef> {
    pool_cached(weapon_id, evolutions).mods.iter().map(|m| (*m).clone()).collect()
}

fn build_pool(weapon_id: &str, evolutions: &[&str]) -> Vec<&'static ModDef> {
    let Some(spec) = crate::data::weapons::spec(weapon_id) else {
        return Vec::new();
    };
    // EVERY firing mode must meet the requirement, not just the one you happen
    // to be in. The Torid is the case that shows where the line falls for
    // `continuous`: its Incarnon form IS a beam and it still cannot take
    // Sinister Reach, because its other firing mode is a grenade launcher.
    let triggers = triggers_of(weapon_id, evolutions);
    let all = |t: &str| !triggers.is_empty() && triggers.iter().all(|x| *x == t);
    // What `WeaponBase::continuous` reads, asked of every mode.
    let continuous = all("held");
    let weapon = weapon_of(spec);
    let semi_auto = crate::data::weapons::traits_of(weapon).contains(&"semi_auto");
    // "Mods that affect Ammo Maximum have no effect on Robotic weapon because
    // they already have unlimited ammo reserves" (wiki `Sentinel`). Stated for
    // robotic weapons, true of any weapon with no ammo pool, and read off the
    // one fact that says so — `ammo_max` absent. A mod is dropped only when
    // ammo maximum is ALL it does: a dual-stat keeps its other half, whose
    // ammo share is already inert.
    // EVERY WEAPON-LEVEL FACT IS READ THROUGH `weapon_of`, and the list of
    // which facts those are is not this function's to invent: it is
    // `data::weapons::INHERITED`, which already says a form takes its weapon's
    // `class`, `magazine` and `ammo_max`. A form that read its own answered
    // "no ammo pool" and dropped every ammo mod off a weapon that has one.
    let no_ammo_pool = weapon.ammo_max.is_none();
    let only_ammo_max = |m: &ModDef| {
        !m.effects.is_empty()
            && m.effects.iter().all(|e| {
                matches!(e, ModEffect::Indirect(crate::model::IndirectStat::AmmoMax, _))
            })
    };
    // THE POOL IS THE WEAPON'S, whatever entry was named — `weapon_of`. A form
    // states no `mod_pools` of its own, and an empty pool is indistinguishable
    // from a weapon that refuses everything.
    union_cards(&weapon.mod_pools)
        .into_iter()
        .filter(|m| match m.requires_weapon {
            None => true,
            Some("continuous") => continuous,
            Some("semi_auto") => semi_auto,
            Some(tag @ ("beam" | "projectile" | "assault_ammo")) => {
                weapon.compatibility_tags.iter().any(|t| t == tag)
            }
            // An unknown requirement hides the mod rather than ignoring the
            // restriction — a mod offered where it cannot go is the worse bug.
            Some(_) => false,
        })
        // A mod written for ONE weapon goes nowhere else. Matched against the
        // transform GROUP as well as the id, so an Incarnon form counts as the
        // weapon its mod was written for rather than as a stranger.
        .filter(|m| {
            m.exclusive_to.is_empty()
                || m.exclusive_to.contains(&weapon_id)
                || spec
                    .transform_group
                    .as_deref()
                    .is_some_and(|g| m.exclusive_to.contains(&g))
        })
        .filter(|m| !(no_ammo_pool && only_ammo_max(m)))
        // DE's INCOMPATIBILITY tags — the mirror of `requires_weapon`, and the
        // reason plain Serration goes on a sentinel weapon while Amalgam
        // Serration does not. An Amalgam mod's second half
        // buffs the WARFRAME ("+25% Sprint Speed... always applies, regardless
        // of whether or not you are holding the weapon"), and a companion is
        // not the Warframe, so the wiki states it outright: "This mod cannot be
        // equipped on Sentinel weapons", tags `SENTINEL_WEAPON, POWER_WEAPON`.
        // POWER_WEAPON is the EXALTED weapon; the cards Techrot Encore
        // re-enabled on one carry no such tag (see notes: exalted_mods_reenabled).
        .filter(|m| {
            !(weapon.class.contains("sentinel")
                && (m.excludes_weapon.contains(&"sentinel_weapon")
                    || m.stance.is_some()
                    || m.effects.iter().any(|e| matches!(e, ModEffect::Tennokai { .. }))))
                && !(weapon.class == "exalted_weapon" && weapon.fixed_stance.is_none() && m.stance.is_some())
                && !(weapon.exalted && m.excludes_weapon.contains(&"power_weapon"))
                && !weapon.compatibility_tags.iter().any(|t| m.excludes_weapon.contains(&t.as_str()))
        })
        .collect()
}

/// The secondary/pistol mod pool — `data/mods/pistol/*.yaml` (Dual Toxocyst's
/// and Laetum's pool).
pub fn pistol_pool() -> Vec<ModDef> {
    class_pool("pistol")
}

#[test]
fn projectile_ammo_and_aim_tags_gate_the_equipped_pool() {
    let has = |weapon: &str, card: &str| pool_for_weapon(weapon).iter().any(|m| m.id == card);
    assert!(has("boltor", "terminal_velocity"));
    assert!(!has("braton", "terminal_velocity"));
    assert!(has("braton", "tactical_reload"));
    assert!(!has("acceltra", "tactical_reload"));
    for card in ["rifle_ammo_mutation", "primed_rifle_ammo_mutation"] {
        assert!(has("acceltra", card));
        assert!(!has("ogris", card));
    }
    for card in [
        "spry_sights", "hydraulic_crosshairs", "pressurized_magazine",
        "sharpened_bullets", "targeting_subsystem", "embedded_catalyzer",
    ] {
        assert!(has("lex", card));
        assert!(!has("glory_on_high", card));
    }
}
