use super::*;

/// The `independent_procs:` ids this entry declares, as a static slice.
///
/// Leaked through a cache exactly like [`traits_for`], and for the same reason:
/// a `WeaponBase` is built per request and the ids come from a yaml the loader
/// owns for the life of the process. The set of legal ids is validated HERE, so
/// a typo fails at load with the whole roster's names rather than silently
/// applying nothing in a fight.
pub(super) fn independent_procs_for(s: &WeaponSpec) -> &'static [&'static str] {
    // Profiles share the parent id but carry their own forced reactions.
    if s.attack.forced_procs.iter().any(|p| p == "big_stagger") {
        assert!(s.independent_procs.is_empty());
        return &["big_stagger"];
    }
    static CACHE: crate::data::Memo<[&'static str]> = crate::data::Memo::new();
    CACHE.get_or(&s.id, || {
        let out: Vec<&'static str> = s
            .independent_procs
            .iter()
            .map(|p| match p.as_str() {
                "lifted" => "lifted",
                "knockdown" => "knockdown",
                other => panic!(
                    "{}: unknown independent proc `{other}` — the engine implements `lifted` and `knockdown`;                  add the effect to fight::DebuffState before declaring it",
                    s.id
                ),
            })
            .collect();
        Box::leak(out.into_boxed_slice())
    })
}

/// The traits a weapon has, for an EQUIP rule — [`traits_for`], public.
pub fn traits_of(s: &WeaponSpec) -> &'static [&'static str] {
    traits_for(s)
}

pub(super) fn traits_for(s: &WeaponSpec) -> &'static [&'static str] {
    static CACHE: crate::data::Memo<[&'static str]> = crate::data::Memo::new();
    CACHE.get_or(&s.id, || {
        // Both equip and calculation read the same static tag on every form.
        // Unsurveyed entries use the default trigger as a catalog approximation.
        let base = s.group_default().unwrap_or(s);
        let mut out: Vec<&'static str> = Vec::new();
        match base.attack.trigger.as_str() {
            _ if !base.lacks_semi_auto_tag && (base.compatibility_tags.iter().any(|tag| tag == "semi_auto")
                || base.attack.trigger == "semi_auto") => out.push("semi_auto"),
            "auto" => out.push("auto"),
            // A burst trigger is its OWN family, not a semi-auto that fires three
            // times: the wiki lists the Burston's trigger as "Burst", and the
            // Semi-* mods gate on the listed trigger. So a Burston takes no
            // Semi-Rifle Cannonade, which is exactly what the roster's Cannonade
            // table asserts weapon by weapon.
            "burst" => out.push("burst"),
            _ => {}
        }
        // Leaked because the class is data-driven and the caller wants a 'static
        // slice; the set is one entry per weapon and never grows at runtime.
        out.push(Box::leak(s.class.clone().into_boxed_str()));
        if s.slot == "secondary" && matches!(s.class.as_str(), "dual_pistols" | "dual_shotguns") {
            out.push("akimbo");
        }
        // MODULAR, which no class can say. A primary Tombfinger is a `rifle` and a
        // secondary one a `pistol` — the same two classes as a Braton and a Lex —
        // and the eight Pax and Residual arcanes go on neither. DERIVED from the
        // one field that makes the weapon modular rather than written on the entry
        // beside it, so a chamber transcribed tomorrow cannot arrive without it.
        if super::assembly::is_modular(s) {
            out.push("modular");
        }
        if s.zaw.is_some() { out.push("zaw"); }
        Box::leak(out.into_boxed_slice())
    })
}
