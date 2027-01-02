use super::*;

fn build(mods: &[&str]) -> Build {
    Build {
        frame: "valkyr".into(),
        mods: mods.iter().map(|m| SlotPick { id: (*m).into(), rank: None, stacks: None }).collect(),
        ..Build::default()
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

/// THE PROTOTYPE IS LAST, in every list read off the roster: it is the floor,
/// not a frame anyone picks first — and file order would put it before Valkyr.
#[test]
fn the_prototype_ends_the_roster() {
    let ids: Vec<&str> = warframes().iter().map(|f| f.id.as_str()).collect();
    assert_eq!(ids.last(), Some(&PROTOTYPE), "{ids:?}");
    assert_eq!(ids.iter().filter(|x| **x == PROTOTYPE).count(), 1, "{ids:?}");
}

#[test]
fn every_file_loads_and_names_what_exists() {
    assert!(mods().len() > 100, "{}", mods().len());
    assert!(arcanes().len() > 50);
    let mut ids: Vec<&str> = mods().iter().map(|m| m.id.as_str()).collect();
    ids.dedup();
    assert_eq!(ids.len(), mods().len(), "a mod id is filed twice");
    for m in mods() {
        if let Some(a) = &m.augments {
            let ab = ability(a).unwrap_or_else(|| panic!("{} augments `{a}`, which is not in data/warframe_abilities/", m.id));
            assert!(ab.augments.contains(&m.id), "{a} does not list its augment {}", m.id);
        }
        if let Some(f) = &m.family {
            assert!(mods().iter().filter(|x| x.family.as_ref() == Some(f)).count() > 1, "{}: a family of one", m.id);
        }
    }
    for a in abilities() {
        assert!(!a.icon.is_empty(), "{} has no icon", a.id);
        for g in &a.augments {
            assert!(mod_by_id(g).and_then(|m| m.augments.as_deref()) == Some(a.id.as_str()), "{} names augment {g}", a.id);
        }
    }
    for f in warframes() {
        assert_eq!(f.abilities.len(), if f.id == PROTOTYPE { 0 } else { 4 }, "{}", f.id);
        for id in &f.abilities {
            assert!(ability(id).is_some(), "{}: {id}", f.id);
        }
    }
    assert!(helminth_pool().count() > 70);
}

/// A MODELLED LINE RESTATED AT MAX RANK IS THE CARD ITSELF. The effect list
/// was read off each card, so a restatement that disagrees is a line the
/// model reads differently from the card.
#[test]
fn every_card_restates_itself_at_max_rank() {
    for m in mods() {
        assert_eq!(m.card_at(m.max_rank).join("\n"), m.description.shown(), "{}", m.id);
    }
    for a in arcanes() {
        assert_eq!(a.card_at(a.max_rank).join("\n"), a.description.shown(), "{}", a.id);
    }
    assert_eq!(mod_by_id("intensify").unwrap().card_at(0), vec!["+5% Ability Strength"]);
}

#[test]
fn a_bare_valkyr_is_her_rank_30_arsenal() {
    let r = resolve(&build(&[])).unwrap();
    assert_eq!(r.stat(FrameStat::Health).value, 750.0);
    assert_eq!(r.stat(FrameStat::Shield).value, 185.0);
    assert_eq!(r.stat(FrameStat::Armor).value, 855.0);
    assert_eq!(r.stat(FrameStat::Energy).value, 150.0);
    assert_eq!(r.stat(FrameStat::AbilityStrength).value, 1.0);
    assert_eq!(r.abilities.len(), 4);
    assert_eq!(r.abilities[1].ability.id, "warcry");
    assert_eq!(r.abilities[1].energy_cost, 75.0);
}

#[test]
fn passive_augments_follow_the_frame_and_admit_their_unmodelled_effects() {
    for (frame, refused) in [("frost", false), ("frost_prime", false), ("rhino", true)] {
        let b = Build { frame: frame.into(), ..build(&["biting_frost"]) };
        let r = resolve(&b).unwrap();
        assert_eq!(!r.refused.is_empty(), refused, "{frame}");
        if !refused {
            assert_eq!(r.biting_frost, Some((2.0, 1.0)));
            assert!(
                !r.admissions.iter().any(|a| a.from == "biting_frost" && a.kind == AdmissionKind::Unmodelled),
                "Biting Frost is simulated against frozen targets"
            );
        }
    }
}

/// Umbral Vitality's table (W`Umbral_Vitality`): 9% at rank 0, 55% at rank 5.
#[test]
fn a_mod_scales_by_rank_plus_one() {
    assert!(close(at_rank(1.0, 0, 10), 1.0 / 11.0));
    assert_eq!((at_rank(1.0, 5, 10) * 100.0).round(), 55.0);
    let mut b = build(&["intensify"]);
    b.mods[0].rank = Some(0);
    assert!(close(resolve(&b).unwrap().stat(FrameStat::AbilityStrength).value, 1.05));
}

/// W`Umbral_Set`: Vitality 100% → 180% and Intensify 44% → 77% with all three.
#[test]
fn the_umbral_set_raises_each_card_by_its_own_share() {
    let r = resolve(&build(&["umbral_vitality", "umbral_fiber", "umbral_intensify"])).unwrap();
    assert!(close(r.stat(FrameStat::Health).bonus, 1.8));
    assert!(close(r.stat(FrameStat::Armor).bonus, 1.8));
    assert!(close(r.stat(FrameStat::AbilityStrength).bonus, 0.77));
    let two = resolve(&build(&["umbral_vitality", "umbral_intensify"])).unwrap();
    assert!(close(two.stat(FrameStat::Health).bonus, 1.3));
    assert!(close(two.stat(FrameStat::AbilityStrength).bonus, 0.55));
}

/// W`Warcry`: "855 × (1 + 1 + 0.5 × (1 + 0.3))" for Steel Fiber and Intensify.
#[test]
fn warcry_adds_to_base_armor_and_triples_in_hysteria() {
    let r = resolve(&build(&["steel_fiber", "intensify"])).unwrap();
    let w = &r.abilities[1];
    assert_eq!(w.derived.len(), 2);
    assert!(close(w.derived[0].value, 855.0 * (1.0 + 1.0 + 0.5 * 1.3)));
    assert!(close(w.derived[1].value, 855.0 * (1.0 + 1.0 + 3.0 * 0.5 * 1.3)));
}

/// W`Ability_Efficiency` and W`Energy_Capacity`'s worked example.
#[test]
fn cost_and_drain_follow_the_efficiency_page() {
    // Fleeting Expertise: +60% efficiency, -60% duration.
    let r = resolve(&build(&["fleeting_expertise", "streamline"])).unwrap();
    let eff = r.stat(FrameStat::AbilityEfficiency).value;
    assert!(close(eff, 1.9));
    assert!(close(r.abilities[1].energy_cost, 75.0 * 0.25), "the 25% floor");
    let h = &r.abilities[3];
    let dur = r.stat(FrameStat::AbilityDuration).value;
    assert!(close(h.drain_per_second.unwrap(), 5.0 * ((2.0 - eff) / dur).max(0.25)));
    // "300 × (1+1.85+0.25) + 75 = 1005" — here on Valkyr's 150.
    let mut b = build(&["primed_flow"]);
    b.shards.push(ShardPick { shard: "azure_archon_shard".into(), effect: "energy_max".into(), tauforged: true });
    assert!(close(resolve(&b).unwrap().stat(FrameStat::Energy).value, 150.0 * 2.85 + 75.0));
}

#[test]
fn the_helminth_replaces_one_slot_with_its_own_numbers() {
    let mut b = build(&[]);
    b.helminth = Some(HelminthPick { slot: 1, ability: "roar".into() });
    let r = resolve(&b).unwrap();
    assert_eq!(r.abilities[0].ability.id, "roar");
    assert!(r.abilities[0].helminth);
    assert!(r.refused.is_empty());
    // Her own ability is not a second copy.
    b.helminth = Some(HelminthPick { slot: 1, ability: "warcry".into() });
    assert_eq!(resolve(&b).unwrap().refused.len(), 1);
    let as_infused = ability("warcry").unwrap().stats[0].helminth_value;
    assert_eq!(as_infused, Some(0.3));
    // "Subsumed Pillage uses 50 energy instead of shields."
    b.helminth = Some(HelminthPick { slot: 1, ability: "pillage".into() });
    let r = resolve(&b).unwrap();
    assert_eq!(r.abilities[0].energy_cost, 50.0);
    assert!(!r.abilities[0].ability.infused_notes.is_empty());
}

/// W`Helminth` §Damage buff restrictions: on Chroma, Roar may only replace Vex
/// Armor; on a frame the page does not list, any slot.
#[test]
fn a_damage_buff_infusion_replaces_only_the_listed_ability() {
    for (frame, slot, refused) in [("chroma", 1, true), ("chroma", 3, false), ("chroma_prime", 2, true), ("ash", 1, false)] {
        let b = Build { frame: frame.into(), helminth: Some(HelminthPick { slot, ability: "roar".into() }), ..Build::default() };
        assert_eq!(!resolve(&b).unwrap().refused.is_empty(), refused, "{frame} slot {slot}");
    }
    // Pillage is no damage buff: every slot stays open on Chroma.
    let b = Build { frame: "chroma".into(), helminth: Some(HelminthPick { slot: 1, ability: "pillage".into() }), ..Build::default() };
    assert!(resolve(&b).unwrap().refused.is_empty());
}

/// A FRAME THE BUILDER SEATS WITHOUT ITS RULES SAYS SO: the passive, and every
/// ability card with no numbers.
#[test]
fn an_unmodelled_passive_and_an_unnumbered_ability_are_admitted() {
    let r = resolve(&Build { frame: "ash".into(), ..Build::default() }).unwrap();
    let from = |id: &str| r.admissions.iter().any(|a| a.from == id && a.kind == AdmissionKind::Unmodelled);
    assert!(from("ash") && from("shuriken"), "{:?}", r.admissions);
    // Rage is run, so Valkyr admits no passive.
    let r = resolve(&build(&[])).unwrap();
    assert!(!r.admissions.iter().any(|a| a.from == "valkyr"), "{:?}", r.admissions);
}

/// An augment seats only beside its ability, and an infused ability brings
/// its augment along.
#[test]
fn an_augment_is_exclusive_to_a_loadout_carrying_its_ability() {
    let mut b = build(&["eternal_war"]);
    assert!(resolve(&b).unwrap().refused.is_empty());
    b.helminth = Some(HelminthPick { slot: 2, ability: "roar".into() });
    assert_eq!(resolve(&b).unwrap().refused.len(), 1);
    let mut on_ash = Build { frame: "ash".into(), ..build(&["eternal_war"]) };
    assert_eq!(resolve(&on_ash).unwrap().refused.len(), 1);
    on_ash.helminth = Some(HelminthPick { slot: 1, ability: "warcry".into() });
    assert!(resolve(&on_ash).unwrap().refused.is_empty());
}

#[test]
fn a_slot_refuses_what_does_not_belong_in_it() {
    let mut b = build(&["intensify", "umbral_intensify", "steel_charge"]);
    b.exilus = Some(SlotPick { id: "intensify".into(), rank: None, stacks: None });
    let r = resolve(&b).unwrap();
    // a family twice, an aura in a main slot, a non-exilus in the exilus slot
    assert_eq!(r.refused.len(), 3, "{:?}", r.refused);
}

fn tags_of_build(b: &Build) -> Vec<(Capability, String)> {
    resolve(b).unwrap().tags.into_iter().map(|t| (t.tag, t.from)).collect()
}

/// Rolling Guard: "grants a brief period of invulnerability and removes all
/// Status Effects when rolling"; Valkyr's passive grants invulnerability.
#[test]
fn a_tag_names_every_source_that_grants_it() {
    let b = build(&["rolling_guard"]);
    let t = tags_of_build(&b);
    assert!(t.contains(&(Capability::Invulnerable, "valkyr".into())));
    assert!(t.contains(&(Capability::Invulnerable, "rolling_guard".into())));
    assert!(t.contains(&(Capability::StatusCleanse, "rolling_guard".into())));
    assert!(!t.iter().any(|(c, _)| *c == Capability::DamageCap));
    // Hysteria: "becoming immune to Status Effects" — an immunity, not a cleanse.
    assert!(t.contains(&(Capability::StatusImmunity, "hysteria".into())));
    assert!(!t.contains(&(Capability::StatusCleanse, "hysteria".into())));
}

/// "Subsumed Omamori ... cannot gain invulnerability", and Well of Life's
/// infused cooldown is 120 s.
#[test]
fn an_infused_ability_carries_the_infused_versions_tags() {
    let mut b = build(&[]);
    b.helminth = Some(HelminthPick { slot: 1, ability: "omamori".into() });
    assert!(!tags_of_build(&b).iter().any(|(_, f)| f == "omamori"));
    b.helminth = Some(HelminthPick { slot: 1, ability: "well_of_life".into() });
    let r = resolve(&b).unwrap();
    let w = r.tags.iter().find(|t| t.from == "well_of_life").expect("the infused Well of Life");
    assert!(w.when.contains("120 s"), "{}", w.when);
}

/// Always-on passives and school tags count whenever their school is active;
/// legacy `assumed` entries are ignored on resolve (conditional nodes are earned
/// by APL actions in `data::casting`).
#[test]
fn the_operator_counts_only_always_on_nodes() {
    let mut b = build(&[]);
    b.operator = Some(OperatorPick { school: "unairu".into(), assumed: vec![], ..Default::default() });
    let r = resolve(&b).unwrap();
    assert_eq!(r.stat(FrameStat::Armor).value, 855.0 + 200.0, "Stone Skin");
    assert!(r.tags.iter().any(|t| t.from == "focus:unairu:reinforced_return"));
    b.operator = Some(OperatorPick { school: "madurai".into(), assumed: vec![], ..Default::default() });
    assert_eq!(resolve(&b).unwrap().stat(FrameStat::AbilityStrength).value, 1.0);
    b.operator = Some(OperatorPick {
        school: "madurai".into(),
        assumed: vec!["sling_strength".into()],
        ..Default::default()
    });
    assert!(close(resolve(&b).unwrap().stat(FrameStat::AbilityStrength).value, 1.0));
}

/// **THE FLOOR IS A REAL CHOICE THAT GRANTS NOTHING.**
///
/// Focus is one-way, so a build linking no Operator is read as the floor rather
/// than as a player with no school — and the floor has to be the school that
/// moves no number, or every weapon measured before it existed would have moved
/// under a reader.
#[test]
fn the_operator_floor_is_a_school_that_pays_a_weapon_nothing() {
    let s = focus_school(FLOOR_SCHOOL).unwrap_or_else(|| panic!("{FLOOR_SCHOOL}"));
    // NOT ONE NODE CARRIES AN EFFECT — which is what makes it the floor and not
    // a gift. A school with one would hand every unlinked build a bonus.
    for n in &s.nodes {
        assert!(n.effects.is_empty(), "{}: {} pays {:?}", s.id, n.id, n.effects);
    }
    // …AND LINKING IT EXPLICITLY IS THE SAME BUILD AS LINKING NOTHING, which is
    // the whole claim: the floor is what an unlinked build already was.
    // THE PROTOTYPE, which is the other half of a weapon's floor.
    let mut b = Build { frame: PROTOTYPE.into(), ..Build::default() };
    let unlinked = resolve(&b).unwrap();
    b.operator = Some(OperatorPick { school: FLOOR_SCHOOL.into(), ..Default::default() });
    let linked = resolve(&b).unwrap();
    for st in [FrameStat::AbilityStrength, FrameStat::Health, FrameStat::Armor, FrameStat::Shield] {
        assert!(close(unlinked.stat(st).value, linked.stat(st).value), "{st:?}");
    }
}

/// **TEN WAYBOUNDS, TWO A SCHOOL, AND NONE OF THEM PAYS A WEAPON.**
///
/// They are what a real account cannot give back — *"these can be 'unbound'
/// from the Focus school they are part of, therefore showing up … in any
/// selected school afterwards"* (W`Focus`) — so the panel shows all ten at max
/// rank and nobody edits one. Every one is `warframe=` empty on the wiki, which
/// is why the shape they load into has no place to put an effect: this test
/// pins the COUNT, and the type pins the rest.
#[test]
fn ten_waybounds_are_shown_and_not_one_of_them_is_a_choice() {
    let all: Vec<&str> = focus_schools()
        .iter()
        .flat_map(|s| {
            assert_eq!(s.waybound.len(), 2, "{}: a school has exactly two", s.id);
            s.waybound.iter().map(|w| w.id.as_str())
        })
        .collect();
    assert_eq!(all.len(), 10, "{all:?}");
    // …AND EACH IS ITS OWN, because an id is what the panel keys a row on.
    let mut sorted = all.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), 10, "two Waybounds share an id: {all:?}");
    for s in focus_schools() {
        for w in &s.waybound {
            assert!(!w.text.is_empty(), "{}: {} says nothing", s.id, w.id);
        }
    }
}

/// Every school has its artifact, every card's school and `bonus_per` name a
/// school, and a seating the artifact cannot hold is refused.
#[test]
fn the_artifact_seats_five_known_mods_once_and_one_arcane() {
    assert_eq!(artifact_mods().len(), 20);
    assert_eq!(artifact_arcanes().len(), 5);
    for s in focus_schools() {
        assert!(s.artifact.is_some(), "{} has no artifact", s.id);
    }
    for m in artifact_mods() {
        assert!(focus_school(&m.school).is_some(), "{}: school {}", m.id, m.school);
        if let Some(b) = &m.bonus {
            assert!(b.per == "unique_school" || focus_school(&b.per).is_some(), "{}: bonus per {}", m.id, b.per);
            assert_eq!(m.description.shown().lines().count(), 2, "{}: the bonus is the second line", m.id);
        }
    }

    let mut b = build(&[]);
    let pick = |mods: &[&str], arcane: Option<&str>| OperatorPick {
        school: "madurai".into(),
        assumed: vec![],
        artifact: ArtifactPick {
            mods: mods.iter().map(|s| s.to_string()).collect(),
            arcane: arcane.map(str::to_string),
        },
    };
    b.operator = Some(pick(&["ubri_kaneph", "da_ren", "omn_evi", "yar_dal", "sey_taph"], Some("zid_an_asheir")));
    assert!(resolve(&b).unwrap().refused.is_empty());
    b.operator = Some(pick(&["ubri_kaneph", "ubri_kaneph"], None));
    assert!(resolve(&b).unwrap().refused.iter().any(|r| r.contains("seated twice")));
    b.operator = Some(pick(&["ubri_kaneph", "da_ren", "omn_evi", "yar_dal", "sey_taph", "evir_ti"], None));
    assert!(resolve(&b).unwrap().refused.iter().any(|r| r.contains("5 mod slots")));
    b.operator = Some(pick(&[], Some("arcane_grace")));
    assert!(resolve(&b).unwrap().refused.iter().any(|r| r.contains("unknown artifact arcane")));

    // M93: two Madurai, two Vazarin, one Naramon.
    let seated: Vec<&ArtifactMod> = ["ubri_kaneph", "sil_tabol", "da_ren", "metem_hakh", "omn_evi"]
        .iter()
        .map(|id| artifact_mod_by_id(id).unwrap())
        .collect();
    let card = |id: &str| artifact_mod_by_id(id).unwrap().card_with(&seated);
    assert_eq!(card("ubri_kaneph"), ["+60% Damage to Amps", "+20% Amp Damage"], "Vazarin and Naramon, not Madurai");
    assert_eq!(card("metem_hakh")[1], "+30% Operator Health & Shields", "Madurai and Naramon, not Vazarin");
    assert_eq!(card("sil_tabol")[1], "+30% Status Damage", "each Vazarin card");
    assert_eq!(card("da_ren")[1], "+0 Operator Shields", "no Unairu card");
}

/// W`Shield`'s formula at Valkyr's 185, Catalyzing Shields' x0.20 and 1.33 s,
/// and a cast that refills past max giving the full gate under every reading.
#[test]
fn the_shield_gate_follows_the_shield_page_and_catalyzing_shields() {
    let bare = resolve(&build(&[])).unwrap();
    assert!(close(bare.shield_gate.full_seconds, (185.0f64 / 350.0).powf(0.65) + 1.0 / 3.0));
    assert!(bare.shield_gate.casts.is_empty(), "no refill source, no re-opened gate");

    let mut b = build(&["catalyzing_shields", "augur_secrets", "augur_message"]);
    b.aura = Some(SlotPick { id: "brief_respite".into(), rank: None, stacks: None });
    let r = resolve(&b).unwrap();
    assert!(close(r.stat(FrameStat::Shield).value, 185.0 * 0.2));
    assert!(close(r.shield_gate.full_seconds, 1.33));
    // two Augur cards (80%) + Brief Respite (150%)
    assert!(close(r.shield_gate.energy_to_shield, 2.3));
    let warcry = r.shield_gate.casts.iter().find(|c| c.ability == "warcry").unwrap();
    assert!(warcry.full, "75 energy x2.3 refills 37 shields");
    let t = r.tags.iter().find(|t| t.from == "shield_gate").expect("the derived tag");
    assert_eq!(t.tag, Capability::Invulnerable);

    // ONE Augur card (40%): Rip Line's 25 energy restores 10 of 37 shields,
    // and Catalyzing Shields still gives its 1.33 s (MEASUREMENTS M92).
    let partial = resolve(&build(&["catalyzing_shields", "augur_secrets"])).unwrap();
    let rip = partial.shield_gate.casts.iter().find(|c| c.ability == "rip_line").unwrap();
    assert!(!rip.full);
    assert!(close(rip.seconds, 1.33));
    // …and without it, the gate is the refill's own: W`Shield`'s formula at 10.
    let bare = resolve(&build(&["augur_secrets"])).unwrap();
    let rip = bare.shield_gate.casts.iter().find(|c| c.ability == "rip_line").unwrap();
    assert!(close(rip.seconds, 10.0 / 180.0 + 1.0 / 3.0));
}

#[test]
fn aura_capacity_doubles_matched_and_floors_mismatched() {
    assert_eq!(aura_capacity(7, "madurai", Some("madurai")), 14);
    assert_eq!(aura_capacity(7, "madurai", None), 7);
    assert_eq!(aura_capacity(9, "madurai", Some("naramon")), 7);
    assert_eq!(aura_capacity(5, "madurai", Some("naramon")), 4);
}

/// THE PROTOTYPE BUILD IS THE FIGHT'S FLOOR, and a Helminth has no slot on it.
#[test]
fn a_bare_prototype_is_the_floor_wielder() {
    let t = crate::data::tenno::default_tenno();
    let mut b = Build { frame: PROTOTYPE.into(), ..Build::default() };
    let r = resolve(&b).unwrap();
    assert_eq!(r.stat(FrameStat::Health).value, t.health);
    assert_eq!(r.stat(FrameStat::Shield).value, t.shield);
    assert_eq!(r.stat(FrameStat::Armor).value, t.armor);
    assert_eq!(r.stat(FrameStat::Energy).value, t.energy);
    assert_eq!(r.stat(FrameStat::SprintSpeed).value, t.sprint);
    assert!(r.abilities.is_empty());
    b.helminth = Some(HelminthPick { slot: 1, ability: "roar".into() });
    assert!(!resolve(&b).unwrap().refused.is_empty(), "nothing to infuse");
}

/// **BELLICOSE READS THE FINISHED MAX HEALTH, ROUNDED, NOT IN WHOLE 250s** —
/// "round(Max Health ÷ 250 × Strength Increase)", capped at 72%.
#[test]
fn bellicose_rounds_max_health_into_strength() {
    let mut b = build(&["vitality"]);
    b.arcanes = vec![SlotPick { id: "arcane_bellicose".into(), rank: None, stacks: None }];
    let r = resolve(&b).expect("resolves");
    let health = r.stat(FrameStat::Health).value;
    let want = ((health / 250.0 * 6.0).round() / 100.0).min(0.72);
    assert!(want > 0.0);
    assert!(close(r.stat(FrameStat::AbilityStrength).value, 1.0 + want), "{health} health");
}

/// **MOLT AUGMENTED OPENS WITH THE STACKS THE BUILD STATES**, 0 by default, and
/// never more than 250.
#[test]
fn molt_augmented_opens_with_the_stacks_the_build_states() {
    let at = |stacks: Option<u32>| {
        let mut b = build(&[]);
        b.arcanes = vec![SlotPick { id: "molt_augmented".into(), rank: None, stacks }];
        resolve(&b).expect("resolves").stat(FrameStat::AbilityStrength).value
    };
    assert!(close(at(None), 1.0));
    assert!(close(at(Some(100)), 1.24));
    assert!(close(at(Some(999)), 1.6), "capped at 250 stacks");
}

#[test]
fn native_slots_bind_cast_resources_and_preserve_undeclared_controls() {
    for f in warframes().iter().filter(|f| f.id != PROTOTYPE) {
        let r = resolve(&Build { frame: f.id.clone(), ..Build::default() }).unwrap();
        for a in r.abilities {
            assert!(a.cast_declaration.is_some(), "{} slot {}", f.id, a.slot);
        }
    }
    let mut b = Build { frame: "excalibur_umbra".into(), ..Build::default() };
    let r = resolve(&b).unwrap();
    let blade = &r.abilities[3];
    assert!(blade.resource.unwrap().ends_with("/UmbraSwordOfDoomAbility"));
    assert_eq!(blade.cast_declaration.unwrap().allow_toggle, Some(true));
    assert_eq!(blade.drain_per_second, Some(2.5));
    let dash = r.abilities[0].cast_declaration.unwrap();
    assert_eq!(dash.allow_toggle, None);
    assert!(dash.inputs.iter().any(|i| i.input == "melee" && i.edge == InputEdge::Press));
    b.helminth = Some(HelminthPick { slot: 1, ability: "vial_rush".into() });
    let r = resolve(&b).unwrap();
    assert_eq!(r.abilities[0].resource, ability("vial_rush").unwrap().internal_name.as_deref());
    assert_eq!(r.abilities[0].cooldown_seconds, Some(5.0));
    assert_eq!(r.abilities[0].energy_cost, 0.0);
}

#[test]
fn lavos_cooldowns_are_in_seconds_at_modded_efficiency() {
    let mut b = build(&["streamline"]);
    b.frame = "lavos_prime".into();
    let r = resolve(&b).unwrap();
    for (a, cooldown) in r.abilities.iter().zip([8.0, 5.0, 10.0, 30.0]) {
        assert_eq!(a.energy_cost, 0.0);
        assert_eq!(a.cooldown_seconds, Some(cooldown));
    }
    b.helminth = Some(HelminthPick { slot: 1, ability: "roar".into() });
    let r = resolve(&b).unwrap();
    assert_eq!(r.abilities[0].cooldown_seconds, Some(10.0));
    assert_eq!(r.abilities[0].energy_cost, 0.0);
}

#[test]
fn smoke_screen_separates_duration_from_modded_radius() {
    let mut b = build(&["stretch"]);
    b.frame = "ash".into();
    let r = resolve(&b).unwrap();
    let lines = &r.abilities[1].lines;
    let value = |id: &str| lines.iter().find(|l| l.stat.id == id).unwrap().value;
    assert!(close(value("radius"), 14.5));
    assert!(close(value("duration"), 12.0));
}

#[test]
fn navigator_channel_growth_and_cap_scale_with_the_initial_rate() {
    let mut b = build(&["streamline"]);
    b.frame = "ivara".into();
    let r = resolve(&b).unwrap();
    let nav = &r.abilities[1];
    assert!(close(nav.drain_per_second.unwrap(), 2.1));
    let value = |id: &str| nav.lines.iter().find(|l| l.stat.id == id).unwrap().value;
    assert!(close(value("energy_drain_growth"), 1.4));
    assert!(close(value("maximum_energy_drain"), 35.0));
}

#[test]
fn replacing_sol_gates_channel_removes_both_drain_rates() {
    let mut b = build(&["cataclysmic_gate"]);
    b.frame = "wisp".into();
    let r = resolve(&b).unwrap();
    assert!(r.refused.is_empty());
    assert_eq!(r.abilities[3].drain_per_second, None);
    assert!(r.abilities[3].lines.iter().all(|l| l.stat.scales_with != Scaling::ChannelDrain));
}

#[test]
fn arcane_battery_reads_finished_armor_including_unairu_stone_skin() {
    let mut b_vaz = build(&[]);
    b_vaz.arcanes = vec![SlotPick { id: "arcane_battery".into(), rank: None, stacks: None }];
    b_vaz.operator = Some(OperatorPick { school: "vazarin".into(), ..Default::default() });
    let r_vaz = resolve(&b_vaz).unwrap();

    let mut b_una = b_vaz.clone();
    b_una.operator = Some(OperatorPick { school: "unairu".into(), ..Default::default() });
    let r_una = resolve(&b_una).unwrap();

    let armor_vaz = r_vaz.stat(FrameStat::Armor).value;
    let armor_una = r_una.stat(FrameStat::Armor).value;
    assert!(close(armor_una - armor_vaz, 200.0), "Stone Skin adds +200 flat Armor");

    let e_vaz = r_vaz.stat(FrameStat::Energy).value;
    let e_una = r_una.stat(FrameStat::Energy).value;
    assert!(close(e_una - e_vaz, 60.0), "R5 Arcane Battery adds 0.30 * 200 = +60 Max Energy");
}

#[test]
fn chromatic_blade_activates_emissive_element_only_while_carried() {
    let bare = Build { frame: "excalibur_umbra".into(), ..Build::default() };
    let r_bare = resolve(&bare).unwrap();
    assert!(r_bare.active_options.is_empty());
    assert_eq!(r_bare.emissive_element(), None);

    let mut with_mod = Build {
        frame: "excalibur_umbra".into(),
        mods: vec![SlotPick { id: "chromatic_blade".into(), rank: None, stacks: None }],
        ..Build::default()
    };
    let r_default = resolve(&with_mod).unwrap();
    assert!(r_default.refused.is_empty());
    assert_eq!(r_default.emissive_element(), Some(crate::rules::damage::DamageType::Heat));
    assert_eq!(r_default.chromatic_blade_status, Some(3.0));
    let opt = r_default.weapon_emissive_option("exalted_blade").expect("active for exalted_blade");
    assert_eq!(opt.value, "heat");
    assert_eq!(opt.sources, vec!["chromatic_blade"]);

    with_mod.options.insert(EMISSIVE_ELEMENT_OPTION.into(), "electricity".into());
    let r_elec = resolve(&with_mod).unwrap();
    assert!(r_elec.refused.is_empty());
    assert_eq!(r_elec.emissive_element(), Some(crate::rules::damage::DamageType::Electricity));

    with_mod.helminth = Some(HelminthPick { slot: 4, ability: "roar".into() });
    let r_helminth = resolve(&with_mod).unwrap();
    assert!(!r_helminth.refused.is_empty(), "Chromatic Blade is refused once Exalted Blade is replaced");
    assert!(r_helminth.active_options.is_empty());

    let mut bad = Build {
        frame: "excalibur".into(),
        mods: vec![SlotPick { id: "chromatic_blade".into(), rank: None, stacks: None }],
        ..Build::default()
    };
    bad.options.insert(EMISSIVE_ELEMENT_OPTION.into(), "radiation".into());
    assert!(!resolve(&bad).unwrap().refused.is_empty());
}

#[test]
fn precision_intensify_applies_only_to_fourth_ability_including_helminth() {
    let pi = mod_by_id("precision_intensify").expect("Precision Intensify");
    assert_eq!(pi.card_at(0), vec!["+15% Ability Strength for your 4th Ability"]);
    assert_eq!(pi.card_at(5), vec!["+90% Ability Strength for your 4th Ability"]);

    // Precision Intensify alone: global 100%, slots 1-3 100%, slot 4 190%.
    let bare = Build { frame: "valkyr".into(), ..Build::default() };
    let r_bare = resolve(&bare).unwrap();
    let b_pi = Build {
        frame: "valkyr".into(),
        mods: vec![SlotPick { id: "precision_intensify".into(), rank: None, stacks: None }],
        ..Build::default()
    };
    let r_pi = resolve(&b_pi).unwrap();
    assert!(r_pi.refused.is_empty());
    assert!(!r_pi.admissions.iter().any(|a| a.from == "precision_intensify"));
    assert!(close(r_pi.stat(FrameStat::AbilityStrength).value, 1.0));
    for slot in 1..=3 {
        assert!(close(r_pi.ability_strength_for_slot(slot), 1.0), "slot {slot}");
    }
    assert!(close(r_pi.ability_strength_for_slot(4), 1.9));
    // Slot 2 (Warcry) strength-scaled stat is unchanged; slot 4 (Hysteria) scales by 1.9x.
    let stat_val = |r: &Resolved, slot_idx: usize, id: &str| {
        r.abilities[slot_idx].lines.iter().find(|l| l.stat.id == id).map(|l| l.value).unwrap()
    };
    assert!(close(stat_val(&r_pi, 1, "attack_speed_bonus"), stat_val(&r_bare, 1, "attack_speed_bonus")));
    let s4_bare = r_bare.abilities[3].lines.iter().find(|l| l.stat.scales_with == Scaling::Strength).unwrap();
    let s4_pi = r_pi.abilities[3].lines.iter().find(|l| l.stat.id == s4_bare.stat.id).unwrap();
    assert!(close(s4_pi.value, s4_bare.base * 1.9));

    // Precision Intensify + Power Drift (+15% global): global 115%, slots 1-3 115%, slot 4 205%.
    let mut b_pd = b_pi.clone();
    b_pd.exilus = Some(SlotPick { id: "power_drift".into(), rank: None, stacks: None });
    let r_pd = resolve(&b_pd).unwrap();
    assert!(r_pd.refused.is_empty());
    assert!(close(r_pd.stat(FrameStat::AbilityStrength).value, 1.15));
    for slot in 1..=3 {
        assert!(close(r_pd.ability_strength_for_slot(slot), 1.15), "slot {slot}");
    }
    assert!(close(r_pd.ability_strength_for_slot(4), 2.05));

    // Rank 0 scales linearly (+15%).
    let b_r0 = Build {
        frame: "valkyr".into(),
        mods: vec![SlotPick { id: "precision_intensify".into(), rank: Some(0), stacks: None }],
        ..Build::default()
    };
    assert!(close(resolve(&b_r0).unwrap().ability_strength_for_slot(4), 1.15));

    // Helminth ability infused into slot 4 receives +90%; in slot 1 receives +0%.
    let b_excal = Build {
        frame: "excalibur".into(),
        mods: vec![SlotPick { id: "precision_intensify".into(), rank: None, stacks: None }],
        helminth: Some(HelminthPick { slot: 4, ability: "warcry".into() }),
        ..Build::default()
    };
    let r_h4 = resolve(&b_excal).unwrap();
    assert!(r_h4.refused.is_empty());
    let wc4 = r_h4.abilities[3].lines.iter().find(|l| l.stat.id == "attack_speed_bonus").unwrap();
    assert!(close(wc4.base, 0.3));
    assert!(close(wc4.value, 0.3 * 1.9));

    let mut b_h1 = b_excal.clone();
    b_h1.helminth = Some(HelminthPick { slot: 1, ability: "warcry".into() });
    let r_h1 = resolve(&b_h1).unwrap();
    assert!(r_h1.refused.is_empty());
    let wc1 = r_h1.abilities[0].lines.iter().find(|l| l.stat.id == "attack_speed_bonus").unwrap();
    assert!(close(wc1.value, 0.3 * 1.0));
}
