"""Every CLASS-TAGGED gun mod our roster's pools can hold, from DE's Public Export.

The sibling of `survey_weapon_mods.py`, and the half it never covered. That one
joins `compatName` against WEAPON NAMES, which finds the mod written for one
gun; this one joins it against the POOL TAGS — Rifle, Bow, Sniper, Shotgun,
Pistol, Assault Rifle, PRIMARY, Archgun — which is where the other 500 live.

Nothing looked at those, and the cost was invisible in exactly the way a
missing pool is: nine bows have declared `mod_pools: [primary, rifle, bow]`
since the roster began and `data/mods/bow/` did not exist, so the pool resolved
to an empty list and Split Flights, the only multishot mod a bow can hold, was
not offered. Fifteen snipers drew `[primary, rifle]` and no `sniper` at all, so
both Chambers were unreachable.

THE POOL SET COMES FROM THE ROSTER, not from a list here: every distinct tag in
every weapon's `mod_pools:` must be a value of `POOL_TAG` below, and the script
FAILS if one is not. That is the check that would have caught `bow` and
`sniper` on the day they were first written down — a pool a weapon claims and
no export tag maps to is a pool that can only ever be empty.

Writes `data/surveys/pool_mods.yaml`, which a test reads and nothing else does.
The survey is the FACT (what exists in game); the test is the ratchet that
stops the gap growing quietly.

    python scripts/survey_pool_mods.py
"""
import glob
import io
import json
import os
import re
import yaml

import de_export

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, 'data/surveys/pool_mods.yaml')

# DE's (type, compatName) pair -> OUR pool directory.
#
# The `(No Aoe)` tags are the same pool with an equip rule on top — the rule is
# the MOD's business (`requires_weapon`/`excludes_weapon` on its own card), not
# a reason to file it somewhere the weapon cannot see it.
POOL_TAG = {
    ('MELEE', 'Claws'): 'beast_claws',
    ('PRIMARY', 'PRIMARY'): 'primary',
    ('PRIMARY', 'Rifle'): 'rifle',
    ('PRIMARY', 'Rifle (No Aoe)'): 'rifle',
    ('PRIMARY', 'Assault Rifle'): 'assault_rifle',
    ('PRIMARY', 'Bow'): 'bow',
    ('PRIMARY', 'Sniper'): 'sniper',
    # DE leaves the type blank on both Sniper Ammo Mutations.
    ('---', 'Sniper'): 'sniper',
    ('PRIMARY', 'Shotgun'): 'shotgun',
    ('SECONDARY', 'Pistol'): 'pistol',
    ('SECONDARY', 'Pistol (No Aoe)'): 'pistol',
    ('ARCH-GUN', 'Archgun'): 'archgun',
    # A TOME'S OWN EIGHT, which sit BESIDE `pistol` rather than replacing it:
    # *"Tomes can equip Pistol Mods but also have access to unique Tome Mods"*
    # (wiki `Tome`). The export files them as SECONDARY, which is why the
    # Grimoire carries both tags.
    ('SECONDARY', 'Tome'): 'tome',
    # MELEE. `MELEE`/`Melee` is the general pool every melee
    # weapon draws; the per-class tag beside it holds the STANCES, which are the
    # only cards DE files that narrowly for a hammer.
    ('MELEE', 'Melee'): 'melee',
    ('STANCE', 'Hammers'): 'hammer',
    ('STANCE', 'Tonfas'): 'tonfa',
    # …AND A CLASS'S OWN MELEE CARD beside its stances (Amar's Contempt).
    ('STANCE', 'Dual Daggers'): 'dual_daggers',
    ('MELEE', 'Dual Daggers'): 'dual_daggers',
    # EVERY OTHER CLASS, named as DE's `compatName` spells it — mostly plural.
    ('STANCE', 'Assault Saw'): 'assault_saw',
    ('STANCE', 'Blade And Whip'): 'blade_and_whip',
    ('STANCE', 'Claws'): 'claws',
    ('STANCE', 'Daggers'): 'dagger',
    ('MELEE', 'Daggers'): 'dagger',
    ('STANCE', 'Dual Nikanas'): 'dual_nikanas',
    ('STANCE', 'Dual Swords'): 'dual_swords',
    ('STANCE', 'Fists'): 'fist',
    ('STANCE', 'Glaives'): 'glaive',
    # The glaive's own cards, filed under the THROW they modify.
    ('MELEE', 'Thrown Melee'): 'glaive',
    ('STANCE', 'Gunblade'): 'gunblade',
    ('STANCE', 'Heavy Blade'): 'heavy_blade',
    ('STANCE', 'Heavy Scythe'): 'heavy_scythe',
    ('STANCE', 'Machetes'): 'machete',
    ('STANCE', 'Nikanas'): 'nikana',
    ('STANCE', 'Nunchaku'): 'nunchaku',
    ('STANCE', 'Polearms'): 'polearm',
    ('MELEE', 'Polearms'): 'polearm',
    ('STANCE', 'Rapiers'): 'rapier',
    ('STANCE', 'Scythes'): 'scythe',
    ('STANCE', 'Sparring'): 'sparring',
    ('STANCE', 'Staves'): 'staff',
    ('STANCE', 'Sword And Shield'): 'sword_and_shield',
    ('STANCE', 'Swords'): 'sword',
    ('STANCE', 'Two-Handed Nikana'): 'two_handed_nikana',
    ('STANCE', 'Warfans'): 'warfan',
    ('STANCE', 'Whips'): 'whip',
    ('MELEE', 'Whips'): 'whip',
}

# Built-in weapon pools without a class tag in ExportUpgrades.
NO_EXPORT_TAG = {'valkyr_talons', 'bayonet', 'desert_wind', 'diwata', 'exalted_blade', 'iron_staff', 'shadow_claws'}

# CARDS DE HAS BUILT AND NEVER SHIPPED, by `uniqueName`. The export carries
# them like any other card and has no flag that says so — `excludeFromCodex`
# and `codexSecret` sit on released Primed mods too (Primed Polar Magazine,
# Primed Combustion Rounds) — so the evidence is the wiki having no page.
UNRELEASED = {
    '/Lotus/Upgrades/Mods/Archwing/Rifle/Expert/ArchwingWeaponElectricityDamageModExpert':
        'Primed Electrified Barrel',
}

# WHAT THE EXPORT HOLDS THAT NO PLAYER CAN EQUIP HERE, by RULE rather than by
# name — a per-mod table would be 150 rows of the same three sentences.
#
# Each rule is a function of the `uniqueName`, and each carries the evidence in
# its own text. `survey_weapon_mods.py` keeps a per-`uniqueName` table instead,
# and that is right for it: its rows are one-offs with individual arguments,
# where these are whole families of the game's own bookkeeping.
def unreleased(m):
    """DE'S FILES ARE NOT THE GAME, and the export says which is which.

    The export carries cards DE has built and never shipped. This survey once
    listed one, Primed Electrified Barrel, as a gap to transcribe — so it was
    transcribed, and sat in the archgun pool and on three boards as a card no
    player can hold. The wiki has no page for it, and that is the evidence
    `UNRELEASED` records.

    Checked BEFORE `rule_out` and for CARRIED entries too: every other rule
    here answers "may a player equip this", and this one answers "does it
    exist", which has to be asked first.
    """
    if m.get('uniqueName') in UNRELEASED:
        return 'unreleased: the wiki has no page for it'
    return None


# Effective client packages with AvailableOnPve=0. Unknown paths stay visible as gaps.
PVP_ONLY = {
    'Melee/AbilityDamageBlockMod',
    'Melee/AirborneMeleeAutoTargetBonus',
    'Melee/BlockMoreAttackSlowerMeleeMod',
    'Melee/ChannelingEfficiencyOnLowHealth',
    'Melee/DaggerMeleeAutoTargetBonus',
    'Melee/DamageBiasImpactMeleeMod',
    'Melee/DamageBiasPunctureMeleeMod',
    'Melee/DamageBiasSlashMeleeMod',
    'Melee/ExplodeOnMeleeDeath',
    'Melee/GroundingMeleeMod',
    'Melee/IncreasedMobilityEquipped',
    'Melee/MeleeAutoTargetBonus',
    'Melee/MeleeVictimStaminaDrain',
    'Pistol/BiggerRadiusSlowerVelocityPistolMod',
    'Pistol/DamageBiasImpactPistolMod',
    'Pistol/DamageBiasPuncturePistolMod',
    'Pistol/DamageBiasSlashPistolMod',
    'Pistol/FasterReloadMoreRecoilPistolMod',
    'Pistol/HealthRegenonKillPistolMod',
    'Pistol/HigherVelocityLessAccuratePistolMod',
    'Pistol/LargerMagLongerReloadPistolMod',
    'Pistol/LessRecoilSmallerMagPistolMod',
    'Pistol/MarkTargetPistolMod',
    'Pistol/RestoreHealthOnKillMod',
    'Pistol/RestoreShieldsOnKillMod',
    'Rifle/DamageBiasImpactRifleMod',
    'Rifle/DamageBiasPunctureRifleMod',
    'Rifle/DamageBiasSlashRifleMod',
    'Rifle/FasterBulletJumponHeadshotRifleMod',
    'Rifle/FasterChargeInAirBowMod',
    'Rifle/FasterPistolRoFOnHitBowMod',
    'Rifle/FasterReloadMoreRecoilRifleMod',
    'Rifle/FasterReloadOnKillSniperMod',
    'Rifle/HigherAimedDamageMoreRecoilSniperMod',
    'Rifle/HigherVelocityLessAccurateRifleMod',
    'Rifle/HigherVelocityLessDamageBowMod',
    'Rifle/LargerMagLongerReloadRifleMod',
    'Rifle/LessRecoilSmallerMagRifleMod',
    'Rifle/MarkTargetRifleMod',
    'Rifle/RestoreHealthOnKillMod',
    'Rifle/RestoreShieldsOnKillMod',
    'Shotgun/DamageBiasImpactShotgunMod',
    'Shotgun/DamageBiasPunctureShotgunMod',
    'Shotgun/DamageBiasSlashShotgunMod',
    'Shotgun/FasterReloadMoreRecoilShotgunMod',
    'Shotgun/FasterReloadOnKillShotgunMod',
    'Shotgun/LargerMagLongerReloadShotgunMod',
    'Shotgun/LessRecoilSmallerMagShotgunMod',
    'Shotgun/MarkTargetShotgunMod',
    'Shotgun/RestoreHealthOnKillMod',
    'Shotgun/RestoreShieldsOnKillMod',
    'Stances/PvPClawStanceOne',
    'Stances/PvPDaggerStanceOne',
    'Stances/PvPDualDaggersStanceOne',
    'Stances/PvPDualSwordStanceOne',
    'Stances/PvPFistStanceOne',
    'Stances/PvPGlaiveStanceOne',
    'Stances/PvPHammerStanceOne',
    'Stances/PvPHeavyBladeStanceOne',
    'Stances/PvPKatanaStanceOne',
    'Stances/PvPMacheteStanceOne',
    'Stances/PvPNunchakuStanceOne',
    'Stances/PvPPolearmStanceOne',
    'Stances/PvPPunchKickStanceOne',
    'Stances/PvPRapierStanceOne',
    'Stances/PvPScytheStanceOne',
    'Stances/PvPStavesStanceOne',
    'Stances/PvPSwordShieldStanceOne',
    'Stances/PvPSwordStanceOne',
    'Stances/PvPSwordWhipStanceOne',
    'Stances/PvPTonfaStanceOne',
    'Stances/PvPWhipStanceOne',
}


def rule_out(uniq, name, carried_names):
    # A RIVEN PLACEHOLDER. `/Randomized/Raw*RandomMod` is the unrolled riven
    # itself, which this app models as an EDITOR producing a mod (AGENTS.md),
    # never as a pool entry.
    if '/Randomized/' in uniq:
        return 'riven placeholder: the unrolled riven, which is the riven editor\'s output rather than a pool entry'
    # A FLAWED MOD. DE ships lower-tier copies of the commons under
    # /Beginner/ and /Intermediate/ — same display name, shorter rank ladder,
    # strictly worse than the one already carried. Keyed on the NAME being one
    # we already hold, so a genuinely new mod under those paths is NOT ruled
    # out (Rifle Ammo Mutation and Sniper Ammo Mutation both live there).
    if ('/Beginner/' in uniq or '/Intermediate/' in uniq) and name in carried_names:
        return 'flawed variant: a shorter rank ladder on a mod already carried, strictly worse at every rank'
    # An /Expert/ entry sharing a carried mod's display name is DE's own
    # duplicate bookkeeping, not the Primed version — the Primed ones carry
    # "Primed" in the name and their own `uniqueName` (PrimedWeaponFactionDamageCorpus).
    if '/Expert/' in uniq and name in carried_names:
        return 'export duplicate: an /Expert/ entry under a name already carried, where the real Primed mod has its own uniqueName'
    # DE'S OWN INTERNAL TIERS. `/Beginner/` and `/Intermediate/` carry the same
    # DISPLAY NAME as the card a player holds and different numbers — the
    # export has three Pressure Points (+80% at rank 3, +120% at rank 5, and a
    # rank-10 `WeaponMeleeDamageOnHeavyKillMod` reading +200%), and only the
    # bare path is the one the wiki's own rank table describes. Verified by
    # hand against the wiki for Pressure Point, True Steel and Berserker Fury,
    # all three of which matched the BARE path row for row.
    #
    # THIS IS THE `internal_name` RULE MADE EXECUTABLE. Joining by NAME put a
    # phantom +200% Pressure Point in front of the melee intake for an hour;
    # the rule the repo already states — never join by name — is what this
    # encodes for the survey.
    #
    # NOTHING CARRIED USES ONE, checked: zero of the roster's mod files state a
    # Beginner or Intermediate path.
    if '/Beginner/' in uniq or '/Intermediate/' in uniq:
        return ("DE's own internal tier of a card the player holds under the same name "
                "(the bare path is the released one, and the wiki's rank table matches it)")
    # …AND ONE UNRELEASED VARIANT THAT IS NOT A TIER. The export's third
    # Pressure Point is `WeaponMeleeDamageOnHeavyKillMod`, rank 10, reading
    # `+200% Melee Damage, +120% COMBO COUNT CHANCE` — a card the game has never
    # shipped under that name and whose numbers contradict the wiki's own rank
    # table for the mod players hold. Named rather than ruled out by shape,
    # because its path carries no tier marker.
    if uniq.endswith('WeaponMeleeDamageOnHeavyKillMod'):
        return ("an unreleased variant sharing a released card's display name — the wiki's "
                "Pressure Point rank table is the bare path's, +120% at rank 5")
    if uniq.removeprefix('/Lotus/Upgrades/Mods/PvPMods/') in PVP_ONLY:
        return 'Conclave: AvailableOnPve=0'
    return None


def carried():
    """Every mod we hold, by `internal_name` and by display name."""
    by_uniq, names = {}, set()
    for p in sorted(glob.glob(os.path.join(ROOT, 'data/mods/*/*.yaml'))):
        text = io.open(p, encoding='utf-8').read()
        u = re.search(r'^internal_name:\s*(\S+)', text, re.M)
        n = re.search(r'^name:\s*(.+)$', text, re.M)
        rel = os.path.relpath(p, ROOT).replace('\\', '/')
        if u:
            by_uniq[u.group(1)] = rel
        if n:
            names.add(n.group(1).strip())
    return by_uniq, names


def roster_pools():
    """Every pool tag any weapon in `data/weapons/` claims."""
    out = set()
    for p in glob.glob(os.path.join(ROOT, 'data/weapons/*/*.yaml')):
        text = io.open(p, encoding='utf-8').read()
        out.update(yaml.safe_load(text).get('mod_pools', []))
    return out


def main():
    mods = de_export.categories('en')['ExportUpgrades']
    have, have_names = carried()

    # THE POOL A WEAPON CLAIMS MUST BE REACHABLE. A tag with no export mapping
    # can only ever resolve to an empty directory, which is what `bow` and
    # `sniper` silently were.
    claimed = roster_pools()
    unmapped = sorted(claimed - set(POOL_TAG.values()) - NO_EXPORT_TAG)
    if unmapped:
        raise SystemExit(
            'weapons claim mod pools no export tag maps to: %s\n'
            '  add the (type, compatName) pair to POOL_TAG, or the pool can only be empty'
            % ', '.join(unmapped))

    rows, shipped_nothing = [], []
    for m in mods:
        pool = POOL_TAG.get((m.get('type'), m.get('compatName')))
        if '/Pets/' in m.get('uniqueName', '') and m.get('type') == 'STANCE':
            pool = 'beast_claws'
        if pool is None or pool not in claimed:
            continue
        uniq = m.get('uniqueName', '')
        gone = unreleased(m)
        if gone and uniq in have:
            shipped_nothing.append('  %s  %s' % (have[uniq], m['name']))
        rows.append({
            'name': m['name'],
            'pool': pool,
            'internal_name': uniq,
            'carried': None if gone else have.get(uniq),
            'excluded': gone or (None if uniq in have else rule_out(uniq, m['name'], have_names)),
        })
    rows.sort(key=lambda r: (r['pool'], r['name'], r['internal_name']))

    # A CARD THE GAME HAS NEVER SHIPPED IS NOT A GAP THIS SURVEY CAN CLOSE.
    # Loud rather than silent: the row above would otherwise still read
    # `excluded`, and the file it names would stay in the pool.
    if shipped_nothing:
        raise SystemExit(
            'carried mods the export marks unreleased — delete the file, it is not in the game:\n%s'
            % '\n'.join(sorted(shipped_nothing)))

    miss = [r for r in rows if not r['carried'] and not r['excluded']]
    excl = [r for r in rows if r['excluded']]
    # Per-pool counts, because "48 missing" says nothing and "the bow pool is
    # empty" says everything.
    pools = sorted(claimed)
    tally = {
        p: (
            sum(1 for r in rows if r['pool'] == p),
            sum(1 for r in rows if r['pool'] == p and r['carried']),
            sum(1 for r in rows if r['pool'] == p and not r['carried'] and not r['excluded']),
        )
        for p in pools
    }

    lines = [
        '# EVERY CLASS-TAGGED GUN MOD OUR ROSTER\'S POOLS CAN HOLD.',
        '#',
        '# GENERATED by scripts/survey_pool_mods.py from DE\'s Public Export — read by',
        '# a TEST and by nothing else. Do not hand-edit; re-run the script.',
        '#',
        '# The sibling of weapon_exclusive_mods.yaml: that one joins compatName against',
        '# WEAPON NAMES, this one against the POOL TAGS the roster claims. A pool a',
        '# weapon declares and no directory holds resolves to nothing, which is how',
        '# `bow` and `sniper` sat empty from the day the roster was written.',
        '#',
        '# `carried:` is the file that holds it; `~` is a gap; `excluded` is a mod the',
        '# app refuses by RULE (flawed variants, riven placeholders, Conclave-only),',
        '# and the rule rides beside it.',
        '#',
        '# %d of %d carried, %d excluded by rule, %d still to transcribe.'
        % (len(rows) - len(miss) - len(excl), len(rows), len(excl), len(miss)),
        '#',
        '# Per pool (carried / in export, gap):',
    ]
    # THREE A LINE: one a line ran past the twenty-line comment ceiling once
    # every melee class had a pool.
    cells = ['%-17s %3d/%3d gap %-2d' % ((p,) + tuple(tally[p][i] for i in (1, 0, 2))) for p in pools]
    for i in range(0, len(cells), 3):
        lines.append('#   ' + '  '.join(cells[i:i + 3]).rstrip())
    lines.append('mods:')
    for r in rows:
        lines.append('  - name: %s' % r['name'])
        lines.append('    pool: %s' % r['pool'])
        lines.append('    internal_name: %s' % r['internal_name'])
        if r['excluded']:
            lines.append('    carried: excluded')
            lines.append('    reason: %s' % json.dumps(r['excluded']))
        else:
            lines.append('    carried: %s' % (r['carried'] or '~'))
    io.open(OUT, 'w', encoding='utf-8', newline='\n').write('\n'.join(lines) + '\n')

    print('%s: %d rows, %d carried, %d excluded, %d missing' % (
        os.path.relpath(OUT, ROOT), len(rows),
        len(rows) - len(miss) - len(excl), len(excl), len(miss)))
    for p in pools:
        total, held, gap = tally[p]
        print('   %-14s %3d / %3d carried, gap %d' % (p, held, total, gap))
    for r in miss:
        print('   MISSING  %-14s %-28s %s' % (r['pool'], r['name'], r['internal_name']))


if __name__ == '__main__':
    main()
